//! Chat macros: ten lines the player sets in the macro window (Alt+M) and sends with Alt+1 to Alt+0. A `/` line runs
//! as typed; any other goes out by the chat's send-to group, never as a whisper. Kept in the settings folder's
//! `macros` (`settings_path`), one a line.

use std::path::{Path, PathBuf};

use rustnarok_client::text::Font;

use crate::window::{Chrome, Frame, TitleHit};
use crate::{Layer, contains, offset};

pub const COUNT: usize = 10;

/// What an unset line holds: the commands of emotions 0 to 9, message lines (`/!`, `/?`, `/ho`, ... with English data).
const DEFAULTS: [usize; COUNT] = [544, 545, 546, 547, 549, 550, 551, 552, 553, 554];
/// The longest line, in code-page bytes.
const MOST: usize = 50;
/// Link tags a line may not hold (message 3667 says so instead of sending it).
const TAGS: [&str; 6] = ["<URL>", "<ITEM>", "<TIPBOX>", "<NAVI>", "<ITEML>", "<QUEST>"];

/// Whether a line holds a link tag, which keeps it from being sent.
pub fn has_tag(line: &str) -> bool {
    TAGS.iter().any(|tag| line.contains(tag))
}

pub fn path() -> Option<PathBuf> {
    crate::settings_path("macros")
}

/// The ten lines from `path`: one a line in the file; the defaults without a file, and for lines it doesn't have.
pub fn load(path: Option<&Path>, messages: &[String]) -> [String; COUNT] {
    let text = path.and_then(|path| std::fs::read_to_string(path).ok());
    let lines: Vec<&str> = text.as_deref().map(|text| text.lines().collect()).unwrap_or_default();
    std::array::from_fn(|n| lines.get(n).copied().or_else(|| messages.get(DEFAULTS[n]).map(|line| line.trim())).unwrap_or_default().to_owned())
}

pub fn save(path: Option<&Path>, lines: &[String; COUNT]) {
    let Some(path) = path else { return };
    let text = lines.iter().map(|line| format!("{line}\n")).collect::<String>();
    let _ = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, text));
}

pub const SIZE: [f32; 2] = [375.0, 260.0];
/// Where the window first opens, and where a saved place that isn't wholly on screen goes back to.
pub const HOME: [f32; 2] = [200.0, 150.0];
const TITLE: usize = 574;
/// Row n's label at (20, 23 + 21·n), its box 3 px higher at x 83.
const LABEL_X: f32 = 20.0;
const BOX: [f32; 2] = [270.0, 16.0];
const BOX_X: f32 = 83.0;
/// View: opens or closes the emotion list.
const VIEW: [f32; 4] = [325.0, 235.0, 42.0, 20.0];

fn row_y(line: usize) -> f32 {
    23.0 + 21.0 * line as f32
}

/// The Glass look: rows 27 apart from y 46, each a key label and its box; View on the footer.
const GLASS_SIZE: [f32; 2] = [400.0, 366.0];
const GLASS_ROW: [f32; 4] = [14.0, 44.0, 372.0, 25.0];
const GLASS_PITCH: f32 = 27.0;
const GLASS_KEY: [f32; 2] = [4.0, 2.5];
const GLASS_BOX: [f32; 4] = [94.0, 2.0, 274.0, 21.0];
const GLASS_VIEW: [f32; 4] = [300.0, 328.0, crate::glass::HEX_SIZE[0], crate::glass::HEX_SIZE[1]];

/// The window's size in the look shown.
pub fn size() -> [f32; 2] {
    if crate::window::glass() { GLASS_SIZE } else { SIZE }
}

fn view() -> [f32; 4] {
    if crate::window::glass() { GLASS_VIEW } else { VIEW }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    /// A line's box, 0 for Alt+1 to 9 for Alt+0.
    Line(usize),
    View,
    Window,
}

/// The macro window: its boxes (the lines as they were when it opened) and which one is being typed in, if one is.
pub struct Window {
    pub frame: Frame,
    pub editing: Option<usize>,
    boxes: [String; COUNT],
}

impl Window {
    pub fn new(lines: &[String; COUNT], place: [f32; 2]) -> Self {
        let mut frame = Frame::new(place, size()[0]);
        frame.open = true;
        Self { frame, editing: None, boxes: lines.clone() }
    }

    /// The window closes: each box with text becomes its line; a box left empty keeps the old line.
    pub fn store(&self, lines: &mut [String; COUNT]) {
        for (line, typed) in lines.iter_mut().zip(&self.boxes) {
            if !typed.is_empty() {
                line.clone_from(typed);
            }
        }
    }

    /// Line n's box, inside the window.
    fn line_box(line: usize) -> ([f32; 2], [f32; 2]) {
        if crate::window::glass() {
            let [x, y, width, height] = GLASS_BOX;
            ([GLASS_ROW[0] + x, GLASS_ROW[1] + GLASS_PITCH * line as f32 + y], [width, height])
        } else {
            ([BOX_X, row_y(line) - 3.0], BOX)
        }
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let (local, title) = if crate::window::glass() {
            let local = crate::glass::tech_local(&self.frame, GLASS_SIZE, cursor)?;
            (local, crate::glass::tech_title_hit(GLASS_SIZE[0], local))
        } else {
            let local = self.frame.local(cursor, SIZE[1])?;
            (local, self.frame.title_hit(local))
        };
        if let Some(hit) = title {
            return Some(Hit::Title(hit));
        }
        let [x, y, width, height] = view();
        if contains([x, y], [width, height], local) {
            return Some(Hit::View);
        }
        let on_box = |&line: &usize| {
            let (corner, size) = Self::line_box(line);
            contains(corner, size, local)
        };
        Some((0..COUNT).find(on_box).map_or(Hit::Window, Hit::Line))
    }

    /// For the test driver: `macro_line:<n>` (1 for Alt+1 … 10 for Alt+0) and `macro_view`.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        let place = |[x, y]: [f32; 2], [width, height]: [f32; 2]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, width, height]
        };
        if self.frame.minimized {
            return Vec::new();
        }
        let line_box = |line| {
            let (corner, size) = Self::line_box(line);
            place(corner, size)
        };
        let mut boxes: Vec<(String, [f32; 4])> = (0..COUNT).map(|line| (format!("macro_line:{}", line + 1), line_box(line))).collect();
        let [x, y, width, height] = view();
        boxes.push(("macro_view".into(), place([x, y], [width, height])));
        boxes
    }

    /// Types into the box being edited, up to MOST bytes.
    pub fn type_text(&mut self, text: &str) {
        let Some(line) = self.editing else { return };
        let typed: String = text.chars().filter(|character| !character.is_control()).collect();
        self.put(&format!("{}{typed}", self.boxes[line]));
    }

    /// Replaces the text of the box being edited, if one is (an emotion list click), up to MOST bytes.
    pub fn put(&mut self, text: &str) {
        if let Some(line) = self.editing {
            self.boxes[line] = crate::chat::capped(text, MOST).to_owned();
        }
    }

    pub fn backspace(&mut self) {
        if let Some(line) = self.editing {
            self.boxes[line].pop();
        }
    }

    /// The frame (title, body, footer), each row's label (`labels`: the key that sends it) and box, and View.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        images: &'a crate::emotion_list::Images,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        labels: &[String; COUNT],
        pointer: [f32; 2],
        caret: bool,
    ) {
        if crate::window::glass() {
            return self.draw_glass(layer, glass, font, messages, labels, pointer, caret);
        }
        let frame = &self.frame;
        chrome.draw_body(layer, frame.position, SIZE);
        chrome.draw_footer(layer, frame.at([0.0, SIZE[1]]), SIZE[0], 29.0);
        frame.draw_title_no_minimize(layer, chrome, messages.get(TITLE).map_or("", String::as_str), pointer);
        for (n, (line, label)) in self.boxes.iter().zip(labels).enumerate() {
            layer.texts.push((label.clone(), frame.at([LABEL_X, row_y(n)]), [0, 0, 0]));
            let corner = Self::line_box(n).0;
            layer.sprites.push((&images.box_fill, frame.at(corner), BOX));
            let shown = crate::window::fit(font, line, BOX[0] - 8.0);
            let text = if self.editing == Some(n) && caret { format!("{shown}|") } else { shown };
            layer.texts.push((text, frame.at(offset(corner, [3.0, 1.0])), [0, 0, 0]));
        }
        let image = &images.view[usize::from(contains(frame.at([VIEW[0], VIEW[1]]), [VIEW[2], VIEW[3]], pointer))];
        layer.sprites.push((image, frame.at([VIEW[0], VIEW[1]]), image.size));
    }

    /// The Glass look: a blue key label and a gold-rimmed box a row, View at the bottom right.
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        labels: &[String; COUNT],
        pointer: [f32; 2],
        caret: bool,
    ) {
        use crate::glass::{GOLD_TEXT, HexLook, TEXT, centred_text, draw_hex_button, shadowed};
        let at = |local: [f32; 2]| self.frame.at(local);
        let title = crate::glass::heading(messages, TITLE, "SHORTCUT LIST");
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), GLASS_SIZE, &title, font.ui_bold_width(&title), self.frame.minimized, pointer);
        if self.frame.minimized {
            return;
        }
        let hit = self.hit(pointer);
        for (n, (line, label)) in self.boxes.iter().zip(labels).enumerate() {
            let row = [GLASS_ROW[0], GLASS_ROW[1] + GLASS_PITCH * n as f32];
            glass.tech.row_bar.draw(layer, at(row), [GLASS_ROW[2], GLASS_ROW[3]]);
            let pill = &glass.tech.key_pill;
            let corner = at(offset(row, GLASS_KEY));
            layer.sprites.push((pill, corner, pill.size));
            let label = crate::window::fit(font, label, pill.size[0] - 20.0);
            shadowed(layer, label.clone(), centred_text(font, corner, pill.size, &label, true), TEXT, true);
            let (corner, size) = Self::line_box(n);
            let editing = self.editing == Some(n);
            if editing { &glass.slot_cyan } else { &glass.tech.cell[usize::from(hit == Some(Hit::Line(n)))] }.draw(layer, at(corner), size);
            let shown = crate::window::fit(font, line, size[0] - 16.0);
            let text = if editing && caret { format!("{shown}|") } else { shown };
            let place = offset(corner, [8.0, ((size[1] - font.line_height()) * 0.5).floor()]);
            shadowed(layer, text, at(place), if editing { GOLD_TEXT } else { TEXT }, false);
        }
        layer.sprites.push((&glass.tech.rule_line, at([10.0, GLASS_VIEW[1] - 7.0]), [GLASS_SIZE[0] - 20.0, 1.0]));
        draw_hex_button(layer, glass, font, at([GLASS_VIEW[0], GLASS_VIEW[1]]), "VIEW", HexLook::Blue, true, hit == Some(Hit::View));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// English data's emotion commands for the defaults.
    fn english() -> Vec<String> {
        let mut messages = vec![String::new(); 560];
        for (id, line) in (544..=554).zip(["/!", "/?", "/ho", "/lv", "/lv2", "/swt", "/ic", "/an", "/ag", "/$", "/..."]) {
            messages[id] = line.to_owned();
        }
        messages
    }

    #[test]
    fn loads_saves_and_falls_back() {
        let dir = std::env::temp_dir().join(format!("rustnarok-macros-{}", std::process::id()));
        let path = dir.join("macros");
        let _ = std::fs::remove_dir_all(&dir);
        // No file: the emotion defaults.
        let mut lines = load(Some(&path), &english());
        assert_eq!((lines[0].as_str(), lines[4].as_str(), lines[9].as_str()), ("/!", "/swt", "/..."));
        // The defaults are the data's own words.
        let mut korean = english();
        korean[546] = "/기쁨".into();
        assert_eq!(load(None, &korean)[2], "/기쁨");
        lines[9] = "hello macro".into();
        save(Some(&path), &lines);
        assert_eq!(load(Some(&path), &english())[9], "hello macro");
        // A file with fewer lines keeps the defaults for the rest.
        std::fs::write(&path, "/sit\n").unwrap();
        let lines = load(Some(&path), &english());
        assert_eq!((lines[0].as_str(), lines[1].as_str()), ("/sit", "/?"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn edits_the_boxes_and_stores_them_on_close() {
        let mut lines = load(None, &english());
        let mut window = Window::new(&lines, HOME);
        window.type_text("ignored");
        // Row n's box: 270 x 16 at (83, 20 + 21n); its label left of it is no box; View at (325, 235).
        assert_eq!(window.hit([200.0 + 83.0 + 5.0, 150.0 + 20.0 + 63.0 + 5.0]), Some(Hit::Line(3)));
        assert_eq!(window.hit([200.0 + 83.0 + 269.0, 150.0 + 20.0 + 189.0 + 15.0]), Some(Hit::Line(9)));
        assert_eq!(window.hit([200.0 + 30.0, 150.0 + 20.0 + 63.0 + 5.0]), Some(Hit::Window));
        assert_eq!(window.hit([200.0 + 330.0, 150.0 + 240.0]), Some(Hit::View));
        assert_eq!(window.hit([200.0 + 370.0, 150.0 + 255.0]), Some(Hit::Window));
        window.editing = Some(3);
        window.backspace();
        window.type_text("2\u{8}");
        assert_eq!(window.boxes[3], "/l2");
        // An emotion list click replaces the box being edited, and nothing without one.
        window.put("/ho");
        assert_eq!(window.boxes[3], "/ho");
        // A box emptied keeps its old line; the lines change only when the window closes.
        window.editing = Some(0);
        window.backspace();
        window.backspace();
        window.editing = None;
        window.put("/!");
        assert_eq!(lines[3], "/lv");
        window.store(&mut lines);
        assert_eq!((lines[0].as_str(), lines[3].as_str()), ("/!", "/ho"));
    }

    #[test]
    fn the_glass_look_takes_presses_where_it_draws() {
        crate::window::TEST_GLASS.set(true);
        let mut window = Window::new(&load(None, &english()), HOME);
        for (name, [x, y, width, height]) in window.button_boxes() {
            let hit = window.hit([x + width / 2.0, y + height / 2.0]);
            let line = name.strip_prefix("macro_line:").map(|n| Hit::Line(n.parse::<usize>().unwrap() - 1));
            assert_eq!(hit, Some(line.unwrap_or(Hit::View)), "{name}");
        }
        // The header's own buttons, and the rest of it to drag by; minimized, only the header is there.
        let [minimize, close] = crate::glass::tech_title_buttons(GLASS_SIZE[0]).map(|[x, y, ..]| [HOME[0] + x + 5.0, HOME[1] + y + 5.0]);
        assert_eq!(window.hit(close), Some(Hit::Title(TitleHit::Close)));
        assert_eq!(window.hit(minimize), Some(Hit::Title(TitleHit::Minimize)));
        assert_eq!(window.hit([HOME[0] + 100.0, HOME[1] + 30.0]), Some(Hit::Title(TitleHit::Title)));
        window.frame.minimized = true;
        assert_eq!(window.hit(close), Some(Hit::Title(TitleHit::Close)));
        assert_eq!(window.hit([HOME[0] + 100.0, HOME[1] + 60.0]), None);
        assert!(window.button_boxes().is_empty());
    }

    #[test]
    fn holds_fifty_bytes_and_refuses_link_tags() {
        let mut window = Window::new(&load(None, &english()), HOME);
        window.editing = Some(9);
        window.backspace();
        window.backspace();
        window.backspace();
        window.backspace();
        window.type_text(&"a".repeat(60));
        assert_eq!(window.boxes[9].len(), MOST);
        assert!(has_tag("look <ITEML>000001</ITEML>") && has_tag("<NAVI>Geffen<INFO>geffen,120,100</INFO></NAVI>"));
        assert!(!has_tag("<3 hello") && !has_tag("<ITEMLINK>"));
    }
}
