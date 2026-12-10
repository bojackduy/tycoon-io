//! Surprise pop-ups: a card bursts out of the board for every event worth a
//! cheer or a groan, with confetti for good news and a shake for bad news.
//! Chance and Community Chest cards flip over before you read them.

use ratatui::{
    Frame,
    layout::Rect,
    style::Color,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use crate::app::fx::{PopKind, Popup};
use crate::app::{App, HitMap, Target};
use crate::data::{Card, Deck, money};

use super::{GOLD, INK, MINT, PAPER, RUBY, art, board, bold, color, font, pixel, rgb};
use pixel::mix;

const W: u16 = 54;
const H: u16 = 14;

fn accent(kind: PopKind) -> Color {
    match kind {
        PopKind::Chance => rgb(0xf08a3c),
        PopKind::Chest => rgb(0x4f9be0),
        PopKind::Salary | PopKind::Gain | PopKind::Jackpot => rgb(0xe9b949),
        PopKind::Rent | PopKind::Fee => rgb(0xe0533d),
        PopKind::Tax => rgb(0xb84a8a),
        PopKind::Jail => rgb(0x7d8a96),
        PopKind::Bought | PopKind::Built => rgb(0x57c27a),
        PopKind::Doubles => rgb(0x9b7be0),
        PopKind::Bankrupt => rgb(0x5a4a4a),
        PopKind::Won => rgb(0xf2c14e),
    }
}

fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c = 1.9;
    1.0 + (c + 1.0) * (t - 1.0).powi(3) + c * (t - 1.0).powi(2)
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let Some(popup) = app.fx.popups.front() else {
        return;
    };
    let Some(shown) = popup.shown else {
        return;
    };
    let motion = app.motion;
    let t = if motion { app.fx.age(shown) } else { 1.0 };
    let held = app.fx.held(&app.game);
    let life = popup.life();
    let leaving = if held || !motion {
        0.0
    } else {
        ((t - (life - 0.28)) / 0.28).clamp(0.0, 1.0)
    };
    let card = popup.card.is_some();
    let width = W.min(area.width.saturating_sub(4));
    let height = (if card { H + 2 } else { H }).min(area.height.saturating_sub(2));
    // Pop in with an overshoot; cards then flip from their back to their face.
    let grow = ease_out_back(t / 0.3) * (1.0 - leaving * leaving);
    let (sx, sy, back) = if card {
        let flip = ((t - 0.25) / 0.45).clamp(0.0, 1.0);
        let turn = (1.0 - 2.0 * flip).abs();
        (grow.min(1.0) * turn.max(0.04), grow, flip < 0.5)
    } else {
        (grow, grow, false)
    };
    let w = ((f32::from(width) * sx).round() as u16).clamp(2, width + 4);
    let h = ((f32::from(height) * sy).round() as u16).clamp(1, height + 2);
    // Bad news shakes for half a second.
    let shake = if !popup.kind.good() && !card && motion && t < 0.6 {
        ((t * 60.0).sin() * 2.4 * (1.0 - t / 0.6)).round() as i32
    } else {
        0
    };
    let cx = i32::from(area.x + area.width / 2) + shake;
    let cy = i32::from(area.y + area.height / 2);
    let x = (cx - i32::from(w) / 2).max(i32::from(area.x)) as u16;
    let y = (cy - i32::from(h) / 2).max(i32::from(area.y)) as u16;
    let rect = Rect::new(x, y, w, h).intersection(area);
    let accent = accent(popup.kind);

    if popup.kind.good() && motion {
        confetti(frame, area, (cx, cy * 2), t, popup.kind);
    }
    // Soft shadow, then the card itself.
    let shadow = Rect::new(rect.x + 1, rect.y + 1, rect.width, rect.height).intersection(area);
    fill(frame, shadow, rgb(0x0b1617));
    let paper = if back {
        accent
    } else {
        mix(PAPER, accent, 0.08)
    };
    fill(frame, rect, paper);
    border(frame, rect, mix(accent, INK, 0.25));
    hits.control(rect, Target::Popup);
    if back {
        card_back(frame, rect, popup);
        return;
    }
    let settled = sx > 0.97 && sy > 0.97;
    if !settled || rect.width < 20 || rect.height < 8 {
        return;
    }
    contents(frame, rect, app, popup, t, held, accent, hits);
}

fn fill(frame: &mut Frame, rect: Rect, bg: Color) {
    let buf = frame.buffer_mut();
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            let cell = &mut buf[(x, y)];
            cell.reset();
            cell.set_char(' ');
            cell.bg = bg;
        }
    }
}

fn border(frame: &mut Frame, rect: Rect, fg: Color) {
    if rect.width < 2 || rect.height < 2 {
        return;
    }
    let buf = frame.buffer_mut();
    let (l, r, t, b) = (rect.left(), rect.right() - 1, rect.top(), rect.bottom() - 1);
    for x in l..=r {
        for (y, ch) in [(t, '▀'), (b, '▄')] {
            let cell = &mut buf[(x, y)];
            let bg = cell.bg;
            cell.set_char(ch).set_fg(fg).set_bg(bg);
        }
    }
    for y in t..=b {
        for (x, ch) in [(l, '▌'), (r, '▐')] {
            let cell = &mut buf[(x, y)];
            let bg = cell.bg;
            cell.set_char(ch).set_fg(fg).set_bg(bg);
        }
    }
}

/// The patterned back of a Chance or Community Chest card.
fn card_back(frame: &mut Frame, rect: Rect, popup: &Popup) {
    let deck = popup.card.map(Card::deck);
    let mark = if deck == Some(Deck::Chance) {
        "?"
    } else {
        "◆"
    };
    let buf = frame.buffer_mut();
    for y in rect.top() + 1..rect.bottom().saturating_sub(1) {
        for x in rect.left() + 1..rect.right().saturating_sub(1) {
            if (x + y * 3) % 6 == 0 {
                let cell = &mut buf[(x, y)];
                cell.set_symbol(mark)
                    .set_fg(mix(accent(popup.kind), PAPER, 0.45));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn contents(
    frame: &mut Frame,
    rect: Rect,
    app: &App,
    popup: &Popup,
    t: f32,
    held: bool,
    accent: Color,
    hits: &mut HitMap,
) {
    // Header band with the headline, letters spaced out like a stamp.
    let band = Rect::new(rect.x + 1, rect.y + 1, rect.width - 2, 1);
    fill(frame, band, accent);
    let spaced: String = popup
        .headline
        .get()
        .chars()
        .flat_map(|ch| [ch, ' '])
        .collect();
    frame.render_widget(
        Paragraph::new(spaced.trim_end().to_owned())
            .centered()
            .style(bold(INK).bg(accent)),
        band,
    );
    let inner = Rect::new(rect.x + 2, rect.y + 3, rect.width - 4, rect.height - 4);
    let buf = frame.buffer_mut();
    // Icon on the left, bobbing gently.
    let bob = if app.motion {
        ((t * 4.0).sin() * 1.2).round() as i32
    } else {
        0
    };
    let icon_w = icon(buf, inner, popup, app, bob);
    let text_x = inner.x + icon_w + 2;
    let text = Rect::new(
        text_x,
        inner.y,
        inner.right().saturating_sub(text_x),
        inner.height,
    );
    let mut y = text.y;
    if let Some(amount) = popup.amount {
        let label = if amount >= 0 {
            format!("+{}", money(amount))
        } else {
            format!("-{}", money(-amount))
        };
        let tone = if amount >= 0 {
            rgb(0x2e9e5b)
        } else {
            rgb(0xc8412c)
        };
        let scale = if font::width(&label, 1) <= i32::from(text.width) {
            1
        } else {
            0
        };
        if scale == 1 {
            // Digits roll in: the count climbs to the amount in the first half second.
            let shine = (t * 1.6).fract();
            font::draw(
                buf,
                text,
                i32::from(text.x),
                i32::from(y) * 2,
                &label,
                1,
                |_, col, _| {
                    let near = 1.0 - ((col as f32 / 30.0 - shine).abs() * 6.0).min(1.0);
                    mix(tone, rgb(0xffffff), near * 0.5)
                },
            );
            y += font::rows(1) + 1;
        } else {
            frame.render_widget(
                Paragraph::new(label).style(bold(tone)),
                Rect::new(text.x, y, text.width, 1),
            );
            y += 2;
        }
    }
    // The body types itself out.
    let body = popup.body.get();
    let shown = if app.motion {
        let count = body.chars().count();
        ((t - 0.35).max(0.0) * 70.0).min(count as f32) as usize
    } else {
        usize::MAX
    };
    let typed: String = body.chars().take(shown).collect();
    let mut lines: Vec<Line> = vec![];
    for (index, part) in typed.split('\n').enumerate() {
        lines.push(if index == 0 && popup.card.is_some() {
            Line::styled(part.to_owned(), bold(INK))
        } else {
            Line::styled(part.to_owned(), color(rgb(0x3a3a3a)))
        });
    }
    let body_h = text.bottom().saturating_sub(y).saturating_sub(1);
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: true }),
        Rect::new(text.x, y, text.width, body_h),
    );
    // Footer: the card's action for the player who drew it, else a timer bar.
    let foot = Rect::new(rect.x + 2, rect.bottom() - 2, rect.width - 4, 1);
    if held {
        let label = tr!(" ▸ Thực hiện chỉ dẫn ", " ▸ Do what it says ");
        let bw = label.chars().count() as u16;
        let button = Rect::new(foot.right().saturating_sub(bw), foot.y, bw, 1);
        let hover = app.pointer.point.is_some_and(|p| button.contains(p));
        let bg = if hover { GOLD } else { accent };
        frame.render_widget(Paragraph::new(label).style(bold(INK).bg(bg)), button);
        hits.control(button, Target::Turn(0));
        frame.render_widget(
            Paragraph::new(tr!("bấm để tiếp tục", "click to continue")).style(color(rgb(0x7a7a7a))),
            Rect::new(foot.x, foot.y, foot.width.saturating_sub(bw + 1), 1),
        );
    } else if app.motion {
        let left = (1.0 - t / popup.life()).clamp(0.0, 1.0);
        let filled = (f32::from(foot.width) * left).round() as u16;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("▁".repeat(filled as usize), color(accent)),
                Span::styled(
                    "▁".repeat(foot.width.saturating_sub(filled) as usize),
                    color(mix(PAPER, INK, 0.12)),
                ),
            ])),
            foot,
        );
    }
}

/// Draws the pop-up's picture and returns the columns it took.
fn icon(buf: &mut ratatui::buffer::Buffer, area: Rect, popup: &Popup, app: &App, bob: i32) -> u16 {
    let x = i32::from(area.x);
    let py = i32::from(area.y) * 2 + 1 + bob;
    let token = popup
        .seat
        .map(|seat| app.game.players[seat].settings.token)
        .unwrap_or(0);
    let accent = accent(popup.kind);
    let paint = |ch: char| -> Option<Color> {
        Some(match ch {
            'o' => rgb(0x2a2320),
            'y' => rgb(0xf2c14e),
            'Y' => rgb(0xffe39a),
            'a' => accent,
            'A' => mix(accent, PAPER, 0.45),
            'w' => rgb(0xfff8ea),
            'k' => rgb(0x3a3a3a),
            'r' => rgb(0xe0533d),
            's' => rgb(0x9aa7b1),
            'S' => rgb(0xd5dde3),
            'b' => rgb(0x9a5b2e),
            'g' => rgb(0x57c27a),
            _ => return None,
        })
    };
    match popup.kind {
        PopKind::Doubles => {
            let dice = app.game.dice.unwrap_or([6, 6]);
            art::die(buf, area, x, py, dice[0], rgb(0xfff8ea));
            art::die(buf, area, x + 8, py + 6, dice[1], rgb(0xfff8ea));
            return 22;
        }
        PopKind::Bankrupt | PopKind::Won => {
            art::big_pawn(
                buf,
                area,
                x,
                py - 1,
                token,
                2,
                popup.kind == PopKind::Bankrupt,
            );
            if popup.kind == PopKind::Won {
                pixel::blit(buf, area, x + 4, py - 3, &CROWN, 1, paint);
            }
            return 20;
        }
        PopKind::Bought | PopKind::Built => {
            let tone = popup.tile.map_or(accent, board::tone);
            let deed = |ch: char| match ch {
                'a' => Some(tone),
                other => paint(other),
            };
            let rows = if popup.kind == PopKind::Built {
                &HOUSE
            } else {
                &DEED
            };
            pixel::blit(buf, area, x, py, rows, 1, deed);
            return 14;
        }
        _ => {}
    }
    let rows: &[&str] = match popup.kind {
        PopKind::Chance | PopKind::Chest => &CARD,
        PopKind::Salary | PopKind::Gain | PopKind::Jackpot => &COIN,
        PopKind::Rent | PopKind::Fee => &BILLS,
        PopKind::Tax => &RECEIPT,
        PopKind::Jail => &BARS,
        _ => &COIN,
    };
    pixel::blit(buf, area, x, py, rows, 1, paint);
    if popup.kind == PopKind::Jail {
        art::big_pawn(buf, area, x + 1, py + 1, token, 1, false);
        pixel::blit(buf, area, x, py, &BARS, 1, |ch| {
            (ch == 's').then(|| rgb(0x9aa7b1))
        });
    }
    if popup.kind == PopKind::Chest {
        pixel::blit(buf, area, x, py, &CHEST_MARK, 1, paint);
    } else if popup.kind == PopKind::Chance {
        pixel::blit(buf, area, x, py, &CHANCE_MARK, 1, paint);
    }
    rows.iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0) as u16
}

/// Coloured paper bits flying out from the centre and falling.
fn confetti(frame: &mut Frame, area: Rect, (cx, cy): (i32, i32), t: f32, kind: PopKind) {
    if t > 1.8 {
        return;
    }
    let count = if kind == PopKind::Jackpot || kind == PopKind::Won {
        64
    } else {
        36
    };
    let colors = [GOLD, MINT, RUBY, PAPER, rgb(0x8fb8ff), accent(kind)];
    let buf = frame.buffer_mut();
    for i in 0..count {
        let angle = i as f32 * 2.399_963;
        let speed = 26.0 + (i * 37 % 23) as f32;
        let vx = angle.cos() * speed * 1.6;
        let vy = angle.sin() * speed - 18.0;
        let x = cx as f32 + vx * t;
        let y = cy as f32 + vy * t + 46.0 * t * t;
        let fade = (1.0 - t / 1.8).clamp(0.0, 1.0);
        let color = mix(rgb(0x152b2d), colors[i % colors.len()], fade);
        pixel::set(buf, area, x as i32, y as i32, color);
        if i % 3 == 0 {
            pixel::set(buf, area, x as i32 + 1, y as i32, color);
        }
    }
}

const COIN: [&str; 12] = [
    "...oooooo...",
    ".ooyyyyyyoo.",
    ".oyyYYYYyyo.",
    "oyyYYoYYYyyo",
    "oyYYoooYYYyo",
    "oyYYoYYYYYyo",
    "oyYYYooYYYyo",
    "oyYYYYYoYYyo",
    "oyyYooooYyyo",
    ".oyyYYoYYyo.",
    ".ooyyyyyyoo.",
    "...oooooo...",
];

const CARD: [&str; 12] = [
    "oooooooooo",
    "oaaaaaaaao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaAAAAAAao",
    "oaaaaaaaao",
    "oooooooooo",
];

const CHANCE_MARK: [&str; 12] = [
    "", "", "...ooo", "..o...o", "......o", ".....o", "....o", "....o", "", "....o", "", "",
];

const CHEST_MARK: [&str; 12] = [
    "",
    "",
    "..bbbbbb",
    ".bbbbbbbb",
    ".yyyyyyyy",
    ".bbbyybbb",
    ".bbbbbbbb",
    ".bbbbbbbb",
    ".yyyyyyyy",
    "",
    "",
    "",
];

const BILLS: [&str; 10] = [
    "..oooooooooooo",
    "..oggggggggggo",
    "oooooooooooogo",
    "oggggggggggogo",
    "ogwwggggwwgogo",
    "oggggwwggggogo",
    "oggggwwgggggoo",
    "ogwwggggwwgo..",
    "oggggggggggo..",
    "oooooooooooo..",
];

const RECEIPT: [&str; 12] = [
    "oooooooooo",
    "owwwwwwwwo",
    "owkkkkkkwo",
    "owwwwwwwwo",
    "owkkkkwwwo",
    "owwwwwwwwo",
    "owkkkkkkwo",
    "owwwwwwwwo",
    "owwwrrrrwo",
    "owwwrrrrwo",
    "owwwwwwwwo",
    "owowowowoo",
];

const BARS: [&str; 12] = [
    "ssssssssssss",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "s..s..s..s.s",
    "ssssssssssss",
];

const DEED: [&str; 12] = [
    "oooooooooooo",
    "oaaaaaaaaaao",
    "oaaaaaaaaaao",
    "owwwwwwwwwwo",
    "owkkkkkkkkwo",
    "owwwwwwwwwwo",
    "owkkkkkkwwwo",
    "owwwwwwwwwwo",
    "owkkkkkkkkwo",
    "owwwwwwwwwwo",
    "owwwwwwyywwo",
    "oooooooooooo",
];

const HOUSE: [&str; 12] = [
    ".....oo.....",
    "....oaao....",
    "...oaaaao...",
    "..oaaaaaao..",
    ".oaaaaaaaao.",
    "oooooooooooo",
    ".owwwwwwwwo.",
    ".owwoowwwwo.",
    ".owwoowwkwo.",
    ".owwwwwwkwo.",
    ".owwwwwwkwo.",
    ".oooooooooo.",
];

const CROWN: [&str; 5] = [
    "y..y..y..y",
    "yy.yy.yy.y",
    "yyyyyyyyyy",
    "yrryyyyrry",
    "yyyyyyyyyy",
];
