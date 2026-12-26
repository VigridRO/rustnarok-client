//! Farming: the items worth hunting, and for the open one its best spots, who sells it, and whether to buy it instead.

use super::art::Picture;
use super::atlas::many;
use super::glass::{BODY, badge_rgb, bar, heading_line, number, pill};
use super::home::grouped;
use super::leveling::element_rgb;
use super::*;
use crate::glass::{DB_HERO, DbIcon};
use crate::vigrid::db_handbook::{self as handbook, Farm, Good, Spot};

/// The parts of the page along its top, and what's left under them.
const TOOLS: [i32; 4] = [BODY[0], BODY[1], BODY[2], 34];
pub const UNDER: [i32; 4] = [BODY[0], BODY[1] + 42, BODY[2], BODY[3] - 42];
const LIST: [i32; 4] = [UNDER[0], UNDER[1], 268, UNDER[3]];
const PAGE: [i32; 4] = [LIST[0] + LIST[2] + 12, UNDER[1], UNDER[2] - LIST[2] - 12, UNDER[3]];
/// Where the wheel is over the page, not the list.
pub const SPLIT: f32 = (PAGE[0] - 6) as f32;
const FILTER: [i32; 4] = [LIST[0] + 12, LIST[1] + 34, LIST[2] - 24, 28];
const KINDS_Y: i32 = FILTER[1] + FILTER[3] + 8;
const ROW: i32 = 37;

/// A part: its name and icon, the server's kinds in it, and those to pick from.
type FarmPart = (&'static str, DbIcon, &'static [&'static str], &'static [&'static str]);
pub const PARTS: [FarmPart; 5] = [
    ("ITEMS", DbIcon::Bag, &["Loot"], &[]),
    ("ZENY / MOB", DbIcon::Coins, &[], &[]),
    ("CARDS", DbIcon::Card, &["Cards"], &[]),
    ("SUPPLIES", DbIcon::Flask, &["Supplies"], &[]),
    ("GEAR & MATS", DbIcon::Shield, &["Refine", "Ores", "Gear"], &["All", "Gear", "Refine", "Ores"]),
];
pub const ZENY: usize = 1;

const BANNER: [i32; 4] = [PAGE[0], PAGE[1], PAGE[2], 98];
const TILES_Y: i32 = BANNER[1] + BANNER[3] + 8;
const TILES_H: i32 = 48;
const SPOTS_HEAD: i32 = TILES_Y + TILES_H + 8;
const SPOTS_Y: i32 = SPOTS_HEAD + 28;
const SPOT: i32 = 108;
/// How many spots show at once.
const SHOWN: usize = 2;
const ALSO: [i32; 4] = [PAGE[0], SPOTS_Y + SHOWN as i32 * SPOT, PAGE[2], PAGE[1] + PAGE[3] - SPOTS_Y - SHOWN as i32 * SPOT];
const THUMB: i32 = 78;
pub const SORTS: [&str; 3] = ["BEST FOR ME", "DROP %", "SPAWNS"];

impl Window {
    fn all_goods(&self) -> &[Good] {
        match self.reply("farming") {
            Some(Reply::Goods(goods)) => goods,
            _ => &[],
        }
    }

    pub(super) fn on_zeny(&self) -> bool {
        self.section == Section::Farming && self.farm_tab == ZENY
    }

    /// The items of the open part.
    fn part_goods(&self) -> impl Iterator<Item = &Good> {
        let kinds = PARTS[self.farm_tab].2;
        self.all_goods().iter().filter(move |good| kinds.contains(&good.kind.as_str()))
    }

    /// The list's first row: under the kinds, where the part has some.
    fn rows_y(&self) -> i32 {
        KINDS_Y + if PARTS[self.farm_tab].3.is_empty() { 0 } else { 30 }
    }

    /// The parts, and at the right what the open one has to say or to pick.
    fn tools(&self, p: &mut Parts<Hit>) {
        let [x, y, w, h] = TOOLS;
        // A server without one of the lists has no part for it.
        let some = |(_, _, kinds, _): &FarmPart| kinds.is_empty() || self.all_goods().iter().any(|good| kinds.contains(&good.kind.as_str()));
        let parts: Vec<(usize, FarmPart)> = PARTS.into_iter().enumerate().filter(|(n, part)| *n == self.farm_tab || some(part)).collect();
        let widths: Vec<i32> = parts.iter().map(|(_, part)| p.bold_width(part.0) + 46).collect();
        p.plate([x, y, widths.iter().sum::<i32>() + 8, h], |glass| &glass.book.capsule);
        let mut at = x + 4;
        for ((n, (words, icon, ..)), wide) in parts.into_iter().zip(widths) {
            let rect = [at, y + 4, wide, h - 8];
            let (on, hovered) = (n == self.farm_tab, p.hovered(rect));
            if on {
                p.plate(rect, |glass| &glass.book.frost[2]);
            } else if hovered {
                p.plate(rect, |glass| &glass.book.pills[0]);
            }
            p.db_icon([at + 11, y + 9, 16, 16], icon);
            let rgb = if on {
                SECTION_TITLE
            } else if hovered {
                WHITE
            } else {
                TEXT
            };
            p.bold(at + 32, y + 11, words, rgb);
            p.hit(rect, Hit::FarmTab(n), None);
            at += wide;
        }
        if self.on_zeny() {
            self.zeny_tools(p, [x + w, y + 3]);
        }
    }

    /// The items listed: of the open kind, with every word typed.
    pub(super) fn goods(&self) -> Vec<&Good> {
        let words: Vec<String> = self.farm_filter.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let kind = PARTS[self.farm_tab].3.get(self.farm_kind).copied().unwrap_or_default();
        let listed = |good: &&Good| {
            let name = good.name.to_lowercase();
            (self.farm_kind == 0 || good.kind == kind) && words.iter().all(|word| name.contains(word.as_str()))
        };
        self.part_goods().filter(listed).collect()
    }

    /// The open item: the player's pick, else the first there is.
    pub(super) fn open_good(&self) -> Option<&Good> {
        self.part_goods().find(|good| good.id == self.chosen(Section::Farming)).or(self.part_goods().next())
    }

    pub(super) fn farm(&self) -> Option<&Farm> {
        match self.reply(&format!("farm {}", self.open_good()?.id))? {
            Reply::Farm(farm) => Some(farm),
            _ => None,
        }
    }

    pub(super) fn spots(&self) -> Vec<&Spot> {
        self.farm().map(|farm| handbook::sorted(&farm.spots, self.farm_sort)).unwrap_or_default()
    }

    pub(super) fn spot_view(&self, count: usize) -> usize {
        self.spot_top.min(count.saturating_sub(SHOWN))
    }

    /// The first item shown, and how many fit.
    pub(super) fn goods_view(&self, count: usize) -> (usize, usize) {
        let fit = ((LIST[1] + LIST[3] - 8 - self.rows_y()) / ROW) as usize;
        (self.choice_top.min(count.saturating_sub(fit)), fit)
    }

    /// The wheel over the page: its spots.
    pub(super) fn scroll_spots(&mut self, rows: i32) {
        let count = self.spots().len();
        self.spot_top = (self.spot_view(count) as i32 + rows).clamp(0, count.saturating_sub(SHOWN) as i32) as usize;
    }

    pub(super) fn farming_page(&self, p: &mut Parts<Hit>, now: u64) {
        self.tools(p);
        if self.on_zeny() {
            return self.zeny_part(p, now);
        }
        p.plate(LIST, |glass| &glass.book.cards[0]);
        let Some(open) = self.open_good() else {
            self.guide_note(p, [LIST[0] + 14, LIST[1] + 14], LIST[2] - 28, "farming");
            return;
        };
        self.goods_list(p, open);
        let what = format!("farm {}", open.id);
        let Some(farm) = self.farm() else {
            self.guide_note(p, [PAGE[0] + 14, PAGE[1] + 14], PAGE[2] - 28, &what);
            return;
        };
        self.item_banner(p, open, farm);
        self.summary(p, farm);
        self.spot_list(p, farm, now);
    }

    fn goods_list(&self, p: &mut Parts<Hit>, open: &Good) {
        let [x, y, w, _] = LIST;
        heading_line(p, [x + 12, y + 6, w - 24], "FARMABLE ITEMS");
        p.glass_input(FILTER, self.typing || p.hovered(FILTER));
        p.glass_search_icon([FILTER[0] + 8, FILTER[1] + 7, 14, 14]);
        self.search_text(p, [FILTER[0] + 28, FILTER[1] + 8], FILTER[2] - 38, [&self.farm_filter, "Filter items..."]);
        p.hit(FILTER, Hit::FarmFilter, None);
        let mut at = x + 12;
        for (i, kind) in PARTS[self.farm_tab].3.iter().enumerate() {
            let rect = [at, KINDS_Y, p.width(kind) + 16, 21];
            let on = i == self.farm_kind;
            p.pill(rect, if on || p.hovered(rect) { SKY } else { STEEL });
            p.text(at + 8, KINDS_Y + 5, kind, if on { WHITE } else { HINT });
            if on {
                p.piece([at + 8, KINDS_Y + 22, rect[2] - 16, 2], |glass| &glass.tech.line_cyan);
            } else {
                p.hit(rect, Hit::FarmKind(i), None);
            }
            at += rect[2] + 5;
        }
        let goods = self.goods();
        let rows_y = self.rows_y();
        let (top, fit) = self.goods_view(goods.len());
        let row_w = w - 24 - if goods.len() > fit { 8 } else { 0 };
        if goods.is_empty() {
            p.text(x + 16, rows_y + 8, "Nothing by that name.", HINT);
        }
        for (shown, (i, good)) in goods.iter().enumerate().skip(top).take(fit).enumerate() {
            let rect = [x + 12, rows_y + shown as i32 * ROW, row_w, ROW - 5];
            let selected = good.id == open.id;
            if selected {
                p.glow(rect);
                p.plate(rect, |glass| &glass.book.cards[2]);
                p.piece([rect[0] + row_w - 14, rect[1] + 12, 8, 8], |glass| &glass.tech.dot_cyan);
            } else {
                let hovered = p.hovered(rect);
                p.plate(rect, if hovered { |glass| &glass.book.cards[1] } else { |glass| &glass.book.cards[0] });
                p.hit(rect, Hit::Choice(i), None);
            }
            p.icon(rect[0] + 6, rect[1] + 4, 24, db_model::atoi(&good.id).max(0) as u32);
            // Told only where the list has more than one.
            let kind = if PARTS[self.farm_tab].3.is_empty() || self.farm_kind > 0 { "" } else { &good.kind };
            let kind_x = rect[0] + row_w - p.width(kind) - if selected { 20 } else { 8 };
            p.text(kind_x, rect[1] + 10, kind, if selected { TEXT } else { HINT });
            let room = kind_x - 8 - rect[0] - 38;
            let name = fit_words(&good.name, room, &|piece| p.font.bold_width(piece).ceil() as i32);
            p.bold(rect[0] + 38, rect[1] + 10, &name, WHITE);
            if name != good.name {
                p.parts.push(Part { rect, look: None, hit: (!selected).then_some(Hit::Choice(i)), tip: Some(good.name.clone()) });
            }
        }
        bar(p, [x + w - 9, rows_y, LIST[1] + LIST[3] - 12 - rows_y], [top, fit, goods.len()]);
    }

    fn item_banner(&self, p: &mut Parts<Hit>, open: &Good, farm: &Farm) {
        let [x, y, w, _] = BANNER;
        p.plate(BANNER, |glass| &glass.book.hero);
        let side = DB_HERO as i32;
        let corner = [x + 12, y + 10];
        p.piece([corner[0], corner[1], side, side], |glass| &glass.db.hero);
        let item = db_model::atoi(&farm.id).max(0) as u32;
        let picture = Picture::Papered(item);
        match self.gallery.ready(&picture, 64) {
            Some(true) => p.image([corner[0] + 10, corner[1] + 10, 64, 64], picture.key(64)),
            Some(false) => p.icon(corner[0] + 18, corner[1] + 18, 48, item),
            None => {}
        }
        let left = corner[0] + side + 16;
        let button = [x + w - 144, y + 52, 128, 30];
        let chip = format!("#{}", farm.id);
        let chip_w = p.width(&chip) + 34;
        let name_w = self.words(p, [left, y + 18], button[0] - left - chip_w - 24, 19, WHITE, &farm.name);
        let rect = [left + name_w + 10, y + 22, chip_w, 22];
        p.glass_button(rect, false, false, p.hovered(rect), true);
        p.text(rect[0] + 8, rect[1] + 5, &chip, HINT);
        p.piece([rect[0] + chip_w - 21, rect[1] + 4, 14, 14], |glass| &glass.item_card.copy);
        p.hit(rect, Hit::CopyId, Some("Copy the id".into()));
        let kind = match open.kind.as_str() {
            "Refine" => "REFINE",
            "Ores" => "ORE",
            "Cards" => "CARD",
            "Gear" => "GEAR",
            "Supplies" => "SUPPLY",
            _ => "LOOT",
        };
        let kind_w = pill(p, [left, y + 58], kind, AMBER);
        pill(p, [left + kind_w + 6, y + 58], "LIVE DROP RATES", SKY);

        let price = if farm.sells > 0 { format!("{} z", grouped(farm.sells)) } else { "nothing".into() };
        let price_x = button[0] + button[2] - p.bold_width(&price);
        p.bold(price_x, y + 26, &price, WHITE);
        p.text(price_x - p.width("An NPC pays:") - 6, y + 26, "An NPC pays:", HINT);
        super::glass::go_button(p, button, "View in Items", false);
        p.hit(button, Hit::FarmOpen, Some("Every source, its description and numbers".into()));
    }

    /// Three short answers: a number at the right of its label, and whose it is under them.
    fn summary(&self, p: &mut Parts<Hit>, farm: &Farm) {
        let best = farm.spots.iter().max_by_key(|spot| (!spot.rare(), spot.rate, spot.count));
        let top = farm.spots.iter().max_by_key(|spot| spot.count);
        let none = || ("".to_owned(), "-".to_owned());
        let rate = best.map_or_else(none, |spot| (spot.yours.clone(), spot.mob_name.clone()));
        let map = top.map_or_else(none, |spot| (many(spot.count.into(), "spawn"), self.map_name(&spot.map)));
        let shop = if farm.seller.is_empty() { (String::new(), "No shop".into()) } else { (format!("{} z", grouped(farm.price)), farm.seller.clone()) };
        let tiles = [("Best Drop Rate", rate, number(GREEN)), ("Most Spawns", map, number(SKY)), ("Also Sold By", shop, SECTION_TITLE)];
        let w = (PAGE[2] - 20) / 3;
        for (n, (label, (value, whose), rgb)) in tiles.into_iter().enumerate() {
            let tile = [PAGE[0] + n as i32 * (w + 10), TILES_Y, w, TILES_H];
            p.plate(tile, |glass| &glass.book.cards[0]);
            p.text(tile[0] + 14, tile[1] + 9, label, HINT);
            p.bold(tile[0] + w - 14 - p.bold_width(&value), tile[1] + 9, &value, rgb);
            let shown = p.fit(&whose, w - 28);
            p.text(tile[0] + 14, tile[1] + 28, &shown, WHITE);
            if shown != whose {
                p.parts.push(Part { rect: tile, look: None, hit: None, tip: Some(whose) });
            }
        }
    }

    fn spot_list(&self, p: &mut Parts<Hit>, farm: &Farm, now: u64) {
        let [x, _, w, _] = PAGE;
        let mut widths = 0;
        for (i, words) in SORTS.into_iter().enumerate().rev() {
            let chip_w = p.width(words) + 20;
            widths += chip_w;
            let rect = [x + w - widths, SPOTS_HEAD, chip_w, 24];
            let on = i == self.farm_sort;
            p.glass_button(rect, on, false, !on && p.hovered(rect), true);
            p.centred(rect, words, if on { WHITE } else { HINT }, false);
            if !on {
                p.hit(
                    rect,
                    Hit::FarmSort(i),
                    Some(["Where most of it drops a minute, of the spots you can hold", "The best drop rate first", "The most monsters first"][i].into()),
                );
            }
            widths += 4;
        }
        heading_line(p, [x, SPOTS_HEAD, w - widths - 12], "BEST FARMING SPOTS");
        let spots = self.spots();
        let top = self.spot_view(spots.len());
        if spots.is_empty() {
            let card = [x, SPOTS_Y, w, SPOT - 8];
            p.plate(card, |glass| &glass.book.cards[0]);
            p.text(x + 16, SPOTS_Y + 16, "No monster out in the world drops it. Its Items page tells every other source.", HINT);
        }
        let most = spots.iter().map(|spot| spot.rate).max().unwrap_or(0);
        let scrolls = spots.len() > SHOWN;
        for (shown, (i, spot)) in spots.iter().enumerate().skip(top).take(SHOWN).enumerate() {
            let card = [x, SPOTS_Y + shown as i32 * SPOT, w - if scrolls { 12 } else { 0 }, SPOT - 8];
            self.spot_card(p, i, spot, card, [spot.rate == most, false], now);
        }
        bar(p, [x + w - 5, SPOTS_Y, SHOWN as i32 * SPOT - 8], [top, SHOWN, spots.len()]);
        self.also(p, farm, spots.get(top).copied());
    }

    fn spot_card(&self, p: &mut Parts<Hit>, i: usize, spot: &Spot, card: [i32; 4], [best, _]: [bool; 2], now: u64) {
        let [x, y, w, _] = card;
        p.plate(card, |glass| &glass.book.cards[0]);
        p.plate([x + 10, y + 10, THUMB + 2, THUMB + 2], |glass| &glass.db.well);
        self.map_picture(p, [x + 11, y + 11], THUMB, &spot.map);
        let mob = db_model::atoi(&spot.mob).max(0) as u16;
        let left = x + THUMB + 24;
        self.picture(p, [left, y + 8], 48, Some(Picture::Mob(mob)), None, &spot.mob_name);

        let act = handbook::warp_to(&spot.map).allowed(spot.can_warp);
        let warp = [x + w - 92, y + 16, 80, 31];
        self.warp_button(p, warp, &act, "WARP", Hit::SpotWarp(i));
        let map = [warp[0], warp[1] + 37, 80, 31];
        p.glass_button(map, false, false, p.hovered(map), true);
        p.centred(map, "Map", WHITE, true);
        p.hit(map, Hit::SpotMap(i), Some("The map's page".into()));
        p.piece([warp[0] - 12, y + 14, 1, SPOT - 36], |glass| &glass.tech.line_slate);
        let right = warp[0] - 24;
        p.text(right - p.width("Your Rate"), y + 16, "Your Rate", HINT);
        let rate_w = art::title_width(p.font, &spot.yours, 18);
        self.words(p, [right - rate_w, y + 31], 120, 18, number(GREEN), &spot.yours);
        let base = format!("Base {}", spot.base);
        p.text(right - p.width(&base), y + 61, &base, HINT);
        p.parts.push(Part {
            rect: [right - 90, y + 12, 90, 66],
            look: None,
            hit: None,
            tip: Some("Yours: the server's rates, your level, VIP and gear. Base: the drop table's own.".into()),
        });

        let words = left + 58;
        let room = right - 96 - words;
        let boss = !spot.rank.is_empty();
        let (tag, tint) = match (boss, best) {
            (true, _) => (spot.rank, AMBER),
            (_, true) => ("BEST DROP", GREEN),
            _ => (spot.badge.label(), badge_rgb(spot.badge)),
        };
        let tag_w = p.width(tag) + 16;
        let shown = p.fit(&spot.mob_name, room - tag_w - 10);
        let name_w = p.link(words, y + 13, &shown, room - tag_w - 10, Hit::SpotMob(i));
        pill(p, [words + name_w + 10, y + 10], tag, tint);
        let sub = p.fit(&format!("Lv {} · {} · {}", spot.level, spot.race, spot.element), room);
        p.text(words, y + 34, &sub, HINT);

        let room = right - 90 - left;
        let line = y + 58;
        let note = self.client.act_note(&act.key, now);
        if note.text.is_empty() {
            let code = p.link(left, line, &spot.map, room, Hit::SpotMap(i));
            let name = Some(self.map_name(&spot.map)).filter(|name| *name != spot.map).unwrap_or_else(|| spot.map_name.clone());
            let place =
                [name, many(spot.count.into(), "spawn"), spot.respawn.clone()].into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" · ");
            let place = p.fit(&place, room - code - 10);
            p.text(left + code + 10, line, &place, TEXT);
        } else {
            let text = p.fit(&note.text, room);
            p.text(left, line, &text, if note.ok { OK } else { DANGER });
        }
        let mut at = left;
        let weak = if spot.weak.is_empty() { "Weak: none".into() } else { format!("Weak: {}", spot.weak) };
        at += pill(p, [at, y + 75], &weak, element_rgb(&spot.weak)) + 6;
        if let Some(kills) = spot.kills {
            at += pill(p, [at, y + 75], &format!("{} Kills", grouped(kills.into())), STEEL) + 6;
        }
        if best || boss {
            at += pill(p, [at, y + 75], spot.badge.label(), badge_rgb(spot.badge)) + 6;
        }
        // Whole sentences, as many as there's room for.
        let ends = spot.note.match_indices(". ").map(|(end, _)| end + 1).chain([spot.note.len()]);
        let whole = ends.map(|end| &spot.note[..end]).take_while(|words| p.width(words) <= right - at).last();
        let tip = whole.map_or_else(|| p.fit(&spot.note, right - at), str::to_owned);
        p.text(at + 2, y + 79, &tip, HINT);
        if tip != spot.note {
            p.parts.push(Part { rect: [at, y + 77, right - at, SMALL_H], look: None, hit: None, tip: Some(spot.note.clone()) });
        }
    }

    /// What else the first spot shown drops, and whether to buy the item instead.
    fn also(&self, p: &mut Parts<Hit>, farm: &Farm, spot: Option<&Spot>) {
        let [x, y, w, h] = ALSO;
        p.plate(ALSO, |glass| &glass.book.cards[0]);
        if let Some(spot) = spot {
            p.bold(x + 14, y + 10, &format!("ALSO DROPS ON {}", spot.map.to_uppercase()), SECTION_TITLE);
            let mut at = x + 14;
            for (i, (id, name, rate)) in spot.also.iter().enumerate() {
                let chip_w = p.width(name) + 36;
                if at + chip_w > x + w - 12 {
                    break;
                }
                let rect = [at, y + 31, chip_w, 26];
                p.glass_button(rect, false, false, p.hovered(rect), true);
                p.icon(at + 5, y + 34, 20, db_model::atoi(id).max(0) as u32);
                p.text(at + 28, y + 38, name, TEXT);
                p.hit(rect, Hit::SpotAlso(i), Some(format!("{name}: {rate} from {}", spot.mob_name)));
                at += chip_w + 6;
            }
        }
        let Some(tip) = handbook::quick_tip(farm, self.me.zeny) else { return };
        let strip = [x + 6, y + h - 32, w - 12, 26];
        p.plate(strip, |glass| &glass.book.well);
        p.db_icon([strip[0] + 8, strip[1] + 5, 16, 16], DbIcon::Coins);
        let label_w = p.bold(strip[0] + 32, strip[1] + 7, "Quick Tip:", SECTION_TITLE);
        let left = strip[0] + 32 + label_w + 8;
        let shown = p.fit(&tip, strip[0] + strip[2] - 8 - left);
        p.text(left, strip[1] + 7, &shown, TEXT);
        if shown != tip {
            p.parts.push(Part { rect: strip, look: None, hit: None, tip: Some(tip) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_fits_its_body() {
        for [x, y, w, h] in [TOOLS, LIST, PAGE, FILTER, BANNER, ALSO] {
            assert!(x >= BODY[0] && y >= BODY[1] && x + w <= BODY[0] + BODY[2] && y + h <= BODY[1] + BODY[3]);
        }
        for (n, (_, _, kinds, picks)) in PARTS.into_iter().enumerate() {
            assert!((n == ZENY) == kinds.is_empty() && picks.iter().skip(1).all(|pick| kinds.contains(pick)));
        }
        // The chips, then the tip.
        const { assert!(ALSO[3] >= 31 + 26 + 4 + 32 && TOOLS[1] + TOOLS[3] < UNDER[1]) };
    }
}
