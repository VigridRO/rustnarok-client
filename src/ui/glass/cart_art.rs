//! The pictures of the cart's window, drawn here: its tabs' icons, slot, footer icons and bars, scroll bar and grip.

use super::{HD, NineSlice, RgbaImage, Texture, lerp_rgba, over, poly_sdf, rounded_box_sdf, seg_dist, slice_nine, ssaa_image};
use crate::render::Gpu;

/// A slot's side.
pub const CART_SLOT: f32 = 34.0;
/// The bars' height.
pub const CART_BAR: f32 = 8.0;
/// The corner grip's side.
pub const CART_GRIP: f32 = 15.0;

pub struct CartArt {
    /// Item, Equip and Etc, dim and lit (the open tab's).
    pub tabs: [[Texture; 2]; 3],
    /// The dark box behind the slots.
    pub well: NineSlice,
    /// A slot, empty and holding something.
    pub slot: [Texture; 2],
    pub cart: Texture,
    pub weight: Texture,
    pub track: NineSlice,
    /// The bars' light by how full: blue, amber, crimson.
    pub fill: [NineSlice; 3],
    pub scroll_track: Texture,
    pub scroll_thumb: Texture,
    /// The scroll bar's ends, up and down.
    pub scroll_ends: [Texture; 2],
    /// The grip's lines, plain and pointed at.
    pub grip: [Texture; 2],
}

impl CartArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let nine = |image: RgbaImage, cap: u32| NineSlice { cap: cap as f32, parts: slice_nine(gpu, &image, cap) };
        let bar = |[top, bottom, rim]: [[u8; 4]; 3]| nine(ssaa_image(16, CART_BAR as u32, |px, py| bar(px, py, top, bottom, rim)), 3);
        Self {
            tabs: [0, 1, 2]
                .map(|tab| [[0x9C, 0xB4, 0xD0], [0xE4, 0xF6, 0xFF]].map(|color| tex(ssaa_image(14, 14, |px, py| ink(color, 0.5 - tab_icon(tab, px, py)))))),
            well: nine(ssaa_image(24, 24, well), 8),
            slot: [false, true].map(|held| tex(ssaa_image(CART_SLOT as u32, CART_SLOT as u32, |px, py| slot(held, px, py)))),
            cart: tex(ssaa_image(16, 16, |px, py| ink([0x74, 0xD2, 0xFF], 0.5 - cart(px, py)))),
            weight: tex(ssaa_image(16, 16, weight)),
            track: bar([[0x06, 0x0D, 0x19, 0xFF], [0x0C, 0x17, 0x28, 0xFF], [0x3C, 0x58, 0x7C, 0xFF]]),
            fill: [
                [[0x9A, 0xE6, 0xFF, 0xFF], [0x2C, 0x9C, 0xE4, 0xFF], [0x5C, 0xC8, 0xFF, 0xFF]],
                [[0xFF, 0xE0, 0x94, 0xFF], [0xDE, 0x94, 0x28, 0xFF], [0xF6, 0xBE, 0x5A, 0xFF]],
                [[0xFF, 0xA2, 0x94, 0xFF], [0xD0, 0x34, 0x3A, 0xFF], [0xF8, 0x70, 0x68, 0xFF]],
            ]
            .map(bar),
            scroll_track: tex(ssaa_image(4, 4, |_, _| [0x6C, 0xA8, 0xDC, 0x2C])),
            scroll_thumb: tex(ssaa_image(4, 4, |_, _| [0x8C, 0xD0, 0xFF, 0xA8])),
            scroll_ends: [true, false].map(|up| {
                tex(ssaa_image(8, 6, |px, py| {
                    let y = if up { py } else { 6.0 - py };
                    let d = seg_dist(px, y, [1.4, 4.4], [4.0, 1.8]).min(seg_dist(px, y, [4.0, 1.8], [6.6, 4.4])) - 0.5;
                    ink([0x8C, 0xC4, 0xF0], 0.5 - d)
                }))
            }),
            grip: [[0x8E, 0xAC, 0xCE], [0xF7, 0xE3, 0xAE]].map(|color| {
                tex(ssaa_image(CART_GRIP as u32, CART_GRIP as u32, |px, py| {
                    let lines = [3.0, 6.0, 9.0].map(|reach| seg_dist(px, py, [10.5 - reach, 10.5], [10.5, 10.5 - reach]) - 0.4);
                    ink(color, 0.5 - lines.into_iter().fold(f32::INFINITY, f32::min))
                }))
            }),
        }
    }
}

fn ink([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

/// How far a point is from a tab's icon, in its `14×14` box: a flask, a sword, a pouch with a gem.
fn tab_icon(tab: usize, px: f32, py: f32) -> f32 {
    let line = |points: &[[f32; 2]]| points.windows(2).map(|ends| seg_dist(px, py, ends[0], ends[1]) - 0.55).fold(f32::INFINITY, f32::min);
    let outline = |d: f32| (d + 0.55).abs() - 0.55;
    match tab {
        0 => {
            let bulb = (px - 7.0).hypot(py - 9.0) - 4.4;
            let neck = rounded_box_sdf(px - 5.2, py - 1.6, 3.6, 5.0, [0.2; 4]);
            let drink = (bulb + 1.6).max(8.6 - py);
            outline(bulb.min(neck)).min(line(&[[4.4, 1.4], [9.6, 1.4]])).min(drink)
        }
        1 => {
            let blade = poly_sdf(px, py, &[[12.8, 1.2], [12.4, 4.0], [6.2, 10.2], [3.8, 7.8], [10.0, 1.6]]);
            blade.min(line(&[[2.6, 7.4], [6.6, 11.4]]) - 0.2).min(line(&[[4.2, 9.8], [1.6, 12.4]]) - 0.3)
        }
        _ => {
            let bag = poly_sdf(px, py, &[[5.0, 4.8], [9.0, 4.8], [12.0, 9.0], [11.2, 12.4], [2.8, 12.4], [2.0, 9.0]]) - 0.4;
            let mouth = line(&[[4.2, 1.6], [5.4, 4.2], [8.6, 4.2], [9.8, 1.6], [7.0, 2.4], [4.2, 1.6]]);
            let gem = poly_sdf(px, py, &[[7.0, 6.6], [9.0, 8.8], [7.0, 11.0], [5.0, 8.8]]);
            outline(bag).min(mouth).min(gem)
        }
    }
}

/// How far a point is from the cart, in its `16×16` box.
fn cart(px: f32, py: f32) -> f32 {
    let line = |a: [f32; 2], b: [f32; 2]| seg_dist(px, py, a, b) - 0.65;
    let basket = poly_sdf(px, py, &[[4.0, 4.0], [14.6, 4.0], [13.2, 9.6], [5.2, 9.6]]);
    let wheel = |x: f32| (px - x).hypot(py - 13.4) - 1.3;
    basket.min(line([1.2, 2.2], [3.4, 2.2])).min(line([3.4, 2.2], [5.4, 11.2])).min(line([5.4, 11.2], [13.4, 11.2])).min(wheel(6.4)).min(wheel(12.2))
}

/// A gold weight with its ring, in a `16×16` box.
fn weight(px: f32, py: f32) -> [u8; 4] {
    let gold = lerp_rgba([0xFF, 0xEC, 0xB4, 0xFF], [0xC0, 0x88, 0x32, 0xFF], ((py - 1.0) / 13.0).clamp(0.0, 1.0));
    let ring = ((px - 8.0).hypot(py - 3.6) - 2.2).abs() - 0.7;
    let body = poly_sdf(px, py, &[[4.2, 5.4], [11.8, 5.4], [14.0, 13.4], [2.0, 13.4]]) - 0.6;
    ink([gold[0], gold[1], gold[2]], 0.5 - ring.min(body))
}

/// A box of the window's look: its fill, cut to its shape, with a thin rim.
fn boxed(d: f32, fill: [u8; 4], rim: [u8; 4]) -> [u8; 4] {
    let mut color = over(fill, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * (d + 1.6).clamp(0.0, 1.0)).round() as u8]);
    color[3] = (f32::from(color[3]) * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    color
}

fn cut_box(px: f32, py: f32, side: f32, cut: f32) -> f32 {
    let far = side - 0.5;
    poly_sdf(px, py, &[[cut, 0.5], [side - cut, 0.5], [far, cut], [far, side - cut], [side - cut, far], [cut, far], [0.5, side - cut], [0.5, cut]])
}

fn well(px: f32, py: f32) -> [u8; 4] {
    boxed(cut_box(px, py, 24.0, 5.0), [0x06, 0x0D, 0x19, 0xD8], [0x34, 0x4E, 0x70, 0xE0])
}

fn slot(held: bool, px: f32, py: f32) -> [u8; 4] {
    let down = py / CART_SLOT;
    let fill = if held {
        lerp_rgba([0x18, 0x2C, 0x4A, 0xFF], [0x0C, 0x18, 0x2C, 0xFF], down)
    } else {
        lerp_rgba([0x0C, 0x18, 0x2B, 0xFF], [0x0F, 0x1D, 0x33, 0xFF], down)
    };
    let mut color = boxed(cut_box(px, py, CART_SLOT, 4.0), fill, if held { [0x62, 0x8C, 0xBC, 0xFF] } else { [0x36, 0x51, 0x74, 0xFF] });
    // A small mark inside each corner.
    let [x, y] = [px, py].map(|at| at.min(CART_SLOT - at));
    let mark = poly_sdf(x, y, &[[3.4, 3.4], [7.0, 3.4], [3.4, 7.0]]);
    let alpha = color[3];
    color = over(color, ink([0x3E, 0x5E, 0x86], (0.5 - mark).clamp(0.0, 0.7)));
    color[3] = alpha;
    color
}

fn bar(px: f32, py: f32, top: [u8; 4], bottom: [u8; 4], rim: [u8; 4]) -> [u8; 4] {
    boxed(rounded_box_sdf(px - 0.5, py - 0.5, 15.0, CART_BAR - 1.0, [3.5; 4]), lerp_rgba(top, bottom, py / CART_BAR), rim)
}
