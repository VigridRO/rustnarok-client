//! A deal request and a party invitation in the Glass look: who asks on a card, what for, and Accept at the left of
//! Decline, at the same place in both.

use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, fit_bold, shadowed};
use crate::{Layer, contains, offset, party};

const SIZE: [f32; 2] = [344.0, 206.0];
const CARD: [f32; 4] = [14.0, 46.0, 316.0, 60.0];
const PICTURE: [f32; 2] = [26.0, 54.0];
const WORDS: f32 = 82.0;
const CODE: [f32; 4] = [WORDS, 80.0, 154.0, 19.0];
const FOOTER: f32 = 162.0;
const ACCEPT: [f32; 4] = [132.0, 170.0, 106.0, 26.0];
const DECLINE: [f32; 4] = [246.0, 170.0, 84.0, 26.0];
const GREEN: [u8; 3] = [0x88, 0xE6, 0x9C];

pub enum Ask<'a> {
    /// Who asks for a deal, their character and level.
    Deal {
        name: &'a str,
        character: u32,
        level: u16,
    },
    Party(&'a str),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Accept,
    Decline,
    /// The C-Code: copies it.
    Code,
    Card,
}

/// Its corner: round the middle of the game's own box, kept on screen.
fn corner(screen: [f32; 2]) -> [f32; 2] {
    let [x, y] = offset(party::invitation_at(screen), [140.0 - SIZE[0] * 0.5, 60.0 - SIZE[1] * 0.5]);
    [x.min(screen[0] - SIZE[0]).max(0.0).floor(), y.min(screen[1] - SIZE[1]).max(0.0).floor()]
}

/// What's under the pointer; a deal's card has a C-Code (`code`).
pub fn hit(cursor: [f32; 2], screen: [f32; 2], code: bool) -> Option<Hit> {
    let at = corner(screen);
    let on = |[x, y, w, h]: [f32; 4]| contains(offset(at, [x, y]), [w, h], cursor);
    let [_, close] = glass::tech_title_buttons(SIZE[0]);
    if !on([0.0, 0.0, SIZE[0], SIZE[1]]) {
        None
    } else if on(ACCEPT) {
        Some(Hit::Accept)
    } else if on(DECLINE) || on(close) {
        Some(Hit::Decline)
    } else if code && on(CODE) {
        Some(Hit::Code)
    } else {
        Some(Hit::Card)
    }
}

/// Accept and Decline on screen, by the names the game's own box has.
pub fn button_boxes(screen: [f32; 2]) -> [(&'static str, [f32; 4]); 2] {
    let [left, top] = corner(screen);
    [("ok", ACCEPT), ("cancel", DECLINE)].map(|(name, [x, y, w, h])| (name, [left + x, top + y, w, h]))
}

pub fn draw<'a>(layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, screen: [f32; 2], ask: &Ask, cursor: [f32; 2]) {
    let corner = corner(screen);
    let at = |x: f32, y: f32| offset(corner, [x, y]);
    let deal = matches!(ask, Ask::Deal { .. });
    let title = if deal { "TRADE" } else { "PARTY INVITE" };
    glass.draw_solid(layer, at(0.0, 8.0), [SIZE[0], SIZE[1] - 8.0]);
    glass.tech.draw_closing_frame(layer, glass, corner, SIZE, title, font.ui_bold_width(title), cursor);
    let over = hit(cursor, screen, deal);
    let [x, y, w, h] = CARD;
    glass.tech.row_bar.draw(layer, at(x, y), [w, h]);
    let accent = if deal { &glass.tech.line_gold } else { &glass.tech.line_cyan };
    layer.sprites.push((accent, at(x, y + 2.0), [2.0, h - 4.0]));
    let picture = &glass.deal.tiles[usize::from(!deal)];
    layer.sprites.push((picture, at(PICTURE[0], PICTURE[1]), picture.size));
    let room = x + w - 10.0 - WORDS;
    let (who, asks, hint) = match ask {
        Ask::Deal { name, character, level } => {
            let level = format!("Lv.{level}");
            let pill = font.ui_bold_width(&level) + 14.0;
            let who = fit_bold(font, name, room - pill - 8.0);
            let after = WORDS + font.ui_bold_width(&who) + 8.0;
            shadowed(layer, who, at(WORDS, 57.0), TEXT, true);
            glass.item_card.pill(GREEN).draw(layer, at(after, 55.0), [pill, 18.0]);
            shadowed(layer, level, at(after + 7.0, 57.0), GREEN, true);
            let [cx, cy, cw, ch] = CODE;
            let lit = over == Some(Hit::Code);
            (if lit { &glass.slot_cyan } else { &glass.input }).draw(layer, at(cx, cy), [cw, ch]);
            shadowed(layer, "C-Code:".to_owned(), at(cx + 7.0, cy + 3.0), MUTED, false);
            shadowed(layer, crate::trade::c_code(*character), at(cx + 13.0 + font.width("C-Code:"), cy + 3.0), TEXT, false);
            let copy = &glass.item_card.copy;
            layer.sprites.push((copy, at(cx + cw - 18.0, cy + 3.0), copy.size));
            (*name, " requests a deal.", "Accept to open the trade window.")
        }
        Ask::Party(name) => {
            shadowed(layer, "INVITATION FROM".to_owned(), at(WORDS, 57.0), GOLD_TEXT, false);
            shadowed(layer, fit_bold(font, name, room), at(WORDS, 76.0), TEXT, true);
            (*name, " has sent you an invitation.", "Would you like to join?")
        }
    };
    let who = crate::window::fit(font, who, w - font.width(asks) - 4.0);
    let after = x + font.width(&who);
    shadowed(layer, who, at(x, 117.0), GOLD_TEXT, false);
    shadowed(layer, asks.to_owned(), at(after, 117.0), TEXT, false);
    shadowed(layer, hint.to_owned(), at(x, 136.0), MUTED, false);
    layer.sprites.push((&glass.tech.rule_line, at(10.0, FOOTER), [SIZE[0] - 20.0, 1.0]));
    glass.draw_glow(layer, at(ACCEPT[0], ACCEPT[1]), [ACCEPT[2], ACCEPT[3]]);
    for ([x, y, w, h], label, target) in [(ACCEPT, if deal { "ACCEPT" } else { "JOIN" }, Hit::Accept), (DECLINE, "DECLINE", Hit::Decline)] {
        glass::draw_label_button(layer, glass, font, at(x, y), [w, h], label, target == Hit::Accept, true, over == Some(target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_presses_where_it_draws_its_buttons() {
        for screen in [[1024.0, 768.0], [640.0, 480.0], [1920.0, 1080.0]] {
            let boxes = button_boxes(screen);
            let middle = |[x, y, w, h]: [f32; 4]| [x + w * 0.5, y + h * 0.5];
            assert_eq!(hit(middle(boxes[0].1), screen, true), Some(Hit::Accept));
            assert_eq!(hit(middle(boxes[1].1), screen, true), Some(Hit::Decline));
            assert!(boxes[0].1[0] < boxes[1].1[0], "Accept is the left one");
            assert!(boxes.iter().all(|(_, [x, y, w, h])| *x >= 0.0 && *y >= 0.0 && x + w <= screen[0] && y + h <= screen[1]));
            let at = corner(screen);
            let code = offset(at, [CODE[0] + 5.0, CODE[1] + 5.0]);
            assert_eq!([true, false].map(|deal| hit(code, screen, deal)), [Some(Hit::Code), Some(Hit::Card)]);
            assert_eq!(hit(offset(at, [-2.0, 5.0]), screen, true), None);
        }
    }
}
