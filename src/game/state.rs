use super::*;

const MAX_AMOUNT: Money = 1 << 48;

impl Game {
    pub fn is_valid(&self) -> bool {
        let seats = self.players.len();
        if !(2..=TOKENS.len()).contains(&seats)
            || self.turn >= seats
            || self.turn_no == 0
            || self.streak > 2
            || self.titles.len() != BOARD_LEN
            || self.history.len() > HISTORY_LIMIT
            || self.queue.len() > BOARD_LEN * 2
            || !valid_amount(self.pot)
            || !valid_amount(self.rules.start_cash)
            || self
                .dice
                .is_some_and(|dice| dice.iter().any(|face| !(1..=6).contains(face)))
        {
            return false;
        }
        let mut tokens = [false; TOKENS.len()];
        let mut seen = [false; CARDS.len()];
        let eliminated: Vec<_> = (0..seats).filter(|&id| self.players[id].out).collect();
        if !unique_members_of(&self.eliminated, &eliminated)
            || self.eliminated.len() != eliminated.len()
        {
            return false;
        }
        for player in &self.players {
            let config = &player.settings;
            if config.token >= TOKENS.len()
                || std::mem::replace(&mut tokens[config.token], true)
                || config.name.trim().is_empty()
                || !plain(&config.name, NAME_LIMIT)
                || player.pos >= BOARD_LEN
                || !valid_amount(player.cash)
                || player
                    .jail
                    .is_some_and(|attempt| attempt > 3 || player.pos != 10)
                || (player.out
                    && (player.cash != 0 || player.jail.is_some() || !player.cards.is_empty()))
                || !player.cards.iter().all(|&id| {
                    CARDS
                        .get(id)
                        .is_some_and(|card| card.effect == CardEffect::Keep)
                        && mark_card(&mut seen, id)
                })
            {
                return false;
            }
        }
        for (index, deck) in self.decks.iter().enumerate() {
            if !deck
                .iter()
                .all(|&id| Card::deck(id).index() == index && mark_card(&mut seen, id))
            {
                return false;
            }
        }
        if let Phase::Card(id) = self.phase
            && !mark_card(&mut seen, id)
        {
            return false;
        }
        if seen.contains(&false) {
            return false;
        }
        let mut houses = 0;
        let mut hotels = 0;
        for (id, title) in self.titles.iter().enumerate() {
            if let Some(owner) = title.owner {
                if !self.solvent(owner)
                    || BOARD[id].price == 0
                    || title.level() > 5
                    || title
                        .costs
                        .iter()
                        .any(|&cost| !valid_amount(cost) || cost == 0)
                    || (title.level() > 0
                        && (title.mortgaged
                            || !BOARD[id].group().is_some_and(|group| {
                                self.rules.land_upgrade || self.owns_group(group, owner)
                            })))
                {
                    return false;
                }
            } else if title.mortgaged || title.level() > 0 {
                return false;
            }
            if title.level() == 5 {
                hotels += 1;
            } else {
                houses += title.level();
            }
        }
        if houses > HOUSES || hotels > HOTELS || !self.valid_phase() {
            return false;
        }
        self.history.iter().all(|entry| {
            (1..=self.turn_no).contains(&entry.turn)
                && plain(&entry.text.vi, 240)
                && plain(&entry.text.en, 240)
                && plain(&entry.detail.vi, 400)
                && plain(&entry.detail.en, 400)
        }) && self.queue.iter().all(|task| match task {
            Task::Charge(payment) | Task::Restore(Phase::Debt(payment)) => {
                self.valid_payment(payment)
            }
            Task::Land { player, .. } => *player < seats,
            Task::Release { player, steps } => {
                *player < seats && *steps <= 12 && (*steps == 0 || *player == self.turn)
            }
            Task::Auction { tile, start } => self.is_title(*tile) && *start < seats,
            Task::Transfer { player, tile } | Task::Redeem { player, tile } => {
                *player < seats && self.is_title(*tile)
            }
            Task::Restore(Phase::Purchase(tile) | Phase::Upgrade(tile)) => self.is_title(*tile),
            Task::Finish | Task::Roll | Task::Restore(Phase::Roll | Phase::Jail | Phase::End) => {
                true
            }
            Task::Restore(_) => false,
        })
    }

    fn is_title(&self, id: Space) -> bool {
        BOARD.get(id).is_some_and(|tile| tile.price > 0)
    }

    fn solvent(&self, id: Seat) -> bool {
        self.players.get(id).is_some_and(|player| !player.out)
    }

    fn valid_payment(&self, payment: &Payment) -> bool {
        payment.from < self.players.len()
            && payment
                .to
                .is_none_or(|id| id < self.players.len() && id != payment.from)
            && valid_amount(payment.amount)
            && plain(&payment.reason.vi, 240)
            && plain(&payment.reason.en, 240)
    }

    fn valid_phase(&self) -> bool {
        let current = &self.players[self.turn];
        if let Phase::Won(winner) = self.phase {
            return self.solvent(winner) && self.active().count() == 1 && self.queue.is_empty();
        }
        if self.active().count() < 2 {
            return false;
        }
        let continuation = self.queue.iter().any(|task| {
            matches!(
                task,
                Task::Finish | Task::Roll | Task::Restore(Phase::Roll | Phase::Jail | Phase::End)
            )
        });
        match &self.phase {
            Phase::Opening | Phase::Roll => {
                !current.out && current.jail.is_none() && self.queue.is_empty()
            }
            Phase::Jail => {
                !current.out
                    && current.jail.is_some_and(|attempt| attempt < 3)
                    && self.queue.is_empty()
            }
            Phase::Moving { left } => {
                !current.out
                    && current.jail.is_none()
                    && (1..=12).contains(left)
                    && self.dice.is_some()
                    && continuation
            }
            Phase::Utility { tile, .. } => {
                !current.out
                    && *tile == current.pos
                    && BOARD[*tile].kind == Kind::Utility
                    && continuation
            }
            Phase::Purchase(tile) => {
                !current.out
                    && *tile == current.pos
                    && self.is_title(*tile)
                    && self.titles[*tile].owner.is_none()
                    && continuation
            }
            Phase::Upgrade(tile) => {
                !current.out
                    && *tile == current.pos
                    && self.upgrade_kind(*tile, self.turn).is_some()
                    && continuation
            }
            Phase::Auction(auction) => {
                self.valid_auction(auction)
                    && (continuation
                        || self
                            .queue
                            .iter()
                            .any(|task| matches!(task, Task::Restore(Phase::Purchase(_)))))
            }
            Phase::Card(id) => {
                !current.out
                    && BOARD[current.pos].kind == Kind::Draw(Card::deck(*id))
                    && continuation
            }
            Phase::Debt(payment) => {
                self.valid_payment(payment)
                    && self.solvent(payment.from)
                    && payment.to.is_none_or(|to| self.solvent(to))
                    && continuation
            }
            Phase::Trade(deal) => {
                self.validate_deal(deal).is_ok()
                    && (continuation
                        || self
                            .queue
                            .iter()
                            .any(|task| matches!(task, Task::Restore(Phase::Purchase(_)))))
            }
            Phase::Transfer { player, tile } => {
                self.solvent(*player)
                    && self.is_title(*tile)
                    && self.titles[*tile].owner == Some(*player)
                    && self.titles[*tile].mortgaged
                    && continuation
            }
            Phase::End => !current.out && self.queue.is_empty(),
            Phase::Won(_) | Phase::Resolving => false,
        }
    }

    fn valid_auction(&self, auction: &Auction) -> bool {
        let targets_valid = match &auction.lot {
            Lot::Title(tile) => self.is_title(*tile) && self.titles[*tile].owner.is_none(),
            Lot::Building {
                kind,
                requester,
                tile,
                choices,
            } => {
                self.solvent(*requester)
                    && self.is_title(*tile)
                    && choices.len() >= 2
                    && self.remaining(*kind) == 1
                    && auction.targets(*requester).contains(tile)
                    && choices.iter().enumerate().all(|(index, choice)| {
                        self.solvent(choice.player)
                            && !choice.tiles.is_empty()
                            && choices[..index]
                                .iter()
                                .all(|other| other.player != choice.player)
                            && choice.tiles.iter().all(|&id| {
                                self.is_title(id)
                                    && self.build_kind(id, choice.player) == Some(*kind)
                            })
                    })
            }
        };
        targets_valid
            && auction.leader.as_ref().is_none_or(|bid| {
                self.solvent(bid.player)
                    && (AUCTION_START..=self.players[bid.player].cash).contains(&bid.amount)
                    && auction.targets(bid.player).contains(&bid.target)
            })
            && !auction.waiting.is_empty()
            && auction.out.iter().all(|&id| id < self.players.len())
            && auction.waiting.iter().enumerate().all(|(index, &id)| {
                !auction.out.contains(&id)
                    && self.solvent(id)
                    && !auction.targets(id).is_empty()
                    && self.players[id].cash >= auction.minimum()
                    && auction.leader.as_ref().is_none_or(|bid| bid.player != id)
                    && !auction.waiting.iter().take(index).any(|&other| other == id)
            })
    }
}

fn mark_card(seen: &mut [bool], id: CardId) -> bool {
    seen.get_mut(id)
        .is_some_and(|found| !std::mem::replace(found, true))
}

fn valid_amount(amount: Money) -> bool {
    (0..=MAX_AMOUNT).contains(&amount)
}

fn plain(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && !text.chars().any(char::is_control)
}
