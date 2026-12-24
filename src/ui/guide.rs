//! The Adventure Guide (its button in the menu): the data's quests, monsters, dungeons and gear by the level they're
//! for. A row opens its page in the Tip Box or its item, and GO takes the player there. The server doesn't tell which
//! quests are over, so the client keeps its own ticks: a quest that leaves the log is ticked, and the player can tick a
//! row or take its tick off. It has the Glass look whatever the skin.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::render::{Gpu, Texture};
use rustnarok_client::lua::guide::{Entry, Section, Subject, Tip};
use rustnarok_client::lua::{ItemInfo, NaviTables};
use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, shadowed};
use crate::item_card::{BLUE, GOOD};
use crate::links::{self, Target};
use crate::tipbox::{self, Flow};
use crate::window::{Chrome, Frame, ScrollBar, Thumb, TitleHit};
use crate::{Layer, contains, npc_say, offset};

pub const SIZE: [f32; 2] = [860.0, 580.0];
pub const HOME: [f32; 2] = [82.0, 90.0];
const TITLE: &str = "ADVENTURE GUIDE";
const TAB: [f32; 4] = [16.0, 46.0, 131.0, 26.0];
const TAB_PITCH: f32 = 139.4;
const RIGHT: f32 = 844.0;
const FOOT: f32 = 541.0;
const CLOSE: [f32; 4] = [764.0, 546.0, 80.0, 24.0];
/// A part's lists, down the left, as cards; without more than one the rest takes their place too.
const LIST: [f32; 4] = [16.0, 104.0, 158.0, 430.0];
/// How far apart the cards are: the episodes' have a second line.
const CARD: f32 = 53.0;
const PLAIN_CARD: f32 = 33.0;
const CARD_GAP: f32 = 5.0;
/// The open list's banner, then the search box and the filters, then the rows.
const BANNER: [f32; 2] = [84.0, 76.0];
const PROGRESS: f32 = 172.0;
const ART: [f32; 2] = [290.0, 72.0];
const TOOLS: [f32; 2] = [169.0, 24.0];
const SEARCH: f32 = 220.0;
const SEARCH_MOST: usize = 40;
const TOP: f32 = 201.0;
const ROW: f32 = 47.0;
const ROW_GAP: f32 = 4.0;
/// The note under the episodes' rows, which are fewer for it.
const NOTE: [f32; 2] = [485.0, 50.0];
const GO: [f32; 2] = [66.0, 26.0];
const BADGE: f32 = 28.0;
const TITLE_SIZE: f32 = 18.0;
/// Enough for anyone: the data's word for no upper level.
const NO_MOST: u16 = 999;
/// The parts by their place in the data.
const EPISODE: usize = 0;
const QUEST: usize = 2;

/// The pictures behind the banners, all from the game's data: by the episode's number or the part's title, the file,
/// and the box of it that shows (left, top, width; as tall as the banner's shape makes it, and empty where the box is past the file's edge).
const PICTURES: [(&str, &str, [f32; 3]); 13] = [
    ("16.1", "tipbox\\tip08118.bmp", [0.0, 5.0, 240.0]),
    ("16.2", "tipbox\\tip08143.bmp", [0.0, 150.0, 240.0]),
    ("17.1", "illust\\ep171_coronation.bmp", [120.0, 62.0, 480.0]),
    ("17.2", "cardbmp\\sweety_card.bmp", [-40.0, 92.0, 300.0]),
    ("18", "cardbmp\\ep18_schulang_card.bmp", [10.0, 62.0, 280.0]),
    ("19", "cardbmp\\fake_iwin_s_card.bmp", [-5.0, 165.0, 280.0]),
    ("20", "cardbmp\\demigod_lasgand_card.bmp", [-10.0, 112.0, 280.0]),
    ("21", "illust\\ep21_battle_cut.bmp", [0.0, 90.0, 480.0]),
    ("Monster", "cardbmp\\혼돈의바포메트카드.bmp", [30.0, 122.0, 254.0]),
    ("Quest", "cardbmp\\혼돈의바포메트주니어카드.bmp", [0.0, 162.0, 280.0]),
    ("Dungeon", "cardbmp\\r48_85_bestia_card.bmp", [-30.0, 118.0, 300.0]),
    ("Weapon", "illust\\heinrich_a01.bmp", [10.0, 60.0, 480.0]),
    ("Armor", "illust\\fenrir_a.bmp", [20.0, 90.0, 340.0]),
];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    List(i64),
    Search,
    Filter(Filter),
    /// A row's badge: ticks the page's quest, or takes its tick off.
    Tick(u32, u32),
    Close,
    Window,
}

/// Which rows show: all, those for the player's level that aren't done, or the done ones.
#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub enum Filter {
    #[default]
    All,
    Fits,
    Done,
}

impl Filter {
    const ALL: [(Self, &str, f32); 3] = [(Self::All, "ALL", 46.0), (Self::Fits, "AVAILABLE", 88.0), (Self::Done, "DONE", 56.0)];
}

/// What the player has done, kept in the settings by character: rows ticked by hand, by their page, and quests that
/// left the log.
#[derive(Debug, Default, PartialEq)]
pub struct Done {
    pages: HashSet<u32>,
    quests: HashSet<u32>,
}

impl Done {
    /// A letter and a number a line: `p` a page, `q` a quest.
    pub fn parse(text: &str) -> Self {
        let mut done = Self::default();
        for line in text.lines() {
            let Some((kind, id)) = line.split_at_checked(1).and_then(|(kind, id)| Some((kind, id.trim().parse().ok()?))) else { continue };
            match kind {
                "p" => done.pages.insert(id),
                "q" => done.quests.insert(id),
                _ => false,
            };
        }
        done
    }

    pub fn text(&self) -> String {
        let mut lines: Vec<String> = self.pages.iter().map(|id| format!("p{id}")).chain(self.quests.iter().map(|id| format!("q{id}"))).collect();
        lines.sort();
        lines.join("\n")
    }

    fn holds(&self, page: u32, quest: u32) -> bool {
        self.pages.contains(&page) || self.quests.contains(&quest)
    }

    pub fn toggle(&mut self, page: u32, quest: u32) {
        if self.holds(page, quest) {
            self.pages.remove(&page);
            self.quests.remove(&quest);
        } else {
            self.pages.insert(page);
        }
    }

    /// A quest left the log (`over`), or came into it.
    pub fn quest(&mut self, id: u32, over: bool) {
        if over {
            self.quests.insert(id)
        } else {
            self.quests.remove(&id)
        };
    }
}

/// A row as shown: its name, the levels it's for, what its name opens, the place GO leads to, and its second line.
struct Row {
    name: String,
    levels: [u16; 2],
    opens: Option<Target>,
    icon: Option<String>,
    /// Its page and quest, for a tick; None for monsters and gear.
    page: Option<(u32, u32)>,
    done: bool,
    /// The episode's own quest, which has no place to go to.
    main: bool,
    place: Option<Target>,
    second: Vec<([u8; 3], String, Option<Target>)>,
}

/// What names the guide's rows.
pub struct Names<'a> {
    pub tips: &'a HashMap<u32, Tip>,
    pub items: &'a HashMap<u32, ItemInfo>,
    pub navi: &'a NaviTables,
}

pub struct Window {
    pub frame: Frame,
    pub typing: bool,
    /// None until the first frame it shows on.
    guide: Option<Rc<Vec<Section>>>,
    /// The episodes' pages and names, by their numbers ("16.1").
    episodes: HashMap<String, (u32, String)>,
    tab: usize,
    list: i64,
    filter: Filter,
    search: String,
    /// The part and the list the rows were made for.
    made: Option<(usize, i64)>,
    rows: Vec<Row>,
    /// The rows that the filter and the search let through, how many are done, and how many are for the player's level.
    found: Vec<usize>,
    done: usize,
    fits: usize,
    first: usize,
    first_card: usize,
    thumbs: [Thumb; 2],
    /// The banner's title in large letters, and what it says.
    title: Option<(String, Texture)>,
}

impl Window {
    pub fn new(place: [f32; 2]) -> Self {
        let mut frame = Frame::new(place, SIZE[0]);
        frame.open = true;
        Self {
            frame,
            typing: false,
            guide: None,
            episodes: HashMap::new(),
            tab: 0,
            list: 0,
            filter: Filter::All,
            search: String::new(),
            made: None,
            rows: Vec::new(),
            found: Vec::new(),
            done: 0,
            fits: 0,
            first: 0,
            first_card: 0,
            thumbs: [Thumb::default(); 2],
            title: None,
        }
    }

    /// Before each frame: takes the lists the first time, makes the rows when another list is picked, and finds the ones
    /// that show. `level` is the player's.
    pub fn refresh(&mut self, guide: &Rc<Vec<Section>>, names: &Names, done: &Done, level: i64) {
        if self.guide.is_none() {
            self.guide = Some(guide.clone());
            self.episodes = episodes(names.tips);
        }
        if self.made != Some((self.tab, self.list)) {
            (self.made, self.first) = (Some((self.tab, self.list)), 0);
            self.make_rows(guide, names);
        }
        for row in &mut self.rows {
            row.done = row.page.is_some_and(|(page, quest)| done.holds(page, quest));
        }
        self.done = self.rows.iter().filter(|row| row.done).count();
        self.fits = self.rows.iter().filter(|row| fits(row.levels, level)).count();
        let words: Vec<String> = self.search.split_whitespace().map(str::to_lowercase).collect();
        let shows = |row: &Row| {
            let name = row.name.to_lowercase();
            words.iter().all(|word| name.contains(word))
                && match self.filter {
                    Filter::All => true,
                    Filter::Fits => !row.done && fits(row.levels, level),
                    Filter::Done => row.done,
                }
        };
        self.found = (0..self.rows.len()).filter(|&n| shows(&self.rows[n])).collect();
        self.first = self.first.min(self.bar().range());
    }

    fn make_rows(&mut self, guide: &[Section], names: &Names) {
        let Some(section) = guide.get(self.tab) else { return };
        // Each monster's place is the map with the most of it.
        let mut homes: HashMap<String, &rustnarok_client::lua::NaviMonster> = HashMap::new();
        if section.entries.iter().any(|entry| matches!(entry.subject, Subject::Monster(_))) {
            for monster in &names.navi.monsters {
                let home = homes.entry(monster.sprite.to_lowercase()).or_insert(monster);
                if monster.spawns > home.spawns {
                    *home = monster;
                }
            }
        }
        let shown = section.entries.iter().filter(|entry| section.lists.len() < 2 || entry.list == self.list);
        self.rows = shown.map(|entry| row(entry, names, &homes)).collect();
        if self.tab == EPISODE {
            // The quest named like the episode is its main one, or else its first. Without a place of its own it starts where the others are.
            let list = section.lists.iter().find(|(list, _)| *list == self.list).map_or("", |(_, name)| name);
            let own = self.episodes.get(list).map_or("", |(_, name)| name);
            let hub = self.rows.iter().find_map(|row| Some(row.second.first().filter(|_| row.place.is_some())?.1.clone()));
            let main = self.rows.iter().position(|row| row.name.eq_ignore_ascii_case(own)).unwrap_or(0);
            for (nth, row) in self.rows.iter_mut().enumerate() {
                row.main = nth == main;
                if row.second.is_empty() {
                    let hub = hub.as_ref().filter(|_| row.main).map_or("Its page tells where it starts.".to_owned(), |hub| format!("{hub} · Episode hub"));
                    row.second.push(([0x66; 3], hub, None));
                }
            }
        }
    }

    /// On the episodes' or the quests' part, whose places are NPCs.
    pub fn on_quests(&self) -> bool {
        matches!(self.tab, EPISODE | QUEST)
    }

    /// Before it's drawn: the banner's title in large letters, when it changed.
    pub fn write_title(&mut self, gpu: &Gpu, font: &Font) {
        let title = self.heading().1;
        if self.title.as_ref().is_none_or(|(written, _)| *written != title) {
            let shown = glass::fit_bold(font, &title, 400.0 * rustnarok_client::text::SIZE / TITLE_SIZE);
            self.title = Some((title, gpu.bold_sized(font, &shown, GOLD_TEXT, TITLE_SIZE)));
        }
    }

    fn section(&self) -> Option<&Section> {
        self.guide.as_ref()?.get(self.tab)
    }

    fn lists(&self) -> &[(i64, String)] {
        self.section().map_or(&[], |section| if section.lists.len() < 2 { &[] } else { &section.lists })
    }

    fn list_name(&self) -> &str {
        self.lists().iter().find(|(list, _)| *list == self.list).map_or("", |(_, name)| name)
    }

    /// The banner's tag, its title, and the page it opens.
    fn heading(&self) -> (String, String, Option<u32>) {
        let part = self.section().map_or("", |section| &section.title);
        let list = self.list_name();
        if self.tab == EPISODE && !list.is_empty() {
            let own = self.episodes.get(list);
            return ("STORY ARC".into(), own.map_or(format!("EP {list}"), |(_, name)| format!("EP {list} · {name}")), own.map(|(page, _)| *page));
        }
        if list.is_empty() { ("GUIDE".into(), part.to_owned(), None) } else { (part.to_uppercase(), list.to_owned(), None) }
    }

    /// The open list's picture in `PICTURES`.
    fn art(&self) -> Option<usize> {
        let part = self.section().map_or("", |section| &section.title);
        let name = if self.tab == EPISODE { self.list_name() } else { part };
        PICTURES.iter().position(|(of, ..)| *of == name)
    }

    /// Whether its rows can be ticked: quests and dungeons, not monsters and gear.
    fn ticks(&self) -> bool {
        self.rows.iter().any(|row| row.page.is_some())
    }

    fn left(&self) -> f32 {
        if self.lists().is_empty() { LIST[0] } else { LIST[0] + LIST[2] + 24.0 }
    }

    /// How many rows there is room for.
    fn room(&self) -> usize {
        let end = if self.tab == EPISODE { NOTE[0] } else { FOOT };
        ((end - TOP) / ROW) as usize
    }

    fn bar(&self) -> ScrollBar {
        let at = self.frame.at([RIGHT - ScrollBar::WIDTH + 4.0, TOP]);
        let shown = self.room();
        ScrollBar { at, height: ROW * shown as f32 - ROW_GAP, shown, rows: self.found.len(), first: self.first, size: ScrollBar::WIDTH }
    }

    fn card(&self) -> f32 {
        if self.tab == EPISODE { CARD } else { PLAIN_CARD }
    }

    fn card_bar(&self) -> ScrollBar {
        let shown = (LIST[3] / self.card()) as usize;
        let at = self.frame.at([LIST[0] + LIST[2] + 1.0, LIST[1]]);
        ScrollBar { at, height: LIST[3], shown, rows: self.lists().len(), first: self.first_card, size: ScrollBar::WIDTH }
    }

    /// The lists that show, with their cards' corners.
    fn cards(&self) -> impl Iterator<Item = (&(i64, String), [f32; 2])> {
        let (pitch, shown) = (self.card(), self.card_bar().shown);
        self.lists().iter().skip(self.first_card).take(shown).enumerate().map(move |(n, list)| (list, [LIST[0], LIST[1] + n as f32 * pitch]))
    }

    fn search_box(&self) -> [f32; 4] {
        [self.left(), TOOLS[0], SEARCH, TOOLS[1]]
    }

    /// The filters that this part has, from the right edge, with their boxes.
    fn filters(&self) -> Vec<(Filter, &'static str, [f32; 4])> {
        let mut x = RIGHT;
        let shown = Filter::ALL.into_iter().rev().filter(|&(filter, ..)| filter != Filter::Done || self.ticks());
        shown
            .map(|(filter, name, width)| {
                x -= width + 6.0;
                (filter, name, [x + 6.0, TOOLS[0], width, TOOLS[1]])
            })
            .collect()
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(hit) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(hit));
        }
        let on = |[x, y, w, h]: [f32; 4]| contains([x, y], [w, h], local);
        let tabs = self.guide.as_ref().map_or(0, |guide| guide.len());
        let height = self.card() - CARD_GAP;
        let tab = (0..tabs).find(|&tab| contains(tab_corner(tab), [TAB[2], TAB[3]], local)).map(Hit::Tab);
        let list = || self.cards().find(|&(_, [x, y])| on([x, y, LIST[2], height])).map(|((list, _), _)| Hit::List(*list));
        let filter = || self.filters().into_iter().find(|&(.., area)| on(area)).map(|(filter, ..)| Hit::Filter(filter));
        let tick = || self.shown().find_map(|(row, corner)| row.page.filter(|_| on(badge(corner))).map(|(page, quest)| Hit::Tick(page, quest)));
        let other = || [(self.search_box(), Hit::Search), (CLOSE, Hit::Close)].into_iter().find(|&(area, _)| on(area)).map(|(_, hit)| hit);
        Some(tab.or_else(list).or_else(filter).or_else(tick).or_else(other).unwrap_or(Hit::Window))
    }

    /// A click inside; its closing and its ticks are the game's to answer, and its links the link code's.
    pub fn click(&mut self, hit: Hit) {
        self.typing = hit == Hit::Search;
        match hit {
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Tab(tab) => {
                self.tab = tab;
                self.list = self.section().and_then(|section| section.lists.first()).map_or(0, |&(list, _)| list);
                self.first_card = 0;
                self.filter = Filter::All;
                self.search.clear();
            }
            Hit::List(list) => self.list = list,
            Hit::Filter(filter) => (self.filter, self.first) = (filter, 0),
            Hit::Search | Hit::Tick(..) | Hit::Close | Hit::Window => {}
        }
    }

    pub fn type_text(&mut self, text: &str) {
        let room = SEARCH_MOST.saturating_sub(self.search.chars().count());
        self.search.extend(text.chars().filter(|character| !character.is_control()).take(room));
        self.first = 0;
    }

    pub fn backspace(&mut self) {
        self.search.pop();
    }

    pub fn wheel(&mut self, cursor: [f32; 2], notches: i32) {
        let on_cards = !self.lists().is_empty() && cursor[0] < self.frame.at([self.left(), 0.0])[0];
        let range = if on_cards { self.card_bar().range() } else { self.bar().range() };
        let first = if on_cards { &mut self.first_card } else { &mut self.first };
        *first = (*first as i64 + i64::from(notches)).clamp(0, range as i64) as usize;
    }

    /// A press on a scroll bar; whether it was on one.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        if self.frame.minimized {
            return false;
        }
        let first = self.bar().press(cursor, &mut self.thumbs[0]);
        let first_card = self.card_bar().press(cursor, &mut self.thumbs[1]);
        self.first = first.unwrap_or(self.first);
        self.first_card = first_card.unwrap_or(self.first_card);
        first.or(first_card).is_some()
    }

    pub fn drag_thumb(&mut self, y: f32) {
        self.first = self.thumbs[0].first(y).unwrap_or(self.first);
        self.first_card = self.thumbs[1].first(y).unwrap_or(self.first_card);
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumbs[0].stop() | self.thumbs[1].stop()
    }

    fn shown(&self) -> impl Iterator<Item = (&Row, [f32; 2])> {
        let left = self.left();
        self.found.iter().skip(self.first).take(self.room()).enumerate().map(move |(n, &row)| (&self.rows[row], [left, TOP + n as f32 * ROW]))
    }

    /// The pictures the rows that show need.
    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let shown = self.shown().flat_map(|(row, _)| row.icon.clone().into_iter().chain(tipbox::pictures(row.second.iter(), items)));
        shown.collect()
    }

    /// The banner's picture: the key it's kept under, its file, and the box of it that shows.
    pub fn picture(&self) -> Option<(String, String, [f32; 3])> {
        let (of, file, area) = PICTURES[self.art()?];
        Some((art_key(of), format!("data\\texture\\유저인터페이스\\{file}"), area))
    }

    /// For the test driver: the part and list open, the names of the rows that show, and the banner's title, the rows
    /// done and what's typed.
    pub fn state(&self) -> (usize, i64, usize, Vec<&str>) {
        (self.tab, self.list, self.found.len(), self.shown().map(|(row, _)| row.name.as_str()).collect())
    }

    pub fn progress(&self) -> (String, usize, usize, &str) {
        (self.heading().1, self.done, self.rows.len(), &self.search)
    }

    /// For the test driver: `guide_tab:<n>`, `guide_list:<n>`, the search box, the filters, `guide_tick:<page>`, Close and
    /// the scroll bars' thumbs.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.frame.minimized {
            return Vec::new();
        }
        let placed = |[x, y, w, h]: [f32; 4]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        let tabs = self.guide.as_ref().map_or(0, |guide| guide.len());
        let mut boxes: Vec<_> = (0..tabs)
            .map(|tab| {
                let [x, y] = tab_corner(tab);
                (format!("guide_tab:{tab}"), placed([x, y, TAB[2], TAB[3]]))
            })
            .collect();
        boxes.extend(self.cards().map(|((list, _), [x, y])| (format!("guide_list:{list}"), placed([x, y, LIST[2], self.card() - CARD_GAP]))));
        boxes.push(("guide_search".to_owned(), placed(self.search_box())));
        boxes.extend(self.filters().into_iter().map(|(_, name, area)| (format!("guide_{}", name.to_lowercase()), placed(area))));
        boxes.extend(self.shown().filter_map(|(row, corner)| Some((format!("guide_tick:{}", row.page?.0), placed(badge(corner))))));
        boxes.push(("guide_close".to_owned(), placed(CLOSE)));
        boxes.extend(self.bar().boxes().map(|[_, _, thumb]| ("guide_thumb".to_owned(), thumb)));
        boxes.extend(self.card_bar().boxes().map(|[_, _, thumb]| ("guide_list_thumb".to_owned(), thumb)));
        boxes
    }

    /// Draws it and gives what its rows open, with their boxes. `level` is the player's.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        level: i64,
        pointer: [f32; 2],
        caret: bool,
    ) -> Vec<([f32; 4], Target)> {
        let at = |local: [f32; 2]| self.frame.at(local);
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), SIZE, TITLE, font.ui_bold_width(TITLE), self.frame.minimized, pointer);
        if self.frame.minimized {
            return Vec::new();
        }
        glass.item_card.draw_corners(layer, at([0.0; 2]), SIZE);
        let hit = self.hit(pointer);
        for (tab, section) in self.guide.iter().flat_map(|guide| guide.iter()).enumerate() {
            let label = section.title.to_uppercase();
            glass::draw_tab(layer, glass, font, at(tab_corner(tab)), [TAB[2], TAB[3]], &label, tab == self.tab, hit == Some(Hit::Tab(tab)));
        }
        self.draw_cards(layer, glass, font, hit);
        let mut links = Vec::new();
        links.extend(self.draw_banner(layer, glass, icons, font, pointer));
        let [x, y, w, h] = self.search_box();
        let hint = format!(
            "Search {}...",
            self.section().map_or(String::new(), |section| if self.tab == EPISODE { "quest".into() } else { section.title.to_lowercase() })
        );
        glass::draw_search_box(layer, glass, font, at([x, y]), [w, h], &self.search, &hint, self.typing, caret);
        for (filter, name, [x, y, w, h]) in self.filters() {
            let (open, over) = (filter == self.filter, hit == Some(Hit::Filter(filter)));
            (if open { &glass.tech.btn_primary[usize::from(over)] } else { &glass.tech.btn_secondary[usize::from(over)] }).draw(layer, at([x, y]), [w, h]);
            let color = if open {
                TEXT
            } else if over {
                GOLD_TEXT
            } else {
                MUTED
            };
            shadowed(layer, name.to_owned(), glass::centred_text(font, at([x, y]), [w, h], name, open), color, open);
        }
        if self.found.is_empty() {
            let words = if self.section().is_none() { "This client's data has no adventure guide." } else { "Nothing to show here." };
            let (left, size) = (self.left(), [RIGHT - self.left(), 160.0]);
            shadowed(layer, words.to_owned(), glass::centred_text(font, at([left, TOP]), size, words, false), MUTED, false);
        }
        for (row, corner) in self.shown() {
            self.draw_row(layer, tooltip, chrome, glass, icons, items, font, level, pointer, hit, row, corner, &mut links);
        }
        glass::draw_scroll_bar(layer, glass, &self.bar());
        if self.tab == EPISODE && self.section().is_some() {
            self.draw_note(layer, glass, font);
        }
        layer.sprites.push((&glass.tech.line_slate, at([self.left(), FOOT]), [RIGHT - self.left(), 1.0]));
        let kind = if self.tab == EPISODE { "quests".to_owned() } else { self.section().map_or(String::new(), |section| kind(&section.title)) };
        let count = self.found.len();
        let kind = if count == 1 { kind.trim_end_matches('s') } else { &kind };
        let list = self.list_name();
        let list = if list.is_empty() { String::new() } else { format!(" · {}{list}", if self.tab == EPISODE { "EP " } else { "" }) };
        shadowed(layer, format!("Showing {count} {kind}{list}"), at([self.left(), CLOSE[1] + 5.0]), MUTED, false);
        let [x, y, w, h] = CLOSE;
        glass::draw_label_button(layer, glass, font, at([x, y]), [w, h], "CLOSE", false, true, hit == Some(Hit::Close));
        links
    }

    /// The lists as cards down the left, the open one lit, and the line between them and the rest.
    fn draw_cards<'a>(&self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, hit: Option<Hit>) {
        if self.lists().is_empty() {
            return;
        }
        let at = |local: [f32; 2]| self.frame.at(local);
        let line = font.line_height();
        shadowed(layer, (if self.tab == EPISODE { "EPISODES" } else { "CATEGORIES" }).to_owned(), at([LIST[0] + 2.0, 84.0]), GOLD_TEXT, true);
        layer.sprites.push((&glass.guide.divider, at([self.left() - 10.0, 84.0]), [1.0, SIZE[1] - 100.0]));
        for ((list, name), corner) in self.cards() {
            let (open, over) = (*list == self.list, hit == Some(Hit::List(*list)));
            let size = [LIST[2], self.card() - CARD_GAP];
            let [x, y] = at(corner);
            let skin = if open {
                &glass.guide.open_card
            } else if over {
                &glass.tech.btn_secondary[1]
            } else {
                &glass.tech.btn_secondary[0]
            };
            skin.draw(layer, [x, y], size);
            let ink = if open || over { GOLD_TEXT } else { TEXT };
            let top = if self.tab == EPISODE { 7.0 } else { ((size[1] - line) * 0.5).floor() };
            if self.tab == EPISODE {
                shadowed(layer, format!("EP {name}"), [x + 12.0, y + top], if open { TEXT } else { ink }, true);
                let title = self.episodes.get(name).map_or("", |(_, title)| title);
                let title = glass::fit_text(title, size[0] - 34.0, font);
                shadowed(layer, title, [x + 12.0, y + top + line + 3.0], if open { BLUE } else { MUTED }, false);
            } else {
                shadowed(layer, glass::fit_text(name, size[0] - 34.0, font), [x + 12.0, y + top], ink, open);
            }
            if open {
                let dot = &glass.tech.dot_cyan;
                layer.sprites.push((dot, [x + size[0] - dot.size[0] - 9.0, y + ((size[1] - dot.size[1]) * 0.5).floor()], dot.size));
            }
        }
        glass::draw_scroll_bar(layer, glass, &self.card_bar());
    }

    /// The open list's name over its picture, with how much of it is done. Its title opens the episode's page.
    fn draw_banner<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        font: &Font,
        pointer: [f32; 2],
    ) -> Option<([f32; 4], Target)> {
        let section = self.section()?;
        let left = self.left();
        let ([x, y], [width, height]) = (self.frame.at([left, BANNER[0]]), [RIGHT - left, BANNER[1]]);
        glass.guide.banner.draw(layer, [x, y], [width, height]);
        let split = x + width - PROGRESS;
        if let Some(art) = self.art().and_then(|art| icons.get(&art_key(PICTURES[art].0))).and_then(Option::as_ref) {
            layer.sprites.push((art, [split - ART[0], y + 2.0], ART));
        }
        let (tag, _, page) = self.heading();
        let tag_width = font.label_width(&tag, true) + 16.0;
        glass.item_card.pill(GOLD).draw(layer, [x + 14.0, y + 9.0], [tag_width, 17.0]);
        shadowed(layer, tag, [x + 22.0, y + 10.0], GOLD, true);
        let mut opens = None;
        if let Some((_, title)) = &self.title {
            layer.sprites.push((title, [x + 14.0, y + 29.0], title.size));
            let area = [x + 14.0, y + 29.0, title.size[0], title.size[1]];
            if let Some(page) = page {
                if contains([area[0], area[1]], [area[2], area[3]], pointer) {
                    layer.sprites.push((&glass.tech.line_gold, [area[0], area[1] + area[3]], [area[2], 1.0]));
                }
                opens = Some((area, Target::Tip(Some(page))));
            }
        }
        shadowed(
            layer,
            glass::fit_text(if self.tab == EPISODE { "Episode quests you can complete." } else { &section.about }, width - PROGRESS - 40.0, font),
            [x + 14.0, y + 53.0],
            MUTED,
            false,
        );
        layer.sprites.push((&glass.guide.divider, [split, y + 10.0], [1.0, height - 20.0]));
        // Monsters and gear can't be done; how many are for the player's level says more.
        let total = self.rows.len();
        let (label, count, words) = if self.ticks() {
            ("PROGRESS", self.done, format!("{} / {total} {}", self.done, if self.tab == EPISODE { "Quests" } else { "Done" }))
        } else {
            ("FOR YOUR LEVEL", self.fits, format!("{} / {total}", self.fits))
        };
        let (from, across) = (split + 14.0, PROGRESS - 30.0);
        shadowed(layer, label.to_owned(), [from, y + 11.0], MUTED, false);
        shadowed(layer, words, [from, y + 28.0], BLUE, true);
        let bar = [from, y + 52.0];
        layer.sprites.push((&glass.guide.track, bar, [across, 6.0]));
        if count > 0 {
            layer.sprites.push((&glass.guide.fill, bar, [(across * count as f32 / total as f32).max(4.0).round(), 6.0]));
        }
        opens
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_row<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        level: i64,
        pointer: [f32; 2],
        hit: Option<Hit>,
        row: &Row,
        corner: [f32; 2],
        links: &mut Vec<([f32; 4], Target)>,
    ) {
        let [x, y] = self.frame.at(corner);
        let scrolls = if self.bar().range() > 0 { ScrollBar::WIDTH } else { 0.0 };
        let size = [RIGHT - scrolls - corner[0], ROW - ROW_GAP];
        glass.tech.row_bar.draw(layer, [x, y], size);
        let accent = usize::from(!row.main) + usize::from(row.done && !row.main);
        layer.sprites.push((&glass.guide.accents[if row.done { 2 } else { accent }], [x, y], [3.0, size[1]]));
        // GO leads there; a row without a place shows its page instead.
        let button = match (&row.place, &row.opens) {
            (Some(place), _) => Some((place, true)),
            (None, opens) => opens.as_ref().map(|opens| (opens, false)),
        };
        let end = x + size[0] - if button.is_some() { GO[0] + 18.0 } else { 8.0 };
        let mut left = x + 12.0;
        if let Some((page, quest)) = row.page {
            let [bx, by, side, _] = badge(corner);
            let place = self.frame.at([bx, by]);
            let over = hit == Some(Hit::Tick(page, quest));
            (if over { &glass.slot_cyan } else { &glass.slot }).draw(layer, place, [side; 2]);
            let icon = if row.done {
                &glass.guide.check
            } else if row.main {
                &glass.guide.scroll
            } else {
                &glass.guide.quest
            };
            layer.sprites.push((icon, offset(place, [((side - icon.size[0]) * 0.5).floor(), ((side - icon.size[1]) * 0.5).floor()]), icon.size));
            if over {
                let words = if row.done { "Done. Click to take the tick off." } else { "Click to mark it as done." };
                crate::window::tooltip(tooltip, chrome, font, words, offset(place, [0.0, -24.0]), [255; 3]);
            }
            left = place[0] + side + 10.0;
        } else if let Some(path) = &row.icon {
            glass.slot.draw(layer, [left - 2.0, y + 6.0], [30.0, 30.0]);
            if let Some(icon) = icons.get(path).and_then(Option::as_ref) {
                layer.sprites.push((icon, [left + 1.0, y + 9.0], icon.size));
            }
            left += 38.0;
        }
        // Its name opens it, all along the row; the links under it lie over that.
        let opened = [left, y, end - left, size[1]];
        let hovered = row.opens.is_some() && contains([left, y], [end - left, size[1]], pointer);
        if let Some(opens) = &row.opens {
            links.push((opened, opens.clone()));
        }
        // The levels in a pill, green when the player's is among them.
        let words = levels(row.levels);
        let color = if fits(row.levels, level) { GOOD } else { STEEL };
        let pill = [font.width(&words).ceil() + 18.0, 19.0];
        let pill_at = [end - pill[0] - 2.0, y + ((size[1] - pill[1]) * 0.5).floor()];
        glass.item_card.pill(color).draw(layer, pill_at, pill);
        shadowed(layer, words, [pill_at[0] + 9.0, pill_at[1] + ((pill[1] - font.line_height()) * 0.5).floor()], color, false);
        let tag = if row.done { Some(("DONE", GOOD)) } else { row.main.then_some(("MAIN", GOLD)) };
        let tag_width = tag.map_or(0.0, |(tag, _)| font.label_width(tag, true) + 14.0);
        let name = glass::fit_bold(font, &row.name, pill_at[0] - left - tag_width - 16.0);
        if let Some((tag, color)) = tag {
            let place = [left + font.ui_bold_width(&name).ceil() + 8.0, y + 5.0];
            glass.item_card.pill(color).draw(layer, place, [tag_width, 16.0]);
            shadowed(layer, tag.to_owned(), offset(place, [7.0, ((16.0 - font.line_height()) * 0.5).floor()]), color, true);
        }
        shadowed(layer, name, [left, y + 5.0], if hovered { GOLD_TEXT } else { TEXT }, true);
        let panel = [left, y, pill_at[0] - left - 6.0, size[1]];
        layer.clipped(Some(panel));
        // Pictures are taller than the line and end lower.
        let height = npc_say::line_height(font.line_height(), &row.second);
        let bottom = if height > font.line_height() { size[1] } else { size[1] - 5.0 };
        let mut from = left;
        if row.place.is_some() || row.main {
            let pin = &glass.guide.pin;
            layer.sprites.push((pin, [left, y + size[1] - 5.0 - ((font.line_height() + pin.size[1]) * 0.5).floor()], pin.size));
            from += pin.size[0] + 4.0;
        }
        let mut flow = Flow { font, glass, chrome, icons, items, panel, pointer, links: Vec::new() };
        flow.line(layer, tooltip, &row.second, [from, y + bottom - height], height);
        links.append(&mut flow.links);
        layer.clipped(None);
        if let Some((target, goes)) = button {
            let place = [x + size[0] - GO[0] - 9.0, y + ((size[1] - GO[1]) * 0.5).floor()];
            let over = contains(place, GO, pointer);
            if goes {
                glass.tech.btn_primary[usize::from(over)].draw(layer, place, GO);
                let arrow = &glass.guide.arrow;
                let across = arrow.size[0] + 5.0 + font.ui_bold_width("GO");
                let from = place[0] + ((GO[0] - across) * 0.5).floor();
                layer.sprites.push((arrow, [from, place[1] + ((GO[1] - arrow.size[1]) * 0.5).floor()], arrow.size));
                let words = [from + arrow.size[0] + 5.0, place[1] + ((GO[1] - font.line_height()) * 0.5).floor()];
                shadowed(layer, "GO".to_owned(), words, if over { GOLD_TEXT } else { TEXT }, true);
            } else {
                glass::draw_label_button(layer, glass, font, place, GO, "INFO", false, true, over);
            }
            links.push(([place[0], place[1], GO[0], GO[1]], target.clone()));
        }
    }

    /// Under the episodes' rows: the level to have, and what GO does.
    fn draw_note<'a>(&self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font) {
        let (left, line) = (self.left(), font.line_height());
        let [x, y] = self.frame.at([left, NOTE[0]]);
        glass.guide.note.draw(layer, [x, y], [RIGHT - left, NOTE[1]]);
        shadowed(layer, "EPISODE GUIDE NOTE".to_owned(), [x + 12.0, y + 4.0], GOLD, true);
        let least = self.rows.iter().map(|row| row.levels[0]).min().unwrap_or(1);
        let lines = [
            format!("•  Recommended: Base Lv. {least}+"),
            "•  GO shows the way to the quest's NPC. Click a quest's icon to tick it when it's done.".to_owned(),
        ];
        for (n, words) in lines.into_iter().enumerate() {
            shadowed(layer, words, [x + 14.0, y + 4.0 + (n + 1) as f32 * line], MUTED, false);
        }
    }
}

const GOLD: [u8; 3] = [0xF6, 0xCE, 0x72];
/// The pill for levels that aren't the player's.
const STEEL: [u8; 3] = [0xB8, 0xC8, 0xDC];

/// A row's square badge, from the row's corner.
fn badge([x, y]: [f32; 2]) -> [f32; 4] {
    [x + 10.0, y + ((ROW - ROW_GAP - BADGE) * 0.5).floor(), BADGE, BADGE]
}

fn art_key(of: &str) -> String {
    format!("guide_banner:{of}")
}

/// What the rows of a part are called at the foot.
fn kind(title: &str) -> String {
    let title = title.to_lowercase();
    if title == "armor" { "pieces".to_owned() } else { format!("{title}s") }
}

fn fits([least, most]: [u16; 2], level: i64) -> bool {
    level >= i64::from(least) && (most == NO_MOST || level <= i64::from(most))
}

/// The pages of the episodes by their numbers: "Episode 19 Issgard, Land of Snow Flowers" is 19's, named "Issgard".
fn episodes(tips: &HashMap<u32, Tip>) -> HashMap<String, (u32, String)> {
    let mut found = HashMap::new();
    let mut ids: Vec<&u32> = tips.keys().collect();
    ids.sort_unstable();
    for id in ids {
        let mut words = tips[id].title.splitn(3, ' ');
        let (Some("Episode" | "EP"), Some(number), Some(name)) = (words.next(), words.next(), words.next()) else { continue };
        let mut parts = name.trim_start_matches(['-', ' ']).split(',').map(str::trim);
        // "17.1 appeared, Illusion": the name is what's in capitals.
        let name = parts.find(|part| part.starts_with(char::is_uppercase)).unwrap_or_default();
        if number.starts_with(|first: char| first.is_ascii_digit()) && !name.is_empty() {
            found.entry(number.to_owned()).or_insert((*id, name.to_owned()));
        }
    }
    found
}

/// A page's title as a row's name: without the "Q" before a quest's and the level after it, which have their own places.
fn plain_name(title: &str) -> String {
    let name = title.strip_prefix("Q ").unwrap_or(title).trim();
    match name.strip_suffix(')').and_then(|name| name.rsplit_once('(')) {
        Some((name, level)) if !level.is_empty() && level.bytes().all(|byte| byte.is_ascii_digit()) => name.trim_end().to_owned(),
        _ => name.to_owned(),
    }
}

/// A banner's picture `size` large from a file's: the box of it, tinted the window's blue and fading out to the left.
pub fn banner_picture(image: &image::RgbaImage, [left, top, across]: [f32; 3], size: [f32; 2]) -> image::RgbaImage {
    let [w, h] = size.map(|side| side as u32 * 2);
    let zoom = across / w as f32;
    image::RgbaImage::from_fn(w, h, |x, y| {
        // The mean of the pixels it covers, or the one under it when the picture is enlarged.
        let from = |at: u32, start: f32| (start + at as f32 * zoom).floor() as i32;
        let (x0, y0) = (from(x, left), from(y, top));
        let (x1, y1) = (from(x + 1, left).max(x0 + 1), from(y + 1, top).max(y0 + 1));
        let mut sum = [0.0f32; 4];
        for py in y0.max(0)..y1.min(image.height() as i32) {
            for px in x0.max(0)..x1.min(image.width() as i32) {
                let [r, g, b, a] = image.get_pixel(px as u32, py as u32).0.map(f32::from);
                for (sum, value) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                    *sum += value;
                }
            }
        }
        let [r, g, b, a] = sum;
        let solid = a / ((x1 - x0) * (y1 - y0)) as f32;
        let part = x as f32 / w as f32;
        // A picture that starts inside the banner fades in from past its own frame.
        let start = if left < 0.0 { (14.0 - left) / across } else { 0.0 };
        let fade = ((part - start).max(0.0) / 0.55).min(1.0).powf(1.6) * ((1.0 - part) / 0.06).min(1.0);
        let tint = |value: f32, tint: f32| if a > 0.0 { (value / a * tint).round() as u8 } else { 0 };
        image::Rgba([tint(r, 0.62), tint(g, 0.7), tint(b, 0.88), (solid * fade * 0.82).round() as u8])
    })
}

/// Loads a banner's picture.
pub fn load_picture(gpu: &Gpu, grf: &rustnarok_client::grf::Grf, path: &str, area: [f32; 3]) -> Option<Texture> {
    let image = crate::render::load_image(grf, path).ok()?;
    Some(gpu.texture_hd(&banner_picture(&image, area, ART), 2.0))
}

fn tab_corner(tab: usize) -> [f32; 2] {
    [(TAB[0] + tab as f32 * TAB_PITCH).floor(), TAB[1]]
}

fn levels([least, most]: [u16; 2]) -> String {
    if most == NO_MOST { format!("Lv. {least}+") } else { format!("Lv. {least} - {most}") }
}

/// A link's `map,x,y,…` as a place to go to; none for a map the tables don't have. Cell 0,0 stands for the map itself.
fn place(text: &str, navi: &NaviTables) -> Option<Target> {
    let mut fields = text.split(',').map(str::trim);
    let map = crate::navigation::navi_map(navi, fields.next()?);
    let mut number = || fields.next().and_then(|field| field.parse().ok()).unwrap_or(0);
    let cell = [number(), number()];
    navi.maps.contains_key(&map).then_some(Target::Place { map, cell: (cell != [0, 0]).then_some(cell) })
}

fn row(entry: &Entry, names: &Names, homes: &HashMap<String, &rustnarok_client::lua::NaviMonster>) -> Row {
    let (mut icon, mut goes, mut second) = (None, place(&entry.place, names.navi), Vec::new());
    let mut say = |words: &str, target: Option<Target>| {
        if !second.is_empty() {
            second.push(([0x66; 3], "   ".to_owned(), None));
        }
        second.push(([0x66; 3], words.to_owned(), target));
    };
    let (name, opens) = match &entry.subject {
        Subject::Tip(id) => {
            (names.tips.get(id).map_or_else(|| format!("#{id}"), |tip| plain_name(&tip.title)), names.tips.get(id).map(|_| Target::Tip(Some(*id))))
        }
        Subject::Item(id) => {
            let info = names.items.get(id);
            icon = info.map(|info| crate::inventory::icon_path(info, true));
            let name = crate::inventory::item_name(names.items, *id, true, 0);
            (name, info.map(|_| Target::Item(links::ItemLink { id: *id, ..Default::default() })))
        }
        Subject::Monster(sprite) => match homes.get(&sprite.to_lowercase()) {
            Some(home) => {
                goes = place(&home.map, names.navi);
                (home.name.clone(), None)
            }
            None => (sprite.replace('_', " "), None),
        },
    };
    if let Some(Target::Place { map, .. }) = &goes
        && let Some(shown) = names.navi.maps.get(map).filter(|shown| !shown.is_empty())
    {
        say(shown, None);
    }
    for (upgrade, word) in entry.upgrades.into_iter().zip(["Refine", "Enchant", "Grade"]) {
        if upgrade {
            say(word, None);
        }
    }
    // The row opens its own page already; its needs and the other notes go after one another.
    let own = format!("<INFO>{}</INFO>", if let Subject::Tip(id) = entry.subject { id } else { 0 });
    for note in std::iter::once(&entry.needs).chain(&entry.notes).filter(|note| !note.is_empty() && !note.contains(&own)) {
        if !second.is_empty() {
            second.push(([0x66; 3], "   ".to_owned(), None));
        }
        second.extend(colored(&tipbox::marked(note.trim_start_matches(['»', '¤', '•', ' ']))));
    }
    let page = if let Subject::Tip(id) = entry.subject { Some((id, entry.quest)) } else { None };
    Row { name, levels: entry.levels, opens, icon, page, done: false, main: false, place: goes, second }
}

/// Marked text on one line, its colour codes taken out into its pieces.
fn colored(text: &str) -> Vec<([u8; 3], String, Option<Target>)> {
    let mut color = [0x66; 3];
    let mut out = Vec::new();
    for (piece, target) in links::pieces(text) {
        if target.is_some() {
            out.push((color, piece, target));
            continue;
        }
        for (n, part) in piece.split('^').enumerate() {
            let code = (n > 0).then(|| part.get(..6)).flatten().and_then(|code| u32::from_str_radix(code, 16).ok());
            let words = if let Some(code) = code {
                let [_, red, green, blue] = code.to_be_bytes();
                color = [red, green, blue];
                &part[6..]
            } else {
                part
            };
            if !words.is_empty() {
                out.push((color, words.to_owned(), None));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustnarok_client::lua::NaviMonster;

    fn entry(subject: Subject, list: i64, place: &str, notes: &[&str]) -> Entry {
        let notes = notes.iter().map(|&note| note.to_owned()).collect();
        Entry { subject, list, quest: list as u32 * 100, levels: [1, 10], place: place.into(), needs: String::new(), upgrades: [false; 3], notes }
    }

    #[test]
    fn makes_the_rows_of_the_list_picked() {
        let tips = HashMap::from([(7, Tip { title: "Spraki's Call".into(), ..Tip::default() })]);
        let monster = |map: &str, spawns| NaviMonster { map: map.into(), name: "Poring".into(), sprite: "poring".into(), spawns, ..Default::default() };
        let maps = [("izlude", "Izlude"), ("prt_fild08", "Prontera Field"), ("prt_fild01", "Field 1")].map(|(map, name)| (map.to_owned(), name.to_owned()));
        let navi = NaviTables { maps: maps.into(), monsters: vec![monster("prt_fild01", 5), monster("prt_fild08", 70)], ..Default::default() };
        let items = HashMap::new();
        let names = Names { tips: &tips, items: &items, navi: &navi };
        let own = "» <TIPBOX>Tipbox<INFO>7</INFO></TIPBOX>";
        let quests = Section {
            lists: vec![(0, "Level".into()), (1, "Region".into())],
            entries: vec![
                entry(Subject::Tip(7), 0, "izlude.gat,10,20,0,101,0", &[own]),
                entry(Subject::Tip(8), 1, "gone,1,2", &["» <TIPBOX>More<INFO>9</INFO></TIPBOX>"]),
            ],
            ..Section::default()
        };
        let monsters = Section { entries: vec![entry(Subject::Monster("PORING".into()), 0, "", &["^i[909] ^i[512]"])], ..Section::default() };
        let guide = Rc::new(vec![quests, monsters]);
        let mut window = Window::new(HOME);
        window.refresh(&guide, &names, &Done::default(), 50);
        let row = &window.rows[0];
        assert_eq!((window.rows.len(), row.name.as_str(), &row.opens), (1, "Spraki's Call", &Some(Target::Tip(Some(7)))));
        assert_eq!(row.place, Some(Target::Place { map: "izlude".into(), cell: Some([10, 20]) }));
        // The link to its own page is left out: only the place's name is on its second line.
        assert_eq!(row.second.iter().map(|(_, words, _)| words.as_str()).collect::<String>(), "Izlude");
        window.click(Hit::List(1));
        window.refresh(&guide, &names, &Done::default(), 50);
        let row = &window.rows[0];
        assert_eq!((row.name.as_str(), &row.opens, &row.place), ("#8", &None, &None));
        assert_eq!(row.second.last().unwrap().2, Some(Target::Tip(Some(9))));
        // A monster's place is where the most of it lives.
        window.click(Hit::Tab(1));
        window.refresh(&guide, &names, &Done::default(), 50);
        let row = &window.rows[0];
        assert_eq!((row.name.as_str(), &row.place), ("Poring", &Some(Target::Place { map: "prt_fild08".into(), cell: None })));
        assert_eq!(row.second.iter().filter(|(_, _, target)| matches!(target, Some(Target::Picture(_)))).count(), 2);
        assert!(window.lists().is_empty());
    }

    #[test]
    fn names_the_episodes_and_their_quests() {
        let tip = |title: &str| Tip { title: title.into(), ..Tip::default() };
        let tips = HashMap::from([
            (1, tip("Episode 17.1 appeared, Illusion")),
            (2, tip("Episode 19 Issgard, Land of Snow Flowers")),
            (3, tip("Episode Quests of old")),
            (4, tip("Q Illusion (110)")),
            (5, tip("Q Guest of the mansion (130)")),
            (6, tip("Q Eagle Patrol (200)")),
        ]);
        let found = episodes(&tips);
        assert_eq!((found.len(), &found["17.1"], &found["19"]), (2, &(1, "Illusion".to_owned()), &(2, "Issgard".to_owned())));
        assert_eq!([plain_name("Q To the Church(170)"), plain_name("Old Glast Heim (Hard)")], ["To the Church", "Old Glast Heim (Hard)"]);
        let maps = HashMap::from([("izlude".to_owned(), "Izlude".to_owned())]);
        let (items, navi) = (HashMap::new(), NaviTables { maps, ..Default::default() });
        let episode = Section {
            title: "Episode".into(),
            lists: vec![(0, "17.1".into()), (1, "19".into())],
            entries: vec![
                entry(Subject::Tip(4), 0, "", &[]),
                entry(Subject::Tip(5), 0, "izlude,1,2", &[]),
                entry(Subject::Tip(5), 1, "izlude,1,2", &[]),
                entry(Subject::Tip(6), 1, "izlude,1,2", &[]),
            ],
            ..Section::default()
        };
        let guide = Rc::new(vec![episode]);
        let names = Names { tips: &tips, items: &items, navi: &navi };
        let (mut window, mut done) = (Window::new(HOME), Done::default());
        window.refresh(&guide, &names, &done, 5);
        assert_eq!(window.heading(), ("STORY ARC".to_owned(), "EP 17.1 · Illusion".to_owned(), Some(1)));
        assert_eq!((window.rows[0].main, window.rows[0].second[0].1.as_str(), window.rows[1].main), (true, "Izlude · Episode hub", false));

        // Episode 19 has no quest of its own name: the first is its main one.
        window.click(Hit::List(1));
        window.refresh(&guide, &names, &done, 5);
        assert_eq!(window.rows.iter().map(|row| row.main).collect::<Vec<_>>(), [true, false]);
        window.click(Hit::List(0));
        window.refresh(&guide, &names, &done, 5);

        // A row ticked is done, and no longer among those to do; the ticks are kept as text.
        done.toggle(5, 0);
        done = Done::parse(&done.text());
        window.click(Hit::Filter(Filter::Fits));
        window.refresh(&guide, &names, &done, 5);
        assert_eq!((window.done, &window.found[..]), (1, &[0][..]));
        window.click(Hit::Filter(Filter::Done));
        window.refresh(&guide, &names, &done, 5);
        assert_eq!(&window.found[..], [1]);
        window.click(Hit::Filter(Filter::All));
        window.type_text("ILLU");
        window.refresh(&guide, &names, &done, 5);
        assert_eq!(&window.found[..], [0]);

        // Every button is where it's pressed.
        for (name, [x, y, w, h]) in window.button_boxes() {
            assert!(window.hit([x + w * 0.5, y + h * 0.5]).is_some_and(|hit| hit != Hit::Window), "{name}");
        }
    }

    #[test]
    fn a_quest_that_leaves_the_log_is_done_until_it_is_taken_again() {
        let mut done = Done::default();
        done.quest(7698, true);
        assert!(done.holds(8120, 7698) && !done.holds(8121, 7703));
        assert_eq!(done.text(), "q7698");
        done.quest(7698, false);
        assert_eq!(done, Done::default());
        done.quest(7698, true);
        done.toggle(8120, 7698);
        assert_eq!(done, Done::default());
    }

    #[test]
    fn colour_codes_leave_the_line() {
        let shown = colored("^ff0000Always^000000 shown ^zz");
        assert_eq!(shown[0], ([0xFF, 0, 0], "Always".to_owned(), None));
        assert_eq!(shown[1], ([0, 0, 0], " shown ".to_owned(), None));
        assert_eq!([levels([1, 10]), levels([90, 999])], ["Lv. 1 - 10", "Lv. 90+"]);
    }
}
