//! The party booking board: the level range, purpose and roles to post or search with, a note, the posts found (each
//! with Join), and our own post's Delete. The posts live on rathena's web server (`rustnarok_client::booking`).

use rustnarok_client::booking::{PURPOSES, Post};
use rustnarok_client::text::Font;

use crate::Layer;
use crate::window::{self, Chrome, Frame, TITLE_HEIGHT, TitleHit};

// ponytail: the window is ours over the client's chrome; the purposes' and roles' words are plain English.
const WIDTH: f32 = 340.0;
const ROW: f32 = 18.0;
const ROWS: usize = 8;
const LEFT: f32 = 8.0;
const LEVELS_TOP: f32 = TITLE_HEIGHT + 6.0;
const ROLES_TOP: f32 = LEVELS_TOP + ROW + 4.0;
const MEMO_TOP: f32 = ROLES_TOP + ROW + 4.0;
const BUTTONS_TOP: f32 = MEMO_TOP + ROW + 4.0;
const POSTS_TOP: f32 = BUTTONS_TOP + ROW + 8.0;
const STATUS_TOP: f32 = POSTS_TOP + ROWS as f32 * ROW + 4.0;
const HEIGHT: f32 = STATUS_TOP + ROW + 4.0;
/// The two level fields, the purpose, the roles and the buttons along their rows.
const LEVEL_FIELDS: [[f32; 2]; 2] = [[LEFT + 24.0, 40.0], [LEFT + 80.0, 40.0]];
const PURPOSE: [f32; 2] = [LEFT + 140.0, 120.0];
const ROLE_WIDTH: f32 = 70.0;
const BUTTON_WIDTH: f32 = 70.0;
const JOIN_WIDTH: f32 = 40.0;
/// The most a note and a level take.
const MEMO_MOST: usize = 40;
const LEVEL_MOST: u16 = 275;
/// What a level field takes: a server may go past the game's own most.
const LEVEL_TOP: u16 = 999;
// The Glass look's own places.
const GLASS_WIDTH: f32 = 440.0;
const GLASS_HEIGHT: f32 = 430.0;
const GLASS_LEFT: f32 = 14.0;
const GLASS_ROOM: f32 = GLASS_WIDTH - 2.0 * GLASS_LEFT;
const GLASS_LIST_TOP: f32 = 182.0;
const GLASS_ROW: f32 = 26.0;
const GLASS_LIST_HEIGHT: f32 = ROWS as f32 * GLASS_ROW + 8.0;
const TEXT: [u8; 3] = [0, 0, 0];
const GREY: [u8; 3] = [0x80, 0x80, 0x80];
const ON: [u8; 3] = [0x30, 0x50, 0xC0];

pub const PURPOSE_NAMES: [&str; PURPOSES] = ["Any", "Quest", "Field", "Dungeon", "Memorial", "Paradise", "Other"];
pub const ROLE_NAMES: [&str; 4] = ["Tank", "Healer", "Dealer", "Assist"];
const BUTTONS: [&str; 3] = ["Search", "Post", "Delete"];

fn width() -> f32 {
    if crate::window::glass() { GLASS_WIDTH } else { WIDTH }
}

pub fn height() -> f32 {
    if crate::window::glass() { GLASS_HEIGHT } else { HEIGHT }
}

/// A field that takes typing.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Field {
    MinLevel,
    MaxLevel,
    Memo,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Field(Field),
    Purpose,
    Role(usize),
    Search,
    Post,
    Delete,
    /// A post's row, or its Join.
    Row(usize),
    Join(usize),
    Window,
}

/// What a click asks of the board.
#[derive(Debug, PartialEq, Clone)]
pub enum Action {
    Search {
        min_level: u16,
        max_level: u16,
        purpose: u16,
        roles: [bool; 4],
    },
    /// Our post, without whose it is (the game fills that in).
    Post(Post),
    Delete,
    /// Ask this post's leader to let us join.
    Join(Post),
    Close,
}

pub struct BookingWindow {
    pub frame: Frame,
    pub levels: [String; 2],
    pub purpose: u16,
    pub roles: [bool; 4],
    pub memo: String,
    pub focus: Option<Field>,
    /// The posts found, and a line about the last request.
    pub posts: Vec<Post>,
    pub status: String,
    /// Our account, so our own post shows no Join.
    me: u32,
}

impl BookingWindow {
    pub fn new(me: u32, level: u16) -> Self {
        // ponytail: where it opens, and the level range it starts with (the player's level to the most).
        let mut frame = Frame::new([340.0, 140.0], width());
        frame.open = true;
        Self {
            frame,
            levels: [level.max(1).to_string(), LEVEL_MOST.max(level).to_string()],
            purpose: 0,
            roles: [false; 4],
            memo: String::new(),
            focus: None,
            posts: Vec::new(),
            status: String::new(),
            me,
        }
    }

    fn level(&self, which: usize) -> u16 {
        self.levels[which].parse::<u16>().unwrap_or(1).clamp(1, LEVEL_TOP)
    }

    /// The level range typed, the lower first.
    pub fn level_range(&self) -> (u16, u16) {
        let (a, b) = (self.level(0), self.level(1));
        (a.min(b), a.max(b))
    }

    fn level_box(index: usize) -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() {
            return ([[56.0, 44.0], [126.0, 44.0]][index], [52.0, 26.0]);
        }
        let [x, width] = LEVEL_FIELDS[index];
        ([x, LEVELS_TOP], [width, ROW])
    }

    fn purpose_box() -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() { ([262.0, 44.0], [164.0, 26.0]) } else { ([PURPOSE[0], LEVELS_TOP], [PURPOSE[1], ROW]) }
    }

    fn role_box(index: usize) -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() {
            return ([GLASS_LEFT + index as f32 * 105.0, 78.0], [97.0, 26.0]);
        }
        ([LEFT + index as f32 * (ROLE_WIDTH + 6.0), ROLES_TOP], [ROLE_WIDTH, ROW])
    }

    fn memo_box() -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() { ([GLASS_LEFT, 112.0], [GLASS_ROOM, 26.0]) } else { ([LEFT, MEMO_TOP], [WIDTH - 2.0 * LEFT, ROW]) }
    }

    fn button_box(index: usize) -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() {
            return ([GLASS_LEFT + index as f32 * 140.0, 146.0], [132.0, 26.0]);
        }
        ([LEFT + index as f32 * (BUTTON_WIDTH + 8.0), BUTTONS_TOP], [BUTTON_WIDTH, ROW])
    }

    fn row_box(row: usize) -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() {
            return ([GLASS_LEFT + 4.0, GLASS_LIST_TOP + 4.0 + row as f32 * GLASS_ROW], [GLASS_ROOM - 8.0, GLASS_ROW]);
        }
        ([0.0, POSTS_TOP + row as f32 * ROW], [WIDTH, ROW])
    }

    fn join_box(row: usize) -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() {
            let ([x, y], [width, _]) = Self::row_box(row);
            return ([x + width - 56.0, y + 2.0], [52.0, GLASS_ROW - 4.0]);
        }
        ([WIDTH - LEFT - JOIN_WIDTH, POSTS_TOP + row as f32 * ROW], [JOIN_WIDTH, ROW])
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let (local, title) = if crate::window::glass() {
            let local = crate::glass::tech_local(&self.frame, [GLASS_WIDTH, GLASS_HEIGHT], cursor)?;
            (local, crate::glass::tech_title_hit(GLASS_WIDTH, local))
        } else {
            let local = self.frame.local(cursor, HEIGHT)?;
            (local, self.frame.title_hit(local))
        };
        if let Some(hit) = title {
            return Some(Hit::Title(hit));
        }
        let on = |(corner, size): ([f32; 2], [f32; 2])| crate::contains(corner, size, local);
        if let Some(field) = (0..2).find(|&field| on(Self::level_box(field))) {
            return Some(Hit::Field([Field::MinLevel, Field::MaxLevel][field]));
        }
        if on(Self::purpose_box()) {
            return Some(Hit::Purpose);
        }
        if let Some(role) = (0..4).find(|&role| on(Self::role_box(role))) {
            return Some(Hit::Role(role));
        }
        if on(Self::memo_box()) {
            return Some(Hit::Field(Field::Memo));
        }
        if let Some(button) = (0..BUTTONS.len()).find(|&button| on(Self::button_box(button))) {
            return Some([Hit::Search, Hit::Post, Hit::Delete][button]);
        }
        let shown = self.posts.len().min(ROWS);
        if let Some(row) = (0..shown).find(|&row| on(Self::join_box(row))) {
            return Some(if self.posts[row].account == self.me { Hit::Row(row) } else { Hit::Join(row) });
        }
        Some((0..shown).find(|&row| on(Self::row_box(row))).map_or(Hit::Window, Hit::Row))
    }

    pub fn click(&mut self, hit: Hit) -> Option<Action> {
        self.focus = match hit {
            Hit::Field(field) => Some(field),
            _ => None,
        };
        let (min_level, max_level) = self.level_range();
        match hit {
            Hit::Title(TitleHit::Close) => return Some(Action::Close),
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Purpose => self.purpose = (self.purpose + 1) % PURPOSES as u16,
            Hit::Role(role) => self.roles[role] = !self.roles[role],
            Hit::Search => return Some(Action::Search { min_level, max_level, purpose: self.purpose, roles: self.roles }),
            Hit::Post => {
                return Some(Action::Post(Post { purpose: self.purpose, roles: self.roles, min_level, max_level, memo: self.memo.clone(), ..Post::default() }));
            }
            Hit::Delete => return Some(Action::Delete),
            Hit::Join(row) => return self.posts.get(row).cloned().map(Action::Join),
            Hit::Field(_) | Hit::Row(_) | Hit::Window => {}
        }
        None
    }

    /// Typing into the field with the caret: digits into a level, text into the note.
    pub fn type_text(&mut self, text: &str) {
        match self.focus {
            Some(Field::Memo) => {
                let room = MEMO_MOST.saturating_sub(self.memo.chars().count());
                self.memo.extend(text.chars().filter(|character| !character.is_control()).take(room));
            }
            Some(field) => {
                let level = &mut self.levels[usize::from(field == Field::MaxLevel)];
                let room = 3usize.saturating_sub(level.len());
                level.extend(text.chars().filter(char::is_ascii_digit).take(room));
            }
            None => {}
        }
    }

    pub fn backspace(&mut self) {
        match self.focus {
            Some(Field::Memo) => drop(self.memo.pop()),
            Some(field) => drop(self.levels[usize::from(field == Field::MaxLevel)].pop()),
            None => {}
        }
    }

    /// The fields, toggles, buttons and Join buttons on screen (for the test driver).
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let area = |(corner, size): ([f32; 2], [f32; 2])| {
            let [x, y] = self.frame.at(corner);
            [x, y, size[0], size[1]]
        };
        let mut boxes = vec![
            ("booking_min".to_owned(), area(Self::level_box(0))),
            ("booking_max".to_owned(), area(Self::level_box(1))),
            ("booking_purpose".to_owned(), area(Self::purpose_box())),
            ("booking_memo".to_owned(), area(Self::memo_box())),
        ];
        boxes.extend(ROLE_NAMES.iter().enumerate().map(|(role, name)| (format!("booking_role_{}", name.to_lowercase()), area(Self::role_box(role)))));
        boxes.extend(BUTTONS.iter().enumerate().map(|(button, name)| (format!("booking_{}", name.to_lowercase()), area(Self::button_box(button)))));
        boxes.extend(
            self.posts
                .iter()
                .take(ROWS)
                .enumerate()
                .filter(|(_, post)| post.account != self.me)
                .map(|(row, post)| (format!("booking_join:{}", post.name), area(Self::join_box(row)))),
        );
        boxes
    }

    /// The Glass look: the fields along the top, the buttons, and the posts in a list with Join at their right.
    fn draw_glass<'a>(&self, layer: &mut Layer<'a>, glass: &'a crate::glass::Assets, font: &Font, pointer: [f32; 2], caret: bool) {
        use crate::glass::{GOLD_TEXT, MUTED, TEXT, centred_text, draw_label_button, fit_bold, shadowed};
        let at = |local: [f32; 2]| self.frame.at(local);
        let title = "PARTY BOOKING";
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), [GLASS_WIDTH, GLASS_HEIGHT], title, font.ui_bold_width(title), self.frame.minimized, pointer);
        if self.frame.minimized {
            return;
        }
        let hit = self.hit(pointer);
        let middle = |size: [f32; 2]| ((size[1] - font.line_height()) * 0.5).floor();
        let field = |layer: &mut Layer<'a>, field: Field, (corner, size): ([f32; 2], [f32; 2]), text: &str, hint: &str| {
            let typing = self.focus == Some(field);
            (if typing { &glass.slot_cyan } else { &glass.input }).draw(layer, at(corner), size);
            let place = at([corner[0] + 8.0, corner[1] + middle(size)]);
            if text.is_empty() && !typing {
                return shadowed(layer, hint.to_owned(), place, MUTED, false);
            }
            let shown = window::fit(font, text, size[0] - 16.0);
            let end = font.width(&shown);
            shadowed(layer, shown, place, TEXT, false);
            if typing && caret {
                layer.sprites.push((&glass.caret, [place[0] + end + 1.0, place[1]], [1.0, font.line_height()]));
            }
        };
        let label = |layer: &mut Layer<'a>, text: &str, x: f32| shadowed(layer, text.to_owned(), at([x, 44.0 + middle([0.0, 26.0])]), MUTED, false);
        label(layer, "Level", GLASS_LEFT + 2.0);
        field(layer, Field::MinLevel, Self::level_box(0), &self.levels[0], "");
        label(layer, "~", 113.0);
        field(layer, Field::MaxLevel, Self::level_box(1), &self.levels[1], "");
        label(layer, "Purpose", 204.0);
        let (corner, size) = Self::purpose_box();
        draw_label_button(layer, glass, font, at(corner), size, PURPOSE_NAMES[usize::from(self.purpose)], false, true, hit == Some(Hit::Purpose));
        for (role, name) in ROLE_NAMES.iter().enumerate() {
            let (corner, size) = Self::role_box(role);
            crate::glass::draw_tab(layer, glass, font, at(corner), size, name, self.roles[role], hit == Some(Hit::Role(role)));
        }
        field(layer, Field::Memo, Self::memo_box(), &self.memo, "Write a note...");
        for (button, (name, target)) in ["SEARCH", "POST", "DELETE"].into_iter().zip([Hit::Search, Hit::Post, Hit::Delete]).enumerate() {
            let (corner, size) = Self::button_box(button);
            draw_label_button(layer, glass, font, at(corner), size, name, button == 0, true, hit == Some(target));
        }
        glass.slot.draw(layer, at([GLASS_LEFT, GLASS_LIST_TOP]), [GLASS_ROOM, GLASS_LIST_HEIGHT]);
        if self.posts.is_empty() {
            let words = "No parties posted yet.";
            layer.texts.push((words.to_owned(), at(centred_text(font, [GLASS_LEFT, GLASS_LIST_TOP], [GLASS_ROOM, GLASS_LIST_HEIGHT], words, false)), MUTED));
        }
        for (row, post) in self.posts.iter().take(ROWS).enumerate() {
            let (corner, size) = Self::row_box(row);
            if row % 2 == 0 {
                layer.sprites.push((&glass.tech.grid_line, at(corner), size));
            }
            let (own, y) = (post.account == self.me, corner[1] + middle(size));
            shadowed(layer, fit_bold(font, &post.name, 104.0), at([corner[0] + 8.0, y]), if own { GOLD_TEXT } else { TEXT }, true);
            shadowed(layer, format!("Lv {}~{}", post.min_level, post.max_level), at([corner[0] + 120.0, y]), [0x7E, 0xDC, 0xFF], false);
            let purpose = PURPOSE_NAMES.get(usize::from(post.purpose)).unwrap_or(&"");
            shadowed(layer, (*purpose).to_owned(), at([corner[0] + 200.0, y]), MUTED, false);
            shadowed(layer, window::fit(font, &post.memo, size[0] - 262.0 - 62.0), at([corner[0] + 262.0, y]), TEXT, false);
            if !own {
                let (corner, size) = Self::join_box(row);
                draw_label_button(layer, glass, font, at(corner), size, "JOIN", true, true, hit == Some(Hit::Join(row)));
            }
        }
        shadowed(layer, window::fit(font, &self.status, GLASS_ROOM - 4.0), at([GLASS_LEFT + 2.0, GLASS_LIST_TOP + GLASS_LIST_HEIGHT + 9.0]), MUTED, false);
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, chrome: &'a Chrome, glass: &'a crate::glass::Assets, font: &Font, pointer: [f32; 2], caret: bool) {
        if !self.frame.open {
            return;
        }
        if crate::window::glass() {
            return self.draw_glass(layer, glass, font, pointer, caret);
        }
        let at = |local: [f32; 2]| self.frame.at(local);
        self.frame.draw_title(layer, chrome, "Party Booking", pointer);
        if self.frame.minimized {
            return;
        }
        layer.sprites.push((&chrome.white, at([0.0, TITLE_HEIGHT]), [WIDTH, HEIGHT - TITLE_HEIGHT]));
        for x in [0.0, WIDTH - 1.0] {
            layer.sprites.push((&chrome.border, at([x, TITLE_HEIGHT]), [1.0, HEIGHT - TITLE_HEIGHT]));
        }
        layer.sprites.push((&chrome.border, at([0.0, HEIGHT - 1.0]), [WIDTH, 1.0]));
        let framed = |layer: &mut Layer<'a>, corner: [f32; 2], size: [f32; 2], text: String, color: [u8; 3]| {
            let place = at(corner);
            layer.sprites.push((&chrome.border, place, size));
            layer.sprites.push((&chrome.white, [place[0] + 1.0, place[1] + 1.0], [size[0] - 2.0, size[1] - 2.0]));
            layer.texts.push((text, [place[0] + 3.0, place[1] + 2.0], color));
        };
        let typed = |field: Field, text: &str| if self.focus == Some(field) && caret { format!("{text}_") } else { text.to_owned() };
        layer.texts.push(("Lv".to_owned(), at([LEFT, LEVELS_TOP + 2.0]), TEXT));
        framed(layer, [LEVEL_FIELDS[0][0], LEVELS_TOP], [LEVEL_FIELDS[0][1], ROW], typed(Field::MinLevel, &self.levels[0]), TEXT);
        layer.texts.push(("~".to_owned(), at([LEVEL_FIELDS[0][0] + LEVEL_FIELDS[0][1] + 4.0, LEVELS_TOP + 2.0]), TEXT));
        framed(layer, [LEVEL_FIELDS[1][0], LEVELS_TOP], [LEVEL_FIELDS[1][1], ROW], typed(Field::MaxLevel, &self.levels[1]), TEXT);
        framed(layer, [PURPOSE[0], LEVELS_TOP], [PURPOSE[1], ROW], PURPOSE_NAMES[usize::from(self.purpose)].to_owned(), ON);
        for (role, name) in ROLE_NAMES.iter().enumerate() {
            let (corner, size) = Self::role_box(role);
            let mark = if self.roles[role] { "■" } else { "□" };
            framed(layer, corner, size, format!("{mark} {name}"), if self.roles[role] { ON } else { GREY });
        }
        let memo = if self.memo.is_empty() && self.focus != Some(Field::Memo) { "Note".to_owned() } else { typed(Field::Memo, &self.memo) };
        framed(layer, [LEFT, MEMO_TOP], [WIDTH - 2.0 * LEFT, ROW], memo, if self.memo.is_empty() { GREY } else { TEXT });
        for (button, name) in BUTTONS.iter().enumerate() {
            let (corner, size) = Self::button_box(button);
            framed(layer, corner, size, (*name).to_owned(), TEXT);
        }
        for (row, post) in self.posts.iter().take(ROWS).enumerate() {
            let top = POSTS_TOP + row as f32 * ROW;
            let line = format!(
                "{}  Lv{}~{}  {}  {}",
                post.name,
                post.min_level,
                post.max_level,
                PURPOSE_NAMES.get(usize::from(post.purpose)).unwrap_or(&""),
                post.memo
            );
            let room = WIDTH - 2.0 * LEFT - JOIN_WIDTH - 4.0;
            layer.texts.push((window::fit(font, &line, room), at([LEFT, top + 2.0]), if post.account == self.me { ON } else { TEXT }));
            if post.account != self.me {
                let (corner, size) = Self::join_box(row);
                framed(layer, corner, size, "Join".to_owned(), ON);
            }
        }
        layer.texts.push((window::fit(font, &self.status, WIDTH - 2.0 * LEFT), at([LEFT, STATUS_TOP + 2.0]), GREY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_and_asks_the_board() {
        let mut window = BookingWindow::new(7, 40);
        let middle = |window: &BookingWindow, name: &str| {
            let [x, y, w, h] = window.button_boxes().into_iter().find(|(box_name, _)| box_name == name).unwrap().1;
            [x + w / 2.0, y + h / 2.0]
        };
        // The levels: typed digits, the range kept in order.
        let field = window.hit(middle(&window, "booking_min")).unwrap();
        window.click(field);
        window.backspace();
        window.backspace();
        window.type_text("9x9");
        assert_eq!(window.levels[0], "99");
        window.focus = Some(Field::MaxLevel);
        window.levels[1].clear();
        window.type_text("50");
        assert_eq!(window.level_range(), (50, 99));
        window.click(Hit::Purpose);
        window.click(Hit::Purpose);
        window.click(window.hit(middle(&window, "booking_role_healer")).unwrap());
        window.click(Hit::Field(Field::Memo));
        window.type_text(&"n".repeat(60));
        assert_eq!(window.memo.len(), MEMO_MOST);
        let search = window.click(window.hit(middle(&window, "booking_search")).unwrap());
        assert_eq!(search, Some(Action::Search { min_level: 50, max_level: 99, purpose: 2, roles: [false, true, false, false] }));
        let Some(Action::Post(post)) = window.click(Hit::Post) else { panic!() };
        assert_eq!((post.purpose, post.min_level, post.max_level, post.memo.len()), (2, 50, 99, MEMO_MOST));
        // Others' posts have Join; ours doesn't.
        window.posts = vec![Post { account: 7, name: "Me".into(), ..Post::default() }, Post { account: 8, name: "Bob".into(), ..Post::default() }];
        let names: Vec<String> = window.button_boxes().into_iter().map(|(name, _)| name).filter(|name| name.starts_with("booking_join")).collect();
        assert_eq!(names, ["booking_join:Bob"]);
        let join = window.click(window.hit(middle(&window, "booking_join:Bob")).unwrap());
        assert_eq!(join, Some(Action::Join(window.posts[1].clone())));
        assert_eq!(window.click(Hit::Title(TitleHit::Close)), Some(Action::Close));
    }

    #[test]
    fn the_glass_look_takes_presses_where_it_draws() {
        crate::window::TEST_GLASS.set(true);
        let mut window = BookingWindow::new(7, 500);
        window.posts = vec![Post { account: 8, name: "Bob".into(), ..Post::default() }; ROWS];
        // Past the game's own most level: the range still holds the player.
        assert_eq!(window.level_range(), (500, 500));
        for (name, [x, y, w, h]) in window.button_boxes() {
            let hit = window.hit([x + w / 2.0, y + h / 2.0]);
            assert!(!matches!(hit, None | Some(Hit::Window | Hit::Title(_) | Hit::Row(_))), "{name}: {hit:?}");
            let [left, top] = window.frame.position;
            assert!(x >= left && y >= top && x + w <= left + GLASS_WIDTH && y + h <= top + GLASS_HEIGHT, "{name}");
        }
        crate::window::TEST_GLASS.set(false);
    }
}
