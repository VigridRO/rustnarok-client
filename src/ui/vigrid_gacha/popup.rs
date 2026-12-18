//! The "Your Pull" popup's pure parts (Caravan's `core/gacha_popup`, the DLL's `draw_popup` layout and reveal and
//! `tier_colour`): where it and its cards go, how many cards have popped in and how far each has grown.

use super::layout::{FRAME_PX, Layout, PCARDS, POPUP_H, POPUP_W};
use super::model::TierClass;
use super::state::{Phase, REVEAL_STEP_S};

/// Gold Coin: the Quest Points picture.
pub const QP_COIN_ITEM: i32 = 671;
/// The Common tier's colour; any other tier's card sparkles harder.
pub const TIER_COMMON_RGB: u32 = 0x9aa3b5;

/// The popup's top left in the machine's window: centred on it (Zeny (50, 33.5); MVP (140, -20.5)).
pub fn origin(layout: &Layout) -> [f32; 2] {
    [(layout.w - POPUP_W) * 0.5, (layout.h - POPUP_H) * 0.5]
}

/// The cards' grid for `n` prizes in the popup at `p`: one big card, or rows of five small ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub per_row: i32,
    pub rows: i32,
    /// One prize: the 72 px frame, else the 44 px one.
    pub big: bool,
    pub cell: f32,
    pub pitch: f32,
    /// The first card's top left, before flooring.
    pub x0: f32,
    pub y0: f32,
}

pub fn grid(n: i32, p: [f32; 2]) -> Grid {
    let per_row = if n > 1 { 5 } else { 1 };
    let rows = (n + per_row - 1) / per_row;
    let big = n <= 1;
    let cell = FRAME_PX[usize::from(big)];
    let pitch = cell + 8.0;
    Grid {
        per_row,
        rows,
        big,
        cell,
        pitch,
        x0: p[0] + (PCARDS.x0 + PCARDS.x1) * 0.5 - (pitch * per_row as f32 - 8.0) * 0.5,
        y0: p[1] + (PCARDS.y0 + PCARDS.y1) * 0.5 - (pitch * rows as f32 - 8.0) * 0.5,
    }
}

/// Card `i`'s top left, in whole px.
pub fn card(g: &Grid, i: i32) -> [f32; 2] {
    [(g.x0 + (i % g.per_row) as f32 * g.pitch).floor(), (g.y0 + (i / g.per_row) as f32 * g.pitch).floor()]
}

/// The cards popped in, of `n`: one more every REVEAL_STEP_S in the Reveal, all of them after. `t` is the seconds since
/// the cards began (now - phase_t0 - POP_S).
pub fn shown(phase: Phase, n: i32, t: f64) -> i32 {
    if phase != Phase::Reveal {
        return n;
    }
    // Truncated towards zero, as the DLL's cast: the first card is in at t = 0.
    ((t / f64::from(REVEAL_STEP_S)) as i32 + 1).min(n).max(0)
}

/// Card `i`'s seconds since it popped in (1 after the Reveal: fully grown).
pub fn age(phase: Phase, t: f64, i: i32) -> f64 {
    if phase == Phase::Reveal { t - f64::from(REVEAL_STEP_S) * f64::from(i) } else { 1.0 }
}

/// How far a card has grown, 0..1, over its first 0.2 s.
pub fn grow(age: f64) -> f32 {
    if age < 0.2 { (age / 0.2) as f32 } else { 1.0 }
}

/// The card under window point `at`: its index, or None over none or one still growing in.
pub fn card_at(g: &Grid, phase: Phase, n: i32, t: f64, [x, y]: [f32; 2]) -> Option<i32> {
    (0..shown(phase, n, t)).filter(|&i| grow(age(phase, t, i)) >= 1.0).find(|&i| {
        let [cx, cy] = card(g, i);
        x >= cx && y >= cy && x < cx + g.cell && y < cy + g.cell
    })
}

/// A tier class's card colour.
pub fn tier_colour(class: TierClass) -> u32 {
    match class {
        TierClass::Costume => 0xe8508a,
        TierClass::Quest => 0xe0a020,
        TierClass::VeryRare => 0x9b4fd8,
        TierClass::Rare => 0x3f7fe0,
        TierClass::Uncommon => 0x3fae5a,
        TierClass::Common => TIER_COMMON_RGB,
    }
}

#[cfg(test)]
mod tests {
    use super::super::layout::{MVP, ZENY};
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn origin_centres_the_popup() {
        assert_eq!(origin(&ZENY), [50.0, 33.5]);
        assert_eq!(origin(&MVP), [140.0, -20.5]);
    }

    #[test]
    fn one_big_card() {
        let g = grid(1, [50.0, 33.5]);
        assert!(g.big && g.per_row == 1 && g.rows == 1);
        assert!(close(g.cell, 72.0) && close(g.pitch, 80.0));
        assert_eq!(card(&g, 0), [324.0, 229.0]);
    }

    #[test]
    fn two_rows_of_five() {
        let g = grid(10, [50.0, 33.5]);
        assert!(!g.big && g.per_row == 5 && g.rows == 2);
        assert!(close(g.cell, 44.0) && close(g.pitch, 52.0));
        assert!(close(g.x0, 234.0) && close(g.y0, 217.0));
        assert_eq!(card(&g, 0), [234.0, 217.0]);
        assert_eq!(card(&g, 4), [234.0 + 4.0 * 52.0, 217.0]);
        assert_eq!(card(&g, 7), [234.0 + 2.0 * 52.0, 269.0]);
        let t = grid(3, [50.0, 33.5]);
        assert!(!t.big && t.per_row == 5 && t.rows == 1);
        assert!(close(t.y0, 33.5 + 231.5 - 22.0));
        assert_eq!(card(&t, 0)[1], 243.0);
        let m = grid(10, [140.0, -20.5]);
        assert_eq!(card(&m, 0)[1], (-20.5f32 + 231.5 - 48.0).floor());
        let h = grid(1, [140.25, 0.75]);
        assert_eq!(card(&h, 0), [(140.25f32 + 310.0 - 36.0).floor(), (0.75f32 + 231.5 - 36.0).floor()]);
    }

    #[test]
    fn reveal_one_by_one() {
        let step = f64::from(REVEAL_STEP_S);
        assert_eq!(shown(Phase::Reveal, 10, 0.0), 1);
        assert_eq!(shown(Phase::Reveal, 10, step * 0.99), 1);
        assert_eq!(shown(Phase::Reveal, 10, step * 1.01), 2);
        assert_eq!(shown(Phase::Reveal, 10, step * 4.5), 5);
        assert_eq!(shown(Phase::Reveal, 10, 30.0), 10);
        assert_eq!(shown(Phase::Reveal, 1, 30.0), 1);
        assert_eq!(shown(Phase::Reveal, 10, -1.0), 0);
        assert_eq!(shown(Phase::Claiming, 10, 0.0), 10);
        assert_eq!(shown(Phase::Done, 10, -5.0), 10);
        assert_eq!(age(Phase::Claiming, 0.0, 9), 1.0);
        assert_eq!(grow(age(Phase::Done, 0.0, 3)), 1.0);
        let t = step * 3.0 + 0.05;
        assert!((age(Phase::Reveal, t, 3) - 0.05).abs() < 1e-9);
        assert!(close(grow(0.05), 0.25));
        assert_eq!((grow(0.0), grow(0.2), grow(5.0)), (0.0, 1.0, 1.0));
        assert_eq!(grow(age(Phase::Reveal, t, 0)), 1.0);
    }

    #[test]
    fn card_under_the_pointer() {
        let g = grid(10, [50.0, 33.5]);
        let at = |phase, n, t, x, y| card_at(&g, phase, n, t, [x, y]);
        assert_eq!(at(Phase::Done, 10, 0.0, 234.0, 217.0), Some(0));
        assert_eq!(at(Phase::Done, 10, 0.0, 277.9, 260.9), Some(0));
        assert_eq!(at(Phase::Done, 10, 0.0, 278.0, 230.0), None);
        assert_eq!(at(Phase::Done, 10, 0.0, 233.9, 230.0), None);
        assert_eq!(at(Phase::Done, 10, 0.0, 360.0, 290.0), Some(7));
        assert_eq!(at(Phase::Claiming, 10, 0.0, 360.0, 290.0), Some(7));
        assert_eq!(at(Phase::Done, 10, 0.0, 360.0, 313.0), None);
        assert_eq!(at(Phase::Done, 3, 0.0, 360.0, 290.0), None);
        let step = f64::from(REVEAL_STEP_S);
        assert_eq!(at(Phase::Reveal, 10, step * 7.0 - 0.01, 360.0, 290.0), None);
        assert_eq!(at(Phase::Reveal, 10, step * 7.0 + 0.1, 360.0, 290.0), None);
        assert_eq!(at(Phase::Reveal, 10, step * 7.0 + 0.25, 360.0, 290.0), Some(7));
        assert_eq!(at(Phase::Reveal, 10, step * 7.0 + 0.1, 240.0, 220.0), Some(0));
        let b = grid(1, [50.0, 33.5]);
        assert_eq!(card_at(&b, Phase::Done, 1, 0.0, [395.0, 300.0]), Some(0));
        assert_eq!(card_at(&b, Phase::Done, 1, 0.0, [396.0, 300.0]), None);
    }

    #[test]
    fn tier_colours() {
        assert_eq!(tier_colour(TierClass::Costume), 0xe8508a);
        assert_eq!(tier_colour(TierClass::Quest), 0xe0a020);
        assert_eq!(tier_colour(TierClass::VeryRare), 0x9b4fd8);
        assert_eq!(tier_colour(TierClass::Rare), 0x3f7fe0);
        assert_eq!(tier_colour(TierClass::Uncommon), 0x3fae5a);
        assert_eq!(tier_colour(TierClass::Common), TIER_COMMON_RGB);
    }
}
