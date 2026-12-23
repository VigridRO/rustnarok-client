//! The cash shop: its category tabs, pages of goods, points and the list being bought.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::inventory;
use crate::iteminfo::picture_path;
use crate::render::{Gpu, Texture};
use crate::shop::group;
use crate::window::{self, BUTTON_SIZE as TITLE_BUTTON, Chrome, Frame, TitleHit};
use crate::{Layer, UI, contains, offset};

// The window is `img_shop_bg.bmp` (723 x 540), title bar included; every place below is from its top-left corner.
const WIDTH: f32 = 723.0;
pub const HEIGHT: f32 = 540.0;
/// Glass 2026 HD Cash Shop geometry (Special Offer banner, 9 category tabs, 3×3 item cards, right Buy List cart).
const GLASS_W: f32 = 760.0;
const GLASS_H: f32 = 532.0;
const GLASS_HEADER_H: f32 = 34.0;
const GLASS_SPLIT_X: f32 = 540.0;
const GLASS_MIN_BTN: [f32; 4] = [GLASS_W - 45.0, 9.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_CLOSE_BTN: [f32; 4] = [GLASS_W - 25.0, 9.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_BANNER: [f32; 4] = [18.0, 44.0, 510.0, 50.0];
const GLASS_TABS_AT: [f32; 2] = [18.0, 102.0];
const GLASS_TAB_SIZE: [f32; 2] = [54.0, 30.0];
const GLASS_TAB_STEP: f32 = 57.0;
const GLASS_GOODS_AT: [f32; 2] = [18.0, 142.0];
const GLASS_GOOD_SIZE: [f32; 2] = [164.0, 94.0];
const GLASS_GOOD_STEP: [f32; 2] = [173.0, 102.0];
const GLASS_ADD_LOCAL: [f32; 4] = [88.0, 64.0, 68.0, 22.0];
const GLASS_ARROWS: [[f32; 4]; 4] = [[196.0, 452.0, 22.0, 22.0], [222.0, 452.0, 22.0, 22.0], [302.0, 452.0, 22.0, 22.0], [328.0, 452.0, 22.0, 22.0]];
const GLASS_SEARCH_ICON_BTN: [f32; 4] = [18.0, 486.0, 28.0, 28.0];
const GLASS_SEARCH_FIELD: [f32; 4] = [18.0, 486.0, 412.0, 28.0];
const GLASS_REFRESH_BTN: [f32; 4] = [438.0, 486.0, 90.0, 28.0];
const GLASS_CHARGE_BTN: [f32; 4] = [670.0, 66.0, 72.0, 24.0];
const GLASS_CART_BOX: [f32; 4] = [554.0, 98.0, 188.0, 284.0];
const GLASS_CART_ROW_W: f32 = 172.0;
const GLASS_CART_ROW_H: f32 = 52.0;
const GLASS_CART_STEP: f32 = 56.0;
const GLASS_CART_ROWS: usize = 5;
const GLASS_CART_BAR_X: f32 = 732.0;
const GLASS_FREE_FIELD: [f32; 4] = [650.0, 412.0, 92.0, 20.0];
const GLASS_BUY_BTN: [f32; 4] = [554.0, 484.0, 188.0, 32.0];

pub fn window_height() -> f32 {
    if crate::window::glass() { GLASS_H } else { HEIGHT }
}
// ponytail: opens in the middle of a 1024 x 768 screen; the game's own first place wasn't looked up.
const POSITION: [f32; 2] = [150.0, 114.0];
const BASE_BUTTON: [f32; 2] = [3.0, 3.0];
// The tabs are picture buttons in a row; a tab's name shows while the pointer is on it.
const TABS: [f32; 2] = [8.0, 72.0];
const TAB_STEP: f32 = 58.0;
const TAB_SIZE: [f32; 2] = [56.0, 31.0];
// Nine goods to a page, three across.
const GOODS: [f32; 2] = [8.0, 107.0];
const GOOD_STEP: [f32; 2] = [175.0, 127.0];
const GOOD_SIZE: [f32; 2] = [172.0, 126.0];
const GOOD_COLUMNS: usize = 3;
const PAGE: usize = 9;
// Inside a cell: the name centred across it, the picture, the price ending at PRICE and the button that adds one.
const GOOD_NAME: [f32; 2] = [0.0, 6.0];
const GOOD_NAME_WIDTH: f32 = 168.0;
const GOOD_PICTURE: [f32; 2] = [5.0, 23.0];
const GOOD_PRICE: [f32; 2] = [160.0, 50.0];
const ADD: [f32; 2] = [83.0, 85.0];
const ADD_SIZE: [f32; 2] = [81.0, 24.0];
// The page buttons under the goods, with "page / pages" between the inner two.
const ARROWS: [([f32; 2], [f32; 2]); 4] =
    [([217.0, 493.0], [16.0, 12.0]), ([236.0, 493.0], [11.0, 12.0]), ([290.0, 493.0], [11.0, 12.0]), ([304.0, 493.0], [16.0, 12.0])];
const PAGE_TEXT: [f32; 2] = [247.0, 494.0];
const PAGE_TEXT_WIDTH: f32 = 43.0;
const SEARCH_FIELD: [f32; 2] = [94.0, 518.0];
const SEARCH_FIELD_SIZE: [f32; 2] = [291.0, 14.0];
const SEARCH: [f32; 2] = [392.0, 516.0];
const SEARCH_SIZE: [f32; 2] = [54.0, 18.0];
const REFRESH: [f32; 2] = [452.0, 516.0];
const REFRESH_SIZE: [f32; 2] = [76.0, 18.0];
// The right column: its heading, the cash points (ending at CASH) with the charge button, the list being bought.
const HEADING: [f32; 2] = [537.0, 26.0];
const CASH: [f32; 2] = [627.0, 51.0];
const CHARGE: [f32; 2] = [654.0, 46.0];
const CHARGE_SIZE: [f32; 2] = [64.0, 20.0];
const CART: [f32; 2] = [537.0, 72.0];
const CART_SIZE: [f32; 2] = [185.0, 350.0];
const CART_ROW: [f32; 2] = [3.0, 5.0];
const CART_STEP: f32 = 57.0;
const CART_ROW_SIZE: [f32; 2] = [172.0, 54.0];
const CART_ROWS: usize = 6;
// Inside a row: the picture at half size, the name, the amount in its box with the two arrows, the price, the X.
const ROW_PICTURE: [f32; 2] = [4.0, 0.0];
const ROW_NAME: [f32; 2] = [48.0, 12.0];
const ROW_NAME_WIDTH: f32 = 112.0;
const ROW_AMOUNT: [f32; 2] = [50.0, 33.0];
const ROW_AMOUNT_WIDTH: f32 = 32.0;
const ROW_PRICE: [f32; 2] = [160.0, 34.0];
const ROW_MORE: [f32; 2] = [82.0, 29.0];
const ROW_LESS: [f32; 2] = [82.0, 38.0];
const ROW_ARROW: [f32; 2] = [19.0, 8.0];
const ROW_REMOVE: [f32; 2] = [161.0, 2.0];
const ROW_REMOVE_SIZE: [f32; 2] = [7.0, 7.0];
// The list's own thin scroll bar, down its right edge.
const BAR: f32 = 7.0;
// The points under the list: the labels start at LABELS, the numbers end at NUMBERS.
const LABELS: f32 = 550.0;
const NUMBERS: f32 = 708.0;
const POINT_LINES: [f32; 3] = [434.0, 450.0, 466.0];
const FREE_FIELD: [f32; 2] = [636.0, 448.0];
const FREE_SIZE: [f32; 2] = [62.0, 14.0];
const TOTAL: [f32; 2] = [552.0, 492.0];
const BUY: [f32; 2] = [552.0, 508.0];
const BUY_SIZE: [f32; 2] = [154.0, 23.0];
const TITLE_MESSAGE: usize = 3288;
const CART_MESSAGE: usize = 3289;
const CHARGE_MESSAGE: usize = 3299;
const BUY_MESSAGE: usize = 3300;
const SEARCH_MESSAGE: usize = 3302;
const FREE_MESSAGE: usize = 3303;
const FREE_SPEND_MESSAGE: usize = 3304;
const OWNED_MESSAGE: usize = 3305;
const REFRESH_MESSAGE: usize = 3306;
const ADD_MESSAGE: usize = 1779;
// The game's ninth button is tab 9 ("Account Limited") and its tab 8 has none; rathena's ninth tab is 8, so that one
// takes the place here.
const TAB_MESSAGES: [usize; 9] = [3290, 3291, 3292, 3293, 3294, 3295, 3296, 3297, 3298];
const GREY: [u8; 3] = [0xB1, 0xB1, 0xB1];
const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];
const GOOD_NAME_COLOR: [u8; 3] = [0x3B, 0x4F, 0xA4];
const ROW_NAME_COLOR: [u8; 3] = [0x18, 0x24, 0x90];
const PAGE_COLOR: [u8; 3] = [0x21, 0x29, 0x6B];
const SEARCH_LIMIT: usize = 24;

pub struct Assets {
    background: Option<Texture>,
    cart: Option<Texture>,
    cell: Option<Texture>,
    row: Option<Texture>,
    // on, off, disable
    tabs: [[Option<Texture>; 3]; 9],
    // first, previous, next, last; each off and on
    arrows: [[Option<Texture>; 2]; 4],
    // normal, over, press
    add: [Option<Texture>; 3],
    buy: [Option<Texture>; 3],
    charge: [Option<Texture>; 3],
    refresh: [Option<Texture>; 3],
    search: [Option<Texture>; 3],
    more: [Option<Texture>; 3],
    less: [Option<Texture>; 3],
    remove: Option<Texture>,
    bar: [Option<Texture>; 2],
    thumb: Option<Texture>,
    fill: Texture,
    field: Texture,
    /// The cash shop button's picture.
    call: Option<Texture>,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.try_load_texture(grf, &format!("{UI}cashshop\\{name}.bmp"), false).ok();
        // A button with no picture of its own for the pointer on it keeps its normal one.
        let pressing = |name: &str| [image(&format!("{name}_normal")), image(&format!("{name}_normal")), image(&format!("{name}_press"))];
        let three = |name: &str| ["normal", "over", "press"].map(|look| image(&format!("{name}_{look}")));
        Self {
            background: image("img_shop_bg"),
            cart: image("img_shop_cart_bg"),
            cell: image("img_shop_itembg"),
            row: image("img_shop_itembg2"),
            tabs: std::array::from_fn(|tab| ["on", "off", "disable"].map(|look| image(&format!("img_shop_tap{tab}_{look}")))),
            arrows: ["L2", "L", "R", "R2"].map(|arrow| ["off", "on"].map(|look| image(&format!("bt_arrow{arrow}_{look}")))),
            add: pressing("btn_add"),
            buy: pressing("btn_buy"),
            charge: pressing("btn_charge"),
            refresh: pressing("btn_refresh"),
            search: three("btn_searchbar"),
            more: three("btn_plus"),
            less: three("btn_minus"),
            remove: image("btn_close"),
            bar: [image("shop_scroll_up"), image("shop_scroll_down")],
            thumb: image("shop_bar_mid"),
            fill: gpu.solid([0xF5, 0xF5, 0xF5, 0xFF]),
            field: gpu.solid([0xCE, 0xD6, 0xEB, 0xFF]),
            call: {
                let call = gpu.try_load_texture(grf, &format!("{UI}basic_interface\\nc_cashshop.bmp"), false).ok();
                HAS_BUTTON_PICTURE.store(call.is_some(), Ordering::Relaxed);
                call
            },
        }
    }
}

/// Whether the data has the cash shop button's picture; without it there is no button.
static HAS_BUTTON_PICTURE: AtomicBool = AtomicBool::new(true);

/// The cash shop button: 43 × 43, 187 px left of the screen's right edge and 16 down. Shown while /cashshop is on.
const BUTTON_FROM_RIGHT: f32 = 187.0;
const BUTTON_TOP: f32 = 16.0;
const BUTTON_SIZE: [f32; 2] = [43.0, 43.0];

/// Whether the game makes the cash shop button on `map` (a map key): on every map but new_event, when the data has its
/// picture.
pub fn has_button(map: &str) -> bool {
    map != "new_event" && HAS_BUTTON_PICTURE.load(Ordering::Relaxed)
}

/// How much further left the buttons beside the minimap stand under the Glass skin, whose minimap has a frame.
pub fn beside_minimap() -> f32 {
    if crate::window::glass() { 14.0 } else { 0.0 }
}

/// The cash shop button's box on a screen `screen` big.
pub fn button_box(screen: [f32; 2]) -> [f32; 4] {
    [screen[0] - BUTTON_FROM_RIGHT - beside_minimap(), BUTTON_TOP, BUTTON_SIZE[0], BUTTON_SIZE[1]]
}

/// The cash shop button; it looks the same pointed at or pressed.
pub fn draw_button<'a>(layer: &mut Layer<'a>, assets: &'a Assets) {
    if let Some(picture) = &assets.call {
        let [x, y, ..] = button_box(crate::screen());
        layer.sprites.push((picture, [x, y], BUTTON_SIZE));
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    /// A cell's button, by its place on the page.
    Add(usize),
    /// A page button: first, previous, next, last.
    Arrow(usize),
    SearchField,
    Search,
    Refresh,
    Charge,
    CartAmount(usize, bool),
    CartRemove(usize),
    /// The list's scroll arrows: up or down.
    CartScroll(bool),
    FreeSpend,
    Buy,
    Window,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Buy,
    Close,
    /// The search button: `search` needs the item names.
    Search,
}

pub type BuyRequest = (u32, Vec<(u32, u32, u16)>);

#[derive(Debug, PartialEq, Clone, Copy)]
enum Field {
    Free,
    Search,
}

pub struct CashShop {
    pub cash_points: u32,
    pub free_points: u32,
    pub tabs: Vec<Vec<(u32, u32)>>,
    pub cart: Vec<(u32, u32, u16, u32)>,
    pub free_to_spend: u32,
    pub frame: Frame,
    pub selected_tab: usize,
    pub page: usize,
    pub cart_scroll: usize,
    /// A text box has the keyboard: `field` says which.
    pub typing: bool,
    field: Field,
    typed_free: String,
    typed_search: String,
    /// What the last search found, shown in place of the tab's goods: item, price, tab.
    found: Option<Vec<(u32, u32, u16)>>,
}

fn cell_place(cell: usize) -> [f32; 2] {
    offset(GOODS, [(cell % GOOD_COLUMNS) as f32 * GOOD_STEP[0], (cell / GOOD_COLUMNS) as f32 * GOOD_STEP[1]])
}

fn row_place(row: usize) -> [f32; 2] {
    offset(CART, [CART_ROW[0], CART_ROW[1] + row as f32 * CART_STEP])
}

impl CashShop {
    pub fn new(cash_points: u32, free_points: u32) -> Self {
        let mut frame = if crate::window::glass() {
            let [sw, sh] = crate::screen();
            let pos = [((sw - GLASS_W) * 0.5).floor().max(12.0), ((sh - GLASS_H) * 0.5).floor().max(16.0)];
            Frame::new(pos, GLASS_W)
        } else {
            Frame::new(POSITION, WIDTH)
        };
        frame.open = true;
        Self {
            cash_points,
            free_points,
            tabs: vec![Vec::new(); 9],
            cart: Vec::new(),
            free_to_spend: 0,
            frame,
            selected_tab: 0,
            page: 0,
            cart_scroll: 0,
            typing: false,
            field: Field::Free,
            typed_free: "0".into(),
            typed_search: String::new(),
            found: None,
        }
    }

    pub fn add_to_cart(&mut self, item: u32, amount: u32, tab: u16, price: u32) -> bool {
        if !(1..=99).contains(&amount) {
            return false;
        }
        if let Some(line) = self.cart.iter_mut().find(|line| line.0 == item && line.2 == tab) {
            *line = (item, amount, tab, price);
        } else {
            self.cart.push((item, amount, tab, price));
        }
        self.cap_free_spend();
        true
    }

    pub fn set_amount(&mut self, item: u32, tab: u16, amount: u32) -> bool {
        if !(1..=99).contains(&amount) {
            return false;
        }
        let Some(line) = self.cart.iter_mut().find(|line| line.0 == item && line.2 == tab) else { return false };
        line.1 = amount;
        self.cap_free_spend();
        true
    }

    pub fn remove(&mut self, item: u32, tab: u16) -> bool {
        let Some(position) = self.cart.iter().position(|line| line.0 == item && line.2 == tab) else { return false };
        self.cart.remove(position);
        self.cap_free_spend();
        true
    }

    pub fn cart_total(&self) -> u32 {
        self.cart.iter().fold(0, |total, &(_, amount, _, price)| total.saturating_add(price.saturating_mul(amount)))
    }

    pub fn set_free_spend(&mut self, amount: u32) {
        self.free_to_spend = amount.min(self.free_points).min(self.cart_total());
        self.typed_free = self.free_to_spend.to_string();
    }

    fn cap_free_spend(&mut self) {
        self.clamp_cart_scroll();
        self.set_free_spend(self.free_to_spend);
    }

    pub fn buy_request(&self, confirmed: bool) -> Option<BuyRequest> {
        (confirmed && !self.cart.is_empty()).then(|| (self.free_to_spend, self.cart.iter().map(|&(item, amount, tab, _)| (item, amount, tab)).collect()))
    }

    pub fn clear_cart_on_success(&mut self, result: u16, cash: u32, free: u32) {
        if result == 0 {
            self.cash_points = cash;
            self.free_points = free;
            self.cart.clear();
            self.cart_scroll = 0;
            self.set_free_spend(0);
        }
    }

    pub fn append(&mut self, tab: i16, list: Vec<(u32, u32)>) {
        if let Some(items) = usize::try_from(tab).ok().and_then(|tab| self.tabs.get_mut(tab)) {
            items.extend(list);
        }
    }

    pub fn select_tab(&mut self, tab: usize) -> bool {
        if self.tabs.get(tab).is_none_or(Vec::is_empty) {
            return false;
        }
        self.selected_tab = tab;
        self.found = None;
        self.page = 0;
        true
    }

    /// The goods the pages show: what the search found, else the tab's. Each with its price and tab.
    fn goods(&self) -> Vec<(u32, u32, u16)> {
        match &self.found {
            Some(found) => found.clone(),
            None => self.tabs[self.selected_tab].iter().map(|&(item, price)| (item, price, self.selected_tab as u16)).collect(),
        }
    }

    /// The goods on the page in front.
    fn shown(&self) -> Vec<(u32, u32, u16)> {
        self.goods().into_iter().skip(self.page * PAGE).take(PAGE).collect()
    }

    pub fn pages(&self) -> usize {
        self.goods().len().div_ceil(PAGE)
    }

    /// A page button: 0 first, 1 previous, 2 next, 3 last.
    pub fn turn(&mut self, arrow: usize) {
        let last = self.pages().saturating_sub(1);
        self.page = match arrow {
            0 => 0,
            1 => self.page.saturating_sub(1),
            2 => (self.page + 1).min(last),
            _ => last,
        };
    }

    /// Shows every tab's goods whose name holds the typed words, as the game does (capitals count); nothing typed
    /// goes back to the tab.
    pub fn search(&mut self, items: &HashMap<u32, ItemInfo>) {
        let wanted = self.typed_search.trim();
        self.found = (!wanted.is_empty()).then(|| {
            let named = |&&(item, _): &&(u32, u32)| inventory::item_name(items, item, true, 0).contains(wanted);
            self.tabs.iter().enumerate().flat_map(|(tab, list)| list.iter().filter(named).map(move |&(item, price)| (item, price, tab as u16))).collect()
        });
        self.page = 0;
    }

    /// Enter in a text box: it lets the keyboard go, and the search box searches.
    pub fn enter(&mut self, items: &HashMap<u32, ItemInfo>) {
        self.typing = false;
        if self.field == Field::Search {
            self.search(items);
        }
    }

    fn cart_rows(&self) -> usize {
        if crate::window::glass() { GLASS_CART_ROWS } else { CART_ROWS }
    }

    fn cart_most(&self) -> usize {
        self.cart.len().saturating_sub(self.cart_rows())
    }

    pub fn scroll_cart(&mut self, lines: i32) {
        self.cart_scroll = (self.cart_scroll as i64 + i64::from(lines)).clamp(0, self.cart_most() as i64) as usize;
    }

    /// The wheel turned over the window: it scrolls the list being bought.
    pub fn scroll_at(&mut self, cursor: [f32; 2], rows: i32) {
        if crate::window::glass() {
            if !self.frame.open || self.frame.minimized {
                return;
            }
            let local = offset(cursor, self.frame.position.map(|v| -v));
            if contains([GLASS_CART_BOX[0], GLASS_CART_BOX[1]], [GLASS_CART_BOX[2], GLASS_CART_BOX[3]], local) {
                self.scroll_cart(rows);
            }
            return;
        }
        if self.frame.local(cursor, HEIGHT).is_some_and(|local| contains(CART, CART_SIZE, local)) {
            self.scroll_cart(rows);
        }
    }

    fn clamp_cart_scroll(&mut self) {
        self.cart_scroll = self.cart_scroll.min(self.cart_most());
    }

    /// The list's scroll arrows, at the ends of its bar: up, down.
    fn bar_arrows() -> [[f32; 2]; 2] {
        let x = CART[0] + CART_SIZE[0] - BAR;
        [[x, CART[1]], [x, CART[1] + CART_SIZE[1] - BAR]]
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        if crate::window::glass() {
            if !self.frame.open {
                return None;
            }
            let h = if self.frame.minimized { GLASS_HEADER_H } else { GLASS_H };
            let local = offset(cursor, self.frame.position.map(|v| -v));
            if !contains([0.0, 0.0], [GLASS_W, h], local) {
                return None;
            }
            let in_rect = |r: [f32; 4]| contains([r[0], r[1]], [r[2], r[3]], local);
            if in_rect(GLASS_CLOSE_BTN) {
                return Some(Hit::Title(TitleHit::Close));
            }
            if in_rect(GLASS_MIN_BTN) {
                return Some(Hit::Title(TitleHit::Minimize));
            }
            if local[1] < GLASS_HEADER_H {
                return Some(Hit::Title(TitleHit::Title));
            }
            if self.frame.minimized {
                return Some(Hit::Window);
            }
            for tab in 0..self.tabs.len() {
                if contains([GLASS_TABS_AT[0] + tab as f32 * GLASS_TAB_STEP, GLASS_TABS_AT[1]], GLASS_TAB_SIZE, local) {
                    return Some(Hit::Tab(tab));
                }
            }
            for cell in 0..self.shown().len() {
                let cpos = [
                    GLASS_GOODS_AT[0] + (cell % GOOD_COLUMNS) as f32 * GLASS_GOOD_STEP[0],
                    GLASS_GOODS_AT[1] + (cell / GOOD_COLUMNS) as f32 * GLASS_GOOD_STEP[1],
                ];
                if contains([cpos[0] + GLASS_ADD_LOCAL[0], cpos[1] + GLASS_ADD_LOCAL[1]], [GLASS_ADD_LOCAL[2], GLASS_ADD_LOCAL[3]], local) {
                    return Some(Hit::Add(cell));
                }
            }
            for (arrow, &rect) in GLASS_ARROWS.iter().enumerate() {
                if in_rect(rect) {
                    return Some(Hit::Arrow(arrow));
                }
            }
            let visible = self.cart.len().saturating_sub(self.cart_scroll).min(GLASS_CART_ROWS);
            for row in 0..visible {
                let ry = GLASS_CART_BOX[1] + 4.0 + row as f32 * GLASS_CART_STEP;
                let rx = GLASS_CART_BOX[0];
                let line = row + self.cart_scroll;
                if contains([rx + GLASS_CART_ROW_W - 18.0, ry + 3.0], [15.0, 15.0], local) {
                    return Some(Hit::CartRemove(line));
                }
                if contains([rx + 44.0, ry + 29.0], [16.0, 16.0], local) {
                    return Some(Hit::CartAmount(line, false));
                }
                if contains([rx + 84.0, ry + 29.0], [16.0, 16.0], local) {
                    return Some(Hit::CartAmount(line, true));
                }
            }
            if contains([GLASS_CART_BAR_X - 2.0, GLASS_CART_BOX[1]], [12.0, 16.0], local) {
                return Some(Hit::CartScroll(false));
            }
            if contains([GLASS_CART_BAR_X - 2.0, GLASS_CART_BOX[1] + GLASS_CART_BOX[3] - 16.0], [12.0, 16.0], local) {
                return Some(Hit::CartScroll(true));
            }
            if in_rect(GLASS_SEARCH_ICON_BTN) && !self.typed_search.trim().is_empty() {
                return Some(Hit::Search);
            }
            return Some(
                [
                    (GLASS_SEARCH_FIELD, Hit::SearchField),
                    (GLASS_REFRESH_BTN, Hit::Refresh),
                    (GLASS_CHARGE_BTN, Hit::Charge),
                    (GLASS_FREE_FIELD, Hit::FreeSpend),
                    (GLASS_BUY_BTN, Hit::Buy),
                ]
                .into_iter()
                .find(|&(rect, _)| in_rect(rect))
                .map_or(Hit::Window, |(_, hit)| hit),
            );
        }
        let local = self.frame.local(cursor, HEIGHT)?;
        // The window has no minimize button: its place is plain title bar.
        match self.frame.title_hit(local) {
            Some(TitleHit::Minimize) => return Some(Hit::Title(TitleHit::Title)),
            Some(hit) => return Some(Hit::Title(hit)),
            None => {}
        }
        for tab in 0..self.tabs.len() {
            if contains(offset(TABS, [tab as f32 * TAB_STEP, 0.0]), TAB_SIZE, local) {
                return Some(Hit::Tab(tab));
            }
        }
        for cell in 0..self.shown().len() {
            if contains(offset(cell_place(cell), ADD), ADD_SIZE, local) {
                return Some(Hit::Add(cell));
            }
        }
        for (arrow, &(place, size)) in ARROWS.iter().enumerate() {
            if contains(place, size, local) {
                return Some(Hit::Arrow(arrow));
            }
        }
        for row in 0..self.cart.len().saturating_sub(self.cart_scroll).min(CART_ROWS) {
            let place = row_place(row);
            let line = row + self.cart_scroll;
            if contains(offset(place, ROW_REMOVE), ROW_REMOVE_SIZE, local) {
                return Some(Hit::CartRemove(line));
            }
            for (spot, more) in [(ROW_MORE, true), (ROW_LESS, false)] {
                if contains(offset(place, spot), ROW_ARROW, local) {
                    return Some(Hit::CartAmount(line, more));
                }
            }
        }
        for (place, down) in Self::bar_arrows().into_iter().zip([false, true]) {
            if contains(place, [BAR, BAR], local) {
                return Some(Hit::CartScroll(down));
            }
        }
        Some(
            [
                (SEARCH_FIELD, SEARCH_FIELD_SIZE, Hit::SearchField),
                (SEARCH, SEARCH_SIZE, Hit::Search),
                (REFRESH, REFRESH_SIZE, Hit::Refresh),
                (CHARGE, CHARGE_SIZE, Hit::Charge),
                (FREE_FIELD, FREE_SIZE, Hit::FreeSpend),
                (BUY, BUY_SIZE, Hit::Buy),
            ]
            .into_iter()
            .find(|&(place, size, _)| contains(place, size, local))
            .map_or(Hit::Window, |(_, _, hit)| hit),
        )
    }

    pub fn click(&mut self, hit: Hit) -> Option<Action> {
        self.typing = matches!(hit, Hit::FreeSpend | Hit::SearchField);
        match hit {
            Hit::Title(TitleHit::Close) => return Some(Action::Close),
            Hit::Title(TitleHit::Minimize) => self.frame.minimized = !self.frame.minimized,
            Hit::Title(_) => {}
            Hit::Tab(tab) => _ = self.select_tab(tab),
            Hit::Add(cell) => {
                if let Some(&(item, price, tab)) = self.shown().get(cell) {
                    let amount = self.cart.iter().find(|line| line.0 == item && line.2 == tab).map_or(1, |line| line.1.saturating_add(1));
                    self.add_to_cart(item, amount.min(99), tab, price);
                }
            }
            Hit::Arrow(arrow) => self.turn(arrow),
            Hit::SearchField => self.field = Field::Search,
            Hit::Search => return Some(Action::Search),
            // ponytail: the game's Refresh wasn't read; here it drops the search and shows the tab again.
            Hit::Refresh => {
                self.typed_search.clear();
                self.found = None;
                self.page = 0;
            }
            Hit::CartAmount(row, more) => {
                if let Some(&(item, amount, tab, _)) = self.cart.get(row) {
                    if more {
                        self.set_amount(item, tab, amount.saturating_add(1).min(99));
                    } else if amount == 1 {
                        self.remove(item, tab);
                    } else {
                        self.set_amount(item, tab, amount - 1);
                    }
                }
            }
            Hit::CartRemove(row) => {
                if let Some(&(item, _, tab, _)) = self.cart.get(row) {
                    self.remove(item, tab);
                }
            }
            Hit::CartScroll(down) => self.scroll_cart(if down { 1 } else { -1 }),
            Hit::FreeSpend => self.field = Field::Free,
            Hit::Buy if !self.cart.is_empty() => return Some(Action::Buy),
            // ponytail: Charge opens the server's payment page in the game; it does nothing here.
            Hit::Charge | Hit::Buy | Hit::Window => {}
        }
        None
    }

    pub fn type_text(&mut self, text: &str) {
        if self.field == Field::Search {
            let room = SEARCH_LIMIT.saturating_sub(self.typed_search.chars().count());
            self.typed_search.extend(text.chars().filter(|letter| !letter.is_control()).take(room));
            return;
        }
        let room = 10usize.saturating_sub(self.typed_free.len());
        let more: String = text.chars().filter(char::is_ascii_digit).take(room).collect();
        self.typed_free.push_str(&more);
        let amount = self.typed_free.parse().unwrap_or(0);
        self.set_free_spend(amount);
    }

    pub fn backspace(&mut self) {
        if self.field == Field::Search {
            self.typed_search.pop();
            return;
        }
        self.typed_free.pop();
        let amount = self.typed_free.parse().unwrap_or(0);
        self.set_free_spend(amount);
    }

    /// The pictures to load: the page's goods and the list's.
    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let shown = self.shown();
        shown
            .iter()
            .map(|line| line.0)
            .chain(self.cart.iter().map(|line| line.0))
            .filter_map(|id| items.get(&id).map(|info| picture_path(info, true)))
            .collect()
    }

    /// Each good on the page with its button, the one that puts it on the list.
    pub fn item_boxes(&self) -> Vec<(u32, [f32; 4])> {
        if crate::window::glass() {
            return self
                .shown()
                .iter()
                .enumerate()
                .map(|(cell, &(item, ..))| {
                    let cpos = [
                        GLASS_GOODS_AT[0] + (cell % GOOD_COLUMNS) as f32 * GLASS_GOOD_STEP[0],
                        GLASS_GOODS_AT[1] + (cell / GOOD_COLUMNS) as f32 * GLASS_GOOD_STEP[1],
                    ];
                    let place = self.frame.at([cpos[0] + GLASS_ADD_LOCAL[0], cpos[1] + GLASS_ADD_LOCAL[1]]);
                    (item, [place[0], place[1], GLASS_ADD_LOCAL[2], GLASS_ADD_LOCAL[3]])
                })
                .collect();
        }
        self.shown()
            .iter()
            .enumerate()
            .map(|(cell, &(item, ..))| {
                let place = self.frame.at(offset(cell_place(cell), ADD));
                (item, [place[0], place[1], ADD_SIZE[0], ADD_SIZE[1]])
            })
            .collect()
    }

    /// The buy button, and the title bar's close button: the window has no other.
    pub fn button_boxes(&self) -> [(&'static str, [f32; 4]); 2] {
        if crate::window::glass() {
            let buy = self.frame.at([GLASS_BUY_BTN[0], GLASS_BUY_BTN[1]]);
            let close = self.frame.at([GLASS_CLOSE_BTN[0], GLASS_CLOSE_BTN[1]]);
            return [
                ("cashshop_buy", [buy[0], buy[1], GLASS_BUY_BTN[2], GLASS_BUY_BTN[3]]),
                ("cashshop_close", [close[0], close[1], GLASS_CLOSE_BTN[2], GLASS_CLOSE_BTN[3]]),
            ];
        }
        let buy = self.frame.at(BUY);
        let close = self.frame.at(self.frame.close_button());
        [("cashshop_buy", [buy[0], buy[1], BUY_SIZE[0], BUY_SIZE[1]]), ("cashshop_close", [close[0], close[1], TITLE_BUTTON[0], TITLE_BUTTON[1]])]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: Option<&'a crate::glass::Assets>,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        messages: &[String],
        font: &Font,
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        if let Some(glass) = glass {
            self.draw_glass(layer, tooltip, chrome, glass, icons, items, messages, font, pointer, caret);
            return;
        }
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let at = |local| self.frame.at(local);
        let picture = |item: u32| items.get(&item).and_then(|info| icons.get(&picture_path(info, true))).and_then(Option::as_ref);
        // Text in the middle of a `width`, or ending at `place`.
        let centred = |text: &str, place: [f32; 2], width: f32| at(offset(place, [((width - font.width(text)) / 2.0).floor(), 0.0]));
        let ending = |text: &str, place: [f32; 2]| at(offset(place, [-font.width(text), 0.0]));
        let hit = self.hit(pointer.0);
        // A button's picture: normal, under the pointer, held down.
        let look = |target: Hit| usize::from(hit == Some(target)) + usize::from(hit == Some(target) && pointer.1);
        match &assets.background {
            Some(background) => layer.sprites.push((background, at([0.0, 0.0]), [WIDTH, HEIGHT])),
            None => layer.sprites.push((&assets.fill, at([0.0, 0.0]), [WIDTH, HEIGHT])),
        }
        // The background brings its own title bar: the base and close buttons and the title go on it.
        let base = chrome.button(0, contains(at(BASE_BUTTON), TITLE_BUTTON, pointer.0));
        layer.sprites.push((base, at(BASE_BUTTON), base.size));
        self.frame.draw_bare_title(layer, chrome, message(TITLE_MESSAGE), pointer.0);

        for (tab, &name) in TAB_MESSAGES.iter().enumerate().take(self.tabs.len()) {
            let place = offset(TABS, [tab as f32 * TAB_STEP, 0.0]);
            let state = if self.tabs[tab].is_empty() {
                2
            } else if tab == self.selected_tab && self.found.is_none() {
                0
            } else {
                1
            };
            if let Some(texture) = &assets.tabs[tab][state] {
                layer.sprites.push((texture, at(place), TAB_SIZE));
            }
            if hit == Some(Hit::Tab(tab)) {
                crate::window::tooltip(tooltip, chrome, font, message(name), at(offset(place, [0.0, -20.0])), WHITE);
            }
        }

        for (cell, &(item, price, _)) in self.shown().iter().enumerate() {
            let place = cell_place(cell);
            layer.sprites.push((assets.cell.as_ref().unwrap_or(&assets.fill), at(place), GOOD_SIZE));
            let name = inventory::item_name(items, item, true, 0);
            // The top 24 px of a cell show its whole name, 20 px above the cell.
            if contains(at(place), [GOOD_SIZE[0], 24.0], pointer.0) {
                crate::window::tooltip(tooltip, chrome, font, &name, at(offset(place, [0.0, -20.0])), WHITE);
            }
            let name = crate::window::fit(font, &name, GOOD_NAME_WIDTH);
            layer.texts.push((name.clone(), centred(&name, offset(place, GOOD_NAME), GOOD_SIZE[0]), GOOD_NAME_COLOR));
            if let Some(picture) = picture(item) {
                layer.sprites.push((picture, at(offset(place, GOOD_PICTURE)), picture.size));
            }
            let price = group(u64::from(price));
            layer.texts.push((price.clone(), ending(&price, offset(place, GOOD_PRICE)), WHITE));
            let button = offset(place, ADD);
            if let Some(image) = &assets.add[look(Hit::Add(cell))] {
                layer.sprites.push((image, at(button), ADD_SIZE));
            }
            let label = message(ADD_MESSAGE);
            layer.texts.push((label.to_owned(), centred(label, offset(button, [0.0, ((ADD_SIZE[1] - font.line_height()) / 2.0).floor()]), ADD_SIZE[0]), BLACK));
        }
        for (arrow, &(place, size)) in ARROWS.iter().enumerate() {
            if let Some(image) = &assets.arrows[arrow][usize::from(hit == Some(Hit::Arrow(arrow)))] {
                layer.sprites.push((image, at(place), size));
            }
        }
        let pages = self.pages();
        let page = if pages == 0 { "0 / 0".to_owned() } else { format!("{} / {pages}", self.page + 1) };
        layer.texts.push((page.clone(), centred(&page, PAGE_TEXT, PAGE_TEXT_WIDTH), PAGE_COLOR));

        // The search box is in the background; nothing typed shows what it is for, in grey.
        let searching = self.typing && self.field == Field::Search;
        let (typed, color) = match (self.typed_search.is_empty() && !searching, searching && caret) {
            (true, _) => (message(SEARCH_MESSAGE).to_owned(), GREY),
            (false, true) => (format!("{}|", self.typed_search), BLACK),
            (false, false) => (self.typed_search.clone(), BLACK),
        };
        layer.texts.push((typed, at(offset(SEARCH_FIELD, [2.0, 0.0])), color));
        for (target, place, size, images, label) in [
            (Hit::Search, SEARCH, SEARCH_SIZE, &assets.search, ""),
            (Hit::Refresh, REFRESH, REFRESH_SIZE, &assets.refresh, message(REFRESH_MESSAGE)),
            (Hit::Charge, CHARGE, CHARGE_SIZE, &assets.charge, message(CHARGE_MESSAGE)),
            (Hit::Buy, BUY, BUY_SIZE, &assets.buy, message(BUY_MESSAGE)),
        ] {
            match &images[look(target)] {
                Some(image) => layer.sprites.push((image, at(place), size)),
                None => layer.sprites.push((&chrome.border, at(place), size)),
            }
            layer.texts.push((label.to_owned(), centred(label, offset(place, [0.0, ((size[1] - font.line_height()) / 2.0).floor()]), size[0]), BLACK));
        }

        // The heading over its own shadow, and the cash points beside the coin.
        let heading = message(CART_MESSAGE);
        layer.texts.push((heading.to_owned(), centred(heading, offset(HEADING, [1.0, 1.0]), CART_SIZE[0]), BLACK));
        layer.texts.push((heading.to_owned(), centred(heading, HEADING, CART_SIZE[0]), WHITE));
        let cash = group(u64::from(self.cash_points));
        layer.texts.push((cash.clone(), ending(&cash, CASH), WHITE));

        layer.sprites.push((assets.cart.as_ref().unwrap_or(&assets.fill), at(CART), CART_SIZE));
        for (row, &(item, amount, _, price)) in self.cart.iter().skip(self.cart_scroll).take(CART_ROWS).enumerate() {
            let place = row_place(row);
            let line = row + self.cart_scroll;
            layer.sprites.push((assets.row.as_ref().unwrap_or(&assets.fill), at(place), CART_ROW_SIZE));
            if let Some(picture) = picture(item) {
                layer.sprites.push((picture, at(offset(place, ROW_PICTURE)), [(picture.size[0] / 2.0).floor(), (picture.size[1] / 2.0).floor()]));
            }
            let name = inventory::item_name(items, item, true, 0);
            // The name strip shows the whole name, 10 px above the row.
            if contains(at(offset(place, ROW_NAME)), [ROW_NAME_WIDTH, 12.0], pointer.0) {
                crate::window::tooltip(tooltip, chrome, font, &name, at(offset(place, [0.0, -10.0])), WHITE);
            }
            layer.texts.push((crate::window::fit(font, &name, ROW_NAME_WIDTH), at(offset(place, ROW_NAME)), ROW_NAME_COLOR));
            let amount = amount.to_string();
            layer.texts.push((amount.clone(), centred(&amount, offset(place, ROW_AMOUNT), ROW_AMOUNT_WIDTH), BLACK));
            let price = format!("{price} C");
            layer.texts.push((price.clone(), ending(&price, offset(place, ROW_PRICE)), BLACK));
            for (spot, more, images) in [(ROW_MORE, true, &assets.more), (ROW_LESS, false, &assets.less)] {
                if let Some(image) = &images[look(Hit::CartAmount(line, more))] {
                    layer.sprites.push((image, at(offset(place, spot)), ROW_ARROW));
                }
            }
            if let Some(image) = &assets.remove {
                layer.sprites.push((image, at(offset(place, ROW_REMOVE)), ROW_REMOVE_SIZE));
            }
        }
        // ponytail: the bar's arrows and the wheel scroll the list; its thumb shows the place but can't be dragged.
        for (image, place) in assets.bar.iter().zip(Self::bar_arrows()) {
            if let Some(image) = image {
                layer.sprites.push((image, at(place), [BAR, BAR]));
            }
        }
        if let (Some(thumb), most @ 1..) = (&assets.thumb, self.cart_most()) {
            let track = CART_SIZE[1] - 2.0 * BAR;
            let length = (track * CART_ROWS as f32 / self.cart.len() as f32).floor();
            let top = ((track - length) * self.cart_scroll as f32 / most as f32).floor();
            layer.sprites.push((thumb, at([CART[0] + CART_SIZE[0] - BAR, CART[1] + BAR + top]), [BAR, length]));
        }

        // Free points, how many of them to spend (typed), and the cash points owned.
        let points = |value: u32| format!("{} C", group(u64::from(value)));
        for (id, number, y) in [
            (FREE_MESSAGE, points(self.free_points), POINT_LINES[0]),
            (FREE_SPEND_MESSAGE, "C".to_owned(), POINT_LINES[1]),
            (OWNED_MESSAGE, points(self.cash_points), POINT_LINES[2]),
        ] {
            layer.texts.push((message(id).to_owned(), at([LABELS, y]), BLACK));
            layer.texts.push((number.clone(), ending(&number, [NUMBERS, y]), BLACK));
        }
        layer.sprites.push((&assets.field, at(FREE_FIELD), FREE_SIZE));
        let typed = if self.typing && self.field == Field::Free && caret { format!("{}|", self.typed_free) } else { self.typed_free.clone() };
        layer.texts.push((typed, at(offset(FREE_FIELD, [2.0, 0.0])), BLACK));
        let total = points(self.cart_total());
        layer.texts.push((total.clone(), centred(&total, TOTAL, BUY_SIZE[0]), WHITE));
    }

    /// Renders the redesigned Glass 2026 HD Cash Shop matching Vigrid's 2-column navy-gold layout.
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a crate::glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        messages: &[String],
        font: &Font,
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        if !self.frame.open {
            return;
        }
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let at = |local: [f32; 2]| self.frame.at(local);
        let picture = |item: u32| items.get(&item).and_then(|info| icons.get(&picture_path(info, true))).and_then(Option::as_ref);
        let hit = self.hit(pointer.0);
        let h = if self.frame.minimized { GLASS_HEADER_H } else { GLASS_H };

        // 1. Chamfered midnight-navy + antique-gold main frame + header tint + top cyan accent.
        glass.tech.panel.draw(layer, self.frame.position, [GLASS_W, h]);
        layer.sprites.push((&glass.tech.header_tint, at([6.0, 4.0]), [GLASS_W - 12.0, GLASS_HEADER_H - 4.0]));
        layer.sprites.push((&glass.tech.cyan_accent, at([220.0, 0.0]), [160.0, 2.0]));

        // Winged shield crest + gold title banner (`CASH SHOP`).
        let [b_left, b_mid, b_right] = &glass.tech.banner;
        let mid_w = 136.0;
        layer.sprites.push((b_left, at([0.0, 0.0]), b_left.size));
        layer.sprites.push((b_mid, at([b_left.size[0], 0.0]), [mid_w, b_mid.size[1]]));
        layer.sprites.push((b_right, at([b_left.size[0] + mid_w, 0.0]), b_right.size));
        let ty = ((GLASS_HEADER_H - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, "CASH SHOP".to_owned(), at([b_left.size[0] + 6.0, ty]), crate::glass::GOLD_TEXT, true);

        // Minimize (`—`) & Close (`×`) buttons.
        for (rect, close, target) in [(GLASS_MIN_BTN, false, Hit::Title(TitleHit::Minimize)), (GLASS_CLOSE_BTN, true, Hit::Title(TitleHit::Close))] {
            crate::glass::draw_title_button(layer, glass, at([rect[0], rect[1]]), [rect[2], rect[3]], close, hit == Some(target));
        }

        if self.frame.minimized {
            return;
        }

        // 2. Vertical antique-gold divider splitting Left Catalog and Right Buy List.
        layer.sprites.push((&glass.tech.rule_line, at([GLASS_SPLIT_X, 42.0]), [1.0, GLASS_H - 54.0]));
        layer.sprites.push((&glass.tech.line_gold, at([GLASS_SPLIT_X - 4.0, 42.0]), [9.0, 1.0]));
        layer.sprites.push((&glass.tech.line_gold, at([GLASS_SPLIT_X - 4.0, GLASS_H - 12.0]), [9.0, 1.0]));

        // 3. Left Hero Special Offer Banner (`VIGRID CASH SHOP • SPECIAL OFFER`).
        glass.tech.tab_gold.draw(layer, at([GLASS_BANNER[0], GLASS_BANNER[1]]), [GLASS_BANNER[2], GLASS_BANNER[3]]);
        layer.sprites.push((&glass.tech.header_tint, at([GLASS_BANNER[0] + 4.0, GLASS_BANNER[1] + 4.0]), [GLASS_BANNER[2] - 8.0, GLASS_BANNER[3] - 8.0]));
        let banner_txt = "VIGRID CASH SHOP • SPECIAL OFFER";
        let bw = font.ui_bold_width(banner_txt);
        let bx = GLASS_BANNER[0] + ((GLASS_BANNER[2] - bw) * 0.5).floor();
        let by = GLASS_BANNER[1] + ((GLASS_BANNER[3] - font.line_height()) * 0.5).floor();
        let line_y = GLASS_BANNER[1] + (GLASS_BANNER[3] * 0.5).floor();
        layer.sprites.push((&glass.tech.line_gold, at([GLASS_BANNER[0] + 24.0, line_y]), [(bx - GLASS_BANNER[0] - 42.0).max(0.0), 1.0]));
        layer.sprites.push((&glass.tech.line_gold, at([bx + bw + 18.0, line_y]), [(GLASS_BANNER[0] + GLASS_BANNER[2] - bx - bw - 42.0).max(0.0), 1.0]));
        layer.sprites.push((&glass.tech.diamond_emblem, at([GLASS_BANNER[0] + 18.0, line_y - 6.0]), glass.tech.diamond_emblem.size));
        layer.sprites.push((&glass.tech.diamond_emblem, at([GLASS_BANNER[0] + GLASS_BANNER[2] - 46.0, line_y - 6.0]), glass.tech.diamond_emblem.size));
        crate::glass::shadowed(layer, banner_txt.to_owned(), at([bx, by]), crate::glass::GOLD_TEXT, true);

        // 4. Nine Category Tabs with distinct crisp badges/icons + localized hover tooltip.
        let tab_glyphs = ["N", "★", "NEW", "RENT", "GEAR", "BUFF", "USE", "ETC", "%"];
        for (tab, &name_id) in TAB_MESSAGES.iter().enumerate().take(self.tabs.len()) {
            let tx = GLASS_TABS_AT[0] + tab as f32 * GLASS_TAB_STEP;
            let ty = GLASS_TABS_AT[1];
            let empty = self.tabs[tab].is_empty();
            let active = !empty && tab == self.selected_tab && self.found.is_none();
            let hov = hit == Some(Hit::Tab(tab));
            if active {
                glass.tech.btn_primary[usize::from(hov)].draw(layer, at([tx, ty]), GLASS_TAB_SIZE);
                let dx = tx + ((GLASS_TAB_SIZE[0] - glass.tech.bullet_diamond.size[0]) * 0.5).floor();
                layer.sprites.push((&glass.tech.bullet_diamond, at([dx, ty + GLASS_TAB_SIZE[1] - 4.0]), glass.tech.bullet_diamond.size));
            } else if empty {
                glass.slot.draw(layer, at([tx, ty]), GLASS_TAB_SIZE);
            } else {
                (if hov { &glass.tech.tab_gold } else { &glass.tech.tab_dark }).draw(layer, at([tx, ty]), GLASS_TAB_SIZE);
            }
            if tab == 1 {
                let ix = tx + ((GLASS_TAB_SIZE[0] - glass.tech.icon_star.size[0]) * 0.5).floor();
                let iy = ty + ((GLASS_TAB_SIZE[1] - glass.tech.icon_star.size[1]) * 0.5).floor();
                layer.sprites.push((&glass.tech.icon_star, at([ix, iy]), glass.tech.icon_star.size));
            } else {
                let g = tab_glyphs[tab];
                let gx = tx + ((GLASS_TAB_SIZE[0] - font.ui_bold_width(g)) * 0.5).floor();
                let gy = ty + ((GLASS_TAB_SIZE[1] - font.line_height()) * 0.5).floor();
                let col = if active {
                    crate::glass::GOLD_TEXT
                } else if empty {
                    [0x5E, 0x6E, 0x84]
                } else if hov {
                    crate::glass::GOLD_TEXT
                } else {
                    [0xC0, 0xCE, 0xE2]
                };
                crate::glass::shadowed(layer, g.to_owned(), at([gx, gy]), col, true);
            }
            if hov {
                let lbl = message(name_id);
                let tip = if lbl.is_empty() { tab_glyphs[tab] } else { lbl };
                window::tooltip(tooltip, chrome, font, tip, at([tx, ty - 22.0]), WHITE);
            }
        }
        layer.sprites.push((&glass.tech.rule_line, at([GLASS_TABS_AT[0], GLASS_TABS_AT[1] + GLASS_TAB_SIZE[1] + 2.0]), [510.0, 1.0]));

        // 5. 3×3 Grid of 9 Chamfered Item Cards (always draws all 9 frames for crisp RPG catalog feel).
        let shown = self.shown();
        for cell in 0..PAGE {
            let cx = GLASS_GOODS_AT[0] + (cell % GOOD_COLUMNS) as f32 * GLASS_GOOD_STEP[0];
            let cy = GLASS_GOODS_AT[1] + (cell / GOOD_COLUMNS) as f32 * GLASS_GOOD_STEP[1];
            let Some(&(item, price, _)) = shown.get(cell) else {
                glass.slot.draw(layer, at([cx, cy]), GLASS_GOOD_SIZE);
                continue;
            };
            let card_hov = contains(at([cx, cy]), GLASS_GOOD_SIZE, pointer.0);
            (if card_hov { &glass.slot_hover } else { &glass.tech.row_bar }).draw(layer, at([cx, cy]), GLASS_GOOD_SIZE);

            // Portrait frame on left (`60×74`).
            let pbox = [cx + 8.0, cy + 10.0];
            glass.slot.draw(layer, at(pbox), [60.0, 74.0]);
            if let Some(pic) = picture(item) {
                let s = (52.0 / pic.size[0].max(1.0)).min(66.0 / pic.size[1].max(1.0)).min(1.0);
                let sz = [pic.size[0] * s, pic.size[1] * s];
                let px = pbox[0] + ((60.0 - sz[0]) * 0.5).floor();
                let py = pbox[1] + ((74.0 - sz[1]) * 0.5).floor();
                layer.sprites.push((pic, at([px, py]), sz));
            }

            // Item name (top right) + hover full-name tooltip.
            let full_name = inventory::item_name(items, item, true, 0);
            if card_hov && hit != Some(Hit::Add(cell)) {
                window::tooltip(tooltip, chrome, font, &full_name, at([cx, cy - 22.0]), WHITE);
            }
            let name_lines = window::wrap(font, &full_name, GLASS_GOOD_SIZE[0] - 82.0, 2);
            for (r, line) in name_lines.into_iter().enumerate() {
                crate::glass::shadowed(layer, line, at([cx + 76.0, cy + 10.0 + r as f32 * 14.0]), crate::glass::TEXT, true);
            }

            // Price in bright antique gold.
            let price_str = format!("{} C", group(u64::from(price)));
            crate::glass::shadowed(layer, price_str, at([cx + 76.0, cy + 43.0]), crate::glass::GOLD_TEXT, true);

            // `+ ADD` button.
            let add_hov = hit == Some(Hit::Add(cell));
            let add_at = [cx + GLASS_ADD_LOCAL[0], cy + GLASS_ADD_LOCAL[1]];
            let add_btn = if add_hov { &glass.tech.btn_primary[1] } else { &glass.tech.btn_secondary[0] };
            add_btn.draw(layer, at(add_at), [GLASS_ADD_LOCAL[2], GLASS_ADD_LOCAL[3]]);
            let raw_add = message(ADD_MESSAGE);
            let add_lbl = if raw_add.is_empty() { "ADD".to_owned() } else { raw_add.to_uppercase() };
            let ax = add_at[0] + ((GLASS_ADD_LOCAL[2] - font.ui_bold_width(&add_lbl)) * 0.5).floor();
            let ay = add_at[1] + ((GLASS_ADD_LOCAL[3] - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, add_lbl, at([ax, ay]), crate::glass::TEXT, true);
        }

        // 6. Centered Pagination (`« ‹ 0 / 0 › »`).
        let glyphs = ["«", "‹", "›", "»"];
        for (arrow, &rect) in GLASS_ARROWS.iter().enumerate() {
            let hov = hit == Some(Hit::Arrow(arrow));
            if hov {
                glass.button_hover.draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
            }
            let gx = rect[0] + ((rect[2] - font.width(glyphs[arrow])) * 0.5).floor();
            let gy = rect[1] + ((rect[3] - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, glyphs[arrow].to_owned(), at([gx, gy]), if hov { crate::glass::GOLD_TEXT } else { [0x90, 0xC8, 0xF0] }, true);
        }
        let pages = self.pages();
        let page_str = if pages == 0 { "0 / 0".to_owned() } else { format!("{} / {pages}", self.page + 1) };
        let px = GLASS_ARROWS[1][0]
            + GLASS_ARROWS[1][2]
            + ((GLASS_ARROWS[2][0] - (GLASS_ARROWS[1][0] + GLASS_ARROWS[1][2]) - font.ui_bold_width(&page_str)) * 0.5).floor();
        let py = GLASS_ARROWS[0][1] + ((GLASS_ARROWS[0][3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, page_str, at([px, py]), crate::glass::TEXT, true);

        // 7. Bottom Search Bar + `REFRESH` button.
        let searching = self.typing && self.field == Field::Search;
        (if searching { &glass.slot_cyan } else { &glass.slot }).draw(
            layer,
            at([GLASS_SEARCH_FIELD[0], GLASS_SEARCH_FIELD[1]]),
            [GLASS_SEARCH_FIELD[2], GLASS_SEARCH_FIELD[3]],
        );
        layer.sprites.push((&glass.tech.icon_search, at([GLASS_SEARCH_FIELD[0] + 8.0, GLASS_SEARCH_FIELD[1] + 7.0]), [14.0, 14.0]));
        let sy = GLASS_SEARCH_FIELD[1] + ((GLASS_SEARCH_FIELD[3] - font.line_height()) * 0.5).floor();
        if self.typed_search.is_empty() && !searching {
            crate::glass::shadowed(layer, "Search items...".to_owned(), at([GLASS_SEARCH_FIELD[0] + 28.0, sy]), crate::glass::MUTED, false);
        } else {
            let fitted = window::fit(font, &self.typed_search, GLASS_SEARCH_FIELD[2] - 40.0);
            let qw = font.width(&fitted);
            crate::glass::shadowed(layer, fitted, at([GLASS_SEARCH_FIELD[0] + 28.0, sy]), crate::glass::TEXT, false);
            if searching && caret {
                layer.sprites.push((&glass.tech.line_cyan, at([GLASS_SEARCH_FIELD[0] + 29.0 + qw, GLASS_SEARCH_FIELD[1] + 6.0]), [1.5, 16.0]));
            }
        }
        let ref_hov = hit == Some(Hit::Refresh);
        glass.tech.btn_secondary[usize::from(ref_hov)].draw(
            layer,
            at([GLASS_REFRESH_BTN[0], GLASS_REFRESH_BTN[1]]),
            [GLASS_REFRESH_BTN[2], GLASS_REFRESH_BTN[3]],
        );
        let rx = GLASS_REFRESH_BTN[0] + ((GLASS_REFRESH_BTN[2] - font.ui_bold_width("REFRESH")) * 0.5).floor();
        let ry = GLASS_REFRESH_BTN[1] + ((GLASS_REFRESH_BTN[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, "REFRESH".to_owned(), at([rx, ry]), if ref_hov { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, true);

        // 8. Right Column: `BUY LIST`, Cash Balance + `CHARGING`, Cart Slots, Points Summary, `PURCHASE`.
        let buy_hdr = "BUY LIST";
        let hdr_w = 16.0 + font.ui_bold_width(buy_hdr);
        let hx = GLASS_CART_BOX[0] + ((GLASS_CART_BOX[2] - hdr_w) * 0.5).floor();
        layer.sprites.push((&glass.tech.icon_guild, at([hx, 45.0]), [12.0, 12.0]));
        crate::glass::shadowed(layer, buy_hdr.to_owned(), at([hx + 16.0, 44.0]), crate::glass::GOLD_TEXT, true);

        // Cash balance pill + CHARGING button.
        glass.slot.draw(layer, at([GLASS_CART_BOX[0], 66.0]), [112.0, 24.0]);
        let cash_str = group(u64::from(self.cash_points));
        let cy = 66.0 + ((24.0 - font.line_height()) * 0.5).floor();
        layer.sprites.push((&glass.status_hud.icon_zeny, at([GLASS_CART_BOX[0] + 92.0, 71.0]), [14.0, 14.0]));
        crate::glass::shadowed(layer, cash_str.clone(), at([GLASS_CART_BOX[0] + 88.0 - font.ui_bold_width(&cash_str), cy]), crate::glass::GOLD_TEXT, true);

        let chg_hov = hit == Some(Hit::Charge);
        glass.tech.btn_primary[usize::from(chg_hov)].draw(layer, at([GLASS_CHARGE_BTN[0], GLASS_CHARGE_BTN[1]]), [GLASS_CHARGE_BTN[2], GLASS_CHARGE_BTN[3]]);
        let cx = GLASS_CHARGE_BTN[0] + ((GLASS_CHARGE_BTN[2] - font.ui_bold_width("CHARGING")) * 0.5).floor();
        let chy = GLASS_CHARGE_BTN[1] + ((GLASS_CHARGE_BTN[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, "CHARGING".to_owned(), at([cx, chy]), crate::glass::TEXT, true);

        // Cart rows (5 visible slots; empty slots show subtle "Empty Slot" placeholders).
        let shown_cart = self.cart.len().saturating_sub(self.cart_scroll).min(GLASS_CART_ROWS);
        for row in 0..GLASS_CART_ROWS {
            let ry = GLASS_CART_BOX[1] + 4.0 + row as f32 * GLASS_CART_STEP;
            let rx = GLASS_CART_BOX[0];
            if row >= shown_cart {
                glass.slot.draw(layer, at([rx, ry]), [GLASS_CART_ROW_W, GLASS_CART_ROW_H]);
                glass.slot.draw(layer, at([rx + 6.0, ry + 11.0]), [30.0, 30.0]);
                let ey = ry + ((GLASS_CART_ROW_H - font.line_height()) * 0.5).floor();
                crate::glass::shadowed(layer, "Empty Slot".to_owned(), at([rx + 44.0, ey]), [0x6E, 0x7E, 0x94], false);
                continue;
            }
            let line = row + self.cart_scroll;
            let (item, amount, _, price) = self.cart[line];
            glass.tech.row_bar.draw(layer, at([rx, ry]), [GLASS_CART_ROW_W, GLASS_CART_ROW_H]);
            glass.slot.draw(layer, at([rx + 5.0, ry + 6.0]), [34.0, 40.0]);
            if let Some(pic) = picture(item) {
                let s = (28.0 / pic.size[0].max(1.0)).min(34.0 / pic.size[1].max(1.0)).min(1.0);
                let sz = [pic.size[0] * s, pic.size[1] * s];
                layer.sprites.push((pic, at([rx + 5.0 + ((34.0 - sz[0]) * 0.5).floor(), ry + 6.0 + ((40.0 - sz[1]) * 0.5).floor()]), sz));
            }
            let name = inventory::item_name(items, item, true, 0);
            if contains(at([rx + 44.0, ry + 4.0]), [108.0, 18.0], pointer.0) {
                window::tooltip(tooltip, chrome, font, &name, at([rx, ry - 18.0]), WHITE);
            }
            crate::glass::shadowed(layer, crate::glass::fit_bold(font, &name, 108.0), at([rx + 44.0, ry + 6.0]), crate::glass::TEXT, true);

            // Remove `×` top-right.
            let rm_hov = hit == Some(Hit::CartRemove(line));
            crate::glass::shadowed(
                layer,
                "×".to_owned(),
                at([rx + GLASS_CART_ROW_W - 14.0, ry + 3.0]),
                if rm_hov { crate::glass::GOLD_TEXT } else { crate::glass::MUTED },
                true,
            );

            // `-` [qty] `+` stepper + subtotal price.
            for (bx, glyph, more) in [(rx + 44.0, "-", false), (rx + 84.0, "+", true)] {
                let hov = hit == Some(Hit::CartAmount(line, more));
                glass.tech.btn_secondary[usize::from(hov)].draw(layer, at([bx, ry + 29.0]), [16.0, 16.0]);
                let gx = bx + ((16.0 - font.width(glyph)) * 0.5).floor();
                let gy = ry + 29.0 + ((16.0 - font.line_height()) * 0.5).floor();
                crate::glass::shadowed(layer, glyph.to_owned(), at([gx, gy]), crate::glass::TEXT, true);
            }
            let qty = amount.to_string();
            let qx = rx + 60.0 + ((24.0 - font.ui_bold_width(&qty)) * 0.5).floor();
            crate::glass::shadowed(layer, qty, at([qx, ry + 30.0]), [0x7E, 0xDC, 0xFF], true);
            let pstr = format!("{} C", group(u64::from(price) * u64::from(amount)));
            crate::glass::shadowed(layer, pstr.clone(), at([rx + GLASS_CART_ROW_W - 6.0 - font.width(&pstr), ry + 30.0]), crate::glass::GOLD_TEXT, false);
        }

        // Slim cart scrollbar track + thumb.
        let track_y = GLASS_CART_BOX[1] + 4.0;
        let track_h = GLASS_CART_BOX[3] - 8.0;
        layer.sprites.push((&glass.scroll_track, at([GLASS_CART_BAR_X, track_y]), [5.0, track_h]));
        if let most @ 1.. = self.cart_most() {
            let thumb_h = (track_h * (GLASS_CART_ROWS as f32 / self.cart.len() as f32)).clamp(24.0, track_h);
            let frac = self.cart_scroll as f32 / most as f32;
            layer.sprites.push((&glass.scroll_thumb, at([GLASS_CART_BAR_X, track_y + (track_h - thumb_h) * frac]), [5.0, thumb_h]));
        }

        // Points summary (`Free points`, `Use Free`, `Owned points`) + Cart Total + `PURCHASE`.
        let pts = |v: u32| format!("{} C", group(u64::from(v)));
        let r_edge = GLASS_CART_BOX[0] + GLASS_CART_BOX[2];
        crate::glass::shadowed(layer, "Free points:".to_owned(), at([GLASS_CART_BOX[0], 392.0]), crate::glass::MUTED, false);
        let fp = pts(self.free_points);
        crate::glass::shadowed(layer, fp.clone(), at([r_edge - font.ui_bold_width(&fp), 392.0]), crate::glass::TEXT, true);

        crate::glass::shadowed(layer, "Use Free:".to_owned(), at([GLASS_CART_BOX[0], 414.0]), crate::glass::MUTED, false);
        let free_focused = self.typing && self.field == Field::Free;
        (if free_focused { &glass.slot_cyan } else { &glass.slot }).draw(
            layer,
            at([GLASS_FREE_FIELD[0], GLASS_FREE_FIELD[1]]),
            [GLASS_FREE_FIELD[2], GLASS_FREE_FIELD[3]],
        );
        let f_disp = if free_focused && caret { format!("{}| C", self.typed_free) } else { format!("{} C", self.typed_free) };
        let fy = GLASS_FREE_FIELD[1] + ((GLASS_FREE_FIELD[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(
            layer,
            f_disp.clone(),
            at([GLASS_FREE_FIELD[0] + GLASS_FREE_FIELD[2] - 8.0 - font.width(&f_disp), fy]),
            crate::glass::TEXT,
            false,
        );

        crate::glass::shadowed(layer, "Owned points:".to_owned(), at([GLASS_CART_BOX[0], 438.0]), crate::glass::MUTED, false);
        let op = pts(self.cash_points);
        crate::glass::shadowed(layer, op.clone(), at([r_edge - font.ui_bold_width(&op), 438.0]), crate::glass::TEXT, true);

        let total = pts(self.cart_total());
        let tx = GLASS_BUY_BTN[0] + ((GLASS_BUY_BTN[2] - font.ui_bold_width(&total)) * 0.5).floor();
        crate::glass::shadowed(layer, total, at([tx, 460.0]), crate::glass::GOLD_TEXT, true);

        let buy_hov = hit == Some(Hit::Buy);
        glass.tech.btn_primary[usize::from(buy_hov)].draw(layer, at([GLASS_BUY_BTN[0], GLASS_BUY_BTN[1]]), [GLASS_BUY_BTN[2], GLASS_BUY_BTN[3]]);
        let b_lbl = "PURCHASE";
        let bx = GLASS_BUY_BTN[0] + ((GLASS_BUY_BTN[2] - font.ui_bold_width(b_lbl)) * 0.5).floor();
        let by = GLASS_BUY_BTN[1] + ((GLASS_BUY_BTN[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, b_lbl.to_owned(), at([bx, by]), crate::glass::TEXT, true);
    }
}

pub fn buy_result_message(result: u16) -> usize {
    // ponytail: these messages follow the server reasons until every result is observed.
    [2530, 1228, 1254, 1230, 2536, 3568, 1229, 1940, 1814, 1944, 1945, 1946, 1947].get(usize::from(result)).copied().unwrap_or(1228)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_keeps_to_the_right_edge_but_not_on_new_event() {
        assert_eq!(button_box([1024.0, 768.0]), [837.0, 16.0, 43.0, 43.0]);
        assert_eq!(button_box([1920.0, 1080.0]), [1733.0, 16.0, 43.0, 43.0]);
        // Under Glass it clears the minimap's frame, which starts 150 px from the right.
        crate::window::TEST_GLASS.set(true);
        let [x, _, width, _] = button_box([1024.0, 768.0]);
        crate::window::TEST_GLASS.set(false);
        assert_eq!(x + width, 1024.0 - 150.0 - 8.0);
        assert!(has_button("prontera") && has_button("izlude"));
        assert!(!has_button("new_event"));
    }

    #[test]
    fn cart_accepts_amounts_one_through_ninety_nine() {
        let mut shop = CashShop::new(100, 50);
        assert_eq!(shop.tabs.len(), 9);
        assert!(!shop.add_to_cart(501, 0, 0, 10));
        assert!(!shop.add_to_cart(501, 100, 0, 10));
        assert!(shop.add_to_cart(501, 1, 0, 10));
        assert!(shop.add_to_cart(502, 99, 0, 20));
    }

    #[test]
    fn cart_updates_and_removes_an_item_in_a_tab() {
        let mut shop = CashShop::new(100, 50);
        shop.cart.push((501, 1, 3, 10));
        assert!(shop.add_to_cart(501, 7, 3, 10));
        assert_eq!(shop.cart, [(501, 7, 3, 10)]);
        assert!(shop.set_amount(501, 3, 99));
        assert_eq!(shop.cart[0].1, 99);
        assert!(!shop.set_amount(501, 3, 0));
        assert!(!shop.set_amount(501, 3, 100));
        assert!(shop.remove(501, 3));
        assert!(shop.cart.is_empty());
    }

    #[test]
    fn cart_totals_price_times_amount() {
        let mut shop = CashShop::new(100, 50);
        shop.cart = vec![(501, 3, 0, 10), (1201, 2, 4, 125)];
        assert_eq!(shop.cart_total(), 280);
    }

    #[test]
    fn free_spend_is_capped_by_points_and_cart_total() {
        let mut shop = CashShop::new(100, 50);
        shop.cart.push((501, 3, 0, 10));
        shop.set_free_spend(40);
        assert_eq!(shop.free_to_spend, 30);
        shop.cart[0].1 = 10;
        shop.set_free_spend(75);
        assert_eq!(shop.free_to_spend, 50);
    }

    #[test]
    fn buy_request_needs_a_cart_and_confirmation() {
        let mut shop = CashShop::new(100, 50);
        assert_eq!(shop.buy_request(true), None);
        shop.cart.push((501, 2, 3, 10));
        shop.free_to_spend = 15;
        assert_eq!(shop.buy_request(false), None);
        assert_eq!(shop.buy_request(true), Some((15, vec![(501, 2, 3)])));
    }

    #[test]
    fn successful_buy_clears_cart_and_updates_points() {
        let mut shop = CashShop::new(100, 50);
        shop.cart.push((501, 2, 3, 10));
        shop.free_to_spend = 15;
        shop.clear_cart_on_success(1, 90, 40);
        assert_eq!((shop.cash_points, shop.free_points, shop.cart.len()), (100, 50, 1));
        shop.clear_cart_on_success(0, 90, 40);
        assert_eq!((shop.cash_points, shop.free_points, shop.free_to_spend), (90, 40, 0));
        assert!(shop.cart.is_empty());
    }

    #[test]
    fn maps_buy_results_to_messages() {
        // ponytail: result messages follow the issue table until every server reason is observed.
        let messages = (0..=12).map(buy_result_message).collect::<Vec<_>>();
        assert_eq!(messages, [2530, 1228, 1254, 1230, 2536, 3568, 1229, 1940, 1814, 1944, 1945, 1946, 1947]);
    }

    #[test]
    fn empty_tabs_are_disabled() {
        let mut shop = CashShop::new(100, 50);
        assert!(!shop.select_tab(2));
        shop.append(2, vec![(501, 10)]);
        assert!(shop.select_tab(2));
    }

    fn stock(shop: &mut CashShop, tab: usize, count: u32) {
        shop.append(tab as i16, (0..count).map(|index| (1000 + index, 10)).collect());
    }

    #[test]
    fn pages_hold_nine_goods_and_turn_within_their_ends() {
        let mut shop = CashShop::new(0, 0);
        assert_eq!(shop.pages(), 0);
        stock(&mut shop, 0, 20);
        assert_eq!(shop.pages(), 3);
        shop.turn(1);
        assert_eq!(shop.page, 0);
        shop.turn(2);
        assert_eq!((shop.page, shop.item_boxes().len()), (1, PAGE));
        shop.turn(3);
        assert_eq!((shop.page, shop.item_boxes().len()), (2, 2));
        shop.turn(2);
        assert_eq!(shop.page, 2);
        shop.turn(0);
        assert_eq!(shop.page, 0);
    }

    #[test]
    fn cart_scroll_max_is_lines_beyond_visible() {
        let mut shop = CashShop::new(0, 0);
        shop.cart = (0..9).map(|index| (500 + index, 1, 0, 10)).collect();
        shop.scroll_cart(10);
        assert_eq!(shop.cart_scroll, 3);
        shop.click(Hit::CartScroll(false));
        assert_eq!(shop.cart_scroll, 2);
        shop.scroll_cart(-10);
        assert_eq!(shop.cart_scroll, 0);
        shop.cart.truncate(CART_ROWS);
        shop.scroll_cart(5);
        assert_eq!(shop.cart_scroll, 0);
    }

    #[test]
    fn removing_cart_lines_reclamps_cart_scroll() {
        let mut shop = CashShop::new(0, 0);
        shop.cart = (0..9).map(|index| (500 + index, 1, 0, 10)).collect();
        shop.cart_scroll = 3;
        shop.click(Hit::CartRemove(8));
        assert_eq!((shop.cart.len(), shop.cart_scroll), (8, 2));
        shop.remove(507, 0);
        shop.remove(506, 0);
        assert_eq!(shop.cart_scroll, 0);
    }

    #[test]
    fn select_tab_goes_to_its_first_page() {
        let mut shop = CashShop::new(0, 0);
        stock(&mut shop, 0, 20);
        stock(&mut shop, 1, 20);
        shop.page = 2;
        assert!(shop.select_tab(1));
        assert_eq!(shop.page, 0);
    }

    /// The window's pieces sit where the game puts them on its 723 x 540 background.
    #[test]
    fn pieces_sit_at_the_games_places() {
        let mut shop = CashShop::new(0, 0);
        stock(&mut shop, 0, 20);
        shop.cart = vec![(501, 1, 0, 10), (502, 1, 0, 10)];
        let hit = |shop: &CashShop, x: f32, y: f32| shop.hit(shop.frame.at([x, y]));
        // Tabs: 56 x 31, 58 apart from (8, 72).
        assert_eq!(hit(&shop, 8.0, 72.0), Some(Hit::Tab(0)));
        assert_eq!(hit(&shop, 8.0 + 58.0 * 8.0 + 55.0, 102.0), Some(Hit::Tab(8)));
        assert_eq!(hit(&shop, 65.0, 80.0), Some(Hit::Window));
        // Cells: 175 x 127 apart from (8, 107), the button at (83, 85) in each.
        assert_eq!(hit(&shop, 8.0 + 83.0, 107.0 + 85.0), Some(Hit::Add(0)));
        assert_eq!(hit(&shop, 8.0 + 175.0 * 2.0 + 163.0, 107.0 + 127.0 * 2.0 + 108.0), Some(Hit::Add(8)));
        assert_eq!(hit(&shop, 20.0, 150.0), Some(Hit::Window));
        // The page buttons, the search row, the right column.
        assert_eq!([217.0, 236.0, 290.0, 304.0].map(|x| hit(&shop, x, 493.0)), [0, 1, 2, 3].map(|arrow| Some(Hit::Arrow(arrow))));
        assert_eq!(hit(&shop, 94.0, 518.0), Some(Hit::SearchField));
        assert_eq!(hit(&shop, 392.0, 516.0), Some(Hit::Search));
        assert_eq!(hit(&shop, 452.0, 516.0), Some(Hit::Refresh));
        assert_eq!(hit(&shop, 654.0, 46.0), Some(Hit::Charge));
        assert_eq!(hit(&shop, 636.0, 448.0), Some(Hit::FreeSpend));
        assert_eq!(hit(&shop, 552.0, 508.0), Some(Hit::Buy));
        // The list's rows: 57 apart from (540, 77); more at (82, 29), less at (82, 38), the X at (161, 2).
        assert_eq!(hit(&shop, 540.0 + 82.0, 77.0 + 29.0), Some(Hit::CartAmount(0, true)));
        assert_eq!(hit(&shop, 540.0 + 82.0, 77.0 + 57.0 + 38.0), Some(Hit::CartAmount(1, false)));
        assert_eq!(hit(&shop, 540.0 + 161.0, 77.0 + 57.0 + 2.0), Some(Hit::CartRemove(1)));
        assert_eq!(hit(&shop, 540.0 + 82.0, 77.0 + 114.0 + 29.0), Some(Hit::Window));
        // No minimize button: its place is title bar. The close button closes.
        assert_eq!(hit(&shop, 723.0 - 28.0, 5.0), Some(Hit::Title(TitleHit::Title)));
        assert_eq!(hit(&shop, 723.0 - 12.0, 5.0), Some(Hit::Title(TitleHit::Close)));
        assert_eq!(shop.click(Hit::Title(TitleHit::Close)), Some(Action::Close));
        assert_eq!(hit(&shop, 723.0, 5.0), None);
    }

    #[test]
    fn a_cells_button_adds_that_pages_good() {
        let mut shop = CashShop::new(0, 0);
        stock(&mut shop, 0, 20);
        shop.turn(2);
        let place = shop.item_boxes()[0].1;
        let hit = shop.hit([place[0] + 5.0, place[1] + 5.0]);
        assert_eq!(hit, Some(Hit::Add(0)));
        shop.click(hit.unwrap());
        shop.click(hit.unwrap());
        assert_eq!(shop.cart, [(shop.tabs[0][PAGE].0, 2, 0, 10)]);
    }

    #[test]
    fn search_shows_every_tabs_matches_until_a_tab_or_refresh() {
        // Without item names an item is known by its number.
        let items = HashMap::new();
        let mut shop = CashShop::new(0, 0);
        shop.append(0, vec![(501, 10), (1201, 20)]);
        shop.append(3, vec![(2501, 30)]);
        shop.click(Hit::SearchField);
        assert!(shop.typing);
        shop.type_text("50x");
        shop.backspace();
        shop.enter(&items);
        assert!(!shop.typing);
        assert_eq!(shop.shown(), [(501, 10, 0), (2501, 30, 3)]);
        // A found good goes on the list under its own tab.
        shop.click(Hit::Add(1));
        assert_eq!(shop.cart, [(2501, 1, 3, 30)]);
        assert_eq!(shop.click(Hit::Search), Some(Action::Search));
        shop.click(Hit::Refresh);
        assert_eq!(shop.shown(), [(501, 10, 0), (1201, 20, 0)]);
        shop.type_text("9");
        shop.search(&items);
        assert!(shop.shown().is_empty());
        assert!(shop.select_tab(3));
        assert_eq!(shop.shown(), [(2501, 30, 3)]);
    }

    #[test]
    fn typing_goes_to_the_box_that_was_clicked() {
        let mut shop = CashShop::new(100, 50);
        shop.cart.push((501, 3, 0, 10));
        shop.click(Hit::FreeSpend);
        shop.type_text("2a5");
        assert_eq!(shop.free_to_spend, 25);
        shop.click(Hit::SearchField);
        shop.type_text("Red 5");
        assert_eq!((shop.typed_search.as_str(), shop.free_to_spend), ("Red 5", 25));
        shop.click(Hit::Window);
        assert!(!shop.typing);
    }

    #[test]
    fn unknown_buy_result_maps_to_1228() {
        assert_eq!(buy_result_message(99), 1228);
    }
}
