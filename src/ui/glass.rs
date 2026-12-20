//! Shared translucent glass HUD primitives (`window::glass()`): 9-slice rounded panels with a frosted rim and top sheen,
//! recessed icon/hotkey slots, attached tabs, and smooth gradient pill bars. Every texture is baked once on the CPU at
//! startup (`Assets::load`) so runtime drawing is plain GPU quads with zero per-frame CPU work.

use image::{Rgba, RgbaImage};

use crate::render::{Gpu, Texture};
use crate::{Layer, offset};

/// Text colours on translucent dark glass, paired with `SHADOW` so every glyph reads clearly over bright maps.
pub const TEXT: [u8; 3] = [0xF6, 0xF9, 0xFF];
pub const MUTED: [u8; 3] = [0xC4, 0xD2, 0xE8];
pub const GOLD_TEXT: [u8; 3] = [0xF7, 0xE3, 0xAE];
pub const HEAVY_TEXT: [u8; 3] = [0xFF, 0x7A, 0x72];
pub const SHADOW: [u8; 3] = [0x05, 0x0B, 0x18];

/// A 1 px drop-shadowed label so text stays sharp over sunlit map backgrounds showing through translucent glass.
pub fn shadowed(layer: &mut Layer<'_>, text: String, place: [f32; 2], colour: [u8; 3], bold: bool) {
    for (shift, colour) in [(1.0, SHADOW), (0.0, colour)] {
        if bold {
            layer.bold.push(layer.texts.len());
        }
        layer.texts.push((text.clone(), [place[0] + shift, place[1] + shift], colour));
    }
}

/// Linear interpolation between two u8 channels at `t` in `0.0..=1.0`.
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

/// Linear interpolation between two RGBA colours.
fn lerp_rgba(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    [lerp_u8(a[0], b[0], t), lerp_u8(a[1], b[1], t), lerp_u8(a[2], b[2], t), lerp_u8(a[3], b[3], t)]
}

/// Porter-Duff source-over blend of `fg` onto `bg` (straight alpha).
fn over(bg: [u8; 4], fg: [u8; 4]) -> [u8; 4] {
    let fa = f32::from(fg[3]) / 255.0;
    let ba = f32::from(bg[3]) / 255.0;
    let oa = fa + ba * (1.0 - fa);
    if oa <= 1e-6 {
        return [0, 0, 0, 0];
    }
    let ch = |f: u8, b: u8| ((f32::from(f) * fa + f32::from(b) * ba * (1.0 - fa)) / oa).round().clamp(0.0, 255.0) as u8;
    [ch(fg[0], bg[0]), ch(fg[1], bg[1]), ch(fg[2], bg[2]), (oa * 255.0).round().clamp(0.0, 255.0) as u8]
}

/// Signed distance to a rounded box `(w, h)` with per-corner radii `[tl, tr, br, bl]` (`<= 0` inside).
fn rounded_box_sdf(px: f32, py: f32, w: f32, h: f32, radii: [f32; 4]) -> f32 {
    let hx = w * 0.5;
    let hy = h * 0.5;
    let x = px - hx;
    let y = py - hy;
    let r = match (x >= 0.0, y >= 0.0) {
        (false, false) => radii[0],
        (true, false) => radii[1],
        (true, true) => radii[2],
        (false, true) => radii[3],
    };
    let qx = x.abs() - (hx - r);
    let qy = y.abs() - (hy - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Parameters for baking a rounded glass surface into an `RgbaImage`.
#[derive(Clone, Copy)]
struct SurfaceSpec {
    top_fill: [u8; 4],
    bot_fill: [u8; 4],
    rim: [u8; 4],
    inner_top: [u8; 4],
    sheen_alpha: u8,
    radii: [f32; 4],
    border_bottom: bool,
    border_top: bool,
}

/// Bakes a rounded glass panel of size `(w, h)` with anti-aliased corners, a 1 px frosted rim, and a subtle top sheen.
fn bake_surface(w: u32, h: u32, spec: SurfaceSpec) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = rounded_box_sdf(px, py, wf, hf, spec.radii);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }

        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = lerp_rgba(spec.top_fill, spec.bot_fill, ty);

        // Soft top glass sheen across the upper 38% of the panel.
        if spec.sheen_alpha > 0 && ty < 0.38 {
            let s = 1.0 - (ty / 0.38);
            let a = (f32::from(spec.sheen_alpha) * s * s).round().clamp(0.0, 255.0) as u8;
            col = over(col, [255, 255, 255, a]);
        }

        // Crisp 1 px inner top highlight right below the top rim.
        if spec.border_top && spec.inner_top[3] > 0 && (1.0..2.2).contains(&py) && d <= -1.0 {
            col = over(col, spec.inner_top);
        }

        // 1 px luminous rim along the rounded outline (omitted on open tab edges).
        let skip_bottom = !spec.border_bottom && py >= hf - 1.2;
        let skip_top = !spec.border_top && py <= 1.2;
        if !skip_bottom && !skip_top {
            let rim_t = (d + 1.15).clamp(0.0, 1.0);
            if rim_t > 0.0 {
                let rim = [spec.rim[0], spec.rim[1], spec.rim[2], (f32::from(spec.rim[3]) * rim_t).round() as u8];
                col = over(col, rim);
            }
        }

        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Crops `(x, y, w, h)` from `src` into its own `RgbaImage`.
fn crop(src: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |dx, dy| *src.get_pixel(x + dx, y + dy))
}

/// A 9-slice rounded glass panel: 4 fixed corners, 4 stretched edges, 1 stretched centre.
pub struct NineSlice {
    cap: f32,
    parts: [Texture; 9],
}

impl NineSlice {
    fn bake(gpu: &Gpu, cap: u32, spec: SurfaceSpec) -> Self {
        let mid_w = 4;
        let mid_h = 32;
        let full = bake_surface(cap * 2 + mid_w, cap * 2 + mid_h, spec);
        let xs = [0, cap, cap + mid_w];
        let ws = [cap, mid_w, cap];
        let ys = [0, cap, cap + mid_h];
        let hs = [cap, mid_h, cap];
        let parts = std::array::from_fn(|i| {
            let row = i / 3;
            let col = i % 3;
            gpu.texture(&crop(&full, xs[col], ys[row], ws[col], hs[row]), false)
        });
        Self { cap: cap as f32, parts }
    }

    /// Draws the panel at `corner` with size `[w, h]`, clamping corners cleanly on tiny boxes.
    pub fn draw<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [w, h]: [f32; 2]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let s = self.cap.min((w * 0.5).floor()).min((h * 0.5).floor());
        let mw = (w - s * 2.0).max(0.0);
        let mh = (h - s * 2.0).max(0.0);
        let xs = [0.0, s, s + mw];
        let ws = [s, mw, s];
        let ys = [0.0, s, s + mh];
        let hs = [s, mh, s];
        for row in 0..3 {
            if hs[row] <= 0.0 {
                continue;
            }
            for col in 0..3 {
                if ws[col] <= 0.0 {
                    continue;
                }
                layer.sprites.push((&self.parts[row * 3 + col], offset(corner, [xs[col], ys[row]]), [ws[col], hs[row]]));
            }
        }
    }
}

/// A rounded pill bar baked horizontally as `[left_cap, gradient_middle, right_cap]` so ends stay circular at any width.
pub struct PillBar {
    parts: [Texture; 3],
}

impl PillBar {
    fn bake(gpu: &Gpu, left_rgb: [u8; 3], right_rgb: [u8; 3], alpha: u8, gloss: bool, rim: Option<[u8; 4]>) -> Self {
        let w = 128u32;
        let h = 16u32;
        let cap = h / 2;
        let img = bake_pill(w, h, left_rgb, right_rgb, alpha, gloss, rim);
        let parts = [
            gpu.texture(&crop(&img, 0, 0, cap, h), false),
            gpu.texture(&crop(&img, cap, 0, w - cap * 2, h), false),
            gpu.texture(&crop(&img, w - cap, 0, cap, h), false),
        ];
        Self { parts }
    }

    /// Draws the pill bar at `corner` with size `[w, h]`.
    pub fn draw<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [w, h]: [f32; 2]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let cap = (h * 0.5).min(w * 0.5);
        let mid = (w - cap * 2.0).max(0.0);
        layer.sprites.push((&self.parts[0], corner, [cap, h]));
        if mid > 0.0 {
            layer.sprites.push((&self.parts[1], offset(corner, [cap, 0.0]), [mid, h]));
        }
        layer.sprites.push((&self.parts[2], offset(corner, [w - cap, 0.0]), [cap, h]));
    }
}

/// Bakes a horizontal pill image `(w, h)` with circular ends, horizontal colour gradient, optional top gloss and rim.
fn bake_pill(w: u32, h: u32, left_rgb: [u8; 3], right_rgb: [u8; 3], alpha: u8, gloss: bool, rim: Option<[u8; 4]>) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let r = hf * 0.5;
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = rounded_box_sdf(px, py, wf, hf, [r; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }

        let tx = (px / wf).clamp(0.0, 1.0);
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = [lerp_u8(left_rgb[0], right_rgb[0], tx), lerp_u8(left_rgb[1], right_rgb[1], tx), lerp_u8(left_rgb[2], right_rgb[2], tx), alpha];

        if gloss && ty < 0.48 {
            let s = 1.0 - (ty / 0.48);
            let a = (82.0 * s).round().clamp(0.0, 255.0) as u8;
            col = over(col, [255, 255, 255, a]);
        }

        if let Some(rim_col) = rim {
            let rim_t = (d + 1.1).clamp(0.0, 1.0);
            if rim_t > 0.0 {
                let rcol = [rim_col[0], rim_col[1], rim_col[2], (f32::from(rim_col[3]) * rim_t).round() as u8];
                col = over(col, rcol);
            }
        }

        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Shared GPU textures for every Glass HUD panel, slot, tab, and bar.
pub struct Assets {
    /// Main translucent rounded glass panel (~65% alpha, luminous rim, soft top sheen).
    pub panel: NineSlice,
    /// Recessed dark rounded slot tile (hotbar slots, menu tiles, top-right RO/Vigrid icon tiles).
    pub slot: NineSlice,
    /// Hovered slot tile with a warm light-gold rim.
    pub slot_hover: NineSlice,
    /// Subtle gold-rimmed badge frame for the player's Job Icon on the status panel.
    pub job_frame: NineSlice,
    /// Compact rounded glass control button (hotbar +/-/switch, chat tools, minimap controls).
    pub button: NineSlice,
    pub button_hover: NineSlice,
    /// Recessed dark rounded text input field (chat input line).
    pub input: NineSlice,
    /// Attached top-rounded tabs (chat window).
    pub tab_active: NineSlice,
    pub tab_inactive: NineSlice,
    /// Small bottom-rounded toggle handle (menu drawer under Basic Info).
    pub bottom_tab: NineSlice,
    /// Pill bar track and gradient fills.
    pub track: PillBar,
    pub hp: PillBar,
    pub low: PillBar,
    pub sp: PillBar,
    pub ap: PillBar,
    pub gold: PillBar,
    /// Thin 1 px divider, scrollbar pieces, notification dots and chevron.
    pub divider: Texture,
    pub scroll_track: Texture,
    pub scroll_thumb: Texture,
    pub dot_red: Texture,
    pub dot_ice: Texture,
    pub arrow: Texture,
    pub caret: Texture,
    pub selection: Texture,
}

impl Assets {
    pub fn load(gpu: &Gpu) -> Self {
        let rim = [0xBE, 0xD6, 0xF6, 0x7A];
        let rim_soft = [0xBE, 0xD6, 0xF6, 0x52];
        let rim_gold = [0xF7, 0xE3, 0xAE, 0xCC];
        let inner = [0xFF, 0xFF, 0xFF, 0x2A];

        Self {
            panel: NineSlice::bake(
                gpu,
                9,
                SurfaceSpec {
                    top_fill: [0x10, 0x1C, 0x30, 0x9C],
                    bot_fill: [0x09, 0x11, 0x1F, 0xB4],
                    rim,
                    inner_top: inner,
                    sheen_alpha: 36,
                    radii: [7.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            slot: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x07, 0x0E, 0x1B, 0x9E],
                    bot_fill: [0x0A, 0x13, 0x24, 0xA8],
                    rim: [0xBE, 0xD6, 0xF6, 0x5C],
                    inner_top: [0x00, 0x00, 0x00, 0x38],
                    sheen_alpha: 0,
                    radii: [5.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            slot_hover: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x22, 0x26, 0x34, 0xB4],
                    bot_fill: [0x16, 0x1B, 0x29, 0xBC],
                    rim: rim_gold,
                    inner_top: [0xF7, 0xE3, 0xAE, 0x30],
                    sheen_alpha: 20,
                    radii: [5.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            job_frame: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x08, 0x0F, 0x1C, 0x86],
                    bot_fill: [0x0B, 0x14, 0x24, 0x94],
                    rim: [0xD7, 0xA9, 0x57, 0x99],
                    inner_top: [0xF7, 0xE3, 0xAE, 0x2C],
                    sheen_alpha: 18,
                    radii: [5.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            button: NineSlice::bake(
                gpu,
                6,
                SurfaceSpec {
                    top_fill: [0x14, 0x22, 0x3A, 0xA8],
                    bot_fill: [0x0B, 0x15, 0x26, 0xBC],
                    rim,
                    inner_top: inner,
                    sheen_alpha: 26,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            button_hover: NineSlice::bake(
                gpu,
                6,
                SurfaceSpec {
                    top_fill: [0x24, 0x31, 0x48, 0xC2],
                    bot_fill: [0x16, 0x21, 0x34, 0xCC],
                    rim: rim_gold,
                    inner_top: [0xF7, 0xE3, 0xAE, 0x38],
                    sheen_alpha: 30,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            input: NineSlice::bake(
                gpu,
                6,
                SurfaceSpec {
                    top_fill: [0x05, 0x0A, 0x14, 0xB0],
                    bot_fill: [0x07, 0x0D, 0x1A, 0xB8],
                    rim: [0xBE, 0xD6, 0xF6, 0x52],
                    inner_top: [0x00, 0x00, 0x00, 0x30],
                    sheen_alpha: 0,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            tab_active: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x14, 0x23, 0x3C, 0xAC],
                    bot_fill: [0x10, 0x1C, 0x30, 0xA2],
                    rim,
                    inner_top: inner,
                    sheen_alpha: 30,
                    radii: [5.0, 5.0, 0.0, 0.0],
                    border_bottom: false,
                    border_top: true,
                },
            ),
            tab_inactive: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x0A, 0x13, 0x24, 0x80],
                    bot_fill: [0x08, 0x10, 0x1E, 0x88],
                    rim: rim_soft,
                    inner_top: [0xFF, 0xFF, 0xFF, 0x12],
                    sheen_alpha: 12,
                    radii: [5.0, 5.0, 0.0, 0.0],
                    border_bottom: false,
                    border_top: true,
                },
            ),
            bottom_tab: NineSlice::bake(
                gpu,
                6,
                SurfaceSpec {
                    top_fill: [0x0C, 0x16, 0x28, 0xA8],
                    bot_fill: [0x09, 0x11, 0x1F, 0xB6],
                    rim,
                    inner_top: [0; 4],
                    sheen_alpha: 0,
                    radii: [0.0, 0.0, 5.0, 5.0],
                    border_bottom: true,
                    border_top: false,
                },
            ),
            track: PillBar::bake(gpu, [0x06, 0x0C, 0x18], [0x08, 0x0F, 0x1E], 0xBA, false, Some([0xBE, 0xD6, 0xF6, 0x4C])),
            hp: PillBar::bake(gpu, [0x27, 0x9E, 0x60], [0x5F, 0xD9, 0x8C], 0xF2, true, None),
            low: PillBar::bake(gpu, [0xB0, 0x3B, 0x3B], [0xE3, 0x63, 0x5E], 0xF2, true, None),
            sp: PillBar::bake(gpu, [0x27, 0x7A, 0xC2], [0x58, 0xC7, 0xEF], 0xF2, true, None),
            ap: PillBar::bake(gpu, [0x6B, 0x4C, 0xB5], [0xB4, 0x77, 0xE6], 0xF2, true, None),
            gold: PillBar::bake(gpu, [0xC4, 0x93, 0x3A], [0xF8, 0xE4, 0xA8], 0xF2, false, None),
            divider: gpu.solid([0xBE, 0xD6, 0xF6, 0x44]),
            scroll_track: gpu.solid([0x06, 0x0C, 0x18, 0x7E]),
            scroll_thumb: gpu.solid([0xBE, 0xD6, 0xF6, 0x9C]),
            dot_red: gpu.solid([0xEF, 0x57, 0x57, 0xFF]),
            dot_ice: gpu.solid([0xA3, 0xF4, 0xFF, 0xFF]),
            arrow: gpu.solid([0xDC, 0xE6, 0xF7, 0xE6]),
            caret: gpu.solid([0xF6, 0xF9, 0xFF, 0xFF]),
            selection: gpu.solid([0x58, 0x9E, 0xE0, 0x99]),
        }
    }

    /// Draws a rounded pill bar: dark track of `width`, filled by `filled` px with `fill` (clipped to `width`).
    pub fn draw_bar<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [width, height]: [f32; 2], filled: f32, fill: &'a PillBar) {
        self.track.draw(layer, corner, [width, height]);
        if filled >= 1.0 {
            fill.draw(layer, corner, [filled.min(width), height]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_surface_clears_outer_corners_and_keeps_translucent_interior() {
        let img = bake_surface(
            24,
            24,
            SurfaceSpec {
                top_fill: [0x10, 0x1C, 0x30, 0x9C],
                bot_fill: [0x09, 0x11, 0x1F, 0xB4],
                rim: [0xBE, 0xD6, 0xF6, 0x7A],
                inner_top: [0xFF, 0xFF, 0xFF, 0x2A],
                sheen_alpha: 36,
                radii: [7.0; 4],
                border_bottom: true,
                border_top: true,
            },
        );
        // The outermost corner pixel is transparent.
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        assert_eq!(img.get_pixel(23, 23)[3], 0);
        // The interior is visibly translucent (not opaque, not empty).
        let center = img.get_pixel(12, 12).0;
        assert!(center[3] > 120 && center[3] < 210, "expected translucent center, got alpha {}", center[3]);
        // Top-edge rim is brighter than the dark navy interior.
        let top_rim = img.get_pixel(12, 0).0;
        assert!(top_rim[2] > center[2], "expected luminous rim at top edge: rim={top_rim:?} center={center:?}");
    }

    #[test]
    fn pill_gradient_brightens_left_to_right_and_rounds_ends() {
        let img = bake_pill(128, 16, [0x27, 0x9E, 0x60], [0x5F, 0xD9, 0x8C], 0xF2, true, None);
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        assert_eq!(img.get_pixel(127, 15)[3], 0);
        let left = img.get_pixel(16, 10).0;
        let right = img.get_pixel(112, 10).0;
        assert!(right[1] > left[1], "expected horizontal green gradient: left={left:?} right={right:?}");
        // Upper third is brighter than lower third due to top gloss sheen.
        let upper = img.get_pixel(64, 2).0;
        let lower = img.get_pixel(64, 12).0;
        assert!(upper[0] > lower[0] && upper[2] > lower[2], "expected top sheen: upper={upper:?} lower={lower:?}");
    }

    #[test]
    fn top_tab_leaves_bottom_corners_square_and_open() {
        let img = bake_surface(
            24,
            24,
            SurfaceSpec {
                top_fill: [0x14, 0x23, 0x3C, 0xAC],
                bot_fill: [0x10, 0x1C, 0x30, 0xA2],
                rim: [0xBE, 0xD6, 0xF6, 0x7A],
                inner_top: [0xFF, 0xFF, 0xFF, 0x2A],
                sheen_alpha: 30,
                radii: [5.0, 5.0, 0.0, 0.0],
                border_bottom: false,
                border_top: true,
            },
        );
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        assert!(img.get_pixel(0, 23)[3] > 100);
        // Bottom middle has no bright rim line, matching interior fill closely.
        let bot = img.get_pixel(12, 23).0;
        let mid = img.get_pixel(12, 16).0;
        assert!(bot[2].abs_diff(mid[2]) < 15, "bottom edge should be seamless: bot={bot:?} mid={mid:?}");
    }
}
