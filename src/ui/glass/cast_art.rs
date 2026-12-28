//! The Glass look's cast bar: a slim obsidian-navy bar with cut-off ends in a thin gold trim, its fill in the skill's element
//! turning to gold in the lock, and a small gold shield beside the casts no hit cuts off.

use image::{Rgba, RgbaImage};

use crate::cast_fx::{CUT, GOLD, PALE_GOLD, TINTS};
use crate::render::{Gpu, Texture};

/// The bar with its trim, and where its fill lies in it.
pub const SIZE: [f32; 2] = [76.0, 9.0];
const FILL: [f32; 4] = [4.0, 2.0, 68.0, 5.0];
const BADGE: [f32; 2] = [9.0, 11.0];
/// The steps a fill's colour goes to gold in.
const STEPS: usize = 6;

const NAVY: [u8; 3] = [0x0B, 0x12, 0x22];
const TRIM: [[u8; 3]; 3] = [[0xF3, 0xD9, 0x8E], [0xC4, 0x99, 0x4C], [0x8A, 0x66, 0x30]];
/// The shield: `g` its gold edge, `n` navy, `w` its bright middle.
const SHIELD: [&str; 11] =
    ["    g    ", "  ggngg  ", "ggnnnnngg", "gnnnwnnng", "gnnwwwnng", "gnnnwnnng", "gnnnwnnng", " gnnwnng ", " gnnnnng ", "  ggngg  ", "    g    "];

pub struct CastBar {
    frame: Texture,
    badge: Texture,
    /// By element and by how far toward gold; and a cut-off cast's.
    fills: Vec<[Texture; STEPS]>,
    cut: Texture,
    /// The bright edge the fill grows by.
    head: Texture,
}

/// What a cast's bar shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub element: u32,
    pub done: f32,
    pub gold: f32,
    pub cut: bool,
    pub steady: bool,
}

fn opaque([red, green, blue]: [u8; 3]) -> Rgba<u8> {
    Rgba([red, green, blue, 255])
}

fn mix(from: [u8; 3], to: [u8; 3], share: f32) -> [u8; 3] {
    std::array::from_fn(|channel| (f32::from(from[channel]) + (f32::from(to[channel]) - f32::from(from[channel])) * share).round() as u8)
}

/// The trim and the navy inside it: a row is a pixel shorter at each end for every row it's away from the middle one.
fn frame() -> RgbaImage {
    let [width, height] = SIZE.map(|side| side as u32);
    RgbaImage::from_fn(width, height, |x, y| {
        let cut = y.abs_diff(height / 2);
        let (left, right) = (cut, width - 1 - cut);
        if x < left || x > right {
            return Rgba([0; 4]);
        }
        if y == 0 || y == height - 1 || x == left || x == right {
            return opaque(TRIM[usize::from(y >= height / 2) + usize::from(y == height - 1)]);
        }
        opaque(if y == 1 { mix(NAVY, [0; 3], 0.5) } else { NAVY })
    })
}

/// A fill a pixel wide: lit from above.
fn fill(color: [u8; 3]) -> RgbaImage {
    let white = [255; 3];
    let rows = [mix(color, white, 0.45), mix(color, white, 0.15), color, mix(color, [0; 3], 0.15), mix(color, [0; 3], 0.4)];
    RgbaImage::from_fn(1, rows.len() as u32, |_, y| opaque(rows[y as usize]))
}

fn shield() -> RgbaImage {
    RgbaImage::from_fn(BADGE[0] as u32, BADGE[1] as u32, |x, y| match SHIELD[y as usize].as_bytes()[x as usize] {
        b'g' => opaque(TRIM[usize::from(y > 5)]),
        b'n' => opaque(NAVY),
        b'w' => opaque(PALE_GOLD),
        _ => Rgba([0; 4]),
    })
}

/// How wide the fill is, in whole pixels.
fn filled(done: f32) -> f32 {
    (FILL[2] * done.clamp(0.0, 1.0)).floor()
}

/// Which of the steps to gold a fill is on.
fn step(gold: f32) -> usize {
    (gold.clamp(0.0, 1.0) * (STEPS - 1) as f32).round() as usize
}

impl CastBar {
    pub fn load(gpu: &Gpu) -> Self {
        let picture = |image: &RgbaImage| gpu.texture(image, false);
        // The holy fill is gold already: the lock's goes paler still.
        let golden = |tint| if tint == GOLD { PALE_GOLD } else { mix(GOLD, PALE_GOLD, 0.35) };
        let steps = |tint: [u8; 3]| std::array::from_fn(|step| picture(&fill(mix(tint, golden(tint), step as f32 / (STEPS - 1) as f32))));
        Self { frame: picture(&frame()), badge: picture(&shield()), fills: TINTS.map(steps).into(), cut: picture(&fill(CUT)), head: picture(&fill([255; 3])) }
    }

    /// The bar with its top middle at `point`.
    pub fn draw<'a>(&'a self, sprites: &mut Vec<crate::render::Sprite<'a>>, point: [f32; 2], shown: Shown) {
        let [left, top] = [(point[0] - SIZE[0] / 2.0).round(), point[1].round()];
        sprites.push((&self.frame, [left, top], SIZE));
        let width = filled(shown.done);
        let at = [left + FILL[0], top + FILL[1]];
        let look = if shown.cut { &self.cut } else { &self.fills[(shown.element as usize).min(TINTS.len() - 1)][step(shown.gold)] };
        if width > 0.0 {
            sprites.push((look, at, [width, FILL[3]]));
        }
        if width > 1.0 && width < FILL[2] && !shown.cut {
            sprites.push((&self.head, [at[0] + width - 1.0, at[1]], [1.0, FILL[3]]));
        }
        if shown.steady {
            sprites.push((&self.badge, [left - BADGE[0] + 1.0, top - 1.0], BADGE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_has_cut_off_ends_and_room_for_its_fill() {
        let image = frame();
        let [width, height] = SIZE.map(|side| side as u32);
        assert!([(0, 0), (width - 1, 0), (0, height - 1), (width - 1, height - 1)].iter().all(|&(x, y)| image.get_pixel(x, y)[3] == 0), "cut-off corners");
        assert_eq!(image.get_pixel(0, height / 2)[3], 255, "a point at the middle");
        // The fill lies on the navy, never on the trim.
        let [x, y, w, h] = FILL.map(|side| side as u32);
        for (x, y) in (x..x + w).flat_map(|x| (y..y + h).map(move |y| (x, y))) {
            assert_eq!(*image.get_pixel(x, y), opaque(NAVY), "{x} {y}");
        }
        assert_eq!([0.0, 0.5, 1.0, 2.0].map(filled), [0.0, 34.0, 68.0, 68.0]);
        assert_eq!([0.0, 0.5, 1.0].map(step), [0, 3, 5]);
        assert!(SHIELD.iter().all(|row| row.len() == BADGE[0] as usize) && SHIELD.len() == BADGE[1] as usize);
    }
}
