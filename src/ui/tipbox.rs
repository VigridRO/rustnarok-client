//! The Tip Box (Alt+D, /tip, its button in the menu, or a tip's link anywhere): the data's help pages, listed by group,
//! with a search over their titles, their search words and their text. A page opens with a banner; what a quest asks
//! for and whom to see for it are cards. It has the Glass look whatever the skin.

mod page;

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use crate::render::{Gpu, Texture};
use rustnarok_client::grf::Grf;
use rustnarok_client::lua::guide::Tip;
use rustnarok_client::lua::{ItemInfo, NaviTables};
use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, TipIcon, shadowed};
use crate::item_card::{BLUE, GOOD};
use crate::links::{self, Target};
use crate::window::{self, Chrome, Frame, ScrollBar, Thumb, TitleHit};
use crate::{Layer, contains, npc_say, offset};
use page::{Block, Group, LIST_PAGE, Need, Page};

pub const SIZE: [f32; 2] = [860.0, 580.0];
pub const HOME: [f32; 2] = [122.0, 110.0];
/// What the server's request to open a window calls it (`OUT_UI_TIP`); a page's number comes with it.
pub const UI_KIND: u8 = 5;
const TITLE: &str = "TIP BOX";
/// The page it opens on.
const FIRST_PAGE: u32 = 1;
const SEARCH: [f32; 4] = [16.0, 46.0, 206.0, 26.0];
/// The x that empties the search box, beside its magnifying glass.
const CLEAR: [f32; 4] = [182.0, 50.0, 18.0, 18.0];
/// The list's left edge and top, its width and height.
const LIST: [f32; 4] = [16.0, 80.0, 206.0, 456.0];
const ROW: f32 = 20.0;
/// Three stats a row.
const CHIP: [f32; 2] = [58.0, 18.0];
const CHIP_PITCH: f32 = 62.0;
const DIVIDER: f32 = 232.0;
const BACK: [f32; 4] = [244.0, 46.0, 28.0, 26.0];
const AHEAD: [f32; 4] = [276.0, 46.0, 28.0, 26.0];
const TIPS: [f32; 4] = [754.0, 46.0, 90.0, 26.0];
const PAGE: [f32; 4] = [244.0, 78.0, 600.0, 460.0];
const FOOT: f32 = 541.0;
const CLOSE: [f32; 4] = [764.0, 546.0, 80.0, 24.0];
/// The room over the banner, for the Poring's cap.
const OVER: f32 = 8.0;
/// The banner's title: its letters' size, the size of a long one's, and the room to the Poring.
const TITLE_SIZE: f32 = 18.0;
const LONG_TITLE_SIZE: f32 = 15.0;
const TITLE_ROOM: f32 = 455.0;
/// The banner's words: how wide they are, how far apart its lines, and the most of them; the rest go under it.
const LORE: f32 = 410.0;
const LORE_LINE: f32 = 18.0;
const LORE_MOST: usize = 6;
/// The banner's picture: the castle in Prontera's page, the box of it that shows, and how large.
const ART: &str = "data\\texture\\유저인터페이스\\tipbox\\tip04005.bmp";
const ART_BOX: [f32; 3] = [0.0, 18.0, 240.0];
const ART_SIZE: [f32; 2] = [310.0, 96.0];
pub const ART_KEY: &str = "tip_banner";
const CARD: [f32; 2] = [34.0, 5.0];
const NEED: f32 = 23.0;
const PAD: f32 = 12.0;
/// How far a line with a bullet is moved in.
const HANG: f32 = 14.0;
/// A picture is drawn at most this large, at the text's right.
const PICTURE: [f32; 2] = [210.0, 280.0];
/// The page scrolls by steps of this many pixels, and a step of the wheel is this many of them.
const STEP: f32 = 10.0;
const NOTCH: i32 = 4;
const SEARCH_MOST: usize = 40;
pub const LINK: [u8; 3] = [0x76, 0xD8, 0xFF];
const GOLD: [u8; 3] = [0xF6, 0xCE, 0x72];
const STATS: [&str; 6] = ["STR", "AGI", "VIT", "INT", "DEX", "LUK"];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Search,
    Clear,
    Group(Group),
    Row(u32),
    Back,
    Ahead,
    Tips,
    Close,
    Window,
}

/// A row of the list.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Row {
    /// A group's heading, and how many pages it has.
    Head(Group, usize),
    Tip(u32),
    /// The stats, side by side.
    Chips([Option<u32>; 3]),
}

type Pieces = Vec<([u8; 3], String, Option<Target>)>;

/// What the open page is drawn from: each piece with its place under the page's top left corner, and its height.
struct Laid {
    at: [f32; 2],
    height: f32,
    piece: Piece,
}

enum Piece {
    /// The banner, with its lines.
    Banner(links::LinkedLines),
    Line(Pieces),
    /// A line's bullet: blue, or green for a level.
    Mark(usize),
    Head(String),
    Note(String),
    /// The card behind what a quest asks for, this wide.
    Needs(f32),
    Pill(String),
    /// Someone to see: their town, their name, the link, and how wide their card is.
    Person(String, String, Target, f32),
}

pub struct Window {
    pub frame: Frame,
    pub typing: bool,
    search: String,
    /// None until the first frame it shows on.
    tips: Option<Rc<HashMap<u32, Tip>>>,
    found: Vec<u32>,
    open: Vec<Group>,
    rows: Vec<Row>,
    row: usize,
    page: u32,
    /// The pages before this one, and those left by going back, the nearest last.
    before: Vec<u32>,
    after: Vec<u32>,
    /// The page the pieces were made for.
    laid: Option<u32>,
    read: Page,
    pieces: Vec<Laid>,
    tall: f32,
    step: usize,
    thumbs: [Thumb; 2],
    /// The banner's title in large letters.
    title: Option<(String, Texture)>,
    opened: Instant,
}

impl Window {
    pub fn new(place: [f32; 2], page: Option<u32>) -> Self {
        let mut frame = Frame::new(place, SIZE[0]);
        frame.open = true;
        Self {
            frame,
            typing: false,
            search: String::new(),
            tips: None,
            found: Vec::new(),
            open: Group::ALL.into_iter().filter(|group| group.starts_open()).collect(),
            rows: Vec::new(),
            row: 0,
            page: page.unwrap_or(FIRST_PAGE),
            before: Vec::new(),
            after: Vec::new(),
            laid: None,
            read: Page::default(),
            pieces: Vec::new(),
            tall: 0.0,
            step: 0,
            thumbs: [Thumb::default(); 2],
            title: None,
            opened: crate::control::now(),
        }
    }

    /// Turns to a page; Back returns from it.
    pub fn open(&mut self, page: u32) {
        self.frame.minimized = false;
        if page != self.page {
            self.before.push(self.page);
            self.after.clear();
            self.page = page;
        }
    }

    /// A link took the player away: only its title stays up, and its page with it for when it's unfolded.
    pub fn leave(&mut self) {
        self.frame.minimized = true;
        self.typing = false;
    }

    fn turn(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.before, &mut self.after) } else { (&mut self.after, &mut self.before) };
        if let Some(page) = from.pop() {
            to.push(std::mem::replace(&mut self.page, page));
        }
    }

    /// Before each frame: takes the pages the first time, and lays the open page out when it turned.
    pub fn refresh(&mut self, tips: &Rc<HashMap<u32, Tip>>, font: &Font, navi: &NaviTables) {
        if self.tips.is_none() {
            self.tips = Some(tips.clone());
            self.find();
        }
        if self.laid == Some(self.page) {
            return;
        }
        (self.laid, self.step) = (Some(self.page), 0);
        self.read = self.tip().map(Page::read).unwrap_or_else(|| Page { lore: vec!["This page isn't in the client's data.".into()], ..Page::default() });
        self.lay(font, navi, PAGE[2]);
        if self.page_bar().range() > 0 {
            self.lay(font, navi, PAGE[2] - ScrollBar::WIDTH - 2.0);
        }
        self.list_rows();
        // Its row comes into view.
        if let Some(at) = self.rows.iter().position(|row| row.holds(self.page)) {
            let shown = self.list_bar().shown;
            if at < self.row || at >= self.row + shown {
                self.row = at.saturating_sub(shown / 2).min(self.list_bar().range());
            }
        }
    }

    /// Places the page's pieces in a page `width` wide.
    fn lay(&mut self, font: &Font, navi: &NaviTables, width: f32) {
        let line = font.line_height();
        let wrapped = |text: &str, width: f32| -> links::LinkedLines {
            let mut lines = crate::wrap_linked(font, &marked(text), width);
            for (color, _, target) in lines.iter_mut().flatten() {
                // A link that says no page is only words.
                target.take_if(|target| *target == Target::Tip(None));
                *color = if target.is_some() { LINK } else { ink(*color) };
            }
            lines
        };
        let mut lore: links::LinkedLines = Vec::new();
        // The words the banner has no room for, by paragraph: under it they wrap to another width.
        let mut rest: Vec<String> = Vec::new();
        for text in &self.read.lore {
            let mut lines = wrapped(text, LORE);
            let over = lines.split_off(lines.len().min(LORE_MOST - lore.len()));
            lore.extend(lines);
            if !over.is_empty() {
                let words = |line: &Vec<_>| line.iter().map(|(_, words, _): &([u8; 3], String, Option<Target>)| words.as_str()).collect::<String>();
                rest.push(over.iter().map(words).collect::<Vec<_>>().join(" "));
            }
        }
        let banner = if lore.is_empty() { 72.0 } else { (64.0 + lore.len() as f32 * LORE_LINE + 8.0).max(92.0) };
        let mut laid = Laying { pieces: Vec::new(), y: OVER + banner + 10.0, line };
        laid.pieces.push(Laid { at: [0.0, OVER], height: banner, piece: Piece::Banner(lore) });
        let body = laid.y;
        let picture = self.tip().is_some_and(|tip| tip.image.is_some());
        let wide = if picture { width - PICTURE[0] - PAD } else { width };
        for text in rest {
            laid.lines(wrapped(&text, wide - 8.0), 4.0);
        }
        for block in &self.read.blocks {
            match block {
                Block::Gap => laid.y += 8.0,
                Block::Text(text) => {
                    // A command stands out from what it does.
                    let text = match text.split_once(':').filter(|(command, _)| command.starts_with('/')) {
                        Some((command, does)) => format!("^663399{command}^000000:{does}"),
                        None => text.clone(),
                    };
                    laid.lines(wrapped(&text, wide - 8.0), 4.0);
                }
                Block::Bullet(text) => laid.bullet(wrapped(text, wide - 8.0 - HANG), 4.0),
                Block::Head(words) => {
                    laid.y += 3.0;
                    laid.put(4.0, line, Piece::Head(words.to_uppercase()));
                    laid.y += line + 5.0;
                }
                Block::Needs(needs) => {
                    let top = laid.y;
                    let card = laid.pieces.len();
                    laid.y += 8.0 + line + 5.0;
                    for need in needs {
                        match need {
                            Need::Level(pill, words) => {
                                let across = font.width(pill).ceil() + 18.0;
                                laid.put(PAD, line, Piece::Mark(1));
                                laid.put(PAD + HANG + 2.0, line, Piece::Pill(pill.clone()));
                                laid.put(PAD + HANG + across + 10.0, line, Piece::Line(vec![(TEXT, words.clone(), None)]));
                                laid.y += NEED;
                            }
                            Need::Other(text) => {
                                laid.bullet(muted_end(wrapped(text, wide - 2.0 * PAD - HANG)), PAD);
                                laid.y += 4.0;
                            }
                        }
                    }
                    laid.y += 4.0;
                    laid.pieces.insert(card, Laid { at: [0.0, top], height: laid.y - top, piece: Piece::Needs(wide) });
                    laid.y += 6.0;
                }
                Block::People { title, note, people } => {
                    laid.y += 3.0;
                    laid.put(0.0, line, Piece::Head(title.clone()));
                    laid.y += line + 3.0;
                    if let Some(note) = note {
                        laid.put(0.0, line, Piece::Note(note.clone()));
                        laid.y += line + 3.0;
                    }
                    laid.y += 3.0;
                    let columns = if picture || people.len() == 1 { 1 } else { 2 };
                    let across = ((wide - 8.0 * (columns - 1) as f32) / columns as f32).floor();
                    for (nth, person) in people.iter().enumerate() {
                        if nth > 0 && nth % columns == 0 {
                            laid.y += CARD[0] + CARD[1];
                        }
                        let (name, target) =
                            links::pieces(&marked(&person.link)).into_iter().find_map(|(name, target)| Some((name, target?))).unwrap_or_else(|| {
                                // A link that says no place opens nothing: its words alone stay.
                                (person.link.split("<INFO>").next().unwrap_or_default().trim_start_matches("<NAVI>").to_owned(), Target::Tip(None))
                            });
                        let town = person.town.clone().unwrap_or_else(|| town(&target, navi));
                        let name = name.trim_matches(['[', ']']).to_owned();
                        laid.put((nth % columns) as f32 * (across + 8.0), CARD[0], Piece::Person(town, name, target, across));
                    }
                    laid.y += CARD[0] + 6.0;
                }
            }
        }
        // The picture is as tall as this at most.
        self.tall = if picture { laid.y.max(body + PICTURE[1]) } else { laid.y };
        self.pieces = laid.pieces;
    }

    /// Before it's drawn: the banner's title in large letters, when it changed.
    pub fn write_title(&mut self, gpu: &Gpu, font: &Font) {
        let title = self.name(self.page);
        if self.title.as_ref().is_none_or(|(written, _)| *written != title) {
            let (shown, size) = self.fit_title(font, &title);
            self.title = Some((title, gpu.bold_sized(font, &shown, TEXT, size)));
        }
    }

    /// The title as it fits beside its level, and its letters' size.
    fn fit_title(&self, font: &Font, title: &str) -> (String, f32) {
        let level = self.read.level.as_ref().map_or(0.0, |level| font.width(&format!("Lv. {level}+")).ceil() + 26.0);
        let room = |size: f32| (TITLE_ROOM - level) * rustnarok_client::text::SIZE / size;
        let size = if font.ui_bold_width(title) <= room(TITLE_SIZE) { TITLE_SIZE } else { LONG_TITLE_SIZE };
        (glass::fit_bold(font, title, room(size)), size)
    }

    fn tip(&self) -> Option<&Tip> {
        self.tips.as_ref()?.get(&self.page)
    }

    fn title(&self, id: u32) -> &str {
        self.tips.as_ref().and_then(|tips| tips.get(&id)).map_or("", |tip| &tip.title)
    }

    /// A page's name in the list and its banner.
    fn name(&self, id: u32) -> String {
        let title = self.title(id);
        page::label(Group::of(id, title), title)
    }

    pub fn type_text(&mut self, text: &str) {
        let room = SEARCH_MOST.saturating_sub(self.search.chars().count());
        self.search.extend(text.chars().filter(|character| !character.is_control()).take(room));
        self.find();
    }

    pub fn backspace(&mut self) {
        self.search.pop();
        self.find();
    }

    /// Lists the pages with every word typed: those with them in the title first, then the ones the search words
    /// find, then the ones that say them. Nothing typed lists all of them, by group.
    fn find(&mut self) {
        self.row = 0;
        let Some(tips) = &self.tips else { return };
        let words: Vec<String> = self.search.split_whitespace().map(str::to_lowercase).collect();
        let has = |text: &str| {
            let text = text.to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        let rank = |tip: &Tip| [&tip.title, &tip.words, &tip.text].into_iter().position(|text| has(text));
        let mut found: Vec<(usize, u32)> =
            tips.iter().filter(|(_, tip)| tip.listed && !tip.title.is_empty()).filter_map(|(&id, tip)| Some((rank(tip)?, id))).collect();
        found.sort_unstable();
        self.found = found.into_iter().map(|(_, id)| id).collect();
        self.list_rows();
    }

    /// Makes the list's rows: what's found in its order while something is typed, else the groups, a closed one with
    /// the open page alone.
    fn list_rows(&mut self) {
        self.rows.clear();
        if !self.search.trim().is_empty() {
            self.rows.extend(self.found.iter().map(|&id| Row::Tip(id)));
            return;
        }
        let mut groups: HashMap<usize, Vec<u32>> = HashMap::new();
        for &id in &self.found {
            groups.entry(Group::of(id, self.title(id)) as usize).or_default().push(id);
        }
        for group in Group::ALL {
            let Some(ids) = groups.get(&(group as usize)) else { continue };
            self.rows.push(Row::Head(group, ids.len()));
            let open = self.open.contains(&group);
            if open && group == Group::Stats {
                self.rows.extend(ids.chunks(3).map(|ids| Row::Chips(std::array::from_fn(|n| ids.get(n).copied()))));
            } else {
                self.rows.extend(ids.iter().filter(|id| open || **id == self.page).map(|&id| Row::Tip(id)));
            }
        }
        self.row = self.row.min(self.list_bar().range());
    }

    fn list_bar(&self) -> ScrollBar {
        let at = self.frame.at([LIST[0] + LIST[2] - ScrollBar::WIDTH + 4.0, LIST[1]]);
        ScrollBar { at, height: LIST[3], shown: (LIST[3] / ROW) as usize, rows: self.rows.len(), first: self.row, size: ScrollBar::WIDTH }
    }

    fn page_bar(&self) -> ScrollBar {
        let at = self.frame.at([PAGE[0] + PAGE[2] - ScrollBar::WIDTH + 4.0, PAGE[1] + OVER]);
        let rows = (self.tall / STEP).ceil() as usize;
        ScrollBar { at, height: PAGE[3] - OVER, shown: (PAGE[3] / STEP) as usize, rows, first: self.step, size: ScrollBar::WIDTH }
    }

    /// The rows of the list that show, with their corners in the window.
    fn shown(&self) -> impl Iterator<Item = (Row, [f32; 2])> + '_ {
        let shown = self.rows.iter().skip(self.row).take(self.list_bar().shown);
        shown.enumerate().map(|(n, &row)| (row, [LIST[0], LIST[1] + n as f32 * ROW]))
    }

    /// What a press on the list's rows can be on, with the boxes.
    fn row_hits(&self) -> impl Iterator<Item = (Hit, [f32; 4])> + '_ {
        let wide = LIST[2] - ScrollBar::WIDTH;
        self.shown().flat_map(move |(row, [x, y])| -> Vec<(Hit, [f32; 4])> {
            match row {
                Row::Head(group, _) => vec![(Hit::Group(group), [x, y, wide, ROW])],
                Row::Tip(id) => vec![(Hit::Row(id), [x, y, wide, ROW])],
                Row::Chips(ids) => {
                    let ids = ids.into_iter().enumerate();
                    ids.filter_map(|(n, id)| Some((Hit::Row(id?), [x + n as f32 * CHIP_PITCH, y + 1.0, CHIP[0], CHIP[1]]))).collect()
                }
            }
        })
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(hit) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(hit));
        }
        let on = |[x, y, w, h]: [f32; 4]| contains([x, y], [w, h], local);
        if !self.search.is_empty() && on(CLEAR) {
            return Some(Hit::Clear);
        }
        let buttons = [(SEARCH, Hit::Search), (BACK, Hit::Back), (AHEAD, Hit::Ahead), (TIPS, Hit::Tips), (CLOSE, Hit::Close)];
        let row = || self.row_hits().find(|&(_, area)| on(area)).map(|(hit, _)| hit);
        Some(buttons.into_iter().find(|&(area, _)| on(area)).map(|(_, hit)| hit).or_else(row).unwrap_or(Hit::Window))
    }

    /// A click inside; its closing is the game's to answer, and its links the link code's.
    pub fn click(&mut self, hit: Hit) {
        match hit {
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Search => self.typing = true,
            Hit::Clear => {
                self.search.clear();
                self.typing = true;
                self.find();
            }
            Hit::Group(group) => {
                if self.open.contains(&group) {
                    self.open.retain(|open| *open != group);
                } else {
                    self.open.push(group);
                }
                self.list_rows();
            }
            Hit::Row(page) => self.open(page),
            Hit::Back => self.turn(true),
            Hit::Ahead => self.turn(false),
            Hit::Tips => self.open(LIST_PAGE),
            Hit::Close | Hit::Window => {}
        }
    }

    /// The wheel scrolls what the pointer is over: the list, or the page.
    pub fn wheel(&mut self, cursor: [f32; 2], notches: i32) {
        let moved = |first: usize, by: i32, range: usize| (first as i64 + i64::from(by)).clamp(0, range as i64) as usize;
        if cursor[0] < self.frame.at([DIVIDER, 0.0])[0] {
            self.row = moved(self.row, notches, self.list_bar().range());
        } else {
            self.step = moved(self.step, notches * NOTCH, self.page_bar().range());
        }
    }

    /// A press on a scroll bar; whether it was on one.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        if self.frame.minimized {
            return false;
        }
        let row = self.list_bar().press(cursor, &mut self.thumbs[0]);
        let step = self.page_bar().press(cursor, &mut self.thumbs[1]);
        (self.row, self.step) = (row.unwrap_or(self.row), step.unwrap_or(self.step));
        row.is_some() || step.is_some()
    }

    pub fn drag_thumb(&mut self, y: f32) {
        self.row = self.thumbs[0].first(y).unwrap_or(self.row);
        self.step = self.thumbs[1].first(y).unwrap_or(self.step);
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumbs[0].stop() | self.thumbs[1].stop()
    }

    /// The pictures the open page needs.
    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let lines = self.pieces.iter().flat_map(|laid| match &laid.piece {
            Piece::Line(pieces) => std::slice::from_ref(pieces),
            Piece::Banner(lines) => lines,
            _ => &[],
        });
        let drawn = pictures(lines.flatten(), items);
        self.tip().and_then(|tip| tip.image.clone()).into_iter().chain(drawn).collect()
    }

    /// For the test driver: the page open, how many the list has, and what's typed.
    pub fn state(&self) -> (u32, &str, usize, &str) {
        (self.page, self.tip().map_or("", |tip| &tip.title), self.found.len(), &self.search)
    }

    /// For the test driver: the buttons, the list's rows as `tip_row:<page>` and its headings as `tip_group:<name>`.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.frame.minimized {
            return Vec::new();
        }
        let placed = |[x, y, w, h]: [f32; 4]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        let fixed = [("tip_search", SEARCH), ("tip_back", BACK), ("tip_ahead", AHEAD), ("tip_list", TIPS), ("tip_close", CLOSE)];
        let mut boxes = fixed.map(|(name, area)| (name.to_owned(), placed(area))).to_vec();
        if !self.search.is_empty() {
            boxes.push(("tip_clear".to_owned(), placed(CLEAR)));
        }
        boxes.extend(self.row_hits().filter_map(|(hit, area)| match hit {
            Hit::Row(id) => Some((format!("tip_row:{id}"), placed(area))),
            Hit::Group(group) => Some((format!("tip_group:{}", group.name().to_lowercase()), placed(area))),
            _ => None,
        }));
        for (name, bar) in [("tip_rows_thumb", self.list_bar()), ("tip_page_thumb", self.page_bar())] {
            boxes.extend(bar.boxes().map(|[_, _, thumb]| (name.to_owned(), thumb)));
        }
        boxes
    }

    /// Draws it and gives the links on it, with their boxes.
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
        let corner = |[x, y, _, _]: [f32; 4]| at([x, y]);
        let size = |[_, _, w, h]: [f32; 4]| [w, h];
        glass::draw_search_box(layer, glass, font, corner(SEARCH), size(SEARCH), &self.search, "Search the tips...", self.typing, caret);
        if !self.search.is_empty() {
            if hit == Some(Hit::Clear) {
                glass.slot_hover.draw(layer, corner(CLEAR), size(CLEAR));
            }
            layer.sprites.push((&glass.tip.clear, offset(corner(CLEAR), [4.0, 5.0]), glass.tip.clear.size));
        }
        for (area, label, enabled, over) in [(BACK, "<", !self.before.is_empty(), Hit::Back), (AHEAD, ">", !self.after.is_empty(), Hit::Ahead)] {
            glass::draw_label_button(layer, glass, font, corner(area), size(area), label, false, enabled, hit == Some(over));
        }
        let over = hit == Some(Hit::Tips);
        glass.tech.btn_secondary[usize::from(over)].draw(layer, corner(TIPS), size(TIPS));
        let icon = &glass.tech.icon_list;
        let across = icon.size[0] + 6.0 + font.width("Tip List");
        let from = ((TIPS[2] - across) * 0.5).floor();
        layer.sprites.push((icon, offset(corner(TIPS), [from, ((TIPS[3] - icon.size[1]) * 0.5).floor()]), icon.size));
        let words = offset(corner(TIPS), [from + icon.size[0] + 6.0, ((TIPS[3] - font.line_height()) * 0.5).floor()]);
        shadowed(layer, "Tip List".to_owned(), words, if over { GOLD_TEXT } else { TEXT }, false);
        layer.sprites.push((&glass.guide.divider, at([DIVIDER, 42.0]), [1.0, FOOT - 42.0]));

        let mut links = Vec::new();
        links.extend(self.draw_path(layer, glass, font, pointer));
        self.draw_list(layer, tooltip, chrome, glass, font, hit);
        self.draw_page(layer, tooltip, chrome, glass, icons, items, font, pointer, &mut links);

        layer.sprites.push((&glass.tech.line_slate, at([LIST[0], FOOT]), [SIZE[0] - 2.0 * LIST[0], 1.0]));
        let poring = &glass.tip.poring;
        layer.sprites.push((poring, at([PAGE[0], CLOSE[1] + 3.0]), poring.size));
        let hint = if window::glass() { "Click any NPC link to warp straight there." } else { "Click any NPC link to start auto-navigation." };
        shadowed(layer, hint.to_owned(), at([PAGE[0] + poring.size[0] + 7.0, CLOSE[1] + 5.0]), MUTED, false);
        glass::draw_label_button(layer, glass, font, corner(CLOSE), size(CLOSE), "CLOSE", false, true, hit == Some(Hit::Close));
        links
    }

    /// Where the page is: its group, then the page it belongs to, which opens, or its own name.
    fn draw_path<'a>(&self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, pointer: [f32; 2]) -> Option<([f32; 4], Target)> {
        let [mut x, y] = self.frame.at([AHEAD[0] + AHEAD[2] + 12.0, AHEAD[1] + ((AHEAD[3] - font.line_height()) * 0.5).floor()]);
        let end = self.frame.at([TIPS[0] - 10.0, 0.0])[0];
        let group = Group::of(self.page, self.title(self.page));
        shadowed(layer, group.name().to_owned(), [x, y], MUTED, false);
        x += font.width(group.name()) + 7.0;
        let fold = &glass.tip.folds[0];
        layer.sprites.push((fold, [x, y + ((font.line_height() - fold.size[1]) * 0.5).floor()], fold.size));
        x += fold.size[0] + 6.0;
        let parent = self.read.parent.filter(|id| !self.title(*id).is_empty());
        let words = parent.map_or_else(|| self.name(self.page), |id| short_name(&self.name(id)).to_owned());
        let words = glass::fit_bold(font, &words, end - x);
        let area = [x, y, font.ui_bold_width(&words), font.line_height()];
        let over = parent.is_some() && contains([area[0], area[1]], [area[2], area[3]], pointer);
        if over {
            layer.sprites.push((&glass.tech.line_cyan, [x, y + area[3]], [area[2], 1.0]));
        }
        shadowed(layer, words, [x, y], if over { LINK } else { TEXT }, true);
        Some((area, Target::Tip(Some(parent?))))
    }

    fn draw_list<'a>(&'a self, layer: &mut Layer<'a>, tooltip: &mut Layer<'a>, chrome: &'a Chrome, glass: &'a glass::Assets, font: &Font, hit: Option<Hit>) {
        let wide = LIST[2] - ScrollBar::WIDTH;
        let down = ((ROW - font.line_height()) * 0.5).floor();
        let middle = |height: f32| ((ROW - height) * 0.5).floor();
        for (row, corner) in self.shown() {
            let [x, y] = self.frame.at(corner);
            match row {
                Row::Head(group, count) => {
                    let over = hit == Some(Hit::Group(group));
                    let fold = &glass.tip.folds[usize::from(self.open.contains(&group))];
                    layer.sprites.push((fold, [x, y + middle(fold.size[1])], fold.size));
                    let name = group.name().to_uppercase();
                    let from = x + 13.0 + font.ui_bold_width(&name) + 8.0;
                    shadowed(layer, name, [x + 13.0, y + down], if over { GOLD_TEXT } else { [0xD8, 0xB4, 0x70] }, true);
                    let count = if self.open.contains(&group) { String::new() } else { count.to_string() };
                    let end = x + wide - if count.is_empty() { 0.0 } else { font.width(&count) + 8.0 };
                    layer.sprites.push((&glass.log.rule, [from, y + (ROW * 0.5).floor()], [(end - from).max(0.0), 1.0]));
                    shadowed(layer, count, [end + 6.0, y + down], MUTED, false);
                }
                Row::Tip(id) => {
                    let (open, over) = (id == self.page, hit == Some(Hit::Row(id)));
                    if open {
                        // A thin gold line round the blue one.
                        glass.guide.open_card.draw(layer, [x, y], [wide, ROW]);
                        glass.slot_cyan.draw(layer, [x + 1.0, y + 1.0], [wide - 2.0, ROW - 2.0]);
                        let dot = &glass.tech.dot_cyan;
                        layer.sprites.push((dot, [x + wide - dot.size[0] - 7.0, y + middle(dot.size[1])], dot.size));
                    } else if over {
                        glass.slot.draw(layer, [x, y], [wide, ROW]);
                    }
                    let title = self.title(id);
                    let group = Group::of(id, title);
                    let icon = glass.tip.icon(icon(id, group));
                    layer.sprites.push((icon, [x + 5.0, y + middle(icon.size[1])], icon.size));
                    let name = page::label(group, title);
                    let shown = window::fit(font, &name, wide - 28.0 - if open { 16.0 } else { 4.0 });
                    if over && shown != name {
                        window::tooltip(tooltip, chrome, font, &name, [x + 8.0, y - 24.0], [255; 3]);
                    }
                    shadowed(layer, shown, [x + 26.0, y + down], if open || over { GOLD_TEXT } else { TEXT }, false);
                }
                Row::Chips(ids) => {
                    for (n, id) in ids.into_iter().enumerate() {
                        let Some(id) = id else { continue };
                        let (open, over) = (id == self.page, hit == Some(Hit::Row(id)));
                        let place = [x + n as f32 * CHIP_PITCH, y + 1.0];
                        (if open || over { &glass.slot_cyan } else { &glass.slot }).draw(layer, place, CHIP);
                        let name = self.name(id);
                        let name = name.split(' ').next().unwrap_or_default();
                        let gem = &glass.tip.gems[STATS.iter().position(|stat| *stat == name).unwrap_or(0)];
                        layer.sprites.push((gem, offset(place, [7.0, ((CHIP[1] - gem.size[1]) * 0.5).floor()]), gem.size));
                        let words = offset(place, [19.0, ((CHIP[1] - font.line_height()) * 0.5).floor()]);
                        shadowed(layer, window::fit(font, name, CHIP[0] - 22.0), words, if open || over { GOLD_TEXT } else { TEXT }, false);
                    }
                }
            }
        }
        if self.found.is_empty() {
            let words = if self.tips.as_ref().is_none_or(|tips| tips.is_empty()) { "No tips in the data." } else { "No tip has these words." };
            let place = glass::centred_text(font, self.frame.at([LIST[0], LIST[1]]), [LIST[2], 80.0], words, false);
            shadowed(layer, words.to_owned(), place, MUTED, false);
        }
        glass::draw_scroll_bar(layer, glass, &self.list_bar());
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_page<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        pointer: [f32; 2],
        links: &mut Vec<([f32; 4], Target)>,
    ) {
        let [x, y] = self.frame.at([PAGE[0], PAGE[1]]);
        let panel = [x, y, PAGE[2], PAGE[3]];
        let wide = if self.page_bar().range() > 0 { PAGE[2] - ScrollBar::WIDTH - 2.0 } else { PAGE[2] };
        layer.clipped(Some(panel));
        let top = y - self.step as f32 * STEP;
        // The picture scrolls with the text.
        if let Some(Some(picture)) = self.tip().and_then(|tip| tip.image.as_ref()).and_then(|path| icons.get(path)) {
            let [w, h] = picture.size;
            let scale = (PICTURE[0] / w).min(PICTURE[1] / h).min(1.0);
            let shown = [(w * scale).floor(), (h * scale).floor()];
            let under = self.pieces.first().map_or(0.0, |banner| banner.at[1] + banner.height + 10.0);
            let place = [x + wide - shown[0] - 2.0, top + under];
            glass.guide.banner.draw(layer, offset(place, [-2.0; 2]), [shown[0] + 4.0, shown[1] + 4.0]);
            layer.sprites.push((picture, place, shown));
        }
        let mut flow = Flow { font, glass, chrome, icons, items, panel, pointer, links: Vec::new() };
        let line = font.line_height();
        for Laid { at, height, piece } in &self.pieces {
            let ([left, up], height) = ([x + at[0], top + at[1]], *height);
            // The Poring stands out of its banner.
            if up + height + 20.0 < panel[1] || up - OVER > panel[1] + panel[3] {
                continue;
            }
            match piece {
                Piece::Banner(lore) => self.draw_banner(layer, tooltip, glass, icons, font, &mut flow, lore, [left, up], [wide, height]),
                Piece::Line(pieces) => {
                    flow.line(layer, tooltip, pieces, [left, up], height);
                }
                Piece::Mark(kind) => {
                    let mark = &glass.tip.marks[*kind];
                    layer.sprites.push((mark, [left, up + ((height - mark.size[1]) * 0.5).floor()], mark.size));
                }
                Piece::Head(words) => {
                    let from = font.ui_bold_width(words).ceil() + 8.0;
                    layer.sprites.push((&glass.log.rule, [left + from, up + (line * 0.5).floor()], [(wide * 0.5 - from).max(40.0), 1.0]));
                    shadowed(layer, words.clone(), [left, up], GOLD, true);
                }
                Piece::Note(words) => shadowed(layer, words.clone(), [left, up], MUTED, false),
                Piece::Needs(across) => {
                    glass.tech.row_bar.draw(layer, [left, up], [*across, height]);
                    layer.sprites.push((&glass.guide.accents[1], [left, up], [3.0, height]));
                    shadowed(layer, "PREREQUISITES".to_owned(), [left + PAD, up + 7.0], GOLD, true);
                }
                Piece::Pill(words) => {
                    glass.item_card.pill(GOOD).draw(layer, [left, up - 2.0], [font.width(words).ceil() + 16.0, line + 4.0]);
                    shadowed(layer, words.clone(), [left + 8.0, up], GOOD, false);
                }
                Piece::Person(town, name, target, across) => {
                    let area = npc_say::cut([left, up, *across, height], panel);
                    let over = area.is_some_and(|area| contains([area[0], area[1]], [area[2], area[3]], pointer));
                    glass.tech.btn_secondary[usize::from(over)].draw(layer, [left, up], [*across, height]);
                    let down = ((height - line) * 0.5).floor();
                    let pin = &glass.guide.pin;
                    layer.sprites.push((pin, [left + 11.0, up + ((height - pin.size[1]) * 0.5).floor()], pin.size));
                    // The town keeps at least a third of the card.
                    let go = &glass.tip.go;
                    let town_wide = (font.ui_bold_width(town).ceil() + 40.0).min(*across * 0.45);
                    let shown = window::fit(font, name, across - town_wide - go.size[0] - 34.0);
                    let button = [font.width(&shown).ceil() + go.size[0] + 24.0, 22.0];
                    let place = [left + across - button[0] - 7.0, up + ((height - button[1]) * 0.5).floor()];
                    glass.item_card.pill(BLUE).draw(layer, place, button);
                    layer.sprites.push((go, offset(place, [button[0] - go.size[0] - 9.0, ((button[1] - go.size[1]) * 0.5).floor()]), go.size));
                    let label = glass::fit_bold(font, town, place[0] - left - 34.0);
                    if over && (shown != *name || label != *town) {
                        window::tooltip(tooltip, chrome, font, &format!("{town}: {name}"), [left + 8.0, up - 22.0], [255; 3]);
                    }
                    shadowed(layer, label, [left + 27.0, up + down], TEXT, true);
                    shadowed(layer, shown, [place[0] + 9.0, up + down], if over { GOLD_TEXT } else { BLUE }, false);
                    links.extend(area.map(|area| (area, target.clone())));
                }
            }
        }
        links.append(&mut flow.links);
        layer.clipped(None);
        glass::draw_scroll_bar(layer, glass, &self.page_bar());
    }

    /// The page's tags, its title and level and its first lines, over Prontera's castle and the Poring that studies.
    #[allow(clippy::too_many_arguments)]
    fn draw_banner<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        font: &Font,
        flow: &mut Flow<'a, '_>,
        lore: &links::LinkedLines,
        [x, y]: [f32; 2],
        [wide, height]: [f32; 2],
    ) {
        glass.guide.banner.draw(layer, [x, y], [wide, height]);
        if let Some(art) = icons.get(ART_KEY).and_then(Option::as_ref) {
            // A low banner shows the castle smaller.
            let tall = (height - 4.0).min(ART_SIZE[1]);
            let across = (ART_SIZE[0] * tall / ART_SIZE[1]).floor();
            layer.sprites.push((art, [x + wide - across - 2.0, y + height - 2.0 - tall], [across, tall]));
        }
        let scholar = &glass.tip.scholar;
        let part = ((height + OVER) / glass::SCHOLAR[1]).min(1.0);
        let shown = scholar.size.map(|side| (side * part).round());
        let seconds = crate::control::now().saturating_duration_since(self.opened).as_secs_f32();
        let bob = (seconds * 1.8).sin() * 1.5;
        layer.sprites.push((scholar, [x + wide - shown[0] - 14.0, y + (height - shown[1]) * 0.5 - 2.0 + bob], shown));

        let group = Group::of(self.page, self.title(self.page));
        let mut left = x + 14.0;
        let mut tag = |layer: &mut Layer<'a>, words: String, color: [u8; 3]| {
            let across = font.label_width(&words, true).ceil() + 16.0;
            glass.item_card.pill(color).draw(layer, [left, y + 9.0], [across, 17.0]);
            shadowed(layer, words, [left + 8.0, y + 9.0 + ((17.0 - font.line_height()) * 0.5).floor()], color, true);
            left += across + 6.0;
        };
        tag(layer, if group == Group::Quests { "QUEST".into() } else { group.name().to_uppercase() }, GOLD);
        let parent = self.read.parent.map(|id| self.title(id)).and_then(page::episode);
        if let Some(episode) = self.read.episode.as_ref().or(parent.as_ref()) {
            tag(layer, format!("EP {episode}"), BLUE);
        }
        if let Some((_, title)) = &self.title {
            layer.sprites.push((title, [x + 14.0, y + 31.0], title.size));
            if let Some(level) = &self.read.level {
                let (words, left) = (format!("Lv. {level}+"), x + 14.0 + title.size[0] + 10.0);
                let down = ((title.size[1] - 18.0) * 0.5).floor();
                glass.item_card.pill(GOOD).draw(layer, [left, y + 31.0 + down], [font.width(&words).ceil() + 16.0, 18.0]);
                shadowed(layer, words, [left + 8.0, y + 31.0 + down + ((18.0 - font.line_height()) * 0.5).floor()], GOOD, false);
            }
        }
        for (n, pieces) in lore.iter().enumerate() {
            flow.line(layer, tooltip, pieces, [x + 14.0, y + 57.0 + n as f32 * LORE_LINE], font.line_height());
        }
    }
}

impl Row {
    fn holds(&self, page: u32) -> bool {
        match self {
            Self::Head(..) => false,
            Self::Tip(id) => *id == page,
            Self::Chips(ids) => ids.contains(&Some(page)),
        }
    }
}

/// The page's pieces as they're placed, from the top down.
struct Laying {
    pieces: Vec<Laid>,
    y: f32,
    line: f32,
}

impl Laying {
    fn put(&mut self, x: f32, height: f32, piece: Piece) {
        self.pieces.push(Laid { at: [x, self.y], height, piece });
    }

    fn lines(&mut self, lines: links::LinkedLines, x: f32) {
        for pieces in lines {
            let height = npc_say::line_height(self.line, &pieces);
            self.put(x, height, Piece::Line(pieces));
            self.y += height + 4.0;
        }
    }

    /// Lines after a bullet, all moved in.
    fn bullet(&mut self, lines: links::LinkedLines, x: f32) {
        // The words stand on the bottom of a line that a picture makes taller.
        let first = lines.first().map_or(self.line, |pieces| npc_say::line_height(self.line, pieces));
        self.pieces.push(Laid { at: [x, self.y + first - self.line], height: self.line, piece: Piece::Mark(0) });
        self.lines(lines, x + HANG);
    }
}

/// "completed" after a quest's link is quieter than the link.
fn muted_end(mut lines: links::LinkedLines) -> links::LinkedLines {
    for (color, _, target) in lines.iter_mut().flatten() {
        if target.is_none() {
            *color = MUTED;
        }
    }
    lines
}

/// The data's colours, made for white paper, as this page's: its purple headings amber, its blue terms green, its red
/// a lighter one.
fn ink(color: [u8; 3]) -> [u8; 3] {
    match color {
        [0x66, 0x33, 0x99] => GOLD,
        [0x3B, 0x48, 0x8C] => GOOD,
        [red, green, blue] if red >= 0xE0 && green < 0x40 && blue < 0x60 => [0xFF, 0x9C, 0x90],
        color => npc_say::glass_color(color),
    }
}

/// What a link's map is called, or its file's name.
fn town(target: &Target, navi: &NaviTables) -> String {
    let Target::Navi { map, .. } = target else { return String::new() };
    let map = crate::navigation::navi_map(navi, map);
    navi.maps.get(&map).filter(|name| !name.is_empty()).cloned().unwrap_or(map)
}

/// "Episode 16.1 Banquet for Heroes" as "Episode 16.1"; another name whole.
fn short_name(name: &str) -> &str {
    let numbered =
        ["Episode ", "Chapter "].iter().find_map(|word| name.strip_prefix(word)).filter(|rest| rest.starts_with(|first: char| first.is_ascii_digit()));
    numbered.map_or(name, |rest| &name[..name.len() - rest.len() + rest.find(' ').unwrap_or(rest.len())])
}

fn icon(id: u32, group: Group) -> TipIcon {
    match (id, group) {
        (2, _) | (_, Group::Settings) => TipIcon::Command,
        (_, Group::General) => TipIcon::Book,
        (3, _) => TipIcon::Heart,
        (4, _) => TipIcon::Drop,
        (5, _) => TipIcon::Up,
        (12, _) => TipIcon::Sparkle,
        (13, _) => TipIcon::Scales,
        (16, _) => TipIcon::Star,
        (18, _) => TipIcon::Lens,
        (_, Group::Battle) => TipIcon::Swords,
        (_, Group::Quests) => TipIcon::Scroll,
        (_, Group::Items) => TipIcon::Pouch,
        (_, Group::Controls) => TipIcon::Aim,
        (_, Group::World) => TipIcon::Globe,
        (_, Group::Dungeons) => TipIcon::Tower,
        (_, Group::Gear) => TipIcon::Armor,
        (_, Group::Pets) => TipIcon::Paw,
        (_, Group::Community) => TipIcon::Bubble,
        (_, Group::Jobs | Group::Character) => TipIcon::People,
        (_, Group::Stats | Group::Traits) => TipIcon::Star,
        (_, Group::More) => TipIcon::Gear,
    }
}

/// Loads the banner's picture, its sky fading into the banner.
pub fn load_art(gpu: &Gpu, grf: &Grf) -> Option<Texture> {
    let image = crate::render::load_image(grf, ART).ok()?;
    let mut picture = crate::guide::banner_picture(&image, ART_BOX, ART_SIZE);
    let tall = picture.height() as f32;
    for (_, y, pixel) in picture.enumerate_pixels_mut() {
        pixel.0[3] = (f32::from(pixel.0[3]) * (y as f32 / (tall * 0.35)).min(1.0) * 0.8) as u8;
    }
    Some(gpu.texture_hd(&picture, 2.0))
}

/// The data's text with its links and pictures marked.
pub fn marked(text: &str) -> String {
    npc_say::picture_runs(&links::mark(text, &|item| item.id.to_string()))
}

/// The icon files of the items pictured in these pieces.
pub fn pictures<'a>(
    pieces: impl Iterator<Item = &'a ([u8; 3], String, Option<Target>)> + 'a,
    items: &'a HashMap<u32, ItemInfo>,
) -> impl Iterator<Item = String> + 'a {
    pieces.filter_map(|(_, _, target)| match target {
        Some(Target::Picture(id)) => items.get(id).map(|info| crate::inventory::icon_path(info, true)),
        _ => None,
    })
}

/// Draws lines of text with links and items' pictures inside `panel`, and keeps the boxes a click opens something in.
pub struct Flow<'a, 'b> {
    pub font: &'b Font,
    pub glass: &'a glass::Assets,
    pub chrome: &'a Chrome,
    pub icons: &'a HashMap<String, Option<Texture>>,
    pub items: &'b HashMap<u32, ItemInfo>,
    pub panel: [f32; 4],
    pub pointer: [f32; 2],
    pub links: Vec<([f32; 4], Target)>,
}

impl<'a> Flow<'a, '_> {
    /// One line from `x`, `top`, `height` tall, its text on its bottom. Gives where it ends.
    pub fn line(
        &mut self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        pieces: &[([u8; 3], String, Option<Target>)],
        [mut x, top]: [f32; 2],
        height: f32,
    ) -> f32 {
        for (color, piece, target) in pieces {
            // An item's picture opens the item, and names it while it's pointed at.
            if let Some(Target::Picture(id)) = target {
                let size = npc_say::PICTURE;
                let corner = [x, top + height - size];
                let info = self.items.get(id);
                if let Some(icon) = info.and_then(|info| self.icons.get(&crate::inventory::icon_path(info, true))).and_then(Option::as_ref) {
                    layer.sprites.push((icon, corner, icon.size));
                }
                if let Some(area) = npc_say::cut([corner[0], corner[1], size, size], self.panel).filter(|_| info.is_some()) {
                    if contains([area[0], area[1]], [area[2], area[3]], self.pointer) {
                        let name = crate::inventory::item_name(self.items, *id, true, 0);
                        window::tooltip(tooltip, self.chrome, self.font, &name, offset(corner, [0.0, -24.0]), [255; 3]);
                    }
                    self.links.push((area, Target::Item(links::ItemLink { id: *id, ..Default::default() })));
                }
                x += size;
                continue;
            }
            let width = self.font.width(piece);
            shadowed(
                layer,
                piece.clone(),
                [x, top + height - self.font.line_height()],
                if target.is_some() { LINK } else { npc_say::glass_color(*color) },
                false,
            );
            if let Some(target) = target {
                layer.sprites.push((&self.glass.tech.line_cyan, [x, top + height - 1.0], [width, 1.0]));
                if let Some(area) = npc_say::cut([x, top + height - self.font.line_height(), width, self.font.line_height()], self.panel) {
                    self.links.push((area, target.clone()));
                }
            }
            x += width;
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Window {
        let tip = |title: &str, words: &str, text: &str, listed: bool| Tip { title: title.into(), words: words.into(), text: text.into(), listed, image: None };
        let tips = HashMap::from([
            (1, tip("Tip Box", "", "Type /tip", true)),
            (2, tip("Pet System", "taming egg", "Feed it", true)),
            (3, tip("Taming", "", "Catch a Poring", true)),
            (4, tip("Taming notes", "", "", false)),
        ]);
        let mut window = Window::new(HOME, None);
        window.tips = Some(Rc::new(tips));
        window.find();
        window
    }

    #[test]
    fn finds_titles_first_then_words_then_text() {
        let mut window = window();
        assert_eq!(window.found, [1, 2, 3], "nothing typed lists every page but the unlisted");
        window.type_text("TAMING");
        assert_eq!(window.found, [3, 2]);
        for _ in 0..6 {
            window.backspace();
        }
        window.type_text("a poring\n");
        assert_eq!((window.search.as_str(), &window.found[..]), ("a poring", &[3][..]));
        window.type_text(" zzz");
        assert!(window.found.is_empty());
    }

    #[test]
    fn goes_back_and_ahead_through_the_pages_read() {
        let mut window = window();
        window.open(2);
        window.open(3);
        window.open(3);
        window.click(Hit::Back);
        assert_eq!((window.page, window.after.len()), (2, 1));
        window.click(Hit::Back);
        window.click(Hit::Back);
        assert_eq!(window.page, 1);
        window.click(Hit::Ahead);
        assert_eq!(window.page, 2);
        // A new page forgets the way ahead.
        window.open(1);
        window.click(Hit::Ahead);
        assert_eq!(window.page, 1);
    }

    #[test]
    fn its_rows_and_buttons_take_the_pointer() {
        let mut window = window();
        let on = |window: &Window, [x, y, w, h]: [f32; 4]| window.hit([x + w * 0.5, y + h * 0.5]);
        // A closed group hides its pages until its heading is pressed.
        let group = Group::of(3, "Taming");
        assert!(!group.starts_open() && !window.button_boxes().iter().any(|(name, _)| name == "tip_row:3"));
        let heading = window.button_boxes().into_iter().find(|(name, _)| *name == format!("tip_group:{}", group.name().to_lowercase())).unwrap().1;
        assert_eq!(on(&window, heading), Some(Hit::Group(group)));
        window.click(Hit::Group(group));
        let boxes = window.button_boxes();
        let find = |name: &str| boxes.iter().find(|(known, _)| known == name).unwrap().1;
        assert_eq!(on(&window, find("tip_row:3")), Some(Hit::Row(3)));
        assert_eq!(on(&window, find("tip_search")), Some(Hit::Search));
        assert_eq!(on(&window, find("tip_list")), Some(Hit::Tips));
        assert_eq!(on(&window, find("tip_close")), Some(Hit::Close));
        window.type_text("tam");
        let clear = window.button_boxes().into_iter().find(|(name, _)| name == "tip_clear").unwrap().1;
        assert_eq!(on(&window, clear), Some(Hit::Clear));
        window.click(Hit::Clear);
        assert_eq!((window.search.as_str(), window.found.len()), ("", 3));
        window.frame.minimized = true;
        assert_eq!(on(&window, find("tip_row:3")), None);
    }
}
