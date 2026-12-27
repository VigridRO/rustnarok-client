//! The Cash Shop in the Glass look: its banner, the tabs, a page of goods, and the list being bought with its points.

use std::collections::HashMap;

use image::RgbaImage;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use super::{CashShop, Field, GOOD_COLUMNS, Hit, PAGE, TAB_MESSAGES, WHITE};
use crate::glass::{self, Assets, CASH_BANNER, CASH_CARD, CASH_LINE, CASH_SHOWCASE, CashTier, DISABLED, GOLD_TEXT, MUTED, TEXT, shadowed};
use crate::iteminfo::picture_path;
use crate::render::Texture;
use crate::shop::group;
use crate::window::{self, Chrome, TitleHit};
use crate::{Layer, contains, inventory, offset};

pub const WIDTH: f32 = 860.0;
pub const HEIGHT: f32 = 612.0;
const HEADER: f32 = 34.0;
const SPLIT: f32 = 606.0;
const TITLE_BUTTONS: [[f32; 4]; 2] = [[WIDTH - 45.0, 9.0, 15.0, 15.0], [WIDTH - 25.0, 9.0, 15.0, 15.0]];

// The goods' side.
const BANNER: [f32; 2] = [18.0, 46.0];
const TABS: [f32; 2] = [18.0, 246.0];
const TAB: [f32; 2] = [60.0, 28.0];
const TAB_STEP: f32 = 64.0;
const GOODS: [f32; 2] = [18.0, 284.0];
const GOOD_STEP: [f32; 2] = [194.0, 94.0];
/// In a card: its picture's box and its button.
const SHOWCASE: [f32; 2] = [9.0, 10.0];
const BUY_ONE: [f32; 4] = [83.0, 58.0, 92.0, 20.0];
const SEARCH: [f32; 4] = [18.0, 568.0, 184.0, 28.0];
const LENS: [f32; 4] = [18.0, 568.0, 28.0, 28.0];
/// First, previous, next, last.
const ARROWS: [[f32; 4]; 4] = [[226.0, 571.0, 22.0, 22.0], [250.0, 571.0, 22.0, 22.0], [336.0, 571.0, 22.0, 22.0], [360.0, 571.0, 22.0, 22.0]];
const REFRESH: [f32; 4] = [498.0, 568.0, 92.0, 28.0];

// The list's side.
const LIST: f32 = 622.0;
const LIST_W: f32 = CASH_LINE[0];
const WALLET: [f32; 4] = [LIST, 70.0, LIST_W, 52.0];
const CHARGE: [f32; 4] = [LIST + LIST_W - 90.0, 83.0, 80.0, 26.0];
const LINES: f32 = 130.0;
const LINE_STEP: f32 = 60.0;
pub const CART_ROWS: usize = 6;
const LINES_H: f32 = LINE_STEP * CART_ROWS as f32 - 12.0;
const BAR: [f32; 4] = [LIST + LIST_W + 4.0, LINES, 4.0, LINES_H];
/// In a line: fewer, more, and off the list.
const LESS: [f32; 4] = [50.0, 26.0, 16.0, 16.0];
const MORE: [f32; 4] = [90.0, 26.0, 16.0, 16.0];
const REMOVE: [f32; 4] = [LIST_W - 20.0, 3.0, 16.0, 16.0];
const POINTS: [f32; 4] = [LIST, 486.0, LIST_W, 62.0];
const BUY: [f32; 4] = [LIST, 558.0, LIST_W, 38.0];

const TITLE: &str = "VIGRID CASH SHOP";
/// The banner's title, in pixels.
const TITLE_SIZE: f32 = 24.0;
const GLYPHS: [&str; 9] = ["N", "★", "NEW", "RENT", "GEAR", "BUFF", "USE", "ETC", "%"];
/// What the banner says under its title, by tab.
const TAGLINES: [&str; 9] = [
    "Fresh Arrivals",
    "Popular Picks",
    "Limited-Time Goods",
    "Rental Equipment",
    "Permanent Equipment",
    "Scrolls & Buffs",
    "Everyday Consumables",
    "Enhance & Refine Supplies",
    "Special Discounts",
];
/// How long one of the skin's own banners stays, and how long it takes to go, in seconds.
const BANNER_STAY: f32 = 8.0;
const BANNER_GO: f32 = 0.6;

/// Which of `count` banners shows `seconds` after the shop opened, and how far it's gone, 0 to 1.
fn banner_turn(seconds: f32, count: usize) -> (usize, f32) {
    if count < 2 {
        return (0, 0.0);
    }
    let turn = BANNER_STAY + BANNER_GO;
    let part = ((seconds % turn - BANNER_STAY) / BANNER_GO).clamp(0.0, 1.0);
    ((seconds / turn) as usize % count, part * part * (3.0 - 2.0 * part))
}

/// The sides a good's picture is made at: on its card and on the list.
const PICTURES: [u32; 2] = [58, 34];

/// What a good's name says of it: a premium one (HD, a package) is crimson, an enriched one violet.
fn tier(name: &str) -> CashTier {
    let has = |wanted: &str| name.split(|letter: char| !letter.is_alphanumeric()).any(|word| word.eq_ignore_ascii_case(wanted));
    if has("HD") || has("Package") {
        CashTier::Crimson
    } else if has("Enriched") {
        CashTier::Violet
    } else {
        CashTier::Silver
    }
}

fn picture_key(item: u32, side: u32) -> String {
    format!("cash shop:{side}:{item}")
}

fn title_key(font: &Font) -> String {
    format!("cash shop title:{}", font.name())
}

pub fn good_at(cell: usize) -> [f32; 2] {
    offset(GOODS, [(cell % GOOD_COLUMNS) as f32 * GOOD_STEP[0], (cell / GOOD_COLUMNS) as f32 * GOOD_STEP[1]])
}

pub fn line_at(row: usize) -> [f32; 2] {
    [LIST, LINES + row as f32 * LINE_STEP]
}

/// A box inside a card or a line, by the window's corner.
fn inside(corner: [f32; 2], [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [corner[0] + x, corner[1] + y, w, h]
}

/// The pictures of `items` still to make, by what `draw` looks them up by; `loaded` says which are there.
pub fn make_pictures(
    shop: &CashShop,
    items: &HashMap<u32, ItemInfo>,
    font: &Font,
    images: &mut HashMap<String, Option<Texture>>,
    source: (&crate::render::Gpu, &rustnarok_client::grf::Grf),
) {
    let (gpu, grf) = source;
    let hd = |image: RgbaImage| gpu.texture_hd(&image, 2.0);
    images.entry(title_key(font)).or_insert_with(|| Some(hd(glass::gold_title(font, TITLE, TITLE_SIZE))));
    let goods = shop.shown().into_iter().map(|line| (line.0, PICTURES[0]));
    let lines = shop.cart.iter().map(|line| (line.0, PICTURES[1]));
    for (item, side) in goods.chain(lines) {
        images.entry(picture_key(item, side)).or_insert_with(|| {
            let picture = glass::painted_item(grf, item, &picture_path(items.get(&item)?, true))?;
            glass::on_paper(&picture, [side, side]).map(hd)
        });
    }
}

impl CashShop {
    /// Every place that takes a press, in the order they're looked at, by the window's corner.
    fn glass_places(&self) -> Vec<(Hit, [f32; 4])> {
        let mut places = vec![(Hit::Title(TitleHit::Minimize), TITLE_BUTTONS[0]), (Hit::Title(TitleHit::Close), TITLE_BUTTONS[1])];
        if self.frame.minimized {
            return places;
        }
        places.extend((0..self.tabs.len()).map(|tab| (Hit::Tab(tab), inside([TABS[0] + tab as f32 * TAB_STEP, TABS[1]], [0.0, 0.0, TAB[0], TAB[1]]))));
        places.extend((0..self.shown().len()).map(|cell| (Hit::Add(cell), inside(good_at(cell), BUY_ONE))));
        places.extend(ARROWS.into_iter().enumerate().map(|(arrow, area)| (Hit::Arrow(arrow), area)));
        for row in 0..self.cart.len().saturating_sub(self.cart_scroll).min(CART_ROWS) {
            let line = row + self.cart_scroll;
            let hits = [(Hit::CartRemove(line), REMOVE), (Hit::CartAmount(line, false), LESS), (Hit::CartAmount(line, true), MORE)];
            places.extend(hits.map(|(hit, area)| (hit, inside(line_at(row), area))));
        }
        if self.cart_most() > 0 {
            // The bar's upper and lower halves, wider than it looks.
            let half = [BAR[0] - 3.0, BAR[1], BAR[2] + 6.0, BAR[3] * 0.5];
            places.extend([(Hit::CartScroll(false), half), (Hit::CartScroll(true), [half[0], half[1] + half[3], half[2], half[3]])]);
        }
        if !self.typed_search.trim().is_empty() {
            places.push((Hit::Search, LENS));
        }
        places.extend([(Hit::SearchField, SEARCH), (Hit::Refresh, REFRESH), (Hit::Charge, CHARGE), (Hit::Buy, BUY)]);
        places
    }

    pub(super) fn glass_hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = offset(cursor, self.frame.position.map(|side| -side));
        let height = if self.frame.minimized { HEADER } else { HEIGHT };
        if !self.frame.open || !contains([0.0; 2], [WIDTH, height], local) {
            return None;
        }
        let place = self.glass_places().into_iter().find(|&(_, [x, y, w, h])| contains([x, y], [w, h], local));
        let rest = if local[1] < HEADER { Hit::Title(TitleHit::Title) } else { Hit::Window };
        Some(place.map_or(rest, |(hit, _)| hit))
    }

    /// Whether the pointer is over the lines being bought, which the wheel scrolls.
    pub(super) fn glass_over_lines(&self, cursor: [f32; 2]) -> bool {
        self.frame.open && !self.frame.minimized && contains(self.frame.at([LIST, LINES]), [WIDTH - LIST, LINES_H], cursor)
    }

    /// The buttons the test driver presses, by name.
    pub(super) fn glass_buttons(&self) -> Vec<(String, [f32; 4])> {
        let name = |hit: Hit| {
            Some(match hit {
                Hit::Title(TitleHit::Minimize) => "minimize".to_owned(),
                Hit::Title(TitleHit::Close) => "close".to_owned(),
                Hit::Tab(tab) => format!("tab_{tab}"),
                Hit::Arrow(arrow) => ["first", "previous", "next", "last"][arrow].to_owned(),
                Hit::CartRemove(line) => format!("remove_{line}"),
                Hit::CartAmount(line, more) => format!("{}_{line}", if more { "more" } else { "less" }),
                Hit::CartScroll(down) => if down { "down" } else { "up" }.to_owned(),
                Hit::Search => "find".to_owned(),
                Hit::SearchField => "search".to_owned(),
                Hit::Refresh => "refresh".to_owned(),
                Hit::Charge => "charge".to_owned(),
                Hit::Buy => "buy".to_owned(),
                Hit::Add(_) | Hit::FreeSpend | Hit::Title(_) | Hit::Window => return None,
            })
        };
        let screen = |[x, y, w, h]: [f32; 4]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        self.glass_places().into_iter().filter_map(|(hit, area)| Some((format!("cashshop_{}", name(hit)?), screen(area)))).collect()
    }

    /// Each good on the page with its button.
    pub(super) fn glass_goods(&self) -> Vec<(u32, [f32; 4])> {
        if self.frame.minimized {
            return Vec::new();
        }
        let area = |cell: usize| {
            let [x, y, w, h] = inside(good_at(cell), BUY_ONE);
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        self.shown().iter().enumerate().map(|(cell, good)| (good.0, area(cell))).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a Assets,
        images: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        messages: &[String],
        font: &Font,
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        if !self.frame.open {
            return;
        }
        let pen = Pen { shop: self, glass, images, items, messages, font, chrome, cursor: pointer.0, hit: self.hit(pointer.0), caret };
        pen.frame(layer);
        if self.frame.minimized {
            return;
        }
        pen.banner(layer);
        pen.tabs(layer, tooltip);
        pen.goods(layer, tooltip);
        pen.toolbar(layer);
        pen.wallet(layer, tooltip);
        pen.lines(layer, tooltip);
        pen.points(layer);
    }
}

/// What drawing the window needs, whichever part.
struct Pen<'a, 'b> {
    shop: &'b CashShop,
    glass: &'a Assets,
    images: &'a HashMap<String, Option<Texture>>,
    items: &'b HashMap<u32, ItemInfo>,
    messages: &'b [String],
    font: &'b Font,
    chrome: &'a Chrome,
    cursor: [f32; 2],
    hit: Option<Hit>,
    caret: bool,
}

impl<'a> Pen<'a, '_> {
    fn at(&self, local: [f32; 2]) -> [f32; 2] {
        self.shop.frame.at(local)
    }

    fn on(&self, target: Hit) -> bool {
        self.hit == Some(target)
    }

    fn put(&self, layer: &mut Layer<'a>, texture: &'a Texture, place: [f32; 2]) {
        layer.sprites.push((texture, self.at(place), texture.size));
    }

    /// A picture in the middle of a box, no larger than `most`.
    fn middle(&self, layer: &mut Layer<'a>, texture: &'a Texture, [x, y, w, h]: [f32; 4], most: f32) {
        let part = (most / texture.size[0].max(texture.size[1]).max(1.0)).min(1.0);
        let size = texture.size.map(|side| side * part);
        layer.sprites.push((texture, self.at([x + ((w - size[0]) * 0.5).floor(), y + ((h - size[1]) * 0.5).floor()]), size));
    }

    fn write(&self, layer: &mut Layer<'a>, text: &str, place: [f32; 2], color: [u8; 3], bold: bool) {
        shadowed(layer, text.to_owned(), self.at(place), color, bold);
    }

    /// Text in the middle of a box.
    fn label(&self, layer: &mut Layer<'a>, text: &str, [x, y, w, h]: [f32; 4], color: [u8; 3], bold: bool) {
        self.write(layer, text, glass::centred_text(self.font, [x, y], [w, h], text, bold), color, bold);
    }

    /// Text that ends at `right`.
    fn ending(&self, layer: &mut Layer<'a>, text: &str, [right, y]: [f32; 2], color: [u8; 3], bold: bool) {
        self.write(layer, text, [right - self.font.label_width(text, bold), y], color, bold);
    }

    /// The blue button with its words, and an icon before them.
    fn button(&self, layer: &mut Layer<'a>, target: Hit, area: [f32; 4], words: &str, icon: Option<&'a Texture>, enabled: bool) {
        let [x, y, w, h] = area;
        let lit = self.on(target) && enabled;
        let skin = if enabled { &self.glass.tech.btn_primary } else { &self.glass.tech.btn_secondary };
        skin[usize::from(lit)].draw(layer, self.at([x, y]), [w, h]);
        self.words(layer, area, words, icon, if enabled { WHITE } else { DISABLED });
    }

    fn words(&self, layer: &mut Layer<'a>, [x, y, w, h]: [f32; 4], words: &str, icon: Option<&'a Texture>, color: [u8; 3]) {
        let before = icon.map_or(0.0, |icon| icon.size[0] + 6.0);
        let left = x + ((w - before - self.font.ui_bold_width(words)) * 0.5).floor();
        if let Some(icon) = icon {
            self.put(layer, icon, [left, y + ((h - icon.size[1]) * 0.5).floor()]);
        }
        self.write(layer, words, [left + before, y + ((h - self.font.line_height()) * 0.5).floor()], color, true);
    }

    fn tip(&self, tooltip: &mut Layer<'a>, text: &str, [x, y]: [f32; 2]) {
        window::tooltip(tooltip, self.chrome, self.font, text, self.at([x, y - 22.0]), WHITE);
    }

    fn picture(&self, item: u32, side: u32) -> Option<&'a Texture> {
        self.images.get(&picture_key(item, side)).and_then(Option::as_ref)
    }

    fn frame(&self, layer: &mut Layer<'a>) {
        let (tech, font) = (&self.glass.tech, self.font);
        let height = if self.shop.frame.minimized { HEADER } else { HEIGHT };
        tech.panel.draw(layer, self.at([0.0; 2]), [WIDTH, height]);
        layer.sprites.push((&tech.header_tint, self.at([6.0, 4.0]), [WIDTH - 12.0, HEADER - 4.0]));
        layer.sprites.push((&tech.cyan_accent, self.at([220.0, 0.0]), [160.0, 2.0]));
        let [left, mid, right] = &tech.banner;
        let words = "CASH SHOP";
        let across = font.ui_bold_width(words).ceil() + 14.0;
        self.put(layer, left, [0.0; 2]);
        layer.sprites.push((mid, self.at([left.size[0], 0.0]), [across, mid.size[1]]));
        self.put(layer, right, [left.size[0] + across, 0.0]);
        self.write(layer, words, [left.size[0] + 6.0, ((HEADER - font.line_height()) * 0.5).floor()], GOLD_TEXT, true);
        for ([x, y, w, h], hit) in TITLE_BUTTONS.into_iter().zip([TitleHit::Minimize, TitleHit::Close]) {
            glass::draw_title_button(layer, self.glass, self.at([x, y]), [w, h], hit == TitleHit::Close, self.on(Hit::Title(hit)));
        }
        if !self.shop.frame.minimized {
            layer.sprites.push((&tech.rule_line, self.at([SPLIT, 50.0]), [1.0, HEIGHT - 70.0]));
            for y in [46.0, HEIGHT - 23.0] {
                self.put(layer, &self.glass.db.diamond, [SPLIT - 3.0, y]);
            }
        }
    }

    /// The skin's own pictures have their title in them; the one drawn here gets its words.
    fn banner(&self, layer: &mut Layer<'a>) {
        let [w, h] = CASH_BANNER;
        let own = &self.glass.cash.own_banners;
        if !own.is_empty() {
            let (at, gone) = banner_turn(crate::control::now().saturating_duration_since(self.shop.opened).as_secs_f32(), own.len());
            if gone == 0.0 {
                return self.put(layer, &own[at], BANNER);
            }
            // It goes out on the left, the next one after it.
            let [x, y] = self.at(BANNER);
            layer.clipped(Some([x, y, w, h]));
            self.put(layer, &own[at], [BANNER[0] - w * gone, BANNER[1]]);
            self.put(layer, &own[(at + 1) % own.len()], [BANNER[0] + w * (1.0 - gone), BANNER[1]]);
            layer.clipped(None);
            return;
        }
        self.put(layer, &self.glass.cash.banner, BANNER);
        let badge = "SPECIAL OFFER";
        let across = self.font.ui_bold_width(badge).ceil() + 24.0;
        let area = [BANNER[0] + ((w - across) * 0.5).floor(), BANNER[1] + 57.0, across, 19.0];
        self.glass.item_card.pill([0xF6, 0xCE, 0x72]).draw(layer, self.at([area[0], area[1]]), [area[2], area[3]]);
        self.label(layer, badge, area, GOLD_TEXT, true);
        match self.images.get(&title_key(self.font)).and_then(Option::as_ref) {
            Some(title) => self.put(layer, title, [BANNER[0] + ((w - title.size[0]) * 0.5).floor(), BANNER[1] + 80.0]),
            None => self.label(layer, TITLE, [BANNER[0], BANNER[1] + 80.0, w, 30.0], GOLD_TEXT, true),
        }
        let words = if self.shop.found.is_some() { "Search Results" } else { TAGLINES[self.shop.selected_tab.min(TAGLINES.len() - 1)] };
        self.label(layer, words, [BANNER[0], BANNER[1] + 114.0, w, 16.0], [0xD6, 0xD0, 0xF0], false);
    }

    fn tabs(&self, layer: &mut Layer<'a>, tooltip: &mut Layer<'a>) {
        let tech = &self.glass.tech;
        for (tab, goods) in self.shop.tabs.iter().enumerate().take(GLYPHS.len()) {
            let area = [TABS[0] + tab as f32 * TAB_STEP, TABS[1], TAB[0], TAB[1]];
            let corner = self.at([area[0], area[1]]);
            let hovered = self.on(Hit::Tab(tab));
            let open = tab == self.shop.selected_tab && self.shop.found.is_none();
            let color = if open {
                self.glass.draw_glow(layer, corner, TAB);
                tech.btn_primary[1].draw(layer, corner, TAB);
                self.put(layer, &tech.dot_cyan, [area[0] + ((TAB[0] - tech.dot_cyan.size[0]) * 0.5).floor(), area[1] - (tech.dot_cyan.size[1] * 0.5).floor()]);
                WHITE
            } else {
                (if hovered && !goods.is_empty() { &tech.tab_gold } else { &tech.tab_dark }).draw(layer, corner, TAB);
                match (goods.is_empty(), hovered) {
                    (true, _) => DISABLED,
                    (_, true) => GOLD_TEXT,
                    _ => TEXT,
                }
            };
            if GLYPHS[tab] == "★" {
                self.middle(layer, if goods.is_empty() { &self.glass.cash.star_off } else { &tech.icon_star }, area, 14.0);
            } else {
                self.label(layer, GLYPHS[tab], area, color, true);
            }
            if hovered {
                let name = self.messages.get(TAB_MESSAGES[tab]).map(|name| name.trim()).filter(|name| !name.is_empty()).unwrap_or(GLYPHS[tab]);
                self.tip(tooltip, name, [area[0], area[1]]);
            }
        }
    }

    fn goods(&self, layer: &mut Layer<'a>, tooltip: &mut Layer<'a>) {
        let shown = self.shop.shown();
        for cell in 0..PAGE {
            let corner = good_at(cell);
            let Some(&(item, price, _)) = shown.get(cell) else {
                self.put(layer, &self.glass.cash.no_good, corner);
                continue;
            };
            let hovered = contains(self.at(corner), CASH_CARD, self.cursor);
            (if hovered { &self.glass.slot_hover } else { &self.glass.tech.row_bar }).draw(layer, self.at(corner), CASH_CARD);
            let name = inventory::item_name(self.items, item, true, 0);
            let place = offset(corner, SHOWCASE);
            self.put(layer, self.glass.cash.showcase(tier(&name)), place);
            let picture = self.picture(item, PICTURES[0]).unwrap_or_else(|| self.glass.db.icon(glass::DbIcon::Gem));
            self.middle(layer, picture, [place[0], place[1], CASH_SHOWCASE, CASH_SHOWCASE], PICTURES[0] as f32);

            let left = corner[0] + BUY_ONE[0];
            let lines = window::wrap(self.font, &name, BUY_ONE[2] - 4.0, 2);
            // A short name stands a little lower, so it and its price fill the same room.
            let top = corner[1] + if lines.len() > 1 { 8.0 } else { 13.0 };
            for (row, line) in lines.iter().enumerate() {
                self.write(layer, &glass::fit_bold(self.font, line, BUY_ONE[2]), [left, top + row as f32 * 14.0], TEXT, true);
            }
            let price_y = corner[1] + if lines.len() > 1 { 39.0 } else { 36.0 };
            self.put(layer, &self.glass.cash.coin, [left, price_y + 1.0]);
            self.write(layer, &points(u64::from(price)), [left + 18.0, price_y], GOLD_TEXT, true);
            self.button(layer, Hit::Add(cell), inside(corner, BUY_ONE), "BUY", None, true);
            if hovered && !self.on(Hit::Add(cell)) {
                self.tip(tooltip, &name, corner);
            }
        }
    }

    fn toolbar(&self, layer: &mut Layer<'a>) {
        let (glass, font, shop) = (self.glass, self.font, self.shop);
        let middle = ((SEARCH[3] - font.line_height()) * 0.5).floor();
        let typing = shop.typing && shop.field == Field::Search;
        (if typing { &glass.slot_cyan } else { &glass.db.well }).draw(layer, self.at([SEARCH[0], SEARCH[1]]), [SEARCH[2], SEARCH[3]]);
        self.middle(layer, &glass.tech.icon_search, LENS, 14.0);
        let text = [SEARCH[0] + 28.0, SEARCH[1] + middle];
        if shop.typed_search.is_empty() && !typing {
            self.write(layer, "Search items...", text, MUTED, false);
        } else {
            // What's typed last stays in sight.
            let mut words = shop.typed_search.as_str();
            while font.width(words) > SEARCH[2] - 40.0 {
                words = &words[words.chars().next().map_or(0, char::len_utf8)..];
            }
            self.write(layer, words, text, TEXT, false);
            if typing && self.caret {
                layer.sprites.push((&glass.tech.line_cyan, self.at([text[0] + font.width(words) + 1.0, SEARCH[1] + 6.0]), [1.5, 16.0]));
            }
        }

        let pages = shop.pages();
        for (arrow, (area, glyph)) in ARROWS.into_iter().zip(["«", "‹", "›", "»"]).enumerate() {
            let can = if arrow < 2 { shop.page > 0 } else { shop.page + 1 < pages };
            let lit = can && self.on(Hit::Arrow(arrow));
            if lit {
                glass.button_hover.draw(layer, self.at([area[0], area[1]]), [area[2], area[3]]);
            }
            let color = match (can, lit) {
                (false, _) => DISABLED,
                (_, true) => GOLD_TEXT,
                _ => [0x9C, 0xDC, 0xFF],
            };
            self.label(layer, glyph, area, color, true);
        }
        let left = ARROWS[1][0] + ARROWS[1][2];
        let page = format!("{} / {pages}", if pages == 0 { 0 } else { shop.page + 1 });
        self.label(layer, &page, [left, ARROWS[1][1], ARROWS[2][0] - left, ARROWS[1][3]], TEXT, true);

        let lit = self.on(Hit::Refresh);
        glass.tech.btn_secondary[usize::from(lit)].draw(layer, self.at([REFRESH[0], REFRESH[1]]), [REFRESH[2], REFRESH[3]]);
        self.words(layer, REFRESH, "REFRESH", Some(&glass.tech.icon_refresh), if lit { GOLD_TEXT } else { TEXT });
    }

    fn wallet(&self, layer: &mut Layer<'a>, tooltip: &mut Layer<'a>) {
        let glass = self.glass;
        self.put(layer, &glass.cash.pouch, [LIST, 45.0]);
        self.write(layer, "BUY LIST", [LIST + 24.0, 49.0], GOLD_TEXT, true);
        let used = self.shop.cart.len();
        // The list takes more than its five places: it scrolls then.
        let count = if used > CART_ROWS { used.to_string() } else { format!("{used} / {CART_ROWS}") };
        let across = self.font.width(&count).ceil() + 18.0;
        let area = [LIST + LIST_W - across, 47.0, across, 18.0];
        glass.tech.tag_pill.draw(layer, self.at([area[0], area[1]]), [area[2], area[3]]);
        self.label(layer, &count, area, MUTED, false);

        glass.tech.tab_gold.draw(layer, self.at([WALLET[0], WALLET[1]]), [WALLET[2], WALLET[3]]);
        self.write(layer, "CASH POINTS", [LIST + 12.0, WALLET[1] + 9.0], MUTED, false);
        self.put(layer, &glass.cash.coin, [LIST + 12.0, WALLET[1] + 28.0]);
        self.write(layer, &points(u64::from(self.shop.cash_points)), [LIST + 31.0, WALLET[1] + 27.0], WHITE, true);
        self.button(layer, Hit::Charge, CHARGE, "CHARGING", None, true);
        if self.on(Hit::Charge) {
            self.tip(tooltip, "Opens vigrid.my/shop in your browser", [CHARGE[0], CHARGE[1]]);
        }
    }

    fn lines(&self, layer: &mut Layer<'a>, tooltip: &mut Layer<'a>) {
        let (glass, shop) = (self.glass, self.shop);
        for row in 0..CART_ROWS {
            let corner @ [x, y] = line_at(row);
            let index = row + shop.cart_scroll;
            let Some(&(item, amount, _, price)) = shop.cart.get(index) else {
                self.put(layer, &glass.cash.no_line, corner);
                self.write(layer, "Empty Slot", [x + 50.0, y + ((CASH_LINE[1] - self.font.line_height()) * 0.5).floor()], DISABLED, false);
                continue;
            };
            glass.tech.row_bar.draw(layer, self.at(corner), CASH_LINE);
            let well = [x + 5.0, y + 5.0, 38.0, 38.0];
            glass.db.well.draw(layer, self.at([well[0], well[1]]), [well[2], well[3]]);
            let picture = self.picture(item, PICTURES[1]).unwrap_or_else(|| glass.db.icon(glass::DbIcon::Gem));
            self.middle(layer, picture, well, PICTURES[1] as f32);
            let name = inventory::item_name(self.items, item, true, 0);
            let room = REMOVE[0] - 54.0;
            self.write(layer, &glass::fit_bold(self.font, &name, room), [x + 50.0, y + 7.0], TEXT, true);
            if contains(self.at([x + 50.0, y + 5.0]), [room, 18.0], self.cursor) {
                self.tip(tooltip, &name, corner);
            }
            self.label(layer, "×", inside(corner, REMOVE), if self.on(Hit::CartRemove(index)) { glass::HEAVY_TEXT } else { MUTED }, true);
            for (area, glyph, more) in [(LESS, "-", false), (MORE, "+", true)] {
                let area = inside(corner, area);
                let lit = self.on(Hit::CartAmount(index, more));
                glass.tech.btn_secondary[usize::from(lit)].draw(layer, self.at([area[0], area[1]]), [area[2], area[3]]);
                self.label(layer, glyph, area, if lit { GOLD_TEXT } else { TEXT }, true);
            }
            let between = LESS[0] + LESS[2];
            self.label(layer, &amount.to_string(), inside(corner, [between, LESS[1], MORE[0] - between, LESS[3]]), [0x7E, 0xDC, 0xFF], true);
            self.ending(layer, &points(u64::from(price) * u64::from(amount)), [x + LIST_W - 8.0, y + 27.0], GOLD_TEXT, true);
        }
        if let most @ 1.. = shop.cart_most() {
            let [x, y, w, h] = BAR;
            let thumb = (h * CART_ROWS as f32 / shop.cart.len() as f32).max(24.0);
            layer.sprites.push((&glass.cart.scroll_track, self.at([x, y]), [w, h]));
            layer.sprites.push((&glass.cart.scroll_thumb, self.at([x, y + (h - thumb) * shop.cart_scroll as f32 / most as f32]), [w, thumb]));
        }
    }

    fn points(&self, layer: &mut Layer<'a>) {
        let (glass, shop) = (self.glass, self.shop);
        let [x, y, w, h] = POINTS;
        glass.tech.row_bar.draw(layer, self.at([x, y]), [w, h]);
        let right = x + w - 12.0;
        self.write(layer, "Owned points:", [x + 12.0, y + 9.0], MUTED, false);
        self.ending(layer, &points(u64::from(shop.cash_points)), [right, y + 9.0], TEXT, true);
        layer.sprites.push((&glass.tech.line_slate, self.at([x + 10.0, y + 32.0]), [w - 20.0, 1.0]));
        self.write(layer, "Total", [x + 12.0, y + 40.0], WHITE, true);
        self.ending(layer, &points(u64::from(shop.cart_total())), [right, y + 40.0], [0xFF, 0xD2, 0x74], true);

        let can = !shop.cart.is_empty();
        if can {
            glass.draw_glow(layer, self.at([BUY[0], BUY[1]]), [BUY[2], BUY[3]]);
        }
        self.button(layer, Hit::Buy, BUY, "PURCHASE", Some(&glass.cash.bag), can);
    }
}

fn points(amount: u64) -> String {
    format!("{} C", group(amount))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop(goods: u32, lines: u32) -> CashShop {
        let mut shop = CashShop::new(0, 0);
        shop.tabs[0] = (0..goods).map(|n| (500 + n, 10)).collect();
        shop.cart = (0..lines).map(|n| (500 + n, 1, 0, 10)).collect();
        shop
    }

    #[test]
    fn a_name_gives_its_light() {
        assert_eq!(["Elunium Box", "Enriched Oridecon", "HD Elunium Box (30)", "HD Carnium Package"].map(tier), {
            use CashTier::*;
            [Silver, Violet, Crimson, Crimson]
        });
        assert_eq!(tier("Shd Hood"), CashTier::Silver, "whole words only");
    }

    #[test]
    fn banners_take_turns() {
        assert_eq!(banner_turn(100.0, 1), (0, 0.0), "one stays");
        assert_eq!([0.0, 7.9, 8.7, 17.3].map(|at| banner_turn(at, 2)), [(0, 0.0), (0, 0.0), (1, 0.0), (0, 0.0)]);
        let (at, gone) = banner_turn(8.3, 2);
        assert!(at == 0 && (gone - 0.5).abs() < 0.01);
    }

    #[test]
    fn places_fit_the_window_and_none_covers_another() {
        let mut shop = shop(9, 7);
        shop.typed_search = "box".into();
        let places = shop.glass_places();
        for (n, &(hit, [x, y, w, h])) in places.iter().enumerate() {
            assert!(x >= 8.0 && y >= 8.0 && x + w <= WIDTH - 4.0 && y + h <= HEIGHT - 12.0, "{hit:?}");
            for &(other, [ox, oy, ow, oh]) in &places[n + 1..] {
                let apart = x + w <= ox || ox + ow <= x || y + h <= oy || oy + oh <= y;
                assert!(apart || (hit, other) == (Hit::Search, Hit::SearchField), "{hit:?} and {other:?}");
            }
        }
    }

    #[test]
    fn every_place_answers_to_its_middle() {
        let shop = shop(9, 5);
        for (hit, [x, y, w, h]) in shop.glass_places() {
            assert_eq!(shop.glass_hit(shop.frame.at([x + w * 0.5, y + h * 0.5])), Some(hit));
        }
        assert_eq!(shop.glass_hit(shop.frame.at([300.0, 10.0])), Some(Hit::Title(TitleHit::Title)));
        assert_eq!(shop.glass_hit(shop.frame.at([SPLIT, 200.0])), Some(Hit::Window));
        assert_eq!(shop.glass_hit(shop.frame.at([WIDTH + 1.0, 200.0])), None);
    }

    #[test]
    fn a_minimized_window_is_its_title_bar_only() {
        let mut shop = shop(9, 5);
        shop.frame.minimized = true;
        assert_eq!(shop.glass_hit(shop.frame.at([100.0, 200.0])), None);
        assert!(shop.glass_goods().is_empty() && shop.glass_buttons().len() == 2);
    }
}
