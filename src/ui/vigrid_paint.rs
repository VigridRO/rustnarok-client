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
pub const ACCENT: u32 = 0x0D1A2F;
pub const ACCENT_HIGH: u32 = 0x24395F;
pub const DISABLED: u32 = 0xA7B2C5;
pub const TAB_BOTTOM: u32 = 0xE4E9F1;
pub const LIST_HOVER: u32 = 0xFBF3E0;
pub const ROW_SEPARATOR: u32 = 0xDDE3EC;
pub const SECTION_TITLE: u32 = 0x0D1A2F;
pub const NO_ICON: u32 = 0xD5DCE7;
pub const WHITE: u32 = 0xFFFFFF;
/// The gold hairline along a Vigrid title bar's top, as the skin's title bars (`examples/vigrid_skin.rs`).
pub const HAIRLINE: u32 = 0xD7A957;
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
}

impl<'a, H: Copy> Parts<'a, H> {
    pub fn new(font: &'a Font, pointer: [f32; 2]) -> Self {
        Self { parts: Vec::new(), font, pointer }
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

    /// A scroll bar `bar` wide at `[x, y, h]`: `shown` of `total` from `top`.
    #[allow(clippy::too_many_arguments)]
    pub fn scroll_bar(&mut self, x: i32, y: i32, bar: i32, h: i32, top: usize, shown: usize, total: usize) {
        if total <= shown || total == 0 {
            return;
        }
        self.fill(x, y, bar, h, STRIP);
        let thumb = ((h as f32 * shown as f32 / total as f32) as i32).max(12).min(h);
        let room = (h - thumb).max(0);
        let max_top = total - shown;
        let at = (room as f32 * top.min(max_top) as f32 / max_top.max(1) as f32) as i32;
        self.fill(x + 2, y + at, bar - 4, thumb, BORDER);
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
    palette.iter().map(|&rgb| (rgb, gpu.solid([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]))).collect()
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
    if let Some(bar) = colors.get(&SECTION_TITLE) {
        layer.sprites.push((bar, [x0, y0], [width, TITLE_HEIGHT]));
    }
    if let Some(line) = colors.get(&HAIRLINE) {
        layer.sprites.push((line, [x0, y0], [width, 1.0]));
    }
    let mut title_x = 6.0;
    if let Some(badge) = badge {
        let side = TITLE_HEIGHT - 3.0;
        layer.sprites.push((badge, [x0 + 4.0, y0 + 1.5], [side, side]));
        title_x += side + 2.0;
    }
    layer.bold.push(layer.texts.len());
    // Light gold over the navy bar, as the skin's titles (`window::Look::VIGRID`).
    layer.texts.push((title.to_owned(), [x0 + title_x, y0 + 3.0], crate::window::Look::VIGRID.title));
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
    mut above: impl FnMut(&mut Layer<'a>),
) {
    let rgb = |value: u32| [(value >> 16) as u8, (value >> 8) as u8, value as u8];
    for part in parts {
        let [x, y, w, h] = part.rect.map(|value| value as f32);
        let at = [origin[0] + x, origin[1] + y];
        let texture = match part.look {
            Some(Look::Fill(color)) => {
                debug_assert!(colors.contains_key(&color), "{color:06X} isn't in the palette");
                colors.get(&color)
            }
            Some(Look::Text(text, color)) => {
                layer.texts.push((text, at, rgb(color)));
                None
            }
            Some(Look::Bold(text, color)) => {
                layer.bold.push(layer.texts.len());
                layer.texts.push((text, at, rgb(color)));
                None
            }
            Some(Look::Icon(item)) => items
                .get(&item)
                .map(|info| inventory::icon_path(info, true))
                .and_then(|path| icons.get(&path))
                .and_then(Option::as_ref)
                .or_else(|| colors.get(&NO_ICON)),
            Some(Look::Image(path)) => icons.get(&path).and_then(Option::as_ref).or_else(|| colors.get(&NO_ICON)),
            Some(Look::Above) => {
                above(layer);
                None
            }
            None => None,
        };
        if let Some(texture) = texture {
            layer.sprites.push((texture, at, [w, h]));
        }
    }
}
