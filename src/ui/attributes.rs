//! The Equipment Attributes window (Ctrl+Q, or its button in the Equipment window): all the worn gear gives, added up
//! (`lua::gear`), in cards under eight tabs. It has the Glass look whatever the skin.

use rustnarok_client::lua::gear::{Line, Piece, Section, Totals, Worn};
use rustnarok_client::net::InventoryItem;
use rustnarok_client::text::Font;

use crate::glass::{self, CardIcon, GOLD_TEXT, HEAVY_TEXT, MUTED, SettingsArt, TEXT, shadowed};
use crate::window::{self, Chrome, Frame, ScrollBar, Thumb, TitleHit};
use crate::{Layer, contains, offset};

pub const SIZE: [f32; 2] = [640.0, 440.0];
pub const HOME: [f32; 2] = [190.0, 110.0];
const TITLE: &str = "EQUIPMENT ATTRIBUTES";
const TABS: [(&str, &[Section]); 8] = {
    use Section::*;
    [
        ("TOTAL", &[Stats, Ability, Battle, Size, Class, Element, Race, Skill, Granted, Special]),
        ("STATS", &[Stats]),
        ("ABILITY", &[Ability]),
        ("BATTLE", &[Battle, Size, Class]),
        ("ELEMENT", &[Element]),
        ("RACE", &[Race]),
        ("SKILL", &[Skill, Granted]),
        ("SPECIAL", &[Special]),
    ]
};
const TAB: [f32; 4] = [14.0, 46.0, 72.0, 24.0];
const TAB_PITCH: f32 = 77.0;
/// What scrolls: the cards' left edge and width in all, its top and height. It scrolls by steps of `STEP`.
const VIEW: [f32; 4] = [14.0, 80.0, 600.0, 340.0];
const STEP: f32 = 10.0;
const COLUMN: f32 = 292.0;
const COLUMN_X: [f32; 2] = [0.0, 308.0];
/// Inside a card: its heading's height with the space under it, a line's height, and the space at its bottom.
const HEAD: f32 = 36.0;
const STRIP: f32 = 28.0;
const ROW: f32 = 20.0;
const FOOT: f32 = 10.0;
const GAP: f32 = 10.0;
const PAD: f32 = 10.0;
/// A stat's cell in the base stats' card: two across.
const CELL_GAP: f32 = 6.0;
/// A step of the wheel, in `STEP`s.
const NOTCH: i32 = 4;
/// The first lines of the stats: the six every character has, shown even when gear gives none.
const BASE: [&str; 6] = ["STR", "AGI", "VIT", "INT", "DEX", "LUK"];
const VALUE: [u8; 3] = [0x7F, 0xD4, 0xFF];
/// Less damage taken.
const SAFER: [u8; 3] = [0x7C, 0xE8, 0x9A];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    Window,
}

pub struct Window {
    pub frame: Frame,
    tab: usize,
    first: usize,
    thumb: Thumb,
    /// What the lines were added up for; they are again when it changes.
    worn: Option<Worn>,
    lines: Vec<Line>,
    /// The data has no tables to add up from.
    missing: bool,
}

/// A card in the scrolled area: its corner and size, its section, and each line's place (a line's number, its corner
/// and its width).
#[derive(Debug, PartialEq)]
struct Card {
    section: Section,
    corner: [f32; 2],
    size: [f32; 2],
    lines: Vec<(usize, [f32; 2], f32)>,
}

/// The worn gear as the tables take it. A card counts only when it's an item: a forged weapon keeps its maker there.
pub fn pieces(items: &[InventoryItem], is_item: impl Fn(u32) -> bool) -> Vec<Piece> {
    let worn = items.iter().filter(|item| item.worn != 0);
    let piece = |item: &InventoryItem| Piece {
        id: item.id,
        worn: item.worn,
        refine: item.refine,
        grade: item.grade,
        cards: if crate::inventory::has_maker(item) { Vec::new() } else { item.cards.into_iter().filter(|&card| card != 0 && is_item(card)).collect() },
        options: item.options.iter().map(|option| (option.id, option.value)).collect(),
    };
    worn.map(piece).collect()
}

fn heading(section: Section) -> &'static str {
    match section {
        Section::Stats => "BASE STATS",
        Section::Ability => "COMBAT & VITALS",
        Section::Battle => "DAMAGE",
        Section::Size => "SIZE MODIFIERS",
        Section::Class => "CLASS MODIFIERS",
        Section::Element => "ELEMENTAL MODIFIERS",
        Section::Race => "RACE MODIFIERS",
        Section::Skill => "SKILL MODIFIERS",
        Section::Granted => "GRANTED SKILLS",
        Section::Special => "SPECIAL EFFECTS",
    }
}

fn icon(section: Section) -> CardIcon {
    match section {
        Section::Ability => CardIcon::Gear,
        Section::Battle | Section::Size | Section::Class | Section::Race => CardIcon::Target,
        Section::Element => CardIcon::Theme,
        Section::Stats | Section::Skill | Section::Granted | Section::Special => CardIcon::Sparkle,
    }
}

/// The lines to show: the six stats first, "+0" where gear gives none, and a granted skill's words cut to its name.
fn arranged(mut lines: Vec<Line>) -> Vec<Line> {
    for (at, label) in BASE.into_iter().enumerate() {
        let line = match lines.iter().position(|line| line.section == Section::Stats && line.label == label) {
            Some(from) => lines.remove(from),
            None => Line { section: Section::Stats, label: label.to_owned(), value: "+0".to_owned(), good: true },
        };
        lines.insert(at, line);
    }
    for line in lines.iter_mut().filter(|line| line.section == Section::Granted) {
        line.label = line.label.replace(" the use of ", " ");
        line.value = line.value.replace("Lvl ", "Lv. ");
    }
    lines
}

impl Window {
    pub fn new(place: [f32; 2]) -> Self {
        let mut frame = Frame::new(place, SIZE[0]);
        frame.open = true;
        Self { frame, tab: 0, first: 0, thumb: Thumb::default(), worn: None, lines: arranged(Vec::new()), missing: false }
    }

    /// Moves next to the window at `corner`, `width` wide: to its right, or its left without the room. Where neither
    /// has any it stays.
    pub fn stand_beside(&mut self, corner: [f32; 2], width: f32, screen: [f32; 2]) {
        let sides = [corner[0] + width + 8.0, corner[0] - SIZE[0] - 8.0];
        if let Some(x) = sides.into_iter().find(|&x| x >= 0.0 && x + SIZE[0] <= screen[0]) {
            self.frame.position = [x, corner[1].min(screen[1] - SIZE[1]).max(0.0)];
        }
    }

    /// Adds the lines up again when what is worn, or its wearer, isn't what they were added up for. `add` gives none
    /// without the data's tables.
    pub fn refresh(&mut self, worn: Worn, add: impl FnOnce(&Worn) -> Option<Totals>) {
        if self.worn.as_ref() == Some(&worn) {
            return;
        }
        let totals = add(&worn);
        self.missing = totals.is_none();
        self.lines = arranged(totals.unwrap_or_default().lines);
        self.worn = Some(worn);
        self.first = self.first.min(self.bar().range());
    }

    /// The open tab's cards, from the top of the scrolled area. More than one share two columns, split where the
    /// longer comes out shortest; one alone takes the whole width with its lines in two columns.
    fn cards(&self) -> Vec<Card> {
        let of = |section: Section| -> Vec<usize> { (0..self.lines.len()).filter(|&line| self.lines[line].section == section).collect() };
        let sections: Vec<(Section, Vec<usize>)> =
            TABS[self.tab].1.iter().map(|&section| (section, of(section))).filter(|(_, lines)| !lines.is_empty()).collect();
        let rows = |section: Section, lines: usize| if section == Section::Stats { lines.div_ceil(2) } else { lines };
        let height = |rows: usize| HEAD + rows as f32 * ROW + FOOT;
        if let [(section, lines)] = &sections[..] {
            let half = lines.len().div_ceil(2);
            let width = (VIEW[2] - 4.0 * PAD) * 0.5;
            let place = |n: usize| [PAD + (n / half) as f32 * (width + 2.0 * PAD), HEAD + (n % half) as f32 * ROW];
            // The stats keep their two columns of three, the others after them.
            let lines = if *section == Section::Stats {
                stat_places(lines, [PAD, HEAD], VIEW[2] - 2.0 * PAD)
            } else {
                lines.iter().enumerate().map(|(n, &line)| (line, place(n), width)).collect()
            };
            return vec![Card { section: *section, corner: [0.0; 2], size: [VIEW[2], height(half)], lines }];
        }
        let heights: Vec<f32> = sections.iter().map(|(section, lines)| height(rows(*section, lines.len())) + GAP).collect();
        let longest = |split: usize| heights[..split].iter().sum::<f32>().max(heights[split..].iter().sum());
        let split = (1..=sections.len()).min_by(|&a, &b| longest(a).total_cmp(&longest(b))).unwrap_or(0);
        let mut down = [0.0; 2];
        let mut cards = Vec::new();
        for (n, (section, lines)) in sections.into_iter().enumerate() {
            let column = usize::from(n >= split);
            let corner = [COLUMN_X[column], down[column]];
            down[column] += heights[n];
            let (first, width) = (offset(corner, [PAD, HEAD]), COLUMN - 2.0 * PAD);
            let places = if section == Section::Stats {
                stat_places(&lines, first, width)
            } else {
                lines.iter().enumerate().map(|(row, &line)| (line, offset(first, [0.0, row as f32 * ROW]), width)).collect()
            };
            cards.push(Card { section, corner, size: [COLUMN, heights[n] - GAP], lines: places });
        }
        cards
    }

    fn bar(&self) -> ScrollBar {
        let height = self.cards().iter().map(|card| card.corner[1] + card.size[1]).fold(0.0, f32::max);
        let at = self.frame.at([VIEW[0] + VIEW[2] - 1.0, VIEW[1]]);
        ScrollBar { at, height: VIEW[3], shown: (VIEW[3] / STEP) as usize, rows: (height / STEP).ceil() as usize, first: self.first, size: ScrollBar::WIDTH }
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(hit) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(hit));
        }
        Some((0..TABS.len()).find(|&tab| contains(tab_corner(tab), [TAB[2], TAB[3]], local)).map_or(Hit::Window, Hit::Tab))
    }

    pub fn pick_tab(&mut self, tab: usize) {
        (self.tab, self.first) = (tab, 0);
    }

    pub fn wheel(&mut self, notches: i32) {
        self.first = (self.first as i64 + i64::from(notches * NOTCH)).clamp(0, self.bar().range() as i64) as usize;
    }

    /// A press on the scroll bar; whether it was on it.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        if self.frame.minimized {
            return false;
        }
        let first = self.bar().press(cursor, &mut self.thumb);
        self.first = first.unwrap_or(self.first);
        first.is_some()
    }

    pub fn drag_thumb(&mut self, y: f32) {
        self.first = self.thumb.first(y).unwrap_or(self.first);
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumb.stop()
    }

    /// For the test driver: `attribute_tab:<n>`, and the scroll bar's thumb while it shows.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.frame.minimized {
            return Vec::new();
        }
        let tab_box = |tab: usize| {
            let [x, y] = self.frame.at(tab_corner(tab));
            (format!("attribute_tab:{tab}"), [x, y, TAB[2], TAB[3]])
        };
        let mut boxes: Vec<_> = (0..TABS.len()).map(tab_box).collect();
        boxes.extend(self.bar().boxes().map(|[_, _, thumb]| ("attribute_thumb".to_owned(), thumb)));
        boxes
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        art: &'a SettingsArt,
        font: &Font,
        pointer: [f32; 2],
    ) {
        let at = |local: [f32; 2]| self.frame.at(local);
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), SIZE, TITLE, font.ui_bold_width(TITLE), self.frame.minimized, pointer);
        if self.frame.minimized {
            return;
        }
        let hit = self.hit(pointer);
        for (tab, (label, _)) in TABS.iter().enumerate() {
            glass::draw_tab(layer, glass, font, at(tab_corner(tab)), [TAB[2], TAB[3]], label, tab == self.tab, hit == Some(Hit::Tab(tab)));
        }
        let cards = self.cards();
        if cards.is_empty() || self.missing {
            let words = if self.missing { "This client's data has no equipment attribute tables." } else { "Nothing you wear gives any of these." };
            shadowed(layer, words.to_owned(), glass::centred_text(font, at([VIEW[0], VIEW[1]]), [VIEW[2], VIEW[3]], words, false), MUTED, false);
            return;
        }
        let scrolled = self.first as f32 * STEP;
        let place = |[x, y]: [f32; 2]| [VIEW[0] + x, VIEW[1] + y - scrolled];
        // A line, or a heading, shows only whole.
        let whole = |y: f32, height: f32| y >= VIEW[1] && y + height <= VIEW[1] + VIEW[3];
        if cards.len() > 1 {
            layer.sprites.push((&glass.tech.line_gold, at([VIEW[0] + VIEW[2] * 0.5, VIEW[1] + 4.0]), [1.0, VIEW[3] - 8.0]));
        }
        for card in &cards {
            let [x, y] = place(card.corner);
            let (top, bottom) = (y.max(VIEW[1]), (y + card.size[1]).min(VIEW[1] + VIEW[3]));
            if bottom - top < 8.0 {
                continue;
            }
            glass.tech.row_bar.draw(layer, at([x, top]), [card.size[0], bottom - top]);
            if whole(y, HEAD) {
                let middle = |height: f32| y + ((STRIP - height) * 0.5).floor();
                glass.tech.section_bar.draw(layer, at([x, y]), [card.size[0], STRIP]);
                let (icon, words) = (art.icon(icon(card.section)), heading(card.section));
                layer.sprites.push((icon, at([x + 9.0, middle(icon.size[1])]), icon.size));
                shadowed(layer, words.to_owned(), at([x + 32.0, middle(font.line_height())]), GOLD_TEXT, true);
                let (gem, left) = (&glass.tech.bullet_diamond, x + 40.0 + font.label_width(words, true).ceil());
                layer.sprites.push((gem, at([left, middle(gem.size[1])]), gem.size));
                let rule = left + gem.size[0].ceil() + 2.0;
                layer.sprites.push((&glass.tech.line_gold, at([rule, y + STRIP * 0.5]), [(x + card.size[0] - 10.0 - rule).max(0.0), 1.0]));
            }
            for &(line, corner, width) in &card.lines {
                let corner = place(corner);
                if whole(corner[1], ROW) {
                    let cell = card.section == Section::Stats;
                    self.draw_line(layer, tooltip, chrome, glass, font, &self.lines[line], at(corner), width, cell, pointer);
                }
            }
        }
        glass::draw_scroll_bar(layer, glass, &self.bar());
    }

    /// A line's words, a thin arrow and its value at the right end; a stat has a dark cell instead of the arrow.
    #[allow(clippy::too_many_arguments)]
    fn draw_line<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        font: &Font,
        line: &Line,
        corner: [f32; 2],
        width: f32,
        cell: bool,
        pointer: [f32; 2],
    ) {
        let value = if line.value.is_empty() { "Yes" } else { &line.value };
        let safer = line.good && value.starts_with('-');
        let color = if value == "+0" {
            MUTED
        } else if !line.good {
            HEAVY_TEXT
        } else if safer {
            SAFER
        } else {
            VALUE
        };
        let inset = if cell { 8.0 } else { 0.0 };
        if cell {
            glass.slot.draw(layer, corner, [width, ROW - 2.0]);
        }
        let text_y = corner[1] + ((ROW - 2.0 - font.line_height()) * 0.5).floor();
        // The classes' numbers and the granted skills' levels stand in a small badge.
        let badge = match line.section {
            Section::Class if safer => Some(&glass.tech.badge_green),
            Section::Class => Some(&glass.slot_cyan),
            Section::Granted => Some(&glass.tech.gold_pill),
            _ => None,
        };
        let margin = if badge.is_some() { 6.0 } else { inset };
        let value_x = corner[0] + width - margin - font.label_width(value, true).ceil();
        if let Some(badge) = badge {
            badge.draw(layer, [value_x - 6.0, corner[1]], [corner[0] + width - value_x + 6.0, ROW - 3.0]);
        }
        shadowed(layer, value.to_owned(), [value_x, text_y], if line.section == Section::Granted { GOLD_TEXT } else { color }, true);
        let room = value_x - corner[0] - inset - 16.0;
        let label = window::fit(font, &line.label, room);
        let end = (corner[0] + inset + font.width(&label)).ceil() + 8.0;
        if label != line.label && contains(corner, [width, ROW], pointer) {
            window::tooltip(tooltip, chrome, font, &line.label, offset(corner, [0.0, -22.0]), [255; 3]);
        }
        shadowed(layer, label, [corner[0] + inset, text_y], if cell { MUTED } else { TEXT }, false);
        let tip = value_x - if badge.is_some() { 14.0 } else { 8.0 };
        if !cell && tip - end > 12.0 {
            let y = corner[1] + 8.0;
            layer.sprites.push((&glass.tech.line_slate, [end, y], [tip - end - 3.0, 1.0]));
            for (n, height) in [5.0, 3.0, 1.0].into_iter().enumerate() {
                layer.sprites.push((&glass.tech.line_slate, [tip - 3.0 + n as f32, y - (height - 1.0) * 0.5], [1.0, height]));
            }
        }
    }
}

fn tab_corner(tab: usize) -> [f32; 2] {
    [TAB[0] + tab as f32 * TAB_PITCH, TAB[1]]
}

/// The stats' cells, two across: STR, AGI and VIT down the left and INT, DEX and LUK down the right, the rest after.
fn stat_places(lines: &[usize], first: [f32; 2], width: f32) -> Vec<(usize, [f32; 2], f32)> {
    let each = ((width - CELL_GAP) * 0.5).floor();
    let place = |n: usize| {
        let (column, row) = if n < BASE.len() { (n / 3, n % 3) } else { (n % 2, n / 2) };
        offset(first, [column as f32 * (each + CELL_GAP), row as f32 * ROW])
    };
    lines.iter().enumerate().map(|(n, &line)| (line, place(n), each)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(section: Section, label: &str, value: &str) -> Line {
        Line { section, label: label.to_owned(), value: value.to_owned(), good: true }
    }

    fn with(lines: Vec<Line>) -> Window {
        let mut window = Window::new(HOME);
        window.refresh(Worn::default(), |_| Some(Totals { lines, strays: Vec::new() }));
        window
    }

    #[test]
    fn the_six_stats_always_show_in_two_columns() {
        let window = with(vec![line(Section::Stats, "P.ATK", "+4"), line(Section::Stats, "INT", "+10")]);
        let labels: Vec<&str> = window.lines.iter().map(|line| line.label.as_str()).collect();
        assert_eq!(labels, ["STR", "AGI", "VIT", "INT", "DEX", "LUK", "P.ATK"]);
        assert_eq!((window.lines[0].value.as_str(), window.lines[3].value.as_str()), ("+0", "+10"));
        let card = &window.cards()[0];
        // VIT ends the left column, INT starts the right one, and P.ATK comes under both.
        assert_eq!(card.lines[2].1[0], card.lines[0].1[0]);
        assert_eq!(card.lines[3].1[1], card.lines[0].1[1]);
        assert_eq!(card.lines[6].1, offset(card.lines[0].1, [0.0, 3.0 * ROW]));
    }

    #[test]
    fn granted_skills_say_their_name_and_level() {
        let window = with(vec![line(Section::Granted, "Enables the use of Bash", "Lvl 5")]);
        assert_eq!((window.lines[6].label.as_str(), window.lines[6].value.as_str()), ("Enables Bash", "Lv. 5"));
    }

    #[test]
    fn cards_keep_apart_and_inside() {
        let sections = [Section::Ability, Section::Battle, Section::Class, Section::Element, Section::Race, Section::Skill, Section::Special];
        for most in [1, 4, 30] {
            let lines = sections.into_iter().flat_map(|section| (0..most).map(move |n| line(section, &format!("line {n}"), "+1%"))).collect();
            let mut window = with(lines);
            for tab in 0..TABS.len() {
                window.pick_tab(tab);
                let cards = window.cards();
                for (n, card) in cards.iter().enumerate() {
                    assert!(card.corner[0] + card.size[0] <= VIEW[2], "tab {tab}");
                    for &(_, [x, y], width) in &card.lines {
                        assert!(x >= card.corner[0] && x + width <= card.corner[0] + card.size[0], "tab {tab}");
                        assert!(y >= card.corner[1] + HEAD && y + ROW <= card.corner[1] + card.size[1], "tab {tab}");
                    }
                    for other in &cards[n + 1..] {
                        let apart = |axis: usize| {
                            card.corner[axis] + card.size[axis] <= other.corner[axis] || other.corner[axis] + other.size[axis] <= card.corner[axis]
                        };
                        assert!(apart(0) || apart(1), "tab {tab}");
                    }
                }
            }
        }
    }

    #[test]
    fn scrolls_to_the_end_and_a_tab_starts_at_the_top() {
        let mut window = with((0..80).map(|n| line(Section::Race, &format!("line {n}"), "+1%")).collect());
        window.pick_tab(5);
        window.wheel(1000);
        let bottom = window.cards()[0].size[1];
        assert!(window.first as f32 * STEP + VIEW[3] >= bottom);
        window.wheel(-1000);
        assert_eq!(window.first, 0);
        window.wheel(3);
        window.pick_tab(1);
        assert_eq!((window.first, window.bar().range()), (0, 0));
    }

    #[test]
    fn takes_presses_where_it_draws() {
        let mut window = with(Vec::new());
        for (n, (name, [x, y, width, height])) in window.button_boxes().into_iter().enumerate() {
            assert_eq!(window.hit([x + width / 2.0, y + height / 2.0]), Some(Hit::Tab(n)), "{name}");
        }
        let last = tab_corner(TABS.len() - 1);
        assert!(last[0] + TAB[2] <= SIZE[0] - 14.0);
        window.frame.minimized = true;
        assert_eq!(window.hit(window.frame.at([100.0, 60.0])), None);
        assert!(window.button_boxes().is_empty());
    }

    #[test]
    fn opens_beside_the_equipment_window() {
        let beside = |corner: [f32; 2], screen: [f32; 2]| {
            let mut window = with(Vec::new());
            window.stand_beside(corner, 538.0, screen);
            window.frame.position
        };
        assert_eq!(beside([187.0, 300.0], [1908.0, 1000.0]), [733.0, 300.0]);
        assert_eq!(beside([1200.0, 900.0], [1908.0, 1000.0]), [552.0, 560.0]);
        // No room at either side.
        assert_eq!(beside([200.0, 300.0], [1024.0, 768.0]), HOME);
    }

    #[test]
    fn adds_up_again_only_when_something_changed() {
        let mut window = with(Vec::new());
        window.refresh(Worn::default(), |_| panic!("nothing changed"));
        window.refresh(Worn { job: 7, ..Default::default() }, |_| None);
        assert!(window.missing);
    }

    #[test]
    fn a_forged_weapons_maker_is_no_card() {
        let item = |cards| InventoryItem { id: 1201, worn: 2, cards, ..Default::default() };
        let cards = |cards| pieces(&[item(cards)], |id| id == 4001 || id == 5).remove(0).cards;
        assert_eq!(cards([4001, 4001, 0, 99]), [4001, 4001]);
        assert!(cards([0x00FF, 5 << 8 | 3, 5, 2]).is_empty());
        assert!(pieces(&[InventoryItem { id: 1201, ..Default::default() }], |_| true).is_empty());
    }
}
