//! The equipment window (Alt+Q): what the player wears on the client's slot bitmap, with the character in the middle;
//! and the titles the player's achievements gave, to wear one.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use image::imageops;
use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::net::InventoryItem;
use rustnarok_client::text::Font;

use crate::actor::{self, DAMAGE_LOOKS, Digits, Look, NO_NUMBERS};
use crate::inventory;
use crate::render::{self, Gpu, Sprite, Texture};
use crate::window::{self, Chrome, Clicks, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, contains, offset};

const WIDTH: f32 = 280.0;
/// The player's own window (equipwin_bg2.bmp's footer at the bottom, its last 7 rows cut), and another player's.
const HEIGHT: f32 = 187.0;
const OTHERS_HEIGHT: f32 = 167.0;
// ponytail: the swap view keeps its own layout and height; the game grows the window to 280×345 with the set's
// 280×179 panel at (0, 167) under the slots.
const SWAP_HEIGHT: f32 = 194.0;
/// Under the Glass skin: Vigrid TechWindow chamfered navy/gold frame with shield banner, 3 chamfered tabs,
/// wide gear cards flanking the gold-rimmed character pedestal stage, ice-blue toggle switch, and SWAP/UNEQUIP controls.
pub const GLASS_WIDTH: f32 = 538.0;
const GLASS_HEIGHT: f32 = 336.0;
const GLASS_OTHERS_HEIGHT: f32 = 298.0;
const GLASS_SWAP_HEIGHT: f32 = 336.0;
const GLASS_TAB_BAR: [f32; 4] = [16.0, 42.0, 506.0, 22.0];
const GLASS_CARD_X: [f32; 2] = [16.0, 352.0];
const GLASS_CARD_W: f32 = 170.0;
const GLASS_CARD_H: f32 = 39.0;
const GLASS_CARD_TOP: f32 = 72.0;
const GLASS_CARD_STEP: f32 = 43.0;
const GLASS_ICON_TILE: f32 = 30.0;
const GLASS_PEDESTAL: [f32; 4] = [196.0, 72.0, 146.0, 212.0];
const GLASS_PREVIEW_FEET: [f32; 2] = [269.0, 244.0];
const GLASS_AMMO: [f32; 4] = [202.0, 78.0, 30.0, 30.0];
const GLASS_CART_ITEMS: [f32; 4] = [206.0, 254.0, 46.0, 20.0];
const GLASS_DISMOUNT: [f32; 4] = [286.0, 254.0, 46.0, 20.0];
const GLASS_TITLES_WORN: [f32; 4] = [16.0, 72.0, 506.0, 28.0];
const GLASS_TITLES_LIST: [f32; 4] = [16.0, 106.0, 506.0, 178.0];
const GLASS_TITLE_ROW: f32 = 20.0;
/// The Damage tab: its left column (the directions' row, then the looks' cards two by two), the line between, and the
/// live preview's card with its stage.
const GLASS_DAMAGE_X: f32 = 16.0;
const GLASS_DAMAGE_W: f32 = 246.0;
const GLASS_SIDES_Y: f32 = 89.0;
const GLASS_SIDE_W: [f32; 4] = [70.0, 54.0, 64.0, 58.0];
const GLASS_LOOKS_Y: f32 = 138.0;
const GLASS_LOOK: [f32; 2] = [120.0, 71.0];
const GLASS_LOOK_STEP: [f32; 2] = [126.0, 77.0];
const GLASS_LIVE: [f32; 4] = [280.0, 70.0, 242.0, 216.0];
const GLASS_STAGE: [f32; 2] = [281.0, 94.0];
const GLASS_STAGE_FEET: [f32; 2] = [401.0, 214.0];
/// A preview's number starts over again this often, and shows for so many ticks of 24 ms.
const PREVIEW_EVERY: f32 = 78.0;
const PREVIEW_SHOWN: f32 = 58.0;
/// Interface pixels to a world unit in the preview.
const PREVIEW_SCALE: f32 = 2.6;
const PREVIEW_KINDS: [&str; 3] = ["HIT", "CRIT", "MISS"];
const GLASS_FOOTER_DIVIDER_Y: f32 = 291.0;
const GLASS_SHOW_BOX: [f32; 4] = [16.0, 297.0, 152.0, 26.0];
const GLASS_SWITCH_AT: [f32; 2] = [20.0, 301.0];
const GLASS_SWITCH_LABEL_X: f32 = 64.0;
const GLASS_SWAP_BTN: [f32; 4] = [348.0, 297.0, 84.0, 26.0];
const GLASS_ATTRIBUTES_BTN: [f32; 4] = [226.0, 297.0, 116.0, 26.0];
const GLASS_UNEQUIP_BTN: [f32; 4] = [438.0, 297.0, 84.0, 26.0];
const GLASS_CHANGE_BTN: [f32; 4] = [16.0, 297.0, 148.0, 26.0];
const GLASS_SLOT_TAG: [u8; 3] = [0x92, 0xA8, 0xC8];
const GLASS_SLOT_LABELS: [[[&str; 5]; 2]; 2] = [
    [["Top Head", "Low Head", "R. Hand", "Garment", "Acc. Right"], ["Mid Head", "Armor", "L. Hand", "Shoes", "Acc. Left"]],
    [
        ["Costume Top", "Costume Low", "Shadow Weapon", "Costume Robe", "Shadow Acc. R"],
        ["Costume Mid", "Shadow Armor", "Shadow Shield", "Shadow Shoes", "Shadow Acc. L"],
    ],
];
/// The slot panel, under the tab strip; the Costume tab's from 3 higher.
const PANEL_TOP: f32 = 37.0;
const PANEL_HEIGHT: f32 = 130.0;
const OWN_PANEL_HEIGHT: u32 = 150;
const COSTUME_TOP: f32 = 34.0;
/// The body's edge (bottom corners cut) and the tabs' outline, also the line on from the strip at y 34.
const EDGE: [u8; 4] = [0xC8, 0xC8, 0xC8, 0xFF];
const TAB_LINE: [u8; 4] = [0xC3, 0xC3, 0xC3, 0xFF];
/// The tab strip at (0, 17): tabs 17 tall, each its label's width + 15.
const TAB_HEIGHT: f32 = 17.0;
const TAB_PADDING: f32 = 15.0;
const ROW: f32 = 26.0;
const ICON: f32 = 24.0;
/// A slot's icon at x 6 or 251, top 38 + 26r; its name box 70 wide at x 33 or 172, two lines at most, centred on the row's
/// line box middle 47 + 26r: the glyphs sit low in their box, so their ink is centred between the row's dividers (the drag oval's top is 45 + 26r).
const ICON_X: [f32; 2] = [6.0, 251.0];
const ICON_TOP: f32 = 38.0;
const NAME_X: [f32; 2] = [33.0, 172.0];
const NAME_TOP: f32 = 45.0;
const NAME_MID: f32 = 47.0;
const NAME_BOX: f32 = 70.0;
/// The slot rows: from y 37, 26 apart, above y 165. A press takes the icon only, a hover or a right press the icon
/// and the name: x from and to, left and right.
const ROWS_TOP: f32 = 37.0;
const ROWS_END: f32 = 165.0;
const PRESS_X: [[f32; 2]; 2] = [[6.0, 30.0], [251.0, 275.0]];
const HOVER_X: [[f32; 2]; 2] = [[6.0, 106.0], [170.0, 274.0]];
/// The ammo (General, the player's own window): its icon at (115, 64), taken on 115 < x < 139, 64 < y < 88, and its
/// name under it, 40 wide.
pub(crate) const AMMO: u32 = 0x8000;
const AMMO_ICON: [f32; 2] = [115.0, 64.0];
const AMMO_NAME: [f32; 2] = [115.0, 88.0];
const AMMO_NAME_WIDTH: f32 = 40.0;
/// Where a dragged item may go: an oval (28×15) at x 4 or 248, top 45 + 26r, for each slot its location names.
const OVAL_X: [f32; 2] = [4.0, 248.0];
/// The grade's mark (12×12) under the icon's top.
const GRADE_AT: [f32; 2] = [0.0, 12.0];
/// One enchant's name colour here; more take the inventory's tiers.
const ONE_ENCHANT: [u8; 3] = [0x66, 0x99, 0x00];
/// A name's lines, this far apart.
const NAME_LINE: f32 = 12.0;
/// Where the character stands: the shadow baked into equipwin_bg.bmp.
const PREVIEW_FEET: [f32; 2] = [141.0, 149.0];
/// The slots the preview dresses from, by tab (top, mid and lower headgear, garment): General, then Costume.
const PREVIEW_SLOTS: [[u32; 4]; 2] = [[0x100, 0x200, 0x001, 0x004], [0x400, 0x800, 0x1000, 0x2000]];
/// Where it first opens.
const DEFAULT_POSITION: [f32; 2] = [185.0, 300.0];
/// General, Costume (costumes and shadow gear) and Title (the player's own window only), and their tooltips.
const TAB_LABELS: [usize; 3] = [1805, 2419, 2685];
const TAB_TOOLTIPS: [usize; 3] = [3158, 3159, 3160];
/// Tab widths until the labels are measured (`set_tab_labels`).
const TAB_WIDTHS: [f32; 3] = [60.0, 62.0, 42.0];
const TITLES_TAB: usize = 2;
/// Glass only: how damage numbers look, on the player's own window.
const DAMAGE_TAB: usize = 3;
const DAMAGE_SIDES: [&str; 4] = ["Default", "Left", "Center", "Right"];
/// "Disable Title", first in the titles' list, and the list's rows.
const NO_TITLE: usize = 2686;
const TITLE_ROW: f32 = 18.0;
/// The Title tab: white over the panel, a #646464 frame round the list, the worn title centred at y 40, the list.
const TITLES_WHITE: [f32; 4] = [1.0, 35.0, WIDTH - 2.0, 131.0];
const TITLES_FRAME: [f32; 4] = [2.0, 58.0, WIDTH - 4.0, 107.0];
const TITLES_FRAME_COLOR: [u8; 4] = [0x64, 0x64, 0x64, 0xFF];
const WORN_TITLE_TOP: f32 = 40.0;
const TITLES_LIST: [f32; 4] = [3.0, 59.0, WIDTH - 6.0, 105.0];
/// The footer on the player's own window, none of it on the Title tab: the Show Equipment box on General and the View
/// Costume box in its place on Costume (80×12 click areas), Swap and Unequip All on both, and their names.
const BOX: [f32; 2] = [10.0, 172.0];
const BOX_AREA: [f32; 2] = [80.0, 12.0];
const BOX_LABEL: [f32; 2] = [23.0, 170.0];
const SWAP: [f32; 2] = [193.0, 167.0];
const UNEQUIP: [f32; 2] = [235.0, 167.0];
const TAKE_OFF: [f32; 2] = [40.0, 20.0];
const TAKE_OFF_NAME: usize = 3955;
const SHOW_EQUIPMENT_MESSAGE: usize = 1362;
const VIEW_COSTUME_MESSAGE: usize = 4103;
// ponytail: older message tables end before 4103; the box keeps a label.
const VIEW_COSTUME_FALLBACK: &str = "View Costume";
/// What Unequip All takes off: General's gear, or Costume's costume and shadow pieces.
/// rathena's equip_pos bits. General is head, garment, accessories, armor, both hands and shoes. Costume is the
/// four costume slots and the six shadow slots. Ammunition stays on.
pub(crate) const GENERAL_PIECES: u32 = 0x3FF;
pub(crate) const COSTUME_PIECES: u32 = 0x3C00 | 0x3F_0000;
/// The middle column on General: the dismount (or cart off) button and Cart Items, with their names.
const DISMOUNT: [f32; 2] = [122.0, 127.0];
const DISMOUNT_SIZE: [f32; 2] = [36.0, 36.0];
const CART_ITEMS: [f32; 2] = [126.0, 107.0];
const CART_ITEMS_SIZE: [f32; 2] = [30.0, 20.0];
const CART_ITEMS_MESSAGE: usize = 237;
const CART_OFF_MESSAGE: usize = 223;
const DISMOUNT_BOTH_MESSAGE: usize = 3636;
/// CZ_UNINSTALLATION's kinds.
pub const UNINSTALL_DRAGON: u8 = 1;
pub const UNINSTALL_MADOGEAR: u8 = 3;
pub const UNINSTALL_MOUNT: u8 = 4;
pub const UNINSTALL_FALCON: u8 = 5;
pub const UNINSTALL_CART: u8 = 6;
/// rathena's option bits for what can be taken off, and the gryphon riders' jobs.
const OPTION_FALCON: u32 = 0x10;
const OPTION_RIDING: u32 = 0x20;
const OPTION_DRAGON: u32 = 0x8_0000 | 0x80_0000 | 0x100_0000 | 0x200_0000 | 0x400_0000;
const OPTION_MADOGEAR: u32 = 0x40_0000;
const GRYPHON_JOBS: [u16; 4] = [4082, 4083, 4110, 4281];
/// "%s's Equipment": another player's window.
const OTHERS_TITLE: usize = 1361;
const TITLE_MESSAGE: usize = 104;
/// The Swap Equipment view: its title, and the switch button's label and size.
const SWAP_TITLE: usize = 2986;
const CHANGE_LABEL: usize = 3111;
const CHANGE: [f32; 2] = [118.0, 20.0];
/// "There is no item to replace.": the switch refused for an empty set.
pub const NOTHING_TO_SWITCH: usize = 3009;
/// ALL_EQSWITCH's cooldown (skill_db.yml): rathena drops a switch asked sooner.
const SWITCH_COOLDOWN: Duration = Duration::from_secs(10);
const GREY: [u8; 3] = [0x80, 0x80, 0x80];

/// Equip location bits (rathena's equip_pos) and where each shows: column (0 left, 1 right) and row.
const SLOTS: [[(u32, usize, usize); 10]; 2] = [
    [
        (256, 0, 0), // top headgear
        (512, 1, 0), // middle headgear
        (1, 0, 1),   // lower headgear
        (16, 1, 1),  // armor
        (2, 0, 2),   // weapon
        (32, 1, 2),  // shield
        (4, 0, 3),   // garment
        (64, 1, 3),  // shoes
        (8, 0, 4),   // accessory
        (128, 1, 4), // accessory
    ],
    [
        (1024, 0, 0),    // costume top
        (2048, 1, 0),    // costume middle
        (4096, 0, 1),    // costume lower
        (65536, 1, 1),   // shadow armor
        (131072, 0, 2),  // shadow weapon
        (262144, 1, 2),  // shadow shield
        (8192, 0, 3),    // costume garment
        (524288, 1, 3),  // shadow shoes
        (1048576, 0, 4), // shadow accessory
        (2097152, 1, 4), // shadow accessory
    ],
];

/// A tab's slots as Glass has them: each one's place, its column (left, right), its row and its name.
pub(crate) fn glass_slots(tab: usize) -> impl Iterator<Item = (u32, usize, usize, &'static str)> {
    let tab = tab.min(1);
    SLOTS[tab].into_iter().map(move |(bit, column, row)| (bit, column, row, GLASS_SLOT_LABELS[tab][column][row]))
}

pub struct Assets {
    /// The one-piece title bar.
    title: Texture,
    /// The player's own panel (equipwin_bg2.bmp, cut at the window's bottom), another player's, the Costume tab's.
    panels: [Texture; 3],
    edge: Texture,
    tab_line: Texture,
    titles_frame: Texture,
    /// The Show Equipment box: off, on.
    checkbox: [Texture; 2],
    /// Swap equipment and take everything off; Take Off All pointed at and greyed.
    buttons: [Texture; 2],
    take_off_hover: Texture,
    take_off_greyed: Texture,
    /// The dismount button, and Cart Items: off, on.
    dismount: Texture,
    cart_items: [Texture; 2],
    /// The Swap Equipment view: its general and special panels (with their own strip and footer), the swap button
    /// pointed at, and the switch button: normal, pointed at, greyed.
    swap_panels: [Texture; 2],
    swap_hover: Texture,
    change: [Texture; 3],
    /// The drop oval, and the grades' marks (1 to 4).
    oval: Texture,
    grades: Vec<Option<Texture>>,
    /// Each damage look's digits.
    numbers: Vec<Option<Digits>>,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let basic = format!("{UI}basic_interface\\");
        let image = |path: String| gpu.load_texture(grf, &path, false);
        let own = render::load_image(grf, &format!("{basic}equipwin_bg2.bmp"))
            .map(|image| imageops::crop_imm(&image, 0, 0, image.width(), OWN_PANEL_HEIGHT.min(image.height())).to_image());
        Self {
            title: image(format!("{basic}titlebar_fix.bmp")),
            panels: [
                own.map_or_else(|_| gpu.solid([0xF0; 4]), |own| gpu.texture(&own, false)),
                image(format!("{basic}equipwin_bg.bmp")),
                image(format!("{basic}equipwin_special.bmp")),
            ],
            edge: gpu.solid(EDGE),
            tab_line: gpu.solid(TAB_LINE),
            titles_frame: gpu.solid(TITLES_FRAME_COLOR),
            checkbox: ["0", "1"].map(|look| image(format!("{UI}checkbox_{look}.bmp"))),
            buttons: [image(format!("{basic}btn_e_change_a.bmp")), image(format!("{basic}btn_e_off_a.bmp"))],
            take_off_hover: image(format!("{basic}btn_e_off_b.bmp")),
            take_off_greyed: image(format!("{basic}btn_e_off_c.bmp")),
            dismount: image(format!("{basic}btn_off.bmp")),
            cart_items: ["off", "on"].map(|look| image(format!("{basic}btn_items_{look}.bmp"))),
            swap_panels: ["bg2", "special"].map(|panel| image(format!("{UI}swap_equipment\\equipwin_{panel}_change.bmp"))),
            swap_hover: image(format!("{basic}btn_e_change_b.bmp")),
            change: ["normal", "over", "disable"].map(|look| image(format!("{UI}swap_equipment\\btn_change2_{look}.bmp"))),
            oval: image(format!("{basic}item_invert.bmp")),
            grades: (1..=4).map(|grade| gpu.try_load_texture(grf, &format!("{UI}grade_enchant\\grade_icon{grade}.bmp"), false).ok()).collect(),
            numbers: (0..NO_NUMBERS).map(|look| Digits::load(gpu, grf, look)).collect(),
        }
    }

    /// A look's digits, or the usual ones where the data has none of its own (or it shows none).
    pub fn digits(&self, look: u8) -> Option<&Digits> {
        self.numbers.get(usize::from(look)).and_then(Option::as_ref).or(self.numbers[0].as_ref())
    }
}

#[derive(Debug, PartialEq)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    /// A worn item's icon (or the ammo), by inventory index: presses, drags, double clicks.
    Slot(u16),
    /// A worn item's name: hovers and right presses only.
    Name(u16),
    /// The Show Equipment box and its label.
    ShowBox,
    /// The View Costume box and its label.
    ViewCostume,
    /// The dismount (or cart off) button.
    Dismount,
    /// Cart Items: the cart window.
    CartItems,
    /// A title to wear (0: none).
    WearTitle(u32),
    TakeOffAll,
    /// The Damage tab: a look, or a side the numbers fly to.
    DamageLook(u8),
    DamageSide(u8),
    /// The preview shows a hit, a critical or a miss; none starts it over.
    DamagePreview(Option<u8>),
    /// The swap button: the Swap Equipment view and back.
    Swap,
    /// Glass: the Equipment Attributes window.
    Attributes,
    /// The view's switch button.
    SwitchAll,
    Window,
}

pub struct Equipment {
    pub frame: Frame,
    tab: usize,
    clicks: Clicks,
    /// Another player's window: their name (for the title; no footer). None for the player's own.
    pub owner: Option<String>,
    /// Whether others may see what the player wears (the Show Equipment box), as the server last said.
    pub shown: bool,
    /// The titles the player's achievements gave (ID, name), and the one worn (0: none).
    pub titles: Vec<(u32, String)>,
    pub title: u32,
    /// The Swap Equipment view: the slots show the set instead of what's worn.
    pub swapping: bool,
    /// When the last switch was asked.
    switched: Option<Instant>,
    /// Each tab's width: its label's + 15.
    tab_widths: [f32; 3],
    /// Costumes show on the player's sprite (the View Costume box), as the server last said.
    // ponytail: this server's version sends no state at login, so it starts ticked.
    pub costumes_shown: bool,
    /// What was worn when Unequip All was last pressed: it stays greyed until that changes.
    unequipped: Option<Vec<(u16, u32)>>,
    /// The damage look and side in use (`set_damage`).
    damage: (u8, u8),
    /// The Damage tab's preview: what it shows (`PREVIEW_KINDS`) and since when.
    preview: (u8, Instant),
    /// The player's option bits, job and cart, for the dismount and Cart Items buttons.
    pub option: u32,
    pub job: u16,
    pub cart: bool,
}

/// Unequip All: General's request, or Costume's pieces one by one.
#[derive(Debug, PartialEq)]
pub enum UnequipAll {
    General,
    /// Costume (and shadow) pieces, one CZ_REQ_TAKEOFF_EQUIP each. PACKETVER 20230906 sends COSTUME_PIECES instead.
    Pieces(Vec<u16>),
}

/// The mount or falcon to take off, by option bits: its CZ_UNINSTALLATION kind and its line.
fn mount(option: u32, job: u16) -> Option<(u8, usize)> {
    if option & OPTION_DRAGON != 0 {
        Some((UNINSTALL_DRAGON, 1463))
    } else if option & OPTION_MADOGEAR != 0 {
        Some((UNINSTALL_MADOGEAR, 1464))
    } else if option & OPTION_RIDING != 0 {
        Some((UNINSTALL_MOUNT, if GRYPHON_JOBS.contains(&job) { 2096 } else { 442 }))
    } else if option & OPTION_FALCON != 0 {
        Some((UNINSTALL_FALCON, 441))
    } else {
        None
    }
}

/// What is worn, piece by piece.
fn worn_now(items: &[InventoryItem]) -> Vec<(u16, u32)> {
    items.iter().filter(|item| item.worn != 0).map(|item| (item.index, item.worn)).collect()
}

impl Default for Equipment {
    fn default() -> Self {
        let width = if crate::window::glass() { GLASS_WIDTH } else { WIDTH };
        Self {
            frame: Frame::new(DEFAULT_POSITION, width).collapsing(),
            tab: 0,
            clicks: Clicks::default(),
            owner: None,
            shown: false,
            titles: Vec::new(),
            title: 0,
            swapping: false,
            switched: None,
            tab_widths: TAB_WIDTHS,
            costumes_shown: true,
            unequipped: None,
            damage: (0, 0),
            preview: (0, crate::control::now()),
            option: 0,
            job: 0,
            cart: false,
        }
    }
}

/// The tabs' boxes in the window: side by side from (0, 17), each as wide as given.
fn tab_boxes(widths: &[f32]) -> Vec<[f32; 4]> {
    let mut x = 0.0;
    widths
        .iter()
        .map(|&width| {
            x += width;
            [x - width, TITLE_HEIGHT, width, TAB_HEIGHT]
        })
        .collect()
}

/// The chamfered tabs under the Glass skin: evenly divided across `GLASS_TAB_BAR` with clean gaps.
fn glass_tab_boxes(count: usize) -> Vec<[f32; 4]> {
    let count = count.max(1);
    let gap = 8.0;
    let inner_w = GLASS_TAB_BAR[2] - gap * (count - 1) as f32;
    let each = (inner_w / count as f32).floor();
    let y = GLASS_TAB_BAR[1];
    let h = GLASS_TAB_BAR[3];
    (0..count)
        .map(|i| {
            let x = GLASS_TAB_BAR[0] + i as f32 * (each + gap);
            let w = if i + 1 == count { GLASS_TAB_BAR[0] + GLASS_TAB_BAR[2] - x } else { each };
            [x, y, w, h]
        })
        .collect()
}

/// The Damage tab's boxes: a look's card, a direction's button, and under the preview its kinds and then the button that
/// starts it over.
fn glass_look_box(look: usize) -> [f32; 4] {
    let [x, y] = [look % 2, look / 2].map(|n| n as f32);
    [GLASS_DAMAGE_X + x * GLASS_LOOK_STEP[0], GLASS_LOOKS_Y + y * GLASS_LOOK_STEP[1], GLASS_LOOK[0], GLASS_LOOK[1]]
}

fn glass_side_box(side: usize) -> [f32; 4] {
    [GLASS_DAMAGE_X + GLASS_SIDE_W[..side].iter().sum::<f32>(), GLASS_SIDES_Y, GLASS_SIDE_W[side], 24.0]
}

fn glass_preview_box(kind: usize) -> [f32; 4] {
    [GLASS_LIVE[0] + 31.0 + kind as f32 * 52.0, 259.0, if kind == 3 { 24.0 } else { 48.0 }, 21.0]
}

/// Where the preview's number is from the figure's feet, `ticks` after it shows, in interface pixels, and its size.
fn preview_spot(kind: u8, side: u8, ticks: f32) -> ([f32; 2], f32) {
    let motion = match kind {
        2 => actor::miss_number(ticks),
        kind => actor::hit_number(ticks, kind == 1),
    };
    // North on the ground is up the screen, and shorter for the camera's tilt.
    let [east, north] = actor::drift_to(side, [1.0, 1.0], 0.0).map(|way| way * motion.drift * PREVIEW_SCALE);
    ([east, -motion.height * PREVIEW_SCALE - north * 0.4], motion.scale.min(2.0))
}

/// One Glass gear card's box `[x, y, w, h]` for `(column, row)`.
fn glass_card_box(column: usize, row: usize) -> [f32; 4] {
    [GLASS_CARD_X[column], GLASS_CARD_TOP + row as f32 * GLASS_CARD_STEP, GLASS_CARD_W, GLASS_CARD_H]
}

/// The icon tile `[x, y, w, h]` inside a Glass gear card (left end for col 0, right end for col 1).
fn glass_icon_box(column: usize, row: usize) -> [f32; 4] {
    let [cx, cy, cw, _] = glass_card_box(column, row);
    let ix = if column == 0 { cx + 3.0 } else { cx + cw - GLASS_ICON_TILE - 3.0 };
    [ix, cy + 3.0, GLASS_ICON_TILE, GLASS_ICON_TILE]
}

/// High-contrast worn item name colour on translucent dark glass, by enchant count.
pub fn glass_slot_name_color(item: &InventoryItem, items: &HashMap<u32, ItemInfo>) -> [u8; 3] {
    match inventory::enchants(item, items) {
        0 => crate::glass::TEXT,
        1 => [0xA8, 0xE8, 0x70],
        2 => [0x7F, 0xD4, 0xFF],
        _ => [0xFF, 0xD1, 0x80],
    }
}

/// The switch button's corner (in the swap view's footer).
// ponytail: the switch button's place isn't knowable; it takes the Show Equipment box's.
fn change_at() -> [f32; 2] {
    [6.0, PANEL_TOP + PANEL_HEIGHT + 4.0]
}

/// The slot row under a window-local y.
fn slot_row(y: f32) -> Option<usize> {
    (ROWS_TOP..ROWS_END).contains(&y).then(|| ((y - ROWS_TOP) / ROW) as usize)
}

/// Whether a window-local point is on the ammo.
fn on_ammo([x, y]: [f32; 2]) -> bool {
    x > AMMO_ICON[0] && x < AMMO_ICON[0] + ICON && y > AMMO_ICON[1] && y < AMMO_ICON[1] + ICON
}

/// A slot's tooltip corner for the window-local pointer: x 6 left, 175 right, 120 between (the ammo); y one 26 px step
/// per 24 px from y 37, plus 17 (so low in a row it lands a step lower).
fn tooltip_at([x, y]: [f32; 2]) -> [f32; 2] {
    let left = if x < 106.0 {
        6.0
    } else if x >= 170.0 {
        175.0
    } else {
        WIDTH / 2.0 - 20.0
    };
    [left, ROW * ((y - ROWS_TOP) / 24.0).floor() + 17.0]
}

/// A worn item's name colour in its box: black, or by its enchants (#669900 for one, then the inventory's tiers).
pub fn slot_name_color(item: &InventoryItem, items: &HashMap<u32, ItemInfo>) -> [u8; 3] {
    match inventory::enchants(item, items) {
        0 => [0, 0, 0],
        1 => ONE_ENCHANT,
        count => inventory::ENCHANTED[count.min(4) - 1],
    }
}

/// A worn name in its box: the first line breaks at any character, the second is cut with "..." when the rest doesn't fit.
fn name_lines(name: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let Some(cut) = name.char_indices().skip(1).find(|&(at, character)| measure(&name[..at + character.len_utf8()]) > width).map(|(at, _)| at) else {
        return vec![name.to_owned()];
    };
    let rest = name[cut..].trim_start();
    let mut second = rest.to_owned();
    if measure(rest) > width {
        while !second.is_empty() && measure(&format!("{second}...")) > width {
            second.pop();
        }
        second.push_str("...");
    }
    vec![name[..cut].to_owned(), second]
}

/// The General slots a dragged item's location (bits 0–9) names: column and row, up to three for a headgear.
fn drop_slots(location: u32) -> Vec<(usize, usize)> {
    SLOTS[0].iter().filter(|(bit, ..)| location & 0x3FF & bit != 0).map(|&(_, column, row)| (column, row)).collect()
}

impl Equipment {
    /// Another player's equipment, open, at the game's place for the screen size.
    pub fn of(name: String, screen: [f32; 2]) -> Self {
        let width = if crate::window::glass() { GLASS_WIDTH } else { WIDTH };
        // The game's place, or in the middle under Glass: its bigger window would cover the hotbar.
        let [x, y] = if crate::window::glass() {
            [(screen[0] - GLASS_WIDTH) * 0.5, (screen[1] - GLASS_OTHERS_HEIGHT) * 0.5].map(|side| side.floor().max(0.0))
        } else {
            crate::escape::menu_origin(screen)
        };
        let mut frame = Frame::new([x, y], width).collapsing();
        frame.open = true;
        Self { frame, owner: Some(name), ..Self::default() }
    }

    /// Keeps the window's frame width aligned with the active skin (280 stock, 462 under Glass).
    pub fn sync_skin(&mut self) {
        self.frame.set_width(if crate::window::glass() { GLASS_WIDTH } else { WIDTH });
    }

    /// Measures the tabs' labels: each tab is its label's width + 15.
    pub fn set_tab_labels(&mut self, messages: &[String], font: &Font) {
        self.tab_widths = TAB_LABELS.map(|id| font.width(messages.get(id).map_or("", String::as_str)) + TAB_PADDING);
    }

    pub fn height(&self) -> f32 {
        if crate::window::glass() {
            if self.frame.minimized {
                crate::glass::TECH_HEADER_H
            } else if self.swapping {
                GLASS_SWAP_HEIGHT
            } else if self.owner.is_some() {
                GLASS_OTHERS_HEIGHT
            } else {
                GLASS_HEIGHT
            }
        } else if self.frame.minimized {
            TITLE_HEIGHT
        } else if self.swapping {
            SWAP_HEIGHT
        } else if self.owner.is_some() {
            OTHERS_HEIGHT
        } else {
            HEIGHT
        }
    }

    /// Alt+Q and the basic info window's Equip button: open on General; open on another tab (or the swap view), back
    /// to General; open on General, closed.
    pub fn toggle_general(&mut self) {
        if self.frame.open && self.tab == 0 && !self.swapping {
            self.frame.open = false;
        } else {
            self.frame.open = true;
            self.tab = 0;
            self.swapping = false;
        }
    }

    /// The Handbook's Equipment button: closed when it's in view, whatever its tab, else opened. Whether it's in view now.
    pub fn toggle_shown(&mut self) -> bool {
        let show = !self.in_view();
        (self.frame.open, self.frame.minimized) = (show, false);
        show
    }

    pub fn in_view(&self) -> bool {
        self.frame.open && !self.frame.minimized
    }

    /// The item in each slot of the current tab, with the slot's place: what's worn, or the swap set's.
    fn slots<'i>(&self, items: &'i [InventoryItem]) -> impl Iterator<Item = (usize, usize, &'i InventoryItem)> {
        let swapping = self.swapping;
        let place = move |item: &InventoryItem| if swapping { item.switch } else { item.worn };
        SLOTS
            .get(self.tab)
            .into_iter()
            .flatten()
            .filter_map(move |&(location, column, row)| Some((column, row, items.iter().find(|item| place(item) & location != 0)?)))
    }

    /// Whether a switch was asked within the cooldown.
    fn cooling(&self, now: Instant) -> bool {
        self.switched.is_some_and(|at| now.duration_since(at) < SWITCH_COOLDOWN)
    }

    /// The switch button pressed: true to send the switch (the cooldown starts), false within the cooldown, and
    /// NOTHING_TO_SWITCH for an empty set.
    pub fn switch_all(&mut self, items: &[InventoryItem], now: Instant) -> Result<bool, usize> {
        if items.iter().all(|item| item.switch == 0) {
            return Err(NOTHING_TO_SWITCH);
        }
        if self.cooling(now) {
            return Ok(false);
        }
        self.switched = Some(now);
        Ok(true)
    }

    pub fn hit(&self, cursor: [f32; 2], items: &[InventoryItem]) -> Option<Hit> {
        if crate::window::glass() {
            return self.hit_glass(cursor, items);
        }
        let local = self.frame.local(cursor, self.height())?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(Hit::Title(hit));
        }
        if let Some(tab) = self.tab_at(local) {
            return Some(Hit::Tab(tab));
        }
        // The titles: "none" first, then each one.
        let [x, y, width, height] = TITLES_LIST;
        if self.tab == TITLES_TAB && contains([x, y], [width, height], local) {
            let row = ((local[1] - y) / TITLE_ROW) as usize;
            let picked = std::iter::once(0).chain(self.titles.iter().map(|(id, _)| *id)).nth(row);
            return Some(picked.map_or(Hit::Window, Hit::WearTitle));
        }
        let footer = self.owner.is_none() && self.tab < TITLES_TAB;
        if footer && contains(SWAP, TAKE_OFF, local) {
            return Some(Hit::Swap);
        }
        if self.swapping && contains(change_at(), CHANGE, local) {
            return Some(Hit::SwitchAll);
        }
        let own = footer && !self.swapping;
        if own && contains(BOX, BOX_AREA, local) {
            return Some(if self.tab == 0 { Hit::ShowBox } else { Hit::ViewCostume });
        }
        if own && contains(UNEQUIP, TAKE_OFF, local) {
            return Some(Hit::TakeOffAll);
        }
        if own && self.tab == 0 && !self.dismounts().is_empty() && contains(DISMOUNT, DISMOUNT_SIZE, local) {
            return Some(Hit::Dismount);
        }
        if own && self.tab == 0 && self.cart && contains(CART_ITEMS, CART_ITEMS_SIZE, local) {
            return Some(Hit::CartItems);
        }
        if let Some(ammo) = self.ammo(items).filter(|_| on_ammo(local)) {
            return Some(Hit::Slot(ammo.index));
        }
        let within = |[from, to]: [f32; 2]| (from..to).contains(&local[0]);
        let slot = slot_row(local[1]).and_then(|row| {
            let column = (0..2).find(|&column| within(HOVER_X[column]))?;
            let item = self.slots(items).find(|&(each, at, _)| each == column && at == row)?.2;
            Some(if within(PRESS_X[column]) { Hit::Slot(item.index) } else { Hit::Name(item.index) })
        });
        Some(slot.unwrap_or(Hit::Window))
    }

    /// Hit testing for the Glass Vigrid TechWindow equipment layout.
    fn hit_glass(&self, cursor: [f32; 2], items: &[InventoryItem]) -> Option<Hit> {
        let local = (self.frame.open && contains(self.frame.position, [GLASS_WIDTH, self.height()], cursor))
            .then(|| [cursor[0] - self.frame.position[0], cursor[1] - self.frame.position[1]])?;
        let in_box = |[x, y, w, h]: [f32; 4]| contains([x, y], [w, h], local);
        let [minimize, close] = crate::glass::tech_title_buttons(GLASS_WIDTH);
        if in_box(close) {
            return Some(Hit::Title(TitleHit::Close));
        }
        if in_box(minimize) {
            return Some(Hit::Title(TitleHit::Minimize));
        }
        if local[1] < crate::glass::TECH_HEADER_H {
            return Some(Hit::Title(TitleHit::Title));
        }
        if self.frame.minimized {
            return Some(Hit::Window);
        }
        if let Some(tab) = self.tab_at(local) {
            return Some(Hit::Tab(tab));
        }
        let [lx, ly, lw, lh] = GLASS_TITLES_LIST;
        if self.tab == TITLES_TAB && contains([lx, ly], [lw, lh], local) {
            let row = ((local[1] - ly) / GLASS_TITLE_ROW) as usize;
            let picked = std::iter::once(0).chain(self.titles.iter().map(|(id, _)| *id)).nth(row);
            return Some(picked.map_or(Hit::Window, Hit::WearTitle));
        }
        if self.tab == DAMAGE_TAB {
            let look = (0..4).find(|&look| in_box(glass_look_box(look))).map(|look| Hit::DamageLook(look as u8));
            let side = (0..4).find(|&side| in_box(glass_side_box(side))).map(|side| Hit::DamageSide(side as u8));
            let preview = (0..3).find(|&kind| in_box(glass_preview_box(kind))).map(|kind| Hit::DamagePreview(Some(kind as u8)));
            let again = in_box(glass_preview_box(3)).then_some(Hit::DamagePreview(None));
            let close = in_box(GLASS_UNEQUIP_BTN).then_some(Hit::Title(TitleHit::Close));
            return Some(look.or(side).or(preview).or(again).or(close).unwrap_or(Hit::Window));
        }
        let footer = self.owner.is_none() && self.tab < TITLES_TAB;
        if footer && in_box(GLASS_SWAP_BTN) {
            return Some(Hit::Swap);
        }
        if self.swapping && in_box(GLASS_CHANGE_BTN) {
            return Some(Hit::SwitchAll);
        }
        let own = footer && !self.swapping;
        if own && in_box(GLASS_ATTRIBUTES_BTN) {
            return Some(Hit::Attributes);
        }
        if own && in_box(GLASS_SHOW_BOX) {
            return Some(if self.tab == 0 { Hit::ShowBox } else { Hit::ViewCostume });
        }
        if own && in_box(GLASS_UNEQUIP_BTN) {
            return Some(Hit::TakeOffAll);
        }
        if own && self.tab == 0 && !self.dismounts().is_empty() && in_box(GLASS_DISMOUNT) {
            return Some(Hit::Dismount);
        }
        if own && self.tab == 0 && self.cart && in_box(GLASS_CART_ITEMS) {
            return Some(Hit::CartItems);
        }
        if let Some(ammo) = self.ammo(items).filter(|_| in_box(GLASS_AMMO)) {
            return Some(Hit::Slot(ammo.index));
        }
        for (column, row, item) in self.slots(items) {
            if in_box(glass_icon_box(column, row)) {
                return Some(Hit::Slot(item.index));
            }
            if in_box(glass_card_box(column, row)) {
                return Some(Hit::Name(item.index));
            }
        }
        Some(Hit::Window)
    }

    /// The worn ammo, shown on General in the player's own window.
    fn ammo<'i>(&self, items: &'i [InventoryItem]) -> Option<&'i InventoryItem> {
        (self.tab == 0 && self.owner.is_none() && !self.swapping).then(|| items.iter().find(|item| item.worn & AMMO != 0)).flatten()
    }

    /// Reacts to a click; returns the item double-clicked: to take off, or in the swap view to take out of the set.
    pub fn click(&mut self, hit: Hit) -> Option<u16> {
        match hit {
            Hit::Title(hit) => self.frame.click_title(hit),
            Hit::Tab(tab) => self.tab = tab,
            // Someone else's items stay on.
            Hit::Slot(index) if self.owner.is_none() => return self.clicks.double(index).then_some(index),
            Hit::DamageLook(_) | Hit::DamageSide(_) | Hit::DamagePreview(None) => self.preview.1 = crate::control::now(),
            Hit::DamagePreview(Some(kind)) => self.preview = (kind, crate::control::now()),
            // The set has no titles.
            Hit::Swap => {
                self.swapping = !self.swapping;
                self.tab = self.tab.min(self.tabs() - 1);
            }
            Hit::Slot(_)
            | Hit::Name(_)
            | Hit::ShowBox
            | Hit::ViewCostume
            | Hit::Dismount
            | Hit::CartItems
            | Hit::WearTitle(_)
            | Hit::TakeOffAll
            | Hit::SwitchAll
            | Hit::Attributes
            | Hit::Window => {}
        }
        None
    }

    /// What Unequip All takes off on the open tab: the worn pieces' indices.
    fn unequip_targets(&self, items: &[InventoryItem]) -> Vec<u16> {
        let pieces = if self.tab == 1 { COSTUME_PIECES } else { GENERAL_PIECES };
        items.iter().filter(|item| item.worn & pieces != 0).map(|item| item.index).collect()
    }

    /// Unequip All works while something on the tab is worn, and not again until what is worn changes.
    fn unequip_enabled(&self, items: &[InventoryItem]) -> bool {
        !self.unequip_targets(items).is_empty() && self.unequipped.as_ref() != Some(&worn_now(items))
    }

    /// Unequip All pressed: what to send, if it's enabled; then it greys.
    pub fn unequip_all(&mut self, items: &[InventoryItem]) -> Option<UnequipAll> {
        if !self.unequip_enabled(items) {
            return None;
        }
        self.unequipped = Some(worn_now(items));
        Some(if self.tab == 1 { UnequipAll::Pieces(self.unequip_targets(items)) } else { UnequipAll::General })
    }

    /// What the dismount button takes off, each with its line: the cart, then the mount or falcon. Empty: no button.
    pub fn dismounts(&self) -> Vec<(u8, usize)> {
        let mut found: Vec<_> = self.cart.then_some((UNINSTALL_CART, CART_OFF_MESSAGE)).into_iter().collect();
        found.extend(mount(self.option, self.job));
        found
    }

    /// The dismount button's name: the one thing it takes off, or "cart and mount" for both.
    fn dismount_name(&self) -> Option<usize> {
        match self.dismounts()[..] {
            [] => None,
            [(_, message)] => Some(message),
            _ => Some(DISMOUNT_BOTH_MESSAGE),
        }
    }

    /// The special tab (costumes and shadow gear), not the swap view.
    pub fn showing_costume(&self) -> bool {
        self.tab == 1 && !self.swapping
    }

    /// Opens the special tab.
    pub fn show_costume(&mut self) {
        self.swapping = false;
        self.tab = 1;
    }

    /// How many tabs show: the titles only on the player's own window, out of the swap view.
    fn tabs(&self) -> usize {
        match self.owner.is_none() && !self.swapping {
            true if crate::window::glass() => DAMAGE_TAB + 1,
            true => TAB_LABELS.len(),
            false => TITLES_TAB,
        }
    }

    /// The damage look and side in use, for the Damage tab. The classic skin has no such tab: it's left with the skin.
    pub fn set_damage(&mut self, look: u8, side: u8) {
        self.damage = (look, side);
        self.tab = if self.tab < self.tabs() { self.tab } else { 0 };
    }

    /// The tab under a point in the window.
    fn tab_at(&self, local: [f32; 2]) -> Option<usize> {
        let boxes = if crate::window::glass() { glass_tab_boxes(self.tabs()) } else { tab_boxes(&self.tab_widths[..self.tabs()]) };
        boxes.into_iter().position(|[x, y, width, height]| contains([x, y], [width, height], local))
    }

    /// The tabs and the titles on screen, named for scripted clicks: `equipment_tab:<n>`, `title:<id>` (0: none).
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let place = |local: [f32; 2], size: [f32; 2]| {
            let [x, y] = self.frame.at(local);
            [x, y, size[0], size[1]]
        };
        let is_glass = crate::window::glass();
        let tab_list = if is_glass { glass_tab_boxes(self.tabs()) } else { tab_boxes(&self.tab_widths[..self.tabs()]) };
        let mut boxes: Vec<_> =
            tab_list.into_iter().enumerate().map(|(tab, [x, y, width, height])| (format!("equipment_tab:{tab}"), place([x, y], [width, height]))).collect();
        let footer = self.owner.is_none() && self.tab < TITLES_TAB;
        let place_rect = |[x, y, w, h]: [f32; 4]| place([x, y], [w, h]);
        if footer {
            boxes.push(("swap".to_owned(), if is_glass { place_rect(GLASS_SWAP_BTN) } else { place(SWAP, TAKE_OFF) }));
        }
        if footer && !self.swapping {
            boxes.push(("take_off_all".to_owned(), if is_glass { place_rect(GLASS_UNEQUIP_BTN) } else { place(UNEQUIP, TAKE_OFF) }));
            boxes.push((
                if self.tab == 0 { "show_box" } else { "view_costume" }.to_owned(),
                if is_glass { place_rect(GLASS_SHOW_BOX) } else { place(BOX, BOX_AREA) },
            ));
        }
        if footer && !self.swapping && is_glass {
            boxes.push(("attributes".to_owned(), place_rect(GLASS_ATTRIBUTES_BTN)));
        }
        if footer && !self.swapping && self.tab == 0 && !self.dismounts().is_empty() {
            boxes.push(("dismount".to_owned(), if is_glass { place_rect(GLASS_DISMOUNT) } else { place(DISMOUNT, DISMOUNT_SIZE) }));
        }
        if footer && !self.swapping && self.tab == 0 && self.cart {
            boxes.push(("cart_items".to_owned(), if is_glass { place_rect(GLASS_CART_ITEMS) } else { place(CART_ITEMS, CART_ITEMS_SIZE) }));
        }
        if self.swapping {
            boxes.push(("switch_all".to_owned(), if is_glass { place_rect(GLASS_CHANGE_BTN) } else { place(change_at(), CHANGE) }));
        }
        if self.tab == DAMAGE_TAB {
            boxes.extend((0..4).map(|look| (format!("damage_look:{look}"), place_rect(glass_look_box(look)))));
            boxes.extend((0..4).map(|side| (format!("damage_side:{side}"), place_rect(glass_side_box(side)))));
            boxes.extend((0..4).map(|kind| (format!("damage_preview:{kind}"), place_rect(glass_preview_box(kind)))));
            boxes.push(("damage_close".to_owned(), place_rect(GLASS_UNEQUIP_BTN)));
        }
        if self.tab == TITLES_TAB {
            let ids = std::iter::once(0).chain(self.titles.iter().map(|(id, _)| *id));
            let ([x, y, width, height], row_h) = if is_glass { (GLASS_TITLES_LIST, GLASS_TITLE_ROW) } else { (TITLES_LIST, TITLE_ROW) };
            let rows = (height / row_h) as usize;
            boxes.extend(ids.take(rows).enumerate().map(|(row, id)| (format!("title:{id}"), place([x, y + row as f32 * row_h], [width, row_h]))));
        }
        boxes
    }

    /// Where the character preview stands on screen, while it shows.
    pub fn preview_feet(&self) -> Option<[f32; 2]> {
        let feet = match self.tab {
            DAMAGE_TAB => GLASS_STAGE_FEET,
            _ if crate::window::glass() => GLASS_PREVIEW_FEET,
            _ => PREVIEW_FEET,
        };
        (self.frame.open && !self.frame.minimized && self.tab != TITLES_TAB).then(|| self.frame.at(feet))
    }

    /// The preview's look on this tab (`preview_look`). In Glass, General and Costume show the mount too.
    pub fn preview_look(&self, base: &Look, worn: &[(u32, u16)]) -> Look {
        let mounted = crate::window::glass() && self.tab != DAMAGE_TAB;
        let option = if mounted { base.option & (crate::actor::MOUNTS | crate::actor::STATUS_LOOKS) } else { 0 };
        Look { option, ..preview_look(base, self.tab == 1, worn) }
    }

    /// Draws the window into `layer` (with the character's `preview` sprites) and the hovered slot into `tooltip`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        messages: &[String],
        font: &Font,
        cursor: [f32; 2],
        worn: &[InventoryItem],
        preview: Vec<Sprite<'a>>,
        names: (&inventory::CardNames, &HashMap<u32, Option<String>>),
        dropping: Option<u32>,
    ) {
        if !self.frame.open {
            return;
        }
        if crate::window::glass() {
            self.draw_glass(layer, tooltip, chrome, assets, glass, icons, items, messages, font, cursor, worn, preview, names, dropping);
            return;
        }
        let at = |local: [f32; 2]| self.frame.at(local);
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let title = match &self.owner {
            Some(name) => rustnarok_client::messages::fill(message(OTHERS_TITLE), &[name]),
            None if self.swapping => message(SWAP_TITLE).to_owned(),
            None => message(TITLE_MESSAGE).to_owned(),
        };
        self.frame.draw_fixed_title(layer, chrome, &assets.title, &title, cursor);
        if self.frame.minimized {
            return;
        }

        // The body: a #C8C8C8 edge with its bottom corners cut, white inside.
        let height = self.height();
        layer.sprites.push((&assets.edge, at([0.0, TITLE_HEIGHT]), [WIDTH, height - TITLE_HEIGHT - 1.0]));
        layer.sprites.push((&assets.edge, at([1.0, height - 1.0]), [WIDTH - 2.0, 1.0]));
        layer.sprites.push((&chrome.white, at([1.0, TITLE_HEIGHT]), [WIDTH - 2.0, height - 19.0]));
        // The panel and the character standing on its shadow: the player's own (its footer at the bottom), another
        // player's, and the Costume tab's over it. The swap view's pink panel comes with its own strip and footer.
        // ponytail: the view takes the window's place; whether the real one opens beside it isn't knowable.
        let swap_panel = assets.swap_panels.get(self.tab).filter(|_| self.swapping);
        if let Some(panel) = swap_panel {
            layer.sprites.push((panel, at([0.0, TITLE_HEIGHT]), panel.size));
        } else {
            let panel = &assets.panels[usize::from(self.owner.is_some())];
            layer.sprites.push((panel, at([0.0, PANEL_TOP]), panel.size));
            if self.tab == 1 {
                layer.sprites.push((&assets.panels[2], at([0.0, COSTUME_TOP]), assets.panels[2].size));
            }
        }
        // The tabs: white with a #C3C3C3 outline, the label centred; a line on from them to the right edge.
        // ponytail: the open tab is told by its black label and no line under it, so it joins the panel.
        let boxes = tab_boxes(&self.tab_widths[..self.tabs()]);
        for (tab, &[x, y, width, height]) in boxes.iter().enumerate() {
            let open = tab == self.tab;
            layer.sprites.push((&assets.tab_line, at([x, y]), [width, height + 1.0]));
            layer.sprites.push((&chrome.white, at([x + 1.0, y + 1.0]), [width - 2.0, height - if open { 0.0 } else { 1.0 }]));
            let label = window::fit(font, message(TAB_LABELS[tab]), width - 4.0);
            let left = x + ((width - font.width(&label)) / 2.0).floor();
            // A tab's tooltip shows only when it says more than the label does (a cut label), 20 px above the tab.
            let tip = message(TAB_TOOLTIPS[tab]);
            if contains(at([x, y]), [width, height], cursor) && !tip.is_empty() && tip != label {
                window::tooltip(tooltip, chrome, font, tip, at([x - 1.0, y - 20.0]), [255; 3]);
            }
            layer.texts.push((label, at([left, y + 2.0]), if open { [0, 0, 0] } else { GREY }));
        }
        let end = boxes.last().map_or(0.0, |[x, _, width, _]| x + width);
        layer.sprites.push((&assets.tab_line, at([end, TITLE_HEIGHT + TAB_HEIGHT]), [WIDTH - end, 1.0]));
        layer.sprites.extend(preview);
        // The titles: white over the panel, the worn one's name centred on top, and the list in its frame: none, then
        // each earned one; the worn one black, the others grey.
        if self.tab == TITLES_TAB {
            let [x, y, width, height] = TITLES_WHITE;
            layer.sprites.push((&chrome.white, at([x, y]), [width, height]));
            let [x, y, width, height] = TITLES_FRAME;
            for (corner, size) in
                [([x, y], [width, 1.0]), ([x, y + height - 1.0], [width, 1.0]), ([x, y], [1.0, height]), ([x + width - 1.0, y], [1.0, height])]
            {
                layer.sprites.push((&assets.titles_frame, at(corner), size));
            }
            if let Some((_, worn)) = self.titles.iter().find(|(id, _)| *id == self.title) {
                let worn = window::fit(font, worn, WIDTH - 2.0);
                layer.texts.push((worn.clone(), at([1.0 + ((WIDTH - 2.0 - font.width(&worn)) / 2.0).floor(), WORN_TITLE_TOP]), [0, 0, 0]));
            }
            let [x, y, width, height] = TITLES_LIST;
            let rows = std::iter::once((0, message(NO_TITLE).to_owned())).chain(self.titles.iter().cloned());
            for (row, (id, name)) in rows.enumerate().take((height / TITLE_ROW) as usize) {
                let color = if id == self.title { [0, 0, 0] } else { GREY };
                layer.texts.push((window::fit(font, &name, width - 10.0), at([x + 5.0, y + 2.0 + row as f32 * TITLE_ROW]), color));
            }
        }

        // While an inventory item is dragged over General: an oval on each slot it would go to, under the icons.
        if let Some(location) = dropping.filter(|_| self.tab == 0 && contains(at([0.0, 0.0]), [WIDTH, self.height()], cursor)) {
            for (column, row) in drop_slots(location) {
                layer.sprites.push((&assets.oval, at([OVAL_X[column], NAME_TOP + row as f32 * ROW]), assets.oval.size));
            }
        }
        let hovered = self.frame.local(cursor, self.height()).filter(|_| self.frame.open);
        let pointed = match hovered.and_then(|_| self.hit(cursor, worn)) {
            Some(Hit::Slot(index) | Hit::Name(index)) => Some(index),
            _ => None,
        };
        let icon = |layer: &mut Layer<'a>, item: &InventoryItem, corner: [f32; 2]| {
            if let Some(Some(icon)) = items.get(&item.id).and_then(|info| icons.get(&inventory::icon_path(info, item.identified))) {
                layer.sprites.push((icon, at(corner), icon.size));
            }
            if let Some(Some(mark)) = usize::from(item.grade).checked_sub(1).and_then(|grade| assets.grades.get(grade)) {
                layer.sprites.push((mark, at(offset(corner, GRADE_AT)), mark.size));
            }
        };
        let shown = self.slots(worn).map(|(column, row, item)| (Some((column, row)), item)).chain(self.ammo(worn).map(|item| (None, item)));
        for (place, item) in shown {
            let name = inventory::full_name(items, names.0, messages, names.1, item, false);
            match place {
                // Left-aligned in both columns, as the game's.
                Some((column, row)) => {
                    icon(layer, item, [ICON_X[column], ICON_TOP + row as f32 * ROW]);
                    let color = slot_name_color(item, items);
                    let lines = name_lines(&name, NAME_BOX, |text| font.width(text));
                    let top = NAME_MID + row as f32 * ROW - lines.len() as f32 * NAME_LINE / 2.0;
                    for (number, line) in lines.into_iter().enumerate() {
                        layer.texts.push((line, at([NAME_X[column], top + number as f32 * NAME_LINE]), color));
                    }
                }
                None => {
                    icon(layer, item, AMMO_ICON);
                    layer.texts.push((window::fit(font, &name, AMMO_NAME_WIDTH), at(AMMO_NAME), slot_name_color(item, items)));
                }
            }
            // The tooltip at its fixed place: the name with its slots, or "name: n ea." for a stack of more than one;
            // "[N Option]" with random options.
            if pointed == Some(item.index)
                && let Some(local) = hovered
            {
                let text = if item.amount > 1 {
                    inventory::hover_text(messages, &inventory::full_name(items, names.0, messages, names.1, item, false), item)
                } else {
                    inventory::option_text(messages, &inventory::full_name(items, names.0, messages, names.1, item, true), item)
                };
                window::tooltip(tooltip, chrome, font, &text, at(tooltip_at(local)), inventory::name_color(item, items));
            }
        }

        // The player's own window, off the Title tab: Swap, and in the swap view the switch button; else the box,
        // Unequip All and on General the middle buttons.
        if self.owner.is_some() || self.tab == TITLES_TAB {
            return;
        }
        let name = |tooltip: &mut Layer<'a>, place: [f32; 2], size: [f32; 2], id: usize| {
            if contains(at(place), size, cursor) {
                window::tooltip(tooltip, chrome, font, message(id), at(offset(place, [0.0, -20.0])), [255; 3]);
            }
        };
        let [swap, take_off] = &assets.buttons;
        let swap = if contains(at(SWAP), TAKE_OFF, cursor) { &assets.swap_hover } else { swap };
        layer.sprites.push((swap, at(SWAP), swap.size));
        name(tooltip, SWAP, TAKE_OFF, SWAP_TITLE);
        // The swap view: the switch button, greyed for the cooldown.
        if self.swapping {
            let [normal, over, greyed] = &assets.change;
            let pointed = contains(at(change_at()), CHANGE, cursor);
            let button = if self.cooling(crate::control::now()) {
                greyed
            } else if pointed {
                over
            } else {
                normal
            };
            layer.sprites.push((button, at(change_at()), CHANGE));
            let label = message(CHANGE_LABEL);
            let x = change_at()[0] + (CHANGE[0] - font.width(label)) / 2.0;
            layer.texts.push((label.to_owned(), at([x, change_at()[1] + 3.0]), [0, 0, 0]));
            return;
        }
        let (ticked, label) = if self.tab == 0 { (self.shown, SHOW_EQUIPMENT_MESSAGE) } else { (self.costumes_shown, VIEW_COSTUME_MESSAGE) };
        let checkbox = &assets.checkbox[usize::from(ticked)];
        layer.sprites.push((checkbox, at(BOX), checkbox.size));
        let label = match message(label) {
            "" if label == VIEW_COSTUME_MESSAGE => VIEW_COSTUME_FALLBACK,
            text => text,
        };
        layer.texts.push((label.to_owned(), at(BOX_LABEL), [0, 0, 0]));
        // Unequip All: _a, _b pointed at, _c greyed.
        let button = if !self.unequip_enabled(worn) {
            &assets.take_off_greyed
        } else if contains(at(UNEQUIP), TAKE_OFF, cursor) {
            &assets.take_off_hover
        } else {
            take_off
        };
        layer.sprites.push((button, at(UNEQUIP), TAKE_OFF));
        name(tooltip, UNEQUIP, TAKE_OFF, TAKE_OFF_NAME);
        if self.tab != 0 {
            return;
        }
        if let Some(id) = self.dismount_name() {
            layer.sprites.push((&assets.dismount, at(DISMOUNT), DISMOUNT_SIZE));
            name(tooltip, DISMOUNT, DISMOUNT_SIZE, id);
        }
        // ponytail: Cart Items shows "on" while pointed at; when the game shows which isn't known.
        if self.cart {
            let button = &assets.cart_items[usize::from(contains(at(CART_ITEMS), CART_ITEMS_SIZE, cursor))];
            layer.sprites.push((button, at(CART_ITEMS), CART_ITEMS_SIZE));
            name(tooltip, CART_ITEMS, CART_ITEMS_SIZE, CART_ITEMS_MESSAGE);
        }
    }

    /// The Damage tab: the direction the numbers fly in and a card for each look at the left, a live preview over the
    /// character at the right.
    fn draw_damage<'a>(
        &self,
        layer: &mut Layer<'a>,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        cursor: [f32; 2],
        figure: Vec<Sprite<'a>>,
    ) {
        use crate::glass::{GOLD_TEXT, MUTED, TEXT, centred_text, shadowed};
        let tech = &glass.tech;
        let at = |local: [f32; 2]| self.frame.at(local);
        let over = |[x, y, width, height]: [f32; 4]| contains(at([x, y]), [width, height], cursor);
        let middle = |texture: &Texture, [x, y, width, height]: [f32; 4]| {
            at([x + ((width - texture.size[0]) * 0.5).floor(), y + ((height - texture.size[1]) * 0.5).floor()])
        };
        let (look_now, side_now) = self.damage;
        let heading = |layer: &mut Layer<'a>, icon: &'a Texture, words: &str, y: f32| {
            layer.sprites.push((icon, at([GLASS_DAMAGE_X + 1.0, y + 1.0]), icon.size));
            shadowed(layer, words.to_owned(), at([GLASS_DAMAGE_X + 19.0, y]), GOLD_TEXT, true);
            let left = 19.0 + font.label_width(words, true).ceil() + 8.0;
            layer.sprites.push((&tech.line_gold, at([GLASS_DAMAGE_X + left, y + 7.0]), [GLASS_DAMAGE_W - left, 1.0]));
        };

        heading(layer, &tech.icon_chevrons, "DIRECTION", 70.0);
        tech.tab_dark.draw(layer, at([GLASS_DAMAGE_X, GLASS_SIDES_Y]), [GLASS_DAMAGE_W, 24.0]);
        for (side, label) in DAMAGE_SIDES.into_iter().enumerate() {
            let place = glass_side_box(side);
            let [x, y, width, height] = place;
            let (open, hovered) = (side == usize::from(side_now), over(place));
            if open {
                tech.btn_primary[usize::from(hovered)].draw(layer, at([x, y]), [width, height]);
            }
            let icon = &glass.ways[side];
            let left = x + ((width - icon.size[0] - 4.0 - font.width(label)) * 0.5).floor();
            layer.sprites.push((icon, at([left, y + ((height - icon.size[1]) * 0.5).floor()]), icon.size));
            let colour = if open {
                TEXT
            } else if hovered {
                GOLD_TEXT
            } else {
                MUTED
            };
            shadowed(layer, label.to_owned(), at([left + icon.size[0] + 4.0, y + ((height - font.line_height()) * 0.5).floor()]), colour, false);
        }

        heading(layer, &tech.icon_star, "DAMAGE SKIN", 119.0);
        for (look, (name, ..)) in DAMAGE_LOOKS.iter().enumerate() {
            let card = glass_look_box(look);
            let [x, y, width, height] = card;
            let (open, hovered) = (look == usize::from(look_now), over(card));
            let skin = if open {
                &tech.node_gold
            } else if hovered {
                &glass.slot_hover
            } else {
                &tech.row_bar
            };
            skin.draw(layer, at([x, y]), [width, height]);
            let colour = if open || hovered { TEXT } else { MUTED };
            shadowed(layer, name.to_uppercase(), at([x + 8.0, y + 5.0]), colour, true);
            if open {
                let pill = [x + width - 50.0, y + 5.0, 45.0, 16.0];
                tech.badge_green.draw(layer, at([pill[0], pill[1]]), [pill[2], pill[3]]);
                shadowed(layer, "In use".to_owned(), centred_text(font, at([pill[0], pill[1]]), [pill[2], pill[3]], "In use", false), TEXT, false);
            }
            if look == usize::from(NO_NUMBERS) {
                layer.sprites.push((&glass.eye_off, middle(&glass.eye_off, [x, y + 22.0, width, 22.0]), glass.eye_off.size));
                let place = centred_text(font, at([x, y + 47.0]), [width, 18.0], "No numbers", false);
                shadowed(layer, "No numbers".to_owned(), place, MUTED, false);
            } else if let Some(digits) = assets.digits(look as u8) {
                let centre = at([x + (width * 0.5).floor(), y + 36.0]);
                layer
                    .sprites
                    .extend(digits.place(1234, 2.0, true).into_iter().map(|(digit, corner, size)| (digit, offset(centre, corner).map(f32::floor), size)));
                layer.sprites.push((&digits.miss, middle(&digits.miss, [x, y + 49.0, width, 20.0]), digits.miss.size));
            }
        }

        layer.sprites.push((&tech.line_gold, at([271.0, 72.0]), [1.0, 212.0]));

        // The live preview.
        let [lx, ly, lw, lh] = GLASS_LIVE;
        tech.row_bar.draw(layer, at([lx, ly]), [lw, lh]);
        tech.section_bar.draw(layer, at([lx, ly]), [lw, 24.0]);
        let crest = glass.crest.as_ref().unwrap_or(&tech.icon_swords);
        layer.sprites.push((crest, at([lx + 8.0, ly + 5.0]), crest.size));
        shadowed(layer, "LIVE PREVIEW".to_owned(), at([lx + 27.0, ly + 5.0]), GOLD_TEXT, true);
        layer.sprites.push((&glass.stage, at(GLASS_STAGE), glass.stage.size));
        let (kind, since) = self.preview;
        let ticks = (crate::control::now().saturating_duration_since(since).as_secs_f32() / 0.024) % PREVIEW_EVERY;
        let spot = |ticks: f32| {
            let (way, scale) = preview_spot(kind, side_now, ticks);
            (offset(GLASS_STAGE_FEET, way), scale)
        };
        // The way the number goes, in dots.
        let numbers = look_now != NO_NUMBERS;
        if numbers {
            layer.sprites.extend((3..PREVIEW_SHOWN as usize).step_by(4).map(|tick| (&tech.line_cyan, at(spot(tick as f32).0.map(f32::floor)), [2.0, 2.0])));
        }
        layer.sprites.extend(figure);
        if let Some(digits) = assets.digits(look_now).filter(|_| numbers && ticks < PREVIEW_SHOWN) {
            let (centre, scale) = spot(ticks);
            let centre = at(centre);
            let mut put = |texture: &'a Texture, scale: f32| {
                let size = texture.size.map(|side| side * scale);
                layer.sprites.push((texture, [centre[0] - size[0] * 0.5, centre[1] - size[1] * 0.5].map(f32::floor), size));
            };
            match kind {
                1 => digits.burst.iter().for_each(|burst| put(burst, 1.0)),
                2 => put(&digits.miss, 1.0),
                _ => {}
            }
            let glyphs = match kind {
                0 => digits.place(1234, scale, true),
                1 => digits.place_critical(5678, scale),
                _ => Vec::new(),
            };
            layer.sprites.extend(glyphs.into_iter().map(|(digit, corner, size)| (digit, offset(centre, corner).map(f32::floor), size)));
        }
        for (n, label) in PREVIEW_KINDS.into_iter().enumerate() {
            let [x, y, width, height] = glass_preview_box(n);
            crate::glass::draw_label_button(layer, glass, font, at([x, y]), [width, height], label, n == usize::from(kind), true, over(glass_preview_box(n)));
        }
        let again = glass_preview_box(3);
        tech.btn_secondary[usize::from(over(again))].draw(layer, at([again[0], again[1]]), [again[2], again[3]]);
        layer.sprites.push((&tech.icon_refresh, middle(&tech.icon_refresh, again), tech.icon_refresh.size));

        layer.sprites.push((&tech.rule_line, at([16.0, GLASS_FOOTER_DIVIDER_Y]), [GLASS_WIDTH - 32.0, 1.0]));
        let note = "Changes apply at once and show only on your screen.";
        shadowed(layer, note.to_owned(), at([GLASS_DAMAGE_X + 1.0, GLASS_UNEQUIP_BTN[1] + 6.0]), MUTED, false);
        let [x, y, width, height] = GLASS_UNEQUIP_BTN;
        crate::glass::draw_label_button(layer, glass, font, at([x, y]), [width, height], "CLOSE", false, true, over(GLASS_UNEQUIP_BTN));
    }

    /// The 2026 Glass Equipment window (Konsep B: Wide Gear Cards flanking a character spotlight pedestal).
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        messages: &[String],
        font: &Font,
        cursor: [f32; 2],
        worn: &[InventoryItem],
        preview: Vec<Sprite<'a>>,
        names: (&inventory::CardNames, &HashMap<u32, Option<String>>),
        dropping: Option<u32>,
    ) {
        let at = |local: [f32; 2]| self.frame.at(local);
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let raw_title = match &self.owner {
            Some(name) => rustnarok_client::messages::fill(message(OTHERS_TITLE), &[name]),
            None if self.swapping => message(SWAP_TITLE).to_owned(),
            None => {
                let s = message(TITLE_MESSAGE);
                if s.is_empty() || s.eq_ignore_ascii_case("equip") { "EQUIPMENT".to_owned() } else { s.to_uppercase() }
            }
        };
        let title = raw_title.to_uppercase();
        let tech = &glass.tech;
        let height = self.height();
        tech.draw_frame(layer, glass, at([0.0, 0.0]), [GLASS_WIDTH, height], &title, font.width(&title), self.frame.minimized, cursor);
        if self.frame.minimized {
            return;
        }

        // Wide chamfered tabs (`GENERAL`, `COSTUME`, `TITLE`, `DAMAGE`): glowing blue-gold when active, dark navy when inactive.
        for (tab, [tx, ty, tw, th]) in glass_tab_boxes(self.tabs()).into_iter().enumerate() {
            let open = tab == self.tab;
            let hovered = contains(at([tx, ty]), [tw, th], cursor);
            if open {
                tech.btn_primary[usize::from(hovered)].draw(layer, at([tx, ty]), [tw, th]);
                // Tiny cyan accent pips at left and right ends of the active tab.
                layer.sprites.push((&tech.line_cyan, at([tx + 5.0, ty + (th * 0.5).floor() - 1.0]), [3.0, 3.0]));
                layer.sprites.push((&tech.line_cyan, at([tx + tw - 8.0, ty + (th * 0.5).floor() - 1.0]), [3.0, 3.0]));
            } else if hovered {
                tech.tab_gold.draw(layer, at([tx, ty]), [tw, th]);
            } else {
                tech.tab_dark.draw(layer, at([tx, ty]), [tw, th]);
            }
            let raw = TAB_LABELS.get(tab).map_or("", |&id| message(id));
            let fallback = ["GENERAL", "COSTUME", "TITLE", "DAMAGE"][tab];
            let label = window::fit(font, &if raw.is_empty() { fallback.to_owned() } else { raw.to_uppercase() }, tw - 22.0);
            let lx = tx + ((tw - font.label_width(&label, open)) * 0.5).floor();
            let ly = ty + ((th - font.line_height()) * 0.5).floor();
            let colour = if open {
                crate::glass::TEXT
            } else if hovered {
                crate::glass::GOLD_TEXT
            } else {
                [0xC2, 0xCE, 0xE0]
            };
            crate::glass::shadowed(layer, label, at([lx, ly]), colour, open);
            let tip = TAB_TOOLTIPS.get(tab).map_or("Damage Indicator", |&id| message(id));
            if hovered && !tip.is_empty() && tip != raw {
                window::tooltip(tooltip, chrome, font, tip, at([tx, ty - 20.0]), [255; 3]);
            }
        }

        // Title tab: worn title banner + dark glass list of earned titles.
        if self.tab == TITLES_TAB {
            let [wx, wy, ww, wh] = GLASS_TITLES_WORN;
            tech.gold_pill.draw(layer, at([wx, wy]), [ww, wh]);
            let worn_text = self.titles.iter().find(|(id, _)| *id == self.title).map_or(message(NO_TITLE), |(_, name)| name.as_str());
            let worn_fit = window::fit(font, worn_text, ww - 16.0);
            let lx = wx + ((ww - font.ui_bold_width(&worn_fit)) * 0.5).floor();
            crate::glass::shadowed(layer, worn_fit, at([lx, wy + 7.0]), crate::glass::GOLD_TEXT, true);

            let [lx, ly, lw, lh] = GLASS_TITLES_LIST;
            tech.row_bar.draw(layer, at([lx, ly]), [lw, lh]);
            let rows = std::iter::once((0, message(NO_TITLE).to_owned())).chain(self.titles.iter().cloned());
            for (row, (id, name)) in rows.enumerate().take((lh / GLASS_TITLE_ROW) as usize) {
                let ry = ly + row as f32 * GLASS_TITLE_ROW;
                let active = id == self.title;
                let hovered = contains(at([lx + 3.0, ry]), [lw - 6.0, GLASS_TITLE_ROW], cursor);
                if active || hovered {
                    glass.slot_hover.draw(layer, at([lx + 3.0, ry + 1.0]), [lw - 6.0, GLASS_TITLE_ROW - 2.0]);
                }
                let colour = if active {
                    crate::glass::GOLD_TEXT
                } else if hovered {
                    crate::glass::TEXT
                } else {
                    crate::glass::MUTED
                };
                crate::glass::shadowed(layer, window::fit(font, &name, lw - 16.0), at([lx + 10.0, ry + 3.0]), colour, active);
            }
            return;
        }

        if self.tab == DAMAGE_TAB {
            self.draw_damage(layer, assets, glass, font, cursor, preview);
            return;
        }

        // Center character spotlight stage + animated character sprites.
        let [px, py, pw, ph] = GLASS_PEDESTAL;
        layer.sprites.push((&glass.pedestal, at([px, py]), [pw, ph]));
        // A big costume reaches over the tabs and the items' names: cut to the stage.
        let [x, y] = at([px + 2.0, py + 2.0]);
        layer.clipped(Some([x, y, pw - 4.0, ph - 4.0])).sprites.extend(preview);
        layer.clipped(None);

        // Eligible drop targets while dragging an inventory item over General.
        let drop_targets = dropping.filter(|_| self.tab == 0 && contains(at([0.0, 0.0]), [GLASS_WIDTH, height], cursor)).map(drop_slots).unwrap_or_default();

        // Collect worn/swap items keyed by `(column, row)` so all 10 cards render cleanly (filled or empty).
        let mut equipped: [[Option<&InventoryItem>; 5]; 2] = [[None; 5]; 2];
        for (column, row, item) in self.slots(worn) {
            if column < 2 && row < 5 {
                equipped[column][row] = Some(item);
            }
        }
        let slot_labels = &GLASS_SLOT_LABELS[usize::from(self.tab == 1)];
        let draw_item_icon = |layer: &mut Layer<'a>, item: &InventoryItem, corner: [f32; 2]| {
            if let Some(Some(icon)) = items.get(&item.id).and_then(|info| icons.get(&inventory::icon_path(info, item.identified))) {
                layer.sprites.push((icon, at(corner), icon.size));
            }
            if let Some(Some(mark)) = usize::from(item.grade).checked_sub(1).and_then(|grade| assets.grades.get(grade)) {
                layer.sprites.push((mark, at(offset(corner, GRADE_AT)), mark.size));
            }
        };

        for column in 0..2 {
            for row in 0..5 {
                let [cx, cy, cw, ch] = glass_card_box(column, row);
                let [ix, iy, iw, ih] = glass_icon_box(column, row);
                let hovered = contains(at([cx, cy]), [cw, ch], cursor);
                let is_drop = drop_targets.contains(&(column, row));
                let card_bg = if hovered || is_drop { &glass.slot_hover } else { &tech.row_bar };
                card_bg.draw(layer, at([cx, cy]), [cw, ch]);

                let item = equipped[column][row];
                let tile_bg = if hovered || is_drop {
                    &glass.slot_hover
                } else if let Some(item) = item {
                    let ench = inventory::enchants(item, items);
                    if item.grade >= 4 || ench >= 3 {
                        &tech.node_gold
                    } else if item.grade >= 1 || ench == 2 {
                        &glass.slot_cyan
                    } else {
                        &tech.tab_dark
                    }
                } else {
                    &tech.tab_dark
                };
                tile_bg.draw(layer, at([ix, iy]), [iw, ih]);

                let tag = slot_labels[column][row];
                let text_room = cw - GLASS_ICON_TILE - 14.0;
                let text_x = |w: f32| if column == 0 { cx + GLASS_ICON_TILE + 10.0 } else { cx + cw - GLASS_ICON_TILE - 10.0 - w };
                if let Some(item) = item {
                    draw_item_icon(layer, item, [ix + 3.0, iy + 3.0]);
                    let tag_fit = window::fit(font, tag, text_room);
                    crate::glass::shadowed(layer, tag_fit.clone(), at([text_x(font.width(&tag_fit)), cy + 4.0]), GLASS_SLOT_TAG, false);
                    let full = inventory::full_name(items, names.0, messages, names.1, item, false);
                    let name_fit = window::fit(font, &full, text_room);
                    let colour = glass_slot_name_color(item, items);
                    crate::glass::shadowed(layer, name_fit.clone(), at([text_x(font.width(&name_fit)), cy + 19.0]), colour, false);
                    if hovered {
                        let text = if item.amount > 1 {
                            inventory::hover_text(messages, &full, item)
                        } else {
                            inventory::option_text(messages, &inventory::full_name(items, names.0, messages, names.1, item, true), item)
                        };
                        let tip_x = if column == 0 { cx } else { (cx + cw - font.width(&text) - 10.0).max(6.0) };
                        window::tooltip(tooltip, chrome, font, &text, at([tip_x, cy - 20.0]), inventory::name_color(item, items));
                    }
                } else {
                    let tag_fit = window::fit(font, tag, text_room);
                    crate::glass::shadowed(layer, tag_fit.clone(), at([text_x(font.width(&tag_fit)), cy + 12.0]), GLASS_SLOT_TAG, false);
                }
            }
        }

        // Ammo badge tucked at the top-left of the stage (own General tab).
        if let Some(ammo) = self.ammo(worn) {
            let [ax, ay, aw, ah] = GLASS_AMMO;
            let hovered = contains(at([ax, ay]), [aw, ah], cursor);
            (if hovered { &glass.slot_hover } else { &tech.node_gold }).draw(layer, at([ax, ay]), [aw, ah]);
            draw_item_icon(layer, ammo, [ax + 3.0, ay + 3.0]);
            if hovered {
                let full = inventory::full_name(items, names.0, messages, names.1, ammo, false);
                let text = inventory::hover_text(messages, &full, ammo);
                window::tooltip(tooltip, chrome, font, &text, at([ax, ay - 20.0]), inventory::name_color(ammo, items));
            }
        }

        // Footer bar: own window off Title tab.
        if self.owner.is_some() {
            return;
        }
        let tip_id = |tooltip: &mut Layer<'a>, [bx, by, bw, bh]: [f32; 4], id: usize| {
            let text = message(id);
            if !text.is_empty() && contains(at([bx, by]), [bw, bh], cursor) {
                window::tooltip(tooltip, chrome, font, text, at([bx, by - 20.0]), [255; 3]);
            }
        };
        layer.sprites.push((&tech.rule_line, at([16.0, GLASS_FOOTER_DIVIDER_Y]), [GLASS_WIDTH - 32.0, 1.0]));

        // Chamfered SWAP button (blue-gold primary; returns from Swap view when swapping).
        let [sx, sy, sw, sh] = GLASS_SWAP_BTN;
        let swap_hover = contains(at([sx, sy]), [sw, sh], cursor);
        if self.swapping {
            tech.gold_pill.draw(layer, at([sx, sy]), [sw, sh]);
        } else {
            tech.btn_primary[usize::from(swap_hover)].draw(layer, at([sx, sy]), [sw, sh]);
        }
        let swap_lbl = if self.swapping { "BACK" } else { "SWAP" };
        let slx = sx + ((sw - font.ui_bold_width(swap_lbl)) * 0.5).floor();
        crate::glass::shadowed(layer, swap_lbl.to_owned(), at([slx, sy + 6.0]), if self.swapping { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, true);
        tip_id(tooltip, GLASS_SWAP_BTN, SWAP_TITLE);

        if self.swapping {
            let [cx, cy, cw, ch] = GLASS_CHANGE_BTN;
            let cooling = self.cooling(crate::control::now());
            let hovered = !cooling && contains(at([cx, cy]), [cw, ch], cursor);
            if cooling {
                tech.btn_secondary[0].draw(layer, at([cx, cy]), [cw, ch]);
                layer.sprites.push((&tech.dark_veil, at([cx + 1.0, cy + 1.0]), [cw - 2.0, ch - 2.0]));
            } else {
                tech.btn_primary[usize::from(hovered)].draw(layer, at([cx, cy]), [cw, ch]);
            }
            let raw = message(CHANGE_LABEL);
            let label = window::fit(font, &if raw.is_empty() { "SWITCH ALL".to_owned() } else { raw.to_uppercase() }, cw - 12.0);
            let lx = cx + ((cw - font.label_width(&label, !cooling)) * 0.5).floor();
            crate::glass::shadowed(layer, label, at([lx, cy + 6.0]), if cooling { crate::glass::MUTED } else { crate::glass::GOLD_TEXT }, !cooling);
            return;
        }

        // Modern ice-blue pill toggle switch: Show Equipment (General) or View Costume (Costume).
        let (ticked, label_id) = if self.tab == 0 { (self.shown, SHOW_EQUIPMENT_MESSAGE) } else { (self.costumes_shown, VIEW_COSTUME_MESSAGE) };
        let [bx, by, bw, bh] = GLASS_SHOW_BOX;
        let switch_hover = contains(at([bx, by]), [bw, bh], cursor);
        if switch_hover {
            glass.slot_hover.draw(layer, at([bx, by]), [bw, bh]);
        }
        let switch = &glass.equip_switch[usize::from(ticked)];
        layer.sprites.push((switch, at(GLASS_SWITCH_AT), switch.size));
        let label = match message(label_id) {
            "" if label_id == VIEW_COSTUME_MESSAGE => VIEW_COSTUME_FALLBACK,
            "" => "Show Equip",
            text => text,
        };
        let label = window::fit(font, label, bx + bw - 6.0 - GLASS_SWITCH_LABEL_X);
        let colour = if switch_hover {
            crate::glass::GOLD_TEXT
        } else if ticked {
            crate::glass::TEXT
        } else {
            GLASS_SLOT_TAG
        };
        crate::glass::shadowed(layer, label, at([GLASS_SWITCH_LABEL_X, by + ((bh - font.line_height()) * 0.5).floor()]), colour, false);

        let [ax, ay, aw, ah] = GLASS_ATTRIBUTES_BTN;
        let attributes_hover = contains(at([ax, ay]), [aw, ah], cursor);
        crate::glass::draw_label_button(layer, glass, font, at([ax, ay]), [aw, ah], "ATTRIBUTES", true, true, attributes_hover);

        // Chamfered UNEQUIP button (slate-navy secondary).
        let [ux, uy, uw, uh] = GLASS_UNEQUIP_BTN;
        let enabled = self.unequip_enabled(worn);
        let unequip_hover = enabled && contains(at([ux, uy]), [uw, uh], cursor);
        tech.btn_secondary[usize::from(unequip_hover)].draw(layer, at([ux, uy]), [uw, uh]);
        if !enabled {
            layer.sprites.push((&tech.dark_veil, at([ux + 1.0, uy + 1.0]), [uw - 2.0, uh - 2.0]));
        }
        let ulbl = "UNEQUIP";
        let ulx = ux + ((uw - font.ui_bold_width(ulbl)) * 0.5).floor();
        crate::glass::shadowed(
            layer,
            ulbl.to_owned(),
            at([ulx, uy + 6.0]),
            if !enabled {
                crate::glass::MUTED
            } else if unequip_hover {
                crate::glass::GOLD_TEXT
            } else {
                crate::glass::TEXT
            },
            true,
        );
        tip_id(tooltip, GLASS_UNEQUIP_BTN, TAKE_OFF_NAME);

        // Dismount and Cart Items tucked cleanly in the bottom corners of the pedestal on General.
        if self.tab != 0 {
            return;
        }
        let stage_button = |layer: &mut Layer<'a>, [x, y, w, h]: [f32; 4], label: &str| {
            crate::glass::draw_label_button(layer, glass, font, at([x, y]), [w, h], label, false, true, contains(at([x, y]), [w, h], cursor));
        };
        if let Some(id) = self.dismount_name() {
            stage_button(layer, GLASS_DISMOUNT, "Off");
            tip_id(tooltip, GLASS_DISMOUNT, id);
        }
        if self.cart {
            stage_button(layer, GLASS_CART_ITEMS, "Items");
            tip_id(tooltip, GLASS_CART_ITEMS, CART_ITEMS_MESSAGE);
        }
    }
}

/// The equipment window's figure: `base` (job, sex, hair and colours) dressed from the tab's headgear and garment, each
/// by its item's view in `worn` (where it's worn, view), with no weapon, shield or mount. A headgear filling several
/// slots shows once, in its highest; an empty costume slot shows nothing.
pub fn preview_look(base: &Look, costume: bool, worn: &[(u32, u16)]) -> Look {
    let [top, mid, low, robe] = PREVIEW_SLOTS[usize::from(costume)];
    let view = |slot: u32, above: u32| worn.iter().find(|&&(at, _)| at & slot != 0 && at & above == 0).map_or(0, |&(_, view)| view);
    Look {
        weapon: 0,
        shield: 0,
        option: 0,
        head_top: view(top, 0),
        head_mid: view(mid, top),
        head_bottom: view(low, top | mid),
        robe: view(robe, 0),
        ..base.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_damage_tab_is_glass_only_and_takes_presses_where_it_draws() {
        crate::window::TEST_GLASS.set(true);
        let mut window = Equipment::default();
        window.frame.open = true;
        window.tab = DAMAGE_TAB;
        window.set_damage(2, 3);
        assert_eq!((window.tab, window.damage), (DAMAGE_TAB, (2, 3)));
        let [left, top] = window.frame.position;
        let boxes = window.button_boxes();
        assert_eq!(boxes.len(), 17);
        for (name, [x, y, width, height]) in boxes {
            let number = |of: &str| name.strip_prefix(of).and_then(|number| number.parse::<u8>().ok());
            let wanted = number("damage_look:").map(Hit::DamageLook).or(number("damage_side:").map(Hit::DamageSide));
            let preview = number("damage_preview:").map(|kind| Hit::DamagePreview((kind < 3).then_some(kind)));
            let wanted = wanted.or(preview).or((name == "damage_close").then_some(Hit::Title(TitleHit::Close)));
            let wanted = wanted.or(number("equipment_tab:").map(|tab| Hit::Tab(tab.into())));
            assert_eq!(window.hit([x + width / 2.0, y + height / 2.0], &[]), wanted, "{name}");
            assert!(x + width <= left + GLASS_WIDTH - 16.0 && y + height <= top + GLASS_HEIGHT, "{name}");
        }
        // A look or a direction picked starts the preview over; the preview's own buttons say what it shows.
        window.click(Hit::DamagePreview(Some(2)));
        window.click(Hit::DamageLook(1));
        assert_eq!(window.preview.0, 2);
        // The preview's numbers keep over the stage whatever they show and wherever they fly.
        for (kind, side) in (0..3).flat_map(|kind| (0..4).map(move |side| (kind, side))) {
            for tick in 0..PREVIEW_SHOWN as usize {
                let ([x, y], _) = preview_spot(kind, side, tick as f32);
                assert!(x.abs() < 100.0 && y < 30.0 && y > GLASS_STAGE[1] - GLASS_STAGE_FEET[1] + 8.0, "{kind} {side} {tick}: {x} {y}");
            }
        }
        // Another look for the interface has no such tab.
        crate::window::TEST_GLASS.set(false);
        window.set_damage(2, 3);
        assert_eq!((window.tab, window.tabs()), (0, 3));
    }

    #[test]
    fn colours_worn_names_by_enchants() {
        let items: HashMap<u32, ItemInfo> = [2301, 4700].into_iter().map(|id| (id, ItemInfo { slots: 1, ..ItemInfo::default() })).collect();
        let shirt = |cards: [u32; 4]| InventoryItem { id: 2301, identified: true, cards, ..Default::default() };
        // The cards past its one slot: none black, one #669900, two #00BFFF, three and four the further tiers.
        assert_eq!(slot_name_color(&shirt([0; 4]), &items), [0, 0, 0]);
        assert_eq!(slot_name_color(&shirt([0, 4700, 0, 0]), &items), [0x66, 0x99, 0x00]);
        assert_eq!(slot_name_color(&shirt([0, 4700, 4700, 0]), &items), [0x00, 0xBF, 0xFF]);
        assert_eq!(slot_name_color(&shirt([4700, 4700, 4700, 4700]), &items), [0xFF, 0xA5, 0x00]);
        // The inventory's (the tooltip's) form says #ADFF2F for one; a maker's or a pet's item has none.
        assert_eq!(inventory::name_color(&shirt([0, 4700, 0, 0]), &items), [0xAD, 0xFF, 0x2F]);
        assert_eq!([0x00FF, 0x00FE, 0x0100].map(|mark| slot_name_color(&shirt([mark, 4700, 4700, 0]), &items)), [[0, 0, 0]; 3]);
    }

    #[test]
    fn breaks_worn_names_anywhere_and_cuts_the_second_line() {
        let width = |text: &str| text.chars().count() as f32 * 5.3;
        assert_eq!(name_lines("Fairy Lamp", 70.0, width), ["Fairy Lamp"]);
        assert_eq!(name_lines("+9 Khalitzburg Knight Armor", 70.0, width), ["+9 Khalitzbur", "g Knight A..."]);
        assert_eq!(name_lines("+9 Half Neutral Queen Mask Of Doom", 70.0, width), ["+9 Half Neutr", "al Queen M..."]);
        assert_eq!(name_lines("Resist Stun Monocle", 70.0, width), ["Resist Stun M", "onocle"]);
        assert_eq!(name_lines("+9 Half Neutral Queen Mask", 70.0, width), ["+9 Half Neutr", "al Queen Mask"]);
    }

    #[test]
    fn takes_presses_on_icons_and_hovers_on_names() {
        let mut window = Equipment::default();
        window.frame.open = true;
        let armor = InventoryItem { index: 7, id: 2301, location: 16, worn: 16, ..Default::default() };
        let arrows = InventoryItem { index: 8, id: 1750, location: AMMO, worn: AMMO, amount: 100, ..Default::default() };
        let items = [armor, arrows];
        let at = |x: f32, y: f32| window.frame.at([x, y]);
        // The armor: right column, row 1 (y 63–88). Its icon takes presses, its name only hovers.
        assert_eq!(window.hit(at(260.0, 70.0), &items), Some(Hit::Slot(7)));
        assert_eq!(window.hit(at(200.0, 70.0), &items), Some(Hit::Name(7)));
        assert_eq!(window.hit(at(160.0, 70.0), &items), Some(Hit::Window));
        // Rows end at y 165; the left column's empty slot is the window.
        assert_eq!(window.hit(at(20.0, 70.0), &items), Some(Hit::Window));
        // The ammo, strictly inside 115–139 × 64–88, on General in the player's own window only.
        assert_eq!(window.hit(at(120.0, 70.0), &items), Some(Hit::Slot(8)));
        assert_eq!(window.hit(at(115.0, 70.0), &items), Some(Hit::Window));
        window.tab = 1;
        assert_eq!(window.hit(at(120.0, 70.0), &items), Some(Hit::Window));
        // The tooltip: x 6, 175 or 120 by the pointer; y a 26 px step per 24 px, so low in the last row it's 147.
        assert_eq!([tooltip_at([50.0, 40.0]), tooltip_at([200.0, 70.0]), tooltip_at([120.0, 70.0])], [[6.0, 17.0], [175.0, 43.0], [120.0, 43.0]]);
        assert_eq!(tooltip_at([50.0, 161.0]), [6.0, 147.0]);
        assert_eq!(tooltip_at([50.0, 150.0]), [6.0, 121.0]);
        // The drop ovals: a top headgear one slot, a full headgear three, a weapon its own.
        assert_eq!(drop_slots(256), [(0, 0)]);
        assert_eq!(drop_slots(256 | 512 | 1), [(0, 0), (1, 0), (0, 1)]);
        assert_eq!(drop_slots(2 | AMMO), [(0, 2)]);
    }

    #[test]
    fn takes_off_all_from_its_button() {
        let mut window = Equipment::default();
        window.frame.open = true;
        let [x, y] = window.frame.at(UNEQUIP);
        assert_eq!(window.hit([x + 20.0, y + 10.0], &[]), Some(Hit::TakeOffAll));
        assert!(window.button_boxes().iter().any(|(name, _)| name == "take_off_all"));
        // Someone else's window has no such button.
        let other = Equipment::of("Someone".into(), [1024.0, 768.0]);
        assert_ne!(other.hit(other.frame.at(offset(UNEQUIP, [20.0, 10.0])), &[]), Some(Hit::TakeOffAll));
    }

    #[test]
    fn opens_at_the_games_size_and_place() {
        let mut window = Equipment::default();
        assert_eq!(window.frame.position, [185.0, 300.0]);
        assert_eq!(window.height(), 187.0);
        window.frame.minimized = true;
        assert_eq!(window.height(), 17.0);
        let other = Equipment::of("Someone".into(), [1024.0, 768.0]);
        assert_eq!((other.frame.position, other.height()), ([377.0, 480.0], 167.0));
        assert_eq!(Equipment::of("Someone".into(), [800.0, 600.0]).frame.position, [265.0, 375.0]);
        // Another player's window has General and Costume only.
        assert_eq!(other.tabs(), 2);
    }

    #[test]
    fn lays_tabs_side_by_side_from_their_labels() {
        assert_eq!(tab_boxes(&[60.0, 62.0, 42.0]), [[0.0, 17.0, 60.0, 17.0], [60.0, 17.0, 62.0, 17.0], [122.0, 17.0, 42.0, 17.0]]);
        let mut window = Equipment::default();
        window.frame.open = true;
        window.tab_widths = [50.0, 70.0, 40.0];
        let [x, y] = window.frame.position;
        assert_eq!(window.hit([x + 55.0, y + 20.0], &[]), Some(Hit::Tab(1)));
        assert_eq!(window.hit([x + 165.0, y + 20.0], &[]), Some(Hit::Window));
        assert_eq!(window.button_boxes()[2], ("equipment_tab:2".to_owned(), [x + 120.0, y + 17.0, 40.0, 17.0]));
        // The titles' list rows from (3, 59), 18 apart.
        window.tab = TITLES_TAB;
        window.titles = vec![(1000, "First".into())];
        assert_eq!(window.hit([x + 10.0, y + 60.0], &[]), Some(Hit::WearTitle(0)));
        assert_eq!(window.hit([x + 10.0, y + 78.0], &[]), Some(Hit::WearTitle(1000)));
        assert_eq!(window.hit([x + 10.0, y + 96.0], &[]), Some(Hit::Window));
    }

    #[test]
    fn alt_q_goes_back_to_general_before_closing() {
        let mut window = Equipment::default();
        window.toggle_general();
        assert!(window.frame.open && window.tab == 0);
        window.tab = TITLES_TAB;
        window.toggle_general();
        assert!(window.frame.open && window.tab == 0);
        window.toggle_general();
        assert!(!window.frame.open);
        // Closed on Costume: opens on General.
        window.tab = 1;
        window.toggle_general();
        assert!(window.frame.open && window.tab == 0);
        window.swapping = true;
        window.toggle_general();
        assert!(window.frame.open && !window.swapping);
    }

    #[test]
    fn the_handbooks_button_opens_and_closes() {
        let mut window = Equipment { tab: 1, ..Equipment::default() };
        assert!(window.toggle_shown() && window.in_view() && window.tab == 1);
        // Rolled up, it's opened out, not closed.
        window.frame.minimized = true;
        assert!(window.toggle_shown() && window.in_view());
        assert!(!window.toggle_shown() && !window.frame.open);
    }

    #[test]
    fn shows_the_footer_and_middle_buttons_by_tab() {
        let names =
            |window: &Equipment| window.button_boxes().into_iter().map(|(name, _)| name).filter(|name| !name.starts_with("equipment_tab")).collect::<Vec<_>>();
        let mut window = Equipment::default();
        window.frame.open = true;
        assert_eq!(names(&window), ["swap", "take_off_all", "show_box"]);
        let [x, y] = window.frame.position;
        assert_eq!(window.button_boxes().iter().find(|(name, _)| name == "show_box").unwrap().1, [x + 10.0, y + 172.0, 80.0, 12.0]);
        assert_eq!(window.button_boxes().iter().find(|(name, _)| name == "swap").unwrap().1, [x + 193.0, y + 167.0, 40.0, 20.0]);
        assert_eq!(window.button_boxes().iter().find(|(name, _)| name == "take_off_all").unwrap().1, [x + 235.0, y + 167.0, 40.0, 20.0]);
        // A cart and a Madogear: both middle buttons, and the dismount button asks which.
        window.cart = true;
        window.option = OPTION_MADOGEAR;
        assert_eq!(names(&window), ["swap", "take_off_all", "show_box", "dismount", "cart_items"]);
        assert_eq!(window.dismounts(), [(UNINSTALL_CART, CART_OFF_MESSAGE), (UNINSTALL_MADOGEAR, 1464)]);
        assert_eq!(window.dismount_name(), Some(DISMOUNT_BOTH_MESSAGE));
        assert_eq!(window.hit([x + 130.0, y + 140.0], &[]), Some(Hit::Dismount));
        assert_eq!(window.hit([x + 130.0, y + 110.0], &[]), Some(Hit::CartItems));
        // Costume: the View Costume box in the Show Equipment box's place, no middle buttons.
        window.tab = 1;
        assert_eq!(names(&window), ["swap", "take_off_all", "view_costume"]);
        assert_eq!(window.hit([x + 20.0, y + 176.0], &[]), Some(Hit::ViewCostume));
        // Title: none of them; another player's window: none either.
        window.tab = TITLES_TAB;
        assert!(names(&window).iter().all(|name| name.starts_with("title:")));
        let other = Equipment::of("Someone".into(), [1024.0, 768.0]);
        assert!(names(&other).is_empty());
    }

    #[test]
    fn names_what_the_dismount_button_takes_off() {
        assert_eq!(mount(0, 0), None);
        assert_eq!(mount(OPTION_FALCON, 4012), Some((UNINSTALL_FALCON, 441)));
        assert_eq!(mount(OPTION_RIDING, 7), Some((UNINSTALL_MOUNT, 442)));
        assert_eq!(mount(OPTION_RIDING, 4082), Some((UNINSTALL_MOUNT, 2096)));
        assert_eq!(mount(0x80_0000, 4060), Some((UNINSTALL_DRAGON, 1463)));
        assert_eq!(mount(OPTION_MADOGEAR, 4086), Some((UNINSTALL_MADOGEAR, 1464)));
        let window = Equipment { cart: true, ..Equipment::default() };
        assert_eq!((window.dismounts(), window.dismount_name()), (vec![(UNINSTALL_CART, CART_OFF_MESSAGE)], Some(CART_OFF_MESSAGE)));
    }

    #[test]
    fn unequips_the_tabs_pieces_once_until_that_changes() {
        let item = |index, worn| InventoryItem { index, worn, ..Default::default() };
        // A Hat (top headgear) and a costume circlet (costume top) worn.
        let mut items = vec![item(1, 256), item(2, 1024), item(3, 0)];
        let mut window = Equipment::default();
        assert_eq!(window.unequip_all(&items), Some(UnequipAll::General));
        // Greyed until what is worn changes.
        assert!(!window.unequip_enabled(&items));
        assert_eq!(window.unequip_all(&items), None);
        items[0].worn = 0;
        // Costume: only the circlet; nothing worn there, nothing to do.
        window.tab = 1;
        assert_eq!(window.unequip_all(&items), Some(UnequipAll::Pieces(vec![2])));
        items[1].worn = 0;
        assert!(!window.unequip_enabled(&items));
        assert_eq!(window.unequip_all(&items), None);
    }

    #[test]
    fn swaps_the_set_in() {
        let knife = InventoryItem { index: 3, id: 1201, location: 2, worn: 2, ..Default::default() };
        let sword = InventoryItem { index: 4, id: 1101, location: 2, switch: 2, ..Default::default() };
        let mut window = Equipment { tab: 1, ..Equipment::default() };
        window.frame.open = true;
        let items = [knife.clone(), sword.clone()];
        let [x, y] = window.frame.at(offset(SWAP, [20.0, 10.0]));
        assert_eq!(window.hit([x, y], &items), Some(Hit::Swap));
        window.click(Hit::Swap);
        // The swap view shows the set; it has no titles tab.
        assert!(window.swapping);
        assert_eq!(window.tab, 1);
        window.tab = 0;
        let shown: Vec<u16> = window.slots(&items).map(|(.., item)| item.index).collect();
        assert_eq!(shown, [4]);
        assert!(window.button_boxes().iter().any(|(name, _)| name == "switch_all"));
        assert!(!window.button_boxes().iter().any(|(name, _)| name == "take_off_all"));
        let [x, y] = window.frame.at(offset(change_at(), [50.0, 10.0]));
        assert_eq!(window.hit([x, y], &items), Some(Hit::SwitchAll));
        // An empty set is refused; a switch blocks the next for 10 seconds.
        let now = Instant::now();
        assert_eq!(window.switch_all(&[knife], now), Err(NOTHING_TO_SWITCH));
        assert_eq!(window.switch_all(&items, now), Ok(true));
        assert_eq!(window.switch_all(&items, now + Duration::from_secs(9)), Ok(false));
        assert_eq!(window.switch_all(&items, now + Duration::from_secs(10)), Ok(true));
        // Back to what's worn.
        window.click(Hit::Swap);
        assert_eq!(window.slots(&items).map(|(.., item)| item.index).collect::<Vec<_>>(), [3]);
    }

    #[test]
    fn dresses_the_preview_from_the_tabs_own_gear() {
        let base = Look { job: 1, sex: 1, hair: 5, weapon: 1101, shield: 2101, head_top: 9, robe: 3, option: 0x10, ..Look::default() };
        // A Hat (view 16) on top, a two-slot mid and lower headgear (view 20), a cape (view 1), a costume circlet (view 77).
        let worn = [(0x100, 16), (0x201, 20), (0x004, 1), (0x400, 77), (0x002, 1101), (0x020, 2101)];
        let general = preview_look(&base, false, &worn);
        assert_eq!((general.head_top, general.head_mid, general.head_bottom, general.robe), (16, 20, 0, 1), "the two-slot one once");
        assert_eq!((general.weapon, general.shield, general.option), (0, 0, 0));
        assert_eq!((general.job, general.sex, general.hair), (1, 1, 5));
        let costume = preview_look(&base, true, &worn);
        assert_eq!((costume.head_top, costume.head_mid, costume.head_bottom, costume.robe), (77, 0, 0, 0), "empty costume slots stay empty");
        // The window's figure rides in Glass, but not on the Damage tab nor in the classic skin; outfits stay off.
        let rider = Look { option: OPTION_DRAGON | 0x1_0000, ..base.clone() };
        let mut window = Equipment::default();
        assert_eq!(window.preview_look(&rider, &worn).option, 0);
        crate::window::TEST_GLASS.set(true);
        assert_eq!(window.preview_look(&rider, &worn).option, OPTION_DRAGON);
        window.tab = DAMAGE_TAB;
        assert_eq!(window.preview_look(&rider, &worn).option, 0);
        crate::window::TEST_GLASS.set(false);
        // A top-mid-lower helm shows once, on top.
        assert_eq!(preview_look(&base, false, &[(0x301, 30)]).head_mid, 0);
        // The feet, on General and Costume but not Title.
        let mut window = Equipment::default();
        window.frame.open = true;
        assert_eq!(window.preview_feet(), Some(window.frame.at([141.0, 149.0])));
        window.tab = 1;
        assert!(window.preview_feet().is_some());
        window.tab = TITLES_TAB;
        assert_eq!(window.preview_feet(), None);
    }

    #[test]
    fn glass_layout_places_cards_tabs_and_tier_colours_cleanly() {
        let tabs = glass_tab_boxes(3);
        assert_eq!(tabs.len(), 3);
        assert!(tabs[0][0] >= GLASS_TAB_BAR[0] && tabs[2][0] + tabs[2][2] <= GLASS_TAB_BAR[0] + GLASS_TAB_BAR[2]);
        // Left cards clear the pedestal, right cards clear the pedestal, and all 5 rows stay above the footer divider.
        let left_card = glass_card_box(0, 4);
        let right_card = glass_card_box(1, 0);
        assert!(left_card[0] + left_card[2] < GLASS_PEDESTAL[0]);
        assert!(right_card[0] > GLASS_PEDESTAL[0] + GLASS_PEDESTAL[2]);
        assert!(left_card[1] + left_card[3] < GLASS_FOOTER_DIVIDER_Y);
        // High-contrast dark-glass tier colours stay bright enough to read on dark navy.
        let items: HashMap<u32, ItemInfo> = [2301, 4700].into_iter().map(|id| (id, ItemInfo { slots: 1, ..ItemInfo::default() })).collect();
        let shirt = |cards: [u32; 4]| InventoryItem { id: 2301, identified: true, cards, ..Default::default() };
        for cards in [[0; 4], [0, 4700, 0, 0], [0, 4700, 4700, 0], [4700; 4]] {
            let col = glass_slot_name_color(&shirt(cards), &items);
            assert!(col.into_iter().max().unwrap() >= 0xE0, "colour too dark for dark glass: {col:?}");
        }
    }
}
