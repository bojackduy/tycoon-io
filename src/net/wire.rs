//! Messages between a room and its players: binary WebSocket frames, encoded
//! with bincode. A full game state is a few kilobytes, so the room simply
//! sends the whole state after every change; nothing can drift.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::game::{Action, Event, Game, NAME_LIMIT, Rules, Seat};

/// Bumped whenever a message changes shape; rooms refuse other versions.
pub const PROTOCOL: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeatState {
    /// Waiting for someone to join.
    Open,
    /// A person is connected.
    Online,
    /// The person dropped; the seat is kept for them (a bot plays after a while).
    Away,
    Bot,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatInfo {
    pub name: String,
    pub token: usize,
    pub state: SeatState,
    pub host: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMsg {
    Hello {
        version: u32,
        name: String,
        /// Given by `Welcome`; sent again to take the same seat back.
        token: Option<String>,
    },
    /// `seq` grows with every action a player sends; a repeat is ignored, so
    /// a double click or a resend after a dropped connection counts once.
    Act {
        seq: u64,
        action: Action,
    },
    /// The host starts the game from the lobby.
    Start,
    /// In the lobby: a player renames themselves, or picks the next free
    /// token (`true`) or the previous one.
    Rename(String),
    Token(bool),
    /// In the lobby, the host adds a bot seat or removes the last one.
    AddBot,
    RemoveBot,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome {
        seat: Option<Seat>,
        token: String,
        host: bool,
        /// The last action number the room took from this seat.
        seq: u64,
    },
    Lobby {
        seats: Vec<SeatInfo>,
        rules: Rules,
    },
    State {
        game: Box<Game>,
        events: Vec<Event>,
        seats: Vec<SeatInfo>,
        /// Who acted, and whether that action rolled dice.
        by: Option<Seat>,
        roll: bool,
    },
    Reject {
        seq: u64,
        reason: String,
    },
    Notice {
        text: String,
    },
}

fn config() -> impl bincode::config::Config {
    bincode::config::standard().with_limit::<{ 1 << 20 }>()
}

pub fn encode<T: Serialize>(msg: &T) -> Vec<u8> {
    bincode::serde::encode_to_vec(msg, config()).unwrap_or_default()
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    bincode::serde::decode_from_slice(bytes, config())
        .ok()
        .map(|(value, _)| value)
}

/// A display name that is safe to show: printable, trimmed and short.
pub fn clean_name(raw: &str) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control())
        .take(NAME_LIMIT)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Deal, default_settings};

    #[test]
    fn messages_round_trip_including_a_whole_game() {
        let mut game = Game::new(default_settings().into_iter().take(3).collect());
        game.phase = crate::game::Phase::Roll;
        game.dispatch(Action::Roll, || [3, 4]).unwrap();
        let events = std::mem::take(&mut game.events);
        let msg = ServerMsg::State {
            game: Box::new(game),
            events,
            seats: vec![],
            by: Some(0),
            roll: true,
        };
        let bytes = encode(&msg);
        assert!(bytes.len() < 8 * 1024, "{} bytes", bytes.len());
        assert_eq!(decode::<ServerMsg>(&bytes), Some(msg));
        let act = ClientMsg::Act {
            seq: 7,
            action: Action::Offer(Deal::new(0, 1)),
        };
        assert_eq!(decode::<ClientMsg>(&encode(&act)), Some(act));
        assert_eq!(decode::<ClientMsg>(b"\xff\xff garbage"), None);
    }
}
