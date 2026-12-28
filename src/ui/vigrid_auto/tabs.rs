//! The Auto window's tabs, row for row from Caravan's tab builders (`VigridTab*.cpp`, `VigridRows`, `VigridLogRows`,
//! `VigridProfileRows`), and the rows they're made of. A row is laid out as Caravan's `vg_row_box`: the 32 px icon in
//! its 46 px column, the label over its wrapped hint, the control right-aligned, all centred in the row's height.
//!
//! ponytail: Caravan's switches, segments and buttons are rounded with gradients and shadows; here they're flat boxes
//! in its colours, the band's diamonds are squares and its dotted row lines are solid.

mod hunt;
mod offline;

use rustnarok_client::text::Font;

use super::*;
use crate::vigrid::auto_model::{escape_choice_for_hp, escape_hp_for_choice, profile_name_ok, profile_refuse_text};
use crate::vigrid::auto_session::{Edit, PROFILE_SLOTS};
use crate::vigrid::text_wrap::wrap_px;

/// The Log box's lines.
const LOG_LINES: usize = 9;
const LOG_LINE: i32 = 16;
/// A list line: room for a 24 px icon.
const LIST_LINE: i32 = 26;
const CHECK: i32 = 18;
/// A picker's and a slot's icons.
const PICK_ICON: i32 = 24;
const RIGHT_W: i32 = 110;
/// The picker: a 380 px search box over a list of eight 30 px lines, in 12 x 10 padding.
const PICKER_W: i32 = 380;
const PICKER_LINE: i32 = 30;
const PICKER_LINES: usize = 8;
const PICKER_TITLE_H: i32 = 20;
const TYPE_TAB_H: i32 = 22;
/// The skill tags' colours ("[GROUND]", "[TARGET]").
const GROUND: u32 = 0xAA6600;
const TARGET_TAG: u32 = 0x777777;
/// A slot's level button (Caravan: "-", the level, "+").
const LEVEL_W: i32 = 60;
/// Caravan's 16 px label line and 14 px hint lines.
const LABEL_H: i32 = lay::FONT;
const HINT_LINE: i32 = 14;
const TEXT_MIN: i32 = 80;
const TEXT_GAP: i32 = 14;
const SMALL_BUTTON_H: i32 = 20;
const BAND_OUT: i32 = 6;

const PACE: [&str; 5] = ["Very Fast", "Fast", "Normal", "Slow", "Very Slow"];
const PACE_VALUES: [i32; 5] = [0, 1, 2, 3, 4];
const ESCAPE: [&str; 5] = ["10%", "20%", "30%", "40%", "50%"];

/// A row's picture in its icon column.
#[derive(Clone, Copy)]
pub(super) enum Icon {
    None,
    Item(u32),
    /// A skill's, by its resource name (`al_heal`).
    Skill(&'static str),
}

fn skill_icon(res: &str) -> String {
    format!("{UI}item\\{}.bmp", res.to_lowercase())
}

fn draw_icon(p: &mut Parts<Hit>, icon: Icon, x: i32, y: i32, size: i32) {
    match icon {
        Icon::Item(item) => p.icon(x, y, size, item),
        Icon::Skill(res) => p.image([x, y, size, size], skill_icon(res)),
        Icon::None => {}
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
            if crate::window::glass() {
                p.fill(x + 6, y + h - 1, w - 16, 1, ROW_SEPARATOR);
                p.glass_star([x + 8, y + (h - 12) / 2, 12, 12]);
                p.bold(x + 24, y + (h - SMALL_H) / 2 + 1, &title.to_uppercase(), SECTION_TITLE);
                return;
            }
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
            control_paint(p, w, &control, [x + w_row - cw - if crate::window::glass() { 4 } else { 0 }, y + (h - ch) / 2], on);
            // Under classic/Vigrid, draw the row's bottom separator (Glass draws clean sibling-only dividers in vigrid_auto.rs).
            if !crate::window::glass() {
                p.fill(x, y + h + 1, w_row, 1, ROW_SEPARATOR);
            }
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

    /// A switch that asks before it turns on (Caravan's `NewSwitchRowConfirm`).
    fn switch_ask(&self, icon: Icon, label: &'static str, field: &'static str, hint: &str, ask: &'static str) -> Row<'a> {
        let on = self.w.session.get(field, 0, 0) != 0;
        let hit = if on { Hit::Set(field, 0, 0) } else { Hit::Ask(Ask { text: ask, yes: "Enable it", no: "Leave it off", then: Then::Set(field, 1, 0) }) };
        self.setting(icon, label, hint, Control::Switch { on, hit })
    }

    /// A label and buttons in a row, the label first or (grey) last (Caravan's `ButtonRow`); a button without a hit
    /// is greyed.
    fn buttons(&self, label: String, buttons: Vec<(&'static str, Option<Hit>)>, label_last: bool) -> Row<'a> {
        let on = self.on;
        Row::new(lay::BUTTON_H, lay::SPACING, move |p, [x, y, _, h]| {
            let text_y = y + (h - SMALL_H) / 2 + 1;
            let mut at = x;
            if !label_last && !label.is_empty() {
                at += p.text(at, text_y, &label, TEXT) + lay::SPACING;
            }
            for (text, hit) in &buttons {
                let bw = p.width(text) + 24;
                button(p, [at, y, bw, lay::BUTTON_H], text, hit.filter(|_| on));
                at += bw + lay::SPACING;
            }
            if label_last {
                p.text(at, text_y, &label, HINT);
            }
        })
    }

    /// A list box of `visible` lines that scrolls under the wheel; `placeholder` when it has none.
    fn list(&self, scroll: Scroll, visible: usize, lines: Vec<Line>, placeholder: String) -> Row<'a> {
        let (w, on) = (self.w, self.on);
        let mut row = Row::new(visible as i32 * LIST_LINE + 4, lay::SPACING, move |p, [x, y, row_w, h]| {
            // Shrunk at the page's foot: fewer lines.
            let visible = (((h - 4) / LIST_LINE).max(1) as usize).min(visible);
            list_body(p, w, [x, y, row_w], scroll, visible, LIST_LINE, &lines, &placeholder, on);
        });
        row.min = visible.min(3) as i32 * LIST_LINE + 4;
        row
    }

    /// This map's monsters as cards with their pictures, `visible` rows of them; a click ticks one.
    fn monsters(&self, scroll: Scroll, visible: usize, mobs: Vec<Mob>, placeholder: String) -> Row<'a> {
        let (w, on) = (self.w, self.on);
        let mut row = Row::new(visible as i32 * MOB_H + 4, lay::SPACING, move |p, [x, y, row_w, h]| {
            let visible = ((h - 4) / MOB_H).clamp(1, visible as i32);
            list_frame(p, w, [x, y, row_w], scroll, [visible, MOB_H], mobs.len().div_ceil(MOBS_ACROSS), &placeholder, |p, line, [x, y, w_line, _]| {
                let across = w_line / MOBS_ACROSS as i32;
                for (n, mob) in mobs.iter().skip(line * MOBS_ACROSS).take(MOBS_ACROSS).enumerate() {
                    mob_card(p, w, mob, [x + n as i32 * across + 2, y + 2, across - 4, MOB_H - 4], on);
                }
            });
        });
        row.min = 2 * MOB_H + 4;
        row
    }

    /// A choice that writes `field`: `values[i]` for `names[i]`.
    fn choice(&self, icon: Icon, label: &'static str, field: &'static str, names: &[&str], values: &[i32], hint: &str) -> Row<'a> {
        let now = self.w.session.get(field, -1, 0);
        let selected = values.iter().position(|&value| value == now).map_or(-1, |at| at as i32);
        let hits = values.iter().map(|&value| Hit::Set(field, value, 0)).collect();
        self.setting(icon, label, hint, Control::Choice { labels: names.iter().map(|&name| name.to_owned()).collect(), selected, hits })
    }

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

/// A light button (Caravan's frame buttons) or chamfered Glass secondary button: the label centred, greyed when off.
pub(super) fn button(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, hit: Option<Hit>) {
    if crate::window::glass() {
        let enabled = hit.is_some();
        p.glass_button(rect, false, false, enabled && p.hovered(rect), enabled);
        p.centred(rect, label, if enabled { TEXT } else { HINT }, false);
        if let Some(hit) = hit {
            p.hit(rect, hit, None);
        }
        return;
    }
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

fn glass_action_button(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, primary: bool, danger: bool, hit: Option<Hit>) {
    let enabled = hit.is_some();
    p.glass_button(rect, primary, danger, enabled && p.hovered(rect), enabled);
    p.centred(rect, label, if enabled { WHITE } else { HINT }, primary || danger);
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
    let is_glass = crate::window::glass();
    match control {
        Control::Switch { on: lit, hit } => {
            let rect = [x, y, lay::SWITCH_W, lay::SWITCH_H];
            if is_glass {
                p.glass_switch(rect, *lit && on);
                if *lit {
                    p.bold(x + 11, y + (lay::SWITCH_H - SMALL_H) / 2 + 1, "ON", if on { WHITE } else { HINT });
                } else {
                    p.bold(x + lay::SWITCH_W - 10 - p.bold_width("OFF"), y + (lay::SWITCH_H - SMALL_H) / 2 + 1, "OFF", HINT);
                }
                if on {
                    p.hit(rect, *hit, None);
                }
                return;
            }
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
                if is_glass {
                    let active = i as i32 == *selected;
                    p.glass_button(rect, active, false, on && !active && p.hovered(rect), on);
                    p.centred(
                        rect,
                        label,
                        if active {
                            WHITE
                        } else if on {
                            TEXT
                        } else {
                            HINT
                        },
                        active,
                    );
                    if on && !active {
                        p.hit(rect, *hit, None);
                    }
                } else if i as i32 == *selected {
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
            number_box(p, w, [x, y, lay::NUMBER_W, lay::BUTTON_H], *num, w.session.get(num.field, 0, num.index), on);
            let minus = x + lay::NUMBER_W + lay::SPACING;
            button(p, [minus, y, lay::STEP_W, lay::BUTTON_H], "-", on.then_some(Hit::Step(*num, -1)));
            button(p, [minus + lay::STEP_W + lay::SPACING, y, lay::STEP_W, lay::BUTTON_H], "+", on.then_some(Hit::Step(*num, 1)));
            let range = range_text(*num, unit);
            p.text(minus + 2 * (lay::STEP_W + lay::SPACING), y + (lay::BUTTON_H - SMALL_H) / 2 + 1, &range, HINT);
        }
    }
}

/// One line of a list box (Caravan's `VigridLine`).
#[derive(Default)]
pub(super) struct Line {
    pub text: String,
    /// Grey, after the text.
    pub tag: String,
    /// A check box before the text: ticked, and what a click does.
    pub check: Option<(bool, Hit)>,
    pub grey: bool,
    pub enabled: bool,
    /// Right-aligned.
    pub buttons: Vec<(&'static str, Hit)>,
    pub icon: Option<Icon>,
    /// Grey, right-aligned before the buttons ("Slot 2").
    pub right: String,
    /// The line holds what's chosen now.
    pub selected: bool,
    /// What a click on the line does.
    pub click: Option<Hit>,
    /// The tag's colour (grey if none).
    pub tag_rgb: Option<u32>,
}

/// A monster of this map: its id, its name, and whether it's ticked.
struct Mob {
    id: i32,
    name: String,
    ticked: bool,
}

/// How many cards go side by side, and a row's height.
const MOBS_ACROSS: usize = 3;
const MOB_H: i32 = 64;

/// A monster's card: its picture, its name in up to two lines, and its tick.
fn mob_card(p: &mut Parts<Hit>, w: &Window, mob: &Mob, rect: [i32; 4], live: bool) {
    let [x, y, width, h] = rect;
    let hovered = live && p.hovered(rect);
    if crate::window::glass() {
        p.plate(rect, if mob.ticked { |glass| &glass.atlas.tints[1] } else { |glass| &glass.book.well });
        if hovered && !mob.ticked {
            p.outline(x, y, width, h, ACCENT);
        }
    } else {
        p.framed(rect, if mob.ticked || hovered { BUTTON_HOVER } else { STRIP }, if mob.ticked { ACCENT } else { BORDER });
    }
    let side = super::FACE;
    let face = [x + 5, y + (h - side) / 2, side, side];
    match u16::try_from(mob.id).ok().and_then(|id| Some((id, *w.faces.get(&id)?))) {
        Some((id, true)) => p.image(face, crate::vigrid_db::art::Picture::Mob(id).key(side)),
        // The data has none.
        Some((_, false)) => p.centred(face, "?", HINT, true),
        // On its way.
        None => {}
    }
    check_box(p, [x + width - CHECK - 7, y + (h - CHECK) / 2], mob.ticked, hovered, live);
    let left = x + side + 11;
    let room = x + width - CHECK - 13 - left;
    let mut lines = wrap_px(&mob.name, room, &|piece| p.width(piece));
    if lines.len() > 2 {
        lines.truncate(1);
        let rest = mob.name[lines[0].len()..].trim_start().to_owned();
        lines.push(p.fit(&rest, room));
    }
    let top = y + (h - lines.len() as i32 * HINT_LINE) / 2;
    for (n, line) in lines.iter().enumerate() {
        p.text(left, top + n as i32 * HINT_LINE, line, if live { TEXT } else { HINT });
    }
    if live {
        p.hit(rect, Hit::Toggle(crate::vigrid::auto_model::list::MAPMOBS, mob.id), None);
    }
}

/// A bordered box of `visible` lines `line_h` high at `[x, y]`, `w` wide, scrolled by `w.tops[scroll]`.
#[allow(clippy::too_many_arguments)]
fn list_body(p: &mut Parts<Hit>, w: &Window, at: [i32; 3], scroll: Scroll, visible: usize, line_h: i32, lines: &[Line], placeholder: &str, on: bool) {
    list_frame(p, w, at, scroll, [visible as i32, line_h], lines.len(), placeholder, |p, i, rect| list_line(p, &lines[i], rect, on));
}

/// The box of a list of `count` lines, with `line` drawing each one shown.
#[allow(clippy::too_many_arguments)]
fn list_frame(
    p: &mut Parts<Hit>,
    w: &Window,
    [x, y, row_w]: [i32; 3],
    scroll: Scroll,
    [visible, line_h]: [i32; 2],
    count: usize,
    placeholder: &str,
    line: impl Fn(&mut Parts<Hit>, usize, [i32; 4]),
) {
    let h = visible * line_h + 4;
    let visible = visible as usize;
    if crate::window::glass() {
        p.glass_card([x, y, row_w, h], false);
    } else {
        p.framed([x, y, row_w, h], PANEL, BORDER);
    }
    let max = count.saturating_sub(visible);
    let top = w.tops.get(&scroll).copied().unwrap_or(0).min(max);
    p.hit([x, y, row_w, h], Hit::Scroll(scroll, max as u16), None);
    if count == 0 {
        let text = p.fit(placeholder, row_w - 16);
        p.text(x + 8, y + 2 + (line_h - SMALL_H) / 2 + 1, &text, HINT);
    }
    for (i, at) in (top..count).take(visible).enumerate() {
        line(p, at, [x + 1, y + 2 + i as i32 * line_h, row_w - lay::SCROLL_W - 4, line_h]);
    }
    if max > 0 {
        p.scroll_bar(x + row_w - lay::SCROLL_W - 1, y + 1, lay::SCROLL_W - 2, h - 2, top, visible, count);
    }
}

/// A list line's check box at `[x, y]`.
fn check_box(p: &mut Parts<Hit>, [x, y]: [i32; 2], ticked: bool, hovered: bool, live: bool) {
    let rect = [x, y, CHECK, CHECK];
    if crate::window::glass() {
        p.glass_button(rect, ticked, false, hovered, live);
    } else if ticked {
        p.fill(x, y, CHECK, CHECK, if live { ACCENT } else { DISABLED });
    } else {
        p.framed(rect, if hovered { BUTTON_HOVER } else { PANEL }, BORDER);
    }
    if ticked {
        tick(p, x + 4, y + 5);
    }
}

/// A box that takes typing, `hint` in it while it's empty.
fn search_box(p: &mut Parts<Hit>, rect: [i32; 4], typed: &str, focused: bool, hint: &str, hit: Hit) {
    if crate::window::glass() {
        p.glass_input(rect, focused);
    } else {
        p.framed(rect, STRIP, if focused { ACCENT } else { BORDER });
    }
    let (text, rgb) = match (typed.is_empty(), focused) {
        (true, false) => (hint.to_owned(), HINT),
        (true, true) => ("|".to_owned(), HINT),
        (false, _) => (format!("{typed}{}", if focused { "|" } else { "" }), TEXT),
    };
    let text = p.fit(&text, rect[2] - 12);
    p.text(rect[0] + 6, rect[1] + (rect[3] - SMALL_H) / 2 + 1, &text, rgb);
    p.hit(rect, hit, None);
}

/// A filled button: the tab's main action, or the chosen one of a few; greyed without a hit.
fn action(p: &mut Parts<Hit>, rect: [i32; 4], label: &str, danger: bool, hit: Option<Hit>) {
    if crate::window::glass() {
        return glass_action_button(p, rect, label, !danger, danger, hit);
    }
    let fill = match (hit.is_some(), danger) {
        (false, _) => DISABLED,
        (true, true) => DANGER,
        (true, false) if p.hovered(rect) => ACCENT_HIGH,
        (true, false) => ACCENT,
    };
    p.framed(rect, fill, fill);
    p.centred(rect, label, WHITE, true);
    if let Some(hit) = hit {
        p.hit(rect, hit, None);
    }
}

/// A mark's side.
const MARK: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Tick,
    Cross,
    Dash,
}

/// A filled box with its corners cut, and what it says in it.
fn mark(p: &mut Parts<Hit>, [x, y]: [i32; 2], rgb: u32, what: Mark) {
    for cut in 0..3 {
        p.fill(x + 2 - cut, y + cut, MARK - 2 * (2 - cut), MARK - 2 * cut, rgb);
    }
    match what {
        Mark::Tick => tick(p, x + 3, y + 4),
        Mark::Cross => {
            for i in 0..7 {
                p.fill(x + 4 + i, y + 4 + i, 2, 2, WHITE);
                p.fill(x + 10 - i, y + 4 + i, 2, 2, WHITE);
            }
        }
        Mark::Dash => p.fill(x + 4, y + 7, 8, 2, WHITE),
    }
}

fn list_line(p: &mut Parts<Hit>, line: &Line, [x, y, w, h]: [i32; 4], connected: bool) {
    let live = connected && line.enabled;
    if line.selected {
        p.fill(x, y, w, h, BUTTON_HOVER);
    } else if live && line.click.is_some() && p.hovered([x, y, w, h]) {
        p.fill(x, y, w, h, LIST_HOVER);
    }
    if let (true, Some(hit)) = (live, line.click) {
        p.hit([x, y, w, h], hit, None);
    }
    let mut at = x + 4;
    if let Some(icon) = line.icon {
        draw_icon(p, icon, at, y + (h - PICK_ICON) / 2, PICK_ICON);
        at += PICK_ICON + 6;
    }
    if let Some((ticked, hit)) = line.check {
        let hovered = live && p.hovered([at, y + (h - CHECK) / 2, CHECK, CHECK]);
        check_box(p, [at, y + (h - CHECK) / 2], ticked, hovered, live);
        if live {
            p.hit([x, y, w, h], hit, None);
        }
        at += CHECK + 6;
    }
    let mut right = x + w - 4;
    for &(label, hit) in line.buttons.iter().rev() {
        let bw = p.width(label) + 16;
        right -= bw;
        button(p, [right, y + (h - SMALL_BUTTON_H) / 2, bw, SMALL_BUTTON_H], label, live.then_some(hit));
        right -= 4;
    }
    if !line.right.is_empty() {
        right -= RIGHT_W;
        let text = p.fit(&line.right, RIGHT_W);
        p.text(right, y + (h - SMALL_H) / 2 + 1, &text, HINT);
        right -= 4;
    }
    let text = if line.tag.is_empty() { line.text.clone() } else { format!("{}  {}", line.text, line.tag) };
    let text = p.fit(&text, (right - at).max(8));
    let text_y = y + (h - SMALL_H) / 2 + 1;
    let main = text.get(..line.text.len().min(text.len())).unwrap_or(&text).to_owned();
    let main_w = p.text(at, text_y, &main, if line.grey || !live { HINT } else { TEXT });
    if text.len() > main.len() {
        p.text(at + main_w, text_y, &text[main.len()..], line.tag_rgb.unwrap_or(HINT));
    }
}

/// A white tick in a check box, from short bars.
fn tick(p: &mut Parts<Hit>, x: i32, y: i32) {
    for i in 0..3 {
        p.fill(x + i, y + 3 + i, 2, 2, WHITE);
    }
    for i in 0..6 {
        p.fill(x + 3 + i, y + 5 - i, 2, 2, WHITE);
    }
}

/// The shown tab's rows.
pub(super) fn rows<'a>(w: &'a Window, font: &'a Font) -> Vec<Row<'a>> {
    let kit = Kit { w, font, on: w.session.connected() };
    match w.tab {
        0 => basic(&kit),
        1 => target(&kit),
        2 => skill(&kit),
        3 => recovery(&kit),
        4 => items(&kit),
        5 => loot(&kit),
        6 => sell(&kit),
        7 => hunt::rows(&kit),
        _ => offline::rows(&kit),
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
        let (name, grey) = if !profiles.loaded() {
            ("...".to_owned(), true)
        } else if view.used {
            (view.name.clone(), false)
        } else {
            ("(empty)".to_owned(), true)
        };
        let usable = profiles.loaded() && connected && !profiles.busy(slot);
        let ops: &[ProfileOp] = if view.used { &[ProfileOp::Load, ProfileOp::Save, ProfileOp::Rename, ProfileOp::Delete] } else { &[ProfileOp::Save] };
        if crate::window::glass() {
            let gw = row_w - 4;
            p.glass_card([x, y, gw, h], false);
            p.bold(x + 10, text_y, &slot.to_string(), TEXT);
            let shown_name = p.fit(&name, 220);
            p.text(x + 24, text_y, &shown_name, if grey { HINT } else { TEXT });
            let mut right = x + gw - 6;
            for &op in ops.iter().rev() {
                let label = format!("{op:?}").to_uppercase();
                let bw = (p.bold_width(&label) + 18).max(52);
                right -= bw;
                let primary = matches!(op, ProfileOp::Save | ProfileOp::Load);
                let danger = op == ProfileOp::Delete;
                glass_action_button(p, [right, y + 3, bw, SMALL_BUTTON_H], &label, primary, danger, usable.then_some(Hit::Profile(op, slot)));
                right -= 6;
            }
            if let Some(message) = profiles.message(slot, now_ms()) {
                let msg_w = (right - (x + 250)).max(0);
                if msg_w > 24 {
                    let text = p.fit(&message.text, msg_w);
                    let tw = p.width(&text);
                    p.text(right - tw - 4, text_y, &text, if message.ok { OK } else { DANGER });
                }
            } else {
                // Subtle slate pointer leader pointing cleanly toward the right-aligned action button (matching mockup).
                let line_x = (right - 34).max(x + 240);
                if right > line_x + 8 {
                    p.fill(line_x, y + h / 2, right - line_x - 4, 1, BORDER);
                    p.fill(right - 6, y + h / 2 - 1, 2, 3, BORDER);
                }
            }
            return;
        }
        p.text(x, text_y, &slot.to_string(), TEXT);
        let name = p.fit(&name, 216 - 14 - lay::SPACING);
        p.text(x + 14, text_y, &name, if grey { HINT } else { TEXT });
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
            if crate::window::glass() {
                parts.glass_input(rect, focused);
            } else {
                parts.framed(rect, PANEL, if focused { ACCENT } else { BORDER });
            }
            let shown = if focused { format!("{}|", p.name) } else { p.name.clone() };
            parts.text(x0 + 6, text_y, &shown, TEXT);
            parts.hit(rect, Hit::ProfileName, None);
            let ok = profile_name_ok(&p.name).then_some(Hit::Profile(ProfileOp::Ok, 0));
            let ok_w = parts.width("OK") + 24;
            if crate::window::glass() {
                glass_action_button(parts, [x0 + 200 + lay::SPACING, y, ok_w, lay::BUTTON_H], "OK", true, false, ok);
            } else {
                button(parts, [x0 + 200 + lay::SPACING, y, ok_w, lay::BUTTON_H], "OK", ok);
            }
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
            if crate::window::glass() {
                glass_action_button(
                    parts,
                    [yes_x, y, yes_w, lay::BUTTON_H],
                    "Yes",
                    false,
                    p.edit != Edit::ConfirmOverwrite,
                    Some(Hit::Profile(ProfileOp::Yes, 0)),
                );
            } else {
                button(parts, [yes_x, y, yes_w, lay::BUTTON_H], "Yes", Some(Hit::Profile(ProfileOp::Yes, 0)));
            }
            button(parts, [yes_x + yes_w + lay::SPACING, y, parts.width("No") + 24, lay::BUTTON_H], "No", Some(Hit::Profile(ProfileOp::No, 0)));
        }
    })
}

/// The Log section: the status line (deep ice while Auto runs), then the hint while empty, else the box.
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
        if crate::window::glass() {
            p.glass_card([x, y, row_w - 4, h], false);
        } else {
            p.outline(x, y, row_w, h, BOX_LINE);
        }
        let entries = w.log.entries();
        let max = entries.len().saturating_sub(LOG_LINES);
        let top = w.tops.get(&Scroll::Log).copied().unwrap_or(0).min(max);
        p.hit([x, y, row_w, h], Hit::Scroll(Scroll::Log, max as u16), None);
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
        if max > 0 {
            p.scroll_bar(x + row_w - 10, y + 1, 9, h - 2, top, LOG_LINES, entries.len());
        }
    }));
    rows
}

// ---- Target ----

const SELECT: [&str; 4] = ["Nearest", "Attacking Me", "Lowest HP", "Random"];

/// Who to fight (selection, tiers, this map's species) and who never to fight. Neither list is edited here: Remove
/// and Clear only `set`, and a removed line shows "..." until the re-read agrees.
fn target<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    use crate::vigrid::auto_model::list;
    use crate::vigrid::auto_session::lock_key;
    let w = k.w;
    let s = &w.session;
    let model = &s.model;
    let now = now_ms();
    let locked = |key: i32| w.locks.locked(key, |id| s.get_waiting(id), now);
    let mut rows = vec![
        k.band("Target selection"),
        k.choice(Icon::Item(1750), "Target Selection", "select", &SELECT, &[0, 1, 2, 3], "Which monster to fight next."),
        k.switch(
            Icon::Skill("wz_stormgust"),
            "Aim at Groups",
            "aim",
            "With 3+ monsters in reach, fights the one in the middle of the biggest group so your AoE hits the most. Needs an Attack-slot AoE \
             that lands on the target (not around you). Avoids splashing excluded MVPs/Mini-Bosses.",
        ),
        k.band("Monster filter"),
        k.switch(Icon::Item(909), "Normal Monsters", "filter_normal", ""),
        k.switch_ask(Icon::Item(7005), "Mini-Bosses", "filter_mini", "", "Mini-boss monsters will become valid automation targets. Enable this?"),
        k.switch_ask(Icon::Item(2256), "MVP / Bosses", "filter_mvp", "", "MVP monsters will become valid automation targets. Enable this?"),
        k.band("Target monsters"),
        k.choice(
            Icon::Item(7444),
            "Target Monsters",
            "target_mode",
            &["All", "Selected"],
            &[0, 1],
            "All fights every species the filter allows. Selected fights only the species you tick below.",
        ),
    ];

    // This map's species, ticked when whitelisted.
    rows.push(k.band("Monsters on this map"));
    // Always there: the cards mustn't move under the pointer with a tick.
    rows.push(k.hint("Tick a monster to fight only the ones you tick. Untick them all to fight every monster again."));
    let roster = model.list(list::MAPMOBS).iter().map(|row| Mob { id: row.id, name: row.name.clone(), ticked: row.flag != 0 }).collect();
    // An absent list is "not read yet", an empty one "no monsters".
    let waiting = if model.lists.contains_key(&list::MAPMOBS) {
        "No monsters spawn on this map.".to_owned()
    } else {
        model.list_wait_text("Reading this map's monsters...")
    };
    rows.push(k.monsters(Scroll::List(list::MAPMOBS), 3, roster, waiting));

    // The whole whitelist, so a species ticked on another map can be removed here.
    rows.push(k.band("Selected species (all maps)"));
    let count = s.get("target_count", 0, 0);
    let targets_pending = model.targets_pending();
    let clear = Ask {
        text: "Remove every selected species, on every map? Target Monsters goes back to All: Auto then fights every species the filter allows.",
        yes: "Clear all",
        no: "Cancel",
        then: Then::Set("target_clear", 0, 0),
    };
    rows.push(k.buttons(format!("Selected species: {count}"), vec![("Clear all", (count != 0 && !targets_pending).then_some(Hit::Ask(clear)))], false));
    // Why Auto stands still with Selected: nothing it may fight spawns here.
    if s.get("target_mode", 0, 0) == 1 && count > 0 && model.selected_on_map() == Some(0) && !targets_pending {
        rows.push(
            k.hint("None of your selected species spawn on this map, so Auto finds nothing to fight here. Tick species above, or set Target Monsters to All."),
        );
    }
    let selected = model
        .selected_species()
        .into_iter()
        .map(|row| {
            let held = targets_pending || locked(lock_key::SPECIES + row.slot);
            Line {
                text: if held { format!("{} ...", row.name) } else { row.name },
                tag: if !held && !row.on_map { "(not on this map)".into() } else { String::new() },
                grey: held,
                enabled: !held,
                buttons: vec![("Remove", Hit::Remove("target_clear", row.slot, lock_key::SPECIES + row.slot))],
                ..Line::default()
            }
        })
        .collect();
    let waiting = if !model.lists.contains_key(&list::TARGETMONSTERS) {
        model.list_wait_text("Loading...")
    } else if targets_pending {
        "...".to_owned()
    } else {
        "No species selected.".to_owned()
    };
    rows.push(k.list(Scroll::List(list::TARGETMONSTERS), 5, selected, waiting));

    rows.push(k.band("Excluded monsters"));
    let excluded_count = s.get("excluded_count", 0, 0);
    let excluded_pending = model.excluded_pending();
    let clear = Ask {
        text: "Remove every monster from the excluded list? They become valid targets again.",
        yes: "Clear the list",
        no: "Cancel",
        then: Then::Set("exclude_clear", 0, 0),
    };
    rows.push(k.buttons(
        format!("Excluded: {excluded_count}"),
        vec![
            ("Exclude my current target", (s.get("target_mob", 0, 0) != 0).then_some(Hit::Set("exclude_target", 1, 0))),
            ("Clear the list", (excluded_count != 0 && !excluded_pending).then_some(Hit::Ask(clear))),
        ],
        true,
    ));
    let excluded = model
        .list(list::EXCLUDED)
        .iter()
        .map(|row| {
            let held = excluded_pending || locked(lock_key::EXCLUDED + row.id);
            Line {
                text: if held { format!("{} ...", row.name) } else { row.name.clone() },
                grey: held,
                enabled: !held,
                buttons: vec![("Remove", Hit::Remove("exclude_clear", row.id, lock_key::EXCLUDED + row.id))],
                ..Line::default()
            }
        })
        .collect();
    let waiting = if excluded_pending { "...".to_owned() } else { "Nothing excluded. Excluded monsters are never targeted.".to_owned() };
    rows.push(k.list(Scroll::List(list::EXCLUDED), 5, excluded, waiting));
    rows
}

// ---- Skill ----

/// One page a slot group (Attack, Preparation, Buffs, AP Skill, Crowd Control), chosen with the buttons on top;
/// Preparation only with a combat profile (Monk family).
fn skill<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    use crate::vigrid::auto_model::SKILL_PAGES;
    let w = k.w;
    let profile = w.session.get("has_profile", 0, 0) != 0;
    let pages: Vec<usize> = (0..SKILL_PAGES.len()).filter(|&i| profile || !SKILL_PAGES[i].needs_profile).collect();
    // A page kept from another character falls back to the first.
    let values: Vec<i32> = pages.iter().map(|&page| page as i32).collect();
    let chosen = crate::vigrid::auto_session::segment_value(&values, w.skill_page as i32) as usize;
    let mut rows = vec![page_buttons(pages, chosen)];
    let page = &SKILL_PAGES[chosen];
    let num = |field, lo, hi| Num { field, index: 0, lo, hi };
    match page.name {
        "Attack" => {
            rows.push(k.switch(
                Icon::Item(1550),
                "Auto Skill",
                "skill",
                "Skills are tried in order; the AI scores readiness, fit and the target's element. Normal attack is the fallback.",
            ));
            rows.push(k.number(Icon::Item(505), "Minimum SP", num("minsp", 0, 99), "%", "Skills are not cast below this SP percentage."));
            if profile {
                rows.push(k.switch(Icon::None, "Combo Participation", "combo", ""));
            }
        }
        "Preparation" => rows.push(k.hint("Tried in order, before the Attack slots, at the start of every cycle. Works with Auto Skill.")),
        "Buffs" => {
            rows.push(k.switch(
                Icon::Skill("al_blessing"),
                "Auto Buff",
                "buff",
                "Self, party, guild and ground-support buffs - whichever a skill actually is gets figured out automatically.",
            ));
            rows.push(k.number(Icon::None, "Recast when", num("refresh", 3, 60), "seconds remain", ""));
        }
        "AP Skill" => rows.push(k.switch(
            Icon::Item(12208),
            "AP Skill",
            "ap",
            "When your AP is full these skills are tried first, in order. Other modules do not spend AP while a slot is filled.",
        )),
        _ => {
            rows.push(k.switch(
                Icon::Item(7005),
                "Crowd Control",
                "cc",
                "While this many monsters are attacking you, these skills are tried before the Attack slots.",
            ));
            rows.push(k.number(Icon::None, "Trigger at", num("cc_trigger", 2, 10), "monsters", ""));
        }
    }
    rows.push(k.band("Slots"));
    rows.extend((1..=page.slots).map(|slot| skill_slot(k, chosen, slot)));
    rows
}

/// The pages' buttons, the chosen one filled.
fn page_buttons<'a>(pages: Vec<usize>, chosen: usize) -> Row<'a> {
    use crate::vigrid::auto_model::SKILL_PAGES;
    Row::new(lay::SEGMENT_H, lay::SPACING, move |p, [x, y, _, h]| {
        let is_glass = crate::window::glass();
        let mut at = x;
        for &page in &pages {
            let name = SKILL_PAGES[page].name;
            let rect = [at, y, p.bold_width(name) + 28, h];
            if is_glass {
                let active = page == chosen;
                p.glass_button(rect, active, false, !active && p.hovered(rect), true);
                p.centred(rect, name, if active { WHITE } else { TEXT }, true);
                if !active {
                    p.hit(rect, Hit::SkillPage(page), None);
                }
            } else if page == chosen {
                p.fill(rect[0], rect[1], rect[2], rect[3], ACCENT);
                p.centred(rect, name, WHITE, true);
            } else {
                p.framed(rect, if p.hovered(rect) { BUTTON_HOVER } else { STRIP }, BORDER);
                p.centred(rect, name, TEXT, true);
                p.hit(rect, Hit::SkillPage(page), None);
            }
            at += rect[2] + lay::SEGMENT_GAP;
        }
    })
}

/// What a pick button shows in its icon column.
enum PickIcon {
    /// No column: the name 8 px in.
    None,
    /// The column, empty (a slot waiting for its re-read).
    Blank,
    /// The empty slot's outline.
    Box,
    Image(Icon),
}

/// A slot's button (Caravan's `PickButton`): the icon, the name cut to fit, a tag after it.
#[allow(clippy::too_many_arguments)]
fn pick_button(p: &mut Parts<Hit>, rect: [i32; 4], icon: PickIcon, name: &str, rgb: u32, tag: &str, tag_rgb: u32, hit: Option<Hit>) {
    let [x, y, w, h] = rect;
    let is_glass = crate::window::glass();
    if is_glass {
        p.glass_input(rect, hit.is_some() && p.hovered(rect));
    } else {
        let fill = if hit.is_none() {
            STRIP
        } else if p.hovered(rect) {
            BUTTON_HOVER
        } else {
            PANEL
        };
        p.framed(rect, fill, BORDER);
    }
    let icon_y = y + (h - PICK_ICON) / 2;
    let text_x = match icon {
        PickIcon::None => x + 8,
        PickIcon::Blank => x + PICK_ICON + 16,
        PickIcon::Box => {
            if is_glass {
                p.glass_card([x + 6, icon_y, PICK_ICON, PICK_ICON], false);
                p.centred([x + 6, icon_y, PICK_ICON, PICK_ICON], "+", HINT, false);
            } else {
                p.outline(x + 6, icon_y, PICK_ICON, PICK_ICON, BORDER);
            }
            x + PICK_ICON + 16
        }
        PickIcon::Image(icon) => {
            draw_icon(p, icon, x + 6, icon_y, PICK_ICON);
            x + PICK_ICON + 16
        }
    };
    let tag_w = if tag.is_empty() { 0 } else { p.width(tag) + 6 };
    let shown = p.fit(name, x + w - text_x - lay::SPACING - tag_w);
    let text_y = y + (h - SMALL_H) / 2 + 1;
    let name_w = p.text(text_x, text_y, &shown, if hit.is_some() { rgb } else { HINT });
    if !tag.is_empty() {
        p.text(text_x + name_w + 6, text_y, tag, tag_rgb);
    }
    if let Some(hit) = hit {
        p.hit(rect, hit, None);
    }
}

/// "N [skill] [-] [level] [+] [Clear]" (Caravan's `SkillSlotRow`): the skill opens the picker, the level the list of
/// levels; "-" / "+" step it.
fn skill_slot<'a>(k: &Kit<'a>, page_index: usize, slot: i32) -> Row<'a> {
    use crate::vigrid::auto_model::{SKILL_PAGES, level_label, slot_view};
    let (w, on) = (k.w, k.on);
    Row::new(lay::SLOT_ROW_H, lay::SPACING, move |p, [x, y, row_w, h]| {
        let page = &SKILL_PAGES[page_index];
        let model = &w.session.model;
        let view = slot_view(model, page, slot);
        let level_group = 2 * lay::STEP_W + 2 * lay::SPACING + LEVEL_W;
        let button_x = x + 26 - lay::BODY_PAD_X;
        let button_w = row_w - (button_x - x) - level_group - lay::CLEAR_W - 2 * lay::SPACING;
        let control_y = y + (h - lay::BUTTON_H) / 2;
        p.text(x, y + (h - SMALL_H) / 2 + 1, &slot.to_string(), HINT);
        let open = on.then_some(Hit::OpenPick(Pick::Skill { page: page_index, slot }));
        let rect = [button_x, y, button_w, h];
        let tag = |ground: bool| {
            if !page.ground_tag {
                ""
            } else if ground {
                "[GROUND]"
            } else {
                "[TARGET]"
            }
        };
        if !view.filled {
            pick_button(p, rect, PickIcon::Box, "Empty - click to choose a skill", HINT, "", HINT, open);
        } else if view.pending {
            pick_button(p, rect, PickIcon::Blank, &view.name, HINT, "", HINT, None);
        } else if view.unlearned {
            pick_button(p, rect, PickIcon::Blank, &view.name, HINT, "not learned any more", HINT, open);
        } else {
            let icon = PickIcon::Image(Icon::Skill(leak_res(&view.res)));
            pick_button(p, rect, icon, &view.name, TEXT, tag(view.ground), if view.ground { GROUND } else { TARGET_TAG }, open);
        }
        let learned = if view.filled { model.learned_level(view.skill_id) } else { -1 };
        let stepper = on && view.filled && !view.pending && learned >= 0;
        let minus_x = button_x + button_w + lay::SPACING;
        let level_x = minus_x + lay::STEP_W + lay::SPACING;
        let plus_x = level_x + LEVEL_W + lay::SPACING;
        button(p, [minus_x, control_y, lay::STEP_W, lay::BUTTON_H], "-", (stepper && view.level > 0).then_some(Hit::SkillLevel(page_index, slot, -1)));
        let label = if view.filled { level_label(view.level) } else { "-".to_owned() };
        let level_hit = stepper.then_some(Hit::OpenPick(Pick::Level { page: page_index, slot }));
        pick_button(p, [level_x, control_y, LEVEL_W, lay::BUTTON_H], PickIcon::None, &label, TEXT, "", HINT, level_hit);
        button(p, [plus_x, control_y, lay::STEP_W, lay::BUTTON_H], "+", (stepper && view.level < learned).then_some(Hit::SkillLevel(page_index, slot, 1)));
        let clear = (on && view.filled && !view.pending).then_some(Hit::Set(page.slot_field, 0, slot));
        button(p, [x + row_w - lay::CLEAR_W, control_y, lay::CLEAR_W, lay::BUTTON_H], "Clear", clear);
    })
}

/// A skill's resource name for an `Icon` (which holds `&'static str`), kept once per name.
fn leak_res(res: &str) -> &'static str {
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<std::collections::HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some(&name) = names.get(res) {
        return name;
    }
    let name: &'static str = Box::leak(res.to_owned().into_boxed_str());
    names.insert(name);
    name
}

// ---- Recovery ----

/// Caravan's LABEL_W: past the label column, where the slots' controls start (Recovery's; Items' is 70).
const LABEL_W: i32 = 150;
const ITEMS_LABEL_W: i32 = 70;
const BUY_BOX_W: i32 = 70;

/// Auto Potion (HP / SP item and threshold, Auto Buy), Auto Heal (self) and Auto Support (party).
fn recovery<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    use crate::vigrid::auto_model::{BAG_POTION, list};
    let s = &k.w.session;
    let num = |field, lo, hi| Num { field, index: 0, lo, hi };
    let potion = |field, row| Pick::Bag { field, index: 0, list: list::POTIONSLOT, row, bag: BAG_POTION };
    vec![
        k.band("Auto Potion"),
        k.switch(Icon::Item(504), "Auto Potion", "potion", "Drinks the chosen HP and SP items from your inventory when the level drops below the threshold."),
        item_slot(k, Icon::Item(501), "HP Potion", LABEL_W, potion("hp_item", 0)),
        k.number(Icon::None, "Use below", num("hp_pct", 0, 99), "% HP", ""),
        autobuy(k, LABEL_W, 0, s.get("hp_item", 0, 0) != 0),
        item_slot(k, Icon::Item(505), "SP Potion", LABEL_W, potion("sp_item", 1)),
        k.number(Icon::None, "Use below", num("sp_pct", 0, 99), "% SP", "0 turns that potion off."),
        autobuy(k, LABEL_W, 1, s.get("sp_item", 0, 0) != 0),
        k.band("Auto Heal"),
        k.switch(
            Icon::Skill("al_heal"),
            "Auto Heal",
            "heal",
            "Casts the selected Heal skill on yourself below the threshold. Auto picks the best skill you have learned.",
        ),
        heal_skill(k, Icon::Skill("al_heal"), "Heal Skill", "heal_skill", list::HEALSKILL),
        k.number(Icon::None, "Heal below", num("heal_pct", 0, 99), "% HP", "0 turns Auto Heal's casting off."),
        k.band("Auto Support"),
        k.switch(
            Icon::Skill("al_blessing"),
            "Auto Support",
            "support",
            "Party assistance, never yourself. Priority when several apply: Resurrection, Party Heal, Recovery.",
        ),
        heal_skill(k, Icon::Skill("ab_highnessheal"), "Party Heal Skill", "support_heal_skill", list::SUPPHEALSKILL),
        k.number(
            Icon::None,
            "Heal party below",
            num("support_pct", 0, 99),
            "% HP",
            "0 turns Party Heal off; Resurrection and Recovery have their own switches.",
        ),
        k.switch(Icon::Item(610), "Resurrection", "support_resurrect", ""),
        k.switch(Icon::Item(511), "Recovery", "support_recovery", ""),
    ]
}

// ---- Items ----

/// Buff Items: five consumable slots kept topped up, each with its Auto Buy row.
fn items<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    use crate::vigrid::auto_model::{BAG_BUFFITEM, list};
    let s = &k.w.session;
    let mut rows = vec![
        k.band("Buff Items"),
        k.switch(Icon::Item(12016), "Buff Items", "buffitem", "Combat buff consumables, kept topped up. Slots are tried in order."),
        k.band("Slots"),
    ];
    for slot in 1..=5 {
        let pick = Pick::Bag { field: "itemslot", index: slot, list: list::ITEMSLOT, row: slot as usize - 1, bag: BAG_BUFFITEM };
        rows.push(item_slot(k, Icon::None, &format!("Slot {slot}"), ITEMS_LABEL_W, pick));
        // Auto Buy's slots are 0-based after the two potions: Buff Item N is N + 1.
        rows.push(autobuy(k, ITEMS_LABEL_W, slot + 1, s.get("itemslot", 0, slot) != 0));
    }
    rows
}

// ---- Loot ----

/// One icon per Loot Type, in `LOOT_TYPES` order.
const LOOT_ICONS: [u32; 9] = [501, 601, 909, 2301, 1201, 4001, 9001, 10013, 1750];

/// Auto Pickup, Rarity (Off / All Items / Percentage), the rate for Percentage, and the nine Loot Types.
fn loot<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    use crate::vigrid::auto_model::{LOOT_TYPES, Rarity, loot_on};
    let s = &k.w.session;
    let rarity = Rarity::of(s.get("pickup_mode", 1, 0), s.get("pickup_rate", 0, 0));
    let hint = match rarity {
        Rarity::Off => "Off: pick up by Loot Type only.",
        Rarity::Percent => "Picks up drops at the rate below or rarer.",
        Rarity::All => "Every drop is picked up.",
    };
    let choice = Control::Choice {
        labels: ["Off", "All Items", "Percentage"].map(str::to_owned).to_vec(),
        selected: rarity as i32,
        hits: (0..3).map(Hit::Rarity).collect(),
    };
    let mut rows = vec![
        k.band("Auto Pickup"),
        k.switch(Icon::Item(7444), "Auto Pickup", "pickup", "Picks up by Rarity, plus every drop of a selected Loot Type."),
        k.band("What to pick up"),
        k.setting(Icon::Item(617), "Rarity", hint, choice),
    ];
    if rarity == Rarity::Percent {
        rows.push(k.number(Icon::Item(644), "Rarity rate", Num { field: "pickup_rate", index: 0, lo: 1, hi: 100 }, "%", ""));
    }
    rows.push(k.band("Loot Types"));
    rows.push(k.hint("Types switched ON are always picked up, on top of Rarity."));
    let mask = s.get("pickup_types", 0, 0);
    for (index, (&(name, _), icon)) in LOOT_TYPES.iter().zip(LOOT_ICONS).enumerate() {
        let on = loot_on(mask, index);
        rows.push(k.setting(Icon::Item(icon), name, "", Control::Switch { on, hit: Hit::LootType(index) }));
    }
    rows
}

/// A slot row's label: the 32 px icon, the bold label in the label column; returns where the control starts.
fn slot_label(p: &mut Parts<Hit>, icon: Icon, label: &str, label_w: i32, [x, y, h]: [i32; 3]) -> i32 {
    draw_icon(p, icon, x + 4, y + (h - lay::ICON) / 2, lay::ICON.min(h));
    let shown = p.fit(label, label_w - lay::SPACING);
    p.bold(x + lay::ICON_COL, y + (h - SMALL_H) / 2 + 1, &shown, TEXT);
    x + lay::ICON_COL + label_w
}

/// "[label] [icon name] [Clear]" (Caravan's `ItemSlotRow`): the button opens the inventory picker.
fn item_slot<'a>(k: &Kit<'a>, icon: Icon, label: &str, label_w: i32, pick: Pick) -> Row<'a> {
    let label = label.to_owned();
    let (w, on) = (k.w, k.on);
    Row::new(lay::SLOT_ROW_H, lay::SPACING, move |p, [x, y, row_w, h]| {
        let Pick::Bag { field, index, list, row, .. } = pick else { return };
        let view = crate::vigrid::auto_model::item_view(&w.session.model, field, index, list, row);
        let at = slot_label(p, icon, &label, label_w, [x, y, h]);
        let main_w = x + row_w - at - lay::CLEAR_W - lay::SPACING;
        let rect = [at, y, main_w, h];
        let open = on.then_some(Hit::OpenPick(pick));
        if !view.filled {
            pick_button(p, rect, PickIcon::Box, "Empty - click to choose an item", HINT, "", HINT, open);
        } else if view.pending {
            pick_button(p, rect, PickIcon::Blank, &view.name, HINT, "", HINT, None);
        } else {
            pick_button(p, rect, PickIcon::Image(Icon::Item(view.id as u32)), &view.name, TEXT, "", HINT, open);
        }
        let clear = (on && view.filled && !view.pending).then_some(Hit::Set(field, 0, index));
        button(p, [x + row_w - lay::CLEAR_W, y, lay::CLEAR_W, h], "Clear", clear);
    })
}

/// "[label] [icon name]" to the row's end (Caravan's `HealSkillRow`).
fn heal_skill<'a>(k: &Kit<'a>, icon: Icon, label: &'static str, field: &'static str, list: i32) -> Row<'a> {
    let (w, on) = (k.w, k.on);
    Row::new(lay::SLOT_ROW_H, lay::SPACING, move |p, [x, y, row_w, h]| {
        let view = crate::vigrid::auto_model::heal_view(&w.session.model, field, list);
        let at = slot_label(p, icon, label, LABEL_W, [x, y, h]);
        // Auto (id 0) has no icon: its name starts 8 in.
        let shown = if view.id != 0 { PickIcon::Image(Icon::Skill(leak_res(&view.res))) } else { PickIcon::None };
        pick_button(p, [at, y, x + row_w - at, h], shown, &view.name, TEXT, "", HINT, on.then_some(Hit::OpenPick(Pick::Heal { field, list })));
    })
}

/// "Auto Buy" in the label column, then "below [n] buy [n]" and the grey hint (Caravan's `AutobuyRow`). Usable with
/// an item chosen that the Tool Dealer sells, and not while a change waits for its re-read.
fn autobuy<'a>(k: &Kit<'a>, label_w: i32, slot: i32, filled: bool) -> Row<'a> {
    let (w, on) = (k.w, k.on);
    Row::new(lay::BUTTON_H, lay::SPACING, move |p, [x, y, _, h]| {
        let s = &w.session;
        let (price, below, amount) = (s.get("buy_price", 0, slot), s.get("buy_below", 0, slot), s.get("buy_amount", 0, slot));
        let locked = w.locks.locked(slot, |id| s.get_waiting(id), now_ms());
        let enabled = on && filled && price > 0 && !locked;
        let at = slot_label(p, Icon::None, "Auto Buy", label_w, [x, y, h]);
        let text_y = y + (h - SMALL_H) / 2 + 1;
        let words = if enabled { TEXT } else { HINT };
        let mut at = at + p.text(at, text_y, "below", words) + lay::SPACING;
        for (field, value, word) in [("buy_below", below, "buy"), ("buy_amount", amount, "")] {
            let num = Num { field, index: slot, lo: 0, hi: 0 };
            number_box(p, w, [at, y, BUY_BOX_W, h], num, value, enabled);
            at += BUY_BOX_W + lay::SPACING;
            if !word.is_empty() {
                at += p.text(at, text_y, word, words) + lay::SPACING;
            }
        }
        let hint = if filled { crate::vigrid::auto_model::autobuy_hint(price, below, amount) } else { "Choose an item first".to_owned() };
        p.text(at, text_y, &hint, HINT);
    })
}

/// A number box: the server's value, or what's typed while it has the keys.
fn number_box(p: &mut Parts<Hit>, w: &Window, rect: [i32; 4], num: Num, value: i32, enabled: bool) {
    let focused = w.focus == Some(Focus::Number(num));
    if crate::window::glass() {
        p.glass_input(rect, focused);
    } else {
        p.framed(rect, if enabled { PANEL } else { STRIP }, if focused { ACCENT } else { BORDER });
    }
    let (text, rgb) = match (focused, w.typed.is_empty()) {
        (true, false) => (format!("{}|", w.typed), TEXT),
        (true, true) => (format!("{value}|"), HINT),
        _ => (value.to_string(), if enabled { TEXT } else { HINT }),
    };
    p.text(rect[0] + 6, rect[1] + (rect[3] - SMALL_H) / 2 + 1, &text, rgb);
    if enabled {
        p.hit(rect, Hit::NumBox(num), None);
    }
}

// ---- Sell & Store ----

const WEIGHTS: [&str; 4] = ["50%", "70%", "80%", "90%"];

/// Auto Sell / Auto Store / Auto Zeny Note, the weight trigger, Sell Now, and the Sell and Store Lists (ON/OFF, Remove,
/// Clear All, Add Items). A click only `set`s; a line whose re-read isn't in shows "..." and is locked.
fn sell<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    use crate::vigrid::auto_model::{itemlist_rows, itemlist_slots, weight_button, weight_for_button};
    use crate::vigrid::auto_session::lock_key;
    let w = k.w;
    let s = &w.session;
    let weight = Control::Choice {
        labels: WEIGHTS.map(str::to_owned).to_vec(),
        selected: weight_button(s.get("sell_pct", 0, 0)),
        hits: (0..4).map(|button| Hit::Set("sell_pct", weight_for_button(button), 0)).collect(),
    };
    let sell_now = Ask {
        text: "Sell every ON item on your Sell List now, whatever your weight? Refined, carded or enchanted copies are kept, as always.",
        yes: "Sell Now",
        no: "Cancel",
        then: Then::SellNow,
    };
    let on = k.on;
    let mut rows = vec![
        k.band("Modules"),
        k.switch(Icon::Item(671), "Auto Sell", "sell", "Sells the ON items of the Sell List when the trigger is reached."),
        k.switch(Icon::Item(603), "Auto Store", "store", "Store runs first, so an item on both lists is stored, not sold. Nothing needs an NPC or a trip."),
        k.switch(
            Icon::Item(7519),
            "Auto Zeny Note",
            "zenynote",
            "At 2,100,000,000 zeny, every whole 100M becomes a Zeny Note in your bag (less than 100M stays). Online and Offline Farm, with or \
             without Auto Sell.",
        ),
        k.band("Trigger"),
        k.setting(
            Icon::None,
            "Weight trigger",
            "Sell and store when carried weight reaches this percentage. A full bag (100/100) triggers both regardless.",
            weight,
        ),
        // "Sell Now", then what it's doing, what was sold, or what it does.
        Row::new(lay::BUTTON_H, lay::SPACING, move |p, [x, y, row_w, h]| {
            let waiting = w.sell_now.waiting();
            button(p, [x, y, 120, h], "Sell Now", (on && !waiting).then_some(Hit::Ask(sell_now)));
            let sold = w.sell_now.text(now_ms());
            let (text, rgb) = if waiting {
                ("Selling...", HINT)
            } else if sold.is_empty() {
                ("Sells every ON Sell List item right now, whatever your weight.", HINT)
            } else {
                (sold, ACCENT)
            };
            let text = p.fit(text, row_w - 120 - lay::SPACING);
            p.text(x + 120 + lay::SPACING, y + (h - SMALL_H) / 2 + 1, &text, rgb);
        }),
        k.band("Lists"),
    ];
    let store = w.store_list;
    rows.push(Row::new(lay::SEGMENT_H, lay::SPACING, move |p, [x, y, _, h]| {
        let is_glass = crate::window::glass();
        let mut at = x;
        for (name, list) in [("Sell List", false), ("Store List", true)] {
            let rect = [at, y, p.bold_width(name) + 28, h];
            if is_glass {
                let active = list == store;
                p.glass_button(rect, active, false, !active && p.hovered(rect), true);
                p.centred(rect, name, if active { WHITE } else { TEXT }, true);
                if !active {
                    p.hit(rect, Hit::ItemList(list), None);
                }
            } else if list == store {
                p.fill(rect[0], rect[1], rect[2], rect[3], ACCENT);
                p.centred(rect, name, WHITE, true);
            } else {
                p.framed(rect, if p.hovered(rect) { BUTTON_HOVER } else { STRIP }, BORDER);
                p.centred(rect, name, TEXT, true);
                p.hit(rect, Hit::ItemList(list), None);
            }
            at += rect[2] + lay::SEGMENT_GAP;
        }
    }));
    let listed = itemlist_rows(&s.model, store);
    let on_count = listed.iter().filter(|row| row.on).count();
    rows.push(k.buttons(
        format!("{}/{} items, {on_count} ON", listed.len(), itemlist_slots(&s.model, store)),
        vec![("+ Add Items", Some(Hit::OpenPick(Pick::AddItems { store }))), ("Clear All", (!listed.is_empty()).then_some(Hit::AskClear(store)))],
        false,
    ));
    let now = now_ms();
    let lines = listed
        .into_iter()
        .map(|row| {
            let busy = row.pending || w.locks.locked(if store { lock_key::STORE } else { lock_key::SELL } + row.slot, |id| s.get_waiting(id), now);
            let toggle = if row.on { "disable" } else { "enable" };
            Line {
                icon: (!busy && !row.invalid).then_some(Icon::Item(row.id as u32)),
                text: row.name,
                grey: busy || !row.on || row.invalid,
                enabled: !busy,
                buttons: vec![
                    (
                        if busy {
                            "..."
                        } else if row.on {
                            "ON"
                        } else {
                            "OFF"
                        },
                        Hit::ListSet(store, row.slot, toggle, row.id),
                    ),
                    ("Remove", Hit::ListSet(store, row.slot, "remove", row.id)),
                ],
                ..Line::default()
            }
        })
        .collect();
    let empty = format!(
        "No items configured yet. {}",
        if store { "Add items that Auto Store should move to storage." } else { "Add items that Auto Sell should sell." }
    );
    let kind = crate::vigrid::auto_model::itemlist_kind(store).list_kind;
    rows.push(k.list(Scroll::List(kind), 8, lines, empty));
    rows
}

// ---- Pickers ----

/// What a picker shows: its title, whether it searches, its lines and what it says with none.
struct PickerView {
    title: String,
    search: bool,
    lines: Vec<Line>,
    placeholder: String,
    /// Type tabs over the list, and the one chosen.
    types: &'static [&'static str],
    type_index: usize,
    /// Under the list: the text, and whether it warns.
    footer: Option<(String, bool)>,
}

const ADD_TYPES: [&str; 5] = ["All", "Etc / Loot", "Usable", "Equipment", "Card"];

impl PickerView {
    fn plain() -> Self {
        Self { title: String::new(), search: false, lines: Vec::new(), placeholder: String::new(), types: &[], type_index: 0, footer: None }
    }
}

fn picker_view(w: &Window, picker: &Picker) -> PickerView {
    use crate::vigrid::auto_model::{SKILL_PAGES, learned_level_lines, merge_picker, name_matches, slot_holding, slot_view};
    let model = &w.session.model;
    match picker.pick {
        Pick::Skill { page, slot } => {
            let page = &SKILL_PAGES[page];
            let current = slot_view(model, page, slot).skill_id;
            let all = merge_picker(model.list(page.pick_a), if page.pick_b >= 0 { model.list(page.pick_b) } else { &[] });
            let loaded = model.lists.contains_key(&page.pick_a) && (page.pick_b < 0 || model.lists.contains_key(&page.pick_b));
            let placeholder = if !loaded {
                model.list_wait_text("Loading...")
            } else if all.is_empty() {
                "You have no skills of this type yet.".into()
            } else {
                "No match.".into()
            };
            let lines = all
                .iter()
                .filter(|row| name_matches(&row.name, &picker.search))
                .map(|row| {
                    let held = if page.mark_used { slot_holding(model, page, row.id) } else { 0 };
                    Line {
                        text: row.name.clone(),
                        icon: Some(Icon::Skill(leak_res(&row.res))),
                        tag: if !page.ground_tag {
                            String::new()
                        } else if row.ground {
                            "[GROUND]".into()
                        } else {
                            "[TARGET]".into()
                        },
                        tag_rgb: Some(if row.ground { GROUND } else { TARGET_TAG }),
                        right: if held != 0 && held != slot { format!("Slot {held}") } else { String::new() },
                        selected: row.id == current,
                        click: Some(Hit::Pick(row.id)),
                        enabled: true,
                        ..Line::default()
                    }
                })
                .collect();
            PickerView { title: format!("Slot {slot} - choose a skill"), search: true, lines, placeholder, ..PickerView::plain() }
        }
        Pick::Level { page, slot } => {
            let view = slot_view(model, &SKILL_PAGES[page], slot);
            let learned = if view.filled { model.learned_level(view.skill_id) } else { -1 };
            let lines = learned_level_lines(learned)
                .into_iter()
                .map(|(level, text)| Line { text, selected: level == view.level, click: Some(Hit::Pick(level)), enabled: true, ..Line::default() })
                .collect();
            PickerView { title: format!("Slot {slot} - skill level"), lines, ..PickerView::plain() }
        }
        Pick::Bag { field, index, list, row, bag } => {
            let current = crate::vigrid::auto_model::item_view(model, field, index, list, row).id;
            let rows = w.session.bag(bag);
            let lines = rows
                .iter()
                .filter(|item| item.id > 0 && name_matches(&item.name, &picker.search))
                .map(|item| Line {
                    text: item.name.clone(),
                    icon: Some(Icon::Item(item.id as u32)),
                    selected: item.id == current,
                    click: Some(Hit::Pick(item.id)),
                    enabled: true,
                    ..Line::default()
                })
                .collect();
            let placeholder = if !w.session.bag_loaded(bag) {
                "Loading...".into()
            } else if rows.is_empty() {
                "You are not carrying any usable items.".into()
            } else {
                "No match.".into()
            };
            PickerView { title: "Choose an item from your inventory".into(), search: true, lines, placeholder, ..PickerView::plain() }
        }
        Pick::Heal { field, list } => {
            let current = crate::vigrid::auto_model::heal_view(model, field, list).id;
            let mut lines =
                vec![Line { text: "Auto (recommended)".into(), selected: current == 0, click: Some(Hit::Pick(0)), enabled: true, ..Line::default() }];
            if !model.lists.contains_key(&list) {
                lines.push(Line { text: model.list_wait_text("Loading..."), grey: true, ..Line::default() });
            }
            lines.extend(model.list(list).iter().filter(|row| row.id > 0).map(|row| Line {
                text: row.name.clone(),
                icon: Some(Icon::Skill(leak_res(&row.res))),
                selected: row.id == current,
                click: Some(Hit::Pick(row.id)),
                enabled: true,
                ..Line::default()
            }));
            PickerView { title: "Only skills you have learned are listed".into(), lines, ..PickerView::plain() }
        }
        Pick::AddItems { store } => {
            use crate::vigrid::auto_model::{itemlist_kind, itemlist_rows, itemlist_slots};
            let kind = itemlist_kind(store).inv_kind;
            let used = itemlist_rows(model, store).len() as i32;
            let slots = itemlist_slots(model, store);
            let lines = crate::vigrid::auto_session::add_pick_rows(model.list(kind), &picker.search, used, slots)
                .into_iter()
                .map(|row| Line {
                    icon: Some(Icon::Item(row.id as u32)),
                    text: row.name,
                    right: if row.listed { "(listed)".into() } else { String::new() },
                    grey: !row.enabled,
                    enabled: row.enabled,
                    click: Some(Hit::Pick(row.id)),
                    ..Line::default()
                })
                .collect();
            let placeholder = if !model.lists.contains_key(&kind) {
                model.list_wait_text("Loading...")
            } else if model.list(kind).is_empty() {
                if store { "No storable items in your bag match." } else { "No sellable items in your bag match." }.into()
            } else {
                "No match.".into()
            };
            let footer = if used >= slots {
                (format!("The list is full ({used}/{slots})."), true)
            } else {
                ("Click an item to add it. Items already listed are greyed out.".into(), false)
            };
            PickerView {
                title: format!("Add items from your bag to the {} List", if store { "Store" } else { "Sell" }),
                search: true,
                lines,
                placeholder,
                types: &ADD_TYPES,
                type_index: w.add_type[usize::from(store)],
                footer: Some(footer),
            }
        }
    }
}

/// The picker over the middle of the window (Caravan's `CUIVigridPickerWnd`): title, search, the list, Done.
pub(super) fn picker(p: &mut Parts<Hit>, w: &Window, picker: &Picker) {
    let is_glass = crate::window::glass();
    let win_h = window_height() as i32;
    let view = picker_view(w, picker);
    p.above();
    p.hit([0, TITLE_HEIGHT as i32, lay::W, win_h], Hit::Window, None);
    let box_w = PICKER_W + 2 * PAD_X;
    let list_h = PICKER_LINES as i32 * PICKER_LINE + 4;
    let search_h = if view.search { lay::BUTTON_H + lay::SPACING } else { 0 };
    let types_h = if view.types.is_empty() { 0 } else { TYPE_TAB_H + lay::SPACING };
    let h = PICKER_TITLE_H + lay::PAD_Y + search_h + types_h + list_h + lay::SPACING + lay::BUTTON_H + lay::PAD_Y;
    let (x, y) = ((lay::W - box_w) / 2, (win_h - h) / 2);
    if is_glass {
        p.glass_card([x, y, box_w, h], true);
        p.glass_section([x + 2, y + 2, box_w - 4, PICKER_TITLE_H]);
    } else {
        p.framed([x, y, box_w, h], PANEL, BORDER);
        p.fill(x + 1, y + 1, box_w - 2, PICKER_TITLE_H - 1, NAVY);
    }
    let title = p.fit(&view.title, box_w - 2 * PAD_X - 20);
    p.bold(x + PAD_X, y + (PICKER_TITLE_H - SMALL_H) / 2 + 1, &title, if is_glass { SECTION_TITLE } else { WHITE });
    let close = [x + box_w - 18, y + 4, 12, 12];
    p.centred(close, "x", WHITE, true);
    p.hit(close, Hit::PickerClose, None);
    let mut at = y + PICKER_TITLE_H + lay::PAD_Y;
    if view.search {
        let rect = [x + PAD_X, at, PICKER_W, lay::BUTTON_H];
        search_box(p, rect, &picker.search, w.focus == Some(Focus::Search), "Search", Hit::PickerSearch);
        at += search_h;
    }
    // Text tabs: the chosen one bold in the accent, underlined.
    let mut tab_x = x + PAD_X;
    for (index, name) in view.types.iter().enumerate() {
        let tw = p.bold_width(name) + 16;
        let rect = [tab_x, at, tw, TYPE_TAB_H];
        if index == view.type_index {
            p.centred(rect, name, ACCENT, true);
            p.fill(tab_x + 4, at + TYPE_TAB_H - 2, tw - 8, 2, ACCENT);
        } else {
            p.centred(rect, name, if p.hovered(rect) { TEXT } else { HINT }, true);
            p.hit(rect, Hit::PickerType(index), None);
        }
        tab_x += tw + 4;
    }
    at += types_h;
    list_body(p, w, [x + PAD_X, at, PICKER_W], Scroll::Picker, PICKER_LINES, PICKER_LINE, &view.lines, &view.placeholder, w.session.connected());
    at += list_h + lay::SPACING;
    if let Some((text, warns)) = &view.footer {
        let text = p.fit(text, PICKER_W - 60 - lay::SPACING);
        p.text(x + PAD_X, at + (lay::BUTTON_H - SMALL_H) / 2 + 1, &text, if *warns { DANGER } else { HINT });
    }
    button(p, [x + box_w - PAD_X - 60, at, 60, lay::BUTTON_H], "Done", Some(Hit::PickerClose));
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
