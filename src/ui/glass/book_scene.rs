//! The night behind a monster in the Handbook: a lake under a moon, a gate in the water, a bridge, and trees at both sides.

use super::book_art::{BOOK_CIRCLE, BOOK_GROVE, BOOK_HALL, BOOK_SEAL, part, solid, sword};
use super::{lerp_rgba, over, poly_sdf, seg_dist};

/// A number of 0..1 that looks random, the same every time for a cell.
fn noise(x: i32, y: i32) -> f32 {
    let mut n = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}

fn smooth(x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let [fx, fy] = [x - x0, y - y0].map(|at| at * at * (3.0 - 2.0 * at));
    let at = |dx: i32, dy: i32| noise(x0 as i32 + dx, y0 as i32 + dy);
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    mix(mix(at(0, 0), at(1, 0), fx), mix(at(0, 1), at(1, 1), fx), fy)
}

/// Rough edges: two sizes of leaves.
fn leaves(x: f32, y: f32) -> f32 {
    smooth(x / 22.0, y / 22.0) * 0.65 + smooth(x / 7.0, y / 7.0) * 0.35
}

/// Above 0 inside, 0 on the edge, soft by a pixel or two.
fn soft(d: f32) -> f32 {
    (0.5 - d * 0.6).clamp(0.0, 1.0)
}

/// The gate: two posts, a curved beam and a straight one, its foot at (0, 0).
fn gate(x: f32, y: f32) -> f32 {
    let post = |at: f32| seg_dist(x, y, [at, -92.0], [at * 1.12, 6.0]) - 4.0;
    let curve = -(x / 64.0).powi(2) * 7.0;
    let top = ((y + 100.0 - curve).abs() - 5.5).max(x.abs() - 66.0);
    let lower = ((y + 78.0).abs() - 3.0).max(x.abs() - 52.0);
    let sign = (x.abs() - 5.0).max((y + 88.0).abs() - 8.0);
    post(-38.0).min(post(38.0)).min(top).min(lower).min(sign)
}

/// A bridge that rises in its middle, on posts, its middle at (0, 0).
fn bridge(x: f32, y: f32) -> f32 {
    let deck = (x / 84.0).powi(2) * 26.0;
    let inside = x.abs() - 84.0;
    let road = ((y - deck).abs() - 3.0).max(inside);
    let rail = ((y - deck + 17.0).abs() - 1.6).max(inside);
    let step = (x + 7.0).rem_euclid(14.0) - 7.0;
    let posts = (step.abs() - 1.3).max((y - deck + 9.0).abs() - 9.0).max(inside);
    let legs = ((x.abs() - 48.0).abs() - 2.6).max((y - deck - 20.0).abs() - 20.0);
    road.min(rail).min(posts).min(legs)
}

pub fn night(px: f32, py: f32, [w, h]: [f32; 2]) -> [u8; 4] {
    let shore = h * 0.52;
    // The sky and, under the shore, the same again in the water, broken by small waves.
    let sky = |x: f32, y: f32| {
        let mut ink = lerp_rgba(solid([0x0E, 0x22, 0x44]), solid([0x3C, 0x7C, 0x9C]), (y / shore).clamp(0.0, 1.0));
        let moon = (x - w * 0.62).hypot(y - 18.0);
        ink = over(ink, part([0x9C, 0xD0, 0xF0], 0.5 * (1.0 - moon / 190.0).max(0.0).powi(2)));
        ink = over(ink, part([0xF4, 0xF6, 0xE0], 0.9 * soft(moon - 17.0)));
        let hills = shore - 30.0 - 20.0 * smooth(x / 90.0, 3.0) - 6.0 * leaves(x, 9.0);
        ink = over(ink, part([0x24, 0x50, 0x6C], 0.85 * soft(hills - y)));
        let woods = shore - 6.0 - 26.0 * leaves(x, 40.0);
        ink = over(ink, part([0x14, 0x34, 0x4C], 0.9 * soft(woods - y)));
        let dark = [0x10, 0x22, 0x36];
        ink = over(ink, part(dark, soft(gate(x - 398.0, y - shore - 14.0))));
        over(ink, part(dark, soft(bridge(x - 622.0, y - shore + 18.0))))
    };
    let mut ink = if py < shore {
        sky(px, py)
    } else {
        let down = py - shore;
        let wave = (smooth(px / 26.0, down / 2.6) - 0.5) * (4.0 + down * 0.18);
        let mut ink = sky(px + wave, shore - down * 0.92);
        ink = over(ink, part([0x0A, 0x20, 0x3A], 0.35 + 0.3 * down / (h - shore)));
        let shine = smooth(px / 40.0, down / 1.7) - 0.72;
        over(ink, part([0xA8, 0xE0, 0xF4], shine * 1.6 * (1.0 - ((px - w * 0.5) / 330.0).abs()).max(0.0)))
    };
    // The gate in the water itself, so its feet stand in it.
    ink = over(ink, part([0x10, 0x22, 0x36], soft(gate(px - 398.0, py - shore - 14.0)) * if py > shore { 0.85 } else { 0.0 }));
    // Trees close by, over the top and both sides.
    let side = (px - w * 0.5).abs();
    let crown = 14.0 + 62.0 * ((side - 150.0) / 220.0).clamp(0.0, 1.0) + 44.0 * (leaves(px, py + 90.0) - 0.5);
    ink = over(ink, part([0x07, 0x14, 0x22], 0.94 * soft((py - crown) * 0.5) * ((side - 90.0) / 80.0).clamp(0.0, 1.0)));
    let reeds = h - 10.0 - 34.0 * smooth(px / 5.0, 7.0).powi(2) * ((side - 170.0) / 160.0).clamp(0.0, 1.0);
    ink = over(ink, part([0x06, 0x12, 0x20], 0.9 * soft(reeds - py)));
    // Petals on the wind.
    for n in 0..16 {
        let at = [noise(n, 71) * w, noise(n, 72) * (h - 24.0) + 12.0];
        let (sin, cos) = (noise(n, 73) * 6.0).sin_cos();
        let (x, y) = (px - at[0], py - at[1]);
        let (x, y) = (x * cos + y * sin, y * cos - x * sin);
        let big = 2.6 + noise(n, 74) * 2.4;
        ink = over(ink, part([0xF4, 0xB4, 0xC8], 0.8 * soft((x / 1.9).hypot(y) - big * 0.5)));
    }
    // Dark at the left for the numbers there, and at the right under the list.
    let left = 1.0 - ((px - 150.0) / 260.0).clamp(0.0, 1.0);
    let right = ((px - 640.0) / 260.0).clamp(0.0, 1.0);
    ink = over(ink, part([0x0A, 0x16, 0x2A], (0.90 * left).max(0.66 * right)));
    ink = over(ink, part([0x0A, 0x16, 0x2A], ((py - h + 46.0) / 46.0).clamp(0.0, 1.0) * 0.8));
    solid([ink[0], ink[1], ink[2]])
}

/// A wood at night, light falling into its clearing: behind a monster that's worth hunting. Dark at the left, for words,
/// and gone at its edges.
pub fn grove(px: f32, py: f32) -> [u8; 4] {
    let [w, h] = BOOK_GROVE;
    let ground = h * 0.74;
    let middle = w * 0.76;
    let glow = (1.0 - ((px - middle) / 120.0).hypot((py - h * 0.5) / 84.0)).max(0.0);
    let mut ink = lerp_rgba(solid([0x10, 0x26, 0x3C]), solid([0x18, 0x3E, 0x48]), py / h);
    ink = over(ink, part([0x5C, 0xC4, 0xB4], 0.55 * glow));
    // Three rows of trees, the near ones darker and wider apart.
    for (row, (step, wide, tone)) in [(23.0, 2.6, [0x1C, 0x46, 0x52]), (41.0, 4.6, [0x14, 0x32, 0x3E]), (74.0, 9.0, [0x0A, 0x1A, 0x26])].into_iter().enumerate()
    {
        let cell = (px / step).floor();
        for near in [cell - 1.0, cell, cell + 1.0] {
            let at = (near + 0.2 + 0.6 * noise(near as i32, 11 + row as i32)) * step;
            // The clearing has no near tree.
            if row == 2 && (at - middle).abs() < 62.0 {
                continue;
            }
            let bend = 3.0 * (py / 34.0 + near).sin() * (row as f32 + 1.0) * 0.5;
            let root = wide * (1.0 + 1.4 * ((py - ground + 14.0) / 22.0).max(0.0).powi(2));
            ink = over(ink, part(tone, 0.92 * soft((px - at - bend).abs() - root)));
        }
        let crown = h * (0.34 - 0.07 * row as f32) + 26.0 * (leaves(px + 77.0 * row as f32, py + 31.0 * row as f32) - 0.5);
        ink = over(ink, part(tone, 0.85 * soft((py - crown) * 0.4)));
    }
    // The light between the leaves.
    for n in 0..4 {
        let at = middle - 66.0 + 40.0 * n as f32 + (h - py) * 0.32;
        ink = over(ink, part([0xD8, 0xF4, 0xC8], 0.16 * (1.0 - (px - at).abs() / (5.0 + 4.0 * noise(n, 5))).max(0.0) * (1.0 - py / h)));
    }
    let grass = ground + 8.0 * smooth(px / 34.0, 2.0) - 5.0 * smooth(px / 2.4, 8.0);
    ink = over(ink, part([0x10, 0x34, 0x34], soft(grass - py)));
    ink = over(ink, part([0x54, 0xB0, 0x8C], 0.4 * soft(grass - py) * glow));
    for n in 0..14 {
        let at = [middle + (noise(n, 31) - 0.5) * 210.0, 14.0 + noise(n, 32) * (h - 30.0)];
        let far = (px - at[0]).hypot(py - at[1]);
        ink = over(ink, part([0xF4, 0xE8, 0x9C], 0.85 * soft(far - 1.0) + 0.22 * (1.0 - far / 6.0).max(0.0)));
    }
    let out = (px / (w * 0.52)).clamp(0.0, 1.0).min(((w - px).min(py) / 12.0).clamp(0.0, 1.0)).min(((h - py) / 20.0).clamp(0.0, 1.0));
    part([ink[0], ink[1], ink[2]], out * out * (3.0 - 2.0 * out))
}

/// The circle a monster stands on, gold, seen from the front.
pub fn circle(px: f32, py: f32) -> [u8; 4] {
    let [w, h] = BOOK_CIRCLE;
    let (x, y) = (px - w * 0.5, (py - h * 0.5) * (w / h));
    let r = x.hypot(y);
    let gold = [0xF4, 0xD4, 0x8C];
    let mut ink = part([0xE0, 0xB0, 0x5C], 0.34 * (1.0 - r / 118.0).max(0.0));
    for (ring, wide, light) in [(112.0, 1.8, 0.95), (102.0, 1.0, 0.7), (64.0, 1.6, 0.8), (58.0, 0.8, 0.5)] {
        ink = over(ink, part(gold, light * (wide + 1.0 - (r - ring).abs())));
    }
    for turn in [0.0f32, std::f32::consts::FRAC_PI_4] {
        let points = std::array::from_fn::<_, 4, _>(|n| {
            let (sin, cos) = (turn + n as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            [sin * 101.0, cos * 101.0]
        });
        ink = over(ink, part(gold, 0.6 * (2.2 - poly_sdf(x, y, &points).abs())));
    }
    if (r - 107.0).abs() < 3.0 && (y.atan2(x) * 30.0).sin() > 0.6 {
        ink = over(ink, part(gold, 0.75));
    }
    ink
}

/// Eight of the old runes, as strokes: from and to, a half wide to each side and one tall up and down.
const RUNES: [&[[f32; 4]]; 8] = [
    &[[-0.4, -1.0, -0.4, 1.0], [-0.4, 0.1, 0.5, 0.7], [-0.4, -0.4, 0.5, 0.2]],
    &[[-0.45, -1.0, -0.45, 1.0], [-0.45, 1.0, 0.45, 0.4], [0.45, 0.4, 0.45, -1.0]],
    &[[-0.3, -1.0, -0.3, 1.0], [-0.3, 0.5, 0.4, 0.0], [0.4, 0.0, -0.3, -0.5]],
    &[[-0.4, -1.0, -0.4, 1.0], [-0.4, 1.0, 0.5, 0.4], [-0.4, 0.4, 0.5, -0.2]],
    &[[-0.4, -1.0, -0.4, 1.0], [-0.4, 1.0, 0.4, 0.55], [0.4, 0.55, -0.4, 0.1], [-0.4, 0.1, 0.5, -1.0]],
    &[[0.4, 0.9, -0.4, 0.0], [-0.4, 0.0, 0.4, -0.9]],
    &[[-0.5, 1.0, 0.5, -1.0], [-0.5, -1.0, 0.5, 1.0]],
    &[[-0.4, -1.0, -0.4, 1.0], [-0.4, 1.0, 0.4, 0.6], [0.4, 0.6, -0.4, 0.2]],
];

/// The seal under the player's six numbers, as a spell's circle seen from over it: runes between two gold rings, a ring
/// the medallions sit on, and a light in its middle.
pub fn seal(px: f32, py: f32) -> [u8; 4] {
    use std::f32::consts::{FRAC_PI_3, TAU};
    let half = BOOK_SEAL * 0.5;
    let (x, y) = (px - half, py - half);
    let r = x.hypot(y);
    let gold = [0xE8, 0xC0, 0x74];
    let mut ink = part([0x2C, 0x86, 0xD8], 0.36 * (1.0 - r / 114.0).max(0.0));
    ink = over(ink, part([0x0A, 0x18, 0x30], 0.55 * (1.0 - ((r - 101.0).abs() - 9.0).max(0.0))));
    for (ring, wide, light) in [(113.0, 1.0, 0.9), (109.5, 0.2, 0.5), (92.0, 0.8, 0.75), (76.0, 0.1, 0.4)] {
        ink = over(ink, part(gold, light * (wide + 0.8 - (r - ring).abs())));
    }
    let turn = x.atan2(-y).rem_euclid(TAU);
    // From each medallion to the next but one and to its neighbours: the lines of the spell.
    let point = |n: usize| {
        let (sin, cos) = (n as f32 * FRAC_PI_3).sin_cos();
        [sin * 92.0, -cos * 92.0]
    };
    for n in 0..6 {
        ink = over(ink, part([0x7C, 0xC4, 0xF4], 0.34 * (1.2 - seg_dist(x, y, point(n), point((n + 1) % 6)))));
    }
    if (88.0..115.0).contains(&r) {
        const PLACES: usize = 24;
        let place = turn / TAU * PLACES as f32;
        let n = (place + 0.5) as usize % PLACES;
        // A medallion covers every fourth.
        if !n.is_multiple_of(4) {
            let across = (place - place.round()) * TAU / PLACES as f32 * r;
            let up = r - 101.0;
            let near = RUNES[n * 5 % RUNES.len()].iter().map(|&[ax, ay, bx, by]| seg_dist(across, up, [ax * 6.6, ay * 5.2], [bx * 6.6, by * 5.2]));
            let near = near.fold(f32::MAX, f32::min);
            ink = over(ink, part([0x5C, 0xC8, 0xFF], 0.4 * (1.0 - near / 3.6)));
            ink = over(ink, part([0xFF, 0xEC, 0xBC], 1.25 - near));
        }
    }
    ink
}

/// Where a player's feet are in the hall.
const FEET: [f32; 2] = [132.0, 246.0];

/// The hall a player stands in: a lit arch between two pillars and two banners, and a circle of runes on the floor. It
/// fades out at its edges.
pub fn hall(px: f32, py: f32) -> [u8; 4] {
    const FLOOR: f32 = 204.0;
    let [w, h] = BOOK_HALL;
    let x = px - FEET[0];
    let side = x.abs();
    // The wall, brick by brick.
    let row = (py / 15.0).floor();
    let along = px + if row as i32 % 2 == 0 { 0.0 } else { 15.0 };
    let joint = (along.rem_euclid(30.0)).min(30.0 - along.rem_euclid(30.0)).min((py.rem_euclid(15.0)).min(15.0 - py.rem_euclid(15.0)));
    let mut ink = lerp_rgba(solid([0x1C, 0x2E, 0x4A]), solid([0x12, 0x20, 0x38]), py / h);
    ink = over(ink, part([0x5C, 0x7C, 0xA8], 0.13 * noise((along / 30.0) as i32, row as i32)));
    ink = over(ink, part([0x06, 0x0D, 0x1A], 0.55 * (1.3 - joint)));
    // The arch: its stones, and the light behind it.
    let arch = if py < 94.0 { x.hypot(py - 94.0) } else { side } - 58.0;
    let stones = arch.abs().min((arch - 12.0).abs());
    if arch < 12.5 {
        let turn = if py < 94.0 { x.atan2(94.0 - py) * 58.0 } else { py };
        let gap = turn.rem_euclid(15.0).min(15.0 - turn.rem_euclid(15.0));
        ink = over(ink, part([0x3C, 0x54, 0x78], soft(arch - 12.0)));
        ink = over(ink, part([0x0A, 0x14, 0x26], 0.6 * (1.2 - gap)));
        ink = over(ink, part([0xB4, 0x90, 0x50], 0.55 * (1.4 - stones)));
    }
    let up = ((FLOOR - py) / 170.0).clamp(0.0, 1.0);
    let mut deep = lerp_rgba(solid([0x3C, 0x8C, 0xC4]), solid([0x12, 0x2C, 0x4C]), up);
    let far = if py < 104.0 { x.hypot(py - 104.0) } else { side } - 34.0;
    deep = over(deep, part([0x9C, 0xDC, 0xFF], 0.32 * soft(far * 0.5)));
    deep = over(deep, part([0x16, 0x34, 0x58], 0.8 * (1.6 - far.abs())));
    if far < 0.0 {
        let bars = (px - 6.0).rem_euclid(18.0).min(18.0 - (px - 6.0).rem_euclid(18.0)).min((py - 8.0).rem_euclid(28.0));
        deep = over(deep, part([0x16, 0x34, 0x58], 0.6 * (1.2 - bars)));
    }
    ink = over(ink, part([deep[0], deep[1], deep[2]], soft(arch)));
    // The pillars, round by their shade.
    let pillar = side - 84.0;
    let body = (pillar.abs() - 9.0).max(26.0 - py).max(py - FLOOR);
    let shade = (1.0 - (pillar / 9.0).abs()).clamp(0.0, 1.0);
    let stone = lerp_rgba(solid([0x16, 0x26, 0x40]), solid([0x4C, 0x68, 0x90]), shade);
    ink = over(ink, part([stone[0], stone[1], stone[2]], soft(body)));
    for (top, tall) in [(20.0, 8.0), (FLOOR - 9.0, 9.0)] {
        let block = (pillar.abs() - 13.0).max(top - py).max(py - top - tall);
        ink = over(ink, part([0x50, 0x6C, 0x94], soft(block)));
        ink = over(ink, part([0xC4, 0x9C, 0x58], 0.6 * (1.1 - block.abs())));
    }
    // The banners: the winged sword on dark red.
    let hang = side - 112.0;
    let cloth = poly_sdf(hang, py, &[[-13.0, 52.0], [13.0, 52.0], [13.0, 146.0], [0.0, 158.0], [-13.0, 146.0]]);
    ink = over(ink, part([0x54, 0x26, 0x38], 0.95 * soft(cloth)));
    ink = over(ink, part([0x10, 0x08, 0x14], 0.22 * soft(cloth) * ((hang * 0.7).sin() + 1.0)));
    ink = over(ink, part([0xD0, 0xA4, 0x5C], 0.75 * (1.2 - (cloth + 2.0).abs())));
    ink = over(ink, part([0xE4, 0xBC, 0x70], 0.8 * soft(sword(hang * 1.7, (py - 98.0) * 1.7) / 1.7)));
    // The floor, its flags running to one point.
    if py > FLOOR {
        let down = (py - FLOOR) / (h - FLOOR);
        ink = lerp_rgba(solid([0x24, 0x44, 0x68]), solid([0x0E, 0x1C, 0x32]), down);
        let lane = (x / (0.35 + down) / 34.0).rem_euclid(1.0);
        let step = (down.powf(0.6) * 5.0).rem_euclid(1.0);
        ink = over(ink, part([0x06, 0x0E, 0x1C], 0.4 * (1.0 - lane.min(1.0 - lane) * 26.0 * (0.35 + down))));
        ink = over(ink, part([0x06, 0x0E, 0x1C], 0.4 * (1.0 - step.min(1.0 - step) * 18.0)));
    }
    // The light that rises from the circle, wider at the top.
    let rise = (FEET[1] - py) / 190.0;
    if rise > 0.0 {
        let half = 78.0 + rise * 16.0;
        ink = over(ink, part([0x54, 0xBC, 0xF8], 0.34 * (1.0 - rise).max(0.0).powi(2) * (1.0 - (side / half).powi(4)).max(0.0)));
    }
    let (cx, cy) = (x, (py - FEET[1]) * 3.0);
    let r = cx.hypot(cy);
    let [gold, ice] = [[0xF6, 0xD8, 0x94], [0x84, 0xDC, 0xFF]];
    ink = over(ink, part([0x2C, 0x94, 0xE4], 0.6 * (1.0 - r / 122.0).max(0.0)));
    for (ring, wide, rgb, light) in [(112.0, 2.4, gold, 0.95), (99.0, 1.6, gold, 0.8), (90.0, 1.4, ice, 0.75), (44.0, 1.6, ice, 0.8), (38.0, 1.0, ice, 0.5)] {
        ink = over(ink, part(rgb, light * (wide + 0.6 - (r - ring).abs())));
    }
    for turn in [0.0f32, std::f32::consts::FRAC_PI_3] {
        let points = std::array::from_fn::<_, 3, _>(|n| {
            let (sin, cos) = (turn + n as f32 * std::f32::consts::TAU / 3.0).sin_cos();
            [sin * 89.0, cos * 89.0]
        });
        ink = over(ink, part(ice, 0.7 * (2.0 - poly_sdf(cx, cy, &points).abs())));
    }
    if (r - 105.5).abs() < 4.0 && (cy.atan2(cx) * 26.0).sin() > 0.35 {
        ink = over(ink, part(gold, 0.6));
    }
    let edge = (px.min(w - px) / 26.0).min(py / 40.0).min((h - py) / 14.0).clamp(0.0, 1.0);
    [ink[0], ink[1], ink[2], (255.0 * edge * edge * (3.0 - 2.0 * edge)) as u8]
}
