//! The client's right-click menu: a white box of choices by the pointer, the hovered one in blue, groups split by grey
//! lines.

use rustnarok_client::text::Font;

use crate::glass::{self, DealIcon};
use crate::render::{Gpu, Texture};
use crate::{Layer, contains, offset, screen};

// ponytail: the context menu's look (2px padding, 16px rows, #739CEF hover, #CECECE lines), square corners.
const PADDING: f32 = 2.0;
const ROW: f32 = 16.0;
const LINE: f32 = 5.0;

pub struct Assets {
    white: Texture,
    hover: Texture,
    line: Texture,
}

impl Assets {
    pub fn load(gpu: &Gpu) -> Self {
        Self { white: gpu.solid([255; 4]), hover: gpu.solid([0x73, 0x9C, 0xEF, 0xFF]), line: gpu.solid([0xCE, 0xCE, 0xCE, 0xFF]) }
    }
}

/// A choice, or None for a line between groups.
pub type Entry<T> = Option<(String, T)>;

/// The card's sizes: its width, its top with the name, and its rows.
const CARD_WIDTH: f32 = 224.0;
const CARD_EDGE: f32 = 10.0;
const CARD_TOP: f32 = 40.0;
const CARD_END: f32 = 8.0;
const SWITCH: [f32; 2] = [46.0, 18.0];

/// A row of a player's card in the Glass look. `label` is the choice's name in the game's own menu.
pub enum CardRow<T> {
    Heading(&'static str),
    Pick {
        icon: DealIcon,
        text: &'static str,
        label: String,
        choice: T,
    },
    Switch {
        icon: DealIcon,
        text: &'static str,
        label: String,
        choice: T,
        on: bool,
    },
    /// Their C-Code, in a strip: a click copies it.
    Code {
        code: String,
        label: String,
        choice: T,
    },
    Line,
}

impl<T: Copy> CardRow<T> {
    fn tall(&self) -> f32 {
        match self {
            Self::Heading(_) => 19.0,
            Self::Pick { .. } => 22.0,
            Self::Switch { .. } => 26.0,
            Self::Code { .. } => 28.0,
            Self::Line => 7.0,
        }
    }

    fn choice(&self) -> Option<(&str, T)> {
        match self {
            Self::Pick { label, choice, .. } | Self::Switch { label, choice, .. } | Self::Code { label, choice, .. } => Some((label, *choice)),
            Self::Heading(_) | Self::Line => None,
        }
    }
}

pub struct Menu<T> {
    corner: [f32; 2],
    entries: Vec<Entry<T>>,
    width: f32,
    /// A player's card: their name and its rows, in the entries' place.
    card: Option<(String, Vec<CardRow<T>>)>,
}

impl<T: Copy + PartialEq> Menu<T> {
    /// Opens by the pointer, kept on screen.
    pub fn new(pointer: [f32; 2], entries: Vec<Entry<T>>, font: &Font) -> Self {
        let width = entries.iter().flatten().map(|(text, _)| font.width(text).ceil()).fold(0.0, f32::max) + 2.0 * (PADDING + 1.0);
        let height = Self::rows_height(&entries) + 2.0 * PADDING;
        let corner = [pointer[0].min(screen()[0] - width), pointer[1].min(screen()[1] - height)];
        Self { corner, entries, width, card: None }
    }

    /// A player's card, by the pointer and kept on screen.
    pub fn card(pointer: [f32; 2], name: &str, rows: Vec<CardRow<T>>, font: &Font) -> Self {
        let name = glass::fit_bold(font, name, CARD_WIDTH - CARD_EDGE * 2.0 - 30.0);
        let mut menu = Self { corner: pointer, entries: Vec::new(), width: CARD_WIDTH, card: Some((name, rows)) };
        let [width, height] = menu.size();
        menu.corner = [pointer[0].min(screen()[0] - width).max(0.0).floor(), pointer[1].min(screen()[1] - height).max(0.0).floor()];
        menu
    }

    /// The card's rows, each with its box on screen.
    fn card_rows(&self) -> impl Iterator<Item = ([f32; 4], &CardRow<T>)> {
        let mut top = self.corner[1] + CARD_TOP;
        self.card.iter().flat_map(|(_, rows)| rows).map(move |row| {
            let area = [self.corner[0] + CARD_EDGE, top, self.width - CARD_EDGE * 2.0, row.tall()];
            top += row.tall();
            (area, row)
        })
    }

    /// The choice of the card's switch, under the pointer.
    pub fn switch_at(&self, cursor: [f32; 2]) -> Option<T> {
        self.card_rows().find_map(|([x, y, w, h], row)| match row {
            CardRow::Switch { choice, .. } if contains([x, y], [w, h], cursor) => Some(*choice),
            _ => None,
        })
    }

    /// Turns the card's switch.
    pub fn set_switch(&mut self, to: bool) {
        for row in self.card.iter_mut().flat_map(|(_, rows)| rows) {
            if let CardRow::Switch { on, .. } = row {
                *on = to;
            }
        }
    }

    fn rows_height(entries: &[Entry<T>]) -> f32 {
        entries.iter().map(|entry| if entry.is_some() { ROW } else { LINE }).sum()
    }

    fn size(&self) -> [f32; 2] {
        if let Some((_, rows)) = &self.card {
            return [self.width, CARD_TOP + rows.iter().map(CardRow::tall).sum::<f32>() + CARD_END];
        }
        [self.width, Self::rows_height(&self.entries) + 2.0 * PADDING]
    }

    /// Over the menu: the choice under the pointer, if any.
    pub fn hit(&self, cursor: [f32; 2]) -> Option<Option<T>> {
        if !contains(self.corner, self.size(), cursor) {
            return None;
        }
        if self.card.is_some() {
            let on = self.card_rows().find(|([x, y, w, h], _)| contains([*x, *y], [*w, *h], cursor));
            return Some(on.and_then(|(_, row)| row.choice()).map(|(_, choice)| choice));
        }
        let mut top = self.corner[1] + PADDING;
        for entry in &self.entries {
            let height = if entry.is_some() { ROW } else { LINE };
            if let Some((_, choice)) = entry
                && cursor[1] >= top
                && cursor[1] < top + height
            {
                return Some(Some(*choice));
            }
            top += height;
        }
        Some(None)
    }

    /// Each choice's label and box on screen (for the test driver).
    pub fn entry_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.card.is_some() {
            return self.card_rows().filter_map(|(area, row)| Some((row.choice()?.0.to_owned(), area))).collect();
        }
        let mut top = self.corner[1] + PADDING;
        let mut boxes = Vec::new();
        for entry in &self.entries {
            if let Some((text, _)) = entry {
                boxes.push((text.clone(), [self.corner[0] + PADDING, top, self.width - 2.0 * PADDING, ROW]));
            }
            top += if entry.is_some() { ROW } else { LINE };
        }
        boxes
    }

    /// `draw` inside a 1px grey line, for menus over white (the character select's cards).
    pub fn draw_outlined<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, glass: Option<&'a crate::glass::Assets>, font: &Font, pointer: [f32; 2]) {
        if glass.is_none() {
            let [width, height] = self.size();
            layer.sprites.push((&assets.line, offset(self.corner, [-1.0, -1.0]), [width + 2.0, height + 2.0]));
        }
        self.draw(layer, assets, glass, font, pointer);
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, glass: Option<&'a crate::glass::Assets>, font: &Font, pointer: [f32; 2]) {
        let hovered = self.hit(pointer).flatten();
        if let (Some(glass), Some((name, _))) = (glass, &self.card) {
            return self.draw_card(layer, glass, font, name, hovered);
        }
        let mut top = self.corner[1] + PADDING;
        if let Some(glass) = glass {
            glass.tech.panel.draw(layer, offset(self.corner, [-2.0, -2.0]), [self.size()[0] + 4.0, self.size()[1] + 4.0]);
            for entry in &self.entries {
                match entry {
                    Some((text, choice)) => {
                        let is_hov = hovered == Some(*choice);
                        if is_hov {
                            glass.slot_cyan.draw(layer, [self.corner[0] + PADDING, top], [self.width - 2.0 * PADDING, ROW]);
                        }
                        let col = if is_hov { crate::glass::GOLD_TEXT } else { crate::glass::TEXT };
                        crate::glass::shadowed(
                            layer,
                            text.clone(),
                            offset([self.corner[0], top], [PADDING + 2.0, ((ROW - font.line_height()) / 2.0).floor()]),
                            col,
                            is_hov,
                        );
                        top += ROW;
                    }
                    None => {
                        layer.sprites.push((&glass.tech.rule_line, [self.corner[0] + PADDING, top + 2.0], [self.width - 2.0 * PADDING, 1.0]));
                        top += LINE;
                    }
                }
            }
            return;
        }
        layer.sprites.push((&assets.white, self.corner, self.size()));
        for entry in &self.entries {
            match entry {
                Some((text, choice)) => {
                    if hovered == Some(*choice) {
                        layer.sprites.push((&assets.hover, [self.corner[0] + PADDING, top], [self.width - 2.0 * PADDING, ROW]));
                    }
                    layer.texts.push((text.clone(), offset([self.corner[0], top], [PADDING + 1.0, ((ROW - font.line_height()) / 2.0).floor()]), [0, 0, 0]));
                    top += ROW;
                }
                None => {
                    layer.sprites.push((&assets.line, [self.corner[0] + PADDING, top + 2.0], [self.width - 2.0 * PADDING, 1.0]));
                    top += LINE;
                }
            }
        }
    }

    fn draw_card<'a>(&self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, name: &str, hovered: Option<T>) {
        use glass::{GOLD_TEXT, MUTED, TEXT, shadowed};
        const WARM: [u8; 3] = [0xFF, 0xBE, 0xA8];
        const CODE: [u8; 3] = [0x82, 0xD4, 0xFA];
        glass.draw_solid(layer, self.corner, self.size());
        glass.tech.panel.draw(layer, self.corner, self.size());
        glass.tech.node_gold.draw(layer, offset(self.corner, [CARD_EDGE, 9.0]), [24.0, 24.0]);
        if let Some(crest) = &glass.crest {
            layer.sprites.push((crest, offset(self.corner, [CARD_EDGE + 4.0, 13.0]), crest.size));
        }
        shadowed(layer, name.to_owned(), offset(self.corner, [CARD_EDGE + 32.0, 14.0]), TEXT, true);
        layer.sprites.push((&glass.tech.line_gold, offset(self.corner, [CARD_EDGE, 37.0]), [self.width - CARD_EDGE * 2.0, 1.0]));
        for ([x, y, w, h], row) in self.card_rows() {
            let over = row.choice().is_some_and(|(_, choice)| hovered == Some(choice));
            let words = y + ((h - font.line_height()) * 0.5).floor();
            match row {
                CardRow::Heading(text) => {
                    shadowed(layer, (*text).to_owned(), [x + 2.0, words + 1.0], GOLD_TEXT, false);
                    let dot = &glass.tech.bullet_diamond;
                    layer.sprites.push((dot, [x + 8.0 + font.width(text), y + ((h - 6.0) * 0.5).floor() + 1.0], [6.0, 6.0]));
                }
                CardRow::Pick { icon, text, .. } | CardRow::Switch { icon, text, .. } => {
                    if over {
                        glass.slot_cyan.draw(layer, [x, y], [w, h]);
                    }
                    let icon_image = glass.deal.icon(*icon);
                    layer.sprites.push((icon_image, [x + 6.0, y + ((h - 16.0) * 0.5).floor()], icon_image.size));
                    let color = match icon {
                        DealIcon::Antagonist | DealIcon::Kick => WARM,
                        _ => TEXT,
                    };
                    shadowed(layer, (*text).to_owned(), [x + 30.0, words], color, false);
                    if let CardRow::Switch { on, .. } = row {
                        let switch = &glass.log.switch[usize::from(*on)];
                        let place = [x + w - SWITCH[0] - 4.0, y + ((h - SWITCH[1]) * 0.5).floor()];
                        layer.sprites.push((switch, place, SWITCH));
                        let (word, left) = if *on { ("ON", 8.0) } else { ("OFF", 20.0) };
                        shadowed(layer, word.to_owned(), [place[0] + left, words], if *on { TEXT } else { MUTED }, false);
                    } else if over {
                        let dot = &glass.tech.dot_cyan;
                        layer.sprites.push((dot, [x + w - dot.size[0] - 6.0, y + ((h - dot.size[1]) * 0.5).floor()], dot.size));
                    }
                }
                CardRow::Code { code, .. } => {
                    layer.sprites.push((&glass.tech.line_gold, [x, y + 1.0], [w, 1.0]));
                    (if over { &glass.slot_cyan } else { &glass.input }).draw(layer, [x, y + 6.0], [w, h - 6.0]);
                    shadowed(layer, "C-Code".to_owned(), [x + 8.0, words + 3.0], MUTED, false);
                    shadowed(layer, code.clone(), [x + 16.0 + font.width("C-Code"), words + 3.0], CODE, false);
                    let copy = &glass.item_card.copy;
                    layer.sprites.push((copy, [x + w - copy.size[0] - 8.0, y + 11.0], copy.size));
                }
                CardRow::Line => layer.sprites.push((&glass.tech.rule_line, [x, y + 3.0], [w, 1.0])),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_choice_under_the_pointer() {
        let font = Font::load();
        let menu = Menu::new([100.0, 100.0], vec![Some(("Trade".into(), 1)), None, Some(("Party".into(), 2))], &font);
        assert_eq!(menu.hit([105.0, 105.0]), Some(Some(1)));
        assert_eq!(menu.hit([105.0, 100.0 + PADDING + ROW + 2.0]), Some(None));
        assert_eq!(menu.hit([105.0, 100.0 + PADDING + ROW + LINE + 3.0]), Some(Some(2)));
        assert_eq!(menu.hit([10.0, 10.0]), None);
        let [x, y, w, h] = menu.entry_boxes()[1].1;
        assert_eq!(menu.hit([x + w / 2.0, y + h / 2.0]), Some(Some(2)));
    }

    #[test]
    fn a_players_card_takes_presses_where_it_draws_its_rows() {
        let font = Font::load();
        let pick = |label: &str, choice| CardRow::Pick { icon: DealIcon::Deal, text: "Request Deal", label: label.into(), choice };
        let switch = CardRow::Switch { icon: DealIcon::Block, text: "Block Chat", label: "block".into(), choice: 3, on: false };
        let rows = vec![CardRow::Heading("PLAYER"), pick("a", 1), pick("b", 2), CardRow::Line, switch];
        let mut menu = Menu::card([100.0, 100.0], "Someone", rows, &font);
        let boxes = menu.entry_boxes();
        assert_eq!(boxes.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(), ["a", "b", "block"]);
        for ((_, [x, y, w, h]), choice) in boxes.iter().zip(1..) {
            let middle = [x + w / 2.0, y + h / 2.0];
            assert_eq!(menu.hit(middle), Some(Some(choice)));
            assert_eq!(menu.switch_at(middle), (choice == 3).then_some(3), "only the switch keeps the card up");
        }
        assert_eq!(menu.hit([110.0, 105.0]), Some(None), "the name");
        assert_eq!(menu.hit([10.0, 10.0]), None);
        menu.set_switch(true);
        assert!(menu.card.iter().flat_map(|(_, rows)| rows).any(|row| matches!(row, CardRow::Switch { on: true, .. })));
        // By the screen's far corner it moves back in whole.
        let corner = Menu::card(screen(), "Someone", vec![pick("a", 1)], &font);
        let [x, y, w, h] = corner.entry_boxes()[0].1;
        assert!(x + w <= screen()[0] && y + h <= screen()[1]);
    }
}
