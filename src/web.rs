//! The web bridge: how a browser joins the same room as terminal players.
//!
//! The host runs one bridge next to their hosted game and tunnels its port.
//! Anyone who opens the GitHub Pages play page and pastes the tunnel address
//! gets a terminal (xterm.js) wired to a fresh guest process of this very
//! game under a PTY, auto-joined to the host's room — the same binary
//! protocol a terminal guest speaks, so nothing can drift. Terminal guests
//! join the bridge address as usual; their WebSocket is relayed to the room
//! message by message, so one tunnel serves both kinds of player.
//!
//! Browser frames: binary, first byte 0 = terminal input, 1 = resize as
//! JSON (`{"cols":N,"rows":N}`). Bridge frames: binary terminal output.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde::Deserialize;
use tungstenite::Message;
use tungstenite::protocol::WebSocketConfig;

use crate::net::client::{NetClient, NetEvent};
use crate::net::io::{HANDSHAKE_TIMEOUT, POLL, pump};
use crate::net::url::Endpoint;
use crate::net::wire::{self, ClientMsg};

/// Tried first, so the port to tunnel stays the same between runs.
pub const DEFAULT_WEB_PORT: u16 = 7879;
const MAX_FRAME_BYTES: usize = 256 * 1024;

#[derive(Deserialize)]
struct Resize {
    cols: u16,
    rows: u16,
}

/// The bridge listening on one port. Dropping it closes every session.
pub struct WebBridge {
    pub port: u16,
    stop: Arc<AtomicBool>,
}

impl WebBridge {
    /// `guest` is the game binary each browser session spawns; `room` is
    /// where those guests (and relayed terminal players) join.
    pub fn start(port: u16, room: Endpoint, guest: PathBuf) -> io::Result<Self> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let flag2 = Arc::clone(&stop);
        thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let room = room.clone();
                        let guest = guest.clone();
                        let stop = Arc::clone(&flag2);
                        thread::spawn(move || serve(stream, &stop, &room, &guest));
                    }
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(15));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(15)),
                }
            }
        });
        Ok(Self { port, stop })
    }
}

impl Drop for WebBridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn serve(stream: TcpStream, stop: &Arc<AtomicBool>, room: &Endpoint, guest: &PathBuf) {
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).is_err()
        || stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT)).is_err()
    {
        return;
    }
    let _ = stream.set_nodelay(true);
    let head = request_head(&stream);
    if !wants_websocket(&head) {
        let body = "tycoon-io web bridge.\nOpen the play page (bojackduy.github.io/tycoon-io/play.html), paste the tunnel address there, and play.\nTerminal players: join this same address with Join online game in the game.\n";
        let mut stream = stream;
        let _ = stream.read(&mut [0u8; 4096]);
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.shutdown(Shutdown::Write);
        return;
    }
    let target = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_owned();
    let limits = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME_BYTES))
        .max_frame_size(Some(MAX_FRAME_BYTES));
    let Ok(mut ws) = tungstenite::accept_hdr_with_config(
        stream,
        |_req: &tungstenite::handshake::server::Request,
         resp: tungstenite::handshake::server::Response| Ok(resp),
        Some(limits),
    ) else {
        return;
    };
    if ws.get_ref().set_read_timeout(Some(POLL)).is_err() {
        return;
    }
    if target.split('?').next() == Some("/pty") {
        serve_pty(&mut ws, query_name(&target), stop, room, guest);
    } else {
        serve_proxy(&mut ws, stop, room);
    }
}

/// One browser player: a guest game under a PTY, joined to the room.
/// Shared by the bridge process and by the room server itself, so the
/// host's usual tunnel (the room port) is the only one ever needed.
pub(crate) fn serve_pty(
    ws: &mut tungstenite::WebSocket<TcpStream>,
    name: Option<String>,
    stop: &Arc<AtomicBool>,
    room: &Endpoint,
    guest: &PathBuf,
) {
    // Each guest gets a throwaway save in its own directory, so guests
    // never fight over the host's save lock.
    let dir = std::env::temp_dir().join(format!("tycoon-web-{:032x}", rand::random::<u128>()));
    if std::fs::create_dir_all(&dir).is_err() {
        let _ = ws.write(Message::text("Could not start a game session.\n"));
        let _ = ws.close(None);
        return;
    }
    let system = native_pty_system();
    let pair = match system.openpty(PtySize {
        rows: 46,
        cols: 132,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(pair) => pair,
        Err(err) => {
            let _ = ws.write(Message::text(format!("Could not open a terminal: {err}\n")));
            let _ = ws.close(None);
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
    };
    let mut cmd = CommandBuilder::new(guest);
    cmd.arg("--save");
    cmd.arg(dir.join("guest.save.json"));
    cmd.args(["--no-menu", "--mute", "--join"]);
    cmd.arg(room.url());
    if let Some(name) = &name {
        cmd.arg("--name");
        cmd.arg(name);
    }
    cmd.cwd(&dir);
    cmd.env("TERM", "xterm-256color");
    let mut child = match pair.slave.spawn_command(cmd) {
        Ok(child) => child,
        Err(err) => {
            let _ = ws.write(Message::text(format!("Could not start the game: {err}\n")));
            let _ = ws.close(None);
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
    };
    let (reader, mut writer) = match (pair.master.try_clone_reader(), pair.master.take_writer()) {
        (Ok(reader), Ok(writer)) => (reader, writer),
        _ => {
            let _ = child.kill();
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut reader = reader;
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let master = pair.master;
    pump(ws, &rx, stop, move |frame| {
        if frame.first() == Some(&1) {
            if let Ok(size) = serde_json::from_slice::<Resize>(&frame[1..]) {
                let _ = master.resize(PtySize {
                    rows: size.rows.clamp(5, 300),
                    cols: size.cols.clamp(10, 500),
                    pixel_width: 0,
                    pixel_height: 0,
                });
            }
        } else {
            let payload = if frame.first() == Some(&0) {
                &frame[1..]
            } else {
                &frame[..]
            };
            let _ = writer.write_all(payload);
            let _ = writer.flush();
        }
    });
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

/// One terminal player: relay their messages to the room and back.
fn serve_proxy(
    ws: &mut tungstenite::WebSocket<TcpStream>,
    stop: &Arc<AtomicBool>,
    room: &Endpoint,
) {
    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
    let (in_tx, in_rx) = mpsc::channel::<Vec<u8>>();
    let done = Arc::new(AtomicBool::new(false));
    let relay_done = Arc::clone(&done);
    let relay_stop = Arc::clone(stop);
    let endpoint = room.clone();
    thread::spawn(move || {
        let client = NetClient::connect(endpoint);
        'outer: loop {
            if relay_done.load(Ordering::Relaxed) || relay_stop.load(Ordering::Relaxed) {
                break;
            }
            match client.try_recv() {
                Some(NetEvent::Msg(msg)) => {
                    if out_tx.send(wire::encode(&msg)).is_err() {
                        break;
                    }
                }
                Some(NetEvent::Closed(_)) => break,
                _ => {}
            }
            match in_rx.try_recv() {
                Ok(frame) => {
                    if let Some(msg) = wire::decode::<ClientMsg>(&frame) {
                        client.send(&msg);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => break 'outer,
                Err(mpsc::TryRecvError::Empty) => {}
            }
            thread::sleep(Duration::from_millis(3));
        }
    });
    pump(ws, &out_rx, stop, move |frame| {
        let _ = in_tx.send(frame);
    });
    done.store(true, Ordering::Relaxed);
}

/// Waits for the request head (the request line carries path and name).
fn request_head(stream: &TcpStream) -> String {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut buf = [0u8; 4096];
    loop {
        match stream.peek(&mut buf) {
            Ok(0) => return String::new(),
            Ok(n) => {
                let head = String::from_utf8_lossy(&buf[..n]).into_owned();
                if head.contains("\r\n\r\n") || n == buf.len() || Instant::now() >= deadline {
                    return head;
                }
            }
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if Instant::now() >= deadline {
                    return String::new();
                }
            }
            Err(_) => return String::new(),
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn wants_websocket(head: &str) -> bool {
    let head = head.to_ascii_lowercase();
    head.lines()
        .any(|line| line.starts_with("upgrade:") && line.contains("websocket"))
}

pub(crate) fn query_name(target: &str) -> Option<String> {
    let query = target.split_once('?').map(|(_, query)| query)?;
    for pair in query.split('&') {
        if let Some(value) = pair.strip_prefix("name=") {
            let name = url_decode(value);
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = |at: usize| (bytes[at] as char).to_digit(16);
                match (hex(i + 1), hex(i + 2)) {
                    (Some(hi), Some(lo)) => {
                        out.push((hi * 16 + lo) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::audio::Audio;
    use crate::game::{Game, Rules, default_settings};
    use crate::net::wire::{PROTOCOL, ServerMsg};
    use crate::save::Prefs;
    use std::time::Instant;
    use tungstenite::stream::MaybeTlsStream;

    #[test]
    fn percent_decoding_keeps_vietnamese_names() {
        assert_eq!(url_decode("Linh+%C4%90%E1%BA%B7ng"), "Linh Đặng");
        assert_eq!(url_decode("plain"), "plain");
        assert_eq!(url_decode("a%"), "a%");
        assert_eq!(query_name("/pty?name=An"), Some("An".into()));
        assert_eq!(query_name("/pty"), None);
    }

    fn wait_for(app: &mut App, done: impl Fn(&App) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            app.poll_net();
            if done(app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out");
    }

    fn game_binary() -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        let stem = if cfg!(windows) {
            "tycoon-io.exe"
        } else {
            "tycoon-io"
        };
        // The plain binary sits in the profile directory, but the test
        // harness's exact path varies (deps/, build/<crate>-<hash>/…), so
        // walk up from it looking for a sibling named like the binary —
        // never the harness itself when it shares the name.
        let find = |exe: &PathBuf, stem: &str| {
            let mut dir = exe.parent();
            while let Some(parent) = dir {
                let candidate = parent.join(stem);
                if candidate != *exe && candidate.is_file() {
                    return Some(candidate);
                }
                dir = parent.parent();
            }
            None
        };
        // `cargo test` builds only the test harness, not the plain binary,
        // so build it when missing or older than the sources it must run.
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let freshest = ["src/main.rs", "src/web.rs"]
            .iter()
            .filter_map(|rel| std::fs::metadata(manifest.join(rel)).ok())
            .filter_map(|meta| meta.modified().ok())
            .max();
        let stale = match (find(&exe, stem), freshest) {
            (Some(bin), Some(src)) => bin
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .is_none_or(|built| built < src),
            _ => true,
        };
        if stale {
            let mut build = std::process::Command::new(env!("CARGO"));
            build
                .args(["build", "--bin", "tycoon-io"])
                .current_dir(&manifest);
            if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
                build.args(["--target-dir", &dir]);
            }
            assert!(
                build.status().unwrap().success(),
                "building the guest binary"
            );
        }
        find(&exe, stem).expect("the game binary next to the test profile")
    }

    #[test]
    fn a_browser_terminal_and_a_terminal_guest_reach_the_same_room() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = || Game::new(default_settings().into_iter().take(2).collect());
        let mut host = App::with_audio(
            fresh(),
            dir.path().join("h.json"),
            Audio::new(true),
            Prefs::default(),
        );
        host.motion = false;
        host.prefs.name = "Host".into();
        host.host_online(Rules::default());
        wait_for(&mut host, |app| app.net.as_ref().unwrap().seat == Some(0));
        let room_port = host.net.as_ref().unwrap().server.as_ref().unwrap().port;
        let room = crate::net::url::parse_endpoint(&format!("127.0.0.1:{room_port}")).unwrap();
        let bridge = WebBridge::start(0, room, game_binary()).unwrap();

        // A browser terminal: real guest process over a PTY.
        let url = format!("ws://127.0.0.1:{}/pty?name=WebGuest", bridge.port);
        let (mut ws, _) = tungstenite::connect(&url).unwrap();
        match ws.get_ref() {
            MaybeTlsStream::Plain(tcp) => {
                tcp.set_read_timeout(Some(Duration::from_millis(200)))
                    .unwrap();
            }
            _ => panic!("plain socket expected"),
        }
        let mut resize = vec![1u8];
        resize.extend_from_slice(br#"{"cols":132,"rows":46}"#);
        ws.write(Message::binary(resize)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut seen = Vec::new();
        let mut joined = false;
        while Instant::now() < deadline {
            host.poll_net();
            joined = host
                .net
                .as_ref()
                .unwrap()
                .seats
                .iter()
                .any(|seat| seat.name == "WebGuest");
            if joined && seen.windows(8).any(|w| w == b"WebGuest") {
                break;
            }
            match ws.read() {
                Ok(Message::Binary(bytes)) => seen.extend_from_slice(&bytes),
                Ok(Message::Text(text)) => seen.extend_from_slice(text.as_bytes()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(err))
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(err) => {
                    seen.extend_from_slice(format!("\n<read error: {err}>").as_bytes());
                    break;
                }
            }
        }
        assert!(
            joined,
            "the room never saw the browser player; output tail:\n{}",
            String::from_utf8_lossy(&seen[seen.len().saturating_sub(2500)..])
        );
        assert!(
            seen.windows(b"WebGuest".len()).any(|w| w == b"WebGuest"),
            "the guest lobby never showed the browser player's name; output tail:\n{}",
            String::from_utf8_lossy(&seen[seen.len().saturating_sub(2500)..])
        );

        // The room server itself also serves browser guests at /pty, so
        // the tunnelled room port is the only address anyone needs. In
        // this test process the guest binary must be pointed at the real
        // game binary rather than the test harness.
        host.net
            .as_ref()
            .unwrap()
            .server
            .as_ref()
            .unwrap()
            .set_guest(game_binary());
        let room_url = format!("ws://127.0.0.1:{room_port}/pty?name=RoomWeb");
        let (mut room_ws, _) = tungstenite::connect(&room_url).unwrap();
        match room_ws.get_ref() {
            MaybeTlsStream::Plain(tcp) => {
                tcp.set_read_timeout(Some(Duration::from_millis(200)))
                    .unwrap();
            }
            _ => panic!("plain socket expected"),
        }
        let mut seen_room = Vec::new();
        let mut joined_room = false;
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            host.poll_net();
            joined_room = host
                .net
                .as_ref()
                .unwrap()
                .seats
                .iter()
                .any(|seat| seat.name == "RoomWeb");
            if joined_room && seen_room.windows(7).any(|w| w == b"RoomWeb") {
                break;
            }
            match room_ws.read() {
                Ok(Message::Binary(bytes)) => seen_room.extend_from_slice(&bytes),
                Ok(Message::Text(text)) => seen_room.extend_from_slice(text.as_bytes()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(err))
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(err) => {
                    seen_room.extend_from_slice(format!("\n<read error: {err}>").as_bytes());
                    break;
                }
            }
        }
        assert!(
            joined_room && seen_room.windows(7).any(|w| w == b"RoomWeb"),
            "the room's own /pty never seated a browser player; output tail:\n{}",
            String::from_utf8_lossy(&seen_room[seen_room.len().saturating_sub(2500)..])
        );

        // A terminal guest through the proxy path gets the next seat.
        let proxy_url = format!("ws://127.0.0.1:{}/", bridge.port);
        let (mut proxy, _) = tungstenite::connect(&proxy_url).unwrap();
        match proxy.get_ref() {
            MaybeTlsStream::Plain(tcp) => {
                tcp.set_read_timeout(Some(Duration::from_millis(200)))
                    .unwrap();
            }
            _ => panic!("plain socket expected"),
        }
        proxy
            .write(Message::binary(wire::encode(&ClientMsg::Hello {
                version: PROTOCOL,
                name: "Proxy".into(),
                token: None,
            })))
            .unwrap();
        proxy.flush().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut welcomed = None;
        while Instant::now() < deadline && welcomed.is_none() {
            match proxy.read() {
                Ok(Message::Binary(bytes)) => {
                    if let Some(ServerMsg::Welcome { seat, .. }) = wire::decode::<ServerMsg>(&bytes)
                    {
                        welcomed = seat;
                    }
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(err))
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(err) => panic!("proxy read: {err}"),
            }
        }
        assert_eq!(welcomed, Some(3));
        let _ = ws.close(None);
        let _ = room_ws.close(None);
        let _ = proxy.close(None);
        drop(bridge);
    }
}
