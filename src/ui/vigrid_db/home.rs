//! The Handbook's first page: the player on their feet between what they wear, as the Equipment window (Alt+Q) has it,
//! and their numbers, the monsters met and the map to go to next.

use rustnarok_client::net::{InventoryItem, ItemOption};

use super::art::{self, Picture};
use super::glass::{BODY, FOOTER_Y, badge, close_button, emblem, heading_line, number, segments};
use super::*;
use crate::glass::{BOOK_HALL, BOOK_NODE, BOOK_SEAL, BOOK_TAG, DbIcon, Tint};
use crate::vigrid::db_handbook::{self as handbook, Map};

/// The two panels, and the line under their headings.
const GEAR: [i32; 4] = [BODY[0], BODY[1], 436, BODY[3]];
const STATS: [i32; 4] = [GEAR[0] + GEAR[2] + 12, BODY[1], BODY[2] - GEAR[2] - 12, BODY[3]];
const HEAD_H: i32 = 40;
/// A slot's side, how far the next one is, and the first one's top.
const SLOT: i32 = 66;
const SLOT_H: i32 = 70;
/// Between a slot and its name.
const NAME_GAP: i32 = 2;
/// From one mark on a slot to the next.
const PIP_STEP: i32 = 11;
const SLOT_STEP: i32 = 88;
const SLOTS_Y: i32 = GEAR[1] + HEAD_H + 12;
const SLOT_X: [i32; 2] = [GEAR[0] + 12, GEAR[0] + GEAR[2] - 12 - SLOT];
const ICON: i32 = 54;
/// Between the slots: the names, the hall and the figure in it.
const MIDDLE: [i32; 2] = [GEAR[0] + (GEAR[2] - BOOK_HALL[0] as i32) / 2, BOOK_HALL[0] as i32];
const HALL_Y: i32 = GEAR[1] + 162;
const FEET_Y: i32 = HALL_Y + 246;
const FIGURE: i32 = 252;
const TURN_Y: i32 = GEAR[1] + 446;
const LEGEND_Y: i32 = GEAR[1] + 475;
const LOW_Y: i32 = GEAR[1] + GEAR[3] - 46;
const SHOW: [i32; 4] = [GEAR[0] + 14, LOW_Y + 9, 140, 28];
const OPEN: [i32; 4] = [GEAR[0] + GEAR[2] - 16 - 104, LOW_Y + 9, 104, 28];
/// The web: its side, its middle, and how far from there the medallions are.
const WEB: i32 = 130;
const WEB_AT: [i32; 2] = [STATS[0] + 163, STATS[1] + 181];
const NODE_R: f32 = 100.0;
const NODE: i32 = BOOK_NODE as i32;
/// The box of the picture in a medallion, and on a bar's card.
const STAT_ART: [i32; 2] = [42, 34];
const LIFE: [i32; 4] = [STATS[0] + STATS[2] - 14 - 164, STATS[1] + 52, 164, 98];
const MET: [i32; 4] = [LIFE[0], LIFE[1] + LIFE[3] + 10, LIFE[2], 154];
const ALBUM: i32 = 66;
const COMBAT_Y: i32 = STATS[1] + 324;
const TILE: [i32; 2] = [(STATS[2] - 28 - 16) / 3, 38];
const NEXT_Y: i32 = STATS[1] + 440;
const NEXT: [i32; 4] = [STATS[0] + 14, NEXT_Y + 24, STATS[2] - 28, 66];
const NEXT_WARP: [i32; 4] = [NEXT[0] + NEXT[2] - 104, NEXT[1] + 17, 92, 32];

const PORING: u16 = 1002;

/// The footer's quick ways: to the MVPs, and (under the Guides) to the website, which is the app's to open.
pub const MVPS: usize = 0;
pub const BUILD_GUIDE: usize = 1;

/// What the slots can show: the Equipment window's own two tabs, the shadow gear among the costumes.
pub const LAYERS: [&str; 2] = ["GENERAL", "COSTUME"];
const VIEWS: [&str; 2] = ["RADAR", "BARS"];
pub const STAT_NAMES: [&str; 6] = ["STR", "AGI", "VIT", "INT", "DEX", "LUK"];
/// What each is good for, and the mark for it where the skin has no picture.
const STAT_USES: [(&str, DbIcon); 6] = [
    ("Melee damage, and how much you carry", DbIcon::Sword),
    ("Attack speed and dodging", DbIcon::Boot),
    ("Max HP and defence", DbIcon::Heart),
    ("Magic damage and max SP", DbIcon::Book),
    ("Hitting, ranged damage and faster casts", DbIcon::Target),
    ("Critical hits and perfect dodge", DbIcon::Leaf),
];
/// The skin's pictures: the six numbers, the six combat ones, the two that are spent, and the book of monsters.
pub const ART_NAMES: [&str; 15] = ["str", "agi", "vit", "int", "dex", "luk", "atk", "matk", "def", "mdef", "hit", "flee", "hp", "sp", "bestiary"];
/// Where in them the combat numbers, HP and SP, and the book are.
const COMBAT_ART: u8 = 6;
const LIFE_ART: u8 = 12;
const BOOK_ART: u8 = 14;

/// A place gear is worn: its bit (rathena's equip_pos), its name and its shape.
type Slot = (u32, &'static str, DbIcon);

/// What goes in each place, down the left side and down the right; the costumes' and the shadow gear's are the same.
const SHAPES: [[DbIcon; 5]; 2] =
    [[DbIcon::Helm, DbIcon::Mask, DbIcon::Sword, DbIcon::Cloak, DbIcon::Ring], [DbIcon::Glasses, DbIcon::Armor, DbIcon::Shield, DbIcon::Boot, DbIcon::Ring]];

/// A piece the player wears, and the slots its kind has for cards.
#[derive(Debug, Clone, PartialEq)]
pub struct Worn {
    pub item: InventoryItem,
    pub slots: u8,
}

/// The player, as the Handbook shows them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Me {
    pub name: String,
    pub job: String,
    /// The map they're on.
    pub map: String,
    pub level: i64,
    pub job_level: i64,
    /// Now, and what the next level takes.
    pub exp: [i64; 2],
    /// Now and at most.
    pub hp: [i64; 2],
    pub sp: [i64; 2],
    /// STR, AGI, VIT, INT, DEX, LUK, with their bonus.
    pub stats: [i64; 6],
    /// As the Status window has them: the number and what's added to it.
    pub atk: [i64; 2],
    pub matk: [i64; 2],
    pub def: [i64; 2],
    pub mdef: [i64; 2],
    pub hit: i64,
    /// And the perfect dodge.
    pub flee: [i64; 2],
    pub zeny: i64,
    pub worn: Vec<Worn>,
    /// Costumes show on the player (View Costume in the Equipment window).
    pub costumes: bool,
    /// Whether the Equipment window is in view.
    pub gear_open: bool,
    /// Vigrid Auto's target list, as its window last read it: how many, and whether only they are fought.
    pub targets: [i32; 2],
}

pub fn grouped(value: i64) -> String {
    db_model::thousands(&value.to_string())
}

/// How much of `most` it is.
pub fn share([now, most]: [i64; 2]) -> f32 {
    if most > 0 { (now as f32 / most as f32).clamp(0.0, 1.0) } else { 0.0 }
}

/// What the web's edge stands for: the highest number, up to the next hundred, or less for who's new.
fn web_edge(stats: [i64; 6]) -> i64 {
    let most = stats.into_iter().max().unwrap_or(0);
    [10, 20, 50].into_iter().find(|&edge| most <= edge).unwrap_or((most + 99) / 100 * 100)
}

/// Which of them is the highest; none while all are the same.
fn best_stat(stats: [i64; 6]) -> Option<usize> {
    let most = stats.into_iter().max()?;
    (stats.into_iter().min()? < most).then(|| stats.iter().position(|&own| own == most))?
}

/// A mark under a piece: a card, an empty slot, or an enchant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pip {
    Card(u32),
    Empty,
    Enchant(u32),
}

/// A piece's slots in their order. What a maker signed, or a pet, has its name where the cards are.
pub fn pips(item: &InventoryItem, slots: u8) -> Vec<Pip> {
    if crate::inventory::maker(&item.cards).is_some() || crate::inventory::pet_item(item.id) {
        return Vec::new();
    }
    let pip = |(n, &card): (usize, &u32)| match (n < usize::from(slots), card) {
        (true, 0) => Some(Pip::Empty),
        (true, card) => Some(Pip::Card(card)),
        (false, 0) => None,
        (false, card) => Some(Pip::Enchant(card)),
    };
    item.cards.iter().enumerate().filter_map(pip).collect()
}

/// A line of the text beside the pointer, in pieces of a colour.
pub type TipLine = Vec<([u8; 3], String)>;
const TIP_W: i32 = 320;
const TIP_LINES: usize = 12;

/// What a worn piece says under the pointer: its name, its cards and enchants, its random options, and what it does.
pub fn worn_tip(
    worn: &Worn,
    name: (String, [u8; 3]),
    items: &HashMap<u32, ItemInfo>,
    option: impl Fn(&ItemOption) -> Option<String>,
    font: &Font,
) -> Vec<TipLine> {
    let item = &worn.item;
    let card_name = |id: u32| items.get(&id).map_or_else(|| format!("#{id}"), |info| info.name(true).to_owned());
    let mut lines: Vec<TipLine> = vec![vec![(name.1, name.0)]];
    let grade = ["D", "C", "B", "A"].get(usize::from(item.grade).wrapping_sub(1));
    let refine = (item.refine > 0).then(|| format!("Refine +{}", item.refine));
    let own: Vec<String> = refine.into_iter().chain(grade.map(|grade| format!("Grade {grade}"))).collect();
    if !own.is_empty() {
        lines.push(vec![(AMBER, own.join(" - "))]);
    }
    for pip in pips(item, worn.slots) {
        lines.push(match pip {
            Pip::Card(id) => vec![(STEEL, "Card: ".into()), (SKY, card_name(id))],
            Pip::Empty => vec![(STEEL, "Card: empty".into())],
            Pip::Enchant(id) => vec![(STEEL, "Enchant: ".into()), (AMBER, card_name(id))],
        });
    }
    lines.extend(item.options.iter().filter_map(option).map(|text| vec![(GREEN, text)]));
    let about = items.get(&item.id).map(|info| db_model::description_lines(info.description.split('\n'))).unwrap_or_default();
    let wide = |piece: &str| font.width(piece).ceil() as i32;
    // Its rules between parts are left out: they'd take the room of what it says.
    let about: Vec<String> = about.iter().filter(|line| line.chars().any(char::is_alphanumeric)).flat_map(|line| wrap_px(line, TIP_W, &wide)).collect();
    let more = about.len() > TIP_LINES;
    lines.extend(about.into_iter().take(TIP_LINES).map(|line| vec![([0xE4, 0xED, 0xFA], line)]));
    lines.push(vec![(STEEL, if more { "Click to read the rest." } else { "Click for its window." }.into())]);
    lines
}

/// Draws those lines beside the pointer, on the Handbook's own dark plate, wholly on the screen.
pub fn draw_worn_tip<'a>(layer: &mut Layer<'a>, glass: &'a crate::glass::Assets, font: &Font, lines: &[TipLine], pointer: [f32; 2]) {
    const PAD: f32 = 12.0;
    const LINE: f32 = 16.0;
    let wide = |line: &TipLine| line.iter().map(|(_, piece)| font.bold_width(piece)).sum::<f32>();
    let size = [lines.iter().map(wide).fold(0.0, f32::max).ceil() + 2.0 * PAD, lines.len() as f32 * LINE + 2.0 * PAD];
    let screen = crate::screen();
    let corner = [0, 1].map(|axis| (pointer[axis] + 16.0).min(screen[axis] - size[axis] - 4.0).max(4.0).round());
    glass.book.panel.draw(layer, corner, size);
    for (n, line) in lines.iter().enumerate() {
        let mut x = corner[0] + PAD;
        for (rgb, piece) in line {
            crate::glass::shadowed(layer, piece.clone(), [x, corner[1] + PAD + n as f32 * LINE], *rgb, n == 0);
            x += font.width(piece);
        }
    }
}

/// A layer's slots with where each is, laid out as the Equipment window (Alt+Q) has them.
fn slot_places(layer: usize) -> Vec<(Slot, [i32; 4])> {
    crate::equipment::glass_slots(layer)
        .map(|(bit, column, row, name)| ((bit, name, SHAPES[column][row]), [SLOT_X[column], SLOTS_Y + row as i32 * SLOT_STEP, SLOT, SLOT_H]))
        .collect()
}

/// The metal a piece's slot is rimmed with: steel, bronze from +10, gold from +15.
fn metal(refine: u8) -> Option<usize> {
    match refine {
        0 => None,
        1..=9 => Some(0),
        10..=14 => Some(1),
        _ => Some(2),
    }
}

/// How far a piece is refined, on its metal.
fn refine_tag(p: &mut Parts<Hit>, [x, y]: [i32; 2], refine: u8) {
    let place = [x, y, BOOK_TAG[0] as i32, BOOK_TAG[1] as i32];
    match metal(refine) {
        None => return,
        Some(0) => p.piece(place, |glass| &glass.book.tags[0]),
        Some(1) => p.piece(place, |glass| &glass.book.tags[1]),
        Some(_) => p.piece(place, |glass| &glass.book.tags[2]),
    }
    let words = format!("+{refine}");
    p.bold(x + (place[2] - 4 - p.bold_width(&words)) / 2, y + 1, &words, 0xFFF2D4);
}

fn mark(p: &mut Parts<Hit>, [x, y]: [i32; 2], pip: Pip) {
    let place = [x, y, 9, 9];
    match pip {
        Pip::Card(_) => p.piece(place, |glass| &glass.book.pips[0]),
        Pip::Empty => p.piece(place, |glass| &glass.book.pips[1]),
        Pip::Enchant(_) => p.piece(place, |glass| &glass.book.pips[2]),
    }
}

/// A panel with its heading.
fn panel(p: &mut Parts<Hit>, rect: [i32; 4], heading: &str) {
    let [x, y, w, _] = rect;
    p.plate(rect, |glass| &glass.book.hero);
    emblem(p, [x + 12, y + 11]);
    p.bold(x + 38, y + 15, heading, SECTION_TITLE);
    p.piece([x + 10, y + HEAD_H, w - 20, 1], |glass| &glass.tech.rule_line);
}

/// Where the medallion of number `n` is, from the top clockwise.
fn node_at(n: usize) -> [i32; 2] {
    let (sin, cos) = (n as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
    [WEB_AT[0] + (sin * NODE_R).round() as i32, WEB_AT[1] - (cos * NODE_R).round() as i32]
}

impl Window {
    /// The map Home sends the player to: the one that suits them best.
    pub(super) fn next_map(&self) -> Option<&Map> {
        handbook::best(self.leveling()?.1, self.client.level())
    }

    pub(super) fn power(&self) -> Option<&handbook::Power> {
        match self.reply("me")? {
            Reply::Power(power) => Some(power),
            _ => None,
        }
    }

    pub(super) fn home(&self, p: &mut Parts<Hit>, now: u64) {
        panel(p, GEAR, "CHARACTER & GEAR");
        segments(p, [GEAR[0] + GEAR[2] - 14, GEAR[1] + 7], &LAYERS, self.layer, Hit::Layer);
        self.figure(p, now);
        self.legend(p);
        self.identity(p);
        for (slot, place) in slot_places(self.layer) {
            self.slot(p, slot, place);
        }
        p.piece([GEAR[0] + 14, LOW_Y, GEAR[2] - 28, 1], |glass| &glass.tech.rule_line);
        let [x, y, ..] = SHOW;
        let switch = [x, y + 7, 28, 14];
        if self.me.costumes {
            p.piece(switch, |glass| &glass.switch[1]);
        } else {
            p.piece(switch, |glass| &glass.switch[0]);
        }
        p.text(x + 40, y + 8, "Show Costume", if p.hovered(SHOW) { WHITE } else { TEXT });
        p.hit(SHOW, Hit::Costumes, Some("The same as View Costume in Alt+Q: others see it too".into()));
        p.glass_button(OPEN, self.me.gear_open, false, p.hovered(OPEN), true);
        p.centred(OPEN, "Equipment", WHITE, true);
        let tip = if self.me.gear_open { "Close the Equipment window (Alt+Q)" } else { "Open the Equipment window (Alt+Q)" };
        p.hit(OPEN, Hit::OpenGear, Some(tip.into()));

        panel(p, STATS, "STAT DETAILS");
        segments(p, [STATS[0] + STATS[2] - 14, STATS[1] + 7], &VIEWS, usize::from(self.bars), Hit::View);
        if self.bars {
            self.stat_bars(p);
        } else {
            self.stat_web(p);
        }
        self.life(p);
        self.met(p);
        self.combat(p);
        self.next(p, now);
        self.home_foot(p);
    }

    /// The player's name, job, levels and experience.
    fn identity(&self, p: &mut Parts<Hit>) {
        let me = &self.me;
        let [x, w] = MIDDLE;
        let middle = x + w / 2;
        let name = fit_px(&me.name, w, &|piece| art::title_width(p.font, piece, 22));
        let name_w = art::title_width(p.font, &name, 22);
        self.words(p, [middle - name_w / 2, GEAR[1] + 48], w, 22, SECTION_TITLE, &name);
        p.centred([x, GEAR[1] + 78, w, SMALL_H], &me.job, TEXT, false);
        let levels = [format!("Base Lv {}", me.level), format!("Job Lv {}", me.job_level)];
        let widths = levels.each_ref().map(|level| p.width(level) + 20);
        let mut at = middle - (widths[0] + widths[1] + 8) / 2;
        for (level, w) in levels.iter().zip(widths) {
            let rect = [at, GEAR[1] + 97, w, 22];
            p.plate(rect, |glass| &glass.book.cards[0]);
            p.text(at + 10, rect[1] + 5, level, WHITE);
            at += w + 8;
        }
        // The highest level has no next one.
        let full = me.level > 0 && me.exp[1] <= 0;
        let part = if full { 1.0 } else { share(me.exp) };
        let [left, w, y] = [x + 10, w - 20, GEAR[1] + 128];
        let label = p.text(left, y, "EXP", HINT);
        p.bold(left + label + 6, y, &format!("{:.1}%", (part * 1000.0).floor() / 10.0), WHITE);
        if full {
            let max = [left + w - 42, y - 3, 42, 18];
            p.plate(max, |glass| &glass.book.pills[2]);
            p.bold(max[0] + (max[2] - p.bold_width("MAX")) / 2, max[1] + 3, "MAX", WHITE);
        } else {
            let exp = format!("{} / {}", grouped(me.exp[0]), grouped(me.exp[1]));
            p.parts.push(Part { rect: [left, y - 4, w, 34], look: None, hit: None, tip: Some(exp) });
        }
        p.bar([left, y + 18, w, 11], part, if full { Tint::Gold } else { Tint::Blue });
    }

    /// The hall with the player in it, and what turns them.
    fn figure(&self, p: &mut Parts<Hit>, now: u64) {
        let [x, w] = MIDDLE;
        p.piece([x, HALL_Y, w, BOOK_HALL[1] as i32], |glass| &glass.book.hall);
        let middle = x + w / 2;
        // On their guard, breathing: standing at ease is one still picture in the game's data. The first frame stands in
        // for one not made yet.
        let frame = |n: usize| Picture::Figure(self.gallery.look, self.facing, n);
        let [now_at, first] = [self.gallery.beat(now), 0].map(frame);
        let shown = [now_at, first].into_iter().find(|own| self.gallery.ready(own, FIGURE) == Some(true));
        if let Some(own) = shown {
            let feet = art::FEET.map(|share| (FIGURE as f32 * share).round() as i32);
            p.image([middle - feet[0], FEET_Y - feet[1], FIGURE, FIGURE], own.key(FIGURE));
        }
        // The stance is drawn four ways, two of the eight each, so a turn takes two.
        let words = "PREVIEW";
        let half = p.width(words) / 2;
        p.text(middle - half, TURN_Y + 5, words, HINT);
        for (rect, icon, turn) in [([middle - half - 36, TURN_Y, 26, 24], DbIcon::Back, 6), ([middle + half + 10, TURN_Y, 26, 24], DbIcon::Forward, 2)] {
            p.glass_button(rect, false, false, p.hovered(rect), true);
            p.db_icon([rect[0] + 5, rect[1] + 4, 16, 16], icon);
            p.hit(rect, Hit::Turn(turn), Some("Turn around".into()));
        }
    }

    fn slot(&self, p: &mut Parts<Hit>, (bit, label, shape): Slot, rect: [i32; 4]) {
        let [x, y, w, h] = rect;
        let worn = self.me.worn.iter().position(|worn| worn.item.worn & bit != 0);
        let piece = worn.and_then(|at| Some((at, self.me.worn.get(at)?)));
        let refine = piece.map_or(0, |(_, piece)| piece.item.refine);
        if p.hovered(rect) && piece.is_some() {
            p.glow(rect);
            p.plate(rect, |glass| &glass.book.cards[2]);
        } else {
            match metal(refine) {
                None => p.plate(rect, |glass| &glass.book.well),
                Some(0) => p.plate(rect, |glass| &glass.book.metals[0]),
                Some(1) => p.plate(rect, |glass| &glass.book.metals[1]),
                Some(_) => p.plate(rect, |glass| &glass.book.metals[2]),
            }
        }
        // The panel has no room beside a slot for the longest one, "Shadow Weapon".
        p.centred([x - 14, y + h + NAME_GAP, w + 28, SMALL_H], &label.replace("Weapon", "Wep."), HINT, false);
        let Some((at, piece)) = piece else {
            p.ghost([x + (w - 34) / 2, y + (h - 34) / 2, 34, 34], shape);
            return;
        };
        // The strip under the picture: the card slots, a dot, the enchants. Without any the picture has the middle.
        let marks = pips(&piece.item, piece.slots);
        let top = if marks.is_empty() { (h - ICON) / 2 } else { 3 };
        self.picture(p, [x + (w - ICON) / 2, y + top], ICON, Some(Picture::Papered(piece.item.id)), Some(shape), label);
        refine_tag(p, [x, y], refine);
        let sockets = marks.iter().filter(|pip| !matches!(pip, Pip::Enchant(_))).count();
        let gap = if sockets > 0 && sockets < marks.len() { 7 } else { 0 };
        let mut left = x + (w - marks.len() as i32 * PIP_STEP + PIP_STEP - 9 - gap) / 2;
        for (n, &pip) in marks.iter().enumerate() {
            if n == sockets && gap > 0 {
                p.pill([left + 1, y + h - 8, 3, 3], [0x9C, 0xBC, 0xE0]);
                left += gap;
            }
            mark(p, [left, y + h - 11], pip);
            left += PIP_STEP;
        }
        p.hit(rect, Hit::Gear(at), None);
    }

    /// What the marks on the slots mean.
    fn legend(&self, p: &mut Parts<Hit>) {
        const GAP: i32 = 14;
        let words = ["Card", "Enchant", "Refine"].map(|word| (word, p.width(word)));
        let tag = BOOK_TAG[0] as i32;
        let whole = words.iter().map(|(_, w)| w).sum::<i32>() + 2 * (9 + 5) + tag + 5 + 2 * GAP;
        let mut x = MIDDLE[0] + (MIDDLE[1] - whole) / 2;
        for (n, (word, w)) in words.into_iter().enumerate() {
            let wide = if n == 2 { tag } else { 9 };
            match n {
                0 => mark(p, [x, LEGEND_Y + 4], Pip::Card(0)),
                1 => mark(p, [x, LEGEND_Y + 4], Pip::Enchant(0)),
                _ => refine_tag(p, [x, LEGEND_Y], 15),
            }
            p.text(x + wide + 5, LEGEND_Y + 1, word, HINT);
            x += wide + 5 + w + GAP;
        }
    }

    /// The worn piece under the pointer.
    pub fn worn_at(&self, cursor: [f32; 2], font: &Font) -> Option<&Worn> {
        if self.section != Section::Home {
            return None;
        }
        match self.hit(cursor, font)? {
            Hit::Gear(at) => self.me.worn.get(at),
            _ => None,
        }
    }

    /// The picture of number `n`, its middle at `[x, y]`, and what the number does under the pointer.
    fn stat_art(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2], side: i32, n: usize) {
        let (use_of, mark) = STAT_USES[n];
        self.picture(p, [x - side / 2, y - side / 2], side, Some(Picture::Stat(n as u8)), Some(mark), STAT_NAMES[n]);
        let rect = [x - side / 2, y - side / 2, side, side];
        let tip = format!("{} {}: {use_of}", STAT_NAMES[n], grouped(self.me.stats[n]));
        p.parts.push(Part { rect, look: None, hit: None, tip: Some(tip) });
    }

    fn stat_web(&self, p: &mut Parts<Hit>) {
        let stats = self.me.stats;
        let edge = web_edge(stats);
        let [x, y] = WEB_AT;
        const SEAL: i32 = BOOK_SEAL as i32;
        p.piece([x - SEAL / 2, y - SEAL / 2, SEAL, SEAL], |glass| &glass.book.seal);
        let web = Picture::Radar(stats.map(|value| (share([value, edge]) * 200.0).round() as u8));
        let rect = [x - WEB / 2, y - WEB / 2, WEB, WEB];
        if self.gallery.ready(&web, WEB) == Some(true) {
            p.image(rect, web.key(WEB));
        }
        p.parts.push(Part { rect, look: None, hit: None, tip: Some(format!("With their bonus. The edge is {}.", grouped(edge))) });
        for (n, value) in stats.into_iter().enumerate() {
            let [x, y] = node_at(n);
            let rect = [x - NODE / 2, y - NODE / 2, NODE, NODE];
            if best_stat(stats) == Some(n) {
                p.piece(rect, |glass| &glass.book.nodes[1]);
            } else {
                p.piece(rect, |glass| &glass.book.nodes[0]);
            }
            self.stat_art(p, [x, y - 3], STAT_ART[0], n);
            let (name, value) = (STAT_NAMES[n], grouped(value));
            let name_w = p.width(name);
            let w = name_w + 5 + p.bold_width(&value) + 16;
            let left = x - w / 2;
            p.plate([left, y + 18, w, 19], |glass| &glass.db.well);
            p.text(left + 8, y + 21, name, TEXT);
            p.bold(left + 8 + name_w + 5, y + 21, &value, SECTION_TITLE);
        }
    }

    fn stat_bars(&self, p: &mut Parts<Hit>) {
        const TINTS: [Tint; 6] = [Tint::Orange, Tint::Blue, Tint::Green, Tint::Violet, Tint::Gold, Tint::Red];
        let stats = self.me.stats;
        let edge = web_edge(stats);
        let w = LIFE[0] - STATS[0] - 14 - 12;
        for (n, ((name, value), tint)) in STAT_NAMES.into_iter().zip(stats).zip(TINTS).enumerate() {
            let [x, y] = [STATS[0] + 14, LIFE[1] - 3 + n as i32 * 45];
            let card = [x, y + 3, w, 41];
            if best_stat(stats) == Some(n) {
                p.plate(card, |glass| &glass.book.chosen);
            } else {
                p.plate(card, |glass| &glass.book.cards[0]);
            }
            self.stat_art(p, [x + 28, y + 23], STAT_ART[1], n);
            let left = x + 58;
            p.text(left, y + 9, name, TEXT);
            let words = grouped(value);
            p.bold(x + w - 12 - p.bold_width(&words), y + 9, &words, SECTION_TITLE);
            p.bar([left, y + 26, w - 58 - 12, 10], share([value, edge]), tint);
        }
    }

    fn life(&self, p: &mut Parts<Hit>) {
        let [x, y, w, _] = LIFE;
        p.plate(LIFE, |glass| &glass.book.cards[0]);
        for (n, (name, icon, points, tint)) in
            [("HP", DbIcon::Heart, self.me.hp, Tint::Red), ("SP", DbIcon::Drop, self.me.sp, Tint::Blue)].into_iter().enumerate()
        {
            let y = y + 9 + n as i32 * 42;
            self.picture(p, [x + 8, y - 1], 38, Some(Picture::Stat(LIFE_ART + n as u8)), Some(icon), name);
            p.text(x + 52, y + 3, name, TEXT);
            let now = grouped(points[0]);
            p.bold(x + w - 12 - p.bold_width(&now), y + 3, &now, WHITE);
            p.bar([x + 51, y + 21, w - 62, 11], share(points), tint);
            let tip = format!("{} / {}", now, grouped(points[1]));
            p.parts.push(Part { rect: [x, y - 6, w, 42], look: None, hit: None, tip: Some(tip) });
        }
    }

    /// The kinds of monsters killed, of all there are.
    fn met(&self, p: &mut Parts<Hit>) {
        let [x, y, w, h] = MET;
        if p.hovered(MET) {
            p.plate(MET, |glass| &glass.book.cards[1]);
        } else {
            p.plate(MET, |glass| &glass.book.cards[0]);
        }
        let power = self.power();
        let Some([seen, total]) = power.and_then(|power| power.seen) else {
            let waiting = self.client.guide("me").is_none_or(|guide| guide.reply.is_none() && guide.msg.is_empty());
            for (n, line) in (if waiting { ["Loading...", ""] } else { ["No kill records", "on this server yet."] }).into_iter().enumerate() {
                p.centred([x, y + h / 2 - 14 + n as i32 * SMALL_H, w, SMALL_H], line, HINT, false);
            }
            return;
        };
        let part = share([seen.into(), total.into()]);
        self.picture(p, [x + (w - ALBUM) / 2, y + 7], ALBUM, Some(Picture::Stat(BOOK_ART)), Some(DbIcon::Card), "");
        let count = grouped(seen.into());
        let of = format!(" / {}", grouped(total.into()));
        let count_w = art::title_width(p.font, &count, 22);
        let left = x + (w - count_w - p.width(&of)) / 2;
        self.words(p, [left, y + 73], w, 22, SECTION_TITLE, &count);
        p.text(left + count_w, y + 84, &of, TEXT);
        p.centred([x, y + 105, w, SMALL_H], "monsters discovered", HINT, false);
        // The first few are far under a percent; they show all the same.
        p.bar([x + 14, y + 128, w - 28, 11], if seen > 0 { part.max(0.03) } else { 0.0 }, Tint::Gold);
        let last: Vec<&str> = power.iter().flat_map(|power| &power.faces).take(3).map(|(_, name, _)| name.as_str()).collect();
        let share = format!("{:.1}%", (part * 1000.0).floor() / 10.0);
        let tip = if last.is_empty() { "Kill a monster once and it counts here".into() } else { format!("{share}. The latest: {}", last.join(", ")) };
        p.hit(MET, Hit::Menu(Section::Monsters), Some(tip));
    }

    fn combat(&self, p: &mut Parts<Hit>) {
        let me = &self.me;
        heading_line(p, [STATS[0] + 14, COMBAT_Y, STATS[2] - 28], "COMBAT PARAMETERS");
        let sum = |[own, more]: [i64; 2]| (own + more, format!("{} + {}, as the Status window has it", grouped(own), grouped(more)));
        let tiles = [
            ("ATK", DbIcon::Sword, sum(me.atk)),
            ("MATK", DbIcon::Wand, sum(me.matk)),
            ("DEF", DbIcon::Shield, sum(me.def)),
            ("MDEF", DbIcon::MagicShield, sum(me.mdef)),
            ("HIT", DbIcon::Target, (me.hit, "How well you hit".into())),
            ("FLEE", DbIcon::Feather, (me.flee[0], format!("And {} perfect dodge", grouped(me.flee[1])))),
        ];
        for (n, (name, icon, (value, tip))) in tiles.into_iter().enumerate() {
            let [w, h] = TILE;
            let rect = [STATS[0] + 14 + (n as i32 % 3) * (w + 8), COMBAT_Y + 25 + (n as i32 / 3) * (h + 8), w, h];
            let [x, y, ..] = rect;
            p.plate(rect, |glass| &glass.book.well);
            self.picture(p, [x + 5, y + 3], 32, Some(Picture::Stat(COMBAT_ART + n as u8)), Some(icon), name);
            p.text(x + 43, y + 13, name, TEXT);
            let words = grouped(value);
            p.bold(x + w - 12 - p.bold_width(&words), y + 13, &words, WHITE);
            p.parts.push(Part { rect, look: None, hit: None, tip: Some(tip) });
        }
    }

    /// The map to go to next.
    fn next(&self, p: &mut Parts<Hit>, now: u64) {
        heading_line(p, [STATS[0] + 14, NEXT_Y, STATS[2] - 28], "NEXT RECOMMENDED MAP");
        let [x, y, _, h] = NEXT;
        if p.hovered(NEXT) && !p.hovered(NEXT_WARP) {
            p.plate(NEXT, |glass| &glass.book.cards[1]);
        } else {
            p.plate(NEXT, |glass| &glass.book.cards[0]);
        }
        let Some(map) = self.next_map() else {
            self.guide_note(p, [x + 14, y + 14], NEXT[2] - 28, "leveling");
            return;
        };
        p.hit(NEXT, Hit::Best, Some("Read about it in Leveling".into()));
        const SIDE: i32 = 50;
        let globe = Picture::Globe(crate::navigation::map_key(&map.map));
        self.picture(p, [x + 10, y + (h - SIDE) / 2], SIDE, Some(globe), Some(DbIcon::Compass), "");
        let left = x + 72;
        let badge_w = badge(p, [left, y + 11], map.badge);
        let from = left + badge_w + 8;
        self.words(p, [from, y + 11], NEXT_WARP[0] - 10 - from, 15, WHITE, &self.map_name(&map.map));
        let act = handbook::warp_to(&map.map).allowed(map.can_warp);
        let note = self.client.act_note(&act.key, now);
        let (line, rgb) = if note.text.is_empty() {
            (format!("Lv {}\u{2013}{} \u{b7} EXP {}%", map.lo, map.hi, map.exp), HINT)
        } else {
            (note.text.clone(), if note.ok { OK } else { DANGER })
        };
        let line = p.fit(&line, NEXT_WARP[0] - 10 - left);
        p.text(left, y + 39, &line, rgb);
        let busy = self.client.act_busy(&act.key);
        if !busy && act.enabled {
            p.glow(NEXT_WARP);
        }
        self.warp_button(p, NEXT_WARP, &act, "WARP", Hit::NextWarp);
    }

    /// Home's own footer: the quick ways, a hint, and the way out.
    fn home_foot(&self, p: &mut Parts<Hit>) {
        p.piece([BODY[0], FOOTER_Y, BODY[2], 1], |glass| &glass.tech.rule_line);
        // Only what the tabs over the page don't lead to.
        let mvps = [BODY[0], FOOTER_Y + 8, p.width("MVPs") + 42, 26];
        super::glass::labelled(p, mvps, "MVPs", DbIcon::Skull, [false, true]);
        p.hit(mvps, Hit::Quick(MVPS), None);
        let x = mvps[0] + mvps[2] + 8;
        let words = "Hover any slot to inspect gear & cards.";
        let left = x + (close_button()[0] - x - p.width(words) - 34) / 2;
        self.picture(p, [left, FOOTER_Y + 8], 26, Some(Picture::Mob(PORING)), Some(DbIcon::Info), "");
        p.text(left + 34, FOOTER_Y + 15, words, TEXT);
        self.close_foot(p);
    }

    /// The button that warps; it says so while it's on its way, and where the player can't.
    pub(super) fn warp_button(&self, p: &mut Parts<Hit>, rect: [i32; 4], act: &db_page_view::Act, label: &str, hit: Hit) {
        let busy = self.client.act_busy(&act.key);
        if busy {
            p.glass_button(rect, false, false, false, false);
            p.centred(rect, "...", WHITE, true);
        } else if !act.enabled {
            p.glass_button(rect, false, false, false, false);
            p.centred(rect, "no warp", HINT, false);
            p.parts.push(Part { rect, look: None, hit: None, tip: Some(act.tooltip.clone()) });
        } else {
            super::glass::warp_face(p, rect, label, true);
            p.hit(rect, hit, Some(act.tooltip.clone()));
        }
    }

    /// A monster on its round ground, or the dark shape of one not fought yet.
    pub(super) fn portrait(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2], side: i32, (id, name): (u16, &str), fought: bool) {
        if !fought {
            p.piece([x, y, side, side], |glass| &glass.book.discs[1]);
            let w = art::title_width(p.font, "?", 20);
            self.words(p, [x + (side - w) / 2, y + (side - art::title_height(20)) / 2], side, 20, number(STEEL), "?");
            return;
        }
        p.piece([x, y, side, side], |glass| &glass.book.discs[0]);
        let inner = side * 7 / 10;
        self.picture(p, [x + (side - inner) / 2, y + (side - inner) / 2], inner, Some(Picture::Mob(id)), None, name);
    }
}

/// A monster's number and name, for its portrait.
pub fn id_name<'a>(id: &str, name: &'a str) -> (u16, &'a str) {
    (db_model::atoi(id).max(0) as u16, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(cards: [u32; 4]) -> InventoryItem {
        InventoryItem { id: 2301, cards, ..Default::default() }
    }

    #[test]
    fn the_page_fits_its_body() {
        let within = |[x, y, w, h]: [i32; 4], [ox, oy, ow, oh]: [i32; 4]| x >= ox && y >= oy && x + w <= ox + ow && y + h <= oy + oh;
        for panel in [GEAR, STATS] {
            assert!(within(panel, BODY));
        }
        let hall = [MIDDLE[0], HALL_Y, MIDDLE[1], BOOK_HALL[1] as i32];
        for part in [SHOW, OPEN, hall] {
            assert!(within(part, GEAR), "{part:?}");
        }
        for part in [LIFE, MET, NEXT, NEXT_WARP] {
            assert!(within(part, STATS), "{part:?}");
        }
        const { assert!(MET[1] + MET[3] <= COMBAT_Y && COMBAT_Y + 25 + 2 * TILE[1] + 8 <= NEXT_Y) };
        for n in 0..6 {
            let [x, y] = node_at(n);
            assert!(x - NODE / 2 > STATS[0] && x + NODE / 2 < LIFE[0] && y - NODE / 2 > STATS[1] + HEAD_H && y + NODE / 2 + 6 < COMBAT_Y);
        }
        const { assert!(HALL_Y + BOOK_HALL[1] as i32 <= LOW_Y && TURN_Y + 24 <= LEGEND_Y && LEGEND_Y + BOOK_TAG[1] as i32 <= LOW_Y) };
    }

    #[test]
    fn every_layer_has_its_slots_over_the_low_bar() {
        let bits = |layer: usize| slot_places(layer).iter().fold(0, |bits, ((bit, ..), _)| bits | bit);
        assert_eq!([0, 1].map(|layer| slot_places(layer).len()), [10, 10]);
        assert_eq!(bits(0), crate::equipment::GENERAL_PIECES);
        assert_eq!(bits(1), crate::equipment::COSTUME_PIECES);
        // As Alt+Q: the top headgear beside the middle one, the weapon beside the shield.
        let names: Vec<&str> = slot_places(0).iter().map(|((_, name, _), _)| *name).collect();
        assert_eq!(names[..6], ["Top Head", "Mid Head", "Low Head", "Armor", "R. Hand", "L. Hand"]);
        for (_, [x, y, w, h]) in (0..2).flat_map(slot_places) {
            assert!(y >= GEAR[1] + HEAD_H && y + h + NAME_GAP + SMALL_H <= LOW_Y);
            assert!(x + w + 4 <= MIDDLE[0] + 26 || x >= MIDDLE[0] + MIDDLE[1] - 26);
        }
    }

    #[test]
    fn a_pieces_marks_are_its_cards_its_empty_slots_and_its_enchants() {
        assert_eq!(pips(&piece([4001, 0, 0, 4700]), 2), [Pip::Card(4001), Pip::Empty, Pip::Enchant(4700)]);
        assert!(pips(&piece([0; 4]), 0).is_empty());
        // A forged piece: the maker's name, not cards.
        assert!(pips(&piece([0xFF, 0x0501, 7, 0]), 3).is_empty());
    }

    #[test]
    fn a_slots_metal_goes_by_how_far_the_piece_is_refined() {
        assert_eq!([0, 1, 9, 10, 14, 15, 20].map(metal), [None, Some(0), Some(0), Some(1), Some(1), Some(2), Some(2)]);
    }

    #[test]
    fn the_webs_edge_is_the_next_hundred() {
        assert_eq!([[1; 6], [33; 6], [100; 6], [535, 480, 367, 381, 534, 496], [0; 6]].map(web_edge), [10, 50, 100, 600, 10]);
        assert_eq!([[8, 3, 3, 9, 3, 4], [1; 6]].map(best_stat), [Some(3), None]);
        assert_eq!(grouped(156_320), "156,320");
        assert_eq!((share([5, 10]), share([5, 0]), share([20, 10])), (0.5, 0.0, 1.0));
    }
}
