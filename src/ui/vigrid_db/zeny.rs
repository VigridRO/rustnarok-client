//! Farming's Zeny part: the monsters that bring this player most Zeny a kill (what they give themselves, and their loot
//! sold to an NPC), and the open one with its loot, its map and the way there.

use super::art::Picture;
use super::farming::UNDER;
use super::glass::{badge, bar, heading_line, labelled, number, pill, segments};
use super::home::grouped;
use super::leveling::element_rgb;
use super::*;
use crate::glass::{BOOK_CIRCLE, BOOK_GROVE, DbIcon};
use crate::vigrid::db_handbook::{self as handbook, Rich};

const LIST: [i32; 4] = [UNDER[0], UNDER[1], 560, UNDER[3]];
const CARD: [i32; 4] = [LIST[0] + LIST[2] + 12, UNDER[1], UNDER[2] - LIST[2] - 12, UNDER[3]];
/// Where the wheel is over the card, not the list.
pub const SPLIT: f32 = (CARD[0] - 6) as f32;
/// The lists: a word for each, the server's name of it, and its heading. The last one only where it knows them.
const LISTS: [[&str; 3]; 3] = [
    ["SAFE FOR ME", "zeny safe", "MOST ZENY A KILL YOU CAN BEAT"],
    ["ALL MONSTERS", "zeny", "MOST ZENY A KILL"],
    ["MVP", "zeny mvp", "MOST ZENY A KILL, MVPS"],
];
const HEAD_H: i32 = 40;
const ROW: i32 = 76;
const FIT: usize = ((LIST[3] - HEAD_H - 2) / ROW) as usize;
const FACE: i32 = 54;
const WARP_W: i32 = 72;

/// The card's insides, from its top: the numbers, the loot, and the map.
const LEFT: i32 = CARD[0] + 18;
const WIDE: i32 = CARD[2] - 36;
const NUMBERS: [i32; 4] = [LEFT, CARD[1] + 146, WIDE, 58];
const LOOT_Y: i32 = NUMBERS[1] + NUMBERS[3] + 8;
const LOOT: i32 = 38;
const LOOTS: usize = 4;
const PLACE: [i32; 4] = [LEFT, LOOT_Y + 26 + LOOTS as i32 * LOOT + 10, WIDE, 86];
const STAND: i32 = 92;
const BUTTONS: [[i32; 4]; 2] = {
    let [x, y] = [PLACE[0] + PLACE[3] + 12, PLACE[1] + PLACE[3] - 32];
    let w = (PLACE[2] - PLACE[3] - 12 - 8) / 2;
    [[x, y, w, 32], [x + w + 8, y, w, 32]]
};

impl Window {
    /// The list as the server is asked for it.
    pub(super) fn zeny_page(&self) -> &'static str {
        LISTS[self.zeny_of][1]
    }

    fn zeny(&self) -> Option<(i32, bool, &[Rich])> {
        match self.reply(self.zeny_page())? {
            Reply::Zeny { overcharge, selected, mobs, .. } => Some((*overcharge, *selected, mobs)),
            _ => None,
        }
    }

    /// The server counts what the monsters give themselves, and lists the MVPs.
    fn whole_zeny(&self) -> bool {
        self.zeny_of == 2 || matches!(self.reply(self.zeny_page()), Some(Reply::Zeny { whole: true, .. }))
    }

    pub(super) fn riches(&self) -> &[Rich] {
        self.zeny().map_or(&[], |(_, _, mobs)| mobs)
    }

    /// The open monster and its place in the list: the player's pick, else the first.
    pub(super) fn open_rich(&self) -> Option<(usize, &Rich)> {
        let mobs = self.riches();
        let at = mobs.iter().position(|mob| mob.id == self.rich).unwrap_or(0);
        Some((at, mobs.get(at)?))
    }

    /// The first monster shown, how many fit, and the last one that can be first.
    pub(super) fn rich_view(&self) -> [usize; 3] {
        let last = self.riches().len().saturating_sub(FIT);
        [self.rich_top.min(last), FIT, last]
    }

    /// The right end of the page's top: the player's Overcharge, and which monsters are listed.
    pub(super) fn zeny_tools(&self, p: &mut Parts<Hit>, [right, y]: [i32; 2]) {
        let which: Vec<&str> = LISTS.iter().take(if self.whole_zeny() { 3 } else { 2 }).map(|list| list[0]).collect();
        segments(p, [right, y], &which, self.zeny_of, Hit::ZenyOf);
        let Some((overcharge, ..)) = self.zeny().filter(|(overcharge, ..)| *overcharge > 0) else { return };
        let words = format!("OC +{overcharge}%");
        let w = p.width(&words) + 16;
        let whole: i32 = which.iter().map(|word| p.bold_width(word) + 22).sum::<i32>() + 6;
        let rect = [right - whole - 10 - w, y + 4, w, 20];
        pill(p, [rect[0], rect[1]], &words, AMBER);
        p.parts.push(Part { rect, look: None, hit: None, tip: Some("Your Overcharge: what an NPC pays you more".into()) });
    }

    pub(super) fn zeny_part(&self, p: &mut Parts<Hit>, now: u64) {
        let [x, y, w, _] = LIST;
        p.plate(LIST, |glass| &glass.book.cards[0]);
        super::glass::emblem(p, [x + 10, y + 10]);
        p.bold(x + 36, y + 14, LISTS[self.zeny_of][2], SECTION_TITLE);
        let said = if self.whole_zeny() { "AVERAGE A KILL" } else { "LOOT ONLY" };
        pill(p, [x + w - 14 - p.width(said) - 16, y + 10], said, STEEL);
        p.piece([x + 10, y + HEAD_H - 4, w - 20, 1], |glass| &glass.tech.rule_line);
        let Some((overcharge, selected, mobs)) = self.zeny() else {
            self.guide_note(p, [x + 16, y + HEAD_H + 10], w - 32, self.zeny_page());
            return;
        };
        let Some((open, mob)) = self.open_rich() else {
            p.text(x + 16, y + HEAD_H + 10, "No monster here is safe for you yet. Try All Monsters.", HINT);
            return;
        };
        let [top, fit, _] = self.rich_view();
        let row_w = w - 16 - if mobs.len() > fit { 8 } else { 0 };
        for (shown, (i, mob)) in mobs.iter().enumerate().skip(top).take(fit).enumerate() {
            self.rich_row(p, [x + 8, y + HEAD_H + shown as i32 * ROW, row_w, ROW - 6], (i, mob), i == open, now);
        }
        bar(p, [x + w - 8, y + HEAD_H, fit as i32 * ROW - 6], [top, fit, mobs.len()]);
        self.rich_card(p, (open, mob), [overcharge, i32::from(selected)], now);
    }

    fn rich_row(&self, p: &mut Parts<Hit>, rect: [i32; 4], (i, mob): (usize, &Rich), open: bool, now: u64) {
        let [x, y, w, h] = rect;
        let warp = [x + w - 12 - WARP_W, y + (h - 30) / 2, WARP_W, 30];
        if open {
            p.plate(rect, |glass| &glass.book.chosen);
            p.piece([x + w - 14, y + 6, 8, 8], |glass| &glass.tech.dot_cyan);
        } else {
            let hovered = p.hovered(rect) && !p.hovered(warp);
            p.plate(rect, if hovered { |glass| &glass.book.cards[1] } else { |glass| &glass.book.cards[0] });
        }
        p.hit(rect, Hit::Rich(i), None);
        let rank = [x + 10, y + (h - 30) / 2, 38, 30];
        p.plate(
            rank,
            match i {
                0 => |glass| &glass.book.ranks[0],
                1 => |glass| &glass.book.ranks[1],
                2 => |glass| &glass.book.ranks[2],
                _ => |glass| &glass.book.ranks[3],
            },
        );
        p.centred(rank, &format!("#{}", i + 1), WHITE, true);
        let number_of = db_model::atoi(&mob.id).max(0) as u16;
        self.picture(p, [x + 56, y + (h - FACE) / 2], FACE, Some(Picture::Mob(number_of)), None, &mob.name);

        let zeny = format!("{} z", grouped(mob.worth));
        let right = warp[0] - 14;
        let zeny_w = art::title_width(p.font, &zeny, 16);
        // Of which the monster gives so much itself.
        let own = mob.own.map(|own| format!("{} z + loot", grouped(own))).unwrap_or_default();
        let top = if own.is_empty() { y + (h - art::title_height(16)) / 2 } else { y + 15 };
        self.words(p, [right - zeny_w, top], 140, 16, number(AMBER), &zeny);
        p.text(right - p.width(&own), y + 40, &own, HINT);
        let ends = right - zeny_w.max(p.width(&own));

        let left = x + 56 + FACE + 12;
        let room = ends - 12 - left;
        // A long name takes two lines.
        let lines = |size: i32| super::atlas::name_lines(&mob.name, room, &|piece| art::title_width(p.font, piece, size));
        let size = if lines(15).len() > 1 { 14 } else { 15 };
        let names = lines(size);
        let (tops, sub_y) = if names.len() > 1 { ([6, 24], 47) } else { ([14, 0], 41) };
        for (name, top) in names.iter().zip(tops) {
            self.words(p, [left, y + top], room, size, WHITE, name);
        }
        let act = handbook::warp_to(&mob.map);
        let note = self.client.act_note(&act.key, now);
        let (line, rgb) = if note.text.is_empty() || !open {
            (format!("Lv {} · {} · {}", mob.level, super::atlas::many(mob.count.into(), "spawn"), self.map_name(&mob.map)), HINT)
        } else {
            (note.text.clone(), if note.ok { OK } else { DANGER })
        };
        let shown = fit_words(&line, room, &|piece| p.width(piece));
        p.text(left, y + sub_y, &shown, rgb);
        if names.join(" ") != mob.name || shown != line {
            p.hit([left, y + 8, room, h - 16], Hit::Rich(i), Some(format!("{} · {line}", mob.name)));
        }
        self.warp(p, warp, mob, "WARP", Hit::RichWarp(i));
    }

    /// The Warp button to a monster's map, or why there's none.
    fn warp(&self, p: &mut Parts<Hit>, rect: [i32; 4], mob: &Rich, label: &str, hit: Hit) {
        self.warp_button(p, rect, &handbook::warp_to(&mob.map).allowed(mob.can_warp), label, hit);
    }

    fn rich_card(&self, p: &mut Parts<Hit>, (at, mob): (usize, &Rich), [overcharge, selected]: [i32; 2], now: u64) {
        let [x, y, w, _] = CARD;
        p.plate(CARD, |glass| &glass.book.hero);
        let [art_w, art_h] = BOOK_GROVE.map(|side| side as i32);
        p.piece([x + (w - art_w) / 2, y + 6, art_w, art_h], |glass| &glass.book.grove);
        let middle = x + (w - art_w) / 2 + art_w * 76 / 100;
        let [ring_w, ring_h] = BOOK_CIRCLE.map(|side| side as i32 / 2);
        let feet = y + 126;
        p.piece([middle - ring_w / 2, feet - ring_h / 2 - 4, ring_w, ring_h], |glass| &glass.book.circle);
        let id = db_model::atoi(&mob.id).max(0) as u16;
        self.standing(p, [middle - STAND / 2, feet - STAND], STAND, Some(id), &mob.name, now);
        p.hit([middle - STAND / 2, feet - STAND, STAND, STAND], Hit::RichMob, Some(format!("{}'s page", mob.name)));

        let room = middle - STAND / 2 - 4 - LEFT;
        pill(p, [LEFT, y + 18], &format!("#{} ZENY / KILL", at + 1), AMBER);
        // A long name goes smaller before it's cut.
        let size = [20, 17, 14].into_iter().find(|size| art::title_width(p.font, &mob.name, *size) <= room).unwrap_or(14);
        self.words(p, [LEFT, y + 46], room, size, WHITE, &mob.name);
        p.hit([LEFT, y + 44, room, 28], Hit::RichMob, Some(mob.name.clone()));
        let sub = p.fit(&format!("Lv {} · {} · {}", mob.level, mob.race, mob.element), room);
        p.text(LEFT, y + 78, &sub, HINT);
        // By level alone an MVP reads easy: its HP says more.
        let after = if self.zeny_of == 2 { LEFT } else { LEFT + badge(p, [LEFT, y + 104], mob.badge) + 6 };
        if mob.hp > 0 {
            pill(p, [after, y + 104], &format!("{} HP", grouped(mob.hp)), STEEL);
        }

        p.plate(NUMBERS, |glass| &glass.book.well);
        let paid = if overcharge > 0 { format!("NPC loot · OC +{overcharge}%") } else { "NPC loot".into() };
        let of_loot = "Its loot sold to an NPC: your chance at each drop, times what you're paid";
        let mut cells = vec![(mob.worth, "Zeny / kill", number(AMBER), "The average of many kills you make alone")];
        if let Some(own) = mob.own {
            let gives = if self.zeny_of == 2 { "What it gives you itself: anything from nothing to over twice this" } else { "What it gives you itself" };
            cells.extend([(own, "It gives", WHITE, gives), (mob.worth - own, paid.as_str(), WHITE, of_loot)]);
        } else {
            cells[0] = (mob.worth, paid.as_str(), number(AMBER), of_loot);
            cells.push((mob.base, "Base sell", WHITE, "The same with the drop table's own rates and plain prices"));
        }
        let wide = NUMBERS[2] / cells.len() as i32;
        let size = if cells.len() > 2 { 16 } else { 19 };
        for (n, (zeny, words, rgb, tip)) in cells.into_iter().enumerate() {
            let cell = [LEFT + n as i32 * wide, NUMBERS[1], wide, NUMBERS[3]];
            if n > 0 {
                p.piece([cell[0], cell[1] + 10, 1, cell[3] - 20], |glass| &glass.tech.line_slate);
            }
            let zeny = format!("{} z", grouped(zeny));
            let zeny_w = art::title_width(p.font, &zeny, size);
            self.words(p, [cell[0] + (wide - zeny_w) / 2, cell[1] + 9], wide, size, rgb, &zeny);
            p.text(cell[0] + (wide - p.width(words)) / 2, cell[1] + 37, words, HINT);
            p.parts.push(Part { rect: cell, look: None, hit: None, tip: Some(tip.into()) });
        }

        heading_line(p, [LEFT, LOOT_Y, WIDE], "KEY NPC LOOT");
        for (n, loot) in mob.loot.iter().take(LOOTS).enumerate() {
            let row = [LEFT, LOOT_Y + 26 + n as i32 * LOOT, WIDE, LOOT - 4];
            p.plate(row, if p.hovered(row) { |glass| &glass.book.cards[1] } else { |glass| &glass.book.cards[0] });
            p.plate([row[0] + 3, row[1] + 3, 28, 28], |glass| &glass.db.well);
            p.icon(row[0] + 5, row[1] + 5, 24, db_model::atoi(&loot.id).max(0) as u32);
            let price = format!("{} z", grouped(loot.price));
            let price_x = row[0] + WIDE - 10 - p.bold_width(&price);
            p.bold(price_x, row[1] + (row[3] - SMALL_H) / 2 + 1, &price, number(AMBER));
            let name = fit_px(&loot.name, price_x - row[0] - 50, &|piece| p.font.bold_width(piece).ceil() as i32);
            p.bold(row[0] + 40, row[1] + 3, &name, WHITE);
            p.text(row[0] + 40, row[1] + 17, &format!("{} drop", loot.rate), HINT);
            p.hit(row, Hit::RichLoot(n), (name != loot.name).then(|| loot.name.clone()));
        }
        self.rich_place(p, mob, selected != 0, now);
    }

    /// Its map, the way there, and its place on Vigrid Auto's target list.
    fn rich_place(&self, p: &mut Parts<Hit>, mob: &Rich, selected: bool, now: u64) {
        let [x, y, w, side] = PLACE;
        p.piece([x - 6, y - 7, w + 12, 1], |glass| &glass.tech.rule_line);
        p.plate([x, y, side, side], |glass| &glass.db.well);
        self.picture(p, [x + 3, y + 3], side - 6, Some(Picture::Globe(crate::navigation::map_key(&mob.map))), Some(DbIcon::Compass), "");
        p.hit([x, y, side, side], Hit::RichMap, Some("The map's page".into()));
        let left = x + side + 12;
        let mut right = x + w;
        if !mob.weak.is_empty() {
            let weak = format!("Weak: {}", mob.weak);
            right -= p.width(&weak) + 16;
            pill(p, [right, y], &weak, element_rgb(&mob.weak));
        }
        let code_w = p.link(left, y + 4, &mob.map, right - left - 28, Hit::RichMap);
        let copy = [left + code_w + 8, y + 3, 14, 14];
        p.piece(copy, |glass| &glass.item_card.copy);
        p.hit([copy[0] - 3, y, 20, 20], Hit::CopyId, Some("Copy the map's name".into()));

        let pin = handbook::pin(mob);
        let busy = self.client.act_busy(&pin.key) || self.client.retaking(self.zeny_page());
        let [warped, pinned] = [handbook::warp_to(&mob.map).key, pin.key.clone()].map(|key| self.client.act_note(&key, now));
        let own = Some(self.map_name(&mob.map)).filter(|name| *name != mob.map).unwrap_or_else(|| mob.map_name.clone());
        let place = [own, super::atlas::many(mob.count.into(), "spawn"), mob.respawn.clone()];
        let place = place.into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" · ");
        let (line, rgb) = if !pinned.text.is_empty() && !busy {
            match (pinned.ok, mob.pinned, selected) {
                (true, true, true) => ("Pinned: Auto hunts it".into(), OK),
                (true, true, false) => ("Pinned. Auto still fights everything".into(), OK),
                (true, false, _) => ("Off Auto's target list".into(), OK),
                (false, ..) => (pinned.text, DANGER),
            }
        } else if !warped.text.is_empty() {
            (warped.text, if warped.ok { OK } else { DANGER })
        } else {
            (place, HINT)
        };
        let shown = p.fit(&line, x + w - left);
        p.text(left, y + 28, &shown, rgb);
        if shown != line {
            p.parts.push(Part { rect: [left, y + 24, x + w - left, 20], look: None, hit: None, tip: Some(line) });
        }

        let at = self.riches().iter().position(|own| own.id == mob.id).unwrap_or(0);
        self.warp(p, BUTTONS[0], mob, "WARP HERE", Hit::RichWarp(at));
        let rect = BUTTONS[1];
        if mob.pinned {
            p.plate(rect, |glass| &glass.book.chosen);
        }
        if busy {
            p.glass_button(rect, false, false, false, false);
            p.centred(rect, "...", HINT, false);
            return;
        }
        if mob.pinned {
            let label_x = rect[0] + (rect[2] - p.bold_width(&pin.label) - 20) / 2;
            p.db_icon([label_x - 1, rect[1] + 8, 16, 16], DbIcon::Target);
            p.bold(label_x + 20, rect[1] + 10, &pin.label, SECTION_TITLE);
        } else {
            labelled(p, rect, &pin.label, DbIcon::Target, [false, true]);
        }
        let mode = "Auto fights every monster now: in its window, set Target Monsters to Selected to fight only the pinned ones";
        p.hit(rect, Hit::Pin, Some(if selected { pin.tooltip } else { format!("{}. {mode}", pin.tooltip) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_fits_its_body() {
        let [left, top, w, h] = UNDER;
        for [x, y, wide, high] in [LIST, CARD, NUMBERS, PLACE, BUTTONS[0], BUTTONS[1]] {
            assert!(x >= left && y >= top && x + wide <= left + w && y + high <= top + h);
        }
        const { assert!(PLACE[1] + PLACE[3] + 10 <= CARD[1] + CARD[3] && FIT >= 5 && HEAD_H + FIT as i32 * ROW <= LIST[3]) };
    }
}
