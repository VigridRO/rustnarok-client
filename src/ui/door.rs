//! What the login card and the server list share in the Glass look: their frame, buttons, and words larger than the
//! interface's own.

use rustnarok_client::text::{Font, SIZE};

use crate::glass::{self, DOOR_ICON, DoorIcon, GOLD_TEXT, SHADOW, TEXT};
use crate::render::{Gpu, Texture};
use crate::{Layer, contains, offset};

/// The header's title banner, larger than other windows'.
const BANNER: f32 = 1.3;
/// The body starts this far under the banner's top.
const TOP: f32 = 10.0;

/// Where a card of `size` goes: in the middle, low enough to leave the background's logo free.
pub fn place([w, h]: [f32; 2], size: [f32; 2]) -> [f32; 2] {
    let top = (h * 0.66 - size[1] * 0.5).min(h - size[1] - 12.0).max(0.0);
    [((w - size[0]) * 0.5).floor(), top.floor()]
}

/// Where the frame's `×` is, window-local.
pub fn close_box(width: f32) -> [f32; 4] {
    [width - 42.0, 20.0, 22.0, 22.0]
}

pub fn on([x, y, w, h]: [f32; 4], local: [f32; 2]) -> bool {
    contains([x, y], [w, h], local)
}

pub fn middle([x, y, w, h]: [f32; 4]) -> [f32; 2] {
    [x + w * 0.5, y + h * 0.5]
}

/// How wide `text` is at `size` pixels.
pub fn wide(font: &Font, text: &str, size: f32, bold: bool) -> f32 {
    font.label_width(text, bold) * size / SIZE
}

/// Words as textures, each with its place on screen.
pub type Written = Vec<(Texture, [f32; 2])>;

/// Draws `written` over what `layer` has so far.
pub fn draw_words<'a>(layer: &mut Layer<'a>, written: &'a Written) {
    layer.sprites.extend(written.iter().map(|(texture, place)| (texture, *place, texture.size)));
}

/// What's written on a card, at sizes of its own.
pub struct Words<'g> {
    gpu: &'g Gpu,
    font: &'g Font,
    corner: [f32; 2],
    pub list: Written,
}

impl<'g> Words<'g> {
    /// Words on a card whose top left is `corner`.
    pub fn new(gpu: &'g Gpu, font: &'g Font, corner: [f32; 2]) -> Self {
        Self { gpu, font, corner, list: Vec::new() }
    }

    /// Text from `x`, its middle at `y`.
    pub fn left(&mut self, text: &str, [x, y]: [f32; 2], color: [u8; 3], size: f32, bold: bool) {
        if text.is_empty() {
            return;
        }
        let texture = if bold { self.gpu.bold_sized(self.font, text, color, size) } else { self.gpu.text_sized(self.font, text, color, size) };
        let place = offset(self.corner, [x.floor(), (y - texture.size[1] * 0.5).floor()]);
        self.list.push((texture, place));
    }

    /// Text over its shadow.
    pub fn shaded(&mut self, text: &str, [x, y]: [f32; 2], color: [u8; 3], size: f32, bold: bool) {
        self.left(text, [x + 1.0, y + 1.0], SHADOW, size, bold);
        self.left(text, [x, y], color, size, bold);
    }

    pub fn title(&mut self, text: &str) {
        self.shaded(text, [45.0 * BANNER, 17.5 * BANNER], GOLD_TEXT, 17.0, true);
    }
}

/// The body, the header with the banner under `title`, and the `×`.
pub fn draw_frame<'a>(layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, corner: [f32; 2], [w, h]: [f32; 2], title: &str, local: [f32; 2]) {
    let at = |x: f32, y: f32| offset(corner, [x, y]);
    let tech = &glass.tech;
    glass.draw_solid(layer, at(0.0, TOP), [w, h - TOP]);
    tech.panel.draw(layer, at(0.0, TOP), [w, h - TOP]);
    layer.sprites.push((&tech.header_tint, at(8.0, TOP + 3.0), [w - 16.0, 36.0]));
    layer.sprites.push((&tech.rule_line, at(10.0, TOP + 40.0), [w - 20.0, 1.0]));
    let [left, mid, right] = &tech.banner;
    let mut x = 0.0;
    for (part, wide) in [(left, left.size[0] * BANNER), (mid, (wide(font, title, 17.0, true) + 14.0).ceil()), (right, right.size[0] * BANNER)] {
        layer.sprites.push((part, at(x, 0.0), [wide, part.size[1] * BANNER]));
        x += wide;
    }
    let close = close_box(w);
    icon(layer, glass, if on(close, local) { DoorIcon::CloseLit } else { DoorIcon::Close }, offset(corner, middle(close)));
}

/// An icon with its middle at `place`.
pub fn icon<'a>(layer: &mut Layer<'a>, glass: &'a glass::Assets, icon: DoorIcon, [x, y]: [f32; 2]) {
    let half = DOOR_ICON * 0.5;
    layer.sprites.push((glass.door.icon(icon), [(x - half).round(), (y - half).round()], [DOOR_ICON; 2]));
}

/// The blue button, its light and its arrow; the label goes in `words`.
#[allow(clippy::too_many_arguments)]
pub fn draw_primary<'a>(
    layer: &mut Layer<'a>,
    glass: &'a glass::Assets,
    words: &mut Words,
    corner: [f32; 2],
    place: [f32; 4],
    label: &str,
    size: f32,
    local: [f32; 2],
) {
    let [x, y, w, h] = place;
    glass.draw_glow(layer, offset(corner, [x, y]), [w, h]);
    glass.door.primary[usize::from(on(place, local))].draw(layer, offset(corner, [x, y]), [w, h]);
    let long = wide(words.font, label, size, true);
    let [cx, cy] = middle(place);
    let left = cx - (long + 8.0 + DOOR_ICON) * 0.5;
    words.shaded(label, [left, cy], TEXT, size, true);
    icon(layer, glass, DoorIcon::Arrow, offset(corner, [left + long + 8.0 + DOOR_ICON * 0.5, cy + 1.0]));
}
