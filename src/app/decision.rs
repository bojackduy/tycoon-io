use crate::data::{BAIL, BOARD, BOARD_LEN, CARDS, Card, money};
use crate::game::{Action, Phase};

use super::{App, Command};

pub type Choice = (String, Command);

pub struct Decision {
    pub title: &'static str,
    pub detail: String,
    pub choices: Vec<Choice>,
}

impl App {
    pub fn decision(&self) -> Decision {
        let g = &self.game;
        let player = &g.players[g.actor()];
        let name = player.name();
        let action = |label: &str, action| (label.to_owned(), Command::Act(action));
        let (title, detail, choices) = match &g.phase {
            Phase::Opening => (
                tr!("Ai đi trước?", "Who goes first?"),
                tr!(
                    "Tung xúc xắc để chọn người đi đầu.",
                    "Roll the dice to pick the first player."
                )
                .into(),
                vec![action(
                    tr!("Tung chọn lượt đầu", "Roll for first turn"),
                    Action::Start,
                )],
            ),
            Phase::Roll => (
                if g.streak > 0 {
                    tr!("Được tung thêm", "Roll again")
                } else {
                    tr!("Đến lượt", "Your turn")
                },
                tr!(
                    format!("{name} ở {}", BOARD[player.pos].name()),
                    format!("{name} is on {}", BOARD[player.pos].name())
                ),
                vec![action(tr!("Tung xúc xắc", "Roll the dice"), Action::Roll)],
            ),
            Phase::Moving { left } => (
                tr!("Di chuyển", "Move"),
                tr!(
                    format!(
                        "Còn {left} ô → {}",
                        BOARD[(player.pos + usize::from(*left)) % BOARD_LEN].name()
                    ),
                    format!(
                        "{left} squares left → {}",
                        BOARD[(player.pos + usize::from(*left)) % BOARD_LEN].name()
                    )
                ),
                vec![
                    action(tr!("Đi hết số bước", "Move all the way"), Action::Walk),
                    action(
                        tr!("Tiến 1 ô  [Space]", "Step 1 square  [Space]"),
                        Action::Step,
                    ),
                ],
            ),
            Phase::Jail => {
                let mut choices = vec![
                    action(tr!("Tung tìm số đôi", "Roll for doubles"), Action::Roll),
                    (
                        tr!(
                            format!("Trả {} để ra tù", money(BAIL)),
                            format!("Pay {} to get out", money(BAIL))
                        ),
                        Command::Act(Action::Bail),
                    ),
                ];
                if !player.cards.is_empty() {
                    choices.push(action(
                        tr!("Dùng thẻ ra tù", "Use Get Out of Jail card"),
                        Action::UseJailCard,
                    ));
                }
                (
                    tr!("Ra tù", "Get out of jail"),
                    tr!(
                        format!("{name} · Còn {} lượt thử", 3 - player.jail.unwrap_or(0)),
                        format!("{name} · {} tries left", 3 - player.jail.unwrap_or(0))
                    ),
                    choices,
                )
            }
            Phase::Utility { tile, special } => (
                tr!("Tính tiền thuê", "Roll for rent"),
                tr!(
                    format!(
                        "{} · {} × tổng điểm",
                        BOARD[*tile].name(),
                        g.rent(*tile, 1, *special)
                    ),
                    format!(
                        "{} · {} × the dice",
                        BOARD[*tile].name(),
                        g.rent(*tile, 1, *special)
                    )
                ),
                vec![action(
                    tr!("Tung tính tiền thuê", "Roll to set the rent"),
                    Action::Utility,
                )],
            ),
            Phase::Purchase(tile) => {
                let land = BOARD[*tile];
                let mut choices = vec![];
                if player.cash >= land.price {
                    choices.push((
                        tr!(
                            format!("Mua với giá {}", money(land.price)),
                            format!("Buy for {}", money(land.price))
                        ),
                        Command::Act(Action::Buy),
                    ));
                }
                if g.rules.skip {
                    choices.push(action(tr!("Bỏ qua", "Skip"), Action::Skip));
                }
                choices.push(action(
                    tr!("Mở đấu giá", "Put up for auction"),
                    Action::Auction,
                ));
                if player.cash < land.price && g.asset_ids(g.actor()).next().is_some() {
                    choices.push((
                        tr!(
                            format!("Thế chấp để có {}", money(land.price - player.cash)),
                            format!("Mortgage to raise {}", money(land.price - player.cash))
                        ),
                        Command::Assets,
                    ));
                }
                (
                    tr!("Tài sản chưa có chủ", "Unowned property"),
                    format!("{} · {}", land.name(), money(land.price)),
                    choices,
                )
            }
            Phase::Upgrade(tile) => {
                let land = BOARD[*tile];
                let cost = land.group().map_or(0, |group| group.cost());
                let level = g.titles[*tile].level();
                let kind = g.upgrade_kind(*tile, g.actor());
                let next = |level: usize| match level {
                    5 => tr!("khách sạn", "a hotel").to_owned(),
                    0 => tr!("đất trống", "no houses").to_owned(),
                    1 => tr!("1 nhà", "1 house").to_owned(),
                    n => tr!(format!("{n} nhà"), format!("{n} houses")),
                };
                let mut choices = vec![];
                if player.cash >= cost {
                    choices.push((
                        tr!(
                            format!(
                                "Xây {} · {}",
                                kind.map_or("", |kind| kind.label()),
                                money(cost)
                            ),
                            format!(
                                "Build a {} · {}",
                                kind.map_or("", |kind| kind.label()),
                                money(cost)
                            )
                        ),
                        Command::Act(Action::Upgrade(true)),
                    ));
                } else if g.asset_ids(g.actor()).count() > 1 {
                    choices.push((
                        tr!(
                            format!("Thế chấp để có {}", money(cost - player.cash)),
                            format!("Mortgage to raise {}", money(cost - player.cash))
                        ),
                        Command::Assets,
                    ));
                }
                choices.push(action(tr!("Để sau", "Not now"), Action::Upgrade(false)));
                let rent = |level: usize| match land.kind {
                    crate::data::Kind::Street(_, rents) => rents[level.min(5)],
                    _ => 0,
                };
                (
                    tr!("Nâng cấp đất của bạn", "Upgrade your property"),
                    tr!(
                        format!(
                            "{} · {} → {}\nTiền thuê {} → {}",
                            land.name(),
                            next(level),
                            next(level + 1),
                            money(rent(level)),
                            money(rent(level + 1))
                        ),
                        format!(
                            "{} · {} → {}\nRent {} → {}",
                            land.name(),
                            next(level),
                            next(level + 1),
                            money(rent(level)),
                            money(rent(level + 1))
                        )
                    ),
                    choices,
                )
            }
            Phase::Auction(auction) => {
                let bid = auction.leader.as_ref().map_or_else(
                    || tr!("Chưa có giá", "No bids yet").into(),
                    |bid| {
                        tr!(
                            format!(
                                "{} dẫn đầu: {}",
                                g.players[bid.player].name(),
                                money(bid.amount)
                            ),
                            format!(
                                "{} leads: {}",
                                g.players[bid.player].name(),
                                money(bid.amount)
                            )
                        )
                    },
                );
                (
                    tr!("Đấu giá", "Auction"),
                    format!("{}\n{bid}", auction.lot.label()),
                    vec![
                        (
                            tr!(
                                format!("Đặt giá từ {}", money(auction.minimum())),
                                format!("Bid from {}", money(auction.minimum()))
                            ),
                            Command::Bid,
                        ),
                        action(
                            if g.rules.pass_out {
                                tr!("Bỏ qua, rời đấu giá", "Pass and leave the auction")
                            } else {
                                tr!("Bỏ lượt ra giá", "Pass this round")
                            },
                            Action::Pass,
                        ),
                    ],
                )
            }
            Phase::Card(id) => (
                Card::deck(*id).label(),
                format!("{}\n{}", CARDS[*id].title(), CARDS[*id].text()),
                vec![action(
                    tr!("Thực hiện chỉ dẫn", "Do what it says"),
                    Action::ReadCard,
                )],
            ),
            Phase::Debt(payment) => {
                let creditor = payment
                    .to
                    .map_or(tr!("Ngân hàng", "Bank"), |id| g.players[id].name());
                let mut choices = vec![];
                if player.cash >= payment.amount {
                    choices.push((
                        tr!(
                            format!("Trả {}", money(payment.amount)),
                            format!("Pay {}", money(payment.amount))
                        ),
                        Command::Act(Action::PayDebt),
                    ));
                }
                choices.push((
                    tr!("Quản lý tài sản", "Manage property").into(),
                    Command::Assets,
                ));
                let liquid = g.liquid_value(payment.from);
                if liquid < payment.amount {
                    choices.push((tr!("Tuyên bố phá sản", "Declare bankruptcy").into(), Command::Confirm {
                        action: Action::Bankrupt,
                        question: tr!(format!("{name} cần trả {} cho {creditor}, chỉ huy động được {}. Xác nhận giao tài sản và rời ván?",
                            money(payment.amount), money(liquid)), format!("{name} owes {} to {creditor} but can raise only {}. Hand over everything and leave the game?",
                            money(payment.amount), money(liquid))),
                    }));
                }
                (
                    tr!("Khoản nợ", "Debt"),
                    tr!(
                        format!(
                            "{} → {creditor}\n{} · Thiếu {}",
                            money(payment.amount),
                            payment.reason,
                            money((payment.amount - player.cash).max(0))
                        ),
                        format!(
                            "{} → {creditor}\n{} · Short by {}",
                            money(payment.amount),
                            payment.reason,
                            money((payment.amount - player.cash).max(0))
                        )
                    ),
                    choices,
                )
            }
            Phase::Trade(deal) => (
                tr!("Đề nghị giao dịch", "Trade offer"),
                format!("{} → {name}", g.players[deal.a].name()),
                vec![(
                    tr!("Xem điều khoản", "Review the terms").into(),
                    Command::Review,
                )],
            ),
            Phase::Transfer { tile, .. } => (
                tr!("Nhận tài sản thế chấp", "Mortgaged property received"),
                BOARD[*tile].name().into(),
                vec![
                    (
                        tr!(
                            format!("Giữ · trả lãi {}", money(BOARD[*tile].interest())),
                            format!("Keep · pay {} interest", money(BOARD[*tile].interest()))
                        ),
                        Command::Act(Action::Transfer { redeem: false }),
                    ),
                    (
                        tr!(
                            format!("Chuộc · {}", money(BOARD[*tile].redemption())),
                            format!("Unmortgage · {}", money(BOARD[*tile].redemption()))
                        ),
                        Command::Act(Action::Transfer { redeem: true }),
                    ),
                ],
            ),
            Phase::End => (
                tr!("Cuối lượt", "End of turn"),
                tr!(
                    format!("{name} ở {}", BOARD[player.pos].name()),
                    format!("{name} is on {}", BOARD[player.pos].name())
                ),
                vec![action(tr!("Kết thúc lượt", "End turn"), Action::End)],
            ),
            Phase::Won(_) => (
                tr!("Thắng ván!", "Game won!"),
                tr!(
                    format!("{name} là người chơi cuối cùng."),
                    format!("{name} is the last player standing.")
                ),
                vec![
                    (
                        tr!("Xem kết quả", "See the results").into(),
                        Command::Results,
                    ),
                    (
                        tr!("Chơi ván mới", "Play a new game").into(),
                        Command::Setup,
                    ),
                ],
            ),
            Phase::Resolving => unreachable!(),
        };
        Decision {
            title,
            detail,
            choices,
        }
    }
}
