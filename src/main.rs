#[macro_use]
mod lang;
mod app;
mod audio;
mod data;
mod game;
mod net;
mod save;
mod ui;
mod web;

use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::{
    event::{
        self, DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture,
        Event, KeyEventKind,
    },
    execute,
    terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate},
};

use app::{App, HitMap, ROLL_TICK, ROLL_TIME};
use game::{Game, default_settings};

const FRAME: Duration = Duration::from_millis(33);
/// Poll cadence of an idle board with motion on: the quantized glow changes
/// only a few times a second, so 75 ms still catches every step.
const SLOW_FRAME: Duration = Duration::from_millis(75);
const DEFAULT_SAVE: &str = "tycoon-io.save.json";
/// The save name from before the game was called tycoon-io.
const LEGACY_SAVE: &str = "monopoly.save.json";
const IDLE: Duration = Duration::from_millis(140);

fn main() -> io::Result<()> {
    const USAGE: &str = "Usage: tycoon-io [--save PATH] [--lang en|vi] [--mute] [--no-menu] [--join ADDRESS] [--name NAME]\n       tycoon-io --import-web WEB.json [--save NEW_PATH]\n       tycoon-io --web-bridge [--web-port N] [--room ADDRESS]\n       tycoon-io --version";
    fn invalid(msg: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidInput, msg.to_owned())
    }
    let mut all: Vec<_> = std::env::args_os().skip(1).collect();
    // `--lang en|vi` may appear anywhere; it overrides the language in the save.
    let mut lang = None;
    if let Some(at) = all.iter().position(|arg| arg == "--lang") {
        let value = all
            .get(at + 1)
            .and_then(|value| value.to_str())
            .map(str::to_owned);
        lang = match value.as_deref() {
            Some("en") => Some(true),
            Some("vi") => Some(false),
            _ => return Err(invalid("--lang must be en or vi")),
        };
        all.drain(at..at + 2);
    }
    if let Some(english) = lang {
        lang::set_en(english);
    }
    // `--join`, `--name`, `--room` and `--web-port` take a value wherever
    // they appear; `--web-bridge` is a plain switch.
    let (join_addr, player_name, room_addr, web_port);
    {
        let mut take_value = |name: &str| -> io::Result<Option<String>> {
            let Some(at) = all.iter().position(|arg| arg == name) else {
                return Ok(None);
            };
            let value = all
                .get(at + 1)
                .and_then(|value| value.to_str())
                .map(str::to_owned)
                .ok_or_else(|| invalid(&format!("{name} requires a value")))?;
            all.drain(at..at + 2);
            Ok(Some(value))
        };
        join_addr = take_value("--join")?;
        player_name = take_value("--name")?;
        room_addr = take_value("--room")?;
        web_port = take_value("--web-port")?;
    }
    let mut flag = |name: &str| {
        let found = all.iter().position(|arg| arg == name);
        if let Some(at) = found {
            all.remove(at);
        }
        found.is_some()
    };
    let web_bridge = flag("--web-bridge");
    let env = |name: &str| std::env::var_os(name).is_some_and(|value| value != "0");
    let mute = flag("--mute") || env("MONOPOLY_MUTE");
    let no_menu = flag("--no-menu") || env("MONOPOLY_NO_MENU");
    let mut args = all.into_iter();
    let mut option = args.next();
    if option
        .as_deref()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!(
            "tycoon-io {}: a property-trading board game in your terminal\n{USAGE}\nDefault save: {DEFAULT_SAVE} in the working directory.\nEnglish is the default language; press G in the game to switch.",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if option
        .as_deref()
        .is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        println!("tycoon-io {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let source = if option.as_deref().is_some_and(|arg| arg == "--import-web") {
        let path = args
            .next()
            .filter(|path| !path.is_empty())
            .ok_or_else(|| invalid("--import-web requires a file path"))?;
        option = args.next();
        Some(PathBuf::from(path))
    } else {
        None
    };
    let save_path = match option {
        None => default_save(),
        Some(arg) if arg == "--save" => args
            .next()
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| invalid("--save requires a file path"))?,
        Some(_) => return Err(invalid(USAGE)),
    };
    if args.next().is_some() {
        return Err(invalid(USAGE));
    }
    if web_bridge {
        // The bridge needs no terminal and no save of its own: it spawns a
        // guest game per browser player and forwards terminal players to
        // the room. Run it next to a hosted game, then tunnel its port.
        let port: u16 = match web_port {
            Some(text) => text
                .parse()
                .map_err(|_| invalid(&format!("Bad port: {text}")))?,
            None => web::DEFAULT_WEB_PORT,
        };
        let room = match room_addr {
            Some(text) => net::url::parse_endpoint(&text).map_err(|err| invalid(&err))?,
            None => net::url::parse_endpoint(&format!("127.0.0.1:{}", net::server::DEFAULT_PORT))
                .expect("a local room address"),
        };
        let bridge = web::WebBridge::start(port, room.clone(), std::env::current_exe()?)?;
        tr!(
            println!(
                "Web bridge on port {}. Browser players: open the play page and paste this address (tunneled): https://…:{}\nTerminal players join the room through the bridge at the same tunneled address. Room: {}",
                bridge.port,
                bridge.port,
                room.url()
            ),
            println!(
                "Web bridge ở cổng {}. Người chơi web: mở trang chơi và dán địa chỉ này (qua tunnel): https://…:{}\nNgười chơi terminal vào phòng qua bridge ở cùng địa chỉ tunnel. Phòng: {}",
                bridge.port,
                bridge.port,
                room.url()
            )
        );
        loop {
            std::thread::park();
        }
    }
    if source.is_none() && (!io::stdin().is_terminal() || !io::stdout().is_terminal()) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Run tycoon-io in an interactive terminal.",
        ));
    }
    let _lock = save::claim(&save_path).map_err(|err| {
        let why = if err.kind() == io::ErrorKind::WouldBlock {
            tr!(
                "Một phiên khác đang mở bản lưu này.",
                "Another session has this save open."
            )
            .to_owned()
        } else {
            err.to_string()
        };
        io::Error::new(
            err.kind(),
            tr!(
                format!(
                    "{}: {why} Hãy chọn tệp khác bằng --save PATH.",
                    save_path.display()
                ),
                format!(
                    "{}: {why} Choose another file with --save PATH.",
                    save_path.display()
                )
            ),
        )
    })?;
    if let Some(source) = source {
        save::import_browser(&source, &save_path).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("{} → {}: {err}", source.display(), save_path.display()),
            )
        })?;
        tr!(
            println!("Đã nhập ván cờ vào {}.", save_path.display()),
            println!("Imported the game into {}.", save_path.display())
        );
        return Ok(());
    }
    let game = save::load(&save_path)
        .map_err(|err| {
            io::Error::new(
                err.kind(),
                tr!(
                    format!(
                        "Không mở được {}: {err} Hãy chọn tệp khác bằng --save PATH.",
                        save_path.display()
                    ),
                    format!(
                        "Could not open {}: {err} Choose another file with --save PATH.",
                        save_path.display()
                    )
                ),
            )
        })?
        .unwrap_or_else(|| Game::new(default_settings().into_iter().take(3).collect()));
    if let Some(english) = lang {
        lang::set_en(english);
    }
    let (prefs, outdated) = save::load_prefs(&save_path);
    let mut game = game;
    if outdated {
        save::update_rules(&mut game);
    }
    let mut app = App::with_audio(
        game,
        save_path,
        audio::Audio::new(mute || !prefs.sound),
        prefs,
    );
    if outdated {
        // Write the updated rules at once, not only after the next move.
        app.save();
    }
    if let Some(name) = player_name {
        app.prefs.name = name;
    }
    if let Some(address) = join_addr {
        // Straight into the lobby, as the web bridge's guests start.
        app.join_online(&address)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
    } else if !no_menu {
        app.open_title();
    }
    let mut terminal = ratatui::try_init().inspect_err(|_| {
        let _ = ratatui::try_restore();
    })?;
    let result: io::Result<()> = (|| {
        let _capture = MouseCapture;
        execute!(io::stdout(), EnableMouseCapture, EnableFocusChange)?;
        let mut bot_at = None;
        loop {
            if app
                .rolling
                .as_ref()
                .is_some_and(|roll| roll.started.elapsed() >= ROLL_TIME)
            {
                app.finish_roll();
            }
            let networking = app.poll_net();
            let animating = app.tick() || networking;
            let mut hits = HitMap::default();
            // Present each frame atomically where the terminal supports it,
            // so a moving pawn or flying dice never tears across the screen.
            let _ = execute!(io::stdout(), BeginSynchronizedUpdate);
            let drawn = terminal.draw(|frame| ui::draw(frame, &app, &mut hits));
            let _ = execute!(io::stdout(), EndSynchronizedUpdate);
            let drawn = drawn?;
            let fits = ui::fits(drawn.area);
            let now = Instant::now();
            let wait = if let Some(roll) = &app.rolling {
                bot_at = None;
                Some(ROLL_TICK.min(ROLL_TIME.saturating_sub(roll.started.elapsed())))
            } else if fits
                && app.net.is_none()
                && app.title.is_none()
                && app.calm()
                && app.bot_turn()
                && app.modals.is_empty()
                && app.pointer.drag.is_none()
                && !app.walking()
            {
                let due = *bot_at.get_or_insert(now + Duration::from_millis(700));
                if now >= due {
                    app.bot_step();
                    bot_at = None;
                    continue;
                }
                Some((due - now).min(FRAME))
            } else {
                bot_at = None;
                // Frames come at ~30 fps while something actually animates
                // (a walk, a pop-up, cash rolling) and on the title screen.
                // An idle board only breathes in coarse steps, so it polls
                // slowly and mostly sleeps; with motion off it sleeps longer.
                Some(
                    if animating || app.pointer.drag.is_some() || app.net.is_some() {
                        FRAME
                    } else if app.motion {
                        if app.title.is_some() {
                            FRAME
                        } else {
                            SLOW_FRAME
                        }
                    } else {
                        IDLE
                    },
                )
            };
            if let Some(wait) = wait
                && !event::poll(wait)?
            {
                continue;
            }
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    let quit = matches!(key.code, event::KeyCode::Char('q' | 'Q'));
                    if (!fits && quit)
                        || ((fits || key.code == event::KeyCode::Char('c')) && !app.key(key))
                    {
                        break;
                    }
                }
                Event::Mouse(mouse) if fits => {
                    if !app.mouse(mouse, &hits) {
                        break;
                    }
                }
                Event::Resize(..) | Event::FocusLost => {
                    app.pointer.cancel();
                    app.pointer.point = None;
                }
                _ => {}
            }
        }
        app.finish_roll();
        Ok(())
    })();
    let restored = ratatui::try_restore();
    if app.save_error.is_some() {
        app.save();
    }
    result.and(restored)?;
    if let Some(error) = app.save_error {
        return Err(io::Error::other(error));
    }
    Ok(())
}

struct MouseCapture;

impl Drop for MouseCapture {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableMouseCapture, DisableFocusChange);
    }
}

/// The save in the working directory; a game saved under the old name carries on.
fn default_save() -> PathBuf {
    let current = PathBuf::from(DEFAULT_SAVE);
    if !current.exists() && PathBuf::from(LEGACY_SAVE).exists() {
        return PathBuf::from(LEGACY_SAVE);
    }
    current
}
