//! The Handbook's pages of rows: Guides (a list of choices on the left, the chosen one's rows on
//! the right), and the one search's results over the whole body.

use super::art::Picture;
use super::glass::{BODY, LEFT, LIST_BOTTOM, PAGE_W, RIGHT, W, X, badge, badge_width, bar, heading_row, labelled};
use super::*;
use crate::glass::DbIcon;
use crate::vigrid::db_handbook::{self as handbook, Reply, Row, RowKind, link};

const CHOICE: i32 = 47;
const CHOICES_Y: i32 = LEFT[1] + 8;
const THUMB: i32 = 40;
/// The search's results use the whole body.
const WIDE_X: i32 = BODY[0] + 14;
const WIDE_W: i32 = BODY[2] - 28 - 12;
/// How many results a kind shows in the search over them all.
const GROUP: usize = 6;

/// An entry of the left list: its id and its words.
pub(super) struct Choice {
    pub id: String,
    pub name: String,
    pub sub: String,
}

impl Window {
    /// Where the page's rows are drawn: x, y, width, height.
    pub(super) fn sheet_area(&self) -> [i32; 4] {
        if self.finding { [WIDE_X, BODY[1] + 8, WIDE_W, BODY[3] - 16] } else { [X, RIGHT[1] + 8, PAGE_W, RIGHT[3] - 14] }
    }

    /// The left list of Farming and Guides, and the chosen one.
    pub(super) fn choices(&self) -> (Vec<Choice>, usize) {
        let choice = |id: String, name: String, sub: String| Choice { id, name, sub };
        let list: Vec<Choice> = match self.section {
            Section::Farming => self.goods().iter().map(|good| choice(good.id.clone(), good.name.clone(), good.kind.clone())).collect(),
            Section::Guides => self.pages().iter().map(|page| choice(page.id.clone(), page.title.clone(), page.summary.clone())).collect(),
            _ => Vec::new(),
        };
        let at = list.iter().position(|row| row.id == self.chosen(self.section)).unwrap_or(0);
        (list, at)
    }

    /// What the server has to send for the page on screen.
    pub(super) fn wanted(&self) -> Vec<String> {
        let mut wanted = vec!["index".to_owned()];
        match self.section {
            Section::Home | Section::Leveling => wanted.extend(["leveling".into(), "me".into()]),
            Section::Monsters => wanted.push("leveling".into()),
            Section::Farming => {
                // Its parts are known from what there is to farm.
                wanted.push("farming".into());
                if self.on_zeny() {
                    wanted.push(self.zeny_page().into());
                } else {
                    wanted.extend(self.open_good().map(|good| format!("farm {}", good.id)));
                }
            }
            Section::Guides => {
                let (list, at) = self.choices();
                if let Some(page) = list.get(at) {
                    wanted.push(format!("page {}", page.id));
                    if page.id == "rates" {
                        wanted.push("rates".into());
                    }
                }
            }
            _ => {}
        }
        if self.finding && handbook::level_query(self.client.found_text()).is_some() {
            wanted.push("leveling".into());
        }
        wanted
    }

    /// The rows of the page on screen; None where they aren't these.
    pub(super) fn sheet_rows(&self, font: &Font) -> Vec<Row> {
        let sheet = handbook::Sheet { width: self.sheet_area()[2], measure: &|text| font.width(text).ceil() as i32, map_name: &|map| self.map_name(map) };
        if self.finding {
            return self.results(&sheet);
        }
        let (list, at) = self.choices();
        let Some(choice) = list.get(at) else { return Vec::new() };
        match self.section {
            Section::Guides => {
                let Some(Reply::Page(page)) = self.reply(&format!("page {}", choice.id)) else { return Vec::new() };
                let mut rows = sheet.guide(page);
                if let (true, Some(Reply::Rates(rates))) = (choice.id == "rates", self.reply("rates")) {
                    rows.extend(sheet.rates(rates));
                }
                rows
            }
            _ => Vec::new(),
        }
    }

    fn results(&self, sheet: &handbook::Sheet) -> Vec<Row> {
        let text = self.client.found_text();
        if text.trim().is_empty() {
            let Some(Reply::Index { lookups, .. }) = self.reply("index") else { return Vec::new() };
            let rows = lookups.iter().map(|(label, look)| Row::card(link("look", look, label), String::new())).collect();
            return sheet.results(vec![("Popular lookups", rows)]);
        }
        if let Some(levels) = handbook::level_query(text) {
            return self.leveling().map(|(_, maps)| sheet.levels(maps, levels)).unwrap_or_default();
        }
        let guides = handbook::find_pages(self.pages(), text).into_iter().map(|page| Row::card(link("guide", &page.id, &page.title), page.summary.clone()));
        let found = |tab: usize| {
            let kind = TABS[tab].page_kind;
            self.client.found(tab).rows.iter().take(GROUP).map(move |row| Row::card(link(kind, &row.id, &row.name), row.sub.clone())).collect::<Vec<Row>>()
        };
        // The server finds maps by their file's name only; players know them by the other one.
        let mut maps = self.maps_named(text, GROUP);
        for row in &self.client.found(4).rows {
            if maps.len() < GROUP && !maps.iter().any(|(map, _)| *map == row.id) {
                maps.push((row.id.clone(), self.map_name(&row.id)));
            }
        }
        let maps = maps.into_iter().map(|(map, name)| Row::card(link("map", &map, &name), map)).collect();
        let rows = sheet.results(vec![
            ("Guides", guides.collect()),
            ("Items", found(0)),
            ("Equipment", found(1)),
            ("Monsters", found(2)),
            ("Maps", maps),
            ("NPCs", found(3)),
        ]);
        let waiting = (0..TABS.len()).any(|tab| self.client.found_waits(tab));
        if !rows.is_empty() {
            return rows;
        }
        let error = (0..TABS.len()).map(|tab| self.client.found(tab).msg.as_str()).find(|msg| !msg.is_empty());
        sheet.note(if waiting { "Searching..." } else { error.unwrap_or("Nothing found.") })
    }

    /// The left list.
    pub(super) fn choice_list(&self, p: &mut Parts<Hit>) {
        let (list, at) = self.choices();
        let (top, fit) = self.choice_view(list.len());
        let scrolls = list.len() > fit;
        for (shown, (i, choice)) in list.iter().enumerate().skip(top).take(fit).enumerate() {
            let rect = [LEFT[0] + 8, CHOICES_Y + shown as i32 * CHOICE, LEFT[2] - if scrolls { 24 } else { 16 }, CHOICE - 5];
            let selected = i == at;
            if selected {
                p.glow(rect);
            } else {
                p.hit(rect, Hit::Choice(i), None);
            }
            let hovered = p.hovered(rect);
            p.plate(
                rect,
                if selected {
                    |glass| &glass.book.cards[2]
                } else if hovered {
                    |glass| &glass.book.cards[1]
                } else {
                    |glass| &glass.book.cards[0]
                },
            );
            let x = rect[0] + 10;
            let room = rect[0] + rect[2] - 8 - x;
            let name = fit_px(&choice.name, room, &|piece| p.font.bold_width(piece).ceil() as i32);
            p.bold(x, rect[1] + if choice.sub.is_empty() { 14 } else { 6 }, &name, WHITE);
            let sub = p.fit(&choice.sub, room);
            p.text(x, rect[1] + 22, &sub, if selected { TEXT } else { HINT });
        }
        bar(p, [LEFT[0] + LEFT[2] - 10, CHOICES_Y, LIST_BOTTOM - CHOICES_Y], [top, fit, list.len()]);
    }

    /// The first choice shown, and how many fit.
    pub(super) fn choice_view(&self, count: usize) -> (usize, usize) {
        let fit = ((LIST_BOTTOM - CHOICES_Y) / CHOICE) as usize;
        (self.choice_top.min(count.saturating_sub(fit)), fit)
    }

    /// Instead of a page: on its way, or why there's none.
    pub(super) fn guide_note(&self, p: &mut Parts<Hit>, [x, y]: [i32; 2], w: i32, what: &str) {
        let msg = self.client.guide(what).map_or("", |guide| guide.msg.as_str());
        if msg.is_empty() {
            p.text(x, y, "Loading...", HINT);
            return;
        }
        let lines = wrap_px(msg, w, &|piece| p.width(piece));
        for (n, line) in lines.iter().enumerate() {
            p.text(x, y + n as i32 * 16, line, DANGER);
        }
        p.link(x, y + lines.len() as i32 * 16 + 4, "Try again", w, Hit::RetryGuide);
    }

    pub(super) fn sheet(&self, p: &mut Parts<Hit>, now: u64) {
        let [x, y0, w, h] = self.sheet_area();
        if self.sheet.is_empty() {
            let wanted = self.wanted();
            let failed = wanted.iter().find(|what| self.client.guide(what).is_some_and(|guide| !guide.msg.is_empty()));
            let what = failed.or(wanted.last()).map_or("index", String::as_str);
            self.guide_note(p, [x + 4, y0 + 8], w, what);
            return;
        }
        let top = self.sheet_top();
        let fit = handbook::rows_fit(&self.sheet, top, h);
        let mut y = y0;
        for (i, row) in self.sheet.iter().enumerate().skip(top).take(fit) {
            match row.kind {
                RowKind::Title => heading_row(p, [x, y, w], &row.text),
                RowKind::Head => _ = p.bold(x, y + 9, &row.text, SECTION_TITLE),
                RowKind::Text => _ = p.text(x, y, &row.text, TEXT),
                RowKind::Note => _ = p.text(x, y, &row.text, HINT),
                RowKind::Bullet => {
                    p.piece([x + 2, y + 4, 7, 7], |glass| &glass.db.diamond);
                    p.text(x + 14, y, &row.text, TEXT);
                }
                RowKind::Hanging => _ = p.text(x + 14, y, &row.text, TEXT),
                RowKind::Value => {
                    p.glass_card([x, y, w, 21], false);
                    p.text(x + 10, y + 4, &row.text, TEXT);
                    p.bold(x + w - 10 - p.bold_width(&row.sub), y + 4, &row.sub, WHITE);
                }
                RowKind::Card => self.card(p, i, row, [x, y, w], now),
            }
            y += row.height();
        }
        let max = handbook::scroll_max(&self.sheet, h);
        let bar_x = if self.finding { BODY[0] + BODY[2] - 10 } else { X + W - 3 };
        bar(p, [bar_x, y0, h], [top, fit, if max > 0 { fit + max } else { fit }]);
    }

    fn card(&self, p: &mut Parts<Hit>, i: usize, row: &Row, [x, y, w]: [i32; 3], now: u64) {
        let h = row.height() - 6;
        p.glass_card([x, y, w, h], false);
        let corner = [x + 6, y + (h - THUMB) / 2];
        p.plate([corner[0] - 1, corner[1] - 1, THUMB + 2, THUMB + 2], |glass| &glass.db.well);
        let number = db_model::atoi(&row.link.id).max(0) as u32;
        match row.link.kind.as_str() {
            "item" => p.icon(corner[0] + 8, corner[1] + 8, 24, number),
            "map" => self.map_picture(p, corner, THUMB, &row.link.id),
            "mob" => self.picture(p, corner, THUMB, u16::try_from(number).ok().map(Picture::Mob), None, &row.text),
            kind => {
                let icon = match kind {
                    "npc" => DbIcon::Person,
                    "guide" => DbIcon::Book,
                    _ => DbIcon::Star,
                };
                p.db_icon([corner[0] + 10, corner[1] + 10, 20, 20], icon);
            }
        }
        let mut right = x + w - 8;
        if let Some(act) = &row.act {
            let busy = self.client.act_busy(&act.key);
            let rect = [right - 104, y + (h - 26) / 2, 104, 26];
            let on = act.enabled && !busy;
            labelled(p, rect, if busy { "Warping..." } else { &act.label }, DbIcon::Pin, [true, on]);
            p.parts.push(Part { rect, look: None, hit: on.then_some(Hit::SheetAct(i)), tip: Some(act.tooltip.clone()) });
            right = rect[0] - 10;
        }
        let x = x + THUMB + 18;
        let mut name_right = right;
        if let Some(own) = row.badge {
            name_right = right - badge_width(p, own);
            badge(p, [name_right, y + 5], own);
            name_right -= 8;
        }
        let lines = [!row.sub.is_empty(), !row.note.is_empty(), !row.links.is_empty()].into_iter().filter(|line| *line).count() as i32;
        let mut y = y + (h - (lines + 1) * 17) / 2;
        p.link(x, y, &row.text, name_right - x, Hit::SheetLink(i, 0));
        y += 17;
        let act_note = row.act.as_ref().map(|act| self.client.act_note(&act.key, now)).filter(|note| !note.text.is_empty());
        if let Some(note) = &act_note {
            let text = p.fit(&note.text, right - x);
            p.text(x, y, &text, if note.ok { OK } else { DANGER });
            y += 17;
        } else if !row.sub.is_empty() {
            let sub = p.fit(&row.sub, right - x);
            p.text(x, y, &sub, TEXT);
            y += 17;
        }
        if !row.note.is_empty() {
            let note = p.fit(&row.note, right - x);
            let note_w = p.text(x, y, &note, HINT);
            if note != row.note {
                p.parts.push(Part { rect: [x, y, note_w, SMALL_H], look: None, hit: None, tip: Some(row.note.clone()) });
            }
            y += 17;
        }
        let mut at = x;
        for (n, own) in row.links.iter().enumerate() {
            if at + p.width(&own.name) > right {
                break;
            }
            at += p.link(at, y, &own.name, right - at, Hit::SheetLink(i, n + 1)) + 14;
        }
    }
}
