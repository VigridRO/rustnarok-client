//! The Pet Info window's pictures, drawn here: the portrait's frame, the paw for a pet without a picture, the bar.

use super::{HD, RgbaImage, Texture, lerp_rgba, over, poly_sdf, rounded_box_sdf, seg_dist, ssaa_image};
use crate::render::Gpu;

/// The portrait's frame, the picture in it, the paw, and the intimacy bar with one of its ends.
pub const PET_FRAME: [f32; 2] = [118.0, 190.0];
pub const PET_PAW: [f32; 2] = [84.0, 80.0];
pub const PET_BAR: [f32; 2] = [226.0, 13.0];
const BAR_END: f32 = 6.0;
/// How far the bar's fill keeps from its rim.
const BAR_INSET: f32 = 3.0;

pub struct PetArt {
    /// The portrait's ground: navy for the paw, white as the paper pets are drawn on for a picture.
    pub frame: Texture,
    pub paper: Texture,
    /// The light blue round a picture, drawn over it so its paper has no edge.
    pub shade: Texture,
    pub paw: Texture,
    /// The bullets before the rows' labels (gold) and the commands (grey).
    pub bullets: [Texture; 2],
    track: Texture,
    /// Left end, middle, right end.
    fill: [Texture; 3],
}

impl PetArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let [bar_w, bar_h] = PET_BAR;
        let track = ssaa_image(bar_w as u32, bar_h as u32, |px, py| {
            let d = pointed(px, py, PET_BAR);
            if d > 0.0 {
                [0; 4]
            } else if d > -1.2 {
                lerp_rgba([0xF2, 0xD0, 0x88, 0xFF], [0xA0, 0x78, 0x38, 0xFF], py / bar_h)
            } else {
                [0x06, 0x0D, 0x1A, 0xF0]
            }
        });
        let high = bar_h - BAR_INSET * 2.0;
        let shade = move |py: f32| lerp_rgba([0x86, 0xE4, 0xFF, 0xFF], [0x22, 0x72, 0xD0, 0xFF], py / high);
        let end = |right: bool| {
            tex(ssaa_image(BAR_END as u32, high as u32, move |px, py| {
                let along = if right { BAR_END - px } else { px };
                if along / BAR_END >= (py / high * 2.0 - 1.0).abs() { shade(py) } else { [0; 4] }
            }))
        };
        Self {
            frame: tex(ssaa_image(PET_FRAME[0] as u32, PET_FRAME[1] as u32, |px, py| portrait(px, py, false))),
            paper: tex(ssaa_image(PET_FRAME[0] as u32, PET_FRAME[1] as u32, |px, py| portrait(px, py, true))),
            shade: tex(ssaa_image(PET_FRAME[0] as u32, PET_FRAME[1] as u32, edge_shade)),
            paw: tex(ssaa_image(PET_PAW[0] as u32, PET_PAW[1] as u32, paw)),
            bullets: [[0xF2, 0xCC, 0x7E], [0x8E, 0xA2, 0xBE]].map(|[r, g, b]: [u8; 3]| {
                tex(ssaa_image(5, 5, move |px, py| [r, g, b, (255.0 * (2.7 - (px - 2.5).hypot(py - 2.5)).clamp(0.0, 1.0)).round() as u8]))
            }),
            track: tex(track),
            fill: [end(false), tex(ssaa_image(4, high as u32, move |_, py| shade(py))), end(true)],
        }
    }

    /// The bar at `corner`, `value` of 100 full.
    pub fn draw_bar<'a>(&'a self, layer: &mut crate::Layer<'a>, [x, y]: [f32; 2], value: u32) {
        layer.sprites.push((&self.track, [x, y], PET_BAR));
        let width = fill_width(value);
        if width <= 0.0 {
            return;
        }
        let [left, middle, right] = &self.fill;
        let (x, y, high) = (x + BAR_INSET + 1.0, y + BAR_INSET, PET_BAR[1] - BAR_INSET * 2.0);
        layer.sprites.push((left, [x, y], [BAR_END, high]));
        layer.sprites.push((middle, [x + BAR_END, y], [width - BAR_END * 2.0, high]));
        layer.sprites.push((right, [x + width - BAR_END, y], [BAR_END, high]));
    }
}

/// How wide the bar's fill is, both ends with it: none at 0, the whole inside at 100.
fn fill_width(value: u32) -> f32 {
    let most = PET_BAR[0] - (BAR_INSET + 1.0) * 2.0;
    if value == 0 { 0.0 } else { (most * value.min(100) as f32 / 100.0).round().max(BAR_END * 2.0) }
}

/// The distance to a bar with pointed ends.
fn pointed(px: f32, py: f32, [w, h]: [f32; 2]) -> f32 {
    let (middle, end) = (h * 0.5, h * 0.5);
    poly_sdf(px, py, &[[0.3, middle], [end, 0.3], [w - end, 0.3], [w - 0.3, middle], [w - end, h - 0.3], [end, h - 0.3]])
}

/// The distance to the portrait's frame, whose corners are cut round inwards.
fn frame_distance(px: f32, py: f32) -> f32 {
    let [w, h] = PET_FRAME;
    let edge = (px - w * 0.5).abs().max(0.0) - (w * 0.5 - 1.0);
    let ends = (py - h * 0.5).abs() - (h * 0.5 - 1.0);
    // From the nearest corner.
    let corner = px.min(w - px).hypot(py.min(h - py));
    edge.max(ends).max(9.0 - corner)
}

/// How far the frame's rim and the dark line inside it reach.
const RIM: f32 = 3.4;

/// The shade over a picture: none in the middle, light blue at the rim.
fn edge_shade(px: f32, py: f32) -> [u8; 4] {
    let near = (1.0 + (frame_distance(px, py) + RIM) / 22.0).clamp(0.0, 1.0);
    let alpha = if frame_distance(px, py) > -RIM { 0.0 } else { 150.0 * near * near };
    [0xA6, 0xC4, 0xE6, alpha.round() as u8]
}

/// The portrait's ground in its gold rim, a thin line inside it; `paper` for the white one.
fn portrait(px: f32, py: f32, paper: bool) -> [u8; 4] {
    let [w, h] = PET_FRAME;
    let d = frame_distance(px, py);
    if d > 0.0 {
        return [0; 4];
    }
    let gold = lerp_rgba([0xF4, 0xD6, 0x94, 0xFF], [0x9C, 0x74, 0x36, 0xFF], py / h);
    if d > -1.6 {
        return gold;
    }
    if paper {
        return if d > -RIM { [0x0C, 0x18, 0x2A, 0xFF] } else { [0xFF; 4] };
    }
    // Light in the middle, dark towards the edges.
    let far = ((px - w * 0.5) / (w * 0.62)).hypot((py - h * 0.46) / (h * 0.55)).min(1.0);
    let ground = lerp_rgba([0x24, 0x46, 0x68, 0xFF], [0x08, 0x12, 0x22, 0xFF], far * far * (3.0 - 2.0 * far));
    if d > -RIM {
        over(ground, [0x04, 0x09, 0x14, 0xC0])
    } else if d > -4.4 {
        over(ground, [0x7E, 0xA8, 0xD4, 0x90])
    } else {
        ground
    }
}

/// A paw print, `d` below 0 inside.
fn paw_distance(px: f32, py: f32) -> f32 {
    // A toe: a capsule leaning out from the middle.
    let toe = |a: [f32; 2], b: [f32; 2], r: f32| seg_dist(px, py, a, b) - r;
    let toes = toe([17.0, 32.0], [19.5, 38.0], 6.0).min(toe([32.0, 17.5], [33.0, 25.5], 6.6)).min(toe([52.0, 17.5], [51.0, 25.5], 6.6)).min(toe(
        [67.0, 32.0],
        [64.5, 38.0],
        6.0,
    ));
    let smooth = |a: f32, b: f32, k: f32| {
        let near = (k - (a - b).abs()).max(0.0) / k;
        a.min(b) - near * near * k * 0.25
    };
    let round = |x: f32, y: f32, r: f32| (px - x).hypot(py - y) - r;
    let pad = smooth(smooth(round(42.0, 47.0, 10.0), round(32.0, 58.0, 8.4), 8.0), round(52.0, 58.0, 8.4), 8.0);
    toes.min(smooth(pad, rounded_box_sdf(px - 31.0, py - 50.0, 22.0, 13.0, [5.0; 4]), 4.0))
}

fn paw(px: f32, py: f32) -> [u8; 4] {
    let d = paw_distance(px, py);
    if d > 0.0 {
        let glow = (1.0 - d / 11.0).clamp(0.0, 1.0);
        return [0x3C, 0xC8, 0xE6, (120.0 * glow * glow).round() as u8];
    }
    if d > -1.5 {
        return lerp_rgba([0xF6, 0xDA, 0x9A, 0xFF], [0xB4, 0x88, 0x42, 0xFF], py / PET_PAW[1]);
    }
    let fill = lerp_rgba([0x7C, 0xE6, 0xF2, 0xFF], [0x1E, 0x86, 0xA6, 0xFF], py / PET_PAW[1]);
    if d > -2.7 { over(fill, [0x06, 0x2A, 0x3C, 0x90]) } else { fill }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_fills_from_nothing_to_its_inside() {
        assert_eq!([0, 1, 100, 200].map(fill_width), [0.0, 12.0, 218.0, 218.0]);
    }
}
