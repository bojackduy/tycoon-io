//! Pixel drawing with half blocks: every terminal cell holds two square-ish
//! pixels, the top one in the foreground colour of `▀` and the bottom one in
//! its background. Pixels compose, so sprites can overlap and move by half a row.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier},
};

/// Sets one pixel; `x` is a column, `py` a half-row (two per terminal row).
pub fn set(buf: &mut Buffer, clip: Rect, x: i32, py: i32, color: Color) {
    let row = py.div_euclid(2);
    if x < i32::from(clip.x)
        || x >= i32::from(clip.right())
        || row < i32::from(clip.y)
        || row >= i32::from(clip.bottom())
    {
        return;
    }
    let cell = &mut buf[(x as u16, row as u16)];
    let (mut top, mut bottom) = match cell.symbol() {
        "▀" => (cell.fg, cell.bg),
        "▄" => (cell.bg, cell.fg),
        "█" => (cell.fg, cell.fg),
        _ => (cell.bg, cell.bg),
    };
    if py.rem_euclid(2) == 0 {
        top = color;
    } else {
        bottom = color;
    }
    cell.set_char('▀');
    cell.fg = top;
    cell.bg = bottom;
    cell.modifier = Modifier::empty();
}

pub fn fill(buf: &mut Buffer, clip: Rect, x: i32, py: i32, w: i32, h: i32, color: Color) {
    for dy in 0..h {
        for dx in 0..w {
            set(buf, clip, x + dx, py + dy, color);
        }
    }
}

/// Draws a sprite written as rows of palette characters; `paint` returns
/// `None` for transparent pixels. `scale` repeats each pixel in both axes.
pub fn blit(
    buf: &mut Buffer,
    clip: Rect,
    x: i32,
    py: i32,
    rows: &[&str],
    scale: i32,
    paint: impl Fn(char) -> Option<Color>,
) {
    for (sy, row) in rows.iter().enumerate() {
        for (sx, ch) in row.chars().enumerate() {
            if let Some(color) = paint(ch) {
                fill(
                    buf,
                    clip,
                    x + sx as i32 * scale,
                    py + sy as i32 * scale,
                    scale,
                    scale,
                    color,
                );
            }
        }
    }
}

/// A soft oval, used for shadows and spotlights.
pub fn oval(buf: &mut Buffer, clip: Rect, cx: f32, cy: f32, rx: f32, ry: f32, color: Color) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
    let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
    for py in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (py as f32 + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                set(buf, clip, x, py, color);
            }
        }
    }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    match (a, b) {
        (Color::Rgb(ar, ag, ab), Color::Rgb(br, bg, bb)) => {
            let lerp =
                |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
            Color::Rgb(lerp(ar, br), lerp(ag, bg), lerp(ab, bb))
        }
        _ => {
            if t < 0.5 {
                a
            } else {
                b
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_pixels_share_a_cell_and_keep_each_other() {
        let area = Rect::new(0, 0, 2, 2);
        let mut buf = Buffer::empty(area);
        let (red, blue) = (Color::Rgb(255, 0, 0), Color::Rgb(0, 0, 255));
        set(&mut buf, area, 0, 0, red);
        set(&mut buf, area, 0, 1, blue);
        let cell = &buf[(0, 0)];
        assert_eq!((cell.symbol(), cell.fg, cell.bg), ("▀", red, blue));
        set(&mut buf, area, 5, 0, red); // clipped, no panic
        set(&mut buf, area, 0, -1, red);
    }
}
