//! The emotion list (Alt+L, /emo, /emotion): the emotions in the data's order, five a row, each as its still picture.
//! A click puts the emotion's command in the chat line (or the macro box being typed in), a double click shows it.

use rustnarok_client::grf::Grf;

use crate::actor::{Placed, SpriteSet, Timing};
use crate::emotion;
use crate::render::{Gpu, Texture};
use crate::window::{BUTTON_SIZE, Chrome, Clicks, Frame, ScrollBar, Thumb, TitleHit};
use crate::{Layer, UI, contains, offset};

pub const SIZE: [f32; 2] = [298.0, 380.0];
/// Where the window first opens, and where a saved place that isn't wholly on screen goes back to.
pub const HOME: [f32; 2] = [200.0, 150.0];
/// The tabs' column: the frame's bar, body and footer start right of it.
const LEFT: f32 = 29.0;
const TITLE: usize = 542;
/// The four tabs down the left: the basic emotions, then the bought, unbought and searched emotion packs.
const TABS: [&str; 4] = ["basic", "bought", "unbought", "search"];
const TAB: [f32; 2] = [30.0, 66.0];
const TABS_TOP: f32 = 46.0;
/// The top row: back, the search box's frame, search, and the short list (the macro window); buy on the footer.
const BACK: [f32; 4] = [36.0, 22.0, 20.0, 18.0];
const SEARCH_BOX: [f32; 4] = [60.0, 22.0, 161.0, 18.0];
const SEARCH: [f32; 4] = [221.0, 22.0, 26.0, 18.0];
const SHORT_UI: [f32; 4] = [252.0, 22.0, 37.0, 18.0];
const BUY: [f32; 4] = [247.0, 355.0, 42.0, 20.0];
/// The emotions' pane, the cells in it (40 × 40, 47 apart, five a row) and the rows it shows.
const PANE: [f32; 4] = [28.0, 47.0, 271.0, 303.0];
const FIRST_CELL: [f32; 2] = [15.0, 4.0];
const CELL: f32 = 40.0;
const PITCH: f32 = 47.0;
const COLUMNS: usize = 5;
const ROWS: usize = 6;
/// The pane's scroll bar: its own 11 px pictures, 2 px in from the pane's right edge.
const BAR: f32 = 11.0;
/// The flags after the command emotions: shown, but with no command to put in the chat line.
const FLAGS: [u8; 9] = [13, 35, 48, 49, 50, 51, 64, 66, 67];
/// The frame a cell shows: the data's default for the emotions, the first for the flags.
const STILL: usize = 5;

/// The window's bitmaps, with the macro window's View button.
pub struct Images {
    /// Each tab: normal, pressed (the one shown).
    tabs: [[Texture; 2]; 4],
    /// Normal and under the pointer.
    back: [Texture; 2],
    search: [Texture; 2],
    short_ui: [Texture; 2],
    buy_off: Texture,
    scroll_arrows: [Texture; 2],
    scroll_thumb: [Texture; 3],
    /// The search box's frame, the line under the top row, and a cell under the pointer.
    outline: Texture,
    line: Texture,
    hover: Texture,
    /// The macro window's View (normal, under the pointer) and its boxes' fill.
    pub view: [Texture; 2],
    pub box_fill: Texture,
}

impl Images {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.load_texture(grf, &format!("{UI}cashemotion\\{name}.bmp"), false);
        let pair = |name: &str| ["normal", "over"].map(|look| image(&format!("{name}_{look}")));
        Self {
            tabs: TABS.map(|tab| ["normal", "press"].map(|look| image(&format!("tap_{tab}_{look}")))),
            back: pair("btn_arrowback"),
            search: pair("btn_search"),
            short_ui: pair("btn_shortui"),
            buy_off: image("btn_buy_disable"),
            scroll_arrows: ["up", "down"].map(|end| image(&format!("scroll_btn_{end}_normal"))),
            scroll_thumb: ["top", "mid", "bottom"].map(|part| image(&format!("scrollbar_{part}"))),
            outline: gpu.solid([0xB5, 0xB5, 0xB5, 0xFF]),
            line: gpu.solid([0xCE, 0xCE, 0xCE, 0xFF]),
            hover: gpu.solid([0xC8, 0xC8, 0xC8, 0xFF]),
            view: ["btn_view", "btn_view_a"].map(|name| gpu.load_texture(grf, &format!("{UI}{name}.bmp"), false)),
            box_fill: gpu.solid([0xE8, 0xE8, 0xE8, 0xFF]),
        }
    }
}

/// The Glass look: the search row, the tabs along the top, wide cells five a row, buy on the footer.
const GLASS_SIZE: [f32; 2] = [442.0, 434.0];
const GLASS_CLEAR: [f32; 4] = [18.0, 44.0, 26.0, 26.0];
const GLASS_SEARCH: [f32; 4] = [50.0, 44.0, 342.0, 26.0];
const GLASS_SHORT_UI: [f32; 4] = [398.0, 44.0, 26.0, 26.0];
/// Each tab's left edge, width and words; they stand at y 77, 26 tall.
const GLASS_TABS: [(f32, f32, &str); 4] = [(18.0, 86.0, "BASIC"), (108.0, 94.0, "PURCHASE"), (206.0, 126.0, "NOT PURCHASED"), (336.0, 88.0, "SEARCH")];
const GLASS_TABS_TOP: f32 = 77.0;
const GLASS_TAB_HEIGHT: f32 = 26.0;
const GLASS_FIRST: [f32; 2] = [18.0, 110.0];
const GLASS_CELL: [f32; 2] = [74.0, 42.0];
const GLASS_PITCH: [f32; 2] = [78.0, 46.0];
const GLASS_BUY: [f32; 4] = [340.0, 397.0, crate::glass::HEX_SIZE[0], crate::glass::HEX_SIZE[1]];
/// The search tab: in the Glass look it lists the basic emotions whose command holds the text.
const SEARCH_TAB: usize = 3;
const SEARCH_MOST: usize = 20;

/// The window's size in the look shown.
pub fn size() -> [f32; 2] {
    if crate::window::glass() { GLASS_SIZE } else { SIZE }
}

/// The zoom and shift that keep a picture, placed about a cell's middle, inside the cell.
fn fit_cell(placed: &[Placed]) -> (f32, [f32; 2]) {
    let half = CELL / 2.0;
    // A mirrored image's width is negative: its position is its right edge.
    let span = |axis: usize| {
        placed
            .iter()
            .flat_map(|(_, position, size, _)| [position[axis], position[axis] + size[axis]])
            .fold([f32::MAX, f32::MIN], |[low, high], edge| [low.min(edge), high.max(edge)])
    };
    if placed.is_empty() {
        return (1.0, [0.0; 2]);
    }
    let spans = [span(0), span(1)];
    let zoom = spans.iter().fold(1.0f32, |zoom, [low, high]| zoom.min(CELL / (high - low).max(1.0)));
    let shift = spans.map(|[low, high]| (-half - low * zoom).max(0.0) + (half - high * zoom).min(0.0));
    (zoom, shift)
}

/// The zoom and shift that put a picture in the middle of a Glass cell, shrunk when it's bigger than the cell.
fn centre_in_cell(placed: &[Placed]) -> (f32, [f32; 2]) {
    let span = |axis: usize| {
        let edges = placed.iter().flat_map(|(_, position, size, _)| [position[axis], position[axis] + size[axis]]);
        edges.fold([f32::MAX, f32::MIN], |[low, high], edge| [low.min(edge), high.max(edge)])
    };
    if placed.is_empty() {
        return (1.0, [0.0; 2]);
    }
    let spans = [span(0), span(1)];
    let zoom = spans.iter().zip(GLASS_CELL).fold(1.0f32, |zoom, ([low, high], side)| zoom.min((side - 4.0) / (high - low).max(1.0)));
    (zoom, spans.map(|[low, high]| (-(low + high) / 2.0 * zoom).round()))
}

/// An emotion's picture with the sprite's origin at `middle`; one that would leave its cell is shrunk into it.
fn draw_picture<'a>(layer: &mut Layer<'a>, sprite: Option<&'a SpriteSet>, placed: Option<&Vec<Placed>>, middle: [f32; 2]) {
    let (Some(sprite), Some(placed)) = (sprite, placed) else { return };
    let (zoom, shift) = if crate::window::glass() { centre_in_cell(placed) } else { fit_cell(placed) };
    for (key, position, part, _) in placed {
        let place = [position[0] * zoom + shift[0], position[1] * zoom + shift[1]];
        layer.sprites.push((sprite.texture(*key), offset(middle, place), part.map(|side| side * zoom)));
    }
}

/// A saved place, or `HOME` when a window `size` big there wouldn't be wholly on `screen`.
pub fn restored_place(saved: [f32; 2], size: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    let fits = saved[0] >= 0.0 && saved[1] >= 0.0 && saved[0] + size[0] <= screen[0] && saved[1] + size[1] <= screen[1];
    if fits { saved } else { HOME }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    /// An emotion: its ET_* number and its command (a message number), none for a flag.
    Emotion(u8, Option<usize>),
    /// Opens or closes the macro window.
    ShortUi,
    /// The Glass look's search box, and the button that empties it.
    Search,
    Clear,
    /// Back, search, the search box, buy and the scroll bar: they take the press, so it doesn't drag the window.
    Control,
    Window,
}

pub struct List {
    pub frame: Frame,
    entries: Vec<(u8, Option<usize>)>,
    tab: usize,
    /// The pane's first row shown.
    first: usize,
    thumb: Thumb,
    /// Double clicks on an emotion, by ET_* number.
    pub clicks: Clicks,
    /// The Glass look's search: the text, whether typing goes to it, and the entries it finds.
    search: String,
    pub typing: bool,
    found: Vec<usize>,
}

impl List {
    pub fn new(place: [f32; 2]) -> Self {
        let mut frame = Frame::new(place, size()[0]);
        frame.open = true;
        let entries = emotion::list().into_iter().map(|(kind, command)| (kind, Some(command))).chain(FLAGS.map(|kind| (kind, None))).collect();
        Self { frame, entries, tab: 0, first: 0, thumb: Thumb::default(), clicks: Clicks::default(), search: String::new(), typing: false, found: Vec::new() }
    }

    /// The emotions the shown tab lists, by place among the entries: the packs' tabs need emotion packs, which the server
    /// doesn't send.
    fn shown(&self) -> Vec<usize> {
        match self.tab {
            0 => (0..self.entries.len()).collect(),
            SEARCH_TAB => self.found.clone(),
            _ => Vec::new(),
        }
    }

    /// Typed into the search box: the search tab lists the emotions whose command holds the text, in either case.
    pub fn type_text(&mut self, text: &str, messages: &[String]) {
        for character in text.chars().filter(|character| !character.is_control()) {
            if self.search.chars().count() < SEARCH_MOST {
                self.search.push(character);
            }
        }
        self.find(messages);
    }

    pub fn backspace(&mut self, messages: &[String]) {
        self.search.pop();
        self.find(messages);
    }

    /// Empties the search and goes back to the basic emotions.
    pub fn clear_search(&mut self) {
        self.search.clear();
        self.found.clear();
        self.typing = false;
        self.pick_tab(0);
    }

    fn find(&mut self, messages: &[String]) {
        let wanted = self.search.trim().to_lowercase();
        let holds = |&(_, command): &(u8, Option<usize>)| {
            command.and_then(|id| messages.get(id)).is_some_and(|command| !wanted.is_empty() && command.to_lowercase().contains(&wanted))
        };
        self.found = (0..self.entries.len()).filter(|&entry| holds(&self.entries[entry])).collect();
        self.pick_tab(SEARCH_TAB);
    }

    fn bar(&self) -> ScrollBar {
        let rows = self.shown().len().div_ceil(COLUMNS);
        if crate::window::glass() {
            let at = self.frame.at([GLASS_SIZE[0] - 18.0 - BAR, GLASS_FIRST[1]]);
            let height = ROWS as f32 * GLASS_PITCH[1] - (GLASS_PITCH[1] - GLASS_CELL[1]);
            return ScrollBar { at, height, shown: ROWS, rows, first: self.first, size: BAR };
        }
        let [x, y, width, height] = PANE;
        ScrollBar { at: self.frame.at([x + width - BAR - 2.0, y]), height, shown: ROWS, rows, first: self.first, size: BAR }
    }

    /// The entries on screen, by place among the entries, with their cells' corners inside the window.
    fn cells(&self) -> Vec<(usize, [f32; 2])> {
        let (first, pitch) = if crate::window::glass() { (GLASS_FIRST, GLASS_PITCH) } else { (offset([PANE[0], PANE[1]], FIRST_CELL), [PITCH; 2]) };
        let shown = self.shown().into_iter().skip(self.first * COLUMNS).take(ROWS * COLUMNS);
        shown
            .enumerate()
            .map(|(place, entry)| (entry, [first[0] + (place % COLUMNS) as f32 * pitch[0], first[1] + (place / COLUMNS) as f32 * pitch[1]]))
            .collect()
    }

    fn cell_size() -> [f32; 2] {
        if crate::window::glass() { GLASS_CELL } else { [CELL; 2] }
    }

    fn hit_glass(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = crate::glass::tech_local(&self.frame, GLASS_SIZE, cursor)?;
        let on = |[x, y, width, height]: [f32; 4]| contains([x, y], [width, height], local);
        // The header drags the window (`press`), so only its buttons are hits of their own.
        match crate::glass::tech_title_hit(GLASS_SIZE[0], local) {
            Some(TitleHit::Title) => return Some(Hit::Window),
            Some(hit) => return Some(Hit::Title(hit)),
            None => {}
        }
        if let Some(tab) = GLASS_TABS.iter().position(|&(x, width, _)| on([x, GLASS_TABS_TOP, width, GLASS_TAB_HEIGHT])) {
            return Some(Hit::Tab(tab));
        }
        for (place, hit) in [(GLASS_CLEAR, Hit::Clear), (GLASS_SEARCH, Hit::Search), (GLASS_SHORT_UI, Hit::ShortUi), (GLASS_BUY, Hit::Control)] {
            if on(place) {
                return Some(hit);
            }
        }
        if self.bar().hit(cursor).is_some() {
            return Some(Hit::Control);
        }
        let cell = self.cells().into_iter().find(|&(_, cell)| contains(cell, GLASS_CELL, local));
        Some(cell.map_or(Hit::Window, |(entry, _)| Hit::Emotion(self.entries[entry].0, self.entries[entry].1)))
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        if crate::window::glass() {
            return self.hit_glass(cursor);
        }
        let local = self.frame.local(cursor, SIZE[1])?;
        let on = |[x, y, width, height]: [f32; 4]| contains([x, y], [width, height], local);
        let tab = (0..TABS.len()).find(|&tab| on([0.0, TABS_TOP + tab as f32 * TAB[1], TAB[0], TAB[1]]));
        let cell = self.cells().into_iter().find(|&(_, cell)| contains(cell, [CELL; 2], local)).map(|(entry, _)| self.entries[entry]);
        Some(if self.frame.title_hit(local) == Some(TitleHit::Close) {
            Hit::Title(TitleHit::Close)
        } else if let Some(tab) = tab {
            Hit::Tab(tab)
        } else if on(SHORT_UI) {
            Hit::ShortUi
        } else if self.bar().hit(cursor).is_some() || [BACK, SEARCH_BOX, SEARCH, BUY].into_iter().any(on) {
            Hit::Control
        } else if let Some((kind, command)) = cell {
            Hit::Emotion(kind, command)
        } else {
            Hit::Window
        })
    }

    /// A press: the scroll bar takes it, a spot that's no control grabs the window.
    pub fn press(&mut self, cursor: [f32; 2]) {
        if let Some(first) = self.bar().press(cursor, &mut self.thumb) {
            self.first = first;
        } else if self.hit(cursor) == Some(Hit::Window) {
            self.frame.start_drag(cursor);
        }
    }

    /// The pointer moved to height `y`: a held thumb takes the pane along.
    pub fn drag_thumb(&mut self, y: f32) {
        if let Some(first) = self.thumb.first(y) {
            self.first = first;
        }
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumb.stop()
    }

    /// The wheel scrolls the pane a row a notch.
    pub fn wheel(&mut self, notches: i32) {
        self.first = (self.first as i64 + i64::from(notches)).clamp(0, self.bar().range() as i64) as usize;
    }

    pub fn pick_tab(&mut self, tab: usize) {
        (self.tab, self.first) = (tab, 0);
    }

    /// For the test driver: `emotion:<ET>` for each cell shown, `emotion_tab:<n>`, `emotion_short_ui`, and the scroll
    /// bar's `emotion_scroll_up`, `_down` and `_thumb` while it shows; in the Glass look `emotion_search` and
    /// `emotion_clear` too.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        let place = |[x, y]: [f32; 2], [width, height]: [f32; 2]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, width, height]
        };
        if self.frame.minimized {
            return Vec::new();
        }
        let mut boxes: Vec<(String, [f32; 4])> =
            self.cells().into_iter().map(|(entry, cell)| (format!("emotion:{}", self.entries[entry].0), place(cell, Self::cell_size()))).collect();
        if crate::window::glass() {
            boxes.extend(
                GLASS_TABS
                    .iter()
                    .enumerate()
                    .map(|(tab, &(x, width, _))| (format!("emotion_tab:{tab}"), place([x, GLASS_TABS_TOP], [width, GLASS_TAB_HEIGHT]))),
            );
            for (name, [x, y, width, height]) in [("emotion_short_ui", GLASS_SHORT_UI), ("emotion_search", GLASS_SEARCH), ("emotion_clear", GLASS_CLEAR)] {
                boxes.push((name.into(), place([x, y], [width, height])));
            }
        } else {
            boxes.extend((0..TABS.len()).map(|tab| (format!("emotion_tab:{tab}"), place([0.0, TABS_TOP + tab as f32 * TAB[1]], TAB))));
            boxes.push(("emotion_short_ui".into(), place([SHORT_UI[0], SHORT_UI[1]], [SHORT_UI[2], SHORT_UI[3]])));
        }
        boxes.extend(
            ["emotion_scroll_up", "emotion_scroll_down", "emotion_scroll_thumb"].into_iter().map(String::from).zip(self.bar().boxes().into_iter().flatten()),
        );
        boxes
    }

    /// Each entry's picture: its emotion's still frame (`STILL`, the first for a flag).
    pub fn icons(&self, gpu: &Gpu, sprite: &mut SpriteSet) -> Vec<Vec<Placed>> {
        self.entries
            .iter()
            .map(|&(kind, command)| {
                let Some(action) = emotion::sprite_action(kind) else { return Vec::new() };
                let count = sprite.frames(action).max(1);
                let frame = if command.is_some() { STILL.min(count - 1) } else { 0 };
                sprite.frame_at(gpu, action, 0, Timing::Span((frame as f32 + 0.5) / count as f32))
            })
            .collect()
    }

    /// The tabs, the bar and body right of them, the top row's buttons, the cells with their pictures, the footer
    /// with buy (switched off: it buys emotion packs), and the pane's scroll bar.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        images: &'a Images,
        glass: &'a crate::glass::Assets,
        font: &rustnarok_client::text::Font,
        messages: &[String],
        sprite: Option<&'a SpriteSet>,
        icons: &[Vec<Placed>],
        pointer: [f32; 2],
        caret: bool,
    ) {
        if crate::window::glass() {
            return self.draw_glass(layer, chrome, glass, font, messages, sprite, icons, pointer, caret);
        }
        let at = |local: [f32; 2]| self.frame.at(local);
        let width = SIZE[0] - LEFT - 1.0;
        chrome.draw_body(layer, at([LEFT, 0.0]), [width, SIZE[1]]);
        chrome.draw_footer(layer, at([LEFT, SIZE[1]]), width, 29.0);
        chrome.draw_title_bar(layer, at([LEFT, 0.0]), width);
        for (button, place) in [(0, [LEFT + 3.0, 3.0]), (2, self.frame.close_button())] {
            let image = chrome.button(button, button == 2 && contains(at(place), BUTTON_SIZE, pointer));
            layer.sprites.push((image, at(place), image.size));
        }
        let title = messages.get(TITLE).map_or("", String::as_str);
        layer.texts.push((title.to_owned(), at([LEFT + 18.0, 2.0]), chrome.look.title_shadow));
        layer.texts.push((title.to_owned(), at([LEFT + 17.0, 1.0]), chrome.look.title));
        for (tab, images) in images.tabs.iter().enumerate() {
            let image = &images[usize::from(tab == self.tab)];
            layer.sprites.push((image, at([0.0, TABS_TOP + tab as f32 * TAB[1]]), image.size));
        }
        let [x, y, w, h] = SEARCH_BOX;
        for (corner, size) in [([x, y], [w, 1.0]), ([x, y + h - 1.0], [w, 1.0]), ([x, y], [1.0, h]), ([x + w - 1.0, y], [1.0, h])] {
            layer.sprites.push((&images.outline, at(corner), size));
        }
        layer.sprites.push((&images.line, at([LEFT, TABS_TOP]), [width, 1.0]));
        for (place, pair) in [(BACK, &images.back), (SEARCH, &images.search), (SHORT_UI, &images.short_ui)] {
            let image = &pair[usize::from(contains(at([place[0], place[1]]), [place[2], place[3]], pointer))];
            layer.sprites.push((image, at([place[0], place[1]]), image.size));
        }
        layer.sprites.push((&images.buy_off, at([BUY[0], BUY[1]]), images.buy_off.size));
        let hovered = self.hit(pointer);
        for (index, cell) in self.cells() {
            let (kind, command) = self.entries[index];
            if hovered == Some(Hit::Emotion(kind, command)) {
                layer.sprites.push((&images.hover, at(cell), [CELL; 2]));
            }
            draw_picture(layer, sprite, icons.get(index), at(offset(cell, [CELL / 2.0; 2])));
        }
        self.bar().draw_with(layer, [&chrome.white; 2], &images.scroll_arrows, &images.scroll_thumb);
    }

    /// The Glass look: the search row (empty it, type, the macro window), the tabs, the cells, and buy switched off.
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a crate::glass::Assets,
        font: &rustnarok_client::text::Font,
        messages: &[String],
        sprite: Option<&'a SpriteSet>,
        icons: &[Vec<Placed>],
        pointer: [f32; 2],
        caret: bool,
    ) {
        use crate::glass::{HexLook, MUTED, centred_text, draw_hex_button, draw_scroll_bar, draw_search_box, draw_tab, shadowed};
        let at = |local: [f32; 2]| self.frame.at(local);
        let title = crate::glass::heading(messages, TITLE, "EMOJI LIST");
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), GLASS_SIZE, &title, font.ui_bold_width(&title), self.frame.minimized, pointer);
        if self.frame.minimized {
            return;
        }
        let hit = self.hit(pointer);
        for ([x, y, width, height], icon, target) in
            [(GLASS_CLEAR, &glass.tech.icon_refresh, Hit::Clear), (GLASS_SHORT_UI, &glass.tech.icon_favourite, Hit::ShortUi)]
        {
            glass.tech.btn_secondary[usize::from(hit == Some(target))].draw(layer, at([x, y]), [width, height]);
            let inside = [((width - icon.size[0]) * 0.5).floor(), ((height - icon.size[1]) * 0.5).floor()];
            layer.sprites.push((icon, at(offset([x, y], inside)), icon.size));
        }
        let [x, y, width, height] = GLASS_SEARCH;
        draw_search_box(layer, glass, font, at([x, y]), [width, height], &self.search, "Search emojis...", self.typing, caret);
        for (tab, &(x, width, words)) in GLASS_TABS.iter().enumerate() {
            draw_tab(layer, glass, font, at([x, GLASS_TABS_TOP]), [width, GLASS_TAB_HEIGHT], words, tab == self.tab, hit == Some(Hit::Tab(tab)));
        }
        let cells = self.cells();
        for &(entry, cell) in &cells {
            let (kind, command) = self.entries[entry];
            glass.tech.cell[usize::from(hit == Some(Hit::Emotion(kind, command)))].draw(layer, at(cell), GLASS_CELL);
            match emotion::sprite_action(kind).and_then(|action| glass.emoji(action)) {
                Some(emoji) => layer.sprites.push((emoji, at(cell), crate::glass::EMOJI_SIZE)),
                None => draw_picture(layer, sprite, icons.get(entry), at(offset(cell, GLASS_CELL.map(|side| side / 2.0)))),
            }
        }
        if cells.is_empty() {
            let words = match self.tab {
                SEARCH_TAB if self.search.is_empty() => "Type a command in the search box, like /lv.",
                SEARCH_TAB => "No emojis found.",
                _ => "No emoji packs.",
            };
            let pane = [GLASS_SIZE[0], ROWS as f32 * GLASS_PITCH[1]];
            shadowed(layer, words.to_owned(), centred_text(font, at([0.0, GLASS_FIRST[1]]), pane, words, false), MUTED, false);
        }
        draw_scroll_bar(layer, glass, &self.bar());
        layer.sprites.push((&glass.tech.rule_line, at([10.0, GLASS_BUY[1] - 7.0]), [GLASS_SIZE[0] - 20.0, 1.0]));
        draw_hex_button(layer, glass, font, at([GLASS_BUY[0], GLASS_BUY[1]]), "BUY", HexLook::Blue, false, false);
        // What each control or picture is, over everything else.
        let tip = match hit {
            Some(Hit::Clear) => Some("Show all"),
            Some(Hit::ShortUi) => Some("Shortcut List"),
            Some(Hit::Emotion(_, Some(command))) => messages.get(command).map(|command| command.trim()).filter(|command| !command.is_empty()),
            _ => None,
        };
        if let Some(tip) = tip {
            crate::window::tooltip(layer.window(), chrome, font, tip, offset(pointer, [0.0, -26.0]), [255; 3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_the_emotions_five_a_row_and_scrolls_by_rows() {
        let mut list = List::new(HOME);
        let at = |list: &List, column: f32, row: f32| list.frame.at([28.0 + 15.0 + 47.0 * column + 20.0, 47.0 + 4.0 + 47.0 * row + 20.0]);
        assert_eq!(list.hit(at(&list, 0.0, 0.0)), Some(Hit::Emotion(0, Some(544))));
        // The fifth cell is ET 14 (/lv2), as the data orders them; the sixth starts the second row.
        assert_eq!(list.hit(at(&list, 4.0, 0.0)), Some(Hit::Emotion(14, Some(548))));
        assert_eq!(list.hit(at(&list, 0.0, 1.0)), Some(Hit::Emotion(4, Some(549))));
        // Between two cells: the window.
        assert_eq!(list.hit(offset(at(&list, 0.0, 0.0), [22.0, 0.0])), Some(Hit::Window));
        // 64 emotions and 9 flags: 15 rows, 6 shown, so 9 to scroll; the last row holds the last three flags.
        assert_eq!(list.entries.len(), 73);
        list.wheel(20);
        assert_eq!(list.first, 9);
        assert_eq!(list.hit(at(&list, 2.0, 5.0)), Some(Hit::Emotion(67, None)));
        assert_eq!(list.hit(at(&list, 3.0, 5.0)), Some(Hit::Window));
        list.wheel(-3);
        assert_eq!(list.first, 6);
        // The other tabs list packs, which the server doesn't send: empty, no scroll bar.
        list.pick_tab(1);
        assert_eq!((list.first, list.hit(at(&list, 0.0, 0.0))), (0, Some(Hit::Window)));
        assert!(list.button_boxes().iter().all(|(name, _)| !name.starts_with("emotion:") && !name.starts_with("emotion_scroll")));
        assert_eq!(list.hit(list.frame.at([10.0, 46.0 + 66.0 * 2.0 + 5.0])), Some(Hit::Tab(2)));
        assert_eq!(list.hit(list.frame.at([260.0, 30.0])), Some(Hit::ShortUi));
        assert_eq!(list.hit(list.frame.at([290.0, 5.0])), Some(Hit::Title(TitleHit::Close)));
        assert!(FLAGS.iter().all(|&flag| emotion::sprite_action(flag).is_some()));
    }

    #[test]
    fn the_glass_look_searches_and_takes_presses_where_it_draws() {
        crate::window::TEST_GLASS.set(true);
        let mut messages = vec![String::new(); 700];
        for (id, command) in [(544, "/!"), (547, "/lv"), (548, "/lv2")] {
            messages[id] = command.into();
        }
        let mut list = List::new(HOME);
        for (name, [x, y, width, height]) in list.button_boxes() {
            let hit = list.hit([x + width / 2.0, y + height / 2.0]).unwrap();
            let right = match name.split_once(':') {
                Some(("emotion", kind)) => matches!(hit, Hit::Emotion(hit, _) if hit.to_string() == kind),
                Some((_, tab)) => hit == Hit::Tab(tab.parse().unwrap()),
                None if name == "emotion_search" => hit == Hit::Search,
                None if name == "emotion_clear" => hit == Hit::Clear,
                None if name == "emotion_short_ui" => hit == Hit::ShortUi,
                None => hit == Hit::Control,
            };
            assert!(right, "{name} hits {hit:?}");
        }
        let kinds = |list: &List| list.shown().into_iter().map(|entry| list.entries[entry].0).collect::<Vec<_>>();
        // In either case, by command; a flag has none and is never found.
        list.type_text("LV", &messages);
        assert_eq!((list.tab, kinds(&list)), (SEARCH_TAB, vec![3, 14]));
        list.type_text("2", &messages);
        assert_eq!(kinds(&list), [14]);
        list.backspace(&messages);
        assert_eq!(kinds(&list), [3, 14]);
        list.clear_search();
        assert_eq!((list.tab, kinds(&list).len()), (0, 73));
        // The header's buttons, and minimized the header alone.
        let [minimize, close] = crate::glass::tech_title_buttons(GLASS_SIZE[0]).map(|[x, y, ..]| list.frame.at([x + 5.0, y + 5.0]));
        assert_eq!(list.hit(close), Some(Hit::Title(TitleHit::Close)));
        assert_eq!(list.hit(minimize), Some(Hit::Title(TitleHit::Minimize)));
        list.frame.minimized = true;
        assert_eq!(list.hit(list.frame.at([100.0, 20.0])), Some(Hit::Window));
        assert_eq!(list.hit(list.frame.at([100.0, 60.0])), None);
    }

    #[test]
    fn a_place_off_screen_goes_home() {
        assert_eq!(restored_place([10.0, 20.0], SIZE, [1024.0, 768.0]), [10.0, 20.0]);
        assert_eq!(restored_place([900.0, 20.0], SIZE, [1024.0, 768.0]), HOME);
        assert_eq!(restored_place([-1.0, 20.0], SIZE, [1024.0, 768.0]), HOME);
    }

    #[test]
    fn a_big_picture_shrinks_into_its_cell() {
        let image = |position: [f32; 2], size: [f32; 2]| -> Placed { (Default::default(), position, size, 0.0) };
        // One that fits stays as it is.
        assert_eq!(fit_cell(&[image([-10.0, -12.0], [20.0, 24.0])]), (1.0, [0.0; 2]));
        // Small but off to a side: only moved.
        assert_eq!(fit_cell(&[image([10.0, -5.0], [20.0, 10.0])]), (1.0, [-10.0, 0.0]));
        // Mirrored and twice the cell: half the size, inside it.
        let (zoom, shift) = fit_cell(&[image([40.0, -70.0], [-80.0, 80.0])]);
        assert_eq!(zoom, 0.5);
        assert_eq!([-40.0 * zoom + shift[0], 40.0 * zoom + shift[0]], [-20.0, 20.0]);
        assert_eq!([-70.0 * zoom + shift[1], 10.0 * zoom + shift[1]], [-20.0, 20.0]);
        assert_eq!(fit_cell(&[]), (1.0, [0.0; 2]));
        // The Glass look's cells: always in the middle, shrunk only when too big.
        assert_eq!(centre_in_cell(&[image([-10.0, -30.0], [20.0, 24.0])]), (1.0, [0.0, 18.0]));
        assert_eq!(centre_in_cell(&[image([0.0, 0.0], [76.0, 76.0])]), (0.5, [-19.0, -19.0]));
    }
}
