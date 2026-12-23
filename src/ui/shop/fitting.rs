//! The costume shop in the Glass look: what's sold, a fitting room with the player's own figure over the deal, and the
//! picked item's description, side by side. It's another layout of the NPC shop's window, for a shop that sells mostly
//! costumes; what's in the deal, buying and the search are the shop's own.

use std::cell::Cell;

use rustnarok_client::text::Font;

use super::*;
use crate::actor::Look;
use crate::glass::{self, GOLD_TEXT, MUTED, TEXT};
use crate::iteminfo::{self, ItemWindow, Shown};
use crate::links::LinkedLines;
use crate::render::Sprite;

type Rect = [f32; 4];

pub(super) const SIZE: [f32; 2] = [900.0, 500.0];
/// Where the fitting room and the item's description start.
const SPLITS: [f32; 2] = [304.0, 600.0];
const HEADING_Y: f32 = 46.0;

const SEARCH: Rect = [16.0, 66.0, 278.0, 26.0];
const PILL: Rect = [174.0, 69.0, 117.0, 20.0];
/// The search's clear button, left of the discount or at the box's end without one.
const SEARCH_CLEAR: [Rect; 2] = [[274.0, 69.0, 16.0, 20.0], [157.0, 69.0, 16.0, 20.0]];
const GOODS: Rect = [16.0, 100.0, 262.0, 40.0];
const GOODS_STEP: f32 = 43.0;
const GOODS_ROWS: usize = 9;
const GOODS_BAR: [f32; 2] = [282.0, 100.0];
/// The old and the new price share a line up to this wide, else each has its own.
const PRICE_LINE: f32 = 104.0;

const STAGE: Rect = [316.0, 66.0, glass::SHOP_STAGE[0], glass::SHOP_STAGE[1]];
/// Where the figure's feet are: the middle of the stage's ring.
const FEET: [f32; 2] = [452.0, 206.0];
/// Turning left, then right.
const TURN: [Rect; 2] = [[326.0, 138.0, 28.0, 28.0], [550.0, 138.0, 28.0, 28.0]];
const WORN: Rect = [316.0, 244.0, 272.0, 18.0];
const CLEAR: Rect = [410.0, 266.0, glass::HEX_SIZE[0], glass::HEX_SIZE[1]];

const DEAL_HEADING_Y: f32 = 300.0;
const DEAL_BOX: Rect = [316.0, 320.0, 272.0, 114.0];
const DEAL: Rect = [322.0, 326.0, 248.0, 32.0];
const DEAL_STEP: f32 = 35.0;
const DEAL_ROWS: usize = 3;
const DEAL_BAR: [f32; 2] = [574.0, 326.0];
const TOTAL: Rect = [316.0, 438.0, 272.0, 18.0];
const BUY: Rect = [316.0, 460.0, 132.0, 28.0];
const CANCEL: Rect = [456.0, 460.0, 132.0, 28.0];

const PICTURE: Rect = [612.0, 66.0, 272.0, 112.0];
const NAME: Rect = [612.0, 182.0, 272.0, 32.0];
const TAG: [f32; 2] = [612.0, 217.0];
const TAG_HEIGHT: f32 = 20.0;
const ABOUT: [f32; 2] = [612.0, 244.0];
const ABOUT_WIDTH: f32 = 256.0;
const ABOUT_LINES: usize = 10;
const ABOUT_BAR: [f32; 2] = [874.0, 244.0];
const LINE: f32 = 16.0;
const RULE_Y: f32 = 408.0;
const ID_AT: [f32; 2] = [612.0, 424.0];
/// The item's page on the web.
const PAGE: Rect = [784.0, 422.0, 100.0, 20.0];
const PAGE_WORDS: &str = "Divine-Pride.net";
const CELL: Rect = [667.0, 450.0, 34.0, 34.0];
const CELL_STEP: f32 = 42.0;

const COSTUMES: u32 = 0x3C00;
/// Where headgear and garments go, as costumes or not.
const PLACES: [(u32, &str); 4] = [(0x0400 | 0x0100, "UPPER"), (0x0800 | 0x0200, "MIDDLE"), (0x1000 | 0x0001, "LOWER"), (0x2000 | 0x0004, "GARMENT")];
const PRICE_GOLD: [u8; 3] = [0xF6, 0xD2, 0x7A];

/// What the fitting room keeps while the shop is open.
#[derive(Default)]
pub(super) struct Fitting {
    /// How many percent everything is off, when it's the same for all.
    discount: Option<u32>,
    /// The way the figure faces: RO's direction, 0 the front.
    direction: u8,
    /// CLEAR was pressed: the figure wears its own clothes until another offer is picked or goes in the deal.
    cleared: bool,
    /// The description's first line shown, its scroll bar's thumb while held, and how many lines it had when drawn.
    scroll: usize,
    thumb: window::Thumb,
    lines: Cell<usize>,
}

fn inside([x, y, width, height]: Rect, local: [f32; 2]) -> bool {
    contains([x, y], [width, height], local)
}

fn corner([x, y, ..]: Rect) -> [f32; 2] {
    [x, y]
}

fn extent([_, _, width, height]: Rect) -> [f32; 2] {
    [width, height]
}

fn goods_row(slot: usize) -> Rect {
    [GOODS[0], GOODS[1] + slot as f32 * GOODS_STEP, GOODS[2], GOODS[3]]
}

fn deal_row(slot: usize) -> Rect {
    [DEAL[0], DEAL[1] + slot as f32 * DEAL_STEP, DEAL[2], DEAL[3]]
}

/// The list a place in the window stands for when something is dropped there: the fitting room is the deal's.
pub(super) fn window_at(local: [f32; 2]) -> usize {
    usize::from((SPLITS[0]..SPLITS[1]).contains(&local[0]))
}

/// Whether at least half of the offers are costumes, by where they're worn; the item table's flag, which shadow
/// equipment has too, counts only where the server doesn't say.
fn mostly_costumes(offers: &[Offer], items: &HashMap<u32, ItemInfo>) -> bool {
    let flagged = |offer: &Offer| offer.location == 0 && items.get(&offer.item).is_some_and(|info| info.costume);
    let costumes = offers.iter().filter(|offer| offer.location & COSTUMES != 0 || flagged(offer)).count();
    costumes > 0 && costumes * 2 >= offers.len()
}

/// Where the loaded images keep an item's picture without its white paper, apart from the picture as it is.
pub fn cut_out_key(path: &str) -> String {
    format!("cut out:{path}")
}

/// How many percent every offer is off: worked out from the dearest one, and right for each to the zeny (the server
/// drops the fraction). None when nothing is off or they differ.
fn shared_discount(offers: &[Offer]) -> Option<u32> {
    let dearest = offers.iter().max_by_key(|offer| offer.listed).filter(|offer| offer.price < offer.listed)?;
    let percent = (f64::from(dearest.listed - dearest.price) * 100.0 / f64::from(dearest.listed)).round() as u32;
    let fits = |offer: &Offer| (f64::from(offer.price) - f64::from(offer.listed) * f64::from(100 - percent) / 100.0).abs() <= 1.0;
    (percent > 0 && offers.iter().all(fits)).then_some(percent)
}

/// The places a location covers: "UPPER/MIDDLE", empty for anything that isn't headgear or a garment.
fn places(location: u32) -> String {
    PLACES.iter().filter(|(bits, _)| location & bits != 0).map(|&(_, name)| name).collect::<Vec<_>>().join("/")
}

/// A name in bold on up to `most` lines, cut with "..." where it goes on.
fn name_lines(font: &Font, name: &str, width: f32, most: usize) -> Vec<String> {
    let measure = |text: &str| font.ui_bold_width(text);
    let line = |pieces: &iteminfo::LinkedLine| pieces.iter().map(|(_, text, _)| text.as_str()).collect::<String>();
    let mut lines: Vec<String> = iteminfo::wrap_linked_line(&vec![([0; 3], name.to_owned(), None)], width, &measure).iter().map(line).collect();
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            while !last.is_empty() && measure(&format!("{last}...")) > width {
                last.pop();
            }
            last.push_str("...");
        }
    }
    lines
}

/// What stays on of `pieces` (where, view), the first over the next, and all the slots they take. A piece takes all its
/// slots: one under it in any of them comes off whole, as when it's put on.
fn layered(pieces: impl Iterator<Item = (u32, u16)>) -> (Vec<(u32, u16)>, u32) {
    pieces.fold((Vec::new(), 0), |(mut worn, taken), (location, view)| {
        if location & taken != 0 {
            return (worn, taken);
        }
        worn.push((location, view));
        (worn, taken | location)
    })
}

/// `base` in the pieces tried on (where, view; the first wins a slot), over what it wears itself. A slot with no costume
/// shows the ordinary piece.
pub fn dressed(base: &Look, tried: impl Iterator<Item = (u32, u16)>, own: &[(u32, u16)]) -> Look {
    let (worn, taken) = layered(tried.chain(own.iter().copied()));
    let [ordinary, costume] = [false, true].map(|costume| crate::equipment::preview_look(base, costume, &worn));
    let pick = |slot: u32, ordinary: u16, costume: u16| if taken & slot != 0 { costume } else { ordinary };
    Look {
        head_top: pick(0x0400, ordinary.head_top, costume.head_top),
        head_mid: pick(0x0800, ordinary.head_mid, costume.head_mid),
        head_bottom: pick(0x1000, ordinary.head_bottom, costume.head_bottom),
        robe: pick(0x2000, ordinary.robe, costume.robe),
        ..costume
    }
}

impl Shop {
    /// A plain shop that opens with mostly costumes to buy gets the fitting room; its discount is worked out here once.
    pub fn look_over(&mut self, items: &HashMap<u32, ItemInfo>) {
        if self.selling || !self.plain() || !mostly_costumes(&self.offers, items) {
            return;
        }
        self.fitting = Some(Fitting { discount: shared_discount(&self.offers), ..Default::default() });
        if self.is_fitting() {
            let screen = crate::screen();
            self.frames[0].position = [0, 1].map(|axis| ((screen[axis] - SIZE[axis]) * 0.5).floor().max(0.0));
            self.frames[0].set_width(SIZE[0]);
        }
    }

    /// Whether the window shows as the costume shop.
    pub(super) fn is_fitting(&self) -> bool {
        self.fitting.is_some() && window::glass()
    }

    /// Where the figure's feet are on screen, while the fitting room shows.
    pub fn feet(&self) -> Option<[f32; 2]> {
        let frame = &self.frames[0];
        (self.is_fitting() && frame.open && !frame.minimized).then(|| frame.at(FEET))
    }

    pub fn direction(&self) -> u8 {
        self.fitting.as_ref().map_or(0, |fitting| fitting.direction)
    }

    /// RO's directions go counterclockwise from south: turning left is one more.
    pub(super) fn turn(&mut self, left: bool) {
        if let Some(fitting) = &mut self.fitting {
            fitting.direction = (fitting.direction + if left { 1 } else { 7 }) % 8;
        }
    }

    /// The picked row's offer goes on the figure, over what's in the deal, and its description shows from the top.
    pub(super) fn try_on(&mut self, window: usize, row: usize) {
        if !self.is_fitting() {
            return;
        }
        let Some(offer) = (if window == 0 { Some(row) } else { self.deal.get(row).map(|&(offer, _)| offer) }) else { return };
        let changed = self.selected[0] != Some(offer);
        self.selected[0] = Some(offer);
        if window == 0 {
            self.selected[1] = None;
        }
        if let Some(fitting) = &mut self.fitting {
            fitting.cleared = false;
            if changed {
                fitting.scroll = 0;
            }
        }
    }

    /// CLEAR: the figure is back in its own clothes and no offer is picked. The deal keeps what's in it.
    pub(super) fn take_off(&mut self) {
        self.selected = [None; 2];
        if let Some(fitting) = &mut self.fitting {
            fitting.cleared = true;
            fitting.scroll = 0;
        }
    }

    /// The offers on the figure, the one that wins a slot first: the picked one, then the deal's from its last.
    fn tried_on(&self) -> impl Iterator<Item = &Offer> {
        let cleared = self.fitting.as_ref().is_none_or(|fitting| fitting.cleared);
        let deal = self.deal.iter().rev().map(|&(offer, _)| offer);
        self.selected[0].into_iter().chain(deal).filter(move |_| !cleared).filter_map(|offer| self.offers.get(offer))
    }

    /// `base` in the clothes tried on, over what it wears itself (`own`: where, view). A slot with no costume shows the
    /// ordinary piece.
    pub fn fitted(&self, base: &Look, own: &[(u32, u16)]) -> Look {
        dressed(base, self.tried_on().map(|offer| (offer.location, offer.view)), own)
    }

    /// The offer described: the picked one, else the one under the pointer.
    fn described_offer(&self, hit: Option<Hit>) -> Option<&Offer> {
        match (self.selected[0], hit) {
            (Some(offer), _) => self.offers.get(offer),
            (None, Some(Hit::Row(window, row))) => self.offer_at(window, row),
            _ => None,
        }
    }

    /// The described offer's picture, to load.
    pub fn picture(&self, items: &HashMap<u32, ItemInfo>, cursor: [f32; 2]) -> Option<String> {
        self.feet()?;
        let offer = self.described_offer(self.hit(cursor))?;
        items.get(&offer.item).map(|info| iteminfo::picture_path(info, true))
    }

    /// The picked offer's page on the web.
    pub(super) fn page(&self) -> Option<String> {
        self.offers.get(self.selected[0]?).map(|offer| iteminfo::page_address(offer.item))
    }

    /// How many rows the goods list has, and the offer on one of them: `rows(0)` without listing a big shop's every offer.
    fn goods_len(&self) -> usize {
        if self.search.trim().is_empty() { self.offers.len() } else { self.filtered.len() }
    }

    fn goods_at(&self, row: usize) -> Option<usize> {
        if self.search.trim().is_empty() { (row < self.offers.len()).then_some(row) } else { self.filtered.get(row).copied() }
    }

    /// The goods' offers and the deal's rows on screen, each with its slot.
    fn shown_goods(&self) -> impl Iterator<Item = (usize, usize)> {
        let first = self.first_shown(0);
        (0..GOODS_ROWS).map_while(move |slot| Some((slot, self.goods_at(first + slot)?)))
    }

    fn shown_deal(&self) -> impl Iterator<Item = (usize, usize)> {
        let first = self.first_shown(1);
        (0..DEAL_ROWS).map(move |slot| (slot, first + slot)).filter(|&(_, row)| row < self.deal.len())
    }

    fn first_shown(&self, window: usize) -> usize {
        let (rows, shown) = if window == 0 { (self.goods_len(), GOODS_ROWS) } else { (self.deal.len(), DEAL_ROWS) };
        self.scroll[window].min(rows.saturating_sub(shown))
    }

    pub(super) fn fitting_bar(&self, window: usize) -> window::ScrollBar {
        let frame = &self.frames[0];
        let open = frame.open && !frame.minimized;
        let (at, step, shown, rows) =
            if window == 0 { (GOODS_BAR, GOODS_STEP, GOODS_ROWS, self.goods_len()) } else { (DEAL_BAR, DEAL_STEP, DEAL_ROWS, self.deal.len()) };
        let rows = if open { rows } else { 0 };
        window::ScrollBar { at: frame.at(at), height: shown as f32 * step - 3.0, shown, rows, first: self.first_shown(window), size: 10.0 }
    }

    fn info_bar(&self) -> window::ScrollBar {
        let frame = &self.frames[0];
        let (first, lines) = self.fitting.as_ref().map_or((0, 0), |fitting| (fitting.scroll, fitting.lines.get()));
        let rows = if frame.open && !frame.minimized { lines } else { 0 };
        let first = first.min(rows.saturating_sub(ABOUT_LINES));
        window::ScrollBar { at: frame.at(ABOUT_BAR), height: ABOUT_LINES as f32 * LINE, shown: ABOUT_LINES, rows, first, size: 10.0 }
    }

    /// A press on the description's scroll bar; whether it took it.
    pub(super) fn press_info(&mut self, cursor: [f32; 2]) -> bool {
        if !self.is_fitting() {
            return false;
        }
        let bar = self.info_bar();
        let Some(fitting) = &mut self.fitting else { return false };
        let first = bar.press(cursor, &mut fitting.thumb);
        fitting.scroll = first.unwrap_or(fitting.scroll);
        first.is_some()
    }

    pub(super) fn drag_info(&mut self, cursor: [f32; 2]) {
        if let Some(fitting) = &mut self.fitting
            && let Some(first) = fitting.thumb.first(cursor[1])
        {
            fitting.scroll = first;
        }
    }

    pub(super) fn stop_info(&mut self) -> bool {
        self.fitting.as_mut().is_some_and(|fitting| fitting.thumb.stop())
    }

    /// The wheel over a pane: its list, or the description.
    pub(super) fn fitting_scroll(&mut self, local: [f32; 2], notches: i32) {
        let bar = if local[0] >= SPLITS[1] { self.info_bar() } else { self.fitting_bar(window_at(local)) };
        let step = bar.shown.saturating_sub(1).clamp(1, 3) as i32;
        let first = (bar.first as i32 + notches * step).clamp(0, bar.range() as i32) as usize;
        if local[0] < SPLITS[1] {
            self.scroll[window_at(local)] = first;
        } else if let Some(fitting) = &mut self.fitting {
            fitting.scroll = first;
        }
    }

    fn search_clear(&self) -> Rect {
        SEARCH_CLEAR[usize::from(self.fitting.as_ref().is_some_and(|fitting| fitting.discount.is_some()))]
    }

    /// The buttons and where they are in the window, but the title's: what's drawn, pressed and named for the test driver.
    fn controls(&self) -> Vec<(Hit, &'static str, Rect)> {
        let mut controls = vec![
            (Hit::Deal, "shop_deal", BUY),
            (Hit::Cancel, "shop_cancel", CANCEL),
            (Hit::Turn(true), "shop_turn_left", TURN[0]),
            (Hit::Turn(false), "shop_turn_right", TURN[1]),
            (Hit::FitClear, "shop_fit_clear", CLEAR),
        ];
        if self.selected[0].is_some() {
            controls.push((Hit::Page, "shop_item_page", PAGE));
        }
        if !self.search.is_empty() {
            controls.push((Hit::SearchClear, "shop_search_clear", self.search_clear()));
        }
        controls.push((Hit::Search, "shop_search", SEARCH));
        controls
    }

    pub(super) fn fitting_hit(&self, cursor: [f32; 2], local: [f32; 2]) -> Hit {
        if let Some(title) = glass::tech_title_hit(SIZE[0], local) {
            return Hit::Title(0, title);
        }
        let body = Hit::Window(window_at(local));
        if self.frames[0].minimized || self.fitting_bar(0).hit(cursor).or(self.fitting_bar(1).hit(cursor)).or(self.info_bar().hit(cursor)).is_some() {
            return body;
        }
        let control = self.controls().into_iter().find(|&(_, _, area)| inside(area, local)).map(|(hit, ..)| hit);
        let goods = || self.shown_goods().find(|&(slot, _)| inside(goods_row(slot), local)).map(|(_, offer)| Hit::Row(0, offer));
        let deal = || self.shown_deal().find(|&(slot, _)| inside(deal_row(slot), local)).map(|(_, row)| Hit::Row(1, row));
        control.or_else(goods).or_else(deal).unwrap_or(body)
    }

    fn on_screen(&self, area: Rect) -> Rect {
        let [x, y] = self.frames[0].at(corner(area));
        [x, y, area[2], area[3]]
    }

    pub(super) fn fitting_boxes(&self) -> Vec<(&'static str, Rect)> {
        if self.feet().is_none() {
            return Vec::new();
        }
        self.controls().into_iter().map(|(_, name, area)| (name, self.on_screen(area))).collect()
    }

    pub(super) fn fitting_rows(&self) -> Vec<(u32, Rect)> {
        if self.feet().is_none() {
            return Vec::new();
        }
        self.shown_goods().map(|(slot, offer)| (self.offers[offer].item, self.on_screen(goods_row(slot)))).collect()
    }

    /// The icons on screen only: a costume shop can hold over a thousand offers.
    pub(super) fn fitting_icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let deal = self.shown_deal().map(|(_, row)| self.deal[row].0);
        let shown = self.shown_goods().map(|(_, offer)| offer).chain(deal);
        shown.filter_map(|offer| items.get(&self.offers[offer].item)).map(|info| inventory::icon_path(info, true)).collect()
    }

    /// The description's lines at the pane's width.
    fn about(&self, shown: &Shown, items: &HashMap<u32, ItemInfo>, font: &Font) -> (iteminfo::GlassCategory, LinkedLines) {
        let paragraphs = ItemWindow::new(shown.clone()).lines(items, &[], 0);
        let category = iteminfo::glass_category(shown, items.get(&shown.item), &paragraphs);
        let measure = |text: &str| font.width(text);
        let wrap = |line: &iteminfo::LinkedLine| {
            if iteminfo::is_separator_line(line) { vec![line.clone()] } else { iteminfo::wrap_linked_line(line, ABOUT_WIDTH, &measure) }
        };
        let mut lines: LinkedLines = paragraphs.iter().flat_map(wrap).collect();
        // A lone white "_" is how the descriptions leave a line empty (it doesn't show on the game's white).
        let blank = |line: &iteminfo::LinkedLine| line.iter().all(|(_, text, _)| matches!(text.trim(), "" | "_"));
        lines.iter_mut().filter(|line| blank(line)).for_each(Vec::clear);
        while lines.last().is_some_and(Vec::is_empty) {
            lines.pop();
        }
        (category, lines)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_fitting<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        naming: inventory::Naming,
        messages: &[String],
        font: &Font,
        figure: Vec<Sprite<'a>>,
        pointer: ([f32; 2], bool),
        caret: bool,
        hit: Option<Hit>,
    ) {
        let (frame, Some(fitting)) = (&self.frames[0], &self.fitting) else { return };
        if !frame.open {
            return;
        }
        let tech = &glass.tech;
        let at = |local: [f32; 2]| frame.at(local);
        let (title, live) = ("COSTUME SHOP", "[ LIVE PREVIEW ]");
        let title_width = font.ui_bold_width(title).ceil();
        tech.draw_frame(layer, glass, frame.position, SIZE, title, title_width + 10.0 + font.width(live), frame.minimized, pointer.0);
        glass::shadowed(layer, live.to_owned(), at([55.0 + title_width, 11.0]), [0x82, 0xD4, 0xFA], false);
        if frame.minimized {
            return;
        }
        let middle = |layer: &mut Layer<'a>, area: Rect, text: &str, colour: [u8; 3], bold: bool| {
            let place = glass::centred_text(font, at(corner(area)), extent(area), text, bold);
            glass::shadowed(layer, text.to_owned(), place, colour, bold);
        };
        let heading = |layer: &mut Layer<'a>, x: f32, y: f32, text: &str| {
            layer.sprites.push((&tech.icon_guild, at([x, y + 1.0]), [12.0, 12.0]));
            glass::shadowed(layer, text.to_owned(), at([x + 18.0, y]), GOLD_TEXT, true);
        };
        let icon = |offer: &Offer| items.get(&offer.item).and_then(|info| icons.get(&inventory::icon_path(info, true))).and_then(Option::as_ref);
        for x in SPLITS {
            layer.sprites.push((&tech.rule_line, at([x, 42.0]), [1.0, SIZE[1] - 54.0]));
        }
        let unit = self.units();

        // 1. What the shop sells: the search with the discount in it, then the rows.
        heading(layer, SEARCH[0], HEADING_Y, "SHOP ITEMS");
        (if self.typing { &glass.slot_cyan } else { &glass.input }).draw(layer, at(corner(SEARCH)), extent(SEARCH));
        layer.sprites.push((&tech.icon_search, at([SEARCH[0] + 8.0, SEARCH[1] + 6.0]), [14.0, 14.0]));
        let words = [SEARCH[0] + 28.0, SEARCH[1] + ((SEARCH[3] - font.line_height()) * 0.5).floor()];
        let clear = self.search_clear();
        if self.search.is_empty() && !self.typing {
            glass::shadowed(layer, "Search items...".to_owned(), at(words), MUTED, false);
        } else {
            let typed = window::fit(font, &self.search, clear[0] - words[0] - 6.0);
            let end = font.width(&typed).ceil();
            glass::shadowed(layer, typed, at(words), TEXT, false);
            if self.typing && caret {
                layer.sprites.push((&glass.caret, at([words[0] + end + 1.0, words[1]]), [1.0, font.line_height()]));
            }
            if !self.search.is_empty() {
                middle(layer, clear, "×", if hit == Some(Hit::SearchClear) { GOLD_TEXT } else { MUTED }, true);
            }
        }
        if let Some(percent) = fitting.discount {
            tech.gold_pill.draw(layer, at(corner(PILL)), extent(PILL));
            // The percent alone in a font too wide for the words.
            let words = format!("-{percent}% DISCOUNT");
            let short = font.ui_bold_width(&words) > PILL[2] - 6.0;
            middle(layer, PILL, &if short { format!("-{percent}%") } else { words }, GOLD_TEXT, true);
        }
        if self.goods_len() == 0 {
            middle(layer, goods_row(1), "No matching items.", MUTED, false);
        }
        for (slot, index) in self.shown_goods() {
            let (offer, [x, y, width, height]) = (&self.offers[index], goods_row(slot));
            let skin = match (self.selected[0] == Some(index), hit == Some(Hit::Row(0, index))) {
                (true, _) => &tech.node_gold,
                (false, true) => &glass.slot_cyan,
                (false, false) => &tech.row_bar,
            };
            skin.draw(layer, at([x, y]), [width, height]);
            glass.slot.draw(layer, at([x + 5.0, y + 5.0]), [30.0, 30.0]);
            if let Some(icon) = icon(offer) {
                layer.sprites.push((icon, at([x + 8.0, y + 8.0]), [24.0, 24.0]));
            }
            // The price: the old one struck through and the new one, on two lines when they're long.
            let right = x + width - 8.0;
            let line_height = font.line_height();
            let text_y = y + ((height - line_height) * 0.5).floor();
            let price = format!("{} {}", group(u64::from(offer.price)), unit.0);
            let price_width = font.width(&price).ceil();
            let mut taken = price_width;
            let mut price_y = text_y;
            if offer.listed > offer.price {
                let (old, arrow) = (group(u64::from(offer.listed)), " -> ");
                let (old_width, arrow_width) = (font.width(&old).ceil(), font.width(arrow).ceil());
                let one_line = old_width + arrow_width + price_width <= PRICE_LINE;
                let old_at = if one_line {
                    taken += old_width + arrow_width;
                    glass::shadowed(layer, arrow.to_owned(), at([right - price_width - arrow_width, text_y]), MUTED, false);
                    [right - taken, text_y]
                } else {
                    taken = taken.max(old_width);
                    price_y = y + 20.0;
                    [right - old_width, y + 4.0]
                };
                glass::shadowed(layer, old, at(old_at), MUTED, false);
                layer.sprites.push((&glass.arrow, at([old_at[0] - 1.0, old_at[1] + (line_height * 0.5).floor() + 1.0]), [old_width + 2.0, 1.0]));
            }
            glass::shadowed(layer, price, at([right - price_width, price_y]), PRICE_GOLD, false);
            let name = name_lines(font, &offer.name(items, naming, messages), right - taken - 10.0 - (x + 42.0), 2);
            let top = y + ((height - name.len() as f32 * LINE) * 0.5).floor();
            for (row, line) in name.into_iter().enumerate() {
                glass::shadowed(layer, line, at([x + 42.0, top + row as f32 * LINE]), TEXT, true);
            }
        }
        glass::draw_scroll_bar(layer, glass, &self.fitting_bar(0));

        // 2. The fitting room: the figure on its stage, the turn arrows, what it has on, and CLEAR.
        heading(layer, STAGE[0], HEADING_Y, "FITTING ROOM");
        layer.sprites.push((&glass.shop_art.stage, at(corner(STAGE)), extent(STAGE)));
        // Wings and tall hats reach past the stage: cut there.
        let [x, y] = at([STAGE[0] + 1.0, STAGE[1] + 1.0]);
        layer.clipped(Some([x, y, STAGE[2] - 2.0, STAGE[3] - 2.0])).sprites.extend(figure);
        layer.clipped(None);
        for (arrow, left) in [true, false].into_iter().enumerate() {
            let look = usize::from(hit == Some(Hit::Turn(left)));
            layer.sprites.push((&glass.shop_art.turn[arrow][look], at(corner(TURN[arrow])), extent(TURN[arrow])));
        }
        let worn = places(layered(self.tried_on().map(|offer| (offer.location, offer.view))).1);
        let (worn, colour) = if worn.is_empty() { ("Nothing tried on".to_owned(), MUTED) } else { (format!("Trying on: {worn}"), TEXT) };
        middle(layer, WORN, &worn, colour, false);
        let any = self.tried_on().next().is_some();
        glass::draw_hex_button(layer, glass, font, at(corner(CLEAR)), "CLEAR", glass::HexLook::Steel, any, hit == Some(Hit::FitClear));

        // The deal under it, its total, and the two buttons.
        heading(layer, DEAL_BOX[0], DEAL_HEADING_Y, "BUYING ITEMS");
        glass.slot.draw(layer, at(corner(DEAL_BOX)), extent(DEAL_BOX));
        for slot in 0..DEAL_ROWS {
            let ([x, y, width, height], row) = (deal_row(slot), self.first_shown(1) + slot);
            glass.slot.draw(layer, at([x + 3.0, y + 3.0]), [26.0, 26.0]);
            let Some(&(index, amount)) = self.deal.get(row) else {
                let empty = [x + 38.0, y + ((height - font.line_height()) * 0.5).floor()];
                glass::shadowed(layer, "Empty Slot".to_owned(), at(empty), glass::DISABLED, false);
                continue;
            };
            let offer = &self.offers[index];
            let skin = match (self.selected[1] == Some(row), hit == Some(Hit::Row(1, row))) {
                (true, _) => &glass.slot_cyan,
                (false, true) => &glass.slot_hover,
                (false, false) => &tech.row_bar,
            };
            skin.draw(layer, at([x, y]), [width, height]);
            if let Some(icon) = icon(offer) {
                layer.sprites.push((icon, at([x + 4.0, y + 4.0]), [24.0, 24.0]));
            }
            let count = format!("×{amount}");
            let count_width = font.ui_bold_width(&count).ceil();
            let name = name_lines(font, &offer.name(items, naming, messages), width - 48.0 - count_width, 1).concat();
            glass::shadowed(layer, name, at([x + 34.0, y + 2.0]), TEXT, true);
            glass::shadowed(layer, count, at([x + width - count_width - 6.0, y + 2.0]), [0x7E, 0xDC, 0xFF], true);
            let cost = format!("{} {}", group(u64::from(offer.price) * u64::from(amount)), unit.0);
            glass::shadowed(layer, cost, at([x + 34.0, y + 16.0]), PRICE_GOLD, false);
        }
        glass::draw_scroll_bar(layer, glass, &self.fitting_bar(1));
        let (label, total) = ("Total: ", format!("{} {}", group(self.total()), unit.1));
        let label_width = font.ui_bold_width(label).ceil();
        let mut place = glass::centred_text(font, at(corner(TOTAL)), extent(TOTAL), &format!("{label}{total}"), true);
        // The points held go on the left, the total then on the right, red past them.
        let held = self.vp_held();
        if let Some((held, _)) = &held {
            let right = at([DEAL_BOX[0] + DEAL_BOX[2], 0.0])[0];
            place[0] = (right - label_width - font.ui_bold_width(&total)).floor();
            glass::shadowed(layer, held.clone(), [at([DEAL_BOX[0], 0.0])[0], place[1]], MUTED, false);
        }
        let total_color = if held.is_some_and(|(_, short)| short) { SHORT_RED } else { GOLD_TEXT };
        glass::shadowed(layer, label.to_owned(), place, TEXT, true);
        glass::shadowed(layer, total, offset(place, [label_width, 0.0]), total_color, true);
        for (area, label, target) in [(BUY, "BUY", Hit::Deal), (CANCEL, "CANCEL", Hit::Cancel)] {
            glass::draw_label_button(layer, glass, font, at(corner(area)), extent(area), label, target == Hit::Deal, true, hit == Some(target));
        }

        // 3. The picked item.
        heading(layer, PICTURE[0], HEADING_Y, "ITEM INFO");
        tech.panel.draw(layer, at(corner(PICTURE)), extent(PICTURE));
        if let Some(offer) = self.described_offer(hit) {
            self.draw_info(layer, glass, icons, items, naming, messages, font, offer, hit);
        } else {
            fitting.lines.set(0);
            middle(layer, PICTURE, "Pick an item to try it on.", MUTED, false);
        }

        // The row under the pointer: its whole name and price.
        if let Some(Hit::Row(window, row)) = hit
            && let Some(offer) = self.offer_at(window, row)
        {
            let text = tooltip_text(&offer.name(items, naming, messages), offer, 1, false, unit.1);
            let place = [pointer.0[0] + 12.0, (pointer.0[1] - 24.0).max(4.0)];
            window::tooltip(layer.window(), chrome, font, &text, place, inventory::name_color(&offer.described(), items));
        }
    }

    /// The right pane for an offer: picture, name, kind, description, ID, page and card slots.
    #[allow(clippy::too_many_arguments)]
    fn draw_info<'a>(
        &self,
        layer: &mut Layer<'a>,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        naming: inventory::Naming,
        messages: &[String],
        font: &Font,
        offer: &Offer,
        hit: Option<Hit>,
    ) {
        let tech = &glass.tech;
        let at = |local: [f32; 2]| self.frames[0].at(local);
        let info = items.get(&offer.item);
        if let Some(Some(picture)) = info.and_then(|info| icons.get(&cut_out_key(&iteminfo::picture_path(info, true)))) {
            let scale = ((PICTURE[2] - 10.0) / picture.size[0]).min((PICTURE[3] - 10.0) / picture.size[1]).min(1.0);
            let size = picture.size.map(|side| (side * scale).floor());
            let place = [0, 1].map(|axis| PICTURE[axis] + ((PICTURE[axis + 2] - size[axis]) * 0.5).floor());
            layer.sprites.push((picture, at(place), size));
        }
        let name = name_lines(font, &offer.name(items, naming, messages), NAME[2], 2);
        let top = NAME[1] + ((NAME[3] - name.len() as f32 * LINE) * 0.5).floor();
        for (row, line) in name.into_iter().enumerate() {
            glass::shadowed(layer, line, at([NAME[0], top + row as f32 * LINE]), GOLD_TEXT, true);
        }
        let shown = Shown { location: offer.location, ..Shown::of(&offer.described()) };
        let (category, lines) = self.about(&shown, items, font);
        let place = places(offer.location & COSTUMES);
        let tag = if place.is_empty() { category.subtitle } else { format!("COSTUME • {place}") };
        let tag_width = font.ui_bold_width(&tag).ceil() + 16.0;
        tech.tag_pill.draw(layer, at(TAG), [tag_width, TAG_HEIGHT]);
        let tag_at = glass::centred_text(font, at(TAG), [tag_width, TAG_HEIGHT], &tag, true);
        glass::shadowed(layer, tag, tag_at, category.badge_color, true);

        if let Some(fitting) = &self.fitting {
            fitting.lines.set(lines.len());
        }
        let bar = self.info_bar();
        for (row, line) in lines.iter().skip(bar.first).take(ABOUT_LINES).enumerate() {
            let [mut x, y] = [ABOUT[0], ABOUT[1] + row as f32 * LINE];
            if iteminfo::is_separator_line(line) {
                layer.sprites.push((&glass.divider, at([x, y + LINE * 0.5]), [ABOUT_WIDTH, 1.0]));
                continue;
            }
            for (colour, text, _) in line {
                let colour = if *colour == [0; 3] { MUTED } else { glass::adapt_text_color(*colour) };
                glass::shadowed(layer, text.clone(), at([x, y]), colour, false);
                x += font.width(text).round();
            }
        }
        glass::draw_scroll_bar(layer, glass, &bar);

        tech.draw_diamond_divider(layer, at([ABOUT[0], RULE_Y]), PICTURE[2]);
        let label = "Item ID: ";
        glass::shadowed(layer, label.to_owned(), at(ID_AT), MUTED, false);
        glass::shadowed(layer, offer.item.to_string(), at([ID_AT[0] + font.width(label).ceil(), ID_AT[1]]), TEXT, false);
        if self.selected[0].is_some() {
            let width = font.width(PAGE_WORDS).ceil();
            let place = [PAGE[0] + PAGE[2] - width, ID_AT[1]];
            glass::shadowed(layer, PAGE_WORDS.to_owned(), at(place), if hit == Some(Hit::Page) { GOLD_TEXT } else { [0x76, 0xD8, 0xFF] }, false);
            layer.sprites.push((&tech.line_cyan, at([place[0], place[1] + font.line_height() - 1.0]), [width, 1.0]));
        }
        let slots = info.map_or(0, |info| usize::from(info.slots));
        for cell in 0..4 {
            let place = [CELL[0] + cell as f32 * CELL_STEP, CELL[1]];
            glass.slot.draw(layer, at(place), extent(CELL));
            let text_at = glass::centred_text(font, at(place), extent(CELL), "◇", false);
            glass::shadowed(layer, "◇".to_owned(), text_at, if cell < slots { GOLD_TEXT } else { [0x34, 0x46, 0x60] }, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN_HAT: (u32, u16) = (0x0100, 5);

    fn offer(item: u32, location: u32, view: u16) -> Offer {
        Offer { item, price: 70, listed: 100, kind: ITEM_ARMOR, identified: true, location, view, ..Offer::default() }
    }

    /// Twelve costumes: 1 upper, 2 middle, 3 a garment, 4 upper and middle, 5 lower, then uppers.
    fn costume_shop() -> Shop {
        window::TEST_GLASS.set(true);
        let places = [0x0400, 0x0800, 0x2000, 0x0C00, 0x1000];
        let offers = (0..12).map(|index| offer(20_001 + index, places.get(index as usize).copied().unwrap_or(0x0400), 11 + index as u16)).collect();
        let mut shop = Shop::new(false, offers);
        shop.look_over(&HashMap::new());
        shop
    }

    fn middle([x, y, width, height]: Rect) -> [f32; 2] {
        [x + width / 2.0, y + height / 2.0]
    }

    #[test]
    fn only_a_shop_of_costumes_gets_the_fitting_room() {
        let mut shop = costume_shop();
        assert!(shop.is_fitting());
        // In the classic look it's the game's two windows.
        window::TEST_GLASS.set(false);
        assert!(!shop.is_fitting() && shop.feet().is_none());
        assert_eq!((shop.height(0), shop.height(1)), (312.0, 152.0));
        window::TEST_GLASS.set(true);
        assert_eq!((shop.height(0), shop.height(1)), (SIZE[1], 0.0));
        // Half is enough, less isn't; the item table's flag counts too.
        let fits = |shop: &mut Shop, items: &HashMap<u32, ItemInfo>| {
            shop.look_over(items);
            shop.is_fitting()
        };
        let mixed = |costumes: usize| (0..4).map(|index| offer(index as u32 + 1, if index < costumes { 0x0400 } else { 0x0100 }, 1)).collect::<Vec<_>>();
        let none = HashMap::new();
        assert!(fits(&mut Shop::new(false, mixed(2)), &none));
        assert!(!fits(&mut Shop::new(false, mixed(1)), &none));
        assert!(!fits(&mut Shop::new(false, Vec::new()), &none));
        let flagged = HashMap::from([(4, ItemInfo { costume: true, ..Default::default() })]);
        let mut unsaid = mixed(1);
        unsaid[3].location = 0;
        assert!(fits(&mut Shop::new(false, unsaid), &flagged));
        // Shadow equipment has the flag and is worn elsewhere.
        assert!(!fits(&mut Shop::new(false, vec![offer(4, 0x0004_0000, 0)]), &flagged));
        // Never when selling, or in a player's shop, a buying store, a market or a barter.
        assert!(!fits(&mut Shop::new(true, mixed(4)), &none));
        assert!(!fits(&mut Shop::from_vendor(1, 2, String::new(), mixed(4)), &none));
        for kind in [MarketKind::Market, MarketKind::Barter, MarketKind::Expanded] {
            let mut market = Shop::new(false, mixed(4));
            market.market = Some(kind);
            assert!(!fits(&mut market, &none));
        }
        let mut store = Shop::new(false, mixed(4));
        store.buying_store = Some((1, 2, 3));
        assert!(!fits(&mut store, &none));
        // It opens in the middle, and the other shops' place stays theirs.
        let mut places = FIRST_PLACES;
        places[0] = [600.0, 90.0];
        shop.apply_places(&places);
        assert_eq!(shop.frames[0].position, [62.0, 134.0]);
        shop.keep_places(&mut places);
        assert_eq!(places[0], [600.0, 90.0]);
    }

    #[test]
    fn costumes_cost_vigrid_points_whatever_zeny_is_carried() {
        let mut shop = costume_shop();
        shop.zeny = 0;
        assert_eq!(shop.units(), ("VP", "VP"));
        assert_eq!(shop.add_checked(0, 1), None);
        assert_eq!(shop.total(), 70);
        // Unless the server says it's zeny.
        shop.money = Some(Money::Zeny);
        assert_eq!(shop.units(), ("Z", "Zeny"));
        assert!(shop.add_checked(1, 1).is_some());
        shop.money = None;
        let messages: Vec<String> = (0..2400).map(|_| "Zeny".to_owned()).collect();
        assert_eq!(Confirm::new(shop, [1024.0, 768.0]).lines(&messages)[1], "70 VP");
    }

    #[test]
    fn the_server_says_what_a_shop_takes() {
        let answer = |money: &str| format!("[vgshop] npc=Vigrid%20Premium%20Shop shop=vds_refine map=amatsu x=239 y=252 currency={money} discount=0");
        assert_eq!(shop_money(&answer("vp")), Some(Some(Money::Vp)));
        assert_eq!(shop_money(&answer("zeny")), Some(Some(Money::Zeny)));
        assert_eq!(shop_money(&answer("script")), Some(Some(Money::Script)));
        assert_eq!(shop_money(&answer("market")), Some(None));
        assert_eq!(shop_money("[vgshop] none"), Some(None));
        assert_eq!(shop_money("Razi : [vgshop] currency=vp"), None);
        // A plain shop paid in points: its prices say so, and the zeny carried doesn't stop it.
        let mut shop = Shop::new(false, vec![offer(501, 0, 0)]);
        shop.zeny = 0;
        assert_eq!(shop.units(), ("Z", "Zeny"));
        assert!(shop.add_checked(0, 1).is_some());
        shop.money = Some(Money::Vp);
        assert_eq!((shop.units(), shop.add_checked(0, 1)), (("VP", "VP"), None));
    }

    #[test]
    fn a_dealer_says_the_points_held() {
        assert_eq!(points_said("Your Vigrid Point: 1200"), Some(1200));
        assert_eq!(points_said("I trade in Vigrid Point - you have ^0000CC1,234^000000."), Some(1234));
        assert_eq!(points_said("Listed prices are in Vigrid Point."), None);
        assert_eq!(points_said("Your Vigrid Point balance changed. Nothing was charged."), None);
        let mut shop = costume_shop();
        assert_eq!(shop.vp_held(), None);
        shop.vp = Some(100);
        shop.add_checked(0, 1);
        assert_eq!(shop.vp_held(), Some(("You have: 100 VP".to_owned(), false)));
        shop.add_checked(1, 1);
        assert!(shop.vp_held().unwrap().1);
        // Not in a shop that takes zeny.
        shop.money = Some(Money::Zeny);
        assert_eq!(shop.vp_held(), None);
    }

    #[test]
    fn works_out_the_discount_all_prices_share() {
        let priced = |prices: &[(u32, u32)]| prices.iter().map(|&(listed, price)| Offer { listed, price, ..Offer::default() }).collect::<Vec<_>>();
        assert_eq!(shared_discount(&priced(&[(100, 70), (150, 105)])), Some(30));
        // The fraction of a zeny is dropped; a free or a one-zeny thing fits any discount.
        assert_eq!(shared_discount(&priced(&[(1999, 1519), (15, 11), (3, 2), (1, 1), (0, 0)])), Some(24));
        assert_eq!(shared_discount(&priced(&[(100, 70), (150, 150)])), None);
        assert_eq!(shared_discount(&priced(&[(100, 70), (200, 100)])), None);
        assert_eq!(shared_discount(&priced(&[(100, 100), (150, 150)])), None);
        assert_eq!(shared_discount(&priced(&[(100, 120)])), None);
        assert_eq!(shared_discount(&priced(&[(u32::MAX, u32::MAX / 2)])), Some(50));
        assert_eq!(shared_discount(&[]), None);
    }

    #[test]
    fn dresses_the_figure_in_the_pick_and_the_deal() {
        let mut shop = costume_shop();
        let base = Look { hair: 3, weapon: 1101, ..Look::default() };
        let look = |shop: &Shop, own: &[(u32, u16)]| {
            let look = shop.fitted(&base, own);
            assert_eq!((look.hair, look.weapon), (3, 0));
            [look.head_top, look.head_mid, look.head_bottom, look.robe]
        };
        // Its own clothes: a costume over the ordinary piece of its slot.
        assert_eq!(look(&shop, &[OWN_HAT]), [5, 0, 0, 0]);
        let own = [OWN_HAT, (0x0400, 90), (0x2000, 91)];
        assert_eq!(look(&shop, &own), [90, 0, 0, 91]);
        // The picked upper, then a garment, each alone with what's worn.
        shop.click(Hit::Row(0, 0));
        assert_eq!(look(&shop, &own), [11, 0, 0, 91]);
        shop.click(Hit::Row(0, 2));
        assert_eq!(look(&shop, &own), [90, 0, 0, 13]);
        // What's in the deal stays on; the later one wins a slot, and the picked one over both.
        shop.add(0, 1);
        shop.add(5, 1);
        shop.add(1, 1);
        shop.add(4, 1);
        assert_eq!(look(&shop, &own), [16, 12, 15, 91]);
        shop.click(Hit::Row(1, 0));
        assert_eq!((shop.selected, look(&shop, &own)), ([Some(0), Some(0)], [11, 12, 15, 91]));
        // One headgear over two slots takes both off, shown in the higher.
        shop.click(Hit::Row(0, 3));
        assert_eq!(look(&shop, &own), [14, 0, 15, 91]);
        // One slot of it taken by a later piece: it comes off whole, and the own hat is back.
        shop.take_out(0, 1);
        shop.take_out(0, 1);
        shop.take_out(0, 1);
        shop.add(3, 1);
        shop.click(Hit::Row(0, 1));
        assert_eq!(look(&shop, &[OWN_HAT]), [5, 12, 15, 0]);
        // CLEAR: the own clothes again, the deal as it was, until the next pick.
        shop.click(Hit::FitClear);
        assert_eq!((look(&shop, &own), shop.selected, shop.deal.clone()), ([90, 0, 0, 91], [None; 2], vec![(4, 1), (3, 1)]));
        shop.click(Hit::Row(0, 2));
        assert_eq!(look(&shop, &own), [14, 0, 15, 13]);
    }

    #[test]
    fn turns_the_figure_both_ways() {
        let mut shop = costume_shop();
        shop.click(Hit::Turn(false));
        assert_eq!(shop.direction(), 7);
        shop.click(Hit::Turn(true));
        shop.click(Hit::Turn(true));
        assert_eq!(shop.direction(), 1);
    }

    #[test]
    fn every_control_and_row_is_hit_where_its_drawn() {
        let mut shop = costume_shop();
        for row in 0..4 {
            shop.add(row, 1);
        }
        shop.search = "20".into();
        shop.filtered = (0..12).collect();
        shop.scroll = [2, 1];
        shop.fitting.as_ref().unwrap().lines.set(14);
        let [x, y] = shop.frames[0].position;
        assert!(x >= 0.0 && y >= 0.0 && x + SIZE[0] <= 1024.0 && y + SIZE[1] <= 768.0);
        let within = |[left, top, width, height]: Rect| {
            assert!([left, top, width, height].iter().all(|side| side.fract() == 0.0), "whole numbers");
            assert!(left >= x && top >= y && left + width <= x + SIZE[0] && top + height <= y + SIZE[1]);
        };
        let boxes = shop.button_boxes();
        let names: Vec<_> = boxes.iter().map(|&(name, _)| name).collect();
        assert!(["shop_deal", "shop_cancel", "shop_turn_left", "shop_turn_right", "shop_fit_clear", "shop_item_page"].iter().all(|name| names.contains(name)));
        for (hit, name, area) in shop.controls() {
            let area = shop.on_screen(area);
            within(area);
            assert!(boxes.contains(&(name, area)));
            // The search box's middle is its own: the clear button and the discount are at its end.
            assert_eq!(shop.hit(middle(area)), Some(hit), "{name}");
            // Its corners too, but for the search box's under those.
            assert_eq!(shop.hit([area[0], area[1]]), Some(hit), "{name}");
        }
        // Nine goods from the third and three deal rows from the second, none on another.
        let rows = shop.row_boxes();
        assert_eq!((rows.len(), rows[0].0), (9, 20_003));
        for (slot, &(item, area)) in rows.iter().enumerate() {
            within(area);
            for point in [[area[0], area[1]], middle(area), [area[0] + area[2] - 1.0, area[1] + area[3] - 1.0]] {
                let hit = shop.hit(point);
                assert_eq!(hit, Some(Hit::Row(0, slot + 2)));
                assert_eq!(shop.offer_at(0, slot + 2).unwrap().item, item);
            }
        }
        for slot in 0..DEAL_ROWS {
            let area = shop.on_screen(deal_row(slot));
            within(area);
            assert_eq!(shop.hit(middle(area)), Some(Hit::Row(1, slot + 1)));
        }
        // The scroll bars take their own presses, and the wheel moves the list or the text under it.
        for (bar, pane) in [(shop.bar(0), 0), (shop.bar(1), 1), (shop.info_bar(), 0)] {
            for area in bar.boxes().unwrap() {
                within(area);
                assert_eq!(shop.hit(middle(area)), Some(Hit::Window(pane)));
            }
        }
        let [first, second, info] = [shop.bar(0), shop.bar(1), shop.info_bar()].map(|bar| middle(bar.boxes().unwrap()[0]));
        assert!(shop.press_bar(first) && shop.press_bar(second));
        assert_eq!(shop.scrolls(), [1, 0]);
        let down = middle(shop.info_bar().boxes().unwrap()[1]);
        assert!(shop.press_bar(down) && shop.info_bar().first == 1);
        assert!(shop.press_bar(info) && shop.info_bar().first == 0);
        shop.scroll_by(info, 5);
        assert_eq!((shop.info_bar().first, shop.scrolls()), (4, [1, 0]));
        let thumb = middle(shop.info_bar().boxes().unwrap()[2]);
        assert!(shop.press_bar(thumb));
        shop.drag_to([thumb[0], thumb[1] - 200.0]);
        assert_eq!(shop.info_bar().first, 0);
        assert!(shop.stop_resize() && !shop.stop_resize());
        // Dropped on the fitting room it's for the deal, on the goods or the description it isn't.
        let pane = |local: [f32; 2]| shop.window_at(shop.frames[0].at(local));
        assert_eq!([[100.0, 200.0], [450.0, 150.0], [450.0, 350.0], [700.0, 300.0]].map(pane), [Some(0), Some(1), Some(1), Some(0)]);
        // The title's buttons are where the frame draws them; rolled up, only the header is left.
        let title = glass::tech_title_buttons(SIZE[0]).map(|area| middle(shop.on_screen(area)));
        assert_eq!(title.map(|at| shop.hit(at)), [Some(Hit::Title(0, TitleHit::Minimize)), Some(Hit::Title(0, TitleHit::Close))]);
        assert_eq!(shop.hit([x + 400.0, y + 20.0]), Some(Hit::Title(0, TitleHit::Title)));
        shop.click(Hit::Title(0, TitleHit::Minimize));
        assert!(shop.button_boxes().is_empty() && shop.row_boxes().is_empty() && shop.hit([x + 100.0, y + 200.0]).is_none());
    }

    #[test]
    fn describes_the_picked_offer_and_opens_its_page() {
        let mut shop = costume_shop();
        let shown = |shop: &Shop, hit| shop.described_offer(hit).map(|offer| offer.item);
        assert_eq!((shown(&shop, None), shown(&shop, Some(Hit::Row(0, 6)))), (None, Some(20_007)));
        assert_eq!(shop.click(Hit::Page), None);
        shop.click(Hit::Row(0, 2));
        assert_eq!(shown(&shop, Some(Hit::Row(0, 6))), Some(20_003));
        let address = "https://www.divine-pride.net/database/item/20003";
        assert_eq!(shop.click(Hit::Page), Some(Action::Page(address.into())));
        assert_eq!(crate::links::page(address), Some(address));
        assert_eq!([0x0400, 0x0C00, 0x2000, 0x0002].map(places), ["UPPER", "UPPER/MIDDLE", "GARMENT", ""]);
        // A double click still moves an offer in and out of the deal.
        shop.click(Hit::Row(0, 2));
        assert_eq!(shop.deal, [(2, 1)]);
        shop.click(Hit::Row(1, 0));
        shop.click(Hit::Row(1, 0));
        assert!(shop.deal.is_empty());
    }

    #[test]
    fn asks_only_for_the_icons_on_screen() {
        let mut shop = costume_shop();
        let items: HashMap<u32, ItemInfo> = (20_001..20_013).map(|id| (id, ItemInfo { resource: id.to_string(), ..Default::default() })).collect();
        shop.add(11, 1);
        let icons = shop.icons(&items);
        assert_eq!(icons.len(), GOODS_ROWS + 1);
        assert!(icons.last().unwrap().contains("20012"));
    }

    #[test]
    fn long_names_take_two_lines() {
        let font = Font::load();
        let lines = name_lines(&font, "Costume Extraordinarily Long Raspberry Mousse Hat Of The Abyss", 110.0, 2);
        assert!(lines.len() == 2 && lines[1].ends_with("...") && lines.iter().all(|line| font.ui_bold_width(line) <= 110.0));
        assert_eq!(name_lines(&font, "Rose", 110.0, 2), ["Rose"]);
    }
}
