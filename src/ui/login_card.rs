//! The login window in the Glass look: one column with the account's kind, the ID, the password, Save ID, and Login over
//! Opening and Sign Up.

use rustnarok_client::text::Font;

use crate::door::{self, Words, middle, on};
use crate::glass::{self, DOOR_SWITCH, DoorIcon, GOLD_TEXT, MUTED, TEXT};
use crate::{Layer, LoginPart, offset};

const SIZE: [f32; 2] = [440.0, 464.0];
const LEFT: f32 = 28.0;
const WIDE: f32 = SIZE[0] - 2.0 * LEFT;
const DROP: [f32; 4] = [LEFT, 68.0, WIDE, 40.0];
const FIELDS: [[f32; 4]; 2] = [[LEFT, 138.0, WIDE, 40.0], [LEFT, 208.0, WIDE, 40.0]];
/// The eye at the password's right end.
const EYE: [f32; 4] = [LEFT + WIDE - 40.0, 208.0, 40.0, 40.0];
/// The switch and its label.
const SAVE: [f32; 4] = [LEFT, 262.0, 130.0, 26.0];
const START: [f32; 4] = [LEFT, 306.0, WIDE, 46.0];
const DIVIDER: f32 = 374.0;
const HALF: f32 = (WIDE - 12.0) * 0.5;
const OPENING: [f32; 4] = [LEFT, 394.0, HALF, 38.0];
const SIGN_UP: [f32; 4] = [LEFT + HALF + 12.0, 394.0, HALF, 38.0];
/// Where a box's text starts, from its left.
const TEXT_LEFT: f32 = 40.0;
const TEXT_SIZE: f32 = 15.0;
const HINT: [u8; 3] = [0x76, 0x8E, 0xAE];
/// Opening and Sign Up lead nowhere yet, so they look switched off.
const OFF: [u8; 3] = [0x8C, 0xA0, 0xBE];

pub struct View<'a> {
    pub fields: &'a [String; 2],
    pub focus: usize,
    /// The password is shown as typed.
    pub reveal: bool,
    pub save: bool,
    pub account: usize,
    pub list_open: bool,
    pub accounts: [&'a str; 2],
    pub save_label: &'a str,
    pub opening: &'a str,
    pub sign_up: &'a str,
}

pub fn corner(screen: [f32; 2]) -> [f32; 2] {
    door::place(screen, SIZE)
}

/// A row of the open list of accounts, under its box.
fn account_row(row: usize) -> [f32; 4] {
    let [x, y, w, h] = DROP;
    [x, y + h + 2.0 + row as f32 * 36.0, w, 36.0]
}

/// The part under a window-local point; the open list covers what's under it.
pub fn part(local: [f32; 2], list_open: bool) -> Option<LoginPart> {
    if let Some(row) = (0..2).find(|&row| list_open && on(account_row(row), local)) {
        return Some(LoginPart::Account(row));
    }
    boxes().into_iter().find(|(place, _)| on(*place, local)).map(|(_, part)| part)
}

fn boxes() -> [([f32; 4], LoginPart); 9] {
    [
        (door::close_box(SIZE[0]), LoginPart::Exit),
        (DROP, LoginPart::Drop),
        (FIELDS[0], LoginPart::Field(0)),
        (EYE, LoginPart::Reveal),
        (FIELDS[1], LoginPart::Field(1)),
        (SAVE, LoginPart::Save),
        (START, LoginPart::Start),
        (OPENING, LoginPart::Opening),
        (SIGN_UP, LoginPart::SignUp),
    ]
}

/// The parts on screen by name, for the test driver.
pub fn targets(screen: [f32; 2]) -> Vec<(&'static str, [f32; 4])> {
    let names = ["close", "account_type", "id", "reveal", "password", "save_id", "login", "opening", "sign_up"];
    let [left, top] = corner(screen);
    names.into_iter().zip(boxes()).map(|(name, ([x, y, w, h], _))| (name, [left + x, top + y, w, h])).collect()
}

/// The end of `text` that fits in `room`.
fn tail<'t>(font: &Font, text: &'t str, room: f32) -> &'t str {
    let mut starts = text.char_indices().map(|(at, _)| at);
    starts.find(|&at| door::wide(font, &text[at..], TEXT_SIZE, false) <= room).map_or("", |at| &text[at..])
}

/// Draws the card, with what's written on it left in `words`; returns the caret's place and height.
pub fn draw<'a>(
    layer: &mut Layer<'a>,
    glass: &'a glass::Assets,
    font: &Font,
    view: &View,
    screen: [f32; 2],
    cursor: [f32; 2],
    words: &mut Words,
) -> Option<([f32; 2], f32)> {
    const TITLE: &str = "VIGRID LOGIN";
    let corner = corner(screen);
    let local = offset(cursor, corner.map(|side| -side));
    let at = |x: f32, y: f32| offset(corner, [x, y]);
    let art = &glass.door;
    door::draw_frame(layer, glass, font, corner, SIZE, TITLE, local);
    words.title(TITLE);

    let [x, y, w, h] = DROP;
    art.field[usize::from(view.list_open)].draw(layer, at(x, y), [w, h]);
    door::icon(layer, glass, DoorIcon::Shield, at(x + 20.0, y + h * 0.5));
    door::icon(layer, glass, DoorIcon::Down, at(x + w - 20.0, y + h * 0.5));
    words.left(view.accounts[view.account.min(1)], [x + TEXT_LEFT, y + h * 0.5], GOLD_TEXT, TEXT_SIZE, false);

    let mut caret = None;
    for (index, value) in view.fields.iter().enumerate() {
        let [x, y, w, h] = FIELDS[index];
        let (label, hint) = [("ACCOUNT ID", "Account ID"), ("PASSWORD", "Password")][index];
        let focused = index == view.focus && !view.list_open;
        words.left(label, [x, y - 13.0], MUTED, 12.0, false);
        if focused {
            glass.draw_glow(layer, at(x, y), [w, h]);
        }
        art.field[usize::from(focused)].draw(layer, at(x, y), [w, h]);
        let picture = match (index, focused) {
            (0, _) => DoorIcon::User,
            (_, false) => DoorIcon::Lock,
            (_, true) => DoorIcon::LockLit,
        };
        door::icon(layer, glass, picture, at(x + 20.0, y + h * 0.5));
        let right = if index == 1 { EYE[2] } else { 12.0 };
        let text = if index == 1 && !view.reveal { "•".repeat(value.len()) } else { value.clone() };
        let shown = tail(font, &text, w - TEXT_LEFT - right - 4.0);
        let (text, color) = if shown.is_empty() { (hint, HINT) } else { (shown, TEXT) };
        // The hint leaves room for the caret.
        let start = x + TEXT_LEFT + if shown.is_empty() { 5.0 } else { 0.0 };
        words.left(text, [start, y + h * 0.5], color, TEXT_SIZE, false);
        if focused {
            caret = Some((at(x + TEXT_LEFT + door::wide(font, shown, TEXT_SIZE, false).round() + 1.0, y + 11.0), h - 22.0));
        }
    }
    door::icon(layer, glass, if view.reveal { DoorIcon::Eye } else { DoorIcon::EyeOff }, offset(corner, middle(EYE)));

    let [x, y, _, h] = SAVE;
    layer.sprites.push((&art.switch[usize::from(view.save)], at(x, y + (h - DOOR_SWITCH[1]) * 0.5), DOOR_SWITCH));
    words.left(view.save_label, [x + DOOR_SWITCH[0] + 10.0, y + h * 0.5], TEXT, 14.0, false);

    door::draw_primary(layer, glass, words, corner, START, "LOGIN", 17.0, if view.list_open { [-1.0; 2] } else { local });
    layer.sprites.push((&glass.tech.rule_line, at(LEFT, DIVIDER), [WIDE, 1.0]));
    for (place, label, picture) in [(OPENING, view.opening, DoorIcon::Play), (SIGN_UP, view.sign_up, DoorIcon::UserPlus)] {
        let [x, y, w, h] = place;
        art.secondary[0].draw(layer, at(x, y), [w, h]);
        let [cx, cy] = middle(place);
        let long = door::wide(font, label, 14.0, false);
        let left = cx - (long + 26.0) * 0.5;
        door::icon(layer, glass, picture, at(left + 9.0, cy));
        words.left(label, [left + 26.0, cy], OFF, 14.0, false);
    }
    caret
}

/// The open list of accounts, over the card and its words.
pub fn draw_list<'a>(layer: &mut Layer<'a>, glass: &'a glass::Assets, view: &View, screen: [f32; 2], cursor: [f32; 2], words: &mut Words) {
    let corner = corner(screen);
    let over = part(offset(cursor, corner.map(|side| -side)), true);
    for (row, name) in view.accounts.iter().enumerate() {
        let [x, y, w, h] = account_row(row);
        let lit = over == Some(LoginPart::Account(row));
        glass.door.secondary[usize::from(lit)].draw(layer, offset(corner, [x, y]), [w, h]);
        words.left(name, [x + TEXT_LEFT, y + h * 0.5], if row == view.account { GOLD_TEXT } else { TEXT }, TEXT_SIZE, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_presses_where_it_draws_its_parts() {
        for screen in [[1024.0, 768.0], [2385.0, 1250.0]] {
            let [left, top] = corner(screen);
            assert!(left >= 0.0 && top >= 0.0 && left + SIZE[0] <= screen[0] && top + SIZE[1] <= screen[1]);
            for ((_, place), (_, want)) in targets(screen).into_iter().zip(boxes()) {
                let point = offset(middle(place), [-left, -top]);
                // The eye is over the password's end, so the password's own middle is still the password.
                assert_eq!(part(point, false), Some(want));
            }
        }
        // The open list is over the ID.
        assert_eq!(part(middle(FIELDS[0]), true), Some(LoginPart::Account(1)));
        assert_eq!(part([4.0, 200.0], false), None);
    }
}
