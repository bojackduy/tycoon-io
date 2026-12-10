use std::collections::VecDeque;
use std::io::{self, Read};

use serde::Deserialize;

use crate::data::{CardId, Money, Space};
use crate::game::{
    Auction, Bid, Bidder, Building, Deal, Dice, Entry, Game, Lot, Payment, Phase, Player, Seat,
    Settings, Task, Title, TradeSide,
};

const CARD_KEYS: [&str; 32] = [
    "c-go",
    "c-boardwalk",
    "c-illinois",
    "c-charles",
    "c-station-a",
    "c-station-b",
    "c-utility",
    "c-reading",
    "c-dividend",
    "c-bail",
    "c-back",
    "c-jail",
    "c-repairs",
    "c-speed",
    "c-chair",
    "c-loan",
    "t-go",
    "t-bank",
    "t-doctor",
    "t-stock",
    "t-bail",
    "t-jail",
    "t-holiday",
    "t-refund",
    "t-birthday",
    "t-life",
    "t-hospital",
    "t-school",
    "t-fee",
    "t-repairs",
    "t-beauty",
    "t-inherit",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserSave {
    version: u8,
    players: Vec<BrowserPlayer>,
    titles: Vec<Option<Title>>,
    decks: Decks,
    turn: Seat,
    turn_no: u32,
    dice: Option<Dice>,
    streak: u8,
    extra: bool,
    #[serde(flatten)]
    phase: BrowserPhase,
    queue: Vec<BrowserTask>,
    history: VecDeque<Entry>,
}

#[derive(Deserialize)]
struct BrowserPlayer {
    id: Seat,
    #[serde(flatten)]
    settings: Settings,
    pos: Space,
    cash: Money,
    jail: Option<u8>,
    cards: Vec<String>,
    out: bool,
}

#[derive(Deserialize)]
struct Decks {
    chance: Vec<String>,
    chest: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "phase", content = "pending", rename_all = "camelCase")]
enum BrowserPhase {
    Opening,
    Roll,
    Jail,
    Utility { id: Space, special: Option<Special> },
    Purchase { id: Space },
    Auction(BrowserAuction),
    Card { id: String },
    Debt(Payment),
    Trade(BrowserDeal),
    Transfer { player: Seat, id: Space },
    End,
    Won { player: Seat },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Special {
    Rail,
    Utility,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum BrowserTask {
    Charge(Payment),
    Land {
        player: Seat,
        special: Option<Special>,
    },
    Finish,
    Release {
        player: Seat,
        distance: Option<u8>,
    },
    Roll,
    Auction {
        id: Space,
        start: Seat,
    },
    Transfer {
        player: Seat,
        id: Space,
    },
    Redeem {
        player: Seat,
        id: Space,
    },
    Restore {
        #[serde(flatten)]
        phase: BrowserPhase,
    },
}

#[derive(Deserialize)]
struct BrowserAuction {
    #[serde(flatten)]
    lot: BrowserLot,
    leader: Option<Seat>,
    amount: Money,
    target: Option<Space>,
    waiting: VecDeque<Seat>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum BrowserLot {
    Title {
        id: Space,
    },
    House {
        choices: Vec<Bidder>,
        request: Request,
    },
    Hotel {
        choices: Vec<Bidder>,
        request: Request,
    },
}

#[derive(Deserialize)]
struct Request {
    player: Seat,
    id: Space,
}

#[derive(Deserialize)]
struct BrowserDeal {
    a: Seat,
    b: Seat,
    left: BrowserSide,
    right: BrowserSide,
}

#[derive(Deserialize)]
struct BrowserSide {
    cash: Money,
    titles: Vec<Space>,
    cards: Vec<String>,
}

pub fn decode(reader: impl Read) -> io::Result<Game> {
    let wire: BrowserSave = serde_json::from_reader(reader)?;
    if wire.version != 1 {
        return Err(super::invalid("Chỉ hỗ trợ bản lưu Monopoly web v1."));
    }
    let players: Vec<_> = wire
        .players
        .into_iter()
        .enumerate()
        .map(|(id, player)| {
            if player.id != id {
                return Err(super::invalid(
                    "Ghế người chơi trong bản lưu web không hợp lệ.",
                ));
            }
            Ok(Player {
                settings: player.settings,
                pos: player.pos,
                cash: player.cash,
                jail: player.jail,
                cards: cards(player.cards)?,
                out: player.out,
            })
        })
        .collect::<io::Result<_>>()?;
    let mut eliminated: Vec<_> = players
        .iter()
        .enumerate()
        .filter_map(|(id, player)| player.out.then_some(id))
        .collect();
    eliminated.sort_by_key(|&id| {
        std::cmp::Reverse(
            wire.history
                .iter()
                .position(|entry| entry.text.vi == format!("{} phá sản.", players[id].name()))
                .unwrap_or(usize::MAX),
        )
    });
    let game = Game {
        players,
        titles: wire
            .titles
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect(),
        decks: [
            cards(wire.decks.chance)?.into(),
            cards(wire.decks.chest)?.into(),
        ],
        turn: wire.turn,
        turn_no: wire.turn_no,
        dice: wire.dice,
        streak: wire.streak,
        extra: wire.extra,
        phase: wire.phase.convert()?,
        queue: wire
            .queue
            .into_iter()
            .map(BrowserTask::convert)
            .collect::<io::Result<_>>()?,
        history: wire.history,
        eliminated,
        rules: crate::game::Rules::classic(),
        pot: 0,
        events: vec![],
    };
    if !game.is_valid() {
        return Err(super::invalid("Trạng thái bản lưu web không hợp lệ."));
    }
    Ok(game)
}

fn card(key: &str) -> io::Result<CardId> {
    CARD_KEYS
        .iter()
        .position(|&id| key == id)
        .ok_or_else(|| super::invalid("Bản lưu web có thẻ không xác định."))
}

fn cards(keys: Vec<String>) -> io::Result<Vec<CardId>> {
    keys.iter().map(|key| card(key)).collect()
}

impl BrowserPhase {
    fn convert(self) -> io::Result<Phase> {
        Ok(match self {
            Self::Opening => Phase::Opening,
            Self::Roll => Phase::Roll,
            Self::Jail => Phase::Jail,
            Self::Utility { id, special } => Phase::Utility {
                tile: id,
                special: special.is_some(),
            },
            Self::Purchase { id } => Phase::Purchase(id),
            Self::Auction(auction) => Phase::Auction(auction.convert()?),
            Self::Card { id } => Phase::Card(card(&id)?),
            Self::Debt(payment) => Phase::Debt(payment),
            Self::Trade(deal) => Phase::Trade(Deal {
                a: deal.a,
                b: deal.b,
                left: deal.left.convert()?,
                right: deal.right.convert()?,
            }),
            Self::Transfer { player, id } => Phase::Transfer { player, tile: id },
            Self::End => Phase::End,
            Self::Won { player } => Phase::Won(player),
        })
    }
}

impl BrowserTask {
    fn convert(self) -> io::Result<Task> {
        Ok(match self {
            Self::Charge(payment) => Task::Charge(payment),
            Self::Land { player, special } => Task::Land {
                player,
                special: special.is_some(),
            },
            Self::Finish => Task::Finish,
            Self::Release { player, distance } => Task::Release {
                player,
                steps: distance.unwrap_or(0),
            },
            Self::Roll => Task::Roll,
            Self::Auction { id, start } => Task::Auction { tile: id, start },
            Self::Transfer { player, id } => Task::Transfer { player, tile: id },
            Self::Redeem { player, id } => Task::Redeem { player, tile: id },
            Self::Restore { phase } => Task::Restore(phase.convert()?),
        })
    }
}

impl BrowserAuction {
    fn convert(self) -> io::Result<Auction> {
        let lot = match self.lot {
            BrowserLot::Title { id } => Lot::Title(id),
            BrowserLot::House { choices, request } => Lot::Building {
                kind: Building::House,
                requester: request.player,
                tile: request.id,
                choices,
            },
            BrowserLot::Hotel { choices, request } => Lot::Building {
                kind: Building::Hotel,
                requester: request.player,
                tile: request.id,
                choices,
            },
        };
        let leader = if let Some(player) = self.leader {
            let target = if let Lot::Title(id) = lot {
                id
            } else {
                self.target
                    .ok_or_else(|| super::invalid("Bản lưu web thiếu ô xây đang đấu giá."))?
            };
            Some(Bid {
                player,
                target,
                amount: self.amount,
            })
        } else {
            None
        };
        Ok(Auction {
            lot,
            leader,
            waiting: self.waiting,
            out: vec![],
        })
    }
}

impl BrowserSide {
    fn convert(self) -> io::Result<TradeSide> {
        Ok(TradeSide {
            cash: self.cash,
            titles: self.titles,
            cards: cards(self.cards)?,
        })
    }
}
