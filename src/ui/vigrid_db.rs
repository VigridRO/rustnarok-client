//! Vigrid's Database window: five search tabs with filters and paging on the left, the open entry's page on the right
//! (breadcrumbs, head, sections with links, Warp and Hunt buttons). Caravan's `UIVigridDbWnd`, `VigridDbList` and
//! `VigridDbPage`; every rule (requests, paging, rows, wording) is the core's (`crate::vigrid::db_*`), and this file
//! only lays it out and draws it.
//!
//! Opened by the Quick bar's Database button and the server's `[vgauto] db open` push (`@db`). The window is one list
//! of parts (`Window::parts`): each a fill, a text or an icon, maybe a click target, so drawing, clicks and the test
//! driver's targets agree.
//!
//! ponytail: the game has one 12 px font, so Caravan's 14, 16, 19 and 34 px texts are all 12 px (bold where Caravan's
//! are); its gradients and rounded corners are flat fills; the scroll bars show where the list is but don't drag
//! (the wheel scrolls); the search box has no caret movement or selection (typing and Backspace only).

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Instant;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::render::{Gpu, Texture};
use crate::vigrid::Bridge;
use crate::vigrid::db_client::{Client, Io, Support, TABS};
use crate::vigrid::db_layout::{self, LEFT_WIDTH};
use crate::vigrid::db_model::{self, field};
use crate::vigrid::db_page_view::{self, RowKind, STATS_CELL, STATS_GAP, ViewRow};
use crate::vigrid::text_wrap::{fit_px, wrap_px};
use crate::window::{Chrome, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, inventory};

pub const WIDTH: f32 = 760.0;
pub const HEIGHT: f32 = 480.0;
const TITLE: &str = "Vigrid Database";

// The DLL's layout (ui_db.cpp), in its px, under the client's title bar.
const CONTENT_X: i32 = 12;
const CONTENT_W: i32 = WIDTH as i32 - 2 * CONTENT_X;
const CONTENT_TOP: i32 = TITLE_HEIGHT as i32 + 10;
const TABS_X: i32 = CONTENT_X + 2;
const TAB_H: i32 = 28;
const TAB_PAD_X: i32 = 28;
const TAB_GAP: i32 = 4;
const BODY_Y: i32 = CONTENT_TOP + TAB_H;
const BODY_BOTTOM: i32 = HEIGHT as i32 - 10;
const PAD: i32 = 10;
const INNER_X: i32 = CONTENT_X + PAD;
const INNER_TOP: i32 = BODY_Y + PAD;
const INNER_BOTTOM: i32 = BODY_BOTTOM - PAD;
const RIGHT_X: i32 = INNER_X + LEFT_WIDTH + PAD;
const RIGHT_W: i32 = CONTENT_X + CONTENT_W - PAD - RIGHT_X;
const LEFT_SPACING: i32 = 6;
const SEARCH_H: i32 = 26;
const CHIPS_Y: i32 = INNER_TOP + SEARCH_H + LEFT_SPACING;
const LIST_ROW: i32 = 36;
const FOOTER_H: i32 = 30;
const BAR: i32 = 10;
const SMALL_H: i32 = 14;
const SPACING: i32 = 8;
const STATE_Y: i32 = INNER_TOP + SMALL_H + SPACING;
const HINT_Y: i32 = INNER_TOP + 30 + SPACING;
const PICTURE: i32 = 64;
const HEAD_X: i32 = RIGHT_X + PICTURE + 10;
const TITLE_Y: i32 = STATE_Y + 6 + 5;
const BADGES_Y: i32 = TITLE_Y + 21 + 5;
const BADGE_H: i32 = SMALL_H + 4;
const PAGE_TOP: i32 = STATE_Y + PICTURE + 5;
const PAGE_H: i32 = INNER_BOTTOM - PAGE_TOP;
/// The page's rows: the right pane less its scroll bar.
const PAGE_W: i32 = RIGHT_W - BAR - 6;
const CRUMB_LINK_W: i32 = 160;
const CRUMB_CURRENT_W: i32 = 220;
const CRUMB_GAP: i32 = 4;
const ACT_H: i32 = 20;
const ACT_PAD_X: i32 = 8;
const SEARCH_MAX: usize = 64;

// The DLL's palette (Caravan's vg_style.hpp).
const WINDOW_BG: u32 = 0xE8EFF9;
const PANEL: u32 = 0xFFFFFF;
const STRIP: u32 = 0xEEF2F9;
const BORDER: u32 = 0xBFCBE3;
const TEXT: u32 = 0x2E3546;
const HINT: u32 = 0x7D8699;
const DANGER: u32 = 0xC0504D;
const OK: u32 = 0x2E9D57;
const GOLD: u32 = 0xB07A10;
const ACCENT: u32 = 0x3F6DCC;
const ACCENT_HIGH: u32 = 0x5A86DE;
const DISABLED: u32 = 0xA9BBE3;
const TAB_BOTTOM: u32 = 0xDDE6F6;
const LIST_SELECTED: u32 = 0xDDE6F6;
const LIST_HOVER: u32 = 0xF3F6FB;
const DESC_BOX: u32 = 0xFFFDF3;
const DESC_BORDER: u32 = 0xF1E4B8;
const ROW_SEPARATOR: u32 = 0xD9E2F2;
const SECTION_TITLE: u32 = 0x3B67C4;
const BLUE: u32 = 0x6D8FD6;
const ORANGE: u32 = 0xD9822B;
const HELL: u32 = 0x7A1F1F;
const NO_ICON: u32 = 0xCFD8EA;
const WHITE: u32 = 0xFFFFFF;
const PALETTE: [u32; 25] = [
    WINDOW_BG,
    PANEL,
    STRIP,
    BORDER,
    TEXT,
    HINT,
    DANGER,
    OK,
    GOLD,
    ACCENT,
    ACCENT_HIGH,
    DISABLED,
    TAB_BOTTOM,
    LIST_HOVER,
    DESC_BOX,
    DESC_BORDER,
    ROW_SEPARATOR,
    SECTION_TITLE,
    BLUE,
    ORANGE,
    HELL,
    NO_ICON,
    0x9AA3B5,
    0xA9BFEA,
    0x000000,
];

const EMPTY_HINT: &str = "Pick an entry on the left. Every underlined name is a link: click it to open that entry.";
const MORE_MARK: &str = "... ›";
const SEPARATOR: &str = "›";
const BACK: &str = "← back";

/// Milliseconds on the game's clock (`control::now`, which a driven client may pause).
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let now = crate::control::now();
    now.saturating_duration_since(*START.get_or_init(|| now)).as_millis() as u64
}

/// The bridge as the Database client talks to it.
pub struct BridgeIo<'a>(pub Option<&'a Bridge>);

impl Io for BridgeIo<'_> {
    fn send(&mut self, text: &str) -> Option<u16> {
        self.0?.send(text)
    }

    fn now(&self) -> u64 {
        now_ms()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    Search,
    Chip(usize),
    /// A hit in the list, by its index in the tab's rows.
    Row(usize),
    More,
    RetrySearch,
    Crumb(usize),
    Back,
    RetryPage,
    /// A page row's link, its place link, or one of its buttons, by the row's index.
    Link(usize),
    Place(usize),
    Act(usize, usize),
    Window,
}

impl Hit {
    /// Its name among the test driver's targets.
    fn name(self) -> Option<String> {
        Some(match self {
            Self::Title(TitleHit::Close) => "vigrid_db_close".into(),
            Self::Tab(i) => format!("vigrid_db_tab_{i}"),
            Self::Search => "vigrid_db_search".into(),
            Self::Chip(i) => format!("vigrid_db_filter_{i}"),
            Self::Row(i) => format!("vigrid_db_row_{i}"),
            Self::More => "vigrid_db_more".into(),
            Self::RetrySearch => "vigrid_db_retry_search".into(),
            Self::Crumb(i) => format!("vigrid_db_crumb_{i}"),
            Self::Back => "vigrid_db_back".into(),
            Self::RetryPage => "vigrid_db_retry_page".into(),
            Self::Link(i) => format!("vigrid_db_link_{i}"),
            Self::Place(i) => format!("vigrid_db_place_{i}"),
            Self::Act(i, act) => format!("vigrid_db_act_{i}_{act}"),
            Self::Title(_) | Self::Window => return None,
        })
    }
}

#[derive(Debug, Clone)]
enum Look {
    Fill(u32),
    Text(String, u32),
    Bold(String, u32),
    /// An item's icon (a grey square when it has none).
    Icon(u32),
}

/// One piece of the window: what it draws, where (window px), and what a click there does.
#[derive(Debug, Clone)]
struct Part {
    rect: [i32; 4],
    look: Option<Look>,
    hit: Option<Hit>,
    tip: Option<String>,
}

fn inside([x, y, w, h]: [i32; 4], [px, py]: [f32; 2]) -> bool {
    px >= x as f32 && px < (x + w) as f32 && py >= y as f32 && py < (y + h) as f32
}

/// The parts as they're laid out, with the font to measure and the pointer (window px) for hover looks.
struct Parts<'a> {
    parts: Vec<Part>,
    font: &'a Font,
    pointer: [f32; 2],
}

impl Parts<'_> {
    fn width(&self, text: &str) -> i32 {
        self.font.width(text).ceil() as i32
    }

    fn fit(&self, text: &str, width: i32) -> String {
        fit_px(text, width, &|piece| self.width(piece))
    }

    fn hovered(&self, rect: [i32; 4]) -> bool {
        inside(rect, self.pointer)
    }

    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        if w > 0 && h > 0 {
            self.parts.push(Part { rect: [x, y, w, h], look: Some(Look::Fill(rgb)), hit: None, tip: None });
        }
    }

    fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.fill(x, y, w, 1, rgb);
        self.fill(x, y + h - 1, w, 1, rgb);
        self.fill(x, y, 1, h, rgb);
        self.fill(x + w - 1, y, 1, h, rgb);
    }

    /// Text with its top left at (x, y); its width.
    fn text(&mut self, x: i32, y: i32, text: &str, rgb: u32) -> i32 {
        let w = self.width(text);
        if !text.is_empty() {
            self.parts.push(Part { rect: [x, y, w, SMALL_H], look: Some(Look::Text(text.into(), rgb)), hit: None, tip: None });
        }
        w
    }

    fn bold(&mut self, x: i32, y: i32, text: &str, rgb: u32) -> i32 {
        let w = self.font.bold_width(text).ceil() as i32;
        if !text.is_empty() {
            self.parts.push(Part { rect: [x, y, w, SMALL_H], look: Some(Look::Bold(text.into(), rgb)), hit: None, tip: None });
        }
        w
    }

    fn icon(&mut self, x: i32, y: i32, size: i32, item: u32) {
        self.parts.push(Part { rect: [x, y, size, size], look: Some(Look::Icon(item)), hit: None, tip: None });
    }

    fn hit(&mut self, rect: [i32; 4], hit: Hit, tip: Option<String>) {
        self.parts.push(Part { rect, look: None, hit: Some(hit), tip });
    }

    /// An underlined link in the accent colour, cut to `width`; its width. A cut one tells its whole text on hover.
    fn link(&mut self, x: i32, y: i32, text: &str, width: i32, hit: Hit) -> i32 {
        let shown = self.fit(text, width);
        let rect = [x, y, self.width(&shown).max(1), SMALL_H + 2];
        let rgb = if self.hovered(rect) { ACCENT_HIGH } else { ACCENT };
        let w = self.text(x, y, &shown, rgb);
        self.fill(x, y + SMALL_H, w, 1, rgb);
        self.hit(rect, hit, (shown != text).then(|| text.to_owned()));
        w
    }

    /// A filled button with its label centred; `on` false draws it switched off.
    fn button(&mut self, rect: [i32; 4], label: &str, on: bool, hit: Option<Hit>, tip: Option<String>) {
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

    /// A scroll bar's track and thumb at the right of `[x, y, h]`: `shown` of `total` from `top`.
    fn scroll_bar(&mut self, x: i32, y: i32, h: i32, top: usize, shown: usize, total: usize) {
        if total <= shown || total == 0 {
            return;
        }
        self.fill(x, y, BAR, h, STRIP);
        let thumb = ((h as f32 * shown as f32 / total as f32) as i32).max(12).min(h);
        let room = (h - thumb).max(0);
        let max_top = total - shown;
        let at = (room as f32 * top.min(max_top) as f32 / max_top.max(1) as f32) as i32;
        self.fill(x + 2, y + at, BAR - 4, thumb, BORDER);
    }
}

/// Item and Equipment hits show icons; others the name only.
fn list_icons(tab: usize) -> bool {
    TABS[tab].icons
}

/// "A" for a name, "?" when it has no letter or digit.
fn first_letter(name: &str) -> String {
    name.chars().find(|character| character.is_alphanumeric()).map_or("?".into(), |character| character.to_uppercase().collect())
}

pub struct Window {
    pub frame: Frame,
    /// The server side: searches, pages, history, actions.
    pub client: Client,
    /// The search box has the keys.
    pub typing: bool,
    /// The hit list's first row shown, and the list it belongs to (tab, filter, text).
    list_top: i32,
    list_key: String,
    /// The open page's rows, and the client revision they were made for.
    rows: Vec<ViewRow>,
    rows_revision: u64,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            frame: Frame::new([120.0, 90.0], WIDTH),
            client: Client::default(),
            typing: false,
            list_top: 0,
            list_key: String::new(),
            rows: Vec::new(),
            rows_revision: 0,
        }
    }
}

impl Window {
    pub fn open(&mut self) {
        self.frame.open = true;
        self.frame.minimized = false;
    }

    pub fn covers(&self, cursor: [f32; 2]) -> bool {
        self.frame.local(cursor, HEIGHT).is_some()
    }

    pub fn close(&mut self) {
        self.frame.open = false;
        self.typing = false;
    }

    /// Every tick, after the client's: the page's rows again when what it shows changed, and the list back to its
    /// top for another list.
    pub fn refresh(&mut self, font: &Font, items: &HashMap<u32, ItemInfo>) {
        let tab = self.client.tab();
        let st = self.client.tab_state(tab);
        let key = format!("{tab}|{}|{}", st.filter, st.text);
        if key != self.list_key {
            self.list_key = key;
            self.list_top = 0;
        }
        if self.rows_revision == self.client.revision() {
            return;
        }
        self.rows_revision = self.client.revision();
        self.rows = match self.client.page() {
            Some(page) if page.kind != "none" => {
                let description = if page.kind == "item" {
                    items
                        .get(&(db_model::atoi(field(&page.head, 0)).max(0) as u32))
                        .map(|info| db_model::description_lines(info.description.split('\n')))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                // ponytail: one font size, so the regular and the small text measure alike.
                db_page_view::page_rows(page, &description, PAGE_W, &|text, _| font.width(text).ceil() as i32)
            }
            _ => Vec::new(),
        };
    }

    /// Typed into the search box (up to 64 characters): searched after the client's delay.
    pub fn type_text(&mut self, text: &str) {
        let mut typed = self.client.tab_state(self.client.tab()).text.clone();
        for character in text.chars().filter(|character| !character.is_control()) {
            if typed.chars().count() < SEARCH_MAX {
                typed.push(character);
            }
        }
        self.client.edit_text(&typed, now_ms());
    }

    pub fn backspace(&mut self) {
        let mut typed = self.client.tab_state(self.client.tab()).text.clone();
        typed.pop();
        self.client.edit_text(&typed, now_ms());
    }

    /// The left pane's chips: where each goes, and the list's top under them.
    fn chips(&self, font: &Font) -> (db_layout::ChipRows, i32) {
        let filters = TABS[self.client.tab()].filters;
        let widths: Vec<i32> = if filters.len() > 1 { filters.iter().map(|filter| font.width(filter.label).ceil() as i32).collect() } else { Vec::new() };
        let rows = db_layout::chip_rows(&widths, LEFT_WIDTH);
        let list_y = CHIPS_Y + if rows.height > 0 { rows.height + LEFT_SPACING } else { 0 };
        (rows, list_y)
    }

    /// The list's footer: the note (an error in red) or More, if any.
    fn footer(&self) -> (Option<(&str, bool)>, bool) {
        let st = self.client.tab_state(self.client.tab());
        let note = if !st.msg.is_empty() {
            Some((st.msg.as_str(), true))
        } else if st.searching {
            Some(("Searching...", false))
        } else if st.loaded && st.rows.is_empty() {
            Some(("Nothing found.", false))
        } else {
            None
        };
        (note, st.msg.is_empty() && st.more && !st.searching)
    }

    fn list_view(&self, font: &Font) -> (db_layout::ListView, i32) {
        let (_, list_y) = self.chips(font);
        let (note, more) = self.footer();
        let footer_h = if note.is_some() || more { FOOTER_H } else { 0 };
        let count = self.client.tab_state(self.client.tab()).rows.len() as i32;
        (db_layout::list_view(count, LIST_ROW, footer_h, INNER_BOTTOM - list_y, self.list_top), list_y)
    }

    /// The wheel over the window: the list or the page under the pointer scrolls (a row, or three of the page's).
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32, font: &Font) {
        let Some(local) = self.frame.local(cursor, HEIGHT) else { return };
        if local[0] < (RIGHT_X - PAD / 2) as f32 {
            let (view, _) = self.list_view(font);
            self.list_top = (view.top + rows).clamp(0, view.max_top);
        } else if !self.rows.is_empty() {
            let max = db_page_view::scroll_max(&self.rows, PAGE_H) as i32;
            let top = (self.client.page_top() as i32 + rows * 3).clamp(0, max);
            self.client.set_page_top(top as usize);
        }
    }

    /// Every part, in window px, in drawing order.
    fn parts(&self, font: &Font, now: u64, pointer: [f32; 2]) -> Vec<Part> {
        let mut p = Parts { parts: Vec::new(), font, pointer };
        // The window's own background under the client's title bar.
        p.fill(0, TITLE_HEIGHT as i32, WIDTH as i32, HEIGHT as i32 - TITLE_HEIGHT as i32, WINDOW_BG);
        p.outline(0, TITLE_HEIGHT as i32 - 1, WIDTH as i32, HEIGHT as i32 - TITLE_HEIGHT as i32 + 1, BORDER);
        if self.client.support() == Support::No {
            p.text(CONTENT_X, CONTENT_TOP + 20, "This server has no Database yet.", TEXT);
            return p.parts;
        }
        // The body: white with the border, the tabs on its top edge.
        p.fill(CONTENT_X, BODY_Y, CONTENT_W, BODY_BOTTOM - BODY_Y, PANEL);
        p.outline(CONTENT_X, BODY_Y, CONTENT_W, BODY_BOTTOM - BODY_Y, BORDER);
        self.tabs(&mut p);
        self.left(&mut p);
        self.right(&mut p, now);
        p.parts
    }

    fn tabs(&self, p: &mut Parts) {
        let mut x = TABS_X;
        for (i, tab) in TABS.iter().enumerate() {
            let w = p.font.bold_width(tab.label).ceil() as i32 + TAB_PAD_X;
            let rect = [x, CONTENT_TOP, w, TAB_H + 1];
            if i == self.client.tab() {
                // The selected tab opens into the body.
                p.fill(x, CONTENT_TOP, w, TAB_H + 1, PANEL);
                p.fill(x, CONTENT_TOP, w, 3, ACCENT);
                p.fill(x, CONTENT_TOP, 1, TAB_H, BORDER);
                p.fill(x + w - 1, CONTENT_TOP, 1, TAB_H, BORDER);
                p.bold(x + TAB_PAD_X / 2, CONTENT_TOP + 9, tab.label, TEXT);
            } else {
                let fill = if p.hovered(rect) { LIST_HOVER } else { TAB_BOTTOM };
                p.fill(x, CONTENT_TOP + 3, w, TAB_H - 3, fill);
                p.outline(x, CONTENT_TOP + 3, w, TAB_H - 3, BORDER);
                p.bold(x + TAB_PAD_X / 2, CONTENT_TOP + 10, tab.label, HINT);
                p.hit(rect, Hit::Tab(i), None);
            }
            x += w + TAB_GAP;
        }
    }

    fn left(&self, p: &mut Parts) {
        let tab = self.client.tab();
        let def = &TABS[tab];
        let st = self.client.tab_state(tab);
        // The search box, with its placeholder while empty and a caret while typing.
        let search = [INNER_X, INNER_TOP, LEFT_WIDTH, SEARCH_H];
        p.fill(INNER_X, INNER_TOP, LEFT_WIDTH, SEARCH_H, STRIP);
        p.outline(INNER_X, INNER_TOP, LEFT_WIDTH, SEARCH_H, if self.typing { ACCENT } else { BORDER });
        let text_y = INNER_TOP + (SEARCH_H - SMALL_H) / 2 + 1;
        if st.text.is_empty() && !self.typing {
            p.text(INNER_X + 10, text_y, def.placeholder, HINT);
        } else {
            // The end of a long text stays in view.
            let room = LEFT_WIDTH - 22;
            let mut shown = st.text.as_str();
            while p.width(shown) > room {
                shown = &shown[shown.char_indices().nth(1).map_or(shown.len(), |(at, _)| at)..];
            }
            let w = p.text(INNER_X + 10, text_y, shown, TEXT);
            if self.typing {
                p.fill(INNER_X + 11 + w, text_y - 1, 1, SMALL_H + 1, TEXT);
            }
        }
        p.hit(search, Hit::Search, None);

        let (chips, list_y) = self.chips(p.font);
        for (i, (place, filter)) in chips.chips.iter().zip(def.filters).enumerate() {
            let rect = [INNER_X + place.x, CHIPS_Y + place.y, place.w, db_layout::CHIP_H];
            let on = i == st.filter;
            let fill = if on {
                ACCENT
            } else if p.hovered(rect) {
                TAB_BOTTOM
            } else {
                STRIP
            };
            p.fill(rect[0], rect[1], rect[2], rect[3], fill);
            if !on {
                p.outline(rect[0], rect[1], rect[2], rect[3], BORDER);
            }
            p.text(rect[0] + db_layout::CHIP_PAD_X / 2, rect[1] + 4, filter.label, if on { WHITE } else { TEXT });
            if !on {
                p.hit(rect, Hit::Chip(i), None);
            }
        }

        let (view, _) = self.list_view(p.font);
        let icons = list_icons(tab);
        let open = self.client.nav().current();
        let scrolls = view.max_top > 0;
        let row_w = LEFT_WIDTH - if scrolls { BAR + 2 } else { 0 };
        for (shown, i) in (view.top..view.top + view.rows).enumerate() {
            let row = &st.rows[i as usize];
            let y = list_y + shown as i32 * LIST_ROW;
            let rect = [INNER_X, y, row_w, LIST_ROW];
            let selected = !self.client.nav().crumbs().is_empty() && open.0 == def.page_kind && open.1 == row.id;
            if selected {
                p.fill(INNER_X, y, row_w, LIST_ROW, LIST_SELECTED);
            } else if p.hovered(rect) {
                p.fill(INNER_X, y, row_w, LIST_ROW, LIST_HOVER);
            }
            p.fill(INNER_X, y + LIST_ROW - 1, row_w, 1, ROW_SEPARATOR);
            let mut x = INNER_X + 8;
            if icons {
                p.icon(INNER_X + 7, y + 6, 24, db_model::atoi(&row.id).max(0) as u32);
                x = INNER_X + 7 + 24 + 7;
            }
            let room = INNER_X + row_w - 4 - x;
            let name = p.fit(&row.name, room);
            p.text(x, y + 4, &name, TEXT);
            let sub = p.fit(&row.sub, room);
            p.text(x, y + 19, &sub, HINT);
            p.hit(rect, Hit::Row(i as usize), (name != row.name).then(|| row.name.clone()));
        }
        p.scroll_bar(INNER_X + LEFT_WIDTH - BAR, list_y, INNER_BOTTOM - list_y, view.top as usize, view.rows as usize, st.rows.len());
        if view.footer {
            let y = list_y + view.rows * LIST_ROW + 4;
            let (note, more) = self.footer();
            if let Some((note, error)) = note {
                let lines = wrap_px(note, LEFT_WIDTH - 8, &|piece| p.width(piece));
                let last = lines.last().map_or(0, |line| p.width(line));
                for (n, line) in lines.iter().enumerate() {
                    p.text(INNER_X + 4, y + 2 + n as i32 * SMALL_H, line, if error { DANGER } else { HINT });
                }
                if error {
                    let retry_y = y + 2 + (lines.len() as i32 - 1).max(0) * SMALL_H;
                    let x = INNER_X + 4 + last + SPACING;
                    let (x, retry_y) = if x + p.width("Try again") <= INNER_X + LEFT_WIDTH { (x, retry_y) } else { (INNER_X + 4, retry_y + SMALL_H + 2) };
                    p.link(x, retry_y, "Try again", LEFT_WIDTH, Hit::RetrySearch);
                }
            } else if more {
                let w = p.width("More") + 2 * 20;
                p.button([INNER_X + (LEFT_WIDTH - w) / 2, y, w, 22], "More", true, Some(Hit::More), None);
            }
        }
    }

    fn right(&self, p: &mut Parts, now: u64) {
        let client = &self.client;
        self.crumbs(p);
        let page = client.page();
        let head = page.filter(|page| page.kind != "none");
        if let Some(page) = head {
            self.head(p, page);
            self.page(p, now);
            return;
        }
        // Before any entry, loading, an error, or an entry the server doesn't have.
        let (text, rgb, y, retry) = if client.nav().crumbs().is_empty() {
            (EMPTY_HINT, HINT, HINT_Y, false)
        } else if client.page_loading() {
            ("Loading...", HINT, STATE_Y, false)
        } else if !client.page_msg().is_empty() {
            (client.page_msg(), DANGER, STATE_Y, true)
        } else if page.is_some() {
            ("This entry is not in the database.", HINT, STATE_Y + 15, false)
        } else {
            return;
        };
        let lines = wrap_px(text, RIGHT_W, &|piece| p.width(piece));
        for (n, line) in lines.iter().enumerate() {
            p.text(RIGHT_X, y + n as i32 * SMALL_H, line, rgb);
        }
        if retry {
            let last_y = y + (lines.len() as i32 - 1).max(0) * SMALL_H;
            let x = RIGHT_X + lines.last().map_or(0, |line| p.width(line)) + SPACING;
            let (x, y) = if x + p.width("Try again") <= RIGHT_X + RIGHT_W { (x, last_y) } else { (RIGHT_X, last_y + SMALL_H + SPACING) };
            p.link(x, y, "Try again", RIGHT_W, Hit::RetryPage);
        }
    }

    /// Up to four crumbs, the oldest folded into "... ›" until the row ends 12 px before "← back".
    fn crumbs(&self, p: &mut Parts) {
        let client = &self.client;
        let crumbs = client.nav().crumbs();
        let count = crumbs.len();
        if count == 0 {
            return;
        }
        let sep_w = p.width(SEPARATOR);
        let more_w = p.width(MORE_MARK) + CRUMB_GAP;
        let after_link = CRUMB_GAP + sep_w + CRUMB_GAP;
        let widths: Vec<i32> = crumbs[..count - 1].iter().map(|entry| p.width(&p.fit(&client.name_of(entry), CRUMB_LINK_W))).collect();
        let current = p.fit(&client.name_of(&crumbs[count - 1]), CRUMB_CURRENT_W);
        let current_w = p.width(&current);
        let back_w = p.width(BACK);
        let back_x = RIGHT_X + RIGHT_W - back_w - CRUMB_GAP;
        let room = if count > 1 { back_x - 12 - RIGHT_X } else { RIGHT_W };
        let first = db_layout::crumb_first(&widths, current_w, room, more_w, after_link);
        let mut x = RIGHT_X;
        if first > 0 {
            p.text(x, INNER_TOP, MORE_MARK, HINT);
            x += more_w;
        }
        for (i, entry) in crumbs.iter().enumerate().take(count - 1).skip(first) {
            x += p.link(x, INNER_TOP, &client.name_of(entry), CRUMB_LINK_W, Hit::Crumb(i)) + CRUMB_GAP;
            x += p.text(x, INNER_TOP, SEPARATOR, HINT) + CRUMB_GAP;
        }
        p.text(x, INNER_TOP, &current, HINT);
        if count > 1 {
            p.link(back_x, INNER_TOP, BACK, back_w, Hit::Back);
        }
    }

    /// The page's head: the picture, the title with its #id, and the badges.
    fn head(&self, p: &mut Parts, page: &db_model::Page) {
        let h = &page.head;
        let map = page.kind == "map";
        let name = field(h, if map { 0 } else { 1 });
        let mut title = name.to_owned();
        let mut badges: Vec<(String, u32)> = Vec::new();
        let mut item = 0;
        match page.kind.as_str() {
            "item" => {
                item = db_model::atoi(field(h, 0)).max(0) as u32;
                let slots = db_model::atoi(field(h, 3));
                if slots > 0 {
                    title += &format!(" [{slots}]");
                }
                if !field(h, 2).is_empty() {
                    badges.push((field(h, 2).into(), BLUE));
                }
                match field(h, 9) {
                    "1" => badges.push(("You can equip".into(), OK)),
                    "0" => badges.push(("Not for your job".into(), DANGER)),
                    _ => {}
                }
            }
            "mob" => {
                match field(h, 11) {
                    "mvp" => badges.push(("MVP".into(), DANGER)),
                    "boss" => badges.push(("Boss".into(), ORANGE)),
                    _ => {}
                }
                if page.lines.iter().any(|(tag, _)| tag == "hell") {
                    badges.push(("Hell".into(), HELL));
                }
                for (i, rgb) in [(8, HINT), (9, TEXT), (10, BLUE)] {
                    if !field(h, i).is_empty() {
                        badges.push((field(h, i).into(), rgb));
                    }
                }
            }
            "npc" => {
                let shop = field(h, 6) == "shop";
                badges.push((if shop { "Shop" } else { "NPC" }.into(), if shop { ACCENT } else { HINT }));
            }
            _ => badges.push(("Map".into(), BLUE)),
        }
        // The picture: the item's icon at 48 px, or the name's first letter.
        p.fill(RIGHT_X, STATE_Y, PICTURE, PICTURE / 2, 0xA9BFEA);
        p.fill(RIGHT_X, STATE_Y + PICTURE / 2, PICTURE, PICTURE / 2, BLUE);
        if item > 0 {
            p.icon(RIGHT_X + 8, STATE_Y + 8, 48, item);
        } else {
            let letter = first_letter(name);
            let w = p.font.bold_width(&letter).ceil() as i32;
            p.bold(RIGHT_X + (PICTURE - w) / 2, STATE_Y + (PICTURE - SMALL_H) / 2, &letter, WHITE);
        }
        let tag = if map { String::new() } else { format!("#{}", field(h, 0)) };
        let tag_w = if tag.is_empty() { 0 } else { p.width(&tag) + 6 };
        let room = RIGHT_X + RIGHT_W - HEAD_X - tag_w;
        let shown = fit_px(&title, room.max(10), &|piece| p.font.bold_width(piece).ceil() as i32);
        let w = p.bold(HEAD_X, TITLE_Y, &shown, TEXT);
        p.text(HEAD_X + w + 6, TITLE_Y, &tag, HINT);
        let mut x = HEAD_X;
        for (text, rgb) in badges.iter().take(6) {
            let w = p.width(text) + 12;
            p.fill(x, BADGES_Y, w, BADGE_H, *rgb);
            p.text(x + 6, BADGES_Y + 3, text, WHITE);
            x += w + 4;
        }
    }

    /// The page's rows from its scroll, as many as fit, and its scroll bar.
    fn page(&self, p: &mut Parts, now: u64) {
        let rows = &self.rows;
        let top = self.client.page_top().min(rows.len().saturating_sub(1));
        let fit = db_page_view::rows_fit(rows, top, PAGE_H);
        // Which rows are inside the description box.
        let mut in_box = vec![false; rows.len()];
        let mut open = false;
        for (i, row) in rows.iter().enumerate() {
            open |= row.kind == RowKind::DescTop;
            in_box[i] = open;
            open &= row.kind != RowKind::DescEnd;
        }
        let mut y = PAGE_TOP;
        for i in top..top + fit {
            let row = &rows[i];
            let h = db_page_view::row_height(row);
            let x = RIGHT_X;
            let w = PAGE_W;
            if in_box[i] {
                // This row's slice of the box; DescEnd's last 5 px are the spacing under it.
                let box_h = if row.kind == RowKind::DescEnd { h - 5 } else { h };
                p.fill(x, y, w, box_h, DESC_BOX);
                p.fill(x, y, 1, box_h, DESC_BORDER);
                p.fill(x + w - 1, y, 1, box_h, DESC_BORDER);
                match row.kind {
                    RowKind::DescTop => p.fill(x, y, w, 1, DESC_BORDER),
                    RowKind::DescEnd => p.fill(x, y + box_h - 1, w, 1, DESC_BORDER),
                    RowKind::DescRule => p.fill(x + db_page_view::DESC_PAD_X, y + 3, w - 2 * db_page_view::DESC_PAD_X, 1, DESC_BORDER),
                    _ => {}
                }
            }
            match row.kind {
                RowKind::Title => {
                    p.bold(x, y + 6, &row.text, SECTION_TITLE);
                    p.fill(x, y + 23, w, 1, BORDER);
                }
                RowKind::Desc => {
                    p.text(x + db_page_view::DESC_PAD_X, y + 1, &row.text, TEXT);
                }
                RowKind::DescStats => {
                    p.text(x + db_page_view::DESC_PAD_X, y, &row.text, HINT);
                }
                RowKind::Text => {
                    p.text(x, y + 1, &row.text, TEXT);
                }
                RowKind::Note | RowKind::Footnote => {
                    p.text(x, y, &row.text, HINT);
                }
                RowKind::Mvp => {
                    p.text(x + 12, y, &row.text, GOLD);
                }
                RowKind::Entry => self.entry(p, i, row, y, now),
                RowKind::Stats => {
                    let cell_w = (w - 2 * STATS_GAP) / 3;
                    for (n, (label, value)) in row.stats.iter().enumerate().take(6) {
                        let cx = x + (n as i32 % 3) * (cell_w + STATS_GAP);
                        let cy = y + (n as i32 / 3) * (STATS_CELL + STATS_GAP);
                        p.fill(cx, cy, cell_w, STATS_CELL, STRIP);
                        let value = p.fit(value, cell_w - 12);
                        p.bold(cx + 6, cy + 5, &value, TEXT);
                        let label = p.fit(label, cell_w - 12);
                        p.text(cx + 6, cy + 22, &label, HINT);
                    }
                }
                RowKind::Gap | RowKind::DescRule | RowKind::DescTop | RowKind::DescEnd => {}
            }
            y += h;
        }
        let bar_x = RIGHT_X + RIGHT_W - BAR;
        let max = db_page_view::scroll_max(rows, PAGE_H);
        p.scroll_bar(bar_x, PAGE_TOP, PAGE_H, top, fit, fit + max);
    }

    /// An entry: [icon] link  info ... right [buttons] on line 1; sub, or a place link and its x,y, on line 2. An act's
    /// result note takes line 2's place (or the info's, on a one-line row).
    fn entry(&self, p: &mut Parts, i: usize, row: &ViewRow, y: i32, now: u64) {
        let client = &self.client;
        let two = row.two_lines();
        let x0 = RIGHT_X + if row.icon > 0 { 30 } else { 0 };
        if row.icon > 0 {
            let icon_y = if two { 7 } else { 0 };
            p.icon(RIGHT_X, y + icon_y, 24, row.icon);
        }
        let busy_label = |kind| if kind == db_page_view::ActKind::Hunt { "Adding..." } else { "Warping..." };
        let mut right = RIGHT_X + PAGE_W;
        for (n, act) in row.acts.iter().enumerate().take(2).rev() {
            let busy = client.act_busy(&act.key);
            let w = p.width(&act.label).max(p.width(busy_label(act.kind))) + 2 * ACT_PAD_X;
            right -= w;
            let on = act.enabled && !busy;
            let tip = (!act.tooltip.is_empty()).then(|| act.tooltip.clone());
            p.button([right, y, w, ACT_H], if busy { busy_label(act.kind) } else { &act.label }, on, on.then_some(Hit::Act(i, n)), tip);
            right -= 4;
        }
        let acts_left = right;
        let line1 = y + 4;
        if !row.right.is_empty() {
            let w = p.width(&row.right);
            p.text(acts_left - w, line1, &row.right, HINT);
            right -= w + 8;
        }
        let info_w = if row.info.is_empty() { 0 } else { p.width(&row.info) + 6 };
        let room = (right - x0).max(24);
        let link_w = p.link(x0, line1, &row.text, (room - info_w).max(room.min(90)), Hit::Link(i));
        let info_x = x0 + link_w + 6;
        let note = row.acts.iter().map(|act| client.act_note(&act.key, now)).find(|note| !note.text.is_empty());
        let note_rgb = |ok| if ok { OK } else { DANGER };
        match &note {
            Some(note) if !two => {
                let text = p.fit(&note.text, (acts_left - 4 - info_x).max(24));
                p.text(info_x, line1, &text, note_rgb(note.ok));
            }
            _ if !row.info.is_empty() && right - info_x > 12 => {
                let info = p.fit(&row.info, right - info_x);
                p.text(info_x, line1, &info, HINT);
            }
            _ => {}
        }
        let line2 = y + 22;
        match &note {
            Some(note) if two => {
                let text = p.fit(&note.text, RIGHT_X + PAGE_W - x0);
                p.text(x0, line2, &text, note_rgb(note.ok));
            }
            _ if !row.sub.is_empty() => {
                // "For you: 2.5%": the viewer's own, in the text colour.
                let sub = p.fit(&row.sub, RIGHT_X + PAGE_W - x0);
                p.text(x0, line2, &sub, TEXT);
            }
            _ if !row.place.kind.is_empty() => {
                let w = p.link(x0, line2, &row.place.name, CRUMB_LINK_W, Hit::Place(i));
                p.text(x0 + w + 4, line2, &row.place_info, HINT);
            }
            _ => {}
        }
    }

    pub fn hit(&self, cursor: [f32; 2], font: &Font) -> Option<Hit> {
        let local = self.frame.local(cursor, HEIGHT)?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(Hit::Title(hit));
        }
        if self.frame.minimized {
            return Some(Hit::Window);
        }
        let parts = self.parts(font, now_ms(), local);
        Some(parts.iter().rev().filter(|part| part.hit.is_some() && inside(part.rect, local)).find_map(|part| part.hit).unwrap_or(Hit::Window))
    }

    /// The hover text under the pointer, if any.
    pub fn tip_at(&self, cursor: [f32; 2], font: &Font) -> Option<String> {
        let local = self.frame.local(cursor, HEIGHT).filter(|_| !self.frame.minimized)?;
        self.parts(font, now_ms(), local).into_iter().rev().find(|part| part.tip.is_some() && inside(part.rect, local))?.tip
    }

    /// A click on `hit`.
    pub fn click(&mut self, hit: Hit, io: &mut dyn Io) {
        let client = &mut self.client;
        match hit {
            Hit::Title(TitleHit::Close) => self.close(),
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Tab(tab) => client.set_tab(tab),
            Hit::Search => self.typing = true,
            Hit::Chip(filter) => client.set_filter(filter, io),
            Hit::Row(index) => {
                let tab = client.tab();
                if let Some(row) = client.tab_state(tab).rows.get(index).cloned() {
                    client.go(TABS[tab].page_kind, &row.id, &row.name, io);
                }
            }
            Hit::More => client.more(io),
            Hit::RetrySearch => client.retry_search(io),
            Hit::Crumb(index) => client.crumb(index, io),
            Hit::Back => client.back(io),
            Hit::RetryPage => client.retry_page(io),
            Hit::Link(row) | Hit::Place(row) => {
                if let Some(row) = self.rows.get(row) {
                    let link = if matches!(hit, Hit::Link(_)) { &row.link } else { &row.place };
                    if !link.kind.is_empty() {
                        client.go(&link.kind, &link.id, &link.name, io);
                    }
                }
            }
            Hit::Act(row, act) => {
                if let Some(act) = self.rows.get(row).and_then(|row| row.acts.get(act)) {
                    client.act(act, io);
                }
            }
            Hit::Window => {}
        }
    }

    /// The item icons the window shows now, so they're loaded before it's drawn.
    pub fn shown_items(&self, font: &Font) -> Vec<u32> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let mut items = Vec::new();
        let tab = self.client.tab();
        if list_icons(tab) {
            let (view, _) = self.list_view(font);
            let rows = &self.client.tab_state(tab).rows;
            items.extend((view.top..view.top + view.rows).filter_map(|i| rows.get(i as usize)).map(|row| db_model::atoi(&row.id).max(0) as u32));
        }
        let top = self.client.page_top().min(self.rows.len().saturating_sub(1));
        let fit = db_page_view::rows_fit(&self.rows, top, PAGE_H);
        items.extend(self.rows.iter().skip(top).take(fit).map(|row| row.icon));
        if let Some(page) = self.client.page().filter(|page| page.kind == "item") {
            items.push(db_model::atoi(field(&page.head, 0)).max(0) as u32);
        }
        items.retain(|&id| id > 0);
        items
    }

    /// The click targets, for the test driver: (name, [x, y, width, height] on screen).
    pub fn targets(&self, font: &Font) -> Vec<(String, [f32; 4])> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let [x0, y0] = self.frame.position;
        let mut targets = vec![("vigrid_db_close".to_owned(), [x0 + self.frame.close_button()[0], y0 + self.frame.close_button()[1], 11.0, 11.0])];
        for part in self.parts(font, now_ms(), [-1.0; 2]) {
            if let Some(name) = part.hit.and_then(Hit::name) {
                let [x, y, w, h] = part.rect;
                targets.push((name, [x0 + x as f32, y0 + y as f32, w as f32, h as f32]));
            }
        }
        targets
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        pointer: [f32; 2],
    ) {
        if !self.frame.open {
            return;
        }
        // The Vigrid title bar: blue, the Database badge, the title in white bold; the game's minimize and close
        // buttons on it.
        // ponytail: Caravan's own rounded frame and close cross aren't drawn; the game's buttons stand in.
        let [x0, y0] = self.frame.position;
        if let Some(bar) = assets.colors.get(&SECTION_TITLE) {
            layer.sprites.push((bar, [x0, y0], [WIDTH, TITLE_HEIGHT]));
        }
        let mut title_x = 6.0;
        if let Some(badge) = &assets.badge {
            let side = TITLE_HEIGHT - 3.0;
            layer.sprites.push((badge, [x0 + 4.0, y0 + 1.5], [side, side]));
            title_x += side + 2.0;
        }
        layer.bold.push(layer.texts.len());
        layer.texts.push((TITLE.to_owned(), [x0 + title_x, y0 + 3.0], [255, 255, 255]));
        for (button, place) in [(1, self.frame.minimize_button()), (2, self.frame.close_button())] {
            let at = self.frame.at(place);
            let image = chrome.button(button, crate::contains(at, crate::window::BUTTON_SIZE, pointer));
            layer.sprites.push((image, at, image.size));
        }
        if self.frame.minimized {
            return;
        }
        let local = [pointer[0] - x0, pointer[1] - y0];
        for part in self.parts(font, now_ms(), local) {
            let [x, y, w, h] = part.rect.map(|value| value as f32);
            let at = [x0 + x, y0 + y];
            let rgb = |value: u32| [(value >> 16) as u8, (value >> 8) as u8, value as u8];
            match part.look {
                Some(Look::Fill(color)) => {
                    if let Some(texture) = assets.colors.get(&color) {
                        layer.sprites.push((texture, at, [w, h]));
                    }
                }
                Some(Look::Text(text, color)) => layer.texts.push((text, at, rgb(color))),
                Some(Look::Bold(text, color)) => {
                    layer.bold.push(layer.texts.len());
                    layer.texts.push((text, at, rgb(color)));
                }
                Some(Look::Icon(item)) => {
                    let icon = items.get(&item).map(|info| inventory::icon_path(info, true)).and_then(|path| icons.get(&path)).and_then(Option::as_ref);
                    match icon {
                        Some(texture) => layer.sprites.push((texture, at, [w, h])),
                        None => {
                            if let Some(texture) = assets.colors.get(&NO_ICON) {
                                layer.sprites.push((texture, at, [w, h]));
                            }
                        }
                    }
                }
                None => {}
            }
        }
    }
}

pub struct Assets {
    /// One texture per colour of the palette.
    colors: HashMap<u32, Texture>,
    /// The title bar's Database badge (`db_badge.png`), if the GRF has it.
    badge: Option<Texture>,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let colors = PALETTE.iter().map(|&rgb| (rgb, gpu.solid([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]))).collect();
        let badge = gpu.try_load_texture(grf, &format!("{UI}vigrid\\db_badge.png"), true).ok();
        Self { colors, badge }
    }
}

/// What the test driver's `state` says about the window.
pub fn state(window: &Window) -> serde_json::Value {
    let client = &window.client;
    let tab = client.tab();
    let st = client.tab_state(tab);
    serde_json::json!({
        "open": window.frame.open,
        "support": format!("{:?}", client.support()),
        "tab": TABS[tab].label,
        "filter": TABS[tab].filters[st.filter].label,
        "text": st.text,
        "typing": window.typing,
        "rows": st.rows.iter().map(|row| format!("{}|{}", row.id, row.name)).collect::<Vec<_>>(),
        "more": st.more,
        "searching": st.searching,
        "message": st.msg,
        "crumbs": client.nav().crumbs().iter().map(|entry| client.name_of(entry)).collect::<Vec<_>>(),
        "page": client.page().map(|page| page.kind.clone()),
        "page_rows": window.rows.len(),
        "page_top": client.page_top(),
        "loading": client.page_loading(),
        "page_message": client.page_msg(),
    })
}
