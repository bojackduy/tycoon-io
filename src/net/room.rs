//! The room: the one true game, the seats and who sits in them. Pure logic,
//! driven by the server thread, so it can be tested without sockets.

use std::collections::HashMap;

use crate::data::TOKENS;
use crate::game::{Action, Cash, Event, Game, Phase, Rules, Seat, Settings};

use super::wire::{ClientMsg, PROTOCOL, SeatInfo, SeatState, ServerMsg, clean_name};

/// How long a dropped player's seat waits before a bot plays it.
pub const GRACE_MS: u64 = 180_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum To {
    One(u32),
    All,
}

#[derive(Debug)]
pub struct Out {
    pub to: To,
    pub msg: ServerMsg,
}

struct Owner {
    token: String,
    cid: Option<u32>,
    left_at: u64,
}

/// A room opens empty: everyone who joins gets a seat and names themselves,
/// the host can add bots, and the host starts the game.
pub struct Room {
    settings: Vec<Settings>,
    rules: Rules,
    game: Option<Game>,
    owners: Vec<Option<Owner>>,
    seqs: Vec<u64>,
    host_seat: Option<Seat>,
    /// Connections that said hello, and their seat (`None` watches).
    members: HashMap<u32, Option<Seat>>,
    /// Connections waiting to say hello; true for the host's own.
    pending: HashMap<u32, bool>,
    next_cid: u32,
    bot_due: u64,
}

impl Room {
    pub fn new(rules: Rules) -> Self {
        Self {
            settings: vec![],
            rules,
            game: None,
            owners: vec![],
            seqs: vec![],
            host_seat: None,
            members: HashMap::new(),
            pending: HashMap::new(),
            next_cid: 1,
            bot_due: 0,
        }
    }

    pub fn connect(&mut self, host: bool) -> u32 {
        let cid = self.next_cid;
        self.next_cid += 1;
        self.pending.insert(cid, host);
        cid
    }

    #[cfg(test)]
    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }

    pub fn seats(&self, now: u64) -> Vec<SeatInfo> {
        self.settings
            .iter()
            .enumerate()
            .map(|(seat, config)| SeatInfo {
                name: self
                    .game
                    .as_ref()
                    .map_or(&config.name, |game| &game.players[seat].settings.name)
                    .clone(),
                token: config.token,
                host: Some(seat) == self.host_seat,
                state: match &self.owners[seat] {
                    _ if config.bot => SeatState::Bot,
                    Some(owner) if owner.cid.is_some() => SeatState::Online,
                    Some(owner) if now.saturating_sub(owner.left_at) >= GRACE_MS => SeatState::Bot,
                    Some(_) => SeatState::Away,
                    None => SeatState::Open,
                },
            })
            .collect()
    }

    fn snapshot(&self, to: To, events: Vec<Event>, by: Option<Seat>, roll: bool, now: u64) -> Out {
        let msg = match &self.game {
            Some(game) => ServerMsg::State {
                game: Box::new(clone_game(game)),
                events,
                seats: self.seats(now),
                by,
                roll,
            },
            None => ServerMsg::Lobby {
                seats: self.seats(now),
                rules: self.rules,
            },
        };
        Out { to, msg }
    }

    fn welcome(&self, cid: u32) -> Out {
        let seat = self.members.get(&cid).copied().flatten();
        Out {
            to: To::One(cid),
            msg: ServerMsg::Welcome {
                seat,
                token: seat
                    .and_then(|seat| self.owners[seat].as_ref())
                    .map(|owner| owner.token.clone())
                    .unwrap_or_default(),
                host: seat.is_some() && seat == self.host_seat,
                seq: seat.map_or(0, |seat| self.seqs[seat]),
            },
        }
    }

    pub fn handle(&mut self, cid: u32, msg: ClientMsg, now: u64) -> Vec<Out> {
        match msg {
            ClientMsg::Hello {
                version,
                name,
                token,
            } => self.hello(cid, version, &name, token, now),
            ClientMsg::Start => self.start(cid, now),
            ClientMsg::Act { seq, action } => self.act(cid, seq, action, now),
            ClientMsg::Rename(name) => {
                self.lobby_edit(cid, now, |room, seat| room.rename(seat, &name))
            }
            ClientMsg::Token(forward) => {
                self.lobby_edit(cid, now, |room, seat| room.next_token(seat, forward))
            }
            ClientMsg::AddBot => self.host_edit(cid, now, |room| {
                let used: Vec<String> = room
                    .settings
                    .iter()
                    .map(|config| config.name.clone())
                    .collect();
                let name = crate::data::NAMES
                    .iter()
                    .skip(1)
                    .find(|name| !used.iter().any(|used| used == *name))
                    .copied()
                    .unwrap_or("Bot");
                room.add_seat(name, true);
            }),
            ClientMsg::RemoveBot => self.host_edit(cid, now, |room| {
                if let Some(seat) = room.settings.iter().rposition(|config| config.bot) {
                    room.remove_seat(seat);
                }
            }),
        }
    }

    /// A change a seated player makes to their own seat before the game.
    fn lobby_edit(&mut self, cid: u32, now: u64, edit: impl FnOnce(&mut Self, Seat)) -> Vec<Out> {
        match self.members.get(&cid).copied().flatten() {
            Some(seat) if self.game.is_none() => {
                edit(self, seat);
                vec![self.snapshot(To::All, vec![], None, false, now)]
            }
            _ => vec![],
        }
    }

    /// A change only the host may make before the game; seats may move.
    fn host_edit(&mut self, cid: u32, now: u64, edit: impl FnOnce(&mut Self)) -> Vec<Out> {
        if self.game.is_some() || !self.is_host(cid) {
            return vec![];
        }
        let before: Vec<_> = self
            .members
            .iter()
            .map(|(&cid, &seat)| (cid, seat))
            .collect();
        edit(self);
        self.lobby_outs(before, now)
    }

    /// The new lobby for everyone, plus a fresh welcome for anyone whose seat number moved.
    fn lobby_outs(&self, before: Vec<(u32, Option<Seat>)>, now: u64) -> Vec<Out> {
        let mut outs: Vec<Out> = before
            .into_iter()
            .filter(|(cid, seat)| self.members.get(cid).is_some_and(|now| now != seat))
            .map(|(cid, _)| self.welcome(cid))
            .collect();
        outs.push(self.snapshot(To::All, vec![], None, false, now));
        outs
    }

    fn is_host(&self, cid: u32) -> bool {
        let seat = self.members.get(&cid).copied().flatten();
        seat.is_some()
            && seat == self.host_seat
            && seat
                .and_then(|seat| self.owners[seat].as_ref())
                .is_some_and(|owner| owner.cid == Some(cid))
    }

    fn add_seat(&mut self, name: &str, bot: bool) -> Option<Seat> {
        if self.settings.len() >= TOKENS.len() {
            return None;
        }
        let token = (0..TOKENS.len())
            .find(|token| !self.settings.iter().any(|config| config.token == *token))
            .unwrap_or(0);
        self.settings.push(Settings {
            name: String::new(),
            bot,
            token,
        });
        self.owners.push(None);
        self.seqs.push(0);
        let seat = self.settings.len() - 1;
        self.rename(seat, name);
        Some(seat)
    }

    /// Takes a seat out of the lobby; the seats after it move up one.
    fn remove_seat(&mut self, seat: Seat) {
        self.settings.remove(seat);
        self.owners.remove(seat);
        self.seqs.remove(seat);
        let shift = |s: &mut Option<Seat>| match s {
            Some(x) if *x == seat => *s = None,
            Some(x) if *x > seat => *x -= 1,
            _ => {}
        };
        shift(&mut self.host_seat);
        for member in self.members.values_mut() {
            shift(member);
        }
    }

    fn next_token(&mut self, seat: Seat, forward: bool) {
        let count = TOKENS.len();
        let mut token = self.settings[seat].token;
        for _ in 0..count {
            token = if forward {
                (token + 1) % count
            } else {
                (token + count - 1) % count
            };
            if !self.settings.iter().any(|config| config.token == token) {
                self.settings[seat].token = token;
                return;
            }
        }
    }

    fn hello(
        &mut self,
        cid: u32,
        version: u32,
        name: &str,
        token: Option<String>,
        now: u64,
    ) -> Vec<Out> {
        let Some(host) = self.pending.remove(&cid) else {
            return vec![];
        };
        if version != PROTOCOL {
            return vec![Out {
                to: To::One(cid),
                msg: ServerMsg::Notice {
                    text: tr!(
                        "Phòng này dùng phiên bản khác. Hãy cập nhật cả hai bên.",
                        "This room runs another version. Update both games."
                    )
                    .into(),
                },
            }];
        }
        // Taking a seat back with its token (or the host's own seat), else a new seat.
        let returning = token.as_deref().and_then(|token| {
            self.owners
                .iter()
                .position(|owner| owner.as_ref().is_some_and(|owner| owner.token == token))
        });
        let seat = match (host, returning) {
            (true, _) if self.host_seat.is_some() => self.host_seat,
            (_, Some(seat)) => Some(seat),
            _ if self.game.is_none() => self.add_seat(name, false),
            _ => None,
        };
        if host && self.host_seat.is_none() {
            self.host_seat = seat;
        }
        if let Some(seat) = seat {
            // A second window with the same seat takes over; the old one only watches.
            if let Some(old) = self.owners[seat].as_ref().and_then(|owner| owner.cid) {
                self.members.insert(old, None);
            }
            let token = self.owners[seat]
                .as_ref()
                .map(|owner| owner.token.clone())
                .unwrap_or_else(|| format!("{:032x}", rand::random::<u128>()));
            self.owners[seat] = Some(Owner {
                token,
                cid: Some(cid),
                left_at: 0,
            });
        }
        self.members.insert(cid, seat);
        vec![
            self.welcome(cid),
            self.snapshot(To::All, vec![], None, false, now),
        ]
    }

    fn rename(&mut self, seat: Seat, name: &str) {
        let base = match clean_name(name) {
            name if name.is_empty() => format!("Player {}", seat + 1),
            name => name,
        };
        let taken = |room: &Self, name: &str| {
            room.settings
                .iter()
                .enumerate()
                .any(|(other, config)| other != seat && config.name == name)
        };
        let mut name = base.clone();
        let mut n = 2;
        while taken(self, &name) {
            let suffix = format!(" {n}");
            name = base
                .chars()
                .take(crate::game::NAME_LIMIT - suffix.len())
                .collect::<String>()
                + &suffix;
            n += 1;
        }
        self.settings[seat].name = name;
    }

    fn start(&mut self, cid: u32, now: u64) -> Vec<Out> {
        if !self.is_host(cid) || self.game.is_some() || self.settings.len() < 2 {
            return vec![];
        }
        // Anyone who dropped out of the lobby without leaving is played by a bot.
        for seat in 0..self.settings.len() {
            if self.owners[seat].is_none() {
                self.settings[seat].bot = true;
            }
        }
        self.game = Some(Game::with_rules(self.settings.clone(), self.rules));
        self.bot_due = now + 1500;
        vec![self.snapshot(To::All, vec![], None, false, now)]
    }

    fn act(&mut self, cid: u32, seq: u64, action: Action, now: u64) -> Vec<Out> {
        let Some(Some(seat)) = self.members.get(&cid).copied() else {
            return vec![];
        };
        let Some(game) = self.game.as_mut() else {
            return vec![];
        };
        if seq <= self.seqs[seat] {
            // Already done (a double click or a resend): just confirm the state.
            return vec![self.snapshot(To::One(cid), vec![], None, false, now)];
        }
        let allowed = match &action {
            Action::Manage { player, .. } => *player == seat,
            Action::Offer(deal) => deal.a == seat,
            _ => game.actor() == seat,
        };
        let reject = |reason: &str| {
            vec![Out {
                to: To::One(cid),
                msg: ServerMsg::Reject {
                    seq,
                    reason: reason.to_owned(),
                },
            }]
        };
        if !allowed {
            return reject(tr!("Chưa tới lượt bạn.", "It isn't your turn."));
        }
        let roll = matches!(action, Action::Start | Action::Roll | Action::Utility);
        let before: Vec<_> = game.players.iter().map(|p| p.pos).collect();
        match game.dispatch(action, roll_dice) {
            Ok(()) => {
                self.seqs[seat] = seq;
                let events = std::mem::take(&mut game.events);
                self.bot_due = now + pace(&before, game, &events, roll);
                vec![self.snapshot(To::All, events, Some(seat), roll, now)]
            }
            Err(reason) => reject(reason),
        }
    }

    pub fn leave(&mut self, cid: u32, now: u64) -> Vec<Out> {
        self.pending.remove(&cid);
        let Some(seat) = self.members.remove(&cid) else {
            return vec![];
        };
        if let Some(seat) = seat
            && self.owners[seat]
                .as_ref()
                .is_some_and(|owner| owner.cid == Some(cid))
        {
            if self.game.is_none() && Some(seat) != self.host_seat {
                // Leaving the lobby gives the seat up; the seats after it move up.
                let before: Vec<_> = self
                    .members
                    .iter()
                    .map(|(&cid, &seat)| (cid, seat))
                    .collect();
                self.remove_seat(seat);
                return self.lobby_outs(before, now);
            } else if let Some(owner) = self.owners[seat].as_mut() {
                owner.cid = None;
                owner.left_at = now;
            }
        }
        vec![self.snapshot(To::All, vec![], None, false, now)]
    }

    /// Plays bot seats and seats whose player has been away too long.
    pub fn tick(&mut self, now: u64) -> Vec<Out> {
        let Some(game) = self.game.as_ref() else {
            return vec![];
        };
        if now < self.bot_due || matches!(game.phase, Phase::Won(_) | Phase::Opening) {
            return vec![];
        }
        let actor = game.actor();
        let robot = self.settings[actor].bot
            || self.owners[actor].as_ref().is_some_and(|owner| {
                owner.cid.is_none() && now.saturating_sub(owner.left_at) >= GRACE_MS
            });
        if !robot {
            return vec![];
        }
        let game = self.game.as_mut().unwrap();
        let Some(action) = game.bot_action() else {
            return vec![];
        };
        let roll = matches!(action, Action::Roll | Action::Utility);
        let before: Vec<_> = game.players.iter().map(|p| p.pos).collect();
        if game.dispatch(action, roll_dice).is_err() {
            self.bot_due = now + 1000;
            return vec![];
        }
        let events = std::mem::take(&mut game.events);
        self.bot_due = now + pace(&before, game, &events, roll);
        vec![self.snapshot(To::All, events, Some(actor), roll, now)]
    }
}

fn roll_dice() -> [u8; 2] {
    std::array::from_fn(|_| rand::random_range(1..=6))
}

/// How long the room waits before a bot's next move, so every screen can play
/// the dice, the walk and the pop-ups first.
fn pace(before: &[usize], game: &Game, events: &[Event], roll: bool) -> u64 {
    let hops = before
        .iter()
        .zip(&game.players)
        .map(|(&from, player)| {
            (player.pos + crate::data::BOARD_LEN - from) % crate::data::BOARD_LEN
        })
        .max()
        .unwrap_or(0) as u64;
    let mut ms = 700 + if roll { 1500 } else { 0 } + hops.min(12) * 260;
    for event in events {
        ms += match event {
            Event::Card { .. } => 2600,
            Event::Cash {
                kind: Cash::Bank | Cash::Trade,
                ..
            } => 0,
            Event::Won(_) => 4000,
            _ => 1300,
        };
    }
    ms.min(12_000)
}

/// `Game` has no `Clone` (it never needs one locally); the room copies it for sending.
fn clone_game(game: &Game) -> Game {
    super::wire::decode(&super::wire::encode(game)).expect("a game survives its own encoding")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(room: &mut Room, host: bool, name: &str, token: Option<String>) -> (u32, Vec<Out>) {
        let cid = room.connect(host);
        let outs = room.handle(
            cid,
            ClientMsg::Hello {
                version: PROTOCOL,
                name: name.into(),
                token,
            },
            0,
        );
        (cid, outs)
    }

    fn welcome(outs: &[Out]) -> (Option<Seat>, String) {
        match &outs[0].msg {
            ServerMsg::Welcome { seat, token, .. } => (*seat, token.clone()),
            other => panic!("{other:?}"),
        }
    }

    /// A host, one guest and a bot, started.
    fn started() -> (Room, u32, u32, String) {
        let mut room = Room::new(Rules::default());
        let (host, _) = hello(&mut room, true, "Host", None);
        let (guest, outs) = hello(&mut room, false, "Guest", None);
        let (_, token) = welcome(&outs);
        room.handle(host, ClientMsg::AddBot, 0);
        room.handle(host, ClientMsg::Start, 0);
        (room, host, guest, token)
    }

    #[test]
    fn a_room_opens_empty_and_everyone_who_joins_gets_a_seat() {
        let mut room = Room::new(Rules::default());
        let (host, outs) = hello(&mut room, true, "Duy", None);
        assert_eq!(welcome(&outs).0, Some(0));
        assert!(
            room.handle(host, ClientMsg::Start, 0).is_empty(),
            "one player cannot start"
        );
        let (guest, outs) = hello(&mut room, false, "Duy", None);
        assert_eq!(welcome(&outs).0, Some(1));
        let seats = room.seats(0);
        assert_eq!(
            (seats[0].name.as_str(), seats[1].name.as_str()),
            ("Duy", "Duy 2")
        );
        assert!(seats[0].host && !seats[1].host);
        assert_ne!(seats[0].token, seats[1].token);
        // Guests name themselves and pick their token; only the host adds bots or starts.
        room.handle(guest, ClientMsg::Rename("Linh".into()), 0);
        let token = room.seats(0)[1].token;
        room.handle(guest, ClientMsg::Token(true), 0);
        assert_eq!(room.seats(0)[1].name, "Linh");
        assert_ne!(room.seats(0)[1].token, token);
        assert!(room.handle(guest, ClientMsg::AddBot, 0).is_empty());
        assert!(room.handle(guest, ClientMsg::Start, 0).is_empty());
        room.handle(host, ClientMsg::AddBot, 0);
        assert_eq!(room.seats(0)[2].state, SeatState::Bot);
        room.handle(host, ClientMsg::RemoveBot, 0);
        assert_eq!(room.seats(0).len(), 2);
        let outs = room.handle(host, ClientMsg::Start, 0);
        assert!(matches!(outs[0].msg, ServerMsg::State { .. }));
        assert_eq!(room.game().unwrap().players[1].name(), "Linh");
        // Late arrivals watch.
        let (_, outs) = hello(&mut room, false, "Eve", None);
        assert_eq!(welcome(&outs).0, None);
    }

    #[test]
    fn leaving_the_lobby_frees_the_seat_and_moves_the_others_up() {
        let mut room = Room::new(Rules::default());
        let (_host, _) = hello(&mut room, true, "Host", None);
        let (first, _) = hello(&mut room, false, "A", None);
        let (second, _) = hello(&mut room, false, "B", None);
        let outs = room.leave(first, 0);
        assert_eq!(room.seats(0).len(), 2);
        assert_eq!(room.seats(0)[1].name, "B");
        // B moved from seat 2 to seat 1 and is told so.
        assert!(outs.iter().any(|out| out.to == To::One(second)
            && matches!(out.msg, ServerMsg::Welcome { seat: Some(1), .. })));
        assert_eq!(room.members[&second], Some(1));
    }

    #[test]
    fn only_the_actor_acts_and_a_repeated_action_counts_once() {
        let (mut room, host, guest, _) = started();
        let outs = room.handle(
            guest,
            ClientMsg::Act {
                seq: 1,
                action: Action::Start,
            },
            0,
        );
        assert!(matches!(outs[0].msg, ServerMsg::Reject { .. }));
        room.handle(
            host,
            ClientMsg::Act {
                seq: 1,
                action: Action::Start,
            },
            0,
        );
        assert_ne!(room.game().unwrap().phase, Phase::Opening);
        let history = room.game().unwrap().history.len();
        let outs = room.handle(
            host,
            ClientMsg::Act {
                seq: 1,
                action: Action::Start,
            },
            0,
        );
        assert!(matches!(outs[0], Out { to: To::One(_), .. }));
        assert_eq!(room.game().unwrap().history.len(), history);
        // The lobby is closed once the game runs.
        room.handle(guest, ClientMsg::Rename("Late".into()), 0);
        assert_eq!(room.game().unwrap().players[1].name(), "Guest");
    }

    #[test]
    fn a_dropped_player_gets_the_seat_back_and_a_bot_covers_after_the_grace() {
        let (mut room, _host, guest, token) = started();
        room.leave(guest, 10);
        assert_eq!(room.seats(10)[1].state, SeatState::Away);
        let (_, outs) = hello(&mut room, false, "Someone", Some(token));
        assert_eq!(welcome(&outs).0, Some(1));
        assert_eq!(room.seats(20)[1].state, SeatState::Online);
        assert_eq!(room.game().unwrap().players[1].name(), "Guest");

        let cid = room
            .members
            .iter()
            .find(|(_, seat)| **seat == Some(1))
            .map(|(cid, _)| *cid)
            .unwrap();
        let game = room.game.as_mut().unwrap();
        game.turn = 1;
        game.phase = Phase::Roll;
        room.leave(cid, 100);
        assert!(room.tick(100 + GRACE_MS - 1).is_empty());
        let outs = room.tick(100 + GRACE_MS);
        assert!(matches!(
            outs[0].msg,
            ServerMsg::State {
                by: Some(1),
                roll: true,
                ..
            }
        ));
    }

    #[test]
    fn bots_wait_for_the_screens_to_catch_up() {
        let (mut room, ..) = started();
        let game = room.game.as_mut().unwrap();
        game.turn = 2;
        game.phase = Phase::Roll;
        assert!(room.tick(1000).is_empty(), "the start leaves a breath");
        assert!(!room.tick(2000).is_empty());
        assert!(room.tick(2001).is_empty());
        assert!(room.bot_due >= 2000 + 1800);
    }
}
