use super::art;
use super::pixel::{self, mix};
use super::{
    FELT, GOLD, INK, LINE, MINT, MUTED, PANEL, PAPER, RUBY, TEXT, bold, color, entry_mark,
    highlight, panel, put, rgb, surface,
};

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

use crate::app::{App, HitMap, ROLL_TICK, ROLL_TIME};
use crate::data::{BOARD, BOARD_LEN, Deck, Kind, Space, TOKENS, money};
use crate::game::{Phase, Seat};

/// Soft shadows: darker than the felt, never black.
pub(super) const SHADOW: Color = rgb(0x11262a);

pub fn tone(id: Space) -> Color {
    match BOARD[id].kind {
        Kind::Street(group, _) => rgb(group.info().1),
        Kind::Utility | Kind::Draw(Deck::Chest) => MINT,
        Kind::Draw(Deck::Chance) | Kind::GoToJail | Kind::Tax(_) => RUBY,
        Kind::Go | Kind::Parking | Kind::Jail => GOLD,
        Kind::Rail => rgb(0xbac8d8),
    }
}

pub(super) fn tint(app: &App, seat: Seat) -> Color {
    rgb(TOKENS[app.game.players[seat].settings.token].2)
}

/// A short label after a player's name: bot, you, or away when online.
pub fn seat_tag(app: &App, seat: Seat) -> Vec<Span<'static>> {
    use crate::net::wire::SeatState;
    let player = &app.game.players[seat];
    match &app.net {
        Some(net) => {
            let mut tags = vec![];
            match net.seats.get(seat).map(|info| &info.state) {
                Some(SeatState::Bot) => tags.push(Span::styled(tr!(" máy", " bot"), color(MUTED))),
                Some(SeatState::Away) => {
                    tags.push(Span::styled(tr!(" mất mạng", " away"), bold(RUBY)))
                }
                _ => {}
            }
            if net.seat == Some(seat) {
                tags.push(Span::styled(tr!(" (bạn)", " (you)"), bold(GOLD)));
            }
            tags
        }
        None if player.settings.bot => vec![Span::styled(tr!(" máy", " bot"), color(MUTED))],
        None => vec![],
    }
}

/// 0..1, a slow breath for things that want attention.
pub(super) fn pulse(app: &App) -> f32 {
    if app.motion {
        (app.fx.seconds() * 3.4).sin() * 0.5 + 0.5
    } else {
        0.5
    }
}

fn compact(amount: i64) -> String {
    if amount >= 1000 {
        format!("${}k", amount / 1000)
    } else {
        money(amount)
    }
}

pub(super) fn tile_money(amount: i64, width: usize) -> String {
    let text = compact(amount);
    if text.chars().count() <= width {
        text
    } else if amount >= 1000 {
        format!("{}k", amount / 1000)
    } else {
        amount.to_string()
    }
}

fn coordinate(id: Space) -> (u16, u16) {
    let id = id as u16;
    match id {
        0..=10 => (10 - id, 10),
        11..=20 => (0, 20 - id),
        21..=30 => (id - 20, 0),
        _ => (10, id - 30),
    }
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .title(Line::from(vec![
            highlight(tr!(" Bàn cờ ", " Board "), GOLD),
            Span::styled(
                tr!("  kéo quân bằng chuột ", "  drag pawns with the mouse "),
                color(MUTED),
            ),
        ]))
        .border_style(color(LINE))
        .style(color(TEXT).bg(FELT));
    let inside = outer.inner(area);
    frame.render_widget(outer, area);
    let cell_w = inside.width / 11;
    let cell_h = inside.height / 11;
    if cell_w < 7 || cell_h < 3 {
        strip(frame, area, app, hits);
        return;
    }
    let x0 = inside.x + (inside.width - cell_w * 11) / 2;
    let y0 = inside.y + (inside.height - cell_h * 11) / 2;
    let tile_rect = |id: Space| {
        let (x, y) = coordinate(id);
        Rect::new(x0 + x * cell_w, y0 + y * cell_h, cell_w, cell_h)
    };
    let hovered = app
        .pointer
        .point
        .and_then(|point| (0..BOARD_LEN).find(|&id| tile_rect(id).contains(point)));
    let center = Rect::new(x0 + cell_w, y0 + cell_h, cell_w * 9, cell_h * 9);
    // With room to spare, the player to move stands tall in front of the
    // square, inside the ring of the board, instead of squeezing into it.
    let standee = center.width >= 70 && center.height >= 27;
    center_panel(frame, center, app, hovered, standee);
    let walker = app.fx.walk.as_ref().map(|walk| walk.seat);
    let hidden = standee.then_some(app.game.turn);
    for id in 0..BOARD_LEN {
        let rect = tile_rect(id);
        hits.tile(id, rect);
        tile_cell(frame, rect, app, id, hovered == Some(id), [walker, hidden]);
    }
    if standee {
        stand_up(frame, center, app, &tile_rect, hits);
    }
    walk_overlay(
        frame,
        if standee { center } else { inside },
        app,
        &tile_rect,
        standee,
    );
    drag_ghost(frame, inside, app);
}

/// Top-left pixel of the large pawn standing in front of square `id`.
fn stand_at(id: Space, rect: Rect, center: Rect) -> (f32, f32) {
    let mid_x = f32::from(rect.x) + f32::from(rect.width) / 2.0 - 5.0;
    let mid_y = f32::from(rect.y) * 2.0 + f32::from(rect.height) - 5.0;
    let (x, py) = match coordinate(id) {
        (_, 10) => (mid_x, f32::from(rect.y) * 2.0 - 10.0),
        (_, 0) => (mid_x, f32::from(rect.y + rect.height) * 2.0),
        (0, _) => (f32::from(rect.right()), mid_y),
        _ => (f32::from(rect.x) - 10.0, mid_y),
    };
    let right = f32::from(center.right().saturating_sub(10));
    (x.clamp(f32::from(center.x), right), py)
}

fn stand_up(
    frame: &mut Frame,
    center: Rect,
    app: &App,
    tile_rect: &dyn Fn(Space) -> Rect,
    hits: &mut HitMap,
) {
    let game = &app.game;
    let seat = game.turn;
    let player = &game.players[seat];
    if player.out || app.fx.walk.is_some() || app.pointer.drag.is_some() {
        return;
    }
    let (x, py) = stand_at(player.pos, tile_rect(player.pos), center);
    let bob = if app.motion {
        (((app.fx.seconds() * 3.0).sin() + 1.0) * 0.6).round()
    } else {
        0.0
    };
    let buf = frame.buffer_mut();
    pixel::oval(
        buf,
        center,
        x + 5.0,
        py + 10.3,
        4.6 - bob * 0.6,
        0.9,
        SHADOW,
    );
    art::big_pawn(
        buf,
        center,
        x as i32,
        (py - bob) as i32,
        player.settings.token,
        1,
        false,
    );
    let area = Rect::new(x as u16, (py / 2.0) as u16, 10, 5).intersection(center);
    hits.pawn(player.pos, area);
}

pub(super) fn path_steps(app: &App, id: Space) -> Option<u8> {
    let active = &app.game.players[app.game.turn];
    let Phase::Moving { left } = app.game.phase else {
        return None;
    };
    let distance = ((id + BOARD_LEN - active.pos) % BOARD_LEN) as u8;
    (1..=left).contains(&distance).then_some(distance)
}

pub(super) fn short_name(tile: crate::data::Tile, width: u16) -> &'static str {
    // Abbreviations for narrow squares, by board position.
    let narrow = width < 8;
    let id = BOARD
        .iter()
        .position(|other| other.name() == tile.name())
        .unwrap_or(0);
    let vi = !crate::lang::en();
    match (id, narrow, vi) {
        (26, _, _) if width < 9 => "Atl.",
        (24, _, _) if width < 9 => "Ill.",
        (0, true, _) => "GO",
        (0, false, true) => "Xuất",  // keep
        (30, true, true) => "Tù",    // keep
        (30, false, true) => "V.tù", // keep
        (2 | 17 | 33, true, true) => "KV",
        (2 | 17 | 33, false, true) => "K.vận", // keep
        (7 | 22 | 36, true, true) => "CH",
        (7 | 22 | 36, false, true) => "C.hội", // keep
        (20, true, true) => "Đỗ",              // keep
        (30, _, false) => "To jail",
        (2 | 17 | 33, true, false) => "CC",
        (7 | 22 | 36, true, false) => "Ch.",
        (20, true, false) => "Park",
        _ => tile.short(),
    }
}

fn tile_cell(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    id: Space,
    hovered: bool,
    hide: [Option<Seat>; 2],
) {
    let game = &app.game;
    let tile = BOARD[id];
    let title = &game.titles[id];
    let accent = tone(id);
    let steps = path_steps(app, id);
    let left = match game.phase {
        Phase::Moving { left } => left,
        _ => 0,
    };
    let destination = left > 0 && steps == Some(left);
    let breath = pulse(app);
    let turn = game.turn;
    let lifting = app.pointer.drag.is_some();
    let occupants: Vec<Seat> = game
        .active()
        .filter(|&p| game.players[p].pos == id)
        .filter(|&p| !hide.contains(&Some(p)) && !(lifting && p == turn))
        .collect();
    let here = game.players[turn].pos == id
        && hide[0] != Some(turn)
        && !matches!(game.phase, Phase::Opening);
    let player_tint = tint(app, turn);
    let rest = mix(accent, FELT, if id.is_multiple_of(2) { 0.8 } else { 0.84 });
    let body = if destination {
        mix(MINT, rest, 0.55 - 0.2 * breath)
    } else if steps.is_some() {
        mix(GOLD, rest, 0.75)
    } else if app.tile == id {
        mix(accent, rest, 0.45)
    } else if hovered {
        mix(accent, rest, 0.65)
    } else if here {
        mix(player_tint, rest, 0.7 - 0.12 * breath)
    } else {
        rest
    };
    surface(frame, area, body);

    // The colour band, like the stripe on a printed deed.
    let band = Rect::new(area.x, area.y, area.width, 1);
    let (band_bg, mark) = if destination {
        (mix(MINT, PAPER, 0.4 * breath), "◆")
    } else if here {
        (mix(player_tint, PAPER, 0.45 * breath), "▼")
    } else if app.tile == id {
        (PAPER, "")
    } else if steps.is_some() {
        (mix(accent, GOLD, 0.35), "")
    } else {
        (accent, "")
    };
    let prefix = format!("{mark}{:02} ", id + 1);
    let room = band.width.saturating_sub(prefix.chars().count() as u16 + 1) as usize;
    let name: String = short_name(tile, area.width).chars().take(room).collect();
    frame.render_widget(
        Paragraph::new(format!("{prefix}{name}")).style(bold(INK).bg(band_bg)),
        band,
    );
    if occupants.len() > 2 {
        put(
            frame,
            Rect::new(band.right().saturating_sub(2), band.y, 2, 1),
            0,
            Line::styled(format!("+{}", occupants.len() - 2), bold(INK).bg(band_bg)),
        );
    }

    let body_rect = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    let top = i32::from(body_rect.y) * 2 + i32::from(body_rect.height.saturating_sub(2));
    let buf = frame.buffer_mut();
    let x = i32::from(area.x);
    let info = Rect::new(area.x + 4, body_rect.y, area.width.saturating_sub(4), 2);
    if !occupants.is_empty() {
        for (slot, &seat) in occupants.iter().take(2).enumerate() {
            let token = game.players[seat].settings.token;
            art::mini_pawn(buf, body_rect, x + slot as i32 * 4, top, token);
        }
        if occupants.len() == 1 && area.width >= 8 {
            let price = price_label(app, id, area.width as usize - 5);
            put(
                frame,
                Rect::new(area.x + 5, body_rect.y, area.width - 5, 1),
                0,
                Line::styled(price, color(MUTED)),
            );
        }
        return;
    }
    art::icon(buf, body_rect, (x, top), id, title, 1);
    put(
        frame,
        info,
        0,
        Line::styled(price_label(app, id, info.width as usize), color(MUTED)),
    );
    if let Some(owner) = title.owner {
        let mut chip = vec![Span::styled("■", bold(tint(app, owner)))];
        match title.level() {
            _ if title.mortgaged => chip.push(Span::styled(" m", bold(RUBY))),
            0 => {}
            5 => chip.push(Span::styled("▆", bold(rgb(0xe0533d)))),
            4 => chip.push(Span::styled("4▪", bold(rgb(0x57c27a)))),
            level => chip.push(Span::styled("▪".repeat(level), bold(rgb(0x57c27a)))),
        }
        put(frame, info, 1, Line::from(chip));
    }
}

pub(super) fn price_label(app: &App, id: Space, room: usize) -> String {
    let tile = BOARD[id];
    let title = &app.game.titles[id];
    if title.owner.is_some() && !title.mortgaged {
        if tile.kind == Kind::Utility {
            format!("{}×", app.game.rent(id, 1, false))
        } else {
            tile_money(app.game.rent(id, 0, false), room)
        }
    } else {
        match tile.kind {
            Kind::Go if room >= 4 => "+200".to_owned(),
            Kind::Go => "GO".to_owned(),
            Kind::Tax(amount) => tile_money(amount, room),
            _ if tile.price > 0 => tile_money(tile.price, room),
            _ => String::new(),
        }
    }
}

/// The pawn currently hopping from square to square.
fn walk_overlay(
    frame: &mut Frame,
    clip: Rect,
    app: &App,
    tile_rect: &dyn Fn(Space) -> Rect,
    standee: bool,
) {
    let Some(walk) = &app.fx.walk else {
        return;
    };
    let hops = walk.path.len() - 1;
    if hops == 0 {
        return;
    }
    let travelled = walk.progress(app.fx.now) * hops as f32;
    let index = (travelled.floor() as usize).min(hops - 1);
    let step = travelled - index as f32;
    let anchor = |id: Space| {
        let rect = tile_rect(id);
        if standee {
            stand_at(id, rect, clip)
        } else {
            (
                f32::from(rect.x),
                f32::from(rect.y + 1) * 2.0 + f32::from(rect.height.saturating_sub(3)),
            )
        }
    };
    let (ax, ay) = anchor(walk.path[index]);
    let (bx, by) = anchor(walk.path[index + 1]);
    let height = match (walk.jump, standee) {
        (true, _) => 14.0,
        (false, true) => 6.0,
        (false, false) => 3.5,
    };
    let hop = (step * std::f32::consts::PI).sin() * height;
    let x = ax + (bx - ax) * step;
    let ground = ay + (by - ay) * step;
    let buf = frame.buffer_mut();
    let token = app.game.players[walk.seat].settings.token;
    let (top, left) = ((ground - hop).round() as i32, x.round() as i32);
    if standee {
        pixel::oval(
            buf,
            clip,
            x + 5.0,
            ground + 10.3,
            4.8 - hop * 0.25,
            0.9,
            SHADOW,
        );
        art::big_pawn(buf, clip, left, top, token, 1, false);
    } else {
        pixel::oval(
            buf,
            clip,
            x + 2.5,
            ground + 4.0,
            2.6 - hop * 0.1,
            0.6,
            SHADOW,
        );
        art::mini_pawn(buf, clip, left, top, token);
    }
}

fn center_panel(frame: &mut Frame, area: Rect, app: &App, hovered: Option<Space>, standee: bool) {
    surface(frame, area, FELT);
    if standee {
        // Leave the ring free for the standing pawn; a faint track marks it.
        let content = Rect::new(area.x + 10, area.y + 5, area.width - 20, area.height - 10);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                highlight(" A T L A N T I C   C I T Y ", GOLD),
                Span::styled("  Monopoly", color(MUTED)),
            ]))
            .centered(),
            Rect::new(area.x, area.y + 2, area.width, 1),
        );
        let portrait_w = content.width.saturating_sub(31).min(content.width / 2);
        portrait(frame, Rect::new(content.x, content.y, portrait_w, 13), app);
        dice_tray(
            frame,
            Rect::new(
                content.x + portrait_w,
                content.y,
                content.width - portrait_w,
                13,
            ),
            app,
            false,
        );
        banner(
            frame,
            Rect::new(content.x, content.y + 14, content.width, 3),
            app,
        );
        return;
    }
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            highlight(" A T L A N T I C   C I T Y ", GOLD),
            Span::styled("  Monopoly", color(MUTED)),
        ]))
        .centered(),
        Rect::new(area.x, area.y + 1, area.width, 1),
    );
    let top = area.y + 3;
    let half = area.width / 2;
    let stage = 13.min(area.bottom().saturating_sub(top));
    portrait(frame, Rect::new(area.x, top, half, stage), app);
    dice_tray(
        frame,
        Rect::new(area.x + half, top, area.width - half, stage),
        app,
        false,
    );
    let banner_y = top + 14;
    if banner_y + 3 <= area.bottom() {
        banner(
            frame,
            Rect::new(area.x + 3, banner_y, area.width - 6, 3),
            app,
        );
    }
    let card_y = banner_y + 4;
    if card_y + 4 <= area.bottom() {
        let card = Rect::new(area.x + 3, card_y, area.width - 6, area.bottom() - card_y);
        deed_card(frame, card, app, hovered.unwrap_or(app.tile));
    }
}

/// The player whose decision it is, drawn large and breathing.
pub(super) fn portrait(frame: &mut Frame, area: Rect, app: &App) {
    if area.height < 13 {
        return;
    }
    let game = &app.game;
    let seat = game.actor();
    let player = &game.players[seat];
    let token = player.settings.token;
    let hue = tint(app, seat);
    let lift = if let Some(roll) = &app.rolling {
        ((roll.started.elapsed().as_secs_f32() * 14.0).sin().abs() * 4.0).round() as i32
    } else if app.motion {
        (((app.fx.seconds() * 2.2).sin() + 1.0) * 0.9).round() as i32
    } else {
        0
    };
    let cx = f32::from(area.x) + f32::from(area.width) / 2.0;
    let base = i32::from(area.y) * 2 + 1;
    let buf = frame.buffer_mut();
    pixel::oval(
        buf,
        area,
        cx,
        base as f32 + 10.0,
        13.0,
        10.5,
        mix(hue, FELT, 0.88),
    );
    pixel::oval(
        buf,
        area,
        cx,
        base as f32 + 20.5,
        8.0 - lift as f32 * 0.7,
        1.2,
        SHADOW,
    );
    let x = (cx - 10.0).round() as i32;
    art::big_pawn(buf, area, x, base - lift, token, 2, false);
    let role = if seat != game.turn && !matches!(game.phase, Phase::Won(_)) {
        tr!("  đang quyết định", "  deciding")
    } else {
        ""
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(player.name(), bold(hue)),
            Span::styled(
                format!("  {}{role}", crate::data::token_name(token)),
                color(MUTED),
            ),
        ]))
        .centered(),
        Rect::new(area.x, area.y + 11, area.width, 1),
    );
    let shown = app.fx.cash.get(seat).copied().unwrap_or(player.cash as f64);
    let mut cash = vec![Span::styled(money(shown.round() as i64), bold(MINT))];
    if let Some(float) = app.fx.floats.iter().rev().find(|float| float.seat == seat) {
        cash.push(Span::raw("  "));
        cash.push(money_chip(float.amount, app.fx.age(float.at)));
    }
    frame.render_widget(
        Paragraph::new(Line::from(cash)).centered(),
        Rect::new(area.x, area.y + 12, area.width, 1),
    );
}

/// `+$200` / `−$50`, bright when new and fading as it ages.
pub fn money_chip(amount: i64, age: f32) -> Span<'static> {
    let fade = (age / crate::app::fx::FLOAT_LIFE).clamp(0.0, 1.0);
    let (sign, hue) = if amount >= 0 {
        ("+", MINT)
    } else {
        ("−", RUBY)
    };
    let label = format!(" {sign}{} ", money(amount.abs()));
    if fade < 0.35 {
        Span::styled(label, bold(INK).bg(mix(hue, PAPER, 0.2)))
    } else {
        Span::styled(label, bold(mix(hue, FELT, (fade - 0.35) * 1.3)))
    }
}

/// The dice at rest. With `thrown`, a roll in progress is drawn elsewhere
/// (flying across the table) and the tray stays empty until they land.
pub(super) fn dice_tray(frame: &mut Frame, area: Rect, app: &App, thrown: bool) {
    const TUMBLE: [[u8; 2]; 8] = [
        [2, 6],
        [5, 1],
        [4, 2],
        [1, 5],
        [6, 3],
        [3, 4],
        [5, 6],
        [1, 2],
    ];
    if area.height < 12 || area.width < 31 {
        return;
    }
    let rolling = app.rolling.as_ref().map(|roll| {
        let elapsed = roll.started.elapsed();
        (
            elapsed.as_secs_f32() / ROLL_TIME.as_secs_f32(),
            (elapsed.as_millis() / ROLL_TICK.as_millis()) as usize,
        )
    });
    let faces = match rolling {
        Some((phase, _)) => TUMBLE[((phase.min(1.0).sqrt() * 16.0) as usize) % TUMBLE.len()],
        None => app.game.dice.unwrap_or([0, 0]),
    };
    let (x0, base) = tray_spot(area);
    let buf = frame.buffer_mut();
    for (index, face) in faces.into_iter().enumerate() {
        if thrown && rolling.is_some() && app.motion {
            break;
        }
        let (lift, wobble) = match rolling {
            Some((phase, tick)) => {
                let decay = (1.0 - phase.min(1.0)).powf(1.2);
                let bounce = (phase * std::f32::consts::PI * 3.0 + index as f32 * 0.9)
                    .sin()
                    .abs();
                (
                    (decay * bounce * 7.0).round() as i32,
                    if (tick + index) % 2 == 0 { 1 } else { 0 },
                )
            }
            None => (0, 0),
        };
        let x = x0 + index as i32 * 17 + wobble;
        pixel::oval(
            buf,
            area,
            x as f32 + 7.0,
            base as f32 + 14.6,
            6.5 - lift as f32 * 0.4,
            0.9,
            SHADOW,
        );
        let face_tint = if index == 0 {
            rgb(0xfff4dc)
        } else {
            rgb(0xf6d998)
        };
        art::die(buf, area, x, base - lift, face, face_tint);
    }
    let line = match (rolling, app.game.dice) {
        (Some(_), _) => Line::styled(tr!("Đang tung…", "Rolling…"), bold(GOLD)),
        (None, Some([a, b])) if a == b => Line::from(vec![
            Span::styled(format!("{a} + {b} = {}  ", a + b), bold(TEXT)),
            Span::styled(
                tr!(" ĐÔI! ", " DOUBLES! "),
                bold(INK).bg(mix(GOLD, PAPER, pulse(app) * 0.5)),
            ),
        ]),
        (None, Some([a, b])) => Line::styled(format!("{a} + {b} = {}", a + b), bold(TEXT)),
        (None, None) => Line::styled(tr!("Xúc xắc", "Dice"), color(MUTED)),
    };
    frame.render_widget(
        Paragraph::new(line).centered(),
        Rect::new(area.x, area.y + 11, area.width, 1),
    );
}

/// Where the first die rests in a tray: column and half-row of its top-left pixel.
pub(super) fn tray_spot(area: Rect) -> (i32, i32) {
    (
        i32::from(area.x + area.width.saturating_sub(31) / 2),
        i32::from(area.y) * 2 + 6,
    )
}

/// The newest journal line, typed in and flashed in its own colour.
fn banner(frame: &mut Frame, area: Rect, app: &App) {
    if let Phase::Moving { left } = app.game.phase {
        let pos = app.game.players[app.game.turn].pos;
        let end = (pos + usize::from(left)) % BOARD_LEN;
        surface(frame, area, mix(GOLD, PANEL, 0.55 + 0.25 * pulse(app)));
        frame.render_widget(
            Block::default().style(Style::new().bg(GOLD)),
            Rect::new(area.x, area.y, 1, area.height),
        );
        put(
            frame,
            Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(3), 1),
            0,
            Line::from(vec![
                Span::styled(tr!("◆ Kéo quân → ", "◆ Drag to → "), bold(TEXT)),
                Span::styled(BOARD[end].name(), bold(GOLD)),
                Span::styled(
                    tr!(
                        format!("   ·   Còn {left} bước"),
                        format!("   ·   {left} steps left")
                    ),
                    bold(TEXT),
                ),
            ]),
        );
        return;
    }
    let Some(entry) = app.game.history.front() else {
        return;
    };
    let age = app.fx.age(app.fx.event_at);
    let (mark, accent) = entry_mark(&entry.text);
    let settle = if app.motion {
        (age / 0.9).min(1.0)
    } else {
        1.0
    };
    surface(frame, area, mix(accent, PANEL, 0.35 + 0.6 * settle));
    frame.render_widget(
        Block::default().style(Style::new().bg(accent)),
        Rect::new(area.x, area.y, 1, area.height),
    );
    let total = entry.text.chars().count();
    let shown = if app.motion {
        ((age / 0.35) * total as f32).ceil() as usize
    } else {
        total
    };
    let text: String = entry.text.chars().take(shown).collect();
    let inner = Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(3), 1);
    put(
        frame,
        inner,
        0,
        Line::from(vec![
            Span::styled(format!("{mark} "), bold(accent)),
            Span::styled(text, bold(TEXT)),
            Span::styled(
                if entry.detail.is_empty() {
                    String::new()
                } else {
                    format!("   {}", entry.detail)
                },
                color(MUTED),
            ),
        ]),
    );
}

fn deed_card(frame: &mut Frame, area: Rect, app: &App, id: Space) {
    let game = &app.game;
    let tile = BOARD[id];
    let title = &game.titles[id];
    let accent = tone(id);
    let band = Rect::new(area.x, area.y, area.width, 1);
    let owner = title
        .owner
        .map_or(tr!("Ngân hàng", "Bank"), |seat| game.players[seat].name());
    frame.render_widget(
        Paragraph::new(format!(" {:02}  {}", id + 1, tile.name())).style(bold(INK).bg(accent)),
        band,
    );
    put(
        frame,
        Rect::new(
            band.right()
                .saturating_sub(owner.chars().count() as u16 + 2),
            band.y,
            owner.chars().count() as u16 + 2,
            1,
        ),
        0,
        Line::styled(format!("{owner} "), bold(INK).bg(accent)),
    );
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    surface(frame, body, mix(accent, FELT, 0.9));
    let buf = frame.buffer_mut();
    art::icon(
        buf,
        body,
        (i32::from(body.x) + 1, i32::from(body.y) * 2),
        id,
        title,
        2,
    );
    let info = Rect::new(
        body.x + 11,
        body.y,
        body.width.saturating_sub(11),
        body.height,
    );
    let mut lines = vec![];
    if tile.price > 0 {
        let status = if title.mortgaged {
            tr!("đã thế chấp", "mortgaged").to_owned()
        } else if title.level() == 5 {
            tr!("1 khách sạn", "1 hotel").to_owned()
        } else if title.level() > 0 {
            tr!(
                format!("{} nhà", title.level()),
                format!("{} houses", title.level())
            )
        } else {
            tile.label().to_owned()
        };
        lines.push(Line::from(vec![
            Span::styled(
                tr!(
                    format!("Giá {}", money(tile.price)),
                    format!("Price {}", money(tile.price))
                ),
                bold(TEXT),
            ),
            Span::styled(
                tr!(
                    format!("   Thế chấp {}   ", money(tile.mortgage())),
                    format!("   Mortgage {}   ", money(tile.mortgage()))
                ),
                color(MUTED),
            ),
            Span::styled(status, color(if title.mortgaged { RUBY } else { MINT })),
        ]));
        lines.push(rent_ladder(app, id));
    } else {
        let note = match tile.kind {
            Kind::Go => tr!("Đi qua nhận $200", "Collect $200 passing").to_owned(),
            Kind::Tax(amount) => tr!(
                format!("Nộp {} cho ngân hàng", money(amount)),
                format!("Pay {} to the bank", money(amount))
            ),
            Kind::Draw(deck) => tr!(
                format!("Rút một thẻ {}", deck.label()),
                format!("Draw a {} card", deck.label())
            ),
            Kind::Jail => tr!("Ghé thăm, hoặc ngồi tù", "Just visiting, or in jail").to_owned(),
            Kind::GoToJail => tr!("Đi thẳng vào tù", "Go straight to jail").to_owned(),
            _ => tr!("Nghỉ chân, không mất tiền", "A free rest").to_owned(),
        };
        lines.push(Line::styled(note, bold(TEXT)));
        lines.push(Line::default());
    }
    if let Phase::Moving { left } = game.phase {
        let pos = game.players[game.turn].pos;
        let end = (pos + usize::from(left)) % BOARD_LEN;
        lines.push(Line::styled(
            tr!(
                format!("Kéo quân → {}   ·   Còn {left} bước", BOARD[end].name()),
                format!("Drag to → {}   ·   {left} steps left", BOARD[end].name())
            ),
            bold(GOLD),
        ));
    } else {
        let visitors: Vec<_> = game
            .active()
            .filter(|&p| game.players[p].pos == id)
            .map(|p| game.players[p].name())
            .collect();
        if !visitors.is_empty() {
            lines.push(Line::styled(
                tr!(
                    format!("Đang đứng: {}", visitors.join(", ")),
                    format!("Standing here: {}", visitors.join(", "))
                ),
                color(MUTED),
            ));
        }
    }
    frame.render_widget(Paragraph::new(lines), info);
}

/// Rent for every level as a little bar chart; the level in force is gold.
pub fn rent_ladder(app: &App, id: Space) -> Line<'static> {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let game = &app.game;
    let title = &game.titles[id];
    let owner = title.owner;
    let mut spans = vec![Span::styled(tr!("Thuê ", "Rent "), color(MUTED))];
    let (rents, current): (Vec<i64>, Option<usize>) = match BOARD[id].kind {
        Kind::Street(_, rents) => (rents.to_vec(), owner.map(|_| title.level())),
        Kind::Rail => {
            let count = owner.map(|seat| {
                game.asset_ids(seat)
                    .filter(|&other| BOARD[other].kind == Kind::Rail)
                    .count()
            });
            (
                vec![25, 50, 100, 200],
                count.map(|count| count.saturating_sub(1)),
            )
        }
        _ => {
            // Utilities: the dice times 4, or 10 with both; the one in force glows.
            let both = owner.is_some_and(|seat| {
                game.asset_ids(seat)
                    .filter(|&other| BOARD[other].kind == Kind::Utility)
                    .count()
                    == 2
            });
            let tone = |on: bool| {
                if on && !title.mortgaged {
                    bold(GOLD)
                } else {
                    color(TEXT)
                }
            };
            spans.push(Span::styled("×4", tone(owner.is_some() && !both)));
            spans.push(Span::styled(" / ", color(MUTED)));
            spans.push(Span::styled("×10", tone(both)));
            spans.push(Span::styled(tr!(" xúc xắc", " dice"), color(MUTED)));
            return Line::from(spans);
        }
    };
    let top = *rents.iter().max().unwrap() as f32;
    for (level, &rent) in rents.iter().enumerate() {
        let height = ((rent as f32 / top).sqrt() * 7.0).round() as usize;
        let style = if Some(level) == current && !title.mortgaged {
            bold(GOLD)
        } else if current.is_some_and(|now| level < now) {
            color(TEXT)
        } else {
            color(LINE)
        };
        spans.push(Span::styled(format!("{}", BARS[height.min(7)]), style));
    }
    spans.push(Span::styled(
        format!("  {}", money(game.rent(id, 0, false))),
        bold(if owner.is_some() { GOLD } else { MUTED }),
    ));
    Line::from(spans)
}

pub(super) fn drag_ghost(frame: &mut Frame, area: Rect, app: &App) {
    let Some(drag) = &app.pointer.drag else {
        return;
    };
    let Some(point) = app.pointer.point else {
        return;
    };
    let token = app.game.players[app.game.turn].settings.token;
    let x = i32::from(point.x) - 5;
    let py = i32::from(point.y) * 2 - 12;
    let buf = frame.buffer_mut();
    pixel::oval(
        buf,
        area,
        f32::from(point.x) + 0.5,
        f32::from(point.y) * 2.0 + 1.5,
        4.5,
        1.0,
        SHADOW,
    );
    art::big_pawn(buf, area, x, py, token, 1, true);
    if !drag.valid {
        let row = Rect::new(area.x, area.bottom() - 1, area.width, 1);
        frame.render_widget(
            Paragraph::new(tr!(
                "Thả trên đường sáng để đi quân",
                "Drop the pawn on the lit path"
            ))
            .centered()
            .style(bold(RUBY)),
            row,
        );
    }
}

pub fn strip(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let inner = panel(frame, area, tr!("Đường đi [B]", "Route [B]"), GOLD);
    if inner.height >= 11 && inner.width >= 33 {
        miniature(frame, inner, app, hits);
        return;
    }
    let h = inner.height.saturating_sub(1).min(11);
    for y in 0..h {
        let before = (h / 2) as usize;
        let id = (app.tile + BOARD_LEN - before + y as usize) % BOARD_LEN;
        let selected = id == app.tile;
        let space = BOARD[id];
        let hint = path_steps(app, id).map_or(if selected { '›' } else { ' ' }, |_| '·');
        let pawns: Vec<_> = app
            .game
            .active()
            .filter(|&p| app.game.players[p].pos == id)
            .map(|p| {
                let token = app.game.players[p].settings.token;
                Span::styled(
                    art::TOKEN_LETTER[token].to_string(),
                    bold(INK).bg(rgb(TOKENS[token].2)),
                )
            })
            .collect();
        let title = &app.game.titles[id];
        let meta = if let Some(owner) = title.owner {
            let token = TOKENS[app.game.players[owner].settings.token].1;
            match title.level() {
                _ if title.mortgaged => format!(" {token}m"),
                0 => format!(" {token}"),
                5 => format!(" {token}H"),
                level => format!(" {token}{level}"),
            }
        } else if space.price > 0 {
            money(space.price)
        } else {
            String::new()
        };
        let style = if selected {
            color(INK).bg(PAPER)
        } else if path_steps(app, id).is_some() {
            color(TEXT).bg(PANEL)
        } else {
            color(TEXT).bg(FELT)
        };
        let row = Rect::new(inner.x, inner.y + y, inner.width, 1);
        hits.tile(id, row);
        let rest = Rect::new(row.x + 6, row.y, row.width.saturating_sub(6), 1);
        let markers = Rect::new(row.x, row.y, 5, 1);
        let tail = Rect::new(row.right().saturating_sub(9), row.y, 9, 1);
        frame.render_widget(Block::default().style(style), row);
        put(
            frame,
            markers,
            0,
            Line::from(vec![
                highlight(format!(" {:02} ", id + 1), tone(id)),
                Span::styled(hint.to_string(), style),
            ]),
        );
        let mut name = vec![Span::styled(space.name(), style)];
        if !pawns.is_empty() {
            name.push(Span::styled("  ", style));
            name.extend(pawns);
        }
        let name_w = if meta.is_empty() {
            rest.width
        } else {
            tail.x.saturating_sub(rest.x + 1)
        };
        put(
            frame,
            Rect {
                width: name_w,
                ..rest
            },
            0,
            Line::from(name),
        );
        frame.render_widget(Paragraph::new(meta).right_aligned().style(style), tail);
    }
    put(
        frame,
        inner,
        h,
        Line::styled(
            tr!("← → Duyệt ô   ·   I Xem thẻ", "← → Browse   ·   I Deed"),
            color(MUTED),
        ),
    );
}

fn miniature(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let origin_x = area.x + (area.width - 33) / 2;
    let origin_y = area.y + (area.height - 11) / 2;
    let hovered = app.pointer.point;
    for id in 0..BOARD_LEN {
        let (x, y) = coordinate(id);
        let cell = Rect::new(origin_x + 3 * x, origin_y + y, 3, 1);
        hits.tile(id, cell);
        let occupants: Vec<_> = app
            .game
            .active()
            .filter(|&p| app.game.players[p].pos == id)
            .collect();
        let marker = path_steps(app, id);
        let hover = hovered.is_some_and(|point| cell.contains(point));
        if let Some(&seat) = occupants.first() {
            let token = app.game.players[seat].settings.token;
            let more = if occupants.len() > 1 { '+' } else { ' ' };
            put(
                frame,
                cell,
                0,
                Line::styled(
                    format!("{}{more} ", art::TOKEN_LETTER[token]),
                    bold(INK).bg(rgb(TOKENS[token].2)),
                ),
            );
            continue;
        }
        let label = if marker.is_some() {
            "·  ".to_owned()
        } else {
            format!("{:02} ", id + 1)
        };
        let accent = if app.tile == id {
            PAPER
        } else if hover {
            MINT
        } else if marker.is_some() {
            GOLD
        } else {
            tone(id)
        };
        put(frame, cell, 0, Line::from(highlight(label, accent)));
    }
    let cursor = app.tile;
    let mut lines = vec![
        Line::styled("A T L A N T I C   C I T Y", bold(GOLD)),
        Line::default(),
        Line::from(highlight(
            tr!(
                format!("  Ô {:02}  ", cursor + 1),
                format!("  Square {:02}  ", cursor + 1)
            ),
            tone(cursor),
        )),
        Line::styled(BOARD[cursor].name(), bold(TEXT)),
    ];
    if let Phase::Moving { left } = app.game.phase {
        lines.push(Line::styled(
            tr!(
                format!("Còn {left} bước   ◆ đích"),
                format!("{left} steps left   ◆ target")
            ),
            color(MINT),
        ));
    } else {
        lines.push(Line::styled(
            tr!("Bấm ô · kéo quân", "Click a square · drag a pawn"),
            color(MUTED),
        ));
    }
    frame.render_widget(
        Paragraph::new(lines).centered(),
        Rect::new(origin_x + 3, origin_y + 3, 27, 6),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_wraps_once_around_its_four_corners() {
        let cells: std::collections::HashSet<_> = (0..BOARD_LEN).map(coordinate).collect();
        assert_eq!(cells.len(), BOARD_LEN);
        assert_eq!(
            [0, 10, 20, 30].map(coordinate),
            [(10, 10), (0, 10), (0, 0), (10, 0)]
        );
        for id in 0..BOARD_LEN {
            let (x, y) = coordinate(id);
            let (nx, ny) = coordinate((id + 1) % BOARD_LEN);
            assert_eq!(x.abs_diff(nx) + y.abs_diff(ny), 1);
        }
    }
}
