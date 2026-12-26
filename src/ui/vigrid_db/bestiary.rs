//! The Handbook's Monsters: the list at the left, by name, levels and kind; and the open one in its night, its numbers,
//! its drops and its maps.

use super::art::title_width;
use super::atlas::many;
use super::glass::{BODY, LEFT, bar, heading_line, number, pill};
use super::*;
use crate::glass::{BOOK_CIRCLE, BOOK_NIGHT, DbIcon, Tint};
use crate::vigrid::db_page_view::own_rate;

const HERO: [i32; 4] = [LEFT[0] + LEFT[2] + 12, BODY[1], BOOK_NIGHT[0] as i32, BOOK_NIGHT[1] as i32];
/// Its left side: the badges, the name and the numbers.
const INFO: [i32; 2] = [HERO[0] + 18, HERO[1] + 14];
const INFO_W: i32 = 320;
/// Its picture's box, and the ground it stands on.
const STAND: i32 = 170;
const STAND_AT: [i32; 2] = [HERO[0] + 500 - STAND / 2, HERO[1] + 32];
const LOW_Y: i32 = HERO[1] + HERO[3] + 10;
const HALF: i32 = (HERO[2] - 12) / 2;
const DROPS: [i32; 4] = [HERO[0], LOW_Y, HALF, BODY[1] + BODY[3] - LOW_Y];
const WHERE: [i32; 4] = [HERO[0] + HALF + 12, LOW_Y, HALF, DROPS[3]];
const ROWS_Y: i32 = LOW_Y + 36;
const DROP: i32 = 46;
const PLACE: i32 = 57;
/// A map's row where there are few enough for its picture to be seen.
const WIDE_PLACE: i32 = 76;
/// The line under a card's rows.
const LAST_Y: i32 = LOW_Y + DROPS[3] - 20;
const ROWS_H: i32 = LAST_Y - 4 - ROWS_Y;

/// How high a map's row is where there are so many.
fn place_h(maps: usize) -> i32 {
    if maps as i32 * WIDE_PLACE <= ROWS_H { WIDE_PLACE } else { PLACE }
}

/// "13.5%" as a share of 1.
fn share(rate: &str) -> f32 {
    rate.trim().trim_end_matches('%').parse::<f32>().map_or(0.0, |percent| (percent / 100.0).clamp(0.0, 1.0))
}

/// How much of a bar a chance fills: by its cube root, so a card's 0.01% still shows.
fn length(share: f32) -> f32 {
    share.cbrt()
}

impl Window {
    pub(super) fn on_bestiary(&self) -> bool {
        !self.finding && self.section == Section::Monsters && matches!(self.client.nav().current().0.as_str(), "" | "mob")
    }

    /// The page's rows that open an entry of `kind`, with their places among all.
    fn entries(&self, kind: &str) -> Vec<(usize, &ViewRow)> {
        self.rows.iter().enumerate().filter(|(_, row)| row.kind == RowKind::Entry && row.link.kind == kind).collect()
    }

    /// Its maps, the ones with most of it first.
    fn haunts(&self) -> Vec<(usize, &ViewRow)> {
        let mut maps = self.entries("map");
        maps.sort_by_key(|(_, row)| -db_model::atoi(&row.sub.split(' ').next().unwrap_or_default().replace(',', "")));
        maps
    }

    /// What the wheel moves over `local`: [which of `tops`, its last].
    pub(super) fn bestiary_scroll(&self, local: [f32; 2]) -> Option<[usize; 2]> {
        let last = |kind: &str, row: i32| self.entries(kind).len().saturating_sub((ROWS_H / row) as usize);
        if inside(DROPS, local) {
            Some([1, last("item", DROP)])
        } else if inside(WHERE, local) {
            let maps = self.haunts().len();
            Some([2, maps.saturating_sub((ROWS_H / place_h(maps)) as usize)])
        } else {
            None
        }
    }

    pub(super) fn bestiary_page(&self, p: &mut Parts<Hit>, now: u64) {
        p.piece(HERO, |glass| &glass.book.night);
        p.piece([HERO[0], HERO[1] + HERO[3], HERO[2], 1], |glass| &glass.tech.line_gold);
        for pane in [DROPS, WHERE] {
            p.plate(pane, |glass| &glass.book.cards[0]);
        }
        let page = self.client.page().filter(|page| page.kind == "mob");
        if let Some(page) = page {
            self.monster(p, page, now);
        } else {
            self.page_note(p, INFO, INFO_W);
        }
        heading_line(p, [DROPS[0] + 14, DROPS[1] + 6, DROPS[2] - 28], "DROPS");
        heading_line(p, [WHERE[0] + 14, WHERE[1] + 6, WHERE[2] - 28], "WHERE TO FIND");
        if let Some(page) = page {
            self.drops(p, page);
            self.places(p, now);
        }
    }

    fn monster(&self, p: &mut Parts<Hit>, page: &db_model::Page, now: u64) {
        let h = &page.head;
        let (id, name) = (field(h, 0), field(h, 1));
        let ghost = format!("#{id}");
        let [circle_w, circle_h] = BOOK_CIRCLE.map(|side| side as i32);
        p.piece([STAND_AT[0] + (STAND - circle_w) / 2, STAND_AT[1] + STAND - circle_h / 2 - 8, circle_w, circle_h], |glass| &glass.book.circle);
        self.standing(p, STAND_AT, STAND, id.parse().ok(), name, now);

        let [x, mut y] = INFO;
        let (_, badges) = self.head_words(page);
        let rank = match field(h, 11) {
            "mvp" => "MVP",
            "boss" => "BOSS",
            _ => "NORMAL",
        };
        let rank_w = p.bold_width(rank) + 22;
        if rank == "NORMAL" {
            p.plate([x, y, rank_w, 22], |glass| &glass.book.frost[0]);
            p.bold(x + 11, y + 5, rank, TEXT);
        } else {
            p.plate([x, y, rank_w, 22], |glass| &glass.book.pills[2]);
            p.bold(x + 11, y + 5, rank, 0xFFFFFF);
        }
        let chip = [x + rank_w + 6, y, p.width(&ghost) + 36, 22];
        p.plate(chip, if p.hovered(chip) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
        p.text(chip[0] + 10, y + 5, &ghost, TEXT);
        p.piece([chip[0] + chip[2] - 21, y + 4, 14, 14], |glass| &glass.item_card.copy);
        p.hit(chip, Hit::CopyId, Some("Copy the id".into()));
        self.back_button(p, [chip[0] + chip[2] + 6, y - 1, 68, 24]);

        y += 26;
        // A long name in smaller letters before it's cut.
        let size = [28, 24, 20].into_iter().find(|&size| title_width(p.font, name, size) <= INFO_W).unwrap_or(18);
        self.words(p, [x, y + (40 - art::title_height(size)) / 2], INFO_W, size, WHITE, name);
        y += 44;
        let mut left = x;
        for (words, rgb) in badges.iter().filter(|(_, rgb)| [RACE, ELEMENT, BLUE, HELL].contains(rgb)) {
            let color = match *rgb {
                RACE => GREEN,
                ELEMENT => SKY,
                HELL => RED,
                _ => STEEL,
            };
            let w = pill(p, [left, y], words, color);
            if *rgb == HELL {
                p.parts.push(Part { rect: [left, y, w, 20], look: None, hit: None, tip: self.hell_words() });
            }
            left += w + 6;
        }
        // What the gap between the levels leaves of its EXP: the numbers below are the whole.
        let exp = field(h, 12);
        if !["", "100"].contains(&exp) {
            let words = format!("{exp}% EXP for you");
            let less = db_model::atoi(exp) < 100;
            let w = pill(p, [left, y], &words, if less { AMBER } else { GREEN });
            let tip = "The gap between your level and the monster's changes the EXP it gives you";
            p.parts.push(Part { rect: [left, y, w, 20], look: None, hit: None, tip: Some(tip.into()) });
        }
        y += 32;
        for (i, label) in ["LEVEL", "HP", "BASE EXP", "DEF", "MDEF", "JOB EXP"].into_iter().enumerate() {
            let at = [2, 3, 4, 6, 7, 5][i];
            let [col, row] = [i as i32 % 3, i as i32 / 3];
            let left = x + [0, 76, 188][col as usize];
            let top = y + row * 46;
            if col > 0 {
                p.piece([left - 14, top + 2, 1, 36], |glass| &glass.tech.line_slate);
            }
            p.text(left, top, label, HINT);
            self.words(p, [left, top + 14], 116, 16, WHITE, &db_model::thousands(field(h, at)));
        }
    }

    /// What its page says of it as a Hell boss.
    fn hell_words(&self) -> Option<String> {
        let at = self.rows.iter().position(|row| row.kind == RowKind::Title && row.text == "Hell")?;
        let words: Vec<&str> = self.rows[at + 1..].iter().take_while(|row| row.kind != RowKind::Title).map(|row| row.text.as_str()).collect();
        Some(words.join(" "))
    }

    fn drops(&self, p: &mut Parts<Hit>, page: &db_model::Page) {
        let [x, y, w, _] = DROPS;
        let rows = self.entries("item");
        // In the rows' order: the MVP's own reward after the rest.
        let (own, reward): (Vec<_>, Vec<_>) =
            page.lines.iter().filter(|(tag, _)| tag == "loot").map(|(_, fields)| fields).partition(|fields| field(fields, 4) != "1");
        let loot: Vec<_> = own.into_iter().map(|fields| (fields, false)).chain(reward.into_iter().map(|fields| (fields, true))).collect();
        // A newer server tells the whole chance, as Farming has it.
        let whole = loot.iter().any(|(fields, _)| !own_rate(fields)[1].is_empty());
        let words = if whole { "YOUR DROP RATES" } else { "FOR YOUR LEVEL" };
        let pill_w = p.width(words) + 16;
        pill(p, [x + w - pill_w - 14, y + 6], words, STEEL);
        p.parts.push(Part {
            rect: [x + w - pill_w - 14, y + 6, pill_w, 20],
            look: None,
            hit: None,
            tip: Some(
                if whole {
                    "The server's rates, your level, VIP, gear and boosts. Base: the drop table's own."
                } else {
                    "The gap between your level and the monster's changes its drop rates"
                }
                .into(),
            ),
        });
        if loot.is_empty() {
            p.text(x + 16, ROWS_Y + 6, "No drops.", HINT);
            return;
        }
        let fit = (ROWS_H / DROP) as usize;
        let top = self.tops[1].min(loot.len().saturating_sub(fit));
        for (n, ((i, row), (fields, reward))) in rows.iter().zip(&loot).skip(top).take(fit).enumerate() {
            let rect = [x + 12, ROWS_Y + n as i32 * DROP, w - 28, DROP - 5];
            p.plate(rect, if p.hovered(rect) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
            p.plate([rect[0] + 5, rect[1] + 5, 31, 31], |glass| &glass.db.well);
            p.icon(rect[0] + 8, rect[1] + 8, 24, row.icon);
            let [table, own] = own_rate(fields);
            let (full, level) = (field(fields, 2), field(fields, 3));
            let (base, now) = if !own.is_empty() {
                (table, own)
            } else if level.is_empty() {
                (full, full)
            } else {
                (full, level)
            };
            let tint = if *reward { Tint::Gold } else { Tint::Blue };
            let left = rect[0] + 46;
            let room = 142;
            let name = fit_words(&row.text, room, &|piece| p.font.bold_width(piece).ceil() as i32);
            p.bold(left, rect[1] + 6, &name, WHITE);
            let track = [left, rect[1] + 25, room, 8];
            p.bar(track, length(share(now)), tint);
            if now != base {
                let at = track[0] + 2 + ((track[2] - 4) as f32 * length(share(base))) as i32;
                p.piece([at, track[1] - 2, 1, track[3] + 4], |glass| &glass.tech.line_gold);
            }
            let end = rect[0] + rect[2] - 26;
            let now_w = title_width(p.font, now, 14);
            self.words(p, [end - now_w, rect[1] + 3], 90, 14, number(if *reward { AMBER } else { SKY }), now);
            // "Base" is the drop table's own rate everywhere; this one has the server's in it.
            let under = if *reward {
                "MVP reward".to_owned()
            } else if own.is_empty() {
                format!("Full rate {base}")
            } else {
                format!("Base {base}")
            };
            p.text(end - p.width(&under), rect[1] + 24, &under, HINT);
            p.db_icon([end + 6, rect[1] + 12, 16, 16], DbIcon::Forward);
            let tip = if *reward {
                "Only the first winning roll of an MVP's rewards is given"
            } else {
                "The bar isn't to scale: rare drops are drawn longer so they show"
            };
            let tip = if name == row.text { tip.to_owned() } else { format!("{}. {tip}", row.text) };
            p.hit(rect, Hit::Link(*i), Some(tip));
        }
        bar(p, [x + w - 9, ROWS_Y, ROWS_H], [top, fit, loot.len()]);
        let foot = if whole { "Base: the drop table's own rate, before the server's." } else { "VIP, Bubble Gum and gear bonuses are not in these rates." };
        p.text(x + 14, LAST_Y, &fit_words(foot, w - 28, &|piece| p.width(piece)), HINT);
    }

    fn places(&self, p: &mut Parts<Hit>, now: u64) {
        let [x, y, w, _] = WHERE;
        let rows = self.haunts();
        if rows.is_empty() {
            p.text(x + 16, ROWS_Y + 6, "No permanent spawn.", HINT);
            return;
        }
        let words = many(rows.len() as i64, "MAP").to_uppercase();
        let pill_w = p.width(&words) + 16;
        pill(p, [x + w - pill_w - 14, y + 6], &words, STEEL);
        let place = place_h(rows.len());
        let wide = place == WIDE_PLACE;
        let fit = (ROWS_H / place) as usize;
        let top = self.tops[2].min(rows.len().saturating_sub(fit));
        for (n, (i, row)) in rows.iter().skip(top).take(fit).enumerate() {
            let rect = [x + 12, ROWS_Y + n as i32 * place, w - 28, place - 4];
            let middle = rect[1] + rect[3] / 2;
            p.plate(rect, |glass| &glass.book.frost[0]);
            let side = rect[3] - if wide { 10 } else { 6 };
            self.map_picture(p, [rect[0] + 4, middle - side / 2], side, &row.link.id);
            let mut right = rect[0] + rect[2] - 5;
            for (at, act) in row.acts.iter().enumerate().take(2) {
                let hunt = act.kind == db_page_view::ActKind::Hunt;
                let on = act.enabled && !self.client.act_busy(&act.key);
                let width = if hunt { 28 } else { 70 };
                right -= width;
                let button = [right, middle - 12, width, 24];
                if hunt {
                    p.glass_button(button, false, false, on && p.hovered(button), on);
                    p.db_icon([right + 6, button[1] + 4, 16, 16], DbIcon::Sword);
                    let tip = if act.tooltip.is_empty() { act.label.clone() } else { format!("{}: {}", act.label, act.tooltip) };
                    p.parts.push(Part { rect: button, look: None, hit: on.then_some(Hit::Act(*i, at)), tip: Some(tip) });
                } else {
                    self.warp_button(p, button, act, "WARP", Hit::Act(*i, at));
                }
                right -= 5;
            }
            let note = row.acts.iter().map(|act| self.client.act_note(&act.key, now)).find(|note| !note.text.is_empty());
            let (words, rgb) = match note {
                Some(note) => (p.fit(&note.text, 170), if note.ok { OK } else { DANGER }),
                None => (row.sub.replace("respawn set by the map's script", "special").replace("respawn ", ""), TEXT),
            };
            let left = rect[0] + side + 12;
            let up = if wide { 16 } else { 9 };
            p.link(left, rect[1] + up, &row.text, right - 6 - left, Hit::Link(*i));
            p.db_icon([left, rect[1] + up + 21, 16, 16], DbIcon::Clock);
            p.text(left + 20, rect[1] + up + 23, &p.fit(&words, right - 26 - left), rgb);
        }
        bar(p, [x + w - 9, ROWS_Y, ROWS_H], [top, fit, rows.len()]);
        p.text(x + 14, LAST_Y, "How many live there, and how long until one is back.", HINT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_fits_its_body() {
        for [x, y, w, h] in [HERO, DROPS, WHERE, [STAND_AT[0], STAND_AT[1], STAND, STAND]] {
            assert!(x >= BODY[0] && y >= BODY[1] && x + w <= BODY[0] + BODY[2] && y + h <= BODY[1] + BODY[3]);
        }
        const { assert!(ROWS_H / PLACE == 4 && ROWS_H / WIDE_PLACE == 3 && INFO[1] + 26 + 44 + 32 + 92 <= HERO[1] + HERO[3]) };
    }

    #[test]
    fn reads_a_rate() {
        assert_eq!((share("13.5%"), share("100%"), share(""), share("250%")), (0.135, 1.0, 0.0, 1.0));
        assert!(length(share("0.01%")) > 0.04);
    }
}
