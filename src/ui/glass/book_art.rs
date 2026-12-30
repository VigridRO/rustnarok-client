//! The Handbook's own pictures, drawn here: its frame's ribbon, tabs, cards and bars, the light a player stands in, the
//! castle behind them, and the rings round a monster.

use super::{Assets, HD, NineSlice, RgbaImage, Texture, cut_box_sdf, draw_title_button, lerp_rgba, over, poly_sdf, seg_dist, slice_nine, ssaa_image};
use crate::render::Gpu;
use crate::{Layer, offset};

/// The window's header, its tabs under it.
pub const BOOK_HEADER_H: f32 = 48.0;
const LOGO: [f32; 2] = [40.0, 40.0];
/// The emblem before a panel's heading.
pub const BOOK_MARK: [f32; 2] = [20.0, 20.0];
/// The ribbon the window's name is on, and the hall a player stands in.
pub const BOOK_RIBBON: [f32; 2] = [284.0, 50.0];
pub const BOOK_HALL: [f32; 2] = [264.0, 300.0];
const BUTTON: f32 = 22.0;

/// The minimize and the close button: x, y, width, height.
pub fn book_buttons(width: f32) -> [[f32; 4]; 2] {
    [66.0, 38.0].map(|right| [width - right, 16.0, BUTTON, BUTTON])
}

/// The night behind a monster, and the circle it stands on.
pub const BOOK_NIGHT: [f32; 2] = [672.0, 236.0];
pub const BOOK_CIRCLE: [f32; 2] = [240.0, 66.0];
pub const BOOK_GROVE: [f32; 2] = [360.0, 136.0];
pub const COMPASS: f32 = 110.0;
/// The seal of runes under the player's six numbers, and the medallion of each on it.
pub const BOOK_SEAL: f32 = 236.0;
pub const BOOK_NODE: f32 = 66.0;
/// The tag a refined piece has in its slot's corner.
pub const BOOK_TAG: [f32; 2] = [38.0, 16.0];
/// Steel, bronze and gold: a rim, and the ground in it.
const METALS: [[[u8; 3]; 2]; 3] =
    [[[0xA4, 0xBC, 0xD8], [0x3E, 0x54, 0x74]], [[0xDC, 0x94, 0x5C], [0x7C, 0x46, 0x22]], [[0xF4, 0xCC, 0x74], [0x86, 0x62, 0x24]]];

/// A bar's colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tint {
    Orange,
    Blue,
    Green,
    Violet,
    Gold,
    Red,
}

const TINTS: [[[u8; 3]; 2]; 6] = [
    [[0xFF, 0xB0, 0x70], [0xC8, 0x5C, 0x28]],
    [[0x9C, 0xE0, 0xFF], [0x2C, 0x84, 0xD0]],
    [[0x9C, 0xF0, 0xA4], [0x2E, 0x94, 0x50]],
    [[0xD0, 0xA8, 0xFF], [0x74, 0x40, 0xC8]],
    [[0xFF, 0xE4, 0x98], [0xC4, 0x88, 0x2C]],
    [[0xFF, 0x98, 0x98], [0xC0, 0x34, 0x44]],
];

pub struct BookArt {
    logo: Texture,
    /// The winged sword, small, before a panel's heading.
    pub mark: Texture,
    /// The tabs' capsule, and the pill in it: under the pointer, open, and gold.
    pub capsule: NineSlice,
    pub pills: [NineSlice; 3],
    /// Frosted boxes over a picture: plain, under the pointer, gold, and violet for something rare.
    pub frost: [NineSlice; 4],
    /// A floating panel.
    pub panel: NineSlice,
    /// Marks on a map: where many monsters are, where a rare one is, and a way out.
    pub cluster: Texture,
    pub rare: Texture,
    pub portal: Texture,
    pub compass: Texture,
    /// The night a monster stands in, and the circle under it.
    pub night: Texture,
    pub circle: Texture,
    /// A card, one under the pointer, and the open one.
    pub cards: [NineSlice; 3],
    /// The gold-rimmed banner, and a recessed panel.
    pub hero: NineSlice,
    pub well: NineSlice,
    track: NineSlice,
    bars: Vec<NineSlice>,
    ribbon: Texture,
    pub hall: Texture,
    pub grove: Texture,
    /// A place in a list: gold, silver, bronze, and any other; and a gold-rimmed card.
    pub ranks: [NineSlice; 4],
    pub chosen: NineSlice,
    /// The light under the open tab, and the slots in a piece of gear (`pip`).
    pub spark: Texture,
    pub pips: [Texture; 3],
    /// A refined piece's slot and the tag in its corner: steel, bronze and gold.
    pub metals: [NineSlice; 3],
    pub tags: [Texture; 3],
    /// The disc under a monster: one fought, and one not yet.
    pub discs: [Texture; 2],
    /// The gold line after a heading, fading out.
    pub rule: Texture,
    pub seal: Texture,
    /// A number's medallion, and the highest one's.
    pub nodes: [Texture; 2],
}

impl BookArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let nine = |[w, h]: [u32; 2], cap: u32, sample: &(dyn Fn(f32, f32) -> [u8; 4] + Sync)| NineSlice {
            cap: cap as f32,
            parts: slice_nine(gpu, &ssaa_image(w, h, sample), cap),
        };
        // A cut-corner plate: its fill's top and bottom, its rim, and the line inside it.
        let plate = |cut: f32, fill: [[u8; 3]; 2], rim: ([u8; 3], f32), line: ([u8; 3], f32)| {
            nine([40, 40], 12, &|px, py| {
                let d = cut_box_sdf(px, py, 40.0, 40.0, cut);
                let mut ink = lerp_rgba(solid(fill[0]), solid(fill[1]), py / 40.0);
                ink = over(ink, part(line.0, line.1 * (1.0 - (d + 2.6).abs())));
                rimmed(d, ink, rim.0, rim.1)
            })
        };
        // A plate with round corners, see-through as far as its fill is.
        let round = |r: f32, fill: [([u8; 3], f32); 2], rim: ([u8; 3], f32), line: ([u8; 3], f32)| {
            let side = r * 2.0 + 2.0;
            nine([side as u32; 2], r as u32, &|px, py| {
                let d = round_box(px, py, side, r);
                let ink = lerp_rgba(part(fill[0].0, fill[0].1), part(fill[1].0, fill[1].1), py / side);
                rimmed(d, over(ink, part(line.0, line.1 * (1.0 - (d + 2.4).abs()))), rim.0, rim.1)
            })
        };
        const ICE: [u8; 3] = [0x8C, 0xE4, 0xFF];
        Self {
            // The skin's own emblem takes the drawn sword's place, as on the other windows.
            logo: tex(emblem(LOGO, 1.0)),
            mark: tex(emblem(BOOK_MARK, 0.5)),
            capsule: round(17.0, [([0x1C, 0x32, 0x52], 0.92), ([0x10, 0x1F, 0x38], 0.92)], ([0x58, 0x78, 0xA0], 1.0), ([0x9C, 0xC4, 0xEC], 0.10)),
            pills: [
                round(13.0, [([0x34, 0x5A, 0x8A], 0.55), ([0x24, 0x44, 0x6C], 0.55)], ([0x7C, 0xA0, 0xC8], 0.8), ([0x9C, 0xC4, 0xEC], 0.1)),
                round(13.0, [([0x3C, 0x94, 0xD8], 1.0), ([0x18, 0x50, 0x8C], 1.0)], ([0x9C, 0xE0, 0xFF], 1.3), ([0xD8, 0xF6, 0xFF], 0.35)),
                round(13.0, [([0xF0, 0xCE, 0x84], 1.0), ([0xB8, 0x88, 0x3C], 1.0)], ([0xFF, 0xE8, 0xB0], 1.0), ([0xFF, 0xFF, 0xFF], 0.2)),
            ],
            frost: [
                round(9.0, [([0x1E, 0x34, 0x56], 0.86), ([0x12, 0x22, 0x3C], 0.86)], ([0x48, 0x66, 0x8E], 1.0), ([0x9C, 0xC4, 0xEC], 0.08)),
                round(9.0, [([0x2A, 0x4A, 0x74], 0.94), ([0x18, 0x30, 0x52], 0.94)], ([0x8C, 0xC8, 0xF0], 1.1), ([0xC8, 0xEC, 0xFF], 0.14)),
                round(9.0, [([0x2C, 0x40, 0x5E], 0.94), ([0x16, 0x28, 0x46], 0.94)], ([0xE4, 0xBC, 0x70], 1.4), ([0xFF, 0xE4, 0xA8], 0.18)),
                round(9.0, [([0x3C, 0x2C, 0x66], 0.94), ([0x20, 0x18, 0x40], 0.94)], ([0xC0, 0x90, 0xFF], 1.4), ([0xF0, 0xC0, 0x80], 0.35)),
            ],
            panel: round(12.0, [([0x18, 0x2A, 0x48], 1.0), ([0x0C, 0x18, 0x2E], 1.0)], ([0x6C, 0x84, 0xA4], 1.0), ([0xE4, 0xBC, 0x70], 0.12)),
            cluster: tex(ssaa_image(64, 64, cluster)),
            rare: tex(ssaa_image(32, 32, rare)),
            portal: tex(ssaa_image(32, 32, portal)),
            compass: tex(ssaa_image(COMPASS as u32, COMPASS as u32, compass)),
            // Far off and out of focus: its own size is enough.
            night: gpu.texture_hd(
                &super::painted_rows(BOOK_NIGHT[0] as u32, BOOK_NIGHT[1] as u32, |x, y| {
                    image::Rgba(super::book_scene::night(x as f32 + 0.5, y as f32 + 0.5, BOOK_NIGHT))
                }),
                1.0,
            ),
            circle: tex(ssaa_image(BOOK_CIRCLE[0] as u32, BOOK_CIRCLE[1] as u32, super::book_scene::circle)),
            cards: [
                plate(6.0, [[0x1C, 0x30, 0x50], [0x12, 0x22, 0x3C]], ([0x46, 0x62, 0x8A], 1.0), ([0x8C, 0xB4, 0xDC], 0.07)),
                plate(6.0, [[0x24, 0x40, 0x68], [0x16, 0x2C, 0x4C]], ([0x6C, 0x94, 0xC0], 1.0), ([0x8C, 0xE4, 0xFF], 0.16)),
                plate(6.0, [[0x2C, 0x64, 0x98], [0x18, 0x3E, 0x68]], (ICE, 1.4), ([0xD8, 0xF6, 0xFF], 0.3)),
            ],
            hero: nine([72, 72], 24, &hero),
            well: plate(5.0, [[0x0B, 0x16, 0x2A], [0x10, 0x1E, 0x36]], ([0x36, 0x4E, 0x72], 1.0), ([0, 0, 0], 0.3)),
            track: nine([20, 10], 4, &|px, py| {
                let d = pill(px, py, 20.0, 10.0);
                rimmed(d, [0x08, 0x12, 0x22, 0xFF], [0x3C, 0x56, 0x7C], 1.0)
            }),
            bars: TINTS
                .iter()
                .map(|[light, dark]| {
                    nine([16, 6], 2, &|px, py| {
                        let mut ink = lerp_rgba(solid(*light), solid(*dark), py / 6.0);
                        ink[3] = (255.0 * (0.5 - pill(px, py, 16.0, 6.0)).clamp(0.0, 1.0)) as u8;
                        ink
                    })
                })
                .collect(),
            ribbon: tex(ssaa_image(BOOK_RIBBON[0] as u32, BOOK_RIBBON[1] as u32, ribbon)),
            // Its edges are soft by themselves: one sample a pixel does.
            hall: tex(super::painted_rows(BOOK_HALL[0] as u32 * HD, BOOK_HALL[1] as u32 * HD, |x, y| {
                image::Rgba(super::book_scene::hall((x as f32 + 0.5) / HD as f32, (y as f32 + 0.5) / HD as f32))
            })),
            grove: tex(super::painted_rows(BOOK_GROVE[0] as u32 * HD, BOOK_GROVE[1] as u32 * HD, |x, y| {
                image::Rgba(super::book_scene::grove((x as f32 + 0.5) / HD as f32, (y as f32 + 0.5) / HD as f32))
            })),
            ranks: [
                plate(5.0, [[0xC8, 0x98, 0x3C], [0x7C, 0x56, 0x1C]], ([0xFF, 0xE4, 0xA0], 1.3), ([0xFF, 0xF4, 0xD0], 0.35)),
                plate(5.0, [[0x9C, 0xAC, 0xC0], [0x58, 0x68, 0x80]], ([0xE8, 0xF0, 0xFA], 1.2), ([0xFF, 0xFF, 0xFF], 0.3)),
                plate(5.0, [[0xB4, 0x74, 0x4C], [0x6C, 0x3C, 0x24]], ([0xF0, 0xB8, 0x90], 1.2), ([0xFF, 0xE0, 0xC8], 0.3)),
                plate(5.0, [[0x2C, 0x42, 0x62], [0x1C, 0x2E, 0x4A]], ([0x5C, 0x7C, 0xA4], 1.0), ([0x8C, 0xB4, 0xDC], 0.12)),
            ],
            chosen: plate(6.0, [[0x2C, 0x42, 0x5E], [0x18, 0x2A, 0x46]], ([0xF0, 0xC8, 0x78], 1.6), ([0xFF, 0xE4, 0xA8], 0.25)),
            spark: tex(ssaa_image(16, 16, spark)),
            metals: METALS.map(|[rim, _]| plate(5.0, [[0x0B, 0x16, 0x2A], [0x10, 0x1E, 0x36]], (rim, 1.4), (rim, 0.25))),
            tags: METALS.map(|metal| tex(ssaa_image(BOOK_TAG[0] as u32, BOOK_TAG[1] as u32, |px, py| tag(px, py, metal)))),
            pips: [0, 1, 2].map(|kind| tex(ssaa_image(9, 9, |px, py| pip(px, py, kind)))),
            seal: tex(ssaa_image(BOOK_SEAL as u32, BOOK_SEAL as u32, super::book_scene::seal)),
            nodes: [false, true].map(|best| tex(ssaa_image(BOOK_NODE as u32, BOOK_NODE as u32, |px, py| node(px, py, best)))),
            discs: [true, false].map(|fought| tex(ssaa_image(64, 64, |px, py| disc(px, py, fought)))),
            rule: tex(ssaa_image(128, 1, |px, _| part([0xDF, 0xB6, 0x64], 0.85 * (1.0 - px / 128.0)))),
        }
    }

    /// The window: its body, its header with the winged sword, and its two buttons. The header's words come on top.
    pub fn draw_frame<'a>(&'a self, layer: &mut Layer<'a>, glass: &'a Assets, corner: [f32; 2], size: [f32; 2], minimized: bool, cursor: [f32; 2]) {
        self.draw_window(layer, glass, corner, size, minimized, cursor, true);
    }

    /// The same, with the gold banner behind the title or without.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_window<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        glass: &'a Assets,
        corner: [f32; 2],
        [w, h]: [f32; 2],
        minimized: bool,
        cursor: [f32; 2],
        banner: bool,
    ) {
        glass.tech.panel.draw(layer, offset(corner, [0.0, 8.0]), [w, h - 8.0]);
        layer.sprites.push((&glass.tech.header_tint, offset(corner, [8.0, 10.0]), [w - 16.0, 34.0]));
        if !minimized {
            layer.sprites.push((&glass.tech.rule_line, offset(corner, [10.0, BOOK_HEADER_H - 1.0]), [w - 20.0, 1.0]));
        }
        if banner {
            layer.sprites.push((&self.ribbon, offset(corner, [-6.0, 0.0]), BOOK_RIBBON));
        }
        layer.sprites.push((&self.logo, offset(corner, [10.0, 1.0]), LOGO));
        for (n, [x, y, w, h]) in book_buttons(w).into_iter().enumerate() {
            let place = offset(corner, [x, y]);
            draw_title_button(layer, glass, place, [w, h], n == 1, crate::contains(place, [w, h], cursor));
        }
    }

    /// A bar filled to `share` of its width.
    pub fn draw_bar<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [w, h]: [f32; 2], share: f32, tint: Tint) {
        self.track.draw(layer, corner, [w, h]);
        let filled = ((w - 4.0) * share.clamp(0.0, 1.0)).round();
        if filled >= 1.0 {
            self.bars[tint as usize].draw(layer, offset(corner, [2.0, 2.0]), [filled.max(4.0), h - 4.0]);
        }
    }
}

pub(super) fn solid([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 0xFF]
}

pub(super) fn part([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

/// `fill` inside a rim `width` wide, cut to the shape at distance `d`.
fn rimmed(d: f32, fill: [u8; 4], rim: [u8; 3], width: f32) -> [u8; 4] {
    let mut ink = over(fill, part(rim, d + width + 0.5));
    ink[3] = (f32::from(ink[3]) * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    ink
}

fn pill(px: f32, py: f32, w: f32, h: f32) -> f32 {
    let r = h * 0.5;
    (px - px.clamp(r, w - r)).hypot(py - r) - r + 0.5
}

/// Gold round a dark blue ground, a thin line inside it, and a corner piece at each corner.
fn hero(px: f32, py: f32) -> [u8; 4] {
    const SIDE: f32 = 72.0;
    let d = cut_box_sdf(px, py, SIDE, SIDE, 5.0);
    let (x, y) = (px.min(SIDE - px), py.min(SIDE - py));
    let mut ink = lerp_rgba([0x1A, 0x30, 0x52, 0xFF], [0x0C, 0x18, 0x2E, 0xFF], py / SIDE);
    ink = over(ink, part([0xC4, 0x9A, 0x4C], 0.4 * (1.0 - (d + 4.5).abs())));
    let gold = [0xF0, 0xCE, 0x84];
    // The corner: a filled wedge, and a line across it.
    ink = over(ink, part([0xA8, 0x80, 0x40], 0.8 * (0.5 - (x + y - 13.0))));
    ink = over(ink, part(gold, 1.0 - (x + y - 17.0).abs() * 0.8));
    if x.max(y) < 21.0 {
        ink = over(ink, part(gold, 0.9 - (x.min(y) - 4.5).abs()));
    }
    rimmed(d, ink, [0xDD, 0xB4, 0x68], 1.4)
}

/// The distance to a square's edge, its corners round.
fn round_box(px: f32, py: f32, side: f32, r: f32) -> f32 {
    let [x, y] = [px, py].map(|at| (at - side * 0.5).abs() - (side * 0.5 - r));
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - r + 0.4
}

/// The skin's own emblem, or the winged sword drawn `scale` times its size.
fn emblem([w, h]: [f32; 2], scale: f32) -> RgbaImage {
    let own = super::skin_image("emblem.png").and_then(|image| super::shrink(&image, w as u32, h as u32));
    own.unwrap_or_else(|| ssaa_image(w as u32, h as u32, |px, py| logo(px / scale, py / scale, scale)))
}

/// The winged sword, lit gold; `scale` is how large it's drawn, for its edge.
fn logo(px: f32, py: f32, scale: f32) -> [u8; 4] {
    // Pale on the banner's gold; on navy, the gold of the icons.
    let [top, bottom] = if scale < 1.0 { [[0xFF, 0xEC, 0xB0, 0xFF], [0xD0, 0x92, 0x38, 0xFF]] } else { [[0xFF, 0xFA, 0xE4, 0xFF], [0xFF, 0xE0, 0x9C, 0xFF]] };
    let gold = lerp_rgba(top, bottom, py / LOGO[1]);
    part([gold[0], gold[1], gold[2]], 0.5 - sword(px - LOGO[0] * 0.5, py - LOGO[1] * 0.5) * scale)
}

/// Light where many monsters are: a ring, and a haze to its middle.
fn cluster(px: f32, py: f32) -> [u8; 4] {
    let r = (px - 32.0).hypot(py - 32.0);
    let haze = part([0x4C, 0xB8, 0xF8], if r < 29.0 { 0.16 + 0.34 * (r / 29.0).powi(3) } else { 0.5 * (1.0 - (r - 29.0) / 3.0) });
    let ink = over(haze, part([0xC8, 0xF0, 0xFF], 0.95 * (1.5 - (r - 28.0).abs())));
    over(ink, part([0x9C, 0xE0, 0xFF], 0.5 * (0.9 - (r - 22.0).abs())))
}

/// A violet diamond with an amber heart.
fn rare(px: f32, py: f32) -> [u8; 4] {
    let (x, y) = ((px - 16.0).abs(), (py - 16.0).abs());
    let d = (x + y - 10.0) * std::f32::consts::FRAC_1_SQRT_2;
    let glow = part([0xB0, 0x78, 0xFF], 0.6 * (1.0 - d.max(0.0) / 6.0));
    let mut ink = lerp_rgba([0xE0, 0xB8, 0xFF, 0xFF], [0x7C, 0x44, 0xD8, 0xFF], py / 32.0);
    ink = over(ink, part([0xFF, 0xD0, 0x7C], 0.5 - (x + y - 4.0)));
    ink = over(ink, part([0xFF, 0xF0, 0xD0], d + 1.6));
    ink[3] = (255.0 * (0.5 - d).clamp(0.0, 1.0)) as u8;
    over(glow, ink)
}

/// A swirl of blue light.
fn portal(px: f32, py: f32) -> [u8; 4] {
    let (x, y) = (px - 16.0, py - 16.0);
    let r = x.hypot(y);
    let arm = (y.atan2(x) * 2.0 + r * 0.75).sin() * 0.5 + 0.5;
    let fade = ((15.5 - r) / 5.0).clamp(0.0, 1.0);
    let ink = part([0x38, 0x94, 0xF4], (0.35 + 0.65 * arm) * fade);
    let ink = over(ink, part([0xB8, 0xEC, 0xFF], (arm - 0.62) * 2.2 * fade));
    over(ink, part([0xF4, 0xFC, 0xFF], 1.0 - r / 5.0))
}

/// A gold compass rose, faint enough to lie under a map.
fn compass(px: f32, py: f32) -> [u8; 4] {
    let (x, y) = (px - COMPASS * 0.5, py - COMPASS * 0.5);
    let r = x.hypot(y);
    let gold = [0xDD, 0xB4, 0x68];
    let mut ink = part(gold, 0.0);
    for ring in [36.0, 40.0, 24.0] {
        ink = over(ink, part(gold, 0.4 * (1.1 - (r - ring).abs())));
    }
    for (turn, long, wide) in [(0.0f32, 53.0, 6.5), (std::f32::consts::FRAC_PI_4, 32.0, 5.0)] {
        for quarter in 0..4 {
            let (sin, cos) = (turn + quarter as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            let (along, side) = (x * sin - y * cos, x * cos + y * sin);
            let d = poly_sdf(side, along, &[[0.0, long], [wide, wide], [0.0, 0.0], [-wide, wide]]);
            // One half of each point in the light, as on old maps.
            ink = over(ink, part(gold, (0.5 - d).clamp(0.0, 1.0) * if side > 0.0 { 0.55 } else { 0.24 }));
        }
    }
    ink
}

/// The winged sword round (0, 0), 36 wide and 34 tall.
pub(super) fn sword(x: f32, y: f32) -> f32 {
    let blade = poly_sdf(x, y, &[[-1.9, -8.0], [1.9, -8.0], [1.9, 11.0], [0.0, 16.5], [-1.9, 11.0]]);
    let grip = seg_dist(x, y, [0.0, -14.5], [0.0, -9.0]) - 1.1;
    let knob = x.hypot(y + 15.6) - 1.8;
    let guard = seg_dist(x, y, [-5.0, -8.6], [5.0, -8.6]) - 1.2;
    // Each wing: three feathers sweeping up and out.
    let side = x.abs();
    let feathers = [[17.6, -13.0, 5.4], [16.2, -7.0, 8.6], [13.6, -1.4, 11.0]].map(|[tip_x, tip_y, root]| {
        let from = [4.2, root - 8.0];
        poly_sdf(side, y, &[from, [tip_x, tip_y], [tip_x * 0.72, tip_y + 6.6], [4.2, root - 3.6]])
    });
    let wings = feathers.into_iter().fold(f32::MAX, f32::min);
    blade.min(grip).min(knob).min(guard).min(wings)
}

/// The hexagon's corner `n`, from the top clockwise, `r` from its middle.
fn corner(n: usize, r: f32) -> [f32; 2] {
    let (sin, cos) = (n as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
    [sin * r, -cos * r]
}

/// Six numbers as a cut crystal on a web, from the top clockwise, each a share of the most.
pub fn radar(side: u32, shares: [f32; 6]) -> RgbaImage {
    /// How the light falls on the crystal's faces, from the top clockwise.
    const FACES: [f32; 6] = [0.62, 0.34, 0.14, 0.08, 0.26, 0.84];
    let r = side as f32 * 0.5 - 5.0;
    let web: [[[f32; 2]; 6]; 4] = std::array::from_fn(|ring| std::array::from_fn(|n| corner(n, r * (ring + 1) as f32 / 4.0)));
    // A nought still has its corner a little off the middle, so the shape keeps its six.
    let shape: [[f32; 2]; 6] = std::array::from_fn(|n| corner(n, r * shares[n].clamp(0.06, 1.0)));
    ssaa_image(side, side, |px, py| {
        let (x, y) = (px - side as f32 * 0.5, py - side as f32 * 0.5);
        let mut ink = part([0x07, 0x11, 0x22], 0.6 * (0.5 - poly_sdf(x, y, &web[3])).clamp(0.0, 1.0));
        for (ring, points) in web.iter().enumerate() {
            let light = if ring == 3 { 0.8 } else { 0.32 };
            ink = over(ink, part([0x6C, 0x90, 0xBC], light * (1.1 - poly_sdf(x, y, points).abs())));
        }
        for end in web[3] {
            ink = over(ink, part([0x6C, 0x90, 0xBC], 0.4 * (1.0 - seg_dist(x, y, [0.0; 2], end))));
        }
        let d = poly_sdf(x, y, &shape);
        ink = over(ink, part([0x3C, 0xB4, 0xFF], 0.42 * (1.0 - d.max(0.0) / 7.0)));
        let face = (x.atan2(-y) / std::f32::consts::FRAC_PI_3).rem_euclid(6.0) as usize % 6;
        let ice = lerp_rgba([0x18, 0x5C, 0xA8, 0xFF], [0xB4, 0xEE, 0xFF, 0xFF], FACES[face]);
        ink = over(ink, part([ice[0], ice[1], ice[2]], 0.86 * (0.5 - d).clamp(0.0, 1.0)));
        if d < 0.0 {
            for end in shape {
                ink = over(ink, part([0xE4, 0xFA, 0xFF], 0.6 * (1.1 - seg_dist(x, y, [0.0; 2], end))));
            }
        }
        ink = over(ink, part([0xE0, 0xF8, 0xFF], 1.6 - d.abs()));
        // The light on its middle.
        over(ink, part([0xFF, 0xFF, 0xFF], 0.9 * (1.0 - (x.abs().sqrt() + y.abs().sqrt()) / 2.6)))
    })
}

/// A gold ribbon that hangs over the window's top left corner, its end cut aslant.
fn ribbon(px: f32, py: f32) -> [u8; 4] {
    let [w, h] = BOOK_RIBBON;
    let [w, h] = [w - 3.0, h - 6.0];
    let band = [[2.0, 1.0], [w, 1.0], [w - 24.0, h], [2.0, h]];
    let d = poly_sdf(px, py, &band);
    let shade = part([0, 0, 0], 0.45 * (1.0 - poly_sdf(px, py - 3.0, &band).max(0.0) / 4.0));
    let mut ink = lerp_rgba([0xB0, 0x88, 0x46, 0xFF], [0x5E, 0x42, 0x1C, 0xFF], py / h);
    // Brushed: fine lines along it, and the light that falls across it.
    ink = over(ink, part([0xFF, 0xE8, 0xB4], 0.05 * ((py * 5.3).sin() * (py * 2.1 + 0.7).sin() + 1.0)));
    ink = over(ink, part([0xFF, 0xF0, 0xC8], 0.26 * (1.0 - ((px + py * 0.6 - w * 0.62) / 34.0).abs())));
    ink = over(ink, part([0xFF, 0xE8, 0xB0], 0.5 * (1.0 - (d + 4.4).abs())));
    over(shade, rimmed(d, ink, [0xFA, 0xDC, 0x98], 1.5))
}

/// A point of ice light, under the open tab.
fn spark(px: f32, py: f32) -> [u8; 4] {
    let far = (px - 8.0).hypot(py - 8.0);
    over(part([0x4C, 0xC8, 0xFF], 0.75 * (1.0 - far / 8.0)), part([0xD8, 0xF8, 0xFF], 3.4 - far))
}

/// A slot in a piece of gear: a card in it, an empty one, and an enchant.
fn pip(px: f32, py: f32, kind: usize) -> [u8; 4] {
    let (x, y) = ((px - 4.5).abs(), (py - 4.5).abs());
    // A card stands upright; an enchant is a cut stone.
    let d = if kind == 2 { (x + y - 4.2) * std::f32::consts::FRAC_1_SQRT_2 } else { (x - 2.9).max(y - 4.0) };
    let (fill, rim) = [([0x5C, 0xD4, 0xFA], [0xD0, 0xF6, 0xFF]), ([0x0A, 0x14, 0x26], [0x7C, 0x9C, 0xC4]), ([0xF0, 0xC0, 0x5C], [0xFF, 0xEC, 0xC0])][kind];
    rimmed(d, solid(fill), rim, 0.9)
}

/// The tag in a slot's corner, of one of the `METALS`: its top left cut as the slot is, its lower right slanted.
fn tag(px: f32, py: f32, [light, dark]: [[u8; 3]; 2]) -> [u8; 4] {
    let [w, h] = BOOK_TAG;
    let slant = (px + py - (w + h - 8.0)) * std::f32::consts::FRAC_1_SQRT_2;
    let d = cut_box_sdf(px, py, w + 12.0, h + 12.0, 5.0).max(px - w + 0.5).max(py - h + 0.5).max(slant);
    rimmed(d, lerp_rgba(solid(dark), solid(dark.map(|channel| channel / 2)), py / h), light, 1.0)
}

/// A medallion on the seal: a night sky in a gold setting, its studs up, down and to the sides. The best one is lit.
fn node(px: f32, py: f32, best: bool) -> [u8; 4] {
    let half = BOOK_NODE * 0.5;
    let (x, y) = (px - half, py - half);
    let far = x.hypot(y);
    let d = far - 27.0;
    let mut under = part([0, 0, 0], 0.5 * (1.0 - (x.hypot(y - 2.0) - 27.0).max(0.0) / 5.0));
    if best {
        under = over(under, part([0xFF, 0xC8, 0x5C], 0.75 * (1.0 - d.max(0.0) / 6.0)));
    }
    let sky = lerp_rgba([0x46, 0x7C, 0xB8, 0xFF], [0x0C, 0x1A, 0x34, 0xFF], (x.hypot(y - 9.0) / 30.0).clamp(0.0, 1.0));
    let ink = over(sky, part([0xFF, 0xF0, 0xC0], if best { 0.55 } else { 0.25 } * (1.0 - (d + 4.0).abs())));
    let gold = if best { [0xFF, 0xDC, 0x84] } else { [0xB8, 0x96, 0x5C] };
    let mut whole = over(under, rimmed(d, ink, gold, if best { 2.6 } else { 2.0 }));
    for [cx, cy] in [[0.0, -27.0], [0.0, 27.0], [-27.0, 0.0], [27.0, 0.0]] {
        let stud = (x - cx).abs() + (y - cy).abs() - 3.6;
        whole = over(whole, part([0x3A, 0x28, 0x10], 0.9 * (1.0 - stud)));
        whole = over(whole, part(gold, 0.2 - stud));
    }
    whole
}

/// The disc a monster's picture stands on; one not fought yet is a dark shape.
fn disc(px: f32, py: f32, fought: bool) -> [u8; 4] {
    let (x, y) = (px - 32.0, py - 32.0);
    let d = x.hypot(y) - 31.0;
    let far = (x.hypot(y + 6.0) / 34.0).clamp(0.0, 1.0);
    let mut ink = if fought {
        lerp_rgba([0x3A, 0x5C, 0x90, 0xFF], [0x0E, 0x1C, 0x34, 0xFF], far)
    } else {
        lerp_rgba([0x18, 0x26, 0x3E, 0xFF], [0x0A, 0x14, 0x26, 0xFF], far)
    };
    if !fought {
        let horns = poly_sdf(px, py, &[[16.0, 12.0], [25.0, 21.0], [39.0, 21.0], [48.0, 12.0], [46.0, 30.0], [18.0, 30.0]]);
        let body = (x.hypot((y - 2.0) * 1.05) - 15.0).min(poly_sdf(px, py, &[[17.0, 40.0], [47.0, 40.0], [56.0, 58.0], [8.0, 58.0]]));
        ink = over(ink, part([0x05, 0x0B, 0x16], 0.75 * (0.5 - horns.min(body))));
    }
    rimmed(d, ink, if fought { [0xDD, 0xB4, 0x68] } else { [0x4C, 0x62, 0x84] }, 1.5)
}
