//! The Tip Box (Alt+D, /tip, its button in the menu, or a tip's link anywhere): the data's help pages, with a search
//! over their titles, their search words and their text. It has the Glass look whatever the skin.

use std::collections::HashMap;
use std::rc::Rc;

use crate::render::Texture;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::lua::guide::Tip;
use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, shadowed};
use crate::links::{self, Target};
use crate::window::{self, Chrome, Frame, ScrollBar, Thumb, TitleHit};
use crate::{Layer, contains, npc_say, offset};

pub const SIZE: [f32; 2] = [780.0, 500.0];
pub const HOME: [f32; 2] = [156.0, 132.0];
/// What the server's request to open a window calls it (`OUT_UI_TIP`); a page's number comes with it.
pub const UI_KIND: u8 = 5;
const TITLE: &str = "TIP BOX";
/// The page it opens on, and the one that lists the others.
const FIRST_PAGE: u32 = 1;
const LIST_PAGE: u32 = 1000;
const SEARCH: [f32; 4] = [14.0, 46.0, 222.0, 26.0];
/// The titles found: their list's left edge and width, its top and height.
const LIST: [f32; 4] = [14.0, 80.0, 222.0, 406.0];
const ROW: f32 = 22.0;
const BACK: [f32; 4] = [250.0, 46.0, 28.0, 26.0];
const AHEAD: [f32; 4] = [282.0, 46.0, 28.0, 26.0];
const TIPS: [f32; 4] = [694.0, 46.0, 72.0, 26.0];
/// The page's panel, and the space round its text.
const PAGE: [f32; 4] = [250.0, 80.0, 516.0, 406.0];
const PAD: f32 = 12.0;
/// A picture is drawn at most this large, at the text's right.
const PICTURE: [f32; 2] = [210.0, 280.0];
/// The text scrolls by steps of this many pixels, and a step of the wheel is this many of them.
const STEP: f32 = 10.0;
const NOTCH: i32 = 4;
const SEARCH_MOST: usize = 40;
const LINK: [u8; 3] = [0x76, 0xD8, 0xFF];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Search,
    Row(u32),
    Back,
    Ahead,
    Tips,
    Window,
}

pub struct Window {
    pub frame: Frame,
    pub typing: bool,
    search: String,
    /// None until the first frame it shows on.
    tips: Option<Rc<HashMap<u32, Tip>>>,
    found: Vec<u32>,
    row: usize,
    page: u32,
    /// The pages before this one, and those left by going back, the nearest last.
    before: Vec<u32>,
    after: Vec<u32>,
    /// The page the lines were made for.
    laid: Option<u32>,
    lines: links::LinkedLines,
    line_height: f32,
    step: usize,
    thumbs: [Thumb; 2],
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
            row: 0,
            page: page.unwrap_or(FIRST_PAGE),
            before: Vec::new(),
            after: Vec::new(),
            laid: None,
            lines: Vec::new(),
            line_height: 15.0,
            step: 0,
            thumbs: [Thumb::default(); 2],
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

    fn turn(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.before, &mut self.after) } else { (&mut self.after, &mut self.before) };
        if let Some(page) = from.pop() {
            to.push(std::mem::replace(&mut self.page, page));
        }
    }

    /// Before each frame: takes the pages the first time, and lays the open page's text out when it turned.
    pub fn refresh(&mut self, tips: &Rc<HashMap<u32, Tip>>, font: &Font) {
        if self.tips.is_none() {
            self.tips = Some(tips.clone());
            self.find();
        }
        if self.laid == Some(self.page) {
            return;
        }
        (self.laid, self.step, self.line_height) = (Some(self.page), 0, font.line_height());
        let width = self.text_width();
        let words = self.tip().map_or_else(|| "This page isn't in the client's data.".to_owned(), |tip| tip.text.clone());
        self.lines = words.lines().flat_map(|line| crate::wrap_linked(font, &marked(line), width)).collect();
    }

    fn tip(&self) -> Option<&Tip> {
        self.tips.as_ref()?.get(&self.page)
    }

    fn text_width(&self) -> f32 {
        let picture = if self.tip().is_some_and(|tip| tip.image.is_some()) { PICTURE[0] + PAD } else { 0.0 };
        PAGE[2] - 2.0 * PAD - ScrollBar::WIDTH - picture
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
    /// find, then the ones that say them. Nothing typed lists all of them.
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
    }

    fn list_bar(&self) -> ScrollBar {
        let at = self.frame.at([LIST[0] + LIST[2] - ScrollBar::WIDTH, LIST[1] + 1.0]);
        ScrollBar { at, height: LIST[3] - 2.0, shown: (LIST[3] / ROW) as usize, rows: self.found.len(), first: self.row, size: ScrollBar::WIDTH }
    }

    fn page_bar(&self) -> ScrollBar {
        let at = self.frame.at([PAGE[0] + PAGE[2] - ScrollBar::WIDTH - 1.0, PAGE[1] + 1.0]);
        let tall: f32 = self.lines.iter().map(|pieces| npc_say::line_height(self.line_height, pieces) + npc_say::LINE_GAP).sum();
        let rows = ((tall + 2.0 * PAD) / STEP).ceil() as usize;
        ScrollBar { at, height: PAGE[3] - 2.0, shown: (PAGE[3] / STEP) as usize, rows, first: self.step, size: ScrollBar::WIDTH }
    }

    /// The rows of the list that show: each one's page and its corner in the window.
    fn rows(&self) -> impl Iterator<Item = (u32, [f32; 2])> + '_ {
        let shown = self.found.iter().skip(self.row).take(self.list_bar().shown);
        shown.enumerate().map(|(n, &id)| (id, [LIST[0], LIST[1] + 4.0 + n as f32 * ROW]))
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(hit) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(hit));
        }
        let on = |[x, y, w, h]: [f32; 4]| contains([x, y], [w, h], local);
        let buttons = [(SEARCH, Hit::Search), (BACK, Hit::Back), (AHEAD, Hit::Ahead), (TIPS, Hit::Tips)];
        let row = || self.rows().find(|&(_, [x, y])| on([x, y, LIST[2] - ScrollBar::WIDTH, ROW])).map(|(id, _)| Hit::Row(id));
        Some(buttons.into_iter().find(|&(area, _)| on(area)).map(|(_, hit)| hit).or_else(row).unwrap_or(Hit::Window))
    }

    /// A click inside; its close button is the game's to answer.
    pub fn click(&mut self, hit: Hit) {
        match hit {
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Search => self.typing = true,
            Hit::Row(page) => self.open(page),
            Hit::Back => self.turn(true),
            Hit::Ahead => self.turn(false),
            Hit::Tips => self.open(LIST_PAGE),
            Hit::Window => {}
        }
    }

    /// The wheel scrolls what the pointer is over: the list, or the page.
    pub fn wheel(&mut self, cursor: [f32; 2], notches: i32) {
        let moved = |first: usize, by: i32, range: usize| (first as i64 + i64::from(by)).clamp(0, range as i64) as usize;
        if cursor[0] < self.frame.at([PAGE[0], 0.0])[0] {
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
        let drawn = pictures(self.lines.iter().flatten(), items);
        self.tip().and_then(|tip| tip.image.clone()).into_iter().chain(drawn).collect()
    }

    /// For the test driver: the page open, how many the list has, and what's typed.
    pub fn state(&self) -> (u32, &str, usize, &str) {
        (self.page, self.tip().map_or("", |tip| &tip.title), self.found.len(), &self.search)
    }

    /// For the test driver: the buttons, and the list's rows as `tip_row:<page>`.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.frame.minimized {
            return Vec::new();
        }
        let placed = |[x, y, w, h]: [f32; 4]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        let mut boxes =
            [("tip_search", SEARCH), ("tip_back", BACK), ("tip_ahead", AHEAD), ("tip_list", TIPS)].map(|(name, area)| (name.to_owned(), placed(area))).to_vec();
        boxes.extend(self.rows().map(|(id, [x, y])| (format!("tip_row:{id}"), placed([x, y, LIST[2] - ScrollBar::WIDTH, ROW]))));
        for (name, bar) in [("tip_rows_thumb", self.list_bar()), ("tip_page_thumb", self.page_bar())] {
            boxes.extend(bar.boxes().map(|[_, _, thumb]| (name.to_owned(), thumb)));
        }
        boxes
    }

    /// Draws it and gives the links on it, with their boxes.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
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
        let hit = self.hit(pointer);
        let corner = |[x, y, _, _]: [f32; 4]| at([x, y]);
        let size = |[_, _, w, h]: [f32; 4]| [w, h];
        glass::draw_search_box(layer, glass, font, corner(SEARCH), size(SEARCH), &self.search, "Search the tips...", self.typing, caret);
        for (area, label, enabled, over) in
            [(BACK, "<", !self.before.is_empty(), Hit::Back), (AHEAD, ">", !self.after.is_empty(), Hit::Ahead), (TIPS, "Tip List", true, Hit::Tips)]
        {
            glass::draw_label_button(layer, glass, font, corner(area), size(area), label, false, enabled, hit == Some(over));
        }
        let title = self.tip().map_or("", |tip| &tip.title);
        let title_at = [AHEAD[0] + AHEAD[2] + 12.0, AHEAD[1] + ((AHEAD[3] - font.line_height()) * 0.5).floor()];
        shadowed(layer, glass::fit_bold(font, title, TIPS[0] - title_at[0] - 8.0), at(title_at), GOLD_TEXT, true);

        glass.tech.row_bar.draw(layer, corner(LIST), size(LIST));
        let tips = self.tips.as_deref();
        for (id, place) in self.rows() {
            let (open, hovered) = (id == self.page, hit == Some(Hit::Row(id)));
            if open || hovered {
                (if open { &glass.slot_cyan } else { &glass.slot }).draw(layer, at(offset(place, [3.0, 0.0])), [LIST[2] - ScrollBar::WIDTH - 5.0, ROW - 1.0]);
            }
            let color = if open || hovered { GOLD_TEXT } else { TEXT };
            let name = tips.and_then(|tips| tips.get(&id)).map_or("", |tip| &tip.title);
            let shown = window::fit(font, name, LIST[2] - ScrollBar::WIDTH - 20.0);
            if hovered && shown != name {
                window::tooltip(tooltip, chrome, font, name, at(offset(place, [8.0, -24.0])), [255; 3]);
            }
            shadowed(layer, shown, at(offset(place, [10.0, ((ROW - font.line_height()) * 0.5).floor()])), color, false);
        }
        if self.found.is_empty() {
            let words = if tips.is_none_or(HashMap::is_empty) { "No tips in the data." } else { "No tip has these words." };
            shadowed(layer, words.to_owned(), glass::centred_text(font, corner(LIST), size(LIST), words, false), MUTED, false);
        }
        glass::draw_scroll_bar(layer, glass, &self.list_bar());

        glass.tech.row_bar.draw(layer, corner(PAGE), size(PAGE));
        let [x, y] = corner(PAGE);
        let panel = [x + 1.0, y + 4.0, PAGE[2] - 2.0, PAGE[3] - 8.0];
        layer.clipped(Some(panel));
        let mut flow = Flow { font, glass, chrome, icons, items, panel, pointer, links: Vec::new() };
        let mut top = y + PAD - self.step as f32 * STEP;
        // The picture scrolls with the text.
        if let Some(Some(picture)) = self.tip().and_then(|tip| tip.image.as_ref()).and_then(|path| icons.get(path)) {
            let [w, h] = picture.size;
            let scale = (PICTURE[0] / w).min(PICTURE[1] / h).min(1.0);
            let left = x + PAGE[2] - ScrollBar::WIDTH - PAD - PICTURE[0];
            layer.sprites.push((picture, [left + ((PICTURE[0] - w * scale) * 0.5).floor(), top], [(w * scale).floor(), (h * scale).floor()]));
        }
        for pieces in &self.lines {
            let height = npc_say::line_height(font.line_height(), pieces);
            if top + height > panel[1] && top < panel[1] + panel[3] {
                flow.line(layer, tooltip, pieces, [x + PAD, top], height);
            }
            top += height + npc_say::LINE_GAP;
        }
        let links = flow.links;
        layer.clipped(None);
        glass::draw_scroll_bar(layer, glass, &self.page_bar());
        links
    }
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
        let boxes = window.button_boxes();
        let find = |name: &str| boxes.iter().find(|(known, _)| known == name).unwrap().1;
        assert_eq!(on(&window, find("tip_row:3")), Some(Hit::Row(3)));
        assert_eq!(on(&window, find("tip_search")), Some(Hit::Search));
        assert_eq!(on(&window, find("tip_list")), Some(Hit::Tips));
        window.frame.minimized = true;
        assert_eq!(on(&window, find("tip_row:3")), None);
    }
}
