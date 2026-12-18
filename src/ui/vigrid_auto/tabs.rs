//! The Auto window's tabs, row for row from Caravan's tab builders (`VigridTab*.cpp`, `VigridRows`, `VigridLogRows`,
//! `VigridProfileRows`), and the rows they're made of. A row is laid out as Caravan's `vg_row_box`: the 32 px icon in
//! its 46 px column, the label over its wrapped hint, the control right-aligned, all centred in the row's height.
//!
//! ponytail: Caravan's switches, segments and buttons are rounded with gradients and shadows; here they're flat boxes
//! in its colours, the band's diamonds are squares and its dotted row lines are solid.

use rustnarok_client::text::Font;

use super::*;
use crate::vigrid::auto_model::{escape_choice_for_hp, escape_hp_for_choice, profile_name_ok, profile_refuse_text};
use crate::vigrid::auto_session::{Edit, PROFILE_SLOTS};
use crate::vigrid::text_wrap::wrap_px;

/// The Log box's lines.
pub(super) const LOG_LINES: usize = 9;
const LOG_LINE: i32 = 16;
/// Caravan's 16 px label line and 14 px hint lines.
const LABEL_H: i32 = lay::FONT;
const HINT_LINE: i32 = 14;
const TEXT_MIN: i32 = 80;
const TEXT_GAP: i32 = 14;
const SMALL_BUTTON_H: i32 = 20;
const BAND_OUT: i32 = 6;
const COMING: &str = "Coming in the next update";

const PACE: [&str; 5] = ["Very Fast", "Fast", "Normal", "Slow", "Very Slow"];
const PACE_VALUES: [i32; 5] = [0, 1, 2, 3, 4];
const ESCAPE: [&str; 5] = ["10%", "20%", "30%", "40%", "50%"];

/// A row's picture in its icon column.
#[derive(Clone, Copy)]
pub(super) enum Icon {
    Item(u32),
    /// A skill's, by its resource name (`al_heal`).
    #[allow(dead_code)] // ponytail: the Target, Skill and Recovery tabs use it.
    Skill(&'static str),
}

fn skill_icon(res: &str) -> String {
    format!("{UI}item\\{}.bmp", res.to_lowercase())
}

fn draw_icon(p: &mut Parts<Hit>, icon: Icon, x: i32, y: i32, size: i32) {
    match icon {
        Icon::Item(item) => p.icon(x, y, size, item),
        Icon::Skill(res) => p.image([x, y, size, size], skill_icon(res)),
    }
}

/// The control at a settings row's right.
pub(super) enum Control {
    /// ON / OFF; the hit sets the other way.
    Switch { on: bool, hit: Hit },
    /// One of a few; `selected` -1 for none.
    Choice { labels: Vec<String>, selected: i32, hits: Vec<Hit> },
    /// A number box with "-" / "+" and its range.
    Number { num: Num, unit: &'static str },
}

/// What a tab's rows need: the window, the font to measure with, whether anything may be set.
pub(super) struct Kit<'a> {
    pub w: &'a Window,
    pub font: &'a Font,
    pub on: bool,
}

impl<'a> Kit<'a> {
    fn width(&self, text: &str) -> i32 {
        self.font.width(text).ceil() as i32
    }

    fn wrap(&self, text: &str, width: i32) -> Vec<String> {
        wrap_px(text, width, &|piece| self.width(piece))
    }

    /// A section's band: it opens a card down to the next band.
    fn band(&self, title: &'static str) -> Row<'a> {
        let mut row = Row::new(lay::BAND_H, lay::SPACING, move |p, [x, y, w, h]| {
            let (x, w) = (x - BAND_OUT, w + 2 * BAND_OUT);
            p.fill(x, y, w, h / 2, BAND_TOP);
            p.fill(x, y + h / 2, w, h - h / 2, BAND_BOTTOM);
            p.outline(x, y, w, h, CARD_OUTLINE);
            for cx in [x + 14, x + w - 14] {
                p.fill(cx - 4, y + h / 2 - 4, 8, 8, ACCENT);
                p.fill(cx - 1, y + h / 2 - 1, 2, 2, WHITE);
            }
            p.bold(x + 32, y + (h - SMALL_H) / 2 + 1, title, NAVY);
        });
        row.band = true;
        row
    }

    /// A grey hint across the row's width, wrapped.
    fn hint(&self, text: &str) -> Row<'a> {
        let lines = self.wrap(text, ROW_W);
        let h = lines.len().max(1) as i32 * HINT_LINE;
        Row::new(h, lay::SPACING, move |p, [x, y, ..]| {
            for (i, line) in lines.iter().enumerate() {
                p.text(x, y + i as i32 * HINT_LINE, line, HINT);
            }
        })
    }

    fn control_size(&self, control: &Control) -> [i32; 2] {
        match control {
            Control::Switch { .. } => [lay::SWITCH_W, lay::SWITCH_H],
            Control::Choice { labels, .. } => {
                let n = labels.len() as i32;
                [n * lay::segment_w(labels.len()) + (n - 1).max(0) * lay::SEGMENT_GAP, lay::SEGMENT_H]
            }
            Control::Number { num, unit } => {
                let range = range_text(*num, unit);
                let range_w = if range.is_empty() { 0 } else { lay::SPACING + self.width(&range) };
                [lay::NUMBER_W + lay::SPACING + 2 * lay::STEP_W + lay::SPACING + range_w, lay::BUTTON_H]
            }
        }
    }

    /// A settings row: icon, label, hint, control (Caravan's `ControlRow`).
    fn setting(&self, icon: Icon, label: &'static str, hint: &str, control: Control) -> Row<'a> {
        let [cw, ch] = self.control_size(&control);
        let text_w = TEXT_MIN.max(ROW_W - lay::ICON_COL - cw - TEXT_GAP);
        let lines = if hint.is_empty() { Vec::new() } else { self.wrap(hint, text_w) };
        let text_h = LABEL_H + if lines.is_empty() { 0 } else { 2 + lines.len() as i32 * HINT_LINE };
        let h = text_h.max(ch) + lay::ROW_PAD;
        let (on, w) = (self.on, self.w);
        let label = Kit::fit_with(self.font, label, text_w);
        Row::new(h, 4, move |p, [x, y, w_row, h]| {
            draw_icon(p, icon, x + 4, y + (h - lay::ICON) / 2, lay::ICON);
            let label_y = y + (h - text_h) / 2;
            p.bold(x + lay::ICON_COL, label_y + 1, &label, TEXT);
            for (i, line) in lines.iter().enumerate() {
                p.text(x + lay::ICON_COL, label_y + LABEL_H + 2 + i as i32 * HINT_LINE, line, HINT);
            }
            control_paint(p, w, &control, [x + w_row - cw, y + (h - ch) / 2], on);
            // Under the row, its line (Caravan's dotted one).
            p.fill(x, y + h + 1, w_row, 1, ROW_SEPARATOR);
        })
    }

    fn fit_with(font: &Font, text: &str, width: i32) -> String {
        if (font.bold_width(text).ceil() as i32) <= width {
            return text.to_owned();
        }
        crate::vigrid::text_wrap::fit_px(text, width - lay::SPACING, &|piece| font.bold_width(piece).ceil() as i32)
    }

    fn switch(&self, icon: Icon, label: &'static str, field: &'static str, hint: &str) -> Row<'a> {
        let on = self.w.session.get(field, 0, 0) != 0;
        self.setting(icon, label, hint, Control::Switch { on, hit: Hit::Set(field, i32::from(!on), 0) })
    }

    /// A choice that writes `field`: `values[i]` for `names[i]`.
    fn choice(&self, icon: Icon, label: &'static str, field: &'static str, names: &[&str], values: &[i32], hint: &str) -> Row<'a> {
        let now = self.w.session.get(field, -1, 0);
        let selected = values.iter().position(|&value| value == now).map_or(-1, |at| at as i32);
        let hits = values.iter().map(|&value| Hit::Set(field, value, 0)).collect();
        self.setting(icon, label, hint, Control::Choice { labels: names.iter().map(|&name| name.to_owned()).collect(), selected, hits })
    }

    #[allow(dead_code)] // ponytail: the Skill, Recovery and Loot tabs use it.
    fn number(&self, icon: Icon, label: &'static str, num: Num, unit: &'static str, hint: &str) -> Row<'a> {
        self.setting(icon, label, hint, Control::Number { num, unit })
    }
}

/// "1-100 %", as Caravan shows the range (not enforced: the server decides).
fn range_text(num: Num, unit: &str) -> String {
    let range = if num.lo < num.hi { format!("{}-{}", num.lo, num.hi) } else { String::new() };
    match (range.is_empty(), unit.is_empty()) {
        (_, true) => range,
        (true, false) => unit.to_owned(),
        (false, false) => format!("{range} {unit}"),
    }
}

/// A light button (Caravan's frame buttons): the label centred, greyed when off.
pub(super) fn button(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, hit: Option<Hit>) {
    let fill = if hit.is_none() {
        STRIP
    } else if p.hovered(rect) {
        BUTTON_HOVER
    } else {
        PANEL
    };
    p.framed(rect, fill, BORDER);
    p.centred(rect, label, if hit.is_some() { TEXT } else { HINT }, false);
    if let Some(hit) = hit {
        p.hit(rect, hit, None);
    }
}

fn small_button(p: &mut Parts<Hit>, x: i32, y: i32, label: &str, hit: Option<Hit>) -> i32 {
    let w = p.width(label) + 12;
    button(p, [x, y, w, SMALL_BUTTON_H], label, hit);
    w
}

fn control_paint(p: &mut Parts<Hit>, w: &Window, control: &Control, [x, y]: [i32; 2], on: bool) {
    match control {
        Control::Switch { on: lit, hit } => {
            let rect = [x, y, lay::SWITCH_W, lay::SWITCH_H];
            let fill = match (*lit, on) {
                (true, true) if p.hovered(rect) => ACCENT_HIGH,
                (true, true) => ACCENT,
                (true, false) => DISABLED,
                (false, _) => SWITCH_OFF,
            };
            p.fill(x, y, lay::SWITCH_W, lay::SWITCH_H, fill);
            let knob = lay::SWITCH_H - 6;
            if *lit {
                p.bold(x + 11, y + (lay::SWITCH_H - SMALL_H) / 2 + 1, "ON", WHITE);
                p.fill(x + lay::SWITCH_W - knob - 3, y + 3, knob, knob, WHITE);
            } else {
                p.fill(x + 3, y + 3, knob, knob, WHITE);
                p.bold(x + lay::SWITCH_W - 11 - p.bold_width("OFF"), y + (lay::SWITCH_H - SMALL_H) / 2 + 1, "OFF", HINT);
            }
            if on {
                p.hit(rect, *hit, None);
            }
        }
        Control::Choice { labels, selected, hits } => {
            let seg_w = lay::segment_w(labels.len());
            for (i, (label, hit)) in labels.iter().zip(hits).enumerate() {
                let rect = [x + i as i32 * (seg_w + lay::SEGMENT_GAP), y, seg_w, lay::SEGMENT_H];
                if i as i32 == *selected {
                    p.fill(rect[0], rect[1], rect[2], rect[3], if on { ACCENT } else { DISABLED });
                    p.centred(rect, label, WHITE, true);
                } else {
                    p.framed(rect, if on && p.hovered(rect) { BUTTON_HOVER } else { STRIP }, BORDER);
                    p.centred(rect, label, if on { TEXT } else { HINT }, false);
                    if on {
                        p.hit(rect, *hit, None);
                    }
                }
            }
        }
        Control::Number { num, unit } => {
            let focused = w.focus == Some(Focus::Number(*num));
            let rect = [x, y, lay::NUMBER_W, lay::BUTTON_H];
            p.framed(rect, PANEL, if focused { ACCENT } else { BORDER });
            let value = w.session.get(num.field, 0, num.index).to_string();
            let (text, rgb) = match (focused, w.typed.is_empty()) {
                (true, false) => (format!("{}|", w.typed), TEXT),
                (true, true) => (format!("{value}|"), HINT),
                _ => (value, if on { TEXT } else { HINT }),
            };
            p.text(x + 6, y + (lay::BUTTON_H - SMALL_H) / 2 + 1, &text, rgb);
            if on {
                p.hit(rect, Hit::NumBox(*num), None);
            }
            let minus = x + lay::NUMBER_W + lay::SPACING;
            button(p, [minus, y, lay::STEP_W, lay::BUTTON_H], "-", on.then_some(Hit::Step(*num, -1)));
            button(p, [minus + lay::STEP_W + lay::SPACING, y, lay::STEP_W, lay::BUTTON_H], "+", on.then_some(Hit::Step(*num, 1)));
            let range = range_text(*num, unit);
            p.text(minus + 2 * (lay::STEP_W + lay::SPACING), y + (lay::BUTTON_H - SMALL_H) / 2 + 1, &range, HINT);
        }
    }
}

/// The shown tab's rows.
pub(super) fn rows<'a>(w: &'a Window, font: &'a Font) -> Vec<Row<'a>> {
    let kit = Kit { w, font, on: w.session.connected() };
    match w.tab {
        0 => basic(&kit),
        _ => vec![kit.hint(COMING)],
    }
}

// ---- Basic ----

fn basic<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let s = &k.w.session;
    let mut rows = profiles(k);
    rows.push(k.band("Modules"));
    rows.push(k.switch(Icon::Item(601), "Auto Fly", "fly", "Relocates to a new spot on the map when there is nothing to fight."));
    rows.push(k.switch(Icon::Item(602), "Emergency Escape", "escape", "Relocates when your HP drops to the level set below."));
    rows.push(k.band("Combat"));
    // move_mode 1 = Auto, 0 = Manual.
    let mode = s.get("move_mode", -1, 0);
    let movement = if mode == 1 {
        "The character explores, chases and fights on its own."
    } else {
        "You control movement. Automation fights only what is already in reach."
    };
    rows.push(k.choice(Icon::Item(2403), "Movement", "move_mode", &["Auto", "Manual"], &[1, 0], movement));
    rows.push(k.choice(Icon::Item(909), "Hunting Mode", "idle", &PACE, &PACE_VALUES, "How eagerly to search when there is nothing to fight."));
    rows.push(k.switch(Icon::Item(1101), "Normal Attack", "normal_attack", "OFF: Auto never basic-attacks and waits for Auto Skill instead."));
    rows.push(k.band("Defense"));
    rows.push(k.choice(Icon::Item(7063), "Fly Speed", "flyspeed", &PACE, &PACE_VALUES, "How often Auto Fly relocates while idle with Movement set to Manual."));
    let escape = Control::Choice {
        labels: ESCAPE.iter().map(|&label| label.to_owned()).collect(),
        selected: escape_choice_for_hp(s.get("escape_hp", -1, 0)),
        hits: (0..5).map(|choice| Hit::Set("escape_hp", escape_hp_for_choice(choice), 0)).collect(),
    };
    rows.push(k.setting(Icon::Item(607), "Escape below", "Emergency Escape relocates when your own HP reaches this level.", escape));
    // The server refuses ON for a non-VIP; the banner says so.
    rows.push(k.band("Town Buff (VIP)"));
    rows.push(k.switch(
        Icon::Item(12466),
        "When buffs run out",
        "townbuff",
        "Goes to Amatsu for the Healer's All Standard Buffs and a full heal, then back to the same spot.",
    ));
    rows.push(k.switch(
        Icon::Item(505),
        "When SP is below 10%",
        "townsp",
        "Goes to Amatsu for a full heal and the buffs when SP runs low, then back. Never mid-boss fight; at most once a minute.",
    ));
    rows.extend(log(k));
    rows
}

/// The Profiles section: the hint, five slots, and the editor under the slot being edited.
fn profiles<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let p = &k.w.profiles;
    let mut rows = vec![k.band("Profiles"), k.hint(p.hint())];
    if p.unsupported() {
        return rows;
    }
    for slot in 1..=PROFILE_SLOTS {
        rows.push(profile_slot(k, slot));
        if p.edit != Edit::None && p.edit_slot == slot {
            rows.push(profile_edit(k, slot));
        }
    }
    rows
}

/// "N  name", the buttons from x 216 (Load, Rename and Delete only for a used slot), the last result after them.
fn profile_slot<'a>(k: &Kit<'a>, slot: i32) -> Row<'a> {
    let w = k.w;
    let connected = k.on;
    Row::new(lay::BUTTON_H, lay::SPACING, move |p, [x, y, row_w, h]| {
        let profiles = &w.profiles;
        let view = profiles.slot(slot);
        let text_y = y + (h - SMALL_H) / 2 + 1;
        p.text(x, text_y, &slot.to_string(), TEXT);
        let (name, grey) = if !profiles.loaded() {
            ("...".to_owned(), true)
        } else if view.used {
            (view.name.clone(), false)
        } else {
            ("(empty)".to_owned(), true)
        };
        let name = p.fit(&name, 216 - 14 - lay::SPACING);
        p.text(x + 14, text_y, &name, if grey { HINT } else { TEXT });
        let usable = profiles.loaded() && connected && !profiles.busy(slot);
        let ops: &[ProfileOp] = if view.used { &[ProfileOp::Load, ProfileOp::Save, ProfileOp::Rename, ProfileOp::Delete] } else { &[ProfileOp::Save] };
        let mut bx = x + 216;
        for &op in ops {
            bx += small_button(p, bx, y + 3, &format!("{op:?}"), usable.then_some(Hit::Profile(op, slot))) + lay::SPACING;
        }
        if let Some(message) = profiles.message(slot, now_ms()) {
            let text = p.fit(&message.text, x + row_w - bx);
            p.text(bx, text_y, &text, if message.ok { OK } else { DANGER });
        }
    })
}

/// Under a slot while it's edited, indented 24: the name box with OK / Cancel and why a name is refused; or the
/// question with Yes / No.
fn profile_edit<'a>(k: &Kit<'a>, slot: i32) -> Row<'a> {
    let w = k.w;
    let p = &w.profiles;
    let naming = matches!(p.edit, Edit::Save | Edit::Rename);
    let invalid = naming && !p.name.is_empty() && !profile_name_ok(&p.name);
    let h = if invalid { lay::BUTTON_H + lay::SPACING + LABEL_H } else { lay::BUTTON_H };
    Row::new(h, lay::SPACING, move |parts, [x, y, ..]| {
        let p = &w.profiles;
        let x0 = x + 24;
        let text_y = y + (lay::BUTTON_H - SMALL_H) / 2 + 1;
        if naming {
            let focused = w.focus == Some(Focus::ProfileName);
            let rect = [x0, y, 200, lay::BUTTON_H];
            parts.framed(rect, PANEL, if focused { ACCENT } else { BORDER });
            let shown = if focused { format!("{}|", p.name) } else { p.name.clone() };
            parts.text(x0 + 6, text_y, &shown, TEXT);
            parts.hit(rect, Hit::ProfileName, None);
            let ok = profile_name_ok(&p.name).then_some(Hit::Profile(ProfileOp::Ok, 0));
            let ok_w = parts.width("OK") + 24;
            button(parts, [x0 + 200 + lay::SPACING, y, ok_w, lay::BUTTON_H], "OK", ok);
            let cancel_x = x0 + 200 + 2 * lay::SPACING + ok_w;
            button(parts, [cancel_x, y, parts.width("Cancel") + 24, lay::BUTTON_H], "Cancel", Some(Hit::Profile(ProfileOp::Cancel, 0)));
            if invalid {
                parts.text(x0, y + lay::BUTTON_H + lay::SPACING, profile_refuse_text("name"), DANGER);
            }
        } else {
            let name = p.slot(slot).name;
            let question = if p.edit == Edit::ConfirmOverwrite { format!("Overwrite '{name}'?") } else { format!("Delete '{name}'?") };
            let qw = parts.text(x0, text_y, &question, TEXT);
            let yes_x = x0 + qw + lay::SPACING;
            let yes_w = parts.width("Yes") + 24;
            button(parts, [yes_x, y, yes_w, lay::BUTTON_H], "Yes", Some(Hit::Profile(ProfileOp::Yes, 0)));
            button(parts, [yes_x + yes_w + lay::SPACING, y, parts.width("No") + 24, lay::BUTTON_H], "No", Some(Hit::Profile(ProfileOp::No, 0)));
        }
    })
}

/// The Log section: the status line (green while running), then the hint while empty, else the box.
fn log<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let w = k.w;
    let s = &w.session;
    let status = if s.connected() { s.model.status_line() } else { "Not connected".to_owned() };
    let running = s.get("running", 0, 0) != 0;
    let mut rows = vec![
        k.band("Log"),
        Row::new(24, 4, move |p, [x, y, row_w, h]| {
            let text = p.fit(&status, row_w - 16);
            p.text(x + 8, y + (h - SMALL_H) / 2 + 1, &text, if running { RUNNING } else { TEXT });
        }),
    ];
    if w.log.entries().is_empty() {
        rows.push(k.hint("Nothing yet. Starts, stops and each new target show up here while you play."));
        return rows;
    }
    rows.push(Row::new(LOG_LINES as i32 * LOG_LINE + 4, 4, move |p, [x, y, row_w, h]| {
        p.outline(x, y, row_w, h, BOX_LINE);
        let entries = w.log.entries();
        let top = w.log_top.min(entries.len().saturating_sub(LOG_LINES));
        for (i, entry) in entries.iter().skip(top).take(LOG_LINES).enumerate() {
            let line_y = y + 2 + i as i32 * LOG_LINE + (LOG_LINE - SMALL_H) / 2;
            p.text(x + 8, line_y, &entry.when, TEXT);
            let text = if entry.mob != 0 {
                let name = w.session.model.mob_name(entry.mob);
                format!("Fighting {}", if name.is_empty() { "a monster" } else { &name })
            } else {
                entry.text.clone()
            };
            let text = p.fit(&text, row_w - 88);
            p.text(x + 80, line_y, &text, TEXT);
        }
        p.scroll_bar(x + row_w - 10, y + 1, 9, h - 2, top, LOG_LINES, entries.len());
        p.hit([x, y, row_w, h], Hit::Scroll(Scroll::Log), None);
    }));
    rows
}

/// The game's clock, as the session reads it.
fn now_ms() -> u64 {
    crate::vigrid_db::now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_read_as_caravan_shows_them() {
        let num = |lo, hi| Num { field: "x", index: 0, lo, hi };
        assert_eq!(range_text(num(1, 100), "%"), "1-100 %");
        assert_eq!(range_text(num(0, 0), "seconds"), "seconds");
        assert_eq!(range_text(num(2, 10), ""), "2-10");
    }
}
