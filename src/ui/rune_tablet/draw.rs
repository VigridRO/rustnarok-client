//! How the Rune Tablet looks.

use std::collections::HashMap;
use std::time::Instant;

use rustnarok_client::lua::ItemInfo;
use rustnarok_client::lua::rune::{CERTAIN, MOST_LEVEL};
use rustnarok_client::net::RuneRequest;
use rustnarok_client::text::Font;

use super::*;
use crate::glass::{self, GOLD_TEXT, HEAVY_TEXT, MUTED, TEXT, shadowed};
use crate::item_card::BLUE;
use crate::window::{Chrome, tooltip_lines};
use crate::{Layer, offset};

const TITLE: &str = "RUNE TABLET";
const GOLD: [u8; 3] = [0xF6, 0xCE, 0x72];
const STEEL: [u8; 3] = [0xB8, 0xC8, 0xDC];

/// What a frame is drawn with.
#[derive(Clone, Copy)]
pub struct Look<'a, 'f> {
    pub chrome: &'a Chrome,
    pub glass: &'a glass::Assets,
    pub icons: &'a HashMap<String, Option<Texture>>,
    pub items: &'f HashMap<u32, ItemInfo>,
    pub font: &'f Font,
    pub pointer: [f32; 2],
    pub now: Instant,
}

/// A chance of `CERTAIN` as a percent, with a decimal only where it has one.
fn percent(chance: u32) -> String {
    let tenths = chance.min(CERTAIN) / 100;
    if tenths.is_multiple_of(10) { format!("{}%", tenths / 10) } else { format!("{}.{}%", tenths / 10, tenths % 10) }
}

/// A count short enough to go under its icon.
fn short(count: u32) -> String {
    if count > 9999 { "9999+".to_owned() } else { count.to_string() }
}

/// A rune's name and its kind, which the data puts in brackets at the end: "Doubtful Components(Melee)".
fn split_name(name: &str) -> (&str, &str) {
    match name.strip_suffix(')').and_then(|name| name.rsplit_once('(')) {
        Some((name, kind)) if !name.trim().is_empty() => (name.trim(), kind.trim()),
        _ => (name, ""),
    }
}

impl<'a> Look<'a, '_> {
    fn words(&self, layer: &mut Layer<'a>, text: &str, place: [f32; 2], room: f32, color: [u8; 3], bold: bool) {
        let shown = if bold { glass::fit_bold(self.font, text, room) } else { glass::fit_text(text, room, self.font) };
        shadowed(layer, shown, place, color, bold);
    }

    fn centred(&self, layer: &mut Layer<'a>, text: &str, corner: [f32; 2], size: [f32; 2], color: [u8; 3], bold: bool) {
        shadowed(layer, text.to_owned(), glass::centred_text(self.font, corner, size, text, bold), color, bold);
    }

    fn pill(&self, layer: &mut Layer<'a>, text: &str, place: [f32; 2], color: [u8; 3]) -> f32 {
        let width = (self.font.label_width(text, true) + 16.0).ceil();
        self.glass.item_card.pill(color).draw(layer, place, [width, 18.0]);
        self.centred(layer, text, place, [width, 18.0], color, true);
        width
    }

    fn picture(&self, layer: &mut Layer<'a>, picture: &Picture, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        if let Some(texture) = self.icons.get(&picture.key()).and_then(Option::as_ref) {
            layer.sprites.push((texture, [x, y], [w, h]));
        }
    }

    /// An item in its slot.
    fn item(&self, layer: &mut Layer<'a>, id: u32, place: [f32; 2], side: f32, lit: bool) {
        (if lit { &self.glass.slot_cyan } else { &self.glass.slot }).draw(layer, place, [side; 2]);
        let path = self.items.get(&id).map(|info| inventory::icon_path(info, true));
        if let Some(icon) = path.and_then(|path| self.icons.get(&path)).and_then(Option::as_ref) {
            let at = [0, 1].map(|axis| place[axis] + ((side - icon.size[axis]) * 0.5).floor());
            layer.sprites.push((icon, at, icon.size));
        }
    }

    fn name(&self, id: u32) -> String {
        self.items.get(&id).map_or_else(|| format!("Item {id}"), |info| info.name(true).to_owned())
    }

    fn card(&self, layer: &mut Layer<'a>, corner: [f32; 2], size: [f32; 2], title: &str) {
        self.glass.item_card.effect.draw(layer, corner, size);
        if !title.is_empty() {
            let dot = &self.glass.tech.bullet_diamond;
            layer.sprites.push((dot, offset(corner, [10.0, 9.0]), dot.size));
            shadowed(layer, title.to_owned(), offset(corner, [22.0, 5.0]), GOLD_TEXT, true);
        }
    }

    fn button(&self, layer: &mut Layer<'a>, corner: [f32; 2], [w, h]: [f32; 2], label: &str, primary: bool, enabled: bool) {
        if primary && enabled {
            self.glass.draw_glow(layer, corner, [w, h]);
        }
        let over = contains(corner, [w, h], self.pointer);
        glass::draw_label_button(layer, self.glass, self.font, corner, [w, h], label, primary, enabled, over);
    }
}

impl Window {
    pub fn draw<'a>(&'a self, layer: &mut Layer<'a>, tooltip: &mut Layer<'a>, look: Look<'a, '_>) {
        let (glass, font) = (look.glass, look.font);
        let at = |local: [f32; 2]| self.frame.at(local);
        glass.draw_solid(layer, at([0.0, 8.0]), [SIZE[0], SIZE[1] - 8.0]);
        glass.tech.draw_closing_frame(layer, glass, at([0.0; 2]), SIZE, TITLE, font.ui_bold_width(TITLE), look.pointer);
        glass.item_card.draw_corners(layer, at([0.0; 2]), SIZE);
        let hit = self.hit(look.pointer);
        for (n, (page, name)) in Page::ALL.into_iter().enumerate() {
            let corner = at([PAGE[0] + n as f32 * PAGE_PITCH, PAGE[1]]);
            glass::draw_tab(layer, glass, font, corner, [PAGE[2], PAGE[3]], name, page == self.page, hit == Some(Hit::Page(page)));
        }
        for (category, name, [x, y, w, h]) in self.category_boxes() {
            let (open, over) = (category == self.category, hit == Some(Hit::Category(category)));
            (if open { &glass.tech.btn_primary } else { &glass.tech.btn_secondary })[usize::from(over)].draw(layer, at([x, y]), [w, h]);
            let color = if open {
                TEXT
            } else if over {
                GOLD_TEXT
            } else {
                MUTED
            };
            look.centred(layer, name, at([x, y]), [w, h], color, open);
        }
        self.draw_list(layer, look, hit);
        match self.page {
            Page::Sets => self.draw_set(layer, look, hit),
            Page::Runes => self.draw_rune(layer, look, hit),
            Page::Decompose => self.draw_decompose(layer, look, hit),
        }
        // The worn set, and how the last request went.
        layer.sprites.push((&glass.tech.line_slate, at([LIST[0], FOOT]), [RIGHT - LIST[0], 1.0]));
        let worn = self.worn.and_then(|(category, id)| {
            let (set, owned) = (self.tables.as_ref()?.sets.get(&id)?, self.owned.get(&category));
            let level = owned.and_then(|owned| owned.sets.get(&id)).map_or(0, |set| set.0);
            let active = set.runes().filter(|rune| owned.is_some_and(|owned| owned.runes.contains(rune))).count();
            Some(format!("{} +{level} · {active}/{} runes", set.name, set.runes().count()))
        });
        shadowed(layer, "Equipped:".to_owned(), at([LIST[0], FOOT + 11.0]), MUTED, false);
        let left = LIST[0] + font.width("Equipped: ").ceil() + 4.0;
        look.words(layer, worn.as_deref().unwrap_or("none"), at([left, FOOT + 11.0]), 330.0, if worn.is_some() { BLUE } else { MUTED }, worn.is_some());
        if let Some((words, color)) = &self.note {
            let words = glass::fit_bold(font, words, 340.0);
            shadowed(layer, words.clone(), at([RIGHT - font.ui_bold_width(&words).ceil(), FOOT + 11.0]), *color, true);
        }
        if self.asked.is_none() {
            self.draw_tips(tooltip, look, hit);
        }
    }

    fn draw_list<'a>(&'a self, layer: &mut Layer<'a>, look: Look<'a, '_>, hit: Option<Hit>) {
        let glass = look.glass;
        let Some(tables) = &self.tables else { return };
        for (id, [x, y, w, h]) in self.shown() {
            let [x, y] = self.frame.at([x, y]);
            let (open, over) = (id == self.picked(), hit == Some(Hit::Row(id)));
            (if open { &glass.guide.open_card } else { &glass.tech.btn_secondary[usize::from(over)] }).draw(layer, [x, y], [w, h]);
            let (name, words, color) = match self.page {
                Page::Sets => {
                    let Some(set) = tables.sets.get(&id) else { continue };
                    let level = self.level(id);
                    look.picture(layer, &Picture::new("runeset", &set.picture, level.is_some(), Some(SMALL_EMBLEM)), [x + 5.0, y + 2.0], SMALL_EMBLEM);
                    let [active, all] = self.active(set);
                    let worn = self.worn.is_some_and(|(_, worn)| worn == id);
                    let state = match level {
                        Some((level, _)) if worn => format!("+{level} · {active}/{all} runes · on"),
                        Some((level, _)) => format!("+{level} · {active}/{all} runes"),
                        None => format!("Not active · {active}/{all} runes"),
                    };
                    let color = match level {
                        Some(_) if worn => GOLD,
                        Some(_) => BLUE,
                        None => MUTED,
                    };
                    (set.name.clone(), state, color)
                }
                Page::Runes => {
                    let Some(rune) = tables.runes.get(&id) else { continue };
                    let active = self.has_rune(id);
                    look.picture(layer, &Picture::new("rune_icon", &rune.picture, active, None), [x + 5.0, y + 4.0], [35.0; 2]);
                    let (name, kind) = split_name(&rune.name);
                    let state = if active { "Active" } else { "Not active" };
                    let words = if kind.is_empty() { state.to_owned() } else { format!("{kind} · {}", state.to_lowercase()) };
                    (name.to_owned(), words, if active { BLUE } else { MUTED })
                }
                Page::Decompose => {
                    let Some(item) = self.stacks.iter().find(|item| u32::from(item.index) == id) else { continue };
                    look.item(layer, item.id, [x + 5.0, y + 4.0], 36.0, false);
                    (look.name(item.id), format!("{} carried", item.amount), MUTED)
                }
            };
            look.words(layer, &name, [x + 47.0, y + 6.0], w - 54.0, if open || over { GOLD_TEXT } else { TEXT }, true);
            look.words(layer, &words, [x + 47.0, y + 24.0], w - 54.0, color, false);
        }
        if self.rows().is_empty() {
            let words = if self.page == Page::Decompose { ["You carry nothing that", "can be decomposed."] } else { ["Nothing to show here.", ""] };
            for (n, line) in words.into_iter().enumerate() {
                look.centred(layer, line, self.frame.at([LIST[0], LIST[1] + 60.0 + n as f32 * LINE]), [LIST_WIDTH, LINE], MUTED, false);
            }
        }
        glass::draw_scroll_bar(layer, glass, &self.bar());
    }

    fn draw_set<'a>(&'a self, layer: &mut Layer<'a>, look: Look<'a, '_>, hit: Option<Hit>) {
        let Some((tables, set)) = self.tables.as_ref().zip(self.set()) else { return };
        let glass = look.glass;
        let at = |local: [f32; 2]| self.frame.at(local);
        let level = self.level(self.set);
        let ready = self.ready(look.now);
        look.card(layer, at([SET_CARD[0], SET_CARD[1]]), [SET_CARD[2], SET_CARD[3]], "");
        if level.is_some() {
            let glow = glass.item_card.glow(BLUE);
            layer.sprites.push((glow, at([EMBLEM[0] - 6.0, EMBLEM[1]]), [EMBLEM[2] + 12.0, EMBLEM[3]]));
        }
        look.picture(layer, &Picture::new("runeset", &set.picture, level.is_some(), None), at([EMBLEM[0], EMBLEM[1]]), [EMBLEM[2], EMBLEM[3]]);
        look.words(layer, &set.name, at([SET_TEXT, 92.0]), RIGHT - SET_TEXT - 12.0, GOLD_TEXT, true);
        let [active, all] = self.active(set);
        let mut x = SET_TEXT;
        x += match level {
            Some((level, _)) => look.pill(layer, &format!("+{level}"), at([x, 112.0]), BLUE),
            None => look.pill(layer, "NOT ACTIVE", at([x, 112.0]), STEEL),
        } + 6.0;
        x += look.pill(layer, &format!("{active}/{all} RUNES"), at([x, 112.0]), if active == all { crate::item_card::GOOD } else { STEEL }) + 6.0;
        if self.wears() {
            look.pill(layer, "EQUIPPED", at([x, 112.0]), GOLD);
        }
        for (rune, [x, y, side, _]) in self.rune_boxes() {
            let lit = self.has_rune(rune);
            let place = at([x, y]);
            (if hit == Some(Hit::Rune(rune)) {
                &glass.slot_hover
            } else if lit {
                &glass.slot_cyan
            } else {
                &glass.slot
            })
            .draw(layer, place, [side; 2]);
            if let Some(row) = tables.runes.get(&rune) {
                look.picture(layer, &Picture::new("rune_icon", &row.picture, lit, None), offset(place, [2.0, 2.0]), [35.0; 2]);
            }
        }
        // What an upgrade's chance is, and how the failures so far helped it.
        let (words, color) = match level {
            None => ("Activate it with the materials below.".to_owned(), MUTED),
            Some((level, _)) if level >= MOST_LEVEL => ("It's at its highest level.".to_owned(), GOLD),
            Some((level, failures)) => {
                let upgrade = set.upgrades.get(usize::from(level)).cloned().unwrap_or_default();
                let more = if failures == 0 { format!("+{} per failure", percent(upgrade.per_failure)) } else { format!("{failures} failed so far") };
                (format!("Success {} · {more}", percent(upgrade.chance_after(failures))), BLUE)
            }
        };
        look.words(layer, &words, at([SET_TEXT, 190.0]), RIGHT - SET_TEXT - 12.0, color, false);
        if let Some((label, _, can)) = self.main() {
            look.button(layer, at([MAIN[0], MAIN[1]]), [MAIN[2], MAIN[3]], &label, true, can && ready);
        }
        look.button(layer, at([WEAR[0], WEAR[1]]), [WEAR[2], WEAR[3]], if self.wears() { "UNEQUIP" } else { "EQUIP" }, false, level.is_some() && ready);

        look.card(layer, at([EFFECTS[0], EFFECTS[1]]), [EFFECTS[2], EFFECTS[3]], "EFFECTS");
        for (n, (line, kind)) in self.lines.iter().skip(self.first_line).take(EFFECT_LINES).enumerate() {
            let y = EFFECTS[1] + CARD_TOP + n as f32 * LINE;
            let (left, color, bold) = match kind {
                Line::Needs(on) => (12.0, if *on { crate::item_card::GOOD } else { STEEL }, true),
                Line::Does(on) => (22.0, if *on { TEXT } else { MUTED }, false),
            };
            shadowed(layer, line.clone(), at([EFFECTS[0] + left, y]), color, bold);
        }
        glass::draw_scroll_bar(layer, glass, &self.line_bar());

        let title = match level {
            None => "TO ACTIVATE".to_owned(),
            Some((level, _)) if level >= MOST_LEVEL => "MATERIALS".to_owned(),
            Some((level, _)) => format!("TO REACH +{}", level + 1),
        };
        self.draw_costs(layer, look, COSTS, &title, "Nothing more to pay.");

        look.card(layer, at([REWARDS[0], REWARDS[1]]), [REWARDS[2], REWARDS[3]], "COLLECTION REWARDS");
        let (next, can) = self.next_reward();
        for (slot, item, [x, y, side, _]) in self.reward_boxes() {
            let place = at([x, y]);
            let (claimed, claimable) = (slot <= self.claimed(), slot == next && can);
            if claimable {
                glass.draw_glow(layer, place, [side; 2]);
            }
            look.item(layer, item, place, side, claimable);
            if claimed {
                layer.sprites.push((&glass.tech.dark_veil, offset(place, [2.0; 2]), [side - 4.0; 2]));
                let tick = &glass.guide.check;
                layer.sprites.push((tick, [0, 1].map(|axis| place[axis] + ((side - tick.size[axis]) * 0.5).floor()), tick.size));
            } else if !claimable {
                layer.sprites.push((&glass.tech.dark_veil, offset(place, [2.0; 2]), [side - 4.0; 2]));
            }
        }
        let boxes = self.reward_boxes();
        let left = REWARD[0] + boxes.len() as f32 * REWARD_PITCH + 4.0;
        let words = if boxes.is_empty() {
            "This set has none."
        } else if next == 0 {
            "All claimed."
        } else if can {
            "Click the lit one."
        } else {
            &self.reward_needs(next)
        };
        look.words(layer, words, at([left, REWARD[1] + 11.0]), RIGHT - left - 8.0, if can { GOLD } else { MUTED }, false);
    }

    /// What reward `slot` waits for.
    fn reward_needs(&self, slot: u8) -> String {
        match reward_runes(slot) {
            _ if self.level(self.set).is_none() => "Needs this set active".to_owned(),
            0 => "Claim the ones before it first".to_owned(),
            runes => format!("Needs {runes} runes active"),
        }
    }

    fn draw_costs<'a>(&'a self, layer: &mut Layer<'a>, look: Look<'a, '_>, [x, y, w, h]: [f32; 4], title: &str, none: &str) {
        let at = |local: [f32; 2]| self.frame.at(local);
        look.card(layer, at([x, y]), [w, h], title);
        let costs = self.cost_boxes();
        if costs.is_empty() {
            look.words(layer, none, at([x + 22.0, y + CARD_TOP + 4.0]), w - 34.0, MUTED, false);
        }
        for ((item, amount), [x, y, side, _]) in costs {
            let have = self.carried.get(&item).copied().unwrap_or(0);
            let enough = have >= amount;
            look.item(layer, item, at([x, y]), side, enough);
            let words = format!("{}/{amount}", short(have));
            let left = x + ((side - look.font.width(&words)) * 0.5).floor();
            shadowed(layer, words, at([left, y + side + 2.0]), if enough { crate::item_card::GOOD } else { HEAVY_TEXT }, false);
        }
    }

    fn draw_rune<'a>(&'a self, layer: &mut Layer<'a>, look: Look<'a, '_>, hit: Option<Hit>) {
        let Some(tables) = &self.tables else { return };
        let Some(rune) = tables.runes.get(&self.rune) else { return };
        let at = |local: [f32; 2]| self.frame.at(local);
        let active = self.has_rune(self.rune);
        look.card(layer, at([RUNE_CARD[0], RUNE_CARD[1]]), [RUNE_CARD[2], RUNE_CARD[3]], "");
        look.picture(layer, &Picture::new("rune", &rune.picture, active, None), at([PICTURE[0], PICTURE[1]]), [PICTURE[2], PICTURE[3]]);
        for (n, line) in wrap(look.font, &rune.name, RIGHT - RUNE_TEXT - 24.0, 2).into_iter().enumerate() {
            shadowed(layer, line, at([RUNE_TEXT, 95.0 + n as f32 * LINE]), GOLD_TEXT, true);
        }
        look.pill(layer, if active { "ACTIVE" } else { "NOT ACTIVE" }, at([RUNE_TEXT, 130.0]), if active { BLUE } else { STEEL });
        shadowed(layer, "PART OF".to_owned(), at([RUNE_TEXT, 157.0]), MUTED, true);
        for (id, [x, y, w, h]) in self.set_boxes() {
            let over = hit == Some(Hit::Set(id));
            look.glass.tech.cell[usize::from(over)].draw(layer, at([x, y]), [w, h]);
            let name = tables.sets.get(&id).map_or("", |set| set.name.as_str());
            look.words(layer, name, at([x + 9.0, y + 4.0]), w - 18.0, if over { GOLD_TEXT } else { TEXT }, false);
        }
        if let Some((label, _, can)) = self.main() {
            look.button(layer, at([RUNE_MAIN[0], RUNE_MAIN[1]]), [RUNE_MAIN[2], RUNE_MAIN[3]], &label, true, can && self.ready(look.now));
        }
        self.draw_costs(layer, look, RUNE_COSTS, "TO ACTIVATE", "This rune is active already.");
    }

    fn draw_decompose<'a>(&'a self, layer: &mut Layer<'a>, look: Look<'a, '_>, hit: Option<Hit>) {
        let at = |local: [f32; 2]| self.frame.at(local);
        look.card(layer, at([ITEM_CARD[0], ITEM_CARD[1]]), [ITEM_CARD[2], ITEM_CARD[3]], "");
        look.card(layer, at([GIVES[0], GIVES[1]]), [GIVES[2], GIVES[3]], "WHAT IT MAY GIVE");
        look.card(layer, at([GAVE[0], GAVE[1]]), [GAVE[2], GAVE[3]], "LAST RESULT");
        for ((item, amount), [x, y, side, _]) in self.gave_boxes() {
            look.item(layer, item, at([x, y]), side, true);
            let words = format!("x{amount}");
            let left = x + ((side - look.font.width(&words)) * 0.5).floor();
            shadowed(layer, words, at([left, y + side + 2.0]), GOLD_TEXT, false);
        }
        if self.gave.is_empty() {
            look.words(layer, "Nothing yet.", at([GAVE[0] + 22.0, GAVE[1] + CARD_TOP + 4.0]), 300.0, MUTED, false);
        }
        let Some(stack) = self.stack() else {
            look.words(layer, "Pick an item on the left to turn it into rune materials.", at([ITEM_CARD[0] + 14.0, ITEM_CARD[1] + 14.0]), 450.0, MUTED, false);
            return;
        };
        look.item(layer, stack.id, at([274.0, 98.0]), 40.0, true);
        look.words(layer, &look.name(stack.id), at([MODE[0], 100.0]), RIGHT - MODE[0] - 14.0, GOLD_TEXT, true);
        look.words(layer, &format!("{} carried", stack.amount), at([MODE[0], 120.0]), 300.0, MUTED, false);
        for (mode, takes, [x, y, w, h]) in self.mode_boxes() {
            let label = if takes == 1 { "ONE AT A TIME".to_owned() } else { format!("{takes} AT ONCE") };
            glass::draw_tab(layer, look.glass, look.font, at([x, y]), [w, h], &label, mode == self.mode, hit == Some(Hit::Mode(mode)));
        }
        for (output, [x, y, side, _]) in self.give_boxes() {
            look.item(layer, output.item, at([x, y]), side, false);
            look.words(layer, &look.name(output.item), at([x + side + 10.0, y + 2.0]), 380.0, TEXT, true);
            let [least, most] = output.amount;
            let amount = if least == most { format!("x{least}") } else { format!("x{least} to {most}") };
            look.words(layer, &format!("{amount} · {} chance", percent(output.chance)), at([x + side + 10.0, y + 19.0]), 380.0, MUTED, false);
        }
        if let Some((label, _, can)) = self.main() {
            look.button(layer, at([BREAK[0], BREAK[1]]), [BREAK[2], BREAK[3]], &label, true, can && self.ready(look.now));
        }
    }

    /// What's under the pointer, by name.
    fn draw_tips<'a>(&'a self, tooltip: &mut Layer<'a>, look: Look<'a, '_>, hit: Option<Hit>) {
        let mut lines: Vec<Vec<([u8; 3], String)>> = Vec::new();
        let place = offset(look.pointer, [16.0, 10.0]);
        if let Some(Hit::Reward(slot)) = hit {
            let item = self.reward_boxes().into_iter().find(|&(own, ..)| own == slot).map_or(0, |(_, item, _)| item);
            lines.push(vec![(GOLD_TEXT, look.name(item))]);
            let (next, can) = self.next_reward();
            let words = if slot <= self.claimed() {
                "Claimed".to_owned()
            } else if slot == next && can {
                "Click to claim it".to_owned()
            } else if slot == next {
                self.reward_needs(slot)
            } else {
                "Claim the ones before it first".to_owned()
            };
            lines.push(vec![(MUTED, words)]);
        } else if let Some(Hit::Rune(rune)) = hit {
            let name = self.tables.as_ref().and_then(|tables| tables.runes.get(&rune)).map_or(String::new(), |rune| rune.name.clone());
            lines.push(vec![(GOLD_TEXT, name)]);
            lines.push(vec![(MUTED, (if self.has_rune(rune) { "Active" } else { "Not active. Click to see it." }).to_owned())]);
        } else if self.page != Page::Decompose
            && let Some((item, amount)) = self.item_at(look.pointer)
        {
            lines.push(vec![(GOLD_TEXT, look.name(item))]);
            lines.push(vec![(MUTED, format!("{} of {amount}", self.carried.get(&item).copied().unwrap_or(0)))]);
        }
        if !lines.is_empty() {
            tooltip_lines(tooltip, look.chrome, look.font, &lines, place);
        }
    }

    /// The question over the window: a window piece of its own.
    pub fn draw_question<'a>(&'a self, layer: &mut Layer<'a>, look: Look<'a, '_>) {
        let (Some(asked), glass) = (self.asked, look.glass) else { return };
        let at = |local: [f32; 2]| self.frame.at(local);
        layer.sprites.push((&glass.tech.dark_veil, at([6.0, 40.0]), [SIZE[0] - 12.0, SIZE[1] - 48.0]));
        let (corner, size) = (at([ASK[0], ASK[1]]), [ASK[2], ASK[3]]);
        glass.draw_solid(layer, corner, size);
        glass.panel.draw(layer, corner, size);
        let named = |name: Option<&String>| name.cloned().unwrap_or_default();
        let tables = self.tables.as_deref();
        let set = |id: u32| named(tables.and_then(|tables| tables.sets.get(&id)).map(|set| &set.name));
        let (title, about, warning) = match asked {
            RuneRequest::ActivateSet { set: id, .. } => ("ACTIVATE THIS SET?", set(id), "Its materials will be used up."),
            RuneRequest::Upgrade { set: id, .. } => ("UPGRADE THIS SET?", set(id), "Each try uses up the materials, a failed one too."),
            RuneRequest::Activate { rune, .. } => {
                ("ACTIVATE THIS RUNE?", named(tables.and_then(|tables| tables.runes.get(&rune)).map(|rune| &rune.name)), "Its materials will be used up.")
            }
            RuneRequest::Decompose { item, .. } => {
                let takes = self.recipe().map_or(1, |recipe| recipe.takes);
                ("DECOMPOSE THIS ITEM?", format!("{takes} x {}", look.name(item)), "It can't be brought back.")
            }
            _ => ("GO ON?", String::new(), ""),
        };
        look.centred(layer, title, offset(corner, [0.0, 16.0]), [size[0], LINE], GOLD_TEXT, true);
        look.centred(layer, &glass::fit_bold(look.font, &about, size[0] - 30.0), offset(corner, [0.0, 42.0]), [size[0], LINE], TEXT, true);
        look.centred(layer, warning, offset(corner, [0.0, 66.0]), [size[0], LINE], MUTED, false);
        look.button(layer, at([YES[0], YES[1]]), [YES[2], YES[3]], "YES", true, true);
        look.button(layer, at([NO[0], NO[1]]), [NO[2], NO[3]], "NO", false, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_runes_kind_off_its_name() {
        assert_eq!(split_name("Doubtful Components(Melee)"), ("Doubtful Components", "Melee"));
        assert_eq!(split_name("Automatic Armor A"), ("Automatic Armor A", ""));
        assert_eq!(split_name("(Odd)"), ("(Odd)", ""));
    }

    #[test]
    fn writes_chances() {
        assert_eq!([100, 1000, 10_000, 12_500, 100_000, 200_000].map(percent), ["0.1%", "1%", "10%", "12.5%", "100%", "100%"]);
        assert_eq!([0, 9999, 10_000].map(short), ["0", "9999", "9999+"]);
    }
}
