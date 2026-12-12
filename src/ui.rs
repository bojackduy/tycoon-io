mod art;
mod board;
mod font;
mod modal;
mod pixel;
mod popup;
mod table;
mod title;

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Padding, Paragraph, Wrap},
};

use crate::app::{App, HitMap, ROLL_TICK, Target, deed_actions};
use crate::data::{BOARD, TOKENS, money};
use crate::game::{Game, Phase};
use pixel::mix;

const BACK: Color = rgb(0x101d1e);
const FELT: Color = rgb(0x183033);
const PANEL: Color = rgb(0x203c3e);
const PAPER: Color = rgb(0xffedcc);
const INK: Color = rgb(0x142829);
const TEXT: Color = rgb(0xf2ecd9);
const MUTED: Color = rgb(0xa1bbaf);
const LINE: Color = rgb(0x567471);
const GOLD: Color = rgb(0xf2c477);
const RUBY: Color = rgb(0xfb9a84);
const MINT: Color = rgb(0x9de3bd);

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn color(fg: Color) -> Style {
    Style::new().fg(fg)
}

fn bold(fg: Color) -> Style {
    color(fg).add_modifier(Modifier::BOLD)
}

fn surface(frame: &mut Frame, area: Rect, bg: Color) {
    frame.render_widget(Block::default().style(Style::new().bg(bg).fg(TEXT)), area);
}

fn panel(frame: &mut Frame, area: Rect, title: &str, accent: Color) -> Rect {
    let frame_box = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(Line::styled(format!(" {title} "), bold(accent)))
        .border_style(color(LINE))
        .style(color(TEXT).bg(FELT))
        .padding(Padding::horizontal(1));
    let inner = frame_box.inner(area);
    frame.render_widget(frame_box, area);
    inner
}

fn highlight(label: impl Into<String>, bg: Color) -> Span<'static> {
    Span::styled(label.into(), bold(INK).bg(bg))
}

/// A glyph and colour for a journal line, so events read at a glance.
pub fn entry_mark(text: &str) -> (&'static str, Color) {
    // Journal lines may be in either language (old saves, imported games).
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&["phá sản", "bankrupt"]) {
        // keep
        ("✖", RUBY)
    } else if has(&["thắng ván", "wins the game"]) {
        // keep
        ("★", GOLD)
    } else if has(&[" tung ", " rolls ", "Roll for", "Opening roll"]) || text.starts_with("Tung") {
        // keep
        ("●", GOLD)
    } else if has(&["tù", "jail", "Jail"]) {
        // keep
        ("▥", rgb(0xdcb596))
    } else if has(&[" xây ", "công trình", " builds ", "building"]) {
        // keep
        ("⌂", rgb(0x57c27a))
    } else if has(&["rút thẻ", " draws "]) {
        // keep
        ("?", rgb(0xffaa8f))
    } else if has(&["giao dịch", "trade"]) {
        // keep
        ("⇄", rgb(0x94acf0))
    } else if has(&[
        " mua ",
        "đấu giá",
        "Đấu giá",
        "đặt giá",
        " buys ",
        "uction",
        " bids ",
    ]) {
        // keep
        ("▣", GOLD)
    } else if has(&[" nhận ", " receives "]) {
        // keep
        ("$", MINT)
    } else if has(&[" trả ", "cần huy động", " pays ", " must raise "]) {
        // keep
        ("$", RUBY)
    } else if has(&["Đến lượt", "đi trước", "'s turn", " goes first"]) {
        // keep
        ("▶", TEXT)
    } else {
        ("›", MUTED)
    }
}

fn pulse(app: &App) -> f32 {
    if app.motion {
        // Quantized to quarters and slowed: the glow breathes in a few
        // visible steps instead of changing colour every frame.
        let v = (app.fx.seconds() * 2.2).sin() * 0.5 + 0.5;
        (v * 4.0).round() / 4.0
    } else {
        0.5
    }
}

fn shown_cash(app: &App, seat: usize) -> i64 {
    app.fx
        .cash
        .get(seat)
        .map_or(app.game.players[seat].cash, |cash| cash.round() as i64)
}

/// Shortens `text` to `width` columns without losing what matters most: the
/// last ` · ` part (usually an amount) stays whole while earlier parts shrink
/// or drop out first.
pub fn squeeze(text: &str, width: usize) -> String {
    let len = |s: &str| s.chars().count();
    if len(text) <= width {
        return text.to_owned();
    }
    let mut parts: Vec<String> = text.split(" · ").map(str::to_owned).collect();
    while parts.len() > 1 {
        let rest: usize = parts[1..].iter().map(|part| len(part) + 3).sum();
        let keep = width.saturating_sub(rest);
        if keep >= 5 {
            let head: String = parts[0].chars().take(keep - 1).collect();
            parts[0] = format!("{}…", head.trim_end());
            return parts.join(" · ");
        }
        parts.remove(0);
    }
    let only = &parts[0];
    if len(only) <= width {
        return only.clone();
    }
    let cut: String = only.chars().take(width.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// "1 house", "3 houses" (in Vietnamese the noun does not change).
pub fn houses(count: usize) -> String {
    match count {
        1 => tr!("1 nhà", "1 house").to_owned(),
        n => tr!(format!("{n} nhà"), format!("{n} houses")),
    }
}

pub fn put(frame: &mut Frame, area: Rect, dy: u16, line: Line<'_>) {
    if dy < area.height && area.width > 0 {
        frame
            .buffer_mut()
            .set_line(area.x, area.y + dy, &line, area.width);
    }
}

pub fn fits(area: Rect) -> bool {
    area.width >= 40 && area.height >= 18
}

pub fn draw(frame: &mut Frame, app: &App, hits: &mut HitMap) {
    let screen = frame.area();
    surface(frame, screen, BACK);
    if !fits(screen) {
        frame.render_widget(
            Paragraph::new(
                [
                    "tycoon-io",
                    tr!(
                        "Cần cửa sổ ít nhất 40 × 18.",
                        "The window must be at least 40 × 18."
                    ),
                    tr!("Q Thoát", "Q Quit"),
                ]
                .join("\n"),
            )
            .centered()
            .style(color(GOLD))
            .wrap(Wrap { trim: false }),
            screen,
        );
        return;
    }
    // Before an online game starts there is no board yet: the lobby floats
    // over the menu's backdrop.
    if app.net.as_ref().is_some_and(|net| !net.started) && app.title.is_none() {
        title::backdrop(frame, screen, app.fx.seconds(), app.motion);
        if let Some(dialog) = app.modals.last() {
            modal::draw(frame, screen, app, dialog, hits);
        }
        return;
    }
    if app.title.is_some() {
        title::draw(frame, screen, app, hits);
        if let Some(dialog) = app.modals.last() {
            modal::draw(frame, screen, app, dialog, hits);
        }
        return;
    }
    let area = Rect::new(
        screen.x + screen.width.saturating_sub(164) / 2,
        screen.y + screen.height.saturating_sub(62) / 2,
        screen.width.min(164),
        screen.height.min(62),
    );
    let area = Rect::new(area.x + 1, area.y, area.width - 2, area.height);
    if table::fits(area) {
        table::draw(frame, area, app, hits);
        popup::draw(frame, area, app, hits);
        if let Some(dialog) = app.modals.last() {
            modal::draw(frame, area, app, dialog, hits);
        }
        return;
    }
    let header_h = if area.height >= 30 { 3 } else { 2 };
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(header_h),
        Constraint::Min(0),
        Constraint::Length(3),
    ])
    .areas(area);
    masthead(frame, header, app);
    let full = body.width >= 110 && body.height >= 35;
    if full {
        let desk_w = (body.width / 3)
            .clamp(30, 38)
            .min(body.width.saturating_sub(80));
        let [table, _, desk] = Layout::horizontal([
            Constraint::Min(82),
            Constraint::Length(1),
            Constraint::Length(desk_w),
        ])
        .areas(body);
        board::draw(frame, table, app, hits);
        sidebar(frame, desk, app, hits, true);
    } else if body.width >= 74 && body.height >= 18 {
        let [table, _, desk] = Layout::horizontal([
            Constraint::Min(42),
            Constraint::Length(1),
            Constraint::Length(31),
        ])
        .areas(body);
        let [left, bottom] =
            Layout::vertical([Constraint::Length(15), Constraint::Min(0)]).areas(table);
        board::strip(frame, left, app, hits);
        if bottom.height >= 4 {
            deed_line(frame, bottom, app, hits, true);
        }
        sidebar(frame, desk, app, hits, false);
    } else {
        let [top, bottom] =
            Layout::vertical([Constraint::Length(10.min(body.height)), Constraint::Min(0)])
                .areas(body);
        turn(frame, top, app, hits);
        if bottom.height >= 8 {
            board::strip(frame, bottom, app, hits);
        } else if bottom.height >= 2 {
            deed_line(frame, bottom, app, hits, false);
        }
    }
    footer_bar(frame, footer, app, hits);
    popup::draw(frame, area, app, hits);
    if let Some(dialog) = app.modals.last() {
        modal::draw(frame, area, app, dialog, hits);
    }
}

fn masthead(frame: &mut Frame, area: Rect, app: &App) {
    let [brand, meta] =
        Layout::horizontal([Constraint::Min(18), Constraint::Length(16)]).areas(area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                highlight(" TYCOON ", GOLD),
                Span::styled(
                    if area.width >= 58 {
                        tr!("  Atlantic City / Bàn chơi", "  Atlantic City / Table")
                    } else {
                        "  Atlantic City"
                    },
                    bold(TEXT),
                ),
            ]),
            Line::styled(
                tr!(" Địa chính & sổ giao dịch", " Deeds & ledger"),
                color(MUTED),
            ),
        ]),
        brand,
    );
    let label = if matches!(app.game.phase, Phase::Opening) {
        tr!("Khai cuộc", "Opening").to_owned()
    } else {
        tr!(
            format!("Lượt {:02}", app.game.turn_no),
            format!("Turn {:02}", app.game.turn_no)
        )
    };
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(label, bold(GOLD)),
            Line::styled(
                tr!(
                    format!("{} người chơi", app.game.players.len()),
                    format!("{} players", app.game.players.len())
                ),
                color(MUTED),
            ),
        ])
        .right_aligned(),
        meta,
    );
}

fn sidebar(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap, journal: bool) {
    let tight = area.height < 24;
    let turn_h = if tight {
        8
    } else {
        match app.game.phase {
            Phase::Card(_) | Phase::Debt(_) => 11 + u16::from(journal),
            Phase::Trade(_) | Phase::Transfer { .. } | Phase::Auction(_) => 10,
            _ => 9,
        }
    };
    let deed_h = if tight { 6 } else { 10 };
    let roster_h = if journal {
        (app.game.players.len() as u16 * 2 + 3).min(area.height.saturating_sub(turn_h + deed_h))
    } else {
        area.height.saturating_sub(turn_h + deed_h)
    };
    let [turn_area, deed_area, roster_area, log_area] = Layout::vertical([
        Constraint::Length(turn_h),
        Constraint::Length(deed_h),
        Constraint::Length(roster_h),
        Constraint::Min(0),
    ])
    .areas(area);
    turn(frame, turn_area, app, hits);
    deed_panel(frame, deed_area, app, hits);
    roster(frame, roster_area, app, hits);
    if journal {
        log_preview(frame, log_area, app);
    }
}

fn turn(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let inner = panel(frame, area, tr!("Phiếu lượt", "Turn"), GOLD);
    let game = &app.game;
    let decision = app.decision();
    let player = &game.players[game.actor()];
    let (_, token, tint) = TOKENS[player.settings.token];
    let show_actor = !matches!(game.phase, Phase::Card(_) | Phase::Opening);
    let mut lines = vec![];
    if show_actor {
        let player_label = if game.actor() != game.turn && !matches!(game.phase, Phase::Won(_)) {
            tr!(" đang quyết định", " deciding")
        } else {
            ""
        };
        lines.push(Line::from(vec![
            highlight(format!(" {token} "), rgb(tint)),
            Span::styled(format!(" {}{player_label}", player.name()), bold(TEXT)),
            Span::styled(
                format!("  {}", money(shown_cash(app, game.actor()))),
                bold(MINT),
            ),
        ]));
    }
    let heading_text = if app.bot_turn() && matches!(game.phase, Phase::Roll) {
        tr!("Chờ tung", "Waiting for roll")
    } else {
        decision.title
    };
    let mut heading = vec![Span::styled(heading_text, bold(GOLD))];
    if let Some([a, b]) = game.dice {
        heading.push(Span::styled(format!("  [{a}][{b}]"), bold(MINT)));
    }
    lines.push(Line::from(heading));
    lines.extend(
        decision
            .detail
            .lines()
            .map(|line| Line::styled(line.to_owned(), color(MUTED))),
    );
    let options = if app.rolling.is_some() {
        vec![Line::styled(
            tr!(" ◌ Đang tung xúc xắc…", " ◌ Rolling the dice…"),
            bold(MINT),
        )]
    } else if app.bot_turn() {
        let name = player.name();
        vec![Line::styled(
            tr!(format!(" ◌ Chờ {name}"), format!(" ◌ Waiting for {name}")),
            bold(MINT),
        )]
    } else {
        decision
            .choices
            .iter()
            .enumerate()
            .map(|(index, (label, command))| {
                let prefix = if index == app.selected {
                    " ▶ "
                } else {
                    "   "
                };
                let style = if index == app.selected {
                    bold(INK).bg(mix(PAPER, GOLD, 0.35 * pulse(app)))
                } else {
                    color(TEXT).bg(PANEL)
                };
                let hint = game.consequence(command);
                let full = format!("{prefix}{label} · {hint}");
                let text = if !hint.is_empty() && full.chars().count() <= inner.width as usize {
                    full
                } else {
                    format!(
                        "{prefix}{}",
                        squeeze(label, inner.width.saturating_sub(3) as usize)
                    )
                };
                Line::styled(text, style)
            })
            .collect::<Vec<_>>()
    };
    let blank = u16::from(inner.height >= 9);
    let [detail, _, controls] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(blank),
        Constraint::Length(options.len() as u16),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), detail);
    let interactive = !app.bot_turn() && app.rolling.is_none();
    for (index, line) in options.into_iter().enumerate() {
        let row = Rect::new(controls.x, controls.y + index as u16, controls.width, 1);
        if row.y < controls.bottom() {
            let hover = interactive && app.pointer.point.is_some_and(|point| row.contains(point));
            let style = if hover {
                bold(INK).bg(GOLD)
            } else {
                line.style
            };
            frame.render_widget(Paragraph::new(line).style(style), row);
            if interactive && index < decision.choices.len() {
                hits.control(row, Target::Turn(index));
            }
        }
    }
}

fn deed_panel(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let inner = panel(frame, area, tr!("Thẻ ô đang chọn", "Selected square"), MINT);
    let game = &app.game;
    // Hovering a square previews it here; otherwise the pinned square shows.
    let id = app
        .pointer
        .point
        .filter(|_| app.modals.is_empty() && app.pointer.drag.is_none())
        .and_then(|point| hits.space_at(point))
        .unwrap_or(app.tile);
    let tile = BOARD[id];
    let title = &game.titles[id];
    let owner = title
        .owner
        .map_or(tr!("Ngân hàng", "Bank"), |id| game.players[id].name());
    let status = if title.mortgaged {
        tr!("thế chấp", "mortgaged").to_owned()
    } else if title.level() == 5 {
        tr!("1 khách sạn", "1 hotel").to_owned()
    } else if title.level() > 0 {
        houses(title.level())
    } else if tile.price > 0 {
        tr!("đất trống", "vacant").to_owned()
    } else {
        tile.label().to_owned()
    };
    let mut lines = vec![
        Line::from(vec![
            highlight(format!(" {:02} ", id + 1), board::tone(id)),
            Span::styled(format!(" {}", tile.name()), bold(TEXT)),
        ]),
        Line::styled(
            format!("{owner} · {status}"),
            color(if title.mortgaged { RUBY } else { MUTED }),
        ),
    ];
    if tile.price > 0 {
        lines.push(Line::from(tr!(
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
        )));
        lines.push(board::rent_ladder(app, id));
    } else {
        lines.push(Line::styled(
            match tile.kind {
                crate::data::Kind::Tax(amount) => tr!(
                    format!("Nộp thuế {}", money(amount)),
                    format!("Pay {} tax", money(amount))
                ),
                _ => tile.label().to_owned(),
            },
            color(MUTED),
        ));
    }
    let first = lines.len() as u16;
    frame.render_widget(Paragraph::new(lines), inner);
    let actions = deed_actions(app, id);
    for (index, (label, _)) in actions.iter().enumerate() {
        let y = inner.y + first + index as u16;
        if y >= inner.bottom() {
            break;
        }
        let row = Rect::new(inner.x, y, inner.width, 1);
        let label = squeeze(label, usize::from(row.width.saturating_sub(3)));
        frame.render_widget(
            Paragraph::new(Line::styled(format!(" › {label}"), color(GOLD)))
                .style(Style::new().bg(PANEL)),
            row,
        );
        hits.control(row, Target::Deed(id, index));
    }
    if actions.is_empty() && inner.height > first {
        let hint = if title.owner.is_some() {
            tr!("Bấm ô để xem chi tiết", "Click a square for details")
        } else if id == game.players[game.actor()].pos {
            tr!("Bạn đang đứng ở ô này", "You are standing here")
        } else {
            tr!("← → hoặc bấm ô để duyệt", "← → or click to browse")
        };
        put(frame, inner, first, Line::styled(hint, color(MUTED)));
    }
}

fn net_worth(game: &Game, seat: usize) -> i64 {
    game.players[seat].cash
        + game
            .asset_ids(seat)
            .map(|id| {
                let title = &game.titles[id];
                let land = if title.mortgaged {
                    BOARD[id].mortgage()
                } else {
                    BOARD[id].price
                };
                land + title.costs.iter().sum::<i64>()
            })
            .sum::<i64>()
}

fn roster(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let game = &app.game;
    // When not everyone fits, the title says so rather than dropping someone silently.
    let total = game.players.len();
    let fit = usize::from(area.height.saturating_sub(2));
    let title = if fit < total {
        tr!(
            format!("Người chơi · {fit}/{total} · M xem hết"),
            format!("Players · {fit} of {total} · M for all")
        )
    } else {
        tr!("Người chơi", "Players").to_owned()
    };
    let inner = panel(frame, area, &title, MINT);
    let tall = inner.height > game.players.len() as u16 * 2;
    let step = if tall { 2 } else { 1 };
    let worths: Vec<_> = (0..game.players.len())
        .map(|id| net_worth(game, id))
        .collect();
    let richest = worths.iter().copied().max().unwrap_or(1).max(1);
    for (id, player) in game.players.iter().enumerate() {
        let y = inner.y + id as u16 * step;
        if y + step > inner.bottom() {
            break;
        }
        let (_, token, hex) = TOKENS[player.settings.token];
        let hue = if player.out { MUTED } else { rgb(hex) };
        let active = id == game.actor() && !player.out;
        let block = Rect::new(inner.x.saturating_sub(1), y, inner.width + 2, step);
        if active {
            surface(frame, block, mix(hue, FELT, 0.8 - 0.1 * pulse(app)));
        }
        let row = Rect::new(inner.x, y, inner.width, 1);
        let status = if player.out {
            tr!("Phá sản", "Bankrupt").to_owned()
        } else {
            money(shown_cash(app, id))
        };
        let cash_w = status.chars().count() as u16;
        let name_x = if tall { inner.x + 6 } else { inner.x };
        if tall && !player.out {
            art::mini_pawn(
                frame.buffer_mut(),
                Rect::new(inner.x, y, 5, 2),
                i32::from(inner.x),
                i32::from(y) * 2,
                player.settings.token,
            );
        }
        let mut name = vec![];
        if !tall {
            name.push(Span::styled(format!("{token} "), bold(INK).bg(hue)));
            name.push(Span::raw(" "));
        }
        if active {
            name.push(Span::styled("▶ ", bold(hue)));
        }
        name.push(Span::styled(
            player.name(),
            bold(if player.out { MUTED } else { TEXT }),
        ));
        name.extend(board::seat_tag(app, id));
        put(
            frame,
            Rect::new(
                name_x,
                y,
                row.right().saturating_sub(name_x + cash_w + 1),
                1,
            ),
            0,
            Line::from(name),
        );
        let flash = app.fx.floats.iter().rev().find(|float| float.seat == id);
        let cash_style = match flash {
            Some(float) if app.fx.age(float.at) < 0.4 => {
                bold(INK).bg(if float.amount >= 0 { MINT } else { RUBY })
            }
            _ => bold(if player.out { MUTED } else { GOLD }),
        };
        put(
            frame,
            Rect::new(row.right() - cash_w, y, cash_w, 1),
            0,
            Line::styled(status, cash_style),
        );
        if let Some(float) = flash {
            let chip = board::money_chip(float.amount, app.fx.age(float.at));
            let width = chip.content.chars().count() as u16;
            let x = row.right().saturating_sub(cash_w + width + 1);
            if x > name_x + 6 {
                put(frame, Rect::new(x, y, width, 1), 0, Line::from(chip));
            }
        }
        if tall && !player.out {
            // Wealth as a filled track, with one chip per deed in its colour.
            let track = Rect::new(name_x, y + 1, row.right().saturating_sub(name_x), 1);
            let filled =
                (u32::from(track.width) * worths[id].max(0) as u32 / richest as u32) as u16;
            frame.render_widget(
                Block::default().style(Style::new().bg(mix(hue, FELT, 0.78))),
                Rect {
                    width: filled.min(track.width),
                    ..track
                },
            );
            let total = format!("Σ{}", money(worths[id]));
            let room = track.width.saturating_sub(total.chars().count() as u16 + 1) as usize;
            let chips: Vec<_> = game
                .asset_ids(id)
                .take(room)
                .map(|deed| {
                    let glyph = if game.titles[deed].mortgaged {
                        "□"
                    } else {
                        "■"
                    };
                    Span::styled(glyph, bold(board::tone(deed)))
                })
                .collect();
            put(frame, track, 0, Line::from(chips));
            put(
                frame,
                Rect::new(
                    track.right() - total.chars().count() as u16,
                    track.y,
                    total.chars().count() as u16,
                    1,
                ),
                0,
                Line::styled(total, color(MUTED)),
            );
        }
        hits.control(Rect::new(inner.x, y, inner.width, step), Target::Assets(id));
    }
    let (houses, hotels) = game.inventory();
    let y = inner.y + game.players.len() as u16 * step;
    if y < inner.bottom() {
        put(
            frame,
            Rect::new(inner.x, y, inner.width, 1),
            0,
            Line::from(vec![
                Span::styled("⌂ ", bold(rgb(0x57c27a))),
                Span::styled(
                    tr!(format!("{houses} nhà   "), format!("{houses} houses   ")),
                    color(MUTED),
                ),
                Span::styled("▆ ", bold(rgb(0xe0533d))),
                Span::styled(
                    tr!(
                        format!("{hotels} khách sạn còn lại"),
                        format!("{hotels} hotels left")
                    ),
                    color(MUTED),
                ),
            ]),
        );
    }
}

fn deed_line(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap, detail: bool) {
    let tile = BOARD[app.tile];
    let title = &app.game.titles[app.tile];
    let owner = title
        .owner
        .map_or(tr!("Ngân hàng", "Bank"), |id| app.game.players[id].name());
    let line = Line::from(vec![
        highlight(format!(" {:02} ", app.tile + 1), board::tone(app.tile)),
        Span::styled(format!(" {}  ", tile.name()), bold(TEXT)),
        Span::styled(format!("{owner}  ·  "), color(MUTED)),
        Span::styled(
            if tile.price > 0 {
                tr!(
                    format!(
                        "{} · thuê {}",
                        money(tile.price),
                        money(app.game.rent(app.tile, 0, false))
                    ),
                    format!(
                        "{} · rent {}",
                        money(tile.price),
                        money(app.game.rent(app.tile, 0, false))
                    )
                )
            } else {
                tile.label().to_owned()
            },
            color(GOLD),
        ),
    ]);
    let rows = if detail { 4.min(area.height) } else { 1 };
    let box_area = Rect::new(area.x, area.y, area.width, rows);
    frame.render_widget(Block::default().style(Style::new().bg(FELT)), box_area);
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(box_area.x + 1, box_area.y, box_area.width - 2, 1),
    );
    if detail {
        for (index, (label, _)) in deed_actions(app, app.tile).iter().enumerate() {
            let y = box_area.y + 1 + index as u16;
            if y < box_area.bottom() {
                let row = Rect::new(box_area.x, y, box_area.width, 1);
                let label = squeeze(label, usize::from(row.width.saturating_sub(3)));
                frame.render_widget(
                    Paragraph::new(Line::styled(format!(" › {label}"), color(GOLD))),
                    row,
                );
                hits.control(row, Target::Deed(app.tile, index));
            }
        }
    }
    hits.control(
        Rect::new(box_area.x, box_area.y, box_area.width, 1),
        Target::Key(crossterm::event::KeyCode::Char('i')),
    );
}

fn log_preview(frame: &mut Frame, area: Rect, app: &App) {
    if area.height < 3 {
        return;
    }
    let inner = panel(frame, area, tr!("Sổ ván cờ [L]", "Game log [L]"), MINT);
    feed(frame, inner, app);
}

/// Journal lines with a glyph per kind; the newest slides in and glows.
pub fn feed(frame: &mut Frame, inner: Rect, app: &App) {
    let age = app.fx.age(app.fx.event_at);
    let mut y = inner.y;
    for (index, entry) in app.game.history.iter().enumerate() {
        if y >= inner.bottom() {
            break;
        }
        let (mark, hue) = entry_mark(&entry.text);
        let fresh = index == 0 && app.motion && age < 1.4;
        let slide = if fresh {
            ((1.0 - age / 0.3).max(0.0) * 12.0) as u16
        } else {
            0
        };
        let tone = match index {
            0 => bold(TEXT),
            1..=3 => color(TEXT),
            _ => color(MUTED),
        };
        let text = Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{mark} "),
                bold(if index > 3 { mix(hue, FELT, 0.4) } else { hue }),
            ),
            Span::styled(entry.text.get(), tone),
        ]))
        .wrap(Wrap { trim: false });
        let width = inner.width.saturating_sub(slide);
        let rows = (text.line_count(width) as u16).min(inner.bottom() - y);
        // The detail wraps too, so amounts at the end of it are never cut off.
        let detail = (index < 3 && !entry.detail.is_empty()).then(|| {
            Paragraph::new(Line::styled(entry.detail.get(), color(MUTED))).wrap(Wrap { trim: true })
        });
        let detail_rows = detail.as_ref().map_or(0, |detail| {
            (detail.line_count(width.saturating_sub(2)) as u16).min(inner.bottom() - y - rows)
        });
        let height = rows + detail_rows;
        if fresh {
            let flash = Rect::new(inner.x.saturating_sub(1), y, inner.width + 2, height);
            surface(frame, flash, mix(hue, FELT, 0.5 + 0.5 * (age / 1.4)));
        }
        frame.render_widget(text, Rect::new(inner.x + slide, y, width, rows));
        if let Some(detail) = detail.filter(|_| detail_rows > 0) {
            frame.render_widget(
                detail,
                Rect::new(
                    inner.x + 2 + slide,
                    y + rows,
                    width.saturating_sub(2),
                    detail_rows,
                ),
            );
        }
        y += height;
    }
}

fn footer_bar(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let [status, keys] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(2)]).areas(area);
    if let Some(message) = app.message.as_deref().or(app.save_error.as_deref()) {
        frame.render_widget(
            Paragraph::new(message)
                .style(bold(RUBY))
                .wrap(Wrap { trim: false }),
            status,
        );
    } else if let Some(roll) = &app.rolling {
        let ticks = (roll.started.elapsed().as_millis() / ROLL_TICK.as_millis()) as u16;
        let wave: String = (0..24)
            .map(|i| if (i + ticks) % 6 < 2 { '▰' } else { '▱' })
            .collect();
        frame.render_widget(
            Paragraph::new(tr!(
                format!(" {wave}  tung…  F bỏ qua chuyển động"),
                format!(" {wave}  rolling…  F skips animation")
            ))
            .style(bold(GOLD)),
            status,
        );
    } else {
        frame.render_widget(
            Paragraph::new(
                // The longest hint that fits, so nothing ends half-way through a word.
                [
                    tr!(
                        " Kéo quân theo đường sáng  ·  Bấm ô để xem đất  ·  Bấm nút để hành động",
                        " Drag your pawn along the lit path  ·  Click a square for its deed  ·  Click a button to act"
                    ),
                    tr!(
                        " Kéo quân  ·  Bấm ô để xem đất  ·  Bấm nút để hành động",
                        " Drag your pawn  ·  Click a square for its deed  ·  Click a button"
                    ),
                    tr!(" Kéo quân  ·  Bấm ô xem đất", " Drag your pawn  ·  Click a square"),
                ]
                .into_iter()
                .find(|hint| hint.chars().count() <= usize::from(status.width))
                .unwrap_or(""),
            )
            .style(color(MUTED)),
            status,
        );
    }
    let hint = if area.width >= 100 {
        tr!(
            " Kéo quân · Bấm ô/nút   ←→↑↓ Enter bàn phím   ",
            " Drag pawns · Click squares/buttons   ←→↑↓ Enter keyboard   "
        )
    } else {
        tr!(
            " Kéo quân · Bấm ô/nút   ",
            " Drag pawns · Click squares/buttons   "
        )
    };
    let segments = [
        (tr!("N Mới", "N New"), 'n'),
        (tr!("M Tài sản", "M Property"), 'm'),
        (tr!("T Đổi", "T Trade"), 't'),
        (tr!("L Sổ", "L Log"), 'l'),
        (tr!("I Thẻ", "I Deed"), 'i'),
        (tr!("? Luật", "? Rules"), '?'),
        (tr!("F Hiệu ứng", "F Effects"), 'f'),
        (tr!("G English", "G Tiếng Việt"), 'g'),
        (tr!("Q Thoát", "Q Quit"), 'q'),
    ];
    let top = Rect::new(keys.x, keys.y, keys.width, 1);
    let bottom = Rect::new(keys.x, keys.y + 1, keys.width, 1);
    frame.render_widget(Paragraph::new(hint).style(bold(TEXT).bg(PANEL)), top);
    frame.render_widget(Block::default().style(Style::new().bg(PANEL)), bottom);
    let mut x = bottom.x + 1;
    for (label, key) in segments {
        let width = label.chars().count() as u16 + 2;
        if x + width >= bottom.right() {
            break;
        }
        let button = Rect::new(x, bottom.y, width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    label.chars().next().unwrap().to_string(),
                    bold(GOLD).bg(PANEL),
                ),
                Span::styled(
                    label.chars().skip(1).collect::<String>(),
                    bold(TEXT).bg(PANEL),
                ),
            ])),
            button,
        );
        hits.control(button, Target::Key(crossterm::event::KeyCode::Char(key)));
        x += width;
    }
}

#[cfg(test)]
mod tests {
    use super::squeeze;

    #[test]
    fn squeezing_keeps_the_amount_and_shortens_the_name() {
        assert_eq!(squeeze("Sell a house · +$25", 30), "Sell a house · +$25");
        assert_eq!(squeeze("Sell a house · +$25", 17), "Sell a ho… · +$25");
        assert_eq!(squeeze("Unmortgage · −$1,210", 12), "−$1,210");
        assert_eq!(
            squeeze("Oriental Avenue · no houses → 1 house · Rent $6 → $30", 46),
            "Orienta… · no houses → 1 house · Rent $6 → $30"
        );
        assert_eq!(squeeze("A long line without parts", 10), "A long li…");
        for width in 0..40 {
            assert!(
                squeeze("Mortgage value $1,500 · +$750", width)
                    .chars()
                    .count()
                    <= width.max(7)
            );
        }
    }
}
