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
use crate::vigrid_paint::*;
use crate::window::{Chrome, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI};

pub const WIDTH: f32 = 760.0;
pub const HEIGHT: f32 = 480.0;
const GLASS_EXTRA_TOP: i32 = 22;
const GLASS_Y_OFF: i32 = 20;
const TITLE: &str = "Vigrid Database";

/// Window height for the active skin (adds room for `TechWindow`'s 36 px header under Glass).
pub fn window_height() -> f32 {
    if crate::window::glass() { HEIGHT + GLASS_EXTRA_TOP as f32 } else { HEIGHT }
}

fn y_off() -> i32 {
    if crate::window::glass() { GLASS_Y_OFF } else { 0 }
}

/// Right pane inner horizontal bounds (gives 12 px inner padding inside the Glass recessed pane `278..744`).
fn right_x() -> i32 {
    if crate::window::glass() { 290 } else { RIGHT_X }
}

fn right_w() -> i32 {
    if crate::window::glass() { 442 } else { RIGHT_W }
}

fn page_w() -> i32 {
    right_w() - BAR - 6
}

fn right_dy() -> i32 {
    y_off() + if crate::window::glass() { 8 } else { 0 }
}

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
const SPACING: i32 = 8;
const STATE_Y: i32 = INNER_TOP + SMALL_H + SPACING;
const HINT_Y: i32 = INNER_TOP + 30 + SPACING;
const PICTURE: i32 = 64;
const TITLE_Y: i32 = STATE_Y + 6 + 5;
const BADGES_Y: i32 = TITLE_Y + 21 + 5;
const BADGE_H: i32 = SMALL_H + 4;
const PAGE_TOP: i32 = STATE_Y + PICTURE + 5;
const PAGE_H: i32 = INNER_BOTTOM - PAGE_TOP;
const CRUMB_LINK_W: i32 = 160;
const CRUMB_CURRENT_W: i32 = 220;
const CRUMB_GAP: i32 = 4;
const ACT_H: i32 = 20;
const ACT_PAD_X: i32 = 8;
const SEARCH_MAX: usize = 64;

// Caravan's palette (vg_style.hpp) in Vigrid's colours.
const GOLD: u32 = 0x8A6222;
const LIST_SELECTED: u32 = 0xF7E9C6;
const DESC_BOX: u32 = 0xFBF7EC;
const DESC_BORDER: u32 = 0xE9D6A6;
const BLUE: u32 = 0x2B5797;
const ORANGE: u32 = 0xD9822B;
const HELL: u32 = 0x7A1F1F;
/// The Database's own colours, besides `vigrid_paint::SHARED`.
const OWN_COLORS: [u32; 10] = [GOLD, LIST_SELECTED, DESC_BOX, DESC_BORDER, BLUE, ORANGE, HELL, 0x9AA3B5, 0xB4C5E0, 0x000000];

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
        self.local_pos(cursor).is_some()
    }

    fn local_pos(&self, cursor: [f32; 2]) -> Option<[f32; 2]> {
        if crate::window::glass() {
            if !self.frame.open {
                return None;
            }
            let h = if self.frame.minimized { crate::glass::TECH_HEADER_H } else { window_height() };
            return crate::contains(self.frame.position, [WIDTH, h], cursor).then(|| [cursor[0] - self.frame.position[0], cursor[1] - self.frame.position[1]]);
        }
        self.frame.local(cursor, HEIGHT)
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
                db_page_view::page_rows(page, &description, page_w(), &|text, _| font.width(text).ceil() as i32)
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
        let Some(local) = self.local_pos(cursor).filter(|_| !self.frame.minimized) else { return };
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
    fn parts(&self, font: &Font, now: u64, pointer: [f32; 2]) -> Vec<Part<Hit>> {
        let is_glass = crate::window::glass();
        let dy = y_off();
        let mut p = Parts::new(font, pointer);
        // The window's own background under the client's title bar (`TechWindow` draws the frame under Glass).
        if !is_glass {
            p.fill(0, TITLE_HEIGHT as i32, WIDTH as i32, HEIGHT as i32 - TITLE_HEIGHT as i32, WINDOW_BG);
            p.outline(0, TITLE_HEIGHT as i32 - 1, WIDTH as i32, HEIGHT as i32 - TITLE_HEIGHT as i32 + 1, BORDER);
        }
        if self.client.support() == Support::No {
            p.text(CONTENT_X + 8, CONTENT_TOP + dy + 20, "This server has no Database yet.", TEXT);
            return p.parts;
        }
        if is_glass {
            // Dual recessed dark glass panes: left search/list (`x = 16..270`), right detail (`x = 278..744`).
            let pane_y = BODY_Y + dy + 6;
            let pane_h = BODY_BOTTOM + dy - pane_y + 2;
            p.glass_card([16, pane_y, 254, pane_h], false);
            p.glass_card([278, pane_y, 466, pane_h], false);
        } else {
            // The body: white with the border, the tabs on its top edge.
            p.fill(CONTENT_X, BODY_Y, CONTENT_W, BODY_BOTTOM - BODY_Y, PANEL);
            p.outline(CONTENT_X, BODY_Y, CONTENT_W, BODY_BOTTOM - BODY_Y, BORDER);
        }
        self.tabs(&mut p);
        self.left(&mut p);
        self.right(&mut p, now);
        p.parts
    }

    fn tabs(&self, p: &mut Parts<Hit>) {
        if crate::window::glass() {
            let tab_y = CONTENT_TOP + y_off() - 1;
            let tab_w = 140;
            let tab_gap = 7;
            for (i, tab) in TABS.iter().enumerate() {
                let x = 16 + i as i32 * (tab_w + tab_gap);
                let rect = [x, tab_y, tab_w, TAB_H];
                let selected = i == self.client.tab();
                let hovered = !selected && p.hovered(rect);
                p.glass_tab(rect, selected, hovered);
                if selected {
                    p.glass_cyan_pip([x + 6, tab_y + TAB_H / 2 - 1, 3, 3]);
                    p.glass_cyan_pip([x + tab_w - 9, tab_y + TAB_H / 2 - 1, 3, 3]);
                } else {
                    p.hit(rect, Hit::Tab(i), None);
                }
                let label = tab.label.to_uppercase();
                let icon_sz = 14;
                let gap = 6;
                let content_w = icon_sz + gap + p.bold_width(&label);
                let start_x = x + (tab_w - content_w) / 2;
                p.glass_db_tab_icon([start_x, tab_y + (TAB_H - icon_sz) / 2, icon_sz, icon_sz], i);
                p.bold(start_x + icon_sz + gap, tab_y + (TAB_H - SMALL_H) / 2 + 1, &label, if selected { WHITE } else { TEXT });
            }
            return;
        }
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

    fn left(&self, p: &mut Parts<Hit>) {
        let is_glass = crate::window::glass();
        let dy = y_off() + if is_glass { 4 } else { 0 };
        let tab = self.client.tab();
        let def = &TABS[tab];
        let st = self.client.tab_state(tab);
        let left_x = if is_glass { 24 } else { INNER_X };
        let left_w = if is_glass { 238 } else { LEFT_WIDTH };
        // The search box, with its placeholder while empty and a caret while typing.
        let search = [left_x, INNER_TOP + dy, left_w, SEARCH_H];
        if is_glass {
            p.glass_input(search, self.typing || p.hovered(search));
            p.glass_search_icon([left_x + 7, INNER_TOP + dy + 6, 14, 14]);
        } else {
            p.fill(left_x, INNER_TOP, left_w, SEARCH_H, STRIP);
            p.outline(left_x, INNER_TOP, left_w, SEARCH_H, if self.typing { ACCENT } else { BORDER });
        }
        let text_x = left_x + if is_glass { 25 } else { 10 };
        let text_y = INNER_TOP + dy + (SEARCH_H - SMALL_H) / 2 + 1;
        if st.text.is_empty() && !self.typing {
            p.text(text_x, text_y, def.placeholder, HINT);
        } else {
            // The end of a long text stays in view.
            let room = left_w - (text_x - left_x) - 10;
            let mut shown = st.text.as_str();
            while p.width(shown) > room {
                shown = &shown[shown.char_indices().nth(1).map_or(shown.len(), |(at, _)| at)..];
            }
            let w = p.text(text_x, text_y, shown, TEXT);
            if self.typing {
                p.fill(text_x + 1 + w, text_y - 1, 1, SMALL_H + 1, TEXT);
            }
        }
        p.hit(search, Hit::Search, None);

        let (chips, list_y_base) = self.chips(p.font);
        let list_y = list_y_base + dy;
        for (i, (place, filter)) in chips.chips.iter().zip(def.filters).enumerate() {
            let rect = [left_x + place.x, CHIPS_Y + dy + place.y, place.w, db_layout::CHIP_H];
            let on = i == st.filter;
            if is_glass {
                p.glass_button(rect, on, false, !on && p.hovered(rect), true);
            } else {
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
        let row_w = left_w - if scrolls { BAR + 2 } else { 0 };
        for (shown, i) in (view.top..view.top + view.rows).enumerate() {
            let row = &st.rows[i as usize];
            let y = list_y + shown as i32 * LIST_ROW;
            let rect = [left_x, y, row_w, LIST_ROW];
            let selected = !self.client.nav().crumbs().is_empty() && open.0 == def.page_kind && open.1 == row.id;
            if is_glass {
                let card = [left_x, y + 1, row_w, LIST_ROW - 3];
                if selected {
                    p.glass_card(card, true);
                } else if p.hovered(rect) {
                    p.glass_button(card, false, false, true, true);
                } else {
                    p.glass_card(card, false);
                }
            } else {
                if selected {
                    p.fill(left_x, y, row_w, LIST_ROW, LIST_SELECTED);
                } else if p.hovered(rect) {
                    p.fill(left_x, y, row_w, LIST_ROW, LIST_HOVER);
                }
                p.fill(left_x, y + LIST_ROW - 1, row_w, 1, ROW_SEPARATOR);
            }
            let mut x = left_x + 8;
            if icons {
                p.icon(left_x + 7, y + 6, 24, db_model::atoi(&row.id).max(0) as u32);
                x = left_x + 7 + 24 + 7;
            }
            let room = left_x + row_w - 6 - x;
            let name = p.fit(&row.name, room);
            if is_glass {
                p.bold(x, y + 4, &name, TEXT);
            } else {
                p.text(x, y + 4, &name, TEXT);
            }
            let sub = p.fit(&row.sub, room);
            p.text(x, y + 19, &sub, HINT);
            p.hit(rect, Hit::Row(i as usize), (name != row.name).then(|| row.name.clone()));
        }
        p.scroll_bar(left_x + left_w - BAR + 2, list_y, BAR - 2, INNER_BOTTOM + dy - list_y - 4, view.top as usize, view.rows as usize, st.rows.len());
        if view.footer {
            let y = list_y + view.rows * LIST_ROW + 4;
            let (note, more) = self.footer();
            if let Some((note, error)) = note {
                let lines = wrap_px(note, left_w - 8, &|piece| p.width(piece));
                let last = lines.last().map_or(0, |line| p.width(line));
                for (n, line) in lines.iter().enumerate() {
                    p.text(left_x + 4, y + 2 + n as i32 * SMALL_H, line, if error { DANGER } else { HINT });
                }
                if error {
                    let retry_y = y + 2 + (lines.len() as i32 - 1).max(0) * SMALL_H;
                    let x = left_x + 4 + last + SPACING;
                    let (x, retry_y) = if x + p.width("Try again") <= left_x + left_w { (x, retry_y) } else { (left_x + 4, retry_y + SMALL_H + 2) };
                    p.link(x, retry_y, "Try again", left_w, Hit::RetrySearch);
                }
            } else if more {
                let w = p.width("More") + 2 * 20;
                p.button([left_x + (left_w - w) / 2, y, w, 22], "More", true, Some(Hit::More), None);
            }
        }
    }

    fn right(&self, p: &mut Parts<Hit>, now: u64) {
        let is_glass = crate::window::glass();
        let dy = y_off() + if is_glass { 4 } else { 0 };
        let client = &self.client;
        self.crumbs(p);
        let page = client.page();
        let head = page.filter(|page| page.kind != "none");
        if let Some(page) = head {
            self.head(p, page);
            self.page(p, now);
            return;
        }
        // Under Glass: centered ornate compass-over-book emblem + crisp empty prompt matching mockup.
        if is_glass && client.nav().crumbs().is_empty() {
            let cx = 278 + 466 / 2;
            p.glass_db_empty([cx - 24, 198, 48, 48]);
            let lead = "Pick an entry on the left.";
            p.bold(cx - p.bold_width(lead) / 2, 258, lead, WHITE);
            let sub = "Every underlined name is a link: click it to open that entry.";
            p.text(cx - p.width(sub) / 2, 278, sub, HINT);
            return;
        }
        // Before any entry, loading, an error, or an entry the server doesn't have.
        let (text, rgb, y, retry) = if client.nav().crumbs().is_empty() {
            (EMPTY_HINT, HINT, HINT_Y + dy, false)
        } else if client.page_loading() {
            ("Loading...", HINT, STATE_Y + dy, false)
        } else if !client.page_msg().is_empty() {
            (client.page_msg(), DANGER, STATE_Y + dy, true)
        } else if page.is_some() {
            ("This entry is not in the database.", HINT, STATE_Y + dy + 15, false)
        } else {
            return;
        };
        let (rx, rw) = (right_x(), right_w());
        let lines = wrap_px(text, rw, &|piece| p.width(piece));
        for (n, line) in lines.iter().enumerate() {
            p.text(rx, y + n as i32 * SMALL_H, line, rgb);
        }
        if retry {
            let last_y = y + (lines.len() as i32 - 1).max(0) * SMALL_H;
            let x = rx + lines.last().map_or(0, |line| p.width(line)) + SPACING;
            let (x, y) = if x + p.width("Try again") <= rx + rw { (x, last_y) } else { (rx, last_y + SMALL_H + SPACING) };
            p.link(x, y, "Try again", rw, Hit::RetryPage);
        }
    }

    /// Up to four crumbs, the oldest folded into "... ›" until the row ends 12 px before "← back".
    fn crumbs(&self, p: &mut Parts<Hit>) {
        let (rx, rw, dy) = (right_x(), right_w(), right_dy());
        let top = INNER_TOP + dy;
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
        let back_x = rx + rw - back_w - CRUMB_GAP;
        let room = if count > 1 { back_x - 12 - rx } else { rw };
        let first = db_layout::crumb_first(&widths, current_w, room, more_w, after_link);
        let mut x = rx;
        if first > 0 {
            p.text(x, top, MORE_MARK, HINT);
            x += more_w;
        }
        for (i, entry) in crumbs.iter().enumerate().take(count - 1).skip(first) {
            x += p.link(x, top, &client.name_of(entry), CRUMB_LINK_W, Hit::Crumb(i)) + CRUMB_GAP;
            x += p.text(x, top, SEPARATOR, HINT) + CRUMB_GAP;
        }
        p.text(x, top, &current, HINT);
        if count > 1 {
            p.link(back_x, top, BACK, back_w, Hit::Back);
        }
    }

    /// The page's head: the picture, the title with its #id, and the badges.
    fn head(&self, p: &mut Parts<Hit>, page: &db_model::Page) {
        let is_glass = crate::window::glass();
        let (rx, rw, dy) = (right_x(), right_w(), right_dy());
        let head_x = rx + PICTURE + 10;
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
        // The picture: gold-framed 64 px tile under Glass, or classic two-tone box.
        if is_glass {
            p.glass_card([rx, STATE_Y + dy, PICTURE, PICTURE], true);
        } else {
            p.fill(rx, STATE_Y, PICTURE, PICTURE / 2, 0xB4C5E0);
            p.fill(rx, STATE_Y + PICTURE / 2, PICTURE, PICTURE / 2, BLUE);
        }
        if item > 0 {
            p.icon(rx + 8, STATE_Y + dy + 8, 48, item);
        } else {
            let letter = first_letter(name);
            let w = p.font.bold_width(&letter).ceil() as i32;
            p.bold(rx + (PICTURE - w) / 2, STATE_Y + dy + (PICTURE - SMALL_H) / 2, &letter, if is_glass { SECTION_TITLE } else { WHITE });
        }
        let tag = if map { String::new() } else { format!("#{}", field(h, 0)) };
        let tag_w = if tag.is_empty() { 0 } else { p.width(&tag) + 6 };
        let room = rx + rw - head_x - tag_w;
        let shown = fit_px(&title, room.max(10), &|piece| p.font.bold_width(piece).ceil() as i32);
        let w = p.bold(head_x, TITLE_Y + dy, &shown, TEXT);
        p.text(head_x + w + 6, TITLE_Y + dy, &tag, HINT);
        let mut x = head_x;
        for (text, rgb) in badges.iter().take(6) {
            let w = p.width(text) + 12;
            if is_glass {
                p.glass_card([x, BADGES_Y + dy, w, BADGE_H], false);
                p.text(x + 6, BADGES_Y + dy + 3, text, if *rgb == TEXT { TEXT } else { *rgb });
            } else {
                p.fill(x, BADGES_Y, w, BADGE_H, *rgb);
                p.text(x + 6, BADGES_Y + 3, text, WHITE);
            }
            x += w + 4;
        }
    }

    /// The page's rows from its scroll, as many as fit, and its scroll bar.
    fn page(&self, p: &mut Parts<Hit>, now: u64) {
        let is_glass = crate::window::glass();
        let (rx, rw, pw, dy) = (right_x(), right_w(), page_w(), right_dy());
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
        let mut y = PAGE_TOP + dy;
        for i in top..top + fit {
            let row = &rows[i];
            let h = db_page_view::row_height(row);
            let x = rx;
            let w = pw;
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
                        if is_glass {
                            p.glass_card([cx, cy, cell_w, STATS_CELL], false);
                        } else {
                            p.fill(cx, cy, cell_w, STATS_CELL, STRIP);
                        }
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
        let bar_x = rx + rw - BAR;
        let max = db_page_view::scroll_max(rows, PAGE_H);
        p.scroll_bar(bar_x, PAGE_TOP + dy, BAR, PAGE_H - 4, top, fit, fit + max);
    }

    /// An entry: [icon] link  info ... right [buttons] on line 1; sub, or a place link and its x,y, on line 2. An act's
    /// result note takes line 2's place (or the info's, on a one-line row).
    fn entry(&self, p: &mut Parts<Hit>, i: usize, row: &ViewRow, y: i32, now: u64) {
        let (rx, pw) = (right_x(), page_w());
        let client = &self.client;
        let two = row.two_lines();
        let x0 = rx + if row.icon > 0 { 30 } else { 0 };
        if row.icon > 0 {
            let icon_y = if two { 7 } else { 0 };
            p.icon(rx, y + icon_y, 24, row.icon);
        }
        let busy_label = |kind| if kind == db_page_view::ActKind::Hunt { "Adding..." } else { "Warping..." };
        let mut right = rx + pw;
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
                let text = p.fit(&note.text, rx + pw - x0);
                p.text(x0, line2, &text, note_rgb(note.ok));
            }
            _ if !row.sub.is_empty() => {
                // "For you: 2.5%": the viewer's own, in the text colour.
                let sub = p.fit(&row.sub, rx + pw - x0);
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
        let local = self.local_pos(cursor)?;
        if crate::window::glass() {
            let [min_btn, close_btn] = crate::glass::tech_title_buttons(WIDTH);
            if crate::contains([close_btn[0], close_btn[1]], [close_btn[2], close_btn[3]], local) {
                return Some(Hit::Title(TitleHit::Close));
            }
            if crate::contains([min_btn[0], min_btn[1]], [min_btn[2], min_btn[3]], local) {
                return Some(Hit::Title(TitleHit::Minimize));
            }
            if local[1] < crate::glass::TECH_HEADER_H {
                return Some(Hit::Title(TitleHit::Title));
            }
        } else if let Some(hit) = self.frame.title_hit(local) {
            return Some(Hit::Title(hit));
        }
        if self.frame.minimized {
            return Some(Hit::Window);
        }
        let parts = self.parts(font, now_ms(), local);
        Some(hit_at(&parts, local).unwrap_or(Hit::Window))
    }

    /// The hover text under the pointer, if any.
    pub fn tip_at(&self, cursor: [f32; 2], font: &Font) -> Option<String> {
        let local = self.local_pos(cursor).filter(|_| !self.frame.minimized)?;
        tip_at(self.parts(font, now_ms(), local), local)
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
        let close = if crate::window::glass() {
            let [_, c] = crate::glass::tech_title_buttons(WIDTH);
            [c[0], c[1], c[2], c[3]]
        } else {
            let c = self.frame.close_button();
            [c[0], c[1], 11.0, 11.0]
        };
        let mut targets = vec![("vigrid_db_close".to_owned(), [x0 + close[0], y0 + close[1], close[2], close[3]])];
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
        glass: &'a crate::glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        pointer: [f32; 2],
    ) {
        if !self.frame.open {
            return;
        }
        if crate::window::glass() {
            let h = if self.frame.minimized { crate::glass::TECH_HEADER_H } else { window_height() };
            glass.tech.draw_frame(
                layer,
                glass,
                self.frame.position,
                [WIDTH, h],
                "VIGRID DATABASE",
                font.width("VIGRID DATABASE"),
                self.frame.minimized,
                pointer,
            );
            if self.frame.minimized {
                return;
            }
            let [x0, y0] = self.frame.position;
            let parts = self.parts(font, now_ms(), [pointer[0] - x0, pointer[1] - y0]);
            paint_glass(layer, parts, [x0, y0], &assets.colors, glass, icons, items, |_| {});
            return;
        }
        title_bar(layer, &self.frame, WIDTH, TITLE, chrome, &assets.colors, assets.badge.as_ref(), pointer);
        if self.frame.minimized {
            return;
        }
        let [x0, y0] = self.frame.position;
        let parts = self.parts(font, now_ms(), [pointer[0] - x0, pointer[1] - y0]);
        paint(layer, parts, [x0, y0], &assets.colors, icons, items, |_| {});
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
        let colors = colors(gpu, &[&SHARED[..], &OWN_COLORS[..]].concat());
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
