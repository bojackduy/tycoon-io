//! The interface's side of online play: joining or hosting a room, sending
//! actions and showing the room's state as it arrives.

use std::time::{Duration, Instant};

use crate::game::{Action, Event, Game, Rules, Seat};
use crate::net::client::{NetClient, NetEvent};
use crate::net::server::{DEFAULT_PORT, RoomServer, lan_address};
use crate::net::url::{Endpoint, parse_endpoint};
#[cfg(test)]
use crate::net::wire::SeatState;
use crate::net::wire::{ClientMsg, PROTOCOL, SeatInfo, ServerMsg};

use super::{App, Modal, Rolling};

const RETRY: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Connecting,
    Connected,
    Closed(String),
}

pub struct Online {
    client: NetClient,
    endpoint: Endpoint,
    /// The room, when this window hosts it. Dropping it closes the room.
    pub server: Option<RoomServer>,
    /// Addresses to share with the other players.
    pub share: Vec<String>,
    pub link: Link,
    pub seat: Option<Seat>,
    pub host: bool,
    token: Option<String>,
    name: String,
    pub seats: Vec<SeatInfo>,
    pub rules: Rules,
    pub started: bool,
    seq: u64,
    /// A state that arrives with someone else's dice waits for the roll animation.
    pending: Option<(Game, Vec<Event>)>,
    retry_at: Option<Instant>,
}

impl Online {
    fn new(endpoint: Endpoint, name: String, server: Option<RoomServer>) -> Self {
        Self {
            client: NetClient::connect(endpoint.clone()),
            endpoint,
            share: vec![],
            server,
            link: Link::Connecting,
            seat: None,
            host: false,
            token: None,
            name,
            seats: vec![],
            rules: Rules::default(),
            started: false,
            seq: 0,
            pending: None,
            retry_at: None,
        }
    }

    #[cfg(test)]
    pub fn seat_state(&self, seat: Seat) -> Option<&SeatState> {
        self.seats.get(seat).map(|info| &info.state)
    }
}

impl App {
    /// Opens a room on this machine. Players take seats as they join.
    pub fn host_online(&mut self, rules: Rules) {
        let name = self.player_name();
        let guest =
            std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("tycoon-io"));
        match RoomServer::start(rules, DEFAULT_PORT, guest) {
            Ok(server) => {
                let endpoint = parse_endpoint(&server.host_url()).expect("a local room address");
                let port = server.port;
                let mut online = Online::new(endpoint, name, Some(server));
                if let Some(ip) = lan_address() {
                    online.share.push(format!("{ip}:{port}"));
                }
                online.share.push(format!("localhost:{port}"));
                self.go_online(online);
            }
            Err(err) => {
                self.message = Some(tr!(
                    format!("Không mở được phòng: {err}"),
                    format!("Could not open a room: {err}")
                ))
            }
        }
    }

    /// Joins a room by the address another player shared.
    pub fn join_online(&mut self, address: &str) -> Result<(), String> {
        let endpoint = parse_endpoint(address)?;
        // The same room again: ask for the seat we had.
        let token = (self.prefs.address == address.trim() && !self.prefs.token.is_empty())
            .then(|| self.prefs.token.clone());
        if self.prefs.address != address.trim() {
            self.prefs.address = address.trim().to_owned();
            self.prefs.token.clear();
        }
        let name = self.player_name();
        let mut online = Online::new(endpoint, name, None);
        online.token = token;
        online.share.push(address.trim().to_owned());
        self.go_online(online);
        Ok(())
    }

    /// The name this window joins rooms with: the last one used online, else
    /// the first person in the local game.
    fn player_name(&self) -> String {
        if !self.prefs.name.is_empty() {
            return self.prefs.name.clone();
        }
        self.offline
            .as_ref()
            .unwrap_or(&self.game)
            .players
            .iter()
            .find(|player| !player.settings.bot)
            .map_or_else(|| "Player".to_owned(), |player| player.name().to_owned())
    }

    /// Lobby requests: rename yourself, change token, and (host) add or remove bots.
    pub fn lobby_send(&mut self, msg: ClientMsg) {
        if let ClientMsg::Rename(name) = &msg {
            self.prefs.name = name.trim().to_owned();
            if let Some(net) = self.net.as_mut() {
                net.name = name.trim().to_owned();
            }
            self.save();
        }
        if let Some(net) = &self.net
            && !net.started
            && net.link == Link::Connected
        {
            net.client.send(&msg);
        }
    }

    /// This window's seat in the lobby, if it has one.
    pub fn lobby_seat(&self) -> Option<&SeatInfo> {
        let net = self.net.as_ref()?;
        net.seats.get(net.seat?)
    }

    fn go_online(&mut self, online: Online) {
        if self.offline.is_none() {
            let placeholder = Game::new(
                crate::game::default_settings()
                    .into_iter()
                    .take(2)
                    .collect(),
            );
            self.offline = Some(std::mem::replace(&mut self.game, placeholder));
        }
        self.net = Some(online);
        self.title = None;
        self.modals.clear();
        self.modals.push(Modal::Lobby);
        self.fx = super::fx::Fx::new(&self.game);
        self.fx.online_seat = Some(None);
        self.save();
    }

    /// Leaves the room (closing it, for the host) and returns to the local game.
    pub fn leave_online(&mut self) {
        self.net = None;
        self.rolling = None;
        if let Some(game) = self.offline.take() {
            self.game = game;
        }
        self.fx = super::fx::Fx::new(&self.game);
        self.modals.clear();
        self.tile = self.game.players[self.game.actor()].pos;
        self.save();
    }

    /// Sends an action to the room instead of playing it here.
    pub(super) fn send_action(&mut self, action: Action) {
        let Some(net) = self.net.as_mut() else {
            return;
        };
        if net.link != Link::Connected || !net.started {
            self.message = Some(
                tr!(
                    "Đang chờ kết nối lại với phòng…",
                    "Waiting to reconnect to the room…"
                )
                .into(),
            );
            return;
        }
        net.seq += 1;
        net.client.send(&ClientMsg::Act {
            seq: net.seq,
            action,
        });
    }

    pub fn start_room(&mut self) {
        if let Some(net) = &self.net
            && net.host
            && !net.started
        {
            net.client.send(&ClientMsg::Start);
        }
    }

    /// Handles whatever arrived from the room since the last frame; true if anything did.
    pub fn poll_net(&mut self) -> bool {
        let mut busy = false;
        loop {
            let Some(net) = self.net.as_mut() else {
                return busy;
            };
            if let Some(at) = net.retry_at
                && Instant::now() >= at
            {
                net.retry_at = None;
                net.client = NetClient::connect(net.endpoint.clone());
                net.link = Link::Connecting;
            }
            let Some(event) = net.client.try_recv() else {
                return busy;
            };
            busy = true;
            match event {
                NetEvent::Connected => {
                    net.link = Link::Connected;
                    net.client.send(&ClientMsg::Hello {
                        version: PROTOCOL,
                        name: net.name.clone(),
                        token: net.token.clone(),
                    });
                }
                NetEvent::Closed(reason) => {
                    // Keep trying: the seat is held for a few minutes.
                    net.link = Link::Closed(reason);
                    net.retry_at = Some(Instant::now() + RETRY);
                }
                NetEvent::Msg(msg) => self.on_server(msg),
            }
        }
    }

    fn on_server(&mut self, msg: ServerMsg) {
        let Some(net) = self.net.as_mut() else {
            return;
        };
        match msg {
            ServerMsg::Welcome {
                seat,
                token,
                host,
                seq,
            } => {
                net.seat = seat;
                net.host = host;
                if !token.is_empty() {
                    net.token = Some(token);
                }
                net.seq = net.seq.max(seq);
                let keep = (!host && seat.is_some())
                    .then(|| net.token.clone())
                    .flatten();
                self.fx.online_seat = Some(seat);
                if let Some(token) = keep {
                    self.prefs.token = token;
                    self.save();
                }
            }
            ServerMsg::Lobby { seats, rules } => {
                net.seats = seats;
                net.rules = rules;
            }
            ServerMsg::State {
                game,
                events,
                seats,
                by,
                roll,
            } => {
                net.seats = seats;
                let first = !net.started;
                net.started = true;
                if first {
                    self.modals.retain(|modal| !matches!(modal, Modal::Lobby));
                    self.fx = super::fx::Fx::new(&game);
                    self.fx.online_seat = Some(net.seat);
                    self.game = *game;
                    self.tile = self.game.players[self.game.actor()].pos;
                    return;
                }
                let theirs = by.is_some() && by != net.seat;
                if roll && theirs && self.motion && self.rolling.is_none() {
                    net.pending = Some((*game, events));
                    self.rolling = Some(Rolling {
                        action: None,
                        started: Instant::now(),
                    });
                    self.sound(crate::audio::Cue::Dice);
                } else {
                    if let Some((older, _)) = net.pending.take() {
                        drop(older);
                    }
                    self.install(*game, events);
                }
            }
            ServerMsg::Reject { reason, .. } => self.message = Some(reason),
            ServerMsg::Notice { text } => {
                net.link = Link::Closed(text.clone());
                net.retry_at = None;
                self.message = Some(text);
            }
        }
    }

    /// The pending state behind a finished roll animation, if any.
    pub(super) fn release_pending(&mut self) {
        if let Some((game, events)) = self.net.as_mut().and_then(|net| net.pending.take()) {
            self.install(game, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Audio;
    use crate::game::default_settings;
    use crate::save::Prefs;

    fn wait_for(app: &mut App, done: impl Fn(&App) -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            app.poll_net();
            if done(app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out");
    }

    #[test]
    fn a_host_and_a_guest_play_through_a_real_socket() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = || Game::new(default_settings().into_iter().take(2).collect());
        let mut host = App::with_audio(
            fresh(),
            dir.path().join("h.json"),
            Audio::new(true),
            Prefs::default(),
        );
        let mut guest = App::with_audio(
            fresh(),
            dir.path().join("g.json"),
            Audio::new(true),
            Prefs::default(),
        );
        host.motion = false;
        guest.motion = false;
        host.prefs.name = "Host".into();
        host.host_online(Rules::default());
        wait_for(&mut host, |app| app.net.as_ref().unwrap().seat == Some(0));
        let port = host.net.as_ref().unwrap().server.as_ref().unwrap().port;
        guest.join_online(&format!("127.0.0.1:{port}")).unwrap();
        wait_for(&mut guest, |app| app.net.as_ref().unwrap().seat == Some(1));
        wait_for(&mut host, |app| {
            app.net.as_ref().unwrap().seat_state(1) == Some(&SeatState::Online)
        });
        // The guest names themselves; the host adds a bot, then starts.
        guest.lobby_send(ClientMsg::Rename("Linh".into()));
        wait_for(&mut host, |app| {
            app.net
                .as_ref()
                .unwrap()
                .seats
                .get(1)
                .is_some_and(|seat| seat.name == "Linh")
        });
        host.lobby_send(ClientMsg::AddBot);
        wait_for(&mut guest, |app| app.net.as_ref().unwrap().seats.len() == 3);
        host.start_room();
        wait_for(&mut guest, |app| app.net.as_ref().unwrap().started);
        wait_for(&mut host, |app| app.net.as_ref().unwrap().started);
        // The guest may not act for the host; the host's opening roll reaches both.
        guest.send_action(Action::Start);
        wait_for(&mut guest, |app| app.message.is_some());
        host.send_action(Action::Start);
        wait_for(&mut guest, |app| {
            app.game.phase != crate::game::Phase::Opening
        });
        wait_for(&mut host, |app| {
            app.game.phase != crate::game::Phase::Opening
        });
        assert_eq!(guest.game.players[0].name(), "Host");
        assert_eq!(guest.game.players[1].name(), "Linh");
        assert!(guest.game.players[2].settings.bot);
        assert_eq!(guest.game.turn, host.game.turn);
        // Leaving restores each player's own local game.
        guest.leave_online();
        assert!(guest.net.is_none() && guest.game.players.len() == 2);
    }
}
