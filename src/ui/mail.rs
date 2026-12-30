//! RODEX mail: the mailbox (its tabs, a page of mail, refresh, write and search), a mail being read (its text, the
//! zeny and items to take, reply and delete) and one being written (the receiver checked by name, title, text, zeny
//! and items), over the client's own renewal backgrounds, and the icon that says mail came.

use std::collections::HashMap;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::messages::fill;
use rustnarok_client::net::{InventoryItem, MAIL_ITEM, MAIL_NPC, MAIL_ZENY, MailHeader, MapEvent};
use rustnarok_client::text::Font;

use crate::inventory;
use crate::render::{Gpu, Texture};
use crate::shop::group;
use crate::window::{self, Chrome, Frame, TitleHit};
use crate::{Layer, UI, contains, offset, screen};

// ponytail: the rows, slots and boxes are read off bg_rodex_list.bmp and bg_rodex_read.bmp; what sits where over
// them (buttons, labels, the icon on screen) is a guess to calibrate against the real client.
const LIST_POSITION: [f32; 2] = [140.0, 90.0];
const LETTER_POSITION: [f32; 2] = [460.0, 100.0];
const COMPOSE_POSITION: [f32; 2] = [490.0, 140.0];
/// The backgrounds' sizes (bg_rodex_list.bmp, bg_rodex_read.bmp) and the new-mail icon's.
pub const LIST_SIZE: [f32; 2] = [309.0, 416.0];
pub const LETTER_SIZE: [f32; 2] = [300.0, 400.0];
/// Glass 2026 HD RODEX geometry (Mailbox list + Read/Compose letter).
const GLASS_LIST_SIZE: [f32; 2] = [436.0, 444.0];
const GLASS_LETTER_SIZE: [f32; 2] = [344.0, 424.0];
const GLASS_HEADER_H: f32 = 34.0;
const GLASS_LIST_MIN: [f32; 4] = [GLASS_LIST_SIZE[0] - 45.0, 9.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_LIST_CLOSE: [f32; 4] = [GLASS_LIST_SIZE[0] - 25.0, 9.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_LETTER_CLOSE: [f32; 4] = [GLASS_LETTER_SIZE[0] - 25.0, 9.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_CHECK_TITLE: [f32; 4] = [18.0, 46.0, 58.0, 22.0];
const GLASS_CHECK_SENDER: [f32; 4] = [80.0, 46.0, 68.0, 22.0];
const GLASS_SEARCH_FIELD: [f32; 4] = [152.0, 45.0, 174.0, 24.0];
const GLASS_SEARCH_BTN: [f32; 4] = [326.0, 45.0, 24.0, 24.0];
const GLASS_REFRESH_BTN: [f32; 4] = [358.0, 45.0, 28.0, 24.0];
const GLASS_WRITE_BTN: [f32; 4] = [390.0, 45.0, 28.0, 24.0];
const GLASS_TABS_AT: [f32; 2] = [18.0, 78.0];
const GLASS_TAB_SIZE: [f32; 2] = [97.0, 26.0];
const GLASS_TAB_STEP: f32 = 101.0;
const GLASS_ROW_X: f32 = 18.0;
const GLASS_ROW_W: f32 = 400.0;
const GLASS_ROW_TOP: f32 = 112.0;
const GLASS_ROW_H: f32 = 44.0;
const GLASS_ROW_STEP: f32 = 48.0;
const GLASS_PREV_BTN: [f32; 4] = [166.0, 408.0, 24.0, 24.0];
const GLASS_NEXT_BTN: [f32; 4] = [246.0, 408.0, 24.0, 24.0];
/// The footer's GET ALL ITEMS and DELETE ALL buttons, either side of the page arrows.
const GLASS_GET_ALL_BTN: [f32; 4] = [18.0, 406.0, 128.0, 28.0];
const GLASS_DELETE_ALL_BTN: [f32; 4] = [GLASS_LIST_SIZE[0] - 18.0 - 128.0, 406.0, 128.0, 28.0];
// Glass Read/Compose letter rects.
const GLASS_TEXT_BOX: [f32; 4] = [16.0, 96.0, 312.0, 184.0];
const GLASS_SLOT_X0: f32 = 18.0;
const GLASS_SLOT_Y: f32 = 290.0;
const GLASS_SLOT_SZ: f32 = 36.0;
const GLASS_SLOT_STEP: f32 = 42.0;
const GLASS_CLAIM_ITEMS: [f32; 4] = [246.0, 294.0, 82.0, 28.0];
const GLASS_ZENY_BOX: [f32; 4] = [16.0, 336.0, 312.0, 30.0];
const GLASS_CLAIM_ZENY: [f32; 4] = [246.0, 339.0, 80.0, 24.0];
const GLASS_REPLY_BTN: [f32; 4] = [66.0, 380.0, 100.0, 28.0];
const GLASS_DELETE_BTN: [f32; 4] = [178.0, 380.0, 100.0, 28.0];
const GLASS_SEND_BTN: [f32; 4] = [112.0, 380.0, 120.0, 28.0];
const GLASS_TO_FIELD: [f32; 4] = [62.0, 42.0, 184.0, 22.0];
const GLASS_VALIDATE_BTN: [f32; 4] = [252.0, 42.0, 76.0, 22.0];
const GLASS_TITLE_FIELD: [f32; 4] = [62.0, 68.0, 266.0, 22.0];

pub fn list_size() -> [f32; 2] {
    if crate::window::glass() { GLASS_LIST_SIZE } else { LIST_SIZE }
}

/// Where a read mail opens beside the Glass mailbox at `list`: right of it, else left, else over it against the screen's
/// right edge, below the mailbox's title bar and toolbar so their buttons stay in reach.
fn glass_letter_position([x, y]: [f32; 2], [screen_width, screen_height]: [f32; 2]) -> [f32; 2] {
    let [width, height] = GLASS_LETTER_SIZE;
    let (right, left) = (x + GLASS_LIST_SIZE[0] + 10.0, x - 10.0 - width);
    let [x, y] = if right + width <= screen_width {
        [right, y]
    } else if left >= 0.0 {
        [left, y]
    } else {
        [screen_width - width, y + GLASS_WRITE_BTN[1] + GLASS_WRITE_BTN[3] + 3.0]
    };
    [x.max(0.0), y.min(screen_height - height).max(0.0)]
}

pub fn letter_size() -> [f32; 2] {
    if crate::window::glass() { GLASS_LETTER_SIZE } else { LETTER_SIZE }
}

/// Resolves rAthena RODEX `<MSG>id</MSG>` / `<MSG>id,arg1,...</MSG>` tags against `msgstringtable` (`messages`),
/// falling back to the raw tag if the message ID is absent.
fn resolve_msg_tags(text: &str, messages: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<MSG>") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 5..];
        let Some(end) = after.find("</MSG>") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let body = &after[..end];
        let mut parts = body.split(',');
        let resolved =
            parts.next().and_then(|id| id.trim().parse::<usize>().ok()).and_then(|id| messages.get(id)).filter(|tmpl| !tmpl.is_empty()).map(|tmpl| {
                let args: Vec<&str> = parts.map(str::trim).collect();
                if args.is_empty() {
                    tmpl.clone()
                } else {
                    let refs: Vec<&dyn std::fmt::Display> = args.iter().map(|a| a as &dyn std::fmt::Display).collect();
                    fill(tmpl, &refs)
                }
            });
        match resolved {
            Some(s) => out.push_str(&s),
            None => {
                out.push_str("<MSG>");
                out.push_str(body);
                out.push_str("</MSG>");
            }
        }
        rest = &after[end + 6..];
    }
    out.push_str(rest);
    out
}
const NOTICE_SIZE: [f32; 2] = [43.0, 43.0];
const ROWS: usize = 6;
const ROW_TOP: f32 = 113.0;
const ROW: f32 = 44.0;
const TAB: [f32; 2] = [68.0, 28.0];
const TABS_AT: [f32; 2] = [18.0, 85.0];
const ICON_BUTTON: [f32; 2] = [24.0, 26.0];
const REFRESH: [f32; 2] = [243.0, 26.0];
const WRITE: [f32; 2] = [271.0, 26.0];
const SEARCH_FIELD: [f32; 4] = [136.0, 66.0, 127.0, 16.0];
const SEARCH_BUTTON: [f32; 2] = [264.0, 65.0];
const SEARCH_BUTTON_SIZE: [f32; 2] = [32.0, 18.0];
/// The checkboxes picking what the search looks at: titles, senders.
const SEARCH_BY: [[f32; 2]; 2] = [[19.0, 69.0], [72.0, 69.0]];
const CHECKBOX: [f32; 2] = [10.0, 10.0];
const PAGE_BUTTON: [f32; 2] = [24.0, 24.0];
const PREV: [f32; 2] = [110.0, 389.0];
/// The list's button tooltips: Refresh, Write, Previous, Next.
const REFRESH_TIP: usize = 2849;
const WRITE_TIP: usize = 1026;
const PREV_TIP: usize = 1297;
const NEXT_TIP: usize = 1298;
const NEXT: [f32; 2] = [175.0, 389.0];
/// A letter: its text's box, its item slots (centers), the zeny box and the buttons.
const TEXT_BOX: [f32; 4] = [9.0, 71.0, 282.0, 220.0];
const SLOT_CENTERS: [f32; 5] = [41.5, 75.5, 109.5, 143.5, 177.5];
const SLOT_TOP: f32 = 303.0;
const ITEM_ICON: [f32; 2] = [24.0, 24.0];
const ZENY_BOX: [f32; 4] = [19.0, 343.0, 262.0, 24.0];
const RECEIVE: [f32; 2] = [26.0, 20.0];
const CLAIM_ITEMS: [f32; 2] = [258.0, 315.0];
const CLAIM_ZENY: [f32; 2] = [251.0, 345.0];
const BUTTON: [f32; 2] = [70.0, 18.0];
const REPLY_BUTTON: [f32; 2] = [70.0, 376.0];
const DELETE_BUTTON: [f32; 2] = [160.0, 376.0];
const SEND_BUTTON: [f32; 2] = [115.0, 376.0];
const TO_FIELD: [f32; 4] = [60.0, 21.0, 150.0, 16.0];
const TITLE_FIELD: [f32; 4] = [60.0, 43.0, 226.0, 16.0];
const VALIDATE: [f32; 2] = [216.0, 20.0];
const LINE: f32 = 16.0;
/// The new mail button: left of the cash shop button, at its height, as Vigrid's client (Caravan) has it.
// ponytail: the 4 px gap is by eye; upstream had it under the minimap at (right - 59, 152).
fn notice() -> [f32; 2] {
    let [x, y, _, _] = crate::cashshop::button_box(screen());
    [x - NOTICE_GAP - NOTICE_SIZE[0], y]
}
const NOTICE_GAP: f32 = 4.0;
const MAX_ITEMS: usize = 5;
/// Messages: the windows' names, the tabs, the labels and the buttons.
const LIST_TITLE: usize = 2727;
const SEND_TITLE: usize = 2728;
const READ_TITLE: usize = 2729;
const TABS: [usize; 4] = [3546, 3547, 3548, 3549];
pub const TAB_SEARCH: usize = 3;
const TITLE_LABEL: usize = 3192;
const SENDER_LABEL: usize = 3193;
const TO_LABEL: usize = 1099;
const ZENY_LABEL: usize = 2464;
const DELETE_LABEL: usize = 3542;
const REPLY_LABEL: usize = 3543;
const SEND_LABEL: usize = 3544;
const VALIDATE_LABEL: usize = 3545;
/// Time left: "%d minute", "%d hour", "%d day" in the list, "in %d minutes" and so on in a letter.
const LEFT_SHORT: [usize; 3] = [2850, 2851, 2852];
const LEFT_LONG: [usize; 3] = [2608, 2609, 2610];
/// What the chat says: no receiver, a bad title, attachments still in, no such name, deleted.
const NO_RECEIVER: usize = 2595;
const BAD_TITLE: usize = 2596;
const CLAIM_FIRST: usize = 2612;
/// DELETE ALL with only unread mail there.
const UNREAD_STAYS: &str = "Mail you haven't read is kept: open it first to delete it.";
const NO_SUCH_NAME: usize = 2615;
const DELETED: usize = 2907;
const GREY: [u8; 3] = [0x80, 0x80, 0x80];
const TEXT: [u8; 3] = [0, 0, 0];
const FIELD_BORDER: [u8; 4] = [0xAD, 0xAD, 0xAD, 0xFF];

pub struct Assets {
    list: Texture,
    letter: Texture,
    /// Out, over and pressed looks of the buttons.
    tab: [Texture; 3],
    button: [Texture; 3],
    refresh: [Texture; 3],
    write: [Texture; 3],
    search: [Texture; 3],
    prev: [Texture; 3],
    next: [Texture; 3],
    receive: [Texture; 3],
    /// Read, unread and returned mail.
    status: [Texture; 3],
    /// Zeny, items, both.
    holds: [Texture; 3],
    check: [Texture; 2],
    balloon: Texture,
    slot: Texture,
    notice: Texture,
    field: Texture,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.load_texture(grf, &format!("{UI}basic_interface\\rodexsystem\\renewal\\{name}.bmp"), false);
        let looks = |name: &str| ["out", "over", "press"].map(|look| image(&format!("{name}_{look}")));
        Self {
            list: image("bg_rodex_list"),
            letter: image("bg_rodex_read"),
            tab: looks("btn_listtab_empty"),
            button: looks("btn_confirm_id_empty"),
            refresh: looks("btn_refresh"),
            write: looks("btn_write"),
            search: looks("btn_search"),
            prev: looks("btn_prev"),
            next: looks("btn_next"),
            receive: looks("btn_receive"),
            status: ["icon_status_mail_read", "icon_status_mail_received", "icon_status_mail_returned"].map(image),
            holds: ["icon_zeny", "icon_item", "icon_zeny_n_item"].map(image),
            check: ["checkbox_search_off", "checkbox_search_on"].map(image),
            balloon: image("bg_id_balloon"),
            slot: image("shadow_item_on"),
            notice: image("icon_noti_gotmail"),
            field: gpu.solid(FIELD_BORDER),
        }
    }
}

/// Which tab a mail shows under: NPC mail under notices, returned mail under returns, the rest under mail.
/// Whether an attendance reward's mail, which always comes with an item, has had it taken: it says no more than that.
fn emptied(mail: &MailHeader) -> bool {
    mail.title.starts_with("<MSG>3456") && mail.flags & (MAIL_ITEM | MAIL_ZENY) == 0
}

fn tab_of(mail: &MailHeader) -> usize {
    if mail.kind == 2 {
        2
    } else if mail.flags & MAIL_NPC != 0 {
        0
    } else {
        1
    }
}

/// Time left the way the client words it, in minutes, hours or days.
fn time_left(messages: &[String], seconds: u32, words: [usize; 3]) -> String {
    let (word, value) = match seconds {
        86_400.. => (words[2], seconds / 86_400),
        3_600.. => (words[1], seconds / 3_600),
        _ => (words[0], seconds / 60),
    };
    fill(messages.get(word).map_or("", String::as_str), &[&value])
}

/// A button's look: out, over, or pressed.
fn look(hovered: bool, pressed: bool) -> usize {
    if hovered { 1 + usize::from(pressed) } else { 0 }
}

fn inside(corner: [f32; 2], size: [f32; 2], local: [f32; 2]) -> bool {
    contains(corner, size, local)
}

fn field_hit(field: [f32; 4], local: [f32; 2]) -> bool {
    contains([field[0], field[1]], [field[2], field[3]], local)
}

/// Where a letter's item slot (`slot` 0-4) puts its icon.
fn slot_corner(slot: usize) -> [f32; 2] {
    [SLOT_CENTERS[slot] - ITEM_ICON[0] / 2.0, SLOT_TOP]
}

fn slot_hit(local: [f32; 2], count: usize) -> Option<usize> {
    (0..count.min(MAX_ITEMS)).find(|&slot| inside(slot_corner(slot), ITEM_ICON, local))
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ListHit {
    Title(TitleHit),
    Refresh,
    Write,
    Search,
    SearchField,
    /// Search senders (or titles).
    SearchBy(bool),
    Tab(usize),
    /// A mail, by its place among those the tab shows.
    Row(usize),
    Prev,
    Next,
    /// Take the items and zeny of every mail the tab shows.
    GetAll,
    /// Delete every read, emptied mail the tab shows.
    DeleteAll,
    Window,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum LetterHit {
    Title(TitleHit),
    ClaimItems,
    ClaimZeny,
    Reply,
    Delete,
    Item(usize),
    Window,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Field {
    To,
    Title,
    Text,
    Zeny,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ComposeHit {
    Title(TitleHit),
    Field(Field),
    Validate,
    Item(usize),
    Send,
    Window,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    /// The icon saying mail came.
    Notice,
    List(ListHit),
    Letter(LetterHit),
    Compose(ComposeHit),
}

/// What a click asks of the server, or has the chat say.
#[derive(Debug, PartialEq)]
pub enum Action {
    Open,
    Close,
    Refresh,
    Read(u8, u64),
    /// Start writing, to that name (or nobody yet).
    Write(String),
    Claim {
        kind: u8,
        id: u64,
        zeny: bool,
    },
    Delete(u8, u64),
    /// Take attachments from many mails: (kind, id, zeny or items), one request each.
    ClaimAll(Vec<(u8, u64, bool)>),
    /// Delete many mails: (kind, id).
    DeleteAll(Vec<(u8, u64)>),
    /// A line of our own for the chat.
    Tell(&'static str),
    /// Ask whose that name is.
    Check(String),
    /// Take an attached item (index, amount) back out.
    Detach(u16, u16),
    Send,
    /// Stop writing.
    Cancel,
    /// A message (by number) for the chat.
    Say(usize),
}

/// The mailbox window.
pub struct MailBox {
    pub frame: Frame,
    pub mails: Vec<MailHeader>,
    pub tab: usize,
    page: usize,
    pub search: String,
    pub typing: bool,
    by_sender: bool,
    /// Just opened: the list that comes next shows the first tab with unread mail.
    opened: bool,
}

impl Default for MailBox {
    fn default() -> Self {
        Self {
            frame: Frame::new(LIST_POSITION, LIST_SIZE[0]),
            mails: Vec::new(),
            tab: 1,
            page: 0,
            search: String::new(),
            typing: false,
            by_sender: false,
            opened: false,
        }
    }
}

impl MailBox {
    /// The mail the open tab shows, in order.
    fn shown(&self) -> Vec<&MailHeader> {
        let search = self.search.to_lowercase();
        self.mails
            .iter()
            .filter(|mail| match self.tab {
                TAB_SEARCH => !search.is_empty() && if self.by_sender { &mail.sender } else { &mail.title }.to_lowercase().contains(&search),
                tab => tab_of(mail) == tab,
            })
            .collect()
    }

    fn pages(&self) -> usize {
        self.shown().len().div_ceil(ROWS).max(1)
    }

    fn hit(&self, cursor: [f32; 2]) -> Option<ListHit> {
        if crate::window::glass() {
            if !self.frame.open {
                return None;
            }
            let h = if self.frame.minimized { GLASS_HEADER_H } else { GLASS_LIST_SIZE[1] };
            let local = offset(cursor, self.frame.position.map(|v| -v));
            if !contains([0.0, 0.0], [GLASS_LIST_SIZE[0], h], local) {
                return None;
            }
            if field_hit(GLASS_LIST_CLOSE, local) {
                return Some(ListHit::Title(TitleHit::Close));
            }
            if field_hit(GLASS_LIST_MIN, local) {
                return Some(ListHit::Title(TitleHit::Minimize));
            }
            if local[1] < GLASS_HEADER_H {
                return Some(ListHit::Title(TitleHit::Title));
            }
            if self.frame.minimized {
                return Some(ListHit::Window);
            }
            let checks = [
                (GLASS_REFRESH_BTN, ListHit::Refresh),
                (GLASS_WRITE_BTN, ListHit::Write),
                (GLASS_SEARCH_BTN, ListHit::Search),
                (GLASS_SEARCH_FIELD, ListHit::SearchField),
                (GLASS_CHECK_TITLE, ListHit::SearchBy(false)),
                (GLASS_CHECK_SENDER, ListHit::SearchBy(true)),
                (GLASS_PREV_BTN, ListHit::Prev),
                (GLASS_NEXT_BTN, ListHit::Next),
                (GLASS_GET_ALL_BTN, ListHit::GetAll),
                (GLASS_DELETE_ALL_BTN, ListHit::DeleteAll),
            ];
            if let Some((_, hit)) = checks.into_iter().find(|&(rect, _)| field_hit(rect, local)) {
                return Some(hit);
            }
            if let Some(tab) = (0..TABS.len()).find(|&tab| inside([GLASS_TABS_AT[0] + tab as f32 * GLASS_TAB_STEP, GLASS_TABS_AT[1]], GLASS_TAB_SIZE, local)) {
                return Some(ListHit::Tab(tab));
            }
            let shown = self.shown().len();
            if local[0] >= GLASS_ROW_X && local[0] <= GLASS_ROW_X + GLASS_ROW_W && local[1] >= GLASS_ROW_TOP {
                let rel_y = local[1] - GLASS_ROW_TOP;
                let row = (rel_y / GLASS_ROW_STEP) as usize;
                if row < ROWS && (rel_y - row as f32 * GLASS_ROW_STEP) <= GLASS_ROW_H {
                    let place = self.page * ROWS + row;
                    if place < shown {
                        return Some(ListHit::Row(place));
                    }
                }
            }
            return Some(ListHit::Window);
        }
        let local = self.frame.local(cursor, LIST_SIZE[1])?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(ListHit::Title(hit));
        }
        let shown = self.shown().len();
        let places = [
            (REFRESH, ICON_BUTTON, ListHit::Refresh),
            (WRITE, ICON_BUTTON, ListHit::Write),
            (SEARCH_BUTTON, SEARCH_BUTTON_SIZE, ListHit::Search),
            ([SEARCH_FIELD[0], SEARCH_FIELD[1]], [SEARCH_FIELD[2], SEARCH_FIELD[3]], ListHit::SearchField),
            (SEARCH_BY[0], [50.0, CHECKBOX[1]], ListHit::SearchBy(false)),
            (SEARCH_BY[1], [55.0, CHECKBOX[1]], ListHit::SearchBy(true)),
            (PREV, PAGE_BUTTON, ListHit::Prev),
            (NEXT, PAGE_BUTTON, ListHit::Next),
        ];
        if let Some((.., hit)) = places.into_iter().find(|&(corner, size, _)| inside(corner, size, local)) {
            return Some(hit);
        }
        if let Some(tab) = (0..TABS.len()).find(|&tab| inside([TABS_AT[0] + tab as f32 * TAB[0], TABS_AT[1]], TAB, local)) {
            return Some(ListHit::Tab(tab));
        }
        let row = ((local[1] - ROW_TOP) / ROW).floor();
        let place = self.page * ROWS + row as usize;
        Some(if local[1] >= ROW_TOP && row < ROWS as f32 && place < shown { ListHit::Row(place) } else { ListHit::Window })
    }
}

/// A mail being read.
pub struct Letter {
    pub frame: Frame,
    pub mail: MailHeader,
    /// Empty until the server sends it.
    pub text: String,
    pub zeny: u64,
    pub items: Vec<InventoryItem>,
}

impl Letter {
    fn hit(&self, cursor: [f32; 2]) -> Option<LetterHit> {
        if crate::window::glass() {
            if !self.frame.open {
                return None;
            }
            let local = offset(cursor, self.frame.position.map(|v| -v));
            if !contains([0.0, 0.0], GLASS_LETTER_SIZE, local) {
                return None;
            }
            if field_hit(GLASS_LETTER_CLOSE, local) {
                return Some(LetterHit::Title(TitleHit::Close));
            }
            if local[1] < GLASS_HEADER_H {
                return Some(LetterHit::Title(TitleHit::Title));
            }
            if !self.items.is_empty() && field_hit(GLASS_CLAIM_ITEMS, local) {
                return Some(LetterHit::ClaimItems);
            }
            if self.zeny > 0 && field_hit(GLASS_CLAIM_ZENY, local) {
                return Some(LetterHit::ClaimZeny);
            }
            if field_hit(GLASS_REPLY_BTN, local) {
                return Some(LetterHit::Reply);
            }
            if field_hit(GLASS_DELETE_BTN, local) {
                return Some(LetterHit::Delete);
            }
            if let Some(slot) = (0..self.items.len().min(MAX_ITEMS))
                .find(|&slot| inside([GLASS_SLOT_X0 + slot as f32 * GLASS_SLOT_STEP, GLASS_SLOT_Y], [GLASS_SLOT_SZ; 2], local))
            {
                return Some(LetterHit::Item(slot));
            }
            return Some(LetterHit::Window);
        }
        let local = self.frame.local(cursor, LETTER_SIZE[1])?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(LetterHit::Title(hit));
        }
        Some(if !self.items.is_empty() && inside(CLAIM_ITEMS, RECEIVE, local) {
            LetterHit::ClaimItems
        } else if self.zeny > 0 && inside(CLAIM_ZENY, RECEIVE, local) {
            LetterHit::ClaimZeny
        } else if inside(REPLY_BUTTON, BUTTON, local) {
            LetterHit::Reply
        } else if inside(DELETE_BUTTON, BUTTON, local) {
            LetterHit::Delete
        } else if let Some(slot) = slot_hit(local, self.items.len()) {
            LetterHit::Item(slot)
        } else {
            LetterHit::Window
        })
    }
}

/// A mail being written.
pub struct Compose {
    pub frame: Frame,
    pub to: String,
    pub title: String,
    pub text: String,
    pub zeny: String,
    /// Where typing goes.
    pub field: Option<Field>,
    /// Who the name was checked to be: character ID, job and level.
    pub receiver: Option<(u32, u16, u16)>,
    pub items: Vec<InventoryItem>,
    pub weight: u16,
}

impl Compose {
    /// Room in each field: a name's 23 bytes, a title's 39, the text's 499 and ten digits of zeny.
    const LIMITS: [usize; 4] = [23, 39, 499, 10];

    pub fn new(to: &str) -> Self {
        let mut frame = Frame::new(COMPOSE_POSITION, LETTER_SIZE[0]);
        frame.open = true;
        let field = Some(if to.is_empty() { Field::To } else { Field::Title });
        Self { frame, to: to.to_owned(), title: String::new(), text: String::new(), zeny: String::new(), field, receiver: None, items: Vec::new(), weight: 0 }
    }

    pub fn zeny(&self) -> u64 {
        self.zeny.parse().unwrap_or(0)
    }

    fn typed(&mut self, field: Field) -> &mut String {
        match field {
            Field::To => &mut self.to,
            Field::Title => &mut self.title,
            Field::Text => &mut self.text,
            Field::Zeny => &mut self.zeny,
        }
    }

    fn type_text(&mut self, field: Field, text: &str) {
        let limit = Self::LIMITS[field as usize];
        let typed = self.typed(field);
        let room = limit.saturating_sub(typed.chars().count());
        typed.extend(
            text.chars()
                .filter(
                    |&character| {
                        if field == Field::Zeny { character.is_ascii_digit() } else { !character.is_control() || (field == Field::Text && character == '\n') }
                    },
                )
                .take(room),
        );
        if field == Field::To {
            self.receiver = None;
        }
    }

    fn hit(&self, cursor: [f32; 2]) -> Option<ComposeHit> {
        if crate::window::glass() {
            if !self.frame.open {
                return None;
            }
            let local = offset(cursor, self.frame.position.map(|v| -v));
            if !contains([0.0, 0.0], GLASS_LETTER_SIZE, local) {
                return None;
            }
            if field_hit(GLASS_LETTER_CLOSE, local) {
                return Some(ComposeHit::Title(TitleHit::Close));
            }
            if local[1] < GLASS_HEADER_H {
                return Some(ComposeHit::Title(TitleHit::Title));
            }
            if field_hit(GLASS_VALIDATE_BTN, local) {
                return Some(ComposeHit::Validate);
            }
            if field_hit(GLASS_SEND_BTN, local) {
                return Some(ComposeHit::Send);
            }
            if field_hit(GLASS_TO_FIELD, local) {
                return Some(ComposeHit::Field(Field::To));
            }
            if field_hit(GLASS_TITLE_FIELD, local) {
                return Some(ComposeHit::Field(Field::Title));
            }
            if field_hit(GLASS_TEXT_BOX, local) {
                return Some(ComposeHit::Field(Field::Text));
            }
            if field_hit(GLASS_ZENY_BOX, local) {
                return Some(ComposeHit::Field(Field::Zeny));
            }
            if let Some(slot) = (0..self.items.len().min(MAX_ITEMS))
                .find(|&slot| inside([GLASS_SLOT_X0 + slot as f32 * GLASS_SLOT_STEP, GLASS_SLOT_Y], [GLASS_SLOT_SZ; 2], local))
            {
                return Some(ComposeHit::Item(slot));
            }
            return Some(ComposeHit::Window);
        }
        let local = self.frame.local(cursor, LETTER_SIZE[1])?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(ComposeHit::Title(hit));
        }
        Some(if inside(VALIDATE, BUTTON, local) {
            ComposeHit::Validate
        } else if inside(SEND_BUTTON, BUTTON, local) {
            ComposeHit::Send
        } else if field_hit(TO_FIELD, local) {
            ComposeHit::Field(Field::To)
        } else if field_hit(TITLE_FIELD, local) {
            ComposeHit::Field(Field::Title)
        } else if field_hit(TEXT_BOX, local) {
            ComposeHit::Field(Field::Text)
        } else if field_hit(ZENY_BOX, local) {
            ComposeHit::Field(Field::Zeny)
        } else if let Some(slot) = slot_hit(local, self.items.len()) {
            ComposeHit::Item(slot)
        } else {
            ComposeHit::Window
        })
    }
}

/// All of RODEX on screen.
#[derive(Default)]
pub struct Mail {
    pub unread: bool,
    pub list: MailBox,
    pub letter: Option<Letter>,
    pub compose: Option<Compose>,
}

impl Mail {
    /// The mailbox's and the compose window's buttons on screen (for the test driver): `mail_refresh`, `mail_write`,
    /// `mail_search`, `mail_tab:<n>`, `mail_prev`, `mail_next`, `mail_close`; `compose_to`, `compose_title`,
    /// `compose_validate`, `compose_send`, `compose_close`. None while minimized.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        let place = |frame: &Frame, corner: [f32; 2], size: [f32; 2]| {
            let [x, y] = frame.at(corner);
            [x, y, size[0], size[1]]
        };
        let mut boxes = Vec::new();
        let list = &self.list.frame;
        if crate::window::glass() {
            let rect = |frame: &Frame, [x, y, w, h]: [f32; 4]| place(frame, [x, y], [w, h]);
            if list.open && !list.minimized {
                boxes.push(("mail_refresh".to_owned(), rect(list, GLASS_REFRESH_BTN)));
                boxes.push(("mail_write".to_owned(), rect(list, GLASS_WRITE_BTN)));
                boxes.push(("mail_search".to_owned(), rect(list, GLASS_SEARCH_BTN)));
                boxes.extend(
                    (0..TABS.len()).map(|tab| {
                        (format!("mail_tab:{tab}"), place(list, [GLASS_TABS_AT[0] + tab as f32 * GLASS_TAB_STEP, GLASS_TABS_AT[1]], GLASS_TAB_SIZE))
                    }),
                );
                boxes.push(("mail_prev".to_owned(), rect(list, GLASS_PREV_BTN)));
                boxes.push(("mail_next".to_owned(), rect(list, GLASS_NEXT_BTN)));
                boxes.push(("mail_get_all".to_owned(), rect(list, GLASS_GET_ALL_BTN)));
                boxes.push(("mail_delete_all".to_owned(), rect(list, GLASS_DELETE_ALL_BTN)));
                boxes.push(("mail_close".to_owned(), rect(list, GLASS_LIST_CLOSE)));
            }
            if let Some(compose) = self.compose.as_ref().filter(|compose| !compose.frame.minimized) {
                let frame = &compose.frame;
                boxes.push(("compose_to".to_owned(), rect(frame, GLASS_TO_FIELD)));
                boxes.push(("compose_title".to_owned(), rect(frame, GLASS_TITLE_FIELD)));
                boxes.push(("compose_validate".to_owned(), rect(frame, GLASS_VALIDATE_BTN)));
                boxes.push(("compose_send".to_owned(), rect(frame, GLASS_SEND_BTN)));
                boxes.push(("compose_close".to_owned(), rect(frame, GLASS_LETTER_CLOSE)));
            }
            return boxes;
        }
        if list.open && !list.minimized {
            boxes.push(("mail_refresh".to_owned(), place(list, REFRESH, ICON_BUTTON)));
            boxes.push(("mail_write".to_owned(), place(list, WRITE, ICON_BUTTON)));
            boxes.push(("mail_search".to_owned(), place(list, SEARCH_BUTTON, SEARCH_BUTTON_SIZE)));
            boxes.extend((0..TABS.len()).map(|tab| (format!("mail_tab:{tab}"), place(list, [TABS_AT[0] + tab as f32 * TAB[0], TABS_AT[1]], TAB))));
            boxes.push(("mail_prev".to_owned(), place(list, PREV, PAGE_BUTTON)));
            boxes.push(("mail_next".to_owned(), place(list, NEXT, PAGE_BUTTON)));
            boxes.push(("mail_close".to_owned(), place(list, list.close_button(), window::BUTTON_SIZE)));
        }
        if let Some(compose) = self.compose.as_ref().filter(|compose| !compose.frame.minimized) {
            let frame = &compose.frame;
            let field = |[x, y, w, h]: [f32; 4]| place(frame, [x, y], [w, h]);
            boxes.push(("compose_to".to_owned(), field(TO_FIELD)));
            boxes.push(("compose_title".to_owned(), field(TITLE_FIELD)));
            boxes.push(("compose_validate".to_owned(), place(frame, VALIDATE, BUTTON)));
            boxes.push(("compose_send".to_owned(), place(frame, SEND_BUTTON, BUTTON)));
            boxes.push(("compose_close".to_owned(), place(frame, frame.close_button(), window::BUTTON_SIZE)));
        }
        boxes
    }

    /// What's under the pointer; the window written in is on top, then the one read, then the mailbox.
    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        if let Some(hit) = self.compose.as_ref().and_then(|compose| compose.hit(cursor)) {
            return Some(Hit::Compose(hit));
        }
        if let Some(hit) = self.letter.as_ref().and_then(|letter| letter.hit(cursor)) {
            return Some(Hit::Letter(hit));
        }
        if let Some(hit) = self.list.hit(cursor) {
            return Some(Hit::List(hit));
        }
        (self.unread && !self.list.frame.open && contains(notice(), NOTICE_SIZE, cursor)).then_some(Hit::Notice)
    }

    /// Opens the mailbox (the list comes from the server), or closes it with what's read in it.
    pub fn toggle(&mut self) -> Action {
        self.list.frame.toggle();
        if self.list.frame.open {
            // Glass: a box the player never moved opens in the middle of the screen, clear of the status panel.
            if crate::window::glass() && self.list.frame.position == LIST_POSITION {
                let [sw, sh] = crate::screen();
                self.list.frame.position = [((sw - GLASS_LIST_SIZE[0]) * 0.5).max(0.0).floor(), ((sh - GLASS_LIST_SIZE[1]) * 0.5).max(0.0).floor()];
            }
            self.list.opened = true;
            Action::Open
        } else {
            self.letter = None;
            self.list.typing = false;
            Action::Close
        }
    }

    pub fn click(&mut self, hit: Hit) -> Option<Action> {
        let (search, field) = match hit {
            Hit::List(ListHit::SearchField) => (true, None),
            Hit::Compose(ComposeHit::Field(field)) => (false, Some(field)),
            _ => (false, None),
        };
        self.list.typing = search;
        if let Some(compose) = &mut self.compose {
            compose.field = field;
        }
        match hit {
            Hit::Notice => return Some(self.toggle()),
            Hit::List(hit) => return self.click_list(hit),
            Hit::Letter(LetterHit::Title(TitleHit::Close)) => self.letter = None,
            Hit::Letter(hit) => {
                let letter = self.letter.as_ref()?;
                let (kind, id) = (letter.mail.kind, letter.mail.id);
                return match hit {
                    LetterHit::ClaimItems => Some(Action::Claim { kind, id, zeny: false }),
                    LetterHit::ClaimZeny => Some(Action::Claim { kind, id, zeny: true }),
                    LetterHit::Reply => Some(Action::Write(letter.mail.sender.clone())),
                    LetterHit::Delete if letter.zeny > 0 || !letter.items.is_empty() => Some(Action::Say(CLAIM_FIRST)),
                    LetterHit::Delete => Some(Action::Delete(kind, id)),
                    LetterHit::Title(_) | LetterHit::Item(_) | LetterHit::Window => None,
                };
            }
            Hit::Compose(ComposeHit::Title(TitleHit::Close)) => {
                self.compose = None;
                return Some(Action::Cancel);
            }
            Hit::Compose(hit) => {
                let compose = self.compose.as_ref()?;
                return match hit {
                    ComposeHit::Validate if compose.to.trim().is_empty() => Some(Action::Say(NO_RECEIVER)),
                    ComposeHit::Validate => Some(Action::Check(compose.to.trim().to_owned())),
                    ComposeHit::Item(slot) => compose.items.get(slot).map(|item| Action::Detach(item.index, item.amount)),
                    ComposeHit::Send if compose.to.trim().is_empty() => Some(Action::Say(NO_RECEIVER)),
                    ComposeHit::Send if compose.title.trim().chars().count() < 4 => Some(Action::Say(BAD_TITLE)),
                    ComposeHit::Send => Some(Action::Send),
                    ComposeHit::Title(_) | ComposeHit::Field(_) | ComposeHit::Window => None,
                };
            }
        }
        None
    }

    fn click_list(&mut self, hit: ListHit) -> Option<Action> {
        let list = &mut self.list;
        match hit {
            ListHit::Title(TitleHit::Close) => return Some(self.toggle()),
            ListHit::Title(TitleHit::Minimize) => list.frame.minimized = !list.frame.minimized,
            ListHit::Refresh => return Some(Action::Refresh),
            ListHit::Write if self.compose.is_none() => return Some(Action::Write(String::new())),
            ListHit::Search => {
                list.tab = TAB_SEARCH;
                list.page = 0;
            }
            ListHit::SearchBy(sender) => list.by_sender = sender,
            ListHit::Tab(tab) => {
                list.tab = tab;
                list.page = 0;
            }
            ListHit::Row(place) => {
                let mail = (*list.shown().get(place)?).clone();
                let action = Action::Read(mail.kind, mail.id);
                let mut frame = Frame::new(
                    self.letter.as_ref().map_or_else(
                        || {
                            if crate::window::glass() { glass_letter_position(list.frame.position, crate::screen()) } else { LETTER_POSITION }
                        },
                        |letter| letter.frame.position,
                    ),
                    letter_size()[0],
                );
                frame.open = true;
                self.letter = Some(Letter { frame, mail, text: String::new(), zeny: 0, items: Vec::new() });
                return Some(action);
            }
            ListHit::Prev => list.page = list.page.saturating_sub(1),
            ListHit::Next => list.page = (list.page + 1).min(list.pages() - 1),
            ListHit::GetAll => {
                let claims: Vec<(u8, u64, bool)> = list
                    .shown()
                    .into_iter()
                    .flat_map(|mail| {
                        [(MAIL_ITEM, false), (MAIL_ZENY, true)]
                            .into_iter()
                            .filter(|&(flag, _)| mail.flags & flag != 0)
                            .map(|(_, zeny)| (mail.kind, mail.id, zeny))
                    })
                    .collect();
                return (!claims.is_empty()).then_some(Action::ClaimAll(claims));
            }
            // Unread mail stays, and so does mail still holding items or zeny (the server refuses to delete it anyway). When
            // nothing goes, it says why.
            ListHit::DeleteAll => {
                let shown = list.shown();
                let holds = |mail: &MailHeader| mail.flags & (MAIL_ITEM | MAIL_ZENY) != 0;
                let doomed: Vec<(u8, u64)> =
                    shown.iter().filter(|mail| !holds(mail) && (mail.read || emptied(mail))).map(|mail| (mail.kind, mail.id)).collect();
                return if !doomed.is_empty() {
                    Some(Action::DeleteAll(doomed))
                } else if shown.iter().any(|mail| holds(mail)) {
                    Some(Action::Say(CLAIM_FIRST))
                } else {
                    (!shown.is_empty()).then_some(Action::Tell(UNREAD_STAYS))
                };
            }
            ListHit::Title(_) | ListHit::Write | ListHit::SearchField | ListHit::Window => {}
        }
        None
    }

    /// Whether typing goes to a mail window.
    pub fn typing(&self) -> bool {
        self.list.typing || self.compose.as_ref().is_some_and(|compose| compose.field.is_some())
    }

    pub fn type_text(&mut self, text: &str) {
        if let Some(compose) = &mut self.compose
            && let Some(field) = compose.field
        {
            compose.type_text(field, text);
        } else if self.list.typing {
            let room = 23usize.saturating_sub(self.list.search.chars().count());
            self.list.search.extend(text.chars().filter(|character| !character.is_control()).take(room));
        }
    }

    pub fn backspace(&mut self) {
        if let Some(compose) = &mut self.compose
            && let Some(field) = compose.field
        {
            compose.typed(field).pop();
            if field == Field::To {
                compose.receiver = None;
            }
        } else if self.list.typing {
            self.list.search.pop();
        }
    }

    /// Enter: a new line in the text, the search done in the mailbox, the next field elsewhere (as Tab).
    pub fn enter(&mut self, tab: bool) {
        if let Some(compose) = &mut self.compose
            && let Some(field) = compose.field
        {
            if field == Field::Text && !tab {
                compose.type_text(field, "\n");
            } else {
                compose.field = Some(match field {
                    Field::To => Field::Title,
                    Field::Title => Field::Text,
                    Field::Text => Field::Zeny,
                    Field::Zeny => Field::To,
                });
            }
        } else if self.list.typing && !tab {
            self.list.typing = false;
            self.list.tab = TAB_SEARCH;
            self.list.page = 0;
        }
    }

    pub fn stop_typing(&mut self) {
        self.list.typing = false;
        if let Some(compose) = &mut self.compose {
            compose.field = None;
        }
    }

    /// Takes in what the server says about mail; returns a message (by number) for the chat, and whether it's an
    /// error.
    pub fn event(&mut self, event: MapEvent) -> Option<(usize, bool)> {
        match event {
            MapEvent::MailUnread(unread) => self.unread = unread,
            MapEvent::MailList(mails) => {
                self.list.mails = mails;
                // ponytail: which tab the game opens on isn't known; the first with unread mail (notices, mail,
                // returns) keeps the menu's "new" mark from leading to an empty tab.
                if std::mem::take(&mut self.list.opened)
                    && let Some(tab) = (0..TAB_SEARCH).find(|&tab| self.list.mails.iter().any(|mail| !mail.read && tab_of(mail) == tab))
                {
                    (self.list.tab, self.list.page) = (tab, 0);
                }
                self.list.page = self.list.page.min(self.list.pages() - 1);
            }
            MapEvent::MailRead { id, text, zeny, items, .. } => {
                if let Some(mail) = self.list.mails.iter_mut().find(|mail| mail.id == id) {
                    mail.read = true;
                }
                if let Some(letter) = self.letter.as_mut().filter(|letter| letter.mail.id == id) {
                    (letter.text, letter.zeny, letter.items) = (text, zeny, items);
                }
            }
            MapEvent::MailClaimed { id, zeny, result } => {
                if result == 0 {
                    let flag = if zeny { MAIL_ZENY } else { MAIL_ITEM };
                    if let Some(mail) = self.list.mails.iter_mut().find(|mail| mail.id == id) {
                        mail.flags &= !flag;
                    }
                    if let Some(letter) = self.letter.as_mut().filter(|letter| letter.mail.id == id) {
                        if zeny {
                            letter.zeny = 0;
                        } else {
                            letter.items.clear();
                        }
                    }
                }
                // Zeny taken, too much zeny, failed; items moved, too heavy or no room, failed.
                return Some(match (zeny, result) {
                    (true, 0) => (2591, false),
                    (true, 1) => (2593, true),
                    (true, _) => (2592, true),
                    (false, 0) => (2588, false),
                    (false, 2) => (2590, true),
                    (false, _) => (2589, true),
                });
            }
            MapEvent::MailDeleted { id } => {
                self.list.mails.retain(|mail| mail.id != id);
                if self.letter.as_ref().is_some_and(|letter| letter.mail.id == id) {
                    self.letter = None;
                }
                return Some((DELETED, false));
            }
            // Couldn't start writing: "You cannot open the mail."
            MapEvent::MailWrite { ok: false, .. } => return Some((2604, true)),
            MapEvent::MailWrite { to, ok: true } => {
                if self.compose.is_none() {
                    self.compose = Some(Compose::new(&to));
                }
            }
            MapEvent::MailReceiver { character: 0, .. } => return Some((NO_SUCH_NAME, true)),
            MapEvent::MailReceiver { character, job, level, name } => {
                if let Some(compose) = &mut self.compose {
                    compose.to = name;
                    compose.receiver = Some((character, job, level));
                }
            }
            MapEvent::MailItemAdded { result: 0, item, weight } => {
                if let Some(compose) = &mut self.compose {
                    match compose.items.iter_mut().find(|attached| attached.index == item.index) {
                        Some(attached) => attached.amount = item.amount,
                        None => compose.items.push(item),
                    }
                    compose.weight = weight;
                }
            }
            // Too heavy, no room, can't be mailed, failed.
            MapEvent::MailItemAdded { result, .. } => {
                return Some((
                    match result {
                        1 => 2630,
                        3 => 2697,
                        4 => 2791,
                        _ => 2629,
                    },
                    true,
                ));
            }
            MapEvent::MailItemRemoved { ok, index, amount, weight } => {
                if let Some(compose) = self.compose.as_mut().filter(|_| ok) {
                    if let Some(attached) = compose.items.iter_mut().find(|attached| attached.index == index) {
                        attached.amount = attached.amount.saturating_sub(amount);
                    }
                    compose.items.retain(|attached| attached.amount > 0);
                    compose.weight = weight;
                }
            }
            MapEvent::MailSent(0) => {
                self.compose = None;
                return Some((2587, false));
            }
            // Failed, too many today, an item can't go, no such receiver.
            MapEvent::MailSent(result) => {
                return Some((
                    match result {
                        2 => 2603,
                        3 => 2598,
                        4 => 2599,
                        _ => 2597,
                    },
                    true,
                ));
            }
            _ => {}
        }
        None
    }

    /// Starts or ends a drag on whichever window's title bar is under the pointer.
    pub fn start_drag(&mut self, cursor: [f32; 2]) -> bool {
        let frame = match self.hit(cursor) {
            Some(Hit::Compose(ComposeHit::Title(TitleHit::Title))) => &mut self.compose.as_mut().unwrap().frame,
            Some(Hit::Letter(LetterHit::Title(TitleHit::Title))) => &mut self.letter.as_mut().unwrap().frame,
            Some(Hit::List(ListHit::Title(TitleHit::Title))) => &mut self.list.frame,
            _ => return false,
        };
        frame.start_drag(cursor);
        true
    }

    pub fn drag_to(&mut self, cursor: [f32; 2]) {
        let ls = list_size();
        self.list.frame.set_width(ls[0]);
        let lh = if crate::window::glass() && self.list.frame.minimized { GLASS_HEADER_H } else { ls[1] };
        self.list.frame.drag_to(cursor, lh);
        let lets = letter_size();
        for frame in self.letter.iter_mut().map(|letter| &mut letter.frame).chain(self.compose.iter_mut().map(|compose| &mut compose.frame)) {
            frame.set_width(lets[0]);
            frame.drag_to(cursor, lets[1]);
        }
    }

    pub fn drop_drag(&mut self) -> bool {
        self.list.frame.drop_drag()
            | self.letter.as_mut().is_some_and(|letter| letter.frame.drop_drag())
            | self.compose.as_mut().is_some_and(|compose| compose.frame.drop_drag())
    }

    /// The item icons the windows show.
    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let letter = self.letter.iter().flat_map(|letter| &letter.items);
        let compose = self.compose.iter().flat_map(|compose| &compose.items);
        letter.chain(compose).filter_map(|item| items.get(&item.id).map(|info| inventory::icon_path(info, item.identified))).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: Option<&'a crate::glass::Assets>,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        (cards, makers): inventory::Naming,
        font: &Font,
        messages: &[String],
        job_names: &HashMap<u16, String>,
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let hit = self.hit(pointer.0);
        if self.unread && !self.list.frame.open {
            layer.sprites.push((&assets.notice, notice(), assets.notice.size));
        }
        if let Some(glass) = glass {
            self.draw_glass(layer, tooltip, chrome, assets, glass, icons, items, (cards, makers), font, messages, job_names, hit, caret);
            return;
        }
        if self.list.frame.open {
            self.draw_list(layer, tooltip, chrome, assets, font, messages, hit, pointer, caret);
        }
        // Items on a letter (or in one being written): icon, how many, and the name when pointed at.
        let draw_items = |layer: &mut Layer<'a>, tooltip: &mut Layer<'a>, frame: &Frame, attached: &[InventoryItem], hovered: Option<usize>| {
            for (slot, item) in attached.iter().take(MAX_ITEMS).enumerate() {
                let corner = frame.at(slot_corner(slot));
                if hovered == Some(slot) {
                    layer.sprites.push((&assets.slot, frame.at([SLOT_CENTERS[slot] - 16.0, SLOT_TOP + 15.0]), assets.slot.size));
                }
                if let Some(Some(icon)) = items.get(&item.id).and_then(|info| icons.get(&inventory::icon_path(info, item.identified))) {
                    layer.sprites.push((icon, corner, icon.size));
                }
                let amount = item.amount.to_string();
                let place = offset(corner, [ITEM_ICON[0] - font.width(&amount), 12.0]);
                layer.texts.push((amount.clone(), offset(place, [-1.0, -1.0]), [255; 3]));
                layer.texts.push((amount, place, TEXT));
                if hovered == Some(slot) {
                    // The name ("[N Option]" with options) in the item's colour, 19 px above the slot's row.
                    let name = inventory::option_text(messages, &inventory::full_name(items, cards, messages, makers, item, true), item);
                    let color = inventory::name_color(item, items);
                    window::tooltip(tooltip, chrome, font, &name, frame.at([30.0 + 34.0 * slot as f32, 290.0]), color);
                }
            }
        };
        let text_lines = |text: &str| text.split('\n').flat_map(|paragraph| window::wrap(font, paragraph, TEXT_BOX[2] - 12.0, usize::MAX)).collect::<Vec<_>>();
        let text_button = |layer: &mut Layer<'a>, frame: &Frame, corner: [f32; 2], label: &str, hovered: bool| {
            let image = &assets.button[look(hovered, pointer.1)];
            layer.sprites.push((image, frame.at(corner), image.size));
            let text = window::fit(font, label, BUTTON[0] - 6.0);
            let x = corner[0] + ((BUTTON[0] - font.width(&text)) / 2.0).floor();
            layer.texts.push((text, frame.at([x, corner[1] + ((BUTTON[1] - font.line_height()) / 2.0).floor()]), TEXT));
        };

        if let Some(letter) = &self.letter {
            // Over the mail windows before it, their text included.
            let layer = layer.window();
            let frame = &letter.frame;
            let at = |local: [f32; 2]| frame.at(local);
            let hovered = |target: LetterHit| hit == Some(Hit::Letter(target));
            layer.sprites.push((&assets.letter, frame.position, assets.letter.size));
            frame.draw_bare_title(layer, chrome, message(READ_TITLE), pointer.0);
            layer.texts.push((window::fit(font, &letter.mail.title, 272.0), at([14.0, 23.0]), TEXT));
            layer.texts.push((message(SENDER_LABEL).to_owned(), at([14.0, 45.0]), GREY));
            layer.texts.push((window::fit(font, &letter.mail.sender, 130.0), at([64.0, 45.0]), TEXT));
            let left = time_left(messages, letter.mail.expires, LEFT_LONG);
            layer.texts.push((left.clone(), at([286.0 - font.width(&left), 45.0]), GREY));
            for (row, line) in text_lines(&letter.text).into_iter().take(((TEXT_BOX[3] - 12.0) / LINE) as usize).enumerate() {
                layer.texts.push((line, at([TEXT_BOX[0] + 6.0, TEXT_BOX[1] + 6.0 + row as f32 * LINE]), TEXT));
            }
            let item_hit = match hit {
                Some(Hit::Letter(LetterHit::Item(slot))) => Some(slot),
                _ => None,
            };
            draw_items(layer, tooltip, frame, &letter.items, item_hit);
            if !letter.items.is_empty() {
                let image = &assets.receive[look(hovered(LetterHit::ClaimItems), pointer.1)];
                layer.sprites.push((image, at(CLAIM_ITEMS), image.size));
            }
            layer.texts.push((message(ZENY_LABEL).to_owned(), at([ZENY_BOX[0] + 8.0, ZENY_BOX[1] + 5.0]), GREY));
            let zeny = format!("{} z", group(letter.zeny));
            layer.texts.push((zeny.clone(), at([CLAIM_ZENY[0] - 6.0 - font.width(&zeny), ZENY_BOX[1] + 5.0]), TEXT));
            if letter.zeny > 0 {
                let image = &assets.receive[look(hovered(LetterHit::ClaimZeny), pointer.1)];
                layer.sprites.push((image, at(CLAIM_ZENY), image.size));
            }
            text_button(layer, frame, REPLY_BUTTON, message(REPLY_LABEL), hovered(LetterHit::Reply));
            text_button(layer, frame, DELETE_BUTTON, message(DELETE_LABEL), hovered(LetterHit::Delete));
        }

        if let Some(compose) = &self.compose {
            // Over the mail windows before it, their text included.
            let layer = layer.window();
            let frame = &compose.frame;
            let at = |local: [f32; 2]| frame.at(local);
            let hovered = |target: ComposeHit| hit == Some(Hit::Compose(target));
            layer.sprites.push((&assets.letter, frame.position, assets.letter.size));
            frame.draw_bare_title(layer, chrome, message(SEND_TITLE), pointer.0);
            let typed = |field: Field, text: &str| if caret && compose.field == Some(field) { format!("{text}|") } else { text.to_owned() };
            // The receiver's and title's fields, with their labels.
            for (label, field, place) in [(TO_LABEL, Field::To, TO_FIELD), (TITLE_LABEL, Field::Title, TITLE_FIELD)] {
                layer.texts.push((message(label).to_owned(), at([14.0, place[1] + 1.0]), GREY));
                layer.sprites.push((&assets.field, at([place[0] - 1.0, place[1] - 1.0]), [place[2] + 2.0, place[3] + 2.0]));
                layer.sprites.push((&chrome.white, at([place[0], place[1]]), [place[2], place[3]]));
                let text = typed(field, if field == Field::To { &compose.to } else { &compose.title });
                layer.texts.push((window::fit(font, &text, place[2] - 6.0), at([place[0] + 3.0, place[1] + 1.0]), TEXT));
            }
            text_button(layer, frame, VALIDATE, message(VALIDATE_LABEL), hovered(ComposeHit::Validate));
            // Whose the checked name is, in a balloon off the window's right side.
            if let Some((_, job, level)) = compose.receiver {
                let corner = at([LETTER_SIZE[0] - 6.0, 8.0]);
                layer.sprites.push((&assets.balloon, corner, assets.balloon.size));
                let job = job_names.get(&job).cloned().unwrap_or_else(|| job.to_string());
                layer.texts.push((window::fit(font, &format!("Lv. {level} {job}"), 110.0), offset(corner, [14.0, 13.0]), TEXT));
            }
            let lines = text_lines(&typed(Field::Text, &compose.text));
            let shown = ((TEXT_BOX[3] - 12.0) / LINE) as usize;
            for (row, line) in lines.iter().skip(lines.len().saturating_sub(shown)).enumerate() {
                layer.texts.push((line.clone(), at([TEXT_BOX[0] + 6.0, TEXT_BOX[1] + 6.0 + row as f32 * LINE]), TEXT));
            }
            let item_hit = match hit {
                Some(Hit::Compose(ComposeHit::Item(slot))) => Some(slot),
                _ => None,
            };
            draw_items(layer, tooltip, frame, &compose.items, item_hit);
            layer.texts.push((fill(message(2627), &[&compose.weight, &2000]), at([210.0, SLOT_TOP + 8.0]), GREY));
            layer.texts.push((message(ZENY_LABEL).to_owned(), at([ZENY_BOX[0] + 8.0, ZENY_BOX[1] + 5.0]), GREY));
            let zeny = typed(Field::Zeny, &compose.zeny);
            layer.texts.push((zeny.clone(), at([ZENY_BOX[0] + ZENY_BOX[2] - 10.0 - font.width(&zeny), ZENY_BOX[1] + 5.0]), TEXT));
            text_button(layer, frame, SEND_BUTTON, message(SEND_LABEL), hovered(ComposeHit::Send));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_list<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        font: &Font,
        messages: &[String],
        hit: Option<Hit>,
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        let list = &self.list;
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let at = |local: [f32; 2]| list.frame.at(local);
        let hovered = |target: ListHit| hit == Some(Hit::List(target));
        // Refresh, Write and the page arrows name themselves 20 px above.
        let button_tip = |tooltip: &mut Layer<'a>, target: ListHit, place: [f32; 2]| {
            let tip = match target {
                ListHit::Refresh => REFRESH_TIP,
                ListHit::Write => WRITE_TIP,
                ListHit::Prev => PREV_TIP,
                ListHit::Next => NEXT_TIP,
                _ => return,
            };
            if hovered(target) && !message(tip).is_empty() {
                window::tooltip(tooltip, chrome, font, message(tip), at(offset(place, [0.0, -20.0])), [255; 3]);
            }
        };
        layer.sprites.push((&assets.list, list.frame.position, assets.list.size));
        list.frame.draw_bare_title(layer, chrome, message(LIST_TITLE), pointer.0);
        for (images, place, target) in
            [(&assets.refresh, REFRESH, ListHit::Refresh), (&assets.write, WRITE, ListHit::Write), (&assets.search, SEARCH_BUTTON, ListHit::Search)]
        {
            let image = &images[look(hovered(target), pointer.1)];
            layer.sprites.push((image, at(place), image.size));
            button_tip(tooltip, target, place);
        }
        // What the search looks at, and what's typed for it.
        for (by_sender, (place, label)) in [false, true].into_iter().zip(SEARCH_BY.into_iter().zip([TITLE_LABEL, SENDER_LABEL])) {
            let check = &assets.check[usize::from(list.by_sender == by_sender)];
            layer.sprites.push((check, at(place), check.size));
            layer.texts.push((message(label).to_owned(), at([place[0] + 13.0, place[1] - 2.0]), TEXT));
        }
        let search = if list.typing && caret { format!("{}|", list.search) } else { list.search.clone() };
        layer.texts.push((window::fit(font, &search, SEARCH_FIELD[2] - 6.0), at([SEARCH_FIELD[0] + 3.0, SEARCH_FIELD[1] + 1.0]), TEXT));
        for (tab, &label) in TABS.iter().enumerate() {
            let corner = [TABS_AT[0] + tab as f32 * TAB[0], TABS_AT[1]];
            let image = &assets.tab[if tab == list.tab { 2 } else { usize::from(hovered(ListHit::Tab(tab))) }];
            layer.sprites.push((image, at(corner), image.size));
            let text = window::fit(font, message(label), TAB[0] - 6.0);
            let x = corner[0] + ((TAB[0] - font.width(&text)) / 2.0).floor();
            layer.texts.push((text, at([x, corner[1] + ((TAB[1] - font.line_height()) / 2.0).floor()]), if tab == list.tab { TEXT } else { GREY }));
        }
        // A page of mail: title, sender, what it holds, read or not, and time left.
        for (row, mail) in list.shown().into_iter().skip(list.page * ROWS).take(ROWS).enumerate() {
            let top = ROW_TOP + row as f32 * ROW;
            layer.texts.push((window::fit(font, &mail.title, 150.0), at([24.0, top + 9.0]), TEXT));
            layer.texts.push((window::fit(font, &mail.sender, 150.0), at([24.0, top + 25.0]), GREY));
            let holds = match (mail.flags & MAIL_ZENY != 0, mail.flags & MAIL_ITEM != 0) {
                (true, true) => Some(2),
                (false, true) => Some(1),
                (true, false) => Some(0),
                (false, false) => None,
            };
            if let Some(holds) = holds {
                layer.sprites.push((&assets.holds[holds], at([182.0, top + 10.0]), assets.holds[holds].size));
            }
            let status = &assets.status[if mail.kind == 2 { 2 } else { usize::from(!mail.read) }];
            layer.sprites.push((status, at([221.0, top + 12.0]), status.size));
            let left = time_left(messages, mail.expires, LEFT_SHORT);
            layer.texts.push((left.clone(), at([272.0 - (font.width(&left) / 2.0).floor(), top + 17.0]), GREY));
        }
        for (images, place, target) in [(&assets.prev, PREV, ListHit::Prev), (&assets.next, NEXT, ListHit::Next)] {
            let image = &images[look(hovered(target), pointer.1)];
            layer.sprites.push((image, at(place), image.size));
            button_tip(tooltip, target, place);
        }
        let page = format!("{} / {}", list.page + 1, list.pages());
        layer.texts.push((page.clone(), at([(PREV[0] + PAGE_BUTTON[0] + NEXT[0]) / 2.0 - (font.width(&page) / 2.0).floor(), PREV[1] + 5.0]), TEXT));
    }

    /// Renders the redesigned Glass 2026 HD RODEX mailbox, read-mail, and compose-mail windows.
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        (cards, makers): inventory::Naming,
        font: &Font,
        messages: &[String],
        job_names: &HashMap<u16, String>,
        hit: Option<Hit>,
        caret: bool,
    ) {
        let message = |id: usize| messages.get(id).map_or("", String::as_str);

        // 1. RODEX Mailbox List window.
        if self.list.frame.open {
            let list = &self.list;
            let at = |local: [f32; 2]| list.frame.at(local);
            let hovered = |target: ListHit| hit == Some(Hit::List(target));
            let [w, full_h] = GLASS_LIST_SIZE;
            let h = if list.frame.minimized { GLASS_HEADER_H } else { full_h };

            glass.tech.panel.draw(layer, list.frame.position, [w, h]);
            layer.sprites.push((&glass.tech.header_tint, at([6.0, 4.0]), [w - 12.0, GLASS_HEADER_H - 4.0]));
            layer.sprites.push((&glass.tech.cyan_accent, at([170.0, 0.0]), [100.0, 2.0]));

            // Shield crest + gold RODEX banner + RO DELIVERY EXPRESS subtitle.
            let [b_left, b_mid, b_right] = &glass.tech.banner;
            // One line: the client has one font size, and two lines don't fit inside the banner's gold border.
            let lh = font.line_height();
            let banner_h = b_mid.size[1];
            let subtitle = "RO DELIVERY EXPRESS";
            let sub_x = b_left.size[0] + 4.0 + font.ui_bold_width("RODEX") + 10.0;
            let mid_w = (sub_x - b_left.size[0] + font.width(subtitle) + 6.0).ceil();
            layer.sprites.push((b_left, at([0.0, 0.0]), b_left.size));
            layer.sprites.push((b_mid, at([b_left.size[0], 0.0]), [mid_w, banner_h]));
            layer.sprites.push((b_right, at([b_left.size[0] + mid_w, 0.0]), b_right.size));
            let ty = ((banner_h - lh) * 0.5).floor();
            crate::glass::shadowed(layer, "RODEX".to_owned(), at([b_left.size[0] + 4.0, ty]), crate::glass::GOLD_TEXT, true);
            crate::glass::shadowed(layer, subtitle.to_owned(), at([sub_x, ty]), [0xB4, 0xC6, 0xDC], false);

            // Minimize & Close header controls.
            for (rect, close, target) in
                [(GLASS_LIST_MIN, false, ListHit::Title(TitleHit::Minimize)), (GLASS_LIST_CLOSE, true, ListHit::Title(TitleHit::Close))]
            {
                crate::glass::draw_title_button(layer, glass, at([rect[0], rect[1]]), [rect[2], rect[3]], close, hovered(target));
            }

            if !list.frame.minimized {
                // Toolbar: Title / Sender checkboxes, Search input + icon button, Refresh + Write buttons.
                for (by_sender, rect, label_id, fallback) in
                    [(false, GLASS_CHECK_TITLE, TITLE_LABEL, "Title"), (true, GLASS_CHECK_SENDER, SENDER_LABEL, "Sender")]
                {
                    let active = list.by_sender == by_sender;
                    // A radio button: one of the two is always picked.
                    let radio = &glass.tech.radio[usize::from(active)];
                    layer.sprites.push((radio, at([rect[0] - 1.0, rect[1] + ((rect[3] - radio.size[1]) * 0.5).floor()]), radio.size));
                    let raw = message(label_id);
                    let lbl = if raw.is_empty() { fallback } else { raw };
                    crate::glass::shadowed(
                        layer,
                        lbl.to_owned(),
                        at([rect[0] + 19.0, rect[1] + ((rect[3] - font.line_height()) * 0.5).floor()]),
                        if active { crate::glass::TEXT } else { crate::glass::MUTED },
                        active,
                    );
                }

                // Search input field + attached search button.
                (if list.typing { &glass.slot_cyan } else { &glass.slot }).draw(
                    layer,
                    at([GLASS_SEARCH_FIELD[0], GLASS_SEARCH_FIELD[1]]),
                    [GLASS_SEARCH_FIELD[2], GLASS_SEARCH_FIELD[3]],
                );
                let sy = GLASS_SEARCH_FIELD[1] + ((GLASS_SEARCH_FIELD[3] - font.line_height()) * 0.5).floor();
                if list.search.is_empty() && !list.typing {
                    crate::glass::shadowed(layer, "Search mail...".to_owned(), at([GLASS_SEARCH_FIELD[0] + 8.0, sy]), crate::glass::MUTED, false);
                } else {
                    let fitted = window::fit(font, &list.search, GLASS_SEARCH_FIELD[2] - 14.0);
                    let qw = font.width(&fitted);
                    crate::glass::shadowed(layer, fitted, at([GLASS_SEARCH_FIELD[0] + 8.0, sy]), crate::glass::TEXT, false);
                    if list.typing && caret {
                        layer.sprites.push((&glass.tech.line_cyan, at([GLASS_SEARCH_FIELD[0] + 9.0 + qw, GLASS_SEARCH_FIELD[1] + 4.0]), [1.5, 16.0]));
                    }
                }
                let s_hov = hovered(ListHit::Search);
                glass.tech.btn_secondary[usize::from(s_hov)].draw(
                    layer,
                    at([GLASS_SEARCH_BTN[0], GLASS_SEARCH_BTN[1]]),
                    [GLASS_SEARCH_BTN[2], GLASS_SEARCH_BTN[3]],
                );
                layer.sprites.push((&glass.tech.icon_search, at([GLASS_SEARCH_BTN[0] + 5.0, GLASS_SEARCH_BTN[1] + 5.0]), [14.0, 14.0]));

                // Refresh & Write icon buttons with tooltips.
                for (rect, target, icon, tip_id, fallback_tip) in [
                    (GLASS_REFRESH_BTN, ListHit::Refresh, &glass.tech.icon_sort, REFRESH_TIP, "Refresh"),
                    (GLASS_WRITE_BTN, ListHit::Write, &glass.tech.icon_chat, WRITE_TIP, "Write Mail"),
                ] {
                    let hov = hovered(target);
                    glass.tech.btn_secondary[usize::from(hov)].draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
                    let ix = rect[0] + ((rect[2] - icon.size[0]) * 0.5).floor();
                    let iy = rect[1] + ((rect[3] - icon.size[1]) * 0.5).floor();
                    layer.sprites.push((icon, at([ix, iy]), icon.size));
                    if hov {
                        let raw = message(tip_id);
                        let tip = if raw.is_empty() { fallback_tip } else { raw };
                        window::tooltip(tooltip, chrome, font, tip, at([rect[0] - 10.0, rect[1] - 22.0]), [255; 3]);
                    }
                }

                // 4 Category Tabs (`NOTICE`, `GENERAL`, `RETURN`, `SEARCH`).
                let fallbacks = ["NOTICE", "GENERAL", "RETURN", "SEARCH"];
                for (tab, &label_id) in TABS.iter().enumerate() {
                    let tx = GLASS_TABS_AT[0] + tab as f32 * GLASS_TAB_STEP;
                    let ty = GLASS_TABS_AT[1];
                    let active = tab == list.tab;
                    let hov = hovered(ListHit::Tab(tab));
                    if active {
                        glass.tech.btn_primary[usize::from(hov)].draw(layer, at([tx, ty]), GLASS_TAB_SIZE);
                        let dx = tx + ((GLASS_TAB_SIZE[0] - glass.tech.bullet_diamond.size[0]) * 0.5).floor();
                        layer.sprites.push((&glass.tech.bullet_diamond, at([dx, ty + GLASS_TAB_SIZE[1] - 4.0]), glass.tech.bullet_diamond.size));
                    } else {
                        (if hov { &glass.tech.tab_gold } else { &glass.tech.tab_dark }).draw(layer, at([tx, ty]), GLASS_TAB_SIZE);
                    }
                    let raw = message(label_id);
                    let lbl = if raw.is_empty() { fallbacks[tab].to_owned() } else { raw.to_uppercase() };
                    let fitted = window::fit(font, &lbl, GLASS_TAB_SIZE[0] - 10.0);
                    let lx = tx + ((GLASS_TAB_SIZE[0] - font.ui_bold_width(&fitted)) * 0.5).floor();
                    let ly = ty + ((GLASS_TAB_SIZE[1] - font.line_height()) * 0.5).floor();
                    let col = if active {
                        crate::glass::TEXT
                    } else if hov {
                        crate::glass::GOLD_TEXT
                    } else {
                        crate::glass::MUTED
                    };
                    crate::glass::shadowed(layer, fitted, at([lx, ly]), col, active);
                }

                // 6 Mail Row Cards + empty slots filling the page cleanly.
                let page_mails: Vec<&MailHeader> = list.shown().into_iter().skip(list.page * ROWS).take(ROWS).collect();
                for row in 0..ROWS {
                    let top = GLASS_ROW_TOP + row as f32 * GLASS_ROW_STEP;
                    let Some(mail) = page_mails.get(row) else {
                        glass.slot.draw(layer, at([GLASS_ROW_X, top]), [GLASS_ROW_W, GLASS_ROW_H]);
                        continue;
                    };
                    let place = list.page * ROWS + row;
                    let hov = hovered(ListHit::Row(place));
                    (if hov { &glass.slot_hover } else { &glass.tech.row_bar }).draw(layer, at([GLASS_ROW_X, top]), [GLASS_ROW_W, GLASS_ROW_H]);
                    if !mail.read {
                        layer.sprites.push((&glass.tech.line_cyan, at([GLASS_ROW_X + 2.0, top + 8.0]), [2.5, GLASS_ROW_H - 16.0]));
                    }
                    let title = resolve_msg_tags(&mail.title, messages);
                    let sender = resolve_msg_tags(&mail.sender, messages);
                    crate::glass::shadowed(layer, window::fit(font, &title, 250.0), at([GLASS_ROW_X + 12.0, top + 6.0]), crate::glass::TEXT, !mail.read);
                    crate::glass::shadowed(layer, window::fit(font, &sender, 250.0), at([GLASS_ROW_X + 12.0, top + 24.0]), crate::glass::MUTED, false);

                    // Attachment chest/zeny icon + read/unread envelope icon + days remaining.
                    let holds = match (mail.flags & MAIL_ZENY != 0, mail.flags & MAIL_ITEM != 0) {
                        (true, true) => Some(2),
                        (false, true) => Some(1),
                        (true, false) => Some(0),
                        (false, false) => None,
                    };
                    if let Some(holds) = holds {
                        let tex = &assets.holds[holds];
                        let iy = top + ((GLASS_ROW_H - tex.size[1]) * 0.5).floor();
                        layer.sprites.push((tex, at([GLASS_ROW_X + 272.0, iy]), tex.size));
                    }
                    let status = &assets.status[if mail.kind == 2 { 2 } else { usize::from(!mail.read) }];
                    let sy = top + ((GLASS_ROW_H - status.size[1]) * 0.5).floor();
                    layer.sprites.push((status, at([GLASS_ROW_X + 306.0, sy]), status.size));

                    let left = time_left(messages, mail.expires, LEFT_SHORT);
                    let lw = font.width(&left);
                    let ly = top + ((GLASS_ROW_H - font.line_height()) * 0.5).floor();
                    crate::glass::shadowed(layer, left, at([GLASS_ROW_X + GLASS_ROW_W - 12.0 - lw, ly]), [0xC4, 0xD2, 0xE6], false);
                }

                // Bottom pagination (`◀ 1 / 1 ▶`).
                for (rect, glyph, target, tip_id) in [(GLASS_PREV_BTN, "◀", ListHit::Prev, PREV_TIP), (GLASS_NEXT_BTN, "▶", ListHit::Next, NEXT_TIP)] {
                    let hov = hovered(target);
                    glass.tech.btn_secondary[usize::from(hov)].draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
                    let gx = rect[0] + ((rect[2] - font.width(glyph)) * 0.5).floor();
                    let gy = rect[1] + ((rect[3] - font.line_height()) * 0.5).floor();
                    crate::glass::shadowed(layer, glyph.to_owned(), at([gx, gy]), if hov { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, true);
                    if hov && !message(tip_id).is_empty() {
                        window::tooltip(tooltip, chrome, font, message(tip_id), at([rect[0], rect[1] - 22.0]), [255; 3]);
                    }
                }
                let page = format!("{} / {}", list.page + 1, list.pages());
                let px = ((w - font.ui_bold_width(&page)) * 0.5).floor();
                let py = GLASS_PREV_BTN[1] + ((GLASS_PREV_BTN[3] - font.line_height()) * 0.5).floor();
                crate::glass::shadowed(layer, page, at([px, py]), crate::glass::TEXT, true);

                // GET ALL ITEMS / DELETE ALL.
                for (rect, target, label) in [(GLASS_GET_ALL_BTN, ListHit::GetAll, "GET ALL ITEMS"), (GLASS_DELETE_ALL_BTN, ListHit::DeleteAll, "DELETE ALL")] {
                    let hov = hovered(target);
                    glass.tech.btn_secondary[usize::from(hov)].draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
                    let fitted = window::fit(font, label, rect[2] - 10.0);
                    let lx = rect[0] + ((rect[2] - font.ui_bold_width(&fitted)) * 0.5).floor();
                    let ly = rect[1] + ((rect[3] - font.line_height()) * 0.5).floor();
                    crate::glass::shadowed(layer, fitted, at([lx, ly]), if hov { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, true);
                }
            }
        }

        // Helper for Glass attached item slots (used by Read Letter and Compose).
        let draw_glass_items = |layer: &mut Layer<'a>, tooltip: &mut Layer<'a>, frame: &Frame, attached: &[InventoryItem], hovered: Option<usize>| {
            for slot in 0..MAX_ITEMS {
                let corner = frame.at([GLASS_SLOT_X0 + slot as f32 * GLASS_SLOT_STEP, GLASS_SLOT_Y]);
                let item = attached.get(slot);
                let tile = if hovered == Some(slot) {
                    &glass.slot_hover
                } else if item.is_some() {
                    &glass.slot_cyan
                } else {
                    &glass.slot
                };
                tile.draw(layer, corner, [GLASS_SLOT_SZ; 2]);
                let Some(item) = item else { continue };
                if let Some(Some(icon)) = items.get(&item.id).and_then(|info| icons.get(&inventory::icon_path(info, item.identified))) {
                    layer.sprites.push((icon, offset(corner, [6.0, 6.0]), [24.0, 24.0]));
                }
                if item.amount > 1 {
                    let amount = item.amount.to_string();
                    let ax = corner[0] + GLASS_SLOT_SZ - 4.0 - font.ui_bold_width(&amount).ceil();
                    crate::glass::shadowed(layer, amount, [ax, corner[1] + GLASS_SLOT_SZ - 15.0], crate::glass::TEXT, true);
                }
                if hovered == Some(slot) {
                    let name = inventory::option_text(messages, &inventory::full_name(items, cards, messages, makers, item, true), item);
                    let color = inventory::name_color(item, items);
                    window::tooltip(tooltip, chrome, font, &name, [corner[0], corner[1] - 22.0], color);
                }
            }
        };

        let draw_glass_btn = |layer: &mut Layer<'a>, frame: &Frame, rect: [f32; 4], label: &str, primary: bool, hovered: bool| {
            let btn = if primary { &glass.tech.btn_primary[usize::from(hovered)] } else { &glass.tech.btn_secondary[usize::from(hovered)] };
            btn.draw(layer, frame.at([rect[0], rect[1]]), [rect[2], rect[3]]);
            let fitted = window::fit(font, label, rect[2] - 10.0);
            let lx = rect[0] + ((rect[2] - font.ui_bold_width(&fitted)) * 0.5).floor();
            let ly = rect[1] + ((rect[3] - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, fitted, frame.at([lx, ly]), if !primary && hovered { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, true);
        };

        let text_lines =
            |text: &str| text.split('\n').flat_map(|paragraph| window::wrap(font, paragraph, GLASS_TEXT_BOX[2] - 16.0, usize::MAX)).collect::<Vec<_>>();

        // 2. RODEX Read Letter window.
        if let Some(letter) = &self.letter {
            // Over the mail windows before it, their text included.
            let layer = layer.window();
            let frame = &letter.frame;
            let at = |local: [f32; 2]| frame.at(local);
            let hovered = |target: LetterHit| hit == Some(Hit::Letter(target));
            let [w, h] = GLASS_LETTER_SIZE;
            glass.tech.panel.draw(layer, frame.position, [w, h]);
            layer.sprites.push((&glass.tech.header_tint, at([6.0, 4.0]), [w - 12.0, GLASS_HEADER_H - 4.0]));
            let [b_left, b_mid, b_right] = &glass.tech.banner;
            let mid_w = 104.0;
            layer.sprites.push((b_left, at([0.0, 0.0]), b_left.size));
            layer.sprites.push((b_mid, at([b_left.size[0], 0.0]), [mid_w, b_mid.size[1]]));
            layer.sprites.push((b_right, at([b_left.size[0] + mid_w, 0.0]), b_right.size));
            let ty = ((GLASS_HEADER_H - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, "READ MAIL".to_owned(), at([b_left.size[0] + 4.0, ty]), crate::glass::GOLD_TEXT, true);

            let [close_x, close_y, close_w, close_h] = GLASS_LETTER_CLOSE;
            crate::glass::draw_title_button(layer, glass, at([close_x, close_y]), [close_w, close_h], true, hovered(LetterHit::Title(TitleHit::Close)));

            let title = resolve_msg_tags(&letter.mail.title, messages);
            let sender = resolve_msg_tags(&letter.mail.sender, messages);
            crate::glass::shadowed(layer, crate::glass::fit_bold(font, &title, w - 36.0), at([18.0, 44.0]), crate::glass::GOLD_TEXT, true);
            let from_lbl = message(SENDER_LABEL);
            let from_lbl = if from_lbl.is_empty() { "From:" } else { from_lbl };
            crate::glass::shadowed(layer, from_lbl.to_owned(), at([18.0, 66.0]), crate::glass::MUTED, false);
            crate::glass::shadowed(layer, window::fit(font, &sender, 150.0), at([68.0, 66.0]), crate::glass::TEXT, false);
            let left = time_left(messages, letter.mail.expires, LEFT_LONG);
            crate::glass::shadowed(layer, left.clone(), at([w - 18.0 - font.width(&left), 66.0]), [0x90, 0xC8, 0xE8], false);

            // Body box.
            glass.slot.draw(layer, at([GLASS_TEXT_BOX[0], GLASS_TEXT_BOX[1]]), [GLASS_TEXT_BOX[2], GLASS_TEXT_BOX[3]]);
            let body = resolve_msg_tags(&letter.text, messages);
            for (row, line) in text_lines(&body).into_iter().take(((GLASS_TEXT_BOX[3] - 16.0) / LINE) as usize).enumerate() {
                crate::glass::shadowed(layer, line, at([GLASS_TEXT_BOX[0] + 8.0, GLASS_TEXT_BOX[1] + 8.0 + row as f32 * LINE]), crate::glass::TEXT, false);
            }

            // Attached items + Claim Items button.
            let item_hit = match hit {
                Some(Hit::Letter(LetterHit::Item(slot))) => Some(slot),
                _ => None,
            };
            draw_glass_items(layer, tooltip, frame, &letter.items, item_hit);
            if !letter.items.is_empty() {
                draw_glass_btn(layer, frame, GLASS_CLAIM_ITEMS, "GET ITEMS", true, hovered(LetterHit::ClaimItems));
            }

            // Zeny bar + Claim Zeny button.
            glass.slot.draw(layer, at([GLASS_ZENY_BOX[0], GLASS_ZENY_BOX[1]]), [GLASS_ZENY_BOX[2], GLASS_ZENY_BOX[3]]);
            let z_lbl = message(ZENY_LABEL);
            let z_lbl = if z_lbl.is_empty() { "Zeny" } else { z_lbl };
            let zy = GLASS_ZENY_BOX[1] + ((GLASS_ZENY_BOX[3] - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, z_lbl.to_owned(), at([GLASS_ZENY_BOX[0] + 10.0, zy]), crate::glass::MUTED, false);
            let zeny_str = format!("{} Z", group(letter.zeny));
            let z_right = if letter.zeny > 0 { GLASS_CLAIM_ZENY[0] - 8.0 } else { GLASS_ZENY_BOX[0] + GLASS_ZENY_BOX[2] - 10.0 };
            crate::glass::shadowed(layer, zeny_str.clone(), at([z_right - font.ui_bold_width(&zeny_str), zy]), crate::glass::GOLD_TEXT, true);
            if letter.zeny > 0 {
                draw_glass_btn(layer, frame, GLASS_CLAIM_ZENY, "GET ZENY", true, hovered(LetterHit::ClaimZeny));
            }

            let reply_lbl = if message(REPLY_LABEL).is_empty() { "REPLY".to_owned() } else { message(REPLY_LABEL).to_uppercase() };
            let del_lbl = if message(DELETE_LABEL).is_empty() { "DELETE".to_owned() } else { message(DELETE_LABEL).to_uppercase() };
            draw_glass_btn(layer, frame, GLASS_REPLY_BTN, &reply_lbl, true, hovered(LetterHit::Reply));
            draw_glass_btn(layer, frame, GLASS_DELETE_BTN, &del_lbl, false, hovered(LetterHit::Delete));
        }

        // 3. RODEX Compose / Write Mail window.
        if let Some(compose) = &self.compose {
            // Over the mail windows before it, their text included.
            let layer = layer.window();
            let frame = &compose.frame;
            let at = |local: [f32; 2]| frame.at(local);
            let hovered = |target: ComposeHit| hit == Some(Hit::Compose(target));
            let [w, h] = GLASS_LETTER_SIZE;
            glass.tech.panel.draw(layer, frame.position, [w, h]);
            layer.sprites.push((&glass.tech.header_tint, at([6.0, 4.0]), [w - 12.0, GLASS_HEADER_H - 4.0]));
            let [b_left, b_mid, b_right] = &glass.tech.banner;
            let mid_w = 110.0;
            layer.sprites.push((b_left, at([0.0, 0.0]), b_left.size));
            layer.sprites.push((b_mid, at([b_left.size[0], 0.0]), [mid_w, b_mid.size[1]]));
            layer.sprites.push((b_right, at([b_left.size[0] + mid_w, 0.0]), b_right.size));
            let ty = ((GLASS_HEADER_H - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, "WRITE MAIL".to_owned(), at([b_left.size[0] + 4.0, ty]), crate::glass::GOLD_TEXT, true);

            let [close_x, close_y, close_w, close_h] = GLASS_LETTER_CLOSE;
            crate::glass::draw_title_button(layer, glass, at([close_x, close_y]), [close_w, close_h], true, hovered(ComposeHit::Title(TitleHit::Close)));

            let typed = |field: Field, text: &str| if caret && compose.field == Some(field) { format!("{text}|") } else { text.to_owned() };
            for (label_id, fallback, field, rect) in [(TO_LABEL, "To", Field::To, GLASS_TO_FIELD), (TITLE_LABEL, "Title", Field::Title, GLASS_TITLE_FIELD)] {
                let raw = message(label_id);
                let lbl = if raw.is_empty() { fallback } else { raw };
                let ly = rect[1] + ((rect[3] - font.line_height()) * 0.5).floor();
                crate::glass::shadowed(layer, lbl.to_owned(), at([18.0, ly]), crate::glass::MUTED, false);
                (if compose.field == Some(field) { &glass.slot_cyan } else { &glass.slot }).draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
                let val = typed(field, if field == Field::To { &compose.to } else { &compose.title });
                crate::glass::shadowed(layer, window::fit(font, &val, rect[2] - 10.0), at([rect[0] + 6.0, ly]), crate::glass::TEXT, false);
            }
            let val_lbl = if message(VALIDATE_LABEL).is_empty() { "CHECK".to_owned() } else { message(VALIDATE_LABEL).to_uppercase() };
            draw_glass_btn(layer, frame, GLASS_VALIDATE_BTN, &val_lbl, false, hovered(ComposeHit::Validate));

            if let Some((_, job, level)) = compose.receiver {
                let job = job_names.get(&job).cloned().unwrap_or_else(|| job.to_string());
                let badge = format!("Lv.{level} {job}");
                let bw = font.width(&badge) + 18.0;
                let bpos = at([w + 6.0, 38.0]);
                glass.tech.gold_pill.draw(layer, bpos, [bw, 26.0]);
                crate::glass::shadowed(layer, badge, offset(bpos, [9.0, 5.0]), crate::glass::GOLD_TEXT, true);
            }

            // Message body text box.
            (if compose.field == Some(Field::Text) { &glass.slot_cyan } else { &glass.slot }).draw(
                layer,
                at([GLASS_TEXT_BOX[0], GLASS_TEXT_BOX[1]]),
                [GLASS_TEXT_BOX[2], GLASS_TEXT_BOX[3]],
            );
            let lines = text_lines(&typed(Field::Text, &compose.text));
            let shown = ((GLASS_TEXT_BOX[3] - 16.0) / LINE) as usize;
            for (row, line) in lines.iter().skip(lines.len().saturating_sub(shown)).enumerate() {
                crate::glass::shadowed(
                    layer,
                    line.clone(),
                    at([GLASS_TEXT_BOX[0] + 8.0, GLASS_TEXT_BOX[1] + 8.0 + row as f32 * LINE]),
                    crate::glass::TEXT,
                    false,
                );
            }

            // Attachments + weight.
            let item_hit = match hit {
                Some(Hit::Compose(ComposeHit::Item(slot))) => Some(slot),
                _ => None,
            };
            draw_glass_items(layer, tooltip, frame, &compose.items, item_hit);
            let wt = fill(message(2627), &[&compose.weight, &2000]);
            let wt = if wt.is_empty() { format!("{} / 2000", compose.weight) } else { wt };
            crate::glass::shadowed(layer, wt, at([240.0, GLASS_SLOT_Y + 10.0]), crate::glass::MUTED, false);

            // Zeny field.
            (if compose.field == Some(Field::Zeny) { &glass.slot_cyan } else { &glass.slot }).draw(
                layer,
                at([GLASS_ZENY_BOX[0], GLASS_ZENY_BOX[1]]),
                [GLASS_ZENY_BOX[2], GLASS_ZENY_BOX[3]],
            );
            let z_lbl = message(ZENY_LABEL);
            let z_lbl = if z_lbl.is_empty() { "Zeny" } else { z_lbl };
            let zy = GLASS_ZENY_BOX[1] + ((GLASS_ZENY_BOX[3] - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, z_lbl.to_owned(), at([GLASS_ZENY_BOX[0] + 10.0, zy]), crate::glass::MUTED, false);
            let zeny = typed(Field::Zeny, &compose.zeny);
            crate::glass::shadowed(
                layer,
                zeny.clone(),
                at([GLASS_ZENY_BOX[0] + GLASS_ZENY_BOX[2] - 10.0 - font.ui_bold_width(&zeny).ceil(), zy]),
                crate::glass::GOLD_TEXT,
                true,
            );

            let send_lbl = if message(SEND_LABEL).is_empty() { "SEND".to_owned() } else { message(SEND_LABEL).to_uppercase() };
            draw_glass_btn(layer, frame, GLASS_SEND_BTN, &send_lbl, true, hovered(ComposeHit::Send));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mail(id: u64, kind: u8, flags: u8, title: &str) -> MailHeader {
        MailHeader { id, kind, flags, title: title.to_owned(), sender: "Tester".to_owned(), ..Default::default() }
    }

    #[test]
    fn a_read_mail_opens_on_screen_beside_the_glass_mailbox() {
        // Room on the right; only on the left; on neither side of a mailbox in the middle of a small screen.
        assert_eq!(glass_letter_position([742.0, 278.0], [1920.0, 1000.0]), [1188.0, 278.0]);
        assert_eq!(glass_letter_position([580.0, 100.0], [1024.0, 768.0]), [226.0, 100.0]);
        assert_eq!(glass_letter_position([294.0, 162.0], [1024.0, 768.0]), [680.0, 234.0]);
        // Never past the bottom.
        assert_eq!(glass_letter_position([0.0, 700.0], [1024.0, 768.0]), [446.0, 344.0]);
    }

    #[test]
    fn sorts_mail_into_tabs_and_searches() {
        let mut list = MailBox { mails: vec![mail(1, 0, 0, "Hello"), mail(2, 0, MAIL_NPC, "Notice"), mail(3, 2, 0, "Back")], ..Default::default() };
        assert_eq!(list.shown().iter().map(|mail| mail.id).collect::<Vec<_>>(), [1]);
        list.tab = 0;
        assert_eq!(list.shown().iter().map(|mail| mail.id).collect::<Vec<_>>(), [2]);
        list.tab = 2;
        assert_eq!(list.shown().iter().map(|mail| mail.id).collect::<Vec<_>>(), [3]);
        list.tab = TAB_SEARCH;
        list.search = "hel".to_owned();
        assert_eq!(list.shown().iter().map(|mail| mail.id).collect::<Vec<_>>(), [1]);
        list.by_sender = true;
        list.search = "tester".to_owned();
        assert_eq!(list.shown().len(), 3);
    }

    #[test]
    fn opens_on_the_tab_with_unread_mail() {
        let read = |mut header: MailHeader| {
            header.read = true;
            header
        };
        let mut mail = Mail::default();
        // Only a notice is unread: the box opens on the notices.
        mail.toggle();
        mail.event(MapEvent::MailList(vec![read(self::mail(1, 0, 0, "Old")), self::mail(2, 0, MAIL_NPC, "Reward")]));
        assert_eq!(mail.list.tab, 0);
        // A refresh while it's open keeps the tab the player picked.
        mail.list.tab = 1;
        mail.event(MapEvent::MailList(vec![self::mail(2, 0, MAIL_NPC, "Reward")]));
        assert_eq!(mail.list.tab, 1);
        // Nothing unread: it opens where it was left.
        mail.toggle();
        mail.toggle();
        mail.event(MapEvent::MailList(vec![read(self::mail(2, 0, MAIL_NPC, "Reward"))]));
        assert_eq!(mail.list.tab, 1);
    }

    #[test]
    fn reads_claims_and_deletes() {
        let mut mail = Mail::default();
        assert_eq!(mail.toggle(), Action::Open);
        mail.event(MapEvent::MailList(vec![self::mail(7, 0, MAIL_ZENY, "Hello")]));
        assert_eq!(mail.click(Hit::List(ListHit::Row(0))), Some(Action::Read(0, 7)));
        mail.event(MapEvent::MailRead { kind: 0, id: 7, text: "Hi".to_owned(), zeny: 100, items: Vec::new() });
        assert_eq!(mail.click(Hit::Letter(LetterHit::Delete)), Some(Action::Say(CLAIM_FIRST)), "zeny still in it");
        assert_eq!(mail.event(MapEvent::MailClaimed { id: 7, zeny: true, result: 0 }), Some((2591, false)));
        assert_eq!(mail.list.mails[0].flags, 0);
        assert_eq!(mail.click(Hit::Letter(LetterHit::Delete)), Some(Action::Delete(0, 7)));
        mail.event(MapEvent::MailDeleted { id: 7 });
        assert!(mail.letter.is_none() && mail.list.mails.is_empty());
        assert_eq!(mail.toggle(), Action::Close);
    }

    #[test]
    fn gets_all_and_deletes_all_on_the_open_tab() {
        let read = |mut header: MailHeader| {
            header.read = true;
            header
        };
        let mut mail = Mail::default();
        mail.toggle();
        mail.event(MapEvent::MailList(vec![
            self::mail(1, 0, MAIL_ITEM | MAIL_ZENY, "Both"),
            read(self::mail(2, 0, 0, "Read, empty")),
            self::mail(3, 0, 0, "Unread, empty"),
            read(self::mail(4, 0, MAIL_ITEM, "Read, items")),
            self::mail(5, 0, MAIL_NPC | MAIL_ITEM, "A notice: another tab"),
        ]));
        mail.list.tab = 1;
        // Each attachment is its own request: items and zeny of mail 1, items of mail 4. The notice isn't on this tab.
        assert_eq!(mail.click(Hit::List(ListHit::GetAll)), Some(Action::ClaimAll(vec![(0, 1, false), (0, 1, true), (0, 4, false)])));
        // Only read mail with nothing left in it goes.
        assert_eq!(mail.click(Hit::List(ListHit::DeleteAll)), Some(Action::DeleteAll(vec![(0, 2)])));
        // Taking everything reads it (`Game::mail_action`), so it can all go then; a letter nobody opened stays.
        for id in [1, 4] {
            mail.event(MapEvent::MailRead { kind: 0, id, text: String::new(), zeny: 0, items: Vec::new() });
            mail.event(MapEvent::MailClaimed { id, zeny: false, result: 0 });
        }
        mail.event(MapEvent::MailClaimed { id: 1, zeny: true, result: 0 });
        assert_eq!(mail.click(Hit::List(ListHit::DeleteAll)), Some(Action::DeleteAll(vec![(0, 1), (0, 2), (0, 4)])));
        for id in [1, 2, 4] {
            mail.event(MapEvent::MailDeleted { id });
        }
        assert_eq!(mail.click(Hit::List(ListHit::DeleteAll)), Some(Action::Tell(UNREAD_STAYS)));
        // A mail still holding its item says so; an attendance reward taken before goes, read or not.
        mail.list.tab = 0;
        assert_eq!(mail.click(Hit::List(ListHit::DeleteAll)), Some(Action::Say(CLAIM_FIRST)));
        mail.event(MapEvent::MailList(vec![self::mail(6, 0, MAIL_NPC, "<MSG>3456,4</MSG>")]));
        assert_eq!(mail.click(Hit::List(ListHit::DeleteAll)), Some(Action::DeleteAll(vec![(0, 6)])));
        // Nothing to take or delete: no request.
        mail.list.tab = 2;
        assert_eq!(mail.click(Hit::List(ListHit::GetAll)), None);
        assert_eq!(mail.click(Hit::List(ListHit::DeleteAll)), None);
    }

    #[test]
    fn writes_with_a_checked_name() {
        let mut mail = Mail::default();
        mail.event(MapEvent::MailWrite { to: String::new(), ok: true });
        mail.type_text("tester2");
        assert_eq!(mail.click(Hit::Compose(ComposeHit::Send)), Some(Action::Say(BAD_TITLE)));
        assert!(!mail.typing(), "a click off the fields ends typing");
        mail.click(Hit::Compose(ComposeHit::Field(Field::Title)));
        mail.type_text("Hello");
        mail.enter(true);
        mail.type_text("one");
        mail.enter(false);
        mail.type_text("two");
        let compose = mail.compose.as_ref().unwrap();
        assert_eq!((compose.to.as_str(), compose.title.as_str(), compose.text.as_str()), ("tester2", "Hello", "one\ntwo"));
        mail.event(MapEvent::MailReceiver { character: 150004, job: 5, level: 31, name: "Tester2".to_owned() });
        assert_eq!(mail.compose.as_ref().unwrap().receiver, Some((150004, 5, 31)));
        mail.backspace();
        assert_eq!(mail.compose.as_ref().unwrap().text, "one\ntw");
        mail.enter(true);
        mail.type_text("12a3");
        assert_eq!(mail.compose.as_ref().unwrap().zeny(), 123);
        assert_eq!(mail.click(Hit::Compose(ComposeHit::Send)), Some(Action::Send));
        assert_eq!(mail.event(MapEvent::MailSent(0)), Some((2587, false)));
        assert!(mail.compose.is_none());
    }

    #[test]
    fn each_target_is_its_button() {
        let centre = |[x, y, w, h]: [f32; 4]| [x + w / 2.0, y + h / 2.0];
        let mut mail = Mail::default();
        mail.list.frame.open = true;
        let close = Hit::List(ListHit::Title(TitleHit::Close));
        let mut want = vec![
            ("mail_refresh".to_owned(), Hit::List(ListHit::Refresh)),
            ("mail_write".to_owned(), Hit::List(ListHit::Write)),
            ("mail_search".to_owned(), Hit::List(ListHit::Search)),
            ("mail_prev".to_owned(), Hit::List(ListHit::Prev)),
            ("mail_next".to_owned(), Hit::List(ListHit::Next)),
            ("mail_close".to_owned(), close),
        ];
        want.extend((0..TABS.len()).map(|tab| (format!("mail_tab:{tab}"), Hit::List(ListHit::Tab(tab)))));
        let boxes = mail.button_boxes();
        assert_eq!(boxes.len(), want.len());
        for (name, hit) in want {
            let area = boxes.iter().find(|(button, _)| *button == name).unwrap().1;
            assert_eq!(mail.hit(centre(area)), Some(hit), "{name}");
        }
        // The compose window, alone.
        mail.list.frame.open = false;
        mail.event(MapEvent::MailWrite { to: String::new(), ok: true });
        for (name, hit) in [
            ("compose_to", ComposeHit::Field(Field::To)),
            ("compose_title", ComposeHit::Field(Field::Title)),
            ("compose_validate", ComposeHit::Validate),
            ("compose_send", ComposeHit::Send),
            ("compose_close", ComposeHit::Title(TitleHit::Close)),
        ] {
            let area = mail.button_boxes().into_iter().find(|(button, _)| button == name).unwrap().1;
            assert_eq!(mail.hit(centre(area)), Some(Hit::Compose(hit)), "{name}");
        }
    }

    #[test]
    fn resolves_rodex_msg_tags() {
        let mut messages = vec![String::new(); 3460];
        messages[3455] = "Attendance Check".to_owned();
        messages[3456] = "Day %s Attendance Reward".to_owned();
        assert_eq!(resolve_msg_tags("<MSG>3455</MSG>", &messages), "Attendance Check");
        assert_eq!(resolve_msg_tags("<MSG>3456,7</MSG>", &messages), "Day 7 Attendance Reward");
        // Unknown or plain text passes through untouched.
        assert_eq!(resolve_msg_tags("Hello Adventurer", &messages), "Hello Adventurer");
        assert_eq!(resolve_msg_tags("<MSG>9999</MSG>", &messages), "<MSG>9999</MSG>");
    }
}
