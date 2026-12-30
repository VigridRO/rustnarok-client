//! The quest details' own pieces, drawn here: the stage its NPC stands on, and its icons.

use super::{HD, RgbaImage, Texture, lerp_rgba, over, poly_sdf, rounded_box_sdf, seg_dist, ssaa_image};
use crate::render::Gpu;

pub struct QuestArt {
    pub stage: Texture,
    pub scroll: Texture,
    /// The rewards': base experience, job experience, an item.
    pub rewards: [Texture; 3],
    pub compass: Texture,
    /// What stands on the stage when a quest has nobody to show.
    pub nobody: Texture,
}

pub const QUEST_STAGE: [f32; 2] = [174.0, 272.0];
/// How far down the stage its ring's middle is.
pub const QUEST_FEET: f32 = 230.0;

impl QuestArt {
    pub fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let shape = |[w, h]: [u32; 2], top: [u8; 3], bottom: [u8; 3], d: &(dyn Fn(f32, f32) -> f32 + Sync)| {
            tex(ssaa_image(w, h, |px, py| {
                let [r, g, b, _] = lerp_rgba([top[0], top[1], top[2], 255], [bottom[0], bottom[1], bottom[2], 255], py / h as f32);
                [r, g, b, (255.0 * (0.5 - d(px, py)).clamp(0.0, 1.0)).round() as u8]
            }))
        };
        let gold = [[0xFF, 0xEA, 0xB0], [0xD8, 0x9C, 0x44]];
        let star = |px: f32, py: f32, [x, y]: [f32; 2], long: f32| {
            let points: Vec<[f32; 2]> = (0..10)
                .map(|n| {
                    let (turn, far) = (n as f32 * std::f32::consts::PI / 5.0, if n % 2 == 0 { long } else { long * 0.46 });
                    [x + turn.sin() * far, y - turn.cos() * far]
                })
                .collect();
            poly_sdf(px, py, &points)
        };
        Self {
            stage: tex(stage()),
            scroll: shape([32, 32], gold[0], gold[1], &scroll),
            rewards: [
                shape([20, 20], gold[0], gold[1], &|px, py| star(px, py, [10.0, 10.8], 9.2) - 0.4),
                tex(ssaa_image(20, 20, |px, py| {
                    // Four faces, each its own shade.
                    let light = match (px < 10.0, py < 10.0) {
                        (true, true) => [0xC8, 0xF2, 0xFF],
                        (false, true) => [0x7C, 0xD2, 0xFF],
                        (true, false) => [0x4C, 0xA8, 0xE8],
                        (false, false) => [0x24, 0x74, 0xC0],
                    };
                    let d = poly_sdf(px, py, &[[10.0, 0.8], [17.0, 10.0], [10.0, 19.2], [3.0, 10.0]]);
                    [light[0], light[1], light[2], (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8]
                })),
                shape([20, 20], [0xFF, 0xD0, 0x84], [0xE4, 0x84, 0x34], &|px, py| {
                    let lid = rounded_box_sdf(px - 1.6, py - 6.0, 16.8, 4.2, [0.8; 4]);
                    let chest = rounded_box_sdf(px - 2.8, py - 11.0, 14.4, 7.8, [0.8; 4]);
                    let loops = [7.2, 12.8].map(|x| ((px - x).hypot((py - 3.8) * 1.2) - 2.2).abs() - 0.7);
                    lid.min(chest).max(0.9 - (px - 10.0).abs()).min(loops[0]).min(loops[1])
                }),
            ],
            compass: shape([14, 14], [0xF6, 0xDC, 0x9C], [0xE2, 0xBC, 0x72], &|px, py| {
                let needle = poly_sdf(px, py, &[[10.4, 3.6], [8.2, 8.2], [3.6, 10.4], [5.8, 5.8]]).max(0.8 - (px - 7.0).hypot(py - 7.0));
                (((px - 7.0).hypot(py - 7.0) - 5.9).abs() - 0.55).min(needle)
            }),
            nobody: shape([64, 76], [0x5C, 0x8C, 0xBC], [0x2C, 0x4C, 0x74], &|px, py| {
                let head = (px - 32.0).hypot(py - 18.0) - 13.0;
                let body = (((px - 32.0) / 26.0).hypot((py - 72.0) / 36.0) - 1.0) * 26.0;
                head.min(body.max(py - 75.0))
            }),
        }
    }
}

/// A sheet with its two ends rolled up and four lines of writing cut out.
fn scroll(px: f32, py: f32) -> f32 {
    let sheet = rounded_box_sdf(px - 7.0, py - 4.0, 17.0, 23.0, [1.0; 4]);
    let top = rounded_box_sdf(px - 7.0, py - 2.6, 22.0, 5.6, [2.8; 4]);
    let bottom = rounded_box_sdf(px - 3.0, py - 23.6, 22.0, 5.6, [2.8; 4]);
    let writing = [11.4, 14.6, 17.8, 21.0].map(|y| seg_dist(px, py, [10.6, y], [if y > 20.0 { 16.0 } else { 20.4 }, y]) - 0.7);
    let curl = [seg_dist(px, py, [24.6, 5.4], [26.4, 5.4]) - 0.8, seg_dist(px, py, [6.0, 26.4], [20.0, 26.4]) - 0.5];
    writing.into_iter().chain(curl).fold(sheet.min(top).min(bottom), |shape, cut| shape.max(-cut))
}

/// A dark hall with a few stars, a light from above, and a glowing ring in gold and blue to stand on.
fn stage() -> RgbaImage {
    let [w, h] = QUEST_STAGE;
    let alpha = |[r, g, b]: [u8; 3], part: f32| [r, g, b, (255.0 * part.clamp(0.0, 1.0)).round() as u8];
    let stars = [
        [22.0, 40.0, 0.7],
        [150.0, 28.0, 0.5],
        [38.0, 104.0, 0.5],
        [140.0, 92.0, 0.8],
        [16.0, 160.0, 0.6],
        [158.0, 150.0, 0.5],
        [128.0, 186.0, 0.6],
        [50.0, 196.0, 0.4],
        [104.0, 58.0, 0.4],
        [66.0, 24.0, 0.5],
    ];
    ssaa_image(w as u32, h as u32, |px, py| {
        let d = rounded_box_sdf(px, py, w, h, [5.0; 4]);
        let cover = (0.5 - d).clamp(0.0, 1.0);
        if cover <= 0.0 {
            return [0; 4];
        }
        let mut color = lerp_rgba([0x0A, 0x1A, 0x32, 0xFF], [0x05, 0x0D, 0x1A, 0xFF], py / h);
        let away = (px - w * 0.5).abs();
        if py < QUEST_FEET {
            let edge = 18.0 + 50.0 * py / QUEST_FEET;
            color = over(color, alpha([0x58, 0xB4, 0xF0], ((edge - away) / 18.0).clamp(0.0, 1.0) * (0.34 - 0.2 * py / QUEST_FEET)));
        }
        for [x, y, bright] in stars {
            let far = (px - x).hypot(py - y);
            color = over(color, alpha([0xC4, 0xE8, 0xFF], bright * (0.25 * (1.0 - far / 4.0).max(0.0) + (1.1 - far).clamp(0.0, 1.0))));
        }
        let round = |rx: f32| ((px - w * 0.5) / rx).hypot((py - QUEST_FEET) / (rx * 0.25));
        // A line `half` wide where the ring `rx` across is.
        let ring = |rx: f32, half: f32| (1.0 - ((round(rx) - 1.0).abs() * rx * 0.5) / half).clamp(0.0, 1.0);
        color = over(color, alpha([0x3C, 0x9C, 0xE0], 0.55 * (1.0 - round(84.0)).clamp(0.0, 1.0)));
        color = over(color, alpha([0x5C, 0x8C, 0xB8], 0.6 * ring(80.0, 0.9)));
        color = over(color, alpha([0xE8, 0xC2, 0x74], 0.95 * ring(71.0, 1.2)));
        color = over(color, alpha([0x4C, 0xC0, 0xFF], 0.55 * ring(62.0, 6.0)));
        color = over(color, alpha([0xD2, 0xF6, 0xFF], ring(62.0, 1.8)));
        color = over(color, alpha([0x7C, 0xD2, 0xFF], 0.5 * ring(38.0, 0.9)));
        color = over(color, alpha([0x4C, 0x74, 0xA4], 0.8 * (d + 1.5)));
        color[3] = (255.0 * cover).round() as u8;
        color
    })
}
