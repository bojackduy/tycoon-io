//! Pixel art: pawns, square icons and dice, drawn with `pixel` half blocks.
//!
//! Palette letters: `o` outline, `b` body, `l` light, `d` shade (all derived
//! from the token colour), `w` cream, `k` ink, `y` gold, `r` red, `.` clear.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::data::{BOARD, Deck, Kind, Space, TOKENS};
use crate::game::Title;

use super::pixel::{self, mix};
use super::rgb;

const WHITE: Color = rgb(0xffffff);
const BLACK: Color = rgb(0x000000);
const CREAM: Color = rgb(0xfff4dc);
const INKY: Color = rgb(0x1b2224);
const GOLDEN: Color = rgb(0xf2c14e);
const RED: Color = rgb(0xe0533d);

/// Large pawns, 10 × 10 pixels: top hat, car, ship, boot, dog, thimble.
const PAWNS: [[&str; 10]; 6] = [
    [
        "..oooooo..",
        "..olbbdo..",
        "..olbbdo..",
        "..olbbdo..",
        "..okkkko..",
        "..olbbdo..",
        "oolllbbddo",
        "oddddddddo",
        ".oooooooo.",
        "..........",
    ],
    [
        "..........",
        "..........",
        "...oooo...",
        "..owwlbo..",
        ".oolbbbboo",
        "olbbbbbbdo",
        "obbwwbbbdo",
        "oddddddddo",
        ".okko.okko",
        "..oo...oo.",
    ],
    [
        "....o.....",
        "....ow....",
        "....oww...",
        "....owww..",
        "....owwww.",
        "....o.....",
        "oooooooooo",
        "olbbbbbbdo",
        ".obwbwbdo.",
        "..oooooo..",
    ],
    [
        "..oooo....",
        "..olbdo...",
        "..olbdo...",
        "..olbdo...",
        "..olbdo...",
        "..olbbdoo.",
        "..olbbbbdo",
        ".oolbbbbdo",
        "olllbbbbdo",
        "oooooooooo",
    ],
    [
        ".oo.......",
        "olbo....oo",
        "obbboooolo",
        "kbbbbbbbbo",
        ".obbbbbbbo",
        ".obbbbbbdo",
        ".obdooobdo",
        ".obo..obo.",
        ".ooo..ooo.",
        "..........",
    ],
    [
        "..........",
        "...oooo...",
        "..olbbdo..",
        ".olwbwbdo.",
        ".obwbwbdo.",
        ".olwbwbdo.",
        ".obwbwbdo.",
        "oyyyyyyyyo",
        "oddddddddo",
        ".oooooooo.",
    ],
];

/// Board pawns, 5 × 4 pixels, same order.
const MINIS: [[&str; 4]; 6] = [
    [".lbd.", ".lbd.", ".kkk.", "lbbbd"],
    ["..ww.", ".lbbd", "lbbbd", ".k.k."],
    ["..w..", "..ww.", "lbbbd", ".dbd."],
    [".lb..", ".lb..", ".lbbd", "lbbbd"],
    ["l...l", "lbbbb", ".bbbd", ".b.d."],
    [".lbd.", "lwbwd", "lbwbd", "yyyyy"],
];

pub const TOKEN_LETTER: [char; 6] = ['A', 'B', 'C', 'D', 'E', 'F'];

fn pawn_paint(token: usize, ghost: bool) -> impl Fn(char) -> Option<Color> {
    let tint = rgb(TOKENS[token].2);
    move |ch| {
        let color = match ch {
            'b' => tint,
            'l' => mix(tint, WHITE, 0.5),
            'd' => mix(tint, BLACK, 0.32),
            'o' => mix(tint, BLACK, 0.78),
            'w' => CREAM,
            'k' => INKY,
            'y' => GOLDEN,
            'r' => RED,
            _ => return None,
        };
        Some(if ghost {
            mix(color, WHITE, 0.25)
        } else {
            color
        })
    }
}

/// A 10 × 10 pawn at `scale`; `(x, py)` is its top-left pixel.
pub fn big_pawn(
    buf: &mut Buffer,
    clip: Rect,
    x: i32,
    py: i32,
    token: usize,
    scale: i32,
    ghost: bool,
) {
    pixel::blit(
        buf,
        clip,
        x,
        py,
        &PAWNS[token],
        scale,
        pawn_paint(token, ghost),
    );
}

/// A 5 × 4 pawn: two terminal rows, five columns.
pub fn mini_pawn(buf: &mut Buffer, clip: Rect, x: i32, py: i32, token: usize) {
    pixel::blit(buf, clip, x, py, &MINIS[token], 1, pawn_paint(token, false));
}

/// 4 × 4 icons for each kind of square.
fn icon_rows(id: Space, level: usize) -> [&'static str; 4] {
    match BOARD[id].kind {
        Kind::Street(..) => match level {
            0 => [".aa.", "aaaa", "wwww", "wkww"],
            1 => ["....", ".gg.", ".GG.", ".GG."],
            2 => ["....", "gghh", "GGHH", "GGHH"],
            3 => ["gg..", "GG..", "hhgg", "HHGG"],
            4 => ["gghh", "GGHH", "hhgg", "HHGG"],
            _ => ["rrrr", "rwrw", "rrrr", "rwkr"],
        },
        Kind::Rail => ["kssk", "swws", "ssss", "k..k"],
        Kind::Utility if id == 12 => [".yy.", "yyyy", ".yy.", ".ss."],
        Kind::Utility => [".b..", ".bb.", "bbbb", ".bb."],
        Kind::Go => ["..r.", "rrrr", "rrrr", "..r."],
        Kind::Jail => ["nnnn", "ksks", "ksks", "nnnn"],
        Kind::GoToJail => [".bb.", "bbbb", ".yy.", "kkkk"],
        Kind::Parking => [".rr.", "rwwr", "rrrr", "k..k"],
        Kind::Draw(Deck::Chance) => ["rrr.", "...r", ".rr.", ".r.."],
        Kind::Draw(Deck::Chest) => ["nnnn", "nyyn", "nnnn", "nnnn"],
        Kind::Tax(_) => [".yy.", "ykyy", "yyky", ".yy."],
    }
}

/// 8 × 8 buildings for big squares: houses with roofs, windows and doors.
fn building_rows(level: usize) -> [&'static str; 8] {
    const EMPTY: &str = "........";
    match level {
        1 => [
            EMPTY, EMPTY, EMPTY, EMPTY, "...g....", "..ggg...", "..GwG...", "..GkG...",
        ],
        2 => [
            EMPTY, EMPTY, EMPTY, EMPTY, ".g...g..", "ggg.ggg.", "GwG.GwG.", "GkG.GkG.",
        ],
        3 => [
            "...h....", "..hhh...", "..HwH...", "..HkH...", ".g...g..", "ggg.ggg.", "GwG.GwG.",
            "GkG.GkG.",
        ],
        4 => [
            ".h...h..", "hhh.hhh.", "HwH.HwH.", "HkH.HkH.", ".g...g..", "ggg.ggg.", "GwG.GwG.",
            "GkG.GkG.",
        ],
        _ => [
            "..rrrr..", ".rrrrrr.", "rrrrrrrr", "RwRwwRwR", "RRRRRRRR", "RwRwwRwR", "RRRRRRRR",
            "RRRkkRRR",
        ],
    }
}

pub fn icon(buf: &mut Buffer, clip: Rect, at: (i32, i32), id: Space, title: &Title, scale: i32) {
    let (x, py) = at;
    let accent = super::board::tone(id);
    let dim = title.mortgaged;
    let built = title.level() > 0 && matches!(BOARD[id].kind, Kind::Street(..));
    let big = built && scale >= 2;
    let rows: Vec<&str> = if big {
        building_rows(title.level()).to_vec()
    } else {
        icon_rows(id, title.level()).to_vec()
    };
    // Buildings are drawn at their own resolution, centred where the icon goes.
    let (x, py, scale) = if big {
        let pad = (scale * 4 - 8) / 2;
        (x + pad, py + pad, 1)
    } else {
        (x, py, scale)
    };
    let paint = |ch| {
        let color = match ch {
            'a' => accent,
            'w' => CREAM,
            'k' => INKY,
            'y' => GOLDEN,
            'r' => RED,
            'R' => rgb(0xa83a2b),
            'g' => rgb(0x8be0a4),
            'G' => rgb(0x3f9e5c),
            'h' => rgb(0x6fd08e),
            'H' => rgb(0x2f804a),
            'b' => rgb(0x62b4f0),
            's' => rgb(0xa9bccf),
            'n' => rgb(0xa8743f),
            _ => return None,
        };
        Some(if dim {
            mix(color, rgb(0x55605f), 0.75)
        } else {
            color
        })
    };
    pixel::blit(buf, clip, x, py, &rows, scale, paint);
}

/// One die, 14 × 14 pixels (7 rows) including its 3D edge. Face 0 is blank.
pub fn die(buf: &mut Buffer, clip: Rect, x: i32, py: i32, face: u8, tint: Color) {
    const PIPS: [&[(i32, i32)]; 7] = [
        &[],
        &[(1, 1)],
        &[(0, 0), (2, 2)],
        &[(0, 0), (1, 1), (2, 2)],
        &[(0, 0), (2, 0), (0, 2), (2, 2)],
        &[(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)],
        &[(0, 0), (2, 0), (0, 1), (2, 1), (0, 2), (2, 2)],
    ];
    let edge = mix(tint, BLACK, 0.28);
    for row in 0..14 {
        for col in 0..14 {
            let corner = (row == 0 || row == 13) && (col == 0 || col == 13);
            if corner {
                continue;
            }
            let color = if row >= 12 {
                edge
            } else if row == 0 || col == 0 {
                mix(tint, WHITE, 0.55)
            } else {
                tint
            };
            pixel::set(buf, clip, x + col, py + row, color);
        }
    }
    let pip = if face == 1 { RED } else { INKY };
    for &(gx, gy) in PIPS[usize::from(face.min(6))] {
        pixel::fill(buf, clip, x + 2 + gx * 4, py + 2 + gy * 3, 2, 2, pip);
    }
}

/// A die caught mid-spin, turned on its corner: 14 × 14 pixels. `turn`
/// picks one of two tilts so a tumbling die seems to rotate.
pub fn spinning_die(buf: &mut Buffer, clip: Rect, x: i32, py: i32, turn: u8, tint: Color) {
    const TILTS: [[&str; 14]; 2] = [
        [
            "......oo......",
            "....oowwoo....",
            "...owwwwwwo...",
            "..owwkwwwwwo..",
            ".owwwwwwwwwwo.",
            ".owwwwwkwwwwo.",
            "owwwwwwwwwwwwo",
            "owwwwwwwwwkwwo",
            ".owwwwwwwwwwd.",
            ".owwwkwwwwwdo.",
            "..owwwwwwwddo.",
            "...owwwwwddo..",
            "....oodddoo...",
            "......oo......",
        ],
        [
            "....oooo......",
            "..oowwwwoo....",
            ".owwwwwwwwoo..",
            ".owwkwwwwwwwo.",
            "owwwwwwwwwwwwo",
            "owwwwwwwwkwwwo",
            "owwwwwwwwwwwwo",
            ".owwwwwwwwwwdo",
            ".owwkwwwwwwddo",
            "..owwwwwwwdddo",
            "..owwwwwwddo..",
            "...owwwwddo...",
            "....ooddoo....",
            "......oo......",
        ],
    ];
    let paint = |ch: char| -> Option<Color> {
        Some(match ch {
            'o' => INKY,
            'w' => tint,
            'd' => mix(tint, INKY, 0.35),
            'k' => INKY,
            _ => return None,
        })
    };
    pixel::blit(buf, clip, x, py, &TILTS[usize::from(turn % 2)], 1, paint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sprite_is_a_clean_rectangle() {
        for pawn in PAWNS {
            assert!(pawn.iter().all(|row| row.chars().count() == 10), "{pawn:?}");
        }
        for mini in MINIS {
            assert!(mini.iter().all(|row| row.chars().count() == 5), "{mini:?}");
        }
        for id in 0..BOARD.len() {
            for level in 0..=5 {
                assert!(icon_rows(id, level).iter().all(|row| row.len() == 4));
            }
        }
        for level in 1..=5 {
            assert!(
                building_rows(level).iter().all(|row| row.len() == 8),
                "{level}"
            );
        }
    }
}
