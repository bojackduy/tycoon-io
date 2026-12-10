//! Presentation state that only animates what the game already decided:
//! counters roll towards balances, money changes float up, pawns hop along
//! the squares they crossed. Nothing here changes the game.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::audio::Cue;
use crate::data::{BOARD, BOARD_LEN, CARDS, Card, CardId, Deck, Money, Space, money};
use crate::game::{Cash, Event, Game, Phase, Seat};
use crate::lang::Text;

pub const FLOAT_LIFE: f32 = 2.6;
const BANNER_LIFE: f32 = 1.4;

pub struct Float {
    pub seat: Seat,
    pub amount: Money,
    pub at: Instant,
}

pub struct Walk {
    pub seat: Seat,
    pub path: Vec<Space>,
    pub jump: bool,
    started: Instant,
    duration: Duration,
}

impl Walk {
    /// 0 when the pawn leaves, 1 when it lands.
    pub fn progress(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.started).as_secs_f32() / self.duration.as_secs_f32())
            .min(1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopKind {
    Chance,
    Chest,
    Salary,
    Gain,
    Rent,
    Tax,
    Fee,
    Jail,
    Bought,
    Built,
    Doubles,
    Jackpot,
    Bankrupt,
    Won,
}

impl PopKind {
    pub fn cue(self) -> Cue {
        match self {
            Self::Chance | Self::Chest => Cue::Card,
            Self::Salary | Self::Gain => Cue::Coin,
            Self::Rent | Self::Fee => Cue::Pay,
            Self::Tax => Cue::Tax,
            Self::Jail => Cue::Jail,
            Self::Bought => Cue::Buy,
            Self::Built => Cue::Build,
            Self::Doubles => Cue::Doubles,
            Self::Jackpot => Cue::Jackpot,
            Self::Bankrupt => Cue::Bankrupt,
            Self::Won => Cue::Win,
        }
    }

    /// Good news gets confetti; bad news shakes.
    pub fn good(self) -> bool {
        matches!(
            self,
            Self::Salary
                | Self::Gain
                | Self::Bought
                | Self::Built
                | Self::Doubles
                | Self::Jackpot
                | Self::Won
        )
    }
}

/// A surprise card that pops over the board, one at a time.
pub struct Popup {
    pub kind: PopKind,
    pub seat: Option<Seat>,
    pub headline: Text,
    pub body: Text,
    /// Signed: gains are positive.
    pub amount: Option<Money>,
    pub card: Option<CardId>,
    pub tile: Option<Space>,
    pub shown: Option<Instant>,
    merge: Option<(Cash, Text, Seat)>,
}

impl Popup {
    pub fn life(&self) -> f32 {
        match self.kind {
            PopKind::Chance | PopKind::Chest => 3.8,
            PopKind::Won => 5.0,
            PopKind::Doubles => 1.4,
            PopKind::Jackpot | PopKind::Bankrupt => 3.2,
            _ => 2.4,
        }
    }
}

pub struct Fx {
    pub clock: Instant,
    pub now: Instant,
    pub cash: Vec<f64>,
    seen: Vec<Money>,
    pub floats: Vec<Float>,
    pub walk: Option<Walk>,
    pub event_at: Instant,
    event: Option<(u32, Text, Text, usize)>,
    pub popups: VecDeque<Popup>,
    /// Sounds due now; the app plays and clears them.
    pub sounds: Vec<Cue>,
    hop: usize,
    /// Online, the seat this window plays (`Some(None)` only watches).
    pub online_seat: Option<Option<Seat>>,
}

fn event_key(game: &Game) -> Option<(u32, Text, Text, usize)> {
    game.history.front().map(|entry| {
        (
            entry.turn,
            entry.text.clone(),
            entry.detail.clone(),
            game.history.len(),
        )
    })
}

impl Fx {
    pub fn new(game: &Game) -> Self {
        let now = Instant::now();
        Self {
            clock: now,
            now,
            cash: game.players.iter().map(|p| p.cash as f64).collect(),
            seen: game.players.iter().map(|p| p.cash).collect(),
            floats: vec![],
            walk: None,
            event_at: now.checked_sub(Duration::from_secs(5)).unwrap_or(now),
            event: event_key(game),
            popups: VecDeque::new(),
            sounds: vec![],
            hop: 0,
            online_seat: None,
        }
    }

    /// True while the front pop-up is a card the player still has to act on.
    pub fn held(&self, game: &Game) -> bool {
        self.popups.front().is_some_and(|popup| {
            popup.card.is_some()
                && matches!(game.phase, Phase::Card(id) if Some(id) == popup.card)
                && match self.online_seat {
                    Some(seat) => seat == Some(game.actor()),
                    None => !game.players[game.actor()].settings.bot,
                }
        })
    }

    pub fn dismiss(&mut self) {
        self.popups.pop_front();
    }

    /// Turns the game's events into pop-ups, merging repeats (a birthday
    /// collected from everyone is one pop-up).
    pub fn push_events(&mut self, game: &Game, events: Vec<Event>) {
        for event in events {
            let Some(popup) = popup_for(game, event) else {
                continue;
            };
            if let Some(last) = self.popups.back_mut()
                && last.shown.is_none()
                && last.merge.is_some()
                && last.merge == popup.merge
            {
                last.amount = Some(last.amount.unwrap_or(0) + popup.amount.unwrap_or(0));
                continue;
            }
            // Never let a backlog grow: keep the newest few.
            if self.popups.len() >= 6 {
                self.popups.remove(1);
            }
            self.popups.push_back(popup);
        }
    }

    pub fn seconds(&self) -> f32 {
        self.now.saturating_duration_since(self.clock).as_secs_f32()
    }

    pub fn age(&self, at: Instant) -> f32 {
        self.now.saturating_duration_since(at).as_secs_f32()
    }

    /// Advances every animation; true while something is still moving.
    pub fn tick(&mut self, game: &Game, motion: bool) -> bool {
        self.now = Instant::now();
        if self.cash.len() != game.players.len() {
            let (clock, seat) = (self.clock, self.online_seat);
            *self = Self::new(game);
            self.clock = clock;
            self.online_seat = seat;
        }
        let mut rolling = false;
        // Money moves when the pawn lands, not while it is still on its way.
        let walking = self
            .walk
            .as_ref()
            .is_some_and(|walk| walk.progress(self.now) < 1.0);
        for (seat, player) in game.players.iter().enumerate() {
            if walking {
                continue;
            }
            if player.cash != self.seen[seat] {
                self.floats.push(Float {
                    seat,
                    amount: player.cash - self.seen[seat],
                    at: self.now,
                });
                self.seen[seat] = player.cash;
            }
            let target = player.cash as f64;
            let gap = target - self.cash[seat];
            if !motion || gap.abs() < 1.0 {
                self.cash[seat] = target;
            } else {
                self.cash[seat] += gap.signum() * (gap.abs() * 0.1).max(1.0);
                rolling = true;
            }
        }
        let now = self.now;
        self.floats
            .retain(|float| now.saturating_duration_since(float.at).as_secs_f32() < FLOAT_LIFE);
        let held = self.held(game);
        if let Some(front) = self.popups.front_mut() {
            match front.shown {
                None if !walking && self.walk.is_none() => {
                    front.shown = Some(now);
                    self.sounds.push(front.kind.cue());
                }
                Some(at)
                    if !held && now.saturating_duration_since(at).as_secs_f32() >= front.life() =>
                {
                    self.popups.pop_front();
                }
                _ => {}
            }
        }
        if let Some(walk) = &self.walk {
            let hop = ((walk.path.len() - 1) as f32 * walk.progress(now)) as usize;
            if hop != self.hop && !walk.jump {
                self.sounds.push(Cue::Step);
            }
            self.hop = hop;
        } else {
            self.hop = 0;
        }
        let key = event_key(game);
        if key != self.event {
            self.event = key;
            self.event_at = now;
        }
        if self
            .walk
            .as_ref()
            .is_some_and(|walk| walk.progress(now) >= 1.0)
        {
            self.walk = None;
        }
        rolling
            || walking
            || !self.popups.is_empty()
            || !self.floats.is_empty()
            || self.walk.is_some()
            || self.age(self.event_at) < BANNER_LIFE
    }

    /// Animates a move from `from` to the player's square after an action.
    pub fn walk(&mut self, seat: Seat, from: Space, to: Space, jailed: bool) {
        if from == to {
            return;
        }
        let forward = (to + BOARD_LEN - from) % BOARD_LEN;
        let back = (from + BOARD_LEN - to) % BOARD_LEN;
        let (path, jump) = if jailed {
            (vec![from, to], true)
        } else if back <= 3 && back < forward {
            (
                (0..=back)
                    .map(|i| (from + BOARD_LEN - i) % BOARD_LEN)
                    .collect(),
                false,
            )
        } else {
            (
                (0..=forward).map(|i| (from + i) % BOARD_LEN).collect(),
                false,
            )
        };
        let hops = (path.len() - 1) as u64;
        // Slow enough to follow with the eye; long trips speed up a little.
        let per_hop = if jump { 900 } else { (3000 / hops).min(260) };
        self.walk = Some(Walk {
            seat,
            path,
            jump,
            started: Instant::now(),
            duration: Duration::from_millis(per_hop * hops),
        });
    }
}

fn popup_for(game: &Game, event: Event) -> Option<Popup> {
    let name = |seat: Seat| game.players[seat].name().to_owned();
    let mut popup = Popup {
        kind: PopKind::Gain,
        seat: None,
        headline: Text::default(),
        body: Text::default(),
        amount: None,
        card: None,
        tile: None,
        shown: None,
        merge: None,
    };
    match event {
        Event::Card { player, card } => {
            let deck = Card::deck(card);
            popup.kind = if deck == Deck::Chance {
                PopKind::Chance
            } else {
                PopKind::Chest
            };
            popup.seat = Some(player);
            popup.card = Some(card);
            popup.headline = bi!(deck.label());
            popup.body = bi!(format!("{}\n{}", CARDS[card].title(), CARDS[card].text()));
        }
        Event::Cash {
            from,
            to,
            amount,
            reason,
            kind,
        } => {
            // Seen from the player whose turn it is, when they are involved.
            let (seat, sign) = match (from, to) {
                (None, Some(to)) => (to, 1),
                (Some(from), None) => (from, -1),
                (Some(_), Some(to)) if to == game.turn => (to, 1),
                (Some(from), Some(_)) => (from, -1),
                (None, None) => return None,
            };
            popup.seat = Some(seat);
            popup.amount = Some(amount * sign);
            popup.merge = Some((kind, reason.clone(), seat));
            let who = name(seat);
            let (kind, headline) = match kind {
                Cash::Salary => (PopKind::Salary, bi!(tr!("NGÀY LƯƠNG!", "PAY DAY!"))),
                Cash::Rent if sign < 0 => (PopKind::Rent, bi!(tr!("TIỀN THUÊ!", "RENT!"))),
                Cash::Rent => (PopKind::Gain, bi!(tr!("THU TIỀN THUÊ!", "RENT COLLECTED!"))),
                Cash::Tax => (PopKind::Tax, bi!(tr!("NỘP THUẾ!", "TAX TIME!"))),
                Cash::Fee => (PopKind::Fee, bi!(tr!("NỘP PHẠT!", "FINE!"))),
                Cash::Card if sign > 0 => (PopKind::Gain, bi!(tr!("TIỀN THƯỞNG!", "BONUS!"))),
                Cash::Card => (PopKind::Fee, bi!(tr!("PHẢI TRẢ!", "PAY UP!"))),
                Cash::Jackpot => (PopKind::Jackpot, bi!(tr!("TRÚNG HŨ!", "JACKPOT!"))),
                Cash::Trade | Cash::Bank => return None,
            };
            popup.kind = kind;
            popup.headline = headline;
            let other = match (from, to) {
                (Some(from), Some(to)) => Some(if from == seat { to } else { from }),
                _ => None,
            };
            popup.body = match other {
                Some(other) if sign < 0 => bi!(tr!(
                    format!("{who} trả cho {} · {}", name(other), reason.get()),
                    format!("{who} pays {} · {}", name(other), reason.get())
                )),
                Some(other) => bi!(tr!(
                    format!("{who} nhận từ {} · {}", name(other), reason.get()),
                    format!("{who} gets it from {} · {}", name(other), reason.get())
                )),
                None => bi!(format!("{who} · {}", reason.get())),
            };
            // Merged pop-ups (collecting from everyone) name no single payer.
            if other.is_some() && matches!(popup.kind, PopKind::Gain | PopKind::Fee) {
                popup.body = bi!(format!("{who} · {}", reason.get()));
            }
        }
        Event::Doubles(seat) => {
            popup.kind = PopKind::Doubles;
            popup.seat = Some(seat);
            popup.headline = bi!(tr!("ĐỔ ĐÔI!", "DOUBLES!"));
            popup.body = bi!(tr!(
                format!("{} được tung thêm lượt", name(seat)),
                format!("{} rolls again after this", name(seat))
            ));
        }
        Event::Jail(seat) => {
            popup.kind = PopKind::Jail;
            popup.seat = Some(seat);
            popup.headline = bi!(tr!("VÀO TÙ!", "TO JAIL!"));
            popup.body = bi!(tr!(
                format!("{} bị tống vào tù", name(seat)),
                format!("{} goes straight to jail", name(seat))
            ));
        }
        Event::Bought {
            player,
            tile,
            price,
        } => {
            popup.kind = PopKind::Bought;
            popup.seat = Some(player);
            popup.tile = Some(tile);
            popup.headline = bi!(tr!("ĐÃ MUA!", "SOLD!"));
            popup.body = bi!(tr!(
                format!(
                    "{} mua {} · {}",
                    name(player),
                    BOARD[tile].name(),
                    money(price)
                ),
                format!(
                    "{} buys {} · {}",
                    name(player),
                    BOARD[tile].name(),
                    money(price)
                )
            ));
        }
        Event::Built {
            player,
            tile,
            level,
        } => {
            popup.kind = PopKind::Built;
            popup.seat = Some(player);
            popup.tile = Some(tile);
            popup.headline = if level == 5 {
                bi!(tr!("KHÁCH SẠN!", "HOTEL!"))
            } else {
                bi!(tr!("XÂY NHÀ!", "NEW HOUSE!"))
            };
            popup.body = bi!(tr!(
                format!(
                    "{} · {} · {}",
                    name(player),
                    BOARD[tile].name(),
                    if level == 5 {
                        "khách sạn".into()
                    } else {
                        format!("{level} nhà")
                    }
                ),
                format!(
                    "{} · {} · {}",
                    name(player),
                    BOARD[tile].name(),
                    match level {
                        5 => "a hotel".to_owned(),
                        1 => "1 house".to_owned(),
                        n => format!("{n} houses"),
                    }
                )
            ));
        }
        Event::Bankrupt(seat) => {
            popup.kind = PopKind::Bankrupt;
            popup.seat = Some(seat);
            popup.headline = bi!(tr!("PHÁ SẢN!", "BANKRUPT!"));
            popup.body = bi!(tr!(
                format!("{} rời bàn chơi", name(seat)),
                format!("{} leaves the table", name(seat))
            ));
        }
        Event::Won(seat) => {
            popup.kind = PopKind::Won;
            popup.seat = Some(seat);
            popup.headline = bi!(tr!("CHIẾN THẮNG!", "WINNER!"));
            popup.body = bi!(tr!(
                format!("{} thắng ván Monopoly!", name(seat)),
                format!("{} wins the game!", name(seat))
            ));
        }
    }
    Some(popup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::default_settings;

    #[test]
    fn walks_forward_around_go_backward_for_cards_and_jumps_to_jail() {
        let game = Game::new(default_settings().into_iter().take(2).collect());
        let mut fx = Fx::new(&game);
        fx.walk(0, 38, 2, false);
        assert_eq!(fx.walk.as_ref().unwrap().path, [38, 39, 0, 1, 2]);
        fx.walk(0, 7, 4, false);
        assert_eq!(fx.walk.as_ref().unwrap().path, [7, 6, 5, 4]);
        fx.walk(0, 30, 10, true);
        let walk = fx.walk.as_ref().unwrap();
        assert!(walk.jump && walk.path == [30, 10]);
    }

    #[test]
    fn money_changes_float_and_counters_roll() {
        let mut game = Game::new(default_settings().into_iter().take(2).collect());
        let mut fx = Fx::new(&game);
        game.players[0].cash += 200;
        assert!(fx.tick(&game, true));
        assert_eq!(fx.floats[0].amount, 200);
        assert!(fx.cash[0] > 1500.0 && fx.cash[0] < 1700.0);
        fx.tick(&game, false);
        assert_eq!(fx.cash[0], 1700.0);
    }

    #[test]
    fn rent_waits_until_the_pawn_lands() {
        let mut game = Game::new(default_settings().into_iter().take(2).collect());
        let mut fx = Fx::new(&game);
        fx.walk(0, 0, 6, false);
        game.players[0].cash -= 30;
        fx.tick(&game, true);
        assert!(fx.floats.is_empty() && fx.cash[0] == 1500.0);
        fx.walk = None;
        fx.tick(&game, true);
        assert_eq!(fx.floats[0].amount, -30);
    }

    #[test]
    fn events_become_popups_that_wait_for_the_pawn_and_merge() {
        let mut game = Game::new(default_settings().into_iter().take(3).collect());
        let mut fx = Fx::new(&game);
        let gift = |from| Event::Cash {
            from: Some(from),
            to: Some(0),
            amount: 10,
            reason: "Birthday".into(),
            kind: Cash::Card,
        };
        fx.push_events(&game, vec![gift(1), gift(2), Event::Jail(1)]);
        assert_eq!(fx.popups.len(), 2);
        assert_eq!(fx.popups[0].amount, Some(20));
        fx.walk(0, 0, 3, false);
        fx.tick(&game, true);
        assert!(fx.popups[0].shown.is_none(), "waits for the pawn");
        fx.walk = None;
        fx.tick(&game, true);
        assert!(fx.popups[0].shown.is_some());
        assert_eq!(fx.sounds, [Cue::Coin]);
        game.players[0].cash += 0;
        fx.popups[0].shown = Some(Instant::now() - Duration::from_secs(10));
        fx.tick(&game, true);
        assert_eq!(fx.popups.len(), 1);
        assert_eq!(fx.popups[0].kind, PopKind::Jail);
    }
}
