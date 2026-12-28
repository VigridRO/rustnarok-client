//! The World Atlas's pictures, drawn here: the round pins, the light round the chosen one, the cards' rims, and the
//! world pictures of the data made ready for it (their boxes' lines taken out).

use super::{HD, NineSlice, RgbaImage, Texture, cut_box_sdf, lerp_rgba, over, poly_sdf, seg_dist, slice_nine, ssaa_image};
use crate::render::Gpu;
use image::Rgba;

/// A pin's side and a small one's, their light included, and the ring's round the chosen one.
pub const ATLAS_PIN: f32 = 36.0;
pub const ATLAS_DOT: f32 = 20.0;
pub const ATLAS_RING: f32 = 64.0;
/// A field's dot, its dark rim included.
pub const ATLAS_BEAD: f32 = 10.0;
/// The side of a dash or an arrow of a line across a world, and the turns it's drawn at: sprites don't turn.
pub const WAY_MARK: f32 = 14.0;
pub const WAY_TURNS: u32 = 24;
/// How far a card's corners are cut.
const CUT: f32 = 10.0;

pub struct AtlasArt {
    /// Town, field and dungeon.
    pub pins: [Texture; 3],
    pub dots: [Texture; 3],
    pub bead: Texture,
    /// The dark ground of a name.
    pub tag: NineSlice,
    /// The ring at the steps of its pulse, faintest last.
    pub rings: [Texture; 6],
    /// A card's rim, and the chosen one's: nothing inside them.
    pub rims: [NineSlice; 2],
    /// A step of the navigation's route and one of the ways that are always there, the arrows down and up, and a Poring.
    pub step: Texture,
    pub ship: Texture,
    pub down: Texture,
    pub up: Texture,
    pub poring: Texture,
    /// The minimap's toggles that are on: gold, blue and green.
    pub tints: [NineSlice; 3],
    /// The minimap's marks are shown.
    pub eye: Texture,
}

impl AtlasArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let pins = |side: f32, small: bool| std::array::from_fn(|kind| tex(ssaa_image(side as u32, side as u32, |x, y| pin(x, y, side, kind, small))));
        Self {
            pins: pins(ATLAS_PIN, false),
            dots: pins(ATLAS_DOT, true),
            bead: tex(ssaa_image(ATLAS_BEAD as u32, ATLAS_BEAD as u32, |x, y| {
                let far = (x - ATLAS_BEAD * 0.5).hypot(y - ATLAS_BEAD * 0.5);
                let light = ink([0xC4, 0xFF, 0xDC], 0.8 * (1.6 - (x - 4.3).hypot(y - 4.1)));
                over(over(ink([0x03, 0x12, 0x10], 0.85 * (4.5 - far)), ink([0x3C, 0xC0, 0x7C], 3.3 - far)), light)
            })),
            tag: NineSlice {
                cap: 8.0,
                parts: slice_nine(
                    gpu,
                    &ssaa_image(24, 24, |x, y| {
                        let far = |at: f32| ((at - 12.0).abs() - 5.0).max(0.0);
                        let d = far(x).hypot(far(y)) - 6.6;
                        over(ink([0x05, 0x0E, 0x1C], 0.66 * (0.5 - d).clamp(0.0, 1.0)), ink([0x8C, 0xA8, 0xC8], 0.22 * (1.0 - (d + 0.4).abs())))
                    }),
                    8,
                ),
            },
            rings: std::array::from_fn(|step| tex(ssaa_image(ATLAS_RING as u32, ATLAS_RING as u32, |x, y| ring(x, y, 1.0 - step as f32 / 6.0)))),
            rims: [false, true].map(|chosen| NineSlice { cap: 16.0, parts: slice_nine(gpu, &ssaa_image(48, 48, |x, y| rim(x, y, chosen)), 16) }),
            step: tex(ssaa_image(8, 8, |x, y| {
                let far = (x - 4.0).hypot(y - 4.0);
                over(ink([0x06, 0x12, 0x24], 0.7 * (3.9 - far)), ink([0x8C, 0xE4, 0xFF], 2.8 - far))
            })),
            ship: tex(ssaa_image(8, 8, |x, y| {
                let far = (x - 4.0).hypot(y - 4.0);
                over(ink([0x06, 0x12, 0x24], 0.55 * (3.2 - far)), ink([0xF2, 0xDC, 0x9C], 2.1 - far))
            })),
            down: tex(ssaa_image(10, 10, arrow)),
            up: tex(ssaa_image(10, 10, |x, y| arrow(x, 10.0 - y))),
            poring: tex(ssaa_image(18, 18, poring)),
            tints: [([0xF0, 0xC4, 0x68], [0x5C, 0x44, 0x1A]), ([0x6C, 0xC4, 0xFA], [0x16, 0x40, 0x68]), ([0x68, 0xE0, 0x9C], [0x14, 0x4C, 0x34])].map(
                |(rim, ground)| {
                    let plate = ssaa_image(40, 40, |x, y| {
                        let far = |at: f32| ((at - 20.0).abs() - 11.0).max(0.0);
                        let d = far(x).hypot(far(y)) - 8.6;
                        let fill = over([0x0A, 0x16, 0x2A, 0xFF], ink(ground, 1.0 - y / 60.0));
                        let mut out = over(fill, ink(rim, d + 1.7));
                        out[3] = (f32::from(out[3]) * (0.5 - d).clamp(0.0, 1.0)) as u8;
                        out
                    });
                    NineSlice { cap: 12.0, parts: slice_nine(gpu, &plate, 12) }
                },
            ),
            eye: tex(ssaa_image(16, 16, |x, y| {
                // Two arcs that meet at the corners, and the pupil.
                let lid = (x - 8.0).hypot((y - 8.0).abs() + 4.6) - 8.6;
                over(ink([0xD8, 0xEC, 0xFF], 1.1 - lid.abs()), ink([0xD8, 0xEC, 0xFF], 2.7 - (x - 8.0).hypot(y - 8.0)))
            })),
        }
    }
}

fn ink([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

/// A round badge in a rim of its metal, its light around it: a gold one with a castle, a green one with a tree, a red
/// one with crossed swords.
fn pin(px: f32, py: f32, side: f32, kind: usize, small: bool) -> [u8; 4] {
    // Rim light and dark, ground light and dark, the light around.
    const METALS: [[[u8; 3]; 5]; 3] = [
        [[0xFF, 0xEC, 0xB4], [0xB0, 0x7C, 0x30], [0x8C, 0x62, 0x24], [0x3C, 0x26, 0x0C], [0xFF, 0xCC, 0x60]],
        [[0xC8, 0xFF, 0xD8], [0x2C, 0x94, 0x58], [0x1E, 0x7C, 0x48], [0x08, 0x34, 0x20], [0x48, 0xF0, 0x90]],
        [[0xFF, 0xD0, 0xC4], [0xBC, 0x40, 0x3C], [0x9C, 0x2C, 0x30], [0x40, 0x0C, 0x14], [0xFF, 0x68, 0x58]],
    ];
    let [light, dark, near, deep, glow] = METALS[kind];
    let solid = |[r, g, b]: [u8; 3]| [r, g, b, 0xFF];
    let middle = side * 0.5;
    let r = if small { middle - 3.0 } else { middle - 5.0 };
    let (x, y) = (px - middle, py - middle);
    let far = x.hypot(y);
    let down = (y / r * 0.5 + 0.5).clamp(0.0, 1.0);
    let halo = ink(glow, 0.55 * (1.0 - (far - r) / (middle - r)).clamp(0.0, 1.0).powi(2));
    let shade = ink([0x02, 0x08, 0x14], 0.55 * (1.0 - ((px - middle).hypot(py - middle - 1.6) - r).max(0.0) / 2.6));
    let mut out = over(halo, shade);
    let wide = if small { 1.4 } else { 2.0 };
    out = over(out, cut(lerp_rgba(solid(light), solid(dark), down), r - far + 0.5));
    out = over(out, cut(lerp_rgba(solid(near), solid(deep), down), r - wide - far + 0.5));
    // A thin line of light inside the rim, brighter above.
    out = over(out, ink(light, 0.5 * (1.0 - down) * (1.0 - (far - r + wide + 1.2).abs())));
    let unit = if small { 5.4 } else { 9.0 };
    let amount = 0.5 - glyph(x / unit, y / unit, kind, small) * unit;
    out = over(out, ink([0x04, 0x0A, 0x14], 0.5 * (amount + 0.8).min(1.0)));
    over(out, ink([0xFF, 0xF8, 0xE6], amount))
}

/// A dash (`head`: an arrow's head) of a line across a world, turned `turn` of `WAY_TURNS`: soft gold, or a ship's icy
/// blue.
pub fn way_mark(turn: u32, head: bool, sea: bool) -> RgbaImage {
    let (sin, cos) = (turn as f32 * std::f32::consts::TAU / WAY_TURNS as f32).sin_cos();
    let color = if sea { [0x9C, 0xDC, 0xFF] } else { [0xF4, 0xDA, 0x94] };
    ssaa_image(WAY_MARK as u32, WAY_MARK as u32, |px, py| {
        let (dx, dy) = (px - WAY_MARK * 0.5, py - WAY_MARK * 0.5);
        let (x, y) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let far = if head { poly_sdf(x, y, &[[4.6, 0.0], [-3.2, -3.4], [-1.6, 0.0], [-3.2, 3.4]]) } else { seg_dist(x, y, [-2.4, 0.0], [2.4, 0.0]) - 0.7 };
        over(ink([0x04, 0x0C, 0x1A], 0.45 * (1.6 - far)), ink(color, 0.85 * (0.5 - far).clamp(0.0, 1.0)))
    })
}

fn arrow(x: f32, y: f32) -> [u8; 4] {
    let far = seg_dist(x, y, [2.0, 3.6], [5.0, 6.6]).min(seg_dist(x, y, [8.0, 3.6], [5.0, 6.6]));
    ink([0xD8, 0xEC, 0xFF], 1.3 - far)
}

fn cut([r, g, b, _]: [u8; 4], amount: f32) -> [u8; 4] {
    ink([r, g, b], amount)
}

/// The distance to a pin's sign, which is about 1 from its middle to its edge.
fn glyph(x: f32, y: f32, kind: usize, small: bool) -> f32 {
    let block = |cx: f32, cy: f32, w: f32, h: f32| ((x - cx).abs() - w).max((y - cy).abs() - h);
    match kind {
        0 => {
            // A keep between two towers, a gate cut out of it.
            let towers = block(-0.66, 0.16, 0.24, 0.64).min(block(0.66, 0.16, 0.24, 0.64));
            let roofs = poly_sdf(x, y, &[[-1.0, -0.44], [-0.66, -0.98], [-0.32, -0.44]]).min(poly_sdf(x, y, &[[0.32, -0.44], [0.66, -0.98], [1.0, -0.44]]));
            let keep = block(0.0, 0.32, 0.5, 0.48).min(block(0.0, -0.24, 0.13, 0.12));
            let gate = block(0.0, 0.6, 0.17, 0.24).min((x.hypot(y - 0.36)) - 0.17);
            towers.min(roofs).min(keep).max(-gate)
        }
        1 => {
            let crown = (x.hypot(y + 0.42) - 0.5).min((x + 0.4).hypot(y + 0.02) - 0.4).min((x - 0.4).hypot(y + 0.02) - 0.4);
            crown.min(block(0.0, 0.62, 0.13, 0.36))
        }
        _ => {
            let sword = |x: f32, y: f32| {
                let blade = seg_dist(x, y, [-0.8, -0.86], [0.4, 0.34]) - if small { 0.15 } else { 0.115 };
                let guard = seg_dist(x, y, [0.1, 0.62], [0.68, 0.04]) - 0.09;
                let grip = seg_dist(x, y, [0.4, 0.34], [0.82, 0.76]) - 0.11;
                blade.min(guard).min(grip)
            };
            sword(x, y).min(sword(-x, y))
        }
    }
}

fn ring(px: f32, py: f32, strength: f32) -> [u8; 4] {
    let far = (px - ATLAS_RING * 0.5).hypot(py - ATLAS_RING * 0.5);
    let haze = ink([0x3C, 0xC0, 0xFF], strength * 0.5 * (1.0 - (far - 25.0).abs() / 6.0));
    over(haze, ink([0xD0, 0xF6, 0xFF], strength * (1.6 - (far - 25.0).abs())))
}

/// A cut-corner rim: antique gold over a dark line, or thin gold inside ice light.
fn rim(px: f32, py: f32, chosen: bool) -> [u8; 4] {
    let d = cut_box_sdf(px, py, 48.0, 48.0, CUT);
    let line = |at: f32, wide: f32| (wide - (d + at).abs()).clamp(0.0, 1.0);
    if chosen {
        let light = ink([0x3C, 0xC0, 0xFF], 0.55 * (1.0 + (d + 1.0) / 9.0) * f32::from(d < 0.5));
        return over(over(light, ink([0x9C, 0xEA, 0xFF], line(1.2, 1.7))), ink([0xF4, 0xCC, 0x7C], line(3.6, 1.0)));
    }
    over(ink([0x04, 0x0A, 0x16], 0.8 * line(2.4, 1.6)), ink([0xB4, 0x90, 0x50], line(0.9, 1.3)))
}

fn poring(px: f32, py: f32) -> [u8; 4] {
    let (x, y) = (px - 9.0, py - 10.4);
    // A drop: round below, a small tip above.
    let body = (x / 7.4).hypot(y / 6.2) - 1.0;
    let tip = poly_sdf(px, py, &[[7.0, 5.4], [9.6, 1.6], [11.4, 5.6]]) / 6.0;
    let mut out = ink([0xFF, 0x8C, 0x9C], 0.5 - body.min(tip) * 6.0);
    out[1] = out[1].saturating_sub((y.max(0.0) * 7.0) as u8);
    let shape = f32::from(out[3]) / 255.0;
    out = over(out, ink([0xFF, 0xE4, 0xE8], shape * 0.8 * (1.6 - (x + 3.2).hypot(y + 2.8))));
    for eye in [-2.5, 2.5] {
        out = over(out, ink([0x30, 0x10, 0x18], 1.5 - (x - eye).hypot((y - 0.4) * 0.8)));
    }
    over(out, ink([0x7C, 0x20, 0x34], 0.9 - seg_dist(x, y, [-1.0, 2.7], [1.0, 2.7])))
}

/// Where a world's picture has its pictures: the spans across and down between the bands of its frame's colour. One
/// each way for a whole world, two for a page of four islands.
pub fn spans(image: &RgbaImage) -> [Vec<[u32; 2]>; 2] {
    let (w, h) = image.dimensions();
    if w < 32 || h < 32 {
        return [vec![[0, w]], vec![[0, h]]];
    }
    let frame = image.get_pixel(1, 1).0;
    let framed = |x: u32, y: u32| image.get_pixel(x, y).0.iter().zip(frame).take(3).all(|(&a, b)| a.abs_diff(b) < 16);
    let runs = |side: u32, band: &dyn Fn(u32) -> bool| {
        let mut found: Vec<[u32; 2]> = Vec::new();
        for at in (0..side).filter(|&at| !band(at)) {
            match found.last_mut() {
                // A band is 5 wide at least; less is part of a picture.
                Some(last) if at < last[1] + 5 => last[1] = at + 1,
                _ => found.push([at, at + 1]),
            }
        }
        found.retain(|[from, to]| to - from >= side / 8);
        if found.is_empty() { vec![[0, side]] } else { found }
    };
    [runs(w, &|x| (0..h).step_by(5).all(|y| framed(x, y))), runs(h, &|y| (0..w).step_by(5).all(|x| framed(x, y)))]
}

/// Takes out the bright lines the data's pictures have along `boxes` (left, top, right, bottom): each is filled from
/// what's beside it.
pub fn erase_boxes(image: &mut RgbaImage, boxes: &[[f32; 4]]) {
    for &[left, top, right, bottom] in boxes {
        for at in [left, right] {
            erase_line(image, true, at, [top, bottom]);
        }
    }
    for &[left, top, right, bottom] in boxes {
        for at in [top, bottom] {
            erase_line(image, false, at, [left, right]);
        }
    }
}

fn erase_line(image: &mut RgbaImage, upright: bool, at: f32, [from, to]: [f32; 2]) {
    // How far from the box's edge a line may be, and the pixels beside it that say how bright the ground is.
    const NEAR: i32 = 5;
    const FAR: i32 = 9;
    let (w, h) = (image.width() as i32, image.height() as i32);
    let (across, along) = if upright { (w, h) } else { (h, w) };
    let at = at.round() as i32;
    let (from, to) = ((from as i32 - 3).max(0), (to as i32 + 4).min(along));
    if at < FAR || at + FAR >= across || to - from < 8 {
        return;
    }
    let place = |off: i32, step: i32| if upright { ((at + off) as u32, step as u32) } else { (step as u32, (at + off) as u32) };
    let light = |off: i32| {
        let sum: u32 = (from..to).map(|step| place(off, step)).map(|(x, y)| image.get_pixel(x, y).0).map(|[r, g, ..]| u32::from(r) + u32::from(g)).sum();
        sum as f32 / (2 * (to - from)) as f32
    };
    let side = |sign: i32| (NEAR + 1..=FAR).map(|off| light(sign * off)).sum::<f32>() / (FAR - NEAR) as f32;
    let (before, after) = (side(-1), side(1));
    let over: Vec<f32> = (-NEAR..=NEAR).map(|off| light(off) - (before + (after - before) * (off + FAR) as f32 / (2 * FAR) as f32)).collect();
    let (peak, &most) = over.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    if most < 7.0 {
        return;
    }
    let (mut first, mut last) = (peak, peak);
    while first > 0 && over[first - 1] > most * 0.22 {
        first -= 1;
    }
    while last + 1 < over.len() && over[last + 1] > most * 0.22 {
        last += 1;
    }
    let (first, last) = (first as i32 - NEAR - 1, last as i32 - NEAR + 1);
    for step in from..to {
        let [a, b] = [first - 1, last + 1].map(|off| place(off, step)).map(|(x, y)| image.get_pixel(x, y).0);
        for off in first..=last {
            let (x, y) = place(off, step);
            image.put_pixel(x, y, Rgba(lerp_rgba(a, b, (off - first + 1) as f32 / (last - first + 2) as f32)));
        }
    }
}

/// A map's overview in the skin's night: dimmed and a little greyer, its flat blue water turned to deep teal.
pub fn night_map(image: &RgbaImage) -> RgbaImage {
    let mut out = image.clone();
    for pixel in out.pixels_mut() {
        let [r, g, b, _] = pixel.0.map(f32::from);
        let grey = 0.3 * r + 0.59 * g + 0.11 * b;
        // Only blue itself: a pink or grey pixel has as much red.
        let water = (b - r.max(g)).max(0.0) / 255.0;
        let toned = |channel: f32, tint: f32, floor: f32| ((channel * 0.84 + grey * 0.16) * tint + floor).clamp(0.0, 255.0) as u8;
        pixel.0 = [toned(r, 0.70, 5.0), toned(g, 0.72, 9.0 + 78.0 * water), toned(b, 0.76, 17.0 - 40.0 * water), pixel[3]];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_four_has_two_spans_each_way() {
        let framed = |x: u32| x < 10 || (95..105).contains(&x) || x >= 190;
        let page = RgbaImage::from_fn(200, 200, |x, y| if framed(x) || framed(y) { Rgba([0, 33, 56, 255]) } else { Rgba([90, 160, 60, 255]) });
        assert_eq!(spans(&page), [vec![[10, 95], [105, 190]], vec![[10, 95], [105, 190]]]);
        let whole = RgbaImage::from_fn(200, 100, |x, y| Rgba([(x + y) as u8, 100, 50, 255]));
        assert_eq!(spans(&whole), [vec![[0, 200]], vec![[0, 100]]]);
    }

    #[test]
    fn a_boxs_line_goes_and_the_rest_stays() {
        let ground = |x: u32, y: u32| Rgba([40 + (x / 4) as u8, 60 + (y / 4) as u8, 30, 255]);
        let mut image = RgbaImage::from_fn(120, 120, |x, y| {
            let on = |at: u32| (29..32).contains(&at) || (79..82).contains(&at);
            let within = |at: u32| (29..82).contains(&at);
            if (on(x) && within(y)) || (on(y) && within(x)) { Rgba([255, 255, 80, 255]) } else { ground(x, y) }
        });
        erase_boxes(&mut image, &[[30.0, 30.0, 80.0, 80.0]]);
        for (x, y, pixel) in image.enumerate_pixels() {
            let clean = ground(x, y);
            assert!(pixel.0.iter().zip(clean.0).all(|(&a, b)| a.abs_diff(b) < 8), "{x},{y}: {pixel:?}");
        }
        // A picture without lines is left as it is.
        let plain = RgbaImage::from_fn(120, 120, ground);
        let mut same = plain.clone();
        erase_boxes(&mut same, &[[30.0, 30.0, 80.0, 80.0]]);
        assert!(same == plain);
    }
}
