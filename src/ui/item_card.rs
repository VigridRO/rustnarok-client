//! The body of the Glass item window: the client's own text about an item, sorted into its description, what it does,
//! its details and its warnings, and laid out in boxes. `iteminfo` draws the window round it.

use std::collections::HashMap;

use image::{Rgba, RgbaImage};
use rustnarok_client::grf::Grf;
use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, MUTED, TEXT};
use crate::iteminfo::{GlassCategory, LinkedLine, highlight_stat_bonuses, is_metadata_line, is_separator_line, push_piece, wrap_linked_line};
use crate::links::{LinkedLines, Target};
use crate::{Layer, offset};

pub(crate) const WIDTH: f32 = 408.0;
pub(crate) const BLUE: [u8; 3] = [0x82, 0xD4, 0xFA];
pub(crate) const RED: [u8; 3] = [0xFF, 0x8E, 0x86];
pub(crate) const GOOD: [u8; 3] = [0x7C, 0xEC, 0x9A];
const BAD: [u8; 3] = [0xFF, 0xA4, 0x5C];
/// The script's blue for the names of an item's facts, and its red for warnings.
const KEY: [u8; 3] = [0x00, 0x00, 0xCC];
const WARNING: [u8; 3] = [0xFF, 0x00, 0x00];

const LINE: f32 = 17.0;
const HEADING: f32 = 22.0;
const GAP: f32 = 9.0;
/// A box's text: how far in, and the space over and under it.
const IN: f32 = 14.0;
const PAD: f32 = 8.0;

/// What can't be done with an item: dropped, traded, stored, put in the cart, sold to an NPC, mailed, auctioned, put in
/// the guild's storage.
pub(crate) type Rules = [bool; 8];
pub(crate) type Moves = HashMap<u32, Rules>;
const RULES: [&str; 8] = ["Drop", "Trade", "Storage", "Cart", "Sell to NPC", "Mail", "Auction", "Guild storage"];

/// The client's table of what can't be done with items; empty when the data has none.
pub(crate) fn load_moves(grf: &Grf) -> Moves {
    grf.read("data\\itemmoveinfov5.txt").map(|bytes| parse_moves(&bytes)).unwrap_or_default()
}

/// A line an item: its ID and eight 0 or 1, then a comment.
fn parse_moves(bytes: &[u8]) -> Moves {
    let line = |line: &str| {
        let mut words = line.split_whitespace();
        let item = words.next()?.parse().ok()?;
        let mut rules = Rules::default();
        for rule in &mut rules {
            *rule = words.next()?.parse::<u8>().ok()? != 0;
        }
        Some((item, rules))
    };
    String::from_utf8_lossy(bytes).lines().filter_map(line).collect()
}

/// `picture` for a dark box, where a pale shadow would shine.
pub(crate) fn picture_on_dark(image: RgbaImage) -> RgbaImage {
    let mut image = picture(image);
    darken_shadow(&mut image);
    image
}

/// Some pictures throw a pale grey shadow on their white paper that runs out of the picture, so nothing takes it off with
/// the paper. On a dark box it turns to a shadow again: the even, light, colourless patch at the picture's edge.
fn darken_shadow(image: &mut RgbaImage) {
    const LIGHT: u8 = 120;
    const EVEN: u8 = 10;
    let (w, h) = image.dimensions();
    let solid = image.pixels().filter(|pixel| pixel[3] > 0).count();
    let pale = |pixel: &Rgba<u8>| {
        let (least, most) = (pixel.0[..3].iter().min(), pixel.0[..3].iter().max());
        pixel[3] > 0 && least.zip(most).is_some_and(|(&least, &most)| least >= LIGHT && most - least <= 28)
    };
    let mut patch: Vec<(u32, u32)> =
        (0..h).map(|y| (w - 1, y)).chain((0..w).map(|x| (x, h - 1))).chain((0..h).map(|y| (0, y))).filter(|&(x, y)| pale(image.get_pixel(x, y))).collect();
    let mut seen: std::collections::HashSet<(u32, u32)> = patch.iter().copied().collect();
    let mut next = 0;
    while let Some(&(x, y)) = patch.get(next) {
        next += 1;
        let here = *image.get_pixel(x, y);
        for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if x < w && y < h && !seen.contains(&(x, y)) {
                let there = image.get_pixel(x, y);
                if pale(there) && (0..3).all(|channel| here[channel].abs_diff(there[channel]) <= EVEN) {
                    seen.insert((x, y));
                    patch.push((x, y));
                }
            }
        }
    }
    // More than a corner of it is the drawing itself.
    if patch.len() * 4 <= solid {
        for (x, y) in patch {
            let alpha = image.get_pixel(x, y)[3];
            image.put_pixel(x, y, Rgba([0x04, 0x07, 0x10, (u16::from(alpha) * 2 / 5) as u8]));
        }
    }
}

/// An item's picture as the window shows it: off its paper (`cut_out`), and without the shadow on the floor under it,
/// which is a faint patch that touches nothing solid.
pub(crate) fn picture(image: RgbaImage) -> RgbaImage {
    const SOLID: u8 = 200;
    let mut image = crate::render::cut_out(image);
    let (w, h) = image.dimensions();
    if !image.pixels().any(|pixel| pixel.0[3] >= SOLID) {
        return image;
    }
    let mut seen = vec![false; (w * h) as usize];
    for start in 0..w * h {
        let mut patch = vec![(start % w, start / w)];
        if seen[start as usize] || image.get_pixel(patch[0].0, patch[0].1).0[3] == 0 {
            continue;
        }
        seen[start as usize] = true;
        let mut next = 0;
        while let Some(&(x, y)) = patch.get(next) {
            next += 1;
            for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if x < w && y < h && !seen[(y * w + x) as usize] && image.get_pixel(x, y).0[3] > 0 {
                    seen[(y * w + x) as usize] = true;
                    patch.push((x, y));
                }
            }
        }
        if patch.iter().all(|&(x, y)| image.get_pixel(x, y).0[3] < SOLID) {
            patch.iter().for_each(|&(x, y)| image.get_pixel_mut(x, y).0[3] = 0);
        }
    }
    image
}

pub(crate) fn weight_words(weight: &str) -> String {
    format!("Weight: {weight}")
}

fn words(line: &LinkedLine) -> String {
    line.iter().map(|(_, text, _)| text.as_str()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    Effect,
    Plain,
    Warning,
}

#[derive(Debug, PartialEq)]
enum Part {
    /// A gold heading with a line after it.
    Heading(f32, &'static str),
    /// A box: its top, height and look.
    Box(f32, f32, Look),
    /// A box's own heading, with its icon.
    Title(f32, &'static str, Look),
    Bullet(f32),
    /// The line between two columns: where across, its top and its height.
    Split(f32, f32, f32),
    /// A fact too long for a column starts here.
    Wide(f32),
    Text([f32; 2], LinkedLine),
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Card {
    /// The words in pills under the name, with their colours.
    pub tags: Vec<(String, [u8; 3])>,
    pub weight: Option<String>,
    /// Where it's worn, as its text says it.
    pub position: Option<String>,
    /// A rental's time left.
    pub time: Option<String>,
    pub costume: bool,
    pub height: f32,
    parts: Vec<Part>,
}

/// An item's text, sorted.
#[derive(Debug, Default)]
struct Sorted {
    about: Vec<LinkedLine>,
    /// Each with whether it takes a bullet.
    effects: Vec<(bool, LinkedLine)>,
    facts: Vec<LinkedLine>,
    warnings: Vec<LinkedLine>,
    weight: Option<String>,
    position: Option<String>,
    /// The facts have more than its type and weight, which the header can say.
    plain: bool,
}

/// The name before a fact's colon, and what comes after it.
fn fact(line: &LinkedLine) -> Option<(String, String)> {
    let named = line.iter().find(|(_, text, _)| !text.trim().is_empty()).is_some_and(|(color, ..)| *color == KEY);
    let text = words(line);
    let (key, value) = text.split_once(':')?;
    (named || is_metadata_line(line)).then(|| (key.trim().to_lowercase(), value.trim().to_owned()))
}

/// A line wholly in the warnings' red, and not the heading of what follows ("Set Bonus:").
fn is_warning(line: &LinkedLine) -> bool {
    line.iter().all(|(color, text, _)| *color == WARNING || text.trim().is_empty()) && !words(line).trim_end().ends_with(':')
}

/// Whether a line tells what an item does: it has a bonus (+10, -5) or a share (5%).
fn tells_bonus(line: &LinkedLine) -> bool {
    let text = words(line);
    let bytes = text.as_bytes();
    bytes.windows(2).any(|two| (matches!(two[0], b'+' | b'-') && two[1].is_ascii_digit()) || (two[0].is_ascii_digit() && two[1] == b'%'))
}

fn sort(lines: &[LinkedLine]) -> Sorted {
    let mut sorted = Sorted::default();
    let divided = lines.iter().any(|line| is_separator_line(line));
    let (mut section, mut effect, mut wants_value) = (0, false, false);
    for line in lines {
        if is_separator_line(line) {
            section += 1;
            (effect, wants_value) = (section > 0, false);
            continue;
        }
        let text = words(line);
        // Some lines hold only a "_" to keep a space.
        if matches!(text.trim(), "" | "_") {
            continue;
        }
        if is_warning(line) {
            if !sorted.warnings.contains(line) {
                sorted.warnings.push(line.clone());
            }
            continue;
        }
        if let Some((key, value)) = fact(line) {
            wants_value = false;
            match key.as_str() {
                "weight" if sorted.weight.is_some() => {}
                "effect" | "heal" | "cure" => {
                    effect = true;
                    if !value.is_empty() {
                        sorted.effects.push((true, line.clone()));
                    }
                }
                _ => {
                    match key.as_str() {
                        "weight" => sorted.weight = Some(value.clone()),
                        "position" => sorted.position = Some(value.clone()),
                        _ => {}
                    }
                    wants_value = value.is_empty() || key.starts_with("requirement");
                    sorted.plain |= !matches!(key.as_str(), "weight" | "type");
                    sorted.facts.push(line.clone());
                }
            }
            continue;
        }
        // A fact's value on the next lines ("Requirement:", then a level, then the jobs), up to a heading.
        wants_value &= !text.trim_end().ends_with(':');
        if wants_value && let Some(last) = sorted.facts.last_mut() {
            push_piece(last, [0; 3], if words(last).trim_end().ends_with(':') { " " } else { ", " }, &None);
            for (color, text, link) in line {
                push_piece(last, *color, text, link);
            }
            continue;
        }
        effect |= tells_bonus(line) && (section > 0 || divided || !sorted.about.is_empty() || sorted.weight.is_none());
        if effect {
            let heading = text.trim_end().ends_with(':');
            sorted.effects.push((!heading, line.clone()));
        } else {
            sorted.about.push(line.clone());
        }
    }
    sorted
}

/// The colours a line is drawn in: bonuses gold and losses orange, what's in brackets grey, "won't be destroyed" green;
/// the script's own colours made light.
fn paint(line: &LinkedLine) -> LinkedLine {
    let bracketed = words(line).matches('(').count() == words(line).matches(')').count();
    let mut depth = 0;
    let mut out = LinkedLine::new();
    for (color, text, link) in highlight_stat_bonuses(line.clone()) {
        if link.is_some() {
            push_piece(&mut out, BLUE, &text, &link);
        } else if color == KEY {
            push_piece(&mut out, MUTED, &text, &link);
        } else if color != [0; 3] {
            let loss = text.starts_with('-') && !line.iter().any(|(own, ..)| *own == color);
            push_piece(&mut out, if loss { BAD } else { glass::adapt_text_color(color) }, &text, &link);
        } else {
            for piece in text.split_inclusive(['(', ')']) {
                let (inside, end) = match piece.chars().next_back() {
                    Some(end @ ('(' | ')')) if bracketed => (&piece[..piece.len() - 1], Some(end)),
                    _ => (piece, None),
                };
                let color = if depth > 0 { MUTED } else { TEXT };
                let safe = ["won't be destroyed", "will not be destroyed"].iter().find_map(|safe| Some((inside.find(safe)?, safe.len())));
                if let Some((at, length)) = safe {
                    push_piece(&mut out, color, &inside[..at], &None);
                    push_piece(&mut out, GOOD, &inside[at..at + length], &None);
                    push_piece(&mut out, color, &inside[at + length..], &None);
                } else {
                    push_piece(&mut out, color, inside, &None);
                }
                match end {
                    Some('(') => {
                        depth += 1;
                        push_piece(&mut out, MUTED, "(", &None);
                    }
                    Some(_) => {
                        push_piece(&mut out, if depth > 0 { MUTED } else { TEXT }, ")", &None);
                        depth = (depth - 1).max(0);
                    }
                    None => {}
                }
            }
        }
    }
    out
}

/// How many a box holds, from its name ("HD Bradium Box(10)").
fn held(name: &str) -> Option<u32> {
    let (_, count) = name.trim_end().strip_suffix(')')?.rsplit_once('(')?;
    count.trim().parse().ok().filter(|&count| count > 1)
}

/// Lays parts out under each other.
struct Page<'a, M: Fn(&str) -> f32> {
    parts: Vec<Part>,
    y: f32,
    measure: &'a M,
    /// The space over a text in its line.
    over: f32,
}

impl<M: Fn(&str) -> f32> Page<'_, M> {
    fn text(&mut self, left: f32, line: &LinkedLine) {
        for line in wrap_linked_line(line, WIDTH - left - IN, self.measure) {
            self.parts.push(Part::Text([left, self.y + self.over], line));
            self.y += LINE;
        }
    }

    /// A box round what `fill` lays out.
    fn boxed(&mut self, look: Look, title: Option<&'static str>, fill: impl FnOnce(&mut Self)) {
        let (at, top) = (self.parts.len(), self.y);
        self.parts.push(Part::Box(top, 0.0, look));
        self.y += PAD;
        if let Some(title) = title {
            self.parts.push(Part::Title(self.y + self.over, title, look));
            self.y += LINE + 4.0;
        }
        fill(self);
        self.y += PAD;
        self.parts[at] = Part::Box(top, self.y - top, look);
        self.y += GAP;
    }

    /// Short texts two abreast; one too wide for its half has its own line.
    fn pairs(&mut self, lines: &[LinkedLine]) {
        let half = ((WIDTH - IN * 2.0) * 0.5).floor();
        let from = self.y;
        let mut split = false;
        let mut right = false;
        for line in lines {
            let narrow = line.iter().map(|(_, text, _)| (self.measure)(text)).sum::<f32>() <= half - 22.0;
            if right && !narrow {
                self.y += LINE;
                right = false;
            }
            if narrow {
                let (left, y) = (IN + if right { half + 10.0 } else { 0.0 }, self.y + self.over);
                let (name, value) = line.split_at(1);
                self.parts.push(Part::Text([left, y], vec![(name[0].0, name[0].1.trim_end().trim_end_matches(':').to_owned(), None)]));
                let mut value = value.to_vec();
                if let Some(first) = value.first_mut() {
                    first.1 = first.1.trim_start().to_owned();
                }
                let width = value.iter().map(|(_, text, _)| (self.measure)(text)).sum::<f32>();
                self.parts.push(Part::Text([left + half - 10.0 - width.ceil(), y], value));
                split |= right;
                self.y += if right { LINE } else { 0.0 };
                right = !right;
            } else {
                self.parts.push(Part::Wide(self.y));
                self.text(IN, line);
            }
        }
        self.y += if right { LINE } else { 0.0 };
        // A line between the columns, when nothing goes across them.
        if split && self.parts.iter().rev().take_while(|part| !matches!(part, Part::Box(..))).all(|part| !matches!(part, Part::Wide(_))) {
            self.parts.push(Part::Split(IN + half, from, self.y - from));
        }
    }
}

impl Card {
    /// From the description's lines, a rental's time left first if `timed`; `rules` when the restrictions are open.
    pub(crate) fn of(
        lines: &LinkedLines,
        timed: bool,
        name: &str,
        category: GlassCategory,
        rules: Option<Rules>,
        measure: &impl Fn(&str) -> f32,
        line_height: f32,
    ) -> Self {
        let (time, lines) = match lines.split_first() {
            Some((first, rest)) if timed => (Some(words(first)), rest),
            _ => (None, &lines[..]),
        };
        let typed = !category.subtitle.starts_with("UNIDENTIFIED");
        let sorted = sort(lines);
        let listed = sorted.plain || (!typed && !sorted.facts.is_empty());

        // A box often has no type of its own.
        let boxed = matches!(category.subtitle.as_str(), "ITEM" | "CONSUMABLE") && name.split(|letter: char| !letter.is_alphabetic()).any(|word| word == "Box");
        let mut tag = if boxed { "BOX".to_owned() } else { category.subtitle };
        if let Some(count) = held(name) {
            tag += &format!(" • x{count}");
        }
        // A costume's slot, a grade and "broken" have pills of their own; so has the position the text gives a costume.
        let mut parts = tag.split(" • ");
        let mut tags = vec![(parts.next().unwrap_or_default().to_owned(), if boxed { BLUE } else { category.badge_color })];
        for word in parts {
            if word.starts_with('x') {
                tags[0].0 += &format!(" • {word}");
            } else {
                tags.push((word.to_owned(), if word == "BROKEN" { RED } else { BLUE }));
            }
        }
        if let Some(position) = sorted.position.as_ref().filter(|_| category.is_costume && tags.len() == 1) {
            tags.push((position.to_uppercase(), BLUE));
        }
        let kept = sorted.warnings.iter().map(|line| words(line).to_lowercase()).any(|line| line.contains("not refundable") && !line.contains("open"));
        if kept {
            tags.push(("NON-REFUNDABLE".to_owned(), RED));
        }

        let mut page = Page { parts: Vec::new(), y: 0.0, measure, over: ((LINE - line_height) * 0.5).floor() };
        if let Some(rules) = rules {
            page.boxed(Look::Plain, Some("MOVE RESTRICTIONS"), |page| {
                let line = |(name, no): (&str, bool)| -> LinkedLine {
                    let (word, color) = if no { ("No", RED) } else { ("Yes", GOOD) };
                    vec![(MUTED, format!("{name}:"), None), (color, word.to_owned(), None)]
                };
                page.pairs(&RULES.into_iter().zip(rules).map(line).collect::<Vec<_>>());
            });
        }
        if !sorted.about.is_empty() {
            page.parts.push(Part::Heading(page.y + page.over, "DESCRIPTION"));
            page.y += HEADING;
            for line in &sorted.about {
                page.text(2.0, &paint(line));
            }
            page.y += GAP;
        }
        if !sorted.effects.is_empty() {
            page.boxed(Look::Effect, Some("EFFECT"), |page| {
                let bullets = sorted.effects.len() > 1;
                for (bullet, line) in &sorted.effects {
                    if bullets && *bullet {
                        page.parts.push(Part::Bullet(page.y));
                    }
                    page.text(if bullets { IN + 12.0 } else { IN }, &paint(line));
                }
            });
        }
        if listed {
            page.boxed(Look::Plain, None, |page| page.pairs(&sorted.facts.iter().map(paint_fact).collect::<Vec<_>>()));
        }
        if !sorted.warnings.is_empty() {
            page.boxed(Look::Warning, None, |page| {
                for line in &sorted.warnings {
                    let line = line.iter().map(|(_, text, link)| (RED, text.clone(), link.clone())).collect();
                    page.text(IN + 22.0, &line);
                }
            });
        }
        let height = (page.y - GAP).max(0.0);
        let weight = sorted.weight.filter(|_| !listed);
        Self { tags, weight, position: sorted.position, time, costume: category.is_costume, height, parts: page.parts }
    }

    /// Draws what of it is in `view`, from `corner`; returns the places of its links.
    pub(crate) fn draw<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        glass: &'a glass::Assets,
        corner: [f32; 2],
        view: [f32; 4],
        font: &Font,
    ) -> Vec<([f32; 4], Target)> {
        let art = &glass.item_card;
        let (top, bottom) = (view[1] - corner[1], view[1] + view[3] - corner[1]);
        let at = |x: f32, y: f32| offset(corner, [x, y]);
        let middle = |height: f32| ((font.line_height() - height) * 0.5).floor();
        let mut boxes = Vec::new();
        for part in &self.parts {
            let (y, height) = match part {
                Part::Box(y, height, _) | Part::Split(_, y, height) => (*y, *height),
                Part::Heading(y, _) | Part::Title(y, ..) | Part::Bullet(y) | Part::Wide(y) | Part::Text([_, y], _) => (*y, LINE),
            };
            if y + height < top || y > bottom {
                continue;
            }
            match part {
                Part::Heading(y, words) => {
                    let bullet = &glass.tech.bullet_diamond;
                    layer.sprites.push((bullet, at(2.0, y + middle(bullet.size[1])), bullet.size));
                    glass::shadowed(layer, (*words).to_owned(), at(14.0, *y), GOLD_TEXT, true);
                    let from = 14.0 + font.ui_bold_width(words).ceil() + 8.0;
                    layer.sprites.push((&glass.tech.rule_line, at(from, y + (font.line_height() * 0.5).floor()), [WIDTH - from, 1.0]));
                }
                Part::Box(y, height, look) => {
                    let skin = match look {
                        Look::Effect => &art.effect,
                        Look::Plain => &glass.slot,
                        Look::Warning => &art.warning,
                    };
                    skin.draw(layer, at(0.0, *y), [WIDTH, *height]);
                    if *look == Look::Effect {
                        layer.sprites.push((&glass.tech.line_cyan, at(0.0, y + 3.0), [3.0, height - 6.0]));
                    } else if *look == Look::Warning {
                        layer.sprites.push((&art.alert, at(IN - 3.0, y + ((height - art.alert.size[1]) * 0.5).floor()), art.alert.size));
                    }
                }
                Part::Title(y, words, look) => {
                    let (icon, color) = if *look == Look::Effect { (&art.anvil, BLUE) } else { (&glass.tech.icon_guild, GOLD_TEXT) };
                    layer.sprites.push((icon, at(IN - 2.0, y + middle(12.0)), [12.0; 2]));
                    glass::shadowed(layer, (*words).to_owned(), at(IN + 16.0, *y), color, true);
                }
                Part::Bullet(y) => {
                    let bullet = &glass.tech.bullet_diamond;
                    layer.sprites.push((bullet, at(IN, y + ((LINE - bullet.size[1]) * 0.5).floor()), bullet.size));
                }
                Part::Split(x, y, height) => layer.sprites.push((&glass.tech.line_slate, at(*x, *y), [1.0, *height])),
                Part::Wide(_) => {}
                Part::Text([x, y], line) => {
                    let mut x = *x;
                    for (color, text, link) in line {
                        let width = font.width(text);
                        glass::shadowed(layer, text.clone(), at(x, *y), *color, false);
                        if let Some(link) = link {
                            let under = y + font.line_height() - 1.0;
                            layer.sprites.push((&glass.tech.line_cyan, at(x, under), [width, 1.0]));
                            // Only what shows of it can be clicked.
                            let (from, to) = (y.max(top), (y + font.line_height()).min(bottom));
                            if to > from {
                                let [left, up] = at(x, from);
                                boxes.push(([left, up, width, to - from], link.clone()));
                            }
                        }
                        x += width;
                    }
                }
            }
        }
        boxes
    }
}

/// A fact: its name grey, its value white or in its own colour.
fn paint_fact(line: &LinkedLine) -> LinkedLine {
    let mut named = false;
    let mut out = LinkedLine::new();
    for (color, text, link) in line {
        let (key, value) = match text.split_once(':') {
            Some((key, _)) if !named => text.split_at(key.len() + 1),
            _ if !named => (text.as_str(), ""),
            _ => ("", text.as_str()),
        };
        named |= key.ends_with(':');
        push_piece(&mut out, MUTED, key, &None);
        // The game's data writes some values in a grey as dark as its paper is light.
        let plain = color.iter().all(|&part| part == color[0]) && color[0] < 0x90 || *color == KEY;
        let ink = if link.is_some() {
            BLUE
        } else if plain {
            TEXT
        } else {
            glass::adapt_text_color(*color)
        };
        push_piece(&mut out, ink, value, link);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links;

    fn lines(text: &[&str]) -> LinkedLines {
        let mut color = [0; 3];
        text.iter().flat_map(|line| crate::iteminfo::cut(&links::mark(line, &|_| String::new()), usize::MAX, &mut color)).collect()
    }

    fn measure(text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }

    fn category(subtitle: &str) -> GlassCategory {
        GlassCategory { subtitle: subtitle.into(), badge_color: BLUE, section_title: "", is_equipment: false, is_costume: false }
    }

    fn card(text: &[&str], name: &str) -> Card {
        Card::of(&lines(text), false, name, category("CONSUMABLE"), None, &measure, 15.0)
    }

    const BOX: [&str; 7] = [
        "A box which contains 10 high density stones.",
        "It has been studied for a long time.",
        "When it fails over +10, it won't be destroyed. (When the upgrade fails, Refine Level gets -1)",
        "^0000CCWeight:^000000 1",
        "^FF0000This item is not refundable.^000000",
        "_______________________",
        "^0000CCWeight:^000000 1",
    ];

    #[test]
    fn sorts_a_box() {
        let sorted = sort(&lines(&BOX));
        assert_eq!((sorted.about.len(), sorted.effects.len(), sorted.facts.len(), sorted.warnings.len(), sorted.plain), (2, 1, 1, 1, false));
        let card = card(&BOX, "Stone Box(10)");
        assert_eq!(card.tags, [("BOX • x10".to_owned(), BLUE), ("NON-REFUNDABLE".to_owned(), RED)]);
        assert_eq!(card.weight.as_deref(), Some("1"));
        assert!(card.height > 0.0);
    }

    #[test]
    fn sorts_equipment_and_cards() {
        let knife = [
            "A simple knife.",
            "_______________________",
            "Increases Damage by 5%.",
            "^FF0000Set Bonus:^000000",
            "ATK +5",
            "_______________________",
            "^0000CCType:^000000 Dagger",
            "^0000CCAttack:^000000 17",
            "^0000CCRequirement:^000000",
            "Base Level 3",
            "Swordsman and Thief",
        ];
        let sorted = sort(&lines(&knife));
        assert_eq!(sorted.about.len(), 1);
        assert_eq!(sorted.effects.iter().map(|(bullet, _)| *bullet).collect::<Vec<_>>(), [true, false, true]);
        assert_eq!(sorted.facts.iter().map(words).collect::<Vec<_>>(), ["Type: Dagger", "Attack: 17", "Requirement: Base Level 3, Swordsman and Thief"]);
        assert!(sorted.warnings.is_empty());
        let split = |text: &[&str], subtitle: &str, is_costume: bool| {
            let card = Card::of(&lines(text), false, "", GlassCategory { is_costume, ..category(subtitle) }, None, &measure, 15.0);
            (card.tags.into_iter().map(|(words, _)| words).collect::<Vec<_>>(), card.weight, card.position)
        };
        assert_eq!(split(&knife, "DAGGER • GRADE A", false).0, ["DAGGER", "GRADE A"]);
        // With more facts the weight is among them, not in a chip.
        let hat = ["^0000CCPosition:^000000 Middle", "^0000CCWeight:^000000 0"];
        assert_eq!(split(&hat, "COSTUME", true), (vec!["COSTUME".to_owned(), "MIDDLE".to_owned()], None, Some("Middle".to_owned())));

        // A card starts with its bonuses.
        let sorted = sort(&lines(&["LUK +2", "Perfect Dodge +1", "_______________________", "^0000CCType:^000000 Card"]));
        assert_eq!((sorted.about.len(), sorted.effects.len()), (0, 2));
    }

    #[test]
    fn paints_what_matters() {
        let line = paint(&lines(&BOX[2..3])[0]);
        let color = |part: &str| line.iter().find(|(_, text, _)| text.contains(part)).map(|(color, ..)| *color);
        assert_eq!(color("+10"), Some([0xF6, 0xC6, 0x62]));
        assert_eq!(color("won't be destroyed"), Some(GOOD));
        assert_eq!(color("Refine Level"), Some(MUTED));
        assert_eq!(color("-1"), Some(BAD));
        assert_eq!(words(&line), BOX[2]);
    }

    #[test]
    fn only_a_plain_refusal_is_a_tag() {
        assert_eq!(card(&["^FF0000This item not refundable once it is open."], "Potion").tags.len(), 1);
        assert_eq!((held("Box(10)"), held("Box (5 kinds)"), held("Box(1)"), held("Box")), (Some(10), None, None, None));
    }

    #[test]
    fn a_picture_loses_the_shadow_under_it() {
        // White paper, a dark thing, and apart from it a faint pink patch.
        let image = RgbaImage::from_fn(40, 40, |x, y| match (x, y) {
            (10..30, 5..20) => image::Rgba([40, 20, 90, 255]),
            (12..28, 30..34) => image::Rgba([255, 215, 215, 255]),
            _ => image::Rgba([255; 4]),
        });
        let cut = picture(image);
        assert_eq!((cut.get_pixel(20, 12).0[3], cut.get_pixel(20, 32).0[3], cut.get_pixel(2, 2).0[3]), (255, 0, 0));
        // One that is all faint stays.
        let faint = RgbaImage::from_pixel(4, 4, image::Rgba([90, 90, 90, 120]));
        assert!(picture(faint).pixels().any(|pixel| pixel.0[3] > 0));
    }

    #[test]
    fn reads_the_move_rules() {
        let moves = parse_moves(b"// \xbe\xc6 ID, drop\r\n16260\t1\t1\t0\t1\t1\t1\t1\t1\t// \xb0\xed\r\n5\t1\r\n");
        assert_eq!(moves, Moves::from([(16260, [true, true, false, true, true, true, true, true])]));
        let open = Card::of(&lines(&BOX), false, "", category("ITEM"), moves.get(&16260).copied(), &measure, 15.0);
        assert!(open.height > card(&BOX, "").height);
    }

    #[test]
    fn a_pale_shadow_at_the_edge_turns_dark_and_a_drawing_stays() {
        // A red box with a grey shadow that runs out of the right side.
        let shadowed = |wide: u32| RgbaImage::from_fn(20, 10, |x, _| if x < 20 - wide { Rgba([200, 40, 40, 255]) } else { Rgba([170, 165, 176, 255]) });
        let mut image = shadowed(3);
        darken_shadow(&mut image);
        assert_eq!((image.get_pixel(16, 5).0, image.get_pixel(17, 5).0), ([200, 40, 40, 255], [4, 7, 16, 102]));
        // Half the picture is no shadow.
        let mut image = shadowed(10);
        darken_shadow(&mut image);
        assert_eq!(image, shadowed(10));
    }
}
