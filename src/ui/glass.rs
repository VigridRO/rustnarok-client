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

/// Shared GPU textures for every Glass HUD panel, slot, tab, and bar.
pub struct Assets {
    /// Main translucent rounded glass panel (~65% alpha, luminous rim, soft top sheen).
    pub panel: NineSlice,
    /// Recessed dark rounded slot tile (hotbar slots, menu tiles, top-right RO/Vigrid icon tiles).
    pub slot: NineSlice,
    /// Hovered slot tile with a warm light-gold rim.
    pub slot_hover: NineSlice,
    /// Subtle tier-accented slot tiles for enchanted / graded gear on dark glass.
    pub slot_gold: NineSlice,
    pub slot_cyan: NineSlice,
    /// Character spotlight pedestal for the Glass Equipment window (pre-baked radial glow + floor ring).
    pub pedestal: Texture,
    /// Modern pill toggle switches (off, on) for dark glass footers.
    pub switch: [Texture; 2],
    /// Sleek 26 px top-rounded glass window header (matches `panel`'s 7 px top corners with a 1 px gold top hairline).
    pub header: NineSlice,
    /// Nano-Banana-inspired Hexagonal Crest + stepped navy/gold plate + pointed chevron bars for the Glass Status HUD.
    pub status_hud: StatusHud,
    /// Compact rounded glass control button (hotbar +/-/switch, chat tools, minimap controls).
    pub button: NineSlice,
    pub button_hover: NineSlice,
    /// Recessed dark rounded text input field (chat input line).
    pub input: NineSlice,
    /// Attached top-rounded tabs (chat window).
    pub tab_active: NineSlice,
    pub tab_inactive: NineSlice,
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
            slot_gold: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x12, 0x16, 0x24, 0xA8],
                    bot_fill: [0x0C, 0x11, 0x1E, 0xB4],
                    rim: [0xD7, 0xA9, 0x57, 0xB8],
                    inner_top: [0xF7, 0xE3, 0xAE, 0x26],
                    sheen_alpha: 14,
                    radii: [5.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            slot_cyan: NineSlice::bake(
                gpu,
                7,
                SurfaceSpec {
                    top_fill: [0x0B, 0x18, 0x2B, 0xA8],
                    bot_fill: [0x08, 0x12, 0x22, 0xB4],
                    rim: [0x70, 0xC6, 0xFF, 0xB0],
                    inner_top: [0xA3, 0xF4, 0xFF, 0x24],
                    sheen_alpha: 14,
                    radii: [5.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            pedestal: gpu.texture(&bake_pedestal(122, 194), false),
            switch: [gpu.texture(&bake_switch(false), false), gpu.texture(&bake_switch(true), false)],
            header: NineSlice::bake(
                gpu,
                9,
                SurfaceSpec {
                    top_fill: [0x1A, 0x2C, 0x4A, 0xEA],
                    bot_fill: [0x0D, 0x18, 0x2C, 0xEA],
                    rim: [0xD7, 0xA9, 0x57, 0xE6],
                    inner_top: [0xF7, 0xE3, 0xAE, 0x2E],
                    sheen_alpha: 24,
                    radii: [7.0, 7.0, 0.0, 0.0],
                    border_bottom: false,
                    border_top: true,
                },
            ),
            status_hud: StatusHud::load(gpu),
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

    /// Draws the modern 26 px rounded Glass window header (no 90s square dot on the left): gold-hairlined top bar,
    /// bold light-gold title, and two 15×15 rounded glass buttons (`−` and `×`) on the right.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_header<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        corner: [f32; 2],
        width: f32,
        height: f32,
        title: &str,
        minimize: [f32; 4],
        close: [f32; 4],
        cursor: [f32; 2],
    ) {
        self.header.draw(layer, corner, [width, height]);
        layer.sprites.push((&self.divider, offset(corner, [1.0, height - 1.0]), [width - 2.0, 1.0]));
        shadowed(layer, title.to_owned(), offset(corner, [11.0, ((height - 14.0) * 0.5).floor()]), GOLD_TEXT, true);

        // Minimize button (`−`)
        let min_at = offset(corner, [minimize[0], minimize[1]]);
        let min_hover = crate::contains(min_at, [minimize[2], minimize[3]], cursor);
        (if min_hover { &self.button_hover } else { &self.button }).draw(layer, min_at, [minimize[2], minimize[3]]);
        let bar_y = (minimize[3] * 0.5).floor();
        layer.sprites.push((&self.arrow, offset(min_at, [4.0, bar_y]), [minimize[2] - 8.0, 1.0]));

        // Close button (`×`)
        let cls_at = offset(corner, [close[0], close[1]]);
        let cls_hover = crate::contains(cls_at, [close[2], close[3]], cursor);
        (if cls_hover { &self.button_hover } else { &self.button }).draw(layer, cls_at, [close[2], close[3]]);
        let cx = (close[2] * 0.5).floor();
        let cy = (close[3] * 0.5).floor();
        for d in -3..=3 {
            let df = d as f32;
            layer.sprites.push((&self.arrow, offset(cls_at, [cx + df, cy + df]), [1.0, 1.0]));
            layer.sprites.push((&self.arrow, offset(cls_at, [cx + df, cy - df]), [1.0, 1.0]));
        }
    }
}

/// Pre-baked assets for the Hexagonal Crest + stepped navy/gold Status HUD (`basic_info.rs`).
pub struct StatusHud {
    /// Stepped chamfered navy/gold plates: `[2-bar, 3-bar]` for full and minimised states.
    pub plate_full: [Texture; 2],
    pub plate_mini: [Texture; 2],
    /// Pointed-top beveled gold hexagonal crest frames: full (`62×68`) and minimised (`44×48`).
    pub hex_full: Texture,
    pub hex_mini: Texture,
    /// Chamfered dark-navy gold-rimmed level shield badges: full (`40×17`) and minimised (`34×14`).
    pub lv_full: Texture,
    pub lv_mini: Texture,
    /// Pointed chevron bar left label caps: HP (emerald), SP (sapphire), AP (amethyst).
    pub caps: [Texture; 3],
    /// Pointed-right gold-outlined bar track.
    pub bar_track: Texture,
    /// Pointed chevron bar fills `[left_slant, middle_gradient, right_tip]` for HP, low-HP, SP, AP.
    pub fill_hp: [Texture; 3],
    pub fill_low: [Texture; 3],
    pub fill_sp: [Texture; 3],
    pub fill_ap: [Texture; 3],
    /// Pointed diamond-end gold EXP track and fill.
    pub exp_track: Texture,
    pub exp_fill: Texture,
    /// Chamfered bottom menu toggle tab (`54×14`).
    pub menu_tab: Texture,
    /// Small gold crown accent (`11×9`).
    pub crown: Texture,
}

pub const STATUS_HUD_WIDTH: f32 = 324.0;
pub const STATUS_HUD_FULL_H: [f32; 2] = [142.0, 164.0];
pub const STATUS_HUD_MINI_H: [f32; 2] = [76.0, 96.0];

/// Exact signed distance to a closed 2D polygon (`<= 0` inside, `> 0` outside).
fn poly_sdf(px: f32, py: f32, pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    let mut min_d2 = f32::INFINITY;
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let [ax, ay] = pts[j];
        let [bx, by] = pts[i];
        let ex = bx - ax;
        let ey = by - ay;
        let wx = px - ax;
        let wy = py - ay;
        let denom = ex * ex + ey * ey;
        let t = if denom > 1e-8 { ((wx * ex + wy * ey) / denom).clamp(0.0, 1.0) } else { 0.0 };
        let dx = wx - ex * t;
        let dy = wy - ey * t;
        min_d2 = min_d2.min(dx * dx + dy * dy);
        if (ay > py) != (by > py) {
            let x_int = ax + (py - ay) * ex / (by - ay);
            if px < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    let dist = min_d2.sqrt();
    if inside { -dist } else { dist }
}

/// Bakes the stepped chamfered tech-fantasy navy/gold status plate (`w × h`, with or without dark footer).
fn bake_status_plate(w: u32, h: u32, with_footer: bool) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let foot_y = if with_footer { hf - 23.0 } else { hf - 4.0 };
    // Stepped top-right shoulder + chamfered corners + bottom trapezoid footer.
    let outer: Vec<[f32; 2]> = if with_footer {
        vec![
            [32.0, 7.0],
            [218.0, 7.0],
            [231.0, 19.0],
            [304.0, 19.0],
            [wf - 4.0, 31.0],
            [wf - 4.0, foot_y - 11.0],
            [wf - 15.0, foot_y],
            [wf - 22.0, foot_y],
            [wf - 31.0, hf - 3.0],
            [42.0, hf - 3.0],
            [33.0, foot_y],
            [26.0, foot_y],
            [15.0, foot_y - 11.0],
            [15.0, 22.0],
        ]
    } else {
        vec![
            [24.0, 5.0],
            [218.0, 5.0],
            [230.0, 16.0],
            [306.0, 16.0],
            [wf - 4.0, 27.0],
            [wf - 4.0, hf - 14.0],
            [wf - 15.0, hf - 3.0],
            [28.0, hf - 3.0],
            [16.0, hf - 15.0],
            [16.0, 18.0],
        ]
    };
    // Subtle layered upper-right wing accent behind the stepped shoulder.
    let wing: [[f32; 2]; 4] =
        if with_footer { [[222.0, 11.0], [274.0, 11.0], [284.0, 21.0], [230.0, 21.0]] } else { [[222.0, 9.0], [272.0, 9.0], [282.0, 18.0], [230.0, 18.0]] };

    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &outer);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            let dw = poly_sdf(px, py, &wing);
            let wcov = (0.5 - dw).clamp(0.0, 1.0);
            if wcov <= 0.0 {
                return Rgba([0, 0, 0, 0]);
            }
            let mut wc = [0x12, 0x26, 0x42, 0xD4];
            let wrim = (dw + 1.3).clamp(0.0, 1.0);
            if wrim > 0.0 {
                wc = over(wc, [0x6B, 0xB8, 0xE8, (165.0 * wrim).round() as u8]);
            }
            wc[3] = (f32::from(wc[3]) * wcov).round() as u8;
            return Rgba(wc);
        }

        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if with_footer && py >= foot_y {
            lerp_rgba([0x07, 0x0E, 0x1C, 0xEC], [0x05, 0x0A, 0x15, 0xF0], ((py - foot_y) / 22.0).clamp(0.0, 1.0))
        } else if py < 66.0 && with_footer {
            lerp_rgba([0x16, 0x28, 0x45, 0xE2], [0x0D, 0x19, 0x2E, 0xE6], (py / 66.0).clamp(0.0, 1.0))
        } else {
            lerp_rgba([0x0E, 0x1B, 0x31, 0xE6], [0x09, 0x12, 0x22, 0xEC], ty)
        };

        // Soft top sheen across the upper header region.
        if py < 28.0 && d < -2.0 {
            let s = 1.0 - (py / 28.0);
            col = over(col, [255, 255, 255, (30.0 * s * s).round() as u8]);
        }

        // Subtle separator line above the footer trapezoid.
        if with_footer && (py - foot_y).abs() < 0.8 && d < -3.0 {
            col = over(col, [0xBE, 0xD6, 0xF6, 0x50]);
        }

        // Crisp double metallic bevel: outer gold rim -> dark ink channel -> inner slate-cyan line.
        if d > -1.8 {
            let t = ((d + 1.8) / 1.8).clamp(0.0, 1.0);
            let gold = if py < hf * 0.45 {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0xF7, 0xE3, 0xAE, 0xFF], 1.0 - (py / (hf * 0.45)).clamp(0.0, 1.0))
            } else {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0x92, 0x6B, 0x29, 0xFF], ((py - hf * 0.45) / (hf * 0.55)).clamp(0.0, 1.0))
            };
            col = over(col, [gold[0], gold[1], gold[2], (255.0 * t).round() as u8]);
        } else if d > -3.4 {
            col = over(col, [0x05, 0x0B, 0x18, 0xCC]);
        } else if d > -4.6 {
            let t = 1.0 - ((d + 4.0).abs() / 0.7).clamp(0.0, 1.0);
            let inner = if py < 36.0 { [0x82, 0xC8, 0xF5, (115.0 * t).round() as u8] } else { [0x90, 0xB0, 0xDC, (70.0 * t).round() as u8] };
            col = over(col, inner);
        }

        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes a pointed-top beveled gold hexagonal crest medallion (`w × h`).
fn bake_hex_crest(w: u32, h: u32) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let rx = wf * 0.47;
    let ry = hf * 0.48;
    let hex = |scale: f32| -> [[f32; 2]; 6] {
        std::array::from_fn(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_3;
            [cx + a.cos() * rx * scale, cy + a.sin() * ry * scale]
        })
    };
    let outer = hex(1.0);
    let inner = hex(0.84);
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d_out = poly_sdf(px, py, &outer);
        let cov = (0.5 - d_out).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let d_in = poly_sdf(px, py, &inner);
        let mut col = if d_in <= 0.0 {
            // Deep navy radial glow inside the crest behind the job icon.
            let dist = ((px - cx) / (rx * 0.84)).hypot((py - cy) / (ry * 0.84)).min(1.0);
            let base = lerp_rgba([0x1E, 0x35, 0x5E, 0xFA], [0x09, 0x12, 0x24, 0xFC], dist);
            let inner_rim = (d_in + 1.3).clamp(0.0, 1.0);
            if inner_rim > 0.0 { over(base, [0xD7, 0xA9, 0x57, (175.0 * inner_rim).round() as u8]) } else { base }
        } else {
            // Faceted antique gold metallic bevel frame (bright top-left, warm mid, deep bottom-right).
            let light = (((cx - px) / wf + (cy - py) / hf) * 0.7 + 0.5).clamp(0.0, 1.0);
            let mut g = if light > 0.5 {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0xFF, 0xF0, 0xC2, 0xFF], (light - 0.5) * 2.0)
            } else {
                lerp_rgba([0x7E, 0x5B, 0x20, 0xFF], [0xD7, 0xA9, 0x57, 0xFF], light * 2.0)
            };
            // Dark recessed groove midway through the gold bezel.
            if d_out < -2.2 && d_in > 1.2 {
                g = over(g, [0x08, 0x12, 0x24, 0xD8]);
            }
            // Crisp dark outer edge line.
            if d_out > -1.0 {
                g = over(g, [0x26, 0x1A, 0x0A, 0xAA]);
            }
            g
        };
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes a chamfered dark-navy gold-rimmed badge (`w × h`), used for the Base Level pill under the hex crest.
fn bake_chamfer_badge(w: u32, h: u32) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let c = (hf * 0.36).min(6.0);
    let pts = [[c, 1.0], [wf - c, 1.0], [wf - 1.0, hf * 0.5], [wf - c, hf - 1.0], [c, hf - 1.0], [1.0, hf * 0.5]];
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let mut col = lerp_rgba([0x17, 0x28, 0x44, 0xF8], [0x0A, 0x13, 0x24, 0xFA], (py / hf).clamp(0.0, 1.0));
        let rim = (d + 1.5).clamp(0.0, 1.0);
        if rim > 0.0 {
            col = over(col, [0xE3, 0xBA, 0x6B, (255.0 * rim).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes the pointed-left / slanted-right label cap for HP, SP, or AP (`42 × 18`).
fn bake_chevron_cap(tint: [u8; 3], rim: [u8; 3]) -> RgbaImage {
    let (w, h) = (42u32, 18u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[7.0, 1.0], [wf - 1.0, 1.0], [wf - 8.0, hf - 1.0], [7.0, hf - 1.0], [1.0, hf * 0.5]];
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let top = [tint[0].saturating_add(16), tint[1].saturating_add(16), tint[2].saturating_add(16), 0xE8];
        let bot = [tint[0] / 2, tint[1] / 2, tint[2] / 2, 0xF0];
        let mut col = lerp_rgba(top, bot, ty);
        let r = (d + 1.4).clamp(0.0, 1.0);
        if r > 0.0 {
            col = over(col, [rim[0], rim[1], rim[2], (220.0 * r).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes the slanted-left, pointed-right gold-outlined bar track (`242 × 18`).
fn bake_chevron_track() -> RgbaImage {
    let (w, h) = (242u32, 18u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[8.0, 1.0], [wf - 8.0, 1.0], [wf - 1.0, hf * 0.5], [wf - 8.0, hf - 1.0], [1.0, hf - 1.0]];
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let mut col = lerp_rgba([0x06, 0x0D, 0x1A, 0xE8], [0x0A, 0x15, 0x26, 0xE8], (py / hf).clamp(0.0, 1.0));
        let r = (d + 1.5).clamp(0.0, 1.0);
        if r > 0.0 {
            let gold = if py < hf * 0.5 { [0xEC, 0xC9, 0x7A, (235.0 * r).round() as u8] } else { [0xA8, 0x80, 0x38, (220.0 * r).round() as u8] };
            col = over(col, gold);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes a slanted-left, pointed-right luminous gradient fill split into `[left_slant, middle, right_tip]`.
fn bake_chevron_fill(gpu: &Gpu, left_rgb: [u8; 3], right_rgb: [u8; 3]) -> [Texture; 3] {
    let (w, h) = (236u32, 14u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[7.0, 0.5], [wf - 6.5, 0.5], [wf - 0.5, hf * 0.5], [wf - 6.5, hf - 0.5], [0.5, hf - 0.5]];
    let full = RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let tx = (px / wf).clamp(0.0, 1.0);
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = [lerp_u8(left_rgb[0], right_rgb[0], tx), lerp_u8(left_rgb[1], right_rgb[1], tx), lerp_u8(left_rgb[2], right_rgb[2], tx), 0xF8];
        // Crisp glossy upper glass highlight + subtle bright bottom rim.
        if ty < 0.45 {
            let s = 1.0 - (ty / 0.45);
            col = over(col, [255, 255, 255, (92.0 * s).round() as u8]);
        } else if ty > 0.82 {
            col = over(col, [255, 255, 255, 36]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    });
    let cap = 10u32;
    [
        gpu.texture(&crop(&full, 0, 0, cap, h), false),
        gpu.texture(&crop(&full, cap, 0, w - cap * 2, h), false),
        gpu.texture(&crop(&full, w - cap, 0, cap, h), false),
    ]
}

/// Bakes a thin diamond-ended bar (`w × h`) for the gold EXP progress bar.
fn bake_diamond_bar(w: u32, h: u32, left: [u8; 3], right: [u8; 3], rim: Option<[u8; 4]>, alpha: u8) -> RgbaImage {
    let (wf, hf) = (w as f32, h as f32);
    let tip = (hf * 0.65).min(5.0);
    let pts = [[tip, 0.5], [wf - tip, 0.5], [wf - 0.5, hf * 0.5], [wf - tip, hf - 0.5], [tip, hf - 0.5], [0.5, hf * 0.5]];
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let tx = (px / wf).clamp(0.0, 1.0);
        let mut col = [lerp_u8(left[0], right[0], tx), lerp_u8(left[1], right[1], tx), lerp_u8(left[2], right[2], tx), alpha];
        if let Some(rc) = rim {
            let r = (d + 1.1).clamp(0.0, 1.0);
            if r > 0.0 {
                col = over(col, [rc[0], rc[1], rc[2], (f32::from(rc[3]) * r).round() as u8]);
            }
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes the chamfered trapezoid bottom menu toggle tab (`54 × 14`).
fn bake_menu_chevron_tab() -> RgbaImage {
    let (w, h) = (54u32, 14u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[1.0, 0.0], [wf - 1.0, 0.0], [wf - 10.0, hf - 1.0], [10.0, hf - 1.0]];
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let mut col = lerp_rgba([0x10, 0x1E, 0x36, 0xEC], [0x07, 0x0F, 0x1E, 0xF2], (py / hf).clamp(0.0, 1.0));
        if py > 1.2 {
            let r = (d + 1.4).clamp(0.0, 1.0);
            if r > 0.0 {
                col = over(col, [0xC6, 0x9C, 0x4E, (220.0 * r).round() as u8]);
            }
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes a tiny crisp gold crown (`11 × 9`) for the character nameplate.
fn bake_crown() -> RgbaImage {
    let pattern = [".....#.....", "....###....", "#...###...#", "##.##.##.##", "###########", ".#########.", ".#########.", ".#########.", "..#######.."];
    RgbaImage::from_fn(11, 9, |x, y| {
        let ch = pattern[y as usize].as_bytes()[x as usize];
        if ch == b'#' {
            let top = if y < 4 {
                [0xFF, 0xEC, 0xB3, 0xFF]
            } else if y < 7 {
                [0xDF, 0xAF, 0x57, 0xFF]
            } else {
                [0xA8, 0x7A, 0x2C, 0xFF]
            };
            Rgba(top)
        } else {
            Rgba([0, 0, 0, 0])
        }
    })
}

impl StatusHud {
    fn load(gpu: &Gpu) -> Self {
        let tex = |img: RgbaImage| gpu.texture(&img, false);
        Self {
            plate_full: [
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_FULL_H[0] as u32, true)),
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_FULL_H[1] as u32, true)),
            ],
            plate_mini: [
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_MINI_H[0] as u32, false)),
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_MINI_H[1] as u32, false)),
            ],
            hex_full: tex(bake_hex_crest(62, 68)),
            hex_mini: tex(bake_hex_crest(44, 48)),
            lv_full: tex(bake_chamfer_badge(40, 16)),
            lv_mini: tex(bake_chamfer_badge(34, 14)),
            caps: [
                tex(bake_chevron_cap([0x1F, 0x6E, 0x48], [0x58, 0xD9, 0x92])),
                tex(bake_chevron_cap([0x1C, 0x55, 0x8A], [0x58, 0xC4, 0xF0])),
                tex(bake_chevron_cap([0x4E, 0x2E, 0x85], [0xBC, 0x82, 0xF2])),
            ],
            bar_track: tex(bake_chevron_track()),
            fill_hp: bake_chevron_fill(gpu, [0x1D, 0x8B, 0x50], [0x6E, 0xE6, 0x9A]),
            fill_low: bake_chevron_fill(gpu, [0xA8, 0x2E, 0x2E], [0xED, 0x64, 0x5E]),
            fill_sp: bake_chevron_fill(gpu, [0x1C, 0x6C, 0xB8], [0x67, 0xD8, 0xFA]),
            fill_ap: bake_chevron_fill(gpu, [0x62, 0x3A, 0xAD], [0xCB, 0x87, 0xFA]),
            exp_track: tex(bake_diamond_bar(180, 7, [0x08, 0x11, 0x20], [0x0C, 0x18, 0x2A], Some([0xC8, 0x9E, 0x52, 0xA8]), 0xE6)),
            exp_fill: tex(bake_diamond_bar(176, 5, [0xC9, 0x97, 0x3D], [0xFF, 0xEE, 0xB8], None, 0xFA)),
            menu_tab: tex(bake_menu_chevron_tab()),
            crown: tex(bake_crown()),
        }
    }

    /// Draws one pointed chevron bar (`cap` + `track` + proportional `fill`) at `corner` with total `[width, height]`.
    pub fn draw_chevron_bar<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        corner: [f32; 2],
        [width, height]: [f32; 2],
        cap: &'a Texture,
        fill: &'a [Texture; 3],
        share: f32,
    ) {
        let cap_w = (42.0 * (height / 18.0)).round();
        let track_x = cap_w - 6.0;
        let track_w = (width - track_x).max(20.0);
        layer.sprites.push((cap, corner, [cap_w, height]));
        layer.sprites.push((&self.bar_track, offset(corner, [track_x, 0.0]), [track_w, height]));
        let pad_y = 2.0;
        let fill_h = (height - pad_y * 2.0).max(4.0);
        let max_w = (track_w - 6.0).max(0.0);
        let fill_w = (max_w * share.clamp(0.0, 1.0)).round();
        if fill_w >= 2.0 {
            let end = (10.0 * (fill_h / 14.0)).min(fill_w * 0.5);
            let mid = (fill_w - end * 2.0).max(0.0);
            let fx = track_x + 3.0;
            layer.sprites.push((&fill[0], offset(corner, [fx, pad_y]), [end, fill_h]));
            if mid > 0.0 {
                layer.sprites.push((&fill[1], offset(corner, [fx + end, pad_y]), [mid, fill_h]));
            }
            layer.sprites.push((&fill[2], offset(corner, [fx + fill_w - end, pad_y]), [end, fill_h]));
        }
    }
}

/// Procedural navy-and-gold window chrome shared by all stock windows under the Glass skin (matches `DESIGN.md` and
/// `examples/vigrid_skin.rs`, baked directly to RGBA so an empty `Skin/Glass` folder needs no generated `.bmp` files).
pub struct ChromeTextures {
    pub title: [Texture; 3],
    pub buttons: [[Texture; 2]; 3],
    pub footers: [[Texture; 3]; 2],
    pub scroll_arrows: [Texture; 2],
    pub scroll_track: Texture,
    pub scroll_thumb: [Texture; 3],
    pub text_buttons: [[Texture; 3]; 4],
}

const C_INK: [u8; 4] = [0x05, 0x0B, 0x18, 0xFF];
const C_PANEL: [u8; 4] = [0x0D, 0x1A, 0x2F, 0xFF];
const C_LIT: [u8; 4] = [0x1C, 0x2E, 0x4F, 0xFF];
const C_HOVER: [u8; 4] = [0x24, 0x39, 0x5F, 0xFF];
const C_GOLD: [u8; 4] = [0xD7, 0xA9, 0x57, 0xFF];
const C_GOLD_BRIGHT: [u8; 4] = [0xF7, 0xE3, 0xAE, 0xFF];
const C_GOLD_DEEP: [u8; 4] = [0x8A, 0x62, 0x22, 0xFF];
const C_MUTED: [u8; 4] = [0xA7, 0xB2, 0xC5, 0xFF];
const C_DIM: [u8; 4] = [0x7F, 0x8D, 0xA6, 0xFF];
const C_TEXT: [u8; 4] = [0xF3, 0xF5, 0xFA, 0xFF];
const C_FOOTER: [u8; 4] = [0xE4, 0xE9, 0xF1, 0xFF];
const C_TRACK: [u8; 4] = [0xE1, 0xE6, 0xEE, 0xFF];
const C_RULE: [u8; 4] = [0xC6, 0xCF, 0xDD, 0xFF];
const C_DISABLED: [u8; 4] = [0xE6, 0xE9, 0xEF, 0xFF];
const C_WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const C_CLEAR: [u8; 4] = [0, 0, 0, 0];

fn fill_rgba(w: u32, h: u32, colour: [u8; 4], draw: impl FnOnce(&mut RgbaImage)) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(w, h, Rgba(colour));
    draw(&mut img);
    img
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, colour: [u8; 4]) {
    for py in y..(y + h).min(img.height()) {
        for px in x..(x + w).min(img.width()) {
            img.put_pixel(px, py, Rgba(colour));
        }
    }
}

fn put(img: &mut RgbaImage, x: u32, y: u32, colour: [u8; 4]) {
    if x < img.width() && y < img.height() {
        img.put_pixel(x, y, Rgba(colour));
    }
}

fn round_cut(img: &mut RgbaImage, left: bool, top: bool) {
    let x = |dx: u32| if left { dx } else { img.width() - 1 - dx };
    let y = |dy: u32| if top { dy } else { img.height() - 1 - dy };
    for (px, py) in [(x(0), y(0)), (x(1), y(0)), (x(0), y(1))] {
        img.put_pixel(px, py, Rgba(C_CLEAR));
    }
}

fn chrome_title_piece(round_left: bool, round_right: bool) -> RgbaImage {
    fill_rgba(12, 17, C_PANEL, |img| {
        fill_rect(img, 0, 0, 12, 1, C_GOLD);
        fill_rect(img, 0, 1, 12, 1, C_LIT);
        fill_rect(img, 0, 16, 12, 1, C_INK);
        if round_left {
            round_cut(img, true, true);
            put(img, 1, 1, C_GOLD);
            put(img, 0, 2, C_GOLD_DEEP);
        }
        if round_right {
            round_cut(img, false, true);
            put(img, 10, 1, C_GOLD);
            put(img, 11, 2, C_GOLD_DEEP);
        }
    })
}

fn chrome_title_button(kind: usize, hovered: bool) -> RgbaImage {
    fill_rgba(11, 11, C_CLEAR, |img| {
        if hovered {
            fill_rect(img, 2, 1, 7, 9, C_HOVER);
            fill_rect(img, 1, 2, 9, 7, C_HOVER);
        }
        let ink = if hovered { C_GOLD_BRIGHT } else { C_MUTED };
        match kind {
            0 => {
                fill_rect(img, 3, 3, 5, 1, ink);
                fill_rect(img, 3, 7, 5, 1, ink);
                fill_rect(img, 3, 3, 1, 5, ink);
                fill_rect(img, 7, 3, 1, 5, ink);
            }
            1 => fill_rect(img, 3, 6, 5, 2, ink),
            _ => {
                for step in 0..5 {
                    put(img, 3 + step, 3 + step, ink);
                    put(img, 7 - step, 3 + step, ink);
                    put(img, 4 + step.min(3), 3 + step, ink);
                    put(img, 6 - step.min(3), 3 + step, ink);
                }
            }
        }
    })
}

fn chrome_footer_piece(part: usize, height: u32) -> RgbaImage {
    fill_rgba(21, height, C_FOOTER, |img| {
        fill_rect(img, 0, 0, 21, 1, C_RULE);
        fill_rect(img, 0, height - 1, 21, 1, C_PANEL);
        if part == 0 {
            fill_rect(img, 0, 0, 1, height, C_PANEL);
            round_cut(img, true, false);
            put(img, 1, height - 2, C_PANEL);
        } else if part == 2 {
            fill_rect(img, 20, 0, 1, height, C_PANEL);
            round_cut(img, false, false);
            put(img, 19, height - 2, C_PANEL);
        }
    })
}

fn chrome_scroll_arrow(up: bool) -> RgbaImage {
    fill_rgba(13, 13, C_CLEAR, |img| {
        fill_rect(img, 1, 1, 11, 11, C_PANEL);
        for (l, t) in [(true, true), (false, true), (true, false), (false, false)] {
            round_cut(img, l, t);
        }
        for row in 0..4 {
            for thick in 0..2 {
                let y = if up { 4 + row + thick } else { 8 - row - thick };
                put(img, 6 - row, y, C_TEXT);
                put(img, 6 + row, y, C_TEXT);
            }
        }
    })
}

fn chrome_scroll_track() -> RgbaImage {
    fill_rgba(13, 13, C_TRACK, |img| {
        fill_rect(img, 0, 0, 1, 13, C_RULE);
        fill_rect(img, 12, 0, 1, 13, C_RULE);
    })
}

fn chrome_thumb_cap(top: bool) -> RgbaImage {
    fill_rgba(13, 4, C_CLEAR, |img| {
        for (row, (x, width)) in [(4, 5), (3, 7), (2, 9), (2, 9)].into_iter().enumerate() {
            let y = if top { row as u32 } else { 3 - row as u32 };
            fill_rect(img, x, y, width, 1, C_PANEL);
        }
        fill_rect(img, 5, if top { 1 } else { 2 }, 3, 1, C_GOLD);
    })
}

fn chrome_text_button(part: usize, fill_col: [u8; 4], edge: [u8; 4], shade: Option<[u8; 4]>) -> RgbaImage {
    fill_rgba(6, 20, fill_col, |img| {
        fill_rect(img, 0, 0, 6, 1, edge);
        fill_rect(img, 0, 19, 6, 1, edge);
        if let Some(shade) = shade {
            fill_rect(img, 0, 18, 6, 1, shade);
        }
        if part == 0 {
            fill_rect(img, 0, 0, 1, 20, edge);
            round_cut(img, true, true);
            round_cut(img, true, false);
            put(img, 1, 1, edge);
            put(img, 1, 18, edge);
        } else if part == 2 {
            fill_rect(img, 5, 0, 1, 20, edge);
            round_cut(img, false, true);
            round_cut(img, false, false);
            put(img, 4, 1, edge);
            put(img, 4, 18, edge);
        }
    })
}

/// Bakes a character showcase pedestal: rounded dark glass recessed stage with a soft radial spotlight halo and
/// glowing gold floor ring under the character's feet.
fn bake_pedestal(w: u32, h: u32) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let halo_cy = hf * 0.48;
    let ring_cy = hf - 36.0;
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = rounded_box_sdf(px, py, wf, hf, [6.0; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = lerp_rgba([0x07, 0x0E, 0x1B, 0x8C], [0x05, 0x0A, 0x14, 0xAE], ty);

        // Soft atmospheric blue-slate spotlight behind the character.
        let hx = (px - cx) / (wf * 0.48);
        let hy = (py - halo_cy) / (hf * 0.42);
        let hdist = hx.hypot(hy);
        if hdist < 1.0 {
            let s = (1.0 - hdist).powf(1.8);
            col = over(col, [0x70, 0xA4, 0xE8, (54.0 * s).round() as u8]);
        }

        // Elliptical golden floor glow + thin ring where the character stands.
        let rx = (px - cx) / 40.0;
        let ry = (py - ring_cy) / 9.5;
        let rdist = rx.hypot(ry);
        if rdist < 1.08 {
            let glow = (1.0 - rdist.min(1.0)).powf(1.4);
            col = over(col, [0xD7, 0xA9, 0x57, (78.0 * glow).round() as u8]);
            let ring_band = (1.0 - (rdist - 0.94).abs() / 0.14).clamp(0.0, 1.0);
            if ring_band > 0.0 {
                col = over(col, [0xF7, 0xE3, 0xAE, (96.0 * ring_band).round() as u8]);
            }
        }

        // Subtle 1 px frosted rim.
        let rim_t = (d + 1.1).clamp(0.0, 1.0);
        if rim_t > 0.0 {
            col = over(col, [0xBE, 0xD6, 0xF6, (72.0 * rim_t).round() as u8]);
        }

        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes a compact 28×14 modern pill toggle switch (knob left when off, glowing green knob right when on).
fn bake_switch(on: bool) -> RgbaImage {
    let (w, h) = (28u32, 14u32);
    let (wf, hf) = (w as f32, h as f32);
    let knob_x = if on { wf - 7.0 } else { 7.0 };
    let knob_y = hf * 0.5;
    let fill = if on { [0x2D, 0x9C, 0x58, 0xB8] } else { [0x14, 0x20, 0x36, 0xB0] };
    let rim = if on { [0x5F, 0xD9, 0x8C, 0xD0] } else { [0xBE, 0xD6, 0xF6, 0x6C] };
    let knob_col = if on { [0x92, 0xF5, 0xB6, 0xFF] } else { [0xC4, 0xD2, 0xE8, 0xF0] };
    RgbaImage::from_fn(w, h, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let d = rounded_box_sdf(px, py, wf, hf, [hf * 0.5; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let mut col = fill;
        let rim_t = (d + 1.1).clamp(0.0, 1.0);
        if rim_t > 0.0 {
            col = over(col, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * rim_t).round() as u8]);
        }
        let kd = (px - knob_x).hypot(py - knob_y) - 4.3;
        let kcov = (0.5 - kd).clamp(0.0, 1.0);
        if kcov > 0.0 {
            col = over(col, [knob_col[0], knob_col[1], knob_col[2], (f32::from(knob_col[3]) * kcov).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        Rgba(col)
    })
}

/// Bakes every shared window-chrome texture in Vigrid's navy-and-gold palette for the Glass skin.
pub fn bake_chrome(gpu: &Gpu) -> ChromeTextures {
    let tex = |img: RgbaImage| gpu.texture(&img, false);
    let looks = [(C_WHITE, C_PANEL, Some(C_RULE)), (C_GOLD_BRIGHT, C_GOLD_DEEP, Some(C_GOLD)), (C_GOLD, C_GOLD_DEEP, None), (C_DISABLED, C_DIM, None)];
    ChromeTextures {
        title: [tex(chrome_title_piece(true, false)), tex(chrome_title_piece(false, false)), tex(chrome_title_piece(false, true))],
        buttons: std::array::from_fn(|kind| [tex(chrome_title_button(kind, false)), tex(chrome_title_button(kind, true))]),
        footers: [21, 29].map(|h| std::array::from_fn(|part| tex(chrome_footer_piece(part, h)))),
        scroll_arrows: [tex(chrome_scroll_arrow(true)), tex(chrome_scroll_arrow(false))],
        scroll_track: tex(chrome_scroll_track()),
        scroll_thumb: [tex(chrome_thumb_cap(true)), tex(fill_rgba(13, 4, C_CLEAR, |img| fill_rect(img, 2, 0, 9, 4, C_PANEL))), tex(chrome_thumb_cap(false))],
        text_buttons: looks.map(|(fill_col, edge, shade)| std::array::from_fn(|part| tex(chrome_text_button(part, fill_col, edge, shade)))),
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
    fn chevron_cap_and_track_keep_pointed_tips_and_transparent_corners() {
        let cap = bake_chevron_cap([0x1F, 0x6E, 0x48], [0x58, 0xD9, 0x92]);
        assert_eq!(cap.get_pixel(0, 0)[3], 0);
        assert!(cap.get_pixel(2, 9)[3] > 180);
        let track = bake_chevron_track();
        assert_eq!(track.get_pixel(0, 0)[3], 0);
        assert_eq!(track.get_pixel(241, 0)[3], 0);
        assert!(track.get_pixel(120, 9)[3] > 200);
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

    #[test]
    fn chrome_title_bar_has_gold_hairline_navy_body_and_rounded_caps() {
        let left = chrome_title_piece(true, false);
        assert_eq!(left.get_pixel(0, 0).0, C_CLEAR);
        assert_eq!(left.get_pixel(1, 1).0, C_GOLD);
        assert_eq!(left.get_pixel(6, 0).0, C_GOLD);
        assert_eq!(left.get_pixel(6, 1).0, C_LIT);
        assert_eq!(left.get_pixel(6, 8).0, C_PANEL);
        assert_eq!(left.get_pixel(6, 16).0, C_INK);
    }

    #[test]
    fn hex_crest_and_stepped_plate_keep_transparent_corners_and_gold_rim() {
        let hex = bake_hex_crest(62, 68);
        assert_eq!(hex.get_pixel(0, 0)[3], 0);
        assert!(hex.get_pixel(31, 34)[3] > 220);
        let plate = bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_FULL_H[1] as u32, true);
        // Upper-right stepped cutout stays transparent outside the stepped shoulder.
        assert_eq!(plate.get_pixel(310, 4)[3], 0);
        // Interior navy stays rich and opaque enough over bright grass.
        assert!(plate.get_pixel(150, 90)[3] > 210);
    }
}
