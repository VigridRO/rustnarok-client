//! The Handbook's Maps: a map's floor over the whole page, with what's on it, beside the list of who lives there.

use super::art::{PLAN, Picture, plan_at, title_width};
use super::glass::{BODY, LEFT, bar, number};
use super::*;
use crate::glass::DbIcon;
use crate::vigrid::db_atlas::{self as model, Order};

/// Picks a legend mark out of the Glass art.
type Mark = fn(&crate::glass::Assets) -> &Texture;

const CANVAS: [i32; 4] = [BODY[0], BODY[1], BODY[2], glass::HEIGHT as i32 - BODY[1] - 10];
/// The monsters, NPCs or drops of the map.
const ROSTER: [i32; 4] = [690, 112, 266, 528];
const PLAN_AT: [i32; 2] = [74, 176];
const TITLE_AT: [i32; 2] = [32, 110];
const SWITCH: [i32; 4] = [562, 114, 118, 28];
const BACK: [i32; 4] = [612, 148, 68, 24];
const DOCK_Y: i32 = 649;
const DOCK_H: i32 = 32;
const WARP: [i32; 4] = [824, DOCK_Y, 132, DOCK_H];
const NAVIGATE: [i32; 4] = [698, DOCK_Y, 118, DOCK_H];
/// How far the list of maps moves from its place at the left, to hang under its button.
pub const DRAWER: [i32; 2] = [SWITCH[0] + SWITCH[2] - LEFT[0] - LEFT[2], SWITCH[1] + SWITCH[3] + 4 - LEFT[1]];

const LIST_Y: i32 = ROSTER[1] + 36;
const LIST_H: i32 = SIDES_Y - 8 - LIST_Y;
const SIDES_Y: i32 = ROSTER[1] + ROSTER[3] - 36;
const SPOT_H: i32 = 112;
const TILE: [i32; 2] = [117, 102];
const TILE_GAP: i32 = 8;
const TILE_ROWS: usize = 3;
const NAME_LINE: i32 = 14;
const LINE: i32 = 34;

const ORDERS: [(Order, &str); 3] = [(Order::Count, "Most first"), (Order::Respawn, "Slowest respawn first"), (Order::Name, "By name")];

impl Window {
    /// The atlas is up, not an NPC's page with its list.
    pub(super) fn on_atlas(&self) -> bool {
        !self.finding && self.section == Section::Maps && self.client.nav().current().0 != "npc"
    }

    fn page_row(&self, kind: &str, id: &str) -> Option<usize> {
        self.rows.iter().position(|row| row.link.kind == kind && row.link.id == id)
    }

    /// The roster's list that's open: monsters, NPCs, drops. A map without monsters starts on what it has.
    pub(super) fn side(&self) -> usize {
        let atlas = &self.atlas;
        self.side.unwrap_or(if !atlas.mobs.is_empty() || atlas.npcs.is_empty() && atlas.drops.is_empty() {
            0
        } else if !atlas.npcs.is_empty() {
            1
        } else {
            2
        })
    }

    /// The roster's scroll: [first row, rows shown, rows].
    pub(super) fn roster_view(&self) -> [usize; 3] {
        let (fit, all) = match self.side() {
            0 => (TILE_ROWS, self.atlas.mobs.len().saturating_sub(1).div_ceil(2)),
            1 => ((LIST_H / LINE) as usize, self.atlas.npcs.len()),
            _ => ((LIST_H / LINE) as usize, self.atlas.drops.len()),
        };
        [self.tops[0].min(all.saturating_sub(fit)), fit, all]
    }

    pub(super) fn over_roster(local: [f32; 2]) -> bool {
        inside(ROSTER, local)
    }

    pub(super) fn portals(&self) -> &[model::Portal] {
        // A server that doesn't tell them: the client's own tables do.
        if self.atlas.portals.is_empty() { &self.place.portals } else { &self.atlas.portals }
    }

    pub(super) fn atlas_page(&self, p: &mut Parts<Hit>, now: u64) {
        p.plate(CANVAS, |glass| &glass.book.well);
        let [left, top, w, h] = CANVAS;
        for x in (left + 44..left + w).step_by(44) {
            p.piece([x, top + 2, 1, h - 4], |glass| &glass.tech.grid_line);
        }
        for y in (top + 44..top + h).step_by(44) {
            p.piece([left + 2, y, w - 4, 1], |glass| &glass.tech.grid_line);
        }
        let side = crate::glass::COMPASS as i32;
        p.piece([left + 14, top + h - side - 44, side, side], |glass| &glass.book.compass);
        self.switch(p);

        let current = self.client.nav().current();
        let Some(page) = self.client.page().filter(|page| page.kind == "map") else {
            if !current.1.is_empty() {
                let name = self.map_name(&current.1);
                self.words(p, TITLE_AT, SWITCH[0] - TITLE_AT[0] - 12, 24, WHITE, &name);
            }
            self.page_note(p, [TITLE_AT[0] + 2, TITLE_AT[1] + 52], 420);
            return;
        };
        let map = field(&page.head, 0);
        self.title_block(p, map);
        self.plan(p, map);
        self.floors(p, map);
        self.roster(p);
        self.dock(p, map, now);
    }

    fn switch(&self, p: &mut Parts<Hit>) {
        p.glass_button(SWITCH, self.drawer, false, p.hovered(SWITCH), true);
        let [x, y, w, h] = SWITCH;
        p.bold(x + 14, y + (h - SMALL_H) / 2 + 1, "Switch Map", WHITE);
        chevron(p, [x + w - 20, y + 11]);
        p.hit(SWITCH, Hit::Drawer, Some("Every map, NPC and shop".into()));
        self.back_button(p, BACK);
    }

    /// The way back, where there's one.
    pub(super) fn back_button(&self, p: &mut Parts<Hit>, rect: [i32; 4]) {
        if self.origin.is_none() && self.client.nav().crumbs().len() < 2 {
            return;
        }
        p.glass_button(rect, false, false, p.hovered(rect), true);
        p.db_icon([rect[0] + 8, rect[1] + 4, 16, 16], DbIcon::Back);
        p.text(rect[0] + 28, rect[1] + 6, "back", TEXT);
        p.hit(rect, Hit::Back, None);
    }

    fn title_block(&self, p: &mut Parts<Hit>, map: &str) {
        let name = self.map_name(map);
        self.words(p, TITLE_AT, SWITCH[0] - TITLE_AT[0] - 12, 24, WHITE, &name);
        let [mut x, y] = [TITLE_AT[0], TITLE_AT[1] + 38];
        let w = p.width(map) + 36;
        let rect = [x, y, w, 22];
        p.plate(rect, if p.hovered(rect) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
        p.text(x + 10, y + 5, map, 0xF0CA76);
        p.piece([x + w - 21, y + 4, 14, 14], |glass| &glass.item_card.copy);
        p.hit(rect, Hit::CopyId, Some("Copy the map's code".into()));
        x += w + 6;
        if let Some(kind) = model::kind(map, !self.floors.is_empty()) {
            let w = p.width(kind) + 20;
            p.pill([x, y, w, 22], SKY);
            p.text(x + 10, y + 5, kind, number(SKY));
            x += w + 6;
        }
        let atlas = &self.atlas;
        let words = format!("{} · {} · {}", many(atlas.mobs.len() as i64, "Mob"), many(atlas.total, "Spawn"), many(atlas.npcs.len() as i64, "NPC"));
        let w = p.width(&words) + 20;
        p.plate([x, y, w, 22], |glass| &glass.book.frost[0]);
        p.text(x + 10, y + 5, &words, TEXT);
        x += w + 6;
        if atlas.anywhere > 0 {
            let words = if atlas.clusters.is_empty() { "Spawns anywhere on this map".to_owned() } else { format!("{} more anywhere", atlas.anywhere) };
            let rect = [x, y, p.width(&words) + 20, 22];
            p.pill(rect, STEEL);
            p.text(x + 10, y + 5, &words, HINT);
            p.parts.push(Part { rect, look: None, hit: None, tip: Some("The server puts these anywhere on the map each time, so they have no mark".into()) });
        }
    }

    /// The floor and what's marked on it.
    fn plan(&self, p: &mut Parts<Hit>, map: &str) {
        let picture = Picture::Plan(crate::navigation::map_key(map));
        let bounds = self.place.bounds;
        match self.gallery.ready(&picture, PLAN[0]) {
            Some(true) => p.image([PLAN_AT[0], PLAN_AT[1], PLAN[0], PLAN[1]], picture.key(PLAN[0])),
            Some(false) => p.centred([PLAN_AT[0], PLAN_AT[1] + PLAN[1] / 2, PLAN[0], 20], "Your game data has no floor for this map.", HINT, false),
            None => {}
        }
        let Some(bounds) = bounds else { return };
        let at = |cell: [f32; 2]| {
            let [x, y] = plan_at(bounds, cell);
            [PLAN_AT[0] + x.round() as i32, PLAN_AT[1] + y.round() as i32]
        };
        let scale = super::art::plan_scale(bounds);
        let atlas = &self.atlas;
        // Where words already are: others there would only make both unreadable.
        let mut taken: Vec<[i32; 4]> = Vec::new();
        for spot in atlas.clusters.iter().filter(|spot| spot.rare.is_none()) {
            let side = ((spot.reach * 2.0 * scale) as i32).clamp(34, 150);
            let [x, y] = at(spot.cell);
            let rect = [x - side / 2, y - side / 2, side, side];
            p.piece(rect, |glass| &glass.book.cluster);
            p.centred(rect, &format!("×{}", spot.count), WHITE, true);
            taken.push([x - 14, y - 8, 28, 16]);
            self.mob_hit(p, rect, &spot.mob, format!("{} monsters here, mostly {} (×{})", spot.count, spot.name, spot.most));
        }
        for spot in &atlas.clusters {
            let Some(wait) = &spot.rare else { continue };
            let [x, y] = at(spot.cell);
            let rect = [x - 14, y - 14, 28, 28];
            p.piece(rect, |glass| &glass.book.rare);
            label(p, &mut taken, [x, y, 14], &format!("Rare {wait}"), number(VIOLET));
            self.mob_hit(p, rect, &spot.mob, format!("{}, respawn {wait}", spot.name));
        }
        if self.side() == 1 {
            for (id, name, cell) in &atlas.npcs {
                let Some((x, y)) = cell.split_once(", ") else { continue };
                let [x, y] = at([x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)]);
                let rect = [x - 5, y - 5, 10, 10];
                p.piece(rect, |glass| &glass.db.dot);
                if let Some(row) = self.page_row("npc", id) {
                    p.hit(rect, Hit::Link(row), Some(name.clone()));
                }
            }
        }
        let mut named: Vec<&str> = Vec::new();
        for (i, portal) in self.portals().iter().enumerate() {
            let [x, y] = at(portal.cell);
            let inner = portal.to == map;
            let half = if inner { 8 } else { 13 };
            let rect = [x - half, y - half, half * 2, half * 2];
            p.piece(rect, |glass| &glass.book.portal);
            if inner {
                p.parts.push(Part { rect, look: None, hit: None, tip: Some("Leads elsewhere on this map".into()) });
                continue;
            }
            let name = self.map_name(&portal.to);
            let floor = self.floors.iter().find(|(own, _)| *own == portal.to).map(|(_, floor)| floor);
            // Every door of a town leads inside it: said once.
            if !named.contains(&portal.to.as_str()) && label(p, &mut taken, [x, y, half], &format!("To {}", floor.unwrap_or(&name)), 0xBFE8FF) {
                named.push(&portal.to);
            }
            p.hit(rect, Hit::Portal(i), Some(format!("Open {name}")));
        }
    }

    fn mob_hit(&self, p: &mut Parts<Hit>, rect: [i32; 4], mob: &str, tip: String) {
        p.parts.push(Part { rect, look: None, hit: self.page_row("mob", mob).map(Hit::Link), tip: Some(tip) });
    }

    fn floors(&self, p: &mut Parts<Hit>, map: &str) {
        let floors = &self.floors;
        if floors.is_empty() {
            return;
        }
        // Around the open one when there are more than fit.
        const MOST: usize = 9;
        let own = floors.iter().position(|(floor, _)| floor == map).unwrap_or(0);
        let first = own.saturating_sub(MOST / 2).min(floors.len().saturating_sub(MOST));
        let shown = floors.len().min(MOST) as i32;
        let [x, w, step] = [24, 44, 38];
        let mut y = PLAN_AT[1] + 10 + (300 - shown * step).max(0) / 2;
        p.plate([x, y, w, shown * step + 6], |glass| &glass.book.capsule);
        y += 5;
        for (i, (floor, label)) in floors.iter().enumerate().skip(first).take(MOST) {
            let rect = [x + 5, y, w - 10, step - 4];
            if floor == map {
                p.plate(rect, |glass| &glass.book.frost[2]);
                p.centred(rect, label, 0xF0CA76, true);
            } else {
                if p.hovered(rect) {
                    p.plate(rect, |glass| &glass.book.frost[1]);
                }
                p.centred(rect, label, TEXT, true);
                p.hit(rect, Hit::Floor(i), Some(self.map_name(floor)));
            }
            y += step;
        }
    }

    fn roster(&self, p: &mut Parts<Hit>) {
        let [x, y, w, _] = ROSTER;
        p.plate(ROSTER, |glass| &glass.book.panel);
        let side = self.side();
        let atlas = &self.atlas;
        let title = ["SPAWN ROSTER", "NPCS HERE", "MAP DROPS"][side];
        p.bold(x + 14, y + 13, title, SECTION_TITLE);
        match side {
            0 => self.monsters(p),
            1 => {
                let rows = atlas.npcs.iter().map(|(id, name, cell)| (["npc", id], name, cell, None));
                self.lines(p, rows.collect(), "No listed NPC on this map.");
            }
            _ => {
                let rows = atlas.drops.iter().map(|(id, name, rate)| (["item", id], name, rate, id.parse().ok()));
                self.lines(p, rows.collect(), "No drop of the map's own.");
            }
        }
        let [top, shown, all] = self.roster_view();
        let [from, tall] = if side == 0 { [LIST_Y + SPOT_H + 8, TILE_ROWS as i32 * (TILE[1] + TILE_GAP) - TILE_GAP] } else { [LIST_Y, LIST_H] };
        bar(p, [x + w - 8, from, tall], [top, shown, all]);
        let labels = [format!("Mobs {}", atlas.mobs.len()), format!("NPCs {}", atlas.npcs.len()), format!("Drops {}", atlas.drops.len())];
        let [each, gap] = [78, 4];
        for (i, label) in labels.iter().enumerate() {
            let rect = [x + 12 + i as i32 * (each + gap), SIDES_Y, each, 26];
            let on = i == side;
            p.plate(rect, if on { |glass| &glass.book.pills[1] } else { |glass| &glass.book.frost[0] });
            p.centred(rect, label, if on || p.hovered(rect) { WHITE } else { TEXT }, on);
            if !on {
                p.hit(rect, Hit::Side(i), None);
            }
        }
    }

    fn monsters(&self, p: &mut Parts<Hit>) {
        let [x, y, w, _] = ROSTER;
        let atlas = &self.atlas;
        for (i, (order, tip)) in ORDERS.iter().enumerate() {
            let rect = [x + w - 12 - (3 - i as i32) * 30 + 2, y + 7, 28, 24];
            let on = *order == self.order;
            p.plate(rect, if on { |glass| &glass.book.pills[1] } else { |glass| &glass.book.frost[0] });
            match i {
                0 => p.db_icon([rect[0] + 6, rect[1] + 4, 16, 16], DbIcon::Chart),
                1 => p.db_icon([rect[0] + 6, rect[1] + 4, 16, 16], DbIcon::Clock),
                _ => p.centred(rect, "AZ", WHITE, true),
            }
            p.hit(rect, Hit::Order(i), Some((*tip).into()));
        }
        let Some(first) = atlas.mobs.first() else {
            p.text(x + 14, LIST_Y + 10, "No monsters live here.", HINT);
            return;
        };
        let card = [x + 12, LIST_Y, w - 24, SPOT_H];
        p.plate(card, |glass| &glass.book.frost[2]);
        self.picture(p, [card[0] + 6, card[1] + 20], 72, mob_picture(&first.id), None, &first.name);
        let left = card[0] + 86;
        let room = card[0] + card[2] - left - 6;
        // A name too long for one line has two smaller ones, and what's under it moves down.
        let down = if title_width(p.font, &first.name, 14) <= room {
            self.words(p, [left, card[1] + 6], room, 14, WHITE, &first.name);
            0
        } else {
            for (n, line) in name_lines(&first.name, room, &|piece| p.font.bold_width(piece).ceil() as i32).iter().enumerate() {
                p.bold(left, card[1] + 6 + n as i32 * NAME_LINE, line, WHITE);
            }
            6
        };
        p.pill([left, card[1] + 30 + down, p.width("TOP SPAWN") + 14, 18], AMBER);
        p.text(left + 7, card[1] + 33 + down, "TOP SPAWN", number(AMBER));
        p.text(left, card[1] + 56 + down, &respawn(first), TEXT);
        self.words(p, [left, card[1] + 74 + down], 90, 18, SECTION_TITLE, &format!("×{}", first.count));
        let percent = atlas.percent(first.count);
        let ring = Picture::Ring(percent);
        let rect = [card[0] + card[2] - 62, card[1] + 50, 54, 54];
        if self.gallery.ready(&ring, rect[2]) == Some(true) {
            p.image(rect, ring.key(rect[2]));
        }
        p.centred(rect, &format!("{percent}%"), WHITE, true);
        self.mob_hit(p, card, &first.id, format!("{} of the {} monsters here", first.count, atlas.total));

        let rest = atlas.rest(self.order);
        let [top, shown, _] = self.roster_view();
        for (i, mob) in rest.into_iter().skip(top * 2).take(shown * 2).enumerate() {
            let [col, row] = [i as i32 % 2, i as i32 / 2];
            let card = [x + 12 + col * (TILE[0] + TILE_GAP), LIST_Y + SPOT_H + 8 + row * (TILE[1] + TILE_GAP), TILE[0], TILE[1]];
            let rare = mob.rare;
            if rare {
                p.plate(card, |glass| &glass.book.frost[3]);
            } else {
                p.plate(card, if p.hovered(card) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
            }
            let names = name_lines(&mob.name, card[2] - 12, &|piece| p.font.bold_width(piece).ceil() as i32);
            // Two lines of name: the picture goes up a little and the respawn down.
            let [picture_y, name_y, respawn_y] = if names.len() > 1 { [2, 54, 83] } else { [6, 62, 80] };
            self.picture(p, [card[0] + (card[2] - 52) / 2, card[1] + picture_y], 52, mob_picture(&mob.id), None, &mob.name);
            let count = format!("×{}", mob.count);
            let badge_w = p.bold_width(&count) + 14;
            let color = if rare { AMBER } else { SKY };
            p.pill([card[0] + card[2] - badge_w - 5, card[1] + 5, badge_w, 18], color);
            p.bold(card[0] + card[2] - badge_w + 2, card[1] + 8, &count, number(color));
            for (n, line) in names.iter().enumerate() {
                p.centred([card[0] - 20, card[1] + name_y + n as i32 * NAME_LINE, card[2] + 40, 16], line, WHITE, true);
            }
            p.centred([card[0] + 2, card[1] + respawn_y, card[2] - 4, 14], &respawn(mob), if rare { number(AMBER) } else { HINT }, false);
            self.mob_hit(p, card, &mob.id, mob.name.clone());
        }
    }

    /// NPCs or drops, a line each: what it opens, its name, the words at its right, and an item's icon.
    #[allow(clippy::type_complexity)]
    fn lines(&self, p: &mut Parts<Hit>, rows: Vec<([&str; 2], &String, &String, Option<u32>)>, none: &str) {
        let [x, _, w, _] = ROSTER;
        if rows.is_empty() {
            p.text(x + 14, LIST_Y + 10, none, HINT);
            return;
        }
        let [top, shown, _] = self.roster_view();
        for (i, ([kind, id], name, right, icon)) in rows.into_iter().skip(top).take(shown).enumerate() {
            let rect = [x + 12, LIST_Y + i as i32 * LINE, w - 26, LINE - 4];
            p.plate(rect, if p.hovered(rect) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
            let mut left = rect[0] + 10;
            if let Some(icon) = icon {
                p.icon(left - 4, rect[1] + 3, 24, icon);
                left += 26;
            }
            let right_w = p.width(right);
            p.text(rect[0] + rect[2] - right_w - 8, rect[1] + 9, right, SECTION_TITLE);
            let shown = p.fit(name, rect[0] + rect[2] - right_w - 16 - left);
            p.text(left, rect[1] + 9, &shown, WHITE);
            if let Some(row) = self.page_row(kind, id) {
                p.hit(rect, Hit::Link(row), (shown != *name).then(|| name.clone()));
            }
        }
    }

    fn dock(&self, p: &mut Parts<Hit>, map: &str, now: u64) {
        let can = self.client.page().is_none_or(|page| page.kind != "map" || field(&page.head, 1) != "0");
        let act = handbook::warp_to(map).allowed(can);
        let note = self.client.act_note(&act.key, now);
        let busy = self.client.act_busy(&act.key);
        let (words, rgb) =
            if note.text.is_empty() { ("Click a pin or a card to inspect".to_owned(), TEXT) } else { (note.text, if note.ok { OK } else { DANGER }) };
        let words = p.fit(&words, 330);
        let tip = [28, DOCK_Y, p.width(&words) + 44, DOCK_H];
        p.plate(tip, |glass| &glass.book.capsule);
        p.db_icon([tip[0] + 12, DOCK_Y + 8, 16, 16], DbIcon::Info);
        p.text(tip[0] + 33, DOCK_Y + 11, &words, rgb);

        let clusters = &self.atlas.clusters;
        let mut legend: Vec<(&str, Mark)> = Vec::new();
        if clusters.iter().any(|spot| spot.rare.is_none()) {
            legend.push(("Cluster", |glass| &glass.book.cluster));
        }
        if clusters.iter().any(|spot| spot.rare.is_some()) {
            legend.push(("Rare", |glass| &glass.book.rare));
        }
        if !self.portals().is_empty() {
            legend.push(("Portal", |glass| &glass.book.portal));
        }
        let w = legend.iter().map(|(label, _)| p.width(label) + 34).sum::<i32>() + 12;
        let mut x = NAVIGATE[0] - 14 - w;
        if !legend.is_empty() {
            p.plate([x, DOCK_Y, w, DOCK_H], |glass| &glass.book.capsule);
            x += 12;
        }
        for (label, mark) in legend {
            p.piece([x, DOCK_Y + 8, 16, 16], mark);
            x += p.text(x + 21, DOCK_Y + 11, label, TEXT) + 34;
        }

        let known = self.place.known;
        p.plate(NAVIGATE, |glass| &glass.book.capsule);
        if known && p.hovered(NAVIGATE) {
            p.plate(NAVIGATE, |glass| &glass.book.pills[0]);
        }
        p.db_icon([NAVIGATE[0] + 16, DOCK_Y + 8, 16, 16], DbIcon::Compass);
        p.bold(NAVIGATE[0] + 39, DOCK_Y + 11, "AUTO WALK", if known { WHITE } else { DIMMED });
        let tip = if known { "Walk there by itself" } else { "The navigation doesn't know this map" };
        p.parts.push(Part { rect: NAVIGATE, look: None, hit: known.then_some(Hit::Navigate), tip: Some(tip.into()) });

        if !act.enabled {
            p.plate(WARP, |glass| &glass.book.capsule);
            p.centred(WARP, "no warp", HINT, false);
            p.parts.push(Part { rect: WARP, look: None, hit: None, tip: Some(act.tooltip) });
            return;
        }
        if !busy {
            p.glow(WARP);
        }
        p.plate(WARP, |glass| &glass.book.pills[1]);
        p.db_icon([WARP[0] + 18, DOCK_Y + 8, 16, 16], DbIcon::Wing);
        p.bold(WARP[0] + 42, DOCK_Y + 11, if busy { "WARPING..." } else { "WARP HERE" }, WHITE);
        if !busy {
            p.hit(WARP, Hit::PageWarp, Some(act.tooltip));
        }
    }

    /// The list of a Database section as a drawer over the page, `[dx, dy]` from its place at the left.
    pub(super) fn drawer(&self, p: &mut Parts<Hit>, [dx, dy]: [i32; 2]) {
        p.above();
        // A press anywhere else puts it away.
        p.hit([0, BODY[1], glass::WIDTH as i32, glass::HEIGHT as i32 - BODY[1]], Hit::Drawer, None);
        let first = p.parts.len();
        p.pointer = [p.pointer[0] - dx as f32, p.pointer[1] - dy as f32];
        p.plate(LEFT, |glass| &glass.book.panel);
        p.hit(LEFT, Hit::Window, None);
        self.glass_list(p);
        p.pointer = [p.pointer[0] + dx as f32, p.pointer[1] + dy as f32];
        for part in &mut p.parts[first..] {
            part.rect[0] += dx;
            part.rect[1] += dy;
        }
    }
}

/// Words centred under a mark at `[x, y]`, `half` px from its middle to its edge (over it at the plan's bottom), unless
/// others are there already: whether they went there.
fn label(p: &mut Parts<Hit>, taken: &mut Vec<[i32; 4]>, [x, y, half]: [i32; 3], words: &str, rgb: u32) -> bool {
    let shown = p.fit(words, 150);
    let w = p.width(&shown) + 14;
    let left = (x - w / 2).clamp(CANVAS[0] + 4, ROSTER[0] - w - 4);
    let under = y + half + 1;
    let y = if under + 18 > DOCK_Y - 4 { y - half - 19 } else { under };
    let rect = [left, y, w, 18];
    if taken.iter().any(|own| own[0] < rect[0] + w && rect[0] < own[0] + own[2] && own[1] < rect[1] + 18 && rect[1] < own[1] + own[3]) {
        return false;
    }
    p.plate(rect, |glass| &glass.book.frost[0]);
    p.text(left + 7, y + 3, &shown, rgb);
    taken.push(rect);
    true
}

/// A small arrow that points down.
pub fn chevron(p: &mut Parts<Hit>, [x, y]: [i32; 2]) {
    for n in 0..4 {
        p.piece([x + n, y + n, 8 - 2 * n, 1], |glass| &glass.tech.line_cyan);
    }
}

pub fn mob_picture(id: &str) -> Option<Picture> {
    id.parse().ok().map(Picture::Mob)
}

/// A monster's name over at most two lines, broken between words; "…" only where two lines don't hold it.
pub fn name_lines(name: &str, width: i32, measure: &dyn Fn(&str) -> i32) -> Vec<String> {
    let mut lines = wrap_px(name, width, measure);
    if lines.len() > 2 {
        let rest = lines[1..].join(" ");
        lines.truncate(1);
        lines.push(fit_px(&rest, width, measure));
    }
    lines
}

fn respawn(mob: &model::Mob) -> String {
    if mob.respawn.is_empty() { "special respawn".into() } else { format!("respawn {}", mob.wait()) }
}

pub fn many(count: i64, what: &str) -> String {
    format!("{} {what}{}", db_model::thousands(&count.to_string()), if count == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_takes_two_lines() {
        let lines = |name| name_lines(name, 105, &|text| text.chars().count() as i32 * 7);
        assert_eq!(lines("Ghoul"), ["Ghoul"]);
        assert_eq!(lines("Zombie Slaughter"), ["Zombie", "Slaughter"]);
        assert_eq!(lines("Training Dummy (Neutral)"), ["Training Dummy", "(Neutral)"]);
        assert_eq!(lines("Extraordinary Commander Extraordinary"), ["Extraordinary", "Commander Extr…"]);
    }

    #[test]
    fn the_atlas_fits_its_canvas() {
        let within = |[x, y, w, h]: [i32; 4], [left, top, wide, tall]: [i32; 4]| x >= left && y >= top && x + w <= left + wide && y + h <= top + tall;
        for rect in [ROSTER, SWITCH, BACK, WARP, NAVIGATE, [PLAN_AT[0], PLAN_AT[1], PLAN[0], PLAN[1]]] {
            assert!(within(rect, CANVAS), "{rect:?}");
        }
        const { assert!(PLAN_AT[0] + PLAN[0] <= ROSTER[0] && PLAN_AT[1] + PLAN[1] <= DOCK_Y) };
        const { assert!(LIST_Y + SPOT_H + 8 + TILE_ROWS as i32 * (TILE[1] + TILE_GAP) <= SIDES_Y) };
        assert!(within([LEFT[0] + DRAWER[0], LEFT[1] + DRAWER[1], LEFT[2], LEFT[3]], [0, 0, glass::WIDTH as i32, glass::HEIGHT as i32]));
        assert_eq!((many(1, "Mob"), many(1200, "Spawn")), ("1 Mob".into(), "1,200 Spawns".into()));
    }
}
