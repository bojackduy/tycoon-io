use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
};

use crate::app::{App, HitMap, InputField, Modal, SetupAction, Target, deed_actions, trade_rows};
use crate::data::{BAIL, BOARD, CARDS, Card, Kind, SALARY, Space, TOKENS, money};
use crate::game::{Game, Lot, Phase, TradeSide};

use super::board::tone;
use super::pixel::mix;
use super::{
    GOLD, MINT, MUTED, PANEL, PAPER, RUBY, TEXT, bold, color, highlight, panel, rgb, surface,
};

pub fn draw(frame: &mut Frame, area: Rect, app: &App, modal: &Modal, hits: &mut HitMap) {
    let (title, cap, keys) = match modal {
        Modal::Setup { .. } => (
            tr!("Ván mới", "New game"),
            26,
            tr!(
                "↑↓ Chọn  ←→ Số ghế / quân / luật  Space Người/Máy  N Tên\nEnter Tạo ván  ·  Esc Quay lại",
                "↑↓ Select  ←→ Seats / token / rule  Space Human/Bot  N Name\nEnter Start  ·  Esc Back"
            ),
        ),
        Modal::Lobby => (
            tr!("Phòng online", "Online room"),
            if app.net.as_ref().is_some_and(|net| net.host) {
                24
            } else {
                17
            },
            if app.net.as_ref().is_some_and(|net| net.host) {
                tr!(
                    "N Đổi tên  ←→ Quân  + / − Bot  Enter Bắt đầu  Esc Đóng phòng",
                    "N Rename  ←→ Token  + / − Bot  Enter Start  Esc Close the room"
                )
            } else {
                tr!(
                    "N Đổi tên  ←→ Quân  Esc Rời phòng",
                    "N Rename  ←→ Token  Esc Leave the room"
                )
            },
        ),
        Modal::Settings(_) => (
            tr!("Cài đặt", "Settings"),
            13,
            tr!(
                "↑↓ Chọn  ←→ / Space Đổi  ·  Esc Quay lại",
                "↑↓ Select  ←→ / Space Change  ·  Esc Back"
            ),
        ),
        Modal::Board(_) => (
            tr!("Danh mục bàn cờ / 40 ô", "Board directory / 40 squares"),
            25,
            tr!(
                "↑↓ Duyệt  PgUp/PgDn Cuộn  Enter Xem thẻ  Esc Quay lại",
                "↑↓ Browse  PgUp/PgDn Scroll  Enter Deed  Esc Back"
            ),
        ),
        Modal::Deed { .. } => (
            tr!("Thẻ ô cờ", "Deed"),
            20,
            tr!(
                "↑↓ Chọn  Enter Thực hiện  Esc Quay lại",
                "↑↓ Select  Enter Do it  Esc Back"
            ),
        ),
        Modal::Assets { .. } => (
            tr!("Tài sản", "Property"),
            24,
            tr!(
                "←→ Người chơi  ↑↓ Duyệt  Enter Xem thẻ  T Đổi  Esc Quay lại",
                "←→ Player  ↑↓ Browse  Enter Deed  T Trade  Esc Back"
            ),
        ),
        Modal::Log(_) => (
            tr!("Sổ ván cờ", "Game log"),
            26,
            tr!(
                "↑↓ Cuộn  PgUp/PgDn Cuộn trang  Esc Quay lại",
                "↑↓ Scroll  PgUp/PgDn Page  Esc Back"
            ),
        ),
        Modal::Help(_) => (
            tr!("Luật chơi & phím", "Rules & keys"),
            25,
            tr!(
                "↑↓ Cuộn  PgUp/PgDn Cuộn trang  Esc Quay lại",
                "↑↓ Scroll  PgUp/PgDn Page  Esc Back"
            ),
        ),
        Modal::Bid { .. } => {
            let keys = if let Phase::Auction(auction) = &app.game.phase
                && auction.targets(app.game.actor()).len() > 1
            {
                tr!(
                    "Gõ giá  ←→ Ô xây  Enter Đặt giá  Esc Hủy",
                    "Type a bid  ←→ Square  Enter Bid  Esc Cancel"
                )
            } else {
                tr!(
                    "Gõ giá  Enter gửi  Esc Hủy",
                    "Type a bid  Enter send  Esc Cancel"
                )
            };
            (tr!("Phiếu đấu giá", "Auction slip"), 13, keys)
        }
        Modal::Trade { .. } => (
            tr!("Soạn giao dịch", "New trade"),
            26,
            tr!(
                "↑↓ Chọn  ←→ Đổi người  Enter / Space Sửa mục\nEsc Hủy",
                "↑↓ Select  ←→ Change player  Enter / Space Edit\nEsc Cancel"
            ),
        ),
        Modal::Input { .. } => (
            tr!("Nhập thông tin", "Enter a value"),
            10,
            tr!(
                "Ctrl+U Xóa  Enter Lưu ô này  Esc Hủy",
                "Ctrl+U Clear  Enter Save  Esc Cancel"
            ),
        ),
        Modal::Review(_) => (
            tr!("Kiểm tra giao dịch", "Review the trade"),
            25,
            tr!(
                "↑↓ Cuộn  Y Đồng ý  N Từ chối  Esc Quay lại",
                "↑↓ Scroll  Y Accept  N Decline  Esc Back"
            ),
        ),
        Modal::Confirm { .. } => (
            tr!("Xác nhận", "Confirm"),
            12,
            tr!(
                "Bấm nút, hoặc Enter / Esc",
                "Click a button, or press Enter / Esc"
            ),
        ),
        Modal::Results => (
            tr!("Kết quả ván", "Results"),
            17,
            tr!("Esc Quay lại", "Esc Back"),
        ),
    };
    let width_cap = match modal {
        Modal::Bid { .. } | Modal::Confirm { .. } => 54,
        Modal::Input { .. } => 45,
        _ => 72,
    };
    let width = area.width.saturating_sub(2).min(width_cap);
    let height = area.height.saturating_sub(2).min(cap);
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    dim_table(frame, area);
    frame.render_widget(Clear, rect);
    let inner = panel(frame, rect, title, GOLD);
    let error = app.message.as_deref().or(app.save_error.as_deref());
    // The key hints keep clear of the close button: they wrap beside it instead
    // of running underneath.
    let show_close = inner.width >= 20 && !matches!(modal, Modal::Confirm { .. });
    let close_label = tr!(" Esc Đóng ", " Esc Close ");
    let close_w = close_label.chars().count() as u16;
    let keys_w = if show_close {
        inner.width.saturating_sub(close_w + 1)
    } else {
        inner.width
    };
    let lines = pack_hints(keys, usize::from(keys_w));
    let key_rows = (lines.len() as u16).clamp(1, 3);
    let hints = Paragraph::new(lines.join("\n")).style(color(MUTED));
    let [content, feedback, footer] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(u16::from(error.is_some())),
        Constraint::Length(key_rows),
    ])
    .areas(inner);
    frame.render_widget(hints, Rect::new(footer.x, footer.y, keys_w, footer.height));
    if show_close {
        let close = Rect::new(
            footer.right().saturating_sub(close_w),
            footer.bottom().saturating_sub(1),
            close_w,
            1,
        );
        frame.render_widget(Paragraph::new(highlight(close_label, PAPER)), close);
        hits.control(close, Target::Key(crossterm::event::KeyCode::Esc));
    }
    if let Some(error) = error {
        frame.render_widget(Paragraph::new(error).style(bold(RUBY)), feedback);
    }
    let game = &app.game;
    match modal {
        Modal::Setup {
            settings,
            count,
            selected,
            ..
        } => {
            let rows = settings.iter().take(*count).map(|p| {
                let (token_name, token, hex) = TOKENS[p.token];
                let role = if p.bot {
                    tr!("Máy", "Bot")
                } else {
                    tr!("Người", "Human")
                };
                Line::from(vec![
                    highlight(format!(" {token} "), rgb(hex)),
                    Span::raw(format!(
                        " {role:5}  {:20}  {}",
                        p.name,
                        token_name[crate::lang::idx()]
                    )),
                ])
            });
            let rules = app.prefs.rules;
            let flag = |on: bool| {
                if on {
                    highlight(tr!(" BẬT ", " ON  "), MINT)
                } else {
                    highlight(tr!(" TẮT ", " OFF "), rgb(0x6b7d7a))
                }
            };
            let rule_rows = [
                Line::from(vec![
                    flag(rules.land_upgrade),
                    Span::raw(tr!(
                        "  Đáp ô của mình thì được nâng cấp (Cờ tỉ phú)",
                        "  Land on your own street to upgrade it (Vietnamese)"
                    )),
                ]),
                Line::from(vec![
                    flag(rules.set_build),
                    Span::raw(tr!(
                        "  Đủ bộ màu thì xây từ xa, lúc nào cũng được (cổ điển)",
                        "  Full colour set: build from anywhere, any time (classic)"
                    )),
                ]),
                Line::from(vec![
                    flag(rules.jackpot),
                    Span::raw(tr!(
                        "  Hũ Đỗ xe miễn phí: thuế và phạt dồn vào hũ",
                        "  Free Parking jackpot: taxes and fines pile up"
                    )),
                ]),
                Line::from(vec![
                    flag(rules.double_go),
                    Span::raw(tr!(
                        "  Dừng đúng Xuất phát nhận lương gấp đôi",
                        "  Land exactly on GO for double salary"
                    )),
                ]),
                Line::from(vec![
                    flag(rules.skip),
                    Span::raw(tr!(
                        "  Đáp ô trống được bỏ qua, không bắt đấu giá",
                        "  Skip an unowned square without an auction"
                    )),
                ]),
                Line::from(vec![
                    flag(rules.pass_out),
                    Span::raw(tr!(
                        "  Bỏ qua khi đấu giá là rời hẳn cuộc đấu giá",
                        "  Passing in an auction leaves it for good"
                    )),
                ]),
                Line::from(vec![
                    highlight(format!(" {} ", money(rules.start_cash)), GOLD),
                    Span::raw(tr!("  ‹ Tiền khởi đầu ›", "  ‹ Starting cash ›")),
                ]),
            ];
            let all_rows: Vec<_> = std::iter::once(Line::from(tr!(
                format!("Số người chơi:  ‹ {count} ›"),
                format!("Players:  ‹ {count} ›")
            )))
            .chain(rows)
            .chain(rule_rows)
            .collect();
            let [list, note] = Layout::vertical([
                Constraint::Length(all_rows.len() as u16),
                Constraint::Min(0),
            ])
            .areas(content);
            menu(frame, list, &all_rows, *selected);
            menu_hits(hits, list, all_rows.len(), *selected, false);
            // A click on a rule flips it.
            let first_rule = *count + 1;
            for rule in 0..crate::app::RULE_ROWS {
                let row = first_rule + rule;
                if list.height as usize > row {
                    hits.control(
                        Rect::new(list.x, list.y + row as u16, list.width, 1),
                        Target::Row(row, Some(crossterm::event::KeyCode::Char(' '))),
                    );
                }
            }
            let hint = if matches!(game.phase, Phase::Opening | Phase::Won(_)) {
                tr!(
                    "Chuyền bàn phím khi tới lượt người khác.",
                    "Pass the keyboard and mouse when the turn changes."
                )
            } else {
                tr!(
                    "Enter tạo ván mới và thay bản lưu đang chơi.",
                    "Enter starts a new game and replaces the current save."
                )
            };
            frame.render_widget(
                Paragraph::new(hint)
                    .style(color(MUTED))
                    .wrap(Wrap { trim: false }),
                note,
            );
            let bar = Rect::new(note.x, note.bottom().saturating_sub(1), note.width, 1);
            let labels = [
                tr!("− Ghế", "− Seat"),
                tr!("+ Ghế", "+ Seat"),
                tr!("Người/Máy", "Human/Bot"),
                tr!("Đổi tên", "Rename"),
                tr!("Bắt đầu", "Start"),
            ];
            let mut x = bar.x;
            for (label, action) in labels.into_iter().zip([
                SetupAction::Count(-1),
                SetupAction::Count(1),
                SetupAction::Toggle,
                SetupAction::Name,
                SetupAction::Start,
            ]) {
                let width = label.chars().count() as u16 + 2;
                let button = Rect::new(x, bar.y, width, 1);
                frame.render_widget(
                    Paragraph::new(highlight(format!(" {label} "), PAPER)),
                    button,
                );
                hits.control(button, Target::Setup(action));
                x += width + 1;
            }
        }
        Modal::Lobby => lobby(frame, content, app, hits),
        Modal::Settings(selected) => {
            let on = |on: bool| {
                if on {
                    tr!("Bật", "On")
                } else {
                    tr!("Tắt", "Off")
                }
            };
            let bar = |volume: u8| {
                let filled = usize::from(volume / 10);
                format!(
                    "{}{} {volume}%",
                    "█".repeat(filled),
                    "░".repeat(10 - filled)
                )
            };
            let audio = if app.audio.available() {
                ""
            } else {
                tr!("  (không có thiết bị âm thanh)", "  (no audio device)")
            };
            let rows = vec![
                Line::from(tr!(
                    "Ngôn ngữ        ‹ Tiếng Việt ›",
                    "Language       ‹ English ›"
                )),
                Line::from(tr!(
                    format!("Âm thanh       ‹ {} ›{audio}", on(app.prefs.sound)),
                    format!("Sound          ‹ {} ›{audio}", on(app.prefs.sound))
                )),
                Line::from(tr!(
                    format!("Âm lượng       ‹ {} ›", bar(app.prefs.volume)),
                    format!("Volume         ‹ {} ›", bar(app.prefs.volume))
                )),
                Line::from(tr!(
                    format!("Hoạt ảnh       ‹ {} ›", on(app.motion)),
                    format!("Animations     ‹ {} ›", on(app.motion))
                )),
                Line::from(tr!("Xong", "Done")),
            ];
            menu(frame, content, &rows, *selected);
            for (row, _) in rows.iter().enumerate() {
                if (row as u16) < content.height {
                    hits.control(
                        Rect::new(content.x, content.y + row as u16, content.width, 1),
                        Target::Row(row, Some(crossterm::event::KeyCode::Right)),
                    );
                }
            }
        }
        Modal::Board(selected) => {
            let rows: Vec<_> = BOARD
                .iter()
                .enumerate()
                .map(|(id, tile)| {
                    let tag = game.titles[id]
                        .owner
                        .map(|id| format!(" · {}", game.players[id].name()))
                        .unwrap_or_default();
                    Line::from(vec![
                        highlight(format!(" {:02} ", id + 1), tone(id)),
                        Span::raw(format!(" {}{tag}", tile.name())),
                    ])
                })
                .collect();
            menu(frame, content, &rows, *selected);
            menu_hits(hits, content, rows.len(), *selected, true);
        }
        Modal::Deed { tile, selected } => deed(frame, content, app, *tile, *selected, hits),
        Modal::Assets { owner, selected } => {
            let player = &game.players[*owner];
            let (_, token, hex) = TOKENS[player.settings.token];
            let rows: Vec<_> = game
                .asset_ids(*owner)
                .map(|id| {
                    Line::from(vec![
                        highlight(format!(" {:02} ", id + 1), tone(id)),
                        Span::raw(format!(
                            " {}  ·  {}",
                            BOARD[id].name(),
                            deed_status(game, id)
                        )),
                    ])
                })
                .collect();
            let [summary, list] =
                Layout::vertical([Constraint::Length(4), Constraint::Min(0)]).areas(content);
            let (houses, hotels) = game.inventory();
            text(
                frame,
                summary,
                vec![
                    Line::from(vec![
                        highlight(format!(" {token} "), rgb(hex)),
                        Span::styled(format!(" ‹ {} ›", player.name()), bold(TEXT)),
                    ]),
                    Line::from(tr!(
                        format!(
                            "{} tiền mặt  ·  {} thẻ ra tù",
                            money(player.cash),
                            player.cards.len()
                        ),
                        format!(
                            "{} cash  ·  {} jail cards",
                            money(player.cash),
                            player.cards.len()
                        )
                    )),
                    Line::styled(
                        tr!(
                            format!("Ngân hàng: {houses} nhà  ·  {hotels} khách sạn"),
                            format!("Bank: {houses} houses  ·  {hotels} hotels")
                        ),
                        color(MUTED),
                    ),
                ],
                0,
            );
            if rows.is_empty() {
                text(
                    frame,
                    list,
                    vec![Line::styled(
                        tr!("Chưa có giấy chủ quyền.", "No deeds yet."),
                        color(MUTED),
                    )],
                    0,
                );
            } else {
                menu(frame, list, &rows, *selected);
                menu_hits(hits, list, rows.len(), *selected, true);
            }
        }
        Modal::Log(offset) => {
            let mut lines = vec![];
            for entry in game.history.iter().skip(*offset) {
                lines.push(Line::from(vec![
                    Span::styled(format!("{:>3} │ ", entry.turn), bold(GOLD)),
                    Span::raw(entry.text.get()),
                ]));
                if !entry.detail.is_empty() {
                    lines.push(Line::styled(
                        format!("    │ {}", entry.detail),
                        color(MUTED),
                    ));
                }
                lines.push(Line::default());
            }
            text(frame, content, lines, 0);
        }
        Modal::Help(offset) => help(frame, content, *offset),
        Modal::Bid { target, input } => {
            let Phase::Auction(auction) = &game.phase else {
                return;
            };
            let actor = game.actor();
            let id = auction.targets(actor)[*target];
            let minimum = auction.minimum();
            let leader = auction.leader.as_ref().map_or_else(
                || tr!("Chưa có giá.", "No bids yet.").into(),
                |bid| {
                    tr!(
                        format!(
                            "{} đang dẫn đầu với {}.",
                            game.players[bid.player].name(),
                            money(bid.amount)
                        ),
                        format!(
                            "{} leads with {}.",
                            game.players[bid.player].name(),
                            money(bid.amount)
                        )
                    )
                },
            );
            let typed = if input.is_empty() {
                money(minimum)
            } else {
                format!("${input}")
            };
            let mut lines = vec![
                Line::styled(auction.lot.label(), bold(GOLD)),
                Line::styled(leader, color(MUTED)),
                Line::default(),
                Line::from(tr!(
                    format!(
                        "Người ra giá: {}  ·  Có {}",
                        game.players[actor].name(),
                        money(game.players[actor].cash)
                    ),
                    format!(
                        "Bidder: {}  ·  Has {}",
                        game.players[actor].name(),
                        money(game.players[actor].cash)
                    )
                )),
            ];
            if matches!(auction.lot, Lot::Building { .. }) {
                lines.push(Line::from(tr!(
                    format!("Ô xây: ‹ {} ›", BOARD[id].name()),
                    format!("Square: ‹ {} ›", BOARD[id].name())
                )));
            }
            lines.push(Line::from(vec![
                Span::raw(tr!("Giá đặt   ", "Your bid  ")),
                highlight(format!(" {typed} ▌ "), PAPER),
            ]));
            lines.push(Line::styled(
                tr!(
                    format!("Tối thiểu {}", money(minimum)),
                    format!("Minimum {}", money(minimum))
                ),
                color(MUTED),
            ));
            text(frame, content, lines, 0);
            let buttons = Rect::new(
                content.x,
                content.bottom().saturating_sub(1),
                content.width,
                1,
            );
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    highlight(" −10 ", PAPER),
                    Span::raw(" "),
                    highlight(" −1 ", PAPER),
                    Span::raw(" "),
                    highlight(" +1 ", PAPER),
                    Span::raw(" "),
                    highlight(" +10 ", PAPER),
                ])),
                buttons,
            );
            let mut x = buttons.x;
            for delta in [-10, -1, 1, 10] {
                hits.control(Rect::new(x, buttons.y, 4, 1), Target::Amount(delta));
                x += 5;
            }
            let place = Rect::new(buttons.x + 24, buttons.y, 11, 1);
            frame.render_widget(
                Paragraph::new(highlight(tr!(" Đặt giá ", " Place bid "), GOLD)),
                place,
            );
            hits.control(place, Target::Key(crossterm::event::KeyCode::Enter));
        }
        Modal::Trade { deal, selected } => {
            let rows: Vec<_> = trade_rows(game, deal)
                .into_iter()
                .map(|(_, label)| Line::raw(label))
                .collect();
            menu(frame, content, &rows, *selected);
            menu_hits(hits, content, rows.len(), *selected, true);
        }
        Modal::Input { field, input } => {
            let label = match field {
                InputField::Name(_) => tr!("Tên người chơi", "Player name"),
                InputField::Cash(_) => tr!("Tiền trao ($)", "Cash ($)"),
                InputField::OnlineName => tr!("Tên của bạn trong phòng", "Your name in the room"),
                InputField::Address => tr!(
                    "Địa chỉ phòng (ví dụ 192.168.1.5:7878 hoặc https://…)",
                    "Room address (e.g. 192.168.1.5:7878 or https://…)"
                ),
            };
            let mut lines = vec![
                Line::styled(label, bold(GOLD)),
                Line::from(highlight(format!(" {input} ▌ "), PAPER)),
            ];
            if matches!(field, InputField::Cash(_)) {
                lines.push(Line::from(vec![
                    highlight(" −10 ", PAPER),
                    Span::raw(" "),
                    highlight(" −1 ", PAPER),
                    Span::raw(" "),
                    highlight(" +1 ", PAPER),
                    Span::raw(" "),
                    highlight(" +10 ", PAPER),
                    Span::raw("   "),
                    highlight(tr!(" Lưu ", " Save "), GOLD),
                ]));
            }
            text(frame, content, lines, 0);
            if matches!(field, InputField::Cash(_)) {
                let row = Rect::new(content.x, content.y + 2, content.width, 1);
                let mut x = row.x;
                for delta in [-10, -1, 1, 10] {
                    hits.control(Rect::new(x, row.y, 4, 1), Target::Amount(delta));
                    x += 5;
                }
                hits.control(
                    Rect::new(x + 2, row.y, 6, 1),
                    Target::Key(crossterm::event::KeyCode::Enter),
                );
            }
        }
        Modal::Review(offset) => {
            let Phase::Trade(deal) = &game.phase else {
                return;
            };
            let mut lines = vec![
                Line::styled(
                    format!(
                        "{} → {}",
                        game.players[deal.a].name(),
                        game.players[deal.b].name()
                    ),
                    bold(GOLD),
                ),
                Line::default(),
            ];
            for (from, to, side) in [(deal.a, deal.b, &deal.left), (deal.b, deal.a, &deal.right)] {
                lines.push(Line::styled(
                    format!("{} trao", game.players[from].name()),
                    bold(MINT),
                ));
                describe_side(game, side, &mut lines);
                let fees = game.trade_fees(side);
                if fees > 0 {
                    lines.push(Line::styled(
                        tr!(
                            format!(
                                "{} trả ít nhất {} lãi thế chấp.",
                                game.players[to].name(),
                                money(fees)
                            ),
                            format!(
                                "{} pays at least {} mortgage interest.",
                                game.players[to].name(),
                                money(fees)
                            )
                        ),
                        color(RUBY),
                    ));
                }
                lines.push(Line::default());
            }
            let [body, controls] =
                Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(content);
            text(frame, body, lines, *offset);
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    highlight(tr!(" Y Đồng ý ", " Y Accept "), MINT),
                    Span::raw("   "),
                    highlight(tr!(" N Từ chối ", " N Decline "), RUBY),
                ])),
                controls,
            );
            hits.control(
                Rect::new(controls.x, controls.y, 11, 1),
                Target::Key(crossterm::event::KeyCode::Char('y')),
            );
            hits.control(
                Rect::new(controls.x + 14, controls.y, 12, 1),
                Target::Key(crossterm::event::KeyCode::Char('n')),
            );
        }
        Modal::Confirm { question, .. } => {
            // The question first, what it changes underneath.
            let lines = question
                .split('\n')
                .enumerate()
                .flat_map(|(index, part)| {
                    let style = if index == 0 { bold(TEXT) } else { color(MUTED) };
                    [Line::styled(part.to_owned(), style), Line::raw("")]
                })
                .collect();
            text(frame, content, lines, 0);
            let y = content.bottom().saturating_sub(1);
            let yes = tr!(" ✓ Xác nhận  Enter ", " ✓ Confirm  Enter ");
            let no = tr!(" ✕ Hủy  Esc ", " ✕ Cancel  Esc ");
            let yes_rect = Rect::new(content.x, y, yes.chars().count() as u16, 1);
            let no_rect = Rect::new(yes_rect.right() + 2, y, no.chars().count() as u16, 1);
            for (label, rect, key, tone) in [
                (yes, yes_rect, crossterm::event::KeyCode::Enter, GOLD),
                (no, no_rect, crossterm::event::KeyCode::Esc, PAPER),
            ] {
                let hover = app.pointer.point.is_some_and(|point| rect.contains(point));
                let bg = if hover {
                    mix(tone, rgb(0xffffff), 0.3)
                } else {
                    tone
                };
                frame.render_widget(Paragraph::new(highlight(label, bg)), rect);
                hits.control(rect, Target::Key(key));
            }
        }
        Modal::Results => {
            let Phase::Won(winner) = game.phase else {
                return;
            };
            let mut lines = vec![
                Line::from(highlight(
                    tr!(
                        format!("  {} thắng ván!  ", game.players[winner].name()),
                        format!("  {} wins!  ", game.players[winner].name())
                    ),
                    GOLD,
                )),
                Line::styled(
                    tr!(
                        format!(
                            "Lượt {}  ·  còn {}",
                            game.turn_no,
                            money(game.players[winner].cash)
                        ),
                        format!(
                            "Turn {}  ·  {} left",
                            game.turn_no,
                            money(game.players[winner].cash)
                        )
                    ),
                    color(MUTED),
                ),
                Line::default(),
            ];
            lines.extend(game.eliminated.iter().rev().enumerate().map(|(rank, &id)| {
                Line::from(tr!(
                    format!("{:2}. {}  ·  phá sản", rank + 2, game.players[id].name()),
                    format!("{:2}. {}  ·  bankrupt", rank + 2, game.players[id].name())
                ))
            }));
            text(frame, content, lines, 0);
        }
    }
}

fn dim_table(frame: &mut Frame, area: Rect) {
    use ratatui::style::Color;
    let dim = |color| match color {
        Color::Rgb(r, g, b) => {
            let shade = |a: u8, base: u8| ((u16::from(a) + 2 * u16::from(base)) / 3) as u8;
            Color::Rgb(shade(r, 16), shade(g, 29), shade(b, 30))
        }
        other => other,
    };
    let buffer = frame.buffer_mut();
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            let cell = &mut buffer[(x, y)];
            cell.fg = dim(cell.fg);
            cell.bg = dim(cell.bg);
        }
    }
}

fn deed(frame: &mut Frame, area: Rect, app: &App, id: Space, selected: usize, hits: &mut HitMap) {
    let game = &app.game;
    let tile = BOARD[id];
    let title = &game.titles[id];
    let actions = deed_actions(app, id);
    let [info, controls] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(actions.len() as u16)])
            .areas(area);
    let mut lines = vec![Line::from(vec![
        highlight(format!(" {:02} ", id + 1), tone(id)),
        Span::styled(format!(" {}", tile.name()), bold(TEXT)),
    ])];
    if tile.price > 0 {
        let owner = title
            .owner
            .map_or(tr!("Ngân hàng", "Bank"), |id| game.players[id].name());
        lines.extend([
            Line::styled(
                format!("{} · {owner} · {}", tile.label(), deed_status(game, id)),
                bold(MINT),
            ),
            Line::from(tr!(
                format!(
                    "Giá {}  ·  Thế chấp {}",
                    money(tile.price),
                    money(tile.mortgage())
                ),
                format!(
                    "Price {}  ·  Mortgage {}",
                    money(tile.price),
                    money(tile.mortgage())
                )
            )),
        ]);
        match tile.kind {
            Kind::Street(group, rates) => {
                lines.extend([
                    Line::from(tr!(
                        format!(
                            "Thuê đất: {}  ·  Đủ nhóm: {}",
                            money(rates[0]),
                            money(rates[0] * 2)
                        ),
                        format!(
                            "Rent: {}  ·  Full set: {}",
                            money(rates[0]),
                            money(rates[0] * 2)
                        )
                    )),
                    Line::from(tr!(
                        format!(
                            "1 nhà: {}   2: {}   3: {}",
                            money(rates[1]),
                            money(rates[2]),
                            money(rates[3])
                        ),
                        format!(
                            "1 house: {}   2: {}   3: {}",
                            money(rates[1]),
                            money(rates[2]),
                            money(rates[3])
                        )
                    )),
                    Line::from(tr!(
                        format!("4 nhà: {}   KS: {}", money(rates[4]), money(rates[5])),
                        format!("4 houses: {}   Hotel: {}", money(rates[4]), money(rates[5]))
                    )),
                    Line::styled(
                        tr!(
                            format!("Phí xây: {} mỗi công trình", money(group.cost())),
                            format!("Building cost: {} each", money(group.cost()))
                        ),
                        color(MUTED),
                    ),
                ]);
                if let Some(owner) = title.owner {
                    let rent = game.rent(id, 0, false);
                    let next = if game.assets(id, owner).build.is_some() {
                        tr!(
                            format!(
                                " → {} nếu xây; còn {}",
                                money(rates[title.level() + 1]),
                                money(game.players[owner].cash - group.cost())
                            ),
                            format!(
                                " → {} if you build; {} left",
                                money(rates[title.level() + 1]),
                                money(game.players[owner].cash - group.cost())
                            )
                        )
                    } else {
                        String::new()
                    };
                    lines.push(Line::styled(
                        tr!(
                            format!("Thuê hiện tại: {}{next}", money(rent)),
                            format!("Rent now: {}{next}", money(rent))
                        ),
                        bold(GOLD),
                    ));
                }
            }
            Kind::Rail => {
                lines.push(Line::from(tr!(
                    "Tiền thuê theo số ga sở hữu:",
                    "Rent by railroads owned:"
                )));
                lines.push(Line::from("1: $25   2: $50   3: $100   4: $200"));
                if title.owner.is_some() {
                    lines.push(Line::styled(
                        tr!(
                            format!("Thuê hiện tại: {}", money(game.rent(id, 0, false))),
                            format!("Rent now: {}", money(game.rent(id, 0, false)))
                        ),
                        bold(GOLD),
                    ));
                }
            }
            Kind::Utility => {
                lines.push(Line::from(tr!(
                    "1 tiện ích: 4 × tổng xúc xắc",
                    "1 utility: 4 × the dice"
                )));
                lines.push(Line::from(tr!(
                    "2 tiện ích: 10 × tổng xúc xắc",
                    "2 utilities: 10 × the dice"
                )));
                if title.owner.is_some() {
                    let factor = game.rent(id, 1, false);
                    let rent = if factor == 0 {
                        "$0".into()
                    } else {
                        tr!(
                            format!("{factor} × tổng xúc xắc"),
                            format!("{factor} × the dice")
                        )
                    };
                    lines.push(Line::styled(
                        tr!(
                            format!("Thuê hiện tại: {rent}"),
                            format!("Rent now: {rent}")
                        ),
                        bold(GOLD),
                    ));
                }
            }
            _ => {}
        }
    } else {
        let note = match tile.kind {
            Kind::Go => tr!(
                format!(
                    "Nhận {} khi tới hoặc đi qua ô này theo hướng tiến.",
                    money(SALARY)
                ),
                format!(
                    "Collect {} when you land on or pass this square.",
                    money(SALARY)
                )
            ),
            Kind::Draw(deck) => tr!(
                format!(
                    "Rút thẻ ở bộ {}. Giữ thẻ ra tù; các thẻ khác về cuối bộ.",
                    deck.label()
                ),
                format!(
                    "Draw a {} card. Keep jail cards; others go to the bottom.",
                    deck.label()
                )
            ),
            Kind::Tax(amount) => tr!(
                format!("Nộp {} thuế cho ngân hàng.", money(amount)),
                format!("Pay {} tax to the bank.", money(amount))
            ),
            Kind::Jail => tr!(
                format!(
                    "Ghé thăm không mất tiền. Nếu bị giam, trả {}, dùng thẻ hoặc tung đôi để ra tù.",
                    money(BAIL)
                ),
                format!(
                    "Visiting is free. In jail, pay {}, use a card or roll doubles to get out.",
                    money(BAIL)
                )
            ),
            Kind::GoToJail => tr!(
                "Đi thẳng vào tù và kết thúc lượt, không qua Xuất phát.",
                "Go straight to jail and end your turn; do not pass GO."
            )
            .into(),
            Kind::Parking => tr!(
                "Nghỉ chân. Không phải trả tiền hay nhận thưởng.",
                "A free rest. Nothing to pay or collect."
            )
            .into(),
            _ => unreachable!(),
        };
        lines.push(Line::from(note));
    }
    let visitors = game
        .active()
        .filter(|&p| game.players[p].pos == id)
        .map(|p| game.players[p].name())
        .collect::<Vec<_>>();
    if !visitors.is_empty() {
        lines.push(Line::styled(
            tr!(
                format!("Đang ở đây: {}", visitors.join(", ")),
                format!("Here now: {}", visitors.join(", "))
            ),
            color(MUTED),
        ));
    }
    text(frame, info, lines, 0);
    let rows: Vec<_> = actions
        .into_iter()
        .map(|(label, _)| Line::raw(label))
        .collect();
    menu(frame, controls, &rows, selected);
    menu_hits(hits, controls, rows.len(), selected, true);
}

fn deed_status(game: &Game, id: Space) -> String {
    let deed = &game.titles[id];
    match deed.level() {
        _ if deed.mortgaged => tr!("đã thế chấp", "mortgaged").into(),
        0 if deed.owner.is_none() => tr!("chưa bán", "unsold").into(),
        0 if BOARD[id].group().is_none() => tr!("đang cho thuê", "renting").into(),
        0 => tr!("đất trống", "vacant").into(),
        5 => tr!("1 khách sạn", "1 hotel").into(),
        count => super::houses(count),
    }
}

fn describe_side(game: &Game, side: &TradeSide, lines: &mut Vec<Line<'static>>) {
    if *side == TradeSide::default() {
        lines.push(Line::styled(
            tr!("  Không trao tài sản.", "  Nothing."),
            color(MUTED),
        ));
    }
    if side.cash > 0 {
        lines.push(Line::from(tr!(
            format!("  {} tiền mặt", money(side.cash)),
            format!("  {} cash", money(side.cash))
        )));
    }
    for &id in &side.titles {
        let note = if game.titles[id].mortgaged {
            tr!(" (thế chấp)", " (mortgaged)")
        } else {
            ""
        };
        lines.push(Line::from(format!("  {}{note}", BOARD[id].name())));
    }
    for &id in &side.cards {
        lines.push(Line::from(format!(
            "  {} · {}",
            CARDS[id].title(),
            Card::deck(id).label()
        )));
    }
}

fn help(frame: &mut Frame, area: Rect, offset: usize) {
    let rules = [
        (
            tr!("Bắt đầu", "Start"),
            tr!(
                "Mỗi người có $1.500. Số cao nhất đi trước; nếu hòa thì tung lại. Người cuối cùng chưa phá sản thắng.",
                "Everyone starts with $1,500. The highest roll goes first; ties roll again. The last player who isn't bankrupt wins."
            ),
        ),
        (
            tr!("Đi quân", "Moving"),
            tr!(
                "Tung hai xúc xắc. Space đi một ô, Enter có thể đi hết. Chỉ ô đích kích hoạt hiệu ứng. Đến hoặc qua Xuất phát được $200. Tung đôi được tung thêm; ba lần đôi liên tiếp vào tù.",
                "Roll two dice, then drag your pawn or press Space for one square or Enter for all of them. Only the last square counts. Landing on or passing GO pays $200. Doubles roll again; three in a row go to jail."
            ),
        ),
        (
            tr!("Giấy chủ quyền", "Deeds"),
            tr!(
                "Mua ở giá niêm yết, bỏ qua (đất vẫn thuộc ngân hàng), hoặc mở đấu giá từ $10. Sau giá mới, những người khác có thể ra giá lại. Thuê được trừ tự động; ô thế chấp không thu thuê.",
                "Buy at the printed price, skip it (it stays with the bank), or auction it from $10. After a new bid the others may bid again. Rent is collected automatically; mortgaged squares collect none."
            ),
        ),
        (
            tr!("Xây & bán", "Building"),
            tr!(
                "Chỉ nâng cấp được khi đáp đúng vào ô đất của mình: mỗi lần đáp thêm một nhà, không cần đủ bộ màu. Sau bốn nhà thì lên khách sạn. Luật cổ điển (tắt sẵn, bật trong Ván mới): đủ bộ màu thì xây từ xa bất cứ lúc nào trong lượt. Bán nhà được bất cứ lúc nào trong lượt của bạn.",
                "You upgrade a street only by landing on it: one house each time, no full colour set needed. After four houses comes a hotel. The classic rule (off; turn it on in New game) lets a full colour set build from anywhere, any time in your turn. Selling buildings is allowed any time in your turn."
            ),
        ),
        (
            tr!("Tù & thẻ", "Jail & cards"),
            tr!(
                "Ra tù với $50, thẻ ra tù hoặc một lần tung đôi. Sau lần thử thứ ba không thành công, trả $50 rồi đi theo điểm vừa tung. Ô đỗ xe miễn phí không thưởng.",
                "Leave jail by paying $50, using a card or rolling doubles. After a third failed try, pay $50 and move by that roll. Free Parking pays nothing."
            ),
        ),
        (
            tr!("Tài sản & nợ", "Property & debt"),
            tr!(
                "Thế chấp được bất cứ lúc nào trong lượt của bạn (bấm ô của bạn rồi Thế chấp), không chỉ khi mắc nợ. Bán công trình, thế chấp hoặc đổi tài sản để huy động tiền. Nhận tài sản thế chấp thì trả 10% tiền lãi hoặc chuộc ngay. Phá sản sẽ chuyển tài sản cho chủ nợ.",
                "Mortgage any time in your own turn (click your square, then Mortgage), not only when in debt. Sell buildings, mortgage or trade to raise cash. Receiving a mortgaged deed costs 10% interest or an immediate unmortgage. Bankruptcy hands everything to the creditor."
            ),
        ),
        (
            tr!("Duyệt bàn", "Browsing"),
            tr!(
                "↑↓ đổi ô, ←→ chọn lựa chọn trên phiếu lượt, ô vừa đáp tự hiện thẻ đất, Home về ô đang xử lý, I xem thẻ. B mở cả danh mục, M mở tài sản, T soạn giao dịch, L mở sổ ván.",
                "Hover or ↑↓ to browse squares, ←→ picks a turn choice, the landed square shows its deed on its own, Home to return, I for the deed. B lists every square, M opens property, T starts a trade, L opens the log, G switches language."
            ),
        ),
    ];
    let lines = rules
        .into_iter()
        .flat_map(|(title, body)| {
            [
                Line::styled(title, bold(GOLD)),
                Line::from(body),
                Line::default(),
            ]
        })
        .collect();
    text(frame, area, lines, offset);
}

fn menu_hits(hits: &mut HitMap, area: Rect, len: usize, selected: usize, activate: bool) {
    let h = usize::from(area.height);
    let start = selected.saturating_sub(h / 2).min(len.saturating_sub(h));
    for y in start..len.min(start + h) {
        let row = Rect::new(area.x, area.y + (y - start) as u16, area.width, 1);
        let key = activate.then_some(crossterm::event::KeyCode::Enter);
        hits.control(row, Target::Row(y, key));
    }
}

fn menu(frame: &mut Frame, area: Rect, rows: &[Line<'_>], selected: usize) {
    let h = usize::from(area.height);
    let start = selected
        .saturating_sub(h / 2)
        .min(rows.len().saturating_sub(h));
    for (y, line) in rows.iter().enumerate().skip(start).take(h) {
        let selected = y == selected;
        let y = area.y + (y - start) as u16;
        let row = Rect::new(area.x, y, area.width, 1);
        let mut spans = Vec::with_capacity(line.spans.len() + 1);
        if selected {
            surface(frame, row, PANEL);
            spans.push(highlight("› ", PAPER));
        } else {
            spans.push(Span::raw("  "));
        }
        spans.extend(line.spans.iter().cloned());
        frame.render_widget(
            Paragraph::new(Line::from(spans)).style(Style::new().fg(TEXT).add_modifier(
                if selected {
                    ratatui::style::Modifier::BOLD
                } else {
                    ratatui::style::Modifier::empty()
                },
            )),
            row,
        );
    }
}

fn text(frame: &mut Frame, area: Rect, lines: Vec<Line<'_>>, offset: usize) {
    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    let max_offset = paragraph
        .line_count(area.width)
        .saturating_sub(usize::from(area.height));
    frame.render_widget(paragraph.scroll((offset.min(max_offset) as u16, 0)), area);
}

/// The online room before the game: where to find it and who is in it.
fn lobby(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    use crate::app::online::Link;
    use crate::net::wire::SeatState;
    let Some(net) = app.net.as_ref() else {
        return;
    };
    let mut lines = vec![];
    let link = match &net.link {
        Link::Connecting => Line::styled(tr!("◌ Đang kết nối…", "◌ Connecting…"), bold(GOLD)),
        Link::Connected => Line::styled(tr!("● Đã kết nối", "● Connected"), bold(MINT)),
        Link::Closed(why) => Line::styled(
            tr!(
                format!("✕ {why} Đang thử lại…"),
                format!("✕ {why} Retrying…")
            ),
            bold(RUBY),
        ),
    };
    lines.push(link);
    if net.host {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            tr!(
                "Gửi cho bạn bè một trong các địa chỉ:",
                "Send your friends one of these addresses:"
            ),
            bold(TEXT),
        ));
        for address in &net.share {
            lines.push(Line::from(vec![
                Span::raw("  "),
                highlight(format!(" {address} "), PAPER),
            ]));
        }
        let port = net.server.as_ref().map_or(0, |server| server.port);
        lines.push(Line::styled(
            tr!(
                format!("Qua Internet: cloudflared tunnel --url http://localhost:{port}"),
                format!("Over the Internet: cloudflared tunnel --url http://localhost:{port}")
            ),
            color(MUTED),
        ));
        lines.push(Line::styled(
            tr!(
                format!("  hoặc ngrok http {port}, rồi gửi địa chỉ https://… nó in ra"),
                format!("  or ngrok http {port}, then send the https://… address it prints")
            ),
            color(MUTED),
        ));
    } else if let Some(address) = net.share.first() {
        lines.push(Line::styled(
            tr!(format!("Phòng: {address}"), format!("Room: {address}")),
            color(MUTED),
        ));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        tr!(
            format!(
                "Người chơi ({}/6) · ai vào phòng thì có ghế",
                net.seats.len()
            ),
            format!(
                "Players ({}/6) · everyone who joins gets a seat",
                net.seats.len()
            )
        ),
        bold(TEXT),
    ));
    let first_seat = lines.len() as u16;
    for info in &net.seats {
        let (_, token, hex) = TOKENS[info.token % TOKENS.len()];
        let (state, tone) = match info.state {
            SeatState::Open => (tr!("trống", "open"), MUTED),
            SeatState::Online => (tr!("đang ở đây", "here"), MINT),
            SeatState::Away => (tr!("mất kết nối", "away"), RUBY),
            SeatState::Bot => (tr!("máy", "bot"), MUTED),
        };
        let host = if info.host {
            tr!(" (chủ phòng)", " (host)")
        } else {
            ""
        };
        lines.push(Line::from(vec![
            highlight(format!(" {token} "), rgb(hex)),
            Span::styled(format!(" {}{host}", info.name), bold(TEXT)),
            Span::styled(format!("  · {state}"), color(tone)),
        ]));
    }
    if net.seats.is_empty() {
        lines.push(Line::styled(
            tr!("  Đang vào phòng…", "  Taking a seat…"),
            color(MUTED),
        ));
    }
    lines.push(Line::raw(""));
    let rows = lines.len() as u16;
    let widths: Vec<u16> = lines.iter().map(|line| line.width() as u16).collect();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
    use crossterm::event::KeyCode;
    let button =
        |frame: &mut Frame, hits: &mut HitMap, x: u16, y: u16, label: &str, key: KeyCode, tone| {
            let rect = Rect::new(x, y, label.chars().count() as u16, 1);
            if rect.right() > area.right() || y >= area.bottom() {
                return x;
            }
            let hover = app.pointer.point.is_some_and(|point| rect.contains(point));
            let bg = if hover {
                mix(tone, rgb(0xffffff), 0.35)
            } else {
                tone
            };
            frame.render_widget(Paragraph::new(highlight(label.to_owned(), bg)), rect);
            hits.control(rect, Target::Key(key));
            rect.right() + 1
        };
    // Your own row carries its controls: rename and change token.
    if let Some(seat) = net.seat
        && seat < net.seats.len()
    {
        let row = first_seat + seat as u16;
        let (y, x) = (area.y + row, area.x + widths[usize::from(row)] + 2);
        let x = button(
            frame,
            hits,
            x,
            y,
            tr!(" ✎ Đổi tên ", " ✎ Rename "),
            KeyCode::Char('n'),
            GOLD,
        );
        let x = button(frame, hits, x, y, " ‹ ", KeyCode::Left, PAPER);
        let x = button(
            frame,
            hits,
            x,
            y,
            tr!(" Quân ", " Token "),
            KeyCode::Right,
            PAPER,
        );
        button(frame, hits, x, y, " › ", KeyCode::Right, PAPER);
    }
    let y = area.y + rows.min(area.height.saturating_sub(1));
    if net.host {
        let mut x = area.x;
        x = button(frame, hits, x, y, " + Bot ", KeyCode::Char('+'), PAPER);
        x = button(frame, hits, x, y, " − Bot ", KeyCode::Char('-'), PAPER);
        if net.seats.len() >= 2 {
            let label = tr!(" ▶ Bắt đầu ván ", " ▶ Start the game ");
            button(frame, hits, x + 1, y, label, KeyCode::Enter, GOLD);
        } else {
            frame.render_widget(
                Paragraph::new(tr!(
                    " Cần ít nhất 2 người: chờ bạn bè vào hoặc thêm bot",
                    " Needs 2 players: wait for friends or add a bot"
                ))
                .style(color(MUTED)),
                Rect::new(x, y, area.right().saturating_sub(x), 1),
            );
        }
    } else {
        frame.render_widget(
            Paragraph::new(tr!(
                "Chờ chủ phòng bắt đầu…",
                "Waiting for the host to start…"
            ))
            .style(bold(GOLD)),
            Rect::new(area.x, y, area.width, 1),
        );
    }
}

/// Lays out key hints such as "↑↓ Select  Enter Start" in lines of `width`
/// columns. Hints are separated by two spaces and never split, so a key is
/// never left at the end of one line with its meaning on the next.
fn pack_hints(keys: &str, width: usize) -> Vec<String> {
    let mut lines = vec![];
    for row in keys.split('\n') {
        let mut line = String::new();
        for hint in row
            .split("  ")
            .map(str::trim)
            .filter(|hint| !hint.is_empty())
        {
            let needed =
                line.chars().count() + if line.is_empty() { 0 } else { 2 } + hint.chars().count();
            if !line.is_empty() && needed > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push_str("  ");
            }
            line.push_str(hint);
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::pack_hints;

    #[test]
    fn key_hints_wrap_between_hints_never_inside_one() {
        let keys =
            "↑↓ Select  ←→ Seats / token / rule  Space Human/Bot  N Name\nEnter Start  ·  Esc Back";
        assert_eq!(
            pack_hints(keys, 56),
            [
                "↑↓ Select  ←→ Seats / token / rule  Space Human/Bot",
                "N Name",
                "Enter Start  ·  Esc Back"
            ]
        );
        assert_eq!(pack_hints("Esc Back", 40), ["Esc Back"]);
    }
}
