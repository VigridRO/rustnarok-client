//! A tab torn off the chat window: its log in a window of its own, with buttons to close it, put it back and pick
//! what it shows, a grip to resize it, and its name on a tab at its top left.

use rustnarok_client::text::Font;

use super::{ARROW, Assets, Hit, LogBox, Tab};
use crate::links::{ItemLink, Target};
use crate::{Layer, contains};

/// A new one's size; the n-th (from 0) opens at (100 + 10n, 100 + 20n).
pub const SIZE: [f32; 2] = [300.0, 95.0];
const FIRST_AT: [f32; 2] = [100.0, 100.0];
const STAGGER: [f32; 2] = [10.0, 20.0];
/// The grip keeps it between these sizes, in 32-px steps from the least.
const LEAST: [f32; 2] = [280.0, 74.0];
const MOST: [f32; 2] = [512.0, 384.0];
const SIZE_STEP: f32 = 32.0;
/// The name's tab: its label's width and 10, at least 25; 16 tall.
const TITLE_PADDING: f32 = 10.0;
const TITLE_LEAST: f32 = 25.0;
const TITLE_HEIGHT: f32 = 16.0;
/// The log: from (5, 20), the window's width less 8 and its height less 35.
const LOG_AT: [f32; 2] = [5.0, 20.0];
const LOG_LESS: [f32; 2] = [8.0, 35.0];
/// The buttons' row and their sizes: close (and remove), put back, tab settings. The grip, at the bottom right.
const BUTTON_Y: f32 = 4.0;
const CLOSE: [f32; 2] = [8.0, 8.0];
const ATTACH: [f32; 2] = [14.0, 9.0];
const OPTIONS: [f32; 2] = [9.0, 9.0];
const GRIP: f32 = 13.0;

/// Minimalist PvP Glass split-chat metrics: slim top chamfered bar (`24 px`) + frameless smoky log below.
const GLASS_SIZE: [f32; 2] = [340.0, 118.0];
const GLASS_LEAST: [f32; 2] = [260.0, 96.0];
const GLASS_MOST: [f32; 2] = [600.0, 420.0];
const GLASS_TOP_H: f32 = 24.0;
const GLASS_BTN: [f32; 2] = [18.0, 18.0];
const GLASS_BTN_GAP: f32 = 2.0;

pub struct Torn {
    pub tab: Tab,
    /// Its top left on screen, and its size.
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// The name's width and its tab's, as last measured.
    name_width: f32,
    title_width: f32,
    /// The pointer's offset while it's dragged, and when it was grabbed or let go (it's half see-through held).
    drag: Option<[f32; 2]>,
    /// Whether the held window moved: a press let go where it was is still a click (on its name, a double click).
    moved: bool,
    held: Option<std::time::Instant>,
    let_go: Option<(std::time::Instant, f32)>,
    /// While the grip is held: the pointer and the size when it started.
    grip: Option<([f32; 2], [f32; 2])>,
    /// While the thumb is held: the pointer's height and the scroll when it started.
    thumb_drag: Option<(f32, usize)>,
}

impl Torn {
    /// Tab `tab` as the `nth` torn-off window (from 0), at its place, or at `rect` as it was kept.
    /// Where a saved window goes back: past the screen's right edge it comes in to touch it, past its bottom to y 100.
    pub fn restored_at([x, y]: [f32; 2], width: f32, [screen_width, screen_height]: [f32; 2]) -> [f32; 2] {
        [if x > screen_width { screen_width - width } else { x }, if y > screen_height { 100.0 } else { y }]
    }

    pub fn new(tab: Tab, nth: usize, rect: Option<[f32; 4]>) -> Self {
        let default = if crate::window::glass() { GLASS_SIZE } else { SIZE };
        let [x, y, w, h] = rect.unwrap_or([FIRST_AT[0] + STAGGER[0] * nth as f32, FIRST_AT[1] + STAGGER[1] * nth as f32, default[0], default[1]]);
        let size = if crate::window::glass() { [w.max(GLASS_LEAST[0]), h.max(GLASS_LEAST[1])] } else { [w, h] };
        Self {
            tab,
            position: [x, y],
            size,
            name_width: 0.0,
            title_width: TITLE_LEAST,
            drag: None,
            moved: false,
            held: None,
            let_go: None,
            grip: None,
            thumb_drag: None,
        }
    }

    /// Rendered window size: enforces `GLASS_LEAST` under Glass so older saved split-chat sizes stay roomy.
    fn visual_size(&self) -> [f32; 2] {
        if crate::window::glass() { [self.size[0].max(GLASS_LEAST[0]), self.size[1].max(GLASS_LEAST[1])] } else { self.size }
    }

    pub fn rect(&self) -> [f32; 4] {
        let [w, h] = self.visual_size();
        [self.position[0], self.position[1], w, h]
    }

    fn at(&self, local: [f32; 2]) -> [f32; 2] {
        [self.position[0] + local[0], self.position[1] + local[1]]
    }

    pub fn contains(&self, cursor: [f32; 2]) -> bool {
        contains(self.position, self.visual_size(), cursor)
    }

    pub fn log_box(&self) -> LogBox {
        let [w, h] = self.visual_size();
        if crate::window::glass() {
            return LogBox { corner: self.at([14.0, GLASS_TOP_H + 6.0]), size: [w - 24.0, (h - GLASS_TOP_H - 12.0).max(16.0)] };
        }
        LogBox { corner: self.at(LOG_AT), size: [w - LOG_LESS[0], h - LOG_LESS[1]] }
    }

    /// Width of the active top-left pill under Glass.
    fn glass_tab_width(&self) -> f32 {
        let [w, _] = self.visual_size();
        (self.title_width + 14.0).clamp(58.0, (w - 92.0).max(50.0)).round()
    }

    /// Measures the name's tab: the label's width and 10, at least 25.
    pub fn measure(&mut self, messages: &[String], measure: &dyn Fn(&str) -> f32) {
        self.name_width = measure(self.tab.label.text(messages));
        self.title_width = (self.name_width + TITLE_PADDING).max(TITLE_LEAST);
    }

    pub fn name_width(&self) -> f32 {
        self.name_width
    }

    /// The buttons, right to left at y 4 (or chamfered 22×20 top-right buttons under Glass).
    fn buttons(&self, locked: bool) -> Vec<(Hit, [f32; 2], [f32; 2])> {
        let w = self.visual_size()[0];
        if crate::window::glass() {
            let hits: &[Hit] = if locked { &[Hit::Options] } else { &[Hit::Options, Hit::Attach, Hit::RemoveTab] };
            let count = hits.len();
            let total_w = count as f32 * GLASS_BTN[0] + count.saturating_sub(1) as f32 * GLASS_BTN_GAP;
            let start_x = w - 12.0 - total_w;
            return hits.iter().enumerate().map(|(i, &hit)| (hit, [start_x + i as f32 * (GLASS_BTN[0] + GLASS_BTN_GAP), 3.0], GLASS_BTN)).collect();
        }
        if locked {
            vec![(Hit::Options, [w - 11.0, BUTTON_Y], OPTIONS)]
        } else {
            vec![(Hit::RemoveTab, [w - 10.0, BUTTON_Y], CLOSE), (Hit::Attach, [w - 26.0, BUTTON_Y], ATTACH), (Hit::Options, [w - 37.0, BUTTON_Y], OPTIONS)]
        }
    }

    fn grip_at(&self) -> [f32; 2] {
        let [w, h] = self.visual_size();
        [w - 15.0, h - 15.0]
    }

    /// What `cursor` is on: a button, the grip (unlocked), the log or its scrollbar, the name's tab (`Hit::Title`), or
    /// the rest of the window (`Hit::Strip`).
    /// Whether its corner grip is held.
    pub fn resizing(&self) -> bool {
        self.grip.is_some()
    }

    pub fn hit(&self, cursor: [f32; 2], locked: bool) -> Option<Hit> {
        if !self.contains(cursor) {
            return None;
        }
        let local = [cursor[0] - self.position[0], cursor[1] - self.position[1]];
        if let Some((hit, ..)) = self.buttons(locked).into_iter().find(|&(_, at, size)| contains(at, size, local)) {
            return Some(hit);
        }
        if !locked && contains(self.grip_at(), [GRIP; 2], local) {
            return Some(Hit::Resize);
        }
        if let Some(hit) = self.tab.log_hit(self.log_box(), cursor) {
            return Some(hit);
        }
        if crate::window::glass() {
            if local[1] < GLASS_TOP_H {
                return Some(if contains([10.0, 3.0], [self.glass_tab_width(), 18.0], local) { Hit::Title } else { Hit::Strip });
            }
            return Some(Hit::Log);
        }
        Some(if local[0] > 0.0 && local[0] < self.title_width && local[1] > 0.0 && local[1] < TITLE_HEIGHT { Hit::Title } else { Hit::Strip })
    }

    /// A press: unlocked, the bare window and the name's tab grab it (half see-through while held) and the grip
    /// resizes it; locked, they do nothing. The thumb drags the log either way.
    pub fn press(&mut self, cursor: [f32; 2], locked: bool) {
        match self.hit(cursor, locked) {
            Some(Hit::Strip | Hit::Title) if !locked => self.grab(cursor),
            Some(Hit::Resize) => self.grip = Some((cursor, self.visual_size())),
            Some(Hit::Thumb) => self.thumb_drag = Some((cursor[1], self.tab.scroll)),
            _ => {}
        }
    }

    /// Held from `cursor`: it follows the pointer from here.
    pub fn grab(&mut self, cursor: [f32; 2]) {
        self.drag = Some([cursor[0] - self.position[0], cursor[1] - self.position[1]]);
        self.held = Some(crate::control::now());
        self.let_go = None;
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The pointer moved: held, it follows (edges snapping to the screen's); by the grip it takes the size the pointer
    /// asks, kept between 280×74 and 512×384 in 32-px steps; by the thumb the log scrolls.
    pub fn drag_to(&mut self, cursor: [f32; 2]) {
        if let Some(grab) = self.drag {
            let position = crate::window::dragged_to([cursor[0] - grab[0], cursor[1] - grab[1]], self.visual_size());
            self.moved |= position != self.position;
            self.position = position;
        }
        if let Some((from, size)) = self.grip {
            let (least, most) = if crate::window::glass() { (GLASS_LEAST, GLASS_MOST) } else { (LEAST, MOST) };
            self.size = [0, 1].map(|axis| sized(size[axis] + cursor[axis] - from[axis], least[axis], most[axis]));
        }
        if let Some(held) = self.thumb_drag {
            let log = self.log_box();
            self.tab.drag_thumb(log, held, cursor[1]);
        }
    }

    /// Let go; whether it moved, or was resized or scrolled by the thumb.
    pub fn drop_drag(&mut self) -> bool {
        if let Some(held) = self.held.take() {
            let now = crate::control::now();
            self.let_go = Some((now, crate::window::hold_fade(Some(held), None, now)));
        }
        self.drag = None;
        std::mem::take(&mut self.moved) | self.grip.take().is_some() | self.thumb_drag.take().is_some()
    }

    /// How see-through to draw it now: half while it's held.
    pub fn faded(&self) -> f32 {
        crate::window::hold_fade(self.held, self.let_go, crate::control::now())
    }

    /// Its bottom left corner, where dropping it onto the chat window puts it back.
    pub fn bottom_left(&self) -> [f32; 2] {
        [self.position[0], self.position[1] + self.visual_size()[1]]
    }

    /// The buttons and the grip on screen, for the test driver: "torn_<n>_close", "_attach", "_options", "_grip",
    /// "_title" and the scrollbar's.
    pub fn button_boxes(&self, nth: usize, locked: bool) -> Vec<(String, [f32; 4])> {
        let boxed = |local: [f32; 2], size: [f32; 2]| {
            let [x, y] = self.at(local);
            [x, y, size[0], size[1]]
        };
        let name = |hit: Hit| match hit {
            Hit::RemoveTab => "close",
            Hit::Attach => "attach",
            _ => "options",
        };
        let mut boxes: Vec<_> = self.buttons(locked).into_iter().map(|(hit, at, size)| (format!("torn_{nth}_{}", name(hit)), boxed(at, size))).collect();
        if crate::window::glass() {
            boxes.push((format!("torn_{nth}_title"), boxed([10.0, 3.0], [self.glass_tab_width(), 18.0])));
        } else {
            boxes.push((format!("torn_{nth}_title"), boxed([1.0, 1.0], [self.title_width - 2.0, TITLE_HEIGHT - 2.0])));
        }
        if !locked {
            boxes.push((format!("torn_{nth}_grip"), boxed(self.grip_at(), [GRIP; 2])));
        }
        if let Some([up, down, thumb]) = self.tab.scrollbar_boxes(self.log_box()) {
            boxes.extend([(format!("torn_{nth}_scroll_up"), up), (format!("torn_{nth}_scroll_down"), down), (format!("torn_{nth}_thumb"), thumb)]);
        }
        boxes
    }

    /// The window: black at 40 % behind the name's tab and the body, a folder's outline (white top and left, grey
    /// right and bottom), the name, the log, the buttons and the grip.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        locked: bool,
        pointer: [f32; 2],
        name_of: &dyn Fn(&ItemLink) -> String,
        link_boxes: &mut Vec<([f32; 4], Target)>,
    ) {
        if crate::window::glass() {
            let [w, h] = self.visual_size();
            let tech = &glass.tech;
            let hovered = self.hit(pointer, locked);

            // Frameless smoky translucent backdrop under the slim bar (passes clicks through to world in PvP).
            layer.sprites.push((&tech.chat_smoke, self.at([0.0, GLASS_TOP_H - 2.0]), [w, (h - GLASS_TOP_H + 2.0).max(16.0)]));

            // Delicate left antique-gold hairline with tiny diamond tips + lower cyan shimmer.
            let line_top = GLASS_TOP_H + 8.0;
            let line_bot = (h - 8.0).max(line_top + 6.0);
            let line_h = line_bot - line_top;
            layer.sprites.push((&tech.line_gold, self.at([6.0, line_top]), [1.0, line_h]));
            let glow_h = (line_h * 0.34).clamp(6.0, 24.0);
            layer.sprites.push((&tech.line_cyan, self.at([6.0, line_bot - glow_h]), [1.0, glow_h]));
            for tip_y in [line_top - 1.0, line_bot] {
                layer.sprites.push((&tech.line_gold, self.at([6.0, tip_y - 1.0]), [1.0, 3.0]));
                layer.sprites.push((&tech.line_gold, self.at([5.0, tip_y]), [3.0, 1.0]));
            }

            // Slim single-row chamfered header bar with gold-rimmed capsule pill (`BATTLE`) + 3 compact icons.
            tech.chat_bar.draw(layer, self.at([2.0, 0.0]), [w - 4.0, GLASS_TOP_H]);
            let tab_w = self.glass_tab_width();
            tech.chat_pill[1].draw(layer, self.at([10.0, 3.0]), [tab_w, 18.0]);
            let upper = self.tab.label.text(messages).to_uppercase();
            let label = crate::window::fit(font, &upper, (tab_w - 14.0).max(16.0));
            let lx = 10.0 + ((tab_w - font.ui_bold_width(&label)) * 0.5).floor();
            let ly = 3.0 + ((18.0 - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, label, self.at([lx, ly]), [0xF6, 0xEC, 0xCE], true);

            for (hit, pos, size) in self.buttons(locked) {
                if hovered == Some(hit) {
                    tech.chat_pill[0].draw(layer, self.at(pos), size);
                }
                let cx = pos[0] + (size[0] * 0.5).floor();
                let cy = pos[1] + (size[1] * 0.5).floor();
                match hit {
                    Hit::Options => {
                        let ic = &tech.icon_gear;
                        layer.sprites.push((
                            ic,
                            self.at([pos[0] + ((size[0] - ic.size[0]) * 0.5).floor(), pos[1] + ((size[1] - ic.size[1]) * 0.5).floor()]),
                            ic.size,
                        ));
                    }
                    Hit::Attach => {
                        let ic = &tech.icon_chevrons_down;
                        layer.sprites.push((
                            ic,
                            self.at([pos[0] + ((size[0] - ic.size[0]) * 0.5).floor(), pos[1] + ((size[1] - ic.size[1]) * 0.5).floor()]),
                            ic.size,
                        ));
                    }
                    Hit::RemoveTab => {
                        for d in -3..=3 {
                            let df = d as f32;
                            layer.sprites.push((&glass.arrow, self.at([cx + df, cy + df]), [1.0, 1.0]));
                            layer.sprites.push((&glass.arrow, self.at([cx + df, cy - df]), [1.0, 1.0]));
                        }
                    }
                    _ => {}
                }
            }

            self.tab.draw(layer, assets, glass, font, self.log_box(), name_of, link_boxes);

            // Subtle gold corner resize ticks when unlocked.
            if !locked {
                for step in 0..3 {
                    let len = (3 + step * 2) as f32;
                    let off = 4.0 + step as f32 * 3.0;
                    for d in 0..(len as i32) {
                        let df = d as f32;
                        layer.sprites.push((&tech.line_gold, self.at([w - off - df, h - 4.0 - (len - 1.0 - df)]), [1.0, 1.0]));
                    }
                }
            }
            return;
        }
        let [w, h] = self.size;
        let tab = self.title_width;
        let line = |layer: &mut Layer<'a>, texture: &'a crate::render::Texture, at: [f32; 2], size: [f32; 2]| layer.sprites.push((texture, self.at(at), size));
        line(layer, &assets.dark, [1.0, 1.0], [tab - 2.0, TITLE_HEIGHT]);
        line(layer, &assets.dark, [1.0, 17.0], [w - 2.0, h - 18.0]);
        // White: the name's tab's top, its corner, the left edge, the body's top right of the tab.
        let white = &assets.white;
        line(layer, white, [2.0, 0.0], [tab - 6.0, 1.0]);
        line(layer, white, [1.0, 1.0], [1.0, 1.0]);
        line(layer, white, [0.0, 2.0], [1.0, h - 4.0]);
        line(layer, white, [tab, 16.0], [w - 4.0 - tab, 1.0]);
        // Grey: the tab's right corner and edge, the body's right corner and edge, the bottom.
        let grey = &assets.frame_line;
        for (at, size) in [
            ([tab - 3.0, 0.0], [1.0, 1.0]),
            ([tab - 2.0, 1.0], [1.0, 1.0]),
            ([tab - 1.0, 2.0], [1.0, 15.0]),
            ([w - 3.0, 16.0], [1.0, 1.0]),
            ([w - 2.0, 17.0], [1.0, 1.0]),
            ([w - 1.0, 18.0], [1.0, h - 20.0]),
            ([1.0, h - 2.0], [1.0, 1.0]),
            ([w - 2.0, h - 2.0], [1.0, 1.0]),
            ([2.0, h - 1.0], [w - 4.0, 1.0]),
        ] {
            line(layer, grey, at, size);
        }
        let name = self.tab.label.text(messages);
        layer.texts.push((name.to_owned(), self.at([5.0, 4.0]), [0, 0, 0]));
        layer.texts.push((name.to_owned(), self.at([4.0, 3.0]), [255; 3]));
        self.tab.draw(layer, assets, glass, font, self.log_box(), name_of, link_boxes);
        for (hit, at, _) in self.buttons(locked) {
            let image = match hit {
                Hit::RemoveTab => &assets.remove_tab[0],
                Hit::Attach => &assets.attach[0],
                _ => &assets.tab_settings[0],
            };
            layer.sprites.push((image, self.at(at), image.size));
        }
        if !locked {
            layer.sprites.push((&assets.grip, self.at(self.grip_at()), assets.grip.size));
        }
    }

    /// A rename's box over the name's tab: (tab − 10) × 14 at (5, 2).
    pub fn rename_box(&self) -> [f32; 4] {
        if crate::window::glass() {
            let [x, y] = self.at([14.0, 5.0]);
            return [x, y, (self.glass_tab_width() - 8.0).max(ARROW), 14.0];
        }
        let [x, y] = self.at([5.0, 2.0]);
        [x, y, (self.title_width - TITLE_PADDING).max(ARROW), 14.0]
    }

    /// Whether a name this wide fits: its width and 10 under the window's less 50.
    pub fn fits(&self, width: f32) -> bool {
        width + TITLE_PADDING < self.size[0] - 50.0
    }

    /// Its log's rows, oldest first (lines not yet wrapped at the end).
    pub fn tab_lines(&self) -> Vec<&super::Row> {
        self.tab.rows.iter().chain(&self.tab.fresh).collect()
    }
}

/// A grip's asked length kept between `least` and `most`, floored to 32-px steps from `least`.
fn sized(asked: f32, least: f32, most: f32) -> f32 {
    least + ((asked.clamp(least, most) - least) / SIZE_STEP).floor() * SIZE_STEP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_windows_come_back_on_screen() {
        let screen = [1024.0, 768.0];
        assert_eq!(Torn::restored_at([1100.0, 800.0], 312.0, screen), [712.0, 100.0]);
        assert_eq!(Torn::restored_at([1000.0, 760.0], 312.0, screen), [1000.0, 760.0]);
    }

    #[test]
    fn sizes_in_steps() {
        assert_eq!(
            [sized(300.0, 280.0, 512.0), sized(100.0, 280.0, 512.0), sized(600.0, 280.0, 512.0), sized(330.0, 280.0, 512.0)],
            [280.0, 280.0, 504.0, 312.0]
        );
        assert_eq!([sized(95.0, 74.0, 384.0), sized(400.0, 74.0, 384.0)], [74.0, 362.0]);
    }
}
