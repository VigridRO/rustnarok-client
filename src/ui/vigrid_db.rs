//! The Vigrid Handbook: tabs along the top, Home (the player, and where to go next), Leveling and Farming (what the
//! server makes of this player's fights, damage and gear), the server's guides, and the
//! Database: a search list with filters beside the open entry's page (breadcrumbs, head, sections with links, Warp and
//! Hunt buttons). Every rule (requests, paging, rows, wording) is the core's (`crate::vigrid::db_*`); this file and its
//! modules only lay it out and draw it.
//!
//! Opened by the Quick bar's Database button and the server's `[vgauto] db open` push (`@handbook`, `@db`). The window
//! is one list of parts (`Window::parts`): each a fill, a text or a picture, maybe a click target, so drawing, clicks
//! and the test driver's targets agree. It's in the Glass look under every skin, as the Adventure Guide is.
//!
//! ponytail: one 12 px font but for the big titles; the scroll bars show where the list is but don't drag (the wheel
//! scrolls); the search boxes have no caret movement or selection (typing and Backspace only).

pub mod art;
pub(crate) use art::{overview, title, title_height, title_width};

mod atlas;
mod bestiary;
mod farming;
mod glass;
mod home;
mod leveling;
mod sheet;
mod zeny;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Instant;

use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::Layer;
use crate::render::{Gpu, Texture};
use crate::vigrid::Bridge;
use crate::vigrid::db_atlas::{self, Atlas};
use crate::vigrid::db_client::{Client, Io, Support, TABS};
use crate::vigrid::db_handbook::{self as handbook, Reply};
use crate::vigrid::db_layout;
use crate::vigrid::db_model::{self, field};
use crate::vigrid::db_page_view::{self, Link, RowKind, STATS_CELL, STATS_GAP, ViewRow};
use crate::vigrid::text_wrap::{fit_px, fit_words, wrap_px};
use crate::vigrid_paint::*;
use crate::window::{Frame, TitleHit};
pub use home::{BUILD_GUIDE, Me, Worn, draw_worn_tip, worn_tip};

/// The website's build guides.
pub const BUILDS_PAGE: &str = "https://www.vigrid.my/guide/builds";
const TITLE: &str = "VIGRID HANDBOOK";
const TITLE_SIZE: i32 = 18;

pub fn window_height() -> f32 {
    glass::HEIGHT
}

const FOOTER_H: i32 = 30;
const SPACING: i32 = 8;
const LEFT_SPACING: i32 = 6;
const CRUMB_LINK_W: i32 = 160;
const CRUMB_CURRENT_W: i32 = 220;
const CRUMB_GAP: i32 = 4;
const SEARCH_MAX: usize = 64;

// Caravan's palette (vg_style.hpp) in Vigrid's colours.
const GOLD: u32 = 0x8A6222;
const LIST_SELECTED: u32 = 0xF7E9C6;
const DESC_BOX: u32 = 0xFBF7EC;
const DESC_BORDER: u32 = 0xE9D6A6;
const BLUE: u32 = 0x2B5797;
const ORANGE: u32 = 0xD9822B;
const HELL: u32 = 0x7A1F1F;
/// What a monster's badges say, for the Glass skin's colours: the plain look's own are `HINT` and `TEXT`.
const RACE: u32 = HINT + 1;
const ELEMENT: u32 = TEXT - 1;
// The Glass look's own, for pills and large words.
const SKY: [u8; 3] = [0x82, 0xD4, 0xFA];
const VIOLET: [u8; 3] = [0xD4, 0xA8, 0xFF];
const AMBER: [u8; 3] = [0xF6, 0xCE, 0x72];
const GREEN: [u8; 3] = [0x88, 0xE6, 0x9C];
const STEEL: [u8; 3] = [0xB8, 0xC8, 0xDC];
const RED: [u8; 3] = crate::item_card::RED;
/// The gold of headings.
const SECTION_RGB: u32 = 0xF0CA76;
/// A label that can't be pressed.
const DIMMED: u32 = 0x6C84A4;
/// The Database's own colours, besides `vigrid_paint::SHARED`.
const OWN_COLORS: [u32; 10] = [GOLD, LIST_SELECTED, DESC_BOX, DESC_BORDER, BLUE, ORANGE, HELL, 0x9AA3B5, 0xB4C5E0, 0x000000];

const MORE_MARK: &str = "... ›";
const SEPARATOR: &str = "›";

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

/// The menu, in its order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Section {
    #[default]
    Home,
    Leveling,
    Farming,
    Monsters,
    Items,
    Maps,
    Guides,
}

/// A filter of a Database section: which of the server's searches (`TABS`), its filter there, and its label.
type Chip = (usize, usize, &'static str);

impl Section {
    pub const ALL: [Self; 7] = [Self::Home, Self::Leveling, Self::Farming, Self::Monsters, Self::Items, Self::Maps, Self::Guides];

    /// Its filters; none where it isn't a part of the Database.
    fn chips(self) -> &'static [Chip] {
        match self {
            Self::Items => &[
                (0, 0, "All"),
                (0, 1, "Usable"),
                (0, 2, "Etc"),
                (0, 3, "Card"),
                (1, 0, "Equipment"),
                (1, 1, "Weapon"),
                (1, 2, "Armor"),
                (1, 3, "Headgear"),
                (1, 4, "Shadow"),
                (1, 5, "Costume"),
                (1, 6, "My job only"),
            ],
            Self::Monsters => &[(2, 0, "All"), (2, 1, "MVP"), (2, 2, "Boss"), (2, 3, "Normal"), (2, 4, "Hell")],
            Self::Maps => &[(4, 0, "Maps"), (3, 0, "NPCs"), (3, 1, "Shops")],
            _ => &[],
        }
    }

    fn is_database(self) -> bool {
        !self.chips().is_empty()
    }

    /// The section an entry of `kind` opens in, and the search that lists it.
    fn of(kind: &str) -> (Self, usize) {
        match kind {
            "item" => (Self::Items, 0),
            "mob" => (Self::Monsters, 2),
            "npc" => (Self::Maps, 3),
            _ => (Self::Maps, 4),
        }
    }
}

/// Where the open entry was opened from, for the way back.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Origin {
    section: Section,
    finding: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Title(TitleHit),
    Menu(Section),
    /// The search over everything: its button and its box. Help: the first guide.
    Find,
    FindBox,
    Help,
    Quick(usize),
    /// Home: what the slots show, a piece worn, turning the figure, how the numbers show, and the next map's warp.
    Layer(usize),
    Gear(usize),
    Turn(u8),
    View(usize),
    NextWarp,
    /// Costumes on or off, and the Equipment window: the app's to do.
    Costumes,
    OpenGear,
    /// Leveling: the map that suits the player best; the open one's buttons and monsters.
    Best,
    MapWarp,
    MapOpen,
    MapMob(usize),
    /// Farming: the list's filter and kinds, the spots' order, the item's page; a spot, by its place in that order.
    FarmFilter,
    FarmKind(usize),
    FarmSort(usize),
    FarmOpen,
    SpotWarp(usize),
    SpotMap(usize),
    SpotMob(usize),
    /// Another drop of the first spot shown.
    SpotAlso(usize),
    /// Farming's parts; its Zeny list (all, or those safe for the player), a monster of it and its Warp, and the open
    /// one's page, loot, map, Warp and place on Vigrid Auto's target list.
    FarmTab(usize),
    ZenyOf(usize),
    Rich(usize),
    RichWarp(usize),
    RichMob,
    RichLoot(usize),
    RichMap,
    Pin,
    /// A row of the left list of Leveling, Farming or Guides.
    Choice(usize),
    /// A row's links (0 is its name) and its button.
    SheetLink(usize, usize),
    SheetAct(usize),
    RetryGuide,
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
    /// The open entry's id to the clipboard, and the way to the open NPC: the app's to do (`Window::click`).
    CopyId,
    Navigate,
    /// The list of maps or monsters, over the page.
    Drawer,
    /// The atlas: the monsters' order, what the roster lists, a portal, a floor, and the way to the map.
    Order(usize),
    Side(usize),
    Portal(usize),
    Floor(usize),
    PageWarp,
    /// The monster after the open one in the list, or before it.
    /// Monsters: a box of the list's levels (the lowest, the highest), and the levels about the player's or all.
    Level(usize),
    Near(usize),
    Close,
    Window,
}

impl Hit {
    /// Its name among the test driver's targets.
    fn name(self) -> Option<String> {
        Some(match self {
            Self::Title(TitleHit::Close) => "vigrid_db_close".into(),
            Self::Title(TitleHit::Minimize) => "vigrid_db_minimize".into(),
            Self::Menu(section) => format!("vigrid_db_menu_{section:?}").to_lowercase(),
            Self::Find => "vigrid_db_find".into(),
            Self::FindBox => "vigrid_db_find_box".into(),
            Self::Help => "vigrid_db_help".into(),
            Self::Quick(i) => format!("vigrid_db_quick_{i}"),
            Self::Layer(i) => format!("vigrid_db_layer_{i}"),
            Self::Gear(i) => format!("vigrid_db_gear_{i}"),
            Self::Turn(by) => format!("vigrid_db_turn_{by}"),
            Self::View(i) => format!("vigrid_db_view_{i}"),
            Self::NextWarp => "vigrid_db_next_warp".into(),
            Self::Costumes => "vigrid_db_costumes".into(),
            Self::OpenGear => "vigrid_db_open_gear".into(),
            Self::Best => "vigrid_db_best".into(),
            Self::MapWarp => "vigrid_db_map_warp".into(),
            Self::MapOpen => "vigrid_db_map_open".into(),
            Self::MapMob(i) => format!("vigrid_db_map_mob_{i}"),
            Self::FarmFilter => "vigrid_db_farm_filter".into(),
            Self::FarmKind(i) => format!("vigrid_db_farm_kind_{i}"),
            Self::FarmSort(i) => format!("vigrid_db_farm_sort_{i}"),
            Self::FarmOpen => "vigrid_db_farm_open".into(),
            Self::SpotWarp(i) => format!("vigrid_db_spot_warp_{i}"),
            Self::SpotMap(i) => format!("vigrid_db_spot_map_{i}"),
            Self::SpotMob(i) => format!("vigrid_db_spot_mob_{i}"),
            Self::SpotAlso(i) => format!("vigrid_db_spot_also_{i}"),
            Self::FarmTab(i) => format!("vigrid_db_farm_tab_{i}"),
            Self::ZenyOf(i) => format!("vigrid_db_zeny_of_{i}"),
            Self::Rich(i) => format!("vigrid_db_rich_{i}"),
            Self::RichWarp(i) => format!("vigrid_db_rich_warp_{i}"),
            Self::RichMob => "vigrid_db_rich_mob".into(),
            Self::RichLoot(i) => format!("vigrid_db_rich_loot_{i}"),
            Self::RichMap => "vigrid_db_rich_map".into(),
            Self::Pin => "vigrid_db_pin".into(),
            Self::Choice(i) => format!("vigrid_db_choice_{i}"),
            Self::SheetLink(i, link) => format!("vigrid_db_sheet_{i}_{link}"),
            Self::SheetAct(i) => format!("vigrid_db_sheet_act_{i}"),
            Self::RetryGuide => "vigrid_db_retry_guide".into(),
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
            Self::CopyId => "vigrid_db_copy".into(),
            Self::Navigate => "vigrid_db_navigate".into(),
            Self::Drawer => "vigrid_db_drawer".into(),
            Self::Order(i) => format!("vigrid_db_order_{i}"),
            Self::Side(i) => format!("vigrid_db_side_{i}"),
            Self::Portal(i) => format!("vigrid_db_portal_{i}"),
            Self::Floor(i) => format!("vigrid_db_floor_{i}"),
            Self::PageWarp => "vigrid_db_page_warp".into(),
            Self::Level(i) => format!("vigrid_db_level_{i}"),
            Self::Near(i) => format!("vigrid_db_near_{i}"),
            Self::Close => "vigrid_db_foot_close".into(),
            Self::Title(_) | Self::Window => return None,
        })
    }
}

/// "A" for a name, "?" when it has no letter or digit.
fn first_letter(name: &str) -> String {
    name.chars().find(|character| character.is_alphanumeric()).map_or("?".into(), |character| character.to_uppercase().collect())
}

pub struct Window {
    pub frame: Frame,
    /// The scroll bar the mouse holds.
    held_bar: Option<HeldBar>,
    /// The server side: searches, pages, history, actions.
    pub client: Client,
    /// A box has the keys: the search box, or (1, 2) one of the monsters' levels, whose text the first key replaces.
    pub typing: bool,
    boxed: usize,
    fresh: bool,
    /// The hit list's first row shown, and the list it belongs to (tab, filter, text).
    list_top: i32,
    list_key: String,
    /// The open page's rows, and the client revision they were made for.
    rows: Vec<ViewRow>,
    rows_revision: u64,
    section: Section,
    /// The one search is open, over the section.
    finding: bool,
    /// Where the open entry was opened from, when that wasn't the Database.
    origin: Option<Origin>,
    /// Each section's choice in its left list, by its id; without one, the section's own first look.
    chosen: HashMap<&'static str, String>,
    choice_top: usize,
    /// Farming: what's typed over its list, the kind listed, the spots' order, and the first one shown.
    farm_filter: String,
    farm_tab: usize,
    farm_kind: usize,
    farm_sort: usize,
    spot_top: usize,
    /// Its Zeny list: which one (`zeny::LISTS`), the open monster, and the first one shown.
    zeny_of: usize,
    rich: String,
    rich_top: usize,
    /// The font the header's words are made in.
    header_font: String,
    me: Me,
    /// Home: the layer of slots shown, the way the figure faces, and bars instead of the web.
    layer: usize,
    facing: u8,
    bars: bool,
    /// The guide page's rows, what they were made for, and the first one shown of each page.
    sheet: Vec<handbook::Row>,
    sheet_key: (String, u64),
    sheet_tops: HashMap<String, usize>,
    /// The maps' names for players, by their files'.
    map_names: HashMap<String, String>,
    /// The pictures, and the open entry's map.
    pub gallery: art::Gallery,
    place: art::Place,
    /// The open map's page as the atlas shows it, and the floors beside it.
    atlas: Atlas,
    floors: Vec<(String, String)>,
    /// How many names of maps the floors were looked up in, and the entry the rosters' scroll is of.
    floors_for: usize,
    open: db_model::Entry,
    order: db_atlas::Order,
    /// What the roster lists, once chosen; the first rows shown of it, of a monster's drops and of its maps.
    side: Option<usize>,
    tops: [usize; 3],
    /// The list is over the page.
    drawer: bool,
    /// Another filter was picked: its first monster opens once it's there.
    jump: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            frame: Frame::new([22.0, 34.0], glass::WIDTH),
            held_bar: None,
            client: Client::default(),
            typing: false,
            boxed: 0,
            fresh: false,
            list_top: 0,
            list_key: String::new(),
            rows: Vec::new(),
            rows_revision: 0,
            section: Section::Home,
            finding: false,
            origin: None,
            chosen: HashMap::new(),
            choice_top: 0,
            farm_filter: String::new(),
            farm_tab: farming::ZENY,
            farm_kind: 0,
            farm_sort: 0,
            spot_top: 0,
            zeny_of: 0,
            rich: String::new(),
            rich_top: 0,
            header_font: String::new(),
            me: Me::default(),
            layer: 0,
            facing: 0,
            bars: false,
            sheet: Vec::new(),
            sheet_key: Default::default(),
            sheet_tops: HashMap::new(),
            map_names: HashMap::new(),
            gallery: art::Gallery::default(),
            place: art::Place::default(),
            atlas: Atlas::default(),
            floors: Vec::new(),
            floors_for: 0,
            open: Default::default(),
            order: Default::default(),
            side: None,
            tops: [0; 3],
            drawer: false,
            jump: false,
        }
    }
}

impl Window {
    /// Opens on Home, or on the Items of a server without the Handbook's own pages.
    pub fn open(&mut self) {
        self.frame.open = true;
        self.frame.minimized = false;
        self.client.check_guides();
        self.go_to(Section::Home);
    }

    pub fn close(&mut self) {
        self.frame.open = false;
        self.typing = false;
    }

    pub fn covers(&self, cursor: [f32; 2]) -> bool {
        self.local_pos(cursor).is_some()
    }

    fn local_pos(&self, cursor: [f32; 2]) -> Option<[f32; 2]> {
        if !self.frame.open {
            return None;
        }
        let h = if self.frame.minimized { crate::glass::BOOK_HEADER_H } else { glass::HEIGHT };
        crate::contains(self.frame.position, [glass::WIDTH, h], cursor).then(|| [cursor[0] - self.frame.position[0], cursor[1] - self.frame.position[1]])
    }

    /// The menu as this server has it.
    fn menu(&self) -> Vec<Section> {
        let guides = self.client.handbook() != Support::No;
        Section::ALL.into_iter().filter(|section| guides || section.is_database()).collect()
    }

    /// A press on the menu: the section from its start.
    fn go_to(&mut self, section: Section) {
        self.leave(section);
        self.origin = None;
        self.client.leave_page();
        // What was searched for in their drawers isn't on these pages to see.
        if matches!(section, Section::Monsters | Section::Maps) {
            self.client.edit_text("", now_ms());
        }
        if section == Section::Monsters {
            self.client.list_near(true, now_ms());
        }
    }

    /// Shows `section`, whatever it had open.
    fn leave(&mut self, section: Section) {
        (self.section, self.finding, self.typing, self.choice_top, self.spot_top) = (section, false, false, 0, 0);
        (self.drawer, self.jump, self.rich_top, self.boxed) = (false, false, 0, 0);
        if let Some(&(tab, ..)) = section.chips().first()
            && !section.chips().iter().any(|chip| chip.0 == self.client.tab())
        {
            self.client.set_tab(tab);
        }
    }

    /// Opens a link of the Handbook's own pages: an entry in its part of the Database, a guide, or a popular search.
    fn follow(&mut self, link: &Link, io: &mut dyn Io) {
        match link.kind.as_str() {
            "guide" => {
                self.leave(Section::Guides);
                self.chosen.insert("Guides", link.id.clone());
            }
            "look" => self.client.search_all(&link.id, 0),
            kind => {
                let origin = Origin { section: self.section, finding: self.finding };
                let (section, tab) = Section::of(kind);
                self.leave(section);
                self.client.set_tab(tab);
                self.client.leave_page();
                self.origin = Some(origin);
                self.client.go(kind, &link.id, &link.name, io);
            }
        }
    }

    /// The section and the list of the page that's open now, after a link from one kind to another.
    fn turn(&mut self) {
        let kind = self.client.nav().current().0;
        if kind.is_empty() {
            return;
        }
        let (section, tab) = Section::of(&kind);
        if section != self.section {
            self.leave(section);
        }
        let lists = TABS[self.client.tab()].page_kind == kind;
        if !lists {
            self.client.set_tab(tab);
        }
        self.drawer = false;
    }

    /// Maps and Monsters always show one: the map the player is on, a monster of about their level, or the first one of
    /// the kind asked for.
    fn first_page(&mut self, io: &mut dyn Io) {
        let none = self.client.nav().crumbs().is_empty();
        if self.on_atlas() && none && !self.me.map.is_empty() {
            let map = crate::navigation::map_key(&self.me.map);
            self.client.go("map", &map, "", io);
        }
        let st = self.client.tab_state(2);
        if !self.on_bestiary() || !(none || self.jump) || !st.loaded || st.searching || self.client.waits() {
            return;
        }
        // The levels about the player's are read whole, to find the closest.
        if self.client.near() && st.more && st.msg.is_empty() {
            self.client.more(io);
            return;
        }
        // Which ones are best for their level is on its way.
        let guide = self.client.guide("leveling");
        if self.client.handbook() != Support::No && guide.is_none_or(|guide| guide.reply.is_none() && guide.msg.is_empty()) {
            return;
        }
        let me = self.me.level as i32;
        let suited = self.leveling().and_then(|(_, maps)| handbook::suited(maps, me)).map(|mob| (mob.id.clone(), mob.name.clone()));
        // An older server's list isn't by level: one of theirs, unless it's of one kind.
        let anywhere = !self.client.picks_levels() && st.filter == 0;
        let level = |row: &db_model::Row| db_model::atoi(row.sub.split([' ', ',']).nth(1).unwrap_or_default());
        let first = suited.filter(|mob| anywhere || st.rows.iter().any(|row| row.id == mob.0)).or_else(|| {
            st.rows.iter().min_by_key(|row| (st.filter == 0 && row.sub.contains("MVP"), (level(row) - me).abs())).map(|row| (row.id.clone(), row.name.clone()))
        });
        let open = self.client.nav().current();
        let stays = self.jump && !none && st.rows.iter().any(|row| open.0 == "mob" && row.id == open.1);
        self.jump = false;
        if let Some((id, name)) = first.filter(|_| !stays) {
            // Some of those before it show too.
            self.list_top = st.rows.iter().position(|row| row.id == id).map_or(0, |at| at.saturating_sub(4) as i32);
            self.client.go("mob", &id, &name, io);
        }
    }

    fn follow_some(&mut self, link: Option<Link>, io: &mut dyn Io) {
        if let Some(link) = link {
            self.follow(&link, io);
        }
    }

    fn back(&mut self, io: &mut dyn Io) {
        if self.client.nav().crumbs().len() > 1 {
            self.client.back(io);
            self.turn();
        } else if let Some(origin) = self.origin.take() {
            self.leave(origin.section);
            self.finding = origin.finding;
            self.client.leave_page();
        }
    }

    fn chosen(&self, section: Section) -> &str {
        let key: &str = &format!("{section:?}");
        self.chosen.get(key).map_or("", String::as_str)
    }

    fn reply(&self, what: &str) -> Option<&Reply> {
        self.client.guide(what)?.reply.as_ref()
    }

    fn leveling(&self) -> Option<(&[handbook::Band], &[handbook::Map])> {
        match self.reply("leveling")? {
            Reply::Leveling { bands, maps } => Some((bands, maps)),
            _ => None,
        }
    }

    fn pages(&self) -> &[handbook::GuidePage] {
        match self.reply("index") {
            Some(Reply::Index { pages, .. }) => pages,
            _ => &[],
        }
    }

    /// A map's name for players; its file's when the data has none.
    fn map_name(&self, map: &str) -> String {
        self.map_names.get(&crate::navigation::map_key(map)).filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| map.to_owned())
    }

    /// A breadcrumb's name.
    fn crumb_name(&self, entry: &(String, String)) -> String {
        if entry.0 == "map" { self.map_name(&entry.1) } else { self.client.name_of(entry) }
    }

    /// The maps whose name for players has every word of `text`, the shortest names first.
    fn maps_named(&self, text: &str, most: usize) -> Vec<(String, String)> {
        let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let has = |name: &str| {
            let name = name.to_lowercase();
            words.iter().all(|word| name.contains(word.as_str()))
        };
        let mut found: Vec<(String, String)> = self.map_names.iter().filter(|(_, name)| has(name)).map(|(map, name)| (map.clone(), name.clone())).collect();
        found.sort_by(|a, b| (a.1.len(), &a.1, &a.0).cmp(&(b.1.len(), &b.1, &b.0)));
        found.truncate(most);
        found
    }

    /// Before the client's tick: what the window shows, so it asks for that.
    pub fn sync(&mut self, me: impl FnOnce() -> Me, map_names: &HashMap<String, String>, io: &mut dyn Io) {
        if !self.frame.open {
            return;
        }
        if self.map_names.is_empty() {
            self.map_names.clone_from(map_names);
        }
        let targets = std::mem::replace(&mut self.me, me()).targets;
        // The Auto window changed its target list: the pins are other ones.
        if targets != self.me.targets {
            self.client.retake("zeny");
        }
        self.client.set_level(self.me.level as i32);
        // The server turned out to have the Database only.
        if self.client.handbook() == Support::No && !self.section.is_database() {
            self.go_to(Section::Items);
        }
        self.client.listing = self.section.is_database() && !self.finding;
        self.first_page(io);
        for what in self.wanted() {
            self.client.want_guide(&what, io);
        }
    }

    fn sheet_top(&self) -> usize {
        let top = self.sheet_tops.get(&self.sheet_key.0).copied().unwrap_or(0);
        top.min(handbook::scroll_max(&self.sheet, self.sheet_area()[3]))
    }

    /// Every tick, after the client's: the page's rows again when what it shows changed, and the list back to its
    /// top for another list.
    pub fn refresh(&mut self, font: &Font, items: &HashMap<u32, ItemInfo>, place: impl Fn(&str) -> art::Place) {
        self.frame.set_width(glass::WIDTH);
        if !self.frame.open {
            return;
        }
        if self.header_font != font.name() {
            font.name().clone_into(&mut self.header_font);
        }
        // The newest maps have no name in every client's data; the server says those.
        let missing = |map: &&handbook::Map| !map.name.is_empty() && self.map_names.get(&map.map).is_none_or(String::is_empty);
        let named: Vec<_> = self.leveling().into_iter().flat_map(|(_, maps)| maps).filter(missing).map(|map| (map.map.clone(), map.name.clone())).collect();
        self.map_names.extend(named);
        let (choices, at) = self.choices();
        let page = if self.finding {
            format!("?{}", self.client.found_text())
        } else {
            format!("{:?} {}", self.section, choices.get(at).map_or("", |choice| &choice.id))
        };
        let key = (page, self.client.revision());
        if key != self.sheet_key {
            self.sheet = self.sheet_rows(font);
            self.sheet_key = key;
        }

        let tab = self.client.tab();
        let st = self.client.tab_state(tab);
        let levels = if self.section == Section::Monsters { self.client.levels() } else { Default::default() };
        let key = format!("{tab}|{}|{}|{levels:?}", st.filter, st.text);
        if key != self.list_key {
            self.list_key = key;
            self.list_top = 0;
        }
        if self.rows_revision == self.client.revision() {
            return;
        }
        self.rows_revision = self.client.revision();
        let open = self.client.nav().current();
        if open != self.open {
            self.open = open;
            (self.side, self.tops) = (None, [0; 3]);
        }
        if let Some(page) = self.client.page().filter(|page| page.kind == "map") {
            let atlas = Atlas::of(page);
            if atlas.map != self.atlas.map || self.floors_for != self.map_names.len() {
                self.place = place(&atlas.map);
                self.floors = db_atlas::floors(&atlas.map, &self.map_names);
                self.floors_for = self.map_names.len();
            }
            self.atlas = atlas;
        }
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
                let rows = db_page_view::page_rows(page, &description, glass::PAGE_W, &|text, _| font.width(text).ceil() as i32);
                if page.kind == "npc" {
                    self.atlas = Atlas::default();
                    self.place = place(field(&page.head, 2));
                }
                let mut rows = db_page_view::roomy(rows, page);
                for row in &mut rows {
                    if row.link.kind == "map" && row.text == row.link.id {
                        row.text = self.map_name(&row.link.id);
                    }
                    if row.place.kind == "map" && row.place.name == row.place.id {
                        row.place.name = self.map_name(&row.place.id);
                    }
                }
                rows
            }
            _ => Vec::new(),
        };
    }

    /// The monsters' level box that has the keys.
    fn level_box(&self) -> Option<usize> {
        (!self.finding && self.section == Section::Monsters).then(|| self.boxed.checked_sub(1)).flatten()
    }

    /// Tab: from the lowest level to the highest, and back.
    pub fn next_box(&mut self) {
        if self.level_box().is_some() {
            (self.boxed, self.fresh) = (3 - self.boxed, true);
        }
    }

    /// What the box with the keys holds: the one search's, or the shown list's.
    fn typed(&self) -> String {
        if self.finding {
            self.client.found_text().to_owned()
        } else if let Some(end) = self.level_box() {
            self.client.levels()[end].clone()
        } else if self.section == Section::Farming {
            self.farm_filter.clone()
        } else {
            self.client.tab_state(self.client.tab()).text.clone()
        }
    }

    fn edit(&mut self, typed: &str) {
        if self.finding {
            // Levels are looked up here, not on the server.
            self.client.search_all(typed, now_ms());
        } else if let Some(end) = self.level_box() {
            let digits: String = typed.chars().filter(char::is_ascii_digit).take(3).collect();
            self.client.edit_level(end, &digits, now_ms());
        } else if self.section == Section::Farming {
            typed.clone_into(&mut self.farm_filter);
            self.choice_top = 0;
        } else {
            self.client.edit_text(typed, now_ms());
        }
    }

    /// Typed into the search box (up to 64 characters): searched after the client's delay.
    pub fn type_text(&mut self, text: &str) {
        // A key that writes nothing leaves a level as it is.
        if text.chars().all(char::is_control) {
            return;
        }
        let fresh = std::mem::take(&mut self.fresh) && self.level_box().is_some();
        let mut typed = if fresh { String::new() } else { self.typed() };
        for character in text.chars().filter(|character| !character.is_control()) {
            if typed.chars().count() < SEARCH_MAX {
                typed.push(character);
            }
        }
        self.edit(&typed);
    }

    pub fn backspace(&mut self) {
        let mut typed = self.typed();
        if std::mem::take(&mut self.fresh) && self.level_box().is_some() {
            typed.clear();
        }
        typed.pop();
        self.edit(&typed);
    }

    /// The left pane's chips: where each goes, and the list's top under them.
    fn chips(&self, font: &Font) -> (db_layout::ChipRows, i32) {
        let widths: Vec<i32> = self.section.chips().iter().map(|(.., label)| font.width(label).ceil() as i32).collect();
        let rows = db_layout::chip_rows(&widths, glass::LEFT_ROOM);
        let list_y = self.chips_y() + if rows.height > 0 { rows.height + LEFT_SPACING } else { 0 };
        (rows, list_y)
    }

    fn list_view(&self, font: &Font) -> (db_layout::ListView, i32) {
        let (_, list_y) = self.chips(font);
        let (note, more) = self.footer();
        let footer_h = if note.is_some() || more { FOOTER_H } else { 0 };
        let count = self.client.tab_state(self.client.tab()).rows.len() as i32;
        (db_layout::list_view(count, glass::LIST_ROW, footer_h, glass::LIST_BOTTOM - list_y, self.list_top), list_y)
    }

    /// The wheel over the window: the list or the page under the pointer scrolls (a row, or three of the page's).
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32, font: &Font) {
        if let Some(local) = self.local_pos(cursor).filter(|_| !self.frame.minimized) {
            self.scroll(local, [rows, rows * 3], font);
        }
    }

    /// A press at `cursor`: whether it took hold of a scroll bar.
    pub fn press_bar(&mut self, cursor: [f32; 2], font: &Font) -> bool {
        let Some(local) = self.local_pos(cursor).filter(|_| !self.frame.minimized) else { return false };
        self.held_bar = HeldBar::press(&self.parts(font, now_ms(), local), local);
        self.drag_bar(cursor, font);
        self.held_bar.is_some()
    }

    /// The pointer moved: a held bar's rows follow it.
    pub fn drag_bar(&mut self, cursor: [f32; 2], font: &Font) {
        let Some(held) = self.held_bar.filter(|_| self.frame.open && !self.frame.minimized) else { return };
        let rows = held.rows(&self.parts(font, now_ms(), held.at), cursor[1] - self.frame.position[1]);
        if rows != 0 {
            self.scroll(held.at, [rows; 2], font);
        }
    }

    /// Lets the bar go: whether one was held.
    pub fn drop_bar(&mut self) -> bool {
        self.held_bar.take().is_some()
    }

    /// Scrolls what is at `local` (window px): by `rows`, or by `page_rows` for a row's page.
    fn scroll(&mut self, local: [f32; 2], [rows, page_rows]: [i32; 2], font: &Font) {
        let mut on_list = local[0] < glass::SPLIT;
        let moved = |top: usize, by: i32, max: usize| (top as i32 + by).clamp(0, max as i32) as usize;
        if !self.finding && self.section == Section::Home {
            return;
        }
        if !self.finding && self.section == Section::Leveling {
            if local[0] < leveling::SPLIT {
                let [top, _, max] = self.map_view();
                self.choice_top = moved(top, rows, max);
            }
            return;
        }
        if !self.finding && self.on_zeny() {
            if local[0] < zeny::SPLIT {
                let [top, _, last] = self.rich_view();
                self.rich_top = moved(top, rows, last);
            }
            return;
        }
        if !self.finding && self.section == Section::Farming {
            if local[0] < farming::SPLIT {
                let count = self.goods().len();
                let (top, fit) = self.goods_view(count);
                self.choice_top = moved(top, rows, count.saturating_sub(fit));
            } else {
                self.scroll_spots(rows);
            }
            return;
        }
        if self.on_bestiary() && !on_list {
            if let Some([which, last]) = self.bestiary_scroll(local) {
                self.tops[which] = moved(self.tops[which].min(last), rows, last);
            }
            return;
        }
        if self.on_atlas() {
            let [dx, dy] = atlas::DRAWER;
            let [x, y, w, h] = glass::LEFT;
            on_list = self.drawer && inside([x + dx, y + dy, w, h], local);
            if !on_list {
                if Self::over_roster(local) {
                    let [top, fit, all] = self.roster_view();
                    self.tops[0] = moved(top, rows, all.saturating_sub(fit));
                }
                return;
            }
        }
        if self.finding || !self.section.is_database() {
            if on_list && !self.finding {
                let count = self.choices().0.len();
                let (top, fit) = self.choice_view(count);
                self.choice_top = moved(top, rows, count.saturating_sub(fit));
            } else {
                let max = handbook::scroll_max(&self.sheet, self.sheet_area()[3]);
                let top = moved(self.sheet_top(), rows, max);
                self.sheet_tops.insert(self.sheet_key.0.clone(), top);
            }
        } else if on_list {
            let (view, _) = self.list_view(font);
            self.list_top = (view.top + rows).clamp(0, view.max_top);
        } else if !self.rows.is_empty() {
            let max = db_page_view::scroll_max(&self.rows, glass::PAGE_H);
            self.client.set_page_top(moved(self.client.page_top(), page_rows, max));
        }
    }

    /// Every part, in window px, in drawing order.
    fn parts(&self, font: &Font, now: u64, pointer: [f32; 2]) -> Vec<Part<Hit>> {
        let mut p = Parts::glass(font, pointer);
        self.glass_parts(&mut p, now);
        p.parts
    }

    /// What a search box says at `[x, y]`: its placeholder while empty, else the text's end, with a caret while typing.
    fn search_text(&self, p: &mut Parts<Hit>, corner: [i32; 2], room: i32, words: [&str; 2]) {
        self.box_text(p, corner, room, words, self.typing && self.boxed == 0);
    }

    fn box_text(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2], room: i32, [text, placeholder]: [&str; 2], typing: bool) {
        if text.is_empty() && !typing {
            p.text(x, y, placeholder, HINT);
            return;
        }
        let mut shown = text;
        while p.width(shown) > room {
            shown = &shown[shown.char_indices().nth(1).map_or(shown.len(), |(at, _)| at)..];
        }
        let w = p.text(x, y, shown, TEXT);
        if typing {
            p.fill(x + 1 + w, y - 1, 1, SMALL_H + 1, TEXT);
        }
    }

    pub fn hit(&self, cursor: [f32; 2], font: &Font) -> Option<Hit> {
        let local = self.local_pos(cursor)?;
        let on = |[x, y, w, h]: [f32; 4]| crate::contains([x, y], [w, h], local);
        let [min_btn, close_btn] = crate::glass::book_buttons(glass::WIDTH);
        if on(close_btn) {
            return Some(Hit::Title(TitleHit::Close));
        }
        if on(min_btn) {
            return Some(Hit::Title(TitleHit::Minimize));
        }
        if self.frame.minimized {
            return Some(Hit::Title(TitleHit::Title));
        }
        let parts = self.parts(font, now_ms(), local);
        let title = || if local[1] < crate::glass::BOOK_HEADER_H { Hit::Title(TitleHit::Title) } else { Hit::Window };
        Some(hit_at(&parts, local).unwrap_or_else(title))
    }

    /// A click on `hit`.
    pub fn click(&mut self, hit: Hit, io: &mut dyn Io) {
        match hit {
            Hit::Title(TitleHit::Close) | Hit::Close => self.close(),
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Menu(section) => self.go_to(section),
            Hit::Find => {
                self.finding = !self.finding;
                (self.typing, self.boxed) = (self.finding, 0);
            }
            Hit::FindBox => (self.finding, self.typing, self.boxed) = (true, true, 0),
            Hit::Search | Hit::FarmFilter => (self.typing, self.boxed) = (true, 0),
            Hit::Help => {
                self.go_to(Section::Guides);
                self.chosen.remove("Guides");
            }
            Hit::Quick(home::MVPS) => {
                self.go_to(Section::Monsters);
                self.chip(1, io);
            }
            // `BUILD_GUIDE` is the app's own.
            Hit::Quick(_) => {}
            Hit::Best => {
                let best = self.leveling().and_then(|(_, maps)| handbook::best(maps, self.client.level())).map(|map| map.map.clone());
                if let Some(map) = best {
                    self.show_level(&map);
                }
            }
            Hit::Layer(layer) => self.layer = layer,
            Hit::Turn(by) => self.facing = (self.facing + by) % 8,
            Hit::View(view) => self.bars = view == 1,
            Hit::NextWarp | Hit::MapWarp | Hit::SpotWarp(_) => {
                let map = match hit {
                    Hit::NextWarp => self.next_map().map(|map| map.map.clone()),
                    Hit::SpotWarp(at) => self.spots().get(at).map(|spot| spot.map.clone()),
                    _ => self.open_level().map(|map| map.map.clone()),
                };
                if let Some(map) = map {
                    self.client.act(&handbook::warp_to(&map), io);
                }
            }
            Hit::MapOpen => {
                let link = self.open_level().map(|map| handbook::link("map", &map.map, &self.map_name(&map.map)));
                self.follow_some(link, io);
            }
            Hit::MapMob(at) => {
                let link = self.open_level().and_then(|map| map.mobs.get(at)).map(|mob| handbook::link("mob", &mob.id, &mob.name));
                self.follow_some(link, io);
            }
            Hit::FarmTab(tab) => {
                (self.farm_tab, self.farm_kind, self.choice_top, self.spot_top) = (tab, 0, 0, 0);
                (self.typing, self.farm_filter) = (false, String::new());
            }
            Hit::ZenyOf(which) => (self.zeny_of, self.rich_top) = (which, 0),
            Hit::Rich(at) => {
                if let Some(mob) = self.riches().get(at).map(|mob| mob.id.clone()) {
                    self.rich = mob;
                }
            }
            Hit::RichWarp(at) => {
                if let Some(act) = self.riches().get(at).map(|mob| handbook::warp_to(&mob.map)) {
                    self.client.act(&act, io);
                }
            }
            Hit::Pin => {
                if let Some(act) = self.open_rich().map(|(_, mob)| handbook::pin(mob)).filter(|_| !self.client.retaking(self.zeny_page())) {
                    self.client.act(&act, io);
                }
            }
            Hit::RichMob | Hit::RichMap | Hit::RichLoot(_) => {
                let link = self.open_rich().and_then(|(_, mob)| match hit {
                    Hit::RichMob => Some(handbook::link("mob", &mob.id, &mob.name)),
                    Hit::RichLoot(at) => mob.loot.get(at).map(|loot| handbook::link("item", &loot.id, &loot.name)),
                    _ => Some(handbook::link("map", &mob.map, &self.map_name(&mob.map))),
                });
                self.follow_some(link, io);
            }
            Hit::FarmKind(kind) => (self.farm_kind, self.choice_top) = (kind, 0),
            Hit::FarmSort(sort) => (self.farm_sort, self.spot_top) = (sort, 0),
            Hit::FarmOpen => {
                let link = self.farm().map(|farm| handbook::link("item", &farm.id, &farm.name));
                self.follow_some(link, io);
            }
            Hit::SpotMap(at) => {
                let link = self.spots().get(at).map(|spot| handbook::link("map", &spot.map, &self.map_name(&spot.map)));
                self.follow_some(link, io);
            }
            Hit::SpotMob(at) => {
                let link = self.spots().get(at).map(|spot| handbook::link("mob", &spot.mob, &spot.mob_name));
                self.follow_some(link, io);
            }
            Hit::SpotAlso(at) => {
                let spots = self.spots();
                let first = spots.get(self.spot_view(spots.len()));
                let link = first.and_then(|spot| spot.also.get(at)).map(|(id, name, _)| handbook::link("item", id, name));
                self.follow_some(link, io);
            }
            Hit::Choice(at) if self.section == Section::Leveling => {
                let map = self.map_rows().into_iter().nth(at).and_then(|row| if let leveling::MapRow::Map(map) = row { Some(map.map.clone()) } else { None });
                if let Some(map) = map {
                    self.chosen.insert("Leveling", map);
                }
            }
            Hit::Choice(at) => {
                if let Some(choice) = self.choices().0.into_iter().nth(at) {
                    let key = if self.section == Section::Farming { "Farming" } else { "Guides" };
                    self.chosen.insert(key, choice.id);
                    self.spot_top = 0;
                }
            }
            Hit::SheetLink(row, at) => {
                let link = self.sheet.get(row).and_then(|row| if at == 0 { Some(&row.link) } else { row.links.get(at - 1) }).cloned();
                if let Some(link) = link {
                    self.follow(&link, io);
                }
            }
            Hit::SheetAct(row) => {
                if let Some(act) = self.sheet.get(row).and_then(|row| row.act.as_ref()) {
                    self.client.act(act, io);
                }
            }
            Hit::RetryGuide => self.client.retry_guides(),
            Hit::Chip(at) => {
                self.chip(at, io);
                self.jump = self.section == Section::Monsters;
            }
            Hit::Drawer => {
                self.drawer = !self.drawer;
                self.typing = self.drawer;
                if self.drawer && self.on_atlas() {
                    self.client.set_tab(4);
                }
            }
            Hit::Order(at) => (self.order, self.tops[0]) = ([db_atlas::Order::Count, db_atlas::Order::Respawn, db_atlas::Order::Name][at.min(2)], 0),
            Hit::Side(at) => (self.side, self.tops[0]) = (Some(at), 0),
            Hit::Portal(_) | Hit::Floor(_) => {
                let map = match hit {
                    Hit::Portal(at) => self.portals().get(at).map(|portal| portal.to.clone()),
                    Hit::Floor(at) => self.floors.get(at).map(|floor| floor.0.clone()),
                    _ => None,
                };
                if let Some(map) = map {
                    self.client.go("map", &map, &self.map_name(&map), io);
                }
            }
            Hit::PageWarp => {
                let act = self.client.page().filter(|page| page.kind == "map").map(|page| handbook::warp_to(field(&page.head, 0)));
                if let Some(act) = act {
                    self.client.act(&act, io);
                }
            }
            Hit::Level(end) => (self.typing, self.boxed, self.fresh) = (true, end + 1, true),
            Hit::Near(which) => {
                self.typing = false;
                self.client.list_near(which == 0, now_ms());
            }
            Hit::Row(index) => {
                let tab = self.client.tab();
                if let Some(row) = self.client.tab_state(tab).rows.get(index).cloned() {
                    let name = if tab == 4 { self.map_name(&row.id) } else { row.name };
                    self.client.go(TABS[tab].page_kind, &row.id, &name, io);
                    (self.drawer, self.typing) = (false, false);
                }
            }
            Hit::More => self.client.more(io),
            Hit::RetrySearch => self.client.retry_search(io),
            Hit::Crumb(index) => {
                self.client.crumb(index, io);
                self.turn();
            }
            Hit::Back => self.back(io),
            Hit::RetryPage => self.client.retry_page(io),
            Hit::Link(row) | Hit::Place(row) => {
                if let Some(row) = self.rows.get(row) {
                    let link = if matches!(hit, Hit::Link(_)) { &row.link } else { &row.place };
                    if !link.kind.is_empty() {
                        self.client.go(&link.kind, &link.id, &link.name, io);
                        self.turn();
                    }
                }
            }
            Hit::Act(row, act) => {
                if let Some(act) = self.rows.get(row).and_then(|row| row.acts.get(act)) {
                    self.client.act(act, io);
                }
            }
            // The app's own (`copied`, `goal`, `worn_at`).
            Hit::CopyId | Hit::Navigate | Hit::Gear(_) | Hit::Costumes | Hit::OpenGear | Hit::Window => {}
        }
    }

    /// A filter of the section: the search it belongs to takes over what was typed.
    fn chip(&mut self, at: usize, io: &mut dyn Io) {
        let Some(&(tab, filter, _)) = self.section.chips().get(at) else { return };
        if tab != self.client.tab() {
            let text = self.client.tab_state(self.client.tab()).text.clone();
            self.client.set_tab(tab);
            self.client.edit_text(&text, now_ms());
        }
        self.client.set_filter(filter, io);
    }

    /// The item icons the window shows now, so they're loaded before it's drawn.
    pub fn shown_items(&self, font: &Font) -> Vec<u32> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let icons = |part: Part<Hit>| match part.look {
            Some(Look::Icon(item)) if item > 0 => Some(item),
            _ => None,
        };
        let mut items: Vec<u32> = self.parts(font, now_ms(), [-1.0; 2]).into_iter().filter_map(icons).collect();
        if let Some(page) = self.client.page().filter(|page| page.kind == "item") {
            items.push(db_model::atoi(field(&page.head, 0)).max(0) as u32);
        }
        items
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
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
        let h = if self.frame.minimized { crate::glass::BOOK_HEADER_H } else { glass::HEIGHT };
        let corner = self.frame.position;
        glass.book.draw_frame(layer, glass, corner, [glass::WIDTH, h], self.frame.minimized, pointer);
        let title = self.header_title();
        if self.gallery.ready(&title, TITLE_SIZE) == Some(true)
            && let Some(Some(words)) = icons.get(&title.key(TITLE_SIZE))
        {
            layer.sprites.push((words, crate::offset(corner, [58.0, 11.0]), words.size));
        } else {
            crate::glass::shadowed(layer, TITLE.to_owned(), crate::offset(corner, [58.0, 17.0]), crate::glass::GOLD_TEXT, true);
        }
        if self.frame.minimized {
            return;
        }
        let [x0, y0] = self.frame.position;
        let parts = self.parts(font, now_ms(), [pointer[0] - x0, pointer[1] - y0]);
        paint_glass(layer, parts, [x0, y0], &assets.colors, glass, icons, items, |layer| {
            layer.esc(crate::escape::WindowId::VigridDb);
        });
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

    /// Under the list's last row: the note, or More.
    fn list_footer(&self, p: &mut Parts<Hit>, [left_x, y]: [i32; 2], left_w: i32) {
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

    /// In place of a page: loading, an error, or an entry the server doesn't have.
    fn page_note(&self, p: &mut Parts<Hit>, [rx, y]: [i32; 2], rw: i32) {
        let client = &self.client;
        let (text, rgb, y, retry) = if client.page_loading() {
            ("Loading...", HINT, y, false)
        } else if !client.page_msg().is_empty() {
            (client.page_msg(), DANGER, y, true)
        } else if client.page().is_some() {
            ("This entry is not in the database.", HINT, y + 15, false)
        } else {
            return;
        };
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

    /// Up to four crumbs, the oldest folded into "... ›" until the row fits `room`; the last in `rgb`.
    fn crumb_row(&self, p: &mut Parts<Hit>, [rx, top]: [i32; 2], room: i32, rgb: u32) {
        let client = &self.client;
        let crumbs = client.nav().crumbs();
        let count = crumbs.len();
        if count == 0 {
            return;
        }
        let sep_w = p.width(SEPARATOR);
        let more_w = p.width(MORE_MARK) + CRUMB_GAP;
        let after_link = CRUMB_GAP + sep_w + CRUMB_GAP;
        let widths: Vec<i32> = crumbs[..count - 1].iter().map(|entry| p.width(&p.fit(&self.crumb_name(entry), CRUMB_LINK_W))).collect();
        let current = p.fit(&self.crumb_name(&crumbs[count - 1]), CRUMB_CURRENT_W);
        let current_w = p.width(&current);
        let first = db_layout::crumb_first(&widths, current_w, room, more_w, after_link);
        let mut x = rx;
        if first > 0 {
            p.text(x, top, MORE_MARK, HINT);
            x += more_w;
        }
        for (i, entry) in crumbs.iter().enumerate().take(count - 1).skip(first) {
            x += p.link(x, top, &self.crumb_name(entry), CRUMB_LINK_W, Hit::Crumb(i)) + CRUMB_GAP;
            x += p.text(x, top, SEPARATOR, HINT) + CRUMB_GAP;
        }
        p.text(x, top, &current, rgb);
    }

    /// What the page's head says: the title, and the badges with their colours.
    fn head_words(&self, page: &db_model::Page) -> (String, Vec<(String, u32)>) {
        let h = &page.head;
        let map = page.kind == "map";
        let name = field(h, if map { 0 } else { 1 });
        let mut title = name.to_owned();
        let mut badges: Vec<(String, u32)> = Vec::new();
        match page.kind.as_str() {
            "item" => {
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
                for (i, rgb) in [(8, RACE), (9, ELEMENT), (10, BLUE)] {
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
        (title, badges)
    }

    /// The hover text under the pointer, if any.
    pub fn tip_at(&self, cursor: [f32; 2], font: &Font) -> Option<String> {
        let local = self.local_pos(cursor).filter(|_| !self.frame.minimized)?;
        tip_at(self.parts(font, now_ms(), local), local)
    }

    /// What a press on the id copies.
    pub fn copied(&self) -> Option<String> {
        if self.on_zeny() {
            return self.open_rich().map(|(_, mob)| mob.map.clone());
        }
        if self.section == Section::Farming {
            return self.farm().map(|farm| farm.id.clone());
        }
        self.client.page().map(|page| field(&page.head, 0).to_owned())
    }

    /// Where Navigate leads: the open map, or the open NPC's map and cell; and its name.
    pub fn goal(&self) -> Option<(String, Option<[u16; 2]>, String)> {
        if let Some(page) = self.client.page().filter(|page| page.kind == "map") {
            let map = field(&page.head, 0);
            return Some((map.to_owned(), None, self.map_name(map)));
        }
        let page = self.client.page().filter(|page| page.kind == "npc" && field(&page.head, 5) == "1")?;
        let cell = [field(&page.head, 3).parse().ok()?, field(&page.head, 4).parse().ok()?];
        Some((field(&page.head, 2).to_owned(), Some(cell), field(&page.head, 1).to_owned()))
    }

    /// The click targets, for the test driver: (name, [x, y, width, height] on screen).
    pub fn targets(&self, font: &Font) -> Vec<(String, [f32; 4])> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let [x0, y0] = self.frame.position;
        let [_, close] = crate::glass::book_buttons(glass::WIDTH);
        let mut targets = vec![("vigrid_db_close".to_owned(), [x0 + close[0], y0 + close[1], close[2], close[3]])];
        let parts = self.parts(font, now_ms(), [-1.0; 2]);
        for (n, [x, y, w, h]) in thumbs(&parts).into_iter().enumerate() {
            targets.push((format!("vigrid_db_bar_{n}"), [x0 + x as f32, y0 + y as f32, w as f32, h as f32]));
        }
        for part in parts {
            if let Some(name) = part.hit.and_then(Hit::name) {
                let [x, y, w, h] = part.rect;
                targets.push((name, [x0 + x as f32, y0 + y as f32, w as f32, h as f32]));
            }
        }
        targets
    }
}

fn busy_label(kind: db_page_view::ActKind) -> &'static str {
    if kind == db_page_view::ActKind::Hunt { "Adding..." } else { "Warping..." }
}

fn tip_of(act: &db_page_view::Act) -> Option<String> {
    (!act.tooltip.is_empty()).then(|| act.tooltip.clone())
}

/// Which rows are inside the description box.
fn boxed_rows(rows: &[ViewRow]) -> Vec<bool> {
    let mut open = false;
    let inside = |row: &ViewRow| {
        open |= row.kind == RowKind::DescTop;
        let now = open;
        open &= row.kind != RowKind::DescEnd;
        now
    };
    rows.iter().map(inside).collect()
}

/// A row's slice of the description box; DescEnd's last 5 px are the spacing under it.
fn description_box(p: &mut Parts<Hit>, row: &ViewRow, [x, y, w, h]: [i32; 4]) {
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

/// A row that is one line of words.
fn plain_row(p: &mut Parts<Hit>, row: &ViewRow, [x, y]: [i32; 2]) {
    let (dx, dy, rgb) = match row.kind {
        RowKind::Desc => (db_page_view::DESC_PAD_X, 1, TEXT),
        RowKind::DescStats => (db_page_view::DESC_PAD_X, 0, HINT),
        RowKind::Text => (0, 1, TEXT),
        RowKind::Note | RowKind::Footnote => (0, 0, HINT),
        RowKind::Mvp => (12, 0, GOLD),
        _ => return,
    };
    p.text(x + dx, y + dy, &row.text, rgb);
}

pub struct Assets {
    /// One texture per colour of the palette.
    colors: HashMap<u32, Texture>,
}

impl Assets {
    pub fn load(gpu: &Gpu) -> Self {
        Self { colors: colors(gpu, &[&SHARED[..], &OWN_COLORS[..]].concat()) }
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
        "handbook": format!("{:?}", client.handbook()),
        "section": format!("{:?}", window.section),
        "finding": window.finding.then(|| client.found_text()),
        "choices": window.choices().0.iter().map(|choice| choice.name.clone()).collect::<Vec<_>>(),
        "sheet": window.sheet.iter().map(|row| [row.text.as_str(), row.sub.as_str()].join(" | ")).collect::<Vec<_>>(),
        "sheet_top": window.sheet_top(),
        "next": window.next_map().map(|map| format!("{} {:?} {}%", map.map, map.badge, map.exp)),
        "home": [home::LAYERS[window.layer.min(1)].to_owned(), format!("facing {}", window.facing), if window.bars { "bars" } else { "radar" }.to_owned()],
        "worn": window.me.worn.iter().map(|worn| format!("{} +{} at {:#x}, {:?}", worn.item.id, worn.item.refine, worn.item.worn, home::pips(&worn.item, worn.slots))).collect::<Vec<_>>(),
        "costumes": window.me.costumes,
        "power": window.power().map(|power| format!("{power:?}")),
        "level": window.open_level().map(|map| format!("{map:?}")),
        "farm": window.farm().map(|farm| format!("{farm:?}")),
        "farm_tab": farming::PARTS[window.farm_tab].0,
        "levels": client.levels(),
        "zeny": window.riches().iter().map(|mob| format!("{} Lv{} {} z ({:?} own) {} x{} {:?} {}", mob.name, mob.level, mob.worth, mob.own, mob.map, mob.count, mob.badge, if mob.pinned { "pinned" } else { "" })).collect::<Vec<_>>(),
        "rich": window.open_rich().map(|(_, mob)| format!("{mob:?}")),
        "spots": window.spots().iter().map(|spot| format!("{} {} {}", spot.map, spot.mob_name, spot.yours)).collect::<Vec<_>>(),
        "tab": TABS[tab].label,
        "filter": TABS[tab].filters[st.filter].label,
        "text": st.text,
        "typing": window.typing,
        "rows": st.rows.iter().map(|row| format!("{}|{}", row.id, row.name)).collect::<Vec<_>>(),
        "more": st.more,
        "searching": st.searching,
        "message": st.msg,
        "crumbs": client.nav().crumbs().iter().map(|entry| window.crumb_name(entry)).collect::<Vec<_>>(),
        "page": client.page().map(|page| page.kind.clone()),
        "page_rows": window.rows.len(),
        "page_top": client.page_top(),
        "loading": client.page_loading(),
        "page_message": client.page_msg(),
        "pictures": window.gallery.counts(),
        "figures": window.figures(),
        "drawer": window.drawer,
        "atlas": [window.atlas.map.clone(), format!("{} mobs, {} spawns, {} anywhere", window.atlas.mobs.len(), window.atlas.total, window.atlas.anywhere)],
        "clusters": window.atlas.clusters.iter().map(|spot| format!("{} x{} {:?}", spot.name, spot.count, spot.rare)).collect::<Vec<_>>(),
        "portals": window.portals().iter().map(|portal| portal.to.clone()).collect::<Vec<_>>(),
        "floors": window.floors.iter().map(|(map, floor)| format!("{floor} {map}")).collect::<Vec<_>>(),
        "place": [window.place.name.clone(), format!("{:?}", window.place.size)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends nowhere, and remembers what it was asked.
    #[derive(Default)]
    struct Sent(Vec<String>);

    impl Io for Sent {
        fn send(&mut self, text: &str) -> Option<u16> {
            self.0.push(text.to_owned());
            Some(self.0.len() as u16)
        }

        fn now(&self) -> u64 {
            1000
        }
    }

    #[test]
    fn back_returns_to_where_a_link_was_opened() {
        let (mut window, mut io) = (Window::default(), Sent::default());
        window.open();
        assert_eq!(window.section, Section::Home);
        window.go_to(Section::Farming);
        window.follow(&handbook::link("mob", "1163", "Raydric"), &mut io);
        window.follow(&handbook::link("item", "985", "Elunium"), &mut io);
        // A page opened from there has its own way back, to the section of the last link.
        assert_eq!((window.section, window.client.tab()), (Section::Items, 0));
        window.back(&mut io);
        assert_eq!(window.section, Section::Monsters);
        // From the search, back is the search.
        window.go_to(Section::Home);
        window.finding = true;
        window.follow(&handbook::link("map", "gef_dun02", "Geffen"), &mut io);
        assert!(!window.finding && window.section == Section::Maps);
        window.back(&mut io);
        assert!(window.finding && window.section == Section::Home && window.client.nav().crumbs().is_empty());
        // The menu forgets it.
        window.follow(&handbook::link("mob", "1163", "Raydric"), &mut io);
        window.click(Hit::Menu(Section::Guides), &mut io);
        assert!(window.origin.is_none() && window.section == Section::Guides);
    }

    #[test]
    fn a_filter_of_another_search_keeps_the_text() {
        let (mut window, mut io) = (Window::default(), Sent::default());
        window.open();
        window.go_to(Section::Items);
        window.type_text("sword");
        let weapon = Section::Items.chips().iter().position(|chip| chip.2 == "Weapon").unwrap();
        window.click(Hit::Chip(weapon), &mut io);
        assert_eq!((window.client.tab(), window.typed().as_str()), (1, "sword"));
        // Every chip is a filter its search has.
        for (tab, filter, _) in Section::ALL.into_iter().flat_map(Section::chips) {
            assert!(*filter < TABS[*tab].filters.len());
        }
    }

    #[test]
    fn maps_are_found_by_the_names_players_know() {
        let mut window = Window::default();
        for (map, name) in [("bl_ice", "Biosphere Iceberg"), ("gef_dun02", "Geffen Dungeon B3"), ("gef_dun00", "Geffen Dungeon B1")] {
            window.map_names.insert(map.into(), name.into());
        }
        let found = |text: &str| window.maps_named(text, 6).into_iter().map(|(map, _)| map).collect::<Vec<_>>();
        assert_eq!(found("dungeon GEFFEN"), ["gef_dun00", "gef_dun02"]);
        assert_eq!(found("ice"), ["bl_ice"]);
        assert_eq!((window.map_name("bl_ice").as_str(), window.map_name("new_map").as_str()), ("Biosphere Iceberg", "new_map"));
    }
}
