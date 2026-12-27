//! What Vigrid's windows share (Database, Auto): Caravan's layout in the Vigrid homepage's palette (navy, gold, cool
//! slate; `PRODUCT.md`), in flat colours, and a window as one list of parts.
//! Each part is a fill, a text or an icon, maybe a click target with its hover text, so drawing, clicks and the test
//! driver's targets come from the same list (`Parts`), built fresh every frame.
//!
//! ponytail: the game has one 12 px font, so Caravan's 14-34 px texts are all 12 px (bold where Caravan's are); its
//! gradients and rounded corners are flat fills.

use std::collections::HashMap;

use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::render::{Gpu, Texture};
use crate::vigrid::text_wrap::fit_px;
use crate::window::{Chrome, Frame, TITLE_HEIGHT};
use crate::{Layer, inventory};

/// The height a line of text takes.
pub const SMALL_H: i32 = 14;

pub const WINDOW_BG: u32 = 0xE4E9F1;
pub const PANEL: u32 = 0xFFFFFF;
pub const STRIP: u32 = 0xEEF1F6;
pub const BORDER: u32 = 0xC6CFDD;
pub const TEXT: u32 = 0x0D1A2F;
pub const HINT: u32 = 0x5F6C84;
pub const DANGER: u32 = 0xC4514F;
pub const OK: u32 = 0x2E9D57;
pub const ACCENT: u32 = 0x0D1A30;
pub const ACCENT_HIGH: u32 = 0x24395F;
pub const DISABLED: u32 = 0xA7B2C5;
pub const TAB_BOTTOM: u32 = 0xE4E9F2;
pub const LIST_HOVER: u32 = 0xFBF3E0;
pub const ROW_SEPARATOR: u32 = 0xDDE3EC;
pub const SECTION_TITLE: u32 = 0x0D1B2F;
pub const NO_ICON: u32 = 0xD5DCE7;
pub const WHITE: u32 = 0xFFFFFF;
/// The gold hairline along a Vigrid title bar's top, as the skin's title bars (`examples/vigrid_skin.rs`).
pub const HAIRLINE: u32 = 0xD7A957;
/// Under any skin but Vigrid's, the Vigrid windows keep Caravan's colours: each Vigrid colour (every role its own
/// value, one shade apart where two would match) and the Caravan colour it replaced, the Auto and Database windows'
/// own included. The hairline turns the old title bar's blue, so it doesn't show.
const CARAVAN: [(u32, u32); 29] = [
    (WINDOW_BG, 0xE8EFF9),
    (STRIP, 0xEEF2F9),
    (BORDER, 0xBFCBE3),
    (TEXT, 0x2E3546),
    (HINT, 0x7D8699),
    (DANGER, 0xC0504D),
    (ACCENT, 0x3F6DCC),
    (ACCENT_HIGH, 0x5A86DE),
    (DISABLED, 0xA9BBE3),
    (TAB_BOTTOM, 0xDDE6F6),
    (LIST_HOVER, 0xF3F6FB),
    (ROW_SEPARATOR, 0xD9E2F2),
    (SECTION_TITLE, 0x3B67C4),
    (NO_ICON, 0xCFD8EA),
    (HAIRLINE, 0x3B67C4),
    // The Auto window's: navy, tab top, switch off, button hover, band top and bottom, card outline, running.
    (0x0E1A2F, 0x1F3A7A),
    (0xF3F5FA, 0xEDF2FB),
    (0xDDE3ED, 0xDBE1EC),
    (0xFBF3E1, 0xDDE3F1),
    (0xEEF1F7, 0xE9F0FC),
    (0xE1E6EE, 0xD6E2F7),
    (0xC6CFDE, 0xC6D4EE),
    (0x0E7C8C, 0x1D7A3A),
    // The Database's: gold, selected row, description box and border, blue, the state picture's box.
    (0x8A6222, 0xB07A10),
    (0xF7E9C6, 0xDDE6F6),
    (0xFBF7EC, 0xFFFDF3),
    (0xE9D6A6, 0xF1E4B8),
    (0x2B5797, 0x6D8FD6),
    (0xB4C5E0, 0xA9BFEA),
];

/// Under the Glass skin: Vigrid 2026 dark midnight-navy + antique-gold + ice-blue palette.
const GLASS_SHADES: [(u32, u32); 37] = [
    (WINDOW_BG, 0x0A1324),
    (PANEL, 0x0C172A),
    (STRIP, 0x112038),
    (BORDER, 0x4A6992),
    (TEXT, 0xECF3FC),
    (HINT, 0x94AECB),
    (DANGER, 0xE86464),
    (OK, 0x42DC8E),
    (ACCENT, 0x5CC4FA),
    (ACCENT_HIGH, 0x92E0FF),
    (DISABLED, 0x22334C),
    (TAB_BOTTOM, 0x101E34),
    (LIST_HOVER, 0x1B3352),
    (ROW_SEPARATOR, 0x233856),
    (SECTION_TITLE, 0xF0CA76),
    (NO_ICON, 0x14243B),
    // Auto window's own colours.
    (0x0E1A2F, 0xF0CA76), // NAVY (section titles / active labels -> warm gold)
    (0xF3F5FA, 0x1A2E4D), // TAB_TOP
    (0xFBE9E8, 0x3A191E), // MESSAGE_FILL
    (0xA03A37, 0xFFA29E), // MESSAGE_TEXT
    (0xDDE3ED, 0x15243A), // SWITCH_OFF
    (0xFBF3E1, 0x1C3556), // BUTTON_HOVER
    (0xEEF1F7, 0x172B48), // BAND_TOP
    (0xE1E6EE, 0x101E34), // BAND_BOTTOM
    (0xC6CFDE, 0x7A663F), // CARD_OUTLINE (subtle antique gold)
    (0x0E7C8C, 0x48E29E), // RUNNING
    (0xC0C0C0, 0x365072), // BOX_LINE
    // Skill tags & Database colours.
    (0xAA6600, 0xF2B857),
    (0x777777, 0x9AB2D0),
    (0xF7E9C6, 0x1E3658),
    (0xFBF7EC, 0x112036),
    (0xE9D6A6, 0x8C7040),
    (0x8A6222, 0xF0CA76), // GOLD
    (0x2B5797, 0x2E6BA8), // BLUE badge
    (0xD9822B, 0xD68A36), // ORANGE badge
    (0x7A1F1F, 0x9E2E34), // HELL badge
    (0xB4C5E0, 0x1C3458), // DB head icon top
];

/// `value` as the current skin draws it: dark Glass under Glass, Vigrid light under Vigrid, else Caravan.
pub fn shade(value: u32) -> u32 {
    if crate::window::glass() {
        return shade_glass(value);
    }
    shade_for(value, crate::window::look() == crate::window::Look::VIGRID)
}

fn shade_glass(value: u32) -> u32 {
    GLASS_SHADES.iter().find(|&&(src, _)| src == value).map_or(value, |&(_, dark)| dark)
}

fn shade_for(value: u32, vigrid: bool) -> u32 {
    if vigrid { value } else { CARAVAN.iter().find(|&&(new, _)| new == value).map_or(value, |&(_, old)| old) }
}

/// The colours every Vigrid window draws with (`Parts`' own); each window adds its own to its palette.
pub const SHARED: [u32; 18] = [
    HAIRLINE,
    WINDOW_BG,
    PANEL,
    STRIP,
    BORDER,
    TEXT,
    HINT,
    DANGER,
    OK,
    ACCENT,
    ACCENT_HIGH,
    DISABLED,
    TAB_BOTTOM,
    LIST_HOVER,
    ROW_SEPARATOR,
    SECTION_TITLE,
    NO_ICON,
    WHITE,
];

#[derive(Debug, Clone)]
pub enum Look {
    Fill(u32),
    Text(String, u32),
    Bold(String, u32),
    /// An item's icon (a grey square when it has none).
    Icon(u32),
    /// A loaded image by its GRF path (a skill's icon); a grey square when it isn't loaded.
    Image(String),
    /// What follows is drawn over everything before it, text included (a popup inside the window).
    Above,
    /// Glass TechWindow NineSlice surfaces & 2×2 SSAA emerald pill toggle (`paint_glass`).
    GlassTab {
        active: bool,
        hovered: bool,
    },
    GlassCard {
        gold: bool,
    },
    GlassSection,
    GlassButton {
        primary: bool,
        danger: bool,
        hovered: bool,
        enabled: bool,
    },
    GlassSwitch {
        on: bool,
    },
    GlassInput {
        focused: bool,
    },
    GlassStar,
    GlassCrosshair,
    GlassScrollTrack,
    GlassScrollThumb,
    GlassSearchIcon,
    GlassDbEmpty,
    /// One of the Glass skin's own textures, or boxes, stretched to the part.
    Piece(fn(&crate::glass::Assets) -> &Texture),
    Plate(fn(&crate::glass::Assets) -> &crate::glass::NineSlice),
    /// The box for words of a colour (`ItemCardArt::pill`).
    Pill([u8; 3]),
    /// Light around a lit button.
    Glow,
    DbIcon(crate::glass::DbIcon),
    /// Its shape alone, faint: what would be there.
    Ghost(crate::glass::DbIcon),
    /// A bar filled to this share.
    Bar(f32, crate::glass::Tint),
    /// Where a press takes hold of a scroll bar. It draws nothing.
    Scroll(ScrollBar),
}

/// A scroll bar as it's drawn: its track's top and height, its thumb's top and height (window px), the first row it
/// shows and the last that can be first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollBar {
    track: [i32; 2],
    thumb: [i32; 2],
    top: usize,
    max: usize,
}

impl ScrollBar {
    /// `None` when everything shows. The thumb is `least` px tall at least.
    pub fn new([y, h]: [i32; 2], [top, shown, all]: [usize; 3], least: i32) -> Option<Self> {
        if shown == 0 || all <= shown {
            return None;
        }
        let max = all - shown;
        let top = top.min(max);
        let tall = ((i64::from(h) * shown as i64 / all as i64) as i32).max(least).min(h);
        let at = (i64::from(h - tall) * top as i64 / max as i64) as i32;
        Some(Self { track: [y, h], thumb: [y + at, tall], top, max })
    }

    pub fn thumb(&self) -> [i32; 2] {
        self.thumb
    }
}

/// A scroll bar held by the mouse, by its look when it was pressed: a page's thumb changes its size with what shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldBar {
    /// A point of the bar (window px): it's found by it again, and what it scrolls is what the wheel scrolls there.
    pub at: [f32; 2],
    bar: ScrollBar,
    /// From the thumb's top to the pointer.
    grip: f32,
}

impl HeldBar {
    /// The bar on top at `local` (window px). Off its thumb, the thumb's middle comes to the pointer.
    pub fn press<H>(parts: &[Part<H>], local: [f32; 2]) -> Option<Self> {
        let (rect, bar) = bar_at(parts, local)?;
        let [top, tall] = bar.thumb.map(|v| v as f32);
        let on_thumb = local[1] >= top && local[1] < top + tall;
        Some(Self { at: [rect[0] as f32 + rect[2] as f32 / 2.0, local[1]], bar, grip: if on_thumb { local[1] - top } else { tall / 2.0 } })
    }

    /// How many rows to scroll so that the thumb follows a pointer at `y` (window px).
    pub fn rows<H>(&self, parts: &[Part<H>], y: f32) -> i32 {
        let Some((_, now)) = bar_at(parts, self.at) else { return 0 };
        let ([from, h], room) = (self.bar.track, self.bar.track[1] - self.bar.thumb[1]);
        if room <= 0 || h <= 0 {
            return 0;
        }
        let share = ((y - self.grip - from as f32) / room as f32).clamp(0.0, 1.0);
        (share * now.max as f32).round() as i32 - now.top as i32
    }
}

/// The scroll bar under `local`, if nothing to click is over it.
fn bar_at<H>(parts: &[Part<H>], local: [f32; 2]) -> Option<([i32; 4], ScrollBar)> {
    let part = parts.iter().rev().find(|part| (part.hit.is_some() || matches!(part.look, Some(Look::Scroll(_)))) && inside(part.rect, local))?;
    if let Some(Look::Scroll(bar)) = part.look { Some((part.rect, bar)) } else { None }
}

/// Where to press the scroll bars' thumbs (window px), for the test driver.
pub fn thumbs<H>(parts: &[Part<H>]) -> Vec<[i32; 4]> {
    let thumb = |part: &Part<H>| if let Some(Look::Scroll(bar)) = part.look { Some([part.rect[0], bar.thumb[0], part.rect[2], bar.thumb[1]]) } else { None };
    parts.iter().filter_map(thumb).collect()
}

/// One piece of a window: what it draws, where (window px), and what a click there does.
#[derive(Debug, Clone)]
pub struct Part<H> {
    pub rect: [i32; 4],
    pub look: Option<Look>,
    pub hit: Option<H>,
    pub tip: Option<String>,
}

pub fn inside([x, y, w, h]: [i32; 4], [px, py]: [f32; 2]) -> bool {
    px >= x as f32 && px < (x + w) as f32 && py >= y as f32 && py < (y + h) as f32
}

/// The parts as they're laid out, with the font to measure and the pointer (window px) for hover looks.
pub struct Parts<'a, H> {
    pub parts: Vec<Part<H>>,
    pub font: &'a Font,
    pub pointer: [f32; 2],
    /// In the Glass look, whatever the skin.
    glass: bool,
}

impl<'a, H: Copy> Parts<'a, H> {
    pub fn new(font: &'a Font, pointer: [f32; 2]) -> Self {
        Self { parts: Vec::new(), font, pointer, glass: crate::window::glass() }
    }

    /// For a window that is in the Glass look under every skin.
    pub fn glass(font: &'a Font, pointer: [f32; 2]) -> Self {
        Self { glass: true, ..Self::new(font, pointer) }
    }

    pub fn width(&self, text: &str) -> i32 {
        self.font.width(text).ceil() as i32
    }

    pub fn bold_width(&self, text: &str) -> i32 {
        self.font.bold_width(text).ceil() as i32
    }

    pub fn fit(&self, text: &str, width: i32) -> String {
        fit_px(text, width, &|piece| self.width(piece))
    }

    pub fn hovered(&self, rect: [i32; 4]) -> bool {
        inside(rect, self.pointer)
    }

    fn look(&mut self, rect: [i32; 4], look: Look) {
        self.parts.push(Part { rect, look: Some(look), hit: None, tip: None });
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        if w > 0 && h > 0 {
            self.look([x, y, w, h], Look::Fill(rgb));
        }
    }

    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.fill(x, y, w, 1, rgb);
        self.fill(x, y + h - 1, w, 1, rgb);
        self.fill(x, y, 1, h, rgb);
        self.fill(x + w - 1, y, 1, h, rgb);
    }

    /// A box: `fill` inside a 1 px `border`.
    pub fn framed(&mut self, rect: [i32; 4], fill: u32, border: u32) {
        let [x, y, w, h] = rect;
        self.fill(x, y, w, h, fill);
        self.outline(x, y, w, h, border);
    }

    /// Text with its top left at (x, y); its width.
    pub fn text(&mut self, x: i32, y: i32, text: &str, rgb: u32) -> i32 {
        let w = self.width(text);
        if !text.is_empty() {
            self.look([x, y, w, SMALL_H], Look::Text(text.into(), rgb));
        }
        w
    }

    pub fn bold(&mut self, x: i32, y: i32, text: &str, rgb: u32) -> i32 {
        let w = self.bold_width(text);
        if !text.is_empty() {
            self.look([x, y, w, SMALL_H], Look::Bold(text.into(), rgb));
        }
        w
    }

    /// Text centred in `rect`, cut to its width.
    pub fn centred(&mut self, rect: [i32; 4], text: &str, rgb: u32, bold: bool) {
        let [x, y, w, h] = rect;
        let shown = self.fit(text, w - 4);
        let width = if bold { self.bold_width(&shown) } else { self.width(&shown) };
        let (tx, ty) = (x + (w - width) / 2, y + (h - SMALL_H) / 2 + 1);
        if bold {
            self.bold(tx, ty, &shown, rgb)
        } else {
            self.text(tx, ty, &shown, rgb)
        };
    }

    pub fn icon(&mut self, x: i32, y: i32, size: i32, item: u32) {
        self.look([x, y, size, size], Look::Icon(item));
    }

    pub fn image(&mut self, rect: [i32; 4], path: String) {
        self.look(rect, Look::Image(path));
    }

    /// What follows covers everything drawn so far.
    pub fn above(&mut self) {
        self.look([0; 4], Look::Above);
    }

    pub fn glass_tab(&mut self, rect: [i32; 4], active: bool, hovered: bool) {
        self.look(rect, Look::GlassTab { active, hovered });
    }

    pub fn glass_card(&mut self, rect: [i32; 4], gold: bool) {
        self.look(rect, Look::GlassCard { gold });
    }

    pub fn glass_section(&mut self, rect: [i32; 4]) {
        self.look(rect, Look::GlassSection);
    }

    pub fn glass_button(&mut self, rect: [i32; 4], primary: bool, danger: bool, hovered: bool, enabled: bool) {
        self.look(rect, Look::GlassButton { primary, danger, hovered, enabled });
    }

    pub fn glass_switch(&mut self, rect: [i32; 4], on: bool) {
        self.look(rect, Look::GlassSwitch { on });
    }

    pub fn glass_input(&mut self, rect: [i32; 4], focused: bool) {
        self.look(rect, Look::GlassInput { focused });
    }

    pub fn glass_star(&mut self, rect: [i32; 4]) {
        self.look(rect, Look::GlassStar);
    }

    pub fn glass_crosshair(&mut self, rect: [i32; 4]) {
        self.look(rect, Look::GlassCrosshair);
    }

    pub fn glass_search_icon(&mut self, rect: [i32; 4]) {
        self.look(rect, Look::GlassSearchIcon);
    }

    pub fn glass_db_empty(&mut self, rect: [i32; 4]) {
        self.look(rect, Look::GlassDbEmpty);
    }

    pub fn piece(&mut self, rect: [i32; 4], texture: fn(&crate::glass::Assets) -> &Texture) {
        self.look(rect, Look::Piece(texture));
    }

    pub fn plate(&mut self, rect: [i32; 4], plate: fn(&crate::glass::Assets) -> &crate::glass::NineSlice) {
        self.look(rect, Look::Plate(plate));
    }

    pub fn pill(&mut self, rect: [i32; 4], color: [u8; 3]) {
        self.look(rect, Look::Pill(color));
    }

    pub fn glow(&mut self, rect: [i32; 4]) {
        self.look(rect, Look::Glow);
    }

    pub fn db_icon(&mut self, rect: [i32; 4], icon: crate::glass::DbIcon) {
        self.look(rect, Look::DbIcon(icon));
    }

    pub fn ghost(&mut self, rect: [i32; 4], icon: crate::glass::DbIcon) {
        self.look(rect, Look::Ghost(icon));
    }

    pub fn bar(&mut self, rect: [i32; 4], share: f32, tint: crate::glass::Tint) {
        self.look(rect, Look::Bar(share, tint));
    }

    pub fn hit(&mut self, rect: [i32; 4], hit: H, tip: Option<String>) {
        self.parts.push(Part { rect, look: None, hit: Some(hit), tip });
    }

    /// An underlined link in the accent colour, cut to `width`; its width. A cut one tells its whole text on hover.
    pub fn link(&mut self, x: i32, y: i32, text: &str, width: i32, hit: H) -> i32 {
        let shown = self.fit(text, width);
        let rect = [x, y, self.width(&shown).max(1), SMALL_H + 2];
        let rgb = if self.hovered(rect) { ACCENT_HIGH } else { ACCENT };
        let w = self.text(x, y, &shown, rgb);
        self.fill(x, y + SMALL_H, w, 1, rgb);
        self.hit(rect, hit, (shown != text).then(|| text.to_owned()));
        w
    }

    /// A filled button with its label centred; `on` false draws it switched off.
    pub fn button(&mut self, rect: [i32; 4], label: &str, on: bool, hit: Option<H>, tip: Option<String>) {
        let [x, y, w, h] = rect;
        if self.glass {
            self.glass_button(rect, on, false, on && self.hovered(rect), on);
            let label_w = self.width(label);
            self.text(x + (w - label_w) / 2, y + (h - SMALL_H) / 2 + 1, label, if on { WHITE } else { HINT });
            if hit.is_some() || tip.is_some() {
                self.parts.push(Part { rect, look: None, hit, tip });
            }
            return;
        }
        let fill = if !on {
            DISABLED
        } else if self.hovered(rect) {
            ACCENT_HIGH
        } else {
            ACCENT
        };
        self.fill(x, y, w, h, fill);
        let label_w = self.width(label);
        self.text(x + (w - label_w) / 2, y + (h - SMALL_H) / 2 + 1, label, WHITE);
        if hit.is_some() || tip.is_some() {
            self.parts.push(Part { rect, look: None, hit, tip });
        }
    }

    /// Makes `rect` the place to take hold of `bar`: whether the pointer is there.
    pub fn grab_bar(&mut self, rect: [i32; 4], bar: ScrollBar) -> bool {
        self.look(rect, Look::Scroll(bar));
        self.hovered(rect)
    }

    /// A scroll bar `bar` wide at `[x, y, h]`: `shown` of `total` from `top`.
    #[allow(clippy::too_many_arguments)]
    pub fn scroll_bar(&mut self, x: i32, y: i32, bar: i32, h: i32, top: usize, shown: usize, total: usize) {
        let Some(held) = ScrollBar::new([y, h], [top, shown, total], 16) else { return };
        let [at, thumb] = held.thumb();
        if self.glass {
            let cx = x + (bar - 3).max(0) / 2;
            self.look([cx, y, 3, h], Look::GlassScrollTrack);
            let wide = i32::from(self.grab_bar([cx - 3, y, 9, h], held));
            self.look([cx - wide, at, 3 + 2 * wide, thumb], Look::GlassScrollThumb);
            return;
        }
        self.fill(x, y, bar, h, STRIP);
        self.fill(x + 2, at, bar - 4, thumb, BORDER);
        self.grab_bar([x, y, bar, h], held);
    }
}

/// The topmost click target under `local` (window px).
pub fn hit_at<H: Copy>(parts: &[Part<H>], local: [f32; 2]) -> Option<H> {
    parts.iter().rev().filter(|part| part.hit.is_some() && inside(part.rect, local)).find_map(|part| part.hit)
}

/// The topmost hover text under `local`.
pub fn tip_at<H>(parts: Vec<Part<H>>, local: [f32; 2]) -> Option<String> {
    parts.into_iter().rev().find(|part| part.tip.is_some() && inside(part.rect, local))?.tip
}

/// One texture per colour.
pub fn colors(gpu: &Gpu, palette: &[u32]) -> HashMap<u32, Texture> {
    // Each colour in Vigrid, Caravan, and Glass dark themes, so windows follow skin changes without reloading.
    let solid = |rgb: u32| (rgb, gpu.solid([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]));
    palette.iter().flat_map(|&rgb| [solid(rgb), solid(shade_for(rgb, false)), solid(shade_glass(rgb))]).collect()
}

/// The Vigrid title bar: navy under a gold hairline, the window's badge, the title in light gold bold; the game's minimize and close buttons on it.
///
/// ponytail: Caravan's own rounded frame and close cross aren't drawn; the game's buttons stand in.
#[allow(clippy::too_many_arguments)]
pub fn title_bar<'a>(
    layer: &mut Layer<'a>,
    frame: &Frame,
    width: f32,
    title: &str,
    chrome: &'a Chrome,
    colors: &'a HashMap<u32, Texture>,
    badge: Option<&'a Texture>,
    pointer: [f32; 2],
) {
    let [x0, y0] = frame.position;
    if let Some(bar) = colors.get(&shade(SECTION_TITLE)) {
        layer.sprites.push((bar, [x0, y0], [width, TITLE_HEIGHT]));
    }
    if let Some(line) = colors.get(&shade(HAIRLINE)) {
        layer.sprites.push((line, [x0, y0], [width, 1.0]));
    }
    let mut title_x = 6.0;
    if let Some(badge) = badge {
        let side = TITLE_HEIGHT - 3.0;
        layer.sprites.push((badge, [x0 + 4.0, y0 + 1.5], [side, side]));
        title_x += side + 2.0;
    }
    layer.bold.push(layer.texts.len());
    // Light gold over the navy bar, as the skin's titles (`window::Look::VIGRID`); white on Caravan's blue.
    let title_colour = if crate::window::look() == crate::window::Look::VIGRID { crate::window::Look::VIGRID.title } else { [255, 255, 255] };
    layer.texts.push((title.to_owned(), [x0 + title_x, y0 + 3.0], title_colour));
    for (button, place) in [(1, frame.minimize_button()), (2, frame.close_button())] {
        let at = frame.at(place);
        let image = chrome.button(button, crate::contains(at, crate::window::BUTTON_SIZE, pointer));
        layer.sprites.push((image, at, image.size));
    }
}

/// Draws `parts` with the window's top left at `origin`. `above` starts a layer window over what's drawn so far.
#[allow(clippy::too_many_arguments)]
pub fn paint<'a, H>(
    layer: &mut Layer<'a>,
    parts: Vec<Part<H>>,
    origin: [f32; 2],
    colors: &'a HashMap<u32, Texture>,
    icons: &'a HashMap<String, Option<Texture>>,
    items: &HashMap<u32, ItemInfo>,
    above: impl FnMut(&mut Layer<'a>),
) {
    paint_themed(layer, parts, origin, colors, None, icons, items, above);
}

/// Draws `parts` with Glass TechWindow NineSlices and 2×2 SSAA pill switches when `glass` is supplied.
#[allow(clippy::too_many_arguments)]
pub fn paint_glass<'a, H>(
    layer: &mut Layer<'a>,
    parts: Vec<Part<H>>,
    origin: [f32; 2],
    colors: &'a HashMap<u32, Texture>,
    glass: &'a crate::glass::Assets,
    icons: &'a HashMap<String, Option<Texture>>,
    items: &HashMap<u32, ItemInfo>,
    above: impl FnMut(&mut Layer<'a>),
) {
    paint_themed(layer, parts, origin, colors, Some(glass), icons, items, above);
}

#[allow(clippy::too_many_arguments)]
fn paint_themed<'a, H>(
    layer: &mut Layer<'a>,
    parts: Vec<Part<H>>,
    origin: [f32; 2],
    colors: &'a HashMap<u32, Texture>,
    glass: Option<&'a crate::glass::Assets>,
    icons: &'a HashMap<String, Option<Texture>>,
    items: &HashMap<u32, ItemInfo>,
    mut above: impl FnMut(&mut Layer<'a>),
) {
    let is_glass = glass.is_some();
    let shade = |value: u32| if is_glass { shade_glass(value) } else { shade(value) };
    let text_rgb = |value: u32| {
        // `WHITE` shares `0xFFFFFF` with `PANEL`: keep text crisp white under Glass instead of dark panel navy.
        let value = if is_glass && value == WHITE { WHITE } else { shade(value) };
        [(value >> 16) as u8, (value >> 8) as u8, value as u8]
    };
    for part in parts {
        let [x, y, w, h] = part.rect.map(|value| value as f32);
        let at = [origin[0] + x, origin[1] + y];
        let texture = match part.look {
            Some(Look::Fill(color)) => {
                debug_assert!(colors.contains_key(&color), "{color:06X} isn't in the palette");
                colors.get(&shade(color))
            }
            Some(Look::Text(text, color)) => {
                if is_glass {
                    crate::glass::shadowed(layer, text, at, text_rgb(color), false);
                } else {
                    layer.texts.push((text, at, text_rgb(color)));
                }
                None
            }
            Some(Look::Bold(text, color)) => {
                if is_glass {
                    crate::glass::shadowed(layer, text, at, text_rgb(color), true);
                } else {
                    layer.bold.push(layer.texts.len());
                    layer.texts.push((text, at, text_rgb(color)));
                }
                None
            }
            Some(Look::Icon(item)) => {
                items.get(&item).map(|info| inventory::icon_path(info, true)).and_then(|path| icons.get(&path)).and_then(Option::as_ref).or_else(|| {
                    // The player's data has no picture of it: a bag in the Glass look, not an empty box.
                    let none = items.get(&item).is_none_or(|info| matches!(icons.get(&inventory::icon_path(info, true)), Some(None)));
                    glass.filter(|_| none).map(|glass| glass.db.icon(crate::glass::DbIcon::Bag)).or_else(|| colors.get(&shade(NO_ICON)))
                })
            }
            Some(Look::Image(path)) => icons.get(&path).and_then(Option::as_ref).or_else(|| colors.get(&shade(NO_ICON))),
            Some(Look::Above) => {
                above(layer);
                None
            }
            Some(Look::GlassTab { active, hovered }) => {
                if let Some(glass) = glass {
                    let tech = &glass.tech;
                    if active {
                        tech.btn_primary[usize::from(hovered)].draw(layer, at, [w, h]);
                    } else if hovered {
                        tech.tab_gold.draw(layer, at, [w, h]);
                    } else {
                        tech.tab_dark.draw(layer, at, [w, h]);
                    }
                }
                None
            }
            Some(Look::GlassCard { gold }) => {
                if let Some(glass) = glass {
                    if gold {
                        glass.tech.tab_gold.draw(layer, at, [w, h]);
                    } else {
                        glass.tech.row_bar.draw(layer, at, [w, h]);
                    }
                }
                None
            }
            Some(Look::GlassSection) => {
                if let Some(glass) = glass {
                    glass.tech.section_bar.draw(layer, at, [w, h]);
                }
                None
            }
            Some(Look::GlassButton { primary, danger, hovered, enabled }) => {
                if let Some(glass) = glass {
                    let tech = &glass.tech;
                    if !enabled {
                        tech.tab_dark.draw(layer, at, [w, h]);
                    } else if danger {
                        tech.btn_danger[usize::from(hovered)].draw(layer, at, [w, h]);
                    } else if primary {
                        tech.btn_primary[usize::from(hovered)].draw(layer, at, [w, h]);
                    } else {
                        tech.btn_secondary[usize::from(hovered)].draw(layer, at, [w, h]);
                    }
                }
                None
            }
            Some(Look::GlassSwitch { on }) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.auto_switch[usize::from(on)], at, [w, h]));
                }
                None
            }
            Some(Look::GlassInput { focused }) => {
                if let Some(glass) = glass {
                    (if focused { &glass.tech.tab_gold } else { &glass.tech.row_bar }).draw(layer, at, [w, h]);
                }
                None
            }
            Some(Look::GlassStar) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.icon_star, at, [w, h]));
                }
                None
            }
            Some(Look::GlassCrosshair) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.icon_crosshair, at, [w, h]));
                }
                None
            }
            Some(Look::Scroll(_)) => None,
            Some(Look::GlassScrollTrack) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.rule_line, at, [w, h]));
                }
                None
            }
            Some(Look::GlassScrollThumb) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.line_gold, at, [w, h]));
                }
                None
            }
            Some(Look::GlassSearchIcon) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.icon_search, at, [w, h]));
                }
                None
            }
            Some(Look::GlassDbEmpty) => {
                if let Some(glass) = glass {
                    layer.sprites.push((&glass.tech.icon_db_empty, at, [w, h]));
                }
                None
            }
            Some(Look::Piece(texture)) => glass.map(texture),
            Some(Look::DbIcon(icon)) => glass.map(|glass| glass.db.icon(icon)),
            Some(Look::Ghost(icon)) => glass.map(|glass| glass.db.ghost(icon)),
            Some(Look::Plate(plate)) => {
                if let Some(glass) = glass {
                    plate(glass).draw(layer, at, [w, h]);
                }
                None
            }
            Some(Look::Pill(color)) => {
                if let Some(glass) = glass {
                    glass.item_card.pill(color).draw(layer, at, [w, h]);
                }
                None
            }
            Some(Look::Bar(share, tint)) => {
                if let Some(glass) = glass {
                    glass.book.draw_bar(layer, at, [w, h], share, tint);
                }
                None
            }
            Some(Look::Glow) => {
                if let Some(glass) = glass {
                    glass.draw_glow(layer, at, [w, h]);
                }
                None
            }
            None => None,
        };
        if let Some(texture) = texture {
            layer.sprites.push((texture, at, [w, h]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_scroll_bar_follows_the_pointer() {
        // 100 rows, 10 of them shown, on a track 200 px tall from 50: a thumb of 20 px, and 180 px to move it in.
        let part = |top| {
            let look = Look::Scroll(ScrollBar::new([50, 200], [top, 10, 100], 16).unwrap());
            vec![Part::<u8> { rect: [300, 50, 9, 200], look: Some(look), hit: None, tip: None }]
        };
        let held = HeldBar::press(&part(0), [304.0, 55.0]).unwrap();
        assert_eq!(held.rows(&part(0), 55.0), 0, "a press on the thumb moves nothing");
        assert_eq!(held.rows(&part(0), 145.0), 45);
        assert_eq!(held.rows(&part(45), 145.0), 0);
        assert_eq!(held.rows(&part(45), 900.0), 45, "past the end stops at the last row");
        assert_eq!(held.rows(&part(45), -900.0), -45);
        // Off the thumb, its middle comes to the pointer.
        let held = HeldBar::press(&part(0), [304.0, 150.0]).unwrap();
        assert_eq!(held.rows(&part(0), 150.0), 45);
        // Beside it, and under something to click.
        assert_eq!(HeldBar::press(&part(0), [298.0, 55.0]), None);
        let mut covered = part(0);
        covered.push(Part { rect: [0, 0, 400, 400], look: None, hit: Some(1), tip: None });
        assert_eq!(HeldBar::press(&covered, [304.0, 55.0]), None);
        assert_eq!(ScrollBar::new([50, 200], [0, 10, 10], 16), None);
    }

    #[test]
    fn off_the_vigrid_skin_the_windows_keep_caravans_colours() {
        assert_eq!(shade_for(SECTION_TITLE, true), SECTION_TITLE);
        assert_eq!(shade_for(SECTION_TITLE, false), 0x3B67C4);
        assert_eq!(shade_for(TEXT, false), 0x2E3546);
        assert_eq!(shade_for(ACCENT, false), 0x3F6DCC);
        // Colours Vigrid didn't change stay.
        assert_eq!(shade_for(PANEL, false), PANEL);
        assert_eq!(shade_for(OK, false), OK);
        // Every role has its own value, so each finds its own Caravan colour.
        for (i, (new, _)) in CARAVAN.iter().enumerate() {
            assert!(CARAVAN[i + 1..].iter().all(|(other, _)| other != new), "{new:06X} twice");
        }
    }
}
