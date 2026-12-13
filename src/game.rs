mod bot;
mod state;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::data::{
    AUCTION_START, BAIL, BOARD, BOARD_LEN, CARDS, Card, CardEffect, CardId, Group, Kind, Money,
    NAMES, SALARY, START_CASH, Space, TOKENS, money,
};
use crate::lang::Text;

pub type Seat = usize;
pub type Dice = [u8; 2];
pub const HISTORY_LIMIT: usize = 100;
pub const HOUSES: usize = 32;
pub const HOTELS: usize = 12;
pub const NAME_LIMIT: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub name: String,
    pub bot: bool,
    pub token: usize,
}

pub fn default_settings() -> Vec<Settings> {
    NAMES
        .iter()
        .enumerate()
        .map(|(id, name)| Settings {
            name: if id == 0 {
                tr!("Bạn", "Player")
            } else {
                name
            }
            .into(),
            bot: id != 0,
            token: id,
        })
        .collect()
}

/// Table rules, picked in the menu before a game starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// Cờ tỉ phú: landing on your own street offers one upgrade, no full set needed.
    pub land_upgrade: bool,
    /// Classic: owning a whole colour set lets you build evenly at any point of
    /// your turn, from anywhere on the board. Off unless chosen.
    pub set_build: bool,
    /// Taxes, fines and card fees pile up on Free Parking; landing there takes the pot.
    pub jackpot: bool,
    /// Landing exactly on GO pays double salary.
    pub double_go: bool,
    /// An unowned square can be passed over; classic rules auction it instead.
    pub skip: bool,
    /// Passing in an auction leaves it; classic rules ask again after each new bid.
    pub pass_out: bool,
    pub start_cash: Money,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            land_upgrade: true,
            set_build: false,
            jackpot: false,
            double_go: false,
            skip: true,
            pass_out: true,
            start_cash: START_CASH,
        }
    }
}

impl Rules {
    /// The rules of the original board game (and of the browser version).
    pub fn classic() -> Self {
        Self {
            land_upgrade: false,
            set_build: true,
            skip: false,
            pass_out: false,
            ..Self::default()
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub settings: Settings,
    pub pos: Space,
    pub cash: Money,
    pub jail: Option<u8>,
    pub cards: Vec<CardId>,
    pub out: bool,
}

impl Player {
    pub fn name(&self) -> &str {
        &self.settings.name
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Title {
    pub owner: Option<Seat>,
    pub mortgaged: bool,
    pub costs: Vec<Money>,
}

impl Title {
    pub fn level(&self) -> usize {
        self.costs.len()
    }

    fn proceeds(&self) -> Money {
        self.costs.iter().map(|cost| cost / 2).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Building {
    House,
    Hotel,
}

impl Building {
    pub fn label(self) -> &'static str {
        match self {
            Self::House => tr!("nhà", "house"),
            Self::Hotel => tr!("khách sạn", "hotel"),
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Assets {
    pub build: Option<Building>,
    pub sell: Option<Money>,
    pub clear: Option<Money>,
    pub sell_outright: Option<Money>,
    pub mortgage: Option<Money>,
    pub redeem: Option<Money>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSide {
    pub cash: Money,
    pub titles: Vec<Space>,
    pub cards: Vec<CardId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deal {
    pub a: Seat,
    pub b: Seat,
    pub left: TradeSide,
    pub right: TradeSide,
}

impl Deal {
    pub fn new(a: Seat, b: Seat) -> Self {
        Self {
            a,
            b,
            left: TradeSide::default(),
            right: TradeSide::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payment {
    pub from: Seat,
    pub to: Option<Seat>,
    pub amount: Money,
    pub reason: Text,
    #[serde(default)]
    pub kind: Cash,
}

/// What a movement of money is for; drives pop-ups, sounds and the Free Parking pot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cash {
    Salary,
    Rent,
    Tax,
    Fee,
    Card,
    Jackpot,
    Trade,
    #[default]
    Bank,
}

/// Something worth showing: drained by the interface after each action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Cash {
        from: Option<Seat>,
        to: Option<Seat>,
        amount: Money,
        reason: Text,
        kind: Cash,
    },
    Card {
        player: Seat,
        card: CardId,
    },
    Doubles(Seat),
    Jail(Seat),
    Bought {
        player: Seat,
        tile: Space,
        price: Money,
    },
    Built {
        player: Seat,
        tile: Space,
        level: usize,
    },
    Bankrupt(Seat),
    Won(Seat),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bid {
    pub player: Seat,
    pub amount: Money,
    pub target: Space,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bidder {
    pub player: Seat,
    pub tiles: Vec<Space>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lot {
    Title(Space),
    Building {
        kind: Building,
        requester: Seat,
        tile: Space,
        choices: Vec<Bidder>,
    },
}

impl Lot {
    pub fn label(&self) -> &str {
        match self {
            Self::Title(id) => BOARD[*id].name(),
            Self::Building {
                kind: Building::House,
                ..
            } => tr!("Nhà cuối cùng", "The last house"),
            Self::Building {
                kind: Building::Hotel,
                ..
            } => tr!("Khách sạn cuối cùng", "The last hotel"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auction {
    pub lot: Lot,
    pub leader: Option<Bid>,
    pub waiting: VecDeque<Seat>,
    /// Players who passed and left this auction.
    #[serde(default)]
    pub out: Vec<Seat>,
}

impl Auction {
    pub fn minimum(&self) -> Money {
        self.leader
            .as_ref()
            .map_or(AUCTION_START, |bid| bid.amount + 1)
    }

    pub fn targets(&self, player: Seat) -> &[Space] {
        match &self.lot {
            Lot::Title(id) => std::slice::from_ref(id),
            Lot::Building { choices, .. } => choices
                .iter()
                .find(|bidder| bidder.player == player)
                .map_or(&[], |bidder| bidder.tiles.as_slice()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Opening,
    Roll,
    Jail,
    Moving {
        left: u8,
    },
    Utility {
        tile: Space,
        special: bool,
    },
    Purchase(Space),
    /// Landed on your own street: one upgrade is on offer.
    Upgrade(Space),
    Auction(Auction),
    Card(CardId),
    Debt(Payment),
    Trade(Deal),
    Transfer {
        player: Seat,
        tile: Space,
    },
    End,
    Won(Seat),
    Resolving,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Charge(Payment),
    Land { player: Seat, special: bool },
    Finish,
    Release { player: Seat, steps: u8 },
    Roll,
    Auction { tile: Space, start: Seat },
    Transfer { player: Seat, tile: Space },
    Redeem { player: Seat, tile: Space },
    Restore(Phase),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Start,
    Roll,
    Step,
    Move(u8),
    Walk,
    Utility,
    Buy,
    Auction,
    Bid {
        amount: Money,
        target: Space,
    },
    Pass,
    ReadCard,
    Bail,
    UseJailCard,
    PayDebt,
    Bankrupt,
    Manage {
        player: Seat,
        tile: Space,
        action: AssetAction,
    },
    Offer(Deal),
    Reply(bool),
    Transfer {
        redeem: bool,
    },
    /// Answers `Phase::Upgrade`: build one level, or not.
    Upgrade(bool),
    /// Passes over an unowned square: no purchase and no auction.
    Skip,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetAction {
    Build,
    Sell,
    Clear,
    Mortgage,
    Redeem,
    /// Sell the land and its buildings to the bank in one go; the bare
    /// land returns to the bank for the next buyer.
    SellOutright,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub turn: u32,
    pub text: Text,
    pub detail: Text,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub players: Vec<Player>,
    pub titles: Vec<Title>,
    pub decks: [VecDeque<CardId>; 2],
    pub turn: Seat,
    pub turn_no: u32,
    pub dice: Option<Dice>,
    pub streak: u8,
    pub extra: bool,
    pub phase: Phase,
    pub queue: VecDeque<Task>,
    pub history: VecDeque<Entry>,
    pub eliminated: Vec<Seat>,
    #[serde(default = "Rules::classic")]
    pub rules: Rules,
    /// The Free Parking pot.
    #[serde(default)]
    pub pot: Money,
    /// Events since the interface last drained them; not saved.
    #[serde(skip)]
    pub events: Vec<Event>,
}

impl Game {
    pub fn new(settings: Vec<Settings>) -> Self {
        Self::with_rules(settings, Rules::default())
    }

    pub fn with_rules(settings: Vec<Settings>, rules: Rules) -> Self {
        let players = settings
            .into_iter()
            .enumerate()
            .map(|(id, mut settings)| {
                let kept: String = settings
                    .name
                    .chars()
                    .filter(|ch| !ch.is_control())
                    .take(NAME_LIMIT)
                    .collect();
                settings.name = if kept.trim().is_empty() {
                    tr!(
                        format!("Người chơi {}", id + 1),
                        format!("Player {}", id + 1)
                    )
                } else {
                    kept.trim().into()
                };
                Player {
                    settings,
                    pos: 0,
                    cash: rules.start_cash,
                    jail: None,
                    cards: vec![],
                    out: false,
                }
            })
            .collect();
        let decks = std::array::from_fn(|deck| {
            let mut cards: Vec<_> = (deck * 16..(deck + 1) * 16).collect();
            cards.shuffle(&mut rand::rng());
            cards.into()
        });
        let mut game = Self {
            players,
            titles: (0..BOARD_LEN).map(|_| Title::default()).collect(),
            decks,
            turn: 0,
            turn_no: 1,
            dice: None,
            streak: 0,
            extra: false,
            phase: Phase::Opening,
            queue: VecDeque::new(),
            history: VecDeque::new(),
            eliminated: vec![],
            rules,
            pot: 0,
            events: vec![],
        };
        game.note(
            bi!(tr!("Ván mới đã sẵn sàng.", "A new game is ready.")),
            bi!(tr!(
                format!("Mỗi người bắt đầu với {}.", money(rules.start_cash)),
                format!("Everyone starts with {}.", money(rules.start_cash))
            )),
        );
        game
    }

    pub fn actor(&self) -> Seat {
        match &self.phase {
            Phase::Auction(auction) => auction.waiting[0],
            Phase::Debt(payment) => payment.from,
            Phase::Transfer { player, .. } | Phase::Won(player) => *player,
            Phase::Trade(deal) => deal.b,
            _ => self.turn,
        }
    }

    pub fn active(&self) -> impl Iterator<Item = Seat> + '_ {
        (0..self.players.len()).filter(|&id| !self.players[id].out)
    }

    pub fn asset_ids(&self, player: Seat) -> impl DoubleEndedIterator<Item = Space> + '_ {
        self.titles
            .iter()
            .enumerate()
            .filter_map(move |(id, title)| (title.owner == Some(player)).then_some(id))
    }

    pub fn inventory(&self) -> (usize, usize) {
        let houses = self
            .titles
            .iter()
            .map(Title::level)
            .filter(|&level| level != 5)
            .sum();
        let hotels = self
            .titles
            .iter()
            .filter(|title| title.level() == 5)
            .count();
        (HOUSES.saturating_sub(houses), HOTELS.saturating_sub(hotels))
    }

    fn remaining(&self, kind: Building) -> usize {
        let (houses, hotels) = self.inventory();
        match kind {
            Building::House => houses,
            Building::Hotel => hotels,
        }
    }

    pub fn owns_group(&self, group: Group, player: Seat) -> bool {
        group
            .spaces()
            .all(|id| self.titles[id].owner == Some(player))
    }

    /// Whether `player` has buildings anywhere in `id`'s colour group.
    /// Under the land-upgrade rule another player may build in the same
    /// group; their houses must not freeze this player's deeds.
    fn improved_group(&self, id: Space, player: Seat) -> bool {
        BOARD[id].group().is_some_and(|group| {
            group.spaces().any(|other| {
                self.titles[other].owner == Some(player) && self.titles[other].level() > 0
            })
        })
    }

    pub fn rent(&self, id: Space, dice: u8, special: bool) -> Money {
        let title = &self.titles[id];
        let Some(owner) = title.owner.filter(|_| !title.mortgaged) else {
            return 0;
        };
        let tile = BOARD[id];
        match tile.kind {
            Kind::Street(group, rents) => {
                let level = title.level();
                rents[level]
                    * if level == 0 && self.owns_group(group, owner) {
                        2
                    } else {
                        1
                    }
            }
            Kind::Rail | Kind::Utility => {
                let count = self
                    .asset_ids(owner)
                    .filter(|&id| BOARD[id].kind == tile.kind)
                    .count();
                if tile.kind == Kind::Rail {
                    [0, 25, 50, 100, 200][count] * if special { 2 } else { 1 }
                } else {
                    Money::from(dice) * if count == 2 || special { 10 } else { 4 }
                }
            }
            _ => 0,
        }
    }

    pub fn can_manage(&self, player: Seat) -> bool {
        self.players.get(player).is_some_and(|p| !p.out)
            && match &self.phase {
                Phase::Roll | Phase::Jail | Phase::Purchase(_) | Phase::Upgrade(_) | Phase::End => {
                    true
                }
                Phase::Debt(payment) => payment.from == player,
                Phase::Moving { .. } | Phase::Card(_) | Phase::Utility { .. } => {
                    player == self.turn
                }
                Phase::Transfer { player: owner, .. } => *owner == player,
                Phase::Auction(auction) => {
                    auction.waiting.contains(&player)
                        || auction
                            .leader
                            .as_ref()
                            .is_some_and(|bid| bid.player == player)
                }
                Phase::Trade(deal) => player == deal.a || player == deal.b,
                _ => false,
            }
    }

    /// Who may offer a trade: the decision points above, plus the turn
    /// player while moving or reading a card; never mid-auction or while
    /// another trade is pending.
    pub fn can_offer(&self, player: Seat) -> bool {
        self.players.get(player).is_some_and(|p| !p.out)
            && match &self.phase {
                Phase::Roll | Phase::Jail | Phase::Purchase(_) | Phase::Upgrade(_) | Phase::End => {
                    true
                }
                Phase::Debt(payment) => payment.from == player,
                Phase::Moving { .. } | Phase::Card(_) | Phase::Utility { .. } => {
                    player == self.turn
                }
                Phase::Transfer { player: owner, .. } => *owner == player,
                _ => false,
            }
    }

    /// A tile a pending auction, trade or transfer relies on: mortgaging
    /// or stripping it (or, for a building auction, its group) would
    /// invalidate the decision in progress.
    fn locked_tile(&self, id: Space, player: Seat) -> bool {
        match &self.phase {
            Phase::Auction(auction) => match &auction.lot {
                Lot::Title(_) => false,
                Lot::Building { choices, .. } => {
                    let group = BOARD[id].group();
                    group.is_some()
                        && choices.iter().any(|choice| {
                            choice.player == player
                                && choice
                                    .tiles
                                    .iter()
                                    .any(|&tile| BOARD[tile].group() == group)
                        })
                }
            },
            Phase::Trade(deal) => deal.left.titles.contains(&id) || deal.right.titles.contains(&id),
            Phase::Transfer { tile, .. } => *tile == id,
            _ => false,
        }
    }

    fn build_kind(&self, id: Space, player: Seat) -> Option<Building> {
        let group = BOARD[id].group()?;
        let level = self.titles[id].level();
        if level == 5
            || !self.rules.set_build
            || !self.owns_group(group, player)
            || group
                .spaces()
                .any(|other| self.titles[other].mortgaged || self.titles[other].level() < level)
        {
            return None;
        }
        Some(if level == 4 {
            Building::Hotel
        } else {
            Building::House
        })
    }

    /// What a landing upgrade on `id` would add, if the rules and the bank allow one.
    pub fn upgrade_kind(&self, id: Space, player: Seat) -> Option<Building> {
        let title = &self.titles[id];
        BOARD[id].group()?;
        let kind = if title.level() == 4 {
            Building::Hotel
        } else {
            Building::House
        };
        (self.rules.land_upgrade
            && title.owner == Some(player)
            && !title.mortgaged
            && title.level() < 5
            && self.remaining(kind) > 0)
            .then_some(kind)
    }

    pub fn assets(&self, id: Space, player: Seat) -> Assets {
        let Some(title) = self
            .titles
            .get(id)
            .filter(|title| title.owner == Some(player))
        else {
            return Assets::default();
        };
        if !self.can_manage(player) {
            return Assets::default();
        }
        let tile = BOARD[id];
        let (houses, _) = self.inventory();
        let cash = self.players[player].cash;
        let in_debt = matches!(self.phase, Phase::Debt(_));
        let locked = self.locked_tile(id, player);
        // Redeeming spends cash a pending auction or trade may rely on.
        let settle_phase = !matches!(self.phase, Phase::Auction(_) | Phase::Trade(_));
        // Only this tile must be bare to mortgage it; houses standing on
        // sibling tiles (or anywhere else) no longer block it.
        let mut assets = Assets {
            mortgage: (!title.mortgaged && !locked && title.level() == 0)
                .then_some(tile.mortgage()),
            // The whole parcel at its liquidation appraisal: mortgage
            // value plus what the buildings fetch sold one by one.
            sell_outright: (title.level() > 0 && !locked)
                .then_some(tile.mortgage() + title.proceeds()),
            redeem: (!in_debt
                && settle_phase
                && !locked
                && title.mortgaged
                && cash >= tile.redemption())
            .then_some(tile.redemption()),
            ..Assets::default()
        };
        if let Some(group) = tile.group() {
            let level = title.level();
            // Building starts auctions of its own, so it stays on the
            // classic decision points; everything else follows can_manage.
            let build_phase = matches!(
                self.phase,
                Phase::Roll | Phase::Jail | Phase::Purchase(_) | Phase::Upgrade(_) | Phase::End
            );
            if build_phase && !in_debt && cash >= group.cost() {
                assets.build = self
                    .build_kind(id, player)
                    .filter(|&kind| self.remaining(kind) > 0);
            }
            let own_tiles: Vec<Space> = group
                .spaces()
                .filter(|&other| self.titles[other].owner == Some(player))
                .collect();
            if !locked
                && level > 0
                && (level < 5 || houses >= 4)
                && own_tiles
                    .iter()
                    .all(|&other| self.titles[other].level() <= level)
            {
                assets.sell = title.costs.last().map(|cost| cost / 2);
            }
            if !locked && level == 5 && houses < 4 {
                assets.clear = Some(
                    own_tiles
                        .iter()
                        .map(|&other| self.titles[other].proceeds())
                        .sum(),
                );
            }
        }
        assets
    }

    pub fn liquid_value(&self, player: Seat) -> Money {
        self.players[player].cash
            + self
                .asset_ids(player)
                .map(|id| {
                    let title = &self.titles[id];
                    title.proceeds()
                        + if title.mortgaged {
                            0
                        } else {
                            BOARD[id].mortgage()
                        }
                })
                .sum::<Money>()
    }

    pub fn tradeable(&self, player: Seat) -> impl Iterator<Item = Space> + '_ {
        self.asset_ids(player)
            .filter(move |&id| !self.improved_group(id, player))
    }

    pub fn trade_fees(&self, side: &TradeSide) -> Money {
        side.titles
            .iter()
            .filter(|&&id| self.titles[id].mortgaged)
            .map(|&id| BOARD[id].interest())
            .sum()
    }

    pub fn trade_error(&self, deal: &Deal) -> Result<(), &'static str> {
        if !self.can_offer(deal.a) {
            return Err(tr!(
                "Chưa thể đề nghị giao dịch.",
                "You can't offer a trade right now."
            ));
        }
        self.validate_deal(deal)
    }

    fn validate_deal(&self, deal: &Deal) -> Result<(), &'static str> {
        let Deal { a, b, left, right } = deal;
        let (Some(giver), Some(taker)) = (self.players.get(*a), self.players.get(*b)) else {
            return Err(tr!(
                "Người chơi này không còn ở bàn.",
                "That player is no longer at the table."
            ));
        };
        if a == b || giver.out || taker.out {
            return Err(tr!(
                "Không thể giao dịch giữa hai người chơi này.",
                "These two players can't trade."
            ));
        }
        for (id, side) in [(*a, left), (*b, right)] {
            let player = &self.players[id];
            let deeds: Vec<_> = self.tradeable(id).collect();
            if !(0..=player.cash).contains(&side.cash)
                || !unique_members_of(&side.titles, &deeds)
                || !unique_members_of(&side.cards, &player.cards)
            {
                return Err(tr!(
                    "Kiểm tra lại tiền, giấy chủ quyền và thẻ muốn đổi.",
                    "Check the cash, deeds and cards in the offer."
                ));
            }
        }
        if *left == TradeSide::default() && *right == TradeSide::default() {
            return Err(tr!(
                "Chọn tài sản hoặc nhập số tiền muốn đổi.",
                "Pick something to trade or enter an amount."
            ));
        }
        if giver.cash - left.cash + right.cash < self.trade_fees(right)
            || taker.cash - right.cash + left.cash < self.trade_fees(left)
        {
            return Err(tr!(
                "Bên nhận cần đủ tiền trả lãi chuyển nhượng.",
                "The receiver needs enough cash for the transfer interest."
            ));
        }
        Ok(())
    }

    pub fn dispatch(
        &mut self,
        action: Action,
        mut dice: impl FnMut() -> Dice,
    ) -> Result<(), &'static str> {
        let player = self.turn;
        match (action, &self.phase) {
            (Action::Start, Phase::Opening) => self.open(&mut dice),
            (Action::Roll, Phase::Roll | Phase::Jail) => self.roll(dice()),
            (Action::Step, Phase::Moving { left }) => self.walk(1, *left),
            (Action::Move(steps), Phase::Moving { left }) if (1..=*left).contains(&steps) => {
                self.walk(steps, *left);
            }
            (Action::Walk, Phase::Moving { left }) => self.walk(*left, *left),
            (Action::Utility, Phase::Utility { tile, special }) => {
                let tile = *tile;
                let values = dice();
                let amount = self.rent(tile, values.iter().sum(), *special);
                self.dice = Some(values);
                self.note(
                    bi!(tr!(
                        format!("Tung tiền thuê: {} + {}.", values[0], values[1]),
                        format!("Rent roll: {} + {}.", values[0], values[1])
                    )),
                    bi!(BOARD[tile].name()),
                );
                self.phase = Phase::Resolving;
                self.charge(Payment {
                    from: player,
                    to: self.titles[tile].owner,
                    amount,
                    reason: bi!(tr!(
                        format!("Tiền thuê · {}", BOARD[tile].name()),
                        format!("Rent · {}", BOARD[tile].name())
                    )),
                    kind: Cash::Rent,
                });
            }
            (Action::Buy, Phase::Purchase(tile)) => {
                let tile = *tile;
                let price = BOARD[tile].price;
                if self.players[player].cash < price {
                    return Err(tr!(
                        "Không đủ tiền. Hãy mở đấu giá.",
                        "Not enough cash. Put it up for auction."
                    ));
                }
                self.buy(player, tile, price, false);
                self.phase = Phase::Resolving;
            }
            (Action::Skip, Phase::Purchase(tile)) => {
                if !self.rules.skip {
                    return Err(tr!(
                        "Luật bàn này bắt buộc mua hoặc đấu giá.",
                        "This table's rules require buying or an auction."
                    ));
                }
                let tile = *tile;
                self.note(
                    bi!(tr!(
                        format!(
                            "{} bỏ qua {}.",
                            self.players[player].name(),
                            BOARD[tile].name()
                        ),
                        format!(
                            "{} passes on {}.",
                            self.players[player].name(),
                            BOARD[tile].name()
                        )
                    )),
                    bi!(tr!("Đất vẫn thuộc ngân hàng", "It stays with the bank")),
                );
                self.phase = Phase::Resolving;
            }
            (Action::Auction, Phase::Purchase(tile)) => {
                self.begin_auction(Lot::Title(*tile), player)
            }
            (Action::Bid { amount, target }, Phase::Auction(_)) => {
                self.bid(Some((amount, target)))?
            }
            (Action::Pass, Phase::Auction(_)) => self.bid(None)?,
            (Action::ReadCard, Phase::Card(id)) => self.apply_card(*id),
            (choice @ (Action::Bail | Action::UseJailCard), Phase::Jail) => {
                if matches!(choice, Action::UseJailCard) {
                    if self.players[player].cards.is_empty() {
                        return Err(tr!(
                            "Bạn không có thẻ ra tù.",
                            "You have no Get Out of Jail card."
                        ));
                    }
                    let id = self.players[player].cards.remove(0);
                    self.return_card(id);
                }
                self.phase = Phase::Resolving;
                self.queue
                    .extend([Task::Release { player, steps: 0 }, Task::Roll]);
                if matches!(choice, Action::Bail) {
                    self.charge(Payment {
                        from: player,
                        to: None,
                        amount: BAIL,
                        reason: bi!(tr!("Tiền ra tù", "Jail fine")),
                        kind: Cash::Fee,
                    });
                }
            }
            (Action::PayDebt, Phase::Debt(payment)) => {
                if self.players[payment.from].cash < payment.amount {
                    return Err(tr!(
                        "Hãy huy động thêm tiền trước khi trả nợ.",
                        "Raise more cash before paying."
                    ));
                }
                let payment = payment.clone();
                self.pay(payment);
                self.phase = Phase::Resolving;
            }
            (Action::Bankrupt, Phase::Debt(payment)) => {
                if self.liquid_value(payment.from) >= payment.amount {
                    return Err(tr!(
                        "Bạn vẫn còn tài sản đủ để trả nợ.",
                        "You still have enough property to pay."
                    ));
                }
                self.bankrupt(payment.from, payment.to);
            }
            (
                Action::Manage {
                    player,
                    tile,
                    action,
                },
                _,
            ) => self.manage(player, tile, action)?,
            (Action::Offer(deal), _) => {
                self.trade_error(&deal)?;
                self.note(
                    bi!(tr!(
                        format!(
                            "{} đề nghị giao dịch với {}.",
                            self.players[deal.a].name(),
                            self.players[deal.b].name()
                        ),
                        format!(
                            "{} offers a trade to {}.",
                            self.players[deal.a].name(),
                            self.players[deal.b].name()
                        )
                    )),
                    bi!(""),
                );
                self.suspend(Phase::Trade(deal));
            }
            (Action::Reply(accept), Phase::Trade(deal)) => {
                if accept {
                    self.validate_deal(deal)?;
                }
                self.resolve_trade(deal.clone(), accept);
            }
            (Action::Transfer { redeem }, Phase::Transfer { player, tile }) => {
                let (player, tile) = (*player, *tile);
                let deed = BOARD[tile];
                let amount = if redeem {
                    self.queue.push_front(Task::Redeem { player, tile });
                    deed.redemption()
                } else {
                    deed.interest()
                };
                let reason = || {
                    if redeem {
                        tr!("Chuộc thế chấp", "Unmortgage")
                    } else {
                        tr!("Lãi chuyển nhượng", "Transfer interest")
                    }
                };
                self.phase = Phase::Resolving;
                self.charge(Payment {
                    from: player,
                    to: None,
                    amount,
                    reason: bi!(format!("{} · {}", reason(), deed.name())),
                    kind: Cash::Bank,
                });
            }
            (Action::Upgrade(build), Phase::Upgrade(tile)) => {
                let tile = *tile;
                if build {
                    let cost = BOARD[tile].group().unwrap().cost();
                    if self.upgrade_kind(tile, player).is_none() {
                        return Err(tr!(
                            "Không thể nâng cấp ô này nữa.",
                            "This square can't be upgraded any more."
                        ));
                    }
                    if self.players[player].cash < cost {
                        return Err(tr!(
                            "Không đủ tiền. Thế chấp tài sản khác để có tiền.",
                            "Not enough cash. Mortgage something to raise it."
                        ));
                    }
                    self.build(player, tile, cost);
                }
                self.phase = Phase::Resolving;
            }
            (Action::End, Phase::End) => self.next_turn(),
            _ => {
                return Err(tr!(
                    "Thao tác này chưa có ở bước hiện tại.",
                    "That isn't possible right now."
                ));
            }
        }
        self.advance();
        debug_assert!(!matches!(self.phase, Phase::Resolving));
        Ok(())
    }

    fn note(&mut self, text: impl Into<Text>, detail: impl Into<Text>) {
        self.history.push_front(Entry {
            turn: self.turn_no,
            text: text.into(),
            detail: detail.into(),
        });
        self.history.truncate(HISTORY_LIMIT);
    }

    fn around(&self, start: Seat) -> impl Iterator<Item = Seat> + use<> {
        let len = self.players.len();
        (0..len).map(move |offset| (start + offset) % len)
    }

    fn prepend(&mut self, tasks: Vec<Task>) {
        for task in tasks.into_iter().rev() {
            self.queue.push_front(task);
        }
    }

    fn open(&mut self, dice: &mut impl FnMut() -> Dice) {
        let mut tied: Vec<_> = self.active().collect();
        while tied.len() > 1 {
            let scores: Vec<_> = tied
                .into_iter()
                .map(|id| (id, dice().iter().sum::<u8>()))
                .collect();
            let high = scores.iter().map(|(_, score)| *score).max().unwrap();
            let detail = scores
                .iter()
                .map(|&(id, score)| format!("{}: {score}", self.players[id].name()))
                .collect::<Vec<_>>()
                .join(" · ");
            self.note(
                bi!(tr!("Tung chọn lượt đầu.", "Opening roll for first turn.")),
                detail,
            );
            tied = scores
                .into_iter()
                .filter_map(|(id, score)| (score == high).then_some(id))
                .collect();
        }
        self.turn = tied[0];
        self.phase = Phase::Roll;
        self.note(
            bi!(tr!(
                format!("{} đi trước.", self.players[self.turn].name()),
                format!("{} goes first.", self.players[self.turn].name())
            )),
            bi!(""),
        );
    }

    fn next_turn(&mut self) {
        self.queue.clear();
        self.turn = self
            .around(self.turn + 1)
            .find(|&id| !self.players[id].out)
            .unwrap();
        self.turn_no = self.turn_no.saturating_add(1);
        self.dice = None;
        self.streak = 0;
        self.extra = false;
        self.phase = if self.players[self.turn].jail.is_some() {
            Phase::Jail
        } else {
            Phase::Roll
        };
        self.note(
            bi!(tr!(
                format!("Đến lượt {}.", self.players[self.turn].name()),
                format!("{}'s turn.", self.players[self.turn].name())
            )),
            bi!(""),
        );
    }

    fn finish_turn(&mut self) {
        if self.players[self.turn].out {
            self.next_turn();
        } else if self.extra && self.players[self.turn].jail.is_none() {
            self.phase = Phase::Roll;
        } else {
            self.streak = 0;
            self.phase = Phase::End;
        }
    }

    fn roll(&mut self, values: Dice) {
        let player = self.turn;
        let doubles = values[0] == values[1];
        let total = values.iter().sum::<u8>();
        let jailed = matches!(self.phase, Phase::Jail);
        if doubles {
            self.events.push(Event::Doubles(player));
        }
        self.dice = Some(values);
        self.extra = !jailed && doubles;
        self.streak = if self.extra { self.streak + 1 } else { 0 };
        self.note(
            bi!(tr!(
                format!(
                    "{} tung {} + {}.",
                    self.players[player].name(),
                    values[0],
                    values[1]
                ),
                format!(
                    "{} rolls {} + {}.",
                    self.players[player].name(),
                    values[0],
                    values[1]
                )
            )),
            bi!(if doubles {
                tr!("Tung đôi", "Doubles").into()
            } else {
                tr!(format!("Tổng {total}"), format!("Total {total}"))
            }),
        );
        self.phase = Phase::Resolving;
        self.queue.push_back(Task::Finish);
        if jailed {
            if !doubles {
                let attempt = self.players[player].jail.unwrap_or(0) + 1;
                self.players[player].jail = Some(attempt);
                if attempt < 3 {
                    self.note(
                        bi!(tr!(
                            format!("{} vẫn ở trong tù.", self.players[player].name()),
                            format!("{} stays in jail.", self.players[player].name())
                        )),
                        bi!(tr!(
                            format!("Lần thử {attempt}/3"),
                            format!("Try {attempt}/3")
                        )),
                    );
                    return;
                }
            }
            self.queue.push_front(Task::Release {
                player,
                steps: total,
            });
            if !doubles {
                self.charge(Payment {
                    from: player,
                    to: None,
                    amount: BAIL,
                    reason: bi!(tr!("Tiền ra tù", "Jail fine")),
                    kind: Cash::Fee,
                });
            }
        } else if self.streak == 3 {
            self.note(
                bi!(tr!("Ba lần tung đôi liên tiếp.", "Three doubles in a row.")),
                bi!(""),
            );
            self.jail(player);
        } else {
            self.phase = Phase::Moving { left: total };
        }
    }

    fn jail(&mut self, player: Seat) {
        self.events.push(Event::Jail(player));
        self.players[player].pos = 10;
        self.players[player].jail = Some(0);
        self.streak = 0;
        self.extra = false;
        self.note(
            bi!(tr!(
                format!("{} phải vào tù.", self.players[player].name()),
                format!("{} goes to jail.", self.players[player].name())
            )),
            bi!(""),
        );
    }

    fn walk(&mut self, steps: u8, left: u8) {
        let player = self.turn;
        self.move_by(player, i16::from(steps));
        if steps == left {
            self.phase = Phase::Resolving;
            self.arrive(player, false);
        } else {
            self.phase = Phase::Moving { left: left - steps };
        }
    }

    fn move_by(&mut self, id: Seat, steps: i16) {
        let destination = self.players[id].pos as i16 + steps;
        self.players[id].pos = destination.rem_euclid(BOARD_LEN as i16) as usize;
        if destination == BOARD_LEN as i16 && self.rules.double_go {
            self.transaction(
                None,
                Some(id),
                SALARY * 2,
                bi!(tr!(
                    "Dừng đúng Xuất phát: lương gấp đôi",
                    "Landed on GO: double salary"
                )),
                Cash::Salary,
            );
        } else if destination >= BOARD_LEN as i16 {
            self.transaction(
                None,
                Some(id),
                SALARY,
                bi!(tr!("Đi qua Xuất phát", "Passed GO")),
                Cash::Salary,
            );
        }
    }

    fn arrive(&mut self, player: Seat, special: bool) {
        self.note(
            bi!(tr!(
                format!(
                    "{} đến {}.",
                    self.players[player].name(),
                    BOARD[self.players[player].pos].name()
                ),
                format!(
                    "{} lands on {}.",
                    self.players[player].name(),
                    BOARD[self.players[player].pos].name()
                )
            )),
            bi!(""),
        );
        self.queue.push_front(Task::Land { player, special });
    }

    fn land(&mut self, player: Seat, special: bool) {
        let id = self.players[player].pos;
        let tile = BOARD[id];
        let title = &self.titles[id];
        if tile.price > 0 {
            match title.owner {
                None => self.phase = Phase::Purchase(id),
                Some(owner) if owner != player && !title.mortgaged => {
                    if tile.kind == Kind::Utility {
                        self.phase = Phase::Utility { tile: id, special };
                    } else {
                        self.charge(Payment {
                            from: player,
                            to: Some(owner),
                            amount: self.rent(id, 0, special),
                            reason: bi!(tr!(
                                format!("Tiền thuê · {}", tile.name()),
                                format!("Rent · {}", tile.name())
                            )),
                            kind: Cash::Rent,
                        });
                    }
                }
                Some(owner) if owner == player && self.upgrade_kind(id, player).is_some() => {
                    self.phase = Phase::Upgrade(id);
                }
                _ => {}
            }
            return;
        }
        match tile.kind {
            Kind::Parking if self.rules.jackpot && self.pot > 0 => {
                let pot = std::mem::take(&mut self.pot);
                self.transaction(
                    None,
                    Some(player),
                    pot,
                    bi!(tr!("Hũ Đỗ xe miễn phí", "Free Parking jackpot")),
                    Cash::Jackpot,
                );
            }
            Kind::GoToJail => self.jail(player),
            Kind::Tax(amount) => self.charge(Payment {
                from: player,
                to: None,
                amount,
                reason: bi!(tile.name()),
                kind: Cash::Tax,
            }),
            Kind::Draw(deck) => {
                let id = self.decks[deck.index()].pop_front().unwrap();
                self.phase = Phase::Card(id);
                self.events.push(Event::Card { player, card: id });
                self.note(
                    bi!(tr!(
                        format!(
                            "{} rút thẻ “{}”.",
                            self.players[player].name(),
                            CARDS[id].title()
                        ),
                        format!(
                            "{} draws “{}”.",
                            self.players[player].name(),
                            CARDS[id].title()
                        )
                    )),
                    bi!(deck.label()),
                );
            }
            _ => {}
        }
    }

    fn return_card(&mut self, id: CardId) {
        self.decks[Card::deck(id).index()].push_back(id);
    }

    fn apply_card(&mut self, id: CardId) {
        let player = self.turn;
        let card = &CARDS[id];
        self.phase = Phase::Resolving;
        if card.effect == CardEffect::Keep {
            self.players[player].cards.push(id);
            return;
        }
        self.return_card(id);
        let debt = |from, to, amount| {
            Task::Charge(Payment {
                from,
                to,
                amount,
                reason: bi!(card.title()),
                kind: Cash::Card,
            })
        };
        match card.effect {
            CardEffect::Move(target) => {
                let from = self.players[player].pos;
                let steps = (target + BOARD_LEN - from) % BOARD_LEN;
                self.move_by(
                    player,
                    if steps == 0 {
                        BOARD_LEN as i16
                    } else {
                        steps as i16
                    },
                );
                self.arrive(player, false);
            }
            CardEffect::Nearest(kind) => {
                let from = self.players[player].pos;
                let steps = (1..BOARD_LEN)
                    .find(|steps| BOARD[(from + steps) % BOARD_LEN].kind == kind)
                    .unwrap();
                self.move_by(player, steps as i16);
                self.arrive(player, true);
            }
            CardEffect::Back(steps) => {
                self.move_by(player, -i16::from(steps));
                self.arrive(player, false);
            }
            CardEffect::Money(amount) if amount > 0 => {
                self.transaction(None, Some(player), amount, bi!(card.title()), Cash::Card)
            }
            CardEffect::Money(amount) => self.queue.push_front(debt(player, None, -amount)),
            CardEffect::Jail => self.jail(player),
            CardEffect::Repairs(house, hotel) => {
                let amount = self
                    .asset_ids(player)
                    .map(|id| match self.titles[id].level() {
                        5 => hotel,
                        level => level as Money * house,
                    })
                    .sum();
                self.queue.push_front(debt(player, None, amount));
            }
            CardEffect::Each(amount) => {
                let payments = self
                    .around(player + 1)
                    .take(self.players.len() - 1)
                    .filter(|&id| !self.players[id].out)
                    .map(|id| {
                        if amount > 0 {
                            debt(id, Some(player), amount)
                        } else {
                            debt(player, Some(id), -amount)
                        }
                    })
                    .collect();
                self.prepend(payments);
            }
            CardEffect::Keep => unreachable!(),
        }
    }

    fn transaction(
        &mut self,
        from: Option<Seat>,
        to: Option<Seat>,
        amount: Money,
        reason: impl Into<Text>,
        kind: Cash,
    ) {
        if amount == 0 {
            return;
        }
        let reason = reason.into();
        if let Some(id) = from {
            self.players[id].cash -= amount;
        }
        if let Some(id) = to {
            self.players[id].cash += amount;
        }
        if from.is_none() && to.is_none() {
            return;
        }
        let cash = amount;
        let text = bi!({
            let amount = money(cash);
            match (from, to) {
                (None, Some(to)) => tr!(
                    format!("{} nhận {amount}.", self.players[to].name()),
                    format!("{} receives {amount}.", self.players[to].name())
                ),
                (Some(from), None) => {
                    tr!(
                        format!("{} trả {amount} cho ngân hàng.", self.players[from].name()),
                        format!("{} pays {amount} to the bank.", self.players[from].name())
                    )
                }
                (Some(from), Some(to)) => tr!(
                    format!(
                        "{} trả {amount} cho {}.",
                        self.players[from].name(),
                        self.players[to].name()
                    ),
                    format!(
                        "{} pays {amount} to {}.",
                        self.players[from].name(),
                        self.players[to].name()
                    )
                ),
                (None, None) => unreachable!(),
            }
        });
        self.events.push(Event::Cash {
            from,
            to,
            amount: cash,
            reason: reason.clone(),
            kind,
        });
        self.note(text, reason);
    }

    fn charge(&mut self, payment: Payment) {
        let debtor = &self.players[payment.from];
        if debtor.out || payment.to.is_some_and(|id| self.players[id].out) {
            return;
        }
        if debtor.cash >= payment.amount {
            self.pay(payment);
        } else {
            self.note(
                bi!(tr!(
                    format!(
                        "{} cần huy động {}.",
                        debtor.name(),
                        money(payment.amount - debtor.cash)
                    ),
                    format!(
                        "{} must raise {}.",
                        debtor.name(),
                        money(payment.amount - debtor.cash)
                    )
                )),
                payment.reason.clone(),
            );
            self.phase = Phase::Debt(payment);
        }
    }

    fn pay(&mut self, payment: Payment) {
        let jackpot = matches!(payment.kind, Cash::Tax | Cash::Fee | Cash::Card)
            && payment.to.is_none()
            && self.rules.jackpot;
        self.transaction(
            Some(payment.from),
            payment.to,
            payment.amount,
            payment.reason,
            payment.kind,
        );
        if jackpot {
            self.pot += payment.amount;
        }
    }

    fn buy(&mut self, player: Seat, id: Space, price: Money, auction: bool) {
        self.players[player].cash -= price;
        self.titles[id].owner = Some(player);
        self.events.push(Event::Bought {
            player,
            tile: id,
            price,
        });
        let verb = || {
            if auction {
                tr!("thắng đấu giá", "wins the auction for")
            } else {
                tr!("mua", "buys")
            }
        };
        self.note(
            bi!(format!(
                "{} {} {}.",
                self.players[player].name(),
                verb(),
                BOARD[id].name()
            )),
            bi!(money(price)),
        );
    }

    fn bid_queue(&self, auction: &Auction, start: Seat) -> VecDeque<Seat> {
        self.around(start)
            .filter(|&player| {
                !self.players[player].out
                    && self.players[player].cash >= auction.minimum()
                    && auction
                        .leader
                        .as_ref()
                        .is_none_or(|bid| bid.player != player)
                    && !auction.out.contains(&player)
                    && !auction.targets(player).is_empty()
            })
            .collect()
    }

    fn begin_auction(&mut self, lot: Lot, start: Seat) {
        let mut auction = Auction {
            lot,
            leader: None,
            waiting: VecDeque::new(),
            out: vec![],
        };
        auction.waiting = self.bid_queue(&auction, start);
        if let Lot::Building { requester, .. } = auction.lot {
            auction.waiting.retain(|&id| id != requester);
        }
        if auction.waiting.is_empty() {
            self.settle_auction(auction);
        } else {
            self.note(
                bi!(tr!(
                    format!("Đấu giá: {}.", auction.lot.label()),
                    format!("Auction: {}.", auction.lot.label())
                )),
                bi!(tr!(
                    format!("Giá mở: {}", money(AUCTION_START)),
                    format!("Opening bid: {}", money(AUCTION_START))
                )),
            );
            self.phase = Phase::Auction(auction);
        }
    }

    fn bid(&mut self, offer: Option<(Money, Space)>) -> Result<(), &'static str> {
        let Phase::Auction(auction) = &self.phase else {
            unreachable!()
        };
        let player = self.actor();
        if let Some((amount, target)) = offer {
            if !(auction.minimum()..=self.players[player].cash).contains(&amount) {
                return Err(tr!(
                    "Giá phải đạt mức tối thiểu và không vượt tiền mặt.",
                    "Bids must reach the minimum and not exceed your cash."
                ));
            }
            if !auction.targets(player).contains(&target) {
                return Err(tr!(
                    "Ô xây dựng này không hợp lệ.",
                    "You can't build on that square."
                ));
            }
        }
        let Phase::Auction(mut auction) = std::mem::replace(&mut self.phase, Phase::Resolving)
        else {
            unreachable!()
        };
        if let Some((amount, target)) = offer {
            auction.leader = Some(Bid {
                player,
                amount,
                target,
            });
            auction.waiting = self.bid_queue(&auction, player + 1);
            self.note(
                bi!(tr!(
                    format!("{} đặt giá {}.", self.players[player].name(), money(amount)),
                    format!("{} bids {}.", self.players[player].name(), money(amount))
                )),
                bi!(auction.lot.label()),
            );
        } else {
            auction.waiting.pop_front();
            if self.rules.pass_out {
                auction.out.push(player);
            }
            self.note(
                bi!(tr!(
                    format!("{} bỏ qua lượt ra giá.", self.players[player].name()),
                    format!("{} passes.", self.players[player].name())
                )),
                bi!(auction.lot.label()),
            );
        }
        if auction.waiting.is_empty() {
            self.settle_auction(auction);
        } else {
            self.phase = Phase::Auction(auction);
        }
        Ok(())
    }

    fn settle_auction(&mut self, auction: Auction) {
        match (auction.lot, auction.leader) {
            (Lot::Title(tile), Some(bid)) => self.buy(bid.player, tile, bid.amount, true),
            (Lot::Title(tile), None) => self.note(
                bi!(tr!(
                    format!("Không có giá cho {}.", BOARD[tile].name()),
                    format!("No bids for {}.", BOARD[tile].name())
                )),
                bi!(tr!(
                    "Tài sản vẫn thuộc ngân hàng.",
                    "It stays with the bank."
                )),
            ),
            (Lot::Building { .. }, Some(bid)) => self.build(bid.player, bid.target, bid.amount),
            (
                Lot::Building {
                    requester, tile, ..
                },
                None,
            ) => self.build(requester, tile, BOARD[tile].group().unwrap().cost()),
        }
        self.phase = Phase::Resolving;
    }

    fn suspend(&mut self, phase: Phase) {
        self.queue
            .push_front(Task::Restore(std::mem::replace(&mut self.phase, phase)));
    }

    fn build(&mut self, player: Seat, id: Space, cost: Money) {
        self.players[player].cash -= cost;
        self.titles[id].costs.push(cost);
        self.events.push(Event::Built {
            player,
            tile: id,
            level: self.titles[id].level(),
        });
        let kind = if self.titles[id].level() == 5 {
            Building::Hotel
        } else {
            Building::House
        };
        self.note(
            bi!(tr!(
                format!(
                    "{} xây {} tại {}.",
                    self.players[player].name(),
                    kind.label(),
                    BOARD[id].name()
                ),
                format!(
                    "{} builds a {} on {}.",
                    self.players[player].name(),
                    kind.label(),
                    BOARD[id].name()
                )
            )),
            bi!(money(cost)),
        );
    }

    fn manage(&mut self, player: Seat, id: Space, action: AssetAction) -> Result<(), &'static str> {
        let unavailable = tr!(
            "Tài sản này chưa thể thực hiện thao tác đó.",
            "You can't do that with this property yet."
        );
        let allowed = self.assets(id, player);
        match action {
            AssetAction::Build => {
                let kind = allowed.build.ok_or(unavailable)?;
                if self.remaining(kind) == 1 {
                    let choices: Vec<_> = self
                        .active()
                        .filter(|&id| self.players[id].cash >= AUCTION_START)
                        .filter_map(|player| {
                            let tiles: Vec<_> = self
                                .asset_ids(player)
                                .filter(|&id| self.build_kind(id, player) == Some(kind))
                                .collect();
                            (!tiles.is_empty()).then_some(Bidder { player, tiles })
                        })
                        .collect();
                    if choices.len() > 1 {
                        self.suspend(Phase::Resolving);
                        self.begin_auction(
                            Lot::Building {
                                kind,
                                requester: player,
                                tile: id,
                                choices,
                            },
                            player + 1,
                        );
                        return Ok(());
                    }
                }
                self.build(player, id, BOARD[id].group().unwrap().cost());
            }
            AssetAction::SellOutright => {
                let amount = allowed.sell_outright.ok_or(unavailable)?;
                let name = BOARD[id].name();
                self.titles[id] = Title::default();
                self.transaction(
                    None,
                    Some(player),
                    amount,
                    bi!(tr!(
                        format!("Bán cả căn · {name}"),
                        format!("Whole property sold · {name}")
                    )),
                    Cash::Bank,
                );
            }
            AssetAction::Sell => {
                let amount = allowed.sell.ok_or(unavailable)?;
                self.titles[id].costs.pop();
                self.transaction(
                    None,
                    Some(player),
                    amount,
                    bi!(tr!(
                        format!("Bán công trình · {}", BOARD[id].name()),
                        format!("Building sold · {}", BOARD[id].name())
                    )),
                    Cash::Bank,
                );
            }
            AssetAction::Clear => {
                let amount = allowed.clear.ok_or(unavailable)?;
                let group = BOARD[id].group().unwrap();
                for other in group.spaces() {
                    if self.titles[other].owner == Some(player) {
                        self.titles[other].costs.clear();
                    }
                }
                self.transaction(
                    None,
                    Some(player),
                    amount,
                    bi!(tr!(
                        format!("Bán toàn bộ công trình · nhóm {}", group.info().0),
                        format!("All buildings sold · {} set", group.info().0)
                    )),
                    Cash::Bank,
                );
            }
            AssetAction::Mortgage => {
                let amount = allowed.mortgage.ok_or(unavailable)?;
                self.titles[id].mortgaged = true;
                self.transaction(
                    None,
                    Some(player),
                    amount,
                    bi!(tr!(
                        format!("Thế chấp · {}", BOARD[id].name()),
                        format!("Mortgaged · {}", BOARD[id].name())
                    )),
                    Cash::Bank,
                );
            }
            AssetAction::Redeem => {
                let amount = allowed.redeem.ok_or(unavailable)?;
                self.titles[id].mortgaged = false;
                self.transaction(
                    Some(player),
                    None,
                    amount,
                    bi!(tr!(
                        format!("Chuộc thế chấp · {}", BOARD[id].name()),
                        format!("Unmortgaged · {}", BOARD[id].name())
                    )),
                    Cash::Bank,
                );
            }
        }
        Ok(())
    }

    fn resolve_trade(&mut self, deal: Deal, accept: bool) {
        let Deal { a, b, left, right } = deal;
        self.phase = Phase::Resolving;
        if !accept {
            self.note(
                bi!(tr!(
                    format!("{} từ chối giao dịch.", self.players[b].name()),
                    format!("{} declines the trade.", self.players[b].name())
                )),
                bi!(""),
            );
            return;
        }
        let mut transfers = vec![];
        for (from, to, side) in [(a, b, left), (b, a, right)] {
            self.transaction(
                Some(from),
                Some(to),
                side.cash,
                bi!(tr!("Giao dịch", "Trade")),
                Cash::Trade,
            );
            self.players[from]
                .cards
                .retain(|id| !side.cards.contains(id));
            self.players[to].cards.extend(side.cards);
            for tile in side.titles {
                let title = &mut self.titles[tile];
                title.owner = Some(to);
                if title.mortgaged {
                    transfers.push(Task::Transfer { player: to, tile });
                }
            }
        }
        self.prepend(transfers);
        self.note(
            bi!(tr!(
                format!(
                    "{} và {} đã giao dịch.",
                    self.players[a].name(),
                    self.players[b].name()
                ),
                format!(
                    "{} and {} complete a trade.",
                    self.players[a].name(),
                    self.players[b].name()
                )
            )),
            bi!(""),
        );
    }

    fn bankrupt(&mut self, from: Seat, to: Option<Seat>) {
        let ids: Vec<_> = self.asset_ids(from).collect();
        let debtor = &mut self.players[from];
        let mut cash = std::mem::take(&mut debtor.cash);
        let cards = std::mem::take(&mut debtor.cards);
        debtor.out = true;
        debtor.jail = None;
        self.eliminated.push(from);
        self.events.push(Event::Bankrupt(from));
        let mut tasks = vec![];
        for tile in ids {
            let title = &mut self.titles[tile];
            cash += title.proceeds();
            if let Some(player) = to {
                title.owner = Some(player);
                title.costs.clear();
                if title.mortgaged {
                    tasks.push(Task::Transfer { player, tile });
                }
            } else {
                *title = Title::default();
                tasks.push(Task::Auction {
                    tile,
                    start: (from + 1) % self.players.len(),
                });
            }
        }
        if let Some(creditor) = to {
            self.players[creditor].cash += cash;
            self.players[creditor].cards.extend(cards);
        } else {
            for id in cards {
                self.return_card(id);
            }
        }
        let detail = bi!(match to {
            Some(creditor) => tr!(
                format!(
                    "Tài sản và {} được chuyển cho {}.",
                    money(cash),
                    self.players[creditor].name()
                ),
                format!(
                    "Property and {} go to {}.",
                    money(cash),
                    self.players[creditor].name()
                )
            ),
            None => tr!("Tài sản trả về ngân hàng.", "Property returns to the bank.").to_owned(),
        });
        self.note(
            bi!(tr!(
                format!("{} phá sản.", self.players[from].name()),
                format!("{} is bankrupt.", self.players[from].name())
            )),
            detail,
        );
        let winner = {
            let mut active = self.active();
            let first = active.next().unwrap();
            active.next().is_none().then_some(first)
        };
        if let Some(winner) = winner {
            self.phase = Phase::Won(winner);
            self.events.push(Event::Won(winner));
            self.queue.clear();
            self.note(
                bi!(tr!(
                    format!("{} thắng ván!", self.players[winner].name()),
                    format!("{} wins the game!", self.players[winner].name())
                )),
                bi!(""),
            );
        } else {
            self.phase = Phase::Resolving;
            self.prepend(tasks);
        }
    }

    fn advance(&mut self) {
        while self.phase == Phase::Resolving {
            let Some(task) = self.queue.pop_front() else {
                break;
            };
            match task {
                Task::Charge(payment) => self.charge(payment),
                Task::Land { player, special } if !self.players[player].out => {
                    self.land(player, special)
                }
                Task::Finish => self.finish_turn(),
                Task::Release { player, steps } if !self.players[player].out => {
                    self.players[player].jail = None;
                    self.note(
                        bi!(tr!(
                            format!("{} ra tù.", self.players[player].name()),
                            format!("{} leaves jail.", self.players[player].name())
                        )),
                        bi!(""),
                    );
                    if steps != 0 {
                        self.phase = Phase::Moving { left: steps };
                    }
                }
                Task::Roll if self.players[self.turn].out => self.next_turn(),
                Task::Roll => self.phase = Phase::Roll,
                Task::Auction { tile, start } if self.titles[tile].owner.is_none() => {
                    self.begin_auction(Lot::Title(tile), start)
                }
                Task::Transfer { player, tile }
                    if self.titles[tile].owner == Some(player) && self.titles[tile].mortgaged =>
                {
                    self.phase = Phase::Transfer { player, tile };
                }
                Task::Redeem { player, tile } if self.titles[tile].owner == Some(player) => {
                    self.titles[tile].mortgaged = false
                }
                Task::Restore(Phase::Debt(payment)) => {
                    if !self.players[payment.from].out
                        && payment.to.is_none_or(|to| !self.players[to].out)
                    {
                        self.phase = Phase::Debt(payment);
                    }
                }
                Task::Restore(phase) => {
                    if self.players[self.turn].out {
                        self.finish_turn();
                    } else {
                        self.phase = phase;
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn unique_members_of<T: PartialEq>(values: &[T], allowed: &[T]) -> bool {
    values
        .iter()
        .enumerate()
        .all(|(index, value)| allowed.contains(value) && !values[..index].contains(value))
}
