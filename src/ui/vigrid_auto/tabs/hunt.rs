//! The MVP Hunt tab: what the hunt does and Start / Stop on top, then the search and the filter over the MVPs, by
//! region. The whole tab fits its page: only the list scrolls.

use super::*;
use crate::vigrid::auto_hunt::{FILTERS, Hunt, REGIONS, time_text};
use crate::vigrid::auto_offline::unix_now;

const CARD_H: i32 = 44;
const ACT_W: i32 = 150;
const ACT_H: i32 = 32;
const SEARCH_W: i32 = 210;
const FILTER_W: i32 = 78;
/// The list's lines: with the band, the card and the search they fill the page.
const LINES: usize = 11;
/// Where a line's place and time start, from its left.
const PLACE_X: i32 = 250;
const TIME_X: i32 = 540;
const UNTICK_TIP: &str = "Unticks every MVP, also the ones the search or the filter hides.";

/// A line of the list: a region (its place among the groups, itself, its rows) or an MVP (its place in `Hunt::rows`).
enum HuntLine {
    Region { open: bool, region: usize, rows: Vec<usize> },
    Mvp(usize),
}

fn hunt_lines(hunt: &Hunt) -> Vec<HuntLine> {
    let mut lines = Vec::new();
    for (place, group) in hunt.groups().into_iter().enumerate() {
        let open = hunt.unfolded(place, group.region);
        let rows = if open { group.rows.clone() } else { Vec::new() };
        lines.push(HuntLine::Region { open, region: group.region, rows: group.rows });
        lines.extend(rows.into_iter().map(HuntLine::Mvp));
    }
    lines
}

pub(super) fn rows<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let hunt = &k.w.hunt;
    if hunt.unsupported {
        return vec![k.band("MVP Hunt"), k.hint("This server does not have MVP Hunt yet.")];
    }
    vec![band(k), card(k), tools(k), list(k)]
}

/// The band, with the counts on its right.
fn band<'a>(k: &Kit<'a>) -> Row<'a> {
    let hunt = &k.w.hunt;
    let title = k.band("MVP Hunt");
    let draw = title.paint;
    let mut row = Row::new(title.h, title.space, move |p, rect| {
        draw(p, rect);
        let [x, y, w, h] = rect;
        let text_y = y + (h - SMALL_H) / 2 + 1;
        let ticked = if hunt.listed { format!("{} / {}", hunt.ticked(), hunt.rows.len()) } else { hunt.ticked().to_string() };
        let mut counts = vec![("Ticked", ticked, TEXT)];
        if let Some(status) = &hunt.status {
            let boxes = if status.boxes > 0 { format!(" (+{} box{})", status.boxes, if status.boxes == 1 { "" } else { "es" }) } else { String::new() };
            let none = status.mirrors + status.boxes == 0;
            counts.push(("Mirrors", format!("{}{boxes}", status.mirrors), if none { DANGER } else { TEXT }));
            let [taken, limit] = status.cap;
            // A failed read on the server counts as -1.
            if taken >= 0 {
                counts.push(("Loot today", format!("{taken} / {limit}"), if taken >= limit { DANGER } else { TEXT }));
            }
        }
        let mut right = x + w - 8;
        for (label, value, rgb) in counts.iter().rev() {
            right -= p.bold_width(value);
            p.bold(right, text_y, value, *rgb);
            right -= p.width(label) + 6;
            p.text(right, text_y, label, HINT);
            right -= 20;
        }
    });
    row.band = true;
    row
}

/// What it does now and why Start is greyed, with the button.
fn card<'a>(k: &Kit<'a>) -> Row<'a> {
    let (hunt, connected) = (&k.w.hunt, k.on);
    Row::new(CARD_H, lay::SPACING, move |p, [x, y, w, h]| {
        let (on, blocked) = (hunt.on(), hunt.blocked());
        let stopped = hunt.status.as_ref().map_or("", |status| status.why.as_str());
        let (state, rgb) = match (on, stopped) {
            (true, _) => (hunt.state_text(), RUNNING),
            (false, "") => ("Not hunting".into(), TEXT),
            (false, why) => (format!("Stopped: {}", crate::vigrid::auto_hunt::why_text(why)), TEXT),
        };
        let (note, note_rgb) = if !hunt.msg.is_empty() {
            (hunt.msg.clone(), DANGER)
        } else if !hunt.tick_msg.is_empty() {
            (hunt.tick_msg.clone(), DANGER)
        } else if let Some(blocked) = &blocked {
            (blocked.clone(), HINT)
        } else if on {
            ("Hunts your ticked MVPs, one after another.".into(), HINT)
        } else {
            ("Ready. Tick the MVPs to hunt, then start.".into(), HINT)
        };
        let text_w = w - ACT_W - 28;
        let text = p.fit(&state, text_w - 16);
        let dot = if on { OK } else { HINT };
        p.fill(x + 9, y + 11, 6, 4, dot);
        p.fill(x + 10, y + 10, 4, 6, dot);
        p.bold(x + 22, y + 6, &text, rgb);
        let text = p.fit(&note, text_w);
        p.text(x + 8, y + 27, &text, note_rgb);
        let hit = (connected && blocked.is_none()).then_some(Hit::Hunt(HuntOp::Act));
        action(p, [x + w - ACT_W - 8, y + (h - ACT_H) / 2, ACT_W, ACT_H], hunt.button(), on && blocked.is_none(), hit);
    })
}

/// The search, the filter, Clear and Tick all shown.
fn tools<'a>(k: &Kit<'a>) -> Row<'a> {
    let (w, on) = (k.w, k.on);
    Row::new(lay::BUTTON_H, lay::SPACING, move |p, [x, y, row_w, h]| {
        let hunt = &w.hunt;
        search_box(p, [x, y, SEARCH_W, h], &hunt.search, w.focus == Some(Focus::HuntSearch), "Search MVP or map", Hit::Hunt(HuntOp::Search));
        if !hunt.search.is_empty() {
            let rect = [x + SEARCH_W - h, y, h, h];
            p.centred(rect, "x", if p.hovered(rect) { TEXT } else { HINT }, true);
            p.hit(rect, Hit::Hunt(HuntOp::NoSearch), None);
        }
        let mut at = x + SEARCH_W + 10;
        for (label, filter) in FILTERS {
            let rect = [at, y, FILTER_W, h];
            if filter == hunt.filter {
                action(p, rect, label, false, Some(Hit::Hunt(HuntOp::Filter(filter))));
            } else {
                button(p, rect, label, Some(Hit::Hunt(HuntOp::Filter(filter))));
            }
            at += FILTER_W + lay::SEGMENT_GAP;
        }
        let live = on && hunt.listed;
        let mut right = x + row_w - 4;
        for (label, op, any) in [("Tick all shown", HuntOp::TickShown, true), ("Clear", HuntOp::Clear, hunt.ticked() > 0)] {
            let bw = p.width(label) + 24;
            right -= bw;
            let rect = [right, y, bw, h];
            button(p, rect, label, (live && any).then_some(Hit::Hunt(op)));
            if op == HuntOp::Clear && live && any {
                p.hit(rect, Hit::Hunt(op), Some(UNTICK_TIP.into()));
            }
            right -= lay::SPACING;
        }
    })
}

fn list<'a>(k: &Kit<'a>) -> Row<'a> {
    let (w, on) = (k.w, k.on);
    let mut row = Row::new(LINES as i32 * LIST_LINE + 4, 0, move |p, [x, y, row_w, h]| {
        let hunt = &w.hunt;
        let visible = ((h - 4) / LIST_LINE).max(1) as usize;
        let lines = hunt_lines(hunt);
        let placeholder = match (hunt.listed, hunt.rows.is_empty()) {
            (false, _) => "Reading the MVP list...",
            (true, true) => "No MVP can be hunted on this server right now.",
            _ => "No match.",
        };
        let now = unix_now();
        list_frame(p, w, [x, y, row_w], Scroll::Hunt, [visible as i32, LIST_LINE], lines.len(), placeholder, |p, at, rect| match &lines[at] {
            HuntLine::Region { open, region, rows } => region_line(p, hunt, rect, *open, *region, rows, on),
            HuntLine::Mvp(at) => mvp_line(p, &hunt.rows[*at], rect, now, on),
        });
    });
    row.min = 3 * LIST_LINE + 4;
    row
}

fn region_line(p: &mut Parts<Hit>, hunt: &Hunt, rect: [i32; 4], open: bool, region: usize, rows: &[usize], on: bool) {
    let [x, y, w, h] = rect;
    // A search or a filter keeps every region open.
    let folds = !hunt.narrowed();
    p.fill(x + 1, y + 1, w - 2, h - 2, if folds && p.hovered(rect) { BUTTON_HOVER } else { BAND_TOP });
    if folds {
        p.hit(rect, Hit::Hunt(HuntOp::Region(region)), None);
    }
    arrow(p, [x + 10, y + h / 2], open);
    let text_y = y + (h - SMALL_H) / 2 + 1;
    let name_w = p.bold(x + 26, text_y, REGIONS[region], SECTION_TITLE);
    let ticked = rows.iter().filter(|&&at| hunt.rows[at].ticked).count();
    p.text(x + 26 + name_w + 12, text_y, &format!("{ticked} / {} ticked", rows.len()), HINT);
    let label = if ticked == rows.len() { "Untick group" } else { "Tick group" };
    let bw = p.width("Untick group") + 16;
    let hit = on.then_some(Hit::Hunt(HuntOp::Group(region)));
    button(p, [x + w - bw - 4, y + (h - SMALL_BUTTON_H) / 2, bw, SMALL_BUTTON_H], label, hit);
}

fn mvp_line(p: &mut Parts<Hit>, row: &crate::vigrid::auto_hunt::Row, rect: [i32; 4], now: i64, on: bool) {
    let [x, y, w, h] = rect;
    let hovered = on && p.hovered(rect);
    if hovered {
        p.fill(x, y, w, h, LIST_HOVER);
    }
    check_box(p, [x + 8, y + (h - CHECK) / 2], row.ticked, hovered, on);
    let text_y = y + (h - SMALL_H) / 2 + 1;
    let name = p.fit(&row.name, PLACE_X - 34 - 10);
    p.text(x + 34, text_y, &name, if on { TEXT } else { HINT });
    let place = p.fit(&row.place, TIME_X - PLACE_X - 10);
    p.text(x + PLACE_X, text_y, &place, HINT);
    if row.alive {
        p.bold(x + TIME_X, text_y, "ALIVE", OK);
    } else {
        let time = p.fit(&time_text(row.next, now), w - TIME_X - 4);
        p.text(x + TIME_X, text_y, &time, TEXT);
    }
    if on {
        p.hit(rect, Hit::Hunt(HuntOp::Tick(row.idx)), None);
    }
}

/// A small triangle: down when open, right when folded.
fn arrow(p: &mut Parts<Hit>, [x, y]: [i32; 2], open: bool) {
    for i in 0..4 {
        if open {
            p.fill(x + i, y - 2 + i, 8 - 2 * i, 1, SECTION_TITLE);
        } else {
            p.fill(x + 2 + i, y - 4 + i, 1, 8 - 2 * i, SECTION_TITLE);
        }
    }
}
