//! Leveling: how strong the player is, the maps in groups, and what the open one would be like for them.

use super::art::Picture;
use super::glass::{BODY, badge, bar, heading_line, number, pill};
use super::home::{grouped, id_name, share};
use super::*;
use crate::glass::{DbIcon, Tint};
use crate::vigrid::db_handbook::{self as handbook, Map, time_text};

const STRIP: [i32; 4] = [BODY[0], BODY[1], BODY[2], 66];
const LIST: [i32; 4] = [BODY[0], STRIP[1] + STRIP[3] + 10, 362, BODY[3] - STRIP[3] - 10];
const PAGE: [i32; 4] = [LIST[0] + LIST[2] + 20, LIST[1], BODY[2] - LIST[2] - 20, LIST[3]];
/// Where the wheel is over the page, not the list.
pub const SPLIT: f32 = (PAGE[0] - 10) as f32;
const HEAD_H: i32 = 28;
const CARD_H: i32 = 66;
const THUMB: i32 = 50;
const BANNER: [i32; 4] = [PAGE[0], PAGE[1], PAGE[2], 84];
const READING: [i32; 4] = [PAGE[0], BANNER[1] + BANNER[3] + 8, PAGE[2], 126];
const RECORD: [i32; 4] = [PAGE[0], READING[1] + READING[3] + 8, PAGE[2], 54];
const BUTTONS_Y: i32 = PAGE[1] + PAGE[3] - 34;
const HERE: [i32; 4] = [PAGE[0], RECORD[1] + RECORD[3] + 8, PAGE[2], BUTTONS_Y - 8 - RECORD[1] - RECORD[3] - 8];
const FACE: i32 = 56;
const FACES: i32 = 8;

/// A row of the list.
pub(super) enum MapRow<'a> {
    Head(&'static str),
    Map(&'a Map),
}

impl MapRow<'_> {
    fn height(&self) -> i32 {
        if matches!(self, Self::Head(_)) { HEAD_H } else { CARD_H }
    }
}

/// How many rows from `top` fit in `room` px.
fn fits(heights: &[i32], top: usize, room: i32) -> usize {
    let mut used = 0;
    let fit = |h: &&i32| {
        used += **h;
        used <= room
    };
    heights.iter().skip(top).take_while(fit).count()
}

impl Window {
    /// The list's rows, in their groups.
    pub(super) fn map_rows(&self) -> Vec<MapRow<'_>> {
        let Some((bands, maps)) = self.leveling() else { return Vec::new() };
        let groups = handbook::groups(bands, maps, self.client.level());
        groups.into_iter().flat_map(|(title, maps)| std::iter::once(MapRow::Head(title)).chain(maps.into_iter().map(MapRow::Map))).collect()
    }

    /// The open map: the player's pick, else the one that suits them best.
    pub(super) fn open_level(&self) -> Option<&Map> {
        let (_, maps) = self.leveling()?;
        maps.iter().find(|map| map.map == self.chosen(Section::Leveling)).or_else(|| handbook::best(maps, self.client.level()))
    }

    /// The first row shown, how many fit, and the last first row.
    pub(super) fn map_view(&self) -> [usize; 3] {
        let heights: Vec<i32> = self.map_rows().iter().map(MapRow::height).collect();
        let max = (0..heights.len()).find(|&top| top + fits(&heights, top, LIST[3]) >= heights.len()).unwrap_or(0);
        let top = self.choice_top.min(max);
        [top, fits(&heights, top, LIST[3]), max]
    }

    /// Opens a map in Leveling, its row in view.
    pub(super) fn show_level(&mut self, map: &str) {
        self.go_to(Section::Leveling);
        self.chosen.insert("Leveling", map.to_owned());
        let at = self.map_rows().iter().position(|row| matches!(row, MapRow::Map(own) if own.map == map)).unwrap_or(0);
        if at >= self.map_view()[1] {
            self.choice_top = at.saturating_sub(2);
        }
    }

    pub(super) fn leveling_page(&self, p: &mut Parts<Hit>, now: u64) {
        self.power_strip(p);
        let Some(open) = self.open_level() else {
            self.guide_note(p, [LIST[0] + 4, LIST[1] + 8], LIST[2], "leveling");
            return;
        };
        self.map_list(p, &open.map);
        p.piece([PAGE[0] - 10, LIST[1] + 4, 1, LIST[3] - 8], |glass| &glass.tech.line_slate);
        self.map_page(p, open, now);
    }

    fn power_strip(&self, p: &mut Parts<Hit>) {
        let [x, y, w, h] = STRIP;
        let me = &self.me;
        p.plate(STRIP, |glass| &glass.book.cards[0]);
        p.plate([x + 8, y + 7, 52, 52], |glass| &glass.db.well);
        let own = Picture::Me(self.gallery.look);
        if self.gallery.ready(&own, 48) == Some(true) {
            p.image([x + 10, y + 9, 48, 48], own.key(48));
        }
        let name_w = self.words(p, [x + 72, y + 9], 124, 15, WHITE, &me.name);
        pill(p, [x + 72 + name_w + 8, y + 10], &format!("Lv {}", me.level), SKY);
        p.text(x + 72, y + 38, "Your Power", SECTION_TITLE);
        let left = x + 262;
        p.piece([left - 14, y + 10, 1, h - 20], |glass| &glass.tech.line_slate);
        let power = self.power().cloned().unwrap_or_default();
        let known = power.rate > 0;
        let meters = [
            (
                "Damage",
                if known { format!("{} a second", grouped(power.rate)) } else { "not measured yet".into() },
                if power.peer_ms > 0 { (1000.0 / power.peer_ms as f32).min(1.0) } else { 0.0 },
                Tint::Orange,
                if known {
                    format!(
                        "Your {} damage on one monster, from your latest fights. A monster of your level takes {}; the bar is full at 1s.",
                        if power.magic { "magic" } else { "physical" },
                        time_text(power.peer_ms)
                    )
                } else {
                    "Fight any monster for a few seconds and the server measures it".into()
                },
            ),
            (
                "Defense",
                if self.power().is_some() { format!("{}% blocked", power.blocked) } else { "?".into() },
                power.blocked as f32 / 100.0,
                Tint::Blue,
                "Physical damage your DEF stops".into(),
            ),
            ("HP", format!("{} / {}", grouped(me.hp[0]), grouped(me.hp[1])), share(me.hp), Tint::Red, "Your HP now".into()),
        ];
        let button = [x + w - 150, y + 18, 138, 30];
        let step = (button[0] - left) / 3;
        for (n, (label, value, part, tint, tip)) in meters.into_iter().enumerate() {
            let at = left + n as i32 * step;
            let room = step - 18;
            let label_w = p.text(at, y + 15, label, HINT);
            let value = p.fit(&value, room - label_w - 6);
            p.text(at + room - p.width(&value), y + 15, &value, if n == 0 && !known { HINT } else { WHITE });
            p.bar([at, y + 35, room, 12], part, tint);
            p.parts.push(Part { rect: [at, y + 10, room, 40], look: None, hit: None, tip: Some(tip) });
        }
        p.glass_button(button, false, false, p.hovered(button), true);
        p.centred(button, "Jump to Best Map", WHITE, true);
        p.hit(button, Hit::Best, Some("The closest to your level that you can hold".into()));
    }

    fn map_list(&self, p: &mut Parts<Hit>, open: &str) {
        let rows = self.map_rows();
        let [top, fit, max] = self.map_view();
        let [x, mut y, w, h] = LIST;
        let w = w - if max > 0 { 12 } else { 0 };
        for (i, row) in rows.iter().enumerate().skip(top).take(fit) {
            match row {
                MapRow::Head(title) => heading_line(p, [x, y, w], title),
                MapRow::Map(map) => {
                    let card = [x, y, w, CARD_H - 6];
                    if map.map == open {
                        p.glow(card);
                        p.plate(card, |glass| &glass.book.cards[2]);
                        p.piece([x + w - 16, y + (CARD_H - 6) / 2 - 4, 8, 8], |glass| &glass.tech.dot_cyan);
                    } else {
                        let hovered = p.hovered(card);
                        p.plate(card, if hovered { |glass| &glass.book.cards[1] } else { |glass| &glass.book.cards[0] });
                        p.hit(card, Hit::Choice(i), None);
                    }
                    p.plate([x + 4, y + 4, THUMB + 2, THUMB + 2], |glass| &glass.db.well);
                    self.map_picture(p, [x + 5, y + 5], THUMB, &map.map);
                    let left = x + THUMB + 20;
                    self.words(p, [left, y + 8], x + w - 24 - left, 14, WHITE, &self.map_name(&map.map));
                    let levels = p.text(left, y + 35, &format!("Lv {} - {}", map.lo, map.hi), if map.map == open { TEXT } else { HINT });
                    badge(p, [left + levels + 10, y + 32], map.badge);
                }
            }
            y += row.height();
        }
        bar(p, [LIST[0] + LIST[2] - 5, LIST[1], h], [top, fit, if max > 0 { fit + max } else { fit }]);
    }

    fn map_page(&self, p: &mut Parts<Hit>, map: &Map, now: u64) {
        self.map_banner(p, map);
        self.map_reading(p, map);
        self.map_record(p, map);
        self.monsters_here(p, map);

        let act = handbook::warp_to(&map.map).allowed(map.can_warp);
        let warp = [PAGE[0] + PAGE[2] - 140, BUTTONS_Y, 140, 34];
        self.warp_button(p, warp, &act, "WARP HERE", Hit::MapWarp);
        let view = [warp[0] - 152, BUTTONS_Y, 142, 34];
        p.glass_button(view, false, false, p.hovered(view), true);
        p.centred(view, "VIEW MONSTERS", WHITE, true);
        p.hit(view, Hit::MapOpen, Some("The map's page: its monsters and NPCs".into()));
        let note = self.client.act_note(&act.key, now);
        let text = p.fit(&note.text, view[0] - PAGE[0] - 10);
        p.text(PAGE[0] + 4, BUTTONS_Y + 11, &text, if note.ok { OK } else { DANGER });
    }

    fn map_banner(&self, p: &mut Parts<Hit>, map: &Map) {
        let [x, y, w, h] = BANNER;
        p.plate(BANNER, |glass| &glass.book.hero);
        let art = Picture::Banner(crate::navigation::map_key(&map.map));
        let [art_w, art_h] = art::BANNER;
        if self.gallery.ready(&art, art_w) == Some(true) {
            p.image([x + w - art_w - 6, y + (h - art_h) / 2, art_w, art_h], art.key(art_w));
        }
        p.plate([x + 13, y + 13, 58, 58], |glass| &glass.db.well);
        self.map_picture(p, [x + 14, y + 14], 56, &map.map);
        let left = x + 84;
        self.words(p, [left, y + 13], w - 84 - 140, 18, SECTION_TITLE, &self.map_name(&map.map));
        let levels = p.text(left, y + 50, &format!("Monster Lv {} - {}", map.lo, map.hi), TEXT);
        badge(p, [left + levels + 10, y + 47], map.badge);
        if let Some(mob) = map.mobs.first() {
            let element = mob.element.split(' ').next().unwrap_or_default().to_uppercase();
            let words = format!("{element} ELEMENT");
            let pill_w = p.width(&words) + 20;
            pill(p, [x + w - pill_w - 18, y + (h - 20) / 2], &words, element_rgb(&element));
        }
    }

    fn map_reading(&self, p: &mut Parts<Hit>, map: &Map) {
        let [x, y, w, _] = READING;
        let own = &map.reading;
        p.plate(READING, |glass| &glass.book.cards[0]);
        p.bold(x + 14, y + 10, "YOUR READING", SECTION_TITLE);
        let live = own.kill_live;
        let tag = if live { "LIVE DATA" } else { "ESTIMATE" };
        let tag_w = p.width(tag) + 16;
        let tag_x = x + w - 12 - tag_w;
        pill(p, [tag_x, y + 7], tag, if live { GREEN } else { AMBER });
        let tip = if live {
            "From your own kills here. Monsters you haven't killed here yet are still estimated."
        } else {
            "From your latest damage, your DEF and gear against this map's monsters. Your own kills here replace it."
        };
        p.parts.push(Part { rect: [tag_x, y + 7, tag_w, 20], look: None, hit: None, tip: Some(tip.into()) });
        let hits = match own.hits {
            0 => "?".into(),
            1 => "1 hit".into(),
            999.. => "999+ hits".into(),
            hits => format!("{hits} hits"),
        };
        let unknown = "Fight any monster for a few seconds: your damage isn't measured yet";
        let tiles = [
            (
                "Kill time",
                time_text(own.kill_ms),
                DbIcon::Clock,
                if own.kill_ms == 0 { unknown } else { "To kill one of its monsters, by how many there are of each" },
            ),
            (
                "You survive",
                hits,
                DbIcon::Shield,
                if own.hits_live {
                    "From the hits you took here; monsters that haven't hit you are estimated"
                } else {
                    "Their plain attacks at your full HP, without healing. Their skills can hit harder."
                },
            ),
            ("EXP", format!("{}%", map.exp), DbIcon::Star, "What your level gets of their EXP"),
            ("Drop", format!("{}%", map.drop), DbIcon::Coins, "What your level gets of their drop rates"),
        ];
        let tile_w = (w - 28 - 3 * 8) / 4;
        for (n, (label, value, icon, tip)) in tiles.into_iter().enumerate() {
            let tile = [x + 14 + n as i32 * (tile_w + 8), y + 34, tile_w, 46];
            p.plate(tile, |glass| &glass.book.well);
            p.db_icon([tile[0] + 11, tile[1] + 13, 20, 20], icon);
            p.text(tile[0] + 42, tile[1] + 8, label, HINT);
            p.bold(tile[0] + 42, tile[1] + 24, &value, WHITE);
            p.parts.push(Part { rect: tile, look: None, hit: None, tip: Some(tip.into()) });
        }
        let mut words = Vec::new();
        if !own.weak.is_empty() {
            words.push(format!("Weak to {} ({}%)", own.weak, own.weak_percent));
        }
        if !own.attacks.is_empty() {
            words.push(format!("Attacks with {}: wear {} resistance", own.attacks, own.attacks));
        }
        let mut lines = vec![words.join(" · "), map.note.clone()];
        lines.retain(|line| !line.is_empty());
        let top = if lines.len() == 1 { y + 98 } else { y + 88 };
        for (n, line) in lines.iter().enumerate() {
            let shown = p.fit(line, w - 28);
            let at = [x + 14, top + n as i32 * 17];
            p.text(at[0], at[1], &shown, if n == 0 && !words.is_empty() { number(AMBER) } else { TEXT });
            if shown != *line {
                p.parts.push(Part { rect: [at[0], at[1], w - 28, SMALL_H], look: None, hit: None, tip: Some(line.clone()) });
            }
        }
    }

    fn map_record(&self, p: &mut Parts<Hit>, map: &Map) {
        let [x, y, w, _] = RECORD;
        p.plate(RECORD, |glass| &glass.book.cards[0]);
        p.bold(x + 14, y + 9, "YOUR RECORD", SECTION_TITLE);
        let Some(own) = map.record else {
            p.text(x + 14, y + 30, "This server doesn't keep kill records yet.", HINT);
            return;
        };
        let best = if own.best_ms > 0 { time_text(own.best_ms) } else { "-".into() };
        let cells = [("Kills", grouped(own.kills.into()), WHITE), ("Deaths", grouped(own.deaths.into()), WHITE), ("Best kill", best, number(GREEN))];
        let step = (w - 28) / 3;
        for (n, (label, value, rgb)) in cells.into_iter().enumerate() {
            let at = x + 14 + n as i32 * step;
            let label_w = p.text(at, y + 31, label, HINT);
            p.bold(at + label_w + 12, y + 31, &value, rgb);
            if n > 0 {
                p.piece([at - 14, y + 29, 1, 16], |glass| &glass.tech.line_slate);
            }
        }
    }

    fn monsters_here(&self, p: &mut Parts<Hit>, map: &Map) {
        let [x, y, w, _] = HERE;
        p.plate(HERE, |glass| &glass.book.cards[0]);
        p.bold(x + 14, y + 10, "MONSTERS HERE", SECTION_TITLE);
        if let Some(own) = map.record {
            let words = format!("{} / {} discovered", own.seen, own.total);
            p.text(x + w - 14 - p.width(&words), y + 10, &words, SECTION_TITLE);
        }
        let step = (w - 20) / FACES;
        for (n, mob) in map.mobs.iter().take(FACES as usize).enumerate() {
            let own = [x + 10 + n as i32 * step, y + 32, step, FACE];
            // Without records every monster shows as it is.
            let fought = mob.kills > 0 || map.record.is_none();
            self.portrait(p, [own[0] + (step - FACE) / 2, own[1]], FACE, id_name(&mob.id, &mob.name), fought);
            p.centred([own[0], own[1] + FACE + 4, step, SMALL_H], &mob.name, if fought { TEXT } else { HINT }, false);
            p.centred([own[0], own[1] + FACE + 19, step, SMALL_H], &format!("Lv {}", mob.level), HINT, false);
            let kills = if mob.kills > 0 { format!(" - {} killed in all", grouped(mob.kills.into())) } else { String::new() };
            let tip = format!("{} - Lv {} - {} - {} of them{kills}", mob.name, mob.level, mob.element, mob.count);
            p.hit([own[0], own[1], step, FACE + 34], Hit::MapMob(n), Some(tip));
        }
    }
}

/// An element's colour, by its name.
pub fn element_rgb(element: &str) -> [u8; 3] {
    match element.to_lowercase().as_str() {
        "fire" => [0xFF, 0x9C, 0x6C],
        "water" => SKY,
        "earth" => [0xD8, 0xB4, 0x7C],
        "wind" => [0xA8, 0xF0, 0xB4],
        "poison" => [0xC4, 0xE0, 0x6C],
        "holy" => AMBER,
        "shadow" | "ghost" | "undead" => VIOLET,
        _ => STEEL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_fits_its_body() {
        for [x, y, w, h] in [STRIP, LIST, PAGE, BANNER, READING, RECORD, HERE] {
            assert!(x >= BODY[0] && y >= BODY[1] && x + w <= BODY[0] + BODY[2] && y + h <= BODY[1] + BODY[3]);
        }
        const { assert!(32 + FACE + 34 <= HERE[3]) };
        assert_eq!((fits(&[28, 66, 66], 0, 100), fits(&[28, 66, 66], 1, 500)), (2, 2));
    }
}
