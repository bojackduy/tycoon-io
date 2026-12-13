//! The tabletop layout for roomy terminals: player cards across the top and
//! a board that fills the rest. Every pawn stands, full size, in the ring in
//! front of its square; dice, actions and the journal live in the middle.

use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use super::board::{self, SHADOW, pulse, tint, tone};
use super::pixel::{self, mix};
use super::{
    FELT, GOLD, INK, MINT, MUTED, PANEL, PAPER, RUBY, TEXT, art, bold, color, feed, highlight, put,
    rgb, squeeze, surface,
};
use crate::app::{App, HitMap, Target, deed_actions};
use crate::data::{BOARD, BOARD_LEN, Kind, Space, TOKENS, money};
use crate::game::{Phase, Seat};

/// One continuous surface for the whole table, between the felt and the dark.
const TABLE: Color = rgb(0x152b2d);
const CARD_H: u16 = 5;
/// The ring inside the squares where pawns stand: one sprite tall and wide.
const RING_ROWS: u16 = 5;
const RING_COLS: u16 = 10;

struct Geo {
    x: u16,
    y: u16,
    /// Corner width and the depth of the top and bottom rows.
    cw: u16,
    ch: u16,
    /// Width of top/bottom squares and height of side squares.
    ew: u16,
    eh: u16,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Bottom,
    Left,
    Top,
    Right,
}

fn side(id: Space) -> Side {
    match id {
        0..=10 => Side::Bottom,
        11..=19 => Side::Left,
        20..=30 => Side::Top,
        _ => Side::Right,
    }
}

impl Geo {
    fn fit(area: Rect) -> Option<Self> {
        let eh = (area.height.saturating_sub(12) / 9).clamp(3, 5);
        let ch = (area.height.saturating_sub(9 * eh) / 2).min(7);
        let cw = 14;
        let ew = (area.width.saturating_sub(2 * cw) / 9).min(14);
        if ch < 6 || ew < 10 {
            return None;
        }
        let (w, h) = (2 * cw + 9 * ew, 2 * ch + 9 * eh);
        Some(Self {
            x: area.x + (area.width - w) / 2,
            y: area.y + (area.height - h) / 2,
            cw,
            ch,
            ew,
            eh,
        })
    }

    fn tile(&self, id: Space) -> Rect {
        let Self {
            x,
            y,
            cw,
            ch,
            ew,
            eh,
        } = *self;
        let (right, bottom) = (x + cw + 9 * ew, y + ch + 9 * eh);
        let i = id as u16;
        match i {
            0 => Rect::new(right, bottom, cw, ch),
            1..=9 => Rect::new(x + cw + (9 - i) * ew, bottom, ew, ch),
            10 => Rect::new(x, bottom, cw, ch),
            11..=19 => Rect::new(x, y + ch + (19 - i) * eh, cw, eh),
            20 => Rect::new(x, y, cw, ch),
            21..=29 => Rect::new(x + cw + (i - 21) * ew, y, ew, ch),
            30 => Rect::new(right, y, cw, ch),
            _ => Rect::new(right, y + ch + (i - 31) * eh, cw, eh),
        }
    }

    fn center(&self) -> Rect {
        Rect::new(self.x + self.cw, self.y + self.ch, 9 * self.ew, 9 * self.eh)
    }
}

pub fn fits(area: Rect) -> bool {
    area.height > CARD_H + 1 && Geo::fit(board_area(area)).is_some()
}

fn board_area(area: Rect) -> Rect {
    Rect::new(
        area.x,
        area.y + CARD_H,
        area.width,
        area.height.saturating_sub(CARD_H + 1),
    )
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    surface(frame, frame.area(), TABLE);
    player_cards(
        frame,
        Rect::new(area.x, area.y, area.width, CARD_H),
        app,
        hits,
    );
    let geo = Geo::fit(board_area(area)).expect("fits() was checked");
    board(frame, &geo, app, hits);
    dice_throw(frame, &geo, area, app);
    footer(
        frame,
        Rect::new(area.x, area.bottom() - 1, area.width, 1),
        app,
        hits,
    );
}

/// The middle of the board: focus banner, deed or portrait, dice tray,
/// journal, turn card.
struct Middle {
    banner: Rect,
    left: Rect,
    tray: Rect,
    journal: Rect,
    card: Rect,
}

fn middle(c: Rect) -> Middle {
    // Pawns stand in the ring outside this content, so the insets stay
    // full height and no panel sits in their rows. The banner comes
    // first inside the content; the deed column runs 13 tall beside
    // the card, and the tray/journal row is a compact 10 (the tray's
    // label lives on its top row).
    let content = Rect::new(
        c.x + RING_COLS + 1,
        c.y + RING_ROWS,
        c.width - 2 * (RING_COLS + 1),
        c.height - 2 * RING_ROWS,
    );
    let row_y = content.y + 3;
    Middle {
        banner: Rect::new(content.x, content.y, content.width, 3),
        left: Rect::new(content.x, row_y, 21, 13),
        tray: Rect::new(content.x + 22, row_y, 31, 10),
        journal: Rect::new(content.x + 55, row_y, content.width.saturating_sub(55), 10),
        card: Rect::new(
            content.x + 22,
            row_y + 10,
            content.width.saturating_sub(22),
            content.height - 3 - 10,
        ),
    }
}

/// While the dice roll they are thrown from the roller's card, spin through
/// the air, bounce three times on the table and slide into the tray.
fn dice_throw(frame: &mut Frame, geo: &Geo, area: Rect, app: &App) {
    let Some(roll) = app.rolling.as_ref().filter(|_| app.motion) else {
        return;
    };
    let t = (roll.started.elapsed().as_secs_f32() / crate::app::ROLL_TIME.as_secs_f32()).min(1.0);
    let game = &app.game;
    let count = game.players.len() as u16;
    let card_w = (area.width / count).min(34);
    let cards_x = area.x + (area.width - card_w * count) / 2;
    let seat = game.actor();
    let start_x = f32::from(cards_x + seat as u16 * card_w + card_w / 2) - 14.0;
    let start_y = f32::from(area.y + CARD_H) * 2.0 - 4.0;
    let (rest_x, rest_y) = board::tray_spot(middle(geo.center()).tray);
    let clip = Rect::new(area.x, area.y, area.width, area.height.saturating_sub(1));
    let buf = frame.buffer_mut();
    for index in 0..2 {
        // The second die trails a little and bounces to its own rhythm.
        let t = ((t - index as f32 * 0.04) / (1.0 - 0.04)).clamp(0.0, 1.0);
        let slide = 1.0 - (1.0 - (t / 0.9).min(1.0)).powi(3);
        let gx = start_x
            + index as f32 * 16.0
            + (rest_x as f32 + index as f32 * 17.0 - start_x - index as f32 * 16.0) * slide;
        let gy = start_y + (rest_y as f32 - start_y) * slide;
        // Height above the table: one long throw, then three shrinking bounces.
        const HOPS: [(f32, f32, f32); 4] = [
            (0.0, 0.42, 16.0),
            (0.42, 0.62, 7.0),
            (0.62, 0.76, 3.0),
            (0.76, 0.86, 1.2),
        ];
        let height = HOPS
            .iter()
            .find(|(a, b, _)| t >= *a && t < *b)
            .map_or(0.0, |(a, b, peak)| {
                ((t - a) / (b - a) * std::f32::consts::PI).sin() * peak
            });
        let tint = if index == 0 {
            rgb(0xfff4dc)
        } else {
            rgb(0xf6d998)
        };
        pixel::oval(
            buf,
            clip,
            gx + 7.0,
            gy + 14.6,
            (6.5 - height * 0.25).max(2.5),
            0.9,
            SHADOW,
        );
        let (x, py) = (gx.round() as i32, (gy - height).round() as i32);
        let spin = (t * 26.0) as usize + index * 3;
        if height > 2.0 {
            art::spinning_die(buf, clip, x, py, spin as u8, tint);
        } else {
            // Touching down, it shows a face drawn fresh each frame.
            let face = rand::random_range(1..=6);
            art::die(buf, clip, x, py, face, tint);
        }
    }
}

fn player_cards(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let game = &app.game;
    let count = game.players.len() as u16;
    let width = (area.width / count).min(34);
    let x0 = area.x + (area.width - width * count) / 2;
    let worths: Vec<_> = (0..game.players.len())
        .map(|seat| super::net_worth(game, seat))
        .collect();
    let richest = worths.iter().copied().max().unwrap_or(1).max(1);
    let breath = pulse(app);
    for (seat, player) in game.players.iter().enumerate() {
        let card = Rect::new(x0 + seat as u16 * width, area.y, width - 1, area.height);
        let hue = rgb(TOKENS[player.settings.token].2);
        let active = seat == game.actor() && !player.out && !matches!(game.phase, Phase::Opening);
        let bg = if player.out {
            TABLE
        } else if active {
            mix(hue, FELT, 0.72 - 0.1 * breath)
        } else {
            PANEL
        };
        surface(frame, card, bg);
        // A coloured lip on top: bright for the player to move.
        frame.render_widget(
            Block::default().style(Style::new().bg(if active { hue } else { mix(hue, bg, 0.6) })),
            Rect::new(card.x, card.y, card.width, 1),
        );
        if !player.out {
            let buf = frame.buffer_mut();
            let lift = if active && app.motion {
                (((app.fx.seconds() * 3.0).sin() + 1.0) * 0.5).round() as i32
            } else {
                0
            };
            art::big_pawn(
                buf,
                card,
                i32::from(card.x) + 1,
                i32::from(card.y) * 2 + 1 - lift,
                player.settings.token,
                1,
                false,
            );
        }
        let text = Rect::new(card.x + 12, card.y + 1, card.width.saturating_sub(13), 1);
        let mut name = vec![];
        if active {
            name.push(Span::styled("▶ ", bold(INK).bg(hue)));
            name.push(Span::raw(" "));
        }
        // Tags (bot, you, away) stay whole; a long name gives way.
        let tags = board::seat_tag(app, seat);
        let used = if active { 3 } else { 0 } + tags.iter().map(Span::width).sum::<usize>();
        name.push(Span::styled(
            squeeze(player.name(), usize::from(text.width).saturating_sub(used)),
            bold(if player.out { MUTED } else { TEXT }),
        ));
        name.extend(tags);
        put(frame, text, 0, Line::from(name));
        if player.out {
            put(
                frame,
                text,
                1,
                Line::styled(tr!("✖ Phá sản", "✖ Bankrupt"), bold(RUBY)),
            );
            continue;
        }
        let shown = app
            .fx
            .cash
            .get(seat)
            .map_or(player.cash, |cash| cash.round() as i64);
        let mut cash = vec![Span::styled(money(shown), bold(GOLD))];
        if let Some(float) = app.fx.floats.iter().rev().find(|float| float.seat == seat) {
            cash.push(Span::raw(" "));
            cash.push(board::money_chip(float.amount, app.fx.age(float.at)));
        }
        put(
            frame,
            Rect {
                y: text.y + 1,
                ..text
            },
            0,
            Line::from(cash),
        );
        let place = if app.fx.walk.as_ref().is_some_and(|walk| walk.seat == seat) {
            tr!("đang đi…", "moving…").to_owned()
        } else if player.jail.is_some() {
            tr!("▥ trong tù", "▥ in jail").to_owned()
        } else {
            // The full name of the square when it fits, else its short board name.
            let full = format!("@ {}", BOARD[player.pos].name());
            if full.chars().count() <= usize::from(text.width) {
                full
            } else {
                squeeze(
                    &format!("@ {}", BOARD[player.pos].short()),
                    usize::from(text.width),
                )
            }
        };
        put(
            frame,
            Rect {
                y: text.y + 2,
                ..text
            },
            0,
            Line::styled(place, color(MUTED)),
        );
        let track = Rect {
            y: text.y + 3,
            ..text
        };
        let filled = (u32::from(track.width) * worths[seat].max(0) as u32 / richest as u32) as u16;
        frame.render_widget(
            Block::default().style(Style::new().bg(mix(hue, bg, 0.55))),
            Rect {
                width: filled.min(track.width),
                ..track
            },
        );
        let chips: Vec<_> = game
            .asset_ids(seat)
            .take(track.width as usize)
            .map(|deed| {
                Span::styled(
                    if game.titles[deed].mortgaged {
                        "□"
                    } else {
                        "■"
                    },
                    bold(tone(deed)),
                )
            })
            .collect();
        put(frame, track, 0, Line::from(chips));
        hits.control(card, Target::Assets(seat));
    }
}

fn board(frame: &mut Frame, geo: &Geo, app: &App, hits: &mut HitMap) {
    let center = geo.center();
    let hovered = app
        .pointer
        .point
        .filter(|_| app.modals.is_empty())
        .and_then(|point| (0..BOARD_LEN).find(|&id| geo.tile(id).contains(point)));
    center_panel(frame, center, app, hits, hovered);
    for id in 0..BOARD_LEN {
        let rect = geo.tile(id);
        hits.tile(id, rect);
        tile(frame, rect, app, id, hovered == Some(id));
    }
    // Pulsing badges, on top of the art, where the player can build right now.
    let glow = mix(rgb(0x57c27a), PAPER, 0.4 * pulse(app));
    for id in (0..BOARD_LEN).filter(|&id| can_build(app, id)) {
        let r = geo.tile(id);
        let badge = Rect::new(r.right().saturating_sub(4), r.y + 1, 4, 1);
        frame.render_widget(Paragraph::new("⌂+ ").style(bold(INK).bg(glow)), badge);
    }
    pawns(frame, geo, app, hits);
    walk_overlay(frame, geo, app);
    let whole = Rect::new(
        geo.x,
        geo.y,
        2 * geo.cw + 9 * geo.ew,
        2 * geo.ch + 9 * geo.eh,
    );
    board::drag_ghost(frame, whole, app);
}

fn tile(frame: &mut Frame, r: Rect, app: &App, id: Space, hovered: bool) {
    let game = &app.game;
    let deed = BOARD[id];
    let title = &game.titles[id];
    let accent = tone(id);
    let steps = board::path_steps(app, id);
    let left = match game.phase {
        Phase::Moving { left } => left,
        _ => 0,
    };
    let destination = left > 0 && steps == Some(left);
    let breath = pulse(app);
    let turn = game.turn;
    let here = game.players[turn].pos == id
        && app.fx.walk.is_none()
        && !matches!(game.phase, Phase::Opening);
    let hue = tint(app, turn);
    // Each square is its group colour washed into the felt; neighbours differ
    // by a touch of light instead of a dark seam.
    let rest = mix(accent, FELT, if id.is_multiple_of(2) { 0.8 } else { 0.84 });
    let body_bg = if destination {
        mix(MINT, rest, 0.55 - 0.2 * breath)
    } else if steps.is_some() {
        mix(GOLD, rest, 0.75)
    } else if app.tile == id && app.pinned {
        mix(accent, rest, 0.45)
    } else if hovered {
        mix(accent, rest, 0.65)
    } else if here {
        mix(hue, rest, 0.7 - 0.12 * breath)
    } else {
        rest
    };
    surface(frame, r, body_bg);
    let band = Rect::new(r.x, r.y, r.width, 1);
    let (band_bg, mark) = if destination {
        (mix(MINT, PAPER, 0.4 * breath), "◆")
    } else if here {
        (mix(hue, PAPER, 0.45 * breath), "▼")
    } else if app.tile == id && app.pinned {
        (PAPER, "")
    } else {
        (accent, "")
    };
    let occupants: Vec<Seat> = game
        .active()
        .filter(|&p| game.players[p].pos == id)
        .collect();
    let prefix = format!("{mark}{:02} ", id + 1);
    let room = band
        .width
        .saturating_sub(prefix.chars().count() as u16 + occupants.len() as u16 + 1)
        as usize;
    let name = if deed.name().chars().count() <= room {
        deed.name()
    } else {
        board::short_name(deed, r.width)
    };
    let name: String = name.chars().take(room).collect();
    frame.render_widget(
        Paragraph::new(format!("{prefix}{name}")).style(bold(INK).bg(band_bg)),
        band,
    );
    // One dot per pawn on this square, in its colour, so the ring maps back.
    let dots: Vec<_> = occupants
        .iter()
        .map(|&seat| Span::styled("●", bold(tint(app, seat)).bg(INK)))
        .collect();
    let dots_w = dots.len() as u16;
    put(
        frame,
        Rect::new(band.right().saturating_sub(dots_w), band.y, dots_w, 1),
        0,
        Line::from(dots),
    );

    let body = Rect::new(r.x, r.y + 1, r.width, r.height - 1);
    let chip = owner_chip(app, id);
    // Free Parking shows the jackpot pot instead of a price.
    let price = if deed.kind == Kind::Parking && game.rules.jackpot {
        money(game.pot)
    } else {
        board::price_label(app, id, 5)
    };
    let buf = frame.buffer_mut();
    if body.height >= 5 {
        let x = i32::from(r.x + (r.width - 8) / 2);
        art::icon(buf, body, (x, i32::from(body.y) * 2), id, title, 2);
        let mut line = vec![Span::styled(price, color(MUTED))];
        line.extend(chip);
        frame.render_widget(
            Paragraph::new(Line::from(line)).centered(),
            Rect::new(body.x, body.bottom() - 1, body.width, 1),
        );
    } else {
        let top = i32::from(body.y) * 2 + i32::from(body.height * 2 - 4) / 2;
        art::icon(buf, body, (i32::from(r.x) + 1, top), id, title, 1);
        let info = Rect::new(r.x + 6, body.y, r.width.saturating_sub(7), body.height);
        put(frame, info, 0, Line::styled(price, color(MUTED)));
        put(frame, info, 1, Line::from(chip));
    }
}

/// The human who may build, sell or mortgage right now, if any.
fn manager(app: &App) -> Option<Seat> {
    let game = &app.game;
    let seat = game.actor();
    (app.local(seat) && game.can_manage(seat) && app.rolling.is_none()).then_some(seat)
}

fn can_build(app: &App, id: Space) -> bool {
    manager(app).is_some_and(|seat| {
        app.game.titles[id].owner == Some(seat) && app.game.assets(id, seat).build.is_some()
    })
}

fn owner_chip(app: &App, id: Space) -> Vec<Span<'static>> {
    let title = &app.game.titles[id];
    let Some(owner) = title.owner else {
        return vec![];
    };
    let mut chip = vec![Span::raw(" "), Span::styled("■", bold(tint(app, owner)))];
    if title.mortgaged {
        chip.push(Span::styled("m", bold(RUBY)));
    }
    chip
}

/// Top-left pixel of a standing pawn in front of square `id`; `fan` spreads
/// several pawns on one square.
fn stand_at(id: Space, rect: Rect, center: Rect, fan: f32, slot: f32) -> (f32, f32) {
    let mid_x = f32::from(rect.x) + f32::from(rect.width) / 2.0 - 5.0;
    let mid_y = f32::from(rect.y) * 2.0 + f32::from(rect.height) - 5.0;
    let (x, py) = match side(id) {
        Side::Bottom => (mid_x + fan * 6.0, f32::from(center.bottom()) * 2.0 - 10.0),
        Side::Top => (mid_x + fan * 6.0, f32::from(center.y) * 2.0),
        Side::Left => (f32::from(center.x) + slot * 7.0, mid_y),
        Side::Right => (f32::from(center.right()) - 10.0 - slot * 7.0, mid_y),
    };
    (
        x.clamp(f32::from(center.x), f32::from(center.right()) - 10.0),
        py.clamp(
            f32::from(center.y) * 2.0,
            f32::from(center.bottom()) * 2.0 - 10.0,
        ),
    )
}

fn pawns(frame: &mut Frame, geo: &Geo, app: &App, hits: &mut HitMap) {
    let game = &app.game;
    let center = geo.center();
    let walker = app.fx.walk.as_ref().map(|walk| walk.seat);
    let dragging = app.pointer.drag.is_some();
    let actor = game.turn;
    let visible: Vec<Seat> = game
        .active()
        .filter(|&seat| Some(seat) != walker && !(dragging && seat == actor))
        .collect();
    let mut placed = vec![];
    for &seat in &visible {
        let pos = game.players[seat].pos;
        let group: Vec<_> = visible
            .iter()
            .copied()
            .filter(|&other| game.players[other].pos == pos)
            .collect();
        let slot = group.iter().position(|&other| other == seat).unwrap();
        let fan = slot as f32 - (group.len() - 1) as f32 / 2.0;
        let (x, py) = stand_at(pos, geo.tile(pos), center, fan, slot as f32);
        placed.push((seat, x, py));
    }
    // The player to move is drawn last, over anyone sharing the square.
    placed.sort_by_key(|&(seat, ..)| seat == actor && !matches!(game.phase, Phase::Opening));
    let breath = pulse(app);
    let buf = frame.buffer_mut();
    for &(seat, x, py) in &placed {
        let hue = tint(app, seat);
        if seat == actor && !matches!(game.phase, Phase::Opening) {
            // The glow stays inside the ring: it must not paint over the turn card.
            pixel::oval(
                buf,
                center,
                x + 5.0,
                py + 6.0,
                7.5,
                6.0,
                mix(hue, FELT, 0.8 - 0.12 * breath),
            );
        }
        pixel::oval(
            buf,
            center,
            x + 5.0,
            py + 10.2,
            5.0,
            1.0,
            mix(hue, FELT, 0.45),
        );
    }
    for &(seat, x, py) in &placed {
        let active = seat == actor && !matches!(game.phase, Phase::Opening);
        let token = game.players[seat].settings.token;
        art::big_pawn(buf, center, x as i32, py as i32, token, 1, false);
        if active {
            let area = Rect::new(x as u16, (py / 2.0) as u16, 10, 5).intersection(center);
            hits.pawn(game.players[seat].pos, area);
        }
    }
}

fn walk_overlay(frame: &mut Frame, geo: &Geo, app: &App) {
    let Some(walk) = &app.fx.walk else {
        return;
    };
    let hops = walk.path.len() - 1;
    if hops == 0 {
        return;
    }
    let center = geo.center();
    let travelled = walk.progress(app.fx.now) * hops as f32;
    let index = (travelled.floor() as usize).min(hops - 1);
    let step = travelled - index as f32;
    let anchor = |id: Space| stand_at(id, geo.tile(id), center, 0.0, 0.0);
    let (ax, ay) = anchor(walk.path[index]);
    let (bx, by) = anchor(walk.path[index + 1]);
    // Ease each hop so the pawn lifts off quickly and settles softly.
    let eased = 1.0 - (1.0 - step).powi(2);
    let hop = (step * std::f32::consts::PI).sin() * if walk.jump { 16.0 } else { 7.0 };
    let x = ax + (bx - ax) * eased;
    let ground = ay + (by - ay) * eased;
    let hue = tint(app, walk.seat);
    let buf = frame.buffer_mut();
    pixel::oval(
        buf,
        center,
        x + 5.0,
        ground + 10.2,
        5.0 - hop * 0.2,
        1.0,
        mix(hue, FELT, 0.45),
    );
    pixel::oval(
        buf,
        center,
        x + 5.0,
        ground + 10.2,
        3.5 - hop * 0.15,
        0.6,
        SHADOW,
    );
    let token = app.game.players[walk.seat].settings.token;
    art::big_pawn(
        buf,
        center,
        x.round() as i32,
        (ground - hop).round() as i32,
        token,
        1,
        false,
    );
}

fn center_panel(frame: &mut Frame, c: Rect, app: &App, hits: &mut HitMap, hovered: Option<Space>) {
    surface(frame, c, FELT);
    let Middle {
        banner,
        left,
        tray,
        journal,
        card,
    } = middle(c);
    // The situation first: the banner names the actor, the decision and
    // the square that matters right now.
    focus_banner(frame, banner, app);
    // Hover wins, then the ↑/↓-pinned square, then the square the turn
    // player has landed on: its deed stays up without hunting by mouse.
    let landed = match &app.game.phase {
        Phase::Opening | Phase::Moving { .. } => None,
        _ => Some(app.game.players[app.game.turn].pos),
    };
    let pinned = app.pinned.then_some(app.tile);
    match hovered.or(pinned).or(landed) {
        Some(id) => deed_card(
            frame,
            left,
            app,
            id,
            hits,
            hovered.is_none() && pinned == Some(id),
        ),
        None => board::portrait(frame, left, app),
    }
    board::dice_tray(frame, tray, app, true);
    turn_card(frame, card, app, hits);
    if journal.width >= 14 {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(tr!(" Sổ ván ", " Game log "), bold(INK).bg(MINT)),
                Span::styled(tr!("  L xem hết", "  L for all"), color(MUTED)),
            ])),
            Rect {
                height: 1,
                ..journal
            },
        );
        feed(
            frame,
            Rect::new(journal.x, journal.y + 2, journal.width, journal.height - 2),
            app,
        );
    }
}

/// The one line that says what is happening now, across the top of the
/// centre: whose move it is, what is being decided, and the square that
/// matters (destination while moving, the lot while buying, else the
/// decision's own detail), with the actor's cash at the right edge.
fn focus_banner(frame: &mut Frame, area: Rect, app: &App) {
    let game = &app.game;
    let decision = app.decision();
    let actor = game.actor();
    let mine = !app.bot_turn();
    let hue = tint(app, actor);
    let glow = if mine { pulse(app) } else { 0.0 };
    let bg = mix(FELT, hue, 0.12);
    let edge = if mine {
        mix(hue, PAPER, 0.15 + 0.4 * glow)
    } else {
        mix(hue, FELT, 0.55)
    };
    frame.render_widget(
        Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::new().fg(edge).bg(bg))
            .style(Style::new().bg(bg)),
        area,
    );
    let inner = Rect::new(area.x + 1, area.y + 1, area.width - 2, 1);
    if let Some(message) = app.message.as_deref().or(app.save_error.as_deref()) {
        put(
            frame,
            inner,
            0,
            Line::from(Span::styled(format!(" ✕ {message} "), bold(INK).bg(RUBY))),
        );
        return;
    }
    let heading = if !mine && matches!(game.phase, Phase::Roll) {
        tr!("Chờ tung", "Waiting for roll")
    } else {
        decision.title
    };
    let tag = format!(" {} ", heading.to_uppercase());
    let player = &game.players[actor];
    let who = format!("{} · {} ", player.name(), money(player.cash));
    let room =
        usize::from(inner.width).saturating_sub(tag.chars().count() + who.chars().count() + 2);
    let detail = if let Phase::Moving { left } = game.phase {
        let pos = game.players[game.turn].pos;
        let end = (pos + usize::from(left)) % BOARD_LEN;
        tr!(
            format!("kéo quân → {} · còn {left} bước", BOARD[end].name()),
            format!("drag to → {} · {left} steps left", BOARD[end].name())
        )
    } else if let Phase::Purchase(id) = game.phase {
        let price = money(BOARD[id].price);
        let name = player.name();
        let label = format!("{name} · {}", BOARD[id].name());
        let label = if label.chars().count() + 3 + price.len() <= room {
            label
        } else {
            format!("{} · {}", name, BOARD[id].short())
        };
        format!("{label} · {price}")
    } else {
        decision.detail.replace('\n', " · ")
    };
    let detail_text = format!(" {} ", squeeze(detail.trim(), room));
    let used = tag.chars().count() + detail_text.chars().count() + who.chars().count();
    let pad = usize::from(inner.width).saturating_sub(used);
    put(
        frame,
        inner,
        0,
        Line::from(vec![
            Span::styled(
                tag,
                bold(INK).bg(if mine {
                    mix(hue, PAPER, 0.25 * glow)
                } else {
                    edge
                }),
            ),
            Span::styled(detail_text, bold(TEXT).bg(bg)),
            Span::styled(" ".repeat(pad), Style::new().bg(bg)),
            Span::styled(who, bold(MINT).bg(bg)),
        ]),
    );
}

/// What the player can do now: a framed card in the player's colour with the
/// turn's choices as big buttons, numbered for the keyboard.
fn turn_card(frame: &mut Frame, card: Rect, app: &App, hits: &mut HitMap) {
    if card.height < 3 || card.width < 24 {
        return;
    }
    let game = &app.game;
    let decision = app.decision();
    let actor = game.actor();
    let hue = tint(app, actor);
    let mine = !app.bot_turn();
    let glow = if mine { pulse(app) } else { 0.0 };
    let bg = mix(FELT, hue, 0.12);
    let edge = if mine {
        mix(hue, PAPER, 0.15 + 0.4 * glow)
    } else {
        mix(hue, FELT, 0.55)
    };
    frame.render_widget(
        Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::new().fg(edge).bg(bg))
            .style(Style::new().bg(bg)),
        card,
    );
    // Title in the top border: whose turn and what is being decided.
    let title = Rect::new(card.x + 2, card.y, card.width.saturating_sub(4), 1);
    let mut head = vec![];
    if let Some(message) = app.message.as_deref().or(app.save_error.as_deref()) {
        head.push(Span::styled(format!(" ✕ {message} "), bold(INK).bg(RUBY)));
    } else {
        // The situation itself lives in the banner on top now; the card
        // border just names whose choices these are.
        let tag = if mine { " ▶ " } else { " ◌ " };
        let player = &game.players[actor];
        head.push(Span::styled(
            format!(
                "{tag}{} · {} · {} ",
                player.name(),
                BOARD[player.pos].short(),
                money(player.cash)
            ),
            bold(INK).bg(if mine {
                mix(hue, PAPER, 0.25 * glow)
            } else {
                edge
            }),
        ));
    }
    put(frame, title, 0, Line::from(head));

    let body = Rect::new(card.x + 2, card.y + 1, card.width - 4, card.height - 2);
    let busy = if app.rolling.is_some() {
        Some(tr!("Đang tung xúc xắc", "Rolling the dice").to_owned())
    } else if app.walking() {
        Some(tr!("Quân đang đi", "Pawn on the move").to_owned())
    } else if !mine && !matches!(game.phase, Phase::Won(_)) {
        let name = game.players[actor].name();
        Some(if game.players[actor].settings.bot && app.net.is_none() {
            tr!(
                format!("{name} (máy) đang suy nghĩ"),
                format!("{name} (bot) is thinking")
            )
        } else {
            tr!(format!("Chờ {name}"), format!("Waiting for {name}"))
        })
    } else {
        None
    };
    if let Some(busy) = &busy {
        let dots = if app.motion {
            ((app.fx.seconds() * 3.0) as usize % 4).min(3)
        } else {
            3
        };
        let text = format!("{busy}{}", ".".repeat(dots));
        frame.render_widget(
            Paragraph::new(Line::styled(text, bold(mix(MINT, PAPER, 0.3 * pulse(app))))).centered(),
            Rect::new(
                body.x,
                body.y + body.height.saturating_sub(1) / 2,
                body.width,
                1,
            ),
        );
    } else {
        buttons(frame, body, app, &decision.choices, glow, hits);
    }

    // Bottom border: the property button, a build hint and the keys.
    let foot = Rect::new(
        card.x + 2,
        card.bottom() - 1,
        card.width.saturating_sub(4),
        1,
    );
    let mut x = foot.x;
    if mine
        && let Some(seat) = manager(app)
        && game.asset_ids(seat).next().is_some()
    {
        let label = tr!(" ▣ Tài sản ", " ▣ Property ");
        let button = Rect::new(x, foot.y, label.chars().count() as u16, 1);
        let hover = app
            .pointer
            .point
            .is_some_and(|point| button.contains(point));
        frame.render_widget(
            Paragraph::new(label).style(if hover {
                bold(INK).bg(GOLD)
            } else {
                bold(GOLD).bg(bg)
            }),
            button,
        );
        hits.control(button, Target::Assets(seat));
        x = button.right() + 1;
        if (0..BOARD_LEN).any(|id| can_build(app, id)) {
            let hint = tr!(
                " ⌂+ xây được: bấm ô có dấu ⌂+ ",
                " ⌂+ you can build: click a ⌂+ square "
            );
            put(
                frame,
                Rect::new(x, foot.y, foot.right().saturating_sub(x), 1),
                0,
                Line::styled(
                    hint,
                    bold(INK).bg(mix(rgb(0x57c27a), PAPER, 0.3 * pulse(app))),
                ),
            );
            x += hint.chars().count() as u16 + 1;
        }
    }
    let keys = if mine && busy.is_none() {
        tr!(" Enter chọn · 1–9 · ←→ ", " Enter pick · 1–9 · ←→ ")
    } else {
        tr!(" Enter bỏ qua ", " Enter skips ")
    };
    let kw = keys.chars().count() as u16;
    if x + kw <= foot.right() {
        put(
            frame,
            Rect::new(foot.right() - kw, foot.y, kw, 1),
            0,
            Line::styled(keys, color(MUTED).bg(bg)),
        );
    }
}

/// The turn's choices as a grid of buttons: the selected one glows gold.
fn buttons(
    frame: &mut Frame,
    body: Rect,
    app: &App,
    choices: &[crate::app::Choice],
    glow: f32,
    hits: &mut HitMap,
) {
    let n = choices.len();
    if n == 0 || body.height == 0 {
        return;
    }
    let longest = choices
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0) as u16;
    let gap = 2;
    let fits = |cols: u16| (body.width + gap) / cols >= longest + 8;
    let mut cols = (n as u16).min(3);
    while cols > 1 && !fits(cols) {
        cols -= 1;
    }
    let rows = (n as u16).div_ceil(cols);
    // Room to spare gives each button a lip underneath.
    let tall = body.height >= rows * 2;
    let step = if tall { 2 } else { 1 };
    let top = body.y + body.height.saturating_sub(rows * step) / 2;
    // Buttons are as wide as they need to be, up to an equal share of the row.
    let width = ((body.width + gap) / cols - gap).min((longest + 16).max(30));
    let row_w = cols * width + (cols - 1) * gap;
    let left = body.x + body.width.saturating_sub(row_w) / 2;
    for (index, (label, command)) in choices.iter().enumerate() {
        let (row, col) = (index as u16 / cols, index as u16 % cols);
        let y = top + row * step;
        if y >= body.bottom() {
            break;
        }
        // The last row is centred when it is not full.
        let in_row = if row == rows - 1 {
            n as u16 - row * cols
        } else {
            cols
        };
        let offset = (cols - in_row) * (width + gap) / 2;
        let rect = Rect::new(left + offset + col * (width + gap), y, width, 1);
        let hint = app.game.consequence(command);
        let hit = Rect {
            height: if tall && !hint.is_empty() { 2 } else { 1 },
            ..rect
        };
        let hover = app.pointer.point.is_some_and(|point| hit.contains(point));
        let selected = index == app.selected;
        let face = if hover {
            GOLD
        } else if selected {
            mix(GOLD, PAPER, 0.35 * glow)
        } else {
            mix(PANEL, PAPER, 0.16)
        };
        let ink = if hover || selected { INK } else { TEXT };
        let key = Span::styled(
            format!(" {} ", index + 1),
            bold(INK).bg(if hover || selected {
                mix(face, INK, 0.15)
            } else {
                GOLD
            }),
        );
        let marker = if selected { "▶ " } else { "" };
        let label = squeeze(label, usize::from(rect.width.saturating_sub(8)));
        let text = format!(" {marker}{label} ");
        let used = 3 + text.chars().count() as u16;
        let pad = rect.width.saturating_sub(used) / 2;
        let line = Line::from(vec![
            Span::styled(" ".repeat(pad as usize), Style::new().bg(face)),
            key,
            Span::styled(text, bold(ink).bg(face)),
            Span::styled(
                " ".repeat(rect.width.saturating_sub(pad + used) as usize),
                Style::new().bg(face),
            ),
        ]);
        frame.render_widget(Paragraph::new(line), rect);
        if tall && y + 1 < body.bottom() {
            let lip = Rect::new(rect.x, y + 1, rect.width, 1);
            let under = frame.buffer_mut()[(lip.x, lip.y)].bg;
            if hint.is_empty() {
                put(
                    frame,
                    lip,
                    0,
                    Line::styled(
                        "▀".repeat(rect.width as usize),
                        Style::new().fg(mix(face, INK, 0.45)).bg(under),
                    ),
                );
            } else {
                frame.render_widget(
                    Paragraph::new(squeeze(&hint, lip.width as usize))
                        .centered()
                        .style(color(PAPER).bg(mix(face, INK, 0.76))),
                    lip,
                );
            }
        }
        hits.control(hit, Target::Turn(index));
    }
}

/// A printed deed for the hovered or pinned square, with its own actions.
fn deed_card(frame: &mut Frame, area: Rect, app: &App, id: Space, hits: &mut HitMap, pinned: bool) {
    let game = &app.game;
    let deed = BOARD[id];
    let title = &game.titles[id];
    let accent = tone(id);
    surface(frame, area, mix(accent, FELT, 0.86));
    let band = Rect::new(area.x, area.y, area.width, 1);
    // Long names end in "…" rather than running under the close button.
    let room = usize::from(area.width).saturating_sub(if pinned { 7 } else { 4 });
    frame.render_widget(
        Paragraph::new(format!(" {:02} {}", id + 1, squeeze(deed.name(), room)))
            .style(bold(INK).bg(accent)),
        band,
    );
    if pinned {
        let close = Rect::new(band.right() - 3, band.y, 3, 1);
        frame.render_widget(Paragraph::new(" ✕ ").style(bold(INK).bg(PAPER)), close);
        hits.control(close, Target::Key(KeyCode::Home));
    }
    let buf = frame.buffer_mut();
    // A smaller picture than before leaves room for every line and button.
    art::icon(
        buf,
        area,
        (
            i32::from(area.x + (area.width - 8) / 2),
            i32::from(area.y + 1) * 2,
        ),
        id,
        title,
        2,
    );
    let info = Rect::new(area.x + 1, area.y + 5, area.width - 2, area.height - 5);
    let mut lines = vec![];
    if deed.price > 0 {
        lines.push(Line::styled(
            tr!(
                format!("Giá {}", money(deed.price)),
                format!("Price {}", money(deed.price))
            ),
            bold(TEXT),
        ));
        lines.push(Line::styled(
            squeeze(
                &tr!(
                    format!("Thế chấp được {}", money(deed.mortgage())),
                    format!("Mortgage value {}", money(deed.mortgage()))
                ),
                usize::from(info.width),
            ),
            color(MUTED),
        ));
        lines.push(board::rent_ladder(app, id));
        lines.push(match title.owner {
            Some(owner) => Line::from(vec![
                Span::styled("■ ", bold(tint(app, owner))),
                Span::styled(
                    // The name gives way to the building count.
                    squeeze(
                        game.players[owner].name(),
                        usize::from(info.width).saturating_sub(
                            2 + match title.level() {
                                _ if title.mortgaged => 13,
                                0 => 0,
                                _ => 10,
                            },
                        ),
                    ),
                    bold(TEXT),
                ),
                match title.level() {
                    _ if title.mortgaged => {
                        Span::styled(tr!(" · thế chấp", " · mortgaged"), bold(RUBY))
                    }
                    0 => Span::raw(""),
                    5 => Span::styled(tr!(" · 1 khách sạn", " · 1 hotel"), bold(RUBY)),
                    level => Span::styled(
                        tr!(
                            format!(" · {level} nhà"),
                            if level == 1 {
                                " · 1 house".to_owned()
                            } else {
                                format!(" · {level} houses")
                            }
                        ),
                        bold(MINT),
                    ),
                },
            ]),
            None => Line::styled(tr!("Ngân hàng đang giữ", "Held by the bank"), color(MUTED)),
        });
    } else {
        let note = match deed.kind {
            Kind::Go => tr!("Đi qua nhận $200", "Collect $200 passing").to_owned(),
            Kind::Tax(amount) => tr!(
                format!("Nộp {}", money(amount)),
                format!("Pay {}", money(amount))
            ),
            Kind::Draw(deck) => tr!(
                format!("Rút thẻ {}", deck.label()),
                format!("Draw a {} card", deck.label())
            ),
            Kind::Jail => tr!("Ghé thăm / ngồi tù", "Visiting / in jail").to_owned(),
            Kind::GoToJail => tr!("Đi thẳng vào tù", "Go straight to jail").to_owned(),
            Kind::Parking if game.rules.jackpot => tr!(
                format!("Hũ đang có {}", money(game.pot)),
                format!("Pot holds {}", money(game.pot))
            ),
            _ => tr!("Nghỉ chân", "Free rest").to_owned(),
        };
        lines.push(Line::styled(note, bold(TEXT)));
    }
    // A line too long for the card wraps instead of being cut off.
    let text = Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true });
    let first = text.line_count(info.width) as u16;
    frame.render_widget(text, info);
    for (index, (label, _)) in deed_actions(app, id).iter().enumerate() {
        let row = Rect::new(info.x - 1, info.y + first + index as u16, area.width, 1);
        if row.y >= area.bottom() {
            break;
        }
        let hover = app.pointer.point.is_some_and(|point| row.contains(point));
        let style = if hover {
            bold(INK).bg(GOLD)
        } else {
            bold(GOLD).bg(PANEL)
        };
        let label = squeeze(label, usize::from(area.width.saturating_sub(3)));
        frame.render_widget(Paragraph::new(format!(" › {label}")).style(style), row);
        hits.control(row, Target::Deed(id, index));
    }
}

fn footer(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    frame.render_widget(Block::default().style(Style::new().bg(PANEL)), area);
    put(frame, area, 0, Line::from(highlight(" TYCOON ", GOLD)));
    let mut x = area.x + 10;
    for (label, key) in [
        (tr!("Esc Menu", "Esc Menu"), KeyCode::Esc),
        (tr!("N Mới", "N New"), KeyCode::Char('n')),
        (tr!("M Tài sản", "M Property"), KeyCode::Char('m')),
        (tr!("T Đổi", "T Trade"), KeyCode::Char('t')),
        (tr!("L Sổ", "L Log"), KeyCode::Char('l')),
        (tr!("B Danh mục", "B Squares"), KeyCode::Char('b')),
        (tr!("? Luật", "? Rules"), KeyCode::Char('?')),
        (tr!("O Cài đặt", "O Settings"), KeyCode::Char('o')),
        (tr!("G English", "G Tiếng Việt"), KeyCode::Char('g')),
        (tr!("Q Thoát", "Q Quit"), KeyCode::Char('q')),
    ] {
        let (cap, rest) = label.split_once(' ').unwrap_or((label, ""));
        let width = label.chars().count() as u16 + 2;
        let button = Rect::new(x, area.y, width, 1);
        let hover = app
            .pointer
            .point
            .is_some_and(|point| button.contains(point));
        let (bg, fg) = if hover { (GOLD, INK) } else { (PANEL, TEXT) };
        put(
            frame,
            button,
            0,
            Line::from(vec![
                Span::styled(
                    format!(" {cap}"),
                    bold(if hover { INK } else { GOLD }).bg(bg),
                ),
                Span::styled(format!(" {rest} "), bold(fg).bg(bg)),
            ]),
        );
        hits.control(button, Target::Key(key));
        x += width;
    }
    let hint = tr!("kéo quân · rê ô xem thẻ ", "drag pawns · hover squares ");
    let width = hint.chars().count() as u16;
    if x + width < area.right() {
        put(
            frame,
            Rect::new(area.right() - width, area.y, width, 1),
            0,
            Line::styled(hint, color(MUTED)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn card_words(app: &App, id: Space, width: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, 13)).unwrap();
        terminal
            .draw(|frame| {
                let mut hits = HitMap::default();
                deed_card(frame, Rect::new(0, 0, width, 13), app, id, &mut hits, true);
            })
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..13)
            .flat_map(|y| {
                let row: String = (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect();
                row.split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|word| !word.chars().all(|ch| "▀▄█▌▐".contains(ch)))
            .collect()
    }

    #[test]
    fn deed_cards_never_cut_a_word() {
        use crate::game::{Game, Rules, default_settings};
        let dir = tempfile::tempdir().unwrap();
        let mut settings: Vec<_> = default_settings().into_iter().take(2).collect();
        settings[0].name = "Christopher Columbus".into();
        let game = Game::with_rules(settings, Rules::classic());
        let mut app = App::with_audio(
            game,
            dir.path().join("s.json"),
            crate::audio::Audio::new(true),
            crate::save::Prefs::default(),
        );
        app.game.phase = Phase::End;
        let mut problems = vec![];
        for english in [true, false] {
            for state in 0..4 {
                for (id, tile) in BOARD.iter().enumerate() {
                    let title = &mut app.game.titles[id];
                    *title = Default::default();
                    if tile.price > 0 && state > 0 {
                        title.owner = Some(0);
                        match (state, tile.group()) {
                            (1, Some(_)) => title.costs = vec![50],
                            (2, Some(_)) => title.costs = vec![50; 5],
                            (3, _) => title.mortgaged = true,
                            _ => {}
                        }
                    }
                    crate::lang::force(english, || {
                        let wide = card_words(&app, id, 70);
                        for word in card_words(&app, id, 21) {
                            if !wide.contains(&word) && !word.ends_with('…') {
                                problems.push(format!(
                                    "{} #{id} state {state}: {word:?}",
                                    if english { "en" } else { "vi" }
                                ));
                            }
                        }
                    });
                }
                for title in &mut app.game.titles {
                    *title = Default::default();
                }
            }
        }
        assert!(problems.is_empty(), "cut words:\n{}", problems.join("\n"));
    }

    #[test]
    fn pawns_on_the_bottom_row_never_cover_the_turn_card() {
        use crate::game::{Game, Rules, default_settings};
        use std::time::Duration;
        let dir = tempfile::tempdir().unwrap();
        let mut game = Game::with_rules(
            default_settings().into_iter().take(3).collect(),
            Rules::default(),
        );
        game.phase = Phase::Roll;
        game.titles[15].owner = Some(0);
        let mut app = App::with_audio(
            game,
            dir.path().join("s.json"),
            crate::audio::Audio::new(true),
            crate::save::Prefs::default(),
        );
        app.motion = true;
        let mut terminal = Terminal::new(TestBackend::new(132, 46)).unwrap();
        let mut problems = vec![];
        for pos in 0..=10 {
            app.game.players[0].pos = pos;
            for step in 0..5 {
                // Different moments of the pawn's bob and the glow's breath.
                app.fx.now = app.fx.clock + Duration::from_millis(step * 260);
                terminal
                    .draw(|frame| {
                        let mut hits = HitMap::default();
                        draw(frame, frame.area(), &app, &mut hits);
                    })
                    .unwrap();
                let buffer = terminal.backend().buffer().clone();
                let rows: Vec<String> = (0..46)
                    .map(|y| {
                        (0..132)
                            .map(|x| buffer[(x, y)].symbol().to_owned())
                            .collect()
                    })
                    .collect();
                for needle in ["▣ Property", "Enter pick"] {
                    if !rows.iter().any(|row| row.contains(needle)) {
                        problems.push(format!("pawn on {pos}, frame {step}: {needle:?} covered"));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
