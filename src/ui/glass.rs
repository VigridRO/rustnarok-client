//! Shared translucent glass HUD primitives (`window::glass()`): 9-slice rounded panels with a frosted rim and top sheen,
//! recessed icon/hotkey slots, attached tabs, and smooth gradient pill bars. Every texture is baked once on the CPU at
//! startup (`Assets::load`) so runtime drawing is plain GPU quads with zero per-frame CPU work.

use image::{Rgba, RgbaImage};

use crate::render::{Gpu, Texture};
use crate::{Layer, offset};

mod atlas_art;
mod book_art;
mod book_scene;
mod cart_art;
mod cash_art;
pub(crate) mod cast_art;
mod chart_art;
mod db_art;
mod deal_art;
mod door_art;
mod pet_art;
mod quest_art;
mod tip_art;
pub use atlas_art::{ATLAS_BEAD, ATLAS_DOT, ATLAS_PIN, ATLAS_RING, AtlasArt, WAY_MARK, WAY_TURNS, erase_boxes, night_map, way_mark};
pub use book_art::{
    BOOK_CIRCLE, BOOK_GROVE, BOOK_HALL, BOOK_HEADER_H, BOOK_MARK, BOOK_NIGHT, BOOK_NODE, BOOK_SEAL, BOOK_TAG, BookArt, COMPASS, Tint, book_buttons, radar,
};
pub use cart_art::{CART_BAR, CART_GRIP, CART_SLOT, CartArt};
pub use cash_art::{CASH_BANNER, CASH_CARD, CASH_LINE, CASH_SHOWCASE, CashArt, CashTier};
pub use chart_art::{CHART, chart};
pub use db_art::{DB_HERO, DB_PIN, DB_PIN_TIP, DbArt, DbIcon};
pub use deal_art::{BADGE, DealArt, DealIcon, GLOW};
pub use door_art::{DOOR_ICON, DOOR_SWITCH, DoorArt, DoorIcon, LOADS, SERVER_TILE};
pub use pet_art::{PET_FRAME, PET_PAW, PetArt};
pub use quest_art::{QUEST_FEET, QUEST_STAGE, QuestArt};
pub use tip_art::{SCHOLAR, TipArt, TipIcon};

/// Text colours on translucent dark glass, paired with `SHADOW` so every glyph reads clearly over bright maps.
pub const TEXT: [u8; 3] = [0xF6, 0xF9, 0xFF];
pub const MUTED: [u8; 3] = [0xC4, 0xD2, 0xE8];
pub const GOLD_TEXT: [u8; 3] = [0xF7, 0xE3, 0xAE];
pub const HEAVY_TEXT: [u8; 3] = [0xFF, 0x7A, 0x72];
pub const SHADOW: [u8; 3] = [0x05, 0x0B, 0x18];
/// A switched-off button's label.
pub const DISABLED: [u8; 3] = [0x6C, 0x84, 0xA4];

/// A 1 px drop-shadowed label so text stays sharp over sunlit map backgrounds showing through translucent glass.
pub fn shadowed(layer: &mut Layer<'_>, text: String, place: [f32; 2], colour: [u8; 3], bold: bool) {
    for (shift, colour) in [(1.0, SHADOW), (0.0, colour)] {
        if bold {
            layer.bold.push(layer.texts.len());
        }
        layer.texts.push((text.clone(), [place[0] + shift, place[1] + shift], colour));
    }
}

/// `text` cut to `width` with "..." as it's drawn in bold, which is wider than `window::fit` measures.
pub fn fit_bold(font: &rustnarok_client::text::Font, text: &str, width: f32) -> String {
    if font.ui_bold_width(text) <= width {
        return text.to_owned();
    }
    let mut cut = text.to_owned();
    while !cut.is_empty() && font.ui_bold_width(&format!("{cut}...")) > width {
        cut.pop();
    }
    format!("{}...", cut.trim_end())
}

/// Adapts classic RO `^RRGGBB` text colours (authored for white backgrounds) so they stay vibrant and effortlessly
/// legible on dark midnight-navy Glass surfaces: black becomes crisp Glass white, dark greys become luminous silver,
/// and dark saturated hues (like `^0000FF` or `^006600`) lift to clear bright tones while preserving hue.
pub fn adapt_text_color([r, g, b]: [u8; 3]) -> [u8; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max < 36 {
        return TEXT;
    }
    let luma = (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)).round() as u8;
    if max - min < 26 {
        // Neutral grey: map dark/mid greys to cool ice-silver (`#A8BED8`..`#ECF2FA`).
        if luma < 172 {
            let t = f32::from(luma) / 172.0;
            return [lerp_u8(0x9C, 0xD8, t), lerp_u8(0xB2, 0xE4, t), lerp_u8(0xCE, 0xF4, t)];
        }
        return [r, g, b];
    }
    if luma >= 150 {
        return [r, g, b];
    }
    // Lift dark saturated colours cleanly toward bright pastel/neon legibility while keeping their hue unmistakable.
    let lift = ((165.0 - f32::from(luma)) / 165.0).clamp(0.0, 0.72);
    [lerp_u8(r, 255, lift * 0.72), lerp_u8(g, 255, lift * 0.72), lerp_u8(b, 255, lift * 0.72)]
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

/// Physical-to-logical supersampling factor for all Glass procedural UI textures (2× = 4× pixel density + linear filter).
const HD: u32 = 2;

/// Bakes a 2× HD rounded glass panel of logical size `(w, h)` with anti-aliased corners, frosted rim, and top sheen.
fn bake_surface(w: u32, h: u32, spec: SurfaceSpec) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    ssaa_image(w, h, |px, py| {
        let d = rounded_box_sdf(px, py, wf, hf, spec.radii);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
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
        col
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
        let p_cap = cap * HD;
        let p_mid_w = mid_w * HD;
        let p_mid_h = mid_h * HD;
        let xs = [0, p_cap, p_cap + p_mid_w];
        let ws = [p_cap, p_mid_w, p_cap];
        let ys = [0, p_cap, p_cap + p_mid_h];
        let hs = [p_cap, p_mid_h, p_cap];
        let parts = std::array::from_fn(|i| {
            let row = i / 3;
            let col = i % 3;
            gpu.texture_hd(&crop(&full, xs[col], ys[row], ws[col], hs[row]), HD as f32)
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
    /// Subtle cyan-accented slot tile for mid-tier enchanted / graded gear on dark glass.
    pub slot_cyan: NineSlice,
    /// Character spotlight pedestal for the Glass Equipment window (pre-baked chamfered gold frame + concentric rings).
    pub pedestal: Texture,
    /// The Damage tab's: the preview's stage, the four directions' arrows and a crossed-out eye.
    pub stage: Texture,
    pub ways: [Texture; 4],
    pub eye_off: Texture,
    /// The skin's own crest at an icon's size, if it has one.
    pub crest: Option<Texture>,
    /// Character select's cards, light, start button and arrows.
    pub char_art: CharArt,
    pub shop_art: ShopArt,
    /// Modern pill toggle switches (off, on) for dark glass footers.
    pub switch: [Texture; 2],
    /// The Equipment window's, a size up.
    pub equip_switch: [Texture; 2],
    /// Nano-Banana-inspired Hexagonal Crest + stepped navy/gold plate + pointed chevron bars for the Glass Status HUD.
    pub status_hud: StatusHud,
    /// Shared Vigrid tech-fantasy chamfered navy/gold window frame, shield banner, stat rows, pills & raise buttons.
    pub tech: TechWindow,
    pub item_card: ItemCardArt,
    pub guide: GuideArt,
    pub tip: TipArt,
    pub quest: QuestArt,
    pub deal: DealArt,
    pub cart: CartArt,
    pub door: DoorArt,
    pub pet: PetArt,
    pub db: DbArt,
    pub book: BookArt,
    pub atlas: AtlasArt,
    pub cash: CashArt,
    pub log: LogArt,
    /// Cinematic Vigrid Glass loading screen assets (vignette, diamond-chamfered progress bar, animated shimmer, crest).
    pub loading: LoadingAssets,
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
    /// Sleek Glass under-feet unit gauges (`[border, bg, hp_ok, hp_low, sp, hunger, ap]`).
    pub unit_bars: [Texture; 7],
    /// Sleek Glass monster HP bar (`[border, bg, hp_ok, hp_low]`).
    pub monster_bars: [Texture; 4],
    /// Luminous ice-cyan cast bar fill and warm gold combo bar fill.
    pub cast_fill: Texture,
    pub combo_fill: Texture,
    /// The skill cast bar, and the pictures of a cast's own look (none when the skin lacks one).
    pub cast_bar: cast_art::CastBar,
    pub cast_fx: Option<crate::cast_fx::Art>,
    /// Status buff bottom progress strip (ice-cyan normal, warm coral-red in final 60s).
    pub buff_bar_ok: Texture,
    pub buff_bar_low: Texture,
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
            pedestal: gpu.texture_hd(&bake_pedestal(146, 212), HD as f32),
            stage: gpu.texture_hd(&bake_pedestal(240, 160), HD as f32),
            ways: [0, 1, 2, 3].map(|way| gpu.texture_hd(&bake_way(way), HD as f32)),
            eye_off: gpu.texture_hd(&bake_eye_off(), HD as f32),
            crest: skin_image("crest.png").and_then(|image| shrink(&image, 16, 15)).map(|image| gpu.texture_hd(&image, HD as f32)),
            char_art: CharArt::load(gpu),
            shop_art: ShopArt::load(gpu),
            switch: [false, true].map(|on| gpu.texture_hd(&bake_switch(on, [28, 14]), HD as f32)),
            equip_switch: [false, true].map(|on| gpu.texture_hd(&bake_switch(on, [36, 18]), HD as f32)),
            status_hud: StatusHud::load(gpu),
            tech: TechWindow::load(gpu),
            item_card: ItemCardArt::load(gpu),
            guide: GuideArt::load(gpu),
            tip: TipArt::load(gpu),
            quest: QuestArt::load(gpu),
            deal: DealArt::load(gpu),
            cart: CartArt::load(gpu),
            door: DoorArt::load(gpu),
            pet: PetArt::load(gpu),
            db: DbArt::load(gpu),
            book: BookArt::load(gpu),
            atlas: AtlasArt::load(gpu),
            cash: CashArt::load(gpu),
            log: LogArt::load(gpu),
            loading: LoadingAssets::load(gpu),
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
            dot_red: gpu.texture_hd(&bake_dot_red(), HD as f32),
            dot_ice: gpu.solid([0xA3, 0xF4, 0xFF, 0xFF]),
            arrow: gpu.solid([0xDC, 0xE6, 0xF7, 0xE6]),
            caret: gpu.solid([0xF6, 0xF9, 0xFF, 0xFF]),
            selection: gpu.solid([0x58, 0x9E, 0xE0, 0x99]),
            unit_bars: [
                gpu.solid([0x28, 0x39, 0x56, 0xEE]),
                gpu.solid([0x06, 0x0B, 0x16, 0xE0]),
                gpu.solid([0x3C, 0xD6, 0x82, 0xFF]),
                gpu.solid([0xEB, 0x4E, 0x56, 0xFF]),
                gpu.solid([0x3E, 0xB8, 0xFA, 0xFF]),
                gpu.solid([0xF2, 0xB8, 0x4B, 0xFF]),
                gpu.solid([0xA6, 0x70, 0xF5, 0xFF]),
            ],
            monster_bars: [
                gpu.solid([0x3D, 0x26, 0x30, 0xEE]),
                gpu.solid([0x0A, 0x08, 0x12, 0xE0]),
                gpu.solid([0xF0, 0x6E, 0x48, 0xFF]),
                gpu.solid([0xEB, 0x36, 0x48, 0xFF]),
            ],
            cast_bar: cast_art::CastBar::load(gpu),
            cast_fx: crate::cast_fx::Art::load(gpu),
            cast_fill: gpu.solid([0x5E, 0xDC, 0xFF, 0xFF]),
            combo_fill: gpu.solid([0xF5, 0xC8, 0x5B, 0xFF]),
            buff_bar_ok: gpu.solid([0x5E, 0xD4, 0xFF, 0xF2]),
            buff_bar_low: gpu.solid([0xFF, 0x66, 0x4A, 0xFF]),
        }
    }
}

/// Truncates `text` with `"..."` so its rendered width fits inside `max_width` pixels.
pub fn fit_text(text: &str, max_width: f32, font: &rustnarok_client::text::Font) -> String {
    if font.width(text) <= max_width {
        return text.to_owned();
    }
    let ellipsis = "...";
    let budget = (max_width - font.width(ellipsis)).max(0.0);
    let mut out = String::new();
    for ch in text.chars() {
        out.push(ch);
        if font.width(&out) > budget {
            out.pop();
            break;
        }
    }
    out.push_str(ellipsis);
    out
}

/// Pre-baked 2× HD assets for the animated Glass loading screen and smooth map arrival fade.
pub struct LoadingAssets {
    /// Bottom dark-navy vignette (`16×128`, linear-filtered) keeping text legible over any loading illustration.
    pub vignette: Texture,
    /// Diamond-chamfered gold-rimmed progress bar trough (`cap = 10`).
    pub bar_track: NineSlice,
    /// Luminous sapphire-to-cyan-to-gold pointed progress bar fill (`[left, mid, right]`).
    pub bar_fill: [Texture; 3],
    /// Diagonal specular light ribbon swept smoothly across the filled progress bar.
    pub bar_shimmer: Texture,
    /// Glowing antique-gold + ice-cyan diamond crest (`18×18` logical).
    pub crest: Texture,
    /// Horizontal hairline fading from antique gold on the left to soft ice-cyan on the right.
    pub rule: Texture,
    /// Deep midnight-navy curtain for smooth map arrival fade-out.
    pub fade: Texture,
    /// The skin's own login background (`login.jpg`).
    pub login: Option<Texture>,
}

impl LoadingAssets {
    fn load(gpu: &Gpu) -> Self {
        let tex = |img: RgbaImage| gpu.texture_hd(&img, HD as f32);
        Self {
            vignette: gpu.texture(&bake_loading_vignette(), true),
            bar_track: NineSlice { cap: 6.0, parts: slice_nine(gpu, &bake_loading_track(), 6) },
            bar_fill: bake_loading_fill(gpu),
            bar_shimmer: tex(bake_loading_shimmer()),
            crest: tex(skin_image("crest.png").and_then(|image| shrink(&image, 26, 24)).unwrap_or_else(bake_loading_crest)),
            rule: gpu.texture(&bake_loading_rule(), true),
            fade: gpu.solid([0x04, 0x09, 0x14, 0xFF]),
            login: skin_image("login.jpg").map(|image| gpu.picture(&image)),
        }
    }

    /// Draws the diamond-chamfered Glass loading progress bar at `corner` (`[width, height]`), filled to `progress`
    /// (`0.0..=1.0`), with an animated cyan-white specular shimmer sweeping across the filled segment (`phase` in `0..1`).
    pub fn draw_bar<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [width, height]: [f32; 2], progress: f32, phase: f32) {
        self.bar_track.draw(layer, corner, [width, height]);
        let share = progress.clamp(0.0, 1.0);
        let pad_x = 3.0;
        let pad_y = 2.0;
        let inner_w = (width - pad_x * 2.0).max(0.0);
        let fill_h = (height - pad_y * 2.0).max(4.0);
        let fill_w = (inner_w * share).round();
        if fill_w < 2.0 {
            return;
        }
        let fx = corner[0] + pad_x;
        let fy = corner[1] + pad_y;
        let cap = (fill_h * 0.65).min(fill_w * 0.5).floor().max(1.0);
        let mid_w = (fill_w - cap * 2.0).max(0.0);
        layer.sprites.push((&self.bar_fill[0], [fx, fy], [cap, fill_h]));
        if mid_w > 0.0 {
            layer.sprites.push((&self.bar_fill[1], [fx + cap, fy], [mid_w, fill_h]));
        }
        layer.sprites.push((&self.bar_fill[2], [fx + fill_w - cap, fy], [cap, fill_h]));

        // Smooth diagonal shimmer ribbon clipped strictly inside the filled bar segment.
        let shimmer_w = self.bar_shimmer.size[0];
        let travel = inner_w + shimmer_w * 1.4;
        let sx = fx - shimmer_w + (phase.fract() * travel);
        layer.clipped(Some([fx, fy, fill_w, fill_h]));
        layer.sprites.push((&self.bar_shimmer, [sx, fy], [shimmer_w, fill_h]));
        layer.clipped(None);
    }
}

/// Bakes a smooth vertical midnight-navy vignette (`16 × 128`) fading from transparent top to deep cinematic navy base.
fn bake_loading_vignette() -> RgbaImage {
    let (w, h) = (16u32, 128u32);
    RgbaImage::from_fn(w, h, |_x, y| {
        let v = (y as f32 + 0.5) / h as f32;
        // Subtle top vignette (0..0.14) + cinematic bottom gradient (0.46..1.0).
        let smooth = |t: f32| {
            let c = t.clamp(0.0, 1.0);
            c * c * (3.0 - 2.0 * c)
        };
        let top = (1.0 - smooth(v / 0.16)) * 0.34;
        let bot = smooth((v - 0.44) / 0.56) * 0.90;
        let a = (top.max(bot) * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgba([0x05, 0x0C, 0x1A, a])
    })
}

/// Bakes a 2× HD diamond-chamfered midnight-navy gold-rimmed loading bar trough (`40 × 14`, `cap = 6`).
fn bake_loading_track() -> RgbaImage {
    let (w, h) = (40u32, 14u32);
    let (wf, hf) = (w as f32, h as f32);
    let tip = 5.5;
    let pts = [[tip, 0.8], [wf - tip, 0.8], [wf - 0.8, hf * 0.5], [wf - tip, hf - 0.8], [tip, hf - 0.8], [0.8, hf * 0.5]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = lerp_rgba([0x05, 0x0C, 0x18, 0xEC], [0x0C, 0x1A, 0x30, 0xEE], ty);
        if d > -1.35 {
            let gold = lerp_rgba([0xFA, 0xE6, 0xB4, 0xFF], [0xB4, 0x86, 0x38, 0xFF], ty);
            col = over(col, [gold[0], gold[1], gold[2], 0xE4]);
        } else if d > -2.3 {
            col = over(col, [0x04, 0x08, 0x12, 0xC8]);
        } else if py < 4.0 {
            col = over(col, [0x74, 0xC4, 0xF8, 0x24]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2× HD 3-slice luminous sapphire-to-ice-cyan diamond-ended progress bar fill (`[left, mid, right]`).
fn bake_loading_fill(gpu: &Gpu) -> [Texture; 3] {
    let (w, h) = (64u32, 10u32);
    let (wf, hf) = (w as f32, h as f32);
    let tip = 5.0;
    let pts = [[tip, 0.5], [wf - tip, 0.5], [wf - 0.5, hf * 0.5], [wf - tip, hf - 0.5], [tip, hf - 0.5], [0.5, hf * 0.5]];
    let full = ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let tx = (px / wf).clamp(0.0, 1.0);
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if tx < 0.72 {
            lerp_rgba([0x1A, 0x6A, 0xB8, 0xFA], [0x58, 0xD8, 0xFF, 0xFA], tx / 0.72)
        } else {
            lerp_rgba([0x58, 0xD8, 0xFF, 0xFA], [0xF6, 0xE6, 0xB4, 0xFF], (tx - 0.72) / 0.28)
        };
        if ty < 0.48 {
            let s = 1.0 - ty / 0.48;
            col = over(col, [0xFF, 0xFF, 0xFF, (108.0 * s).round() as u8]);
        } else if ty > 0.78 {
            col = over(col, [0x88, 0xE8, 0xFF, 44]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    });
    let cap = 7u32 * HD;
    let pw = w * HD;
    let ph = h * HD;
    [
        gpu.texture_hd(&crop(&full, 0, 0, cap, ph), HD as f32),
        gpu.texture_hd(&crop(&full, cap, 0, pw - cap * 2, ph), HD as f32),
        gpu.texture_hd(&crop(&full, pw - cap, 0, cap, ph), HD as f32),
    ]
}

/// Bakes a 2× HD diagonal bright cyan-white shimmer ribbon (`72 × 10` logical) swept across the loading fill.
fn bake_loading_shimmer() -> RgbaImage {
    let (w, h) = (72u32, 10u32);
    let (wf, hf) = (w as f32, h as f32);
    ssaa_image(w, h, |px, py| {
        // Slanted ribbon centered around wf * 0.5 with gentle 35-degree lean.
        let center = wf * 0.5 + (hf * 0.5 - py) * 1.1;
        let dist = ((px - center) / (wf * 0.34)).abs();
        if dist >= 1.0 {
            return [0, 0, 0, 0];
        }
        let bell = (1.0 - dist * dist).powf(2.2);
        let a = (175.0 * bell).round().clamp(0.0, 255.0) as u8;
        [0xE6, 0xFA, 0xFF, a]
    })
}

/// Bakes a 2× HD glowing gold-and-cyan Vigrid diamond rune crest (`18 × 18` logical) for the loading title plate.
fn bake_loading_crest() -> RgbaImage {
    let outer = [[9.0, 1.2], [16.8, 9.0], [9.0, 16.8], [1.2, 9.0]];
    let inner = [[9.0, 4.4], [13.6, 9.0], [9.0, 13.6], [4.4, 9.0]];
    ssaa_image(18, 18, |px, py| {
        let mut col = [0, 0, 0, 0];
        let d_out = poly_sdf(px, py, &outer);
        let ocov = (0.5 - d_out).clamp(0.0, 1.0);
        if ocov > 0.0 {
            let ty = ((py - 1.2) / 15.6).clamp(0.0, 1.0);
            let mut base = lerp_rgba([0x12, 0x26, 0x44, 0xF0], [0x09, 0x14, 0x28, 0xF4], ty);
            if d_out > -1.65 {
                let gold = lerp_rgba([0xFF, 0xF0, 0xBE, 0xFF], [0xBA, 0x8A, 0x38, 0xFF], ty);
                base = over(base, gold);
            }
            base[3] = (f32::from(base[3]) * ocov).round() as u8;
            col = over(col, base);
        }
        let d_in = poly_sdf(px, py, &inner);
        let icov = (0.5 - d_in).clamp(0.0, 1.0);
        if icov > 0.0 {
            let core = lerp_rgba([0xE6, 0xFA, 0xFF, 0xFF], [0x48, 0xC4, 0xF8, 0xFF], ((py - 4.4) / 9.2).clamp(0.0, 1.0));
            col = over(col, [core[0], core[1], core[2], (245.0 * icov).round() as u8]);
        }
        col
    })
}

/// Bakes a smooth horizontal antique-gold to soft-cyan fade rule (`128 × 1`) for the loading title divider.
fn bake_loading_rule() -> RgbaImage {
    RgbaImage::from_fn(128, 1, |x, _| {
        let u = (x as f32 + 0.5) / 128.0;
        let col = if u < 0.55 {
            lerp_rgba([0xF5, 0xDF, 0xA6, 0xD8], [0xC6, 0x98, 0x48, 0x98], u / 0.55)
        } else {
            lerp_rgba([0xC6, 0x98, 0x48, 0x98], [0x68, 0xC8, 0xF8, 0x00], (u - 0.55) / 0.45)
        };
        Rgba(col)
    })
}

/// Pre-baked assets for the Hexagonal Crest + stepped navy/gold Status HUD (`basic_info.rs`).
pub struct StatusHud {
    /// Stepped chamfered navy/gold plates: `[2-bar, 3-bar]` for full and minimised states.
    pub plate_full: [Texture; 2],
    pub plate_mini: [Texture; 2],
    /// Pointed-top beveled gold hexagonal crest frames: full (`62×68`) and minimised (`44×48`).
    pub hex_full: Texture,
    pub hex_mini: Texture,
    /// Chamfered dark-navy gold-rimmed level shield badge (`40×16`) and hexagonal toggle button `[normal, hover]` (`22×16`).
    pub lv_full: Texture,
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
    /// Chamfered bottom menu toggle tab (`54×14`) and crisp 2× HD toggle chevrons (`[down, up]`, `10×8`).
    pub menu_tab: Texture,
    pub menu_chevron: [Texture; 2],
    /// Small 2× HD vector accents: gold crown (`11×9`), weight (`12×12`) & zeny pouch (`12×12`).
    pub crown: Texture,
    pub icon_weight: Texture,
    pub icon_zeny: Texture,
}

pub const STATUS_HUD_WIDTH: f32 = 328.0;
pub const STATUS_HUD_FULL_H: [f32; 2] = [144.0, 166.0];
pub const STATUS_HUD_MINI_H: [f32; 2] = [88.0, 108.0];

/// The fewest pixels worth a thread of their own.
const THREAD_PIXELS: u32 = 2048;

/// `RgbaImage::from_fn` with the rows shared out over the processor's cores: the skin's pictures are drawn at every start.
fn painted_rows(w: u32, h: u32, pixel: impl Fn(u32, u32) -> Rgba<u8> + Sync) -> RgbaImage {
    static CORES: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| std::thread::available_parallelism().map_or(1, |cores| cores.get() as u32));
    let threads = (w * h / THREAD_PIXELS).min(*CORES).min(h);
    if threads < 2 {
        return RgbaImage::from_fn(w, h, pixel);
    }
    let mut image = RgbaImage::new(w, h);
    let row = w as usize * 4;
    // Each thread takes the next row that is left, as some rows are far more work than others.
    let rows = std::sync::Mutex::new(image.chunks_exact_mut(row).enumerate());
    let work = || {
        loop {
            let next = rows.lock().unwrap().next();
            let Some((y, line)) = next else { break };
            for (x, out) in line.chunks_exact_mut(4).enumerate() {
                out.copy_from_slice(&pixel(x as u32, y as u32).0);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..threads {
            scope.spawn(work);
        }
        work();
    });
    image
}

/// Renders a procedural RGBA texture at `HD`× (2×) physical resolution with 2×2 supersampled anti-aliasing (16×
/// effective subpixel precision per logical pixel) so diagonal gold bevels, hexagonal vertices, chamfered corners,
/// vector icons, and chevron tips render razor-sharp at any DPI or UI scale.
fn ssaa_image(w: u32, h: u32, sample: impl Fn(f32, f32) -> [u8; 4] + Sync) -> RgbaImage {
    const OFFSETS: [[f32; 2]; 4] = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]];
    let inv = 1.0 / HD as f32;
    painted_rows(w * HD, h * HD, |x, y| {
        let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for [ox, oy] in OFFSETS {
            let c = sample((x as f32 + ox) * inv, (y as f32 + oy) * inv);
            let af = f32::from(c[3]) / 255.0;
            r += f32::from(c[0]) * af;
            g += f32::from(c[1]) * af;
            b += f32::from(c[2]) * af;
            a += af;
        }
        let a_avg = a * 0.25;
        if a_avg <= 1e-4 {
            return Rgba([0, 0, 0, 0]);
        }
        Rgba([
            (r / a).round().clamp(0.0, 255.0) as u8,
            (g / a).round().clamp(0.0, 255.0) as u8,
            (b / a).round().clamp(0.0, 255.0) as u8,
            (a_avg * 255.0).round().clamp(0.0, 255.0) as u8,
        ])
    })
}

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

/// Bakes the high-quality 2×2 SSAA chamfered navy/gold status plate (`w × h`, full stepped or sleek flat minimised).
fn bake_status_plate(w: u32, h: u32, with_footer: bool) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let foot_y = if with_footer { hf - 23.0 } else { hf - 4.0 };
    // Full: stepped top-right shoulder + chamfered corners + bottom trapezoid footer.
    // Minimised: sleek flat chamfered top rim (no stepped cutout) matching the compact mockup.
    let outer: Vec<[f32; 2]> = if with_footer {
        vec![
            [32.0, 7.0],
            [220.0, 7.0],
            [233.0, 19.0],
            [308.0, 19.0],
            [wf - 4.0, 31.0],
            [wf - 4.0, foot_y - 11.0],
            [wf - 15.0, foot_y],
            [wf - 18.0, foot_y],
            [wf - 25.0, hf - 3.0],
            [36.0, hf - 3.0],
            [29.0, foot_y],
            [26.0, foot_y],
            [15.0, foot_y - 11.0],
            [15.0, 22.0],
        ]
    } else {
        vec![[30.0, 7.0], [wf - 15.0, 7.0], [wf - 4.0, 18.0], [wf - 4.0, hf - 14.0], [wf - 15.0, hf - 3.0], [28.0, hf - 3.0], [16.0, hf - 15.0], [16.0, 19.0]]
    };
    let wing: [[f32; 2]; 4] = [[224.0, 11.0], [278.0, 11.0], [288.0, 21.0], [232.0, 21.0]];

    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &outer);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            if !with_footer {
                return [0, 0, 0, 0];
            }
            let dw = poly_sdf(px, py, &wing);
            let wcov = (0.5 - dw).clamp(0.0, 1.0);
            if wcov <= 0.0 {
                return [0, 0, 0, 0];
            }
            let mut wc = [0x12, 0x26, 0x42, 0xD8];
            let wrim = (dw + 1.3).clamp(0.0, 1.0);
            if wrim > 0.0 {
                wc = over(wc, [0x6B, 0xB8, 0xE8, (175.0 * wrim).round() as u8]);
            }
            wc[3] = (f32::from(wc[3]) * wcov).round() as u8;
            return wc;
        }

        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if with_footer && py >= foot_y {
            lerp_rgba([0x07, 0x0E, 0x1C, 0xF9], [0x05, 0x0A, 0x15, 0xFA], ((py - foot_y) / 22.0).clamp(0.0, 1.0))
        } else if py < 66.0 && with_footer {
            lerp_rgba([0x16, 0x2A, 0x48, 0xF8], [0x0D, 0x19, 0x2E, 0xF9], (py / 66.0).clamp(0.0, 1.0))
        } else {
            lerp_rgba([0x12, 0x24, 0x40, 0xF8], [0x09, 0x12, 0x22, 0xFA], ty)
        };

        // Soft luminous cyan-white top sheen across the upper header bar.
        if py < 28.0 && d < -2.0 {
            let s = 1.0 - (py / 28.0);
            col = over(col, [0x9E, 0xDC, 0xFF, (38.0 * s * s).round() as u8]);
        }

        // Subtle separator line above the footer trapezoid (full) or under header (mini).
        if with_footer && (py - foot_y).abs() < 0.75 && d < -3.0 {
            col = over(col, [0xBE, 0xD6, 0xF6, 0x56]);
        } else if !with_footer && (py - 32.0).abs() < 0.65 && d < -4.0 {
            col = over(col, [0x78, 0xB2, 0xE6, 0x44]);
        }

        // Crisp double metallic bevel: outer gold rim -> dark ink channel -> inner slate-cyan line.
        if d > -1.8 {
            let t = ((d + 1.8) / 1.8).clamp(0.0, 1.0);
            let gold = if py < hf * 0.45 {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0xFA, 0xE6, 0xB4, 0xFF], 1.0 - (py / (hf * 0.45)).clamp(0.0, 1.0))
            } else {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0x92, 0x6B, 0x29, 0xFF], ((py - hf * 0.45) / (hf * 0.55)).clamp(0.0, 1.0))
            };
            col = over(col, [gold[0], gold[1], gold[2], (255.0 * t).round() as u8]);
        } else if d > -3.4 {
            col = over(col, [0x05, 0x0B, 0x18, 0xD2]);
        } else if d > -4.6 {
            let t = 1.0 - ((d + 4.0).abs() / 0.7).clamp(0.0, 1.0);
            let inner = if py < 36.0 { [0x82, 0xC8, 0xF5, (120.0 * t).round() as u8] } else { [0x90, 0xB0, 0xDC, (74.0 * t).round() as u8] };
            col = over(col, inner);
        }

        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a high-quality 2×2 SSAA pointed-top beveled gold hexagonal crest medallion (`w × h`).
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
    ssaa_image(w, h, |px, py| {
        let d_out = poly_sdf(px, py, &outer);
        let cov = (0.5 - d_out).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let d_in = poly_sdf(px, py, &inner);
        let mut col = if d_in <= 0.0 {
            let dist = ((px - cx) / (rx * 0.84)).hypot((py - cy) / (ry * 0.84)).min(1.0);
            let base = lerp_rgba([0x1E, 0x37, 0x62, 0xFA], [0x09, 0x12, 0x24, 0xFC], dist);
            let inner_rim = (d_in + 1.3).clamp(0.0, 1.0);
            if inner_rim > 0.0 { over(base, [0xD7, 0xA9, 0x57, (185.0 * inner_rim).round() as u8]) } else { base }
        } else {
            let light = (((cx - px) / wf + (cy - py) / hf) * 0.7 + 0.5).clamp(0.0, 1.0);
            let mut g = if light > 0.5 {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0xFF, 0xF2, 0xC8, 0xFF], (light - 0.5) * 2.0)
            } else {
                lerp_rgba([0x7E, 0x5B, 0x20, 0xFF], [0xD7, 0xA9, 0x57, 0xFF], light * 2.0)
            };
            if d_out < -2.2 && d_in > 1.2 {
                g = over(g, [0x08, 0x12, 0x24, 0xD8]);
            }
            if d_out > -0.9 {
                g = over(g, [0x26, 0x1A, 0x0A, 0xAA]);
            }
            g
        };
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA chamfered hexagonal dark-navy gold-rimmed badge or toggle button (`w × h`).
fn bake_chamfer_badge(w: u32, h: u32, hovered: bool) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let c = (hf * 0.36).min(6.0);
    let pts = [[c, 1.0], [wf - c, 1.0], [wf - 1.0, hf * 0.5], [wf - c, hf - 1.0], [c, hf - 1.0], [1.0, hf * 0.5]];
    let (top, bot, rim_col) = if hovered {
        ([0x28, 0x42, 0x6B, 0xFA], [0x15, 0x26, 0x42, 0xFC], [0xFF, 0xEE, 0xB8])
    } else {
        ([0x17, 0x2A, 0x48, 0xF8], [0x0A, 0x13, 0x24, 0xFA], [0xE3, 0xBA, 0x6B])
    };
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba(top, bot, (py / hf).clamp(0.0, 1.0));
        let rim = (d + 1.5).clamp(0.0, 1.0);
        if rim > 0.0 {
            col = over(col, [rim_col[0], rim_col[1], rim_col[2], (255.0 * rim).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes the 2×2 SSAA pointed-left / slanted-right label cap for HP, SP, or AP (`42 × 18`).
fn bake_chevron_cap(tint: [u8; 3], rim: [u8; 3]) -> RgbaImage {
    let (w, h) = (42u32, 18u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[7.0, 1.0], [wf - 1.0, 1.0], [wf - 8.0, hf - 1.0], [7.0, hf - 1.0], [1.0, hf * 0.5]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let top = [tint[0].saturating_add(18), tint[1].saturating_add(18), tint[2].saturating_add(18), 0xEC];
        let bot = [tint[0] / 2, tint[1] / 2, tint[2] / 2, 0xF4];
        let mut col = lerp_rgba(top, bot, ty);
        let r = (d + 1.4).clamp(0.0, 1.0);
        if r > 0.0 {
            col = over(col, [rim[0], rim[1], rim[2], (225.0 * r).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes the 2×2 SSAA slanted-left, pointed-right gold-outlined bar track (`246 × 18`).
fn bake_chevron_track() -> RgbaImage {
    let (w, h) = (246u32, 18u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[8.0, 1.0], [wf - 8.0, 1.0], [wf - 1.0, hf * 0.5], [wf - 8.0, hf - 1.0], [1.0, hf - 1.0]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0x06, 0x0D, 0x1A, 0xEC], [0x0A, 0x15, 0x26, 0xEC], (py / hf).clamp(0.0, 1.0));
        let r = (d + 1.5).clamp(0.0, 1.0);
        if r > 0.0 {
            let gold = if py < hf * 0.5 { [0xEE, 0xCC, 0x7E, (240.0 * r).round() as u8] } else { [0xA8, 0x80, 0x38, (225.0 * r).round() as u8] };
            col = over(col, gold);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA slanted-left, pointed-right luminous gradient fill split into `[left_slant, middle, right_tip]`.
fn bake_chevron_fill(gpu: &Gpu, left_rgb: [u8; 3], right_rgb: [u8; 3]) -> [Texture; 3] {
    let (w, h) = (240u32, 14u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[7.0, 0.5], [wf - 6.5, 0.5], [wf - 0.5, hf * 0.5], [wf - 6.5, hf - 0.5], [0.5, hf - 0.5]];
    let full = ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let tx = (px / wf).clamp(0.0, 1.0);
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = [lerp_u8(left_rgb[0], right_rgb[0], tx), lerp_u8(left_rgb[1], right_rgb[1], tx), lerp_u8(left_rgb[2], right_rgb[2], tx), 0xFA];
        if ty < 0.45 {
            let s = 1.0 - (ty / 0.45);
            col = over(col, [255, 255, 255, (96.0 * s).round() as u8]);
        } else if ty > 0.82 {
            col = over(col, [255, 255, 255, 40]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    });
    let cap = 10u32 * HD;
    let pw = w * HD;
    let ph = h * HD;
    [
        gpu.texture_hd(&crop(&full, 0, 0, cap, ph), HD as f32),
        gpu.texture_hd(&crop(&full, cap, 0, pw - cap * 2, ph), HD as f32),
        gpu.texture_hd(&crop(&full, pw - cap, 0, cap, ph), HD as f32),
    ]
}

/// Bakes a 2×2 SSAA thin diamond-ended bar (`w × h`) for the gold EXP progress bar.
fn bake_diamond_bar(w: u32, h: u32, left: [u8; 3], right: [u8; 3], rim: Option<[u8; 4]>, alpha: u8) -> RgbaImage {
    let (wf, hf) = (w as f32, h as f32);
    let tip = (hf * 0.65).min(5.0);
    let pts = [[tip, 0.5], [wf - tip, 0.5], [wf - 0.5, hf * 0.5], [wf - tip, hf - 0.5], [tip, hf - 0.5], [0.5, hf * 0.5]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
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
        col
    })
}

/// Bakes the 2×2 SSAA chamfered trapezoid bottom menu toggle tab (`54 × 14`).
fn bake_menu_chevron_tab() -> RgbaImage {
    let (w, h) = (54u32, 14u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[1.0, 0.0], [wf - 1.0, 0.0], [wf - 10.0, hf - 1.0], [10.0, hf - 1.0]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0x10, 0x1E, 0x36, 0xEE], [0x07, 0x0F, 0x1E, 0xF4], (py / hf).clamp(0.0, 1.0));
        if py > 1.2 {
            let r = (d + 1.4).clamp(0.0, 1.0);
            if r > 0.0 {
                col = over(col, [0xCE, 0xA4, 0x54, (225.0 * r).round() as u8]);
            }
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2× HD vector SDF beveled gold royal crown (`11 × 9` logical) for nameplates and party/chat leaders.
fn bake_crown() -> RgbaImage {
    let body = [[1.5, 8.2], [0.8, 2.8], [3.3, 5.0], [5.5, 1.0], [7.7, 5.0], [10.2, 2.8], [9.5, 8.2]];
    ssaa_image(11, 9, |px, py| {
        let d = poly_sdf(px, py, &body);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = ((py - 1.0) / 7.2).clamp(0.0, 1.0);
        let mut col = if ty < 0.48 {
            lerp_rgba([0xFF, 0xF3, 0xC4, 0xFF], [0xE6, 0xB8, 0x5C, 0xFF], ty / 0.48)
        } else {
            lerp_rgba([0xE6, 0xB8, 0x5C, 0xFF], [0xA4, 0x76, 0x26, 0xFF], (ty - 0.48) / 0.52)
        };
        // Crisp dark-gold base band + jewel accent at center.
        if (6.5..=7.8).contains(&py) {
            col = over(col, [0x78, 0x50, 0x16, 0x90]);
        }
        let jewel = (px - 5.5).hypot(py - 5.6);
        if jewel < 1.1 {
            let jc = (1.1 - jewel).clamp(0.0, 1.0);
            col = over(col, [0x7E, 0xDE, 0xFF, (215.0 * jc).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2× HD glowing crimson notification orb (`6 × 6` logical) for the Status HUD menu tab.
fn bake_dot_red() -> RgbaImage {
    ssaa_image(6, 6, |px, py| {
        let d = (px - 3.0).hypot(py - 3.0);
        if d > 2.8 {
            return [0, 0, 0, 0];
        }
        let mut col = [0, 0, 0, 0];
        let glow = ((2.8 - d) / 1.1).clamp(0.0, 1.0);
        if glow > 0.0 {
            col = over(col, [0xEF, 0x44, 0x44, (110.0 * glow * glow).round() as u8]);
        }
        let body = (2.1 - d).clamp(0.0, 1.0);
        if body > 0.0 {
            let shade = lerp_rgba([0xFF, 0x7A, 0x7A, 0xFF], [0xD9, 0x2D, 0x38, 0xFF], (d / 2.1).clamp(0.0, 1.0));
            col = over(col, [shade[0], shade[1], shade[2], (255.0 * body).round() as u8]);
        }
        let hi = (0.85 - (px - 2.3).hypot(py - 2.2)).clamp(0.0, 1.0);
        if hi > 0.0 {
            col = over(col, [0xFF, 0xE6, 0xE6, (220.0 * hi).round() as u8]);
        }
        col
    })
}

/// Bakes a 2× HD vector SDF V-chevron (`10 × 8` logical) pointing down (`!up`) or up (`up`).
fn bake_menu_chevron(up: bool) -> RgbaImage {
    ssaa_image(10, 8, |px, py| {
        let (y0, y1) = if up { (5.6, 2.2) } else { (2.2, 5.6) };
        let d = seg_dist(px, py, [1.8, y0], [5.0, y1]).min(seg_dist(px, py, [5.0, y1], [8.2, y0]));
        let cov = (1.1 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = ((py - 1.5) / 5.0).clamp(0.0, 1.0);
        let col = lerp_rgba([0xF4, 0xF8, 0xFF, 0xFF], [0xA8, 0xC6, 0xE8, 0xFF], ty);
        [col[0], col[1], col[2], (242.0 * cov).round() as u8]
    })
}

/// Bakes a 2× HD vector SDF beveled silver-steel kettlebell weight icon (`12 × 12` logical).
fn bake_icon_weight() -> RgbaImage {
    let body = [[3.2, 4.2], [8.8, 4.2], [10.4, 10.2], [9.4, 11.0], [2.6, 11.0], [1.6, 10.2]];
    ssaa_image(12, 12, |px, py| {
        let mut col = [0, 0, 0, 0];
        // Top circular steel handle ring.
        let r_ring = (px - 6.0).hypot(py - 3.3);
        let d_ring = (r_ring - 2.0).abs() - 0.62;
        let rcov = (0.5 - d_ring).clamp(0.0, 1.0);
        if rcov > 0.0 && py < 5.0 {
            let rim = lerp_rgba([0xE6, 0xF0, 0xFF, 0xFF], [0x88, 0xA2, 0xC4, 0xFF], ((py - 1.0) / 3.8).clamp(0.0, 1.0));
            col = over(col, [rim[0], rim[1], rim[2], (255.0 * rcov).round() as u8]);
        }
        // Trapezoid steel body with top metallic bevel and subtle grip band.
        let d = poly_sdf(px, py, &body);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov > 0.0 {
            let ty = ((py - 4.2) / 6.8).clamp(0.0, 1.0);
            let mut bcol = lerp_rgba([0xD4, 0xE4, 0xF8, 0xFF], [0x6E, 0x86, 0xA8, 0xFF], ty);
            if d > -0.95 {
                bcol = over(bcol, [0xF2, 0xF8, 0xFF, 0x88]);
            }
            if (7.1..=8.1).contains(&py) && d < -1.0 {
                bcol = over(bcol, [0x2A, 0x3C, 0x58, 0x90]);
            }
            bcol[3] = (255.0 * cov).round() as u8;
            col = over(col, bcol);
        }
        col
    })
}

/// Bakes a 2× HD vector SDF glowing gold Zeny coin pouch (`12 × 12` logical).
fn bake_icon_zeny() -> RgbaImage {
    let neck_top = [[3.8, 1.2], [8.2, 1.2], [7.2, 3.6], [4.8, 3.6]];
    ssaa_image(12, 12, |px, py| {
        let mut col = [0, 0, 0, 0];
        // Flared cinched pouch top.
        let dt = poly_sdf(px, py, &neck_top);
        let tcov = (0.5 - dt).clamp(0.0, 1.0);
        if tcov > 0.0 {
            let c = lerp_rgba([0xFF, 0xF2, 0xC2, 0xFF], [0xC9, 0x95, 0x3E, 0xFF], ((py - 1.2) / 2.4).clamp(0.0, 1.0));
            col = over(col, [c[0], c[1], c[2], (255.0 * tcov).round() as u8]);
        }
        // Plump rounded gold coin sack body.
        let sx = (px - 6.0) / 4.2;
        let sy = (py - 7.3) / 3.6;
        let db = (sx.hypot(sy) - 1.0) * 3.8;
        let bcov = (0.5 - db).clamp(0.0, 1.0);
        if bcov > 0.0 {
            let ty = ((py - 3.7) / 7.2).clamp(0.0, 1.0);
            let mut bcol = lerp_rgba([0xFF, 0xEE, 0xB2, 0xFF], [0xA8, 0x74, 0x24, 0xFF], ty);
            // Warm specular highlight on upper-left swell.
            let hi = (1.9 - (px - 4.5).hypot(py - 6.1)).clamp(0.0, 1.0);
            if hi > 0.0 {
                bcol = over(bcol, [0xFF, 0xFA, 0xDC, (145.0 * hi).round() as u8]);
            }
            // Crisp dark-gold rim definition.
            if db > -0.75 {
                bcol = over(bcol, [0x78, 0x4E, 0x16, 0x70]);
            }
            // Subtle engraved "Z" coin accent in center.
            let dz = seg_dist(px, py, [4.7, 6.2], [7.3, 6.2]).min(seg_dist(px, py, [7.3, 6.2], [4.7, 8.6])).min(seg_dist(px, py, [4.7, 8.6], [7.3, 8.6]));
            let zcov = (0.68 - dz).clamp(0.0, 1.0);
            if zcov > 0.0 {
                bcol = over(bcol, [0x6E, 0x46, 0x12, (165.0 * zcov).round() as u8]);
            }
            bcol[3] = (255.0 * bcov).round() as u8;
            col = over(col, bcol);
        }
        // Dark-bronze cinched tie cord around pouch neck.
        let dc = seg_dist(px, py, [4.3, 3.7], [7.7, 3.7]);
        let ccov = (0.78 - dc).clamp(0.0, 1.0);
        if ccov > 0.0 {
            col = over(col, [0x8A, 0x58, 0x18, (235.0 * ccov).round() as u8]);
        }
        col
    })
}

impl StatusHud {
    fn load(gpu: &Gpu) -> Self {
        let tex = |img: RgbaImage| gpu.texture_hd(&img, HD as f32);
        Self {
            plate_full: [
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_FULL_H[0] as u32, true)),
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_FULL_H[1] as u32, true)),
            ],
            plate_mini: [
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_MINI_H[0] as u32, false)),
                tex(bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_MINI_H[1] as u32, false)),
            ],
            hex_full: tex(bake_hex_crest(64, 70)),
            hex_mini: tex(bake_hex_crest(54, 60)),
            lv_full: tex(bake_chamfer_badge(40, 16, false)),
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
            exp_track: tex(bake_diamond_bar(182, 7, [0x08, 0x11, 0x20], [0x0C, 0x18, 0x2A], Some([0xC8, 0x9E, 0x52, 0xA8]), 0xE6)),
            exp_fill: tex(bake_diamond_bar(178, 5, [0xC9, 0x97, 0x3D], [0xFF, 0xEE, 0xB8], None, 0xFA)),
            menu_tab: tex(bake_menu_chevron_tab()),
            menu_chevron: [tex(bake_menu_chevron(false)), tex(bake_menu_chevron(true))],
            crown: tex(bake_crown()),
            icon_weight: tex(bake_icon_weight()),
            icon_zeny: tex(bake_icon_zeny()),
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

/// The item window's own pieces: its pills, boxes and small icons.
pub struct ItemCardArt {
    /// By the words' colour: the pill, and the glow behind the picture.
    pills: Vec<([u8; 3], NineSlice, Texture)>,
    pub effect: NineSlice,
    pub warning: NineSlice,
    pub anvil: Texture,
    pub alert: Texture,
    pub weight: Texture,
    pub copy: Texture,
    pub link: Texture,
    pub eye: Texture,
    pub reset: Texture,
    /// The Equip Preview's stage, its turn arrows (left and right, each plain and hovered), and its dots (dim, lit).
    pub stage: Texture,
    pub turn: [[Texture; 2]; 2],
    pub dots: [Texture; 2],
    /// Gold brackets for a window's corners: top right, bottom left, bottom right.
    corners: [Texture; 3],
}

impl ItemCardArt {
    /// The colours `iteminfo::glass_category` gives, and the red of a warning.
    const PILLS: [[u8; 3]; 7] =
        [[0x82, 0xD4, 0xFA], [0xD4, 0xA8, 0xFF], [0x78, 0xE6, 0xB8], [0x88, 0xE6, 0x9C], [0xF6, 0xCE, 0x72], [0xB8, 0xC8, 0xDC], crate::item_card::RED];

    fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let skin = |cap: u32, top: [u8; 4], bottom: [u8; 4], rim: [u8; 4], radius: f32| {
            let spec = SurfaceSpec {
                top_fill: top,
                bot_fill: bottom,
                rim,
                inner_top: [0xFF, 0xFF, 0xFF, 0x18],
                sheen_alpha: 0,
                radii: [radius; 4],
                border_bottom: true,
                border_top: true,
            };
            NineSlice::bake(gpu, cap, spec)
        };
        // A pill is a dark shade of its own words' colour.
        let pill = |color: [u8; 3]| {
            let shade = |part: f32, alpha: u8| {
                let [r, g, b] = color.map(|value| (f32::from(value) * part) as u8);
                [r, g, b, alpha]
            };
            let [r, g, b] = color;
            let glow = ssaa_image(48, 48, |px, py| {
                let near = (1.0 - (px - 24.0).hypot(py - 24.0) / 24.0).max(0.0);
                [r, g, b, (118.0 * near * near.sqrt()) as u8]
            });
            (color, skin(5, shade(0.36, 0xF0), shade(0.2, 0xF4), shade(0.8, 0xD0), 5.0), tex(glow))
        };
        Self {
            pills: Self::PILLS.map(pill).into(),
            effect: skin(4, [0x1C, 0x34, 0x54, 0xE4], [0x12, 0x24, 0x3E, 0xEC], [0x4C, 0x84, 0xB4, 0x90], 3.0),
            warning: skin(4, [0x4A, 0x14, 0x1A, 0xE8], [0x30, 0x0C, 0x12, 0xF0], [0xE0, 0x4C, 0x4C, 0xD8], 3.0),
            anvil: tex(bake_item_icon(ItemIcon::Anvil)),
            alert: tex(bake_item_icon(ItemIcon::Alert)),
            weight: tex(bake_icon_weight()),
            copy: tex(bake_item_icon(ItemIcon::Copy)),
            link: tex(bake_item_icon(ItemIcon::Link)),
            eye: tex(bake_item_icon(ItemIcon::Eye)),
            corners: [[true, false], [false, true], [true, true]].map(|flip| tex(bake_corner(flip))),
            reset: tex(bake_item_icon(ItemIcon::Reset)),
            stage: tex(bake_shop_stage(PREVIEW_STAGE, PREVIEW_FEET_Y, &SPARKS)),
            turn: [false, true].map(|right| [false, true].map(|lit| tex(bake_round_arrow(right, lit)))),
            dots: [false, true].map(|lit| {
                tex(ssaa_image(8, 8, |px, py| {
                    let far = (px - 4.0).hypot(py - 4.0);
                    let part = |amount: f32| (255.0 * amount.clamp(0.0, 1.0)) as u8;
                    if lit {
                        over([0x4C, 0xC0, 0xFF, part(0.5 * (1.0 - far / 4.0))], [0xC8, 0xF2, 0xFF, part(2.8 - far)])
                    } else {
                        [0x5C, 0x7C, 0xA4, part(0.8 * (2.5 - far).clamp(0.0, 1.0))]
                    }
                }))
            }),
        }
    }

    /// The brackets on a window drawn by `draw_closing_frame`, over its corners but the crest's.
    pub fn draw_corners<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [w, h]: [f32; 2]) {
        let side = CORNER as f32;
        // One pixel out, so the frame's own thin line is under them.
        for (texture, at) in self.corners.iter().zip([[w - side + 1.0, 7.0], [-1.0, h - side + 1.0], [w - side + 1.0, h - side + 1.0]]) {
            layer.sprites.push((texture, offset(corner, at), [side; 2]));
        }
    }

    /// The pill for words of a colour (the first for one it doesn't know).
    pub fn pill(&self, color: [u8; 3]) -> &NineSlice {
        &self.look(color).1
    }

    /// The light behind a picture, in its first pill's colour.
    pub fn glow(&self, color: [u8; 3]) -> &Texture {
        &self.look(color).2
    }

    fn look(&self, color: [u8; 3]) -> &([u8; 3], NineSlice, Texture) {
        self.pills.iter().find(|(own, ..)| *own == color).unwrap_or(&self.pills[0])
    }
}

#[derive(Clone, Copy)]
enum ItemIcon {
    Anvil,
    Alert,
    Copy,
    Link,
    Eye,
    Reset,
}

/// The Adventure Guide's own pieces.
pub struct GuideArt {
    /// The banner, the open list's card, and the note under the rows.
    pub banner: NineSlice,
    pub open_card: NineSlice,
    pub note: NineSlice,
    /// A row's left edge: the main quest's gold, blue, and a done one's green.
    pub accents: [Texture; 3],
    /// An upright line that fades at both ends.
    pub divider: Texture,
    /// The progress bar's groove and what fills it.
    pub track: Texture,
    pub fill: Texture,
    pub scroll: Texture,
    pub quest: Texture,
    pub check: Texture,
    pub pin: Texture,
    pub arrow: Texture,
}

impl GuideArt {
    fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let skin = |cap: u32, top: [u8; 4], bottom: [u8; 4], rim: [u8; 4], radius: f32| {
            let spec = SurfaceSpec {
                top_fill: top,
                bot_fill: bottom,
                rim,
                inner_top: [0xFF, 0xFF, 0xFF, 0x20],
                sheen_alpha: 0,
                radii: [radius; 4],
                border_bottom: true,
                border_top: true,
            };
            NineSlice::bake(gpu, cap, spec)
        };
        // A shape by its signed distance, in one colour.
        let shape = |[w, h]: [u32; 2], [r, g, b]: [u8; 3], d: &(dyn Fn(f32, f32) -> f32 + Sync)| {
            tex(ssaa_image(w, h, |px, py| [r, g, b, (255.0 * (0.5 - d(px, py)).clamp(0.0, 1.0)).round() as u8]))
        };
        let (gold, blue) = ([0xF2, 0xCC, 0x7C], [0x7C, 0xD2, 0xFF]);
        let bar = |[r, g, b]: [u8; 3]| tex(ssaa_image(3, 8, |px, _| [r, g, b, if px < 2.4 { 0xFF } else { 0x50 }]));
        Self {
            banner: skin(5, [0x16, 0x2A, 0x46, 0xF0], [0x0C, 0x18, 0x2C, 0xF6], [0xC8, 0x9C, 0x54, 0xF0], 4.0),
            open_card: skin(5, [0x1E, 0x4C, 0x74, 0xF0], [0x12, 0x2C, 0x48, 0xF6], [0xE2, 0xBE, 0x78, 0xFF], 4.0),
            note: skin(4, [0x2A, 0x28, 0x26, 0xE0], [0x1C, 0x1C, 0x20, 0xEC], [0x80, 0x68, 0x40, 0xB0], 3.0),
            accents: [bar([0xDC, 0xA8, 0x5C]), bar([0x4C, 0xA8, 0xE8]), bar([0x54, 0xC8, 0x7C])],
            divider: tex(ssaa_image(1, 64, |_, py| [0x7C, 0x9C, 0xC4, (150.0 * (py.min(64.0 - py) / 12.0).min(1.0)) as u8])),
            track: tex(ssaa_image(8, 6, |_, py| if (1.0..5.0).contains(&py) { [0x06, 0x0E, 0x1C, 0xF0] } else { [0x4C, 0x6C, 0x94, 0x90] })),
            fill: tex(ssaa_image(8, 6, |_, py| {
                if (1.0..5.0).contains(&py) { lerp_rgba([0xA8, 0xE8, 0xFF, 0xFF], [0x2C, 0x90, 0xE0, 0xFF], (py - 1.0) / 4.0) } else { [0; 4] }
            })),
            // A sheet with rolled ends and three lines of writing cut out.
            scroll: shape([18, 18], gold, &|px, py| {
                let sheet = rounded_box_sdf(px - 4.0, py - 2.5, 10.0, 13.0, [0.8; 4]);
                let rolls = rounded_box_sdf(px - 2.0, py - 1.0, 12.5, 3.6, [1.8; 4]).min(rounded_box_sdf(px - 4.0, py - 13.4, 12.5, 3.6, [1.8; 4]));
                let writing = [6.8, 9.2, 11.6].map(|y| seg_dist(px, py, [6.2, y], [11.8, y]) - 0.5).into_iter().fold(f32::INFINITY, f32::min);
                sheet.min(rolls).max(-writing)
            }),
            quest: shape([20, 20], blue, &|px, py| {
                let diamond = ((px - 10.0).abs() + (py - 10.0).abs() - 9.0) * std::f32::consts::FRAC_1_SQRT_2;
                let mark = (seg_dist(px, py, [10.0, 6.4], [10.0, 10.6]) - 0.95).min((px - 10.0).hypot(py - 13.4) - 1.1);
                ((diamond + 0.7).abs() - 0.7).min(mark)
            }),
            check: shape([18, 18], [0x88, 0xE6, 0x9C], &|px, py| {
                seg_dist(px, py, [3.6, 9.6], [7.4, 13.4]).min(seg_dist(px, py, [7.4, 13.4], [14.6, 4.8])) - 1.3
            }),
            // A drop with its point down and a hole.
            pin: shape([9, 12], blue, &|px, py| {
                let head = (px - 4.5).hypot(py - 4.4) - 3.9;
                let point = poly_sdf(px, py, &[[1.2, 6.4], [7.8, 6.4], [4.5, 11.6]]);
                head.min(point).max(1.5 - (px - 4.5).hypot(py - 4.4))
            }),
            // An arrow that bends to the right.
            arrow: shape([14, 12], [0xF4, 0xFA, 0xFF], &|px, py| {
                let head = poly_sdf(px, py, &[[8.0, 0.8], [13.4, 5.0], [8.0, 9.2]]);
                let tail = poly_sdf(px, py, &[[8.6, 3.4], [8.6, 6.8], [5.6, 7.0], [3.2, 8.4], [1.2, 11.2], [1.4, 7.6], [3.2, 5.0], [5.8, 3.6]]);
                head.min(tail)
            }),
        }
    }
}

/// The message log settings' own pieces.
pub struct LogArt {
    icons: [Texture; 12],
    /// A `46×18` pill switch, off and on, with room for its word.
    pub switch: [Texture; 2],
    /// A gold line that fades out to the right, after a card's heading.
    pub rule: Texture,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LogIcon {
    Bubble,
    People,
    Horn,
    Swords,
    Shield,
    Armor,
    Pulse,
    Star,
    Scroll,
    Gauge,
    Bag,
    Flag,
}

impl LogArt {
    fn load(gpu: &Gpu) -> Self {
        use LogIcon::*;
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        Self {
            icons: [Bubble, People, Horn, Swords, Shield, Armor, Pulse, Star, Scroll, Gauge, Bag, Flag].map(|icon| tex(bake_log_icon(icon))),
            switch: [false, true].map(|on| tex(bake_switch(on, [46, 18]))),
            rule: tex(ssaa_image(64, 1, |px, _| [0xDC, 0xB4, 0x68, (190.0 * (1.0 - px / 64.0)) as u8])),
        }
    }

    pub fn icon(&self, icon: LogIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

/// Bakes a pale blue `16×16` icon for a kind of message.
fn bake_log_icon(icon: LogIcon) -> RgbaImage {
    ssaa_image(16, 16, |px, py| [0xA4, 0xCC, 0xEE, (255.0 * (0.5 - log_icon_distance(icon, px, py)).clamp(0.0, 1.0)).round() as u8])
}

/// How far a point is from the icon's shape, in its `16×16` box.
fn log_icon_distance(icon: LogIcon, px: f32, py: f32) -> f32 {
    let line = |points: &[[f32; 2]], half: f32| points.windows(2).map(|ends| seg_dist(px, py, ends[0], ends[1]) - half).fold(f32::INFINITY, f32::min);
    let disc = |x: f32, y: f32, radius: f32| (px - x).hypot(py - y) - radius;
    let block = |x: f32, y: f32, w: f32, h: f32, round: f32| rounded_box_sdf(px - x, py - y, w, h, [round; 4]);
    match icon {
        LogIcon::Bubble => {
            let dots = disc(5.2, 6.6, 0.9).min(disc(8.0, 6.6, 0.9)).min(disc(10.8, 6.6, 0.9));
            block(1.5, 2.0, 13.0, 9.4, 4.0).min(poly_sdf(px, py, &[[3.6, 9.6], [8.0, 10.6], [3.4, 14.4]])).max(-dots)
        }
        LogIcon::People => {
            let person = |x: f32, y: f32, size: f32| disc(x, y, 2.3 * size).min(disc(x, y + 7.4 * size, 4.0 * size).max(py - (y + 7.0 * size)));
            let front = person(8.0, 5.0, 1.1);
            person(3.6, 5.2, 0.85).min(person(12.4, 5.2, 0.85)).max(0.9 - front).min(front)
        }
        LogIcon::Horn => {
            let cone = poly_sdf(px, py, &[[3.6, 6.0], [10.0, 2.6], [10.0, 12.6], [3.6, 9.2]]);
            let waves = line(&[[12.0, 7.6], [14.8, 7.6]], 0.6).min(line(&[[11.8, 4.6], [14.0, 3.0]], 0.6)).min(line(&[[11.8, 10.6], [14.0, 12.2]], 0.6));
            cone.min(block(1.4, 6.0, 2.6, 3.2, 0.6)).min(line(&[[5.4, 9.8], [6.4, 13.4]], 1.0)).min(waves)
        }
        LogIcon::Swords => {
            let blades = line(&[[2.4, 2.4], [11.4, 11.4]], 1.0).min(line(&[[13.6, 2.4], [4.6, 11.4]], 1.0));
            let hilts = line(&[[8.8, 12.6], [12.6, 8.8]], 0.7).min(line(&[[7.2, 12.6], [3.4, 8.8]], 0.7));
            blades.min(hilts).min(line(&[[11.4, 11.4], [13.8, 13.8]], 0.9)).min(line(&[[4.6, 11.4], [2.2, 13.8]], 0.9))
        }
        LogIcon::Shield => {
            let shape = poly_sdf(px, py, &[[8.0, 1.2], [14.0, 3.4], [13.4, 9.0], [11.0, 12.4], [8.0, 14.8], [5.0, 12.4], [2.6, 9.0], [2.0, 3.4]]);
            (shape + 0.7).abs().min((shape + 4.0).max(-20.0)) - 0.7
        }
        LogIcon::Armor => {
            let body = poly_sdf(
                px,
                py,
                &[[4.4, 2.2], [6.2, 3.6], [9.8, 3.6], [11.6, 2.2], [12.2, 6.6], [11.2, 9.0], [11.8, 14.0], [4.2, 14.0], [4.8, 9.0], [3.8, 6.6]],
            );
            body.min(disc(2.8, 4.8, 1.9)).min(disc(13.2, 4.8, 1.9)).max(-line(&[[5.4, 9.6], [10.6, 9.6]], 0.45))
        }
        LogIcon::Pulse => line(&[[1.2, 8.4], [4.6, 8.4], [6.4, 3.4], [9.2, 12.8], [11.0, 8.4], [14.8, 8.4]], 0.8),
        LogIcon::Star => {
            let points: [[f32; 2]; 10] = std::array::from_fn(|n| {
                let (angle, radius) = (n as f32 * std::f32::consts::PI / 5.0, if n % 2 == 0 { 7.2 } else { 3.1 });
                [8.0 + radius * angle.sin(), 8.4 - radius * angle.cos()]
            });
            poly_sdf(px, py, &points)
        }
        LogIcon::Scroll => {
            let writing = [5.8, 8.0, 10.2].map(|y| line(&[[5.8, y], [10.4, y]], 0.45)).into_iter().fold(f32::INFINITY, f32::min);
            block(3.6, 2.0, 9.0, 12.0, 0.6).min(block(1.6, 1.2, 11.4, 2.8, 1.4)).min(block(3.2, 12.2, 11.4, 2.8, 1.4)).max(-writing)
        }
        LogIcon::Gauge => {
            let ring = (disc(8.0, 9.6, 6.2).abs() - 0.8).max(py - 11.8);
            ring.min(line(&[[8.0, 9.8], [11.4, 5.8]], 0.8)).min(disc(8.0, 9.8, 1.5))
        }
        LogIcon::Bag => {
            let body = disc(8.0, 9.8, 5.2).min(poly_sdf(px, py, &[[6.0, 5.0], [10.0, 5.0], [12.2, 8.0], [3.8, 8.0]]));
            body.max(-line(&[[5.8, 5.6], [10.2, 5.6]], 0.5)).min(poly_sdf(px, py, &[[5.0, 1.6], [11.0, 1.6], [9.8, 4.4], [6.2, 4.4]]))
        }
        LogIcon::Flag => line(&[[3.4, 1.8], [3.4, 14.4]], 0.8).min(poly_sdf(px, py, &[[4.6, 2.4], [13.6, 2.4], [11.2, 5.8], [13.6, 9.2], [4.6, 9.2]])),
    }
}

const CORNER: u32 = 34;

/// Bakes a gold bracket for a cut corner, drawn as the top left one and turned over by `flip` (across, down).
fn bake_corner(flip: [bool; 2]) -> RgbaImage {
    let side = CORNER as f32;
    let (cut, thick) = (9.0, 4.0);
    let outline =
        [[cut, 0.5], [side - 1.0, 0.5], [side - 5.0, thick], [cut + 1.6, thick], [thick, cut + 1.6], [thick, side - 5.0], [0.5, side - 1.0], [0.5, cut]];
    ssaa_image(CORNER, CORNER, |px, py| {
        let turn = |at: f32, over: bool| if over { side - at } else { at };
        let d = poly_sdf(turn(px, flip[0]), turn(py, flip[1]), &outline);
        // Light on top, darker below, with a dark edge.
        let gold = lerp_rgba([0xFC, 0xE2, 0xA4, 0xFF], [0xB4, 0x84, 0x3A, 0xFF], py / side);
        let mut col = over(gold, [0x3A, 0x26, 0x0C, (150.0 * (d + 1.0).clamp(0.0, 1.0)) as u8]);
        col[3] = (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
        col
    })
}

/// The motes of light over the Equip Preview's stage.
const SPARKS: [[f32; 3]; 9] = [
    [62.0, 58.0, 0.7],
    [212.0, 44.0, 0.9],
    [84.0, 112.0, 0.5],
    [196.0, 96.0, 0.6],
    [48.0, 150.0, 0.8],
    [226.0, 138.0, 0.5],
    [106.0, 30.0, 0.5],
    [172.0, 22.0, 0.6],
    [204.0, 168.0, 0.7],
];

/// How far a point is from an arc with an arrow head on its end: round `middle`, open at the bottom, the head on the left.
fn arrow_arc([px, py]: [f32; 2], [x, y]: [f32; 2], radius: f32, thick: f32) -> f32 {
    let (dx, dy) = (px - x, py - y);
    let ring = ((dx.hypot(dy) - radius).abs() - thick * 0.5).max(dy.min(dx.abs() * 2.0 + dy) - radius * 0.35);
    let (hx, hy, side) = (x - radius, y + radius * 0.25, radius * 0.62);
    ring.min(poly_sdf(px, py, &[[hx - side, hy - side * 0.5], [hx + side, hy - side * 0.5], [hx, hy + side * 0.9]]))
}

/// Bakes a round button with an arrow that curves back: a blue rim round a dark face, brighter when `lit`.
fn bake_round_arrow(right: bool, lit: bool) -> RgbaImage {
    let (face, ink) = if lit { ([0x24, 0x54, 0x84], [0xFF, 0xF2, 0xCC]) } else { ([0x12, 0x24, 0x3E], [0x9C, 0xD8, 0xFA]) };
    ssaa_image(28, 28, |px, py| {
        let d = (px - 14.0).hypot(py - 14.0) - 13.0;
        let part = |[r, g, b]: [u8; 3], amount: f32| [r, g, b, (255.0 * amount.clamp(0.0, 1.0)).round() as u8];
        let x = if right { 28.0 - px } else { px };
        let mut col = over(part(face, 0.98), part([0x6C, 0xA8, 0xD8], d + 1.7));
        col = over(col, part(ink, 0.5 - arrow_arc([x, py], [14.6, 14.6], 5.4, 2.0)));
        col[3] = (f32::from(col[3]) * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
        col
    })
}

/// The item window's small icons, in one colour each.
fn bake_item_icon(icon: ItemIcon) -> RgbaImage {
    const SIDE: u32 = 12;
    let size = if matches!(icon, ItemIcon::Alert) { 16 } else { SIDE };
    let line = |px: f32, py: f32, from: [f32; 2], to: [f32; 2]| seg_dist(px, py, from, to) - 0.6;
    ssaa_image(size, size, |px, py| {
        let (d, [r, g, b]) = match icon {
            ItemIcon::Anvil => {
                let top = poly_sdf(px, py, &[[0.5, 2.5], [11.5, 2.5], [11.5, 4.5], [8.0, 6.5], [4.0, 6.5], [0.5, 3.5]]);
                let foot = poly_sdf(px, py, &[[5.0, 6.0], [7.0, 6.0], [7.4, 8.4], [9.5, 10.5], [2.5, 10.5], [4.6, 8.4]]);
                (top.min(foot), [0x82, 0xD4, 0xFA])
            }
            // A triangle with its "!" cut out.
            ItemIcon::Alert => {
                let body = poly_sdf(px, py, &[[8.0, 1.0], [15.4, 14.4], [0.6, 14.4]]);
                let mark = (seg_dist(px, py, [8.0, 6.0], [8.0, 9.6]) - 0.9).min((px - 8.0).hypot(py - 12.1) - 1.0);
                (body.max(-mark), [0xFF, 0x6E, 0x62])
            }
            ItemIcon::Eye => {
                // Two lids: where two circles cross; the pupil in the middle.
                let lens = ((px - 6.0).hypot(py - 9.6) - 6.7).max((px - 6.0).hypot(py - 2.4) - 6.7);
                (((lens + 0.6).abs() - 0.6).min((px - 6.0).hypot(py - 6.0) - 1.7), [0x82, 0xD4, 0xFA])
            }
            ItemIcon::Reset => (arrow_arc([px, py], [6.4, 6.2], 4.0, 1.4), [0xC8, 0xDC, 0xF0]),
            ItemIcon::Copy => {
                let front = (rounded_box_sdf(px - 1.0, py - 3.5, 7.0, 7.5, [1.4; 4]) + 0.6).abs() - 0.6;
                let back = line(px, py, [4.0, 1.4], [10.4, 1.4]).min(line(px, py, [10.4, 1.4], [10.4, 8.6]));
                (front.min(back), [0x9C, 0xC4, 0xE8])
            }
            ItemIcon::Link => {
                let sides = [([5.0, 2.6], [1.6, 2.6]), ([1.6, 2.6], [1.6, 10.4]), ([1.6, 10.4], [9.4, 10.4]), ([9.4, 10.4], [9.4, 7.0])];
                let arrow = [([5.0, 7.0], [10.6, 1.4]), ([7.2, 1.4], [10.6, 1.4]), ([10.6, 1.4], [10.6, 4.8])];
                let d = sides.into_iter().chain(arrow).map(|(from, to)| line(px, py, from, to)).fold(f32::INFINITY, f32::min);
                (d, [0x82, 0xD4, 0xFA])
            }
        };
        [r, g, b, (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8]
    })
}

/// Shared Vigrid 2026 tech-fantasy chamfered navy/gold window assets (`status.rs`, `skills.rs`, etc.).
pub struct TechWindow {
    /// Chamfered midnight-navy body with double gold/slate bevel and corner L-brackets (`cut = 16`).
    pub panel: NineSlice,
    /// Top-left shield crest + title banner `[left_crest (40×34), mid (4×34), right_point (22×34)]`.
    pub banner: [Texture; 3],
    /// Subtle top header backing gradient + ice-blue top highlight notch.
    pub header_tint: Texture,
    pub cyan_accent: Texture,
    /// Horizontal section title bar (`ATTRIBUTES & COMBAT`, `TRAIT STATUS`, etc.).
    pub section_bar: NineSlice,
    /// Recessed dark-navy rounded stat/attribute row.
    pub row_bar: NineSlice,
    /// Luminous gold-rimmed badge pill (`Status Point: 33`, `T.Status Point: 1`, `Skill Points: 0`).
    pub gold_pill: NineSlice,
    /// Pointed hexagonal cost badge (`36×17`).
    pub cost_pill: Texture,
    /// Ice-blue glowing `+` raise buttons `[normal, hover]` (`16×16`).
    pub plus_btn: [Texture; 2],
    /// Ice-blue glowing `▲` trait raise buttons `[normal, hover]` (`16×16`).
    pub up_btn: [Texture; 2],
    /// Ornate cyan-gold centered diamond divider emblem (`28×12`), flanking horizontal line, and crisp `7×7` bullet diamond.
    pub diamond_emblem: Texture,
    pub bullet_diamond: Texture,
    pub rule_line: Texture,
    /// Crisp 12×12 header icons: crossed swords, triple up-chevrons, mini guild shield.
    pub icon_swords: Texture,
    pub icon_chevrons: Texture,
    pub icon_guild: Texture,
    /// Skill Tree / Inspector controls: tier tabs, primary/secondary action buttons, node frames, tags, connectors.
    pub tab_gold: NineSlice,
    pub tab_dark: NineSlice,
    pub btn_primary: [NineSlice; 2],
    pub btn_secondary: [NineSlice; 2],
    pub node_selected: NineSlice,
    pub node_gold: NineSlice,
    pub tag_pill: NineSlice,
    pub icon_star: Texture,
    pub dark_veil: Texture,
    pub line_gold: Texture,
    pub line_slate: Texture,
    pub line_cyan: Texture,
    pub grid_line: Texture,
    /// Dedicated 2×2 SSAA beveled 34×34 hotbar slot tiles (`[empty, occupied]`) and protruding 18×34 row tabs (`[inactive, active]`).
    pub hotbar_slot: [Texture; 2],
    pub hotbar_tab: [Texture; 2],
    /// Dedicated 2×2 SSAA Inventory window assets: 66×38 wide chamfered item cards (`[empty, occupied]`) and crisp icons.
    pub inv_slot: [Texture; 2],
    pub icon_search: Texture,
    pub icon_pouch_cyan: Texture,
    pub icon_lock: [Texture; 2],
    pub icon_sort: Texture,
    pub icon_compare: [Texture; 2],
    /// Crisp 12×12 icons for Glass Party & Friends action bar (reuses `icon_lock` for party lock).
    pub icon_agency: Texture,
    pub icon_gear: Texture,
    pub icon_invite: Texture,
    pub icon_leave: Texture,
    pub icon_list: Texture,
    pub icon_chat: Texture,
    pub icon_delete: Texture,
    /// Crimson-gold chamfered danger action button (`DISBAND`) and emerald status badge (`ON 1`) for Glass Guild.
    pub btn_danger: [NineSlice; 2],
    pub badge_green: NineSlice,
    /// Dedicated 2×2 SSAA 56×22 rounded pill switch (`[off, on]`) for Glass Vigrid Auto toggles.
    pub auto_switch: [Texture; 2],
    /// Dedicated 2×2 SSAA 16×16 circular crosshair reticle for Glass Vigrid Auto's Target tab.
    pub icon_crosshair: Texture,
    /// Dedicated 2×2 SSAA 16×16 glowing cyan radio circles (`[off, on]`) and 10×7 cyan dropdown chevron (`▼`).
    pub radio: [Texture; 2],
    pub icon_down_cyan: Texture,
    /// The Glass Vigrid Database's 48×48 empty-state compass-tome emblem.
    pub icon_db_empty: Texture,
    /// Dedicated 2×2 SSAA 10×10 glowing emerald online status dot for Glass Chat Room member rows.
    pub dot_online: Texture,
    /// Dedicated minimalist PvP Glass Chat assets: soft smoke-fade log backdrop, sleek single-row chamfered bar,
    /// inline rounded tab pills `[inactive, active]`, `⤢` expand/cycle icon, and `︾` re-attach icon.
    pub chat_smoke: Texture,
    pub chat_bar: NineSlice,
    pub chat_pill: [NineSlice; 2],
    pub icon_expand: Texture,
    pub icon_chevrons_down: Texture,
    /// Pointed `84×26` buttons, `[normal, hover]`, by `HexLook`, and the `84×20` key label of a Shortcut List row.
    hex_btn: [[Texture; 2]; 3],
    pub key_pill: Texture,
    /// A light key cap (a key that is set) and a dark cell with a soft gold rim (`[normal, hover]`).
    pub key_cap: NineSlice,
    pub cell: [NineSlice; 2],
    /// A `14×14` tick box `[off, on]`, the open tab's cyan dot, the round refresh arrows, and the empty quest list's scroll.
    pub tick: [Texture; 2],
    pub dot_cyan: Texture,
    pub icon_refresh: Texture,
    /// A `16×16` gold five-pointed star.
    pub icon_favourite: Texture,
    pub quest_scroll: Texture,
    /// The empty memorial window's `30×26` gate.
    pub gate: Texture,
    pub menu: MenuArt,
}

/// A pointed button's look: blue with a gold rim (the window's main action), navy with a gold rim, navy with a steel rim.
#[derive(Clone, Copy, PartialEq)]
pub enum HexLook {
    Blue,
    Gold,
    Steel,
}
pub const HEX_SIZE: [f32; 2] = [84.0, 26.0];

/// The Escape menu's buttons, each baked at its own size: `[normal, hover]`.
pub struct MenuArt {
    /// Navy, crimson (`MENU_BUTTON`).
    pub plain: [Texture; 2],
    pub danger: [Texture; 2],
    /// The pointed blue one (`MENU_MAIN`).
    pub main: [Texture; 2],
    /// By `MenuIcon`.
    icons: [Texture; 7],
}
pub const MENU_BUTTON: [f32; 2] = [240.0, 34.0];
pub const MENU_MAIN: [f32; 2] = [252.0, 36.0];
const MENU_ICON: u32 = 20;

#[derive(Clone, Copy)]
pub enum MenuIcon {
    People,
    Gear,
    Keyboard,
    Power,
    Play,
    Flag,
    Rise,
}

impl MenuArt {
    fn load(gpu: &Gpu) -> Self {
        use MenuIcon::*;
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let [w, h] = MENU_BUTTON.map(|side| side as u32);
        let plaque = |fills: [[[u8; 4]; 2]; 2], line| fills.map(|fill| tex(bake_menu_button(w, h, fill, line)));
        let [main_w, main_h] = MENU_MAIN.map(|side| side as u32);
        Self {
            plain: plaque(
                [[[0x24, 0x3C, 0x5E, 0xF6], [0x12, 0x22, 0x3A, 0xFA]], [[0x34, 0x56, 0x82, 0xF8], [0x1C, 0x34, 0x56, 0xFA]]],
                [0x6E, 0x9C, 0xC8, 0x90],
            ),
            danger: plaque(
                [[[0x84, 0x2A, 0x38, 0xF8], [0x54, 0x14, 0x22, 0xFA]], [[0xA8, 0x38, 0x48, 0xFA], [0x72, 0x1E, 0x2E, 0xFC]]],
                [0xE0, 0x80, 0x84, 0x98],
            ),
            main: [[[0x3C, 0x92, 0xCA, 0xFA], [0x16, 0x4C, 0x82, 0xFC]], [[0x54, 0xB4, 0xEA, 0xFC], [0x22, 0x66, 0xA4, 0xFE]]]
                .map(|fill| tex(bake_hex(main_w, main_h, fill, [0xF0, 0xCA, 0x7C, 0xFA], [0x9C, 0xEC, 0xFF, 0xD8]))),
            icons: [People, Gear, Keyboard, Power, Play, Flag, Rise].map(|icon| tex(bake_menu_icon(icon))),
        }
    }

    pub fn icon(&self, icon: MenuIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

/// A plate with cut corners: a gold rim, a gap, and a thin line inside it.
fn bake_menu_button(w: u32, h: u32, [top, bottom]: [[u8; 4]; 2], line: [u8; 4]) -> RgbaImage {
    let (wf, hf) = (w as f32, h as f32);
    let cut = 7.0;
    let edge = 0.5;
    let (right, low) = (wf - edge, hf - edge);
    let shape = [
        [edge + cut, edge],
        [right - cut, edge],
        [right, edge + cut],
        [right, low - cut],
        [right - cut, low],
        [edge + cut, low],
        [edge, low - cut],
        [edge, edge + cut],
    ];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &shape);
        if d > 0.0 {
            return [0, 0, 0, 0];
        }
        if d > -1.4 {
            return lerp_rgba([0xEC, 0xCB, 0x86, 0xFF], [0x8E, 0x6C, 0x34, 0xFF], py / hf);
        }
        let fill = lerp_rgba(top, bottom, py / hf);
        if d > -2.4 {
            over(fill, [0x05, 0x0C, 0x18, 0xB0])
        } else if d > -3.4 {
            over(fill, line)
        } else {
            fill
        }
    })
}

fn bake_menu_icon(icon: MenuIcon) -> RgbaImage {
    let size = MENU_ICON as f32;
    let middle = size * 0.5;
    let circle = |px: f32, py: f32, x: f32, y: f32, r: f32| (px - x).hypot(py - y) - r;
    // A box of `w` by `h` at (x, y) with round corners.
    let block = |px: f32, py: f32, [x, y, w, h]: [f32; 4], r: f32| rounded_box_sdf(px - x, py - y, w, h, [r; 4]);
    let person = move |px: f32, py: f32, x: f32, y: f32, r: f32| {
        let shoulders = circle(px, py, x, y + r * 3.1, r * 1.75).max(py - (y + r * 2.9));
        circle(px, py, x, y, r).min(shoulders)
    };
    ssaa_image(MENU_ICON, MENU_ICON, |px, py| {
        let d = match icon {
            MenuIcon::People => {
                let front = person(px, py, 7.6, 6.2, 3.3);
                let back = person(px, py, 14.2, 6.0, 2.5);
                // The one behind is an outline, clear of the one in front.
                front.min((back.abs() - 0.6).max(1.2 - front))
            }
            MenuIcon::Gear => {
                let (dx, dy) = (px - middle, py - middle);
                let tooth = ((dy.atan2(dx) * 8.0).cos() * 3.0).clamp(-1.0, 1.0);
                (dx.hypot(dy) - (7.3 + tooth * 1.2)).max(3.1 - dx.hypot(dy))
            }
            MenuIcon::Keyboard => {
                let mut d = block(px, py, [1.0, 4.0, 18.0, 12.0], 1.8);
                for row in 0..2 {
                    for key in 0..5 {
                        d = d.max(-block(px, py, [3.0 + key as f32 * 3.0, 6.0 + row as f32 * 3.0, 2.0, 2.0], 0.3));
                    }
                }
                d.max(-block(px, py, [6.0, 12.0, 8.0, 2.0], 0.3))
            }
            MenuIcon::Power => {
                let (dx, dy) = (px - 8.6, py - 11.0);
                let open = (dx.atan2(-dy).abs() < 0.6) || (dx > 0.0 && dy.abs() < 2.6);
                let ring = if open { 9.0 } else { (dx.hypot(dy) - 6.2).abs() - 0.95 };
                let stem = seg_dist(px, py, [8.6, 3.0], [8.6, 9.4]) - 0.95;
                let shaft = seg_dist(px, py, [10.6, 11.0], [17.0, 11.0]) - 0.95;
                let head = poly_sdf(px, py, &[[15.2, 7.4], [19.2, 11.0], [15.2, 14.6]]);
                ring.min(stem).min(shaft).min(head)
            }
            MenuIcon::Play => poly_sdf(px, py, &[[5.0, 3.0], [17.0, 10.0], [5.0, 17.0]]) - 0.6,
            MenuIcon::Flag => (seg_dist(px, py, [5.0, 3.0], [5.0, 17.4]) - 0.9).min(poly_sdf(px, py, &[[6.0, 3.0], [16.6, 6.8], [6.0, 11.0]])),
            MenuIcon::Rise => poly_sdf(px, py, &[[10.0, 2.0], [17.0, 9.6], [13.0, 9.6], [13.0, 17.6], [7.0, 17.6], [7.0, 9.6], [3.0, 9.6]]),
        };
        if d > 0.0 {
            return [0, 0, 0, 0];
        }
        let [light, dark] = match icon {
            MenuIcon::Power => [[0xFF, 0xC4, 0xC0, 0xFF], [0xF0, 0x82, 0x84, 0xFF]],
            MenuIcon::Play | MenuIcon::Rise => [[0xFF, 0xF4, 0xCE, 0xFF], [0xF0, 0xC4, 0x70, 0xFF]],
            _ => [[0xD2, 0xF2, 0xFF, 0xFF], [0x7E, 0xC0, 0xE6, 0xFF]],
        };
        lerp_rgba(light, dark, py / size)
    })
}

/// Height of the `TechWindow` top banner / header region (`y = 0..36`, with body starting at `y = 8`).
pub const TECH_HEADER_H: f32 = 36.0;
/// Size of the `−` and `×` window control buttons in the top-right corner of a `TechWindow`.
pub const TECH_BTN_SIZE: [f32; 2] = [15.0, 15.0];

/// Returns `[minimize_rect, close_rect]` in window-local coordinates for a `TechWindow` of `width`.
pub fn tech_title_buttons(width: f32) -> [[f32; 4]; 2] {
    [[width - 45.0, 14.0, TECH_BTN_SIZE[0], TECH_BTN_SIZE[1]], [width - 25.0, 14.0, TECH_BTN_SIZE[0], TECH_BTN_SIZE[1]]]
}

/// A small button with its label: `primary` is the blue one; a disabled one is dim and doesn't light up.
#[allow(clippy::too_many_arguments)]
pub fn draw_label_button<'a>(
    layer: &mut Layer<'a>,
    glass: &'a Assets,
    font: &rustnarok_client::text::Font,
    [x, y]: [f32; 2],
    size: [f32; 2],
    label: &str,
    primary: bool,
    enabled: bool,
    hovered: bool,
) {
    let primary = primary && enabled;
    let skin = if primary { &glass.tech.btn_primary } else { &glass.tech.btn_secondary };
    skin[usize::from(hovered && enabled)].draw(layer, [x, y], size);
    let place = [x + ((size[0] - font.label_width(label, primary)) * 0.5).floor(), y + ((size[1] - font.line_height()) * 0.5).floor()];
    let color = if !enabled {
        DISABLED
    } else if hovered {
        GOLD_TEXT
    } else {
        TEXT
    };
    shadowed(layer, label.to_owned(), place, color, primary);
}

/// A pointed button (`HEX_SIZE`) with its label; a disabled one is dim and doesn't light up.
#[allow(clippy::too_many_arguments)]
pub fn draw_hex_button<'a>(
    layer: &mut Layer<'a>,
    glass: &'a Assets,
    font: &rustnarok_client::text::Font,
    corner: [f32; 2],
    label: &str,
    look: HexLook,
    enabled: bool,
    hovered: bool,
) {
    let look = if enabled { look } else { HexLook::Steel };
    layer.sprites.push((&glass.tech.hex_btn[look as usize][usize::from(hovered && enabled)], corner, HEX_SIZE));
    let color = if !enabled {
        DISABLED
    } else if hovered {
        GOLD_TEXT
    } else {
        TEXT
    };
    shadowed(layer, label.to_owned(), centred_text(font, corner, HEX_SIZE, label, true), color, true);
}

/// A window's title or tab from the game's messages, in capitals; `words` where the data has none.
pub fn heading(messages: &[String], id: usize, words: &str) -> String {
    messages.get(id).map(|text| text.trim()).filter(|text| !text.is_empty()).map_or_else(|| words.to_owned(), str::to_uppercase)
}

/// Where a label starts to sit in the middle of a box.
pub fn centred_text(font: &rustnarok_client::text::Font, [x, y]: [f32; 2], [w, h]: [f32; 2], label: &str, bold: bool) -> [f32; 2] {
    [x + ((w - font.label_width(label, bold)) * 0.5).floor(), y + ((h - font.line_height()) * 0.5).floor()]
}

/// A tab along a window's top: the open one is blue with a gold rim and a cyan dot at its left.
#[allow(clippy::too_many_arguments)]
pub fn draw_tab<'a>(
    layer: &mut Layer<'a>,
    glass: &'a Assets,
    font: &rustnarok_client::text::Font,
    corner: [f32; 2],
    size: [f32; 2],
    label: &str,
    open: bool,
    hovered: bool,
) {
    let skin = match (open, hovered) {
        (true, _) => &glass.tech.btn_primary[usize::from(hovered)],
        (false, true) => &glass.tech.tab_gold,
        (false, false) => &glass.tech.tab_dark,
    };
    skin.draw(layer, corner, size);
    // The dot takes the left end; the label keeps to the middle of the rest.
    let dot = &glass.tech.dot_cyan;
    let left = if open { 12.0 } else { 0.0 };
    if open {
        layer.sprites.push((dot, offset(corner, [6.0, ((size[1] - dot.size[1]) * 0.5).floor()]), dot.size));
    }
    let color = match (open, hovered) {
        (true, _) => TEXT,
        (false, true) => GOLD_TEXT,
        (false, false) => MUTED,
    };
    let place = centred_text(font, offset(corner, [left, 0.0]), [size[0] - left, size[1]], label, open);
    shadowed(layer, label.to_owned(), place, color, open);
}

/// A search box `size` big with its magnifying glass at the right end: the text typed, or `hint` while it's empty.
#[allow(clippy::too_many_arguments)]
pub fn draw_search_box<'a>(
    layer: &mut Layer<'a>,
    glass: &'a Assets,
    font: &rustnarok_client::text::Font,
    corner: [f32; 2],
    size: [f32; 2],
    typed: &str,
    hint: &str,
    typing: bool,
    caret: bool,
) {
    (if typing { &glass.slot_cyan } else { &glass.input }).draw(layer, corner, size);
    let place = offset(corner, [8.0, ((size[1] - font.line_height()) * 0.5).floor()]);
    if typed.is_empty() && !typing {
        shadowed(layer, hint.to_owned(), place, MUTED, false);
    } else {
        let shown = crate::window::fit(font, typed, size[0] - 40.0);
        let end = font.width(&shown);
        shadowed(layer, shown, place, TEXT, false);
        if typing && caret {
            layer.sprites.push((&glass.caret, offset(place, [end + 1.0, 0.0]), [1.0, font.line_height()]));
        }
    }
    let icon = &glass.tech.icon_search;
    layer.sprites.push((icon, offset(corner, [size[0] - icon.size[0] - 6.0, ((size[1] - icon.size[1]) * 0.5).floor()]), icon.size));
}

/// Where `cursor` is in a `TechWindow` `size` big, its header alone while it's minimized.
pub fn tech_local(frame: &crate::window::Frame, size: [f32; 2], cursor: [f32; 2]) -> Option<[f32; 2]> {
    let height = if frame.minimized { TECH_HEADER_H } else { size[1] };
    (frame.open && crate::contains(frame.position, [size[0], height], cursor)).then(|| [cursor[0] - frame.position[0], cursor[1] - frame.position[1]])
}

/// The part of a `TechWindow`'s header a window-local point is on: its buttons, or the rest of the header.
pub fn tech_title_hit(width: f32, local: [f32; 2]) -> Option<crate::window::TitleHit> {
    use crate::window::TitleHit;
    let [minimize, close] = tech_title_buttons(width).map(|[x, y, w, h]| crate::contains([x, y], [w, h], local));
    if close {
        Some(TitleHit::Close)
    } else if minimize {
        Some(TitleHit::Minimize)
    } else {
        (local[1] < TECH_HEADER_H).then_some(TitleHit::Title)
    }
}

/// A classic scroll bar's place in the Glass look: a thin track with its thumb, no arrows (their places still scroll).
pub fn draw_scroll_bar<'a>(layer: &mut Layer<'a>, glass: &'a Assets, bar: &crate::window::ScrollBar) {
    let Some([_, _, [x, y, width, length]]) = bar.boxes() else { return };
    let left = x + ((width - 5.0) * 0.5).floor();
    layer.sprites.push((&glass.scroll_track, [left, bar.at[1]], [5.0, bar.height]));
    layer.sprites.push((&glass.scroll_thumb, [left, y], [5.0, length]));
}

/// Whether `local`, in a `TechWindow` of `width`, is on its header but not on its buttons: where a press drags it.
pub fn on_tech_title(width: f32, local: [f32; 2]) -> bool {
    crate::contains([0.0, 0.0], [width, TECH_HEADER_H], local) && !tech_title_buttons(width).iter().any(|&[x, y, w, h]| crate::contains([x, y], [w, h], local))
}

/// Draws a boxed title bar button: `×` for `close`, else `−`.
pub fn draw_title_button<'a>(layer: &mut Layer<'a>, glass: &'a Assets, place: [f32; 2], [width, height]: [f32; 2], close: bool, hover: bool) {
    (if hover { &glass.button_hover } else { &glass.button }).draw(layer, place, [width, height]);
    let [cx, cy] = [(width * 0.5).floor(), (height * 0.5).floor()];
    if !close {
        layer.sprites.push((&glass.arrow, offset(place, [4.0, cy]), [width - 8.0, 1.0]));
        return;
    }
    for d in -3..=3 {
        let d = d as f32;
        layer.sprites.push((&glass.arrow, offset(place, [cx + d, cy + d]), [1.0, 1.0]));
        layer.sprites.push((&glass.arrow, offset(place, [cx + d, cy - d]), [1.0, 1.0]));
    }
}

/// Bakes a chamfered midnight-navy window surface (`48×48`, `cut = 16`) with double gold/slate bevel & corner brackets.
fn bake_tech_panel_image() -> RgbaImage {
    let (w, h) = (48u32, 48u32);
    let (wf, hf) = (w as f32, h as f32);
    let c = 8.0;
    let outer = [[c, 1.0], [wf - c, 1.0], [wf - 1.0, c], [wf - 1.0, hf - c], [wf - c, hf - 1.0], [c, hf - 1.0], [1.0, hf - c], [1.0, c]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &outer);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        // Nearly solid: blending is in linear light, where even 8% of a white blossom shows a third as bright through it.
        let mut col = lerp_rgba([0x10, 0x1E, 0x36, 0xFB], [0x08, 0x10, 0x1F, 0xFC], ty);

        // Corner distance for thicker bright gold L-brackets in the 4 corners.
        let near_corner = (px < 15.0 || px > wf - 15.0) && (py < 15.0 || py > hf - 15.0);
        let rim_w = if near_corner { 2.4 } else { 1.5 };
        if d > -rim_w {
            let t = ((d + rim_w) / rim_w).clamp(0.0, 1.0);
            let gold = if near_corner {
                lerp_rgba([0xD7, 0xA9, 0x57, 0xFF], [0xFF, 0xEE, 0xBE, 0xFF], t)
            } else {
                lerp_rgba([0x9A, 0x76, 0x35, 0xFF], [0xE2, 0xB8, 0x66, 0xFF], 1.0 - ty * 0.5)
            };
            col = over(col, [gold[0], gold[1], gold[2], (255.0 * t).round() as u8]);
        } else if d > -(rim_w + 1.4) {
            col = over(col, [0x05, 0x0A, 0x16, 0xCC]);
        } else if d > -(rim_w + 2.4) {
            col = over(col, [0x6E, 0x9C, 0xCE, 0x5A]);
        }

        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// An image of the Glass skin's own, from its folder in the client's `Skin` folder; none leaves what is drawn here.
fn skin_image(name: &str) -> Option<RgbaImage> {
    Some(image::open(crate::game_settings::skin_folder(crate::window::GLASS_SKIN).join(name)).ok()?.into_rgba8())
}

/// The names of the skin's own pictures of one kind, in order: `<kind>*.jpg` in its folder.
fn skin_pictures(kind: &str) -> Vec<String> {
    let folder = crate::game_settings::skin_folder(crate::window::GLASS_SKIN);
    let names = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.filter(|name| name.starts_with(kind) && name.ends_with(".jpg")).collect();
    names.sort();
    names
}

/// One of the skin's own loading pictures, by `seed`.
pub fn loading_picture(gpu: &Gpu, seed: usize) -> Option<Texture> {
    let names = skin_pictures("loading");
    let name = names.get(seed % names.len().max(1))?;
    Some(gpu.picture(&skin_image(name)?))
}

/// One of the skin's own pictures of the warp or a skill (`prims::warp_rune`, `prims::skill_art`), with its own transparency.
pub fn warp_picture(gpu: &Gpu, name: &str) -> Option<Texture> {
    Some(gpu.texture(&skin_image(name)?, true))
}

/// One of the skin's own pixel pictures (`cast_fx`), its pixels kept at any size.
pub fn pixel_picture(gpu: &Gpu, name: &str) -> Option<Texture> {
    Some(gpu.texture(&skin_image(name)?, false))
}

/// A sharper picture of an item than the game data's, when the skin has one (`items/<id>.png`).
pub fn item_art(id: u32) -> Option<RgbaImage> {
    skin_image(&format!("items/{id}.png"))
}

/// Item `id`'s picture with its white paper: the skin's own, else the game data's (`painted`).
pub fn painted_item(grf: &rustnarok_client::grf::Grf, id: u32, path: &str) -> Option<RgbaImage> {
    item_art(id).or_else(|| painted(grf, path))
}

/// The item picture at `path` in the game data, enlarged if the skin has it so (`paper/<grf::content_key>.jpg`, which
/// `examples/item_papers.rs` names).
pub fn painted(grf: &rustnarok_client::grf::Grf, path: &str) -> Option<RgbaImage> {
    let bytes = grf.read(path).ok()?;
    skin_image(&format!("paper/{}.jpg", rustnarok_client::grf::content_key(&bytes))).or_else(|| crate::render::load_image(grf, path).ok())
}

/// An item's picture as it's painted, on a card of its own white paper with round corners, `w` by `h` interface pixels.
pub fn on_paper(image: &RgbaImage, [w, h]: [u32; 2]) -> Option<RgbaImage> {
    const ROUND: f32 = 7.0;
    /// The white left round the picture, and how much larger than the game's own, 75 wide, it's drawn at most.
    const MARGIN: u32 = 4;
    const MOST: f32 = 1.25;
    // On the paper, and what of it isn't bare.
    let mut sheet = RgbaImage::from_pixel(image.width(), image.height(), Rgba([255; 4]));
    image::imageops::overlay(&mut sheet, image, 0, 0);
    let drawn = || sheet.enumerate_pixels().filter(|(.., pixel)| pixel.0[..3].iter().any(|&channel| channel < 248));
    let (left, right) = (drawn().map(|(x, ..)| x).min()?, drawn().map(|(x, ..)| x).max()? + 1);
    let (top, bottom) = (drawn().map(|(_, y, _)| y).min()?, drawn().map(|(_, y, _)| y).max()? + 1);
    let cut = image::imageops::crop_imm(&sheet, left, top, right - left, bottom - top).to_image();
    let [room_w, room_h] = [w, h].map(|side| (side.saturating_sub(MARGIN * 2) * HD) as f32);
    let scale = (room_w / cut.width() as f32).min(room_h / cut.height() as f32).min(MOST * HD as f32 * 75.0 / image.width().max(75) as f32);
    let size = [cut.width(), cut.height()].map(|side| ((side as f32 * scale).round() as u32).max(1));
    let cut = image::imageops::resize(&cut, size[0], size[1], image::imageops::FilterType::CatmullRom);
    let mut card = RgbaImage::from_pixel(w * HD, h * HD, Rgba([255; 4]));
    image::imageops::replace(&mut card, &cut, i64::from((w * HD).saturating_sub(size[0]) / 2), i64::from((h * HD).saturating_sub(size[1]) / 2));
    for (x, y, pixel) in card.enumerate_pixels_mut() {
        let d = rounded_box_sdf((x as f32 + 0.5) / HD as f32, (y as f32 + 0.5) / HD as f32, w as f32, h as f32, [ROUND; 4]);
        pixel[3] = ((0.5 - d * HD as f32).clamp(0.0, 1.0) * 255.0) as u8;
    }
    Some(card)
}

/// The picture for one of the player's numbers, when the skin has it (`stats/str.png` and so on).
pub fn stat_art(name: &str) -> Option<RgbaImage> {
    skin_image(&format!("stats/{name}.png"))
}

/// Large gold words with their shadow, `size` interface pixels at 2× HD.
pub fn gold_title(font: &rustnarok_client::text::Font, words: &str, size: f32) -> RgbaImage {
    let ink = font.render_ui_bold(words, TEXT, size * HD as f32);
    let (w, h) = ink.dimensions();
    let seen = |x: i64, y: i64| if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) { 0 } else { ink.get_pixel(x as u32, y as u32)[3] };
    RgbaImage::from_fn(w + 6, h + 6, |x, y| {
        let (x, y) = (i64::from(x) - 2, i64::from(y) - 2);
        let mut soft = 0;
        for (dx, dy) in [(0, 1), (2, 3), (4, 3), (2, 5), (2, 1), (0, 3)] {
            soft += u32::from(seen(x - dx + 1, y - dy + 1));
        }
        let shadow = [0x12, 0x08, 0x20, (soft / 6).min(220) as u8];
        // Light above, a darker band just under the middle, warm below.
        let down = y as f32 / h as f32;
        let mut gold = if down < 0.55 {
            lerp_rgba([0xFF, 0xF6, 0xD8, 0xFF], [0xF4, 0xCC, 0x78, 0xFF], (down - 0.2) / 0.35)
        } else {
            lerp_rgba([0xD8, 0xA0, 0x48, 0xFF], [0xFF, 0xE0, 0x9C, 0xFF], (down - 0.55) / 0.3)
        };
        gold[3] = seen(x, y);
        Rgba(over(shadow, gold))
    })
}

/// `image` without its empty edges, fitted in the middle of `w × h` interface pixels at 2× HD. Each pixel is the average
/// of all it covers, so a big picture keeps its fine lines. None for an empty picture.
fn shrink(image: &RgbaImage, w: u32, h: u32) -> Option<RgbaImage> {
    fit_picture(image, w, h, f32::MAX)
}

/// Like `shrink`, a small picture enlarged at most `most` times.
pub fn fit_picture(image: &RgbaImage, w: u32, h: u32, most: f32) -> Option<RgbaImage> {
    let seen = || image.enumerate_pixels().filter(|(.., pixel)| pixel[3] > 8);
    let (left, right) = (seen().map(|(x, ..)| x).min()?, seen().map(|(x, ..)| x).max()? + 1);
    let (top, bottom) = (seen().map(|(_, y, _)| y).min()?, seen().map(|(_, y, _)| y).max()? + 1);
    let [across, down] = [right - left, bottom - top].map(|side| side as f32);
    let (w, h) = (w * HD, h * HD);
    let step = (across / w as f32).max(down / h as f32).max(1.0 / (most * HD as f32));
    // Where a pixel starts in the picture, the picture in the middle.
    let from = |n: u32, size: u32, start: u32, side: f32| start as f32 + side * 0.5 + (n as f32 - size as f32 * 0.5) * step;
    Some(RgbaImage::from_fn(w, h, |x, y| {
        let (x0, y0) = (from(x, w, left, across), from(y, h, top, down));
        let mut sum = [0.0f32; 4];
        for sy in y0.floor() as i64..(y0 + step).ceil() as i64 {
            for sx in x0.floor() as i64..(x0 + step).ceil() as i64 {
                let inside = sx >= 0 && sy >= 0 && sx < i64::from(image.width()) && sy < i64::from(image.height());
                if !inside {
                    continue;
                }
                let part = |at: i64, from: f32| (from + step).min(at as f32 + 1.0) - from.max(at as f32);
                let pixel = image.get_pixel(sx as u32, sy as u32);
                let weight = part(sx, x0) * part(sy, y0) * f32::from(pixel[3]) / 255.0;
                for (sum, channel) in sum.iter_mut().zip(&pixel.0[..3]) {
                    *sum += f32::from(*channel) * weight;
                }
                sum[3] += weight;
            }
        }
        if sum[3] <= 0.0 {
            return Rgba([0; 4]);
        }
        let [r, g, b] = [sum[0], sum[1], sum[2]].map(|channel| (channel / sum[3]).round() as u8);
        Rgba([r, g, b, (sum[3] / (step * step) * 255.0).round().min(255.0) as u8])
    }))
}

/// Bakes the 2× HD top-left gold-beveled shield emblem + winged sword (`40×34` logical) for `TechWindow` banners.
fn bake_banner_left(emblem: Option<&RgbaImage>) -> RgbaImage {
    let (w, h) = (40u32, 34u32);
    let (wf, hf) = (w as f32, h as f32);
    let shield = [[19.0, 1.0], [34.0, 6.0], [34.0, 23.0], [19.0, 33.0], [4.0, 23.0], [4.0, 6.0]];
    let shield_in = [[19.0, 4.0], [31.0, 8.0], [31.0, 21.5], [19.0, 29.5], [7.0, 21.5], [7.0, 8.0]];
    let blade = [[19.0, 8.5], [20.7, 11.2], [20.3, 21.5], [19.0, 23.8], [17.7, 21.5], [17.3, 11.2]];
    let guard = [[15.0, 19.6], [23.0, 19.6], [22.2, 21.3], [15.8, 21.3]];
    let wing_l = [[17.6, 14.0], [10.8, 11.2], [11.6, 14.2], [13.2, 16.5], [16.8, 18.6]];
    let wing_r = [[20.4, 14.0], [27.2, 11.2], [26.4, 14.2], [24.8, 16.5], [21.2, 18.6]];
    let emblem = emblem.and_then(|image| shrink(image, 30, 32));
    let mut image = ssaa_image(w, h, |px, py| {
        let mut col = if px >= 20.0 && (5.0..=30.0).contains(&py) {
            let ty = ((py - 5.0) / 25.0).clamp(0.0, 1.0);
            let mut b = lerp_rgba([0x18, 0x2F, 0x52, 0xF8], [0x0B, 0x16, 0x2B, 0xFA], ty);
            if !(6.8..=28.2).contains(&py) {
                b = over(b, [0xE6, 0xBF, 0x70, 0xFF]);
            }
            b
        } else {
            [0, 0, 0, 0]
        };

        let ds = poly_sdf(px, py, &shield);
        // The skin's own emblem takes the drawn shield's place.
        let cov = if emblem.is_some() { 0.0 } else { (0.5 - ds).clamp(0.0, 1.0) };
        if cov > 0.0 {
            let di = poly_sdf(px, py, &shield_in);
            let mut sc = if di <= 0.0 {
                let dist = ((px - 19.0) / 13.0).hypot((py - 16.0) / 14.0).min(1.0);
                lerp_rgba([0x1E, 0x37, 0x62, 0xFC], [0x0A, 0x14, 0x28, 0xFE], dist)
            } else {
                let light = (((19.0 - px) / wf + (16.0 - py) / hf) * 0.8 + 0.5).clamp(0.0, 1.0);
                lerp_rgba([0x9A, 0x72, 0x2C, 0xFF], [0xFF, 0xF0, 0xC2, 0xFF], light)
            };
            let wcov = (0.5 - poly_sdf(px, py, &wing_l).min(poly_sdf(px, py, &wing_r))).clamp(0.0, 1.0);
            if wcov > 0.0 {
                let wg = lerp_rgba([0xFA, 0xDF, 0x9C, 0xFF], [0xC9, 0x9B, 0x44, 0xFF], ((py - 11.0) / 8.0).clamp(0.0, 1.0));
                sc = over(sc, [wg[0], wg[1], wg[2], (255.0 * wcov).round() as u8]);
            }
            let bcov = (0.5 - poly_sdf(px, py, &blade).min(poly_sdf(px, py, &guard))).clamp(0.0, 1.0);
            if bcov > 0.0 {
                let bc = if px < 19.0 { [0xFF, 0xF8, 0xE2, 0xFF] } else { [0xE6, 0xC4, 0x78, 0xFF] };
                sc = over(sc, [bc[0], bc[1], bc[2], (255.0 * bcov).round() as u8]);
            }
            sc[3] = (f32::from(sc[3]) * cov).round() as u8;
            col = over(col, sc);
        }
        col
    });
    for (x, y, pixel) in emblem.iter().flat_map(|emblem| emblem.enumerate_pixels()) {
        let under = image.get_pixel_mut(x + 4 * HD, y + HD);
        *under = Rgba(over(under.0, pixel.0));
    }
    image
}

/// Bakes the 2× HD middle repeatable slice (`4×34` logical) of the `TechWindow` title banner.
fn bake_banner_mid() -> RgbaImage {
    ssaa_image(4, 34, |_, py| {
        if !(5.0..=30.0).contains(&py) {
            return [0, 0, 0, 0];
        }
        let ty = ((py - 5.0) / 25.0).clamp(0.0, 1.0);
        let mut col = lerp_rgba([0x18, 0x2F, 0x52, 0xF8], [0x0B, 0x16, 0x2B, 0xFA], ty);
        if py < 6.8 {
            col = [0xF2, 0xD4, 0x8F, 0xFF];
        } else if py < 8.0 {
            col = over(col, [0x76, 0xC8, 0xF8, 0x55]);
        } else if py > 28.2 {
            col = [0xC4, 0x99, 0x4A, 0xFF];
        }
        col
    })
}

/// Bakes the 2× HD pointed-right gold-beveled cap (`22×34` logical) of the `TechWindow` title banner, with a diamond pip.
fn bake_banner_right() -> RgbaImage {
    let (w, h) = (22u32, 34u32);
    let pts = [[0.0, 5.0], [9.0, 5.0], [21.0, 17.5], [9.0, 30.0], [0.0, 30.0]];
    let pip = [[11.0, 15.0], [13.5, 17.5], [11.0, 20.0], [8.5, 17.5]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = ((py - 5.0) / 25.0).clamp(0.0, 1.0);
        let mut col = lerp_rgba([0x18, 0x2F, 0x52, 0xF8], [0x0B, 0x16, 0x2B, 0xFA], ty);
        if px > 1.5 && d > -1.8 {
            let t = ((d + 1.8) / 1.8).clamp(0.0, 1.0);
            let gold = if py < 17.5 { [0xF2, 0xD4, 0x8F, (255.0 * t).round() as u8] } else { [0xC4, 0x99, 0x4A, (255.0 * t).round() as u8] };
            col = over(col, gold);
        } else if py < 6.8 {
            col = [0xF2, 0xD4, 0x8F, 0xFF];
        } else if py > 28.2 {
            col = [0xC4, 0x99, 0x4A, 0xFF];
        }
        let dp = poly_sdf(px, py, &pip);
        if dp < 0.5 {
            let pc = (0.5 - dp).clamp(0.0, 1.0);
            col = over(col, [0xF8, 0xE2, 0xA8, (240.0 * pc).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD pointed hexagonal cost badge (`36×17` logical) with crisp gold-slate metallic rim.
fn bake_cost_pill() -> RgbaImage {
    let (w, h) = (36u32, 17u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[6.0, 1.0], [wf - 6.0, 1.0], [wf - 1.0, hf * 0.5], [wf - 6.0, hf - 1.0], [6.0, hf - 1.0], [1.0, hf * 0.5]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0x14, 0x22, 0x39, 0xEC], [0x09, 0x11, 0x20, 0xF2], (py / hf).clamp(0.0, 1.0));
        let rim = (d + 1.3).clamp(0.0, 1.0);
        if rim > 0.0 {
            col = over(col, [0xB8, 0x9F, 0x6E, (215.0 * rim).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD ice-blue glowing raise button (`16×16` logical) with either a `+` (`triangle == false`) or `▲` (`triangle == true`).
fn bake_raise_button(triangle: bool, hovered: bool) -> RgbaImage {
    let (w, h) = (16u32, 16u32);
    let (wf, hf) = (w as f32, h as f32);
    let (top, bot, rim) = if hovered {
        ([0x5E, 0xB8, 0xF5, 0xFC], [0x26, 0x6D, 0xB2, 0xFC], [0xF7, 0xE3, 0xAE, 0xFF])
    } else {
        ([0x3F, 0x94, 0xD4, 0xF6], [0x1A, 0x4E, 0x86, 0xFA], [0x90, 0xD6, 0xFF, 0xEB])
    };
    let tri = [[8.0, 4.2], [12.2, 11.2], [3.8, 11.2]];
    ssaa_image(w, h, |px, py| {
        let d = rounded_box_sdf(px, py, wf, hf, [3.5; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = lerp_rgba(top, bot, ty);
        if ty < 0.45 {
            col = over(col, [255, 255, 255, ((1.0 - ty / 0.45) * 65.0).round() as u8]);
        }
        let r = (d + 1.3).clamp(0.0, 1.0);
        if r > 0.0 {
            col = over(col, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * r).round() as u8]);
        }
        let glyph = if triangle {
            (0.5 - poly_sdf(px, py, &tri)).clamp(0.0, 1.0)
        } else {
            let hbar = (py - 8.0).abs() <= 1.05 && (4.0..=12.0).contains(&px);
            let vbar = (px - 8.0).abs() <= 1.05 && (4.0..=12.0).contains(&py);
            if hbar || vbar { 1.0 } else { 0.0 }
        };
        if glyph > 0.0 {
            col = over(col, [0xFA, 0xFC, 0xFF, (255.0 * glyph).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round() as u8;
        col
    })
}

/// Bakes a crisp 2× HD `7×7` glowing ice-blue diamond bullet for Glass item info & tooltip stat lists.
fn bake_bullet_diamond() -> RgbaImage {
    let outer = [[3.5, 0.7], [6.3, 3.5], [3.5, 6.3], [0.7, 3.5]];
    let inner = [[3.5, 1.9], [5.1, 3.5], [3.5, 5.1], [1.9, 3.5]];
    ssaa_image(7, 7, |px, py| {
        let mut col = [0, 0, 0, 0];
        let cov_out = (0.5 - poly_sdf(px, py, &outer)).clamp(0.0, 1.0);
        if cov_out > 0.0 {
            col = over(col, [0x50, 0xBE, 0xF5, (235.0 * cov_out).round() as u8]);
        }
        let cov_in = (0.5 - poly_sdf(px, py, &inner)).clamp(0.0, 1.0);
        if cov_in > 0.0 {
            col = over(col, [0xC6, 0xF2, 0xFF, (255.0 * cov_in).round() as u8]);
        }
        col
    })
}

/// Bakes the 2× HD ornate glowing cyan-gold diamond emblem (`28×12` logical) for section dividers.
fn bake_diamond_emblem() -> RgbaImage {
    let (w, h) = (28u32, 12u32);
    let center = [[14.0, 1.0], [20.0, 6.0], [14.0, 11.0], [8.0, 6.0]];
    let core = [[14.0, 3.2], [17.4, 6.0], [14.0, 8.8], [10.6, 6.0]];
    let left = [[4.0, 3.5], [7.0, 6.0], [4.0, 8.5], [1.0, 6.0]];
    let right = [[24.0, 3.5], [27.0, 6.0], [24.0, 8.5], [21.0, 6.0]];
    ssaa_image(w, h, |px, py| {
        let mut col = [0, 0, 0, 0];
        for wing in [&left, &right] {
            let dw = poly_sdf(px, py, wing);
            let c = (0.5 - dw).clamp(0.0, 1.0);
            if c > 0.0 {
                col = over(col, [0xD7, 0xA9, 0x57, (220.0 * c).round() as u8]);
            }
        }
        let dc = poly_sdf(px, py, &center);
        let cc = (0.5 - dc).clamp(0.0, 1.0);
        if cc > 0.0 {
            let mut dcol = [0x11, 0x22, 0x3D, 0xF8];
            let rim = (dc + 1.5).clamp(0.0, 1.0);
            if rim > 0.0 {
                dcol = over(dcol, [0xE6, 0xBF, 0x70, (255.0 * rim).round() as u8]);
            }
            let dk = poly_sdf(px, py, &core);
            let kc = (0.5 - dk).clamp(0.0, 1.0);
            if kc > 0.0 {
                dcol = over(dcol, [0x82, 0xDC, 0xFF, (240.0 * kc).round() as u8]);
            }
            dcol[3] = (f32::from(dcol[3]) * cc).round() as u8;
            col = over(col, dcol);
        }
        col
    })
}

/// Bakes a 2×2 SSAA chamfered double-beveled square hotbar slot tile (`size × size`), empty or occupied.
fn bake_hotbar_slot(size: u32, occupied: bool) -> RgbaImage {
    let sf = size as f32;
    let c = 4.5;
    let outer = [[c, 0.5], [sf - c, 0.5], [sf - 0.5, c], [sf - 0.5, sf - c], [sf - c, sf - 0.5], [c, sf - 0.5], [0.5, sf - c], [0.5, c]];
    ssaa_image(size, size, |px, py| {
        let d = poly_sdf(px, py, &outer);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / sf).clamp(0.0, 1.0);
        let mut col = if occupied {
            lerp_rgba([0x12, 0x22, 0x3B, 0xF6], [0x08, 0x10, 0x20, 0xFA], ty)
        } else {
            lerp_rgba([0x07, 0x0F, 0x1D, 0xEE], [0x0B, 0x15, 0x26, 0xF2], ty)
        };
        if d > -1.35 {
            let t = ((d + 1.35) / 1.35).clamp(0.0, 1.0);
            let rim = if occupied {
                lerp_rgba([0xC8, 0xA6, 0x62, 0xFF], [0xF6, 0xDF, 0xA2, 0xFF], 1.0 - ty)
            } else {
                lerp_rgba([0x54, 0x76, 0xA0, 0xFF], [0x86, 0xAC, 0xD8, 0xFF], 1.0 - ty)
            };
            col = over(col, [rim[0], rim[1], rim[2], (235.0 * t).round() as u8]);
        } else if d > -2.6 {
            col = over(col, [0x04, 0x09, 0x14, 0xDC]);
        } else if d > -3.5 {
            let inner = if occupied { [0xE6, 0xBD, 0x6D, 0x52] } else { [0x76, 0x9E, 0xCC, 0x42] };
            col = over(col, inner);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA protruding chamfered left row tab (`18×34`, flush with 34×34 hotbar slots).
fn bake_hotbar_tab(active: bool) -> RgbaImage {
    let (w, h) = (18u32, 34u32);
    let (wf, hf) = (w as f32, h as f32);
    let pts = [[5.0, 1.0], [wf - 1.0, 1.0], [wf - 1.0, hf - 1.0], [5.0, hf - 1.0], [1.0, hf - 5.0], [1.0, 5.0]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if active {
            lerp_rgba([0x8C, 0x6D, 0x35, 0xF8], [0x4B, 0x36, 0x16, 0xFA], ty)
        } else {
            lerp_rgba([0x15, 0x26, 0x42, 0xEC], [0x0A, 0x14, 0x26, 0xF2], ty)
        };
        if active && ty < 0.45 {
            col = over(col, [0xFF, 0xF4, 0xCE, ((1.0 - ty / 0.45) * 60.0).round() as u8]);
        }
        if d > -1.5 {
            let t = ((d + 1.5) / 1.5).clamp(0.0, 1.0);
            let rim = if active { [0xFF, 0xEC, 0xB8, (255.0 * t).round() as u8] } else { [0x6A, 0x8E, 0xB8, (200.0 * t).round() as u8] };
            col = over(col, rim);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA wide chamfered inventory item card (`66×38`, `[empty, occupied]`).
fn bake_inv_slot(w: u32, h: u32, occupied: bool) -> RgbaImage {
    let (wf, hf) = (w as f32, h as f32);
    let c = 4.0;
    let pts = [[c, 1.0], [wf - c, 1.0], [wf - 1.0, c], [wf - 1.0, hf - c], [wf - c, hf - 1.0], [c, hf - 1.0], [1.0, hf - c], [1.0, c]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if occupied {
            lerp_rgba([0x12, 0x22, 0x3B, 0xEA], [0x09, 0x12, 0x22, 0xF2], ty)
        } else {
            lerp_rgba([0x0C, 0x17, 0x29, 0xD8], [0x08, 0x10, 0x1E, 0xE4], ty)
        };
        if occupied && ty < 0.35 {
            col = over(col, [0x90, 0xC6, 0xFA, ((1.0 - ty / 0.35) * 20.0).round() as u8]);
        }
        if d > -1.35 {
            let t = ((d + 1.35) / 1.35).clamp(0.0, 1.0);
            let rim = if occupied {
                lerp_rgba([0x96, 0xAE, 0xCC, 0xFF], [0xDF, 0xCB, 0x9C, 0xFF], 1.0 - ty * 0.7)
            } else {
                lerp_rgba([0x36, 0x4D, 0x6C, 0xFF], [0x54, 0x72, 0x98, 0xFF], 1.0 - ty)
            };
            col = over(col, [rim[0], rim[1], rim[2], (235.0 * t).round() as u8]);
        } else if d > -2.35 {
            col = over(col, [0x04, 0x09, 0x14, 0xCC]);
        } else if occupied && d > -3.1 {
            col = over(col, [0x7E, 0xA8, 0xD6, 0x2A]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA 14×14 magnifying-glass search icon for the Glass inventory search bar.
fn bake_search_icon() -> RgbaImage {
    ssaa_image(14, 14, |px, py| {
        let mut col = [0u8; 4];
        // Lens ring centered at (5.6, 5.6), radius 3.6.
        let r = (px - 5.6).hypot(py - 5.6);
        let ring = (1.15 - (r - 3.6).abs()).clamp(0.0, 1.0);
        if ring > 0.0 {
            col = over(col, [0x9C, 0xB8, 0xDC, (240.0 * ring).round() as u8]);
        }
        // Diagonal handle from (8.3, 8.3) to (12.2, 12.2).
        let (ax, ay, bx, by) = (8.3f32, 8.3f32, 12.2f32, 12.2f32);
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let dist = (px - (ax + t * dx)).hypot(py - (ay + t * dy));
        let handle = (1.15 - dist).clamp(0.0, 1.0);
        if handle > 0.0 {
            col = over(col, [0x9C, 0xB8, 0xDC, (245.0 * handle).round() as u8]);
        }
        col
    })
}

/// Bakes a 2×2 SSAA 16×16 glowing ice-blue pouch icon for the Glass inventory capacity counter.
fn bake_cyan_pouch_icon() -> RgbaImage {
    ssaa_image(16, 16, |px, py| {
        let mut col = [0u8; 4];
        // Soft ambient cyan halo behind the pouch.
        let halo = (1.0 - ((px - 8.0) / 7.5).hypot((py - 9.0) / 7.0)).clamp(0.0, 1.0);
        if halo > 0.0 {
            col = over(col, [0x58, 0xC8, 0xFF, (56.0 * halo * halo).round() as u8]);
        }
        // Flared tie top (`y = 2..5`).
        let top = [[5.5, 2.0], [10.5, 2.0], [9.4, 5.2], [6.6, 5.2]];
        let dt = poly_sdf(px, py, &top);
        let cov_t = (0.5 - dt).clamp(0.0, 1.0);
        if cov_t > 0.0 {
            let mut c = lerp_rgba([0xA8, 0xEA, 0xFF, 0xFF], [0x4B, 0x9C, 0xD8, 0xFF], ((py - 2.0) / 3.5).clamp(0.0, 1.0));
            c[3] = (255.0 * cov_t).round() as u8;
            col = over(col, c);
        }
        // Plump pouch body (`y = 5..14.5`).
        let body_d = ((px - 8.0) / 5.3).hypot((py - 10.0) / 4.7) - 1.0;
        let cov_b = (0.5 - body_d * 4.8).clamp(0.0, 1.0);
        if cov_b > 0.0 {
            let light = (1.0 - ((px - 6.3) / 6.0).hypot((py - 8.2) / 5.5)).clamp(0.0, 1.0);
            let mut c = lerp_rgba([0x2B, 0x7A, 0xBE, 0xFF], [0xB8, 0xF2, 0xFF, 0xFF], light);
            if body_d > -0.18 {
                c = over(c, [0x14, 0x45, 0x76, 0x90]);
            }
            c[3] = (255.0 * cov_b).round() as u8;
            col = over(col, c);
        }
        // Crisp gold drawstring tie band at `y = 5.4`.
        if (5.6..=10.4).contains(&px) && (4.8..=6.2).contains(&py) {
            col = over(col, [0xF0, 0xCC, 0x7C, 0xF0]);
        }
        col
    })
}

/// Bakes a 2×2 SSAA 14×14 padlock icon (`locked = true` → warm antique gold closed lock; `false` → slate open lock).
fn bake_lock_icon(locked: bool) -> RgbaImage {
    ssaa_image(14, 14, |px, py| {
        let mut col = [0u8; 4];
        let shackle_col = if locked { [0xF4, 0xD4, 0x86, 0xFF] } else { [0x8E, 0xA8, 0xC8, 0xE0] };
        let body_top = if locked { [0xF0, 0xCA, 0x76, 0xFF] } else { [0x7E, 0x98, 0xB8, 0xE8] };
        let body_bot = if locked { [0xAE, 0x7E, 0x2C, 0xFF] } else { [0x4B, 0x62, 0x80, 0xEE] };
        // Shackle arch (`y <= 6.8`), shifted slightly open on right when unlocked.
        let r = (px - 7.0).hypot(py - 5.2);
        let in_arch = py <= 6.8 && (locked || px < 8.4 || py < 5.0);
        if in_arch {
            let arch = (1.1 - (r - 2.6).abs()).clamp(0.0, 1.0);
            if arch > 0.0 {
                col = over(col, [shackle_col[0], shackle_col[1], shackle_col[2], (f32::from(shackle_col[3]) * arch).round() as u8]);
            }
        }
        // Padlock body (`x = 3..11`, `y = 6.2..12.6`).
        let bd = rounded_box_sdf(px - 2.5, py - 6.0, 9.0, 6.8, [1.5; 4]);
        let cov = (0.5 - bd).clamp(0.0, 1.0);
        if cov > 0.0 {
            let ty = ((py - 6.0) / 6.8).clamp(0.0, 1.0);
            let mut c = lerp_rgba(body_top, body_bot, ty);
            // Dark keyhole dot + stem.
            let hole = (px - 7.0).hypot(py - 8.7) < 1.1 || ((6.4..=7.6).contains(&px) && (8.7..=10.8).contains(&py));
            if hole {
                c = [0x14, 0x1E, 0x30, 0xFF];
            }
            c[3] = (f32::from(c[3]) * cov).round() as u8;
            col = over(col, c);
        }
        col
    })
}

/// Bakes a 2×2 SSAA 56×22 glowing emerald / midnight-slate pill toggle switch (`[off, on]`) for Glass Vigrid Auto.
fn bake_auto_switch(on: bool) -> RgbaImage {
    let (w, h) = (56u32, 22u32);
    let (wf, hf) = (w as f32, h as f32);
    let knob_x = if on { wf - 11.0 } else { 11.0 };
    let knob_y = hf * 0.5;
    ssaa_image(w, h, |px, py| {
        let d = rounded_box_sdf(px, py, wf, hf, [hf * 0.5; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if on {
            lerp_rgba([0x19, 0x6E, 0x45, 0xF4], [0x0E, 0x42, 0x29, 0xFA], ty)
        } else {
            lerp_rgba([0x12, 0x20, 0x36, 0xEE], [0x0A, 0x13, 0x24, 0xF6], ty)
        };
        if on {
            // Soft radial emerald glow around the circular knob.
            let glow = (1.0 - (px - knob_x).hypot(py - knob_y) / 18.0).clamp(0.0, 1.0);
            if glow > 0.0 {
                col = over(col, [0x6E, 0xFF, 0xB8, (82.0 * glow * glow).round() as u8]);
            }
        }
        // Crisp luminous rim.
        if d > -1.35 {
            let t = ((d + 1.35) / 1.35).clamp(0.0, 1.0);
            let rim = if on { [0x58, 0xEC, 0xA0, (240.0 * t).round() as u8] } else { [0x52, 0x70, 0x98, (205.0 * t).round() as u8] };
            col = over(col, rim);
        }
        // Circular knob with soft inner specular highlight.
        let kd = (px - knob_x).hypot(py - knob_y) - 7.2;
        let kcov = (0.5 - kd).clamp(0.0, 1.0);
        if kcov > 0.0 {
            let light = (1.0 - (px - (knob_x - 2.0)).hypot(py - (knob_y - 2.2)) / 9.5).clamp(0.0, 1.0);
            let mut kc = if on {
                lerp_rgba([0x52, 0xE6, 0x9E, 0xFF], [0xEE, 0xFF, 0xF6, 0xFF], light)
            } else {
                lerp_rgba([0x5E, 0x76, 0x96, 0xFF], [0xB6, 0xC8, 0xDF, 0xFF], light)
            };
            kc[3] = (255.0 * kcov).round() as u8;
            col = over(col, kc);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA 16×16 crisp circular crosshair reticle for Glass Vigrid Auto's Target tab.
fn bake_crosshair_icon() -> RgbaImage {
    ssaa_image(16, 16, |px, py| {
        let mut col = [0u8; 4];
        let dx = px - 8.0;
        let dy = py - 8.0;
        let r = dx.hypot(dy);
        // Outer circular reticle ring (`r = 5.2`).
        let ring = (1.0 - (r - 5.2).abs()).clamp(0.0, 1.0);
        if ring > 0.0 {
            col = over(col, [0xD4, 0xE2, 0xF4, (235.0 * ring).round() as u8]);
        }
        // 4 cardinal ticks extending across the ring (`r = 3.0..7.2`).
        let h_tick = (0.85 - dy.abs()).clamp(0.0, 1.0) * if (3.0..=7.3).contains(&dx.abs()) { 1.0 } else { 0.0 };
        let v_tick = (0.85 - dx.abs()).clamp(0.0, 1.0) * if (3.0..=7.3).contains(&dy.abs()) { 1.0 } else { 0.0 };
        let tick = h_tick.max(v_tick);
        if tick > 0.0 {
            col = over(col, [0xF2, 0xCA, 0x76, (245.0 * tick).round() as u8]);
        }
        // Warm crimson-gold center target dot.
        let dot = (1.6 - r).clamp(0.0, 1.0);
        if dot > 0.0 {
            col = over(col, [0xF0, 0x6A, 0x66, (250.0 * dot).round() as u8]);
        }
        col
    })
}

/// Bakes a 2×2 SSAA 16×16 glowing ice-blue radio circle (`[off, on]`).
fn bake_radio_icon(on: bool) -> RgbaImage {
    ssaa_image(16, 16, |px, py| {
        let mut col = [0u8; 4];
        let r = (px - 8.0).hypot(py - 8.0);
        if on {
            let halo = (1.0 - r / 7.8).clamp(0.0, 1.0);
            if halo > 0.0 {
                col = over(col, [0x58, 0xC8, 0xFF, (95.0 * halo * halo).round() as u8]);
            }
            let ring = (1.15 - (r - 5.6).abs()).clamp(0.0, 1.0);
            if ring > 0.0 {
                col = over(col, [0x7E, 0xDC, 0xFF, (250.0 * ring).round() as u8]);
            }
            let dot = (3.4 - r).clamp(0.0, 1.0);
            if dot > 0.0 {
                let c = lerp_rgba([0x7E, 0xDC, 0xFF, 0xFF], [0xF2, 0xFC, 0xFF, 0xFF], (1.0 - r / 3.4).clamp(0.0, 1.0));
                col = over(col, [c[0], c[1], c[2], (255.0 * dot).round() as u8]);
            }
        } else {
            let ring = (1.05 - (r - 5.6).abs()).clamp(0.0, 1.0);
            if ring > 0.0 {
                col = over(col, [0x5A, 0x74, 0x98, (220.0 * ring).round() as u8]);
            }
        }
        col
    })
}

/// Bakes a 2×2 SSAA 10×7 crisp ice-blue downward triangle (`▼`) for Glass dropdown selectors.
fn bake_down_cyan_icon() -> RgbaImage {
    let pts = [[1.2, 1.2], [8.8, 1.2], [5.0, 5.8]];
    ssaa_image(10, 7, |px, py| {
        let cov = (0.5 - poly_sdf(px, py, &pts)).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        [0x6E, 0xC6, 0xFA, (245.0 * cov).round() as u8]
    })
}

/// Bakes a 2×2 SSAA 10×10 luminous emerald online status dot with soft outer halo for Chat Room member rows.
fn bake_online_dot() -> RgbaImage {
    ssaa_image(10, 10, |px, py| {
        let dx = px - 5.0;
        let dy = py - 5.0;
        let r = dx.hypot(dy);
        let mut col = [0u8; 4];
        if r < 4.8 {
            let halo = (1.0 - r / 4.8).clamp(0.0, 1.0);
            col = over(col, [0x44, 0xDF, 0x7A, (90.0 * halo * halo).round() as u8]);
        }
        let cov = (3.1 - r).clamp(0.0, 1.0);
        if cov > 0.0 {
            let hi = (1.0 - (dx + 0.9).hypot(dy + 0.9) / 3.2).clamp(0.0, 1.0);
            let core = lerp_rgba([0x32, 0xC8, 0x6A, 0xFF], [0xB4, 0xFF, 0xC8, 0xFF], hi * 0.72);
            col = over(col, [core[0], core[1], core[2], (255.0 * cov).round() as u8]);
        }
        col
    })
}

/// Bakes a smooth 64×64 translucent midnight-navy smoke gradient for the frameless PvP Glass Chat log:
/// soft opaque core across the text area, feathering smoothly to 0 alpha at the top and right edges.
fn bake_chat_smoke() -> RgbaImage {
    let (w, h) = (64u32, 64u32);
    RgbaImage::from_fn(w, h, |x, y| {
        let u = (x as f32 + 0.5) / w as f32;
        let v = (y as f32 + 0.5) / h as f32;
        // Soft smoothstep fade along top (0..0.28), left (0..0.04), and right (0.76..1.0).
        let smooth = |t: f32| {
            let c = t.clamp(0.0, 1.0);
            c * c * (3.0 - 2.0 * c)
        };
        let top_fade = smooth(v / 0.28);
        let right_fade = 1.0 - smooth((u - 0.72) / 0.28);
        let left_fade = 0.72 + 0.28 * smooth(u / 0.08);
        let bot_boost = 0.84 + 0.16 * v;
        let a = (186.0 * top_fade * right_fade * left_fade * bot_boost).round().clamp(0.0, 255.0) as u8;
        Rgba([0x07, 0x0F, 0x1D, a])
    })
}

/// Bakes a sleek 2×2 SSAA single-row chamfered dark glass bottom bar (`40×26`, `cap = 10`) with subtle gold/slate rim.
fn bake_chat_bar_image() -> RgbaImage {
    let (w, h) = (40u32, 26u32);
    let (wf, hf) = (w as f32, h as f32);
    let c = 6.0;
    let pts = [[c, 1.0], [wf - c, 1.0], [wf - 1.0, hf * 0.5], [wf - c, hf - 1.0], [c, hf - 1.0], [1.0, hf * 0.5]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = lerp_rgba([0x14, 0x24, 0x3E, 0xFA], [0x0A, 0x14, 0x26, 0xFC], ty);
        if py < 9.0 && d < -1.4 {
            let s = 1.0 - py / 9.0;
            col = over(col, [0x90, 0xC8, 0xF5, (24.0 * s * s).round() as u8]);
        }
        let near_end = px < 9.0 || px > wf - 9.0;
        if d > -1.4 {
            let t = ((d + 1.4) / 1.4).clamp(0.0, 1.0);
            let rim = if near_end { [0xD7, 0xB2, 0x64, 0xE0] } else { [0x7E, 0x9C, 0xBE, 0xB8] };
            col = over(col, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * t).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA compact rounded capsule pill (`24×18`, `cap = 7`) for inline Glass Chat tabs (`PUBLIC`, `BATTLE`).
fn bake_chat_pill_image(active: bool) -> RgbaImage {
    let (w, h) = (24u32, 18u32);
    let (wf, hf) = (w as f32, h as f32);
    let r = (hf - 2.0) * 0.5;
    let cy = hf * 0.5;
    let x0 = 1.0 + r;
    let x1 = wf - 1.0 - r;
    ssaa_image(w, h, |px, py| {
        let cx = px.clamp(x0, x1);
        let d = (px - cx).hypot(py - cy) - r;
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / hf).clamp(0.0, 1.0);
        let mut col = if active {
            lerp_rgba([0x1D, 0x3D, 0x64, 0xF2], [0x0E, 0x20, 0x38, 0xF6], ty)
        } else {
            lerp_rgba([0x13, 0x21, 0x36, 0xB8], [0x0C, 0x16, 0x26, 0xC8], ty)
        };
        if active && py < 8.0 && d < -1.3 {
            let s = 1.0 - py / 8.0;
            col = over(col, [0x7E, 0xD4, 0xFF, (44.0 * s * s).round() as u8]);
        }
        if d > -1.35 {
            let t = ((d + 1.35) / 1.35).clamp(0.0, 1.0);
            let rim = if active { lerp_rgba([0xE8, 0xC6, 0x76, 0xFF], [0xA8, 0x82, 0x3B, 0xFF], ty) } else { [0x5E, 0x78, 0x9A, 0x90] };
            col = over(col, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * t).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes a 2×2 SSAA 48×48 muted antique-gold/slate compass-over-open-book emblem for the Vigrid Database empty pane.
fn bake_db_empty_emblem() -> RgbaImage {
    let (w, h) = (48u32, 48u32);
    let tone = [0x92, 0x9C, 0xAA];
    let hi = [0xC6, 0xB8, 0x96];
    ssaa_image(w, h, |px, py| {
        let mut col = [0u8; 4];
        // Open book pages along the lower half (`y = 28..44`).
        let left_page = [[7.0, 39.0], [11.0, 28.0], [23.5, 31.0], [23.5, 43.0]];
        let right_page = [[41.0, 39.0], [37.0, 28.0], [24.5, 31.0], [24.5, 43.0]];
        for page in [&left_page, &right_page] {
            let d = poly_sdf(px, py, page);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let mut c = [tone[0], tone[1], tone[2], (70.0 * cov).round() as u8];
                if d > -1.8 {
                    c = [hi[0], hi[1], hi[2], (165.0 * cov).round() as u8];
                }
                col = over(col, c);
            }
        }
        // Subtle base cover underline under the open book.
        if (6.0..=42.0).contains(&px) && (41.5..=44.0).contains(&py) {
            col = over(col, [tone[0], tone[1], tone[2], 125]);
        }
        // Ornate compass rose floating above the open book (`cx = 24, cy = 19`).
        let dx = px - 24.0;
        let dy = py - 19.0;
        let r = dx.hypot(dy);
        let outer_ring = (1.15 - (r - 11.0).abs()).clamp(0.0, 1.0);
        if outer_ring > 0.0 {
            col = over(col, [hi[0], hi[1], hi[2], (175.0 * outer_ring).round() as u8]);
        }
        let inner_ring = (0.85 - (r - 8.2).abs()).clamp(0.0, 1.0);
        if inner_ring > 0.0 {
            col = over(col, [tone[0], tone[1], tone[2], (125.0 * inner_ring).round() as u8]);
        }
        // 4-point compass star (N/S/E/W long spikes + 4 diagonal secondary spikes).
        let star_v = [[24.0, 4.0], [26.8, 19.0], [24.0, 34.0], [21.2, 19.0]];
        let star_h = [[9.0, 19.0], [24.0, 16.2], [39.0, 19.0], [24.0, 21.8]];
        let d_star = poly_sdf(px, py, &star_v).min(poly_sdf(px, py, &star_h));
        let cov_s = (0.5 - d_star).clamp(0.0, 1.0);
        if cov_s > 0.0 {
            col = over(col, [hi[0], hi[1], hi[2], (200.0 * cov_s).round() as u8]);
        }
        // Dark navy center hub dot.
        let hub = (2.4 - r).clamp(0.0, 1.0);
        if hub > 0.0 {
            col = over(col, [0x0C, 0x17, 0x2A, (230.0 * hub).round() as u8]);
        }
        col
    })
}

/// Distance from `(px, py)` to line segment `(ax, ay)-(bx, by)`.
fn seg_dist(px: f32, py: f32, [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let (ex, ey) = (bx - ax, by - ay);
    let denom = ex * ex + ey * ey;
    let t = if denom > 1e-8 { (((px - ax) * ex + (py - ay) * ey) / denom).clamp(0.0, 1.0) } else { 0.0 };
    (px - (ax + ex * t)).hypot(py - (ay + ey * t))
}

/// Bakes a direction's arrow (`11×11`): 0 up and right, 1 left, 2 up, 3 right; left and right bend up from below.
fn bake_way(way: usize) -> RgbaImage {
    let lines: &[[[f32; 2]; 2]] = match way {
        0 => &[[[2.0, 9.0], [9.0, 2.0]], [[4.0, 2.0], [9.0, 2.0]], [[9.0, 2.0], [9.0, 7.0]]],
        2 => &[[[5.5, 9.6], [5.5, 1.6]], [[2.4, 4.7], [5.5, 1.6]], [[8.6, 4.7], [5.5, 1.6]]],
        _ => &[[[1.8, 9.4], [1.8, 6.4]], [[1.8, 6.4], [3.6, 4.4]], [[3.6, 4.4], [9.4, 4.4]], [[6.6, 1.6], [9.4, 4.4]], [[6.6, 7.2], [9.4, 4.4]]],
    };
    ssaa_image(11, 11, |px, py| {
        let px = if way == 1 { 11.0 - px } else { px };
        let near = lines.iter().map(|&[a, b]| seg_dist(px, py, a, b)).fold(f32::MAX, f32::min);
        [0xC8, 0xE4, 0xFF, (245.0 * (1.15 - near).clamp(0.0, 1.0)).round() as u8]
    })
}

/// Bakes a crossed-out eye (`26×18`).
fn bake_eye_off() -> RgbaImage {
    ssaa_image(26, 18, |px, py| {
        let (x, y) = (px - 13.0, py - 9.0);
        // The lids are two arcs that meet at the corners.
        let lids = (x.hypot(y.abs() + 6.4) - 12.4).abs();
        let iris = (x.hypot(y) - 3.0).abs();
        let slash = seg_dist(px, py, [5.0, 16.4], [21.0, 1.6]);
        // The slash has a gap at either side.
        let eye = if slash < 2.2 { 0.0 } else { (1.1 - lids.min(iris)).clamp(0.0, 1.0) };
        [0x7C, 0x92, 0xB2, (235.0 * eye.max((1.15 - slash).clamp(0.0, 1.0))).round() as u8]
    })
}

/// Bakes a 2× HD vector SDF 8-tooth metallic gear (`12×12` logical).
fn bake_icon_gear() -> RgbaImage {
    ssaa_image(12, 12, |px, py| {
        let (dx, dy) = (px - 6.0, py - 6.0);
        let r = dx.hypot(dy);
        let ang = dy.atan2(dx);
        let tooth = (ang * 8.0).cos().max(0.0).powf(2.0);
        let outer_r = 3.85 + tooth * 1.45;
        let d = (r - outer_r).max(1.85 - r);
        let cov = (0.45 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0xEC, 0xF5, 0xFF, 0xFF], [0x92, 0xAE, 0xD2, 0xFF], (py / 12.0).clamp(0.0, 1.0));
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD vector SDF diagonal expand/resize icon (`⤢`, `12×12` logical).
fn bake_icon_expand() -> RgbaImage {
    ssaa_image(12, 12, |px, py| {
        let d_shaft = seg_dist(px, py, [2.2, 9.8], [9.8, 2.2]) - 0.72;
        let d_tr = seg_dist(px, py, [6.4, 2.0], [10.0, 2.0]).min(seg_dist(px, py, [10.0, 2.0], [10.0, 5.6])) - 0.72;
        let d_bl = seg_dist(px, py, [2.0, 6.4], [2.0, 10.0]).min(seg_dist(px, py, [2.0, 10.0], [5.6, 10.0])) - 0.72;
        let d = d_shaft.min(d_tr).min(d_bl);
        let cov = (0.45 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0xF2, 0xF8, 0xFF, 0xFF], [0xA4, 0xBE, 0xDF, 0xFF], (py / 12.0).clamp(0.0, 1.0));
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD vector SDF double-down chevron (`︾`, `12×12` logical).
fn bake_icon_chevrons_down() -> RgbaImage {
    ssaa_image(12, 12, |px, py| {
        let d1 = seg_dist(px, py, [2.0, 2.2], [6.0, 5.8]).min(seg_dist(px, py, [6.0, 5.8], [10.0, 2.2])) - 0.8;
        let d2 = seg_dist(px, py, [2.0, 6.2], [6.0, 9.8]).min(seg_dist(px, py, [6.0, 9.8], [10.0, 6.2])) - 0.8;
        let cov = (0.45 - d1.min(d2)).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0xF2, 0xF8, 0xFF, 0xFF], [0x9E, 0xBC, 0xE0, 0xFF], (py / 12.0).clamp(0.0, 1.0));
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD vector SDF 4-point beveled antique-gold star (`12×12` logical).
fn bake_icon_star() -> RgbaImage {
    let pts = [[6.0, 0.8], [7.3, 4.7], [11.2, 6.0], [7.3, 7.3], [6.0, 11.2], [4.7, 7.3], [0.8, 6.0], [4.7, 4.7]];
    ssaa_image(12, 12, |px, py| {
        let d = poly_sdf(px, py, &pts);
        let cov = (0.45 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let dist = (px - 6.0).hypot(py - 6.0) / 5.2;
        let mut col = lerp_rgba([0xFF, 0xF6, 0xD4, 0xFF], [0xDC, 0xAA, 0x4E, 0xFF], dist.clamp(0.0, 1.0));
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD vector SDF vertical sort arrows (`↑↓`, `12×12` logical).
fn bake_icon_sort() -> RgbaImage {
    ssaa_image(12, 12, |px, py| {
        let up = seg_dist(px, py, [3.6, 2.2], [3.6, 9.6]).min(seg_dist(px, py, [1.6, 4.4], [3.6, 2.2])).min(seg_dist(px, py, [5.6, 4.4], [3.6, 2.2])) - 0.68;
        let dn = seg_dist(px, py, [8.4, 2.4], [8.4, 9.8]).min(seg_dist(px, py, [6.4, 7.6], [8.4, 9.8])).min(seg_dist(px, py, [10.4, 7.6], [8.4, 9.8])) - 0.68;
        let cov = (0.45 - up.min(dn)).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0xF2, 0xF8, 0xFF, 0xFF], [0xB4, 0xCC, 0xE8, 0xFF], (py / 12.0).clamp(0.0, 1.0));
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

/// Bakes a 2× HD (`24×24` physical → `12×12` logical) smoothly beveled icon from a 12×12 pattern (`#` = primary, `+` = highlight).
fn bake_pixel_icon(rows: [&str; 12], primary: [u8; 4], highlight: [u8; 4]) -> RgbaImage {
    let at = |ix: i32, iy: i32| -> u8 { if (0..12).contains(&ix) && (0..12).contains(&iy) { rows[iy as usize].as_bytes()[ix as usize] } else { b'.' } };
    ssaa_image(12, 12, |px, py| {
        let ix = px.floor() as i32;
        let iy = py.floor() as i32;
        let ch = at(ix, iy);
        if ch == b'.' {
            return [0, 0, 0, 0];
        }
        let fx = px - ix as f32 - 0.5;
        let fy = py - iy as f32 - 0.5;
        let nx = if fx < 0.0 { -1 } else { 1 };
        let ny = if fy < 0.0 { -1 } else { 1 };
        if at(ix + nx, iy) == b'.' && at(ix, iy + ny) == b'.' && fx.hypot(fy) > 0.56 {
            return [0, 0, 0, 0];
        }
        if ch == b'+' { highlight } else { primary }
    })
}

/// Bakes a button or label with pointed ends (`w × h` logical): `fill` top to bottom, a `rim`, and a chevron line inside
/// each point.
fn bake_hex(w: u32, h: u32, fill: [[u8; 4]; 2], rim: [u8; 4], chevron: [u8; 4]) -> RgbaImage {
    let (wf, hf) = (w as f32, h as f32);
    let (point, mid) = (8.0, hf * 0.5);
    let outline = [[point, 0.8], [wf - point, 0.8], [wf - 0.8, mid], [wf - point, hf - 0.8], [point, hf - 0.8], [0.8, mid]];
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &outline);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0; 4];
        }
        let mut col = lerp_rgba(fill[0], fill[1], py / hf);
        // A light sheen along the top, inside the rim.
        if d < -1.6 && py < 4.0 {
            col = over(col, [0xFF, 0xFF, 0xFF, 0x1E]);
        }
        let edge = (d + 1.7).clamp(0.0, 1.0);
        col = over(col, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * edge).round() as u8]);
        // The chevrons: the points' own lines again, further in.
        let x = px.min(wf - px);
        let line = (seg_dist(x, py, [point + 5.0, 3.6], [6.0, mid]).min(seg_dist(x, py, [6.0, mid], [point + 5.0, hf - 3.6])) - 0.6).max(0.0);
        let shade = (1.0 - line).clamp(0.0, 1.0);
        col = over(col, [chevron[0], chevron[1], chevron[2], (f32::from(chevron[3]) * shade).round() as u8]);
        col[3] = (f32::from(col[3]) * cov).round() as u8;
        col
    })
}

/// Bakes a `14×14` tick box with a cyan rim, ticked when `on`.
fn bake_tick(on: bool) -> RgbaImage {
    let outline = [[2.0, 1.0], [12.0, 1.0], [13.0, 2.0], [13.0, 12.0], [12.0, 13.0], [2.0, 13.0], [1.0, 12.0], [1.0, 2.0]];
    ssaa_image(14, 14, |px, py| {
        let d = poly_sdf(px, py, &outline);
        let mut col = [0x08, 0x12, 0x22, (230.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8];
        let rim = (1.1 - d.abs()).clamp(0.0, 1.0);
        let shade = if on { [0x7E, 0xDC, 0xFF] } else { [0x6E, 0x90, 0xBC] };
        col = over(col, [shade[0], shade[1], shade[2], (225.0 * rim).round() as u8]);
        if on {
            let tick = (1.45 - seg_dist(px, py, [3.6, 7.2], [6.1, 9.8]).min(seg_dist(px, py, [6.1, 9.8], [10.6, 4.0]))).clamp(0.0, 1.0);
            col = over(col, [0xF2, 0xFB, 0xFF, (255.0 * tick).round() as u8]);
        }
        col
    })
}

/// Bakes an `8×8` glowing cyan dot.
fn bake_dot_cyan() -> RgbaImage {
    ssaa_image(8, 8, |px, py| {
        let d = (px - 4.0).hypot(py - 4.0);
        let glow = ((3.9 - d) / 2.6).clamp(0.0, 1.0);
        let col = [0x5E, 0xDC, 0xFF, (150.0 * glow * glow).round() as u8];
        over(col, [0xC4, 0xF8, 0xFF, (255.0 * (2.0 - d).clamp(0.0, 1.0)).round() as u8])
    })
}

/// Bakes two arrows round a circle (`14×14`).
fn bake_refresh_icon() -> RgbaImage {
    ssaa_image(14, 14, |px, py| {
        let (x, y) = (px - 7.0, py - 7.0);
        let angle = y.atan2(x).to_degrees();
        // Two arcs with a gap at each arrow's head.
        let on_arc = (-165.0..=-35.0).contains(&angle) || (15.0..=145.0).contains(&angle);
        let mut cov = if on_arc { (1.2 - (x.hypot(y) - 4.6).abs()).clamp(0.0, 1.0) } else { 0.0 };
        for head in [[[12.6, 1.8], [12.6, 6.4], [8.2, 5.6]], [[1.4, 12.2], [1.4, 7.6], [5.8, 8.4]]] {
            cov = cov.max((0.4 - poly_sdf(px, py, &head)).clamp(0.0, 1.0));
        }
        [0xA8, 0xE2, 0xFF, (245.0 * cov).round() as u8]
    })
}

/// Bakes a gold five-pointed star (`16×16`).
fn bake_favourite_icon() -> RgbaImage {
    let points: [[f32; 2]; 10] = std::array::from_fn(|n| {
        let (radius, angle) = (if n % 2 == 0 { 7.4 } else { 3.3 }, (n as f32 * 36.0 - 90.0).to_radians());
        [8.0 + radius * angle.cos(), 8.4 + radius * angle.sin()]
    });
    ssaa_image(16, 16, |px, py| {
        let cov = (0.5 - poly_sdf(px, py, &points)).clamp(0.0, 1.0);
        let col = lerp_rgba([0xFF, 0xF0, 0xC0, 0xFF], [0xDC, 0xA4, 0x48, 0xFF], py / 16.0);
        [col[0], col[1], col[2], (255.0 * cov).round() as u8]
    })
}

/// Bakes a stone gate (`30×26`) with a wisp either side.
fn bake_gate() -> RgbaImage {
    ssaa_image(30, 26, |px, py| {
        let mut col = [0u8; 4];
        // The arch: a half ring on two posts, cut into stones, and the step under it.
        let (dx, dy) = (px - 15.0, py - 11.5);
        let ring = if dy < 0.0 { dx.hypot(dy) } else { dx.abs() };
        let stone = if py < 22.5 { (0.5 - (ring - 7.4).abs() + 1.9).clamp(0.0, 1.0) } else { 0.0 };
        let joint = if dy < 0.0 { (dy.atan2(dx).to_degrees().rem_euclid(36.0) - 18.0).abs() < 2.6 } else { (dy.rem_euclid(5.5) - 2.7).abs() < 0.45 };
        col = over(col, [0x7E, 0xB6, 0xE2, (if joint { 60.0 } else { 235.0 } * stone).round() as u8]);
        if ring < 5.0 && py < 22.5 {
            col = over(col, [0x2C, 0x5A, 0x8A, (150.0 * (py / 26.0)).round() as u8]);
        }
        let step = poly_sdf(px, py, &[[4.0, 23.0], [26.0, 23.0], [26.0, 25.2], [4.0, 25.2]]);
        col = over(col, [0x7E, 0xB6, 0xE2, (235.0 * (0.4 - step).clamp(0.0, 1.0)).round() as u8]);
        let side = (px - 15.0).abs();
        let wisp = seg_dist(side, py, [11.6, 19.0], [13.4, 14.5]).min(seg_dist(side, py, [13.4, 14.5], [11.8, 10.0]));
        over(col, [0x5E, 0xA8, 0xE0, (150.0 * (1.0 - wisp).clamp(0.0, 1.0)).round() as u8])
    })
}

/// Bakes the empty quest list's picture (`72×72`): a dim written scroll with a quill across it.
fn bake_quest_scroll() -> RgbaImage {
    let sheet = [[18.0, 12.0], [48.0, 12.0], [51.0, 16.0], [51.0, 56.0], [22.0, 56.0], [22.0, 20.0], [18.0, 18.0]];
    let roll = [[14.0, 54.0], [46.0, 54.0], [50.0, 58.0], [46.0, 63.0], [14.0, 63.0], [10.0, 58.5]];
    let feather = [[64.0, 12.0], [62.0, 26.0], [54.0, 38.0], [46.0, 45.0], [47.0, 35.0], [54.0, 22.0]];
    ssaa_image(72, 72, |px, py| {
        let mut col = [0u8; 4];
        let line = |col: [u8; 4], d: f32, alpha: f32| over(col, [0xC8, 0xAC, 0x74, (alpha * (1.1 - d.abs()).clamp(0.0, 1.0)).round() as u8]);
        for shape in [&sheet[..], &roll[..]] {
            let d = poly_sdf(px, py, shape);
            col = over(col, [0x1C, 0x2A, 0x3E, (235.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8]);
            col = line(col, d, 190.0);
        }
        // The writing, and the roll's curled end.
        for (row, end) in [44.0f32, 40.0, 45.0, 37.0, 42.0].into_iter().enumerate() {
            let y = 21.0 + 7.0 * row as f32;
            col = line(col, seg_dist(px, py, [27.0, y], [end, y]), 130.0);
        }
        col = line(col, (px - 14.5).hypot(py - 58.5) - 2.4, 170.0);
        // The quill over it: its feather, its spine down to the nib.
        let d = poly_sdf(px, py, &feather);
        col = over(col, [0x2A, 0x48, 0x68, (240.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8]);
        let blue = |col: [u8; 4], d: f32, alpha: f32| over(col, [0x8C, 0xC4, 0xE8, (alpha * (1.1 - d.abs()).clamp(0.0, 1.0)).round() as u8]);
        col = blue(col, d, 200.0);
        col = blue(col, seg_dist(px, py, [61.0, 17.0], [38.0, 52.0]), 210.0);
        // Three glints.
        for [x, y] in [[56.0, 7.0], [62.0, 48.0], [8.0, 36.0]] {
            let (dx, dy) = ((px - x).abs(), (py - y).abs());
            col = over(col, [0x9C, 0xDC, 0xFF, (200.0 * (1.0 - (dx * dy * 2.5 + dx.max(dy) / 4.0)).clamp(0.0, 1.0)).round() as u8]);
        }
        col
    })
}

impl TechWindow {
    fn load(gpu: &Gpu) -> Self {
        let tex = |img: RgbaImage| gpu.texture_hd(&img, HD as f32);
        let panel_img = bake_tech_panel_image();
        let panel = NineSlice { cap: 16.0, parts: slice_nine(gpu, &panel_img, 16) };
        Self {
            panel,
            banner: [tex(bake_banner_left(skin_image("emblem.png").as_ref())), tex(bake_banner_mid()), tex(bake_banner_right())],
            header_tint: gpu.solid([0x18, 0x2D, 0x4E, 0x78]),
            cyan_accent: gpu.solid([0x80, 0xD2, 0xFF, 0xCC]),
            section_bar: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0x1A, 0x2F, 0x50, 0xD8],
                    bot_fill: [0x11, 0x21, 0x3A, 0xDC],
                    rim: [0x6E, 0x9C, 0xCE, 0x80],
                    inner_top: [0xA8, 0xDC, 0xFF, 0x28],
                    sheen_alpha: 16,
                    radii: [3.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            row_bar: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0x09, 0x13, 0x24, 0xDC],
                    bot_fill: [0x0D, 0x1A, 0x2E, 0xE2],
                    rim: [0x4C, 0x6E, 0x9A, 0x86],
                    inner_top: [0x00, 0x00, 0x00, 0x30],
                    sheen_alpha: 0,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            gold_pill: NineSlice::bake(
                gpu,
                6,
                SurfaceSpec {
                    top_fill: [0x3D, 0x30, 0x1A, 0xE8],
                    bot_fill: [0x22, 0x1A, 0x0E, 0xEE],
                    rim: [0xEB, 0xC6, 0x76, 0xEE],
                    inner_top: [0xFF, 0xEE, 0xBA, 0x3A],
                    sheen_alpha: 20,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            cost_pill: tex(bake_cost_pill()),
            plus_btn: [tex(bake_raise_button(false, false)), tex(bake_raise_button(false, true))],
            up_btn: [tex(bake_raise_button(true, false)), tex(bake_raise_button(true, true))],
            diamond_emblem: tex(bake_diamond_emblem()),
            bullet_diamond: tex(bake_bullet_diamond()),
            rule_line: gpu.solid([0x76, 0x9E, 0xC8, 0x64]),
            icon_swords: tex(bake_pixel_icon(
                [
                    ".+........+.",
                    ".+#......#+.",
                    "..+#....#+..",
                    "...+#..#+...",
                    "....+##+....",
                    ".....++.....",
                    "....+##+....",
                    "...+#..#+...",
                    ".###....###.",
                    "..#......#..",
                    ".#........#.",
                    "............",
                ],
                [0xD7, 0xA9, 0x57, 0xFF],
                [0xFF, 0xF0, 0xC2, 0xFF],
            )),
            icon_chevrons: tex(bake_pixel_icon(
                [
                    ".....++.....",
                    "....+##+....",
                    "...##..##...",
                    "............",
                    ".....++.....",
                    "....+##+....",
                    "...##..##...",
                    "............",
                    ".....++.....",
                    "....+##+....",
                    "...##..##...",
                    "............",
                ],
                [0x6A, 0xBE, 0xF2, 0xFF],
                [0xB8, 0xEC, 0xFF, 0xFF],
            )),
            icon_guild: tex(bake_pixel_icon(
                [
                    "....++++....",
                    "..++####++..",
                    ".+#++++++#+.",
                    ".+#+##+##+#.",
                    ".+#++++++#+.",
                    ".+##+##+##+.",
                    "..+#++++#+..",
                    "..+######+..",
                    "...+#++#+...",
                    "....+##+....",
                    ".....++.....",
                    "............",
                ],
                [0xD7, 0xA9, 0x57, 0xFF],
                [0xFF, 0xEC, 0xB8, 0xFF],
            )),
            tab_gold: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0x24, 0x3D, 0x62, 0xF0],
                    bot_fill: [0x14, 0x25, 0x40, 0xF4],
                    rim: [0xF2, 0xCE, 0x7A, 0xFA],
                    inner_top: [0x88, 0xDC, 0xFF, 0x44],
                    sheen_alpha: 26,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            tab_dark: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0x0D, 0x1A, 0x2F, 0xD8],
                    bot_fill: [0x09, 0x12, 0x22, 0xE2],
                    rim: [0x58, 0x78, 0xA4, 0x86],
                    inner_top: [0xFF, 0xFF, 0xFF, 0x14],
                    sheen_alpha: 8,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            btn_primary: [
                NineSlice::bake(
                    gpu,
                    6,
                    SurfaceSpec {
                        top_fill: [0x2E, 0x6F, 0xA8, 0xF2],
                        bot_fill: [0x18, 0x42, 0x70, 0xF6],
                        rim: [0xEB, 0xC6, 0x76, 0xF2],
                        inner_top: [0xA8, 0xE6, 0xFF, 0x54],
                        sheen_alpha: 34,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                ),
                NineSlice::bake(
                    gpu,
                    6,
                    SurfaceSpec {
                        top_fill: [0x42, 0x8C, 0xCC, 0xFA],
                        bot_fill: [0x22, 0x57, 0x8F, 0xFA],
                        rim: [0xFF, 0xEC, 0xB4, 0xFF],
                        inner_top: [0xD4, 0xF4, 0xFF, 0x66],
                        sheen_alpha: 42,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                ),
            ],
            btn_secondary: [
                NineSlice::bake(
                    gpu,
                    6,
                    SurfaceSpec {
                        top_fill: [0x1D, 0x2E, 0x48, 0xE8],
                        bot_fill: [0x11, 0x1D, 0x31, 0xEE],
                        rim: [0x7E, 0x9E, 0xC6, 0xB8],
                        inner_top: [0xFF, 0xFF, 0xFF, 0x26],
                        sheen_alpha: 18,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                ),
                NineSlice::bake(
                    gpu,
                    6,
                    SurfaceSpec {
                        top_fill: [0x28, 0x3F, 0x60, 0xF4],
                        bot_fill: [0x18, 0x29, 0x44, 0xF6],
                        rim: [0xE6, 0xC2, 0x76, 0xE6],
                        inner_top: [0xFF, 0xFF, 0xFF, 0x34],
                        sheen_alpha: 24,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                ),
            ],
            node_selected: NineSlice::bake(
                gpu,
                6,
                SurfaceSpec {
                    top_fill: [0x1A, 0x3A, 0x5E, 0x90],
                    bot_fill: [0x11, 0x28, 0x46, 0x98],
                    rim: [0x7E, 0xDC, 0xFF, 0xFF],
                    inner_top: [0xC2, 0xF2, 0xFF, 0x66],
                    sheen_alpha: 28,
                    radii: [5.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            node_gold: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0x16, 0x25, 0x3D, 0xEC],
                    bot_fill: [0x0C, 0x16, 0x28, 0xF2],
                    rim: [0xE6, 0xBE, 0x6D, 0xEE],
                    inner_top: [0xFF, 0xEC, 0xB8, 0x3A],
                    sheen_alpha: 16,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            tag_pill: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0x0E, 0x1B, 0x30, 0xEC],
                    bot_fill: [0x09, 0x12, 0x22, 0xF2],
                    rim: [0x58, 0x7E, 0xAA, 0xA8],
                    inner_top: [0xFF, 0xFF, 0xFF, 0x18],
                    sheen_alpha: 0,
                    radii: [6.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            icon_star: tex(bake_icon_star()),
            hex_btn: {
                let gold = [0xE8, 0xC0, 0x6E, 0xF4];
                let steel = [0x8C, 0xA6, 0xC6, 0xD0];
                let navy = [[0x1C, 0x30, 0x4E, 0xF2], [0x0E, 0x1B, 0x30, 0xF6]];
                let lit = [[0x2C, 0x46, 0x6C, 0xF6], [0x18, 0x2C, 0x4A, 0xF8]];
                let [w, h] = HEX_SIZE.map(|side| side as u32);
                let pair = |fills: [[[u8; 4]; 2]; 2], rim: [u8; 4], chevron: [u8; 4]| fills.map(|fill| tex(bake_hex(w, h, fill, rim, chevron)));
                [
                    pair(
                        [[[0x34, 0x80, 0xB4, 0xF6], [0x16, 0x46, 0x78, 0xF8]], [[0x48, 0xA0, 0xD8, 0xF8], [0x20, 0x5C, 0x96, 0xFA]]],
                        gold,
                        [0x9C, 0xEC, 0xFF, 0xD0],
                    ),
                    pair([navy, lit], gold, [0x8C, 0xB4, 0xDC, 0x90]),
                    pair([navy, lit], steel, [0x8C, 0xA6, 0xC6, 0x80]),
                ]
            },
            key_pill: tex(bake_hex(84, 20, [[0x34, 0x80, 0xB4, 0xF0], [0x16, 0x46, 0x78, 0xF4]], [0x86, 0xCE, 0xF4, 0xE0], [0xB8, 0xF0, 0xFF, 0xD0])),
            key_cap: NineSlice::bake(
                gpu,
                5,
                SurfaceSpec {
                    top_fill: [0xEE, 0xF7, 0xFF, 0xFA],
                    bot_fill: [0xBC, 0xDA, 0xF2, 0xFA],
                    rim: [0x9C, 0xE4, 0xFF, 0xFF],
                    inner_top: [0xFF, 0xFF, 0xFF, 0xC0],
                    sheen_alpha: 0,
                    radii: [4.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            cell: [([0x0B, 0x16, 0x29, 0xE4], [0x9A, 0x8A, 0x5C, 0xA8]), ([0x1D, 0x34, 0x54, 0xF0], [0xF2, 0xCE, 0x7A, 0xF4])].map(|(fill, rim)| {
                NineSlice::bake(
                    gpu,
                    5,
                    SurfaceSpec {
                        top_fill: fill,
                        bot_fill: fill,
                        rim,
                        inner_top: [0xFF, 0xFF, 0xFF, 0x10],
                        sheen_alpha: 0,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                )
            }),
            tick: [tex(bake_tick(false)), tex(bake_tick(true))],
            dot_cyan: tex(bake_dot_cyan()),
            icon_refresh: tex(bake_refresh_icon()),
            icon_favourite: tex(bake_favourite_icon()),
            quest_scroll: tex(bake_quest_scroll()),
            gate: tex(bake_gate()),
            menu: MenuArt::load(gpu),
            dark_veil: gpu.solid([0x05, 0x0B, 0x17, 0xA8]),
            line_gold: gpu.solid([0xDF, 0xB6, 0x64, 0xDC]),
            line_slate: gpu.solid([0x5A, 0x76, 0x9A, 0xA0]),
            line_cyan: gpu.solid([0x7E, 0xDC, 0xFF, 0xF0]),
            grid_line: gpu.solid([0x4C, 0x72, 0x9E, 0x24]),
            hotbar_slot: [tex(bake_hotbar_slot(34, false)), tex(bake_hotbar_slot(34, true))],
            hotbar_tab: [tex(bake_hotbar_tab(false)), tex(bake_hotbar_tab(true))],
            inv_slot: [tex(bake_inv_slot(66, 38, false)), tex(bake_inv_slot(66, 38, true))],
            icon_search: tex(bake_search_icon()),
            icon_pouch_cyan: tex(bake_cyan_pouch_icon()),
            icon_lock: [tex(bake_lock_icon(false)), tex(bake_lock_icon(true))],
            icon_sort: tex(bake_icon_sort()),
            icon_compare: [
                tex(bake_pixel_icon(
                    [
                        "............",
                        ".######.....",
                        ".#....#.....",
                        ".#..######..",
                        ".#..#....#..",
                        ".#..#....#..",
                        ".#..#....#..",
                        ".####....#..",
                        "....#....#..",
                        "....######..",
                        "............",
                        "............",
                    ],
                    [0x86, 0xA0, 0xC2, 0xE0],
                    [0xB4, 0xCC, 0xE8, 0xFF],
                )),
                tex(bake_pixel_icon(
                    [
                        "............",
                        ".++++++.....",
                        ".+....+.....",
                        ".+..######..",
                        ".+..#++++#..",
                        ".+..#++++#..",
                        ".+..#++++#..",
                        ".++++....#..",
                        "....#....#..",
                        "....######..",
                        "............",
                        "............",
                    ],
                    [0x62, 0xC8, 0xFF, 0xFF],
                    [0xC4, 0xF2, 0xFF, 0xFF],
                )),
            ],
            icon_agency: tex(bake_pixel_icon(
                [
                    "............",
                    ".#######.+..",
                    ".#.....+##..",
                    ".#....+#+...",
                    ".#...+#+.#..",
                    ".#..+#+..#..",
                    ".#..++...#..",
                    ".#.......#..",
                    ".#.......#..",
                    ".#########..",
                    "............",
                    "............",
                ],
                [0xB4, 0xCA, 0xE6, 0xFF],
                [0xF2, 0xF8, 0xFF, 0xFF],
            )),
            icon_gear: tex(bake_icon_gear()),
            icon_invite: tex(bake_pixel_icon(
                [
                    "............",
                    "...+++......",
                    "..+###+.....",
                    "..+###+..+..",
                    "...+++..+++.",
                    ".........+..",
                    "..+++++.....",
                    ".+#####+....",
                    ".+#####+....",
                    ".+#####+....",
                    "............",
                    "............",
                ],
                [0xB4, 0xCA, 0xE6, 0xFF],
                [0xF2, 0xF8, 0xFF, 0xFF],
            )),
            icon_leave: tex(bake_pixel_icon(
                [
                    "............",
                    ".######.....",
                    ".#....#.....",
                    ".#......+...",
                    ".#.....++...",
                    ".#...+++++..",
                    ".#.....++...",
                    ".#......+...",
                    ".#....#.....",
                    ".######.....",
                    "............",
                    "............",
                ],
                [0xB4, 0xCA, 0xE6, 0xFF],
                [0xF2, 0xCA, 0x7A, 0xFF],
            )),
            icon_list: tex(bake_pixel_icon(
                [
                    "............",
                    ".++..+++++..",
                    ".++..#####..",
                    "............",
                    ".++..+++++..",
                    ".++..#####..",
                    "............",
                    ".++..+++++..",
                    ".++..#####..",
                    "............",
                    "............",
                    "............",
                ],
                [0xA8, 0xC0, 0xDE, 0xFF],
                [0xEC, 0xF4, 0xFF, 0xFF],
            )),
            icon_chat: tex(bake_pixel_icon(
                [
                    "............",
                    ".+++++++++..",
                    "+#########..",
                    "+#++#++#+#..",
                    "+#########..",
                    "+#########..",
                    ".+++++++++..",
                    "...+##......",
                    "..+#........",
                    "............",
                    "............",
                    "............",
                ],
                [0x86, 0xC8, 0xF6, 0xFF],
                [0xDC, 0xF4, 0xFF, 0xFF],
            )),
            icon_delete: tex(bake_pixel_icon(
                [
                    "............",
                    "............",
                    "..++....++..",
                    "..+##..##+..",
                    "...+##+#+...",
                    "....+##+....",
                    "....+##+....",
                    "...+##+#+...",
                    "..+##..##+..",
                    "..++....++..",
                    "............",
                    "............",
                ],
                [0xE6, 0x7A, 0x7A, 0xFF],
                [0xFF, 0xC4, 0xC4, 0xFF],
            )),
            btn_danger: [
                NineSlice::bake(
                    gpu,
                    6,
                    SurfaceSpec {
                        top_fill: [0x8E, 0x26, 0x2B, 0xF2],
                        bot_fill: [0x58, 0x15, 0x1A, 0xF8],
                        rim: [0xE4, 0xBC, 0x70, 0xEC],
                        inner_top: [0xFF, 0xAE, 0xAA, 0x44],
                        sheen_alpha: 26,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                ),
                NineSlice::bake(
                    gpu,
                    6,
                    SurfaceSpec {
                        top_fill: [0xB4, 0x34, 0x3A, 0xFA],
                        bot_fill: [0x74, 0x1D, 0x23, 0xFC],
                        rim: [0xFF, 0xEC, 0xB4, 0xFF],
                        inner_top: [0xFF, 0xCE, 0xCA, 0x56],
                        sheen_alpha: 34,
                        radii: [4.0; 4],
                        border_bottom: true,
                        border_top: true,
                    },
                ),
            ],
            badge_green: NineSlice::bake(
                gpu,
                4,
                SurfaceSpec {
                    top_fill: [0x1C, 0x5E, 0x3D, 0xEE],
                    bot_fill: [0x12, 0x3E, 0x29, 0xF4],
                    rim: [0x58, 0xD6, 0x8E, 0xD8],
                    inner_top: [0xA8, 0xFF, 0xCE, 0x30],
                    sheen_alpha: 12,
                    radii: [3.0; 4],
                    border_bottom: true,
                    border_top: true,
                },
            ),
            auto_switch: [tex(bake_auto_switch(false)), tex(bake_auto_switch(true))],
            icon_crosshair: tex(bake_crosshair_icon()),
            radio: [tex(bake_radio_icon(false)), tex(bake_radio_icon(true))],
            icon_down_cyan: tex(bake_down_cyan_icon()),
            icon_db_empty: tex(bake_db_empty_emblem()),
            dot_online: tex(bake_online_dot()),
            chat_smoke: gpu.texture(&bake_chat_smoke(), true),
            chat_bar: NineSlice { cap: 10.0, parts: slice_nine(gpu, &bake_chat_bar_image(), 10) },
            chat_pill: [
                NineSlice { cap: 7.0, parts: slice_nine(gpu, &bake_chat_pill_image(false), 7) },
                NineSlice { cap: 7.0, parts: slice_nine(gpu, &bake_chat_pill_image(true), 7) },
            ],
            icon_expand: tex(bake_icon_expand()),
            icon_chevrons_down: tex(bake_icon_chevrons_down()),
        }
    }

    /// Draws the Vigrid chamfered navy/gold panel and top-left gold shield title banner without in-game `−`/`×` buttons
    /// (for pre-game cards, dialogs, and custom-control windows).
    pub fn draw_panel_frame<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [width, height]: [f32; 2], title: &str, title_width: f32) {
        let body_h = (height - 8.0).max(32.0);
        self.panel.draw(layer, offset(corner, [0.0, 8.0]), [width, body_h]);
        layer.sprites.push((&self.header_tint, offset(corner, [8.0, 10.0]), [width - 16.0, 24.0]));
        layer.sprites.push((&self.rule_line, offset(corner, [10.0, 35.0]), [width - 20.0, 1.0]));

        let mid_w = (title_width + 24.0).max(78.0).min((width - 84.0).max(40.0));
        let [left, mid, right] = &self.banner;
        layer.sprites.push((left, corner, left.size));
        layer.sprites.push((mid, offset(corner, [left.size[0], 0.0]), [mid_w, mid.size[1]]));
        layer.sprites.push((right, offset(corner, [left.size[0] + mid_w, 0.0]), right.size));
        let glow_x = left.size[0] + mid_w + right.size[0] - 4.0;
        let glow_w = (width - glow_x - 24.0).clamp(0.0, 76.0);
        if glow_w > 6.0 {
            layer.sprites.push((&self.cyan_accent, offset(corner, [glow_x, 8.0]), [glow_w, 2.0]));
        }
        shadowed(layer, title.to_owned(), offset(corner, [45.0, 11.0]), GOLD_TEXT, true);
    }

    /// Draws the Vigrid chamfered navy/gold window frame, top-left shield banner with gold title, and `−` / `×` controls.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_frame<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        glass: &'a Assets,
        corner: [f32; 2],
        [width, height]: [f32; 2],
        title: &str,
        title_width: f32,
        minimized: bool,
        cursor: [f32; 2],
    ) {
        self.draw_panel(layer, corner, [width, height], title, title_width, minimized);
        // `−` and `×` window buttons in the top-right header.
        let [minimize, close] = tech_title_buttons(width);
        for (rect, close) in [(minimize, false), (close, true)] {
            let place = offset(corner, [rect[0], rect[1]]);
            let hover = crate::contains(place, [rect[2], rect[3]], cursor);
            draw_title_button(layer, glass, place, [rect[2], rect[3]], close, hover);
        }
    }

    /// `draw_frame` for a window that has no small form: it has only its `×`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_closing_frame<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        glass: &'a Assets,
        corner: [f32; 2],
        size: [f32; 2],
        title: &str,
        title_width: f32,
        cursor: [f32; 2],
    ) {
        self.draw_panel(layer, corner, size, title, title_width, false);
        let [_, [x, y, w, h]] = tech_title_buttons(size[0]);
        let place = offset(corner, [x, y]);
        draw_title_button(layer, glass, place, [w, h], true, crate::contains(place, [w, h], cursor));
    }

    /// A window's body, header and title banner, without its buttons.
    fn draw_panel<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [width, height]: [f32; 2], title: &str, title_width: f32, minimized: bool) {
        let body_h = if minimized { TECH_HEADER_H - 6.0 } else { (height - 8.0).max(32.0) };
        self.panel.draw(layer, offset(corner, [0.0, 8.0]), [width, body_h]);
        layer.sprites.push((&self.header_tint, offset(corner, [8.0, 10.0]), [width - 16.0, 24.0]));
        if !minimized {
            layer.sprites.push((&self.rule_line, offset(corner, [10.0, 35.0]), [width - 20.0, 1.0]));
        }

        // Top-left gold shield crest + title banner (`STATUS`, `SKILL TREE`, etc.).
        let mid_w = (title_width + 24.0).max(78.0);
        let [left, mid, right] = &self.banner;
        layer.sprites.push((left, corner, left.size));
        layer.sprites.push((mid, offset(corner, [left.size[0], 0.0]), [mid_w, mid.size[1]]));
        layer.sprites.push((right, offset(corner, [left.size[0] + mid_w, 0.0]), right.size));
        // Subtle glowing cyan highlight along the top rim right of the banner.
        let glow_x = left.size[0] + mid_w + right.size[0] - 4.0;
        let glow_w = (width - glow_x - 64.0).clamp(0.0, 76.0);
        if glow_w > 6.0 {
            layer.sprites.push((&self.cyan_accent, offset(corner, [glow_x, 8.0]), [glow_w, 2.0]));
        }
        shadowed(layer, title.to_owned(), offset(corner, [45.0, 11.0]), GOLD_TEXT, true);
    }

    /// Draws a horizontal section divider with the glowing cyan-gold diamond emblem centered at `y`.
    pub fn draw_diamond_divider<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], width: f32) {
        let cy = 6.0;
        let em_w = self.diamond_emblem.size[0];
        let mid_x = ((width - em_w) * 0.5).floor();
        layer.sprites.push((&self.rule_line, offset(corner, [0.0, cy]), [(mid_x - 4.0).max(0.0), 1.0]));
        layer.sprites.push((&self.rule_line, offset(corner, [mid_x + em_w + 4.0, cy]), [(width - mid_x - em_w - 4.0).max(0.0), 1.0]));
        layer.sprites.push((&self.diamond_emblem, offset(corner, [mid_x, 0.0]), self.diamond_emblem.size));
    }
}

impl Assets {
    /// A solid ground inside a panel's rim, drawn before the panel: it lets the brightest things behind it show a little.
    pub fn draw_solid<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [width, height]: [f32; 2]) {
        layer.sprites.push((&self.loading.fade, offset(corner, [5.0, 5.0]), [width - 10.0, height - 10.0]));
    }

    /// The light round a button that waits for a press, drawn before it.
    pub fn draw_glow<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], [width, height]: [f32; 2]) {
        self.deal.glow.draw(layer, offset(corner, [-GLOW, -GLOW]), [width + GLOW * 2.0, height + GLOW * 2.0]);
    }
}

/// The attendance check's own pictures.
pub struct AttendanceArt {
    /// Round a day's tile, 6 past each side: today's, the last day's.
    /// The third is round the chest for every day.
    pub glow: [Texture; 3],
    /// A day's tile: plain, a bonus day's, today's.
    pub tiles: [Texture; 3],
    pub check: Texture,
    pub calendar: Texture,
    pub hourglass: Texture,
    /// What fills the month's bar, the bar for every day, and the line beside the days.
    pub bars: [Texture; 3],
    pub diamond: Texture,
    /// The window's gold corners: top left, top right, bottom left, bottom right.
    pub corners: [Texture; 4],
    /// The time left: its card, a number's box (the days', the others'), and the lines beside its heading.
    pub card: Texture,
    pub count: [Texture; 2],
    pub fades: [Texture; 2],
    pub legend: Texture,
    /// The falling stars: two sizes, each from faint to bright.
    pub stars: [[Texture; 5]; 2],
    /// The legend's: claimed, today, bonus.
    pub dots: [Texture; 3],
    /// The costume box.
    pub chest: Texture,
    /// The light the keeper stands in.
    pub stage: Texture,
    /// What the Kafra says stands in this, her name on the tag at its corner.
    pub bubble: Texture,
    pub tag: Texture,
    pub hearts: [Texture; 2],
    /// An angel's halo: gold, 3 of light round the sprite's own.
    pub halo: Texture,
    /// The light round each angel.
    pub angel_glow: [Texture; 2],
    /// Over a day that's done.
    pub shade: Texture,
    /// Quest Points: a gold coin with a star.
    pub points: Texture,
}

impl AttendanceArt {
    pub fn load(gpu: &Gpu, tile: [f32; 2], band: f32, chest: f32, [side, card, legend]: [f32; 3]) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let disc = |size: f32, colour: [u8; 3]| {
            tex(ssaa_image(size as u32, size as u32, |px, py| {
                let inside = size * 0.5 - 0.3 - (px - size * 0.5).hypot(py - size * 0.5);
                [colour[0], colour[1], colour[2], (255.0 * inside.clamp(0.0, 1.0)) as u8]
            }))
        };
        let round = |colour: [u8; 3], lines: &'static [[[f32; 2]; 2]], width: f32| {
            tex(ssaa_image(14, 14, move |px, py| {
                let inside = (6.6 - (px - 7.0).hypot(py - 7.0)).clamp(0.0, 1.0);
                let line = lines.iter().map(|&[a, b]| seg_dist(px, py, a, b)).fold(f32::INFINITY, f32::min);
                let col = over([colour[0], colour[1], colour[2], 255], [255, 255, 255, (255.0 * (width - line).clamp(0.0, 1.0)) as u8]);
                [col[0], col[1], col[2], (255.0 * inside) as u8]
            }))
        };
        Self {
            glow: [(tile, [0x5C, 0xD6, 0xFF]), (tile, [0xFF, 0xC8, 0x5A]), ([chest; 2], [0xFF, 0xC8, 0x5A])]
                .map(|(size, colour)| tex(bake_tile_glow(size.map(|side| side as u32), colour))),
            tiles: [
                [[0x1C, 0x2E, 0x4A], [0x12, 0x20, 0x36], [0x24, 0x38, 0x58], [0x56, 0x74, 0x9C]],
                [[0x3E, 0x3A, 0x34], [0x26, 0x26, 0x28], [0x4C, 0x45, 0x38], [0xD8, 0xB0, 0x60]],
                [[0x1E, 0x4E, 0x78], [0x14, 0x34, 0x56], [0x22, 0x5C, 0x8C], [0x7E, 0xDC, 0xFF]],
            ]
            .map(|colours| tex(bake_day_tile(tile, band, colours))),
            check: round([0x2E, 0xB0, 0x6C], &[[[4.0, 7.2], [6.2, 9.4]], [[6.2, 9.4], [10.2, 4.8]]], 1.2),
            hourglass: tex(ssaa_image(12, 14, |px, py| {
                let bars = (py - 1.5).abs().min((py - 12.5).abs()).max((px - 6.0).abs() - 5.0) - 0.8;
                let glass = poly_sdf(px, py, &[[2.2, 2.0], [9.8, 2.0], [6.6, 7.0], [9.8, 12.0], [2.2, 12.0], [5.4, 7.0]]).abs() - 0.5;
                let sand = poly_sdf(px, py, &[[3.6, 11.6], [6.0, 8.8], [8.4, 11.6]]).min(poly_sdf(px, py, &[[4.4, 4.2], [7.6, 4.2], [6.0, 6.6]]));
                [0xE4, 0xC0, 0x7C, (255.0 * (0.5 - bars.min(glass).min(sand)).clamp(0.0, 1.0)) as u8]
            })),
            bars: [
                (true, [0x3A, 0x90, 0xE8, 0xFF], [0x86, 0xEC, 0xFF, 0xFF]),
                (true, [0x3A, 0xA0, 0xEC, 0xFF], [0xF4, 0xCE, 0x78, 0xFF]),
                (false, [0x7E, 0xDC, 0xFF, 0xF0], [0x3A, 0x78, 0xA8, 0x90]),
            ]
            .map(|(across, from, to)| tex(ssaa_image(48, 48, move |px, py| lerp_rgba(from, to, if across { px } else { py } / 48.0)))),
            diamond: tex(ssaa_image(9, 9, |px, py| {
                let inside = 4.3 - (px - 4.5).abs() - (py - 4.5).abs();
                let col = if inside < 1.4 { [0xF0, 0xCC, 0x7C] } else { [0x7E, 0xDC, 0xFF] };
                [col[0], col[1], col[2], (255.0 * inside.clamp(0.0, 1.0)) as u8]
            })),
            corners: std::array::from_fn(|corner| tex(bake_bracket(30, 9.0, 3.4, corner))),
            card: tex(bake_count_card(side, card)),
            count: [true, false].map(|lit| tex(bake_count_box(lit))),
            fades: [false, true].map(|right| {
                tex(ssaa_image(64, 1, move |px, _| {
                    let near = if right { 1.0 - px / 64.0 } else { px / 64.0 };
                    [0xDF, 0xB6, 0x64, (210.0 * near) as u8]
                }))
            }),
            legend: tex(ssaa_image(side as u32, legend as u32, |px, py| {
                let d = cut_box_sdf(px, py, side, legend, 7.0);
                let line = |at: f32, wide: f32| (1.0 - ((d + at).abs() - wide).max(0.0) * 2.0).clamp(0.0, 1.0);
                let mut col = if d > -4.0 { [0x0C, 0x16, 0x28, 0xF0] } else { lerp_rgba([0x1E, 0x32, 0x54, 0xF4], [0x14, 0x24, 0x40, 0xF4], py / legend) };
                col = over(col, [0x3A, 0x54, 0x7A, (230.0 * line(0.8, 0.4)) as u8]);
                col = over(col, [0x32, 0x4C, 0x74, (230.0 * line(4.4, 0.3)) as u8]);
                [col[0], col[1], col[2], (f32::from(col[3]) * (0.5 - d).clamp(0.0, 1.0)) as u8]
            })),
            stars: [11_u32, 7].map(|size| {
                std::array::from_fn(|level| {
                    tex(ssaa_image(size, size, |px, py| {
                        let half = size as f32 * 0.5;
                        // Four points: thin arms from a bright middle.
                        let far = ((px - half).abs() / half).sqrt() + ((py - half).abs() / half).sqrt();
                        let bright = ((1.0 - far) * 4.0).clamp(0.0, 1.0) * (level + 1) as f32 / 5.0;
                        [0xEC, 0xFA, 0xFF, (255.0 * bright) as u8]
                    }))
                })
            }),
            calendar: tex(bake_pixel_icon(
                [
                    "..#......#..",
                    ".##########.",
                    ".##########.",
                    ".+........+.",
                    ".+.#.#.#..+.",
                    ".+........+.",
                    ".+.#.#.#..+.",
                    ".+........+.",
                    ".+.#.#....+.",
                    ".+........+.",
                    ".++++++++++.",
                    "............",
                ],
                [0x86, 0xC8, 0xF6, 0xFF],
                [0xDC, 0xF4, 0xFF, 0xFF],
            )),
            dots: [[0x4E, 0xD0, 0x8A], [0x5C, 0xD6, 0xFF], [0xF2, 0xCE, 0x7A]].map(|colour| disc(7.0, colour)),
            chest: tex(bake_chest()),
            stage: tex(bake_stage(side)),
            bubble: tex(bake_speech()),
            tag: tex(ssaa_image(58, 18, |px, py| {
                let d = poly_sdf(px, py, &[[8.0, 0.5], [50.0, 0.5], [57.5, 9.0], [50.0, 17.5], [8.0, 17.5], [0.5, 9.0]]);
                let mut col = lerp_rgba([0x22, 0x38, 0x5C, 0xFF], [0x10, 0x1C, 0x34, 0xFF], py / 18.0);
                if d > -1.4 {
                    col = lerp_rgba([0xF0, 0xD4, 0x98, 0xFF], [0xA8, 0x80, 0x44, 0xFF], py / 18.0);
                }
                [col[0], col[1], col[2], (255.0 * (0.5 - d).clamp(0.0, 1.0)) as u8]
            })),
            hearts: [17_u32, 12].map(|size| {
                tex(ssaa_image(size, size, |px, py| {
                    let half = size as f32 * 0.5;
                    let within = |scale: f32| {
                        let (x, y) = ((px - half) / (half * scale), (half * 1.08 - py) / (half * scale));
                        (x * x + y * y - 1.0).powi(3) - x * x * y * y * y < 0.0
                    };
                    if !within(0.8) {
                        return [0; 4];
                    }
                    let shine = (1.0 - (px - half * 0.62).hypot(py - half * 0.62) / (half * 0.34)).clamp(0.0, 1.0);
                    let fill = lerp_rgba([0xFF, 0x8C, 0xA4, 0xFF], [0xE8, 0x34, 0x5E, 0xFF], py / size as f32);
                    let col = if within(0.68) { fill } else { [0xC0, 0x24, 0x4C, 0xFF] };
                    over(col, [0xFF, 0xF0, 0xF4, (220.0 * shine) as u8])
                }))
            }),
            halo: tex(ssaa_image(40, 18, |px, py| {
                let (x, y) = ((px - 20.0) / 16.0, (py - 9.0) / 5.4);
                let out = (x.hypot(y) - 1.0).abs() * x.hypot(y) / (x / 16.0).hypot(y / 5.4).max(1e-3);
                let ring = (1.6 - out).clamp(0.0, 1.0);
                let light = 0.5 * (1.0 - out / 3.4).clamp(0.0, 1.0);
                let col = lerp_rgba([0xFF, 0xC4, 0x48, 0xFF], [0xFF, 0xF4, 0xB4, 0xFF], (1.4 - out).clamp(0.0, 1.0));
                [col[0], col[1], col[2], (255.0 * ring.max(light)) as u8]
            })),
            angel_glow: [[0xFF, 0x8C, 0x96], [0xFF, 0xE4, 0x96]].map(|[r, g, b]: [u8; 3]| {
                tex(ssaa_image(80, 72, |px, py| {
                    let out = ((px - 40.0) / 40.0).hypot((py - 36.0) / 36.0);
                    [r, g, b, (88.0 * (1.0 - out).clamp(0.0, 1.0).powf(1.5)) as u8]
                }))
            }),
            shade: gpu.solid([0x07, 0x0E, 0x1C, 0x6E]),
            points: tex(ssaa_image(26, 26, |px, py| {
                let (dx, dy) = (px - 13.0, py - 13.0);
                let out = dx.hypot(dy);
                let star: [[f32; 2]; 10] = std::array::from_fn(|point| {
                    let (turn, far) = (point as f32 * std::f32::consts::PI / 5.0, if point % 2 == 0 { 7.4 } else { 3.2 });
                    [13.0 + turn.sin() * far, 13.0 - turn.cos() * far]
                });
                let mut col = lerp_rgba([0xFF, 0xE6, 0x9A, 0xFF], [0xB8, 0x78, 0x24, 0xFF], py / 26.0);
                if out < 9.8 {
                    col = lerp_rgba([0x1E, 0x46, 0x74, 0xFF], [0x0E, 0x22, 0x40, 0xFF], py / 26.0);
                }
                let on = (0.5 - poly_sdf(px, py, &star)).clamp(0.0, 1.0);
                col = over(col, [0xFF, 0xDC, 0x82, (255.0 * on) as u8]);
                [col[0], col[1], col[2], (255.0 * (12.6 - out).clamp(0.0, 1.0)) as u8]
            })),
        }
    }
}

/// A bright line round a tile, and its light fading out over 6 pixels and a little inwards.
fn bake_tile_glow([w, h]: [u32; 2], [r, g, b]: [u8; 3]) -> RgbaImage {
    ssaa_image(w + 12, h + 12, |px, py| {
        let d = rounded_box_sdf(px - 6.0, py - 6.0, w as f32, h as f32, [4.0; 4]);
        let line = (1.3 - (d + 0.8).abs()).clamp(0.0, 1.0);
        let light = if d > 0.0 { 0.55 * (1.0 - d / 6.0).clamp(0.0, 1.0).powi(2) } else { 0.4 * (1.0 + d / 9.0).clamp(0.0, 1.0).powi(2) };
        [r, g, b, (255.0 * line.max(light)) as u8]
    })
}

/// A day's tile: its fill from top to bottom, the lighter band its number stands on, and its rim.
fn bake_day_tile([w, h]: [f32; 2], band: f32, [top, bottom, label, rim]: [[u8; 3]; 4]) -> RgbaImage {
    let solid = |[r, g, b]: [u8; 3], a: u8| [r, g, b, a];
    ssaa_image(w as u32, h as u32, |px, py| {
        let d = rounded_box_sdf(px, py, w, h, [5.0; 4]);
        let mut col = if py < band { lerp_rgba(solid(top, 0xF0), solid(bottom, 0xF4), py / band) } else { solid(label, 0xF4) };
        col = over(col, solid(rim, (220.0 * (1.2 + d).clamp(0.0, 1.0)) as u8));
        [col[0], col[1], col[2], (f32::from(col[3]) * (0.5 - d).clamp(0.0, 1.0)) as u8]
    })
}

/// A gold corner piece, `thick` wide along the edges with its corner cut by `cut`: 0 top left, 1 top right, 2 bottom
/// left, 3 bottom right.
fn bake_bracket(size: u32, cut: f32, thick: f32, corner: usize) -> RgbaImage {
    let side = size as f32;
    ssaa_image(size, size, |px, py| {
        let (x, y) = (if corner % 2 == 1 { side - px } else { px }, if corner >= 2 { side - py } else { py });
        // How far inside the cut corner, and the slanted ends of the arms.
        let inside = x.min(y).min((x + y - cut) * std::f32::consts::FRAC_1_SQRT_2);
        let end = side - 1.0 - x.max(y) - x.min(y) * 0.8;
        let on = (inside + 0.5).min(thick - inside + 0.5).min(end + 0.5).clamp(0.0, 1.0);
        let col = lerp_rgba([0xFF, 0xE8, 0xAE, 0xFF], [0xB4, 0x80, 0x38, 0xFF], (inside / thick).clamp(0.0, 1.0));
        [col[0], col[1], col[2], (255.0 * on) as u8]
    })
}

/// The costume box (`48×46`): a wooden chest with gold bands and a blue gem for a lock.
fn bake_chest() -> RgbaImage {
    const DARK: [u8; 4] = [0x2E, 0x14, 0x10, 0xFF];
    let gold = |light: f32| {
        if light < 0.5 {
            lerp_rgba([0x8E, 0x52, 0x1A, 0xFF], [0xE8, 0xB0, 0x4C, 0xFF], light * 2.0)
        } else {
            lerp_rgba([0xE8, 0xB0, 0x4C, 0xFF], [0xFF, 0xF2, 0xC0, 0xFF], light * 2.0 - 1.0)
        }
    };
    ssaa_image(48, 46, |px, py| {
        let lid = rounded_box_sdf(px - 2.0, py - 3.0, 44.0, 40.0, [14.0, 14.0, 0.0, 0.0]).max(py - 23.0);
        let body = rounded_box_sdf(px - 4.0, py - 21.0, 40.0, 23.0, [0.0, 0.0, 4.0, 4.0]);
        let on_lid = lid < 0.5;
        let d = if on_lid { lid } else { body };
        // How far down the lid or the body, and how lit it is: from the upper left.
        let down = if on_lid { (py - 3.0) / 20.0 } else { (py - 23.0) / 21.0 };
        let light = (1.0 - down) * 0.75 + (1.0 - px / 48.0) * 0.25;
        let mut col = if on_lid {
            lerp_rgba([0x9A, 0x46, 0x22, 0xFF], [0xFF, 0xB4, 0x68, 0xFF], light)
        } else {
            lerp_rgba([0x6E, 0x2E, 0x1A, 0xFF], [0xD2, 0x78, 0x3C, 0xFF], light)
        };
        // The planks' gaps, each with a light edge under it.
        for gap in if on_lid { [9.5, 15.0] } else { [30.0, 37.0] } {
            let near = |at: f32| (1.0 - (py - at).abs() * 1.6).clamp(0.0, 1.0);
            col = over(col, [0x3C, 0x18, 0x10, (190.0 * near(gap)) as u8]);
            col = over(col, [0xFF, 0xD8, 0xA0, (90.0 * near(gap + 1.1)) as u8]);
        }
        // The gold: a band down each side, and round the edges.
        let band = ((px - 24.0).abs() - 12.5).abs() - 2.6;
        let edge = -d - 3.4;
        let metal = band.min(edge);
        col = over(col, [DARK[0], DARK[1], DARK[2], (200.0 * (1.0 - (metal - 0.4).abs() * 1.2).clamp(0.0, 1.0)) as u8]);
        if metal < 0.0 {
            // Lit along its upper left, darker at its lower right.
            let across = if band < edge { (px - 24.0).abs().rem_euclid(5.2) / 5.2 } else { (3.4 + edge) / 3.4 };
            col = gold((light * 0.7 + 0.35 * (1.0 - (across - 0.4).abs() * 2.0)).clamp(0.0, 1.0));
        }
        for (x, y) in [11.5, 36.5].into_iter().flat_map(|x| [12.5, 27.5, 38.5].map(|y| (x, y))) {
            let out = (px - x).hypot(py - y);
            col = over(col, [0x6A, 0x3A, 0x12, (255.0 * (2.0 - out).clamp(0.0, 1.0)) as u8]);
            col = over(col, [0xFF, 0xF4, 0xCC, (255.0 * (1.5 - (px - x + 0.3).hypot(py - y + 0.3)).clamp(0.0, 1.0)) as u8]);
        }
        // The lid's shadow on the body, and the shine along its top.
        if !on_lid {
            col = over(col, [0x1C, 0x0A, 0x0A, (150.0 * (1.0 - (py - 23.0) / 4.0).clamp(0.0, 1.0)) as u8]);
        }
        let shine = 1.0 - seg_dist(px, py, [12.0, 7.4], [30.0, 7.4]) / 2.2;
        col = over(col, [0xFF, 0xFF, 0xF0, (120.0 * shine.clamp(0.0, 1.0)) as u8]);
        // A dark line round the whole and under the lid.
        col = over(col, [DARK[0], DARK[1], DARK[2], (255.0 * (d + 1.3).clamp(0.0, 1.0)) as u8]);
        // The lock.
        let plate = poly_sdf(px, py, &[[18.0, 17.0], [30.0, 17.0], [30.0, 27.0], [24.0, 32.0], [18.0, 27.0]]);
        col = over(col, [DARK[0], DARK[1], DARK[2], (255.0 * (1.2 - plate).clamp(0.0, 1.0)) as u8]);
        let face = gold((1.05 - (py - 17.0) / 18.0 - (px - 18.0) / 40.0).clamp(0.0, 1.0));
        col = over(col, [face[0], face[1], face[2], (255.0 * (0.2 - plate).clamp(0.0, 1.0)) as u8]);
        let gem = (px - 24.0).abs() + (py - 23.5).abs() * 0.85;
        col = over(col, [0x0E, 0x2A, 0x4C, (255.0 * (4.6 - gem).clamp(0.0, 1.0)) as u8]);
        let facet = match (px < 24.0, py < 23.5) {
            (true, true) => [0xD8, 0xFA, 0xFF],
            (false, true) => [0x7E, 0xDC, 0xFF],
            (true, false) => [0x46, 0xAE, 0xEC],
            (false, false) => [0x26, 0x74, 0xC0],
        };
        col = over(col, [facet[0], facet[1], facet[2], (255.0 * (3.6 - gem).clamp(0.0, 1.0)) as u8]);
        let inside = (0.5 - lid.min(body)).max(0.7 - plate).clamp(0.0, 1.0);
        [col[0], col[1], col[2], (255.0 * inside) as u8]
    })
}

/// How far outside a box with its corners cut off by `cut` a point is.
fn cut_box_sdf(px: f32, py: f32, w: f32, h: f32, cut: f32) -> f32 {
    let (x, y) = ((px - w * 0.5).abs(), (py - h * 0.5).abs());
    (x - w * 0.5).max(y - h * 0.5).max((x + y - (w + h) * 0.5 + cut) * std::f32::consts::FRAC_1_SQRT_2)
}

/// The time left's card: a gold line and a blue one inside it, light along the top, a small gold diamond at each cut
/// corner with a square behind it, and a darker foot 30 high.
fn bake_count_card(w: f32, h: f32) -> RgbaImage {
    ssaa_image(w as u32, h as u32, |px, py| {
        let d = cut_box_sdf(px, py, w, h, 11.0);
        let line = |at: f32, wide: f32| (1.0 - ((d + at).abs() - wide).max(0.0) * 2.0).clamp(0.0, 1.0);
        let (x, y) = (px.min(w - px), py.min(h - py));
        let gem = (x - 6.0).abs() + (y - 6.0).abs() - 3.6;
        if gem < 0.5 {
            let col = if gem < -1.6 { [0xFF, 0xEC, 0xB8] } else { [0xB0, 0x82, 0x40] };
            return [col[0], col[1], col[2], (255.0 * (0.5 - gem).clamp(0.0, 1.0)) as u8];
        }
        if d > 0.2 {
            // Outside: only the squares' edges, up to 10 in from the corner.
            let edge = x.min(y);
            return [0x8A, 0x74, 0x4C, (200.0 * (1.6 - edge).clamp(0.0, 1.0)) as u8];
        }
        let mut col = lerp_rgba([0x22, 0x37, 0x5A, 0xF6], [0x14, 0x24, 0x40, 0xF6], py / (h - 30.0));
        if py > h - 30.0 && d < -4.4 {
            col = [0x0C, 0x18, 0x2C, 0xF6];
        }
        if d < -4.4 {
            col = over(col, [0x36, 0x56, 0x82, (230.0 * (1.0 - (py - h + 30.0).abs()).clamp(0.0, 1.0)) as u8]);
        }
        col = over(col, [0x3E, 0x66, 0x98, (220.0 * line(4.4, 0.4)) as u8]);
        // Icy light under the top edge, strongest in the middle.
        let light = (1.0 - (px / w * 2.0 - 1.0).abs()) * (1.0 - (py - 2.6).abs() / 1.6).clamp(0.0, 1.0);
        col = over(col, [0x9C, 0xE8, 0xFF, (230.0 * light) as u8]);
        let gold = lerp_rgba([0xFF, 0xE8, 0xB4, 0xFF], [0xA2, 0x7A, 0x42, 0xFF], py / h);
        over(col, [gold[0], gold[1], gold[2], (255.0 * line(0.9, 0.7)) as u8])
    })
}

/// A number's box in the time left (`48×36`, 6 of light round it): cyan and shining when `lit`.
fn bake_count_box(lit: bool) -> RgbaImage {
    ssaa_image(60, 48, |px, py| {
        let d = cut_box_sdf(px - 6.0, py - 6.0, 48.0, 36.0, 6.0);
        if d > 0.0 {
            let light = if lit { 0.6 * (1.0 - d / 6.0).clamp(0.0, 1.0).powi(2) } else { 0.0 };
            return [0x5C, 0xD6, 0xFF, (255.0 * light) as u8];
        }
        let base = if lit { [[0x26, 0x40, 0x62, 0xFF], [0x12, 0x26, 0x42, 0xFF]] } else { [[0x1A, 0x2A, 0x44, 0xFF], [0x0C, 0x18, 0x2C, 0xFF]] };
        let mut col = lerp_rgba(base[0], base[1], (py - 6.0) / 36.0);
        // Darker just inside its rim, as if set into the card.
        col = over(col, [0x04, 0x0A, 0x16, (150.0 * (1.0 + (d + 1.6) / 3.0).clamp(0.0, 1.0)) as u8]);
        let rim = if lit { [0x7E, 0xDC, 0xFF, 0xFF] } else { [0x40, 0x58, 0x7C, 0xFF] };
        over(col, [rim[0], rim[1], rim[2], (255.0 * (1.0 - ((d + 0.8).abs() - 0.5).max(0.0) * 2.0).clamp(0.0, 1.0)) as u8])
    })
}

/// The Kafra's speech bubble (`200×68`): cream paper in a gold rim, its tail down from the middle.
fn bake_speech() -> RgbaImage {
    ssaa_image(200, 68, |px, py| {
        let paper = rounded_box_sdf(px, py, 200.0, 54.0, [8.0; 4]);
        let d = paper.min(poly_sdf(px, py, &[[77.0, 34.0], [123.0, 34.0], [100.0, 67.0]]));
        let line = |at: f32, wide: f32| (1.0 - ((d + at).abs() - wide).max(0.0) * 2.0).clamp(0.0, 1.0);
        let mut col = lerp_rgba([0xFF, 0xFA, 0xEA, 0xFF], [0xE8, 0xD2, 0xA2, 0xFF], py / 60.0);
        col = over(col, [0xB4, 0x90, 0x54, (150.0 * line(3.8, 0.2)) as u8]);
        let gold = lerp_rgba([0xE6, 0xC8, 0x8C, 0xFF], [0x9A, 0x74, 0x3A, 0xFF], py / 60.0);
        col = over(col, [gold[0], gold[1], gold[2], (255.0 * line(0.9, 0.6)) as u8]);
        [col[0], col[1], col[2], (255.0 * (0.5 - d).clamp(0.0, 1.0)) as u8]
    })
}

/// How far down the stage its plate's middle is.
pub const STAGE_FEET: f32 = 142.0;

/// The stage, `w` wide: a round plate with a gold and two cyan rings, and the light standing up from it.
fn bake_stage(w: f32) -> RgbaImage {
    ssaa_image(w as u32, 176, |px, py| {
        let (dx, dy) = (px - w * 0.5, py - STAGE_FEET);
        // How far out on the plate: 1 at its edge.
        let out = (dx / (w * 0.5 - 6.0)).hypot(dy / 28.0);
        let mut col = [0, 0, 0, 0];
        if dy < 0.0 {
            // The light widens as it rises, and fades to the top and to its sides.
            let half = w * 0.34 - dy * 0.24;
            let side = (1.0 - (dx / half).abs()).clamp(0.0, 1.0).sqrt();
            col = [0x3C, 0xA8, 0xE8, (92.0 * side * (1.0 + dy / STAGE_FEET).clamp(0.0, 1.0)) as u8];
        }
        if out < 0.8 {
            col = over(col, lerp_rgba([0x5C, 0xD4, 0xFF, 0xC8], [0x12, 0x3C, 0x68, 0xD8], out / 0.8));
        } else if out < 1.0 {
            col = over(col, [0x0C, 0x1E, 0x36, 0xC0]);
        }
        for (at, wide, ring) in [(0.98, 0.016, [0xF2, 0xCE, 0x7A]), (0.8, 0.018, [0x8E, 0xE6, 0xFF]), (0.66, 0.01, [0x5C, 0xC0, 0xF0])] {
            let on = (1.0 - (out - at).abs() / wide).clamp(0.0, 1.0);
            col = over(col, [ring[0], ring[1], ring[2], (235.0 * on) as u8]);
        }
        col
    })
}

/// The Game Settings window's own pictures.
pub struct SettingsArt {
    /// By `CardIcon`.
    icons: [Texture; 7],
    /// The left and the right arrow of a value.
    pub arrows: [Texture; 2],
    /// A slider's part up to its thumb, the glow round it, and the thumb (off, on).
    pub fill: NineSlice,
    pub glow: NineSlice,
    pub thumb: [Texture; 2],
}

/// The gold icon at a settings card's heading.
#[derive(Clone, Copy)]
pub enum CardIcon {
    Theme,
    Speaker,
    Sparkle,
    Keyboard,
    Monitor,
    Target,
    Gear,
}

impl SettingsArt {
    pub fn load(gpu: &Gpu) -> Self {
        use CardIcon::*;
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        let bar = |fill: [[u8; 4]; 2], rim, sheen_alpha, radius| SurfaceSpec {
            top_fill: fill[0],
            bot_fill: fill[1],
            rim,
            inner_top: [0; 4],
            sheen_alpha,
            radii: [radius; 4],
            border_bottom: true,
            border_top: true,
        };
        Self {
            icons: [Theme, Speaker, Sparkle, Keyboard, Monitor, Target, Gear].map(|icon| tex(bake_card_icon(icon))),
            arrows: [false, true].map(|right| tex(bake_value_arrow(right))),
            fill: NineSlice::bake(gpu, 3, bar([[0x9A, 0xE4, 0xFF, 0xFF], [0x3E, 0x9E, 0xE4, 0xFF]], [0xC4, 0xF0, 0xFF, 0xB0], 40, 3.0)),
            glow: NineSlice::bake(gpu, 7, bar([[0x4C, 0xB4, 0xFF, 0x2C]; 2], [0x4C, 0xB4, 0xFF, 0x30], 0, 6.0)),
            thumb: [false, true].map(|on| tex(bake_slider_thumb(on))),
        }
    }

    pub fn icon(&self, icon: CardIcon) -> &Texture {
        &self.icons[icon as usize]
    }
}

/// Bakes a gold `16×16` icon.
fn bake_card_icon(icon: CardIcon) -> RgbaImage {
    // Distances: to a box about a middle, and to that box's outline.
    let block = |px: f32, py: f32, [x, y]: [f32; 2], [w, h]: [f32; 2]| ((px - x).abs() - w).max((py - y).abs() - h);
    let ring = |d: f32| d.abs() - 0.7;
    let star = |x: f32, y: f32, r: f32| {
        let s = r * 0.26;
        [[x, y - r], [x + s, y - s], [x + r, y], [x + s, y + s], [x, y + r], [x - s, y + s], [x - r, y], [x - s, y - s]]
    };
    ssaa_image(16, 16, |px, py| {
        let (dx, dy) = (px - 8.0, py - 8.0);
        let r = dx.hypot(dy);
        let d = match icon {
            CardIcon::Theme => {
                let frame = block(px, py, [8.0; 2], [5.4; 2]);
                let points = (dx.abs() + dy.abs() - 7.6).max(-frame);
                ring(frame).min(points).min(block(px, py, [8.0; 2], [3.2; 2]))
            }
            CardIcon::Speaker => {
                let horn = poly_sdf(px, py, &[[1.0, 5.8], [4.0, 5.8], [8.0, 2.2], [8.0, 13.8], [4.0, 10.2], [1.0, 10.2]]);
                let (wave_x, wave_r) = (px - 7.6, (px - 7.6).hypot(dy));
                let wave = if wave_x > dy.abs() * 0.9 { ((wave_r - 3.6).abs()).min((wave_r - 6.6).abs()) - 0.7 } else { 9.0 };
                horn.min(wave)
            }
            CardIcon::Sparkle => poly_sdf(px, py, &star(6.6, 9.0, 6.2)).min(poly_sdf(px, py, &star(12.8, 3.4, 2.9))),
            CardIcon::Keyboard => {
                let keys = [4.4, 8.0, 11.6].map(|x| block(px, py, [x, 6.8], [0.9, 0.8])).into_iter().fold(9.0, f32::min);
                ring(block(px, py, [8.0; 2], [6.3, 4.4])).min(keys).min(block(px, py, [8.0, 9.8], [3.6, 0.7]))
            }
            CardIcon::Monitor => {
                ring(block(px, py, [8.0, 6.6], [6.4, 4.4])).min(block(px, py, [8.0, 12.4], [1.0, 1.2])).min(block(px, py, [8.0, 14.0], [3.6, 0.7]))
            }
            CardIcon::Target => {
                let ticks = block(px, py, [8.0; 2], [7.4, 0.6]).min(block(px, py, [8.0; 2], [0.6, 7.4])).max(3.4 - r);
                ring(r - 5.2).min(ticks).min(r - 1.5)
            }
            CardIcon::Gear => {
                let tooth = (dy.atan2(dx) * 8.0).cos().max(0.0).powi(2);
                (r - 5.2 - tooth * 1.9).max(2.5 - r)
            }
        };
        let col = lerp_rgba([0xFF, 0xEE, 0xBC, 0xFF], [0xD2, 0x9E, 0x48, 0xFF], py / 16.0);
        [col[0], col[1], col[2], (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8]
    })
}

/// Bakes a value's `8×10` arrow.
fn bake_value_arrow(right: bool) -> RgbaImage {
    ssaa_image(8, 10, |px, py| {
        let x = if right { 8.0 - px } else { px };
        let cov = (0.5 - poly_sdf(x, py, &[[6.2, 1.2], [1.8, 5.0], [6.2, 8.8]])).clamp(0.0, 1.0);
        [0x8E, 0xD8, 0xFF, (245.0 * cov).round() as u8]
    })
}

/// Bakes a slider's `12×20` thumb: light blue with a bright rim, or grey for a sound that's off.
fn bake_slider_thumb(on: bool) -> RgbaImage {
    let outline = [[4.0, 1.5], [8.0, 1.5], [10.5, 4.0], [10.5, 16.0], [8.0, 18.5], [4.0, 18.5], [1.5, 16.0], [1.5, 4.0]];
    let (top, bottom, rim) = if on {
        ([0xE6, 0xFA, 0xFF, 0xFF], [0x6A, 0xC4, 0xF6, 0xFF], [0x3A, 0x94, 0xDC])
    } else {
        ([0x8C, 0xA0, 0xBC, 0xFF], [0x5A, 0x6E, 0x8C, 0xFF], [0x3C, 0x50, 0x70])
    };
    ssaa_image(12, 20, |px, py| {
        let d = poly_sdf(px, py, &outline);
        let halo = if on { ((1.5 - d) / 1.5).clamp(0.0, 1.0) * 110.0 } else { 0.0 };
        let mut col = lerp_rgba(top, bottom, py / 20.0);
        let edge = (d + 1.5).clamp(0.0, 1.0);
        col = over(col, [rim[0], rim[1], rim[2], (255.0 * edge).round() as u8]);
        col[3] = (255.0 * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
        over([0x58, 0xC8, 0xFF, halo.round() as u8], col)
    })
}

/// Splits a 2× HD image into the 9 textures of a `NineSlice` with logical border `cut`.
fn slice_nine(gpu: &Gpu, img: &RgbaImage, cut: u32) -> [Texture; 9] {
    let w = img.width();
    let h = img.height();
    let p_cut = cut * HD;
    let xs = [0, p_cut, w - p_cut];
    let ws = [p_cut, w - p_cut * 2, p_cut];
    let ys = [0, p_cut, h - p_cut];
    let hs = [p_cut, h - p_cut * 2, p_cut];
    std::array::from_fn(|i| {
        let col = i % 3;
        let row = i / 3;
        gpu.texture_hd(&crop(img, xs[col], ys[row], ws[col], hs[row]), HD as f32)
    })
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

fn chrome_scroll_track() -> RgbaImage {
    fill_rgba(13, 13, C_TRACK, |img| {
        fill_rect(img, 0, 0, 1, 13, C_RULE);
        fill_rect(img, 12, 0, 1, 13, C_RULE);
    })
}

/// Character select's own drawings.
pub struct CharArt {
    /// A card by `CardLook`; its glow reaches `CARD_GLOW` past it on every side.
    cards: [NineSlice; 4],
    /// The light on the floor under the selected character.
    pub light: Texture,
    /// The pointed start button: off, on, hovered.
    pub start: [Texture; 3],
    /// The chevrons to the left and the right, each off and on.
    pub arrows: [[Texture; 2]; 2],
    /// The gold rule's end.
    pub diamond: Texture,
}

/// How a card's rim looks. The details panel is `Panel`.
#[derive(Clone, Copy, PartialEq)]
pub enum CardLook {
    Plain,
    Hovered,
    Selected,
    Panel,
}

pub const CHAR_START: [f32; 2] = [208.0, 46.0];
pub const CHAR_LIGHT: [f32; 2] = [120.0, 38.0];
/// How far the selected card's glow reaches past the card.
pub const CARD_GLOW: f32 = 9.0;

impl CharArt {
    fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        Self {
            cards: [CardLook::Plain, CardLook::Hovered, CardLook::Selected, CardLook::Panel]
                .map(|look| NineSlice { cap: 28.0, parts: slice_nine(gpu, &bake_char_card(look), 28) }),
            light: tex(bake_char_light()),
            start: std::array::from_fn(|look| tex(bake_char_start(look))),
            arrows: [false, true].map(|right| [false, true].map(|on| tex(bake_char_arrow(right, on)))),
            diamond: tex(bake_gold_diamond()),
        }
    }

    /// Draws a card `size` big at `corner`, its glow outside that box.
    pub fn draw_card<'a>(&'a self, layer: &mut Layer<'a>, corner: [f32; 2], size: [f32; 2], look: CardLook) {
        self.cards[look as usize].draw(layer, offset(corner, [-CARD_GLOW; 2]), size.map(|side| side + CARD_GLOW * 2.0));
    }
}

/// Bakes a card with cut corners (`80×80` with its glow around it): a thin rim, a dark gap and a fainter line inside.
fn bake_char_card(look: CardLook) -> RgbaImage {
    let side = 80.0;
    let (low, high, cut) = (CARD_GLOW + 0.5, side - CARD_GLOW - 0.5, 6.0);
    let shape = [
        [low + cut, low],
        [high - cut, low],
        [high, low + cut],
        [high, high - cut],
        [high - cut, high],
        [low + cut, high],
        [low, high - cut],
        [low, low + cut],
    ];
    let (rim, width, line) = match look {
        CardLook::Plain => ([0x9A, 0x86, 0x5C, 0xE6], 1.2, [0x6E, 0x9C, 0xCE, 0x2E]),
        CardLook::Hovered => ([0xE2, 0xBE, 0x78, 0xFF], 1.4, [0x7E, 0xC8, 0xF4, 0x5C]),
        CardLook::Selected => ([0xFF, 0xE2, 0x96, 0xFF], 2.2, [0xFF, 0xD8, 0x80, 0x78]),
        CardLook::Panel => ([0x54, 0x72, 0x98, 0xD0], 1.1, [0x6E, 0x9C, 0xCE, 0x1C]),
    };
    ssaa_image(side as u32, side as u32, |px, py| {
        let d = poly_sdf(px, py, &shape);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        let mut col = [0; 4];
        if look == CardLook::Selected && d > 0.0 {
            let glow = (1.0 - d / (CARD_GLOW - 0.5)).clamp(0.0, 1.0).powi(2);
            col = [0xFF, 0xC8, 0x5A, (120.0 * glow).round() as u8];
        }
        if cov <= 0.0 {
            return col;
        }
        let mut face = lerp_rgba([0x16, 0x2A, 0x44, 0xF0], [0x0A, 0x15, 0x27, 0xF6], (py / side).clamp(0.0, 1.0));
        if look == CardLook::Selected {
            // The rim's light falls a little way in.
            let glow = (1.0 + d / 12.0).clamp(0.0, 1.0).powi(2);
            face = over(face, [0xF0, 0xB8, 0x58, (64.0 * glow).round() as u8]);
        }
        face = over(face, [line[0], line[1], line[2], (f32::from(line[3]) * (1.0 - (d + width + 2.4).abs()).clamp(0.0, 1.0)).round() as u8]);
        face = over(face, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * (d + width + 0.5).clamp(0.0, 1.0)).round() as u8]);
        face[3] = (f32::from(face[3]) * cov).round() as u8;
        over(col, face)
    })
}

/// Bakes the light under the selected character (`CHAR_LIGHT`): a soft gold pool with two rings.
fn bake_char_light() -> RgbaImage {
    let [w, h] = CHAR_LIGHT;
    ssaa_image(w as u32, h as u32, |px, py| {
        let far = ((px - w * 0.5) / (w * 0.5)).hypot((py - h * 0.5) / (h * 0.5));
        let ring = |at: f32, wide: f32| (1.0 - (far - at).abs() / wide).clamp(0.0, 1.0);
        let mut col = [0xFF, 0xD4, 0x7C, (110.0 * (1.0 - far).clamp(0.0, 1.0).powf(1.3)).round() as u8];
        col = over(col, [0x84, 0xDC, 0xFF, (110.0 * ring(0.88, 0.07)).round() as u8]);
        over(col, [0xFF, 0xE6, 0xA6, (170.0 * ring(0.68, 0.06)).round() as u8])
    })
}

/// Bakes the start button (`CHAR_START`): long points, a gold rim and a bright line inside it. `look`: off, on, hovered.
fn bake_char_start(look: usize) -> RgbaImage {
    let [w, h] = CHAR_START;
    let (point, mid) = (18.0, h * 0.5);
    let outline = [[point, 0.8], [w - point, 0.8], [w - 0.8, mid], [w - point, h - 0.8], [point, h - 0.8], [0.8, mid]];
    let (fill, rim, line) = match look {
        0 => ([[0x1C, 0x2C, 0x46, 0xF4], [0x0E, 0x1A, 0x2E, 0xF8]], [0x74, 0x88, 0xA4, 0xD0], [0x6E, 0x9C, 0xCE, 0x40]),
        1 => ([[0x2C, 0x8E, 0xC4, 0xFC], [0x10, 0x46, 0x7C, 0xFE]], [0xF0, 0xCA, 0x7C, 0xFF], [0x8C, 0xE6, 0xFF, 0xE0]),
        _ => ([[0x42, 0xB2, 0xE6, 0xFE], [0x1C, 0x62, 0xA2, 0xFF]], [0xFF, 0xE8, 0xAE, 0xFF], [0xC8, 0xF6, 0xFF, 0xFF]),
    };
    ssaa_image(w as u32, h as u32, |px, py| {
        let d = poly_sdf(px, py, &outline);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0; 4];
        }
        let shade = |[r, g, b, a]: [u8; 4], part: f32| [r, g, b, (f32::from(a) * part.clamp(0.0, 1.0)).round() as u8];
        let mut col = lerp_rgba(fill[0], fill[1], py / h);
        if look > 0 {
            // Light along the lower edge and at both points.
            let ends = 1.0 - px.min(w - px) / 46.0;
            col = over(col, shade([0x7E, 0xE0, 0xFF, 0x78], ends.max((py - h * 0.62) / (h * 0.5))));
        }
        // A dark gap, then the bright line, both along the outline.
        col = over(col, shade([0x06, 0x14, 0x28, 0xD8], 1.6 - (d + 3.4).abs()));
        col = over(col, shade(line, 1.3 - (d + 5.4).abs()));
        col = over(col, shade(rim, d + 2.8));
        // A small arrow head inside each point.
        let x = px.min(w - px);
        let head = seg_dist(x, py, [21.0, mid - 5.0], [16.0, mid]).min(seg_dist(x, py, [16.0, mid], [21.0, mid + 5.0]));
        col = over(col, shade(line, 1.5 - head));
        col[3] = (f32::from(col[3]) * cov).round() as u8;
        col
    })
}

/// Bakes a page arrow (`12×16`): a chevron, dim when there is no page that way.
fn bake_char_arrow(right: bool, on: bool) -> RgbaImage {
    let [r, g, b] = if on { TEXT } else { DISABLED };
    ssaa_image(12, 16, |px, py| {
        let x = if right { 12.0 - px } else { px };
        let d = seg_dist(x, py, [8.8, 2.4], [3.2, 8.0]).min(seg_dist(x, py, [3.2, 8.0], [8.8, 13.6]));
        [r, g, b, (255.0 * (1.5 - d).clamp(0.0, 1.0)).round() as u8]
    })
}

/// The costume shop's fitting room.
pub struct ShopArt {
    /// The stage with its light and ring (`SHOP_STAGE`).
    pub stage: Texture,
    /// The round turn arrows (`28×28`): left and right, each plain and hovered.
    pub turn: [[Texture; 2]; 2],
}

pub const SHOP_STAGE: [f32; 2] = [272.0, 176.0];
/// The Equip Preview's, and how far down the figure stands on it.
pub const PREVIEW_STAGE: [f32; 2] = [272.0, 274.0];
pub const PREVIEW_FEET_Y: f32 = 184.0;

impl ShopArt {
    fn load(gpu: &Gpu) -> Self {
        let tex = |image: RgbaImage| gpu.texture_hd(&image, HD as f32);
        Self { stage: tex(bake_shop_stage(SHOP_STAGE, 140.0, &[])), turn: [false, true].map(|right| [false, true].map(|lit| tex(bake_turn_arrow(right, lit)))) }
    }
}

/// Bakes the fitting room's stage: a dark hall with faint columns, a light from above, and a round step with a glowing
/// ring whose middle, `feet_y` down, is where the figure stands. `sparks`: motes of light (where, and how bright).
fn bake_shop_stage([w, h]: [f32; 2], feet_y: f32, sparks: &[[f32; 3]]) -> RgbaImage {
    let feet = [w * 0.5, feet_y];
    let alpha = |[r, g, b]: [u8; 3], part: f32| [r, g, b, (255.0 * part.clamp(0.0, 1.0)).round() as u8];
    ssaa_image(w as u32, h as u32, |px, py| {
        let d = rounded_box_sdf(px, py, w, h, [6.0; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0; 4];
        }
        let away = (px - feet[0]).abs();
        let mut col = lerp_rgba([0x0B, 0x17, 0x2A, 0xFF], [0x07, 0x10, 0x1E, 0xFF], py / h);
        // Two columns each side, behind the light.
        for (at, wide) in [(66.0, 7.0), (104.0, 9.0)] {
            let shade = (1.0 - (away - at).abs() / wide).clamp(0.0, 1.0);
            col = over(col, alpha([0x2A, 0x48, 0x70], 0.34 * shade * (1.0 - py / 150.0).clamp(0.0, 1.0)));
        }
        // The light widens on its way down to the ring.
        let edge = 26.0 + 44.0 * (py / feet[1]).min(1.0);
        if py < feet[1] {
            let beam = ((edge - away) / 14.0).clamp(0.0, 1.0);
            col = over(col, alpha([0x58, 0xB4, 0xF0], beam * (0.30 - 0.14 * py / feet[1])));
        }
        for &[x, y, bright] in sparks {
            let far = (px - x).hypot(py - y);
            col = over(col, alpha([0xFF, 0xE6, 0xAE], bright * (0.22 * (1.0 - far / 4.0).clamp(0.0, 1.0) + (1.3 - far).clamp(0.0, 1.0))));
        }
        let round = |rx: f32, ry: f32, down: f32| ((px - feet[0]) / rx).hypot((py - feet[1] - down) / ry);
        // The light it throws on the floor, then the step: its side, its top, and the rims.
        col = over(col, alpha([0x3C, 0x9C, 0xE0], 0.30 * (1.0 - round(134.0, 34.0, 4.0)).clamp(0.0, 1.0)));
        let solid = |far: f32, ry: f32| ((1.0 - far) * ry + 0.5).clamp(0.0, 1.0);
        let (side, top) = (round(94.0, 22.0, 7.0), round(94.0, 22.0, 0.0));
        col = over(col, alpha([0x0C, 0x18, 0x2A], solid(side, 22.0)));
        col = over(col, alpha([0xB0, 0x8E, 0x54], (1.0 - (side - 0.985).abs() / 0.03).clamp(0.0, 1.0) * if py > feet[1] { 0.8 } else { 0.0 }));
        col = over(col, alpha([0x17, 0x2C, 0x48], solid(top, 22.0)));
        col = over(col, alpha([0xE4, 0xC0, 0x78], (1.0 - (top - 0.975).abs() / 0.03).clamp(0.0, 1.0)));
        // The ring: a wide glow, a bright line, and light on the floor inside it.
        let ring = round(68.0, 15.0, 0.0);
        col = over(col, alpha([0x40, 0xB4, 0xFF], 0.42 * (1.0 - ring).clamp(0.0, 1.0)));
        col = over(col, alpha([0x4C, 0xC0, 0xFF], 0.60 * (1.0 - (ring - 1.0).abs() / 0.30).clamp(0.0, 1.0).powi(2)));
        col = over(col, alpha([0xD2, 0xF6, 0xFF], 1.0 - (ring - 1.0).abs() / 0.07));
        col = over(col, alpha([0x5C, 0x7C, 0xA4], 0.7 * (d + 1.5)));
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

/// Bakes a round turn arrow: a gold rim round a dark face with the arrow head in it, brighter when `lit`.
fn bake_turn_arrow(right: bool, lit: bool) -> RgbaImage {
    let (face, head) = if lit { ([0x24, 0x54, 0x84, 0xFF], [0xFF, 0xEC, 0xBC, 0xFF]) } else { ([0x10, 0x20, 0x38, 0xFC], [0xEE, 0xCA, 0x84, 0xFF]) };
    ssaa_image(28, 28, |px, py| {
        let x = if right { 28.0 - px } else { px };
        let d = (px - 14.0).hypot(py - 14.0) - 13.0;
        let cov = (0.5 - d).clamp(0.0, 1.0);
        let cut = |[r, g, b, a]: [u8; 4], part: f32| [r, g, b, (f32::from(a) * part.clamp(0.0, 1.0)).round() as u8];
        let mut col = over(face, cut([0xE2, 0xBC, 0x72, 0xFF], d + 1.8));
        col = over(col, cut(head, 0.5 - poly_sdf(x, py, &[[17.0, 8.5], [9.5, 14.0], [17.0, 19.5]])));
        cut(col, cov)
    })
}

/// Bakes a `9×9` gold diamond with a dark middle.
fn bake_gold_diamond() -> RgbaImage {
    ssaa_image(9, 9, |px, py| {
        let far = (px - 4.5).abs() + (py - 4.5).abs();
        let col = [0xE8, 0xC2, 0x74, (255.0 * (4.5 - far).clamp(0.0, 1.0)).round() as u8];
        over(col, [0x14, 0x20, 0x34, (255.0 * (2.4 - far).clamp(0.0, 1.0)).round() as u8])
    })
}

/// Bakes a character showcase pedestal: rounded dark glass recessed stage with a soft radial spotlight halo and
/// Bakes the ornate character spotlight stage for Glass Equipment: chamfered antique-gold frame, 4 cyan midpoint
/// diamond pips, atmospheric midnight-blue spotlight, and concentric gold/cyan rune rings beneath the character's feet.
fn bake_pedestal(w: u32, h: u32) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let halo_cy = hf * 0.44;
    let ring_cy = hf - 36.0;
    let c = 10.0;
    let outer = [[c, 3.0], [wf - c, 3.0], [wf - 3.0, c], [wf - 3.0, hf - c], [wf - c, hf - 3.0], [c, hf - 3.0], [3.0, hf - c], [3.0, c]];
    let pip = |px: f32, py: f32, mx: f32, my: f32| -> f32 {
        let pts = [[mx, my - 3.5], [mx + 3.5, my], [mx, my + 3.5], [mx - 3.5, my]];
        (0.5 - poly_sdf(px, py, &pts)).clamp(0.0, 1.0)
    };
    ssaa_image(w, h, |px, py| {
        let d = poly_sdf(px, py, &outer);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        let mut col = if cov > 0.0 {
            let ty = (py / hf).clamp(0.0, 1.0);
            let mut c = lerp_rgba([0x0D, 0x1A, 0x30, 0xDC], [0x06, 0x0E, 0x1C, 0xEC], ty);

            let hx = (px - cx) / (wf * 0.48);
            let hy = (py - halo_cy) / (hf * 0.42);
            let hdist = hx.hypot(hy);
            if hdist < 1.0 {
                let s = (1.0 - hdist).powf(1.8);
                c = over(c, [0x68, 0xB2, 0xEE, (56.0 * s).round() as u8]);
            }

            let rx = (px - cx) / 50.0;
            let ry = (py - ring_cy) / 13.0;
            let rdist = rx.hypot(ry);
            if rdist < 1.08 {
                let glow = (1.0 - rdist.min(1.0)).powf(1.5);
                c = over(c, [0x74, 0xC8, 0xF8, (48.0 * glow).round() as u8]);
                c = over(c, [0xD7, 0xA9, 0x57, (58.0 * glow).round() as u8]);
                let outer_ring = (1.0 - (rdist - 0.96).abs() / 0.09).clamp(0.0, 1.0);
                if outer_ring > 0.0 {
                    c = over(c, [0x82, 0xDC, 0xFF, (125.0 * outer_ring).round() as u8]);
                }
                let gold_ring = (1.0 - (rdist - 0.78).abs() / 0.08).clamp(0.0, 1.0);
                if gold_ring > 0.0 {
                    c = over(c, [0xF7, 0xE0, 0xA2, (195.0 * gold_ring).round() as u8]);
                }
                let inner_ring = (1.0 - (rdist - 0.56).abs() / 0.07).clamp(0.0, 1.0);
                if inner_ring > 0.0 {
                    c = over(c, [0xDF, 0xB4, 0x60, (125.0 * inner_ring).round() as u8]);
                }
            }

            if d > -1.6 {
                let t = ((d + 1.6) / 1.6).clamp(0.0, 1.0);
                c = over(c, [0xE2, 0xBB, 0x6C, (235.0 * t).round() as u8]);
            } else if d > -3.2 {
                c = over(c, [0x05, 0x0A, 0x16, 0xB8]);
            } else if d > -4.3 {
                c = over(c, [0x78, 0xA4, 0xD4, 0x62]);
            }
            c[3] = (f32::from(c[3]) * cov).round().clamp(0.0, 255.0) as u8;
            c
        } else {
            [0, 0, 0, 0]
        };

        let p = pip(px, py, cx, 3.5).max(pip(px, py, cx, hf - 3.5)).max(pip(px, py, 3.5, cy)).max(pip(px, py, wf - 3.5, cy));
        if p > 0.0 {
            col = over(col, [0x82, 0xDC, 0xFF, (245.0 * p).round() as u8]);
        }
        col
    })
}

/// Bakes a 2× HD compact 28×14 modern pill toggle switch (knob left when off, glowing ice-blue knob right when on).
/// Bakes a pill switch `w` by `h`: a slate track with its knob at the left, or an icy blue one with it at the right.
fn bake_switch(on: bool, [w, h]: [u32; 2]) -> RgbaImage {
    let (wf, hf) = (w as f32, h as f32);
    let knob_x = if on { wf - hf * 0.5 } else { hf * 0.5 };
    let knob_y = hf * 0.5;
    let fill = if on { [0x17, 0x3F, 0x6B, 0xDC] } else { [0x11, 0x1D, 0x32, 0xCC] };
    let rim = if on { [0x7E, 0xDC, 0xFF, 0xEB] } else { [0x6E, 0x90, 0xB8, 0x90] };
    let knob_col = if on { [0x9E, 0xEB, 0xFF, 0xFF] } else { [0xB4, 0xC6, 0xDF, 0xF0] };
    ssaa_image(w, h, |px, py| {
        let d = rounded_box_sdf(px, py, wf, hf, [hf * 0.5; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = fill;
        let rim_t = (d + 1.2).clamp(0.0, 1.0);
        if rim_t > 0.0 {
            col = over(col, [rim[0], rim[1], rim[2], (f32::from(rim[3]) * rim_t).round() as u8]);
        }
        let kd = (px - knob_x).hypot(py - knob_y) - (hf * 0.5 - 2.6);
        let kcov = (0.5 - kd).clamp(0.0, 1.0);
        if kcov > 0.0 {
            col = over(col, [knob_col[0], knob_col[1], knob_col[2], (f32::from(knob_col[3]) * kcov).round() as u8]);
        }
        col[3] = (f32::from(col[3]) * cov).round().clamp(0.0, 255.0) as u8;
        col
    })
}

/// Bakes every shared window-chrome texture in Vigrid's navy-and-gold palette for the Glass skin, using 2× HD
/// supersampled vector buttons, scrollbars, and sleek navy-gold title/footer accents so every classic window also
/// gets crisp HiDPI chrome.
pub fn bake_chrome(gpu: &Gpu) -> ChromeTextures {
    let tex_px = |img: RgbaImage| gpu.texture(&img, false);
    let tex_hd = |img: RgbaImage| gpu.texture_hd(&img, HD as f32);
    let looks = [(C_WHITE, C_PANEL, Some(C_RULE)), (C_GOLD_BRIGHT, C_GOLD_DEEP, Some(C_GOLD)), (C_GOLD, C_GOLD_DEEP, None), (C_DISABLED, C_DIM, None)];
    ChromeTextures {
        title: [tex_px(chrome_title_piece(true, false)), tex_px(chrome_title_piece(false, false)), tex_px(chrome_title_piece(false, true))],
        buttons: std::array::from_fn(|kind| [tex_hd(chrome_title_button_hd(kind, false)), tex_hd(chrome_title_button_hd(kind, true))]),
        footers: [21, 29].map(|h| std::array::from_fn(|part| tex_px(chrome_footer_piece(part, h)))),
        scroll_arrows: [tex_hd(chrome_scroll_arrow_hd(true)), tex_hd(chrome_scroll_arrow_hd(false))],
        scroll_track: tex_px(chrome_scroll_track()),
        scroll_thumb: [
            tex_hd(chrome_thumb_cap_hd(true)),
            tex_px(fill_rgba(13, 4, C_CLEAR, |img| fill_rect(img, 2, 0, 9, 4, C_PANEL))),
            tex_hd(chrome_thumb_cap_hd(false)),
        ],
        text_buttons: looks.map(|(fill_col, edge, shade)| std::array::from_fn(|part| tex_hd(chrome_text_button_hd(part, fill_col, edge, shade)))),
    }
}

fn chrome_title_button_hd(kind: usize, hovered: bool) -> RgbaImage {
    ssaa_image(11, 11, |px, py| {
        let mut col = [0, 0, 0, 0];
        if hovered {
            let d = rounded_box_sdf(px, py, 11.0, 11.0, [2.5; 4]);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                col = over(col, [C_HOVER[0], C_HOVER[1], C_HOVER[2], (230.0 * cov).round() as u8]);
            }
        }
        let ink = if hovered { C_GOLD_BRIGHT } else { C_MUTED };
        let d = match kind {
            0 => (rounded_box_sdf(px - 2.5, py - 2.5, 6.0, 6.0, [0.5; 4])).abs() - 0.55,
            1 => seg_dist(px, py, [2.8, 6.8], [8.2, 6.8]) - 0.72,
            _ => seg_dist(px, py, [2.8, 2.8], [8.2, 8.2]).min(seg_dist(px, py, [8.2, 2.8], [2.8, 8.2])) - 0.72,
        };
        let icov = (0.5 - d).clamp(0.0, 1.0);
        if icov > 0.0 {
            col = over(col, [ink[0], ink[1], ink[2], (255.0 * icov).round() as u8]);
        }
        col
    })
}

fn chrome_scroll_arrow_hd(up: bool) -> RgbaImage {
    ssaa_image(13, 13, |px, py| {
        let d = rounded_box_sdf(px - 1.0, py - 1.0, 11.0, 11.0, [2.5; 4]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = lerp_rgba([0x16, 0x28, 0x44, 0xFF], C_PANEL, (py / 13.0).clamp(0.0, 1.0));
        if d > -1.0 {
            col = over(col, [0xD7, 0xA9, 0x57, 0x90]);
        }
        let (y0, y1) = if up { (8.0, 4.5) } else { (5.0, 8.5) };
        let ad = seg_dist(px, py, [3.6, y0], [6.5, y1]).min(seg_dist(px, py, [6.5, y1], [9.4, y0])) - 0.65;
        let acov = (0.5 - ad).clamp(0.0, 1.0);
        if acov > 0.0 {
            col = over(col, [C_GOLD_BRIGHT[0], C_GOLD_BRIGHT[1], C_GOLD_BRIGHT[2], (245.0 * acov).round() as u8]);
        }
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

fn chrome_thumb_cap_hd(top: bool) -> RgbaImage {
    ssaa_image(13, 4, |px, py| {
        let y = if top { py } else { 4.0 - py };
        let d = rounded_box_sdf(px - 2.0, y, 9.0, 8.0, [3.0, 3.0, 0.0, 0.0]);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mut col = C_PANEL;
        if (1.2..=2.2).contains(&y) && (4.2..=8.8).contains(&px) {
            col = over(col, C_GOLD);
        }
        [col[0], col[1], col[2], (255.0 * cov).round() as u8]
    })
}

fn chrome_text_button_hd(part: usize, fill_col: [u8; 4], edge: [u8; 4], shade: Option<[u8; 4]>) -> RgbaImage {
    let r = match part {
        0 => [3.5, 0.0, 0.0, 3.5],
        2 => [0.0, 3.5, 3.5, 0.0],
        _ => [0.0; 4],
    };
    ssaa_image(6, 20, |px, py| {
        let (x_adj, w_adj) = match part {
            0 => (px, 12.0),
            2 => (px + 6.0, 12.0),
            _ => (px + 6.0, 18.0),
        };
        let d = rounded_box_sdf(x_adj, py, w_adj, 20.0, r);
        let cov = (0.5 - d).clamp(0.0, 1.0);
        if cov <= 0.0 {
            return [0, 0, 0, 0];
        }
        let ty = (py / 20.0).clamp(0.0, 1.0);
        let mut col = if let Some(sh) = shade { lerp_rgba(fill_col, sh, (ty * ty * 0.55).clamp(0.0, 1.0)) } else { fill_col };
        if d > -1.05 {
            col = over(col, edge);
        }
        col[3] = (255.0 * cov).round() as u8;
        col
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The threads change nothing in a picture: every row lands in its own place.
    #[test]
    fn a_picture_painted_on_threads_is_the_same() {
        let pixel = |x: u32, y: u32| Rgba([x as u8, y as u8, (x * y) as u8, (x ^ y) as u8]);
        for [w, h] in [[1, 1], [8, 8], [700, 3], [3, 1400], [301, 257]] {
            assert!(super::painted_rows(w, h, pixel) == RgbaImage::from_fn(w, h, pixel), "{w}x{h}");
        }
    }

    #[test]
    fn an_items_card_is_white_with_round_corners_and_the_picture_in_its_middle() {
        let picture = RgbaImage::from_fn(75, 100, |x, y| if (30..40).contains(&x) && (70..90).contains(&y) { Rgba([200, 20, 20, 255]) } else { Rgba([0; 4]) });
        let card = on_paper(&picture, [58, 58]).unwrap();
        assert_eq!(card.dimensions(), (58 * HD, 58 * HD));
        assert_eq!((card.get_pixel(0, 0)[3], card.get_pixel(58, 3).0), (0, [255; 4]));
        let middle = card.get_pixel(58, 58);
        assert!(middle[0] > 180 && middle[1] < 40, "{middle:?}");
        assert!(on_paper(&RgbaImage::new(75, 100), [58, 58]).is_none());
    }

    #[test]
    fn the_settings_pictures_stay_inside_their_cells() {
        use CardIcon::*;
        let icons = [Theme, Speaker, Sparkle, Keyboard, Monitor, Target, Gear].map(bake_card_icon);
        for (n, image) in icons.into_iter().chain([bake_value_arrow(false), bake_value_arrow(true), bake_slider_thumb(false)]).enumerate() {
            let (w, h) = image.dimensions();
            let edge = |x: u32, y: u32| x == 0 || y == 0 || x == w - 1 || y == h - 1;
            assert!(image.enumerate_pixels().all(|(x, y, pixel)| !edge(x, y) || pixel.0[3] < 0x60), "picture {n} is cut off");
            assert!(image.pixels().filter(|pixel| pixel.0[3] > 0xC0).count() > 40, "picture {n} is empty");
        }
    }

    #[test]
    fn a_tech_window_drags_by_its_header_but_not_by_its_buttons() {
        let [minimize, close] = tech_title_buttons(500.0);
        assert!(on_tech_title(500.0, [100.0, 20.0]));
        // The very top of a button is the button's too, though the classic title bar reaches down there.
        assert!(!on_tech_title(500.0, [close[0] + 7.0, close[1] + 1.0]));
        assert!(!on_tech_title(500.0, [minimize[0] + 7.0, minimize[1] + 1.0]));
        assert!(!on_tech_title(500.0, [100.0, TECH_HEADER_H + 1.0]));
        assert!(!on_tech_title(500.0, [501.0, 20.0]));
    }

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
        assert_eq!((img.width(), img.height()), (24 * HD, 24 * HD));
        // The outermost corner pixel is transparent.
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        assert_eq!(img.get_pixel(24 * HD - 1, 24 * HD - 1)[3], 0);
        // The interior is visibly translucent (not opaque, not empty).
        let center = img.get_pixel(12 * HD, 12 * HD).0;
        assert!(center[3] > 120 && center[3] < 210, "expected translucent center, got alpha {}", center[3]);
        // Top-edge rim is brighter than the dark navy interior.
        let top_rim = img.get_pixel(12 * HD, 0).0;
        assert!(top_rim[2] > center[2], "expected luminous rim at top edge: rim={top_rim:?} center={center:?}");
    }

    #[test]
    fn chevron_cap_and_track_keep_pointed_tips_and_transparent_corners() {
        let cap = bake_chevron_cap([0x1F, 0x6E, 0x48], [0x58, 0xD9, 0x92]);
        assert_eq!(cap.get_pixel(0, 0)[3], 0);
        assert!(cap.get_pixel(2 * HD, 9 * HD)[3] > 180);
        let track = bake_chevron_track();
        assert_eq!(track.get_pixel(0, 0)[3], 0);
        assert_eq!(track.get_pixel(245 * HD, 0)[3], 0);
        assert!(track.get_pixel(120 * HD, 9 * HD)[3] > 200);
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
        assert!(img.get_pixel(0, 24 * HD - 1)[3] > 100);
        // Bottom middle has no bright rim line, matching interior fill closely.
        let bot = img.get_pixel(12 * HD, 24 * HD - 1).0;
        let mid = img.get_pixel(12 * HD, 16 * HD).0;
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
        assert!(hex.get_pixel(31 * HD, 34 * HD)[3] > 220);
        let plate = bake_status_plate(STATUS_HUD_WIDTH as u32, STATUS_HUD_FULL_H[1] as u32, true);
        // Upper-right stepped cutout stays transparent outside the stepped shoulder.
        assert_eq!(plate.get_pixel(310 * HD, 4 * HD)[3], 0);
        // Interior navy stays rich and opaque enough over bright grass.
        assert!(plate.get_pixel(150 * HD, 90 * HD)[3] > 210);
    }

    #[test]
    fn tech_window_frame_and_banner_have_chamfered_corners_and_gold_rim() {
        let panel = bake_tech_panel_image();
        assert_eq!(panel.get_pixel(0, 0)[3], 0);
        assert_eq!(panel.get_pixel(48 * HD - 1, 48 * HD - 1)[3], 0);
        assert!(panel.get_pixel(24 * HD, 24 * HD)[3] > 220);
        let left = bake_banner_left(None);
        // A skin's emblem takes the shield's place, without its empty edges and with nothing of its own lost.
        let picture =
            RgbaImage::from_fn(200, 200, |x, y| if (50..150).contains(&x) && (40..160).contains(&y) { Rgba([200, 100, 50, 255]) } else { Rgba([0; 4]) });
        let own = bake_banner_left(Some(&picture));
        assert_eq!(own.get_pixel(19 * HD, 16 * HD).0, [200, 100, 50, 255]);
        assert_eq!(own.get_pixel(0, 0)[3], 0);
        assert_eq!(own.get_pixel(38 * HD, 16 * HD), left.get_pixel(38 * HD, 16 * HD));
        assert!(shrink(&RgbaImage::new(8, 8), 30, 32).is_none());
        assert_eq!(left.get_pixel(0, 0)[3], 0);
        assert!(left.get_pixel(19 * HD, 16 * HD)[3] > 240);
        let cost = bake_cost_pill();
        assert_eq!(cost.get_pixel(0, 0)[3], 0);
        assert!(cost.get_pixel(18 * HD, 8 * HD)[3] > 220);
    }

    #[test]
    fn adapt_text_color_brightens_dark_colors_for_dark_glass() {
        assert_eq!(adapt_text_color([0, 0, 0]), TEXT);
        let grey = adapt_text_color([0x66, 0x66, 0x66]);
        assert!(grey[0] >= 0xA0 && grey[2] >= 0xC0, "dark grey lifts to cool silver: {grey:?}");
        let blue = adapt_text_color([0x00, 0x00, 0xFF]);
        assert!(blue[2] == 255 && blue[1] > 100, "dark blue lifts to readable sky blue: {blue:?}");
        assert_eq!(adapt_text_color(GOLD_TEXT), GOLD_TEXT, "already bright gold stays unchanged");
    }
}
