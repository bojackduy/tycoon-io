//! The title screen: a pixel logo in the eight colour-group colours, a tagline
//! that types itself, a parade of pawns and a menu of slabs that slide in.

use ratatui::{
    Frame,
    layout::Rect,
    style::Color,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::{App, HitMap, MenuItem, Target};
use crate::data::{Group, TOKENS};

use super::{BACK, FELT, GOLD, INK, MUTED, PAPER, TEXT, art, bold, color, font, pixel, rgb};
use pixel::mix;

const LOGO: &str = "MONOPOLY";
const SLAB_W: u16 = 64;
const POP: u16 = 3;

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut HitMap) {
    let Some(menu) = app.title.as_ref() else {
        return;
    };
    let motion = app.motion;
    let opened = if motion {
        app.fx.age(menu.opened)
    } else {
        60.0
    };
    let moved = if motion { app.fx.age(menu.moved) } else { 60.0 };
    let clock = app.fx.seconds();
    backdrop(frame, area, clock, motion);

    let items = app.menu_items();
    let slab_rows = items.len() as u16 + 2;
    let scale = if area.width >= 108 && area.height >= 40 {
        2
    } else {
        1
    };
    let logo_h = font::rows(scale);
    let parade_h = if area.height >= 34 { 6 } else { 0 };
    let used = logo_h + 2 + parade_h + slab_rows + 3;
    let mut y = area.y + area.height.saturating_sub(used) / 2;
    let buf = frame.buffer_mut();

    // Logo: one colour group per letter, a shine sweeping across every few seconds.
    let logo_w = font::width(LOGO, scale);
    let lx = i32::from(area.x) + (i32::from(area.width) - logo_w) / 2;
    let band = (clock % 3.6) / 0.9 * (logo_w as f32 + 24.0) - 12.0;
    let drop = (1.0 - ease_out(opened / 0.7)) * 10.0;
    let ly = i32::from(y) * 2 - drop as i32;
    font::draw(buf, area, lx + scale, ly + scale, LOGO, scale, |_, _, _| {
        rgb(0x0a1213)
    });
    font::draw(buf, area, lx, ly, LOGO, scale, |letter, col, row| {
        let base = rgb(Group::ALL[letter % 8].info().1);
        let lit = mix(base, rgb(0xffffff), 0.18 * (1.0 - row as f32 / 7.0));
        if !motion {
            return lit;
        }
        let near = 1.0 - ((col as f32 - band).abs() / 6.0).min(1.0);
        mix(lit, rgb(0xffffff), near * 0.8)
    });
    y += logo_h + 1;

    // Tagline, typed one letter at a time with a blinking cursor.
    let tagline = tr!(
        "Tung xúc xắc · mua cả thành phố · khiến bạn bè phá sản",
        "Roll the dice · buy the town · bankrupt your friends"
    );
    let typed = ((opened - 0.5).max(0.0) * 38.0) as usize;
    let mut shown: String = tagline.chars().take(typed).collect();
    if ((clock * 2.0) as u32).is_multiple_of(2) || typed < tagline.chars().count() {
        shown.push('▌');
    }
    let tw = tagline.chars().count() as u16 + 1;
    frame.render_widget(
        Paragraph::new(shown).style(bold(GOLD)),
        Rect::new(
            area.x + area.width.saturating_sub(tw) / 2,
            y,
            tw.min(area.width),
            1,
        ),
    );
    y += 2;

    // Pawns hop in a line, one after another.
    if parade_h > 0 {
        let count = TOKENS.len() as i32;
        let gap = 14;
        let px0 = i32::from(area.x) + (i32::from(area.width) - count * gap + 4) / 2;
        let buf = frame.buffer_mut();
        for token in 0..TOKENS.len() {
            let phase = clock * 4.0 - token as f32 * 0.6;
            let hop = if motion {
                (phase.sin().max(0.0) * 4.0) as i32
            } else {
                0
            };
            let x = px0 + token as i32 * gap;
            let base = i32::from(y) * 2 + 1;
            pixel::oval(
                buf,
                area,
                x as f32 + 5.0,
                base as f32 + 10.5,
                4.5,
                1.2,
                rgb(0x0e1c1d),
            );
            art::big_pawn(buf, area, x, base - hop, token, 1, false);
        }
        y += parade_h;
    }

    // Menu slabs: slide in from the right; the selected one pops out and opens.
    let width = SLAB_W.min(area.width.saturating_sub(4));
    let x0 = area.x + (area.width - width) / 2;
    let pop = ease_out(moved / 0.14);
    for (index, item) in items.iter().enumerate() {
        let open = index == menu.selected;
        let rows = if open { 3 } else { 1 };
        let enter = ((1.0 - ease_out((opened - 0.3 - index as f32 * 0.05) / 0.35))
            * f32::from(width)) as u16;
        let tucked = if open {
            (f32::from(POP) * (1.0 - pop)) as u16
        } else if index == menu.previous && menu.previous != menu.selected {
            (f32::from(POP) * pop) as u16
        } else {
            POP
        };
        let left = x0 + tucked + enter;
        let right = x0 + width + POP;
        if left >= right || y + rows > area.bottom() {
            y += rows;
            continue;
        }
        let rect = Rect::new(left, y, right - left, rows);
        let hover = app.pointer.point.is_some_and(|p| rect.contains(p));
        slab(frame, rect, *item, open, hover, moved);
        hits.control(rect, Target::Menu(index));
        y += rows;
    }

    let hints = tr!(
        "↑↓ chọn · Enter / bấm chuột · G English · Q thoát",
        "↑↓ move · Enter or click · G Tiếng Việt · Q quit"
    );
    let hw = hints.chars().count() as u16;
    frame.render_widget(
        Paragraph::new(hints).style(color(MUTED)),
        Rect::new(
            area.x + area.width.saturating_sub(hw) / 2,
            area.bottom().saturating_sub(1),
            hw.min(area.width),
            1,
        ),
    );
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    frame.render_widget(
        Paragraph::new(version).style(color(rgb(0x4f6a66))),
        Rect::new(
            area.right().saturating_sub(8),
            area.bottom().saturating_sub(1),
            7,
            1,
        ),
    );
}

fn slab(frame: &mut Frame, rect: Rect, item: MenuItem, open: bool, hover: bool, moved: f32) {
    let (code, title, blurb, accent) = item.text();
    let accent = rgb(accent);
    let bg = if open {
        mix(FELT, accent, 0.22)
    } else if hover {
        mix(FELT, accent, 0.14)
    } else {
        rgb(0x213e40)
    };
    let buf = frame.buffer_mut();
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            let cell = &mut buf[(x, y)];
            cell.reset();
            cell.set_char(' ');
            cell.bg = bg;
        }
    }
    let code_w = 9.min(rect.width);
    let block = Rect::new(rect.x, rect.y, code_w, rect.height);
    frame.render_widget(
        ratatui::widgets::Block::default().style(ratatui::style::Style::new().bg(accent)),
        block,
    );
    frame.render_widget(
        Paragraph::new(code).centered().style(bold(INK).bg(accent)),
        Rect::new(block.x, rect.y + rect.height / 2, code_w, 1),
    );
    let tx = rect.x + code_w + 2;
    let tw = rect.right().saturating_sub(tx);
    let title_style = if open { bold(PAPER) } else { bold(TEXT) };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(title, title_style.bg(bg)),
            Span::styled(if open { "  ▸" } else { "" }, bold(accent).bg(bg)),
        ])),
        Rect::new(tx, rect.y, tw, 1),
    );
    if open && rect.height >= 3 {
        let typed = ((moved - 0.08).max(0.0) * 90.0) as usize;
        let text: String = blurb.chars().take(typed).collect();
        frame.render_widget(
            Paragraph::new(text).style(color(mix(TEXT, accent, 0.25)).bg(bg)),
            Rect::new(tx, rect.y + 1, tw, 1),
        );
        // A thin accent rule closes the open slab.
        frame.render_widget(
            Paragraph::new("▔".repeat(tw as usize)).style(color(mix(bg, accent, 0.6)).bg(bg)),
            Rect::new(tx, rect.y + 2, tw, 1),
        );
    }
}

/// A vignette felt with dim coins, dice and houses drifting upward.
pub(super) fn backdrop(frame: &mut Frame, area: Rect, clock: f32, motion: bool) {
    let buf = frame.buffer_mut();
    let (cx, cy) = (
        f32::from(area.x) + f32::from(area.width) / 2.0,
        f32::from(area.y) + f32::from(area.height) / 2.0,
    );
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let dx = (f32::from(x) - cx) / f32::from(area.width.max(1));
            let dy = (f32::from(y) - cy) / f32::from(area.height.max(1)) * 1.4;
            let edge = (dx * dx + dy * dy).sqrt() * 1.6;
            let cell = &mut buf[(x, y)];
            cell.reset();
            cell.set_char(' ');
            cell.bg = mix(rgb(0x1a3436), BACK, edge);
        }
    }
    const SPRITES: [&[&str]; 3] = [
        &[".yyy.", "yyYyy", "yYyYy", "yyYyy", ".yyy."],
        &["wwwww", "wkwkw", "wwwww", "wkwkw", "wwwww"],
        &["..r..", ".rrr.", "rrrrr", ".www.", ".wkw."],
    ];
    let span = f32::from(area.height) * 2.0 + 12.0;
    for i in 0..14u32 {
        let r = |salt: u32| {
            ((i.wrapping_mul(2_654_435_761) ^ salt.wrapping_mul(40_503)) % 1000) as f32 / 1000.0
        };
        let speed = 1.5 + r(1) * 2.5;
        let t = if motion { clock } else { 0.0 };
        let py = span - (t * speed + r(2) * span) % span - 6.0;
        let x = f32::from(area.x) + r(3) * f32::from(area.width.saturating_sub(5));
        let tint = 0.12 + r(4) * 0.08;
        let rows = SPRITES[(i % 3) as usize];
        let paint = |ch: char| -> Option<Color> {
            let base = match ch {
                'y' => rgb(0xf2c14e),
                'Y' => rgb(0xffe39a),
                'w' => rgb(0xfff4dc),
                'k' => rgb(0x1b2224),
                'r' => rgb(0xe0533d),
                _ => return None,
            };
            Some(mix(rgb(0x183234), base, tint))
        };
        pixel::blit(
            buf,
            area,
            x as i32,
            i32::from(area.y) * 2 + py as i32,
            rows,
            1,
            paint,
        );
    }
}
