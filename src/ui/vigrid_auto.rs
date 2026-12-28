//! Vigrid's Auto window: the settings of the server-side auto-play, in nine tabs under Vigrid's banner. Caravan's
//! `UIVigridAutoWnd` and its tab builders; every rule (requests, refresh, parsing, wording) is the core's
//! (`crate::vigrid::auto_*`), and this file only lays it out and draws it. The tabs' rows are in `tabs`.
//!
//! Opened by the Quick bar's Config button and the server's `[vgauto] open` push (`@auto`). Like the Database window
//! it is one list of parts (`vigrid_paint`) built every frame from the session, so drawing, clicks and the test
//! driver's targets agree. A tab is a column of rows (`Row`) that scrolls a row at a time, as Caravan's pages do.
//!
//! ponytail: Caravan lays the window out in the DLL's pixels with a 26 px title bar; here the game's 17 px title bar
//! moves everything up by `SHIFT`. Number and name boxes take typing and Backspace only (no caret moves, no selection); a click on one starts it empty.

mod tabs;

use std::collections::HashMap;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::render::{Gpu, Texture};
use crate::vigrid::auto_hunt::Hunt;
use crate::vigrid::auto_layout::{self as lay, BANNER_H, BANNER_W, BANNER_X, PAD_X, ROW_W, SCROLL_W, TAB_H};
use crate::vigrid::auto_offline::Offline;
use crate::vigrid::auto_session::{AutoLog, LearnedAsks, Profiles, RowLocks, SellNow, Session};
use crate::vigrid::db_client::Io;
use crate::vigrid::{Bridge, State};
use crate::vigrid_paint::*;
use crate::window::{Chrome, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, inventory};

pub const WIDTH: f32 = lay::W as f32;
/// How far up everything sits from Caravan's places: its title bar is 26 px, the game's 17.
const SHIFT: i32 = lay::BANNER_Y - (TITLE_HEIGHT as i32 + 6);
pub const HEIGHT: f32 = (lay::H - SHIFT) as f32;
/// Extra top room under the Glass skin for the 36 px Vigrid TechWindow header banner.
const GLASS_EXTRA_TOP: i32 = 22;

/// Window height for the active skin (adds room for `TechWindow`'s 36 px header under Glass).
pub fn window_height() -> f32 {
    if crate::window::glass() { HEIGHT + GLASS_EXTRA_TOP as f32 } else { HEIGHT }
}

fn active_shift() -> i32 {
    if crate::window::glass() { SHIFT - GLASS_EXTRA_TOP } else { SHIFT }
}
const TITLE: &str = "Vigrid Auto";
const CONTENT_W: i32 = lay::W - 2 * PAD_X;
/// The body's rows start here (the body's border and padding).
const ROWS_X: i32 = PAD_X + lay::BODY_PAD_X;

const NAVY: u32 = 0x0E1A2F;
const TAB_TOP: u32 = 0xF3F5FA;
const MESSAGE_FILL: u32 = 0xFBE9E8;
const MESSAGE_TEXT: u32 = 0xA03A37;
const CROSSHAIR: u32 = 0xC8413C;
const SWITCH_OFF: u32 = 0xDDE3ED;
const BUTTON_HOVER: u32 = 0xFBF3E1;
const BAND_TOP: u32 = 0xEEF1F7;
const BAND_BOTTOM: u32 = 0xE1E6EE;
const CARD_OUTLINE: u32 = 0xC6CFDE;
const RUNNING: u32 = 0x0E7C8C;
const BOX_LINE: u32 = 0xC0C0C0;
/// The colours only this window draws with, besides `vigrid_paint::SHARED`.
const OWN_COLORS: [u32; 12] =
    [NAVY, TAB_TOP, MESSAGE_FILL, MESSAGE_TEXT, CROSSHAIR, SWITCH_OFF, BUTTON_HOVER, BAND_TOP, BAND_BOTTOM, CARD_OUTLINE, RUNNING, BOX_LINE];

/// The tabs in Caravan's order, with their icon (an item's; 0 draws the crosshair).
pub const TABS: [(&str, u32); 9] = [
    ("Basic", 601),
    ("Target", 0),
    ("Skill", 1550),
    ("Recovery", 501),
    ("Items", 12016),
    ("Loot", 7444),
    ("Sell & Store", 603),
    ("MVP Hunt", 12214),
    ("Offline", 19739),
];
// ponytail: Caravan's 24 px icons and 7 / 5 / 8 px padding, with labels it shrinks until they fit; the game's one
// font doesn't shrink, so the icons and padding do.
const TAB_ICON: i32 = 20;
const TAB_PAD_LEFT: i32 = 5;
const TAB_ICON_GAP: i32 = 4;
const TAB_PAD_RIGHT: i32 = 5;
const TAB_SPARE: i32 = 14;
const TAB_GAP: i32 = 2;
const TAB_DROP: i32 = 3;
const BANNER: &str = "data\\texture\\유저인터페이스\\vigrid\\banner.png";

/// A number box: the field it sets, its index (0: none) and the range it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Num {
    pub field: &'static str,
    pub index: i32,
    pub lo: i32,
    pub hi: i32,
}

impl Num {
    fn key(self) -> String {
        if self.index != 0 { format!("{}_{}", self.field, self.index) } else { self.field.to_owned() }
    }
}

/// What has the keys.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Focus {
    Number(Num),
    ProfileName,
    /// The picker's search box.
    Search,
    /// The MVP Hunt tab's.
    HuntSearch,
}

/// What a picker chooses for (Caravan's `VigridPickerSource`s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    /// A skill for slot `slot` of Skill page `page`.
    Skill { page: usize, slot: i32 },
    /// That slot's level: Auto or 1 up to the learned level.
    Level { page: usize, slot: i32 },
    /// Items from the bag for the Sell (false) or Store (true) List; stays open.
    AddItems { store: bool },
    /// An item from the inventory for `field` (`index`), named by row `row` of slot list `list`; `bag` is what the
    /// server lists.
    Bag { field: &'static str, index: i32, list: i32, row: usize, bag: i32 },
    /// A learned heal skill for `field`, from list `list`; Auto first.
    Heal { field: &'static str, list: i32 },
}

/// The picker over the window: what it picks for, the search typed, its first line shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    pub pick: Pick,
    pub search: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileOp {
    Load,
    Save,
    Rename,
    Delete,
    Ok,
    Cancel,
    Yes,
    No,
}

/// What the MVP Hunt tab's parts do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HuntOp {
    /// Start, or Stop while it hunts.
    Act,
    Search,
    /// Empties the search.
    NoSearch,
    Filter(crate::vigrid::auto_hunt::Filter),
    TickShown,
    Clear,
    /// Folds or unfolds a region.
    Region(usize),
    /// Ticks or unticks a region's rows.
    Group(usize),
    /// Ticks or unticks the MVP with this server index.
    Tick(i32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OfflineOp {
    /// Asks, then starts.
    Start,
    /// The last session's summary goes.
    Dismiss,
    /// The page VIP is sold on.
    Vip,
}

/// Where VIP is sold.
const VIP_PAGE: &str = "https://vigrid.my/shop";

/// Where the wheel scrolls something of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scroll {
    Log,
    Picker,
    /// The MVP Hunt tab's list.
    Hunt,
    /// A list box, by the list it shows.
    List(i32),
}

/// What a question's first button does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then {
    Set(&'static str, i32, i32),
    /// `set sell_now 1`, and Sell Now waits for what was sold.
    SellNow,
    /// `offline start`.
    OfflineStart,
}

/// The question asked: Ask's, or one whose text is made when it's asked ("Remove all 12 items...").
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub text: String,
    pub yes: &'static str,
    pub no: &'static str,
    pub then: Then,
}

impl From<Ask> for Question {
    fn from(ask: Ask) -> Self {
        Self { text: ask.text.to_owned(), yes: ask.yes, no: ask.no, then: ask.then }
    }
}

/// A question over the window (Caravan's `VigridConfirm`): the text, its two buttons, what yes does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ask {
    pub text: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub then: Then,
}

/// The question's box: the text wrapped at 340 px in 12 x 10 padding, under a title strip.
const ASK_WRAP: i32 = 340;
const ASK_W: i32 = ASK_WRAP + 2 * PAD_X;
const ASK_TITLE_H: i32 = 20;

/// The Target tab, and the side of a monster's picture on it.
const TARGET_TAB: usize = 1;
pub const FACE: i32 = 52;

/// What a click in the window does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    /// `set <field> <value> [index]`.
    Set(&'static str, i32, i32),
    /// The box takes the keys.
    NumBox(Num),
    /// "-" / "+": the value now plus this, kept in its range.
    Step(Num, i32),
    /// A Profiles button by slot (0 for the editor's).
    Profile(ProfileOp, i32),
    ProfileName,
    /// A list line's check box: the roster's tick (`target_toggle`).
    Toggle(i32, i32),
    /// A line's Remove: `set <field> 0 <slot>`, then the line waits for its re-read under the lock key.
    Remove(&'static str, i32, i32),
    /// Asks first.
    Ask(Ask),
    /// The question's yes or no.
    Answer(bool),
    /// A box the wheel scrolls, and its last first line.
    Scroll(Scroll, u16),
    /// Opens a picker.
    OpenPick(Pick),
    /// A picker's line: its id.
    Pick(i32),
    PickerSearch,
    PickerClose,
    /// The Skill tab's page.
    SkillPage(usize),
    /// A Skill slot's "-" / "+": (page, slot, step).
    SkillLevel(usize, i32, i32),
    /// The Sell (false) or the Store (true) List is shown.
    ItemList(bool),
    /// A Sell / Store line's button: `set <list>_<op> <item>`, then the line waits (store, slot, op, item).
    ListSet(bool, i32, &'static str, i32),
    /// Asks before clearing the Sell / Store List.
    AskClear(bool),
    /// The picker's type tab.
    PickerType(usize),
    /// Loot's Rarity: Off, All Items, Percentage.
    Rarity(usize),
    /// A Loot Type's switch, by its place in `LOOT_TYPES`.
    LootType(usize),
    Hunt(HuntOp),
    Offline(OfflineOp),
    Window,
}

impl Hit {
    /// Its name among the test driver's targets.
    fn name(self) -> Option<String> {
        Some(match self {
            Self::Title(TitleHit::Close) => "vigrid_auto_close".into(),
            Self::Tab(i) => format!("vigrid_auto_tab_{i}"),
            Self::Set(field, value, 0) => format!("vigrid_auto_set_{field}_{value}"),
            Self::Set(field, value, index) => format!("vigrid_auto_set_{field}_{value}_{index}"),
            Self::NumBox(num) => format!("vigrid_auto_num_{}", num.key()),
            Self::Step(num, delta) => format!("vigrid_auto_{}_{}", if delta < 0 { "minus" } else { "plus" }, num.key()),
            Self::Profile(op, 0) => format!("vigrid_auto_profile_{}", format!("{op:?}").to_lowercase()),
            Self::Profile(op, slot) => format!("vigrid_auto_profile_{}_{slot}", format!("{op:?}").to_lowercase()),
            Self::ProfileName => "vigrid_auto_profile_name".into(),
            Self::Toggle(kind, id) => format!("vigrid_auto_toggle_{kind}_{id}"),
            Self::Remove(field, slot, _) => format!("vigrid_auto_remove_{field}_{slot}"),
            Self::Ask(Ask { then: Then::Set(field, value, index), .. }) => return Self::Set(field, value, index).name(),
            Self::Ask(Ask { then: Then::SellNow, .. }) => "vigrid_auto_sell_now".into(),
            Self::Ask(Ask { then: Then::OfflineStart, .. }) | Self::Offline(OfflineOp::Start) => "vigrid_auto_offline_start".into(),
            Self::Offline(op) => format!("vigrid_auto_offline_{}", format!("{op:?}").to_lowercase()),
            Self::Hunt(HuntOp::Filter(filter)) => format!("vigrid_auto_hunt_filter_{}", format!("{filter:?}").to_lowercase()),
            Self::Hunt(HuntOp::Region(region)) => format!("vigrid_auto_hunt_region_{region}"),
            Self::Hunt(HuntOp::Group(region)) => format!("vigrid_auto_hunt_group_{region}"),
            Self::Hunt(HuntOp::Tick(idx)) => format!("vigrid_auto_hunt_tick_{idx}"),
            Self::Hunt(op) => format!("vigrid_auto_hunt_{}", format!("{op:?}").to_lowercase()),
            Self::Answer(yes) => format!("vigrid_auto_confirm_{}", if yes { "yes" } else { "no" }),
            Self::OpenPick(Pick::Skill { page, slot }) => format!("vigrid_auto_pick_skill_{page}_{slot}"),
            Self::OpenPick(Pick::Level { page, slot }) => format!("vigrid_auto_pick_level_{page}_{slot}"),
            Self::OpenPick(Pick::Bag { field, index: 0, .. } | Pick::Heal { field, .. }) => format!("vigrid_auto_pick_{field}"),
            Self::OpenPick(Pick::Bag { field, index, .. }) => format!("vigrid_auto_pick_{field}_{index}"),
            Self::Pick(id) => format!("vigrid_auto_picker_{id}"),
            Self::PickerSearch => "vigrid_auto_picker_search".into(),
            Self::PickerClose => "vigrid_auto_picker_close".into(),
            Self::SkillPage(page) => format!("vigrid_auto_skill_page_{page}"),
            Self::ItemList(store) => format!("vigrid_auto_list_{}", if store { "store" } else { "sell" }),
            Self::ListSet(store, slot, op, _) => format!("vigrid_auto_{}_{op}_{slot}", if store { "store" } else { "sell" }),
            Self::AskClear(store) => format!("vigrid_auto_{}_clear", if store { "store" } else { "sell" }),
            Self::PickerType(index) => format!("vigrid_auto_picker_type_{index}"),
            Self::OpenPick(Pick::AddItems { store }) => format!("vigrid_auto_add_{}", if store { "store" } else { "sell" }),
            Self::Rarity(choice) => format!("vigrid_auto_rarity_{choice}"),
            Self::LootType(index) => format!("vigrid_auto_loot_type_{index}"),
            Self::SkillLevel(page, slot, delta) => format!("vigrid_auto_skill_{}_{page}_{slot}", if delta < 0 { "minus" } else { "plus" }),
            Self::Title(_) | Self::Scroll(..) | Self::Window => return None,
        })
    }
}

/// How a row draws in `[x, y, w, h]` (window px).
type PaintRow<'a> = Box<dyn Fn(&mut Parts<Hit>, [i32; 4]) + 'a>;

/// One row of a tab: its height, the room after it, whether it's a section's band, and how it draws.
struct Row<'a> {
    h: i32,
    /// The least it may shrink to at the page's foot (a list box: three lines).
    min: i32,
    space: i32,
    band: bool,
    paint: PaintRow<'a>,
}

impl<'a> Row<'a> {
    fn new(h: i32, space: i32, paint: impl Fn(&mut Parts<Hit>, [i32; 4]) + 'a) -> Self {
        Self { h, min: h, space, band: false, paint: Box::new(paint) }
    }
}

/// Where the tabs go across `total`: Caravan's `vg_main_tab_layout` (label widths plus the icon and padding, what's
/// left shared out up to 14 px each). Too little room shrinks every tab alike, in proportion.
fn tab_slots(label_widths: &[i32], total: i32) -> Vec<[i32; 2]> {
    let n = label_widths.len() as f64;
    let fixed = TAB_PAD_LEFT + TAB_ICON + TAB_ICON_GAP + TAB_PAD_RIGHT;
    let need: f64 = label_widths.iter().map(|&w| f64::from(fixed + w)).sum();
    let room = f64::from(total) - f64::from(TAB_GAP) * (n - 1.0);
    let (extra, scale) = if need <= room { ((room - need) / n, 1.0) } else { (0.0, room / need) };
    let mut x = 0.0_f64;
    label_widths
        .iter()
        .map(|&label| {
            let tw = (f64::from(fixed + label) * scale + extra.min(f64::from(TAB_SPARE))).max(40.0);
            let slot = [x.round() as i32, (x + tw).round() as i32 - x.round() as i32];
            x += tw + f64::from(TAB_GAP);
            slot
        })
        .collect()
}

/// The section cards: from each band down to the last shown row before the next band, as (top, bottom).
fn card_spans(rows: &[Row], y: &[i32], page_h: i32) -> Vec<[i32; 2]> {
    let mut cards = Vec::new();
    let mut open: Option<[i32; 2]> = None;
    for (row, &at) in rows.iter().zip(y) {
        if row.band {
            cards.extend(open.take());
            if at >= 0 {
                open = Some([at + lay::BAND_H - 1, at + row.h]);
            }
            continue;
        }
        if at < 0 {
            continue;
        }
        // Rows under a band above the page: the card runs from the page's top.
        let card = open.get_or_insert([-4, at]);
        card[1] = at + row.h + row.space - 2;
    }
    cards.extend(open);
    cards.into_iter().map(|[top, bottom]| [top, bottom.min(page_h + 4)]).collect()
}

pub struct Window {
    pub frame: Frame,
    /// The scroll bar the mouse holds.
    held_bar: Option<HeldBar>,
    pub session: Session,
    pub profiles: Profiles,
    pub log: AutoLog,
    pub locks: RowLocks,
    pub hunt: Hunt,
    pub offline: Offline,
    /// The farm map as the server names it, and its name for players.
    offline_place: (String, String),
    /// A web page a click asked for.
    page: Option<&'static str>,
    sell_now: SellNow,
    learned: LearnedAsks,
    pub tab: usize,
    /// Each tab's first row shown.
    first: [usize; 9],
    /// The monsters just ticked whose kind the server was asked for (`db mob`): the request and the monster.
    kinds_asked: Vec<(u16, i32)>,
    /// The monsters whose picture is there to draw, and whether the data has one.
    pub faces: HashMap<u16, bool>,
    /// Each box's first line shown.
    tops: HashMap<Scroll, usize>,
    /// The question asked, if any: it takes every click in the window until answered.
    pub confirm: Option<Question>,
    /// The Sell & Store tab shows the Store List.
    pub store_list: bool,
    /// The Add Items picker's type tab, per list.
    add_type: [usize; 2],
    pub picker: Option<Picker>,
    /// The Skill tab's page (`SKILL_PAGES`).
    pub skill_page: usize,
    pub focus: Option<Focus>,
    /// What's typed in a number box.
    typed: String,
    epoch: u64,
    open_epoch: u64,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            frame: Frame::new([140.0, 40.0], WIDTH),
            held_bar: None,
            session: Session::default(),
            profiles: Profiles::default(),
            log: AutoLog::default(),
            locks: RowLocks::default(),
            hunt: Hunt::default(),
            offline: Offline::default(),
            offline_place: Default::default(),
            page: None,
            sell_now: SellNow::default(),
            learned: LearnedAsks::default(),
            tab: 0,
            first: [0; 9],
            kinds_asked: Vec::new(),
            faces: HashMap::new(),
            tops: HashMap::new(),
            confirm: None,
            store_list: false,
            add_type: [0; 2],
            picker: None,
            skill_page: 0,
            focus: None,
            typed: String::new(),
            epoch: 0,
            open_epoch: 0,
        }
    }
}

impl Window {
    pub fn open(&mut self) {
        self.frame.open = true;
        self.frame.minimized = false;
    }

    /// Closes the window with its picker and question, as Caravan's popups close with it: a question left open
    /// would fire on the next click after reopening.
    pub fn close(&mut self) {
        self.frame.open = false;
        self.focus = None;
        self.picker = None;
        self.confirm = None;
    }

    /// The Quick bar's Config: closes an open window, else opens it.
    pub fn toggle(&mut self) {
        if self.frame.open { self.close() } else { self.open() }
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

    /// A reply from the bridge that the Database didn't take: `[vgauto] open` opens the window, the Profiles' own go
    /// to them, the rest to the session.
    pub fn heard(&mut self, reply: &crate::vigrid::Reply, io: &mut dyn Io) {
        if reply.req_id == 0 && reply.lines.iter().any(|line| line == "[vgauto] open") {
            self.open();
        }
        if reply.req_id == 0 {
            for line in &reply.lines {
                if line.starts_with("[vgauto] hello ok") {
                    self.hunt.reset();
                    self.offline.reset();
                }
                // Right behind the hello: how the last Offline Farm went.
                self.offline.on_summary(line);
            }
        }
        // Another tab's state: the `mapok` of an offline line isn't Auto's.
        let apart =
            |line: &String| ["offline", "mvphunt ", "mvprow "].iter().any(|head| line.strip_prefix("[vgauto] ").is_some_and(|rest| rest.starts_with(head)));
        if let Some(at) = self.kinds_asked.iter().position(|&(request, _)| request == reply.req_id) {
            let (_, id) = self.kinds_asked.remove(at);
            self.ask_filter(id, &reply.lines);
        } else if self.profiles.owns(reply.req_id) {
            self.profiles.on_reply(reply, &mut self.session, &mut self.log, io);
        } else if self.offline.owns(reply.req_id) {
            self.offline.on_reply(reply.req_id, &reply.lines);
        } else if self.hunt.owns(reply.req_id) {
            self.hunt.on_reply(reply.req_id, &reply.lines, io.now());
        } else if !reply.lines.iter().any(apart) {
            self.session.on_reply(reply, io.now());
        }
    }

    /// Every tick, after the replies: the session's refresh while open, the Profiles, the Log, what the shown tab
    /// reads.
    pub fn tick(&mut self, ready: bool, io: &mut dyn Io) {
        self.session.on_bridge_state(ready);
        self.session.tick(self.frame.open, io);
        if self.session.take_close_request() {
            self.close();
        }
        if self.session.epoch() != self.epoch {
            self.epoch = self.session.epoch();
            self.locks.clear();
            self.kinds_asked.clear();
            self.learned.reset();
            self.focus = None;
            self.confirm = None;
            self.close_picker();
        }
        self.profiles.tick(&self.session, io);
        self.log.observe(&self.session);
        if self.session.open_epoch() != self.open_epoch {
            self.open_epoch = self.session.open_epoch();
            self.hunt.forget();
            self.offline.forget();
        }
        let shown = |tab| ready && self.frame.open && !self.frame.minimized && self.tab == tab;
        let (hunt, offline) = (shown(7), shown(8));
        self.hunt.tick(ready && self.frame.open, hunt, io);
        self.offline.tick(offline, io);
        // After `observe`, which empties the Log for a new session.
        for note in self.offline.take_notes().into_iter().chain(self.hunt.take_notes()) {
            self.log.add(&note);
        }
        let now = io.now();
        let session = &self.session;
        self.locks.release(|id| session.get_waiting(id), now);
        self.sell_now.tick(&self.session.model, now);
        if self.frame.open && !self.frame.minimized {
            self.wants(io);
        }
    }

    /// The maps the two last tabs show get their names for players.
    pub fn name_maps(&mut self, name: impl Fn(&str) -> Option<String>) {
        if let Some(status) = self.offline.status.as_ref().filter(|status| status.map != self.offline_place.0) {
            self.offline_place = (status.map.clone(), name(&status.map).unwrap_or_default());
        }
        self.hunt.name_maps(name);
    }

    /// The web page a click asked for, once.
    pub fn take_page(&mut self) -> Option<&'static str> {
        self.page.take()
    }

    fn hunt_click(&mut self, op: HuntOp, io: &mut dyn Io) {
        match op {
            HuntOp::Act => self.hunt.act(io),
            HuntOp::Search => self.focus = Some(Focus::HuntSearch),
            HuntOp::NoSearch => {
                self.hunt.search.clear();
                self.focus = Some(Focus::HuntSearch);
                self.tops.remove(&Scroll::Hunt);
            }
            HuntOp::Filter(filter) => {
                self.hunt.filter = filter;
                self.tops.remove(&Scroll::Hunt);
            }
            HuntOp::TickShown => self.hunt.tick_shown(io),
            HuntOp::Clear => self.hunt.clear(io),
            HuntOp::Region(region) => self.hunt.turn(region),
            HuntOp::Group(region) => self.hunt.tick_group(region, io),
            HuntOp::Tick(idx) => self.hunt.tick_idx(idx, io),
        }
    }

    fn offline_click(&mut self, op: OfflineOp) {
        use crate::vigrid::auto_offline::{end_text, unix_now};
        match op {
            OfflineOp::Start => {
                let map = if self.offline_place.1.is_empty() { &self.offline_place.0 } else { &self.offline_place.1 };
                let end = end_text(self.offline.end(unix_now()));
                self.confirm = Some(Question {
                    text: format!("Start Offline Farm? Your game will close. Your character keeps farming at {map} until {end} or until a rule stops it."),
                    yes: "Yes, start",
                    no: "Cancel",
                    then: Then::OfflineStart,
                });
            }
            OfflineOp::Dismiss => self.offline.summary = None,
            OfflineOp::Vip => self.page = Some(VIP_PAGE),
        }
    }

    /// What the shown tab reads: its lists and bags (the session spaces them 2 s apart), learned levels.
    fn wants(&mut self, io: &mut dyn Io) {
        use crate::vigrid::auto_model::{SKILL_PAGES, list, slot_view};
        if let Some(picker) = &self.picker {
            match picker.pick {
                Pick::Skill { page, .. } => {
                    let page = &SKILL_PAGES[page];
                    self.session.want_list(page.pick_a, 0, io);
                    if page.pick_b >= 0 {
                        self.session.want_list(page.pick_b, 0, io);
                    }
                }
                Pick::Level { .. } => {}
                Pick::Bag { bag, .. } => self.session.want_bag(bag, io),
                Pick::Heal { list, .. } => self.session.want_list(list, 0, io),
                Pick::AddItems { store } => {
                    let kind = crate::vigrid::auto_model::itemlist_kind(store).inv_kind;
                    self.session.want_list(kind, self.add_type[usize::from(store)] as i32, io);
                }
            }
        }
        if self.tab == 2 {
            // The slot list names the skills; `lv <id>` tells how far each level can go (paced).
            let page = &SKILL_PAGES[self.skill_page];
            self.session.want_list(page.slot_list, 0, io);
            let now = io.now();
            for slot in 1..=page.slots {
                let view = slot_view(&self.session.model, page, slot);
                if view.filled && !view.pending && self.learned.want(&self.session.model, view.skill_id, now) {
                    self.session.query(&format!("lv {}", view.skill_id), io);
                }
            }
        }
        if self.tab == 6 {
            self.session.want_list(crate::vigrid::auto_model::itemlist_kind(self.store_list).list_kind, 0, io);
        }
        if self.tab == 4 {
            self.session.want_list(list::ITEMSLOT, 0, io);
        }
        if self.tab == 3 {
            // The slot lists name the items and skills.
            for kind in [list::POTIONSLOT, list::HEALSKILL, list::SUPPHEALSKILL] {
                self.session.want_list(kind, 0, io);
            }
        }
        if self.tab == 1 {
            for kind in [list::MAPMOBS, list::TARGETMONSTERS, list::EXCLUDED] {
                self.session.want_list(kind, 0, io);
            }
        }
        if self.tab == 0 {
            // The roster names targets: read it when a shown one has no name yet.
            let model = &self.session.model;
            let target = self.session.get("target_mob", 0, 0);
            let unnamed = self.log.entries().iter().map(|entry| entry.mob).chain([target]).any(|mob| mob != 0 && model.mob_name(mob).is_empty());
            if unnamed {
                self.session.want_list(list::MAPMOBS, 0, io);
            }
        }
    }

    fn set(&mut self, field: &str, value: i32, index: i32, io: &mut dyn Io) {
        self.session.set(field, value, index, io);
        if field == "target_clear" {
            let left = if index == 0 { 0 } else { self.session.get("target_count", 0, 0) - 1 };
            self.targets_left(left, false, io);
        }
    }

    /// The target list has `left` species now, after a tick (`added`) or a removal. A tick means "only these", so Target
    /// Monsters goes to Selected with it; with the last one gone it's All again, or Auto would find nothing to fight.
    fn targets_left(&mut self, left: i32, added: bool, io: &mut dyn Io) {
        // Counted here as well: the next click may come before the re-read.
        if let Some(count) = self.session.model.kv.get_mut("target_count") {
            *count = left.max(0);
        }
        let mode = if added { 1 } else { 0 };
        if (added || left <= 0) && self.session.get("target_mode", 0, 0) != mode {
            self.session.set("target_mode", mode, 0, io);
        }
    }

    /// What kind of monster `id` is came in (`lines`): when it's ticked and the Monster filter leaves that kind out, asks
    /// whether to let it in.
    fn ask_filter(&mut self, id: i32, lines: &[String]) {
        use crate::vigrid::auto_model::list;
        use crate::vigrid::db_model::{field, parse_page};
        let page = parse_page(lines);
        let (filter, kind) = match field(&page.head, 11) {
            "mvp" => ("filter_mvp", "an MVP, and MVP / Bosses"),
            "boss" => ("filter_mini", "a mini-boss, and Mini-Bosses"),
            "normal" => ("filter_normal", "a normal monster, and Normal Monsters"),
            _ => return,
        };
        let ticked = self.session.model.list(list::MAPMOBS).iter().any(|row| row.id == id && row.flag != 0);
        if page.kind != "mob" || !ticked || !self.frame.open || self.confirm.is_some() || self.session.get(filter, 1, 0) != 0 {
            return;
        }
        self.confirm = Some(Question {
            text: format!("{} is {kind} is OFF in the Monster filter, so Auto won't fight it. Turn it on?", field(&page.head, 1)),
            yes: "Turn it on",
            no: "Leave it off",
            then: Then::Set(filter, 1, 0),
        });
    }

    /// The monsters of this map's list, for their pictures (`faces`); none while it isn't shown.
    pub fn faces_wanted(&self) -> Vec<u16> {
        use crate::vigrid::auto_model::list;
        let shown = self.frame.open && !self.frame.minimized && self.tab == TARGET_TAB;
        self.session.model.list(list::MAPMOBS).iter().filter(|_| shown).filter_map(|row| u16::try_from(row.id).ok()).collect()
    }

    /// How many species are on the target list, and whether Auto fights only those; as last read.
    pub fn target_list(&self) -> [i32; 2] {
        ["target_count", "target_mode"].map(|field| self.session.get(field, 0, 0))
    }

    pub fn typing(&self) -> bool {
        self.focus.is_some()
    }

    pub fn type_text(&mut self, text: &str) {
        match self.focus {
            Some(Focus::Number(_)) => {
                self.typed.extend(text.chars().filter(|&character| character.is_ascii_digit() || character == '-').take(11 - self.typed.len().min(11)))
            }
            Some(Focus::ProfileName) => {
                let name = format!("{}{text}", self.profiles.name);
                self.profiles.set_name(&name);
            }
            Some(Focus::Search) => {
                if let Some(picker) = &mut self.picker {
                    picker.search.extend(text.chars().filter(|character| !character.is_control()).take(40usize.saturating_sub(picker.search.chars().count())));
                    self.tops.remove(&Scroll::Picker);
                }
            }
            Some(Focus::HuntSearch) => {
                let search = &mut self.hunt.search;
                search.extend(text.chars().filter(|character| !character.is_control()).take(40usize.saturating_sub(search.chars().count())));
                self.tops.remove(&Scroll::Hunt);
            }
            None => {}
        }
    }

    pub fn backspace(&mut self) {
        match self.focus {
            Some(Focus::Number(_)) => {
                self.typed.pop();
            }
            Some(Focus::ProfileName) => {
                let mut name = self.profiles.name.clone();
                name.pop();
                self.profiles.set_name(&name);
            }
            Some(Focus::Search) => {
                if let Some(picker) = &mut self.picker {
                    picker.search.pop();
                }
            }
            Some(Focus::HuntSearch) => {
                self.hunt.search.pop();
                self.tops.remove(&Scroll::Hunt);
            }
            None => {}
        }
    }

    /// Enter: a number is sent, a name submitted.
    pub fn enter(&mut self, io: &mut dyn Io) {
        match self.focus {
            Some(Focus::ProfileName) => {
                self.profiles.submit_name(&self.session, io);
                if !matches!(self.profiles.edit, crate::vigrid::auto_session::Edit::Save | crate::vigrid::auto_session::Edit::Rename) {
                    self.focus = None;
                }
            }
            Some(Focus::Search) => {}
            _ => self.blur(io),
        }
    }

    fn close_picker(&mut self) {
        self.picker = None;
        if self.focus == Some(Focus::Search) {
            self.focus = None;
        }
    }

    /// A picker's line was clicked: what it picks is set (unless it's what's there), and the picker closes.
    fn pick(&mut self, id: i32, io: &mut dyn Io) {
        use crate::vigrid::auto_model::{SKILL_PAGES, slot_view};
        let Some(picker) = &self.picker else { return };
        match picker.pick {
            Pick::Skill { page, slot } => {
                let page = &SKILL_PAGES[page];
                // Re-picking what the slot holds would only reset its level to Auto.
                if id != slot_view(&self.session.model, page, slot).skill_id {
                    self.set(page.slot_field, id, slot, io);
                }
            }
            Pick::Level { page, slot } => {
                let page = &SKILL_PAGES[page];
                let view = slot_view(&self.session.model, page, slot);
                if view.filled && !view.pending && id != view.level {
                    self.set(page.lv_field, id, slot, io);
                }
            }
            Pick::Bag { field, index, list, row, .. } => {
                if id != crate::vigrid::auto_model::item_view(&self.session.model, field, index, list, row).id {
                    self.set(field, id, index, io);
                }
            }
            Pick::Heal { field, list } => {
                if id >= 0 && id != crate::vigrid::auto_model::heal_view(&self.session.model, field, list).id {
                    self.set(field, id, 0, io);
                }
            }
            // Stays open: items are added one a click.
            Pick::AddItems { store } => {
                self.set(&crate::vigrid::auto_model::itemlist_field(store, "add"), id, 0, io);
                return;
            }
        }
        // ponytail: Caravan keeps a picked picker dead for a double click's time so the second press can't land on
        // the window under it; the game's clicks come one a release, so it just closes.
        self.close_picker();
    }

    /// Esc while typing: a number box lets go unsent, the name editor closes.
    pub fn escape(&mut self) {
        if self.focus == Some(Focus::ProfileName) {
            self.profiles.cancel_edit();
        }
        if self.focus == Some(Focus::Search) {
            self.picker = None;
        }
        self.focus = None;
        self.typed.clear();
    }

    /// Every click first: a number typed is sent (junk never is), as Caravan's boxes do on focus loss, and every box
    /// lets the keys go; a click on one takes them back.
    pub fn blur(&mut self, io: &mut dyn Io) {
        if let Some(Focus::Number(num)) = self.focus
            && let Some(value) = lay::parse_number_entry(&self.typed)
        {
            match num.field {
                // Auto Buy's: kept in range, and the row waits for its re-read (locked by its slot).
                "buy_below" | "buy_amount" => {
                    let value = if num.field == "buy_below" { lay::clamp_buy_below(value) } else { lay::clamp_buy_amount(value) };
                    self.set(num.field, value, num.index, io);
                    self.locks.lock(num.index, self.session.last_get_id(), io.now());
                }
                _ => self.set(num.field, value, num.index, io),
            }
        }
        self.focus = None;
        self.typed.clear();
    }

    fn layout(&self, state: State) -> lay::Layout {
        lay::layout(!self.session.banner().is_empty(), lay::connection_text(state).is_some())
    }

    /// The page's room: from the body's top padding to its bottom padding.
    fn page(layout: &lay::Layout) -> [i32; 2] {
        let shift = active_shift();
        let top = layout.body_y - shift + lay::BODY_PAD_Y;
        [top, layout.body_bottom - shift - lay::BODY_PAD_Y - top]
    }

    /// The shown tab's rows laid out on its page from `first`.
    fn lay_rows(rows: &[Row], first: usize, page_h: i32) -> lay::RowLayout {
        let heights: Vec<i32> = rows.iter().map(|row| row.h + row.space).collect();
        let mins: Vec<i32> = rows.iter().map(|row| row.min + row.space).collect();
        let gaps: Vec<i32> = rows.iter().map(|row| if row.band { 4 + lay::SPACING } else { 0 }).collect();
        lay::layout_rows(&heights, &mins, &gaps, &vec![true; rows.len()], first, page_h)
    }

    /// Every part, in window px, in drawing order.
    fn parts(&self, font: &Font, state: State, pointer: [f32; 2]) -> Vec<Part<Hit>> {
        let is_glass = crate::window::glass();
        let shift = active_shift();
        // Under a picker or a question nothing lights up.
        let covered = self.picker.is_some() || self.confirm.is_some();
        let mut p = Parts::new(font, if covered { [-1.0; 2] } else { pointer });
        let y = |dll: i32| dll - shift;
        // The window's own background under the client's title bar (TechWindow draws the outer frame under Glass).
        if !is_glass {
            let top = TITLE_HEIGHT as i32;
            p.framed([0, top - 1, lay::W, HEIGHT as i32 - top + 1], WINDOW_BG, BORDER);
        }
        // The banner art 1:1 inside its gold chamfered border (Glass) or classic border.
        if is_glass {
            p.glass_card([BANNER_X - 3, y(lay::BANNER_Y) - 3, BANNER_W + 6, BANNER_H + 6], true);
        } else {
            p.fill(BANNER_X - 1, y(lay::BANNER_Y) - 1, BANNER_W + 2, BANNER_H + 2, BORDER);
        }
        p.image([BANNER_X, y(lay::BANNER_Y), BANNER_W, BANNER_H], BANNER.into());
        let layout = self.layout(state);
        if !self.session.banner().is_empty() {
            let rect = [PAD_X, y(layout.strip_y), CONTENT_W, lay::strip_h()];
            p.framed(rect, MESSAGE_FILL, DANGER);
            let text = p.fit(self.session.banner(), CONTENT_W - 24);
            p.text(PAD_X + 12, y(layout.strip_y) + (lay::strip_h() - SMALL_H) / 2 + 1, &text, MESSAGE_TEXT);
        }
        if let Some(text) = lay::connection_text(state) {
            p.text(PAD_X, y(layout.line_y), text, DANGER);
        }
        // The body: recessed dark glass under Glass, white with border otherwise; tabs on its top edge.
        let body_y = y(layout.body_y);
        if is_glass {
            p.glass_card([PAD_X, body_y, CONTENT_W, layout.body_bottom - layout.body_y], false);
        } else {
            p.framed([PAD_X, body_y, CONTENT_W, layout.body_bottom - layout.body_y], PANEL, BORDER);
        }
        self.tabs(&mut p, y(layout.tab_y));
        let [page_top, page_h] = Self::page(&layout);
        let rows = tabs::rows(self, font);
        let first = self.first[self.tab];
        let laid = Self::lay_rows(&rows, first, page_h);
        // The cards' outlines under the rows, from their band down.
        for [card_top, bottom] in card_spans(&rows, &laid.y, page_h) {
            if is_glass {
                // Keep a clean 4 px gutter on the right for the slim scrollbar so it never overlaps the gold card border.
                let (x, w) = (ROWS_X - 5, ROW_W + 6);
                let top = (page_top + card_top - lay::BAND_H + 1).max(page_top - 4);
                let bot = (page_top + bottom + 3).min(page_top + page_h + 2);
                p.glass_card([x, top, w, (bot - top).max(8)], true);
            } else {
                let (x, w) = (ROWS_X - 6, ROW_W + 12);
                let (top, bottom) = (page_top + card_top.max(-4), page_top + bottom);
                p.fill(x, top, 1, bottom - top, CARD_OUTLINE);
                p.fill(x + w - 1, top, 1, bottom - top, CARD_OUTLINE);
                if bottom <= page_top + page_h {
                    p.fill(x, bottom - 1, w, 1, CARD_OUTLINE);
                }
            }
        }
        for (i, ((row, &at), &h)) in rows.iter().zip(&laid.y).zip(&laid.h).enumerate() {
            if at >= 0 {
                // Under Glass, draw clean inset row dividers strictly between sibling setting rows (never colliding with card borders).
                if is_glass && !row.band && i > 0 && !rows[i - 1].band && laid.y[i - 1] >= 0 && row.h >= lay::ICON {
                    p.fill(ROWS_X + 4, page_top + at - 2, ROW_W - 10, 1, ROW_SEPARATOR);
                }
                (row.paint)(&mut p, [ROWS_X, page_top + at, ROW_W, row.h.min(h - row.space)]);
            }
        }
        if laid.max_first > 0 {
            let shown = laid.y.iter().filter(|&&at| at >= 0).count().max(1);
            let sb_x = if is_glass { ROWS_X + ROW_W + 3 } else { ROWS_X + ROW_W + 1 };
            let sb_w = if is_glass { SCROLL_W - 4 } else { SCROLL_W - 2 };
            p.scroll_bar(sb_x, page_top, sb_w, page_h, first.min(laid.max_first), shown, laid.max_first + shown);
        }
        if let Some(picker) = &self.picker {
            p.pointer = if self.confirm.is_none() { pointer } else { [-1.0; 2] };
            tabs::picker(&mut p, self, picker);
        }
        if let Some(ask) = &self.confirm {
            p.pointer = pointer;
            Self::ask(&mut p, ask);
        }
        p.parts
    }

    /// The question over the middle of the window; nothing under it takes clicks.
    fn ask(p: &mut Parts<Hit>, ask: &Question) {
        let is_glass = crate::window::glass();
        let win_h = window_height() as i32;
        p.above();
        p.hit([0, TITLE_HEIGHT as i32, lay::W, win_h], Hit::Window, None);
        let lines = crate::vigrid::text_wrap::wrap_px(&ask.text, ASK_WRAP, &|piece| p.width(piece));
        let h = ASK_TITLE_H + lay::PAD_Y + lines.len() as i32 * lay::FONT + lay::SPACING + lay::BUTTON_H + lay::PAD_Y;
        let (x, y) = ((lay::W - ASK_W) / 2, (win_h - h) / 2);
        if is_glass {
            p.glass_card([x, y, ASK_W, h], true);
            p.glass_section([x + 2, y + 2, ASK_W - 4, ASK_TITLE_H]);
            p.bold(x + PAD_X, y + (ASK_TITLE_H - SMALL_H) / 2 + 2, "VIGRID AUTO", SECTION_TITLE);
        } else {
            p.framed([x, y, ASK_W, h], PANEL, BORDER);
            p.fill(x + 1, y + 1, ASK_W - 2, ASK_TITLE_H - 1, NAVY);
            p.bold(x + PAD_X, y + (ASK_TITLE_H - SMALL_H) / 2 + 1, TITLE, WHITE);
        }
        let text_y = y + ASK_TITLE_H + lay::PAD_Y;
        for (i, line) in lines.iter().enumerate() {
            p.text(x + PAD_X, text_y + i as i32 * lay::FONT, line, TEXT);
        }
        let button_y = text_y + lines.len() as i32 * lay::FONT + lay::SPACING;
        let yes_w = p.width(ask.yes) + 24;
        let yes_rect = [x + PAD_X, button_y, yes_w, lay::BUTTON_H];
        if is_glass {
            p.glass_button(yes_rect, true, false, p.hovered(yes_rect), true);
        } else {
            p.framed(yes_rect, if p.hovered(yes_rect) { ACCENT_HIGH } else { ACCENT }, ACCENT);
        }
        p.centred(yes_rect, ask.yes, WHITE, true);
        p.hit(yes_rect, Hit::Answer(true), None);
        tabs::button(p, [x + PAD_X + yes_w + lay::SPACING, button_y, p.width(ask.no) + 24, lay::BUTTON_H], ask.no, Some(Hit::Answer(false)));
    }

    fn tabs(&self, p: &mut Parts<Hit>, tab_y: i32) {
        let is_glass = crate::window::glass();
        let labels: Vec<i32> = TABS.iter().map(|(label, _)| p.bold_width(label)).collect();
        for (i, ([x, w], (label, icon))) in tab_slots(&labels, CONTENT_W).into_iter().zip(TABS).enumerate() {
            let (x, selected) = (PAD_X + x, i == self.tab);
            if is_glass {
                let rect = [x, tab_y + 1, w, TAB_H - 3];
                let hovered = !selected && p.hovered(rect);
                p.glass_tab(rect, selected, hovered);
                if !selected {
                    p.hit(rect, Hit::Tab(i), None);
                }
                let content = TAB_PAD_LEFT + TAB_ICON + TAB_ICON_GAP + labels[i] + TAB_PAD_RIGHT;
                let icon_x = x + TAB_PAD_LEFT + ((w - content) / 2).max(0);
                let icon_y = rect[1] + (rect[3] - TAB_ICON) / 2;
                if icon == 0 {
                    p.glass_crosshair([icon_x + 2, icon_y + 2, 16, 16]);
                } else {
                    p.icon(icon_x, icon_y, TAB_ICON, icon);
                }
                let label_x = icon_x + TAB_ICON + TAB_ICON_GAP;
                let shown = p.fit(label, x + w - label_x - 3);
                p.bold(label_x, rect[1] + (rect[3] - SMALL_H) / 2 + 1, &shown, if selected { WHITE } else { TEXT });
                continue;
            }
            let face = if selected { 0 } else { TAB_DROP };
            let rect = [x, tab_y + face, w, TAB_H - face + 1];
            if selected {
                p.fill(x, tab_y, w, TAB_H + 1, PANEL);
                p.fill(x, tab_y, w, 3, ACCENT);
                p.fill(x, tab_y, 1, TAB_H, BORDER);
                p.fill(x + w - 1, tab_y, 1, TAB_H, BORDER);
            } else {
                p.framed([x, tab_y + face, w, TAB_H - face], if p.hovered(rect) { TAB_TOP } else { TAB_BOTTOM }, BORDER);
                p.hit(rect, Hit::Tab(i), None);
            }
            let content = TAB_PAD_LEFT + TAB_ICON + TAB_ICON_GAP + labels[i] + TAB_PAD_RIGHT;
            let icon_x = x + TAB_PAD_LEFT + ((w - content) / 2).max(0);
            let icon_y = tab_y + (face + TAB_H) / 2 - TAB_ICON / 2;
            if icon == 0 {
                crosshair(p, icon_x + TAB_ICON / 2, icon_y + TAB_ICON / 2);
            } else {
                p.icon(icon_x, icon_y, TAB_ICON, icon);
            }
            let label_x = icon_x + TAB_ICON + TAB_ICON_GAP;
            let shown = p.fit(label, x + w - label_x - 1);
            p.bold(label_x, tab_y + (face + TAB_H) / 2 - SMALL_H / 2, &shown, if selected { NAVY } else { TEXT });
        }
    }

    pub fn hit(&self, cursor: [f32; 2], font: &Font, state: State) -> Option<Hit> {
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
        Some(hit_at(&self.parts(font, state, local), local).unwrap_or(Hit::Window))
    }

    /// The hover text under the pointer, if any.
    pub fn tip_at(&self, cursor: [f32; 2], font: &Font, state: State) -> Option<String> {
        let local = self.local_pos(cursor).filter(|_| !self.frame.minimized)?;
        tip_at(self.parts(font, state, local), local)
    }

    /// A click on `hit`.
    pub fn click(&mut self, hit: Hit, io: &mut dyn Io) {
        match hit {
            Hit::Title(TitleHit::Close) => self.close(),
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Tab(tab) => self.tab = tab,
            Hit::Set(field, value, index) => self.set(field, value, index, io),
            Hit::NumBox(num) => {
                self.focus = Some(Focus::Number(num));
                self.typed.clear();
            }
            Hit::Step(num, delta) => {
                let value = (self.session.get(num.field, 0, num.index) + delta).clamp(num.lo, num.hi);
                self.set(num.field, value, num.index, io);
            }
            Hit::Profile(op, slot) => self.profile(op, slot, io),
            Hit::ProfileName => self.focus = Some(Focus::ProfileName),
            Hit::Toggle(kind, id) => {
                // The tick shows at once; the re-read confirms it.
                self.session.toggle_list_flag(kind, id);
                self.set("target_toggle", id, 0, io);
                let added = self.session.model.list(kind).iter().any(|row| row.id == id && row.flag != 0);
                let left = self.session.get("target_count", 0, 0) + if added { 1 } else { -1 };
                self.targets_left(left, added, io);
                // One the Monster filter leaves out would never be fought: its kind says so when it comes.
                let all = ["filter_normal", "filter_mini", "filter_mvp"].iter().all(|field| self.session.get(field, 1, 0) != 0);
                if added && !all && self.session.connected() {
                    self.kinds_asked.extend(io.send(&crate::vigrid::db_model::req_mob(id)).map(|request| (request, id)));
                }
            }
            Hit::Remove(field, slot, lock) => {
                self.set(field, 0, slot, io);
                self.locks.lock(lock, self.session.last_get_id(), io.now());
            }
            Hit::Ask(ask) => self.confirm = Some(ask.into()),
            Hit::AskClear(store) => {
                let count = crate::vigrid::auto_model::itemlist_rows(&self.session.model, store).len();
                let word = if store { "Store" } else { "Sell" };
                self.confirm = Some(Question {
                    text: format!("Remove all {count} items from your {word} List? Auto {word} will do nothing until you add items again."),
                    yes: "Yes, clear all",
                    no: "No, keep them",
                    then: Then::Set(if store { "store_clear" } else { "sell_clear" }, 0, 0),
                });
            }
            Hit::Answer(yes) => {
                match (yes, self.confirm.as_ref().map(|ask| ask.then)) {
                    (true, Some(Then::Set(field, value, index))) => self.set(field, value, index, io),
                    (true, Some(Then::OfflineStart)) => self.offline.start(io),
                    (true, Some(Then::SellNow)) => {
                        if !self.sell_now.waiting() {
                            self.sell_now.start(self.session.model.sold_seq, io.now());
                            self.set("sell_now", 1, 0, io);
                        }
                    }
                    _ => {}
                }
                self.confirm = None;
            }
            Hit::ItemList(store) => self.store_list = store,
            Hit::ListSet(store, slot, op, item) => {
                use crate::vigrid::auto_session::lock_key;
                self.set(&crate::vigrid::auto_model::itemlist_field(store, op), item, 0, io);
                let key = if store { lock_key::STORE } else { lock_key::SELL } + slot;
                self.locks.lock(key, self.session.last_get_id(), io.now());
            }
            Hit::PickerType(index) => {
                if let Some(Picker { pick: Pick::AddItems { store }, .. }) = self.picker {
                    self.add_type[usize::from(store)] = index;
                    self.tops.remove(&Scroll::Picker);
                    self.focus = Some(Focus::Search);
                }
            }
            Hit::OpenPick(pick) => {
                self.picker = Some(Picker { pick, search: String::new() });
                self.tops.remove(&Scroll::Picker);
                self.focus = Some(Focus::Search);
            }
            Hit::Pick(id) => {
                self.pick(id, io);
                // The Add Items picker stays open, still searching.
                if self.picker.is_some() {
                    self.focus = Some(Focus::Search);
                }
            }
            Hit::PickerSearch => self.focus = Some(Focus::Search),
            Hit::PickerClose => self.close_picker(),
            Hit::SkillPage(page) => {
                self.skill_page = page;
                self.first[2] = 0;
            }
            Hit::SkillLevel(page, slot, delta) => {
                use crate::vigrid::auto_model::{SKILL_PAGES, slot_view};
                let page = &SKILL_PAGES[page];
                let view = slot_view(&self.session.model, page, slot);
                let learned = if view.filled { self.session.model.learned_level(view.skill_id) } else { -1 };
                if view.filled && !view.pending && learned >= 0 {
                    let level = crate::vigrid::auto_model::clamp_level(view.level + delta, learned);
                    if level != view.level {
                        self.set(page.lv_field, level, slot, io);
                    }
                }
            }
            Hit::Rarity(choice) => {
                use crate::vigrid::auto_model::{Rarity, percent_start, rarity_ops};
                let rate = self.session.get("pickup_rate", 100, 0);
                for op in rarity_ops(Rarity::from_index(choice), percent_start(rate)) {
                    self.set(op.field, op.value, 0, io);
                }
            }
            Hit::LootType(index) => {
                let (mode, mask) = (self.session.get("pickup_mode", 1, 0), self.session.get("pickup_types", 0, 0));
                for op in crate::vigrid::auto_model::loot_toggle_ops(mode, mask, index) {
                    self.set(op.field, op.value, 0, io);
                }
            }
            Hit::Hunt(op) => self.hunt_click(op, io),
            Hit::Offline(op) => self.offline_click(op),
            Hit::Scroll(..) | Hit::Window => {}
        }
    }

    fn profile(&mut self, op: ProfileOp, slot: i32, io: &mut dyn Io) {
        let (profiles, session) = (&mut self.profiles, &self.session);
        match op {
            ProfileOp::Load => profiles.click_load(slot, session, io),
            ProfileOp::Save => profiles.click_save(slot, session),
            ProfileOp::Rename => profiles.click_rename(slot, session),
            ProfileOp::Delete => profiles.click_delete(slot, session),
            ProfileOp::Ok => profiles.submit_name(session, io),
            ProfileOp::Cancel => profiles.cancel_edit(),
            ProfileOp::Yes => profiles.confirm_yes(session, io),
            ProfileOp::No => profiles.confirm_no(),
        }
        use crate::vigrid::auto_session::Edit;
        self.focus = matches!(profiles.edit, Edit::Save | Edit::Rename).then_some(Focus::ProfileName);
    }

    /// The wheel over the window: a box under the pointer scrolls a line a notch, else the body a row.
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32, font: &Font, state: State) {
        let Some(local) = self.local_pos(cursor).filter(|_| !self.frame.minimized) else { return };
        let layout = self.layout(state);
        let [_, page_h] = Self::page(&layout);
        let parts = self.parts(font, state, local);
        if self.confirm.is_some() {
            return;
        }
        let in_picker = |scroll: Scroll| self.picker.is_none() || scroll == Scroll::Picker;
        // A box under the pointer scrolls before the page does.
        let boxed = parts.iter().rev().find_map(|part| match part.hit {
            Some(Hit::Scroll(scroll, max)) if inside(part.rect, local) && in_picker(scroll) => Some((scroll, max)),
            _ => None,
        });
        if let Some((scroll, max)) = boxed {
            let top = self.tops.entry(scroll).or_default();
            let before = *top;
            let after = (*top as i32 + rows).clamp(0, i32::from(max)) as usize;
            *top = after;
            // Only consume the wheel when the inner list actually moved (or a modal picker is open);
            // empty lists and edge-reached lists chain cleanly to scroll the outer tab page.
            if after != before || self.picker.is_some() {
                return;
            }
        }
        if self.picker.is_some() {
            return;
        }
        let max = Self::lay_rows(&tabs::rows(self, font), 0, page_h).max_first;
        let first = &mut self.first[self.tab];
        *first = (*first as i32 + rows).clamp(0, max as i32) as usize;
    }

    /// A press at `cursor`: whether it took hold of a scroll bar.
    pub fn press_bar(&mut self, cursor: [f32; 2], font: &Font, state: State) -> bool {
        let Some(local) = self.local_pos(cursor).filter(|_| !self.frame.minimized) else { return false };
        self.held_bar = HeldBar::press(&self.parts(font, state, local), local);
        self.drag_bar(cursor, font, state);
        self.held_bar.is_some()
    }

    /// The pointer moved: a held bar's rows follow it.
    pub fn drag_bar(&mut self, cursor: [f32; 2], font: &Font, state: State) {
        let Some(held) = self.held_bar.filter(|_| self.frame.open && !self.frame.minimized) else { return };
        let [x, y] = self.frame.position;
        let rows = held.rows(&self.parts(font, state, held.at), cursor[1] - y);
        if rows != 0 {
            self.wheel([x + held.at[0], y + held.at[1]], rows, font, state);
        }
    }

    /// Lets the bar go: whether one was held.
    pub fn drop_bar(&mut self) -> bool {
        self.held_bar.take().is_some()
    }

    /// The icons the window shows now (GRF paths), so they're loaded before it's drawn.
    pub fn icon_paths(&self, font: &Font, items: &HashMap<u32, ItemInfo>, state: State) -> Vec<String> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        self.parts(font, state, [-1.0; 2])
            .into_iter()
            .filter_map(|part| match part.look {
                Some(Look::Icon(item)) => items.get(&item).map(|info| inventory::icon_path(info, true)),
                Some(Look::Image(path)) => Some(path),
                _ => None,
            })
            .collect()
    }

    /// The click targets, for the test driver: (name, [x, y, width, height] on screen).
    pub fn targets(&self, font: &Font, state: State) -> Vec<(String, [f32; 4])> {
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
        let mut targets = vec![("vigrid_auto_close".to_owned(), [x0 + close[0], y0 + close[1], close[2], close[3]])];
        let parts = self.parts(font, state, [-1.0; 2]);
        for (n, [x, y, w, h]) in thumbs(&parts).into_iter().enumerate() {
            targets.push((format!("vigrid_auto_bar_{n}"), [x0 + x as f32, y0 + y as f32, w as f32, h as f32]));
        }
        for part in parts {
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
        state: State,
        pointer: [f32; 2],
    ) {
        if !self.frame.open {
            return;
        }
        if crate::window::glass() {
            let h = if self.frame.minimized { crate::glass::TECH_HEADER_H } else { window_height() };
            glass.tech.draw_frame(layer, glass, self.frame.position, [WIDTH, h], "VIGRID AUTO", font.width("VIGRID AUTO"), self.frame.minimized, pointer);
            if self.frame.minimized {
                return;
            }
            let [x0, y0] = self.frame.position;
            let parts = self.parts(font, state, [pointer[0] - x0, pointer[1] - y0]);
            paint_glass(layer, parts, [x0, y0], &assets.colors, glass, icons, items, |layer| {
                layer.esc(crate::escape::WindowId::VigridAuto);
            });
            return;
        }
        title_bar(layer, &self.frame, WIDTH, TITLE, chrome, &assets.colors, assets.badge.as_ref(), pointer);
        if self.frame.minimized {
            return;
        }
        let [x0, y0] = self.frame.position;
        let parts = self.parts(font, state, [pointer[0] - x0, pointer[1] - y0]);
        paint(layer, parts, [x0, y0], &assets.colors, icons, items, |layer| {
            layer.esc(crate::escape::WindowId::VigridAuto);
        });
    }
}

/// The Target tab's icon: a red ring with four arms (Caravan's `vg_crosshair`, square here).
fn crosshair(p: &mut Parts<Hit>, cx: i32, cy: i32) {
    let r = 10;
    p.outline(cx - 6, cy - 6, 12, 12, CROSSHAIR);
    p.fill(cx - r, cy - 1, r - 3, 2, CROSSHAIR);
    p.fill(cx + 3, cy - 1, r - 3, 2, CROSSHAIR);
    p.fill(cx - 1, cy - r, 2, r - 3, CROSSHAIR);
    p.fill(cx - 1, cy + 3, 2, r - 3, CROSSHAIR);
    p.fill(cx - 1, cy - 1, 2, 2, CROSSHAIR);
}

/// The bridge's state as the window shows it (no bridge: retrying).
pub fn bridge_state(bridge: Option<&Bridge>) -> State {
    bridge.map_or(State::Connecting, Bridge::state)
}

pub struct Assets {
    colors: HashMap<u32, Texture>,
    /// The title bar's badge, if the GRF has it.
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
    let session = &window.session;
    serde_json::json!({
        "open": window.frame.open,
        "tab": TABS[window.tab].0,
        "connected": session.connected(),
        "banner": session.banner(),
        "status": session.model.status_line(),
        "confirm": window.confirm.as_ref().map(|ask| ask.text.clone()),
        "store_list": window.store_list,
        "picker": window.picker.as_ref().map(|picker| format!("{:?} {}", picker.pick, picker.search)),
        "skill_page": window.skill_page,
        "typing": window.focus.map(|focus| format!("{focus:?}")),
        "typed": window.typed,
        "profile_name": window.profiles.name,
        "profile_edit": format!("{:?}", window.profiles.edit),
        "profiles": (1..=5).map(|slot| window.profiles.slot(slot)).map(|slot| if slot.used { slot.name } else { String::new() }).collect::<Vec<_>>(),
        "kv": session.model.kv,
        "hunt": {
            "status": format!("{:?}", window.hunt.status),
            "button": window.hunt.button(),
            "blocked": window.hunt.blocked(),
            "message": [&window.hunt.msg, &window.hunt.tick_msg],
            "search": window.hunt.search,
            "ticked": window.hunt.ticked(),
            "rows": window.hunt.rows.len(),
            "unnamed": window.hunt.rows.iter().filter(|row| row.place == row.map).map(|row| &row.map).collect::<Vec<_>>(),
        },
        "offline": {
            "status": format!("{:?}", window.offline.status),
            "can_start": window.offline.can_start(),
            "message": window.offline.msg,
            "summary": window.offline.summary.as_ref().map(crate::vigrid::auto_offline::summary_line),
        },
        "log": window.log.entries().iter().map(|entry| format!("{} {}|{}", entry.when, entry.text, entry.mob)).collect::<Vec<_>>(),
    })
}

/// What a set looks like on the wire (for the tests).
#[cfg(test)]
fn wire(hit: Hit) -> Option<String> {
    match hit {
        Hit::Set(field, value, index) => Some(crate::vigrid::auto_model::set_text(field, value, index)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_fill_the_width() {
        let slots = tab_slots(&[30; 9], CONTENT_W);
        assert_eq!(slots.len(), 9);
        let [x, w] = slots[8];
        assert!(x + w <= CONTENT_W);
        // Too wide: every tab shrinks, and they still end inside.
        let [x, w] = tab_slots(&[120; 9], CONTENT_W)[8];
        assert!(x + w <= CONTENT_W + 1);
    }

    #[test]
    fn colours_are_in_the_palette() {
        let palette = [&SHARED[..], &OWN_COLORS[..]].concat();
        for color in OWN_COLORS {
            assert!(palette.contains(&color), "{color:06X}");
        }
    }

    #[test]
    fn cards_run_from_their_band_to_their_last_row() {
        let row = |h, band| {
            let mut row = Row::new(h, 4, |_, _| {});
            row.band = band;
            row
        };
        let rows = [row(30, true), row(40, false), row(30, true), row(24, false), row(148, false)];
        assert_eq!(card_spans(&rows, &[0, 38, 94, 132, 160], 400), [[29, 80], [123, 310]]);
        // A band above the page: its rows' card starts at the page's top.
        assert_eq!(card_spans(&rows, &[-1, 0, 30, 68, 96], 400), [[-4, 42], [59, 246]]);
    }

    #[test]
    fn closing_drops_the_picker_and_the_question() {
        let mut window = Window::default();
        window.open();
        window.confirm = Some(Question { text: "Sell?".into(), yes: "Sell Now", no: "Cancel", then: Then::SellNow });
        window.picker = Some(Picker { pick: Pick::AddItems { store: false }, search: String::new() });
        window.focus = Some(Focus::Search);
        window.close();
        assert!(window.confirm.is_none() && window.picker.is_none() && !window.typing());
    }

    #[test]
    fn the_offline_lines_stay_out_of_autos_settings() {
        struct Sent(u16);
        impl Io for Sent {
            fn send(&mut self, _: &str) -> Option<u16> {
                self.0 += 1;
                Some(self.0)
            }
            fn now(&self) -> u64 {
                1000
            }
        }
        let (mut window, mut io) = (Window::default(), Sent(100));
        let mut hear = |window: &mut Window, req_id, line: &str| {
            window.heard(&crate::vigrid::Reply { req_id, lines: vec![line.into()] }, &mut io);
        };
        // All in one tick, as a login brings them: the new session empties the Log, then the summary's line comes.
        hear(&mut window, 0, "[vgauto] hello ok");
        hear(&mut window, 0, "[vgauto] offline_summary secs=60 kills=1 zeny=5 bought=0 spent=0 deaths=0 reason=login");
        hear(&mut window, 1, "[vgauto] running=0 mapok=1");
        // A late answer nobody waits for any more.
        hear(&mut window, 2, "[vgauto] offline vip=1 sellstore=1 mapok=0 map=prontera x=1 y=1 filter=1 full=0 buyset=0 hours=24");
        window.tick(true, &mut io);
        assert!(window.offline.summary.is_some());
        assert_eq!(window.session.get("mapok", -1, 0), 1);
        assert_eq!(window.log.entries()[0].text, "Offline Farm: 0h 01m, 1 kill, +5 zeny, 0 deaths. Stopped: you logged in.");
        // The next hello is another session's.
        window.heard(&crate::vigrid::Reply { req_id: 0, lines: vec!["[vgauto] hello ok".into()] }, &mut io);
        assert!(window.offline.summary.is_none());
    }

    #[test]
    fn a_tick_means_only_these_and_none_means_all() {
        struct Sent(Vec<String>);
        impl Io for Sent {
            fn send(&mut self, text: &str) -> Option<u16> {
                self.0.push(text.to_owned());
                Some(self.0.len() as u16 + 100)
            }
            fn now(&self) -> u64 {
                1000
            }
        }
        use crate::vigrid::auto_model::{Row, list};
        let (mut window, mut io) = (Window::default(), Sent(vec![]));
        for (req_id, line) in [(0, "[vgauto] hello ok"), (1, "[vgauto] running=0 mapok=1 target_mode=0 target_count=0")] {
            window.heard(&crate::vigrid::Reply { req_id, lines: vec![line.into()] }, &mut io);
        }
        window.tick(true, &mut io);
        window.session.model.lists.insert(list::MAPMOBS, vec![Row::new(1002, "Poring", 0), Row::new(1113, "Drops", 0)]);
        let mut does = |window: &mut Window, hit| {
            io.0.clear();
            window.click(hit, &mut io);
            io.0.iter().filter(|text| text.starts_with("set ")).cloned().collect::<Vec<_>>()
        };
        let [poring, drops] = [1002, 1113].map(|id| Hit::Toggle(list::MAPMOBS, id));
        assert_eq!(does(&mut window, poring), ["set target_toggle 1002", "set target_mode 1"]);
        assert_eq!(does(&mut window, drops), ["set target_toggle 1113"]);
        assert_eq!(does(&mut window, poring), ["set target_toggle 1002"]);
        assert_eq!(does(&mut window, drops), ["set target_toggle 1113", "set target_mode 0"]);
        // All, picked with some ticked, stays till the next tick.
        does(&mut window, poring);
        does(&mut window, drops);
        assert_eq!(does(&mut window, Hit::Set("target_mode", 0, 0)), ["set target_mode 0"]);
        assert_eq!(does(&mut window, poring), ["set target_toggle 1002"]);
        assert_eq!(does(&mut window, poring), ["set target_toggle 1002", "set target_mode 1"]);
        // Ticking one asks its kind only when the filter leaves some out; here it isn't known to.
        assert!(window.kinds_asked.is_empty());
        // One removed, then all.
        assert_eq!(does(&mut window, Hit::Remove("target_clear", 2, 0)), ["set target_clear 0 2"]);
        assert_eq!(does(&mut window, Hit::Set("target_clear", 0, 0)), ["set target_clear 0", "set target_mode 0"]);
    }

    #[test]
    fn ticking_what_the_filter_leaves_out_asks_to_let_it_in() {
        struct Sent(Vec<String>);
        impl Io for Sent {
            fn send(&mut self, text: &str) -> Option<u16> {
                self.0.push(text.to_owned());
                Some(self.0.len() as u16 + 100)
            }
            fn now(&self) -> u64 {
                1000
            }
        }
        use crate::vigrid::auto_model::{Row, list};
        let (mut window, mut io) = (Window::default(), Sent(vec![]));
        window.open();
        for (req_id, line) in [(0, "[vgauto] hello ok"), (1, "[vgauto] running=0 target_mode=0 target_count=0 filter_normal=1 filter_mini=0 filter_mvp=0")] {
            window.heard(&crate::vigrid::Reply { req_id, lines: vec![line.into()] }, &mut io);
        }
        window.tick(true, &mut io);
        window.session.model.lists.insert(list::MAPMOBS, vec![Row::new(1059, "Mistress", 0), Row::new(1113, "Drops", 0)]);
        let mut tick = |window: &mut Window, id: i32, kind: &str| {
            window.click(Hit::Toggle(list::MAPMOBS, id), &mut io);
            if let Some(&(req_id, _)) = window.kinds_asked.first() {
                assert!(io.0.contains(&format!("db mob {id}")));
                let line = format!("[vgauto] db mob {id}|Mistress|78|1|1|1|1|1|Insect|Wind 4|Small|{kind}");
                window.heard(&crate::vigrid::Reply { req_id, lines: vec![line] }, &mut io);
            }
            window.confirm.take()
        };
        assert_eq!(tick(&mut window, 1113, "normal"), None);
        let ask = tick(&mut window, 1059, "mvp").unwrap();
        assert!(ask.text.starts_with("Mistress is an MVP") && ask.then == Then::Set("filter_mvp", 1, 0));
        // Taking the tick off asks nothing.
        assert_eq!(tick(&mut window, 1059, "mvp"), None);
        assert_eq!(tick(&mut window, 1059, "boss").unwrap().then, Then::Set("filter_mini", 1, 0));
    }

    #[test]
    fn hits_name_their_targets() {
        let num = Num { field: "minsp", index: 0, lo: 0, hi: 99 };
        assert_eq!(Hit::Set("fly", 1, 0).name().unwrap(), "vigrid_auto_set_fly_1");
        assert_eq!(Hit::Set("skillslot", 0, 3).name().unwrap(), "vigrid_auto_set_skillslot_0_3");
        assert_eq!(Hit::Step(num, -1).name().unwrap(), "vigrid_auto_minus_minsp");
        assert_eq!(Hit::Profile(ProfileOp::Load, 2).name().unwrap(), "vigrid_auto_profile_load_2");
        assert_eq!(wire(Hit::Set("escape_hp", 30, 0)).unwrap(), "set escape_hp 30");
    }
}
