//! The pictures of dealing with another player, drawn here: their menu's icons, the trade window's, and the cards of a
//! deal request and a party invitation.

use super::{HD, NineSlice, RgbaImage, Texture, lerp_rgba, over, poly_sdf, rounded_box_sdf, seg_dist, slice_nine, ssaa_image};
use crate::render::Gpu;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DealIcon {
    Equipment,
    Deal,
    PartyInvite,
    Adopt,
    GuildInvite,
    Ally,
    Antagonist,
    Talk,
    Friend,
    Mail,
    Block,
    Camera,
    Account,
    Mute,
    Kick,
}

const ICONS: [DealIcon; 15] = {
    use DealIcon::*;
    [Equipment, Deal, PartyInvite, Adopt, GuildInvite, Ally, Antagonist, Talk, Friend, Mail, Block, Camera, Account, Mute, Kick]
};

pub struct DealArt {
    icons: Vec<Texture>,
    /// The round badge between the two sides of a trade.
    pub badge: Texture,
    /// The light along a side's top edge: blue for ours, gold for theirs.
    pub edges: [Texture; 2],
    /// The light round a button that waits for a press.
    pub glow: NineSlice,
    /// A request's picture in its gold tile: a deal, a party.
    pub tiles: [Texture; 2],
}

pub const TILE: [f32; 2] = [44.0, 44.0];
pub const BADGE: [f32; 2] = [26.0, 26.0];
/// How far `DealArt::glow` reaches out of its button.
pub const GLOW: f32 = 5.0;

impl DealArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let edge = |[r, g, b]: [u8; 3]| {
            tex(ssaa_image(128, 3, |px, py| {
                let across = 1.0 - ((px - 64.0) / 64.0).abs();
                let down = 1.0 - (py - 1.0).abs() / 2.0;
                [r, g, b, (255.0 * (0.35 + 0.65 * across) * down.clamp(0.0, 1.0)).round() as u8]
            }))
        };
        let glow = ssaa_image(40, 40, |px, py| {
            let d = rounded_box_sdf(px - GLOW, py - GLOW, 40.0 - GLOW * 2.0, 40.0 - GLOW * 2.0, [4.0; 4]);
            let near = (1.0 - d.abs() / GLOW).clamp(0.0, 1.0);
            [0x58, 0xC8, 0xFF, (150.0 * near * near).round() as u8]
        });
        Self {
            icons: ICONS.iter().map(|&icon| tex(bake_icon(icon))).collect(),
            badge: tex(ssaa_image(BADGE[0] as u32, BADGE[1] as u32, badge)),
            edges: [[0x7E, 0xDC, 0xFF], [0xF2, 0xC8, 0x70]].map(edge),
            glow: NineSlice { cap: 12.0, parts: slice_nine(gpu, &glow, 12) },
            tiles: [false, true].map(|party| tex(ssaa_image(TILE[0] as u32, TILE[1] as u32, |px, py| tile(party, px, py)))),
        }
    }

    pub fn icon(&self, icon: DealIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

fn part([r, g, b]: [u8; 3], amount: f32) -> [u8; 4] {
    [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8]
}

fn bake_icon(icon: DealIcon) -> RgbaImage {
    let color = if matches!(icon, DealIcon::Antagonist | DealIcon::Kick) { [0xFF, 0x92, 0x74] } else { [0xA4, 0xCC, 0xEE] };
    ssaa_image(16, 16, |px, py| part(color, 0.5 - distance(icon, px, py)))
}

/// Two arrows, the upper to the right and the lower to the left, in a `16×16` box: how far each is.
fn arrows(px: f32, py: f32) -> [f32; 2] {
    let line = |a: [f32; 2], b: [f32; 2]| seg_dist(px, py, a, b) - 0.65;
    let arrow = |y: f32, tail: f32, tip: f32| {
        let back = if tip > tail { tip - 3.0 } else { tip + 3.0 };
        line([tail, y], [tip, y]).min(line([back, y - 2.7], [tip, y])).min(line([back, y + 2.7], [tip, y]))
    };
    [arrow(5.0, 2.0, 14.0), arrow(11.0, 14.0, 2.0)]
}

/// How far a point is from the icon's lines, in its `16×16` box.
fn distance(icon: DealIcon, px: f32, py: f32) -> f32 {
    let line = |points: &[[f32; 2]]| points.windows(2).map(|ends| seg_dist(px, py, ends[0], ends[1]) - 0.6).fold(f32::INFINITY, f32::min);
    let disc = |x: f32, y: f32, radius: f32| (px - x).hypot(py - y) - radius;
    let ring = |x: f32, y: f32, radius: f32| disc(x, y, radius).abs() - 0.6;
    let frame = |x: f32, y: f32, w: f32, h: f32, round: f32| (rounded_box_sdf(px - x, py - y, w, h, [round; 4]) + 0.6).abs() - 0.6;
    // A head over shoulders open at the bottom.
    let person = |x: f32| ring(x, 5.2, 2.5).min(ring(x, 13.8, 4.4).max(py - 13.8));
    let heart =
        |x: f32, y: f32| disc(x - 1.5, y, 1.7).min(disc(x + 1.5, y, 1.7)).min(poly_sdf(px, py, &[[x - 3.0, y + 0.7], [x + 3.0, y + 0.7], [x, y + 4.0]]));
    match icon {
        DealIcon::Equipment => {
            let shield = poly_sdf(px, py, &[[8.0, 1.0], [14.2, 3.2], [13.6, 9.0], [11.2, 12.6], [8.0, 15.0], [4.8, 12.6], [2.4, 9.0], [1.8, 3.2]]);
            let lens = ((px - 8.0).hypot(py - 10.6) - 4.8).max((px - 8.0).hypot(py - 4.4) - 4.8);
            ((shield + 0.6).abs() - 0.6).min((lens + 0.4).abs() - 0.4).min(disc(8.0, 7.5, 1.0))
        }
        DealIcon::Deal => arrows(px, py).into_iter().fold(f32::INFINITY, f32::min),
        DealIcon::PartyInvite => person(6.2).min(line(&[[13.0, 6.4], [13.0, 11.0]])).min(line(&[[10.7, 8.7], [15.3, 8.7]]).max(10.6 - px)),
        DealIcon::Adopt => frame(3.6, 7.4, 8.8, 6.8, 0.6).min(line(&[[1.6, 8.2], [8.0, 2.2], [14.4, 8.2]])).min(heart(8.0, 9.6)),
        DealIcon::GuildInvite => {
            line(&[[1.8, 2.2], [14.2, 2.2]]).min(line(&[[3.4, 2.2], [3.4, 13.8], [8.0, 10.8], [12.6, 13.8], [12.6, 2.2]])).min(disc(8.0, 6.4, 1.7))
        }
        // Two rings, one through the other.
        DealIcon::Ally => ring(5.6, 8.0, 3.9).min(ring(10.4, 8.0, 3.9)),
        DealIcon::Antagonist => {
            let blades = line(&[[2.2, 2.2], [11.4, 11.4]]).min(line(&[[13.8, 2.2], [4.6, 11.4]])) - 0.4;
            let hilts = line(&[[8.8, 13.0], [13.0, 8.8]]).min(line(&[[7.2, 13.0], [3.0, 8.8]]));
            blades.min(hilts).min(line(&[[11.4, 11.4], [14.0, 14.0]]) - 0.3).min(line(&[[4.6, 11.4], [2.0, 14.0]]) - 0.3)
        }
        DealIcon::Talk => {
            let dots = [5.0, 8.0, 11.0].map(|x| disc(x, 7.0, 0.9)).into_iter().fold(f32::INFINITY, f32::min);
            frame(1.4, 2.2, 13.2, 9.6, 2.6).min(line(&[[4.4, 11.4], [4.4, 14.4], [7.6, 11.6]])).min(dots)
        }
        DealIcon::Friend => person(6.2).max(-(disc(12.2, 11.0, 4.2))).min(heart(12.2, 9.8)),
        DealIcon::Mail => frame(1.4, 3.0, 13.2, 10.0, 1.2).min(line(&[[2.4, 4.4], [8.0, 9.0], [13.6, 4.4]])),
        DealIcon::Block => ring(8.0, 8.0, 6.2).min(line(&[[3.8, 12.2], [12.2, 3.8]])),
        // A card with a face and two lines.
        DealIcon::Account => {
            frame(1.2, 3.0, 13.6, 10.0, 1.4).min(disc(5.4, 8.0, 1.8)).min(line(&[[9.0, 6.6], [12.4, 6.6]])).min(line(&[[9.0, 9.4], [12.4, 9.4]]))
        }
        // A speech bubble struck through.
        DealIcon::Mute => {
            let bubble = frame(1.4, 2.2, 13.2, 9.6, 2.6).min(line(&[[4.4, 11.4], [4.4, 14.4], [7.6, 11.6]]));
            bubble.max(-(seg_dist(px, py, [3.0, 14.0], [13.4, 1.4]) - 1.6)).min(line(&[[3.0, 14.0], [13.4, 1.4]]))
        }
        // Out of a door.
        DealIcon::Kick => {
            line(&[[8.6, 2.0], [2.6, 2.0], [2.6, 14.0], [8.6, 14.0]]).min(line(&[[6.4, 8.0], [14.0, 8.0]])).min(line(&[[11.0, 5.0], [14.0, 8.0], [11.0, 11.0]]))
        }
        DealIcon::Camera => {
            let body = rounded_box_sdf(px - 1.2, py - 4.4, 13.6, 9.0, [1.6; 4]).min(poly_sdf(px, py, &[[5.0, 5.0], [6.2, 2.4], [9.8, 2.4], [11.0, 5.0]]));
            body.max(-(ring(8.0, 8.9, 2.9)))
        }
    }
}

fn badge(px: f32, py: f32) -> [u8; 4] {
    let d = (px - 13.0).hypot(py - 13.0) - 12.2;
    let mut ink = over([0x10, 0x20, 0x38, 0xFF], part([0xDF, 0xB6, 0x64], d + 1.6));
    let [right, left] = arrows((px - 13.0) * 1.2 + 8.0, (py - 13.0) * 1.2 + 8.0);
    ink = over(ink, part([0x7E, 0xDC, 0xFF], 0.5 - right));
    ink = over(ink, part([0xF2, 0xC8, 0x70], 0.5 - left));
    ink[3] = (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    ink
}

fn tile(party: bool, px: f32, py: f32) -> [u8; 4] {
    let d = rounded_box_sdf(px, py, TILE[0], TILE[1], [5.0; 4]);
    let mut ink = lerp_rgba([0x1A, 0x30, 0x50, 0xFF], [0x0A, 0x14, 0x26, 0xFF], py / TILE[1]);
    let near = (1.0 - (px - 22.0).hypot(py - 22.0) / 22.0).max(0.0);
    ink = over(ink, part([0x4C, 0xB4, 0xFF], 0.4 * near));
    ink = over(ink, part([0xDF, 0xB6, 0x64], d + 2.0));
    ink = over(ink, part([0x05, 0x0A, 0x16], 1.0 - (d + 2.8).abs()));
    let shape = if party {
        // A head over full shoulders; the one in front stands apart from the two behind.
        let person = |x: f32, y: f32, size: f32| {
            let chest = (((px - x) / (7.6 * size)).hypot((py - y - 13.0 * size) / (8.0 * size)) - 1.0) * 7.6 * size;
            ((px - x).hypot(py - y) - 4.4 * size).min(chest.max(py - y - 13.0 * size))
        };
        let front = person(22.0, 17.4, 1.0);
        person(12.6, 17.6, 0.76).min(person(31.4, 17.6, 0.76)).max(1.4 - front).min(front)
    } else {
        arrows((px - 22.0) / 1.6 + 8.0, (py - 22.0) / 1.6 + 8.0).into_iter().fold(f32::INFINITY, f32::min) * 1.6
    };
    let [r, g, b, _] = lerp_rgba([0xC8, 0xF2, 0xFF, 0xFF], [0x58, 0xB4, 0xF4, 0xFF], (py - 11.0) / 22.0);
    ink = over(ink, part([r, g, b], 0.5 - shape));
    ink[3] = (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    ink
}
