//! The cart's window in the Glass look: tabs, a search box and a sort button over a grid of slots that its corner grip
//! resizes, and how full and how heavy the cart is under it.

use super::*;
use crate::glass::{self, CART_BAR, CART_GRIP, CART_SLOT};
use crate::window::ScrollBar;

/// Columns and rows it opens with, and how far the grip takes them.
pub(super) const CELLS: [usize; 2] = [10, 4];
const LEAST: [usize; 2] = [8, 3];
const MOST: [usize; 2] = [14, 8];
pub(super) const TABS: usize = 3;
/// The favourites have no tab here: they're listed by type.
const TAB_NAMES: [&str; TABS] = ["ITEM", "EQUIP", "ETC"];
const STEP: f32 = CART_SLOT + 4.0;
const MARGIN: f32 = 17.0;
const TOOLS_Y: f32 = 46.0;
const TAB: [f32; 2] = [66.0, 26.0];
const TAB_GAP: f32 = 4.0;
const SORT: f32 = 26.0;
/// The box behind the slots: its top, and the room it leaves around them.
const WELL_Y: f32 = 80.0;
const PAD: f32 = 8.0;
/// The scroll bar's lane between the slots and the box's right edge.
const LANE: f32 = 12.0;
const BAR: f32 = 8.0;
const FOOTER: f32 = 42.0;

/// The order the cart's items are shown in; the cart itself keeps theirs.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) enum Order {
    #[default]
    Kept,
    Name,
    Amount,
}

impl Order {
    fn next(self) -> Self {
        match self {
            Order::Kept => Order::Name,
            Order::Name => Order::Amount,
            Order::Amount => Order::Kept,
        }
    }
}

/// The window's size for its columns and rows.
fn size([columns, rows]: [usize; 2]) -> [f32; 2] {
    let slots = |count: usize| count as f32 * STEP - (STEP - CART_SLOT);
    [MARGIN * 2.0 + PAD * 2.0 + LANE + slots(columns), WELL_Y + PAD * 2.0 + slots(rows) + FOOTER]
}

fn tab(tab: usize) -> [f32; 4] {
    [MARGIN + tab as f32 * (TAB[0] + TAB_GAP), TOOLS_Y, TAB[0], TAB[1]]
}

fn on([x, y, w, h]: [f32; 4], local: [f32; 2]) -> bool {
    contains([x, y], [w, h], local)
}

/// Which light a bar takes: blue, amber from half, crimson from nine tenths.
fn light(share: f32) -> usize {
    usize::from(share >= 0.5) + usize::from(share >= 0.9)
}

impl Inventory {
    pub(super) fn is_glass_cart(&self) -> bool {
        self.is_cart && window::glass()
    }

    pub(super) fn cart_size(&self) -> [f32; 2] {
        let [width, height] = size(self.glass_cells);
        [width, if self.frame.minimized { glass::TECH_HEADER_H } else { height }]
    }

    /// The Glass cart's columns and rows, which it keeps apart from the older look's.
    pub fn glass_cells(&self) -> [usize; 2] {
        self.glass_cells
    }

    pub fn set_glass_cells(&mut self, asked: [usize; 2]) {
        self.glass_cells = [0, 1].map(|way| asked[way].clamp(LEAST[way], MOST[way]));
        self.sync_skin();
    }

    pub(super) fn cart_resize_to(&mut self, [columns, rows]: [usize; 2], [x, y]: [f32; 2]) {
        let step = |start: usize, moved: f32| (start as f32 + moved / STEP).round().max(0.0) as usize;
        self.set_glass_cells([step(columns, x), step(rows, y)]);
    }

    /// The slots the grid scrolls over: all the cart has, or what a search found.
    pub(super) fn cart_slots(&self) -> usize {
        let listed = self.listed().count();
        if self.search.trim().is_empty() { listed.max(self.cart.map_or(BASE_SLOTS, |(most, _)| usize::from(most))) } else { listed }
    }

    /// Sorts by the next order: by name, by amount, then as the cart keeps them.
    pub fn sort_cart(&mut self, items: &HashMap<u32, ItemInfo>) {
        self.order = self.order.next();
        self.scroll = 0;
        self.rank(items);
    }

    /// Works out each item's place in the order shown.
    pub(super) fn rank(&mut self, items: &HashMap<u32, ItemInfo>) {
        self.ranks.clear();
        if self.order == Order::Kept {
            return;
        }
        let mut places: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                let amount = if self.order == Order::Amount { u16::MAX - item.amount } else { 0 };
                (amount, item_name(items, item.id, item.identified, item.refine).to_lowercase(), item.index)
            })
            .collect();
        places.sort();
        self.ranks = places.into_iter().enumerate().map(|(place, (_, _, index))| (index, place)).collect();
    }

    fn cart_sort(&self) -> [f32; 4] {
        [self.cart_size()[0] - MARGIN - SORT, TOOLS_Y, SORT, SORT]
    }

    fn cart_search(&self) -> [f32; 4] {
        let left = MARGIN + TABS as f32 * (TAB[0] + TAB_GAP) + 4.0;
        [left, TOOLS_Y, self.cart_sort()[0] - 5.0 - left, TAB[1]]
    }

    fn cart_grip(&self) -> [f32; 4] {
        let [width, height] = self.cart_size();
        [width - CART_GRIP - 2.0, height - CART_GRIP - 2.0, CART_GRIP, CART_GRIP]
    }

    /// Slot `cell` of the ones on show, window-local.
    fn cart_cell(&self, cell: usize) -> [f32; 4] {
        let columns = self.glass_cells[0];
        [MARGIN + PAD + (cell % columns) as f32 * STEP, WELL_Y + PAD + (cell / columns) as f32 * STEP, CART_SLOT, CART_SLOT]
    }

    /// The scroll bar, on screen.
    fn cart_bar(&self) -> ScrollBar {
        let [columns, shown] = self.glass_cells;
        let [width, _] = self.cart_size();
        let height = shown as f32 * STEP - (STEP - CART_SLOT);
        let at = self.frame.at([width - MARGIN - PAD * 0.5 - BAR, WELL_Y + PAD]);
        ScrollBar { at, height, shown, rows: self.cart_slots().div_ceil(columns), first: self.scroll, size: BAR }
    }

    /// A press on the scroll bar; whether it took it.
    pub fn press_bar(&mut self, cursor: [f32; 2]) -> bool {
        if !self.is_glass_cart() || !self.frame.open || self.frame.minimized {
            return false;
        }
        let Some(first) = self.cart_bar().press(cursor, &mut self.thumb) else { return false };
        self.scroll_to(first);
        true
    }

    pub fn drag_thumb(&mut self, y: f32) {
        if let Some(first) = self.thumb.first(y) {
            self.scroll_to(first);
        }
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumb.stop()
    }

    fn scroll_to(&mut self, first: usize) {
        self.scroll = first;
        self.scroll_by(0);
    }

    pub(super) fn cart_hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let size = self.cart_size();
        let local = glass::tech_local(&self.frame, size, cursor)?;
        if let Some(hit) = glass::tech_title_hit(size[0], local) {
            return Some(Hit::Title(hit));
        }
        if let Some(tab) = (0..TABS).find(|&n| on(tab(n), local)) {
            return Some(Hit::Tab(tab));
        }
        let search = self.cart_search();
        for (area, shown, hit) in [
            (self.cart_grip(), true, Hit::Resize),
            (clear_box(search), !self.search.is_empty(), Hit::ClearSearch),
            (search, true, Hit::Search),
            (self.cart_sort(), true, Hit::Sort),
        ] {
            if shown && on(area, local) {
                return Some(hit);
            }
        }
        let [columns, rows] = self.glass_cells;
        let item = (0..columns * rows).find(|&cell| on(self.cart_cell(cell), local)).and_then(|cell| self.listed().nth(self.scroll * columns + cell));
        Some(item.map_or(Hit::Window, |item| Hit::Item(item.index)))
    }

    /// Its controls on screen by name (for the test driver): the search box, the sort button, the grip.
    pub(super) fn cart_controls(&self) -> Vec<(&'static str, [f32; 4])> {
        [("search", self.cart_search()), ("sort", self.cart_sort()), ("resize", self.cart_grip())].map(|(name, area)| (name, self.on_screen(area))).to_vec()
    }

    pub(super) fn cart_tabs(&self) -> Vec<(&'static str, [f32; 4])> {
        ["tab:item", "tab:equip", "tab:etc"].into_iter().enumerate().map(|(n, name)| (name, self.on_screen(tab(n)))).collect()
    }

    pub(super) fn cart_items(&self) -> Vec<(u16, [f32; 4])> {
        let [columns, rows] = self.glass_cells;
        let shown = self.listed().skip(self.scroll * columns).take(columns * rows);
        shown.enumerate().map(|(cell, item)| (item.index, self.on_screen(self.cart_cell(cell)))).collect()
    }

    fn on_screen(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let [x, y] = self.frame.at([x, y]);
        [x, y, w, h]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_cart<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        messages: &[String],
        font: &Font,
        cursor: [f32; 2],
        names: Names,
    ) {
        let (tech, art) = (&glass.tech, &glass.cart);
        let at = |x: f32, y: f32| self.frame.at([x, y]);
        let [width, height] = self.cart_size();
        let title = glass::heading(messages, self.title, "CART ITEMS");
        tech.draw_frame(layer, glass, at(0.0, 0.0), [width, height], &title, font.width(&title), self.frame.minimized, cursor);
        if self.frame.minimized {
            return;
        }
        let hit = self.cart_hit(cursor);

        // The tabs: the open one is lit, with a gold line under it and a dot over it.
        for (n, name) in TAB_NAMES.into_iter().enumerate() {
            let [x, y, w, h] = tab(n);
            let (open, over) = (n == self.tab, hit == Some(Hit::Tab(n)));
            (if open { &tech.btn_primary[usize::from(over)] } else { &tech.btn_secondary[usize::from(over)] }).draw(layer, at(x, y), [w, h]);
            if open {
                layer.sprites.push((&tech.line_gold, at(x + 5.0, y + h - 2.0), [w - 10.0, 1.0]));
                let dot = &tech.dot_cyan;
                layer.sprites.push((dot, at(x + ((w - dot.size[0]) * 0.5).floor(), y - (dot.size[1] * 0.5).floor()), dot.size));
            }
            let icon = &art.tabs[n][usize::from(open)];
            let left = x + ((w - icon.size[0] - 4.0 - font.label_width(name, true)) * 0.5).floor();
            layer.sprites.push((icon, at(left, y + ((h - icon.size[1]) * 0.5).floor()), icon.size));
            let color = if open {
                glass::TEXT
            } else if over {
                glass::GOLD_TEXT
            } else {
                glass::MUTED
            };
            glass::shadowed(layer, name.to_owned(), at(left + icon.size[0] + 4.0, y + ((h - font.line_height()) * 0.5).floor()), color, true);
        }

        self.draw_search(layer, glass, font, self.cart_search(), "Search cart...", cursor);
        let [x, y, w, h] = self.cart_sort();
        let over = hit == Some(Hit::Sort);
        (if self.order == Order::Kept { &tech.btn_secondary[usize::from(over)] } else { &tech.tab_gold }).draw(layer, at(x, y), [w, h]);
        let icon = &tech.icon_sort;
        layer.sprites.push((icon, at(x + ((w - icon.size[0]) * 0.5).floor(), y + ((h - icon.size[1]) * 0.5).floor()), icon.size));
        if over {
            let tip = match self.order.next() {
                Order::Name => "Sort by Name",
                Order::Amount => "Sort by Amount",
                Order::Kept => "Original Order",
            };
            window::tooltip(tooltip, chrome, font, tip, at(x, y - 20.0), [255; 3]);
        }

        // The slots, as many as the cart has, and what's in them.
        let [columns, rows] = self.glass_cells;
        let grid = rows as f32 * STEP - (STEP - CART_SLOT);
        art.well.draw(layer, at(MARGIN, WELL_Y), [width - MARGIN * 2.0, grid + PAD * 2.0]);
        let first = self.scroll * columns;
        let shown: Vec<&InventoryItem> = self.listed().skip(first).take(columns * rows).collect();
        for cell in 0..(columns * rows).min(self.cart_slots().saturating_sub(first)) {
            let [x, y, w, h] = self.cart_cell(cell);
            let place = at(x, y);
            let item = shown.get(cell).copied();
            layer.sprites.push((&art.slot[usize::from(item.is_some())], place, [w, h]));
            let Some(item) = item else { continue };
            let over = hit == Some(Hit::Item(item.index));
            if over {
                glass.slot_hover.draw(layer, place, [w, h]);
            }
            if let Some(Some(icon)) = items.get(&item.id).and_then(|info| icons.get(&icon_path(info, item.identified))) {
                layer.sprites.push((icon, offset(place, [5.0, 5.0]), icon.size));
            }
            if let Some(grade) = assets.grades.get(usize::from(item.grade).wrapping_sub(1)) {
                layer.sprites.push((grade, offset(place, [3.0, 18.0]), grade.size));
            }
            if item.switch != 0 {
                layer.sprites.push((&assets.switch, offset(place, [3.0, 3.0]), assets.switch.size));
            }
            if tab_of(item.kind) != EQUIPMENT_TAB {
                let amount = item.amount.to_string();
                let corner = offset(place, [w - 3.0 - font.ui_bold_width(&amount).ceil(), h - 15.0]);
                glass::shadowed(layer, amount, corner, glass::TEXT, true);
            }
            if over {
                self.draw_name(tooltip, chrome, items, messages, font, names, item, place);
            }
        }
        if shown.is_empty() && !self.search.trim().is_empty() {
            let words = "Nothing found on this tab.";
            let place = glass::centred_text(font, at(MARGIN, WELL_Y), [width - MARGIN * 2.0, grid + PAD * 2.0], words, false);
            glass::shadowed(layer, words.to_owned(), place, glass::MUTED, false);
        }
        let bar = self.cart_bar();
        if let Some([_, _, [x, y, w, length]]) = bar.boxes() {
            let left = x + ((w - 3.0) * 0.5).floor();
            layer.sprites.push((&art.scroll_track, [left, bar.at[1] + bar.size], [3.0, bar.height - bar.size * 2.0]));
            layer.sprites.push((&art.scroll_thumb, [left, y], [3.0, length]));
            let ends = &art.scroll_ends;
            layer.sprites.push((&ends[0], bar.at, ends[0].size));
            layer.sprites.push((&ends[1], offset(bar.at, [0.0, bar.height - ends[1].size[1]]), ends[1].size));
        }

        // How full it is, and how heavy, whose longer numbers take more of the width.
        let line = height - FOOTER + 7.0;
        layer.sprites.push((&tech.rule_line, at(MARGIN, line), [width - MARGIN * 2.0, 1.0]));
        let (most, [weight, most_weight]) = self.cart.unwrap_or((BASE_SLOTS as u16, [0, 0]));
        let across = width - MARGIN * 2.0 - 14.0;
        let split = (across * 0.43).floor();
        for (n, (icon, name, have, limit)) in
            [(&art.cart, "SLOTS", self.items.len() as i32, i32::from(most)), (&art.weight, "WEIGHT", weight / 10, most_weight / 10)].into_iter().enumerate()
        {
            let left = MARGIN + n as f32 * (split + 14.0);
            let top = line + 8.0;
            layer.sprites.push((icon, at(left, top), icon.size));
            let mut x = left + icon.size[0] + 5.0;
            let text_y = top + ((icon.size[1] - font.line_height()) * 0.5).floor();
            let share = if limit > 0 { (have as f32 / limit as f32).clamp(0.0, 1.0) } else { 0.0 };
            let count = if have >= limit && limit > 0 { glass::HEAVY_TEXT } else { glass::TEXT };
            for (text, color, bold) in
                [(name.to_owned(), glass::GOLD_TEXT, false), (have.to_string(), count, true), (format!("/ {limit}"), glass::MUTED, false)]
            {
                let wide = font.label_width(&text, bold).ceil();
                glass::shadowed(layer, text, at(x, text_y), color, bold);
                x += wide + 4.0;
            }
            // The weight's bar stops short of the grip.
            let end = left + if n == 1 { across - split - 4.0 } else { split };
            let long = end - x - 2.0;
            if long >= 14.0 {
                let place = at(x + 2.0, top + ((icon.size[1] - CART_BAR) * 0.5).floor());
                art.track.draw(layer, place, [long, CART_BAR]);
                if share > 0.0 {
                    let lit = if n == 1 { light(share) } else { 0 };
                    art.fill[lit].draw(layer, place, [(long * share).round().max(CART_BAR), CART_BAR]);
                }
            }
        }
        let [x, y, w, h] = self.cart_grip();
        layer.sprites.push((&art.grip[usize::from(hit == Some(Hit::Resize) || self.resizing.is_some())], at(x, y), [w, h]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cart(items: impl IntoIterator<Item = InventoryItem>) -> Inventory {
        window::TEST_GLASS.set(true);
        let mut cart = Inventory::cart();
        cart.frame.open = true;
        cart.cart = Some((100, [0, 80_000]));
        cart.extend(items.into_iter().collect());
        cart.sync_skin();
        cart
    }

    fn item(index: u16, id: u32, kind: u8, amount: u16) -> InventoryItem {
        InventoryItem { index, id, kind, amount, identified: true, ..Default::default() }
    }

    fn middle([x, y, w, h]: [f32; 4]) -> [f32; 2] {
        [x + w * 0.5, y + h * 0.5]
    }

    #[test]
    fn a_favourite_is_listed_by_its_type() {
        let mut cart = cart([InventoryItem { favorite: true, ..item(1, 501, net::ITEM_HEALING, 3) }]);
        assert_eq!(cart.cart_items().len(), 1);
        // The older look's favourites tab isn't here.
        cart.tab = FAVORITES_TAB;
        cart.sync_skin();
        assert_eq!((cart.tab, cart.cart_items().len()), (0, 1));
        assert_eq!(cart.tab_boxes().len(), 3);
    }

    #[test]
    fn sorting_moves_what_is_shown_and_not_the_cart() {
        let info = |name: &str| ItemInfo { name: name.into(), unidentified_name: name.into(), ..Default::default() };
        let items: HashMap<u32, ItemInfo> = [(501, info("Red Potion")), (504, info("White Potion")), (601, info("Fly Wing"))].into_iter().collect();
        let mut cart = cart([item(1, 504, net::ITEM_HEALING, 10), item(2, 501, net::ITEM_HEALING, 5), item(3, 601, net::ITEM_USABLE, 22)]);
        let shown = |cart: &Inventory| {
            let boxes = cart.item_boxes();
            // What's drawn in a slot is what a press on it takes.
            assert!(boxes.iter().all(|&(index, area)| cart.hit(middle(area)) == Some(Hit::Item(index))));
            boxes.iter().map(|&(index, _)| index).collect::<Vec<_>>()
        };
        let mut seen = vec![shown(&cart)];
        for _ in 0..3 {
            cart.sort_cart(&items);
            seen.push(shown(&cart));
        }
        assert_eq!(seen, [[1, 2, 3], [3, 2, 1], [3, 1, 2], [1, 2, 3]]);
        assert_eq!(cart.items.iter().map(|item| item.index).collect::<Vec<_>>(), [1, 2, 3]);
        cart.type_text("pot", &items);
        assert_eq!(shown(&cart), [1, 2]);
        assert_eq!(cart.cart_slots(), 2);
    }

    #[test]
    fn its_grip_wraps_the_slots_and_leaves_the_older_size() {
        let mut cart = cart((0..45).map(|index| item(index, 501, net::ITEM_HEALING, 1)));
        let old = cart.size();
        let grip = middle(cart.cart_controls()[2].1);
        assert_eq!(cart.hit(grip), Some(Hit::Resize));
        cart.start_resize(grip);
        cart.resize_to([grip[0] + 2.0 * STEP, grip[1] + STEP]);
        assert_eq!((cart.glass_cells(), cart.size()), ([12, 5], old));
        assert_eq!(cart.item_boxes().len(), 45);
        cart.resize_to([grip[0] - 900.0, grip[1] - 900.0]);
        assert_eq!(cart.glass_cells(), LEAST);
        assert!(cart.stop_resize());
        // 100 slots in rows of 8: 13 rows, 3 shown.
        cart.scroll_by(100);
        assert_eq!(cart.scroll, 10);
        assert!(cart.item_boxes().is_empty());
    }

    #[test]
    fn its_parts_stay_inside_and_apart_at_every_size() {
        for cells in [LEAST, CELLS, MOST] {
            let mut cart = cart([]);
            cart.set_glass_cells(cells);
            let [width, height] = cart.cart_size();
            let mut areas: Vec<[f32; 4]> = (0..TABS).map(tab).chain([cart.cart_search(), cart.cart_sort(), cart.cart_grip()]).collect();
            areas.extend((0..cells[0] * cells[1]).map(|cell| cart.cart_cell(cell)));
            for (n, &[x, y, w, h]) in areas.iter().enumerate() {
                assert!(x >= 0.0 && y >= 0.0 && x + w <= width && y + h <= height, "{cells:?} {n}");
                assert!(areas[..n].iter().all(|&[bx, by, bw, bh]| x >= bx + bw || bx >= x + w || y >= by + bh || by >= y + h), "{cells:?} {n}");
            }
            assert!(cart.cart_search()[2] >= 70.0);
        }
    }

    #[test]
    fn the_weight_warns_from_half() {
        assert_eq!([0.0, 0.49, 0.5, 0.89, 0.9, 1.0].map(light), [0, 0, 1, 1, 2, 2]);
    }
}
