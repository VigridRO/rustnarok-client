//! NPC shops as the client shows them: a window of what the shop sells (or would buy), and one of the deal being
//! made with its total, side by side.

use std::collections::HashMap;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::net::{BuyingItem, ITEM_ARMOR, ITEM_CARD, ITEM_PET_ARMOR, ITEM_PET_EGG, ITEM_WEAPON, InventoryItem, MapSession, MarketKind};
use rustnarok_client::text::Font;

use crate::inventory;
use crate::render::{Gpu, Texture};
use crate::window::{self, Chrome, Clicks, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, contains, offset};

mod fitting;
pub use fitting::{dressed, paper_key};

const WIDTH: f32 = 280.0;
const ROW: f32 = 32.0;

/// Unified 2-column Glass 2026 HD NPC Shop geometry (`SHOP ITEMS` + search on left, `BUYING ITEMS` + total & actions on right).
const GLASS_W: f32 = 640.0;
const GLASS_H: f32 = 392.0;
const GLASS_HEADER_H: f32 = 36.0;
const GLASS_SPLIT_X: f32 = 382.0;
const GLASS_SEARCH_RECT: [f32; 4] = [18.0, 68.0, 344.0, 26.0];
const GLASS_SEARCH_CLEAR: [f32; 4] = [340.0, 71.0, 20.0, 20.0];
/// Selling to an NPC: the search is shorter, and the kinds of items (`KINDS`) are buttons beside it.
const GLASS_SELL_SEARCH_W: f32 = 124.0;
const GLASS_KIND: [f32; 4] = [148.0, 68.0, 40.0, 26.0];
const GLASS_KIND_STEP: f32 = 43.5;
const KINDS: [&str; 5] = ["All", "Use", "Equip", "Card", "Etc"];
const GLASS_GOODS_X: f32 = 18.0;
/// A total over the points held.
const SHORT_RED: [u8; 3] = [0xFF, 0x8E, 0x8E];
const GLASS_GOODS_Y: f32 = 102.0;
const GLASS_GOODS_W: f32 = 344.0;
const GLASS_GOODS_ROW_H: f32 = 30.0;
const GLASS_GOODS_STEP: f32 = 33.0;
const GLASS_GOODS_ROWS: usize = 8;
const GLASS_GOODS_BAR_X: f32 = 366.0;
const GLASS_DEAL_BOX: [f32; 4] = [398.0, 68.0, 224.0, 226.0];
const GLASS_DEAL_X: f32 = 406.0;
const GLASS_DEAL_Y: f32 = 76.0;
const GLASS_DEAL_W: f32 = 200.0;
const GLASS_DEAL_ROW_H: f32 = 32.0;
const GLASS_DEAL_STEP: f32 = 35.0;
const GLASS_DEAL_ROWS: usize = 6;
const GLASS_DEAL_BAR_X: f32 = 610.0;
const GLASS_BTN_DEAL: [f32; 4] = [398.0, 338.0, 108.0, 30.0];
const GLASS_BTN_CANCEL: [f32; 4] = [514.0, 338.0, 108.0, 30.0];
const GLASS_MIN_BTN: [f32; 4] = [GLASS_W - 45.0, 10.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_CLOSE_BTN: [f32; 4] = [GLASS_W - 25.0, 10.0, crate::glass::TECH_BTN_SIZE[0], crate::glass::TECH_BTN_SIZE[1]];
const GLASS_WHOLE_RECT: [f32; 4] = [18.0, 368.0, 220.0, 18.0];
/// Rows each window shows at first: the goods (280×312) and the deal (280×152).
pub const ROWS: [usize; 2] = [8, 3];
/// The corner grips: the goods both ways, 248, 280 or 312 wide (232 to 320 asked, stepping toward 280); either window
/// 120 to 312 high, a row per 32 px (2 to 8 rows here). A buying store has none; a player's shop keeps its deal at 4
/// rows or more, and its sizes aren't kept.
const LEAST_ROWS: usize = 2;
const MOST_ROWS: usize = 8;
const VENDOR_DEAL_ROWS: usize = 4;

/// The goods' width for an asked one: 248, 280 or 312.
pub fn snap_width(asked: f32) -> f32 {
    WIDTH + ROW * ((asked.clamp(232.0, 320.0) - WIDTH) / ROW).trunc()
}

/// The windows' sizes before any are kept: the goods' width and both windows' rows.
pub fn default_sizes() -> (f32, [usize; 2]) {
    (WIDTH, ROWS)
}

/// A window's height with `rows` rows: 312 for the goods' 8, 152 for the deal's 3.
fn height(rows: usize) -> f32 {
    TITLE_HEIGHT + PADDING * 2.0 + rows as f32 * ROW + FOOTER
}
/// The goods on the inventory's spot, the deal beside and under it.
const POSITIONS: [[f32; 2]; 2] = [[0.0, 120.0], [280.0, 280.0]];
/// An NPC shop's three windows' first places, then where each was left: the goods, Buying and Selling.
pub const FIRST_PLACES: [[f32; 2]; 3] = [POSITIONS[0], POSITIONS[1], POSITIONS[1]];

/// A saved place of an NPC shop's window (`which` of FIRST_PLACES): its first place when its title bar would be off
/// the screen.
pub fn restored_place(saved: [f32; 2], which: usize, screen: [f32; 2]) -> [f32; 2] {
    let fits = saved[0] >= 0.0 && saved[1] >= 0.0 && saved[0] + WIDTH <= screen[0] && saved[1] + TITLE_HEIGHT <= screen[1];
    if fits { saved } else { FIRST_PLACES[which] }
}
/// A market's goods: where the icon and name go, and how wide the name may be.
const MARKET_ICON: f32 = 34.0;
const MARKET_NAME: f32 = 70.0;
const MARKET_NAME_WIDTH: f32 = 120.0;
/// A barter's row: the name cut to 120 px (100 in the deal), the cost item's icon this far from the right edge, and
/// how many it costs (in the deal, times how many) right-aligned this far from it.
const BARTER_NAME_WIDTHS: [f32; 2] = [120.0, 100.0];
const COST_ICON_FROM_RIGHT: f32 = 70.0;
const COST_FROM_RIGHT: f32 = 25.0;
/// Where prices end, from the right edge.
const PRICE_RIGHT: f32 = 18.0;
const PADDING: f32 = 5.0;
/// In a row (from its top, 17 + 32 per row): the icon, the name, and the selected row's box (28 high, to 17 short of
/// the right edge).
const ICON: [f32; 2] = [44.0, 4.0];
const NAME: [f32; 2] = [76.0, 12.0];
const SELECTED_BOX: [f32; 2] = [72.0, 2.0];
const SELECTED_HEIGHT: f32 = 28.0;
/// The tooltip: 16 px above the row, stepping 32 px with the pointer from x 40.
const TIP_ABOVE: f32 = 16.0;
const TIP_STEP: [f32; 2] = [40.0, 32.0];
/// "Toggle Item Amount.": selling to an NPC, a whole stack moves at once. The box at (12, h − 20) of the goods.
const WHOLE_MESSAGE: usize = 295;
const WHOLE_BOX: [f32; 2] = [200.0, 12.0];
const WHOLE_UP: f32 = 20.0;
const FOOTER: f32 = 29.0;
/// A list's scroll bar: 15 px from the right edge, from 14 px down, 10 px longer than the goods' rows and 18 px longer
/// than the deal's.
const BAR_AT: [f32; 2] = [15.0, 14.0];
const BAR_PAST_ROWS: [f32; 2] = [10.0, 18.0];
pub const BUTTON: [f32; 2] = [42.0, 20.0];
/// The deal-type box (Buy / Sell / Cancel): 280×120 at ((W − 640)/2 + 185, 300·H/480).
pub const DEAL_SIZE: [f32; 2] = [280.0, 120.0];
pub const DEAL_BUTTONS: [[f32; 2]; 3] = [[144.0, 96.0], [189.0, 96.0], [234.0, 96.0]];
pub const DEAL_MESSAGE: usize = 92;

/// Where the deal-type box sits at first: right of the middle, 300 of 480 down; (377, 480) at 1024×768.
pub fn deal_box_position() -> [f32; 2] {
    let [width, height] = crate::screen();
    [((width - 640.0) / 2.0 + 185.0).floor(), (300.0 * height / 480.0).floor()]
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum DealHit {
    Buy,
    Sell,
    Cancel,
    /// The Glass box's `−`.
    Minimize,
    Body,
}

/// The deal-type box in the Glass look: 8 px of it are the banner's, over the panel. Its buttons keep 14 px off the rim.
const GLASS_DEAL_SIZE: [f32; 2] = [300.0, 140.0];
const GLASS_DEAL_BUTTONS: [[f32; 4]; 3] = [[70.0, 102.0, 68.0, 24.0], [144.0, 102.0, 68.0, 24.0], [218.0, 102.0, 68.0, 24.0]];
/// Rolled up, the panel's header alone.
const GLASS_DEAL_ROLLED: f32 = crate::glass::TECH_HEADER_H + 2.0;

/// How big the deal-type box is.
pub fn deal_size(minimized: bool) -> [f32; 2] {
    match (crate::window::glass(), minimized) {
        (false, _) => DEAL_SIZE,
        (true, false) => GLASS_DEAL_SIZE,
        (true, true) => [GLASS_DEAL_SIZE[0], GLASS_DEAL_ROLLED],
    }
}

/// Its Buy, Sell and Cancel, from its corner; none while it's rolled up.
pub fn deal_buttons(minimized: bool) -> Vec<(DealHit, [f32; 4])> {
    let places = if crate::window::glass() { GLASS_DEAL_BUTTONS } else { DEAL_BUTTONS.map(|[x, y]| [x, y, BUTTON[0], BUTTON[1]]) };
    let shown = if minimized && crate::window::glass() { 0 } else { places.len() };
    [DealHit::Buy, DealHit::Sell, DealHit::Cancel].into_iter().zip(places).take(shown).collect()
}

/// Where a click falls on the deal-type box: one of its buttons, or anywhere else on its body.
pub fn deal_hit(position: [f32; 2], minimized: bool, cursor: [f32; 2]) -> Option<DealHit> {
    let size = deal_size(minimized);
    if !contains(position, size, cursor) {
        return None;
    }
    let on = |[x, y, w, h]: [f32; 4]| contains(offset(position, [x, y]), [w, h], cursor);
    if crate::window::glass() {
        let [minimize, close] = crate::glass::tech_title_buttons(size[0]);
        if on(minimize) {
            return Some(DealHit::Minimize);
        }
        if on(close) {
            return Some(DealHit::Cancel);
        }
    }
    Some(deal_buttons(minimized).into_iter().find(|&(_, place)| on(place)).map_or(DealHit::Body, |(hit, _)| hit))
}

/// Draws the deal-type box in the Glass look.
pub fn draw_deal<'a>(
    layer: &mut Layer<'a>,
    glass: &'a crate::glass::Assets,
    font: &Font,
    (position, minimized): ([f32; 2], bool),
    prompt: &str,
    cursor: [f32; 2],
) {
    use crate::glass::{GOLD_TEXT, MUTED, TEXT, centred_text, shadowed};
    const TITLE: &str = "NPC SHOP";
    glass.tech.draw_frame(layer, glass, position, deal_size(minimized), TITLE, font.ui_bold_width(TITLE), minimized, cursor);
    if minimized {
        return;
    }
    let prompt = if prompt.is_empty() { "Select deal type." } else { prompt };
    shadowed(layer, window::fit(font, prompt, GLASS_DEAL_SIZE[0] - 36.0), offset(position, [18.0, 59.0]), TEXT, false);
    let hit = deal_hit(position, minimized, cursor);
    for (kind, [x, y, w, h]) in deal_buttons(minimized) {
        let (at, hovered) = (offset(position, [x, y]), hit == Some(kind));
        let (label, skins, color) = match kind {
            DealHit::Buy => ("Buy", &glass.tech.btn_primary, TEXT),
            DealHit::Sell => ("Sell", &glass.tech.btn_secondary, GOLD_TEXT),
            _ => ("Cancel", &glass.tech.btn_secondary, if hovered { TEXT } else { MUTED }),
        };
        skins[usize::from(hovered)].draw(layer, at, [w, h]);
        shadowed(layer, label.to_owned(), centred_text(font, at, [w, h], label, true), color, true);
    }
}

/// The selected row's fill: the skin's colour, pixel (2, 6) of colorchip.bmp, #567FCF without it.
fn selection_color(chip: Option<[u8; 4]>) -> [u8; 4] {
    let [red, green, blue, _] = chip.unwrap_or([0x56, 0x7F, 0xCF, 0xFF]);
    [red, green, blue, 0xFF]
}
/// Titles: the goods when buying and selling, the deal when buying and selling.
const TITLES: [[usize; 2]; 2] = [[186, 185], [166, 168]];
/// "합계 : %d z": a market's total.
const TOTAL_MESSAGE: usize = 3699;
/// Barters: "%s %d ea" (an item it costs), "money" (zeny it costs), and the deal window's title.
const COSTS_MESSAGE: usize = 3553;
const MONEY_MESSAGE: usize = 3552;
const EXCHANGE_TITLE: usize = 3689;
const LIMIT_MESSAGE: usize = 1735;
const WANTED_TITLE: usize = 1737;
pub const OVER_WANTED_MESSAGE: usize = 1739;
pub const OVER_LIMIT_MESSAGE: usize = 1740;
const GREY: [u8; 3] = [0x70, 0x70, 0x70];
/// Buying from an NPC: "Please avoid buying 2 of the same items at one time.", "It is not possible to purchase the
/// same item more than 30000 pieces at a time", "You do not have enough zeny."
pub const SAME_EQUIPMENT: usize = 119;
pub const OVER_30000: usize = 1704;
pub const NOT_ENOUGH_ZENY: usize = 55;
/// A point shop: " You do not have enough Kafra Credit Points.", "You can purchase up to 10 items." (how many kinds a
/// purchase may hold), and the goods window's "[%s]'s Points: %d Points".
pub const NOT_ENOUGH_POINTS: usize = 1254;
pub const TOO_MANY_KINDS: usize = 1813;
const POINT_KINDS: usize = 10;
const POINTS_MESSAGE: usize = 1210;
/// Buying from a player, past their stock: "Can purchase upto %d pieces of the same item at a time."
pub const OVER_STOCK: usize = 1706;

pub struct Assets {
    /// The list's left and right edges, repeated every 8 px.
    side: [Texture; 2],
    /// An item's enchant grade, 1 to 4.
    grades: [Texture; 4],
    /// The empty cell behind each row's icon.
    cell: Texture,
    /// Buy, sell, cancel and exchange: normal, hovered, pressed.
    buttons: [[Texture; 3]; 4],
    selected: Texture,
    /// The corner grip.
    resize: Texture,
    check: [Texture; 2],
}

impl Assets {
    /// Buy, sell and cancel.
    pub fn buttons(&self) -> [&[Texture; 3]; 3] {
        [&self.buttons[0], &self.buttons[1], &self.buttons[2]]
    }

    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |path: String| gpu.load_texture(grf, &path, false);
        let button = |name: &str| ["", "_a", "_b"].map(|suffix| image(format!("{UI}btn_{name}{suffix}.bmp")));
        Self {
            side: ["left", "right"].map(|part| image(format!("{UI}basic_interface\\itemwin_{part}.bmp"))),
            cell: image(format!("{UI}basic_interface\\itemwin_mid.bmp")),
            buttons: [button("buy"), button("sell"), button("cancel"), button("exchange")],
            selected: gpu.solid(selection_color(
                crate::render::load_image(grf, &format!("{UI}colorchip.bmp")).ok().and_then(|chip| chip.get_pixel_checked(2, 6).map(|pixel| pixel.0)),
            )),
            grades: std::array::from_fn(|grade| image(format!("{UI}grade_enchant\\grade_icon{}.bmp", grade + 1))),
            resize: image(format!("{UI}btn_resize.bmp")),
            check: ["0", "1"].map(|look| image(format!("{UI}checkbox_{look}.bmp"))),
        }
    }
}

/// Something the shop sells, or something carried it would buy.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Offer {
    pub item: u32,
    pub price: u32,
    /// The price before a discount (buying) or overcharge (selling); 0 or `price` when there's none.
    pub listed: u32,
    /// Selling: the inventory entry and how many are carried.
    pub index: u16,
    pub have: u16,
    pub kind: u8,
    pub identified: bool,
    pub refine: u8,
    /// Markets and barters: how many are left (None: no end).
    pub stock: Option<u32>,
    /// Barters: the items it costs and how many (`price` is the zeny it costs too).
    pub costs: Vec<(u32, u32)>,
    /// Barters: the shop's own index for it, and the inventory index of the item it costs.
    pub shop_index: u32,
    pub cost_index: u16,
    /// An NPC's equipment: the view it's worn as and the slots it takes.
    pub view: u16,
    pub location: u32,
    /// The item itself when there is one (a vendor's goods, a carried item to sell): its cards and options.
    pub whole: Option<InventoryItem>,
}

impl Offer {
    /// The item its description shows: the whole one, else what the offer says of it.
    pub fn described(&self) -> InventoryItem {
        self.whole.clone().unwrap_or_else(|| InventoryItem {
            id: self.item,
            kind: self.kind,
            amount: 1,
            identified: self.identified,
            refine: self.refine,
            ..Default::default()
        })
    }

    /// Its name: the whole item's when there is one (cards, maker), else from what the offer says.
    pub fn name(&self, items: &HashMap<u32, ItemInfo>, (cards, makers): inventory::Naming, messages: &[String]) -> String {
        match &self.whole {
            Some(item) => inventory::full_name(items, cards, messages, makers, item, true),
            None => inventory::item_name(items, self.item, self.identified, self.refine),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(usize, TitleHit),
    Row(usize, usize),
    Deal,
    Cancel,
    /// A window's corner grip.
    Resize(usize),
    /// The "Toggle Item Amount." box.
    Whole,
    /// Glass unified shop search field and its clear button.
    Search,
    SearchClear,
    /// A kind of items to list (`KINDS`).
    Kind(usize),
    /// The costume shop's fitting room: a turn arrow (true left) and CLEAR; and the shown item's web page.
    Turn(bool),
    FitClear,
    Page,
    Window(usize),
}

/// What a click or a drop asks the client to do.
#[derive(Debug, PartialEq)]
pub enum Action {
    /// Buy or sell what's in the deal.
    Deal,
    Close,
    /// Ask how many of an offer to put in the deal, the box filled with this many.
    Ask(usize, u32),
    /// Ask how many of a deal row to take out, the box filled with all of them.
    AskOut(usize, u32),
    /// Open a web page.
    Page(String),
    /// Say a message (with a number in it): a refused addition.
    Say(usize, Option<u32>),
}

pub struct Shop {
    pub selling: bool,
    /// A player's shop: the vendor, their shop's ID, and its name (the first window's title).
    pub vendor: Option<(u32, u32, String)>,
    /// A player's buying store we are selling into: `(owner, store_id, zeny_limit)`.
    pub buying_store: Option<(u32, u32, u32)>,
    /// A market or barter rather than a plain NPC shop.
    pub market: Option<MarketKind>,
    pub offers: Vec<Offer>,
    /// Offers in the deal, and how many.
    pub deal: Vec<(usize, u32)>,
    pub frames: [Frame; 2],
    /// Each window's rows, the goods' width, and the corner grips while held.
    rows: [usize; 2],
    width: f32,
    grips: [window::Grip; 2],
    /// The first row each list shows, and its scroll bar's thumb while held.
    scroll: [usize; 2],
    thumbs: [window::Thumb; 2],
    selected: [Option<usize>; 2],
    clicks: Clicks,
    /// The zeny carried, for what buying from an NPC may add.
    pub zeny: u64,
    /// "Toggle Item Amount." is ticked: the game keeps it for the next shop (`kept_whole`).
    pub whole: bool,
    /// An NPC point shop: its prices are points, not zeny.
    pub points: Option<Points>,
    /// What Vigrid's server says a buy is paid with, once it has.
    pub money: Option<Money>,
    /// The Vigrid Points the player has, by what the dealer said before the shop opened (`points_said`).
    pub vp: Option<u64>,
    /// The Buy / Sell / Cancel box led here (`Game::open_shop`): Esc stops at that box, hidden, while this is open.
    pub dealt: bool,
    /// Glass search query, focus state, and cached matching offer indices when `search` is non-empty.
    pub search: String,
    pub typing: bool,
    filtered: Vec<usize>,
    /// Selling to an NPC in the Glass look: the kind of items listed, of `KINDS`.
    kind: usize,
    /// A costume shop's fitting room (`look_over`): it takes the window's place in the Glass look.
    fitting: Option<fitting::Fitting>,
}

/// What an NPC shop on Vigrid's server is paid with. The list of goods looks the same for all of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Money {
    Zeny,
    Vp,
    /// Whatever the shop's script takes.
    Script,
}

/// Asks Vigrid's server about the shop that's open; the answer is a chat line (`shop_money`).
pub const ASK_MONEY: &str = "@shopinfo";

/// Whether a chat line is the answer to `ASK_MONEY`, and what it says the shop takes, if that's known here:
/// "[vgshop] npc=... shop=... map=... x=1 y=2 currency=vp discount=0", or "[vgshop] none".
pub fn shop_money(line: &str) -> Option<Option<Money>> {
    let fields = line.strip_prefix("[vgshop] ")?;
    Some(fields.split(' ').find_map(|field| field.strip_prefix("currency=")).and_then(|money| match money {
        "zeny" => Some(Money::Zeny),
        "vp" => Some(Money::Vp),
        "script" => Some(Money::Script),
        _ => None,
    }))
}

/// The player's Vigrid Points in a line of a dealer's talk, as all of Vigrid's say before they open their shop: "Your
/// Vigrid Point: 120" or "I trade in Vigrid Point - you have ^0000CC120^000000.".
// ponytail: read out of the talk, since no packet or `ASK_MONEY` tells it; the server can add it to that answer.
pub fn points_said(line: &str) -> Option<u64> {
    let after = line.split_once("Vigrid Point")?.1;
    let number = after.strip_prefix(": ").or_else(|| after.strip_prefix(" - you have "))?;
    // A colour code's own digits aren't the number.
    let number = number.strip_prefix('^').and_then(|code| code.get(6..)).unwrap_or(number);
    let digits: String = number.chars().take_while(|&c| c.is_ascii_digit() || c == ',').filter(|&c| c != ',').collect();
    digits.parse().ok()
}

/// What a point shop's buyer holds: points (an item shop's: the coins carried), free points, and the buyer's name for the
/// goods window's "[name]'s Points" line.
#[derive(Debug, Clone, PartialEq)]
pub struct Points {
    pub points: u32,
    pub free: u32,
    pub owner: String,
}

/// The button of `KINDS` an item type is under, besides "All": the inventory's tabs, with cards on their own.
fn kind_of(kind: u8) -> usize {
    if kind == ITEM_CARD { 3 } else { [1, 2, 4][inventory::tab_of(kind)] }
}

impl Shop {
    pub fn new(selling: bool, offers: Vec<Offer>) -> Self {
        let mut frames = POSITIONS.map(|position| {
            let mut frame = Frame::new(position, WIDTH);
            frame.open = true;
            frame
        });
        if crate::window::glass() {
            let [sw, sh] = crate::screen();
            frames[0].position = [((sw - GLASS_W) * 0.5).floor().max(16.0), ((sh - GLASS_H) * 0.5).floor().max(24.0)];
            frames[0].set_width(GLASS_W);
        }
        Self {
            selling,
            vendor: None,
            buying_store: None,
            market: None,
            offers,
            deal: Vec::new(),
            frames,
            rows: ROWS,
            width: WIDTH,
            grips: [window::Grip::default(); 2],
            scroll: [0; 2],
            thumbs: [window::Thumb::default(); 2],
            selected: [None; 2],
            clicks: Clicks::default(),
            zeny: u64::MAX,
            whole: false,
            points: None,
            money: None,
            vp: None,
            dealt: false,
            search: String::new(),
            typing: false,
            filtered: Vec::new(),
            kind: 0,
            fitting: None,
        }
    }

    /// Recomputes the cached filtered offer indices for the Glass search bar.
    pub fn update_filter(&mut self, items: &HashMap<u32, ItemInfo>, naming: inventory::Naming, messages: &[String]) {
        let q = self.search.trim().to_ascii_lowercase();
        if q.is_empty() {
            self.filtered.clear();
        } else {
            self.filtered = self
                .offers
                .iter()
                .enumerate()
                .filter(|(_, offer)| offer.name(items, naming, messages).to_ascii_lowercase().contains(&q))
                .map(|(i, _)| i)
                .collect();
        }
        self.scroll[0] = 0;
    }

    /// Appends typed text to the Glass search bar and re-filters offers live.
    pub fn type_text(&mut self, text: &str, items: &HashMap<u32, ItemInfo>, naming: inventory::Naming, messages: &[String]) {
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        if !clean.is_empty() {
            self.search.push_str(&clean);
            self.update_filter(items, naming, messages);
        }
    }

    /// Deletes the last character from the Glass search bar and re-filters offers live.
    pub fn backspace(&mut self, items: &HashMap<u32, ItemInfo>, naming: inventory::Naming, messages: &[String]) {
        if self.search.pop().is_some() {
            self.update_filter(items, naming, messages);
        }
    }

    /// Clears the Glass search query and restores the full offer list.
    pub fn clear_search(&mut self) {
        self.search.clear();
        self.filtered.clear();
        self.scroll[0] = 0;
        self.typing = false;
    }

    /// Local coordinates inside the unified Glass panel (returns `None` when outside or not open).
    fn glass_local(&self, cursor: [f32; 2]) -> Option<[f32; 2]> {
        if !self.frames[0].open {
            return None;
        }
        let [w, full] = self.glass_size();
        let h = if self.frames[0].minimized { GLASS_HEADER_H } else { full };
        let local = offset(cursor, self.frames[0].position.map(|v| -v));
        contains([0.0, 0.0], [w, h], local).then_some(local)
    }

    /// The unified Glass panel's size.
    fn glass_size(&self) -> [f32; 2] {
        if self.is_fitting() { fitting::SIZE } else { [GLASS_W, GLASS_H] }
    }

    /// The first row a list shows: where it was scrolled to, or less once rows left it.
    fn first_row(&self, window: usize) -> usize {
        self.scroll[window].min(self.rows(window).len().saturating_sub(self.visible_rows(window)))
    }

    /// Visible row count in `window` (goods = 0, deal = 1).
    fn visible_rows(&self, window: usize) -> usize {
        if crate::window::glass() { if window == 0 { GLASS_GOODS_ROWS } else { GLASS_DEAL_ROWS } } else { self.rows[window] }
    }

    /// A player's shop: its goods titled "Merchant Shop - <owner>" (`title`), and a deal of 4 rows or more.
    pub fn from_vendor(vendor: u32, shop_id: u32, title: String, offers: Vec<Offer>) -> Self {
        let mut shop = Self::new(false, offers);
        shop.vendor = Some((vendor, shop_id, title));
        shop.rows[1] = VENDOR_DEAL_ROWS;
        shop
    }

    /// A window's fewest rows.
    fn least_rows(&self, window: usize) -> usize {
        if window == 1 && self.vendor.is_some() { VENDOR_DEAL_ROWS } else { LEAST_ROWS }
    }

    /// A plain NPC shop (not a player's shop or store, a market or a barter); a point shop is one too.
    pub fn plain(&self) -> bool {
        self.vendor.is_none() && self.buying_store.is_none() && self.market.is_none()
    }

    /// Whether it's paid in Vigrid Points. Until the server has said so a shop of costumes is taken to be: Vigrid's all are.
    fn takes_vp(&self) -> bool {
        self.money.map_or(self.fitting.is_some(), |money| money == Money::Vp)
    }

    /// The Vigrid Points to show in a shop that takes them, and whether the deal costs more.
    fn vp_held(&self) -> Option<(String, bool)> {
        let held = self.vp.filter(|_| self.takes_vp())?;
        Some((format!("You have: {} VP", group(held)), self.total() > held))
    }

    /// What prices are in: a row's unit, and the total's and a tooltip's ("Z" and "Zeny"; a point shop's "Point").
    fn units(&self) -> (&'static str, &'static str) {
        if self.takes_vp() {
            ("VP", "VP")
        } else if self.points.is_some() {
            ("Point", "Point")
        } else {
            ("Z", "Zeny")
        }
    }

    /// Windows held by their title bars follow the pointer; one held by its corner grip takes the size it asks
    /// for.
    pub fn drag_to(&mut self, cursor: [f32; 2]) {
        if crate::window::glass() {
            let [w, full] = self.glass_size();
            self.frames[0].set_width(w);
            let h = if self.frames[0].minimized { GLASS_HEADER_H } else { full };
            self.frames[0].drag_to(cursor, h);
            for window in 0..2 {
                if let Some(first) = self.thumbs[window].first(cursor[1]) {
                    self.scroll[window] = first;
                }
            }
            self.drag_info(cursor);
            return;
        }
        for window in 0..2 {
            if let Some([width, asked]) = self.grips[window].asked(cursor) {
                let least = self.least_rows(window);
                let rows = least + window::steps(asked, height(least), ROW, MOST_ROWS - least);
                self.set_size(window, (window == 0).then_some(width), rows);
            }
            let height = self.height(window);
            self.frames[window].drag_to(cursor, height);
            if let Some(first) = self.thumbs[window].first(cursor[1]) {
                self.scroll[window] = first;
            }
        }
    }

    /// Whether the windows have corner grips: all but a buying store's.
    fn resizable(&self) -> bool {
        self.buying_store.is_none()
    }

    /// Whether their sizes are kept for next time: an NPC's shop or a market's.
    fn kept(&self) -> bool {
        self.vendor.is_none() && self.buying_store.is_none()
    }

    /// Sizes a window: the goods' width (snapped) and the rows.
    pub fn set_size(&mut self, window: usize, width: Option<f32>, rows: usize) {
        if let Some(width) = width.filter(|_| window == 0) {
            self.width = snap_width(width);
            self.frames[0].set_width(self.width);
        }
        self.rows[window] = rows.clamp(self.least_rows(window), MOST_ROWS);
        let most = self.rows(window).len().saturating_sub(self.rows[window]);
        self.scroll[window] = self.scroll[window].min(most);
    }

    /// The goods' width and both windows' rows, for keeping them (None for a player's shop or store).
    pub fn sizes(&self) -> Option<(f32, [usize; 2])> {
        self.kept().then_some((self.width, self.rows))
    }

    /// Notes where an NPC shop's windows are, in `places` (FIRST_PLACES' order): the goods, and Buying or Selling.
    pub fn keep_places(&self, places: &mut [[f32; 2]; 3]) {
        // The costume shop opens in the middle each time: its size doesn't fit the others' place.
        if self.plain() && !self.is_fitting() {
            places[0] = self.frames[0].position;
            places[1 + usize::from(self.selling)] = self.frames[1].position;
        }
    }

    /// Puts an NPC shop's windows where they were left (`keep_places`).
    pub fn apply_places(&mut self, places: &[[f32; 2]; 3]) {
        if self.plain() && !self.is_fitting() {
            if crate::window::glass() {
                if places[0] != FIRST_PLACES[0] {
                    self.frames[0].position = places[0];
                }
                return;
            }
            self.frames[0].position = places[0];
            self.frames[1].position = places[1 + usize::from(self.selling)];
        }
    }

    /// Puts back kept sizes.
    pub fn apply_sizes(&mut self, (width, rows): (f32, [usize; 2])) {
        if !self.kept() {
            return;
        }
        self.set_size(0, Some(width), rows[0]);
        self.set_size(1, None, rows[1]);
    }

    /// A press on a window's corner grip holds it; whether it did.
    pub fn start_resize(&mut self, cursor: [f32; 2]) -> bool {
        let Some(Hit::Resize(window)) = self.hit(cursor) else { return false };
        let size = [self.window_width(window), self.height(window)];
        self.grips[window].start(cursor, size);
        true
    }

    /// Lets go of the grips and the scroll bars' thumbs; whether one was held.
    pub fn stop_resize(&mut self) -> bool {
        let info = self.stop_info();
        let thumbs = self.thumbs.iter_mut().fold(info, |held, thumb| thumb.stop() | held);
        self.grips.iter_mut().fold(thumbs, |held, grip| grip.stop() | held)
    }

    /// A window's scroll bar (none while it's shut or rolled up).
    fn bar(&self, window: usize) -> window::ScrollBar {
        if self.is_fitting() {
            return self.fitting_bar(window);
        }
        if crate::window::glass() {
            let frame = &self.frames[0];
            let rows = if frame.open && !frame.minimized { self.rows(window).len() } else { 0 };
            let shown = self.visible_rows(window);
            let (at, height) = if window == 0 {
                ([GLASS_GOODS_BAR_X, GLASS_GOODS_Y], GLASS_GOODS_ROWS as f32 * GLASS_GOODS_STEP - 3.0)
            } else {
                ([GLASS_DEAL_BAR_X, GLASS_DEAL_Y], GLASS_DEAL_ROWS as f32 * GLASS_DEAL_STEP - 3.0)
            };
            return window::ScrollBar { at: frame.at(at), height, shown, rows, first: self.first_row(window), size: 10.0 };
        }
        let frame = &self.frames[window];
        let rows = if frame.open && !frame.minimized { self.rows(window).len() } else { 0 };
        let shown = self.rows[window];
        let height = shown as f32 * ROW + BAR_PAST_ROWS[window];
        window::ScrollBar {
            at: frame.at([self.window_width(window) - BAR_AT[0], BAR_AT[1]]),
            height,
            shown,
            rows,
            first: self.first_row(window),
            size: window::ScrollBar::WIDTH,
        }
    }

    /// A press: true when a list's scroll bar took it (an arrow, the track, or the thumb, which is then held).
    pub fn press_bar(&mut self, cursor: [f32; 2]) -> bool {
        if crate::window::glass() {
            for window in [1, 0] {
                if let Some(first) = self.bar(window).press(cursor, &mut self.thumbs[window]) {
                    self.scroll[window] = first;
                    return true;
                }
            }
            return self.press_info(cursor);
        }
        // The deal is over the goods where they overlap, as in `hit`.
        for window in [1, 0] {
            if let Some(first) = self.bar(window).press(cursor, &mut self.thumbs[window]) {
                self.scroll[window] = first;
                return true;
            }
            if self.frames[window].local(cursor, self.height(window)).is_some() {
                break;
            }
        }
        false
    }

    /// The first row each list shows (for the test driver).
    pub fn scrolls(&self) -> [usize; 2] {
        self.scroll
    }

    fn window_width(&self, window: usize) -> f32 {
        if window == 0 { self.width } else { WIDTH }
    }

    /// Which of its windows is under the pointer: 0 the goods, 1 the deal.
    pub fn window_at(&self, cursor: [f32; 2]) -> Option<usize> {
        if crate::window::glass() {
            let local = self.glass_local(cursor)?;
            if self.frames[0].minimized {
                return Some(0);
            }
            if self.is_fitting() {
                return Some(fitting::window_at(local));
            }
            return Some(usize::from(local[0] >= GLASS_SPLIT_X));
        }
        match self.hit(cursor)? {
            Hit::Title(window, _) | Hit::Row(window, _) | Hit::Resize(window) | Hit::Window(window) => Some(window),
            Hit::Deal | Hit::Cancel => Some(1),
            Hit::Whole | Hit::Search | Hit::SearchClear | Hit::Kind(_) | Hit::Turn(_) | Hit::FitClear | Hit::Page => Some(0),
        }
    }

    /// The offer a row of a window shows (window 1: a deal row).
    pub fn offer_at(&self, window: usize, row: usize) -> Option<&Offer> {
        let offer = if window == 0 { row } else { self.deal.get(row)?.0 };
        self.offers.get(offer)
    }

    /// An offer dragged onto the deal: equipment (and a single one carried) goes in at once, the rest asks how many,
    /// the box filled with 1 when buying and with the whole stack when selling.
    pub fn drop_offer(&mut self, row: usize) -> Option<Action> {
        let offer = self.offers.get(row)?;
        if self.buying_store.is_some() {
            return (offer.have > 0).then_some(Action::Ask(row, u32::from(offer.have)));
        }
        if self.whole_moves() {
            return self.add_checked(row, u32::from(offer.have)).map(|(message, arg)| Action::Say(message, arg));
        }
        let selling = self.selling || self.vendor.is_some();
        let left = self.left(row);
        let single = matches!(offer.kind, ITEM_WEAPON | ITEM_ARMOR | ITEM_PET_EGG | ITEM_PET_ARMOR) || (selling && left == 1);
        if single {
            return self.add_checked(row, 1).map(|(message, arg)| Action::Say(message, arg));
        }
        Some(Action::Ask(row, if self.selling { left } else { 1 }))
    }

    /// A deal row dragged back onto the goods: one (or with the box ticked, all) comes out at once, more asks how
    /// many.
    pub fn drop_deal(&mut self, row: usize) -> Option<Action> {
        let &(_, amount) = self.deal.get(row)?;
        if amount == 1 || self.whole_moves() {
            self.take_out(row, amount);
            return None;
        }
        Some(Action::AskOut(row, amount))
    }

    /// Takes `amount` of a deal row out of the deal (all of them: the row goes).
    pub fn take_out(&mut self, row: usize, amount: u32) {
        let Some((_, had)) = self.deal.get_mut(row) else { return };
        if amount >= *had {
            self.deal.remove(row);
            self.selected[1] = None;
        } else {
            *had -= amount;
        }
    }

    /// Opens a seller's window for another player's buying store (0x0818): skips wanted rows at 0 and matches
    /// carried stacks that are identified, not worn, and have no cards.
    pub fn new_buying_store(owner: u32, store_id: u32, limit: u32, wanted: &[BuyingItem], inventory: &[InventoryItem]) -> Self {
        let offers = wanted
            .iter()
            .filter(|item| item.amount > 0)
            .map(|item| {
                let carried = inventory.iter().find(|inv| inv.id == item.item_id && inv.worn == 0 && inv.identified && inv.cards == [0; 4]);
                Offer {
                    item: item.item_id,
                    price: item.price,
                    index: carried.map_or(0, |inv| inv.index),
                    have: carried.map_or(0, |inv| inv.amount),
                    kind: item.kind,
                    identified: true,
                    stock: Some(u32::from(item.amount)),
                    ..Offer::default()
                }
            })
            .collect();
        let mut shop = Self::new(true, offers);
        shop.buying_store = Some((owner, store_id, limit));
        shop
    }

    pub fn height(&self, window: usize) -> f32 {
        if crate::window::glass() { if window == 0 { self.glass_size()[1] } else { 0.0 } } else { height(self.rows[window]) }
    }

    /// Selling to an NPC with "Toggle Item Amount." ticked: stacks move whole, without asking.
    fn whole_moves(&self) -> bool {
        self.whole && self.selling && self.plain()
    }

    /// Where the box is, when it shows: selling to an NPC, in the goods' footer.
    fn whole_box(&self) -> Option<[f32; 2]> {
        (self.selling && self.plain()).then(|| [12.0, self.height(0) - WHOLE_UP])
    }

    /// Selling to an NPC, items move into the deal: the goods list what's still carried, not what's in it.
    fn moves_rows(&self) -> bool {
        self.selling && self.plain()
    }

    /// How many of an offer are carried and not yet in the deal.
    fn left(&self, offer: usize) -> u32 {
        let dealt: u32 = self.deal.iter().filter(|&&(row, _)| row == offer).map(|&(_, amount)| amount).sum();
        self.offers.get(offer).map_or(0, |offer| u32::from(offer.have).saturating_sub(dealt))
    }

    /// Whether the kinds of items are there to pick from: selling to an NPC in the Glass look.
    fn has_kinds(&self) -> bool {
        self.moves_rows() && crate::window::glass()
    }

    fn kind_rect(kind: usize) -> [f32; 4] {
        let [x, y, w, h] = GLASS_KIND;
        [x + kind as f32 * GLASS_KIND_STEP, y, w, h]
    }

    /// The Glass search box, and its clear button at the box's end.
    fn search_rects(&self) -> [[f32; 4]; 2] {
        let (mut search, mut clear) = (GLASS_SEARCH_RECT, GLASS_SEARCH_CLEAR);
        if self.has_kinds() {
            clear[0] -= search[2] - GLASS_SELL_SEARCH_W;
            search[2] = GLASS_SELL_SEARCH_W;
        }
        [search, clear]
    }

    /// Whether the goods list an offer: selling to an NPC, some of it is left and it's of the picked kind.
    fn listed(&self, offer: usize) -> bool {
        !self.moves_rows() || (self.left(offer) > 0 && (!self.has_kinds() || self.kind == 0 || kind_of(self.offers[offer].kind) == self.kind))
    }

    /// The rows a window lists: offers (`listed`; in Glass, filtered by search), or
    /// the deal's offers with their amounts.
    fn rows(&self, window: usize) -> Vec<(usize, Option<u32>)> {
        if window == 0 {
            if !self.search.trim().is_empty() {
                return self.filtered.iter().copied().filter(|&offer| self.listed(offer)).map(|offer| (offer, None)).collect();
            }
            (0..self.offers.len()).filter(|&offer| self.listed(offer)).map(|offer| (offer, None)).collect()
        } else {
            self.deal.iter().map(|&(offer, amount)| (offer, Some(amount))).collect()
        }
    }

    pub fn total(&self) -> u64 {
        self.deal.iter().map(|&(offer, amount)| u64::from(self.offers[offer].price) * u64::from(amount)).sum()
    }

    /// Buy (or Sell) and Cancel in the deal window: (w − 106, h − 24) and (w − 61, h − 24).
    fn deal_button(&self, window: usize) -> ([f32; 2], [f32; 2]) {
        let top = self.height(window) - 24.0;
        if window == 1 { ([WIDTH - 106.0, top], [WIDTH - 61.0, top]) } else { ([-100.0; 2], [-100.0; 2]) }
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        if crate::window::glass() {
            let local = self.glass_local(cursor)?;
            if self.is_fitting() {
                return Some(self.fitting_hit(cursor, local));
            }
            if contains([GLASS_CLOSE_BTN[0], GLASS_CLOSE_BTN[1]], [GLASS_CLOSE_BTN[2], GLASS_CLOSE_BTN[3]], local) {
                return Some(Hit::Title(0, TitleHit::Close));
            }
            if contains([GLASS_MIN_BTN[0], GLASS_MIN_BTN[1]], [GLASS_MIN_BTN[2], GLASS_MIN_BTN[3]], local) {
                return Some(Hit::Title(0, TitleHit::Minimize));
            }
            if local[1] < GLASS_HEADER_H {
                return Some(Hit::Title(0, TitleHit::Title));
            }
            if self.frames[0].minimized {
                return Some(Hit::Window(0));
            }
            if self.bar(0).hit(cursor).is_some() {
                return Some(Hit::Window(0));
            }
            if self.bar(1).hit(cursor).is_some() {
                return Some(Hit::Window(1));
            }
            let on = |[x, y, w, h]: [f32; 4]| contains([x, y], [w, h], local);
            let [search, clear] = self.search_rects();
            if !self.search.is_empty() && on(clear) {
                return Some(Hit::SearchClear);
            }
            if on(search) {
                return Some(Hit::Search);
            }
            if self.has_kinds()
                && let Some(kind) = (0..KINDS.len()).find(|&kind| on(Self::kind_rect(kind)))
            {
                return Some(Hit::Kind(kind));
            }
            if contains([GLASS_BTN_DEAL[0], GLASS_BTN_DEAL[1]], [GLASS_BTN_DEAL[2], GLASS_BTN_DEAL[3]], local) {
                return Some(Hit::Deal);
            }
            if contains([GLASS_BTN_CANCEL[0], GLASS_BTN_CANCEL[1]], [GLASS_BTN_CANCEL[2], GLASS_BTN_CANCEL[3]], local) {
                return Some(Hit::Cancel);
            }
            if self.whole_box().is_some() && contains([GLASS_WHOLE_RECT[0], GLASS_WHOLE_RECT[1]], [GLASS_WHOLE_RECT[2], GLASS_WHOLE_RECT[3]], local) {
                return Some(Hit::Whole);
            }
            // Left column: shop items list.
            let goods_h = GLASS_GOODS_ROWS as f32 * GLASS_GOODS_STEP;
            if contains([GLASS_GOODS_X, GLASS_GOODS_Y], [GLASS_GOODS_W, goods_h], local) {
                let rel_y = local[1] - GLASS_GOODS_Y;
                let slot = (rel_y / GLASS_GOODS_STEP) as usize;
                if slot < GLASS_GOODS_ROWS && (rel_y - slot as f32 * GLASS_GOODS_STEP) <= GLASS_GOODS_ROW_H {
                    let idx = slot + self.first_row(0);
                    if let Some(&(offer, _)) = self.rows(0).get(idx) {
                        return Some(Hit::Row(0, offer));
                    }
                }
            }
            // Right column: buying/selling cart rows.
            let deal_h = GLASS_DEAL_ROWS as f32 * GLASS_DEAL_STEP;
            if contains([GLASS_DEAL_X, GLASS_DEAL_Y], [GLASS_DEAL_W, deal_h], local) {
                let rel_y = local[1] - GLASS_DEAL_Y;
                let slot = (rel_y / GLASS_DEAL_STEP) as usize;
                if slot < GLASS_DEAL_ROWS && (rel_y - slot as f32 * GLASS_DEAL_STEP) <= GLASS_DEAL_ROW_H {
                    let idx = slot + self.first_row(1);
                    if idx < self.deal.len() {
                        return Some(Hit::Row(1, idx));
                    }
                }
            }
            return Some(Hit::Window(usize::from(local[0] >= GLASS_SPLIT_X)));
        }
        for window in [1, 0] {
            let Some(local) = self.frames[window].local(cursor, self.height(window)) else { continue };
            // The scroll bar is the window's own: no row or title under it takes the pointer.
            if self.bar(window).hit(cursor).is_some() {
                return Some(Hit::Window(window));
            }
            if let Some(hit) = self.frames[window].title_hit(local) {
                return Some(Hit::Title(window, hit));
            }
            if self.resizable() && !self.frames[window].minimized && window::on_grip([self.window_width(window), self.height(window)], local) {
                return Some(Hit::Resize(window));
            }
            let (deal, cancel) = self.deal_button(window);
            if contains(deal, BUTTON, local) {
                return Some(Hit::Deal);
            }
            if contains(cancel, BUTTON, local) {
                return Some(Hit::Cancel);
            }
            if window == 0 && self.whole_box().is_some_and(|at| contains(at, WHOLE_BOX, local)) {
                return Some(Hit::Whole);
            }
            let top = TITLE_HEIGHT;
            if local[1] >= top && local[1] < top + self.rows[window] as f32 * ROW {
                // The goods' rows are offers (some may be hidden), the deal's its rows.
                let row = ((local[1] - top) / ROW) as usize + self.first_row(window);
                if let Some(&(offer, _)) = self.rows(window).get(row) {
                    return Some(Hit::Row(window, if window == 0 { offer } else { row }));
                }
            }
            return Some(Hit::Window(window));
        }
        None
    }

    pub fn click(&mut self, hit: Hit) -> Option<Action> {
        match hit {
            // Closing either window ends the deal.
            Hit::Title(_, TitleHit::Close) => return Some(Action::Close),
            Hit::Title(window, title) => self.frames[window].click_title(title),
            Hit::Search => self.typing = true,
            Hit::SearchClear => self.clear_search(),
            Hit::Kind(kind) => {
                self.kind = kind;
                self.scroll[0] = 0;
            }
            Hit::Row(window, row) => {
                self.selected[window] = Some(row);
                self.try_on(window, row);
                // Rows of both windows share the double click tracker: tell them apart. In Glass mode, double-clicking
                // adds/removes smoothly in any shop; in Classic plain NPC shops, only drag or whole-stack selling does.
                // A costume shop can sell over a thousand.
                let id = if self.is_fitting() { row * 2 + window } else { window * 1000 + row };
                if self.clicks.double(id as u16) && (crate::window::glass() || !self.plain() || self.whole_moves()) {
                    if crate::window::glass() && self.plain() && !self.whole_moves() {
                        return if window == 0 { self.drop_offer(row) } else { self.drop_deal(row) };
                    }
                    return self.pick(window, row);
                }
            }
            // An NPC shop's Buy or Sell with nothing in the deal just closes it.
            Hit::Deal if self.deal.is_empty() && self.plain() => return Some(Action::Close),
            Hit::Deal => return (!self.deal.is_empty()).then_some(Action::Deal),
            Hit::Cancel => return Some(Action::Close),
            Hit::Whole => self.whole = !self.whole,
            Hit::Turn(left) => self.turn(left),
            Hit::FitClear => self.take_off(),
            Hit::Page => return self.page().map(Action::Page),
            Hit::Resize(_) | Hit::Window(_) => {}
        }
        None
    }

    /// A double click: an offer goes into the deal (asking how many when there can be more than one), or a deal
    /// row comes out.
    fn pick(&mut self, window: usize, row: usize) -> Option<Action> {
        if window == 1 {
            self.deal.remove(row);
            self.selected[1] = None;
            return None;
        }
        let offer = &self.offers[row];
        if self.buying_store.is_some() {
            return (offer.have > 0).then_some(Action::Ask(row, 0));
        }
        if self.whole_moves() {
            self.add(row, u32::from(offer.have));
            return None;
        }
        let single =
            matches!(offer.kind, ITEM_WEAPON | ITEM_ARMOR | ITEM_PET_EGG | ITEM_PET_ARMOR) || ((self.selling || self.vendor.is_some()) && offer.have == 1);
        if single {
            self.add(row, 1);
            return None;
        }
        Some(Action::Ask(row, 0))
    }

    /// Puts `amount` of an offer in the deal. For a buying store, checks the wanted amount (1739) and the buyer's
    /// zeny limit (1740), returning `Some((message_id, arg))` when refused.
    pub fn add_checked(&mut self, offer: usize, amount: u32) -> Option<(usize, Option<u32>)> {
        if amount == 0 {
            return None;
        }
        if let Some((_, _, zeny_limit)) = self.buying_store {
            if self.offers[offer].have == 0 {
                return None;
            }
            let wanted = self.offers[offer].stock.unwrap_or(0);
            let already = self.deal.iter().find(|(row, _)| *row == offer).map_or(0, |&(_, had)| had);
            if already + amount > wanted {
                return Some((OVER_WANTED_MESSAGE, Some(wanted)));
            }
            let new_amount = (already + amount).min(u32::from(self.offers[offer].have));
            if new_amount == already {
                return None;
            }
            let added_cost = u64::from(new_amount - already) * u64::from(self.offers[offer].price);
            if self.total() + added_cost > u64::from(zeny_limit) {
                return Some((OVER_LIMIT_MESSAGE, None));
            }
            match self.deal.iter_mut().find(|(row, _)| *row == offer) {
                Some((_, had)) => *had = new_amount,
                None => self.deal.push((offer, new_amount)),
            }
            return None;
        }
        let single = matches!(self.offers[offer].kind, ITEM_WEAPON | ITEM_ARMOR | ITEM_PET_EGG | ITEM_PET_ARMOR);
        // Buying from an NPC: one piece of each equipment, up to 30000 of a thing, no more than the zeny carried (a
        // point shop: the points held, and at most POINT_KINDS kinds a purchase).
        if self.plain() && !self.selling {
            let already = self.deal.iter().find(|(row, _)| *row == offer).map_or(0, |&(_, had)| had);
            if single && already > 0 {
                return Some((SAME_EQUIPMENT, None));
            }
            if self.points.is_some() && already == 0 && self.deal.len() >= POINT_KINDS {
                return Some((TOO_MANY_KINDS, None));
            }
            let wanted = if single { 1 } else { amount };
            let amount = wanted.min(30_000 - already.min(30_000));
            let (funds, short) = self.points.as_ref().map_or((self.zeny, NOT_ENOUGH_ZENY), |held| (u64::from(held.points), NOT_ENOUGH_POINTS));
            // What isn't paid in zeny is known to the server alone, which refuses a deal over it.
            let known = !self.takes_vp() && self.money != Some(Money::Script);
            if known && self.total() + u64::from(amount) * u64::from(self.offers[offer].price) > funds {
                return Some((short, None));
            }
            match self.deal.iter_mut().find(|(row, _)| *row == offer) {
                Some((_, had)) => *had += amount,
                None if amount > 0 => self.deal.push((offer, amount)),
                None => {}
            }
            self.try_on(0, offer);
            return (amount < wanted).then_some((OVER_30000, Some(30_000)));
        }
        // Buying from a player: no more than their stock (1706), 30,000 of a thing (1704), the zeny carried (55).
        // ponytail: refused whole, where the game may put in what fits.
        if self.vendor.is_some() {
            let offer_row = &self.offers[offer];
            let already = self.deal.iter().find(|(row, _)| *row == offer).map_or(0, |&(_, had)| had);
            if already + amount > 30_000 {
                return Some((OVER_30000, Some(30_000)));
            }
            if already + amount > u32::from(offer_row.have) {
                return Some((OVER_STOCK, Some(u32::from(offer_row.have))));
            }
            if self.total() + u64::from(amount) * u64::from(offer_row.price) > self.zeny {
                return Some((NOT_ENOUGH_ZENY, None));
            }
            match self.deal.iter_mut().find(|(row, _)| *row == offer) {
                Some((_, had)) => *had += amount,
                None => self.deal.push((offer, amount)),
            }
            return None;
        }
        // Selling: no more than there are.
        let limit = if self.selling || self.vendor.is_some() {
            u32::from(self.offers[offer].have)
        } else if single {
            1
        } else {
            30_000
        };
        // A market or barter has no more than its stock.
        let limit = self.offers[offer].stock.map_or(limit, |stock| limit.min(stock));
        match self.deal.iter_mut().find(|(row, _)| *row == offer) {
            Some((_, had)) => *had = (*had + amount).min(limit),
            None => self.deal.push((offer, amount.min(limit))),
        }
        None
    }

    /// Puts `amount` of an offer in the deal (selling: no more than carried; equipment: once).
    pub fn add(&mut self, offer: usize, amount: u32) {
        let _ = self.add_checked(offer, amount);
    }

    /// Asks the server for the deal.
    pub fn send(&self, session: &mut MapSession) -> std::io::Result<()> {
        let deal = self.deal.iter().map(|&(offer, amount)| (&self.offers[offer], amount));
        match self.market {
            Some(MarketKind::Market) => return session.market_buy(&deal.map(|(offer, amount)| (offer.item, amount)).collect::<Vec<_>>()),
            Some(MarketKind::Barter) => {
                return session.barter_buy(&deal.map(|(offer, amount)| (offer.item, amount, offer.cost_index, offer.shop_index)).collect::<Vec<_>>());
            }
            Some(MarketKind::Expanded) => {
                return session.expanded_barter_buy(&deal.map(|(offer, amount)| (offer.item, offer.shop_index, amount)).collect::<Vec<_>>());
            }
            None => {}
        }
        if let Some((owner, store_id, _)) = self.buying_store {
            let items: Vec<_> = self.deal.iter().map(|&(offer, amount)| (self.offers[offer].index, self.offers[offer].item, amount as u16)).collect();
            return session.sell_to_buying_store(owner, store_id, &items);
        }
        if let Some((vendor, shop, _)) = &self.vendor {
            let items: Vec<_> = self.deal.iter().map(|&(offer, amount)| (amount as u16, self.offers[offer].index)).collect();
            return session.buy_from_vendor(*vendor, *shop, &items);
        }
        // ponytail: no free points are spent (the game's edit box for them isn't here; rathena's item and point shops have none).
        if self.points.is_some() {
            return session.point_shop_buy(0, &self.deal.iter().map(|&(offer, amount)| (self.offers[offer].item, amount as u16)).collect::<Vec<_>>());
        }
        if self.selling {
            session.sell(&self.deal.iter().map(|&(offer, amount)| (self.offers[offer].index, amount as u16)).collect::<Vec<_>>())
        } else {
            session.buy(&self.deal.iter().map(|&(offer, amount)| (self.offers[offer].item, amount as u16)).collect::<Vec<_>>())
        }
    }

    /// After a purchase went through: what was bought leaves the stock, and the deal empties.
    pub fn bought(&mut self, items: &[(u32, u32)]) {
        for &(item, amount) in items {
            if let Some(stock) = self.offers.iter_mut().find(|offer| offer.item == item).and_then(|offer| offer.stock.as_mut()) {
                *stock = stock.saturating_sub(amount);
            }
        }
        self.deal.clear();
        self.selected[1] = None;
    }

    /// What a barter's deal costs, or a row's: "Ore 20 ea, ... money".
    fn costs_text(&self, items: &HashMap<u32, ItemInfo>, messages: &[String], rows: &[(usize, u32)]) -> String {
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let mut costs: Vec<(u32, u64)> = Vec::new();
        let mut zeny = 0u64;
        for &(offer, amount) in rows {
            let offer = &self.offers[offer];
            zeny += u64::from(offer.price) * u64::from(amount);
            for &(item, each) in &offer.costs {
                match costs.iter_mut().find(|(cost, _)| *cost == item) {
                    Some((_, total)) => *total += u64::from(each) * u64::from(amount),
                    None => costs.push((item, u64::from(each) * u64::from(amount))),
                }
            }
        }
        let mut parts: Vec<String> = costs
            .into_iter()
            .map(|(item, total)| rustnarok_client::messages::fill(message(COSTS_MESSAGE), &[&inventory::item_name(items, item, true, 0), &total]))
            .collect();
        if zeny > 0 {
            parts.push(format!("{} {}", group(zeny), message(MONEY_MESSAGE)));
        }
        parts.join(", ")
    }

    /// Whether the pointer is on the shop's windows.
    pub fn covers(&self, cursor: [f32; 2]) -> bool {
        self.hit(cursor).is_some()
    }

    pub fn scroll_by(&mut self, cursor: [f32; 2], rows: i32) {
        if crate::window::glass() {
            let Some(local) = self.glass_local(cursor) else { return };
            if self.frames[0].minimized {
                return;
            }
            if self.is_fitting() {
                return self.fitting_scroll(local, rows);
            }
            let window = usize::from(local[0] >= GLASS_SPLIT_X);
            let shown = self.visible_rows(window);
            let most = self.rows(window).len().saturating_sub(shown);
            let step = shown.saturating_sub(1).clamp(1, 3) as i32;
            self.scroll[window] = (self.first_row(window) as i32 + rows * step).clamp(0, most as i32) as usize;
            return;
        }
        for (window, frame) in self.frames.iter().enumerate() {
            if frame.local(cursor, self.height(window)).is_some() {
                let most = self.rows(window).len().saturating_sub(self.rows[window]);
                // As the inventory: up to 3 rows a notch, one less than it shows.
                let step = self.rows[window].saturating_sub(1).clamp(1, 3) as i32;
                self.scroll[window] = (self.first_row(window) as i32 + rows * step).clamp(0, most as i32) as usize;
            }
        }
    }

    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        if self.is_fitting() {
            return self.fitting_icons(items);
        }
        let costs = self.offers.iter().flat_map(|offer| offer.costs.iter().map(|&(item, _)| (item, true)));
        self.offers
            .iter()
            .map(|offer| (offer.item, offer.identified))
            .chain(costs)
            .filter_map(|(item, identified)| items.get(&item).map(|info| inventory::icon_path(info, identified)))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: Option<&'a crate::glass::Assets>,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        naming: inventory::Naming,
        messages: &[String],
        font: &Font,
        figure: Vec<crate::render::Sprite<'a>>,
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let hit = self.hit(pointer.0);
        if let (Some(glass), true) = (glass, self.is_fitting()) {
            self.draw_fitting(layer, chrome, glass, icons, items, naming, messages, font, figure, pointer, caret, hit);
            return;
        }
        if let Some(glass) = glass {
            self.draw_glass(layer, chrome, assets, glass, icons, items, naming, messages, font, pointer, caret, hit);
            return;
        }
        let look = |target: Hit| {
            let hovered = hit == Some(target);
            usize::from(hovered) + usize::from(hovered && pointer.1)
        };
        for (window, titles) in TITLES.iter().enumerate() {
            let frame = &self.frames[window];
            if !frame.open {
                continue;
            }
            let barter = matches!(self.market, Some(MarketKind::Barter | MarketKind::Expanded));
            let title = match &self.vendor {
                Some((.., name)) if window == 0 => name.as_str(),
                _ if self.buying_store.is_some() && window == 0 => message(WANTED_TITLE),
                _ if barter && window == 1 => message(EXCHANGE_TITLE),
                _ => message(titles[usize::from(self.selling)]),
            };
            frame.draw_title(layer, chrome, title, pointer.0);
            if frame.minimized {
                continue;
            }
            let height = self.height(window);
            let width = self.window_width(window);
            let list_height = height - TITLE_HEIGHT - FOOTER;
            // A market's goods sit further left, the name wider.
            let market_goods = window == 0 && self.market == Some(MarketKind::Market);
            let (icon_x, name_x) = if market_goods { (MARKET_ICON, MARKET_NAME) } else { (ICON[0], NAME[0]) };
            // White, the edges every 8 px, and an empty cell behind each row's icon.
            layer.sprites.push((&chrome.white, frame.at([0.0, TITLE_HEIGHT]), [width, list_height]));
            let [left, right] = &assets.side;
            for step in 0..(list_height / 8.0).ceil() as usize {
                let y = TITLE_HEIGHT + step as f32 * 8.0;
                layer.sprites.push((left, frame.at([0.0, y]), left.size));
                layer.sprites.push((right, frame.at([width - right.size[0], y]), right.size));
            }
            for row in 0..self.rows[window] {
                layer.sprites.push((&assets.cell, frame.at([icon_x - 4.0, TITLE_HEIGHT + row as f32 * ROW]), assets.cell.size));
            }
            let first = self.first_row(window);
            for (place, (offer_index, amount)) in self.rows(window).into_iter().enumerate().skip(first).take(self.rows[window]) {
                let top = TITLE_HEIGHT + (place - first) as f32 * ROW;
                let offer = &self.offers[offer_index];
                if self.selected[window] == Some(if window == 0 { offer_index } else { place }) {
                    let [x, y] = SELECTED_BOX;
                    layer.sprites.push((&assets.selected, frame.at([x, top + y]), [width - x - 17.0, SELECTED_HEIGHT]));
                }
                let icon = items.get(&offer.item).and_then(|info| icons.get(&inventory::icon_path(info, offer.identified))).and_then(Option::as_ref);
                if let Some(icon) = icon {
                    layer.sprites.push((icon, frame.at([icon_x, top + ICON[1]]), icon.size));
                }
                // The inventory's number on the cell (the icon less 4, 4), outlined in white; and the enchant grade.
                let cell = [icon_x - 4.0, top];
                if let Some(count) = self.icon_count(window, offer_index, amount) {
                    let text = count.to_string();
                    let place = frame.at(offset(cell, inventory::amount_at(count.min(u32::from(u16::MAX)) as u16)));
                    for step in [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
                        layer.texts.push((text.clone(), offset(place, step), [255; 3]));
                    }
                    layer.texts.push((text, place, [0, 0, 0]));
                }
                if let Some(grade) = offer.whole.as_ref().and_then(|item| assets.grades.get(usize::from(item.grade).wrapping_sub(1))) {
                    layer.sprites.push((grade, frame.at(offset(cell, [4.0, 16.0])), grade.size));
                }
                let name = offer.name(items, naming, messages);
                // A barter: what it costs on the right, its icon and how many.
                if let (Some(MarketKind::Barter), Some(&(cost, each))) = (self.market, offer.costs.first()) {
                    layer.texts.push((window::fit(font, &name, BARTER_NAME_WIDTHS[window]), frame.at([name_x, top + NAME[1]]), [0, 0, 0]));
                    let cost_icon = items.get(&cost).and_then(|info| icons.get(&inventory::icon_path(info, true))).and_then(Option::as_ref);
                    if let Some(cost_icon) = cost_icon {
                        layer.sprites.push((cost_icon, frame.at([width - COST_ICON_FROM_RIGHT, top + ICON[1]]), cost_icon.size));
                    }
                    if each > 0 {
                        let text = (u64::from(each) * u64::from(amount.unwrap_or(1))).to_string();
                        layer.texts.push((text.clone(), frame.at([width - COST_FROM_RIGHT - font.width(&text), top + NAME[1]]), [0, 0, 0]));
                    }
                    continue;
                }
                // ponytail: an expanded barter's costs go on a second line, in grey; its own 64 px rows aren't done.
                if barter {
                    layer.texts.push((window::fit(font, &name, width - name_x - 20.0), frame.at([name_x, top + 3.0]), [0, 0, 0]));
                    let costs = self.costs_text(items, messages, &[(offer_index, amount.unwrap_or(1))]);
                    layer.texts.push((window::fit(font, &costs, width - name_x - 20.0), frame.at([name_x, top + 17.0]), GREY));
                    continue;
                }
                let (price, name_width) = price_text(offer.listed, offer.price, self.units().0);
                let name_width = if market_goods { MARKET_NAME_WIDTH } else { name_width };
                layer.texts.push((window::fit(font, &name, name_width), frame.at([name_x, top + NAME[1]]), [0, 0, 0]));
                layer.texts.push((price.clone(), frame.at([width - PRICE_RIGHT - font.width(&price), top + NAME[1]]), [0, 0, 0]));
            }
            // Footer: the deal's total and buttons.
            chrome.draw_footer(layer, frame.at([0.0, height]), width, FOOTER);
            if self.resizable() {
                layer.sprites.push((&assets.resize, frame.at([width - window::GRIP, height - window::GRIP]), assets.resize.size));
            }
            if let (Some(at), 0) = (self.whole_box(), window) {
                let check = &assets.check[usize::from(self.whole)];
                layer.sprites.push((check, frame.at(at), check.size));
                layer.texts.push((message(WHOLE_MESSAGE).to_owned(), frame.at([at[0] + check.size[0] + 4.0, at[1] - 1.0]), [0, 0, 0]));
            }
            if let (Some((_, _, limit)), 0) = (self.buying_store, window) {
                let text = rustnarok_client::messages::fill(message(LIMIT_MESSAGE), &[&group(u64::from(limit))]);
                layer.texts.push((window::fit(font, &text, width - 20.0), frame.at([10.0, height - 20.0]), [0, 0, 0]));
            }
            // A point shop's goods: "[name]'s Points: N Points".
            // ponytail: the game's "[name]'s Free Cash" line above it, 20 px more footer, isn't drawn (rathena's item and
            // point shops have no free points).
            if let (Some(held), 0) = (&self.points, window) {
                let text = rustnarok_client::messages::fill(message(POINTS_MESSAGE), &[&held.owner, &held.points]);
                layer.texts.push((window::fit(font, &text, width - 20.0), frame.at([12.0, height - 21.0]), [0, 0, 0]));
            }
            if window == 1 {
                let total = if barter {
                    window::fit(font, &self.costs_text(items, messages, &self.deal.iter().map(|&(offer, amount)| (offer, amount)).collect::<Vec<_>>()), 150.0)
                } else if self.market.is_some() {
                    rustnarok_client::messages::fill(message(TOTAL_MESSAGE), &[&group(self.total())])
                } else {
                    format!("Total : {} {}", group(self.total()), self.units().1)
                };
                layer.texts.push((total, frame.at([12.0, height - 21.0]), [0, 0, 0]));
                let (deal, cancel) = self.deal_button(1);
                let deal_images = &assets.buttons[if barter { 3 } else { usize::from(self.selling) }];
                layer.sprites.push((&deal_images[look(Hit::Deal)], frame.at(deal), BUTTON));
                layer.sprites.push((&assets.buttons[2][look(Hit::Cancel)], frame.at(cancel), BUTTON));
            }
            self.bar(window).draw(layer, chrome);
        }
        // A vendor's row under the pointer: the whole name ("[N Option]" with options) in the item's colour, over the
        // name, or over the icon's cell when the pointer is on it.
        if let (Some(Hit::Row(window, row)), Some(_)) = (hit, &self.vendor)
            && let Some(offer) = self.offer_at(window, row)
        {
            let item = offer.described();
            let text = inventory::option_text(messages, &offer.name(items, naming, messages), &item);
            let frame = &self.frames[window];
            let top = TITLE_HEIGHT + row.saturating_sub(self.first_row(window)) as f32 * ROW;
            let on_icon = (TIP_STEP[0]..TIP_STEP[0] + TIP_STEP[1]).contains(&(pointer.0[0] - frame.position[0]));
            let corner = if on_icon { [TIP_STEP[0], top - TIP_ABOVE] } else { [NAME[0] - 6.0, top + NAME[1] - 4.0] };
            window::tooltip(layer.window(), chrome, font, &text, frame.at(corner), inventory::name_color(&item, items));
        }
        // An NPC shop's row with the pointer anywhere on it: its name and price, 16 px over the row, stepping 32 px
        // with the pointer.
        if let (Some(Hit::Row(window, row)), true) = (hit, self.plain()) {
            let (Some(offer), frame) = (self.offer_at(window, row), &self.frames[window]) else { return };
            let count = if window == 0 { self.left(row) } else { self.deal[row].1 };
            let item = offer.described();
            let text = tooltip_text(&offer.name(items, naming, messages), offer, count, self.selling, self.units().1);
            let place = if window == 0 { self.rows(0).iter().position(|&(offer, _)| offer == row).unwrap_or(row) } else { row };
            let top = TITLE_HEIGHT + place.saturating_sub(self.first_row(window)) as f32 * ROW - TIP_ABOVE;
            let x = tip_x(pointer.0[0] - frame.position[0]);
            window::tooltip(layer.window(), chrome, font, &text, frame.at([x, top]), inventory::name_color(&item, items));
        }
    }

    /// Renders the unified 2-column Glass 2026 HD NPC Shop (left: searchable item list, right: cart + total + BUY/CANCEL).
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        naming: inventory::Naming,
        messages: &[String],
        font: &Font,
        pointer: ([f32; 2], bool),
        caret: bool,
        hit: Option<Hit>,
    ) {
        let frame = &self.frames[0];
        if !frame.open {
            return;
        }
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let at = |local: [f32; 2]| frame.at(local);
        let barter = matches!(self.market, Some(MarketKind::Barter | MarketKind::Expanded));
        let main_h = if frame.minimized { GLASS_HEADER_H } else { GLASS_H };

        // 1. Chamfered midnight-navy + antique-gold main panel + header tint.
        glass.tech.panel.draw(layer, frame.position, [GLASS_W, main_h]);
        layer.sprites.push((&glass.tech.header_tint, at([6.0, 4.0]), [GLASS_W - 12.0, GLASS_HEADER_H - 4.0]));
        layer.sprites.push((&glass.tech.cyan_accent, at([180.0, 0.0]), [140.0, 2.0]));

        // 2. Top-left winged shield crest + gold title banner.
        let header_title = match &self.vendor {
            Some((.., name)) if !name.is_empty() => name.to_ascii_uppercase(),
            _ if self.buying_store.is_some() => "BUYING STORE".to_owned(),
            _ if barter => "BARTER SHOP".to_owned(),
            _ if self.market == Some(MarketKind::Market) => "MARKET SHOP".to_owned(),
            _ if self.points.is_some() => "POINT SHOP".to_owned(),
            _ if self.selling => "SELL TO NPC".to_owned(),
            _ => "NPC SHOP".to_owned(),
        };
        let [b_left, b_mid, b_right] = &glass.tech.banner;
        let fitted_hdr = window::fit(font, &header_title, GLASS_W - 140.0);
        let mid_w = (font.ui_bold_width(&fitted_hdr) + 18.0).clamp(80.0, GLASS_W - 120.0);
        layer.sprites.push((b_left, at([0.0, 0.0]), b_left.size));
        layer.sprites.push((b_mid, at([b_left.size[0], 0.0]), [mid_w, b_mid.size[1]]));
        layer.sprites.push((b_right, at([b_left.size[0] + mid_w, 0.0]), b_right.size));
        let ty = ((GLASS_HEADER_H - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, fitted_hdr, at([b_left.size[0] + 4.0, ty]), crate::glass::GOLD_TEXT, true);

        // Top-right minimize (`_`) and close (`×`) buttons.
        for (rect, close, target) in [(GLASS_MIN_BTN, false, Hit::Title(0, TitleHit::Minimize)), (GLASS_CLOSE_BTN, true, Hit::Title(0, TitleHit::Close))] {
            crate::glass::draw_title_button(layer, glass, at([rect[0], rect[1]]), [rect[2], rect[3]], close, hit == Some(target));
        }

        if frame.minimized {
            return;
        }

        // 3. Center antique-gold vertical divider between Shop Items and Cart.
        layer.sprites.push((&glass.tech.rule_line, at([GLASS_SPLIT_X, 42.0]), [1.0, GLASS_H - 54.0]));
        layer.sprites.push((&glass.tech.line_gold, at([GLASS_SPLIT_X - 4.0, 42.0]), [9.0, 1.0]));
        layer.sprites.push((&glass.tech.line_gold, at([GLASS_SPLIT_X - 4.0, GLASS_H - 12.0]), [9.0, 1.0]));

        // 4. Left column header (`SHOP ITEMS` / `YOUR ITEMS` / `WANTED ITEMS`).
        let left_title = if self.buying_store.is_some() {
            "WANTED ITEMS"
        } else if self.selling {
            "YOUR ITEMS"
        } else {
            "SHOP ITEMS"
        };
        layer.sprites.push((&glass.tech.icon_guild, at([GLASS_GOODS_X, 46.0]), [12.0, 12.0]));
        crate::glass::shadowed(layer, left_title.to_owned(), at([GLASS_GOODS_X + 18.0, 45.0]), crate::glass::GOLD_TEXT, true);

        // Live Search bar (`Search items...`).
        let [search, clear] = self.search_rects();
        let search_tile = if self.typing { &glass.slot_cyan } else { &glass.slot };
        search_tile.draw(layer, at([search[0], search[1]]), [search[2], search[3]]);
        layer.sprites.push((&glass.tech.icon_search, at([search[0] + 8.0, search[1] + 6.0]), [14.0, 14.0]));
        let sx = search[0] + 28.0;
        let sy = search[1] + ((search[3] - font.line_height()) * 0.5).floor();
        if self.search.is_empty() && !self.typing {
            crate::glass::shadowed(layer, "Search items...".to_owned(), at([sx, sy]), crate::glass::MUTED, false);
        } else {
            let shown_q = window::fit(font, &self.search, search[2] - 52.0);
            let qw = font.width(&shown_q);
            crate::glass::shadowed(layer, shown_q, at([sx, sy]), crate::glass::TEXT, false);
            if self.typing && caret {
                layer.sprites.push((&glass.tech.line_cyan, at([sx + qw + 1.0, search[1] + 5.0]), [1.5, 16.0]));
            }
            if !self.search.is_empty() {
                let clr_hov = hit == Some(Hit::SearchClear);
                let cx = clear[0] + ((clear[2] - font.width("×")) * 0.5).floor();
                let cy = clear[1] + ((clear[3] - font.line_height()) * 0.5).floor();
                crate::glass::shadowed(layer, "×".to_owned(), at([cx, cy]), if clr_hov { crate::glass::GOLD_TEXT } else { crate::glass::MUTED }, true);
            }
        }
        if self.has_kinds() {
            for (kind, label) in KINDS.into_iter().enumerate() {
                let [x, y, w, h] = Self::kind_rect(kind);
                let (open, hovered) = (self.kind == kind, hit == Some(Hit::Kind(kind)));
                let (skin, color) = match (open, hovered) {
                    (true, _) => (&glass.tech.btn_primary[usize::from(hovered)], crate::glass::TEXT),
                    (false, true) => (&glass.tech.tab_gold, crate::glass::GOLD_TEXT),
                    (false, false) => (&glass.tech.tab_dark, crate::glass::MUTED),
                };
                skin.draw(layer, at([x, y]), [w, h]);
                crate::glass::shadowed(layer, label.to_owned(), crate::glass::centred_text(font, at([x, y]), [w, h], label, open), color, open);
            }
        }

        // 5. Left column item rows (8 sleek chamfered rounded rows with icon slot, bold white name, gold price).
        let goods = self.rows(0);
        let goods_scroll = self.first_row(0);
        let unit = self.units().0;
        if goods.is_empty() {
            let empty_msg = if self.search.is_empty() && self.kind == 0 { "No items available." } else { "No matching items." };
            let ex = GLASS_GOODS_X + ((GLASS_GOODS_W - font.width(empty_msg)) * 0.5).floor();
            crate::glass::shadowed(layer, empty_msg.to_owned(), at([ex, GLASS_GOODS_Y + 60.0]), crate::glass::MUTED, false);
        }
        for (slot, &(offer_index, amount)) in goods.iter().skip(goods_scroll).take(GLASS_GOODS_ROWS).enumerate() {
            let ry = GLASS_GOODS_Y + slot as f32 * GLASS_GOODS_STEP;
            let offer = &self.offers[offer_index];
            let is_sel = self.selected[0] == Some(offer_index);
            let is_hov = hit == Some(Hit::Row(0, offer_index));
            let row_bg = if is_sel {
                &glass.slot_cyan
            } else if is_hov {
                &glass.slot_hover
            } else {
                &glass.tech.row_bar
            };
            row_bg.draw(layer, at([GLASS_GOODS_X, ry]), [GLASS_GOODS_W, GLASS_GOODS_ROW_H]);

            // Icon inside a subtle 26×26 slot tile.
            let slot_at = [GLASS_GOODS_X + 3.0, ry + 2.0];
            glass.slot.draw(layer, at(slot_at), [26.0, 26.0]);
            if let Some(icon) = items.get(&offer.item).and_then(|info| icons.get(&inventory::icon_path(info, offer.identified))).and_then(Option::as_ref) {
                layer.sprites.push((icon, at([slot_at[0] + 1.0, slot_at[1] + 1.0]), [24.0, 24.0]));
            }
            if let Some(count) = self.icon_count(0, offer_index, amount) {
                let ctext = count.to_string();
                let cx = slot_at[0] + (25.0 - font.width(&ctext)).max(1.0);
                crate::glass::shadowed(layer, ctext, at([cx, slot_at[1] + 12.0]), crate::glass::TEXT, false);
            }
            if let Some(grade) = offer.whole.as_ref().and_then(|item| assets.grades.get(usize::from(item.grade).wrapping_sub(1))) {
                layer.sprites.push((grade, at([slot_at[0] + 1.0, slot_at[1] + 13.0]), grade.size));
            }

            let name = offer.name(items, naming, messages);
            let text_y = ry + ((GLASS_GOODS_ROW_H - font.line_height()) * 0.5).floor();
            let name_x = GLASS_GOODS_X + 36.0;
            if let (Some(MarketKind::Barter), Some(&(cost, each))) = (self.market, offer.costs.first()) {
                let cost_str = if each > 0 { format!("×{each}") } else { String::new() };
                let cw = font.width(&cost_str);
                let avail_name = (GLASS_GOODS_W - 44.0 - cw - 34.0).max(60.0);
                crate::glass::shadowed(layer, crate::glass::fit_bold(font, &name, avail_name), at([name_x, text_y]), crate::glass::TEXT, true);
                if let Some(cicon) = items.get(&cost).and_then(|info| icons.get(&inventory::icon_path(info, true))).and_then(Option::as_ref) {
                    layer.sprites.push((cicon, at([GLASS_GOODS_X + GLASS_GOODS_W - cw - 36.0, ry + 3.0]), [24.0, 24.0]));
                }
                if !cost_str.is_empty() {
                    crate::glass::shadowed(layer, cost_str, at([GLASS_GOODS_X + GLASS_GOODS_W - cw - 8.0, text_y]), [0xF6, 0xD2, 0x7A], false);
                }
            } else if barter {
                let costs = self.costs_text(items, messages, &[(offer_index, 1)]);
                crate::glass::shadowed(layer, crate::glass::fit_bold(font, &name, GLASS_GOODS_W - 48.0), at([name_x, ry + 2.0]), crate::glass::TEXT, true);
                crate::glass::shadowed(layer, window::fit(font, &costs, GLASS_GOODS_W - 48.0), at([name_x, ry + 15.0]), [0xF6, 0xD2, 0x7A], false);
            } else {
                let (price_raw, _) = price_text(offer.listed, offer.price, unit);
                let price = price_raw.trim();
                let pw = font.width(price);
                let avail_name = (GLASS_GOODS_W - 48.0 - pw).max(64.0);
                let fitted_name = window::fit(font, &name, avail_name);
                crate::glass::shadowed(layer, fitted_name, at([name_x, text_y]), crate::glass::TEXT, true);
                crate::glass::shadowed(layer, price.to_owned(), at([GLASS_GOODS_X + GLASS_GOODS_W - pw - 10.0, text_y]), [0xF6, 0xD2, 0x7A], false);
            }
        }

        // Slim Glass scrollbar for Left Column.
        if goods.len() > GLASS_GOODS_ROWS {
            let track_h = GLASS_GOODS_ROWS as f32 * GLASS_GOODS_STEP - 3.0;
            layer.sprites.push((&glass.scroll_track, at([GLASS_GOODS_BAR_X + 2.0, GLASS_GOODS_Y]), [5.0, track_h]));
            let max_s = goods.len() - GLASS_GOODS_ROWS;
            let thumb_h = (track_h * (GLASS_GOODS_ROWS as f32 / goods.len() as f32)).clamp(20.0, track_h);
            let frac = if max_s > 0 { goods_scroll as f32 / max_s as f32 } else { 0.0 };
            layer.sprites.push((&glass.scroll_thumb, at([GLASS_GOODS_BAR_X + 2.0, GLASS_GOODS_Y + (track_h - thumb_h) * frac]), [5.0, thumb_h]));
        }

        // Optional Left Footer: `Toggle Item Amount` checkbox (selling to NPC), Point Shop points, or Buying Store limit.
        if self.whole_box().is_some() {
            let box_at = [GLASS_WHOLE_RECT[0], GLASS_WHOLE_RECT[1] + 2.0];
            let box_tile = if self.whole { &glass.slot_cyan } else { &glass.slot };
            box_tile.draw(layer, at(box_at), [14.0, 14.0]);
            if self.whole {
                // A picture: the fonts of a player's machine may have no tick.
                layer.sprites.push((&glass.guide.check, at([box_at[0] + 1.0, box_at[1] + 1.0]), [12.0, 12.0]));
            }
            let lbl = message(WHOLE_MESSAGE);
            let lbl = if lbl.is_empty() { "Sell Whole Stack" } else { lbl };
            crate::glass::shadowed(layer, lbl.to_owned(), at([box_at[0] + 20.0, box_at[1] - 1.0]), crate::glass::MUTED, false);
        } else if let Some(held) = &self.points {
            let text = rustnarok_client::messages::fill(message(POINTS_MESSAGE), &[&held.owner, &held.points]);
            crate::glass::shadowed(layer, window::fit(font, &text, GLASS_GOODS_W), at([GLASS_GOODS_X, 368.0]), [0x82, 0xD4, 0xFA], false);
        } else if let Some((_, _, limit)) = self.buying_store {
            let text = rustnarok_client::messages::fill(message(LIMIT_MESSAGE), &[&group(u64::from(limit))]);
            crate::glass::shadowed(layer, window::fit(font, &text, GLASS_GOODS_W), at([GLASS_GOODS_X, 368.0]), [0xF6, 0xD2, 0x7A], false);
        }

        // 6. Right column header (`BUYING ITEMS` / `SELLING ITEMS` / `EXCHANGE LIST`) + recessed Cart box.
        let right_title = if barter {
            "EXCHANGE LIST"
        } else if self.selling {
            "SELLING ITEMS"
        } else {
            "BUYING ITEMS"
        };
        layer.sprites.push((&glass.tech.icon_guild, at([GLASS_DEAL_BOX[0], 46.0]), [12.0, 12.0]));
        crate::glass::shadowed(layer, right_title.to_owned(), at([GLASS_DEAL_BOX[0] + 18.0, 45.0]), crate::glass::GOLD_TEXT, true);
        glass.slot.draw(layer, at([GLASS_DEAL_BOX[0], GLASS_DEAL_BOX[1]]), [GLASS_DEAL_BOX[2], GLASS_DEAL_BOX[3]]);

        let deal_scroll = self.first_row(1);
        let shown_deals = self.deal.len().saturating_sub(deal_scroll).min(GLASS_DEAL_ROWS);
        for (slot, &(offer_index, amount)) in self.deal.iter().skip(deal_scroll).take(GLASS_DEAL_ROWS).enumerate() {
            let place = deal_scroll + slot;
            let ry = GLASS_DEAL_Y + slot as f32 * GLASS_DEAL_STEP;
            let offer = &self.offers[offer_index];
            let is_sel = self.selected[1] == Some(place);
            let is_hov = hit == Some(Hit::Row(1, place));
            let row_bg = if is_sel {
                &glass.slot_cyan
            } else if is_hov {
                &glass.slot_hover
            } else {
                &glass.tech.row_bar
            };
            row_bg.draw(layer, at([GLASS_DEAL_X, ry]), [GLASS_DEAL_W, GLASS_DEAL_ROW_H]);

            let slot_at = [GLASS_DEAL_X + 3.0, ry + 3.0];
            glass.slot.draw(layer, at(slot_at), [26.0, 26.0]);
            if let Some(icon) = items.get(&offer.item).and_then(|info| icons.get(&inventory::icon_path(info, offer.identified))).and_then(Option::as_ref) {
                layer.sprites.push((icon, at([slot_at[0] + 1.0, slot_at[1] + 1.0]), [24.0, 24.0]));
            }
            let name = offer.name(items, naming, messages);
            let qty = format!("×{amount}");
            let qw = font.ui_bold_width(&qty).ceil();
            let nx = GLASS_DEAL_X + 34.0;
            crate::glass::shadowed(
                layer,
                crate::glass::fit_bold(font, &name, (GLASS_DEAL_W - 44.0 - qw).max(56.0)),
                at([nx, ry + 3.0]),
                crate::glass::TEXT,
                true,
            );
            crate::glass::shadowed(layer, qty, at([GLASS_DEAL_X + GLASS_DEAL_W - qw - 6.0, ry + 3.0]), [0x7E, 0xDC, 0xFF], true);
            let sub = if barter {
                self.costs_text(items, messages, &[(offer_index, amount)])
            } else {
                format!("{} {unit}", group(u64::from(offer.price) * u64::from(amount)))
            };
            crate::glass::shadowed(layer, window::fit(font, &sub, GLASS_DEAL_W - 40.0), at([nx, ry + 17.0]), [0xF6, 0xD2, 0x7A], false);
        }

        // Sleek "Empty Slot" placeholders when cart has fewer than 4 items (matches mockup).
        for slot in shown_deals..4 {
            let ry = GLASS_DEAL_Y + slot as f32 * GLASS_DEAL_STEP;
            glass.slot.draw(layer, at([GLASS_DEAL_X + 3.0, ry + 3.0]), [26.0, 26.0]);
            let ey = ry + ((GLASS_DEAL_ROW_H - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, "Empty Slot".to_owned(), at([GLASS_DEAL_X + 38.0, ey]), [0x6E, 0x7E, 0x94], false);
        }

        // Slim Glass scrollbar for Right Column cart when > 6 items.
        if self.deal.len() > GLASS_DEAL_ROWS {
            let track_h = GLASS_DEAL_ROWS as f32 * GLASS_DEAL_STEP - 3.0;
            layer.sprites.push((&glass.scroll_track, at([GLASS_DEAL_BAR_X + 2.0, GLASS_DEAL_Y]), [4.0, track_h]));
            let max_s = self.deal.len() - GLASS_DEAL_ROWS;
            let thumb_h = (track_h * (GLASS_DEAL_ROWS as f32 / self.deal.len() as f32)).clamp(18.0, track_h);
            let frac = if max_s > 0 { deal_scroll as f32 / max_s as f32 } else { 0.0 };
            layer.sprites.push((&glass.scroll_thumb, at([GLASS_DEAL_BAR_X + 2.0, GLASS_DEAL_Y + (track_h - thumb_h) * frac]), [4.0, thumb_h]));
        }

        // 7. Total line (`Total: 0 Zeny`) centered above BUY / CANCEL.
        let total_val = if barter {
            let c = self.costs_text(items, messages, &self.deal);
            if c.is_empty() { "0".to_owned() } else { window::fit(font, &c, GLASS_DEAL_BOX[2] - 46.0) }
        } else {
            format!("{} {}", group(self.total()), self.units().1)
        };
        let prefix = "Total: ";
        let total_w = font.ui_bold_width(prefix) + font.ui_bold_width(&total_val);
        let tx = GLASS_DEAL_BOX[0] + ((GLASS_DEAL_BOX[2] - total_w) * 0.5).floor().max(0.0);
        // The points held go over the total, which is red past them.
        let held = self.vp_held();
        let ty = if held.is_some() { 316.0 } else { 308.0 };
        if let Some((held, _)) = &held {
            let line = [GLASS_DEAL_BOX[0], 299.0];
            let place = crate::glass::centred_text(font, at(line), [GLASS_DEAL_BOX[2], 16.0], held, false);
            crate::glass::shadowed(layer, held.clone(), place, crate::glass::MUTED, false);
        }
        let total_color = if held.is_some_and(|(_, short)| short) { SHORT_RED } else { crate::glass::GOLD_TEXT };
        crate::glass::shadowed(layer, prefix.to_owned(), at([tx, ty]), crate::glass::TEXT, true);
        crate::glass::shadowed(layer, total_val, at([tx + font.ui_bold_width(prefix), ty]), total_color, true);

        // 8. Primary (`BUY` / `SELL` / `EXCHANGE`) + Secondary (`CANCEL`) buttons.
        let deal_lbl = if barter {
            "EXCHANGE"
        } else if self.selling {
            "SELL"
        } else {
            "BUY"
        };
        let deal_hov = hit == Some(Hit::Deal);
        glass.tech.btn_primary[usize::from(deal_hov)].draw(layer, at([GLASS_BTN_DEAL[0], GLASS_BTN_DEAL[1]]), [GLASS_BTN_DEAL[2], GLASS_BTN_DEAL[3]]);
        let dx = GLASS_BTN_DEAL[0] + ((GLASS_BTN_DEAL[2] - font.ui_bold_width(deal_lbl)) * 0.5).floor();
        let dy = GLASS_BTN_DEAL[1] + ((GLASS_BTN_DEAL[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, deal_lbl.to_owned(), at([dx, dy]), crate::glass::TEXT, true);

        let cancel_hov = hit == Some(Hit::Cancel);
        glass.tech.btn_secondary[usize::from(cancel_hov)].draw(
            layer,
            at([GLASS_BTN_CANCEL[0], GLASS_BTN_CANCEL[1]]),
            [GLASS_BTN_CANCEL[2], GLASS_BTN_CANCEL[3]],
        );
        let cx = GLASS_BTN_CANCEL[0] + ((GLASS_BTN_CANCEL[2] - font.ui_bold_width("CANCEL")) * 0.5).floor();
        let cy = GLASS_BTN_CANCEL[1] + ((GLASS_BTN_CANCEL[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, "CANCEL".to_owned(), at([cx, cy]), if cancel_hov { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, true);

        // 9. Clean floating hover tooltip over any shop or cart row.
        if let Some(Hit::Row(window, row)) = hit
            && let Some(offer) = self.offer_at(window, row)
        {
            let item = offer.described();
            let text = if self.vendor.is_some() {
                inventory::option_text(messages, &offer.name(items, naming, messages), &item)
            } else {
                let count = if window == 0 { self.left(row) } else { self.deal[row].1 };
                tooltip_text(&offer.name(items, naming, messages), offer, count, self.selling, self.units().1)
            };
            let tip_at = [pointer.0[0] + 12.0, (pointer.0[1] - 24.0).max(4.0)];
            window::tooltip(layer.window(), chrome, font, &text, tip_at, inventory::name_color(&item, items));
        }
    }

    /// The number on a row's icon: how many are in the deal, carried (selling, a vendor's shop) or left (a market, a
    /// barter with an end, or a buying store); none for 0.
    fn icon_count(&self, window: usize, offer_index: usize, amount: Option<u32>) -> Option<u32> {
        let offer = &self.offers[offer_index];
        let count = amount.or(if window != 0 {
            None
        } else if self.buying_store.is_some() || matches!(self.market, Some(MarketKind::Market | MarketKind::Barter)) {
            offer.stock
        } else if self.moves_rows() {
            Some(self.left(offer_index))
        } else if self.selling || self.vendor.is_some() {
            Some(u32::from(offer.have))
        } else {
            None
        });
        count.filter(|&count| count > 0)
    }

    /// The goods listed and the number on each one's icon (0 for none), for the test driver.
    pub fn goods(&self) -> Vec<(u32, u32)> {
        self.rows(0).into_iter().map(|(offer, _)| (self.offers[offer].item, self.icon_count(0, offer, None).unwrap_or(0))).collect()
    }

    /// Every offer's item and the price of one, as its row shows it: what the shop charges, or pays, with a discount or
    /// Overcharge applied (#1253). Also for offers all moved into the deal, which the first window no longer lists.
    pub fn prices(&self) -> Vec<(u32, u32)> {
        self.offers.iter().map(|offer| (offer.item, offer.price)).collect()
    }

    pub fn button_boxes(&self) -> Vec<(&'static str, [f32; 4])> {
        if self.is_fitting() {
            return self.fitting_boxes();
        }
        if crate::window::glass() {
            let deal = self.frames[0].at([GLASS_BTN_DEAL[0], GLASS_BTN_DEAL[1]]);
            let cancel = self.frames[0].at([GLASS_BTN_CANCEL[0], GLASS_BTN_CANCEL[1]]);
            let mut boxes = vec![
                ("shop_deal", [deal[0], deal[1], GLASS_BTN_DEAL[2], GLASS_BTN_DEAL[3]]),
                ("shop_cancel", [cancel[0], cancel[1], GLASS_BTN_CANCEL[2], GLASS_BTN_CANCEL[3]]),
            ];
            if self.whole_box().is_some() {
                let whole = self.frames[0].at([GLASS_WHOLE_RECT[0], GLASS_WHOLE_RECT[1]]);
                boxes.push(("shop_whole", [whole[0], whole[1], GLASS_WHOLE_RECT[2], GLASS_WHOLE_RECT[3]]));
            }
            if self.has_kinds() {
                let names = ["shop_kind:all", "shop_kind:use", "shop_kind:equip", "shop_kind:card", "shop_kind:etc"];
                boxes.extend(names.into_iter().enumerate().map(|(kind, name)| {
                    let [x, y, w, h] = Self::kind_rect(kind);
                    let [x, y] = self.frames[0].at([x, y]);
                    (name, [x, y, w, h])
                }));
            }
            return boxes;
        }
        let (deal, cancel) = self.deal_button(1);
        let [deal, cancel] = [self.frames[1].at(deal), self.frames[1].at(cancel)];
        let mut boxes = vec![("shop_deal", [deal[0], deal[1], BUTTON[0], BUTTON[1]]), ("shop_cancel", [cancel[0], cancel[1], BUTTON[0], BUTTON[1]])];
        if let Some([x, y]) = self.whole_box().map(|at| self.frames[0].at(at)) {
            boxes.push(("shop_whole", [x, y, WHOLE_BOX[0], WHOLE_BOX[1]]));
        }
        if self.resizable() {
            for (window, name) in ["shop_resize_0", "shop_resize_1"].into_iter().enumerate() {
                let [x, y] = self.frames[window].at([self.window_width(window) - window::GRIP, self.height(window) - window::GRIP]);
                boxes.push((name, [x, y, window::GRIP, window::GRIP]));
            }
        }
        // Each list's scroll bar while it shows: its arrows and thumb.
        let parts = [["shop_scroll_up:0", "shop_scroll_down:0", "shop_scroll_thumb:0"], ["shop_scroll_up:1", "shop_scroll_down:1", "shop_scroll_thumb:1"]];
        for (window, names) in parts.into_iter().enumerate() {
            boxes.extend(self.bar(window).boxes().into_iter().flatten().zip(names).map(|(area, name)| (name, area)));
        }
        boxes
    }

    pub fn row_boxes(&self) -> Vec<(u32, [f32; 4])> {
        if self.is_fitting() {
            return self.fitting_rows();
        }
        let first = self.first_row(0);
        if crate::window::glass() {
            return self
                .rows(0)
                .into_iter()
                .enumerate()
                .skip(first)
                .take(GLASS_GOODS_ROWS)
                .map(|(place, (offer, _))| {
                    let top = self.frames[0].at([GLASS_GOODS_X, GLASS_GOODS_Y + (place - first) as f32 * GLASS_GOODS_STEP]);
                    (self.offers[offer].item, [top[0], top[1], GLASS_GOODS_W, GLASS_GOODS_ROW_H])
                })
                .collect();
        }
        self.rows(0)
            .into_iter()
            .enumerate()
            .skip(first)
            .take(self.rows[0])
            .map(|(place, (offer, _))| {
                let top = self.frames[0].at([0.0, TITLE_HEIGHT + (place - first) as f32 * ROW]);
                (self.offers[offer].item, [top[0], top[1], self.width, ROW])
            })
            .collect()
    }
}

/// A point shop purchase's answer as a chat line: the message, and whether it went through. rathena's codes 0–8 in the
/// order of their words: done (54), no NPC (1227), the shop system (1228), weight (56), trading (1229), the item (1230),
/// too few points (1254), over 10 kinds (1813), some failed (1814); anything else "The deal has failed." (57).
pub fn point_result(result: u16) -> (usize, bool) {
    const LINES: [usize; 9] = [54, 1227, 1228, 56, 1229, 1230, 1254, 1813, 1814];
    (LINES.get(usize::from(result)).copied().unwrap_or(57), result == 0)
}

/// "Toggle Item Amount." as the player last left it ("1" ticked; off when never saved).
pub fn kept_whole(path: &std::path::Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.trim() == "1")
}

pub fn keep_whole(path: &std::path::Path, on: bool) {
    let _ = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, if on { "1" } else { "0" }));
}

/// A row tooltip's left edge for the pointer at `x` in the window: 40, then a step of 32 for each 32 px past it.
fn tip_x(x: f32) -> f32 {
    TIP_STEP[0] + TIP_STEP[1] * ((x - TIP_STEP[0]) / TIP_STEP[1]).floor()
}

/// An NPC shop row's tooltip: buying "name 1,200 Zeny" or "name 1500 -> 1,200 Zeny"; selling the count carried (or
/// in the deal) after the name, "name 5 ea 1,200 Zeny".
// ponytail: the spacing follows the random-option forms (2758–2761); those forms aren't used, offers carry no options.
fn tooltip_text(name: &str, offer: &Offer, count: u32, selling: bool, unit: &str) -> String {
    let price = group(u64::from(offer.price));
    let price = if offer.listed == 0 || offer.listed == offer.price { price } else { format!("{} -> {price}", offer.listed) };
    if selling { format!("{name} {count} ea {price} {unit}") } else { format!("{name} {price} {unit}") }
}

/// A row's unit price, " 1,234 Z", or with a discount or overcharge " 1500 -> 1,200 Z" (the original not grouped); and
/// how wide its name may be: 100 px, narrower for a longer original price. A point shop's `unit` is "Point".
fn price_text(listed: u32, price: u32, unit: &str) -> (String, f32) {
    if listed == 0 || listed == price {
        return (format!(" {} {unit}", group(u64::from(price))), 100.0);
    }
    let width = match listed.to_string().len() {
        0..=2 => 80.0,
        3 => 70.0,
        4 => 55.0,
        _ => 45.0,
    };
    (format!(" {listed} -> {} {unit}", group(u64::from(price))), width)
}

/// A number with thousands separated by commas, as the client shows prices.
pub fn group(number: u64) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// "Confirm Deal" (2326): Buy on a vendor's shop closes it and its deal waits here, the total shown, for Buy (0x0801)
/// or Cancel; either closes it.
pub struct Confirm {
    pub shop: Shop,
    pub frame: Frame,
}

pub const CONFIRM_SIZE: [f32; 2] = [300.0, 150.0];
const CONFIRM_TITLE: usize = 2326;
/// "Below is the total cost:", "<total> Zeny", "Press buy to confirm." at (10, 20 + 20k).
const CONFIRM_LINES: [usize; 3] = [2327, 2328, 2329];
/// Buy and Cancel.
const CONFIRM_BUTTONS: [[f32; 2]; 2] = [[194.0, 126.0], [239.0, 126.0]];

impl Confirm {
    // ponytail: in the middle of the screen; where the game puts it isn't known.
    pub fn new(shop: Shop, screen: [f32; 2]) -> Self {
        let mut frame = Frame::new([((screen[0] - CONFIRM_SIZE[0]) / 2.0).floor(), ((screen[1] - CONFIRM_SIZE[1]) / 2.0).floor()], CONFIRM_SIZE[0]);
        frame.open = true;
        Self { shop, frame }
    }

    /// Over the box: Some(true) on Buy, Some(false) on Cancel.
    pub fn hit(&self, cursor: [f32; 2]) -> Option<Option<bool>> {
        let local = self.frame.local(cursor, CONFIRM_SIZE[1])?;
        Some(CONFIRM_BUTTONS.iter().position(|&button| contains(button, BUTTON, local)).map(|button| button == 0))
    }

    pub fn lines(&self, messages: &[String]) -> [String; 3] {
        let message = |id: usize| messages.get(id).cloned().unwrap_or_default();
        let [cost, zeny, press] = CONFIRM_LINES;
        let unit = if self.shop.takes_vp() { self.shop.units().1.to_owned() } else { message(zeny) };
        [message(cost), format!("{} {unit}", group(self.shop.total())), message(press)]
    }

    /// Buy and Cancel on screen (for the test driver).
    pub fn button_boxes(&self) -> Vec<(&'static str, [f32; 4])> {
        ["confirm_buy", "confirm_cancel"]
            .into_iter()
            .zip(CONFIRM_BUTTONS)
            .map(|(name, place)| {
                let [x, y] = self.frame.at(place);
                (name, [x, y, BUTTON[0], BUTTON[1]])
            })
            .collect()
    }

    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: Option<&'a crate::glass::Assets>,
        messages: &[String],
        font: &Font,
        pointer: ([f32; 2], bool),
    ) {
        let frame = &self.frame;
        if let Some(glass) = glass {
            let [width, height] = CONFIRM_SIZE;
            glass.tech.panel.draw(layer, frame.position, [width, height]);
            layer.sprites.push((&glass.tech.header_tint, frame.at([6.0, 4.0]), [width - 12.0, 26.0]));
            let title = messages.get(CONFIRM_TITLE).cloned().unwrap_or_else(|| "Confirm Deal".to_owned());
            crate::glass::shadowed(layer, title, frame.at([14.0, 8.0]), crate::glass::GOLD_TEXT, true);
            layer.sprites.push((&glass.divider, frame.at([12.0, 30.0]), [width - 24.0, 1.0]));
            for (row, line) in self.lines(messages).into_iter().enumerate() {
                let col = if row == 1 { crate::glass::GOLD_TEXT } else { crate::glass::TEXT };
                crate::glass::shadowed(layer, line, frame.at([16.0, 42.0 + 22.0 * row as f32]), col, row == 1);
            }
            let hit = self.hit(pointer.0).flatten();
            for (place, buy, label) in [(CONFIRM_BUTTONS[0], true, "BUY"), (CONFIRM_BUTTONS[1], false, "CANCEL")] {
                let hov = hit == Some(buy);
                let btn = if buy { &glass.tech.btn_primary[usize::from(hov)] } else { &glass.tech.btn_secondary[usize::from(hov)] };
                btn.draw(layer, frame.at(place), BUTTON);
                let lx = place[0] + ((BUTTON[0] - font.ui_bold_width(label)) * 0.5).floor();
                let ly = place[1] + ((BUTTON[1] - font.line_height()) * 0.5).floor();
                crate::glass::shadowed(layer, label.to_owned(), frame.at([lx, ly]), crate::glass::TEXT, true);
            }
            return;
        }
        frame.draw_bar(layer, chrome);
        let title = messages.get(CONFIRM_TITLE).cloned().unwrap_or_default();
        layer.texts.push((title.clone(), frame.at([17.0, 3.0]), [255; 3]));
        layer.texts.push((title, frame.at([16.0, 2.0]), [0, 0, 0]));
        let [width, height] = CONFIRM_SIZE;
        chrome.draw_body(layer, frame.position, CONFIRM_SIZE);
        chrome.draw_footer(layer, frame.at([0.0, height]), width, FOOTER);
        for (row, line) in self.lines(messages).into_iter().enumerate() {
            layer.texts.push((line, frame.at([10.0, 20.0 + 20.0 * row as f32]), [0, 0, 0]));
        }
        let hit = self.hit(pointer.0).flatten();
        for (images, place, buy) in [(&assets.buttons[0], CONFIRM_BUTTONS[0], true), (&assets.buttons[2], CONFIRM_BUTTONS[1], false)] {
            let look = if hit == Some(buy) { 1 + usize::from(pointer.1) } else { 0 };
            layer.sprites.push((&images[look], frame.at(place), BUTTON));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_heights_and_deal_buttons() {
        assert_eq!((height(8), height(3), height(4) - height(3)), (312.0, 152.0, 32.0));
        let mut shop = Shop::new(false, Vec::new());
        assert_eq!(shop.deal_button(1), ([174.0, 128.0], [219.0, 128.0]));
        // A row more on the deal window: both follow its bottom.
        shop.set_size(1, None, 4);
        assert_eq!(shop.deal_button(1), ([174.0, 160.0], [219.0, 160.0]));
    }

    #[test]
    fn the_row_tooltip_steps_with_the_pointer() {
        assert_eq!([39.0, 40.0, 71.0, 72.0, 200.0].map(tip_x), [8.0, 40.0, 40.0, 72.0, 200.0]);
    }

    #[test]
    fn the_selection_is_the_skins_colour() {
        assert_eq!(selection_color(Some([0x10, 0x20, 0x30, 0x00])), [0x10, 0x20, 0x30, 0xFF]);
        assert_eq!(selection_color(None), [0x56, 0x7F, 0xCF, 0xFF]);
    }

    #[test]
    fn an_npc_shops_places_are_kept() {
        let mut places = FIRST_PLACES;
        let mut buying = Shop::new(false, Vec::new());
        buying.frames[0].position = [10.0, 20.0];
        buying.frames[1].position = [300.0, 40.0];
        buying.keep_places(&mut places);
        assert_eq!(places, [[10.0, 20.0], [300.0, 40.0], [280.0, 280.0]]);
        // Selling keeps its own deal place and opens there; the goods where any shop's were left.
        let mut selling = Shop::new(true, Vec::new());
        selling.apply_places(&places);
        assert_eq!(selling.frames.each_ref().map(|frame| frame.position), [[10.0, 20.0], [280.0, 280.0]]);
        selling.frames[1].position = [500.0, 500.0];
        selling.keep_places(&mut places);
        assert_eq!(places[2], [500.0, 500.0]);
        // A player's shop neither keeps nor takes them.
        let mut vendor = Shop::from_vendor(1, 2, String::new(), Vec::new());
        vendor.apply_places(&places);
        assert_eq!(vendor.frames[0].position, POSITIONS[0]);
        // Saved places come back, or the first ones when off the screen.
        let screen = [1024.0, 768.0];
        assert_eq!(restored_place([100.0, 200.0], 1, screen), [100.0, 200.0]);
        assert_eq!(restored_place([900.0, 200.0], 1, screen), FIRST_PLACES[1]);
        assert_eq!(restored_place([10.0, -5.0], 0, screen), FIRST_PLACES[0]);
    }

    #[test]
    fn resizes_by_the_corner_grips() {
        // 232 to 320 asked, toward 280: 248, 280 or 312.
        assert_eq!([100.0, 248.0, 249.0, 311.0, 312.0, 400.0].map(snap_width), [248.0, 248.0, 280.0, 280.0, 312.0, 312.0]);
        let mut shop = Shop::new(false, vec![offer(501, 50, 0, 0)]);
        let grip = |shop: &Shop, window: usize| {
            let [x, y, w, h] = shop.button_boxes().into_iter().find(|(name, _)| *name == ["shop_resize_0", "shop_resize_1"][window]).unwrap().1;
            [x + w / 2.0, y + h / 2.0]
        };
        // The goods: both ways.
        let corner = grip(&shop, 0);
        assert_eq!(shop.hit(corner), Some(Hit::Resize(0)));
        assert!(shop.start_resize(corner));
        shop.drag_to([corner[0] - 40.0, corner[1] - 6.0 * ROW]);
        assert_eq!(shop.sizes(), Some((248.0, [2, 3])));
        assert!(shop.stop_resize());
        // The deal: only its height, up to 8 rows.
        let corner = grip(&shop, 1);
        assert!(shop.start_resize(corner));
        shop.drag_to([corner[0] + 100.0, corner[1] + 20.0 * ROW]);
        assert_eq!(shop.sizes(), Some((248.0, [2, MOST_ROWS])));
        shop.stop_resize();
        // A player's shop has grips but keeps nothing; its deal shows 4 rows or more.
        let mut vendor = Shop::from_vendor(1, 2, "Merchant Shop - Rndev".into(), vec![offer(501, 50, 0, 0)]);
        vendor.apply_sizes((312.0, [8, 8]));
        assert_eq!((vendor.sizes(), vendor.rows), (None, [8, 4]));
        assert!(vendor.button_boxes().iter().any(|(name, _)| *name == "shop_resize_1"));
        let corner = grip(&vendor, 1);
        assert!(vendor.start_resize(corner));
        vendor.drag_to([corner[0], corner[1] - 6.0 * ROW]);
        assert_eq!(vendor.rows, [8, 4]);
        vendor.drag_to([corner[0], corner[1] + 2.0 * ROW]);
        assert_eq!(vendor.rows, [8, 6]);
    }

    #[test]
    fn buying_from_a_player_stops_at_the_stock_30000_and_the_zeny() {
        let mut shop = Shop::from_vendor(1, 2, String::new(), vec![offer(909, 100, 5, 3), offer(1201, 1000, 1, ITEM_WEAPON)]);
        shop.zeny = 1_200;
        assert_eq!(shop.add_checked(0, 6), Some((OVER_STOCK, Some(5))));
        assert_eq!(shop.add_checked(0, 2), None);
        assert_eq!(shop.add_checked(0, 4), Some((OVER_STOCK, Some(5))), "what's in the deal counts");
        // Equipment goes straight in, once.
        assert_eq!(shop.drop_offer(1), None);
        assert_eq!(shop.deal, [(0, 2), (1, 1)]);
        assert_eq!(shop.add_checked(1, 1), Some((OVER_STOCK, Some(1))));
        assert_eq!(shop.add_checked(0, 1), Some((NOT_ENOUGH_ZENY, None)), "1,200 carried, 1,200 in the deal");
        let mut big = Shop::from_vendor(1, 2, String::new(), vec![offer(909, 1, 40_000, 3)]);
        assert_eq!(big.add_checked(0, 30_001), Some((OVER_30000, Some(30_000))));
    }

    #[test]
    fn describes_an_offer_with_its_cards_and_options() {
        let plain = offer(1201, 50, 0, ITEM_WEAPON);
        assert_eq!((plain.described().id, plain.described().options.len()), (1201, 0));
        let option = rustnarok_client::net::ItemOption { id: 3, value: 2, param: 0 };
        let whole = InventoryItem { id: 1201, cards: [4001, 0, 0, 0], options: vec![option], identified: true, ..Default::default() };
        let vended = Offer { whole: Some(whole.clone()), ..plain };
        assert_eq!(vended.described(), whole);
    }

    fn offer(item: u32, price: u32, have: u16, kind: u8) -> Offer {
        Offer { item, price, index: 2, have, kind, identified: true, ..Offer::default() }
    }

    #[test]
    fn a_point_shop_spends_points_and_takes_ten_kinds() {
        let goods = (0..12).map(|item| offer(50_100 + item, 2, 0, 2)).collect();
        let mut shop = Shop::new(false, goods);
        shop.points = Some(Points { points: 26, free: 0, owner: "Me".into() });
        // No more than the points held (the zeny carried doesn't count).
        shop.zeny = 0;
        assert_eq!(shop.add_checked(0, 14), Some((NOT_ENOUGH_POINTS, None)));
        assert_eq!(shop.add_checked(0, 3), None);
        // Ten kinds at most; more of one already in is fine.
        for row in 1..10 {
            assert_eq!(shop.add_checked(row, 1), None);
        }
        assert_eq!(shop.add_checked(10, 1), Some((TOO_MANY_KINDS, None)));
        assert_eq!(shop.add_checked(0, 1), None);
        assert_eq!((shop.deal.len(), shop.total()), (10, 26));
        assert_eq!(shop.add_checked(1, 1), Some((NOT_ENOUGH_POINTS, None)));
        assert_eq!(shop.units(), ("Point", "Point"));
        assert_eq!(Shop::new(false, Vec::new()).units(), ("Z", "Zeny"));
        // The answers: done, too few points, over 10 kinds, and an unknown one.
        assert_eq!([0, 6, 7, 99].map(point_result), [(54, true), (1254, false), (1813, false), (57, false)]);
    }

    #[test]
    fn prices_are_what_the_rows_show_also_once_all_are_in_the_deal() {
        // Selling with Overcharge: the shop lists 3 and 5 Zeny and pays 3 and 6.
        let overcharged = Offer { listed: 5, ..offer(501, 6, 3, 0) };
        let mut shop = Shop::new(true, vec![offer(909, 3, 10, 3), overcharged]);
        assert_eq!(shop.prices(), [(909, 3), (501, 6)]);
        // Every Red Potion into the deal: the first window no longer lists it, its price is still there.
        shop.add(1, 3);
        assert_eq!(shop.goods(), [(909, 10)]);
        assert_eq!(shop.prices(), [(909, 3), (501, 6)]);
    }

    #[test]
    fn a_vendors_deal_waits_for_confirm_deal() {
        let mut shop = Shop::new(false, vec![offer(501, 2_500_000, 3, 0)]);
        shop.vendor = Some((1, 2, "Shop".into()));
        shop.add(0, 2);
        let confirm = Confirm::new(shop, [1024.0, 768.0]);
        let messages: Vec<String> = (0..=2329).map(|id| format!("m{id}")).collect();
        assert_eq!(confirm.lines(&messages), ["m2327", "5,000,000 m2328", "m2329"]);
        let [(_, buy), (_, cancel)] = confirm.button_boxes()[..] else { panic!() };
        assert_eq!(buy, [556.0, 435.0, 42.0, 20.0]);
        assert_eq!(confirm.hit([buy[0] + 1.0, buy[1] + 1.0]), Some(Some(true)));
        assert_eq!(confirm.hit([cancel[0] + 1.0, cancel[1] + 1.0]), Some(Some(false)));
        assert_eq!(confirm.hit([buy[0] - 100.0, buy[1]]), Some(None));
        assert_eq!(confirm.hit([0.0, 0.0]), None);
    }

    #[test]
    fn makes_deals() {
        let mut shop = Shop::new(false, vec![offer(501, 50, 0, 0), offer(1201, 100, 0, ITEM_WEAPON)]);
        shop.add(0, 3);
        shop.add(0, 2);
        shop.add(1, 5);
        // Five potions; one knife however many are asked.
        assert_eq!(shop.deal, [(0, 5), (1, 1)]);
        assert_eq!(shop.total(), 350);
        let mut selling = Shop::new(true, vec![offer(909, 3, 4, 3)]);
        selling.add(0, 10);
        assert_eq!(selling.deal, [(0, 4)]);
        assert_eq!(group(1_234_567), "1,234,567");
        // A market takes no more than its stock, and what's bought leaves it.
        let mut market = Shop::new(false, vec![Offer { stock: Some(3), ..offer(1010, 200, 0, 3) }]);
        market.market = Some(MarketKind::Market);
        market.add(0, 5);
        assert_eq!(market.deal, [(0, 3)]);
        market.bought(&[(1010, 2)]);
        assert_eq!((market.offers[0].stock, market.deal.is_empty()), (Some(1), true));
        // What's left shows on the goods' icon, the amount on the deal's, and nothing once it's sold out.
        assert_eq!((market.icon_count(0, 0, None), market.icon_count(1, 0, Some(1))), (Some(1), Some(1)));
        market.offers[0].stock = Some(0);
        assert_eq!(market.icon_count(0, 0, None), None);
        // A barter shows what's left only when there's an end to it.
        let costs = vec![(6691, 50)];
        let mut barter =
            Shop::new(false, vec![Offer { stock: Some(4), costs: costs.clone(), ..offer(12345, 0, 0, 2) }, Offer { costs, ..offer(12346, 0, 0, 2) }]);
        barter.market = Some(MarketKind::Barter);
        assert_eq!((barter.icon_count(0, 0, None), barter.icon_count(0, 1, None)), (Some(4), None));
    }

    #[test]
    fn shows_unit_and_discounted_prices() {
        assert_eq!(price_text(0, 1200, "Z"), (" 1,200 Z".to_owned(), 100.0));
        assert_eq!(price_text(1200, 1200, "Z"), (" 1,200 Z".to_owned(), 100.0));
        assert_eq!(price_text(1500, 1200, "Z"), (" 1500 -> 1,200 Z".to_owned(), 55.0));
        assert_eq!(price_text(40, 30, "Z").1, 80.0);
        assert_eq!(price_text(3, 2, "Point").0, " 3 -> 2 Point");
        // An NPC shop's Buy with nothing in the deal closes it.
        let mut shop = Shop::new(false, vec![offer(501, 50, 0, 0)]);
        assert_eq!(shop.click(Hit::Deal), Some(Action::Close));
    }

    #[test]
    fn drags_in_and_out_of_the_deal() {
        let mut shop = Shop::new(false, vec![offer(501, 50, 0, 0), offer(1201, 100, 0, ITEM_WEAPON)]);
        // Buying: a potion asks how many (1 in the box); a knife goes in at once, and a second one is refused.
        assert_eq!(shop.drop_offer(0), Some(Action::Ask(0, 1)));
        assert_eq!(shop.drop_offer(1), None);
        assert_eq!(shop.drop_offer(1), Some(Action::Say(SAME_EQUIPMENT, None)));
        assert_eq!(shop.deal, [(1, 1)]);
        // Not more than the zeny carried; past 30000 of a thing it's cut, and says so.
        shop.zeny = 1_000;
        assert_eq!(shop.add_checked(0, 20), Some((NOT_ENOUGH_ZENY, None)));
        shop.zeny = u64::MAX;
        assert_eq!(shop.add_checked(0, 29_999), None);
        assert_eq!(shop.add_checked(0, 5), Some((OVER_30000, Some(30_000))));
        assert_eq!(shop.deal, [(1, 1), (0, 30_000)]);
        // Back out: one at once, more asks with the whole row in the box.
        assert_eq!(shop.drop_deal(0), None);
        assert_eq!(shop.drop_deal(0), Some(Action::AskOut(0, 30_000)));
        shop.take_out(0, 10_000);
        assert_eq!(shop.deal, [(0, 20_000)]);
        // Selling: the box holds the whole stack.
        let mut selling = Shop::new(true, vec![offer(909, 3, 40, 3)]);
        assert_eq!(selling.drop_offer(0), Some(Action::Ask(0, 40)));
    }

    #[test]
    fn says_name_and_price_over_a_row() {
        let plain = offer(501, 1200, 5, 0);
        assert_eq!(tooltip_text("Red Potion", &plain, 5, false, "Zeny"), "Red Potion 1,200 Zeny");
        let discounted = Offer { listed: 1500, ..plain.clone() };
        assert_eq!(tooltip_text("Red Potion", &discounted, 5, false, "Zeny"), "Red Potion 1500 -> 1,200 Zeny");
        assert_eq!(tooltip_text("Red Potion", &plain, 5, true, "Zeny"), "Red Potion 5 ea 1,200 Zeny");
    }

    #[test]
    fn lays_rows_out_from_the_title() {
        let mut shop = Shop::new(false, (0..10).map(|n| offer(501 + n, 50, 0, 0)).collect());
        let [x, y] = shop.frames[0].position;
        // Row r is 32 px from y 17: the band's first and last pixel.
        assert_eq!(shop.hit([x + 100.0, y + 17.0]), Some(Hit::Row(0, 0)));
        assert_eq!(shop.hit([x + 100.0, y + 48.9]), Some(Hit::Row(0, 0)));
        assert_eq!(shop.hit([x + 100.0, y + 49.0]), Some(Hit::Row(0, 1)));
        assert_eq!(shop.row_boxes()[1].1[1], y + 49.0);
        // The wheel: 3 rows a notch with 8 showing, 1 with 2.
        shop.scroll_by([x + 100.0, y + 50.0], 1);
        assert_eq!(shop.scroll[0], 2, "only 2 more than it shows");
        shop.set_size(0, None, 2);
        shop.scroll_by([x + 100.0, y + 50.0], -1);
        assert_eq!(shop.scroll[0], 1);
    }

    #[test]
    fn the_lists_have_scroll_bars_where_the_rows_dont_fit() {
        // Eight goods fit the goods' 8 rows: no bar. Ten don't: the bar at (265, 14), 10 px longer than the rows.
        assert_eq!(Shop::new(false, (0..8).map(|n| offer(501 + n, 50, 0, 0)).collect()).bar(0).boxes(), None);
        let mut shop = Shop::new(false, (0..10).map(|n| offer(501 + n, 50, 0, 0)).collect());
        let [x, y] = shop.frames[0].position;
        let bar = shop.bar(0);
        assert_eq!((bar.at, bar.height, bar.shown, bar.rows), ([x + 265.0, y + 14.0], 266.0, 8, 10));
        // Under the bar the pointer is on the window, not on a row; beside it, on the row.
        assert_eq!([shop.hit([x + 270.0, y + 60.0]), shop.hit([x + 264.0, y + 60.0])], [Some(Hit::Window(0)), Some(Hit::Row(0, 1))]);
        // The down arrow, then the thumb pulled back to the top.
        assert!(shop.press_bar([x + 270.0, y + 14.0 + 260.0]));
        assert_eq!(shop.scrolls(), [1, 0]);
        let thumb = shop.bar(0).boxes().unwrap()[2];
        assert!(shop.press_bar([thumb[0] + 5.0, thumb[1] + 5.0]));
        shop.drag_to([thumb[0] + 5.0, thumb[1] - 300.0]);
        assert_eq!(shop.scrolls(), [0, 0]);
        assert!(shop.stop_resize() && !shop.stop_resize());
        assert!(!shop.press_bar([x + 100.0, y + 60.0]));
        // The deal's bar is 18 px longer than its 3 rows, and shows once it holds a fourth.
        for row in 0..4 {
            shop.add(row, 1);
        }
        let [x, y] = shop.frames[1].position;
        let bar = shop.bar(1);
        assert_eq!((bar.at, bar.height, bar.shown, bar.rows), ([x + 265.0, y + 14.0], 114.0, 3, 4));
        assert!(shop.button_boxes().iter().any(|&(name, area)| name == "shop_scroll_down:1" && area == [x + 265.0, y + 115.0, 13.0, 13.0]));
    }

    #[test]
    fn moves_whole_stacks_with_the_box_ticked() {
        let mut shop = Shop::new(true, vec![offer(909, 3, 40, 3), offer(910, 5, 7, 3)]);
        let whole = |shop: &Shop| shop.button_boxes().into_iter().find(|(name, _)| *name == "shop_whole").map(|(_, [x, y, ..])| [x + 1.0, y + 1.0]);
        // Off at start: a drop asks, a double click does nothing.
        assert_eq!(shop.drop_offer(0), Some(Action::Ask(0, 40)));
        let corner = whole(&shop).unwrap();
        assert_eq!(shop.hit(corner), Some(Hit::Whole));
        shop.click(Hit::Whole);
        // Ticked: the stack goes in whole, by a drop or a double click, and comes back out whole.
        assert_eq!(shop.drop_offer(0), None);
        assert_eq!(shop.deal, [(0, 40)]);
        assert_eq!(shop.drop_deal(0), None);
        assert!(shop.deal.is_empty());
        shop.click(Hit::Row(0, 1));
        shop.click(Hit::Row(0, 1));
        assert_eq!(shop.deal, [(1, 7)]);
        // Buying has no box, and a double click does nothing.
        let mut buying = Shop::new(false, vec![offer(501, 50, 0, 0)]);
        assert!(whole(&buying).is_none());
        buying.click(Hit::Row(0, 0));
        assert_eq!(buying.click(Hit::Row(0, 0)), None);
        assert!(buying.deal.is_empty());
    }

    #[test]
    fn keeps_the_whole_box_for_the_next_shop() {
        let path = std::env::temp_dir().join(format!("rustnarok-shop-{}-whole", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(!kept_whole(&path), "off when never saved");
        let mut shop = Shop::new(true, vec![offer(909, 3, 40, 3)]);
        shop.click(Hit::Whole);
        keep_whole(&path, shop.whole);
        // The next shop starts ticked: a double click sells the whole stack.
        let mut next = Shop::new(true, vec![offer(909, 3, 40, 3)]);
        next.whole = kept_whole(&path);
        next.click(Hit::Row(0, 0));
        next.click(Hit::Row(0, 0));
        assert_eq!(next.deal, [(0, 40)]);
        keep_whole(&path, false);
        assert!(!kept_whole(&path));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_sold_stack_leaves_the_goods_and_comes_back() {
        let mut shop = Shop::new(true, vec![offer(909, 3, 40, 3), offer(910, 5, 7, 3)]);
        let goods = |shop: &Shop| shop.row_boxes().into_iter().map(|(item, _)| item).collect::<Vec<_>>();
        let [x, y] = shop.frames[0].position;
        shop.whole = true;
        // A double click moves the stack: its row goes, and the row under it is the next offer.
        shop.click(Hit::Row(0, 0));
        shop.click(Hit::Row(0, 0));
        assert_eq!((shop.deal.clone(), goods(&shop)), (vec![(0, 40)], vec![910]));
        assert_eq!(shop.hit([x + 100.0, y + 20.0]), Some(Hit::Row(0, 1)));
        // Out again by a double click on the deal row, by a drag back too.
        shop.click(Hit::Row(1, 0));
        shop.click(Hit::Row(1, 0));
        assert_eq!((shop.deal.is_empty(), goods(&shop)), (true, vec![909, 910]));
        assert_eq!(shop.drop_offer(1), None);
        assert_eq!(goods(&shop), [909]);
        assert_eq!(shop.drop_deal(0), None);
        assert_eq!(goods(&shop), [909, 910]);
        // Asking how many: the goods show what's left, the box is filled with it, and no more than carried goes in.
        shop.whole = false;
        assert_eq!(shop.drop_offer(0), Some(Action::Ask(0, 40)));
        assert_eq!(shop.add_checked(0, 15), None);
        assert_eq!((shop.icon_count(0, 0, None), shop.icon_count(1, 0, Some(15))), (Some(25), Some(15)));
        assert_eq!(shop.drop_offer(0), Some(Action::Ask(0, 25)));
        shop.add(0, 40);
        shop.add(0, 40);
        assert_eq!((shop.deal.clone(), goods(&shop)), (vec![(0, 40)], vec![910]), "the same stack isn't sold twice");
        shop.take_out(0, 10);
        assert_eq!((shop.icon_count(0, 0, None), goods(&shop)), (Some(10), vec![909, 910]));
        // Buying, the goods stay as they are.
        let mut buying = Shop::new(false, vec![offer(501, 50, 0, 0)]);
        buying.add(0, 3);
        assert_eq!(goods(&buying), [501]);
    }

    #[test]
    fn sells_into_buying_store() {
        let wanted = [BuyingItem { price: 10, amount: 0, kind: 3, item_id: 501 }, BuyingItem { price: 300, amount: 5, kind: 3, item_id: 909 }];
        let inv = [
            // Worn or carded stacks are ignored.
            InventoryItem { index: 2, id: 909, amount: 5, identified: true, worn: 1, ..Default::default() },
            InventoryItem { index: 3, id: 909, amount: 5, identified: true, cards: [4001, 0, 0, 0], ..Default::default() },
            InventoryItem { index: 4, id: 909, amount: 5, identified: true, ..Default::default() },
        ];
        let mut shop = Shop::new_buying_store(2000001, 42, 1000, &wanted, &inv);
        assert_eq!(shop.offers.len(), 1);
        assert_eq!((shop.offers[0].item, shop.offers[0].index, shop.offers[0].have, shop.offers[0].stock), (909, 4, 5, Some(5)));

        // Over wanted amount (6 > 5) -> 1739 with 5.
        assert_eq!(shop.add_checked(0, 6), Some((1739, Some(5))));
        assert!(shop.deal.is_empty());

        // Within wanted amount (4 <= 5), but 4 * 300 = 1200 > 1000 zeny limit -> 1740.
        assert_eq!(shop.add_checked(0, 4), Some((1740, None)));
        assert!(shop.deal.is_empty());

        // 3 * 300 = 900 <= 1000 zeny limit.
        assert_eq!(shop.add_checked(0, 3), None);
        assert_eq!(shop.deal, [(0, 3)]);
        assert_eq!(shop.total(), 900);
    }

    #[test]
    fn drags_deal_type_box_and_clicks_buttons() {
        let pos = [377.0, 480.0];
        // Buttons still press:
        assert_eq!(deal_hit(pos, false, [pos[0] + 144.0 + 5.0, pos[1] + 96.0 + 5.0]), Some(DealHit::Buy));
        assert_eq!(deal_hit(pos, false, [pos[0] + 189.0 + 5.0, pos[1] + 96.0 + 5.0]), Some(DealHit::Sell));
        assert_eq!(deal_hit(pos, false, [pos[0] + 234.0 + 5.0, pos[1] + 96.0 + 5.0]), Some(DealHit::Cancel));
        // Any other part of the body is DealHit::Body:
        assert_eq!(deal_hit(pos, false, [pos[0] + 10.0, pos[1] + 10.0]), Some(DealHit::Body));
        assert_eq!(deal_hit(pos, false, [pos[0] + 100.0, pos[1] + 50.0]), Some(DealHit::Body));
        // Outside the box:
        assert_eq!(deal_hit(pos, false, [pos[0] - 1.0, pos[1]]), None);
        assert_eq!(deal_hit(pos, false, [pos[0] + 281.0, pos[1]]), None);

        // An ordinary frame dragged by its body:
        let mut frame = Frame::new(pos, DEAL_SIZE[0]);
        frame.open = true;
        assert!(!frame.dragging());
        frame.start_drag([pos[0] + 20.0, pos[1] + 20.0]);
        assert!(frame.dragging());
        frame.drag_to([pos[0] + 70.0, pos[1] + 50.0], DEAL_SIZE[1]);
        assert_eq!(frame.position, [pos[0] + 50.0, pos[1] + 30.0]);
        assert!(frame.drop_drag());
        assert!(!frame.dragging());
    }

    #[test]
    fn filters_offers_live_by_search_query() {
        let items = HashMap::from([
            (1001, ItemInfo { name: "Abyss Magic Rune".into(), ..Default::default() }),
            (1002, ItemInfo { name: "Mana Ring".into(), ..Default::default() }),
            (1003, ItemInfo { name: "Chaotic Magic Essence".into(), ..Default::default() }),
        ]);
        let cards = inventory::CardNames::default();
        let makers = HashMap::new();
        let naming = (&cards, &makers);
        let mut shop = Shop::new(false, vec![offer(1001, 24_000_000, 0, 3), offer(1002, 1_800_000, 0, 4), offer(1003, 9_500_000, 0, 3)]);
        assert_eq!(shop.rows(0).len(), 3);
        shop.type_text("magic", &items, naming, &[]);
        assert_eq!(shop.rows(0), [(0, None), (2, None)]);
        shop.type_text(" essence", &items, naming, &[]);
        assert_eq!(shop.rows(0), [(2, None)]);
        shop.clear_search();
        assert_eq!(shop.rows(0).len(), 3);
    }

    #[test]
    fn selling_from_the_lists_end_keeps_its_rows_under_the_pointer() {
        crate::window::TEST_GLASS.set(true);
        let mut shop = Shop::new(true, (0..20).map(|n| offer(900 + n, 5, 7, 3)).collect());
        shop.whole = true;
        // Scrolled to the end, each stack sold makes the list shorter: what's pressed stays what's drawn.
        shop.scroll[0] = 20 - GLASS_GOODS_ROWS;
        for sold in 1..=20 {
            let row = shop.row_boxes().last().expect("a row to press").1;
            let hit = shop.hit([row[0] + 100.0, row[1] + 10.0]).unwrap();
            assert!(matches!(hit, Hit::Row(0, _)), "{sold}: {hit:?}");
            assert_eq!(shop.row_boxes().len(), GLASS_GOODS_ROWS.min(21 - sold), "no empty rows while there are more above");
            shop.click(hit);
            shop.click(hit);
            assert_eq!(shop.deal.len(), sold);
        }
        // The deal's list too, as its rows go back.
        let deal = [GLASS_DEAL_X + 50.0, GLASS_DEAL_Y + (GLASS_DEAL_ROWS - 1) as f32 * GLASS_DEAL_STEP + 10.0];
        shop.scroll[1] = shop.deal.len() - GLASS_DEAL_ROWS;
        for left in (GLASS_DEAL_ROWS..20).rev() {
            let hit = shop.hit(shop.frames[0].at(deal)).unwrap();
            assert_eq!(hit, Hit::Row(1, left));
            shop.click(hit);
            shop.click(hit);
            assert_eq!(shop.deal.len(), left);
        }
    }

    #[test]
    fn selling_lists_a_kind_of_items() {
        crate::window::TEST_GLASS.set(true);
        let mut shop = Shop::new(true, vec![offer(501, 5, 7, 0), offer(1201, 5, 1, ITEM_WEAPON), offer(4001, 5, 2, ITEM_CARD), offer(909, 5, 9, 3)]);
        let goods = |shop: &Shop| shop.row_boxes().into_iter().map(|(item, _)| item).collect::<Vec<_>>();
        let press = |shop: &mut Shop, name: &str| {
            let [x, y, w, h] = shop.button_boxes().into_iter().find(|(own, _)| *own == name).unwrap().1;
            let hit = shop.hit([x + w / 2.0, y + h / 2.0]).unwrap();
            shop.click(hit);
        };
        for (name, items) in [
            ("shop_kind:use", vec![501]),
            ("shop_kind:equip", vec![1201]),
            ("shop_kind:card", vec![4001]),
            ("shop_kind:etc", vec![909]),
            ("shop_kind:all", vec![501, 1201, 4001, 909]),
        ] {
            press(&mut shop, name);
            assert_eq!(goods(&shop), items, "{name}");
        }
        // What's in the deal stays there whatever is listed.
        shop.add(0, 7);
        press(&mut shop, "shop_kind:card");
        assert_eq!((shop.deal.clone(), goods(&shop)), (vec![(0, 7)], vec![4001]));
        // Buying has no kinds, and its search box is as wide as before.
        let buying = Shop::new(false, vec![offer(501, 50, 0, 0)]);
        assert!(!buying.button_boxes().iter().any(|(name, _)| name.starts_with("shop_kind")));
        assert_eq!(buying.search_rects()[0], GLASS_SEARCH_RECT);
    }

    #[test]
    fn the_glass_deal_box_presses_what_it_draws() {
        crate::window::TEST_GLASS.set(true);
        let pos = [300.0, 200.0];
        let [width, height] = deal_size(false);
        for (kind, [x, y, w, h]) in deal_buttons(false) {
            assert_eq!(deal_hit(pos, false, [pos[0] + x + w / 2.0, pos[1] + y + h / 2.0]), Some(kind));
            assert!(x + w <= width - 14.0 && y + h <= height - 14.0, "{kind:?} keeps off the rim");
        }
        let [minimize, close] = crate::glass::tech_title_buttons(width).map(|[x, y, ..]| [pos[0] + x + 5.0, pos[1] + y + 5.0]);
        assert_eq!([deal_hit(pos, false, minimize), deal_hit(pos, false, close)], [Some(DealHit::Minimize), Some(DealHit::Cancel)]);
        // Rolled up only its header is there, with both title buttons.
        assert_eq!([deal_hit(pos, true, minimize), deal_hit(pos, true, close)], [Some(DealHit::Minimize), Some(DealHit::Cancel)]);
        assert_eq!(deal_hit(pos, true, [pos[0] + 100.0, pos[1] + 110.0]), None);
        assert!(deal_buttons(true).is_empty());
    }
}
