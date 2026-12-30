//! The Cash Shop's own pictures, drawn here: its banner, the box behind a good, the empty places and the small icons.

use super::{HD, RgbaImage, Texture, bake_chest, cut_box_sdf, lerp_rgba, over, poly_sdf, rounded_box_sdf, seg_dist, ssaa_image};
use crate::render::Gpu;

pub const CASH_BANNER: [f32; 2] = [572.0, 190.0];
/// A good's card, the box for its picture, and a line of the list being bought.
pub const CASH_CARD: [f32; 2] = [184.0, 86.0];
pub const CASH_SHOWCASE: f32 = 66.0;
pub const CASH_LINE: [f32; 2] = [220.0, 48.0];

/// The light behind a good.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CashTier {
    Silver,
    Violet,
    Crimson,
}

pub struct CashArt {
    pub banner: Texture,
    /// The skin's own banners, shown in turn instead: `cashshop*.jpg` in its folder, 572 × 190 in shape.
    pub own_banners: Vec<Texture>,
    showcases: [Texture; 3],
    /// A place with no good, and a line with nothing to buy.
    pub no_good: Texture,
    pub no_line: Texture,
    pub coin: Texture,
    /// The star of a tab with no goods.
    pub star_off: Texture,
    pub pouch: Texture,
    pub bag: Texture,
}

impl CashArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let sized = |[w, h]: [f32; 2], ink: &(dyn Fn(f32, f32) -> [u8; 4] + Sync)| tex(ssaa_image(w as u32, h as u32, ink));
        let [w, h] = CHEST.map(|side| side as u32 * HD);
        let chest = image::imageops::resize(&bake_chest(), w, h, image::imageops::FilterType::Triangle);
        let own = super::skin_pictures("cashshop").into_iter().filter_map(|name| own_banner(&super::skin_image(&name)?)).map(tex);
        Self {
            own_banners: own.collect(),
            banner: sized(CASH_BANNER, &|px, py| banner(&chest, px, py)),
            showcases: [CashTier::Silver, CashTier::Violet, CashTier::Crimson].map(|tier| sized([CASH_SHOWCASE; 2], &|px, py| showcase(tier, px, py))),
            no_good: sized(CASH_CARD, &|px, py| {
                let [w, h] = CASH_CARD;
                let far = (px - w * 0.5).abs() + (py - h * 0.5).abs();
                let mut ink = empty(CASH_CARD, 6.0, px, py);
                ink = over(ink, part([0xD8, 0xAE, 0x5E], 0.6 * (1.0 - (far - 10.0).abs())));
                over(ink, part([0xF2, 0xCE, 0x80], 0.85 * (4.4 - far)))
            }),
            no_line: sized(CASH_LINE, &|px, py| {
                let ink = empty(CASH_LINE, 4.0, px, py);
                let d = rounded_box_sdf(px - 10.0, py - 10.0, 28.0, 28.0, [3.0; 4]);
                over(ink, part([0x4C, 0x68, 0x8E], 0.8 * (1.0 - (d + 0.6).abs())))
            }),
            star_off: tex(ssaa_image(14, 14, |px, py| {
                let far = ((px - 7.0).abs() / 6.4).sqrt() + ((py - 7.0).abs() / 6.4).sqrt() - 1.0;
                part([0x6C, 0x84, 0xA4], 0.5 - far * 3.0)
            })),
            coin: tex(ssaa_image(14, 14, coin)),
            pouch: tex(ssaa_image(18, 20, pouch)),
            bag: tex(ssaa_image(16, 17, |px, py| part([0xF2, 0xF8, 0xFF], 0.5 - bag(px, py)))),
        }
    }

    pub fn showcase(&self, tier: CashTier) -> &Texture {
        &self.showcases[tier as usize]
    }
}

fn part([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

/// `ink` cut to the shape at distance `d`.
fn cut(mut ink: [u8; 4], d: f32) -> [u8; 4] {
    ink[3] = (f32::from(ink[3]) * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    ink
}

/// A sunken place with a dashed line inside its rim.
fn empty([w, h]: [f32; 2], corner: f32, px: f32, py: f32) -> [u8; 4] {
    let d = cut_box_sdf(px, py, w, h, corner);
    let mut ink = lerp_rgba([0x08, 0x10, 0x20, 0xE0], [0x0E, 0x1A, 0x2E, 0xE0], py / h);
    let along = if px.min(w - px) < py.min(h - py) { py } else { px };
    if along.rem_euclid(6.0) < 3.6 {
        ink = over(ink, part([0x5C, 0x7C, 0xA8], 0.5 * (1.0 - (d + 5.0).abs())));
    }
    cut(over(ink, part([0x34, 0x4E, 0x70], d + 1.2)), d)
}

/// The box behind a good's picture: its tier's light on dark.
fn showcase(tier: CashTier, px: f32, py: f32) -> [u8; 4] {
    let [light, dark, rim] = match tier {
        CashTier::Silver => [[0x74, 0x8C, 0xAC, 0xFF], [0x12, 0x1E, 0x32, 0xFF], [0x8C, 0xA6, 0xC8, 0xFF]],
        CashTier::Violet => [[0x7C, 0x50, 0xC8, 0xFF], [0x1C, 0x10, 0x38, 0xFF], [0xA4, 0x80, 0xEC, 0xFF]],
        CashTier::Crimson => [[0xBC, 0x48, 0x2C, 0xFF], [0x2C, 0x0C, 0x14, 0xFF], [0xD4, 0xA4, 0x50, 0xFF]],
    };
    let side = CASH_SHOWCASE;
    let d = cut_box_sdf(px, py, side, side, 5.0);
    let far = (px - side * 0.5).hypot(py - side * 0.52) / (side * 0.62);
    let mut ink = lerp_rgba(light, dark, far.clamp(0.0, 1.0));
    // Sunken: darker along its top.
    ink = over(ink, part([0x04, 0x08, 0x12], 0.55 * (1.0 - (py - 1.0) / 9.0)));
    ink = over(ink, part([rim[0], rim[1], rim[2]], 0.35 * (1.0 - (d + 4.0).abs())));
    if tier == CashTier::Crimson && px.min(side - px).max(py.min(side - py)) < 15.0 {
        ink = over(ink, part([0xF8, 0xDA, 0x94], 1.2 - (d + 4.0).abs()));
    }
    cut(over(ink, part([rim[0], rim[1], rim[2]], d + 1.4)), d)
}

fn coin(px: f32, py: f32) -> [u8; 4] {
    let far = (px - 7.0).hypot(py - 7.0);
    let gold = lerp_rgba([0xFF, 0xEC, 0xA8, 0xFF], [0xC4, 0x82, 0x24, 0xFF], ((px + py - 5.0) / 18.0).clamp(0.0, 1.0));
    let mut ink = over(gold, part([0x8C, 0x56, 0x14], 0.8 * (1.0 - (far - 4.3).abs() * 1.4)));
    let mark = (px - 7.0).abs() + (py - 7.0).abs() - 2.4;
    ink = over(ink, part([0x94, 0x5C, 0x18], 0.9 * (0.5 - mark)));
    ink = over(ink, part([0x7C, 0x4A, 0x12], far - 5.6));
    cut(ink, far - 6.4)
}

/// A gold purse tied at its neck, with a coin's mark.
fn pouch(px: f32, py: f32) -> [u8; 4] {
    let sack = ((px - 9.0) / 7.4).hypot((py - 12.6) / 6.2);
    let sack = ((sack - 1.0) * 6.2).min(poly_sdf(px, py, &[[6.6, 6.0], [11.4, 6.0], [14.0, 10.0], [4.0, 10.0]]));
    let mouth = poly_sdf(px, py, &[[4.8, 1.6], [7.2, 2.6], [9.0, 1.4], [10.8, 2.6], [13.2, 1.6], [11.4, 5.6], [6.6, 5.6]]) - 0.3;
    let d = sack.min(mouth);
    let gold = lerp_rgba([0xFF, 0xE8, 0xA4, 0xFF], [0xB4, 0x78, 0x24, 0xFF], ((px * 0.5 + py - 4.0) / 20.0).clamp(0.0, 1.0));
    let mut ink = over(gold, part([0x6C, 0x3E, 0x10], 0.9 * (1.4 - seg_dist(px, py, [6.4, 5.9], [11.6, 5.9]))));
    ink = over(ink, part([0x7C, 0x4A, 0x14], 0.9 * (3.2 - ((px - 9.0).abs() + (py - 13.0).abs()))));
    ink = over(ink, part([0xFF, 0xF6, 0xD4], 0.6 * (1.8 - (px - 5.6).hypot(py - 10.6))));
    cut(ink, d)
}

fn bag(px: f32, py: f32) -> f32 {
    let body = poly_sdf(px, py, &[[2.6, 6.0], [13.4, 6.0], [14.4, 15.4], [1.6, 15.4]]) - 0.4;
    let handle = ((px - 8.0).hypot(py - 5.4) - 3.0).abs() - 0.7;
    let mark = ((px - 8.0).hypot(py - 8.6) - 2.6).abs() - 0.5;
    body.max(-mark.max(8.6 - py)).min(handle.max(py - 6.0))
}

const CHEST: [f32; 2] = [82.0, 78.0];
const CHEST_AT: [f32; 2] = [20.0, 108.0];

/// Sparks on the banner: place, size, and whether it's gold (else icy blue).
const SPARKS: [([f32; 2], f32, bool); 13] = [
    ([112.0, 26.0], 7.0, true),
    ([92.0, 13.0], 3.6, false),
    ([134.0, 54.0], 3.4, true),
    ([150.0, 20.0], 2.8, false),
    ([122.0, 76.0], 2.6, false),
    ([176.0, 72.0], 2.6, true),
    ([168.0, 38.0], 2.2, false),
    ([446.0, 24.0], 7.0, true),
    ([470.0, 54.0], 3.6, false),
    ([424.0, 48.0], 2.8, true),
    ([436.0, 76.0], 2.8, false),
    ([402.0, 18.0], 2.4, false),
    ([544.0, 24.0], 3.6, false),
];

/// The crystals, the ones behind first: foot, lean, length, half width, and whether it's violet (else icy blue).
const CRYSTALS: [([f32; 2], f32, f32, f32, bool); 7] = [
    ([506.0, 92.0], -0.34, 52.0, 7.0, true),
    ([530.0, 92.0], 0.36, 50.0, 7.0, true),
    ([516.0, 94.0], 0.04, 72.0, 9.5, false),
    ([496.0, 94.0], -0.62, 36.0, 6.0, false),
    ([538.0, 94.0], 0.66, 34.0, 6.0, false),
    ([505.0, 95.0], -0.16, 34.0, 6.5, true),
    ([527.0, 95.0], 0.2, 38.0, 6.5, true),
];

/// The skin's picture at the banner's size, its corners cut as the banner's are.
fn own_banner(image: &RgbaImage) -> Option<RgbaImage> {
    let [w, h] = CASH_BANNER;
    let mut image = super::shrink(image, w as u32, h as u32)?;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let [px, py] = [x, y].map(|n| (n as f32 + 0.5) / HD as f32);
        let within = ((0.5 - cut_box_sdf(px, py, w, h, 8.0) * HD as f32).clamp(0.0, 1.0) * 255.0) as u8;
        pixel[3] = pixel[3].min(within);
    }
    Some(image)
}

fn banner(chest: &RgbaImage, px: f32, py: f32) -> [u8; 4] {
    let [w, h] = CASH_BANNER;
    let d = cut_box_sdf(px, py, w, h, 8.0);
    let (x, y) = (px - w * 0.5, py - h * 0.5);
    let side = (x.abs() / (w * 0.5)).powf(1.4);
    let middle = lerp_rgba([0x1E, 0x1E, 0x4A, 0xFF], [0x3C, 0x24, 0x68, 0xFF], py / h);
    let mut ink = lerp_rgba(middle, [0x0E, 0x14, 0x2E, 0xFF], side.clamp(0.0, 1.0));
    // Light from over the title.
    let turn = x.atan2(py + 34.0);
    let ray = ((turn * 31.0).sin() * 0.5 + 0.5) * ((turn * 13.0 + 1.2).sin() * 0.5 + 0.5);
    ink = over(ink, part([0xFF, 0xD0, 0x7C], 0.34 * ray * (1.0 - py / h) * (1.0 - turn.abs() / 1.15).max(0.0)));
    ink = over(ink, part([0xFF, 0xC4, 0x6C], 0.22 * (1.0 - (x / 210.0).hypot(y / 52.0))));
    // The chest and the crystals, soft and dark, going out toward the banner's ends.
    let at = [px - CHEST_AT[0], py - CHEST_AT[1]];
    if at[0] >= 0.0 && at[1] >= 0.0 && at[0] < CHEST[0] && at[1] < CHEST[1] {
        ink = over(ink, part([0xFF, 0xB4, 0x54], 0.2 * (1.0 - (at[0] - 41.0).hypot(at[1] - 40.0) / 40.0)));
        let [r, g, b, a] = chest.get_pixel((at[0] * HD as f32) as u32, (at[1] * HD as f32) as u32).0;
        let [r, g, b, _] = lerp_rgba([r, g, b, 0xFF], [0x1C, 0x18, 0x3C, 0xFF], 0.34);
        ink = over(ink, part([r, g, b], 0.82 * f32::from(a) / 255.0 * (0.35 + at[0] / 44.0).min(1.0)));
    }
    if px > 440.0 {
        // The crystals' places are for a banner 98 tall: they stand on its bottom.
        let py = py - (h - 98.0);
        ink = over(ink, part([0x6C, 0xA8, 0xFF], 0.3 * (1.0 - (px - 517.0).hypot(py - 62.0) / 54.0)));
        for crystal in &CRYSTALS {
            ink = over(ink, facet(crystal, px, py));
        }
    }
    for &([sx, sy], size, gold) in &SPARKS {
        let (dx, dy) = ((px - sx).abs(), (py - (h - 98.0) * 0.5 - sy).abs());
        if dx.max(dy) < size * 1.6 {
            let color = if gold { [0xFF, 0xE4, 0xA4] } else { [0x9C, 0xE4, 0xFF] };
            let star = ((dx / size).sqrt() + (dy / size).sqrt() - 1.0) * size * 0.5;
            ink = over(ink, part(color, 0.4 * (1.0 - dx.hypot(dy) / (size * 1.5))));
            ink = over(ink, part(color, 0.5 - star));
        }
    }
    // A thin gold line inside the rim, and a gold scroll in each corner.
    const GOLD: [u8; 3] = [0xE4, 0xBA, 0x68];
    let [u, v] = [px.min(w - px), py.min(h - py)];
    if u.max(v) > 26.0 {
        ink = over(ink, part(GOLD, 0.45 * (1.0 - (d + 5.5).abs())));
    } else {
        let line = |a: [f32; 2], b: [f32; 2]| seg_dist(u, v, a, b);
        let cut = line([5.5, 26.0], [5.5, 16.0]).min(line([5.5, 16.0], [16.0, 5.5])).min(line([16.0, 5.5], [26.0, 5.5]));
        let curl = |x: f32, y: f32| ((u - x).hypot(v - y) - 2.8).abs();
        let scroll = curl(10.0, 19.5).min(curl(19.5, 10.0)).min(line([12.0, 17.6], [17.6, 12.0]));
        ink = over(ink, part(GOLD, 1.1 - cut));
        ink = over(ink, part(GOLD, 0.9 * (1.0 - scroll)));
        ink = over(ink, part([0xFF, 0xE8, 0xAC], 2.4 - ((u - 15.6).abs() + (v - 15.6).abs())));
    }
    cut(over(ink, part([0xD4, 0xA8, 0x58], d + 1.8)), d)
}

/// A crystal: three faces, lit from the left, dimmer at its foot.
fn facet(&([fx, fy], lean, long, half, violet): &([f32; 2], f32, f32, f32, bool), px: f32, py: f32) -> [u8; 4] {
    let (sin, cos) = lean.sin_cos();
    let (x, y) = (px - fx, fy - py);
    let (across, up) = (x * cos - y * sin, x * sin + y * cos);
    let shoulder = long - half * 1.7;
    let d = poly_sdf(across, up, &[[-half * 0.8, 0.0], [-half, shoulder], [0.0, long], [half, shoulder], [half * 0.8, 0.0]]);
    if d > 1.0 {
        return [0; 4];
    }
    let faces =
        if violet { [[0xD0, 0xAC, 0xFF], [0x8C, 0x64, 0xDC], [0x50, 0x34, 0x98]] } else { [[0xC4, 0xF0, 0xFF], [0x64, 0xAC, 0xEC], [0x2C, 0x62, 0xB4]] };
    let ridge = half * 0.25;
    let [r, g, b] = faces[usize::from(across > -ridge * 2.0) + usize::from(across > ridge * 1.6)];
    let mut ink = lerp_rgba([0x1E, 0x1C, 0x4A, 0xFF], [r, g, b, 0xFF], (0.3 + up / long * 0.75).clamp(0.0, 1.0));
    ink = over(ink, part([0xF0, 0xFA, 0xFF], 0.55 * (up / long) * (d + 1.0)));
    ink = cut(ink, d);
    ink[3] = (f32::from(ink[3]) * 0.88) as u8;
    ink
}
