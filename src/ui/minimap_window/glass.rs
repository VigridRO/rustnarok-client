//! The big minimap in the Glass skin: the map's overview by night, large enough to read, with the ways off it, the
//! town's services, the quests, the party and the guild, and the player on it. It zooms and is dragged about, and shows
//! any map the World Atlas asks for, not only the player's.

use std::collections::HashMap;
use std::time::Instant;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::{self, Facility, NaviTables};
use rustnarok_client::text::Font;

use super::{Hit, Pins, Window, share_cell};
use crate::glass::{self, BOOK_HEADER_H, DbIcon};
use crate::minimap::share;
use crate::render::{Gpu, Texture};
use crate::vigrid_db::{overview, title, title_height};
use crate::vigrid_paint::{ACCENT, HINT, Part, Parts, SECTION_TITLE, SHARED, SMALL_H, TEXT, WHITE, colors, hit_at, inside, paint_glass, tip_at};
use crate::window::TitleHit;
use crate::{Layer, offset, screen};

const TITLE_SIZE: i32 = 17;
const PAD: i32 = 10;
const TOP: i32 = BOOK_HEADER_H as i32 + 4;
const FOOTER: i32 = 46;
const ZOOMS: [f32; 5] = [1.0, 1.5, 2.0, 3.0, 4.0];
const COPIED_MS: u128 = 1400;

/// What it shows of the map it's on.
pub(super) struct View {
    map: String,
    /// The map the player is on.
    home: bool,
    size: [u32; 2],
    /// The ways off the map: their cells and where they lead.
    ways: Vec<([i32; 2], String)>,
    services: Vec<Facility>,
    /// Which of `ZOOMS`, and the share of the map in the middle.
    zoom: usize,
    middle: [f32; 2],
    /// The marks show (the eye).
    marks: bool,
    /// Where the map was taken hold of, and its middle then.
    pan: Option<([f32; 2], [f32; 2])>,
    copied: Option<Instant>,
    colors: HashMap<u32, Texture>,
    images: HashMap<String, Option<Texture>>,
}

/// The map's side on this screen.
fn side() -> i32 {
    let [w, h] = screen();
    (h * 0.72).min(h - (TOP + FOOTER) as f32 - 12.0).min(w - 2.0 * PAD as f32 - 8.0).clamp(280.0, 640.0) as i32
}

/// The window's size.
pub fn size() -> [f32; 2] {
    [(side() + 2 * PAD) as f32, (TOP + side() + FOOTER) as f32]
}

fn stage() -> [i32; 4] {
    [PAD, TOP, side(), side()]
}

/// The share of the map in the middle, moved so the map fills the window at this zoom.
fn held_in(middle: [f32; 2], zoom: f32) -> [f32; 2] {
    middle.map(|at| at.clamp(0.5 / zoom, 1.0 - 0.5 / zoom))
}

/// Where a share of the map is in the window, and the other way round.
fn placed(share: [f32; 2], middle: [f32; 2], zoom: f32) -> [f32; 2] {
    let [x, y, side, _] = stage().map(|side| side as f32);
    [x + ((share[0] - middle[0]) * zoom + 0.5) * side, y + ((share[1] - middle[1]) * zoom + 0.5) * side]
}

fn share_at(local: [f32; 2], middle: [f32; 2], zoom: f32) -> [f32; 2] {
    let [x, y, side, _] = stage().map(|side| side as f32);
    [((local[0] - x) / side - 0.5) / zoom + middle[0], ((local[1] - y) / side - 0.5) / zoom + middle[1]]
}

/// A service's sign.
fn sign(kind: u8) -> DbIcon {
    match kind {
        0 => DbIcon::Bag,
        1 => DbIcon::Sword,
        2 => DbIcon::Armor,
        3 => DbIcon::Pick,
        4 => DbIcon::Info,
        5 => DbIcon::Home,
        7 => DbIcon::Mask,
        _ => DbIcon::Person,
    }
}

impl Window {
    pub fn covers_glass(&self, cursor: [f32; 2]) -> bool {
        let [w, h] = size();
        self.frame.open && crate::contains(self.frame.position, [w, if self.frame.minimized { BOOK_HEADER_H } else { h }], cursor)
    }

    fn local(&self, cursor: [f32; 2]) -> [f32; 2] {
        [cursor[0] - self.frame.position[0], cursor[1] - self.frame.position[1]]
    }

    /// Before it's drawn: what it shows of its map, when that's another one than last time. `here` is the player's map,
    /// its size and the player's cell.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, gpu: &Gpu, grf: &Grf, font: &Font, names: &HashMap<String, String>, tables: &NaviTables, here: (&str, [u32; 2], [i32; 2])) {
        if !self.frame.open {
            self.view = None;
            return;
        }
        let [w, h] = size();
        self.frame.set_width(w);
        if self.view.as_ref().is_some_and(|view| view.map == self.map && view.home == (self.map == here.0)) {
            return;
        }
        // Whole on the screen each time it opens.
        let most = [(screen()[0] - w).max(0.0), (screen()[1] - h).max(0.0)];
        self.frame.position = [0, 1].map(|n| self.frame.position[n].clamp(0.0, most[n]));
        let map = self.map.clone();
        let home = map == here.0;
        let known = crate::navigation::navi_map(tables, &map);
        let named = |map: &str| names.get(map).filter(|name| !name.trim().is_empty()).map_or(map, |name| name.trim()).to_owned();
        let picture = overview(grf, &map);
        let size = if home {
            here.1
        } else {
            tables.sizes.get(&known).map_or_else(|| picture.as_ref().map_or([1, 1], |picture| [picture.width(), picture.height()]), |size| size.map(u32::from))
        };
        let mut ways: Vec<([i32; 2], String)> =
            tables.links.iter().filter(|link| link.kind == 200 && link.map == known).map(|link| (link.cell.map(i32::from), named(&link.to))).collect();
        ways.dedup();
        // The code to copy and the player's cell stay beside it.
        let beside = 56 + 10 + font.width(&format!("[{map}]")).ceil() as i32 + 16 + 82 + if home { 98 } else { 0 };
        let words = crate::world_atlas::fitting(font, &named(&map), TITLE_SIZE, (w as i32 - beside).max(60));
        let images = HashMap::from([
            ("title".to_owned(), Some(gpu.texture_hd(&title(font, &words, TITLE_SIZE, 0xF6D690), 2.0))),
            ("map".to_owned(), picture.map(|picture| gpu.picture(&glass::night_map(&picture)))),
        ]);
        self.view = Some(View {
            home,
            size,
            ways,
            services: lua::facilities(grf, &known),
            zoom: 0,
            middle: if home { share(here.2, size) } else { [0.5; 2] },
            marks: true,
            pan: None,
            copied: None,
            colors: colors(gpu, &SHARED),
            images,
            map,
        });
    }

    fn parts<'f>(&self, view: &View, font: &'f Font, pins: &Pins, pointer: [f32; 2], caret: bool) -> Parts<'f, Hit> {
        let mut p = Parts::glass(font, pointer);
        let [w, h] = size().map(|side| side as i32);
        self.header(&mut p, view, pins, w);
        if self.frame.minimized {
            return p;
        }
        let stage = stage();
        let [sx, sy, side, _] = stage;
        let zoom = ZOOMS[view.zoom];
        let middle = held_in(view.middle, zoom);
        if self.recording || self.draft.is_some() {
            if let Some(cell) = share_cell(share_at(pointer, middle, zoom), view.size).filter(|_| inside(stage, pointer)) {
                p.hit(stage, Hit::Map(cell), None);
            }
        } else if let Some(cell) = share_cell(share_at(pointer, middle, zoom), view.size).filter(|_| view.home && inside(stage, pointer)) {
            p.hit(stage, Hit::Go(cell), None);
        }
        if view.marks && !self.recording && self.draft.is_none() {
            self.marks(&mut p, view, pins, middle, zoom);
        }
        let place = |cell: [i32; 2]| placed(share(cell, view.size), middle, zoom).map(|side| side as i32);
        // Memos.
        let draft = self.draft.map(|cell| (cell, self.draft_name.as_str()));
        for (cell, name) in self.memos.iter().map(|memo| (memo.cell, memo.name.as_str())).chain(draft) {
            let [x, y] = place(cell);
            if inside(stage, [x as f32, y as f32]) {
                p.db_icon([x - 8, y - 14, 16, 16], DbIcon::Pin);
                p.text(x + 10, y - 12, name, SECTION_TITLE);
            }
        }
        // Where the walk under way ends.
        if let Some(&end) = pins.route.last().filter(|_| view.home) {
            let [x, y] = place(end);
            if inside(stage, [x as f32, y as f32]) {
                p.db_icon([x - 9, y - 17, 18, 18], DbIcon::Pin);
            }
        }
        if view.home {
            let [x, y] = place(pins.player);
            if inside(stage, [x as f32, y as f32]) {
                p.piece([x - 28, y - 28, 56, 56], |glass| &glass.atlas.rings[0]);
                p.image([x - 13, y - 13, 26, 26], "head".into());
                p.hit([x - 14, y - 14, 28, 28], Hit::Window, Some("You".into()));
            }
        }
        p.piece([sx + side - 78, sy + 10, 68, 68], |glass| &glass.book.compass);
        self.controls(&mut p, view, stage);
        self.footer(&mut p, [w, h], caret);
        p
    }

    fn header(&self, p: &mut Parts<Hit>, view: &View, pins: &Pins, w: i32) {
        let title_w = view.images.get("title").and_then(Option::as_ref).map_or(0, |title| title.size[0] as i32);
        p.image([56, 14, title_w, title_height(TITLE_SIZE)], "title".into());
        let mut right = w - 76;
        if view.home {
            let at = format!("{}, {}", pins.player[0], pins.player[1]);
            let rect = [right - p.width(&at) - 34, 14, p.width(&at) + 34, 24];
            p.plate(rect, |glass| &glass.book.frost[0]);
            p.db_icon([rect[0] + 8, 19, 14, 14], DbIcon::Pin);
            p.text(rect[0] + 25, 20, &at, TEXT);
            right = rect[0] - 6;
        }
        let copied = view.copied.is_some_and(|at| crate::control::now().saturating_duration_since(at).as_millis() < COPIED_MS);
        let code = if copied { "Copied!".to_owned() } else { format!("[{}]", view.map) };
        let chip = [56 + title_w + 10, 15, p.width(&code) + 16, 22];
        if chip[0] + chip[2] <= right {
            p.plate(chip, if p.hovered(chip) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
            p.centred(chip, &code, if copied { WHITE } else { ACCENT }, false);
            p.hit(chip, Hit::Copy, Some(format!("Copy {}", view.map)));
        }
    }

    /// The marks that are the map's own: its ways off and its services; and where a click on a quest's goes.
    fn marks(&self, p: &mut Parts<Hit>, view: &View, pins: &Pins, middle: [f32; 2], zoom: f32) {
        let stage = stage();
        let place = |cell: [i32; 2]| Some(placed(share(cell, view.size), middle, zoom)).filter(|&at| inside(stage, at)).map(|at| at.map(|side| side as i32));
        // The NPCs, but for those a service's mark stands for already; the one nearest to the pointer is the one it's on.
        if self.npcs {
            let served = |cell: [i32; 2]| self.checks[1] && view.services.iter().any(|own| (0..2).all(|n| (own.cell[n] - cell[n]).abs() <= 1));
            let seen = self.folk.people.iter().filter(|(_, cell)| !served(*cell));
            let mut seen: Vec<_> = seen.filter_map(|(name, cell)| Some((name, *cell, place(*cell)?))).collect();
            let away = |[x, y]: [i32; 2]| (x as f32 - p.pointer[0]).hypot(y as f32 - p.pointer[1]) as i32;
            seen.sort_by_key(|&(_, cell, at)| (std::cmp::Reverse(away(at)), cell));
            let last = seen.len().saturating_sub(1);
            for (n, (name, cell, [x, y])) in seen.into_iter().enumerate() {
                let rect = [x - 6, y - 6, 12, 12];
                let side = if n == last && p.hovered(rect) { 15 } else { 9 };
                p.piece([x - side / 2, y - side / 2, side, side], |glass| &glass.db.diamond);
                p.hit(rect, if view.home { Hit::Quest(cell) } else { Hit::Window }, Some(name.clone()));
            }
        }
        for (cell, to) in &view.ways {
            if let Some([x, y]) = place(*cell) {
                let rect = [x - 11, y - 11, 22, 22];
                let grown = i32::from(p.hovered(rect)) * 3;
                p.piece([x - 11 - grown, y - 11 - grown, 22 + 2 * grown, 22 + 2 * grown], |glass| &glass.book.portal);
                p.hit(rect, if view.home { Hit::Go(*cell) } else { Hit::Window }, Some(format!("To {to}")));
            }
        }
        if self.checks[1] {
            for service in &view.services {
                if let Some([x, y]) = place(service.cell) {
                    let rect = [x - 10, y - 10, 20, 20];
                    p.plate(rect, if p.hovered(rect) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[2] });
                    p.db_icon([x - 7, y - 7, 14, 14], sign(service.kind));
                    p.hit(rect, if view.home { Hit::Quest(service.cell) } else { Hit::Window }, Some(service.name.clone()));
                }
            }
        }
        if self.checks[0] && view.home {
            for &(cell, ..) in pins.quests {
                if let Some([x, y]) = place(cell) {
                    p.hit([x - 8, y - 8, 16, 16], Hit::Quest(cell), Some("Quest".into()));
                }
            }
        }
    }

    /// Over the map: what the marks are, and the zoom and the eye.
    fn controls(&self, p: &mut Parts<Hit>, view: &View, [sx, sy, side, _]: [i32; 4]) {
        let y = sy + side - 38;
        let words = [("Portal", view.marks), ("NPC", view.marks && self.npcs), ("You", view.home)];
        let wide = words.iter().filter(|word| word.1).map(|(word, _)| p.width(word) + 30).sum::<i32>() + 8;
        if wide > 8 {
            p.plate([sx + 10, y, wide, 28], |glass| &glass.book.frost[0]);
            let mut x = sx + 18;
            for (word, _) in words.iter().filter(|word| word.1) {
                if *word == "Portal" {
                    p.piece([x, y + 6, 16, 16], |glass| &glass.book.portal);
                } else if *word == "NPC" {
                    p.piece([x + 4, y + 9, 9, 9], |glass| &glass.db.diamond);
                } else {
                    p.piece([x + 3, y + 8, 12, 12], |glass| &glass.db.dot);
                }
                x += 20 + p.text(x + 20, y + 8, word, TEXT) + 10;
            }
        }
        let box_at = [sx + side - 100, y, 90, 28];
        p.plate(box_at, |glass| &glass.book.frost[0]);
        for (n, hit, tip) in
            [(0, Hit::Zoom(true), "Closer"), (1, Hit::Zoom(false), "Farther"), (2, Hit::Marks, if view.marks { "Hide the marks" } else { "Show the marks" })]
        {
            let rect = [box_at[0] + n * 30, y, 30, 28];
            let on = match hit {
                Hit::Zoom(closer) => {
                    if closer {
                        view.zoom + 1 < ZOOMS.len()
                    } else {
                        view.zoom > 0
                    }
                }
                _ => true,
            };
            if p.hovered(rect) && on {
                p.plate(rect, |glass| &glass.book.frost[1]);
            }
            let [x, y] = [rect[0] + 15, y + 14];
            let ink = if on { TEXT } else { HINT };
            match hit {
                Hit::Zoom(closer) => {
                    p.fill(x - 5, y - 1, 11, 2, ink);
                    if closer {
                        p.fill(x - 1, y - 5, 2, 11, ink);
                    }
                }
                _ if view.marks => p.piece([x - 8, y - 8, 16, 16], |glass| &glass.atlas.eye),
                _ => p.piece([x - 8, y - 8, 16, 16], |glass| &glass.eye_off),
            }
            p.hit(rect, hit, Some(tip.into()));
        }
        // The box under them takes the presses between them.
        p.plate([sx - 1, sy - 1, side + 2, side + 2], |glass| &glass.atlas.rims[0]);
    }

    /// The three kinds of marks and Memorize; while a memo is named, its name and Store.
    fn footer(&self, p: &mut Parts<Hit>, [w, h]: [i32; 2], caret: bool) {
        let y = h - FOOTER + 10;
        let memorize = [w - PAD - 124, y, 124, 28];
        if self.draft.is_some() {
            let field = [PAD, y, memorize[0] - PAD - 10, 28];
            p.plate(field, |glass| &glass.slot_cyan);
            let at = field[0] + 10;
            let end = if self.draft_name.is_empty() && !caret {
                p.text(at, y + 8, "Name this place", HINT);
                at
            } else {
                at + p.text(at, y + 8, &self.draft_name, TEXT)
            };
            if caret {
                p.fill(end + 1, y + 7, 1, SMALL_H, TEXT);
            }
            p.hit(field, Hit::Field, None);
            p.glass_button(memorize, true, false, p.hovered(memorize), true);
            p.centred(memorize, "Store", WHITE, true);
            p.hit(memorize, Hit::Store, None);
            return;
        }
        let mut x = PAD;
        for (n, (word, icon)) in [("Quest", DbIcon::Scroll), ("Facility", DbIcon::Bag), ("Guild/Party", DbIcon::Person)].into_iter().enumerate() {
            let on = self.checks[n];
            let rect = [x, y, p.width(word) + 40, 28];
            if on {
                let tint: fn(&glass::Assets) -> &glass::NineSlice = match n {
                    0 => |glass| &glass.atlas.tints[0],
                    1 => |glass| &glass.atlas.tints[1],
                    _ => |glass| &glass.atlas.tints[2],
                };
                p.plate(rect, tint);
            } else {
                p.plate(rect, |glass| &glass.book.well);
            }
            if on {
                p.db_icon([x + 9, y + 6, 16, 16], icon);
            } else {
                p.ghost([x + 9, y + 6, 16, 16], icon);
            }
            p.text(x + 29, y + 8, word, if on || p.hovered(rect) { TEXT } else { HINT });
            p.hit(rect, Hit::Check(n), Some(format!("{} on the map", if on { "Shown" } else { "Hidden" })));
            x += rect[2] + 6;
        }
        let rect = [x, y, p.width("NPC") + 34, 28];
        p.plate(rect, if self.npcs { |glass| &glass.atlas.tints[0] } else { |glass| &glass.book.well });
        p.piece([x + 11, y + 10, 9, 9], |glass| &glass.db.diamond);
        p.text(x + 25, y + 8, "NPC", if self.npcs || p.hovered(rect) { TEXT } else { HINT });
        p.hit(rect, Hit::Npcs, Some(format!("{} on the map", if self.npcs { "Shown" } else { "Hidden" })));
        p.glass_button(memorize, true, false, p.hovered(memorize) || self.recording, true);
        let words = if self.recording { "Click the map" } else { "Memorize" };
        let wide = p.bold_width(words);
        p.db_icon([memorize[0] + (124 - wide) / 2 - 10, y + 7, 14, 14], DbIcon::Star);
        p.bold(memorize[0] + (124 - wide) / 2 + 8, y + 8, words, WHITE);
        p.hit(memorize, Hit::Record, Some("Mark a place on this map with a name of your own".into()));
    }

    pub(super) fn hit_glass(&self, cursor: [f32; 2], font: &Font, pins: &Pins) -> Option<Hit> {
        if !self.covers_glass(cursor) {
            return None;
        }
        let local = self.local(cursor);
        let [minimize, close] = glass::book_buttons(size()[0]);
        for (rect, hit) in [(close, TitleHit::Close), (minimize, TitleHit::Minimize)] {
            if crate::contains([rect[0], rect[1]], [rect[2], rect[3]], local) {
                return Some(Hit::Title(hit));
            }
        }
        let found = self.view.as_ref().and_then(|view| hit_at(&self.parts(view, font, pins, local, false).parts, local));
        Some(found.unwrap_or(if local[1] < BOOK_HEADER_H { Hit::Title(TitleHit::Title) } else { Hit::Window }))
    }

    /// The name of the map it shows, copied by a click on it.
    pub fn copy(&mut self) -> String {
        if let Some(view) = &mut self.view {
            view.copied = Some(crate::control::now());
        }
        self.map.clone()
    }

    pub(super) fn turn_marks(&mut self) {
        if let Some(view) = &mut self.view {
            view.marks = !view.marks;
        }
    }

    pub(super) fn zoom(&mut self, closer: bool) {
        if let Some(view) = &mut self.view {
            view.zoom = if closer { (view.zoom + 1).min(ZOOMS.len() - 1) } else { view.zoom.saturating_sub(1) };
            view.middle = held_in(view.middle, ZOOMS[view.zoom]);
        }
    }

    /// The wheel over the map: closer or farther, the place under the pointer staying there.
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32) {
        let local = self.local(cursor);
        let Some(view) = self.view.as_mut().filter(|_| rows != 0 && !self.frame.minimized && inside(stage(), local)) else { return };
        let old = ZOOMS[view.zoom];
        let under = share_at(local, held_in(view.middle, old), old);
        view.zoom = if rows < 0 { (view.zoom + 1).min(ZOOMS.len() - 1) } else { view.zoom.saturating_sub(1) };
        let new = ZOOMS[view.zoom];
        let now = share_at(local, [0.0; 2], new);
        view.middle = held_in([under[0] - now[0], under[1] - now[1]], new);
    }

    /// A press on the map takes hold of it.
    pub fn press_map(&mut self, cursor: [f32; 2]) {
        let local = self.local(cursor);
        if let Some(view) = self.view.as_mut().filter(|view| view.zoom > 0 && !self.frame.minimized && inside(stage(), local)) {
            view.pan = Some((cursor, held_in(view.middle, ZOOMS[view.zoom])));
        }
    }

    pub fn drag_map(&mut self, cursor: [f32; 2]) {
        let Some(view) = &mut self.view else { return };
        if let Some((from, middle)) = view.pan {
            let scale = side() as f32 * ZOOMS[view.zoom];
            view.middle = held_in([middle[0] - (cursor[0] - from[0]) / scale, middle[1] - (cursor[1] - from[1]) / scale], ZOOMS[view.zoom]);
        }
    }

    /// Lets the map go: whether it was moved, so the release is no click.
    pub fn drop_map(&mut self) -> bool {
        let Some(view) = &mut self.view else { return false };
        view.pan.take().is_some_and(|(_, middle)| {
            let now = held_in(view.middle, ZOOMS[view.zoom]);
            (now[0] - middle[0]).hypot(now[1] - middle[1]) > 0.004
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_glass<'a>(&'a self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, pins: &Pins, pointer: [f32; 2], caret: bool) {
        let Some(view) = self.view.as_ref().filter(|_| self.frame.open) else { return };
        let at = self.frame.position;
        let [w, h] = size();
        glass.book.draw_window(layer, glass, at, [w, if self.frame.minimized { BOOK_HEADER_H } else { h }], self.frame.minimized, pointer, false);
        let local = self.local(pointer);
        if !self.frame.minimized {
            let [sx, sy, side, _] = stage().map(|side| side as f32);
            let corner = offset(at, [sx, sy]);
            glass.book.well.draw(layer, corner, [side, side]);
            let zoom = ZOOMS[view.zoom];
            let middle = held_in(view.middle, zoom);
            layer.clipped(Some([corner[0], corner[1], side, side]));
            if let Some(Some(map)) = view.images.get("map") {
                layer.sprites.push((map, offset(at, placed([0.0, 0.0], middle, zoom)), [side * zoom, side * zoom]));
            }
            // The way still to walk, a dot every few pixels.
            if view.home {
                let mut last = [f32::MIN; 2];
                for &cell in pins.route {
                    let at = offset(at, placed(share(cell, view.size), middle, zoom));
                    if (at[0] - last[0]).hypot(at[1] - last[1]) >= 8.0 {
                        let square = |side: f32| [(at[0] - side / 2.0).round(), (at[1] - side / 2.0).round()];
                        if let Some(rim) = view.colors.get(&ACCENT) {
                            layer.sprites.push((rim, square(6.0), [6.0; 2]));
                        }
                        layer.sprites.push((&glass.dot_ice, square(4.0), [4.0; 2]));
                        last = at;
                    }
                }
            }
            if view.marks && view.home {
                let mut mark = |icon: &'a Texture, cell: [i32; 2], size: [f32; 2]| {
                    let [x, y] = offset(at, placed(share(cell, view.size), middle, zoom));
                    layer.sprites.push((icon, [(x - size[0] / 2.0).round(), (y - size[1] / 2.0).round()], size));
                };
                if self.checks[2] {
                    for (cells, icon) in [(pins.party, &self.party), (pins.guild, &self.guild)] {
                        for (icon, &cell) in icon.iter().flat_map(|icon| cells.iter().map(move |cell| (icon, cell))) {
                            mark(icon, cell, icon.size);
                        }
                    }
                }
                if self.checks[0] {
                    for &(cell, effect, color) in pins.quests {
                        if let Some(icon) = self.quests.get(&(effect, color)).or_else(|| self.quests.get(&(0, color))) {
                            mark(icon, cell, icon.size);
                        }
                    }
                }
                if let (Some(cell), Some(icon)) = (pins.boss, &self.boss[0]) {
                    mark(icon, cell, [super::BOSS; 2]);
                }
            }
            layer.clipped(None);
        }
        let mut parts = self.parts(view, font, pins, local, caret).parts;
        // The head is the window's own picture, not one of the map's.
        let head = parts.iter().position(|part| matches!(&part.look, Some(crate::vigrid_paint::Look::Image(name)) if name == "head"));
        let rest = head.map(|n| parts.split_off(n));
        let none = HashMap::new();
        paint_glass(layer, parts, at, &view.colors, glass, &view.images, &none, |_| {});
        if let Some(mut rest) = rest {
            let place = rest.remove(0).rect;
            if let Some(head) = &self.head {
                let middle = offset(at, [(place[0] + place[2] / 2) as f32, (place[1] + place[3] / 2) as f32]);
                layer.sprites.push((head, [(middle[0] - head.size[0] / 2.0).round(), (middle[1] - head.size[1] / 2.0).round()], head.size));
            }
            paint_glass(layer, rest, at, &view.colors, glass, &view.images, &none, |_| {});
        }
    }

    pub fn tip_glass(&self, font: &Font, pins: &Pins, cursor: [f32; 2]) -> Option<String> {
        let (view, local) = (self.view.as_ref().filter(|_| self.covers_glass(cursor))?, self.local(cursor));
        tip_at(self.parts(view, font, pins, local, false).parts, local)
    }

    /// What there is to press, for the test driver.
    pub fn targets_glass(&self, font: &Font, pins: &Pins) -> Vec<(String, [f32; 4])> {
        let Some(view) = self.view.as_ref().filter(|_| self.frame.open) else { return Vec::new() };
        let [x0, y0] = self.frame.position;
        let there = |[x, y, w, h]: [i32; 4]| [x0 + x as f32, y0 + y as f32, w as f32, h as f32];
        let name = |part: &Part<Hit>| {
            Some(match part.hit? {
                Hit::Check(n) => ["minimap_check_quest", "minimap_check_facility", "minimap_check_party"][n].to_owned(),
                Hit::Npcs => "minimap_check_npcs".into(),
                Hit::Record => "minimap_record".into(),
                Hit::Store => "minimap_store".into(),
                Hit::Copy => "minimap_copy".into(),
                Hit::Marks => "minimap_marks".into(),
                Hit::Zoom(closer) => if closer { "minimap_closer" } else { "minimap_farther" }.into(),
                Hit::Quest([x, y]) => format!("minimap_quest:{x} {y}"),
                _ => return None,
            })
        };
        let mut found: Vec<_> = self.parts(view, font, pins, [-1.0; 2], false).parts.iter().filter_map(|part| Some((name(part)?, there(part.rect)))).collect();
        if !self.frame.minimized {
            found.push(("minimap_map".into(), there(stage())));
        }
        let [_, close] = glass::book_buttons(size()[0]);
        found.push(("minimap_close".into(), [x0 + close[0], y0 + close[1], close[2], close[3]]));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_goes_to_the_window_and_back_at_every_zoom() {
        for zoom in ZOOMS {
            for middle in [[0.5, 0.5], [0.1, 0.9]] {
                let middle = held_in(middle, zoom);
                let back = share_at(placed([0.4, 0.7], middle, zoom), middle, zoom);
                assert!((back[0] - 0.4).abs() < 1e-3 && (back[1] - 0.7).abs() < 1e-3);
            }
        }
        // The map always fills the window: whole at 1, its corner in the corner farther in.
        assert_eq!(held_in([0.1, 0.9], 1.0), [0.5, 0.5]);
        assert_eq!(held_in([0.0, 1.0], 2.0), [0.25, 0.75]);
        let [x, y, side, _] = stage().map(|side| side as f32);
        assert_eq!(placed([0.0, 1.0], [0.25, 0.75], 2.0), [x, y + side]);
    }

    #[test]
    fn it_fits_the_screen() {
        let ([w, h], [sw, sh]) = (size(), screen());
        assert!(w <= sw && h <= sh);
    }
}
