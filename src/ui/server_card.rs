//! The char-server list in the Glass look: a card a server, as tall as the servers it has, and Connect at the right of
//! Cancel.

use rustnarok_client::net::CharServer;
use rustnarok_client::text::Font;

use crate::door::{self, Words, middle, on};
use crate::glass::{self, DoorIcon, GOLD_TEXT, LOADS, MUTED, SERVER_TILE, TEXT, fit_text};
use crate::servers::{self, about, load, shown};
use crate::window::ScrollBar;
use crate::{Layer, offset};

/// The cards that show at once.
pub const VISIBLE: usize = 3;
const WIDTH: f32 = 500.0;
const LEFT: f32 = 24.0;
const WIDE: f32 = WIDTH - 2.0 * LEFT;
/// The list's box, and the cards in it.
const LIST: f32 = 90.0;
const PAD: f32 = 12.0;
const CARD: f32 = 78.0;
const STEP: f32 = CARD + 8.0;
/// The line that says which server is picked, when there is more than one.
const PICKED: f32 = 34.0;
const BUTTON: f32 = 40.0;
const CONNECT: f32 = 134.0;
const CANCEL: f32 = 92.0;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Close,
    Server(usize),
    /// The scroll bar: the first card to show.
    Scroll(usize),
    Cancel,
    Connect,
}

fn list_height(count: usize) -> f32 {
    2.0 * PAD + count.clamp(1, VISIBLE) as f32 * STEP - (STEP - CARD)
}

/// Where the footer's line is.
fn footer(count: usize) -> f32 {
    LIST + list_height(count) + if count > 1 { PICKED } else { 0.0 } + 16.0
}

fn size(count: usize) -> [f32; 2] {
    [WIDTH, footer(count) + 14.0 + BUTTON + 24.0]
}

pub fn corner(screen: [f32; 2], count: usize) -> [f32; 2] {
    door::place(screen, size(count))
}

/// The card `row` places down the list.
fn card(row: usize, count: usize) -> [f32; 4] {
    let bar = if count > VISIBLE { 14.0 } else { 0.0 };
    [LEFT + PAD, LIST + PAD + row as f32 * STEP, WIDE - 2.0 * PAD - bar, CARD]
}

fn buttons(count: usize) -> [([f32; 4], Hit); 2] {
    let y = footer(count) + 14.0;
    let connect = LEFT + WIDE - CONNECT;
    [([connect - 12.0 - CANCEL, y, CANCEL, BUTTON], Hit::Cancel), ([connect, y, CONNECT, BUTTON], Hit::Connect)]
}

fn scroll_bar(count: usize) -> [f32; 4] {
    [LEFT + WIDE - 20.0, LIST + PAD, 14.0, list_height(count) - 2.0 * PAD]
}

/// What's under a window-local point, with `count` servers scrolled to `scroll`.
pub fn hit(local: [f32; 2], count: usize, scroll: usize) -> Option<Hit> {
    if on(door::close_box(WIDTH), local) {
        return Some(Hit::Close);
    }
    if let Some(row) = shown(scroll, count).find(|row| on(card(row - scroll, count), local)) {
        return Some(Hit::Server(row));
    }
    let bar = scroll_bar(count);
    if count > VISIBLE && on(bar, local) {
        let range = count - VISIBLE;
        let share = (local[1] - bar[1]) / bar[3];
        return Some(Hit::Scroll(((share * (range + 1) as f32) as usize).min(range)));
    }
    buttons(count).into_iter().find(|(place, _)| on(*place, local)).map(|(_, hit)| hit)
}

/// The window, and the parts on screen by name, for the test driver.
pub fn targets(screen: [f32; 2], count: usize, scroll: usize, selected: usize) -> ([f32; 4], Vec<(String, [f32; 4])>) {
    let [left, top] = corner(screen, count);
    let place = |[x, y, w, h]: [f32; 4]| [left + x, top + y, w, h];
    let mut list = Vec::new();
    for row in shown(scroll, count) {
        let at = place(card(row - scroll, count));
        list.push((row.to_string(), at));
        if row == selected {
            list.push(("selected".to_owned(), at));
        }
    }
    let [cancel, connect] = buttons(count).map(|(at, _)| place(at));
    list.extend([("ok".to_owned(), connect), ("cancel".to_owned(), cancel), ("close".to_owned(), place(door::close_box(WIDTH)))]);
    let [w, h] = size(count);
    ([left, top, w, h], list)
}

/// The words at the header's right: how many play on all the servers, or how many servers there are when one doesn't say.
fn online(list: &[CharServer]) -> String {
    let players: Option<u32> = list.iter().map(|server| server.players).sum();
    let (count, what) = players.map_or((list.len() as u32, "Server"), |players| (players, "Player"));
    let many = if count == 1 { "" } else { "s" };
    format!("{count} {what}{many}{}", if players.is_some() { " Online" } else { "" })
}

/// Draws the list, with what's written on it left in `words`.
#[allow(clippy::too_many_arguments)]
pub fn draw<'a>(
    layer: &mut Layer<'a>,
    glass: &'a glass::Assets,
    font: &Font,
    list: &[CharServer],
    [selected, scroll]: [usize; 2],
    lines: &servers::Words,
    screen: [f32; 2],
    cursor: [f32; 2],
    words: &mut Words,
) {
    const TITLE: &str = "SELECT SERVER";
    let count = list.len();
    let corner = corner(screen, count);
    let local = offset(cursor, corner.map(|side| -side));
    let over = hit(local, count, scroll);
    let at = |x: f32, y: f32| offset(corner, [x, y]);
    let (art, tech) = (&glass.door, &glass.tech);
    door::draw_frame(layer, glass, font, corner, size(count), TITLE, local);
    words.title(TITLE);

    let head = LIST - 16.0;
    let (heading, online) = ("AVAILABLE SERVERS", online(list));
    words.left(heading, [LEFT + 2.0, head], GOLD_TEXT, 13.0, true);
    let online_at = LEFT + WIDE - 2.0 - door::wide(font, &online, 13.0, false);
    words.left(&online, [online_at, head], MUTED, 13.0, false);
    layer.sprites.push((&art.dots[0], at(online_at - 16.0, head - 5.0), art.dots[0].size));
    let line = LEFT + 14.0 + door::wide(font, heading, 13.0, true);
    let diamond = &tech.bullet_diamond;
    layer.sprites.push((diamond, at(line, head - (diamond.size[1] * 0.5).floor()), diamond.size));
    layer.sprites.push((&glass.loading.rule, at(line + diamond.size[0] + 2.0, head), [online_at - 30.0 - line - diamond.size[0], 1.0]));

    art.field[0].draw(layer, at(LEFT, LIST), [WIDE, list_height(count)]);
    for row in shown(scroll, count) {
        let server = &list[row];
        let [x, y, w, h] = card(row - scroll, count);
        let picked = row == selected;
        if picked {
            glass.draw_glow(layer, at(x, y), [w, h]);
        }
        let look = if picked { 2 } else { usize::from(over == Some(Hit::Server(row))) };
        art.card[look].draw(layer, at(x, y), [w, h]);
        let tile = at(x + 14.0, y + (h - SERVER_TILE) * 0.5);
        layer.sprites.push((&art.tile, tile, [SERVER_TILE; 2]));
        let crest = art.crest.size;
        layer.sprites.push((&art.crest, offset(tile, [((SERVER_TILE - crest[0]) * 0.5).floor(), ((SERVER_TILE - crest[1]) * 0.5).floor()]), crest));
        let middle = y + h * 0.5;
        let mut right = x + w - 18.0;
        if let Some((busy, word)) = load(server.users, lines) {
            // Four bars for a quiet server, one for a full one.
            for bar in 0..4 {
                let tall = 7.0 + 4.0 * bar as f32;
                let lit = if bar < 4 - busy { &art.bars[busy] } else { &art.unlit };
                layer.sprites.push((lit, at(right - 26.0 + 7.0 * bar as f32, middle + 10.0 - tall), [4.0, tall]));
            }
            right -= 40.0;
            let word = word.to_uppercase();
            let long = door::wide(font, &word, 12.0, true) + 34.0;
            glass.item_card.pill(LOADS[busy]).draw(layer, at(right - long, middle - 12.0), [long, 24.0]);
            layer.sprites.push((&art.dots[busy], at(right - long + 9.0, middle - 5.0), art.dots[busy].size));
            words.left(&word, [right - long + 23.0, middle], LOADS[busy], 12.0, true);
            right -= long + 10.0;
        }
        let left = x + 14.0 + SERVER_TILE + 14.0;
        // `fit_text` measures at the interface's own size.
        let room = |size: f32| (right - left) * rustnarok_client::text::SIZE / size;
        words.left(&glass::fit_bold(font, &server.name, room(17.0)), [left, middle - 10.0], TEXT, 17.0, true);
        words.left(&fit_text(&about(server.kind, server.new, lines), room(13.0), font), [left, middle + 12.0], MUTED, 13.0, false);
    }
    if count > VISIBLE {
        let [x, y, _, h] = scroll_bar(count);
        glass::draw_scroll_bar(layer, glass, &ScrollBar { at: at(x + 7.0, y), height: h, shown: VISIBLE, rows: count, first: scroll, size: 0.0 });
    }
    if let Some(server) = list.get(selected).filter(|_| count > 1) {
        let y = LIST + list_height(count) + 20.0;
        layer.sprites.push((&tech.dot_cyan, at(LEFT + 6.0, y - 4.0), tech.dot_cyan.size));
        words.left("Selected:", [LEFT + 22.0, y], MUTED, 13.0, false);
        let after = LEFT + 28.0 + door::wide(font, "Selected:", 13.0, false);
        words.left(&glass::fit_bold(font, &server.name, 240.0), [after, y], TEXT, 13.0, true);
        if let Some((busy, word)) = load(server.users, lines) {
            let left = LEFT + WIDE - 6.0 - door::wide(font, word, 13.0, false);
            words.left(word, [left, y], LOADS[busy], 13.0, false);
            layer.sprites.push((&art.dots[busy], at(left - 15.0, y - 5.0), art.dots[busy].size));
        }
    }

    layer.sprites.push((&tech.rule_line, at(LEFT - 10.0, footer(count)), [WIDE + 20.0, 1.0]));
    let [(cancel, _), (connect, _)] = buttons(count);
    let [_, y] = middle(cancel);
    door::icon(layer, glass, DoorIcon::Mouse, at(LEFT + 10.0, y));
    words.left("Double-click server to connect", [LEFT + 26.0, y], MUTED, 12.0, false);
    let [x, top, w, h] = cancel;
    art.secondary[usize::from(over == Some(Hit::Cancel))].draw(layer, at(x, top), [w, h]);
    words.left("CANCEL", [x + (w - door::wide(font, "CANCEL", 13.0, true)) * 0.5, y], TEXT, 13.0, true);
    door::draw_primary(layer, glass, words, corner, connect, "CONNECT", 14.0, local);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_many_play() {
        let server = |players| CharServer { ip: [0; 4], port: 0, name: String::new(), users: 0, kind: 0, new: 0, players };
        assert_eq!(online(&[server(Some(1))]), "1 Player Online");
        assert_eq!(online(&[server(Some(120)), server(Some(3))]), "123 Players Online");
        assert_eq!(online(&[server(Some(0))]), "0 Players Online");
        assert_eq!(online(&[server(None)]), "1 Server");
        assert_eq!(online(&[server(Some(5)), server(None)]), "2 Servers");
    }

    #[test]
    fn takes_presses_where_it_draws_and_grows_with_the_list() {
        crate::window::TEST_GLASS.set(true);
        let screen = [1024.0, 768.0];
        for count in [1, 2, 3, 8] {
            let ([left, top, w, h], parts) = targets(screen, count, 0, 0);
            assert!(left >= 0.0 && top >= 0.0 && left + w <= screen[0] && top + h <= screen[1], "{count}");
            let named = |name: &str| parts.iter().find(|(other, _)| other == name).map(|(_, place)| offset(middle(*place), [-left, -top])).unwrap();
            assert_eq!(hit(named("0"), count, 0), Some(Hit::Server(0)));
            assert_eq!(hit(named("ok"), count, 0), Some(Hit::Connect));
            assert_eq!(hit(named("cancel"), count, 0), Some(Hit::Cancel));
            assert_eq!(hit(named("close"), count, 0), Some(Hit::Close));
            assert!(named("cancel")[0] < named("ok")[0], "Connect is the right one");
        }
        assert!(size(1)[1] < size(2)[1] && size(3) == size(8));
        // The bar's ends show the list's ends.
        let [x, y, _, tall] = scroll_bar(8);
        assert_eq!([y + 1.0, y + tall - 1.0].map(|y| hit([x + 5.0, y], 8, 0)), [Some(Hit::Scroll(0)), Some(Hit::Scroll(5))]);
        assert_eq!(servers::keep_visible(4, 0), 2);
        crate::window::TEST_GLASS.set(false);
    }
}
