//! The Handbook's header, tabs and footer, what its pages share, and the Database's list and page.

use super::art::{Figure, Picture, title_height, title_width};
use super::*;
use crate::glass::{BOOK_MARK, DB_HERO, DB_PIN, DB_PIN_TIP, DbIcon};
use crate::vigrid::db_handbook::Badge;
use crate::vigrid::db_page_view::ActKind;

pub const WIDTH: f32 = 980.0;
pub const HEIGHT: f32 = 700.0;

/// The tabs' capsule: its top and height. A tab in it: its words' size, its icon with the gap after it, and the room at
/// each side of them.
const TABS_ROW: [i32; 2] = [56, 36];
const TAB_WORDS: i32 = 13;
const TAB_ICON: i32 = 22;
const TAB_PAD: i32 = 14;
/// Everything between the tabs and the footer.
pub const BODY: [i32; 4] = [16, 104, 948, 542];
pub const FOOTER_Y: i32 = BODY[1] + BODY[3] + 8;
const CLOSE: [i32; 4] = [WIDTH as i32 - 16 - 96, FOOTER_Y + 7, 96, 28];
pub const LEFT: [i32; 4] = [BODY[0], BODY[1], 264, BODY[3]];
pub const RIGHT: [i32; 4] = [LEFT[0] + LEFT[2] + 16, BODY[1], BODY[2] - LEFT[2] - 16, BODY[3]];
const DIVIDER_X: i32 = LEFT[0] + LEFT[2] + 8;
const PAD: i32 = 10;
const SEARCH: [i32; 4] = [LEFT[0] + PAD, LEFT[1] + PAD, LEFT[2] - 2 * PAD, 28];
/// The header's search over everything, and its help, left of the window's own buttons.
const HELP: [i32; 4] = [WIDTH as i32 - 94, 16, 22, 22];
const FIND_BOX: [i32; 4] = [HELP[0] - 232, 13, 222, 28];
pub const CHIPS_Y: i32 = SEARCH[1] + SEARCH[3] + 8;
/// The monsters' row of levels, with the gap under it; and the mark on a level to be replaced.
const LEVELS_H: i32 = 32;
const SELECTED: u32 = 0x2C6A9C;
pub const LEFT_ROOM: i32 = SEARCH[2];
pub const LIST_ROW: i32 = 42;
pub const LIST_BOTTOM: i32 = LEFT[1] + LEFT[3] - 6;
/// Where the wheel is over the page, not the list.
pub const SPLIT: f32 = DIVIDER_X as f32;
/// The window's name, on its gold ribbon.
const RIBBON_RGB: u32 = 0xFFF6DC;
/// A small picture's side in the list and in the page's rows.
const THUMB: i32 = 30;
const ROW_THUMB: i32 = 28;
/// The big picture's side inside its box, and the side of a place's map.
const HERO: i32 = 68;
const MAP: i32 = 144;

pub const X: i32 = RIGHT[0] + 12;
pub const W: i32 = RIGHT[2] - 24;
const BAR: i32 = 8;
/// The page's rows' width, beside its scroll bar.
pub const PAGE_W: i32 = W - BAR - 4;
const CRUMBS_Y: i32 = RIGHT[1] + 14;
const HERO_Y: i32 = RIGHT[1] + 42;
pub const PAGE_TOP: i32 = HERO_Y + DB_HERO as i32 + 8;
pub const PAGE_H: i32 = RIGHT[1] + RIGHT[3] - 6 - PAGE_TOP;

const STAT_ICONS: [DbIcon; 6] = [DbIcon::Star, DbIcon::Heart, DbIcon::Spark, DbIcon::Gem, DbIcon::Shield, DbIcon::MagicShield];

pub fn number([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

/// The cell at the end of an NPC's line in the list: "airplane 100,69".
fn place_of(sub: &str) -> Option<(&str, [u16; 2])> {
    let (map, cell) = sub.trim().rsplit_once(' ')?;
    Some((map, cell_of(cell)?))
}

fn cell_of(text: &str) -> Option<[u16; 2]> {
    let (x, y) = text.split_once(',')?;
    Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
}

/// What a kind of page is headed by, and the tab that lists it.
fn heading(kind: &str) -> &'static str {
    match kind {
        "item" => "Items",
        "mob" => "Monsters",
        "npc" => "NPCs",
        _ => "Maps",
    }
}

impl Window {
    pub(super) fn glass_parts(&self, p: &mut Parts<Hit>, now: u64) {
        if self.client.support() == Support::No {
            p.text(BODY[0] + 8, BODY[1] + 20, "This server has no Handbook yet.", TEXT);
            return;
        }
        self.header(p);
        self.tabs(p);
        if self.on_atlas() {
            // Nothing under the drawer lights up.
            let (pointer, [dx, dy]) = (p.pointer, atlas::DRAWER);
            if self.drawer && inside([LEFT[0] + dx, LEFT[1] + dy, LEFT[2], LEFT[3]], pointer) {
                p.pointer = [-1.0; 2];
            }
            self.atlas_page(p, now);
            p.pointer = pointer;
            if self.drawer {
                self.drawer(p, atlas::DRAWER);
            }
            return;
        }
        if self.on_bestiary() {
            p.plate(LEFT, |glass| &glass.book.cards[0]);
            self.glass_list(p);
            self.bestiary_page(p, now);
            self.foot(p);
            return;
        }
        if self.section != Section::Home || self.finding {
            self.foot(p);
        }
        if self.finding {
            p.plate(BODY, |glass| &glass.book.cards[0]);
            self.sheet(p, now);
            return;
        }
        match self.section {
            Section::Home => return self.home(p, now),
            Section::Leveling => return self.leveling_page(p, now),
            Section::Farming => return self.farming_page(p, now),
            _ => {}
        }
        for pane in [LEFT, RIGHT] {
            p.plate(pane, |glass| &glass.book.cards[0]);
        }
        let [top, bottom] = [LEFT[1], LEFT[1] + LEFT[3]];
        p.piece([DIVIDER_X, top + 6, 1, bottom - top - 12], |glass| &glass.tech.line_slate);
        for y in [top, bottom - 7] {
            p.piece([DIVIDER_X - 3, y, 7, 7], |glass| &glass.db.diamond);
        }
        if self.section.is_database() {
            self.glass_list(p);
            self.glass_page(p, now);
        } else {
            self.choice_list(p);
            self.sheet(p, now);
        }
    }

    /// The search over everything and the help, in the window's header.
    fn header(&self, p: &mut Parts<Hit>) {
        let [x, y, w, _] = FIND_BOX;
        p.plate(FIND_BOX, |glass| &glass.book.capsule);
        if (self.finding && self.typing) || p.hovered(FIND_BOX) {
            p.plate(FIND_BOX, |glass| &glass.book.pills[0]);
        }
        p.glass_search_icon([x + 10, y + 7, 14, 14]);
        let words = [if self.finding { self.client.found_text() } else { "" }, "Search Vigrid..."];
        let at = [x + 31, y + 8];
        if self.finding {
            self.search_text(p, at, w - 60, words);
        } else {
            p.text(at[0], at[1], words[1], HINT);
        }
        p.hit(FIND_BOX, Hit::FindBox, (!self.finding).then(|| "Items, monsters, maps, NPCs, guides, or a level such as Lv 80".into()));
        let end = if self.finding { [x + w - 24, y + 5, 18, 18] } else { [x + 8, y + 5, 18, 18] };
        if self.finding {
            p.centred(end, "x", if p.hovered(end) { WHITE } else { HINT }, true);
        }
        p.hit(end, Hit::Find, self.finding.then(|| "Close the search".into()));
        if self.client.handbook() != Support::No {
            p.glass_button(HELP, false, false, p.hovered(HELP), true);
            p.centred(HELP, "?", WHITE, true);
            p.hit(HELP, Hit::Help, Some("Getting started".into()));
        }
    }

    /// The tabs in their capsule, in the middle: each as wide as its words.
    fn tabs(&self, p: &mut Parts<Hit>) {
        let tabs: Vec<(Section, String)> = self.menu().into_iter().map(|section| (section, format!("{section:?}").to_uppercase())).collect();
        let [y, h] = TABS_ROW;
        let widths: Vec<i32> = tabs.iter().map(|(_, label)| title_width(p.font, label, TAB_WORDS) + TAB_ICON + 2 * TAB_PAD).collect();
        let whole: i32 = widths.iter().sum::<i32>() + 8;
        let mut x = BODY[0] + (BODY[2] - whole) / 2;
        p.plate([x, y, whole, h], |glass| &glass.book.capsule);
        x += 4;
        for ((section, label), w) in tabs.into_iter().zip(widths) {
            let rect = [x, y + 4, w, h - 8];
            let selected = section == self.section && !self.finding;
            let hovered = p.hovered(rect);
            if selected {
                p.glow(rect);
                p.plate(rect, |glass| &glass.book.pills[1]);
                p.piece([x + w / 2 - 7, y + h - 7, 14, 14], |glass| &glass.book.spark);
            } else if hovered {
                p.plate(rect, |glass| &glass.book.pills[0]);
            }
            p.hit(rect, Hit::Menu(section), None);
            let icon = match section {
                Section::Home => DbIcon::Home,
                Section::Leveling => DbIcon::Chart,
                Section::Farming => DbIcon::Pick,
                Section::Monsters => DbIcon::Monster,
                Section::Items => DbIcon::Flask,
                Section::Maps => DbIcon::Compass,
                Section::Guides => DbIcon::Book,
            };
            p.db_icon([x + TAB_PAD, y + (h - 16) / 2, 16, 16], icon);
            let rgb = if selected || hovered { WHITE } else { TEXT };
            self.words(p, [x + TAB_PAD + TAB_ICON, y + (h - title_height(TAB_WORDS)) / 2], w, TAB_WORDS, rgb, &label);
            x += w;
        }
    }

    /// The line at the bottom: a tip for the page, and the way out.
    fn foot(&self, p: &mut Parts<Hit>) {
        p.piece([BODY[0], FOOTER_Y, BODY[2], 1], |glass| &glass.tech.rule_line);
        let x = BODY[0] + 4;
        p.db_icon([x, FOOTER_Y + 13, 16, 16], DbIcon::Info);
        let tip = format!("Tip: {}", self.foot_tip());
        let shown = p.fit(&tip, CLOSE[0] - x - 44);
        p.text(x + 24, FOOTER_Y + 14, &shown, TEXT);
        if shown != tip {
            p.parts.push(Part { rect: [x, FOOTER_Y + 8, CLOSE[0] - x - 8, 26], look: None, hit: None, tip: Some(tip) });
        }
        if self.section == Section::Guides && !self.finding {
            let rect = [CLOSE[0] - 128, CLOSE[1], 118, CLOSE[3]];
            labelled(p, rect, "Build Guide", DbIcon::Scroll, [false, true]);
            p.hit(rect, Hit::Quick(home::BUILD_GUIDE), Some("Opens vigrid.my in your browser".into()));
        }
        self.close_foot(p);
    }

    pub(super) fn close_foot(&self, p: &mut Parts<Hit>) {
        p.glass_button(CLOSE, false, false, p.hovered(CLOSE), true);
        p.centred(CLOSE, "CLOSE", WHITE, true);
        p.hit(CLOSE, Hit::Close, None);
    }

    fn foot_tip(&self) -> String {
        let tip = match self.section {
            _ if self.finding => "Type a level such as Lv 80 to find the maps for it.",
            Section::Leveling => {
                let live = self.open_level().is_some_and(|map| map.reading.kill_live);
                let band = self.leveling().and_then(|(bands, _)| bands.get(handbook::band_of(bands, self.client.level())));
                match band.filter(|band| live && !band.note.is_empty()) {
                    Some(band) => return band.note.clone(),
                    None => "Kill a monster here by yourself to replace the estimate with your real record.",
                }
            }
            Section::Farming if self.on_zeny() => "Zeny / kill = what the monster gives you itself, plus its loot sold to an NPC. For a kill you make alone.",
            Section::Farming => "Drop rates reflect your live character and server multipliers.",
            Section::Monsters => "Type a name or set the levels at the left. Press Warp to go there.",
            Section::Guides => "Press ? at the top any time for Getting Started.",
            _ => "Every underlined name is a link. Press an entry's # to copy its id.",
        };
        tip.into()
    }

    /// The window's name in its header.
    pub(super) fn header_title(&self) -> Picture {
        Picture::Title(self.header_font.clone(), super::TITLE.into(), RIBBON_RGB)
    }

    /// A map's overview, with a compass for one without.
    pub(super) fn map_picture(&self, p: &mut Parts<Hit>, corner: [i32; 2], side: i32, map: &str) {
        self.picture(p, corner, side, Some(Picture::Map(crate::navigation::map_key(map))), Some(DbIcon::Compass), "");
    }

    /// Words `size` px tall, cut to `room`, in a box with its top left at `[x, y]`; their width.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn words(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2], room: i32, size: i32, rgb: u32, text: &str) -> i32 {
        let shown = fit_px(text, room, &|piece| title_width(p.font, piece, size));
        if shown.is_empty() {
            return 0;
        }
        let w = title_width(p.font, &shown, size);
        let h = title_height(size);
        // The theme's name for the gold is a dark colour; a picture has the colour itself.
        let own = if rgb == SECTION_TITLE {
            SECTION_RGB
        } else if rgb == TEXT {
            0xE4EDFA
        } else {
            rgb
        };
        let picture = Picture::Title(p.font.name().to_owned(), shown.clone(), own);
        match self.gallery.ready(&picture, size) {
            Some(true) => p.image([x, y, w, h], picture.key(size)),
            Some(false) => _ = p.bold(x, y + (h - SMALL_H) / 2, &shown, rgb),
            None => {}
        }
        w
    }

    /// A picture in its dark box, or what stands for it: `mark`, or the name's first letter.
    pub(super) fn picture(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2], side: i32, picture: Option<Picture>, mark: Option<DbIcon>, name: &str) {
        let ready = picture.as_ref().map(|picture| self.gallery.ready(picture, side));
        match (picture, ready) {
            (Some(picture), Some(Some(true))) => p.image([x, y, side, side], picture.key(side)),
            // On its way: nothing for the moment, not a letter that flashes by.
            (_, Some(None)) => {}
            _ => match mark {
                Some(mark) => {
                    let size = if mark == DbIcon::Portal { side * 9 / 10 } else { side * 6 / 10 };
                    p.db_icon([x + (side - size) / 2, y + (side - size) / 2, size, size], mark);
                }
                None => {
                    let letter = first_letter(name);
                    p.bold(x + (side - p.bold_width(&letter)) / 2, y + (side - SMALL_H) / 2 + 1, &letter, SECTION_TITLE);
                }
            },
        }
    }

    /// A monster on its feet at the bottom of its box, moving.
    pub(super) fn standing(&self, p: &mut Parts<Hit>, at: [i32; 2], side: i32, id: Option<u16>, name: &str, now: u64) {
        let picture = id.map(|id| Picture::Pose(id, self.gallery.step(id, side, now)));
        self.picture(p, at, side, picture, None, name);
    }

    /// The picture for an entry of `kind`, and the mark to show where the client has none.
    fn look_of(&self, kind: &str, id: &str, name: &str, place: Option<(&str, [u16; 2])>) -> (Option<Picture>, Option<DbIcon>) {
        let number = db_model::atoi(id).max(0) as u32;
        match kind {
            "mob" => (u16::try_from(number).ok().map(Picture::Mob), None),
            "map" => (Some(Picture::Map(crate::navigation::map_key(id))), Some(DbIcon::Compass)),
            "npc" => match self.gallery.figure(id, name, place.map_or("", |(map, _)| map), place.map(|(_, cell)| cell)) {
                Figure::Npc(job) => (Some(Picture::Npc(job)), Some(DbIcon::Person)),
                Figure::Mob(job) => (Some(Picture::Mob(job)), Some(DbIcon::Person)),
                Figure::Warp => (None, Some(DbIcon::Portal)),
                Figure::Unknown => (None, Some(DbIcon::Person)),
            },
            _ => (None, None),
        }
    }

    /// How many of the NPCs listed the client has a look for, and how many are listed: for the test driver.
    pub(super) fn figures(&self) -> [usize; 2] {
        let rows = &self.client.tab_state(3).rows;
        let known = |row: &&db_model::Row| !matches!(self.look_of("npc", &row.id, &row.name, place_of(&row.sub)), (None, Some(DbIcon::Person)));
        [rows.iter().filter(known).count(), rows.len()]
    }

    fn picks_levels(&self) -> bool {
        self.section == Section::Monsters && self.client.picks_levels()
    }

    /// Where the list's filters start: under the levels, where there are some to pick.
    pub(super) fn chips_y(&self) -> i32 {
        CHIPS_Y + if self.picks_levels() { LEVELS_H } else { 0 }
    }

    /// The monsters' levels: from, to, and the two ways back to a whole list.
    fn level_row(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2]) {
        const BOX: i32 = 42;
        let mut at = x + p.text(x + 2, y + 6, "Lv", HINT) + 8;
        for (end, (text, none)) in self.client.levels().iter().zip(["min", "max"]).enumerate() {
            let rect = [at, y, BOX, 24];
            let typing = self.typing && self.boxed == end + 1;
            p.glass_input(rect, typing || p.hovered(rect));
            // What the next key replaces.
            if typing && self.fresh && !text.is_empty() {
                p.fill(at + 7, y + 4, p.width(text) + 4, 16, SELECTED);
            }
            self.box_text(p, [at + 9, y + 6], BOX - 14, [text, none], typing);
            p.hit(rect, Hit::Level(end), Some(["The lowest level listed", "The highest level listed"][end].into()));
            at += BOX;
            if end == 0 {
                p.centred([at, y, 14, 24], "-", HINT, false);
                at += 14;
            }
        }
        at += 8;
        let whole = !self.client.near() && self.client.levels().iter().all(String::is_empty);
        for (n, (words, on)) in [("Near me", self.client.near()), ("All Lv", whole)].into_iter().enumerate() {
            let rect = [at, y + 2, p.width(words) + db_layout::CHIP_PAD_X, db_layout::CHIP_H];
            p.glass_button(rect, on, false, !on && p.hovered(rect), true);
            p.text(rect[0] + db_layout::CHIP_PAD_X / 2, rect[1] + 4, words, if on { WHITE } else { TEXT });
            if !on {
                p.hit(rect, Hit::Near(n), None);
            }
            at += rect[2] + 4;
        }
    }

    pub(super) fn glass_list(&self, p: &mut Parts<Hit>) {
        let tab = self.client.tab();
        let def = &TABS[tab];
        let st = self.client.tab_state(tab);
        let [x, y, w, h] = SEARCH;
        p.glass_input(SEARCH, self.typing && self.boxed == 0 || p.hovered(SEARCH));
        p.glass_search_icon([x + 8, y + 7, 14, 14]);
        self.search_text(p, [x + 28, y + (h - SMALL_H) / 2 + 1], w - 38, [&st.text, def.placeholder]);
        p.hit(SEARCH, Hit::Search, None);

        if self.picks_levels() {
            self.level_row(p, [x, CHIPS_Y]);
        }
        let chips_y = self.chips_y();
        let (chips, list_y) = self.chips(p.font);
        for (i, (place, filter)) in chips.chips.iter().zip(self.section.chips()).enumerate() {
            let rect = [x + place.x, chips_y + place.y, place.w, db_layout::CHIP_H];
            let on = filter.0 == tab && filter.1 == st.filter;
            p.glass_button(rect, on, false, !on && p.hovered(rect), true);
            p.text(rect[0] + db_layout::CHIP_PAD_X / 2, rect[1] + 4, filter.2, if on { WHITE } else { TEXT });
            if !on {
                p.hit(rect, Hit::Chip(i), None);
            }
        }

        let (view, _) = self.list_view(p.font);
        let open = self.client.nav().current();
        let any_open = !self.client.nav().crumbs().is_empty();
        let row_w = w - if view.max_top > 0 { BAR + 4 } else { 0 };
        for (shown, i) in (view.top..view.top + view.rows).enumerate() {
            let row = &st.rows[i as usize];
            let card = [x, list_y + shown as i32 * LIST_ROW, row_w, LIST_ROW - 4];
            let selected = any_open && open.0 == def.page_kind && open.1 == row.id;
            if selected {
                p.glow(card);
                p.glass_button(card, true, false, false, true);
                p.piece([x + row_w - 16, card[1] + 15, 8, 8], |glass| &glass.tech.dot_cyan);
            } else {
                p.glass_card(card, false);
                if p.hovered(card) {
                    p.glass_button(card, false, false, true, true);
                }
            }
            p.plate([x + 3, card[1] + 3, THUMB + 2, THUMB + 2], |glass| &glass.db.well);
            let corner = [x + 4, card[1] + 4];
            if def.icons {
                p.icon(corner[0] + 3, corner[1] + 3, 24, db_model::atoi(&row.id).max(0) as u32);
            } else {
                let (picture, mark) = self.look_of(def.page_kind, &row.id, &row.name, place_of(&row.sub));
                self.picture(p, corner, THUMB, picture, mark, &row.name);
            }
            let text_x = x + THUMB + 13;
            let room = x + row_w - if selected { 20 } else { 6 } - text_x;
            let whole = if def.page_kind == "map" { self.map_name(&row.id) } else { row.name.clone() };
            let name = fit_px(&whole, room, &|piece| p.font.bold_width(piece).ceil() as i32);
            // A map's file under its name for players; else what the server says of the entry.
            let sub = match row.sub.as_str() {
                sub if def.page_kind == "map" && whole != row.id => [&row.id, sub].join(if sub.is_empty() { "" } else { " · " }),
                sub if sub == row.name => String::new(),
                sub => sub.to_owned(),
            };
            p.bold(text_x, card[1] + if sub.is_empty() { 13 } else { 5 }, &name, if selected { WHITE } else { TEXT });
            let sub = p.fit(&sub, room);
            p.text(text_x, card[1] + 20, &sub, if selected { TEXT } else { HINT });
            p.hit(card, Hit::Row(i as usize), (name != whole).then_some(whole));
        }
        bar(p, [x + w - 3, list_y, LIST_BOTTOM - list_y - 4], [view.top as usize, view.rows as usize, st.rows.len()]);
        if view.footer {
            self.list_footer(p, [x, list_y + view.rows * LIST_ROW + 4], w);
        }
    }

    fn glass_page(&self, p: &mut Parts<Hit>, now: u64) {
        let client = &self.client;
        let page = client.page();
        if client.nav().crumbs().is_empty() {
            let middle = RIGHT[0] + RIGHT[2] / 2;
            p.glass_db_empty([middle - 24, 228, 48, 48]);
            let lead = "Pick an entry on the left.";
            p.bold(middle - p.bold_width(lead) / 2, 290, lead, WHITE);
            let sub = "Every underlined name is a link: click it to open that entry.";
            p.text(middle - p.width(sub) / 2, 310, sub, HINT);
            return;
        }
        self.glass_crumbs(p);
        if let Some(page) = page.filter(|page| page.kind != "none") {
            self.glass_head(p, page);
            self.glass_rows(p, now);
            return;
        }
        self.page_note(p, [X, HERO_Y + 8], W);
    }

    /// Where the entry was reached from, or the list it's in; and the way back.
    fn glass_crumbs(&self, p: &mut Parts<Hit>) {
        let client = &self.client;
        let deep = client.nav().crumbs().len() > 1;
        let back = deep || self.origin.is_some();
        let button = [X + W - 68, CRUMBS_Y - 6, 68, 24];
        p.glass_button(button, false, false, back && p.hovered(button), back);
        p.db_icon([button[0] + 8, button[1] + 4, 16, 16], DbIcon::Back);
        p.text(button[0] + 28, button[1] + 6, "back", if back { TEXT } else { DIMMED });
        if back {
            p.hit(button, Hit::Back, None);
        }
        let mut x = X;
        if !deep {
            let from = match self.origin {
                Some(Origin { finding: true, .. }) => "Search".to_owned(),
                Some(origin) => format!("{:?}", origin.section),
                None => heading(&client.nav().current().0).to_owned(),
            };
            x += p.text(x, CRUMBS_Y, &from, HINT) + CRUMB_GAP;
            x += p.text(x, CRUMBS_Y, SEPARATOR, HINT) + CRUMB_GAP;
        }
        self.crumb_row(p, [x, CRUMBS_Y], button[0] - 12 - x, WHITE);
    }

    fn glass_head(&self, p: &mut Parts<Hit>, page: &db_model::Page) {
        let h = &page.head;
        let map = page.kind == "map";
        let (id, name) = (field(h, 0), field(h, if map { 0 } else { 1 }));
        let side = DB_HERO as i32;
        p.piece([X, HERO_Y, side, side], |glass| &glass.db.hero);
        let inset = (side - HERO) / 2;
        let corner = [X + inset, HERO_Y + inset];
        if page.kind == "item" {
            let item = db_model::atoi(id).max(0) as u32;
            let picture = Picture::Papered(item);
            match self.gallery.ready(&picture, HERO) {
                Some(true) => p.image([corner[0], corner[1], HERO, HERO], picture.key(HERO)),
                Some(false) => p.icon(corner[0] + 10, corner[1] + 10, 48, item),
                None => {}
            }
        } else {
            let place = cell_of(&format!("{},{}", field(h, 3), field(h, 4))).filter(|_| field(h, 5) == "1").map(|cell| (field(h, 2), cell));
            let (picture, mark) = self.look_of(&page.kind, id, name, place);
            self.picture(p, corner, HERO, picture, mark, name);
        }

        let (title, badges) = self.head_words(page);
        let x = X + side + 14;
        let chip = if map { String::new() } else { format!("#{id}") };
        let chip_w = if map { 0 } else { p.width(&chip) + 34 };
        let title = if map { self.map_name(id) } else { title };
        let w = self.words(p, [x, HERO_Y + 14], X + W - x - chip_w - 10, 18, WHITE, &title);
        if !map {
            let rect = [x + w + 10, HERO_Y + 16, chip_w, 22];
            p.glass_button(rect, false, false, p.hovered(rect), true);
            p.text(rect[0] + 8, rect[1] + 5, &chip, HINT);
            p.piece([rect[0] + chip_w - 21, rect[1] + 4, 14, 14], |glass| &glass.item_card.copy);
            p.hit(rect, Hit::CopyId, Some("Copy the id".into()));
        }
        let mut x = x;
        for (text, rgb) in badges.iter().take(6) {
            let color = match *rgb {
                BLUE => SKY,
                HELL | DANGER => RED,
                ORANGE => AMBER,
                OK => GREEN,
                RACE => AMBER,
                ELEMENT => VIOLET,
                ACCENT => AMBER,
                _ => STEEL,
            };
            let w = p.width(text) + 16;
            p.pill([x, HERO_Y + 46, w, 20], color);
            p.text(x + 8, HERO_Y + 50, text, number(color));
            x += w + 6;
        }
    }

    fn glass_rows(&self, p: &mut Parts<Hit>, now: u64) {
        let rows = &self.rows;
        let top = self.client.page_top().min(rows.len().saturating_sub(1));
        let fit = db_page_view::rows_fit(rows, top, PAGE_H);
        let boxed = boxed_rows(rows);
        let mut y = PAGE_TOP;
        for i in top..top + fit {
            let row = &rows[i];
            let h = db_page_view::row_height(row);
            if boxed[i] {
                description_box(p, row, [X, y, PAGE_W, h]);
            }
            match row.kind {
                RowKind::Title => heading_row(p, [X, y, PAGE_W], &row.text),
                RowKind::Stats => {
                    let cell_w = (PAGE_W - 2 * STATS_GAP) / 3;
                    for (n, (label, value)) in row.stats.iter().enumerate().take(6) {
                        let x = X + (n as i32 % 3) * (cell_w + STATS_GAP);
                        let y = y + (n as i32 / 3) * (STATS_CELL + STATS_GAP);
                        p.glass_card([x, y, cell_w, STATS_CELL], false);
                        p.plate([x + 5, y + 5, 28, 28], |glass| &glass.db.well);
                        p.db_icon([x + 9, y + 9, 20, 20], STAT_ICONS[n]);
                        let value = fit_px(value, cell_w - 46, &|piece| p.font.bold_width(piece).ceil() as i32);
                        p.bold(x + 40, y + 5, &value, WHITE);
                        p.text(x + 40, y + 20, label, HINT);
                    }
                }
                RowKind::Location => self.location(p, i, row, y, now),
                RowKind::Entry => self.glass_entry(p, i, row, y, now),
                _ => plain_row(p, row, [X, y]),
            }
            y += h;
        }
        let max = db_page_view::scroll_max(rows, PAGE_H);
        bar(p, [X + W - 3, PAGE_TOP, PAGE_H - 4], [top, fit, fit + max]);
    }

    /// The buttons of a row, right to left from `right`; where they start.
    fn acts(&self, p: &mut Parts<Hit>, i: usize, row: &ViewRow, mut right: i32, y: i32) -> i32 {
        for (n, act) in row.acts.iter().enumerate().take(2).rev() {
            let busy = self.client.act_busy(&act.key);
            let label = if busy { busy_label(act.kind) } else { &act.label };
            let w = p.width(&act.label).max(p.width(busy_label(act.kind))) + 36;
            right -= w;
            let on = act.enabled && !busy;
            let icon = if act.kind == ActKind::Hunt { DbIcon::Sword } else { DbIcon::Compass };
            labelled(p, [right, y, w, 24], label, icon, [true, on]);
            if on || !act.tooltip.is_empty() {
                p.parts.push(Part { rect: [right, y, w, 24], look: None, hit: on.then_some(Hit::Act(i, n)), tip: tip_of(act) });
            }
            right -= 6;
        }
        right
    }

    fn glass_entry(&self, p: &mut Parts<Hit>, i: usize, row: &ViewRow, y: i32, now: u64) {
        let card = [X, y, PAGE_W, db_page_view::row_height(row) - 4];
        p.glass_card(card, false);
        p.plate([X + 3, y + 3, ROW_THUMB + 2, ROW_THUMB + 2], |glass| &glass.db.well);
        if row.icon > 0 {
            p.icon(X + 6, y + 6, 24, row.icon);
        } else {
            let place = cell_of(&row.place_info).map(|cell| (row.place.name.as_str(), cell)).or_else(|| Some((self.open_map()?, cell_of(&row.info)?)));
            let (picture, mark) = self.look_of(&row.link.kind, &row.link.id, &row.text, place);
            self.picture(p, [X + 4, y + 4], ROW_THUMB, picture, mark, &row.text);
        }
        let mut right = self.acts(p, i, row, X + PAGE_W - 6, y + 6);
        if row.best {
            p.piece([right - 11, y + 13, 10, 10], |glass| &glass.db.dot);
            right -= 16;
        }
        if !row.right.is_empty() {
            let w = p.width(&row.right);
            p.text(right - w, y + 12, &row.right, SECTION_TITLE);
            right -= w + 8;
        }
        let x = X + ROW_THUMB + 13;
        let room = (right - x).max(24);
        // A rate beside the name when the line under it is taken.
        let beside = if row.two_lines() { row.info.as_str() } else { "" };
        let beside_w = if beside.is_empty() { 0 } else { p.width(beside) + 8 };
        let w = p.link(x, y + 3, &row.text, (room - beside_w).max(room.min(90)), Hit::Link(i));
        let beside = p.fit(beside, room - w - 8);
        p.text(x + w + 8, y + 3, &beside, HINT);
        let line = y + 20;
        if let Some(note) = row.acts.iter().map(|act| self.client.act_note(&act.key, now)).find(|note| !note.text.is_empty()) {
            let text = p.fit(&note.text, room);
            p.text(x, line, &text, if note.ok { OK } else { DANGER });
        } else if !row.sub.is_empty() {
            let sub = p.fit(&row.sub, room);
            p.text(x, line, &sub, HINT);
        } else if !row.place.kind.is_empty() {
            let w = p.link(x, line, &row.place.name, CRUMB_LINK_W, Hit::Place(i));
            p.text(x + w + 5, line, &row.place_info, HINT);
        } else {
            let info = p.fit(&row.info, room);
            p.text(x, line, &info, HINT);
        }
    }

    /// The map whose page is open: its NPCs' rows give only their cells.
    fn open_map(&self) -> Option<&str> {
        self.client.page().filter(|page| page.kind == "map").map(|page| field(&page.head, 0))
    }

    /// Where an NPC stands: its map with a pin, and the ways there.
    fn location(&self, p: &mut Parts<Hit>, i: usize, row: &ViewRow, y: i32, now: u64) {
        let card = [X, y, PAGE_W, db_page_view::LOCATION - 6];
        p.glass_card(card, false);
        let corner = [X + 8, y + 7];
        p.plate([corner[0] - 2, corner[1] - 2, MAP + 4, MAP + 4], |glass| &glass.db.well);
        let picture = Picture::Map(crate::navigation::map_key(&row.link.id));
        let ready = self.gallery.ready(&picture, MAP);
        self.picture(p, corner, MAP, Some(picture), Some(DbIcon::Compass), "");
        let cell = cell_of(&row.info);
        if let (Some(true), Some(cell), Some(size)) = (ready, cell, self.place.size) {
            p.piece(pin_box(corner, cell, size), |glass| &glass.db.pin);
        }
        let x = corner[0] + MAP + 18;
        let room = X + PAGE_W - 10 - x;
        p.link(x, y + 16, &row.text, room, Hit::Link(i));
        p.bold(x, y + 38, &row.info.replace(',', ", "), WHITE);
        let name = p.fit(&self.place.name, room);
        p.text(x, y + 57, &name, HINT);
        let buttons = y + 84;
        let mut left = x;
        if let Some(act) = row.acts.first() {
            let busy = self.client.act_busy(&act.key);
            let label = if busy { busy_label(act.kind) } else { &act.label };
            let rect = [left, buttons, p.width(&act.label).max(p.width(busy_label(act.kind))) + 44, 28];
            let on = act.enabled && !busy;
            labelled(p, rect, label, DbIcon::Pin, [true, on]);
            p.parts.push(Part { rect, look: None, hit: on.then_some(Hit::Act(i, 0)), tip: tip_of(act) });
            left += rect[2] + 10;
        }
        let rect = [left, buttons, p.width("Navigate") + 44, 28];
        labelled(p, rect, "Navigate", DbIcon::Compass, [false, self.place.known]);
        let tip = if self.place.known { "Show the way there" } else { "The navigation doesn't know this map" };
        p.parts.push(Part { rect, look: None, hit: self.place.known.then_some(Hit::Navigate), tip: Some(tip.into()) });
        if let Some(note) = row.acts.iter().map(|act| self.client.act_note(&act.key, now)).find(|note| !note.text.is_empty()) {
            let text = p.fit(&note.text, room);
            p.text(x, buttons + 38, &text, if note.ok { OK } else { DANGER });
        }
    }
}

/// The pin's box for a cell of a map drawn `MAP` px wide at `corner`.
fn pin_box(corner: [i32; 2], cell: [u16; 2], size: [u32; 2]) -> [i32; 4] {
    let at = crate::minimap::share(cell.map(i32::from), size);
    let along = |axis: usize| corner[axis] + (at[axis] * MAP as f32 - DB_PIN_TIP[axis]).round() as i32;
    [along(0), along(1), DB_PIN[0] as i32, DB_PIN[1] as i32]
}

/// A section's heading at `[x, y, width]`, between two gold lines.
pub fn heading_row(p: &mut Parts<Hit>, [left, y, width]: [i32; 3], text: &str) {
    let label = text.to_uppercase();
    let w = p.bold_width(&label);
    let x = left + (width - w) / 2;
    p.bold(x, y + 8, &label, SECTION_TITLE);
    let line = (width - w) / 2 - 24;
    p.piece([left, y + 14, line, 1], |glass| &glass.db.rules[0]);
    p.piece([x + w + 24, y + 14, line, 1], |glass| &glass.db.rules[1]);
    for x in [x - 18, x + w + 11] {
        p.piece([x, y + 11, 7, 7], |glass| &glass.db.diamond);
    }
}

pub fn badge_rgb(badge: Badge) -> [u8; 3] {
    match badge {
        Badge::Easy => GREEN,
        Badge::Good => SKY,
        Badge::Hard => AMBER,
        Badge::Deadly => RED,
    }
}

/// A small box around words of a colour, 20 px high; its width.
pub fn pill(p: &mut Parts<Hit>, [x, y]: [i32; 2], text: &str, rgb: [u8; 3]) -> i32 {
    let w = p.width(text) + 16;
    p.pill([x, y, w, 20], rgb);
    p.text(x + 8, y + 4, text, number(rgb));
    w
}

pub fn badge_width(p: &Parts<Hit>, badge: Badge) -> i32 {
    p.width(badge.label()) + 16
}

/// A map's badge; its width.
pub fn badge(p: &mut Parts<Hit>, corner: [i32; 2], badge: Badge) -> i32 {
    let w = pill(p, corner, badge.label(), badge_rgb(badge));
    let tip = "By your damage and gear once the server has seen you fight, before that by level";
    p.parts.push(Part { rect: [corner[0], corner[1], w, 20], look: None, hit: None, tip: Some(tip.into()) });
    w
}

/// The winged sword before a panel's heading.
pub fn emblem(p: &mut Parts<Hit>, [x, y]: [i32; 2]) {
    p.piece([x, y, BOOK_MARK[0] as i32, BOOK_MARK[1] as i32], |glass| &glass.book.mark);
}

/// A heading at `[x, y, width]` with a gold line after it.
pub fn heading_line(p: &mut Parts<Hit>, [x, y, w]: [i32; 3], text: &str) {
    let at = x + p.bold(x, y + 5, text, SECTION_TITLE) + 10;
    p.piece([at, y + 11, (x + w - at).max(0), 1], |glass| &glass.book.rule);
}

/// A choice of a few words in a capsule, its right end at `[x, y]`; `hit` tells which.
pub fn segments(p: &mut Parts<Hit>, [right, y]: [i32; 2], words: &[&str], on: usize, hit: fn(usize) -> Hit) {
    let widths: Vec<i32> = words.iter().map(|word| p.bold_width(word) + 22).collect();
    let whole = widths.iter().sum::<i32>() + 6;
    p.plate([right - whole, y, whole, 28], |glass| &glass.book.capsule);
    let mut x = right - whole + 3;
    for (n, (word, w)) in words.iter().zip(widths).enumerate() {
        let rect = [x, y + 3, w, 22];
        if n == on {
            p.plate(rect, |glass| &glass.book.pills[1]);
        } else if p.hovered(rect) {
            p.plate(rect, |glass| &glass.book.pills[0]);
        }
        p.bold(x + 11, y + 8, word, if n == on || p.hovered(rect) { WHITE } else { HINT });
        p.hit(rect, hit(n), None);
        x += w;
    }
}

pub fn close_button() -> [i32; 4] {
    CLOSE
}

/// A button that leads somewhere: its label, then an arrow.
pub fn go_button(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, primary: bool) {
    let [x, y, w, h] = rect;
    p.glass_button(rect, primary, false, p.hovered(rect), true);
    let label_w = p.bold_width(label);
    let left = x + (w - label_w - 20) / 2;
    p.bold(left, y + (h - SMALL_H) / 2 + 1, label, WHITE);
    p.db_icon([left + label_w + 4, y + (h - 16) / 2, 16, 16], DbIcon::Forward);
}

/// Every button that warps: the wing, then its label.
pub fn warp_face(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, on: bool) {
    let [x, y, w, h] = rect;
    p.glass_button(rect, true, false, on && p.hovered(rect), on);
    let left = x + (w - 22 - p.bold_width(label)) / 2;
    p.db_icon([left, y + (h - 16) / 2, 16, 16], DbIcon::Wing);
    p.bold(left + 22, y + (h - SMALL_H) / 2 + 1, label, if on { WHITE } else { DIMMED });
}

/// A button with an icon before its label: `[blue, on]`.
pub fn labelled(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, icon: DbIcon, [primary, on]: [bool; 2]) {
    let [x, y, w, h] = rect;
    p.glass_button(rect, primary, false, on && p.hovered(rect), on);
    let left = x + (w - p.width(label) - 22) / 2;
    p.db_icon([left, y + (h - 16) / 2, 16, 16], icon);
    p.text(left + 22, y + (h - SMALL_H) / 2 + 1, label, if on { WHITE } else { DIMMED });
}

/// A thin blue scroll bar at `[x, y, height]`: `[top, shown, all]`.
pub fn bar(p: &mut Parts<Hit>, [x, y, h]: [i32; 3], [top, shown, all]: [usize; 3]) {
    if all <= shown || shown == 0 {
        return;
    }
    let thumb = (h * shown as i32 / all as i32).max(20).min(h);
    let at = (h - thumb) * top.min(all - shown) as i32 / (all - shown) as i32;
    p.piece([x, y, 3, h], |glass| &glass.tech.grid_line);
    p.piece([x, y + at, 3, thumb], |glass| &glass.tech.line_cyan);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_npcs_place_off_its_row() {
        assert_eq!(place_of("airplane 100,69"), Some(("airplane", [100, 69])));
        assert_eq!((place_of("airplane"), place_of("Opened from another NPC"), place_of("")), (None, None, None));
    }

    #[test]
    fn the_pin_stands_on_the_cell() {
        // The tip, in shares of the map: the middle, then the bottom left (cells count up from the bottom).
        let tip = |cell, size| {
            let [x, y, ..] = pin_box([0, 0], cell, size);
            [x + DB_PIN_TIP[0] as i32, y + DB_PIN_TIP[1] as i32]
        };
        assert_eq!(tip([100, 100], [200, 200]), [MAP / 2, MAP / 2]);
        assert_eq!(tip([0, 0], [200, 200]), [0, MAP]);
        // A wide map lies in the middle of its picture.
        assert_eq!(tip([0, 0], [200, 100]), [0, MAP * 3 / 4]);
    }

    #[test]
    fn the_page_ends_inside_its_pane() {
        assert!(PAGE_TOP + PAGE_H <= RIGHT[1] + RIGHT[3] && LIST_BOTTOM <= LEFT[1] + LEFT[3]);
        assert!(RIGHT[0] + RIGHT[2] <= WIDTH as i32 - 16 && LEFT[1] + LEFT[3] < HEIGHT as i32);
        // The classic canvas shows it whole.
        const { assert!(WIDTH <= 1024.0 && HEIGHT <= 768.0) };
        assert!(TABS_ROW[0] as f32 > crate::glass::BOOK_HEADER_H && TABS_ROW[0] + TABS_ROW[1] < BODY[1]);
        assert!(CLOSE[1] + CLOSE[3] <= HEIGHT as i32 - 10);
        // A place and its heading fit without scrolling.
        const { assert!(db_page_view::LOCATION <= PAGE_H - 30) };
    }
}
