//! The pictures of the windows before the game, drawn here: the login card's and the server list's.

use super::{HD, NineSlice, RgbaImage, Texture, bake_loading_crest, cut_box_sdf, lerp_rgba, over, poly_sdf, rounded_box_sdf, seg_dist, shrink, skin_image};
use super::{slice_nine, ssaa_image};
use crate::render::Gpu;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DoorIcon {
    Shield,
    User,
    Lock,
    LockLit,
    Eye,
    EyeOff,
    Arrow,
    Play,
    UserPlus,
    Mouse,
    Close,
    CloseLit,
    Down,
}

const ICONS: [DoorIcon; 13] = {
    use DoorIcon::*;
    [Shield, User, Lock, LockLit, Eye, EyeOff, Arrow, Play, UserPlus, Mouse, Close, CloseLit, Down]
};

/// An icon's side.
pub const DOOR_ICON: f32 = 18.0;
/// The Save ID switch.
pub const DOOR_SWITCH: [f32; 2] = [40.0, 22.0];
/// A server's crest tile, and the crest in it.
pub const SERVER_TILE: f32 = 52.0;
const CREST: [u32; 2] = [36, 34];
/// How busy a server is, from quiet to full, in the colours `ItemCardArt::pill` has.
pub const LOADS: [[u8; 3]; 4] = [[0x88, 0xE6, 0x9C], [0xF6, 0xCE, 0x72], crate::item_card::RED, [0xD4, 0xA8, 0xFF]];

pub struct DoorArt {
    icons: Vec<Texture>,
    /// A recessed box, plain and typed in.
    pub field: [NineSlice; 2],
    /// The blue button with its gold rim, and the slate one: plain and pointed at.
    pub primary: [NineSlice; 2],
    pub secondary: [NineSlice; 2],
    /// Off and on.
    pub switch: [Texture; 2],
    /// A server's card: plain, pointed at, picked.
    pub card: [NineSlice; 3],
    pub tile: Texture,
    pub crest: Texture,
    /// By `LOADS`: a signal bar and a round dot. Then a bar that isn't lit.
    pub bars: [Texture; 4],
    pub dots: [Texture; 4],
    pub unlit: Texture,
}

impl DoorArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let nine = |side: u32, cap: u32, look: Plate| NineSlice { cap: cap as f32, parts: slice_nine(gpu, &look.bake(side), cap) };
        let button = |top, bottom, rim, light| nine(28, 9, Plate { top, bottom, rim, light, cut: 5.0, width: 1.4, corners: false });
        let card = |top, bottom, rim, corners| nine(52, 20, Plate { top, bottom, rim, light: [0; 4], cut: 6.0, width: 1.5, corners });
        Self {
            icons: ICONS.iter().map(|&icon| tex(bake_icon(icon))).collect(),
            field: [
                button([0x05, 0x0B, 0x17, 0xFF], [0x0A, 0x14, 0x25, 0xFF], [0x4E, 0x6C, 0x92, 0xFF], [0x00, 0x00, 0x00, 0x60]),
                button([0x08, 0x14, 0x26, 0xFF], [0x0C, 0x1D, 0x34, 0xFF], [0x74, 0xD0, 0xFF, 0xFF], [0x00, 0x00, 0x00, 0x40]),
            ],
            primary: [
                button([0x3E, 0x94, 0xD8, 0xFF], [0x17, 0x47, 0x80, 0xFF], [0xEB, 0xC6, 0x76, 0xFF], [0xBC, 0xEC, 0xFF, 0x90]),
                button([0x58, 0xB0, 0xF0, 0xFF], [0x22, 0x60, 0xA0, 0xFF], [0xFF, 0xEC, 0xB4, 0xFF], [0xE0, 0xF8, 0xFF, 0xB0]),
            ],
            secondary: [
                button([0x1D, 0x2E, 0x48, 0xFF], [0x11, 0x1D, 0x31, 0xFF], [0x5E, 0x7C, 0xA4, 0xFF], [0xFF, 0xFF, 0xFF, 0x18]),
                button([0x28, 0x3F, 0x60, 0xFF], [0x18, 0x29, 0x44, 0xFF], [0xE6, 0xC2, 0x76, 0xFF], [0xFF, 0xFF, 0xFF, 0x24]),
            ],
            switch: [false, true].map(|on| tex(super::bake_switch(on, DOOR_SWITCH.map(|side| side as u32)))),
            card: [
                card([0x12, 0x20, 0x36, 0xFF], [0x0D, 0x18, 0x2B, 0xFF], [0x3A, 0x54, 0x78, 0xFF], false),
                card([0x18, 0x2A, 0x46, 0xFF], [0x11, 0x20, 0x38, 0xFF], [0x7E, 0xA4, 0xCE, 0xFF], false),
                card([0x1C, 0x36, 0x58, 0xFF], [0x12, 0x26, 0x42, 0xFF], [0x74, 0xD0, 0xFF, 0xFF], true),
            ],
            tile: tex(ssaa_image(SERVER_TILE as u32, SERVER_TILE as u32, |px, py| {
                let look = Plate {
                    top: [0x1C, 0x2A, 0x3E, 0xFF],
                    bottom: [0x08, 0x0F, 0x1C, 0xFF],
                    rim: [0xC4, 0x9A, 0x4C, 0xFF],
                    light: [0; 4],
                    cut: 6.0,
                    width: 1.8,
                    corners: false,
                };
                look.at(px, py, SERVER_TILE)
            })),
            crest: tex(skin_image("crest.png").and_then(|image| shrink(&image, CREST[0], CREST[1])).unwrap_or_else(bake_loading_crest)),
            bars: LOADS.map(|[r, g, b]| gpu.solid([r, g, b, 0xFF])),
            dots: LOADS.map(|color| tex(ssaa_image(10, 10, |px, py| part(color, 3.6 - (px - 5.0).hypot(py - 5.0))))),
            unlit: gpu.solid([0x3A, 0x4C, 0x66, 0xFF]),
        }
    }

    pub fn icon(&self, icon: DoorIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

/// A box with cut corners: its fill from top to bottom, its rim, and the line of light (or shade) under its top.
struct Plate {
    top: [u8; 4],
    bottom: [u8; 4],
    rim: [u8; 4],
    light: [u8; 4],
    cut: f32,
    width: f32,
    /// Gold in the four corners.
    corners: bool,
}

impl Plate {
    fn bake(&self, side: u32) -> RgbaImage {
        ssaa_image(side, side, |px, py| self.at(px, py, side as f32))
    }

    fn at(&self, px: f32, py: f32, side: f32) -> [u8; 4] {
        let d = cut_box_sdf(px, py, side, side, self.cut);
        let mut ink = lerp_rgba(self.top, self.bottom, py / side);
        if (self.width..self.width + 1.0).contains(&py) {
            ink = over(ink, self.light);
        }
        let faded = |[r, g, b, a]: [u8; 4], amount: f32| [r, g, b, (f32::from(a) * amount.clamp(0.0, 1.0)).round() as u8];
        ink = over(ink, faded(self.rim, d + self.width));
        // How far from the nearest side, across and down: a corner is near both.
        let near = px.min(side - px).max(py.min(side - py));
        if self.corners && near < 18.0 {
            ink = over(ink, faded([0xF2, 0xCE, 0x82, 0xFF], d + 2.4));
            ink = over(ink, faded([0xC4, 0x9A, 0x4C, 0xFF], 0.9 - (d + 5.0).abs()));
        }
        ink[3] = (f32::from(ink[3]) * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
        ink
    }
}

fn part([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

fn bake_icon(icon: DoorIcon) -> RgbaImage {
    let color = match icon {
        DoorIcon::Shield | DoorIcon::Close => [0xE8, 0xC2, 0x70],
        DoorIcon::CloseLit => [0xFF, 0xF2, 0xCC],
        DoorIcon::LockLit | DoorIcon::Down => [0x74, 0xD0, 0xFF],
        DoorIcon::Arrow => [0xFF; 3],
        _ => [0x8C, 0xA6, 0xC8],
    };
    let scale = 16.0 / DOOR_ICON;
    ssaa_image(DOOR_ICON as u32, DOOR_ICON as u32, |px, py| part(color, 0.5 - distance(icon, px * scale, py * scale) / scale))
}

/// How far a point is from the icon, in a `16×16` box.
fn distance(icon: DoorIcon, px: f32, py: f32) -> f32 {
    let line = |points: &[[f32; 2]], thick: f32| points.windows(2).map(|ends| seg_dist(px, py, ends[0], ends[1]) - thick).fold(f32::INFINITY, f32::min);
    let disc = |x: f32, y: f32, radius: f32| (px - x).hypot(py - y) - radius;
    // A head over full shoulders.
    let person = |x: f32, size: f32| {
        let chest = ((px - x) / 6.0).hypot((py - 14.6) / 5.8) - size;
        disc(x, 4.8, 3.2 * size).min((chest * 5.8).max(py - 14.6))
    };
    match icon {
        DoorIcon::Shield => {
            let outer = poly_sdf(px, py, &[[8.0, 0.8], [14.2, 3.0], [13.6, 9.0], [11.4, 12.6], [8.0, 15.2], [4.6, 12.6], [2.4, 9.0], [1.8, 3.0]]);
            outer.max(0.7 - (outer + 2.4).abs())
        }
        DoorIcon::User => person(8.0, 1.0),
        DoorIcon::UserPlus => person(6.2, 0.9).min(line(&[[13.4, 4.6], [13.4, 10.0]], 0.75)).min(line(&[[10.7, 7.3], [16.0, 7.3]], 0.75)),
        DoorIcon::Lock | DoorIcon::LockLit => {
            let body = rounded_box_sdf(px - 2.6, py - 7.0, 10.8, 8.0, [1.4; 4]);
            let shackle = (disc(8.0, 5.4, 3.1).abs() - 0.8).max(py - 5.4).min(line(&[[4.9, 5.4], [4.9, 8.0]], 0.8)).min(line(&[[11.1, 5.4], [11.1, 8.0]], 0.8));
            let hole = disc(8.0, 10.2, 1.2).min(line(&[[8.0, 10.2], [8.0, 12.4]], 0.6));
            body.max(-hole).min(shackle)
        }
        DoorIcon::Eye | DoorIcon::EyeOff => {
            // The lids are two arcs that meet at the corners.
            let (x, y) = (px - 8.0, py - 8.0);
            let lids = (x.hypot(y.abs() + 4.6) - 8.6).abs() - 0.6;
            let eye = lids.min(disc(8.0, 8.0, 2.1));
            if icon == DoorIcon::Eye {
                return eye;
            }
            let slash = line(&[[2.8, 13.6], [13.2, 2.4]], 0.65);
            eye.max(1.2 - slash).min(slash)
        }
        DoorIcon::Arrow => line(&[[2.0, 8.0], [13.6, 8.0]], 0.8).min(line(&[[9.4, 3.8], [13.6, 8.0], [9.4, 12.2]], 0.8)),
        DoorIcon::Play => poly_sdf(px, py, &[[4.0, 2.4], [13.4, 8.0], [4.0, 13.6]]),
        DoorIcon::Mouse => {
            let body = (rounded_box_sdf(px - 3.4, py - 1.4, 9.2, 13.2, [4.6; 4]) + 0.6).abs() - 0.6;
            body.min(line(&[[8.0, 2.0], [8.0, 6.6]], 0.55)).min(line(&[[4.0, 6.8], [12.0, 6.8]], 0.55))
        }
        DoorIcon::Close | DoorIcon::CloseLit => line(&[[3.2, 3.2], [12.8, 12.8]], 0.85).min(line(&[[12.8, 3.2], [3.2, 12.8]], 0.85)),
        DoorIcon::Down => poly_sdf(px, py, &[[3.0, 5.4], [13.0, 5.4], [8.0, 11.0]]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_and_plates_stay_inside_their_pictures() {
        for icon in ICONS {
            let image = bake_icon(icon);
            let last = image.width() - 1;
            assert!(image.pixels().any(|pixel| pixel[3] > 200), "{icon:?} is empty");
            assert!((0..=last).all(|at| image.get_pixel(at, 0)[3] < 90 && image.get_pixel(at, last)[3] < 90), "{icon:?} is cut");
        }
        let clear = [0; 4];
        let look = Plate { top: [9, 9, 9, 255], bottom: [9, 9, 9, 255], rim: [99, 99, 99, 255], light: clear, cut: 5.0, width: 1.4, corners: true };
        let image = look.bake(28);
        assert_eq!(image.get_pixel(0, 0)[3], 0);
        assert_eq!(image.get_pixel(28, 28)[3], 255);
    }
}
