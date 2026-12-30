//! The Tip Box's own pieces, drawn here: its icons, its marks, and the Poring that studies.

use super::{HD, LogIcon, RgbaImage, Texture, lerp_u8, log_icon_distance, poly_sdf, rounded_box_sdf, seg_dist, ssaa_image};
use crate::render::Gpu;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TipIcon {
    Book,
    Command,
    Heart,
    Drop,
    Up,
    Sparkle,
    Scales,
    Swords,
    Star,
    Scroll,
    Pouch,
    Lens,
    Aim,
    Globe,
    Tower,
    Armor,
    Paw,
    Bubble,
    People,
    Gear,
}

const ICONS: [TipIcon; 20] = {
    use TipIcon::*;
    [Book, Command, Heart, Drop, Up, Sparkle, Scales, Swords, Star, Scroll, Pouch, Lens, Aim, Globe, Tower, Armor, Paw, Bubble, People, Gear]
};

pub struct TipArt {
    icons: Vec<Texture>,
    /// STR, AGI, VIT, INT, DEX and LUK.
    pub gems: [Texture; 6],
    /// A bullet: blue, and green for a level.
    pub marks: [Texture; 2],
    /// A group's, closed and open.
    pub folds: [Texture; 2],
    pub clear: Texture,
    pub go: Texture,
    pub scholar: Texture,
    pub poring: Texture,
}

pub const SCHOLAR: [f32; 2] = [92.0, 92.0];

impl TipArt {
    pub fn load(gpu: &Gpu) -> Self {
        let shape = |[w, h]: [u32; 2], color: [u8; 3], d: &(dyn Fn(f32, f32) -> f32 + Sync)| gpu.texture_hd(&fill([w, h], color, d), HD as f32);
        let chevron = |px: f32, py: f32, points: [[f32; 2]; 3]| seg_dist(px, py, points[0], points[1]).min(seg_dist(px, py, points[1], points[2]));
        let double =
            |px: f32, py: f32| [1.4, 5.0].map(|x| chevron(px, py, [[x, 1.4], [x + 2.8, 4.5], [x, 7.6]]) - 0.65).into_iter().fold(f32::INFINITY, f32::min);
        let gem = |color: [u8; 3]| shape([7, 7], color, &|px, py| (px - 3.5).hypot(py - 3.5) - 2.9);
        Self {
            icons: ICONS.iter().map(|&icon| shape([16, 16], [0xDC, 0xBC, 0x7C], &|px, py| icon_distance(icon, px, py))).collect(),
            gems: [[0x5C, 0xB8, 0xFF], [0x74, 0xDC, 0x7C], [0xFF, 0x9C, 0x5C], [0xB0, 0x8C, 0xFF], [0x4C, 0xDC, 0xC0], [0xF4, 0x8C, 0xD8]].map(gem),
            marks: [[0x7C, 0xD2, 0xFF], [0x88, 0xE6, 0x9C]].map(|color| shape([10, 9], color, &double)),
            folds: [
                shape([9, 9], [0xA8, 0x94, 0x68], &|px, py| chevron(px, py, [[3.0, 1.6], [6.0, 4.5], [3.0, 7.4]]) - 0.6),
                shape([9, 9], [0xA8, 0x94, 0x68], &|px, py| chevron(px, py, [[1.6, 3.0], [4.5, 6.0], [7.4, 3.0]]) - 0.6),
            ],
            clear: shape([9, 9], [0xD4, 0xE2, 0xF4], &|px, py| seg_dist(px, py, [1.6, 1.6], [7.4, 7.4]).min(seg_dist(px, py, [7.4, 1.6], [1.6, 7.4])) - 0.7),
            go: shape([11, 9], [0x9C, 0xDC, 0xFF], &|px, py| {
                seg_dist(px, py, [1.0, 4.5], [9.6, 4.5]).min(chevron(px, py, [[6.4, 1.4], [9.8, 4.5], [6.4, 7.6]])) - 0.6
            }),
            scholar: gpu.texture_hd(&ssaa_image(SCHOLAR[0] as u32, SCHOLAR[1] as u32, scholar), HD as f32),
            // The same one bareheaded, its box cut close.
            poring: gpu.texture_hd(&ssaa_image(20, 18, |px, py| poring(12.0 + px * 3.4, 22.0 + py * 3.4)), HD as f32),
        }
    }

    pub fn icon(&self, icon: TipIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

fn fill([w, h]: [u32; 2], [r, g, b]: [u8; 3], d: &(dyn Fn(f32, f32) -> f32 + Sync)) -> RgbaImage {
    ssaa_image(w, h, |px, py| [r, g, b, (255.0 * (0.5 - d(px, py)).clamp(0.0, 1.0)).round() as u8])
}

fn icon_distance(icon: TipIcon, px: f32, py: f32) -> f32 {
    let line = |points: &[[f32; 2]], half: f32| points.windows(2).map(|ends| seg_dist(px, py, ends[0], ends[1]) - half).fold(f32::INFINITY, f32::min);
    let disc = |x: f32, y: f32, radius: f32| (px - x).hypot(py - y) - radius;
    let ring = |x: f32, y: f32, radius: f32, half: f32| disc(x, y, radius).abs() - half;
    let block = |x: f32, y: f32, w: f32, h: f32, round: f32| rounded_box_sdf(px - x, py - y, w, h, [round; 4]);
    let shared = |icon: LogIcon| log_icon_distance(icon, px, py);
    match icon {
        TipIcon::Book => block(2.6, 1.6, 10.8, 12.8, 1.4).max(-line(&[[4.6, 11.4], [13.6, 11.4]], 0.5)).max(-line(&[[5.4, 4.6], [10.6, 4.6]], 0.5)),
        TipIcon::Command => {
            let loops = [[4.0, 4.0], [12.0, 4.0], [4.0, 12.0], [12.0, 12.0]].map(|[x, y]| ring(x, y, 1.9, 0.6)).into_iter().fold(f32::INFINITY, f32::min);
            let bars = line(&[[5.9, 4.0], [5.9, 12.0]], 0.6).min(line(&[[10.1, 4.0], [10.1, 12.0]], 0.6));
            loops.min(bars).min(line(&[[4.0, 5.9], [12.0, 5.9]], 0.6)).min(line(&[[4.0, 10.1], [12.0, 10.1]], 0.6))
        }
        TipIcon::Heart => disc(5.1, 5.6, 3.4).min(disc(10.9, 5.6, 3.4)).min(poly_sdf(px, py, &[[2.2, 7.4], [8.0, 4.8], [13.8, 7.4], [8.0, 14.2]])),
        TipIcon::Drop => disc(8.0, 9.8, 4.4).min(poly_sdf(px, py, &[[8.0, 1.4], [11.9, 7.8], [4.1, 7.8]])).max(-line(&[[6.0, 10.4], [7.4, 12.0]], 0.5)),
        TipIcon::Up => {
            poly_sdf(px, py, &[[8.0, 1.6], [13.6, 7.6], [10.4, 7.6], [10.4, 11.0], [5.6, 11.0], [5.6, 7.6], [2.4, 7.6]]).min(block(5.6, 12.4, 4.8, 1.6, 0.2))
        }
        TipIcon::Sparkle => spark(px - 6.6, py - 8.6, 6.0).min(spark(px - 12.6, py - 3.6, 3.0)),
        TipIcon::Scales => {
            let pan = |x: f32| disc(x, 9.0, 2.8).max(9.0 - py).min(line(&[[x - 2.4, 9.0], [x, 4.0], [x + 2.4, 9.0]], 0.35));
            pan(3.6)
                .min(pan(12.4))
                .min(line(&[[3.6, 4.0], [12.4, 4.0]], 0.55))
                .min(line(&[[8.0, 2.0], [8.0, 13.4]], 0.6))
                .min(line(&[[5.4, 13.6], [10.6, 13.6]], 0.7))
        }
        TipIcon::Swords => shared(LogIcon::Swords),
        TipIcon::Star => shared(LogIcon::Star),
        TipIcon::Scroll => shared(LogIcon::Scroll),
        TipIcon::Pouch => shared(LogIcon::Bag),
        TipIcon::Lens => ring(6.6, 6.6, 4.3, 0.75).min(line(&[[10.0, 10.0], [13.8, 13.8]], 1.0)),
        TipIcon::Aim => {
            let ticks = line(&[[8.0, 1.0], [8.0, 4.0]], 0.6).min(line(&[[8.0, 12.0], [8.0, 15.0]], 0.6));
            ring(8.0, 8.0, 4.8, 0.65).min(disc(8.0, 8.0, 1.3)).min(ticks).min(line(&[[1.0, 8.0], [4.0, 8.0]], 0.6)).min(line(&[[12.0, 8.0], [15.0, 8.0]], 0.6))
        }
        TipIcon::Globe => {
            let across = ((px - 8.0) * 2.1).hypot(py - 8.0) - 6.0;
            ring(8.0, 8.0, 6.0, 0.6).min(across.abs() * 0.6 - 0.45).min(line(&[[2.4, 8.0], [13.6, 8.0]], 0.45))
        }
        TipIcon::Tower => {
            let teeth = [3.0, 6.7, 10.4].map(|x| block(x, 1.6, 2.6, 3.4, 0.2)).into_iter().fold(f32::INFINITY, f32::min);
            let door = disc(8.0, 11.0, 1.7).min(block(6.3, 11.0, 3.4, 4.0, 0.0));
            teeth.min(block(3.0, 4.2, 10.0, 2.6, 0.2)).min(block(4.2, 6.0, 7.6, 8.4, 0.2)).max(-door)
        }
        TipIcon::Armor => shared(LogIcon::Armor),
        TipIcon::Paw => {
            let toes = [[3.4, 7.0], [6.2, 3.8], [9.8, 3.8], [12.6, 7.0]].map(|[x, y]| disc(x, y, 1.6)).into_iter().fold(f32::INFINITY, f32::min);
            toes.min(((px - 8.0) * 0.86).hypot(py - 11.0) - 3.1)
        }
        TipIcon::Bubble => shared(LogIcon::Bubble),
        TipIcon::People => shared(LogIcon::People),
        TipIcon::Gear => {
            let turn = (py - 8.0).atan2(px - 8.0);
            let teeth = 5.2 + 1.1 * (turn * 8.0).cos().clamp(-0.6, 0.6);
            ((px - 8.0).hypot(py - 8.0) - teeth).max(2.1 - (px - 8.0).hypot(py - 8.0))
        }
    }
}

/// A star with four points `size` long.
fn spark(x: f32, y: f32, size: f32) -> f32 {
    ((x.abs() / size).sqrt() + (y.abs() / size).sqrt() - 1.0) * size * 0.45
}

/// A layer of paint: its colour, as much as the shape covers the point.
fn paint(under: &mut [f32; 4], [r, g, b]: [u8; 3], alpha: f32, d: f32) {
    let part = alpha * (0.5 - d).clamp(0.0, 1.0);
    let solid = part + under[3] * (1.0 - part);
    if solid > 0.0 {
        for (under, over) in under.iter_mut().zip([r, g, b]) {
            *under = (f32::from(over) * part + *under * (solid - part)) / solid;
        }
    }
    under[3] = solid;
}

fn finished([r, g, b, a]: [f32; 4]) -> [u8; 4] {
    [r.round() as u8, g.round() as u8, b.round() as u8, (a * 255.0).round() as u8]
}

/// The body: a drop that sat down, lit from the upper left.
fn body(ink: &mut [f32; 4], px: f32, py: f32) {
    let (x, y) = (px - 45.0, py - 57.0);
    let tall = if y > 0.0 { 20.0 } else { 26.0 };
    let round = ((x / 32.0).powi(2) + (y / tall).powi(2)).sqrt();
    let d = (round - 1.0) * tall;
    let light = ((-x * 0.5 - y) / 34.0 + 0.5).clamp(0.0, 1.0);
    let shade = |dark: u8, lit: u8| lerp_u8(dark, lit, light);
    paint(ink, [0xB8, 0x4C, 0x68], 1.0, d - 1.2);
    paint(ink, [shade(0xEC, 0xFF), shade(0x7C, 0xC0), shade(0x94, 0xCC)], 1.0, d);
    paint(ink, [0xFF, 0xE8, 0xEC], 0.75, (((x + 17.0) / 7.0).hypot((y + 9.0) / 4.0) - 1.0) * 4.0);
}

fn poring(px: f32, py: f32) -> [u8; 4] {
    let mut ink = [0.0; 4];
    // The tip on its head.
    paint(&mut ink, [0xB8, 0x4C, 0x68], 1.0, poly_sdf(px, py, &[[36.0, 34.0], [50.0, 24.0], [56.0, 34.0]]) - 1.4);
    body(&mut ink, px, py);
    paint(&mut ink, [0xFF, 0xAC, 0xBC], 1.0, poly_sdf(px, py, &[[37.0, 35.0], [49.0, 26.0], [54.0, 35.0]]));
    for x in [34.0, 54.0] {
        paint(&mut ink, [0x4C, 0x18, 0x28], 1.0, (px - x).hypot(py - 53.0) - 4.4);
    }
    paint(&mut ink, [0x8C, 0x24, 0x3C], 1.0, ((px - 44.0).hypot(py - 60.0) - 6.0).max(60.0 - py));
    finished(ink)
}

/// The Poring in a mortarboard and gold glasses, with sparks round it.
fn scholar(px: f32, py: f32) -> [u8; 4] {
    let mut ink = [0.0; 4];
    let mut on = |color: [u8; 3], alpha: f32, d: f32| paint(&mut ink, color, alpha, d);
    let near = (1.0 - (px - 45.0).hypot(py - 54.0) / 46.0).max(0.0);
    on([0x7C, 0xC4, 0xFF], 0.34 * near, -1.0);
    body(&mut ink, px, py);
    let mut on = |color: [u8; 3], alpha: f32, d: f32| paint(&mut ink, color, alpha, d);
    let line = |points: &[[f32; 2]], half: f32| points.windows(2).map(|ends| seg_dist(px, py, ends[0], ends[1]) - half).fold(f32::INFINITY, f32::min);
    let disc = |x: f32, y: f32, radius: f32| (px - x).hypot(py - y) - radius;
    // Cheeks, eyes with their glints, and an open smile.
    for x in [22.0, 65.0] {
        on([0xFF, 0x6C, 0x84], 0.45, ((px - x) / 1.6).hypot(py - 63.0) - 3.0);
    }
    for x in [32.0, 55.0] {
        on([0x4C, 0x18, 0x28], 1.0, ((px - x) * 1.25).hypot(py - 54.5) - 4.6);
        on([0xFF; 3], 1.0, disc(x - 1.2, 52.4, 1.5));
    }
    on([0x8C, 0x20, 0x38], 1.0, disc(43.5, 62.4, 6.0).max(62.4 - py));
    on([0xFF, 0x8C, 0x98], 1.0, disc(43.5, 68.6, 3.8).max(disc(43.5, 62.4, 5.0)));
    for x in [32.0, 55.0] {
        on([0xFF; 3], 0.14, disc(x, 54.5, 8.4));
        on([0x8C, 0x5C, 0x1C], 1.0, (disc(x, 54.5, 8.8)).abs() - 1.5);
        on([0xF6, 0xCE, 0x72], 1.0, (disc(x, 54.5, 8.8)).abs() - 0.9);
    }
    on([0xF6, 0xCE, 0x72], 1.0, line(&[[40.6, 53.6], [43.5, 52.4], [46.4, 53.6]], 0.9));
    // The cap: what sits on the head, the board, and the tassel.
    on([0x0C, 0x14, 0x28], 1.0, poly_sdf(px, py, &[[25.0, 26.0], [66.0, 26.0], [64.0, 39.0], [45.0, 43.0], [27.0, 39.0]]) - 0.8);
    on([0x20, 0x34, 0x5C], 1.0, poly_sdf(px, py, &[[26.0, 26.0], [65.0, 26.0], [63.0, 38.0], [45.0, 41.6], [28.0, 38.0]]));
    let board = [[7.0, 23.0], [47.0, 9.0], [84.0, 21.0], [45.0, 36.0]];
    let d = poly_sdf(px, py, &board);
    on([0x08, 0x10, 0x20], 1.0, d - 1.4);
    on([0xD4, 0xA8, 0x5C], 1.0, d);
    let light = ((36.0 - py) / 27.0).clamp(0.0, 1.0);
    on([lerp_u8(0x1C, 0x3C, light), lerp_u8(0x2C, 0x58, light), lerp_u8(0x50, 0x90, light)], 1.0, d + 1.3);
    on([0xF6, 0xCE, 0x72], 1.0, line(&[[46.0, 22.0], [76.0, 25.0], [78.0, 41.0]], 0.8));
    on([0xF6, 0xCE, 0x72], 1.0, disc(46.0, 22.0, 2.0));
    on([0xC8, 0x94, 0x40], 1.0, poly_sdf(px, py, &[[76.4, 40.0], [79.6, 40.0], [82.0, 51.0], [75.0, 51.0]]) - 0.6);
    for (x, y, size) in [(9.0, 40.0, 6.0), (86.0, 62.0, 5.0), (12.0, 76.0, 3.6), (83.0, 9.0, 4.0)] {
        on([0xFF, 0xEC, 0xB4], 1.0, spark(px - x, py - y, size));
    }
    finished(ink)
}
