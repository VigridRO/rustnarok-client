//! The Database window's own pictures, drawn here: its icons, the box around an entry's picture, and the map pin.

use super::{HD, NineSlice, RgbaImage, Texture, cut_box_sdf, lerp_rgba, over, poly_sdf, seg_dist, slice_nine, ssaa_image};
use crate::render::Gpu;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DbIcon {
    // The tabs, in their order.
    Sword,
    Armor,
    Monster,
    Person,
    Compass,
    // A monster's numbers, in their order.
    Star,
    Heart,
    Spark,
    Gem,
    Shield,
    MagicShield,
    Back,
    Pin,
    Portal,
}

const ICONS: [DbIcon; 14] = {
    use DbIcon::*;
    [Sword, Armor, Monster, Person, Compass, Star, Heart, Spark, Gem, Shield, MagicShield, Back, Pin, Portal]
};

/// The side of the box around an entry's picture.
pub const DB_HERO: f32 = 84.0;
/// The pin on a map: its size, and where in it the place itself is.
pub const DB_PIN: [f32; 2] = [32.0, 38.0];
pub const DB_PIN_TIP: [f32; 2] = [16.0, 30.0];

pub struct DbArt {
    icons: Vec<Texture>,
    pub hero: Texture,
    /// A dark box with a thin rim for a small picture.
    pub well: NineSlice,
    pub pin: Texture,
    /// A small gold diamond, and a glowing gold dot.
    pub diamond: Texture,
    pub dot: Texture,
    /// The gold lines beside a heading, each fading away from it.
    pub rules: [Texture; 2],
}

impl DbArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let well = ssaa_image(20, 20, |px, py| {
            let d = cut_box_sdf(px, py, 20.0, 20.0, 3.0);
            boxed(d, lerp_rgba([0x06, 0x0D, 0x1A, 0xFF], [0x12, 0x20, 0x36, 0xFF], py / 20.0), [0x46, 0x62, 0x88, 0xFF], 1.0)
        });
        let rule = |right: bool| {
            ssaa_image(64, 1, |px, _| {
                let near = if right { 1.0 - px / 64.0 } else { px / 64.0 };
                [0xDF, 0xB6, 0x64, (220.0 * near) as u8]
            })
        };
        Self {
            icons: ICONS.iter().map(|&icon| tex(bake(icon))).collect(),
            hero: tex(ssaa_image(DB_HERO as u32, DB_HERO as u32, hero)),
            well: NineSlice { cap: 6.0, parts: slice_nine(gpu, &well, 6) },
            pin: tex(ssaa_image(DB_PIN[0] as u32, DB_PIN[1] as u32, pin)),
            diamond: tex(ssaa_image(7, 7, |px, py| part([0xEE, 0xC4, 0x6C], 3.4 - (px - 3.5).abs() - (py - 3.5).abs()))),
            dot: tex(ssaa_image(10, 10, |px, py| {
                let far = (px - 5.0).hypot(py - 5.0);
                over(part([0xF6, 0xB8, 0x3C], 0.6 * (1.0 - far / 5.0)), part([0xFF, 0xD8, 0x80], 3.0 - far))
            })),
            rules: [false, true].map(|right| tex(rule(right))),
        }
    }

    pub fn icon(&self, icon: DbIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

fn part([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

/// `fill` inside a rim `width` wide, cut to the shape at distance `d`.
fn boxed(d: f32, fill: [u8; 4], [r, g, b, _]: [u8; 4], width: f32) -> [u8; 4] {
    let mut ink = over(fill, part([r, g, b], d + width));
    ink[3] = (f32::from(ink[3]) * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    ink
}

/// The box: a violet light on navy, a gold rim with its corners cut, and gold brackets.
fn hero(px: f32, py: f32) -> [u8; 4] {
    let side = DB_HERO;
    let d = cut_box_sdf(px, py, side, side, 7.0);
    let far = (px - side * 0.5).hypot(py - side * 0.54) / (side * 0.56);
    let mut ink = lerp_rgba([0x4A, 0x4C, 0x92, 0xFF], [0x0B, 0x13, 0x26, 0xFF], far.clamp(0.0, 1.0));
    ink = over(ink, part([0xC4, 0x9A, 0x4C], 0.9 - (d + 4.0).abs()));
    let near = px.min(side - px).max(py.min(side - py));
    if near < 19.0 {
        ink = over(ink, part([0xF6, 0xD8, 0x92], d + 3.0));
    }
    boxed(d, ink, [0xC4, 0x9A, 0x4C, 0xFF], 1.4)
}

/// A gold-rimmed blue pin standing in a ring of light.
fn pin(px: f32, py: f32) -> [u8; 4] {
    let [x, y] = DB_PIN_TIP;
    let ring = |rx: f32| ((px - x).hypot((py - y) * 2.0) - rx).abs();
    let mut ink = part([0x5C, 0xD0, 0xFF], 0.55 * (1.0 - (px - x).hypot((py - y) * 2.0) / 15.0));
    ink = over(ink, part([0x9C, 0xEA, 0xFF], 0.95 * (1.6 - ring(8.5) * 0.9)));
    ink = over(ink, part([0x5C, 0xD0, 0xFF], 0.6 * (1.4 - ring(13.0) * 0.8)));
    let head = (px - x).hypot(py - 11.5) - 8.6;
    let point = poly_sdf(px, py, &[[x - 7.6, 15.5], [x + 7.6, 15.5], [x, y]]);
    let d = head.min(point);
    let body = boxed(d, lerp_rgba([0x3E, 0x9C, 0xDC, 0xFF], [0x12, 0x3C, 0x6C, 0xFF], py / 28.0), [0xF6, 0xCE, 0x72, 0xFF], 1.7);
    ink = over(ink, body);
    over(ink, part([0xFF, 0xE6, 0xA8], 3.6 - (px - x).hypot(py - 11.5)))
}

/// A star's points, `count` of them, from its top.
fn star([x, y]: [f32; 2], outer: f32, inner: f32, count: usize) -> Vec<[f32; 2]> {
    let turn = std::f32::consts::PI / count as f32;
    (0..count * 2)
        .map(|n| {
            let (sin, cos) = (n as f32 * turn).sin_cos();
            let r = if n % 2 == 0 { outer } else { inner };
            [x + sin * r, y - cos * r]
        })
        .collect()
}

fn bake(icon: DbIcon) -> RgbaImage {
    if icon == DbIcon::Portal {
        return ssaa_image(28, 28, portal);
    }
    const STEEL: [[u8; 3]; 2] = [[0xEE, 0xF5, 0xFF], [0x9C, 0xB6, 0xD6]];
    let [top, bottom] = match icon {
        DbIcon::Star => [[0xFF, 0xE8, 0x9C], [0xE2, 0x9A, 0x2C]],
        DbIcon::Spark => [[0xFF, 0xF2, 0xC0], [0xE8, 0xB0, 0x48]],
        DbIcon::Heart => [[0xFF, 0x7C, 0x7C], [0xC8, 0x2C, 0x3C]],
        DbIcon::Gem => [[0xB4, 0xF0, 0xFF], [0x2C, 0x8C, 0xDC]],
        DbIcon::Shield => [[0xB4, 0xC6, 0xDE], [0x56, 0x6C, 0x8C]],
        DbIcon::MagicShield => [[0xC8, 0x98, 0xFF], [0x6C, 0x3C, 0xC0]],
        _ => STEEL,
    };
    ssaa_image(18, 18, |px, py| {
        let shade = |n: usize| (f32::from(top[n]) + (f32::from(bottom[n]) - f32::from(top[n])) * py / 18.0) as u8;
        let mut ink = part([shade(0), shade(1), shade(2)], 0.5 - distance(icon, px, py));
        let light = match icon {
            // Its lit side, and what a shield bears.
            DbIcon::Gem if px > 9.0 => 0.0,
            DbIcon::Gem | DbIcon::Shield if px < 9.0 => 0.28,
            DbIcon::MagicShield => 0.5 - poly_sdf(px, py, &star([9.0, 8.6], 4.0, 1.7, 5)),
            DbIcon::Heart => 0.7 * (2.0 - (px - 5.6).hypot(py - 5.6)),
            _ => 0.0,
        };
        let alpha = ink[3];
        ink = over(ink, part([0xFF; 3], light));
        ink[3] = alpha;
        ink
    })
}

fn distance(icon: DbIcon, px: f32, py: f32) -> f32 {
    let line = |a: [f32; 2], b: [f32; 2], width: f32| seg_dist(px, py, a, b) - width;
    let circle = |x: f32, y: f32, r: f32| (px - x).hypot(py - y) - r;
    let shape = |points: &[[f32; 2]]| poly_sdf(px, py, points);
    match icon {
        DbIcon::Sword => {
            let blade = shape(&[[15.8, 2.2], [15.4, 5.6], [8.0, 13.0], [5.0, 10.0], [12.4, 2.6]]);
            blade.min(line([3.6, 8.8], [9.2, 14.4], 0.9)).min(line([5.4, 12.6], [2.8, 15.2], 1.1))
        }
        DbIcon::Armor => shape(&[
            [5.0, 2.6],
            [7.0, 4.4],
            [11.0, 4.4],
            [13.0, 2.6],
            [16.8, 4.8],
            [15.4, 9.0],
            [13.6, 8.4],
            [13.4, 14.6],
            [9.0, 16.2],
            [4.6, 14.6],
            [4.4, 8.4],
            [2.6, 9.0],
            [1.2, 4.8],
        ]),
        DbIcon::Monster => {
            let face = shape(&[[2.0, 1.6], [6.2, 5.0], [11.8, 5.0], [16.0, 1.6], [16.2, 9.0], [13.4, 13.6], [9.0, 16.4], [4.6, 13.6], [1.8, 9.0]]);
            let eyes = line([5.0, 8.2], [7.4, 9.6], 0.9).min(line([13.0, 8.2], [10.6, 9.6], 0.9));
            face.max(-eyes).max(-line([7.0, 12.8], [11.0, 12.8], 0.5))
        }
        DbIcon::Person => circle(9.0, 5.4, 3.5).min(shape(&[[2.6, 16.2], [3.2, 12.2], [6.0, 10.0], [12.0, 10.0], [14.8, 12.2], [15.4, 16.2]])),
        DbIcon::Compass => {
            let ring = circle(9.0, 9.0, 6.9).abs() - 0.8;
            ring.min(shape(&[[12.8, 5.2], [10.4, 10.4], [5.2, 12.8], [7.6, 7.6]]).max(-circle(9.0, 9.0, 1.0)))
        }
        DbIcon::Star => shape(&star([9.0, 9.6], 8.0, 3.6, 5)),
        DbIcon::Spark => shape(&star([7.8, 10.0], 7.4, 1.9, 4)).min(shape(&star([14.4, 4.0], 3.4, 1.0, 4))),
        DbIcon::Heart => circle(5.8, 6.5, 4.0).min(circle(12.2, 6.5, 4.0)).min(shape(&[[2.4, 8.6], [9.0, 5.0], [15.6, 8.6], [9.0, 16.2]])),
        DbIcon::Gem => shape(&[[9.0, 1.4], [14.8, 9.0], [9.0, 16.6], [3.2, 9.0]]),
        DbIcon::Shield | DbIcon::MagicShield => shape(&[[9.0, 1.6], [15.4, 3.8], [15.4, 9.0], [13.2, 13.2], [9.0, 16.6], [4.8, 13.2], [2.6, 9.0], [2.6, 3.8]]),
        DbIcon::Back => line([3.4, 9.0], [14.6, 9.0], 0.8).min(line([3.4, 9.0], [7.8, 4.8], 0.8)).min(line([3.4, 9.0], [7.8, 13.2], 0.8)),
        DbIcon::Pin => circle(9.0, 6.8, 4.9).min(shape(&[[4.6, 9.0], [13.4, 9.0], [9.0, 16.6]])).max(-circle(9.0, 6.8, 1.9)),
        DbIcon::Portal => f32::MAX,
    }
}

/// A warp: arms of light turning in to a dark middle.
fn portal(px: f32, py: f32) -> [u8; 4] {
    let (x, y) = (px - 14.0, py - 14.0);
    let r = x.hypot(y);
    let arms = ((y.atan2(x) * 3.0 + r * 0.62).sin() * 0.5 + 0.5).powf(1.4);
    let band = ((r - 3.0) / 3.0).clamp(0.0, 1.0) * ((13.4 - r) / 3.6).clamp(0.0, 1.0);
    let glow = part([0x2C, 0x8C, 0xE8], 0.6 * band);
    let ink = over(glow, part([0x6C, 0xCC, 0xFF], band * arms));
    over(ink, part([0xE8, 0xFA, 0xFF], band * (arms - 0.62) * 1.9))
}
