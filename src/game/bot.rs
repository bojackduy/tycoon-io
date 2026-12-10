use crate::data::{BOARD, Group, Money, Space};

use super::{Action, AssetAction, Deal, Game, Lot, Phase, Seat, TradeSide};

impl Game {
    pub fn bot_action(&self) -> Option<Action> {
        let id = self.actor();
        let player = &self.players[id];
        let action = match &self.phase {
            Phase::Roll => Action::Roll,
            Phase::Jail if !player.cards.is_empty() => Action::UseJailCard,
            Phase::Jail if self.turn_no < 18 && player.cash > 320 => Action::Bail,
            Phase::Jail => Action::Roll,
            Phase::Moving { .. } => Action::Walk,
            Phase::Utility { .. } => Action::Utility,
            Phase::Purchase(tile) => {
                let reserve = if self.neighbors(*tile, id) > 0 {
                    90
                } else {
                    155
                };
                if player.cash >= BOARD[*tile].price + reserve {
                    Action::Buy
                } else if self.rules.skip {
                    Action::Skip
                } else {
                    Action::Auction
                }
            }
            Phase::Auction(auction) => {
                let target = *auction.targets(id).last()?;
                let worth = match auction.lot {
                    Lot::Title(_) => self.worth(target, id),
                    Lot::Building { .. } => BOARD[target].group().unwrap().cost() + 15,
                };
                let limit = worth.min(player.cash - 100);
                if limit >= auction.minimum() {
                    // Jump halfway to the limit, so a bidding war ends in a few rounds.
                    let step = ((limit - auction.minimum()) / 2).max(5);
                    Action::Bid {
                        amount: limit.min(auction.minimum() + step),
                        target,
                    }
                } else {
                    Action::Pass
                }
            }
            Phase::Upgrade(tile) => {
                let reserve = if self.turn_no < 12 { 260 } else { 180 };
                Action::Upgrade(player.cash - BOARD[*tile].group().unwrap().cost() >= reserve)
            }
            Phase::Card(_) => Action::ReadCard,
            Phase::Debt(payment) if player.cash >= payment.amount => Action::PayDebt,
            Phase::Debt(payment) if self.liquid_value(id) < payment.amount => Action::Bankrupt,
            Phase::Debt(_) => self.relief(id),
            Phase::Trade(deal) => Action::Reply(self.likes_deal(deal)),
            Phase::Transfer { tile, .. } => Action::Transfer {
                redeem: player.cash >= BOARD[*tile].redemption() + 200,
            },
            Phase::End => self.invest(id),
            _ => return None,
        };
        Some(action)
    }

    fn neighbors(&self, id: Space, player: Seat) -> Money {
        let tile = BOARD[id];
        self.asset_ids(player)
            .filter(|&other| {
                other != id
                    && match tile.group() {
                        Some(group) => BOARD[other].group() == Some(group),
                        None => BOARD[other].kind == tile.kind,
                    }
            })
            .count() as Money
    }

    fn worth(&self, id: Space, player: Seat) -> Money {
        let tile = BOARD[id];
        let factor = if tile.group().is_some() { 44 } else { 14 };
        let value = (tile.price * (88 + self.neighbors(id, player) * factor) + 50) / 100;
        value
            - if self.titles[id].mortgaged {
                tile.redemption()
            } else {
                0
            }
    }

    fn likes_deal(&self, deal: &Deal) -> bool {
        let Deal { a, b, left, right } = deal;
        let value = |side: &TradeSide| {
            side.cash
                + side.cards.len() as Money * 45
                + side
                    .titles
                    .iter()
                    .map(|&id| self.worth(id, *b))
                    .sum::<Money>()
        };
        let cash = self.players[*b].cash;
        if cash + left.cash - right.cash - self.trade_fees(left) < cash.min(120) {
            return false;
        }
        let blocks_set = left.titles.iter().any(|&id| {
            BOARD[id].group().is_some_and(|group| {
                right
                    .titles
                    .iter()
                    .any(|&other| BOARD[other].group() == Some(group))
            })
        });
        if blocks_set && value(left) < value(right) + 80 {
            return false;
        }
        let completes_opponent_set = right.titles.iter().any(|&id| {
            BOARD[id].group().is_some_and(|group| {
                group.spaces().all(|other| {
                    self.titles[other].owner == Some(*a) || right.titles.contains(&other)
                })
            })
        });
        let factor = if completes_opponent_set { 130 } else { 104 };
        value(left) >= (value(right) * factor + 99).div_euclid(100)
    }

    fn relief(&self, player: Seat) -> Action {
        for action in [AssetAction::Sell, AssetAction::Clear, AssetAction::Mortgage] {
            let tile = self.asset_ids(player).find(|&id| {
                let options = self.assets(id, player);
                match action {
                    AssetAction::Sell => options.sell,
                    AssetAction::Clear => options.clear,
                    AssetAction::Mortgage => options.mortgage,
                    _ => None,
                }
                .is_some()
            });
            if let Some(tile) = tile {
                return Action::Manage {
                    player,
                    tile,
                    action,
                };
            }
        }
        Action::Bankrupt
    }

    fn invest(&self, player: Seat) -> Action {
        let cash = self.players[player].cash;
        let reserve = if self.turn_no < 12 { 300 } else { 220 };
        let build = self.asset_ids(player).rev().find(|&id| {
            self.assets(id, player).build.is_some()
                && cash - BOARD[id].group().unwrap().cost() >= reserve
        });
        if let Some(tile) = build {
            return Action::Manage {
                player,
                tile,
                action: AssetAction::Build,
            };
        }
        let redeem = self.asset_ids(player).rev().find(|&id| {
            self.assets(id, player).redeem.is_some()
                && cash - BOARD[id].redemption() >= reserve + 100
        });
        if let Some(tile) = redeem {
            return Action::Manage {
                player,
                tile,
                action: AssetAction::Redeem,
            };
        }
        self.negotiate(player).map_or(Action::End, Action::Offer)
    }

    fn negotiate(&self, player: Seat) -> Option<Deal> {
        let mut best = None;
        let mut best_score = 0;
        for group in Group::ALL {
            let missing: Vec<_> = group
                .spaces()
                .filter(|&id| self.titles[id].owner != Some(player))
                .collect();
            if missing.is_empty() || missing.len() == group.spaces().count() {
                continue;
            }
            for partner in self
                .active()
                .filter(|&id| id != player && self.players[id].settings.bot)
            {
                let offered: Vec<_> = self
                    .tradeable(partner)
                    .filter(|id| missing.contains(id))
                    .collect();
                if offered.is_empty() {
                    continue;
                }
                let complete = offered.len() == missing.len();
                let partner_value: Money = offered.iter().map(|&id| self.worth(id, partner)).sum();
                let price = ((partner_value * if complete { 130 } else { 104 } + 99)
                    .div_euclid(100))
                .max(10);
                let value: Money = offered.iter().map(|&id| self.worth(id, player)).sum();
                let score = value * if complete { 155 } else { 112 } - price * 100;
                if score <= best_score || self.players[player].cash - price < 220 {
                    continue;
                }
                let mut deal = Deal::new(player, partner);
                deal.left.cash = price;
                deal.right.titles = offered;
                if self.trade_error(&deal).is_ok() && self.likes_deal(&deal) {
                    best = Some(deal);
                    best_score = score;
                }
            }
        }
        best
    }
}
