mod browser;

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::game::{Game, Rules};

const VERSION: u8 = 1;
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Deserialize)]
struct Save {
    version: u8,
    game: Game,
    /// The interface language chosen with this game; older saves have none.
    #[serde(default)]
    lang: Option<String>,
}

/// Player preferences kept beside the game: sound, motion and the table
/// rules used for the next new game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub sound: bool,
    pub volume: u8,
    pub motion: bool,
    pub rules: Rules,
    /// The name used in online rooms, and the last room joined with the seat
    /// token it gave us.
    pub name: String,
    pub address: String,
    pub token: String,
    /// Which defaults `rules` was saved with (see `load_prefs`). Missing in
    /// older saves, which therefore read as 0.
    #[serde(default)]
    pub rules_version: u8,
}

/// Raised when a default table rule changes, so saved preferences follow.
/// (Version 1 briefly existed under another field name; it carried no change.)
const RULES_VERSION: u8 = 2;

impl Default for Prefs {
    fn default() -> Self {
        Self {
            sound: true,
            volume: 70,
            motion: true,
            rules: Rules::default(),
            name: String::new(),
            address: String::new(),
            token: String::new(),
            rules_version: RULES_VERSION,
        }
    }
}

/// Reads the preferences from a save, or the defaults when there are none.
/// The flag is true when the save predates the current default rules.
pub fn load_prefs(path: &Path) -> (Prefs, bool) {
    #[derive(Deserialize)]
    struct Only {
        #[serde(default)]
        prefs: Prefs,
    }
    let Some(mut prefs) = open(path)
        .ok()
        .flatten()
        .and_then(|file| serde_json::from_reader::<_, Only>(BufReader::new(file)).ok())
        .map(|only| only.prefs)
    else {
        return (Prefs::default(), false);
    };
    let outdated = prefs.rules_version < RULES_VERSION;
    if outdated {
        // Building from anywhere with a full set used to be on by default; the
        // table now builds only on the square you land on.
        prefs.rules.set_build = false;
        prefs.rules.land_upgrade = true;
    }
    prefs.rules_version = RULES_VERSION;
    (prefs, outdated)
}

/// A game saved under the old defaults stops building from anywhere too.
/// Imported browser games keep the classic rules they were played with.
pub fn update_rules(game: &mut Game) {
    if game.rules.land_upgrade {
        game.rules.set_build = false;
    }
}

pub fn claim(path: &Path) -> io::Result<File> {
    // Keep the lock on a separate inode from the snapshot that gets replaced.
    let mut lock_path = path.as_os_str().to_owned();
    lock_path.push(".lock");
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    lock.try_lock().map_err(io::Error::from)?;
    Ok(lock)
}

pub fn load(path: &Path) -> io::Result<Option<Game>> {
    let Some(file) = open(path)? else {
        return Ok(None);
    };
    let Save {
        version,
        game,
        lang,
    } = serde_json::from_reader(BufReader::new(file))?;
    if let Some(lang) = lang {
        crate::lang::set_en(lang != "vi");
    }
    if version != VERSION || !game.is_valid() {
        return Err(invalid(tr!(
            "Trạng thái hoặc phiên bản bản lưu không hợp lệ.",
            "The save's state or version is invalid."
        )));
    }
    Ok(Some(game))
}

pub fn import_browser(source: &Path, destination: &Path) -> io::Result<()> {
    let file = open(source)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            tr!("Không tìm thấy bản lưu web.", "Browser save not found."),
        )
    })?;
    let game = browser::decode(BufReader::new(file))?;
    stage(destination, &game, &Prefs::default())?.persist_noclobber(destination)?;
    Ok(())
}

fn open(path: &Path) -> io::Result<Option<File>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(invalid(tr!(
            "Bản lưu phải là tệp JSON nhỏ hơn 256 KiB.",
            "The save must be a JSON file under 256 KiB."
        )));
    }
    File::open(path).map(Some)
}

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub fn write(path: &Path, game: &Game, prefs: &Prefs) -> io::Result<()> {
    stage(path, game, prefs)?.persist(path)?;
    Ok(())
}

fn stage(path: &Path, game: &Game, prefs: &Prefs) -> io::Result<NamedTempFile> {
    #[derive(Serialize)]
    struct Snapshot<'a> {
        version: u8,
        game: &'a Game,
        lang: &'static str,
        prefs: &'a Prefs,
    }
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut staged = NamedTempFile::new_in(parent)?;
    serde_json::to_writer(
        &mut staged,
        &Snapshot {
            version: VERSION,
            game,
            lang: crate::lang::code(),
            prefs,
        },
    )?;
    staged.flush()?;
    staged.as_file().sync_all()?;
    Ok(staged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Action, Phase, default_settings};

    #[test]
    fn only_one_session_can_write_a_save_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("monopoly.save.json");
        let first = claim(&path).unwrap();
        assert_eq!(claim(&path).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        drop(first);
        assert!(claim(&path).is_ok());
    }

    #[test]
    fn resumes_mid_move_and_preserves_an_unreadable_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("monopoly.save.json");
        assert_eq!(load(&path).unwrap(), None);
        let mut game = Game::new(default_settings().into_iter().take(2).collect());
        game.phase = Phase::Roll;
        game.players[0].pos = 39;
        game.dispatch(Action::Roll, || [2, 3]).unwrap();
        game.dispatch(Action::Step, || unreachable!()).unwrap();
        write(&path, &game, &Prefs::default()).unwrap();
        let mut resumed = load(&path).unwrap().unwrap();
        game.events.clear(); // pop-up events are not saved
        assert_eq!(resumed, game);
        resumed.dispatch(Action::Walk, || unreachable!()).unwrap();
        assert_eq!(resumed.players[0].pos, 4);
        assert_eq!(resumed.players[0].cash, 1500);

        let mut invalid = fs::read_to_string(&path).unwrap();
        invalid = invalid.replace(r#""turn":0"#, r#""turn":100"#);
        fs::write(&path, &invalid).unwrap();
        assert!(load(&path).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), invalid);
    }

    #[test]
    fn old_saves_stop_building_from_anywhere() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("monopoly.save.json");
        let mut game = Game::new(default_settings().into_iter().take(2).collect());
        game.rules.set_build = true;
        let mut old = Prefs::default();
        old.rules.set_build = true;
        write(&path, &game, &old).unwrap();
        // A save written before the change: no `rules_version`, like the real file.
        let mut json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        json["prefs"]
            .as_object_mut()
            .unwrap()
            .remove("rules_version");
        json["prefs"]["rules_rev"] = 1.into();
        fs::write(&path, json.to_string()).unwrap();
        let (prefs, outdated) = load_prefs(&path);
        assert!(outdated && !prefs.rules.set_build && prefs.rules.land_upgrade);
        let mut loaded = load(&path).unwrap().unwrap();
        update_rules(&mut loaded);
        assert!(!loaded.rules.set_build && loaded.is_valid());
        // Saved again with the new version, a later choice is kept.
        let mut chosen = prefs;
        chosen.rules.set_build = true;
        write(&path, &loaded, &chosen).unwrap();
        let (prefs, outdated) = load_prefs(&path);
        assert!(!outdated && prefs.rules.set_build);
        // Classic imports keep building on full sets.
        let mut classic = Game::with_rules(
            default_settings().into_iter().take(2).collect(),
            Rules::classic(),
        );
        update_rules(&mut classic);
        assert!(classic.rules.set_build);
    }
}
