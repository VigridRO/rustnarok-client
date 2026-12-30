//! The item description window (right-click an item): the item's picture, its name, what the client says about it,
//! and for equipment its random options in boxed rows and its cards and enchants in a strip along the bottom.

use std::collections::HashMap;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::net::{self, InventoryItem, ItemOption};
use rustnarok_client::text::Font;

use crate::inventory::{self, CardNames};
use crate::links::{self, LinkedLines};
use crate::render::{Gpu, Texture};
use crate::window::{self, Chrome};
use crate::{Layer, UI, contains, equip_preview, item_card, offset, pickup};

const WIDTH: f32 = 280.0;
/// The Glass look: a hero row (portrait, name, tags), the scrolled body `item_card` lays out, the option rows, the card
/// strip and the buttons along the bottom.
const GLASS_WIDTH: f32 = 440.0;
const GLASS_PIC_BOX: [f32; 2] = [16.0, 47.0];
const GLASS_PIC_SIZE: [f32; 2] = [112.0, 112.0];
/// The white card in it, with the item's picture on.
pub const GLASS_PAPER: [u32; 2] = [102, 102];
const GLASS_NAME: [f32; 2] = [142.0, 48.0];
const GLASS_NAME_SIZE: f32 = 18.0;
/// A second line of the name moves the tags and chips down by this.
const GLASS_NAME_LINE: f32 = 21.0;
/// The button that tries it on, under the portrait; the body then starts lower.
const GLASS_PREVIEW: [f32; 4] = [16.0, 164.0, 112.0, 23.0];
const GLASS_PREVIEW_DOWN: f32 = 26.0;
/// The tags under the name, then the weight and the number; their heights.
const GLASS_TAGS_Y: f32 = 76.0;
const GLASS_TAG_H: f32 = 19.0;
const GLASS_CHIPS_Y: f32 = 100.0;
const GLASS_CHIP_H: f32 = 23.0;
const GLASS_TIME_Y: f32 = 128.0;
const GLASS_BODY: [f32; 2] = [16.0, 168.0];
/// The body scrolls by steps of this many pixels.
const GLASS_LINE: f32 = 18.0;
const GLASS_LEAST_BODY: f32 = 54.0;
const GLASS_MOST_HEIGHT: f32 = 590.0;
/// On a screen with room under it the window grows this far, so less of a long text needs scrolling.
const GLASS_TALL: f32 = 760.0;
/// The scroll bar's column, wider than what is drawn of it: its left edge from the window's right one, and its width.
const GLASS_BAR: [f32; 2] = [16.0, 14.0];
const GLASS_STRIP: f32 = 66.0;
const GLASS_FOOT: f32 = 44.0;
const GLASS_BUTTON_H: f32 = 25.0;
const GLASS_CELL: f32 = 34.0;
const GLASS_CELL_STEP: f32 = 42.0;
const GLASS_CELL_X: f32 = 18.0;
const GLASS_CELL_UP: f32 = 42.0 + GLASS_FOOT;
const MOVES_WORDS: &str = "Item move restrictions";
const PAGE_WORDS: &str = "Divine-Pride.net";
/// How long the number's chip says it was copied.
const COPIED: std::time::Duration = std::time::Duration::from_millis(1500);

fn win_width() -> f32 {
    if crate::window::glass() { GLASS_WIDTH } else { WIDTH }
}

/// Visual category for the Glass Item Info card so equipment, costumes, pet eggs, consumables, cards, and etc items
/// read distinctly at a glance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GlassCategory {
    /// Uppercase subtitle badge beside the portrait (e.g. `ARMOR • GRADE A`, `COSTUME • GARMENT`, `MONSTER EGG`).
    pub(crate) subtitle: String,
    /// Accent color for the subtitle badge.
    pub(crate) badge_color: [u8; 3],
    /// Recessed card section header (`EQUIPMENT STATS`, `PET DETAILS`, `COSTUME DETAILS`, `CARD EFFECTS`, etc.).
    pub(crate) section_title: &'static str,
    /// True for actual combat equipment (uses the crossed-swords header icon).
    pub(crate) is_equipment: bool,
    /// True for costume pieces (used to label enchanted costume strips as `COSTUME ENCHANTS`).
    pub(crate) is_costume: bool,
}

/// Costume visual equip-position bitmask (`EQP_COSTUME_HEAD_TOP..=EQP_COSTUME_GARMENT`).
const COSTUME_LOCATION_MASK: u32 = 0x3C00;

/// Formats the costume slot suffix from `location` (`TOP`, `MID`, `LOW`, `GARMENT`, or combined like `TOP/MID`).
fn costume_slot_label(location: u32) -> Option<String> {
    let mut parts = Vec::new();
    if location & 0x0400 != 0 {
        parts.push("TOP");
    }
    if location & 0x0800 != 0 {
        parts.push("MID");
    }
    if location & 0x1000 != 0 {
        parts.push("LOW");
    }
    if location & 0x2000 != 0 {
        parts.push("GARMENT");
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Extracts the raw value after `Type:` / `Type :` from the item's description lines, if present.
fn description_type(lines: &LinkedLines) -> Option<String> {
    for line in lines {
        let joined: String = line.iter().map(|(_, s, _)| s.as_str()).collect();
        let trimmed = joined.trim();
        if let Some((key, val)) = trimmed.split_once(':')
            && key.trim().eq_ignore_ascii_case("type")
        {
            let v = val.trim();
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// Classifies an item for the Glass Item Info header, badge color, and section title using packet `kind`, pet-egg
/// markers, `iteminfo.lua`'s `costume` flag, and the `Type:` line from the description.
pub(crate) fn glass_category(shown: &Shown, info: Option<&ItemInfo>, lines: &LinkedLines) -> GlassCategory {
    const CYAN: [u8; 3] = [0x82, 0xD4, 0xFA];
    const VIOLET: [u8; 3] = [0xD4, 0xA8, 0xFF];
    const MINT: [u8; 3] = [0x78, 0xE6, 0xB8];
    const GREEN: [u8; 3] = [0x88, 0xE6, 0x9C];
    const AMBER: [u8; 3] = [0xF6, 0xCE, 0x72];
    const SILVER: [u8; 3] = [0xB8, 0xC8, 0xDC];

    if !shown.identified {
        return GlassCategory {
            subtitle: if shown.broken { "UNIDENTIFIED • BROKEN".to_owned() } else { "UNIDENTIFIED".to_owned() },
            badge_color: SILVER,
            section_title: "ITEM DETAILS",
            is_equipment: false,
            is_costume: false,
        };
    }

    let desc_type = description_type(lines);
    let desc_l = desc_type.as_deref().unwrap_or("").to_ascii_lowercase();
    let is_pet_egg = shown.kind == net::ITEM_PET_EGG || shown.cards[0] == 0x0100 || desc_l.contains("monster egg") || desc_l.contains("pet egg");
    let is_pet_gear = shown.kind == net::ITEM_PET_ARMOR || desc_l.contains("pet equipment") || desc_l.contains("cute pet");
    let is_costume = info.is_some_and(|i| i.costume) || desc_l.contains("costume") || (shown.location & COSTUME_LOCATION_MASK) != 0;

    let (base_label, badge_color, section_title, is_equipment, is_costume_cat) = if shown.card || shown.kind == net::ITEM_CARD || desc_l == "card" {
        ("CARD".to_owned(), AMBER, "CARD EFFECTS", false, false)
    } else if is_pet_egg {
        (desc_type.map(|t| t.to_ascii_uppercase()).unwrap_or_else(|| "PET EGG".to_owned()), MINT, "PET DETAILS", false, false)
    } else if is_pet_gear {
        ("PET GEAR".to_owned(), MINT, "PET GEAR DETAILS", false, false)
    } else if is_costume {
        let lbl = match costume_slot_label(shown.location) {
            Some(slot) => format!("COSTUME • {slot}"),
            None => "COSTUME".to_owned(),
        };
        (lbl, VIOLET, "COSTUME DETAILS", false, true)
    } else {
        match shown.kind {
            net::ITEM_WEAPON => {
                let lbl = desc_type.map(|t| t.to_ascii_uppercase()).unwrap_or_else(|| "WEAPON".to_owned());
                (lbl, CYAN, "EQUIPMENT STATS", true, false)
            }
            net::ITEM_ARMOR => {
                let lbl = desc_type.map(|t| t.to_ascii_uppercase()).unwrap_or_else(|| "ARMOR".to_owned());
                (lbl, CYAN, "EQUIPMENT STATS", true, false)
            }
            net::ITEM_SHADOW_GEAR => ("SHADOW GEAR".to_owned(), CYAN, "EQUIPMENT STATS", true, false),
            net::ITEM_HEALING | net::ITEM_USABLE | net::ITEM_DELAY_CONSUME | net::ITEM_CASH => {
                let lbl = desc_type.map(|t| t.to_ascii_uppercase()).unwrap_or_else(|| "CONSUMABLE".to_owned());
                (lbl, GREEN, "ITEM EFFECTS", false, false)
            }
            net::ITEM_AMMO => (desc_type.map(|t| t.to_ascii_uppercase()).unwrap_or_else(|| "AMMUNITION".to_owned()), SILVER, "ITEM DETAILS", false, false),
            _ => {
                let lbl = desc_type.map(|t| t.to_ascii_uppercase()).unwrap_or_else(|| "ITEM".to_owned());
                (lbl, SILVER, "ITEM DETAILS", false, false)
            }
        }
    };

    let grade = match shown.grade {
        1 => Some("D"),
        2 => Some("C"),
        3 => Some("B"),
        4 => Some("A"),
        _ => None,
    };
    let subtitle = match (grade, shown.broken) {
        (Some(g), true) => format!("{base_label} • GRADE {g} • BROKEN"),
        (Some(g), false) => format!("{base_label} • GRADE {g}"),
        (None, true) => format!("{base_label} • BROKEN"),
        (None, false) => base_label,
    };
    GlassCategory { subtitle, badge_color, section_title, is_equipment, is_costume: is_costume_cat }
}

/// Checks whether a description line is a visual separator (`-------`, `=======`, `───────`).
pub(crate) fn is_separator_line(pieces: &[([u8; 3], String, Option<links::Target>)]) -> bool {
    let joined: String = pieces.iter().map(|(_, s, _)| s.as_str()).collect();
    let t = joined.trim();
    t.len() >= 3 && t.chars().all(|c| matches!(c, '-' | '=' | '_' | '─' | '━' | '—' | '–' | ' '))
}

pub(crate) type LinkedPiece = ([u8; 3], String, Option<links::Target>);
pub(crate) type LinkedLine = Vec<LinkedPiece>;

/// Pushes a styled piece onto a line, coalescing adjacent pieces that share color and link.
pub(crate) fn push_piece(line: &mut LinkedLine, color: [u8; 3], text: &str, link: &Option<links::Target>) {
    if text.is_empty() {
        return;
    }
    if let Some((last_col, last_text, last_link)) = line.last_mut()
        && *last_col == color
        && last_link == link
    {
        last_text.push_str(text);
        return;
    }
    line.push((color, text.to_owned(), link.clone()));
}

/// Word-boundary wraps a styled `LinkedLine` to `max_width` using `measure`, preserving `^RRGGBB` colors and
/// `<ITEM>`/`<NAVI>` links. Never chops mid-word unless a single word itself exceeds `max_width`.
pub(crate) fn wrap_linked_line(pieces: &LinkedLine, max_width: f32, measure: &impl Fn(&str) -> f32) -> Vec<LinkedLine> {
    enum Atom {
        Space(LinkedLine),
        Word(LinkedLine),
    }

    let mut atoms: Vec<Atom> = Vec::new();
    for (color, text, link) in pieces {
        let mut start = 0;
        let mut iter = text.char_indices().peekable();
        while let Some(&(idx, ch)) = iter.peek() {
            let ws = ch.is_whitespace();
            start = idx;
            while let Some(&(_, next_ch)) = iter.peek() {
                if next_ch.is_whitespace() != ws {
                    break;
                }
                iter.next();
            }
            let end = iter.peek().map_or(text.len(), |&(i, _)| i);
            let slice = &text[start..end];
            if ws {
                match atoms.last_mut() {
                    Some(Atom::Space(segs)) => push_piece(segs, *color, slice, link),
                    _ => atoms.push(Atom::Space(vec![(*color, slice.to_owned(), link.clone())])),
                }
            } else {
                match atoms.last_mut() {
                    Some(Atom::Word(segs)) => push_piece(segs, *color, slice, link),
                    _ => atoms.push(Atom::Word(vec![(*color, slice.to_owned(), link.clone())])),
                }
            }
        }
        let _ = start;
    }

    if atoms.is_empty() {
        return vec![Vec::new()];
    }

    let segs_width = |segs: &LinkedLine| -> f32 { segs.iter().map(|(_, s, _)| measure(s)).sum() };
    let mut out: Vec<LinkedLine> = Vec::new();
    let mut current: LinkedLine = Vec::new();
    let mut current_w = 0.0f32;
    let mut pending_space: LinkedLine = Vec::new();

    for atom in atoms {
        match atom {
            Atom::Space(segs) => {
                if !current.is_empty() {
                    for (c, s, l) in segs {
                        push_piece(&mut pending_space, c, &s, &l);
                    }
                }
            }
            Atom::Word(segs) => {
                let word_w = segs_width(&segs);
                let space_w = if current.is_empty() { 0.0 } else { segs_width(&pending_space) };
                if !current.is_empty() && current_w + space_w + word_w > max_width {
                    out.push(std::mem::take(&mut current));
                    current_w = 0.0;
                    pending_space.clear();
                } else if !pending_space.is_empty() {
                    for (c, s, l) in pending_space.drain(..) {
                        push_piece(&mut current, c, &s, &l);
                    }
                    current_w += space_w;
                }

                if word_w <= max_width || current.is_empty() && word_w <= max_width + 0.5 {
                    for (c, s, l) in segs {
                        push_piece(&mut current, c, &s, &l);
                    }
                    current_w += word_w;
                } else {
                    // Single token (e.g. long CJK run without spaces or long URL) exceeds line width: break by char.
                    for (c, s, l) in segs {
                        for ch in s.chars() {
                            let mut buf = [0u8; 4];
                            let cs = ch.encode_utf8(&mut buf);
                            let cw = measure(cs);
                            if !current.is_empty() && current_w + cw > max_width {
                                out.push(std::mem::take(&mut current));
                                current_w = 0.0;
                            }
                            push_piece(&mut current, c, cs, &l);
                            current_w += cw;
                        }
                    }
                }
            }
        }
    }

    if !current.is_empty() || out.is_empty() {
        out.push(current);
    }
    out
}

/// Checks whether a stat line is a base-item metadata specification (`Type : Armor`, `Def : 75`, `Weight : 10`, etc.).
pub(crate) fn is_metadata_line(pieces: &LinkedLine) -> bool {
    let joined: String = pieces.iter().map(|(_, s, _)| s.as_str()).collect();
    let trimmed = joined.trim();
    let Some((key, val)) = trimmed.split_once(':') else { return false };
    let key_l = key.trim().to_ascii_lowercase();
    if val.trim().is_empty() || key_l.len() > 22 {
        return false;
    }
    matches!(
        key_l.as_str(),
        "type"
            | "class"
            | "defense"
            | "def"
            | "mdef"
            | "attack"
            | "atk"
            | "matk"
            | "weight"
            | "weapon level"
            | "armor level"
            | "required level"
            | "req. level"
            | "jobs"
            | "job"
            | "applicable job"
            | "location"
            | "position"
            | "property"
            | "element"
            | "compound on"
            | "prefix/suffix"
            | "slot"
            | "slots"
            | "diet"
            | "food"
            | "intimacy"
            | "hunger"
    )
}

/// Highlights numeric bonus values (`+30`, `+ 15%`, `-5%`, `3%`) inside default-colored `[0, 0, 0]` stat runs in
/// gold, leaving explicit `^RRGGBB` colors and links untouched.
pub(crate) fn highlight_stat_bonuses(pieces: LinkedLine) -> LinkedLine {
    const BONUS: [u8; 3] = [0xF6, 0xC6, 0x62];
    let mut out = LinkedLine::new();
    for (color, text, link) in pieces {
        if color != [0, 0, 0] || link.is_some() {
            push_piece(&mut out, color, &text, &link);
            continue;
        }
        let bytes = text.as_bytes();
        let mut i = 0;
        let mut plain_start = 0;
        while i < bytes.len() {
            let mut end = None;
            if matches!(bytes[i], b'+' | b'-') {
                let mut j = i + 1;
                if j < bytes.len() && bytes[j] == b' ' {
                    j += 1;
                }
                let digits_start = j;
                while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                    j += 1;
                }
                if j > digits_start {
                    if j < bytes.len() && bytes[j] == b'%' {
                        j += 1;
                    }
                    end = Some(j);
                }
            } else if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
                let mut j = i;
                while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'%' {
                    end = Some(j + 1);
                }
            }
            if let Some(hi_end) = end {
                if i > plain_start {
                    push_piece(&mut out, [0, 0, 0], &text[plain_start..i], &None);
                }
                push_piece(&mut out, BONUS, &text[i..hi_end], &None);
                i = hi_end;
                plain_start = hi_end;
            } else {
                // Advance one UTF-8 character safely.
                let ch_len = text[i..].chars().next().map_or(1, char::len_utf8);
                i += ch_len;
            }
        }
        if plain_start < text.len() {
            push_piece(&mut out, [0, 0, 0], &text[plain_start..], &None);
        }
    }
    out
}

const PICTURE: [f32; 2] = [10.0, 11.0];
/// The title: one line cut to 180 px.
const TITLE: [f32; 2] = [90.0, 10.0];
const TITLE_WIDTH: f32 = 180.0;
/// The text, in 18 px lines; the area is the height less 40 (less 69 with the card strip).
const TEXT: [f32; 2] = [91.0, 31.0];
const LINE: f32 = 18.0;
const TEXT_LESS: f32 = 40.0;
/// Characters a description line holds before it's cut (a Korean character counts two), and a rental's line.
const LINE_COLUMNS: usize = 26;
const RENTAL_COLUMNS: usize = 32;
/// The height: 120 up to four lines, 18 more a line, at most 450. The card strip is 29 more, and at least 175.
const BASE_HEIGHT: f32 = 120.0;
const BASE_LINES: usize = 4;
const STRIP: f32 = 29.0;
const LEAST_WITH_STRIP: f32 = 175.0;
const MOST_HEIGHT: f32 = 450.0;
/// The wheel scrolls this many lines a notch.
const WHEEL_LINES: i32 = 3;
const CLOSE: [f32; 2] = [WIDTH - 14.0, 3.0];
/// Dragged by the top band: above y 17, right of x 60.
const DRAG_BAND: [f32; 2] = [60.0, 17.0];
/// The height grip, 17 in from the right and up from the bottom (above the strip when there is one).
const GRIP_IN: f32 = 17.0;
const GRIP_SIZE: f32 = 16.0;
/// The strip's four cells: 24 square every 25 px from x 4, 27 up from the bottom; a card's name 50 up.
const CELL: f32 = 24.0;
const CELL_STEP: f32 = 25.0;
const CELL_X: f32 = 4.0;
const CELL_UP: f32 = 27.0;
const CELL_NAME_UP: f32 = 50.0;
const CELLS: usize = 4;
/// A random option's row, between the text and the strip: a box the window's width, its text 6 in and 4 down.
// ponytail: row height and text place by eye from a 2x shot; a measured shot would replace them.
const ROW: f32 = 20.0;
const ROW_TEXT: [f32; 2] = [6.0, 4.0];
/// Where it first opens.
pub const DEFAULT_PLACE: [f32; 2] = [280.0, 126.0];
/// Where it first opens in the skin it is: the Glass one leaves room for the compare window on its left.
pub fn first_place() -> [f32; 2] {
    let left = GLASS_WIDTH.min(crate::screen()[0] - GLASS_WIDTH).max(0.0);
    if window::glass() { [left, DEFAULT_PLACE[1]] } else { DEFAULT_PLACE }
}

/// A card's window opens here the first time.
pub const CARD_PLACE: [f32; 2] = [280.0, 278.0];
/// The picture button, on a card's window (not an enchant's).
const VIEW: [f32; 2] = [6.0, 6.0];
const VIEW_SIZE: [f32; 2] = [42.0, 20.0];
/// The title's colours: an item with one enchant, a broken item's shadow, the maker's shadow, an unidentified broken
/// item.
const ONE_ENCHANT: [u8; 3] = [0x66, 0x99, 0x00];
const BROKEN_SHADOW: [u8; 3] = [0xFA, 0x50, 0x50];
const MAKER_SHADOW: [u8; 3] = [0xE0, 0xE0, 0xE0];
const UNIDENTIFIED_BROKEN: [u8; 3] = [0x80, 0x80, 0x80];

/// The page about an item that the web buttons open.
pub fn page_address(item: u32) -> String {
    format!("https://www.divine-pride.net/database/item/{item}")
}

pub struct Assets {
    /// What the client's data says can't be done with each item.
    pub moves: item_card::Moves,
    /// The background and the sys box under it: plain, then for enchant grades 1 to 4.
    backgrounds: [Texture; 5],
    boxes: [pickup::Assets; 5],
    close: [Texture; 2],
    resize: Texture,
    /// A card cell with nothing in it: an open slot, and past the slots.
    empty_slot: Texture,
    disabled_slot: Texture,
    /// The compare window's own: background, sys box, grip and empty cells.
    compare_background: Texture,
    compare_box: pickup::Assets,
    compare_resize: Texture,
    compare_empty_slot: Texture,
    compare_disabled_slot: Texture,
    /// The picture button: normal, pointed at, pressed.
    view: [Texture; 3],
    /// A link's underline.
    link_line: Texture,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.load_texture(grf, &format!("{UI}basic_interface\\{name}.bmp"), false);
        Self {
            moves: item_card::load_moves(grf),
            backgrounds: std::array::from_fn(|grade| image(&if grade == 0 { "collection_bg".to_owned() } else { format!("collection_bg_g{grade}") })),
            boxes: std::array::from_fn(|grade| pickup::Assets::named(gpu, grf, &if grade == 0 { "sysbox".to_owned() } else { format!("sysbox_g{grade}") })),
            close: [image("sys_close_off"), image("sys_close_on")],
            resize: gpu.load_texture(grf, &format!("{UI}btn_resize.bmp"), false),
            empty_slot: gpu.load_texture(grf, &format!("{UI}empty_card_slot.bmp"), false),
            disabled_slot: gpu.load_texture(grf, &format!("{UI}disable_card_slot.bmp"), false),
            compare_background: image("collection_comparison_bg"),
            compare_box: pickup::Assets::with_middle(gpu, grf, "basic_interface\\sysbox_comparison"),
            compare_resize: image("btn_comparison_resize"),
            compare_empty_slot: image("comparison_empty_card_slot"),
            compare_disabled_slot: image("comparison_disable_card_slot"),
            view: ["", "_a", "_b"].map(|look| gpu.load_texture(grf, &format!("{UI}btn_view{look}.bmp"), false)),
            link_line: gpu.solid([links::NPC_COLOR[0], links::NPC_COLOR[1], links::NPC_COLOR[2], 0xFF]),
        }
    }
}

/// Lines of text, each a run of colored pieces.
pub type ColoredLines = Vec<Vec<([u8; 3], String)>>;

/// The item shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub item: u32,
    pub identified: bool,
    pub refine: u8,
    pub cards: [u32; 4],
    /// Its type (rathena's item types), enchant grade and whether it's broken, for its title and card strip.
    pub kind: u8,
    pub grade: u8,
    pub broken: bool,
    /// A rental's end, Unix time in seconds (0: not a rental).
    pub expires: u32,
    /// A card: its info offers the picture button.
    pub card: bool,
    /// Where it goes (0: nothing to compare with), and whether it's worn itself (then it isn't compared).
    pub location: u32,
    pub worn: bool,
    /// Its random options.
    pub options: Vec<ItemOption>,
}

impl Shown {
    pub fn of(item: &InventoryItem) -> Self {
        // Hatched/owned pet eggs carry CARD0_PET (`0x0100`) even when rAthena sends `ITEM_ARMOR`.
        // Unhatched eggs (which have `location == 0` and `Type: Monster Egg`) are normalized in `ItemWindow::layout`
        // so NPC shop armor (which also has `location == 0`) stays armor.
        let kind = if item.cards[0] == 0x0100 { net::ITEM_PET_EGG } else { item.kind };
        Self {
            item: item.id,
            identified: item.identified,
            refine: item.refine,
            cards: item.cards,
            kind,
            grade: item.grade,
            broken: item.broken,
            expires: item.expires,
            card: kind == net::ITEM_CARD,
            location: item.location,
            worn: item.worn != 0,
            options: item.options.clone(),
        }
    }

    /// A card from a description's strip: as an identified card, or as an enchant (past the item's slots), which has no
    /// picture button.
    pub fn card(id: u32, enchant: bool) -> Self {
        Self {
            item: id,
            identified: true,
            refine: 0,
            cards: [0; 4],
            kind: net::ITEM_CARD,
            grade: 0,
            broken: false,
            expires: 0,
            card: !enchant,
            location: 0,
            worn: false,
            options: Vec::new(),
        }
    }

    /// An item from a link: identified, with what the link carries.
    // ponytail: an `<ITEM>` link doesn't say the item's type; one with slots is taken for equipment (`with_link` takes
    // an `<ITEML>`'s own flag).
    pub fn of_link(id: u32, refine: u8, cards: [u32; 4], card: bool, items: &HashMap<u32, ItemInfo>) -> Self {
        let kind = if items.get(&id).is_some_and(|info| info.slots > 0) { net::ITEM_ARMOR } else { 0 };
        // ponytail: nor where it's worn, so a link's item isn't compared.
        Self { item: id, identified: true, refine, cards, kind, grade: 0, broken: false, expires: 0, card, location: 0, worn: false, options: Vec::new() }
    }

    /// A link's item with the rest the link says: its grade, random options (id, parameter, value), and whether it's
    /// equipment.
    pub fn with_link(self, link: &crate::links::ItemLink) -> Self {
        let options = link.options.iter().map(|&[id, param, value]| ItemOption { id: id as u16, value: value as i16, param: param as u8 }).collect();
        let kind = if link.equip { net::ITEM_ARMOR } else { self.kind };
        Self { options, grade: link.grade, kind, ..self }
    }

    /// The same item to describe: ID, refine and cards (not its options, which stack, how many, or where it was clicked).
    pub fn same_item(&self, other: &Shown) -> bool {
        (self.item, self.refine, self.cards) == (other.item, other.refine, other.cards)
    }

    /// Its random options' rows: an identified item's options that have a text.
    pub fn option_lines(&self, texts: &HashMap<u16, String>) -> Vec<String> {
        if !self.identified {
            return Vec::new();
        }
        self.options.iter().filter_map(|option| option_text(texts, option)).collect()
    }

    /// As an inventory item, for the name and its colours.
    fn as_item(&self) -> InventoryItem {
        InventoryItem {
            id: self.item,
            identified: self.identified,
            refine: self.refine,
            cards: self.cards,
            kind: self.kind,
            grade: self.grade,
            broken: self.broken,
            amount: 1,
            ..InventoryItem::default()
        }
    }

    /// Identified equipment that isn't a pet egg or accessory: its cards show in a strip along the bottom.
    fn has_strip(&self) -> bool {
        self.identified && self.cards[0] != 0x0100 && matches!(self.kind, net::ITEM_WEAPON | net::ITEM_ARMOR | net::ITEM_SHADOW_GEAR)
    }

    /// Forged or brewed: the strip keeps its place but shows nothing.
    fn forged(&self) -> bool {
        inventory::maker(&self.cards).is_some()
    }
}

/// A random option's text: its template (`NameTable_VAR`) with the value for `%d`; None for an id with no text.
pub fn option_text(texts: &HashMap<u16, String>, option: &ItemOption) -> Option<String> {
    texts.get(&option.id).map(|template| rustnarok_client::messages::fill(template, &[&option.value]))
}

/// The description and the compare window beside it: both take the longer option list and the taller height, so
/// their rows sit level. The rows only with two card strips: an unidentified item's description has neither rows nor a
/// strip, and in the classic look its own height.
/// Call it after both windows' `set_rows`, which clears what it sets.
pub fn pair(description: &mut ItemWindow, compare: &mut ItemWindow) {
    if description.shows_strip() && compare.shows_strip() {
        let rows = description.rows.max(compare.rows);
        description.rows = rows;
        compare.rows = rows;
    } else if !window::glass() {
        return;
    }
    let floor = description.total().max(compare.total());
    description.floor = floor;
    compare.floor = floor;
}

/// Follows the pointer with both: the worn piece's window sits by the description, and either one's grip sizes both.
pub fn drag_pair(description: &mut ItemWindow, compare: &mut ItemWindow, cursor: [f32; 2]) {
    description.drag_to(cursor);
    compare.drag_to(cursor);
    if description.resizing.is_some() {
        compare.take_height(description);
    } else if compare.resizing.is_some() {
        description.take_height(compare);
    }
}

/// The worn piece a description compares with: the first worn where the item goes (ammo by the ammo slot), unless
/// the item is worn itself.
// ponytail: a piece that fits two slots (accessories) compares with the first found.
pub fn compared<'a>(shown: &Shown, items: &'a [InventoryItem]) -> Option<&'a InventoryItem> {
    items.iter().find(|item| !shown.worn && shown.location != 0 && item.worn & shown.location != 0)
}

/// The place a card's window comes back to: as saved, or its first place when that's off this screen.
pub fn restored_card_place(saved: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    let on_screen = (0.0..screen[0]).contains(&saved[0]) && (0.0..screen[1]).contains(&saved[1]);
    if on_screen { saved } else { CARD_PLACE }
}

/// Where a description opens that has a compare window: moved over when neither side of it has room for that one, but
/// the screen has for both.
pub fn place_for_two([x, y]: [f32; 2]) -> [f32; 2] {
    let across = crate::screen()[0];
    let off = compare_place([x, y])[0];
    let moved = window::glass() && (off < 0.0 || off + GLASS_WIDTH > across) && across >= GLASS_WIDTH * 2.0;
    [if moved { GLASS_WIDTH } else { x }, y]
}

/// The compare window's place: flush left of the description's; the wider Glass one goes to its right when only that side
/// has room.
pub fn compare_place(description: [f32; 2]) -> [f32; 2] {
    let (left, right) = (description[0] - win_width(), description[0] + win_width());
    let turned = window::glass() && left < 0.0 && right + win_width() <= crate::screen()[0];
    [if turned { right } else { left }, description[1]]
}

/// "Time Left: %d hours %d minutes".
const TIME_LEFT: usize = 2435;

/// A rental's time left, in red, from its end and the time now (Unix seconds); None for an item that isn't one.
// ponytail: the msgstringtable's end-date line (1255, local time) looks like the official one; std can't do local time,
// so this counts down instead, assuming the server's clock and ours agree.
pub fn rental_line(template: &str, expires: u32, now: u64) -> Option<String> {
    let left = u64::from(expires).saturating_sub(now);
    (expires > 0).then(|| format!("^ff0000{}^000000", rustnarok_client::messages::fill(template, &[&(left / 3600), &(left % 3600 / 60)])))
}

/// A description line cut every `columns` characters, not at word ends: ^RRGGBB codes take none, a character its bytes in
/// the data's code page (two for Korean, one for Thai) and is never split, and "\r\n" breaks it too. `color` carries from
/// line to line. The line may hold marked links (`links::mark`): only their words take room, and each piece of them
/// keeps its target.
pub fn cut(line: &str, columns: usize, color: &mut [u8; 3]) -> LinkedLines {
    let mut lines: LinkedLines = vec![Vec::new()];
    let mut used = 0;
    for (text, target) in links::pieces(line) {
        let mut rest = text.as_str();
        while let Some(character) = rest.chars().next() {
            if let Some(code) =
                rest.strip_prefix('^').filter(|code| code.len() >= 6 && code.is_char_boundary(6) && code[..6].chars().all(|digit| digit.is_ascii_hexdigit()))
            {
                let value = u32::from_str_radix(&code[..6], 16).unwrap();
                *color = [(value >> 16) as u8, (value >> 8) as u8, value as u8];
                rest = &code[6..];
                continue;
            }
            rest = &rest[character.len_utf8()..];
            if character == '\r' {
                continue;
            }
            let width = net::text_bytes(character);
            if character == '\n' || used + width > columns {
                lines.push(Vec::new());
                used = 0;
                if character == '\n' {
                    continue;
                }
            }
            used += width;
            let line = lines.last_mut().unwrap();
            match line.last_mut() {
                Some((last, piece, link)) if last == color && *link == target => piece.push(character),
                _ => line.push((*color, character.to_string(), target.clone())),
            }
        }
    }
    lines
}

/// The window's height for `lines` of text, with the card strip or not.
pub fn fitted_height(lines: usize, strip: bool) -> f32 {
    let extra = lines.saturating_sub(BASE_LINES) as f32 * LINE;
    if strip { (BASE_HEIGHT + STRIP + extra).clamp(LEAST_WITH_STRIP, MOST_HEIGHT) } else { (BASE_HEIGHT + extra).clamp(BASE_HEIGHT, MOST_HEIGHT) }
}

/// The place a saved one comes back to: as saved, or when it's off this screen, the game's spot for the size.
pub fn restored_place(saved: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    let on_screen = (0.0..screen[0]).contains(&saved[0]) && (0.0..screen[1]).contains(&saved[1]);
    if on_screen { saved } else { [((screen[0] - 640.0) / 2.0 + 280.0).floor(), (126.0 * screen[1] / 480.0).floor()] }
}

/// The title's pieces: its text, colour and shadow colour.
type TitlePieces = Vec<(String, [u8; 3], [u8; 3])>;

/// The title in pieces, each over its shadow: a broken item black (grey unidentified) on red; else black on white,
/// or for an item with enchants the name box's colour for them (#669900 for one); the maker's name in its colour on
/// light grey.
fn title_pieces(name: &str, maker: Option<inventory::MakerRun>, item: &InventoryItem, items: &HashMap<u32, ItemInfo>) -> TitlePieces {
    let (color, shadow) = if item.broken {
        (if item.identified { [0, 0, 0] } else { UNIDENTIFIED_BROKEN }, BROKEN_SHADOW)
    } else {
        match inventory::enchants(item, items) {
            0 => ([0, 0, 0], [255; 3]),
            1 => (ONE_ENCHANT, [255; 3]),
            count => (inventory::ENCHANTED[count.min(4) - 1], [255; 3]),
        }
    };
    match maker.filter(|(range, _)| range.end <= name.len()) {
        Some((range, maker_color)) => [
            (name[..range.start].to_owned(), color, shadow),
            (name[range.clone()].to_owned(), maker_color, MAKER_SHADOW),
            (name[range.end..].to_owned(), color, shadow),
        ]
        .into_iter()
        .filter(|(text, ..)| !text.is_empty())
        .collect(),
        None => vec![(name.to_owned(), color, shadow)],
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Cell {
    /// A card or enchant, and the colour of its name.
    Card(u32, [u8; 3]),
    Open,
    Closed,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Close,
    /// The top band, to drag by.
    Grip,
    /// The height grip.
    Resize,
    /// The illustration button.
    View,
    /// Glass: the item's number, to copy; what may be done with it; and its page on the web.
    Id,
    Moves,
    Page,
    /// Glass: tries it on in the Equip Preview.
    Preview,
    /// Anywhere else, the card strip too (a click there does nothing).
    Window,
    /// Glass: the scroll bar.
    Thumb,
}

/// What names an item: its cards' words, the game's messages, and its maker.
pub type Naming<'a> = (&'a CardNames, &'a [String], &'a HashMap<u32, Option<String>>);

pub struct ItemWindow {
    pub shown: Shown,
    pub position: [f32; 2],
    /// Lines scrolled past.
    scroll: usize,
    /// Where the pointer grabbed the window, while dragging.
    drag: Option<[f32; 2]>,
    /// Held by the height grip: where the press was, and the height then.
    resizing: Option<(f32, f32)>,
    /// Glass: the scroll thumb is held, this far down it.
    thumb: Option<f32>,
    /// The text's and strip's height; the option rows come on top.
    height: f32,
    /// Option rows, and the least height, which the window beside it sets (`pair`).
    rows: usize,
    floor: f32,
    /// The height has been set from the text (each time an item is shown).
    fitted: bool,
    /// Wrapped row count computed in Glass `draw()`, used so `scroll_by` scrolls the true pixel-wrapped rows.
    glass_lines: std::cell::Cell<usize>,
    /// The body in Glass, and the lines of its name in large letters, each made before it is drawn.
    card: item_card::Card,
    name: Vec<Vec<Texture>>,
    /// Glass: it as something to try on.
    pub piece: Option<equip_preview::Piece>,
    /// Glass: the left edge and width of the number's chip, the move button, the page button and PREVIEW; none without
    /// one.
    buttons: [Option<[f32; 2]>; 4],
    /// Glass: the move restrictions are open.
    moves_open: bool,
    copied: Option<std::time::Instant>,
    /// Active card/enchant cell indices (`0..4`) shown in the Glass bottom strip; empty hides the strip cleanly
    /// for items with 0 card slots and 0 enchants.
    glass_cells: Vec<usize>,
    /// The compare window: its own look, and it has no close button (it goes with the description).
    pub compare: bool,
}

/// The picture of an item (data\texture\유저인터페이스\collection\).
pub fn picture_path(info: &ItemInfo, identified: bool) -> String {
    format!("{UI}collection\\{}.bmp", info.resource(identified))
}

/// Where the loaded images keep a picture as the Glass window shows it, on its white card (`glass::on_paper`).
pub fn shown_key(path: &str) -> String {
    format!("item info:{path}")
}

impl ItemWindow {
    pub fn new(shown: Shown) -> Self {
        Self {
            shown,
            position: DEFAULT_PLACE,
            scroll: 0,
            drag: None,
            resizing: None,
            thumb: None,
            height: BASE_HEIGHT,
            rows: 0,
            floor: 0.0,
            fitted: false,
            glass_lines: std::cell::Cell::new(0),
            card: item_card::Card::default(),
            name: Vec::new(),
            piece: None,
            buttons: [None; 4],
            moves_open: false,
            copied: None,
            glass_cells: Vec::new(),
            compare: false,
        }
    }

    /// Whether the bottom card/enchant strip is shown. In Glass mode, items with 0 slots and 0 enchants omit the
    /// strip instead of drawing four empty boxes.
    fn shows_strip(&self) -> bool {
        if crate::window::glass() { self.shown.has_strip() && !self.glass_cells.is_empty() } else { self.shown.has_strip() }
    }

    /// Computes which of the 4 card/enchant slots are actually available or filled for this item.
    fn active_cells(&self, items: &HashMap<u32, ItemInfo>) -> Vec<usize> {
        if !self.shown.has_strip() || self.shown.forged() {
            return Vec::new();
        }
        let slots = self.slots(items);
        (0..CELLS).filter(|&cell| cell < slots || self.card_in(cell, items).is_some()).collect()
    }

    /// The card or enchant in the strip cell under the pointer, and whether it's an enchant (past the slots).
    pub fn card_under(&self, cursor: [f32; 2], items: &HashMap<u32, ItemInfo>) -> Option<(u32, bool)> {
        let cell = self.cell_at(offset(cursor, self.position.map(|value| -value)))?;
        self.card_in(cell, items).map(|card| (card, cell >= self.slots(items)))
    }

    /// The same item again, changed (appraised): its height is fitted to the new text.
    pub fn reshow(&mut self, shown: Shown) {
        self.shown = shown;
        self.scroll = 0;
        self.fitted = false;
        self.glass_lines.set(0);
        self.glass_cells.clear();
    }

    /// Its text and option rows for this frame: fitted once, the rows each time.
    pub fn layout(&mut self, items: &HashMap<u32, ItemInfo>, messages: &[String], now: u64, texts: &HashMap<u16, String>) -> (LinkedLines, Vec<String>) {
        let lines = self.lines(items, messages, now);
        // rAthena sends unhatched pet eggs and pet gear in the equipment packet with `kind == ITEM_ARMOR` and
        // `location == 0`. Distinguish them from shop armor via their `Type:` description line before fitting height.
        if self.shown.identified
            && self.shown.kind == net::ITEM_ARMOR
            && self.shown.location == 0
            && let Some(desc_type) = description_type(&lines)
        {
            let lower = desc_type.to_ascii_lowercase();
            if lower.contains("monster egg") || lower.contains("pet egg") {
                self.shown.kind = net::ITEM_PET_EGG;
            } else if lower.contains("pet equipment") || lower.contains("cute pet") {
                self.shown.kind = net::ITEM_PET_ARMOR;
            }
        }
        self.glass_cells = self.active_cells(items);
        self.fit(lines.len());
        let options = self.shown.option_lines(texts);
        self.set_rows(options.len());
        (lines, options)
    }

    /// Sets the height from the text, once for the item shown.
    pub fn fit(&mut self, lines: usize) {
        // Glass sizes itself to what it lays out (`arrange`).
        if !self.fitted && !crate::window::glass() {
            self.height = fitted_height(lines, self.shown.has_strip());
            self.fitted = true;
        }
    }

    /// Glass, before each frame: lays the body out from the description's lines, and fits the height to it the first
    /// time. After `layout` (or `lines` and `fit`).
    pub fn arrange(&mut self, lines: &LinkedLines, items: &HashMap<u32, ItemInfo>, moves: &item_card::Moves, font: &Font) {
        if !crate::window::glass() {
            return;
        }
        let info = items.get(&self.shown.item);
        let timed = self.shown.expires != 0 && info.is_some_and(|info| lines.len() > info.description(self.shown.identified).count());
        let rules = (self.moves_open && !moves.is_empty()).then(|| moves.get(&self.shown.item).copied().unwrap_or_default());
        let category = glass_category(&self.shown, info, lines);
        self.card = item_card::Card::of(lines, timed, info.map_or("", |info| &info.name), category, rules, &|text| font.width(text), font.line_height());
        self.glass_lines.set((self.card.height / GLASS_LINE).ceil() as usize);
        let known = self.shown.identified;
        // A garment's text has no position, only its type.
        let kind = description_type(lines);
        self.piece = info
            .filter(|_| known && !self.compare)
            .and_then(|info| equip_preview::Piece::of(&self.shown, info, self.card.position.as_deref().or(kind.as_deref())));
        let weight = self.card.weight.as_ref().map_or(0.0, |weight| font.width(&item_card::weight_words(weight)).ceil() + 34.0 + 8.0);
        let chip = [GLASS_NAME[0] + weight, font.width(&format!("Item ID: {}", self.shown.item)).ceil() + 34.0];
        let page = font.width(PAGE_WORDS).ceil() + 36.0;
        self.buttons = [
            known.then_some(chip),
            (known && !moves.is_empty()).then(|| [16.0, font.width(MOVES_WORDS).ceil() + 38.0]),
            known.then_some([GLASS_WIDTH - 22.0 - page, page]),
            self.piece.map(|_| [GLASS_PREVIEW[0], GLASS_PREVIEW[2]]),
        ];
        if !self.fitted {
            let around = self.body_y() + GLASS_FOOT + 6.0 + if self.shows_strip() { GLASS_STRIP } else { 0.0 };
            let most = (self.most_height() - self.rows as f32 * ROW).max(around + GLASS_LEAST_BODY);
            let body = (self.card.height / GLASS_LINE).ceil() * GLASS_LINE;
            self.height = (around + body).clamp(around + GLASS_LEAST_BODY, most);
            self.fitted = true;
        }
    }

    /// Glass: its name in large letters, as wide as there is room for.
    pub fn write_name(&mut self, gpu: &Gpu, font: &Font, items: &HashMap<u32, ItemInfo>, (cards, messages, makers): Naming) {
        let item = self.shown.as_item();
        let (name, maker) = inventory::full_name_maker(items, cards, messages, makers, &item, false);
        let room = GLASS_WIDTH - GLASS_NAME[0] - 20.0;
        let large = GLASS_NAME_SIZE / rustnarok_client::text::SIZE;
        // Two lines at the most; words wrap a little short of that.
        let name = crate::glass::fit_bold(font, &name, room * 1.8 / large);
        let color = |color: [u8; 3]| if color == [0, 0, 0] { crate::glass::GOLD_TEXT } else { crate::glass::adapt_text_color(color) };
        let pieces: LinkedLine = title_pieces(&name, maker, &item, items).into_iter().map(|(piece, ink, _)| (color(ink), piece, None)).collect();
        let lines = wrap_linked_line(&pieces, room, &|text| font.ui_bold_width(text) * large);
        self.name =
            lines.iter().take(2).map(|line| line.iter().map(|(color, piece, _)| gpu.bold_sized(font, piece, *color, GLASS_NAME_SIZE)).collect()).collect();
    }

    /// The number was copied: its chip says so for a while.
    pub fn copy_id(&mut self) -> String {
        self.copied = Some(std::time::Instant::now());
        self.shown.item.to_string()
    }

    /// Opens or shuts the move restrictions; the height follows.
    pub fn toggle_moves(&mut self) {
        self.moves_open = !self.moves_open;
        self.scroll = 0;
        self.fitted = false;
    }

    /// The option rows it shows, each frame; alone, nothing beside it sets its height.
    pub fn set_rows(&mut self, rows: usize) {
        self.rows = rows;
        self.floor = 0.0;
    }

    /// The whole height: text, option rows and strip.
    fn total(&self) -> f32 {
        (self.height + self.rows as f32 * ROW).max(self.floor)
    }

    /// The top of an option row, window-local.
    fn row_at(&self, row: usize) -> f32 {
        self.upper() + row as f32 * ROW
    }

    /// Where it is and how big, for the test driver.
    pub fn area(&self) -> [f32; 4] {
        [self.position[0], self.position[1], win_width(), self.total()]
    }

    /// Held by its top band.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// How many slots the item has.
    fn slots(&self, items: &HashMap<u32, ItemInfo>) -> usize {
        items.get(&self.shown.item).filter(|_| self.shown.identified).map_or(0, |info| usize::from(info.slots.min(4)))
    }

    /// How tall the window is above its option rows and strip.
    fn upper(&self) -> f32 {
        let (strip, foot) = if crate::window::glass() { (GLASS_STRIP, GLASS_FOOT) } else { (STRIP, 0.0) };
        self.total() - self.rows as f32 * ROW - foot - if self.shows_strip() { strip } else { 0.0 }
    }

    /// How many text lines show.
    fn shown_lines(&self) -> usize {
        if crate::window::glass() {
            ((self.upper() - self.body_y() - 5.0) / GLASS_LINE).max(1.0) as usize
        } else {
            ((self.upper() - TEXT_LESS) / LINE).max(1.0) as usize
        }
    }

    fn grip_at(&self) -> [f32; 2] {
        if crate::window::glass() { [GLASS_WIDTH - GRIP_IN, self.total() - GRIP_IN] } else { [WIDTH - GRIP_IN, self.upper() - GRIP_IN] }
    }

    fn view_at(&self) -> [f32; 2] {
        if crate::window::glass() {
            [GLASS_PIC_BOX[0] + (GLASS_PIC_SIZE[0] - VIEW_SIZE[0]) * 0.5, GLASS_PIC_BOX[1] + GLASS_PIC_SIZE[1] - VIEW_SIZE[1] - 4.0]
        } else {
            VIEW
        }
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let w = win_width();
        let local = offset(cursor, self.position.map(|value| -value));
        if !contains([0.0; 2], [w, self.total()], local) {
            return None;
        }
        let close_hit =
            if crate::window::glass() { crate::glass::tech_title_hit(w, local) == Some(window::TitleHit::Close) } else { contains(CLOSE, [11.0, 11.0], local) };
        let grip_drag = if crate::window::glass() { local[1] < crate::glass::TECH_HEADER_H } else { local[1] < DRAG_BAND[1] && local[0] > DRAG_BAND[0] };
        let button = [Hit::Id, Hit::Moves, Hit::Page, Hit::Preview]
            .into_iter()
            .enumerate()
            .find(|&(n, _)| crate::window::glass() && self.button_at(n).is_some_and(|[x, y, w, h]| contains([x, y], [w, h], local)));
        let on_bar =
            crate::window::glass() && self.scroll_thumb().is_some_and(|[.., track]| contains([w - GLASS_BAR[0], self.body_y()], [GLASS_BAR[1], track], local));
        Some(if close_hit && !self.compare {
            Hit::Close
        } else if let Some((_, hit)) = button {
            hit
        } else if contains(self.grip_at(), [GRIP_SIZE; 2], local) {
            Hit::Resize
        } else if self.shown.card && contains(self.view_at(), VIEW_SIZE, local) {
            Hit::View
        } else if on_bar {
            Hit::Thumb
        } else if grip_drag {
            Hit::Grip
        } else {
            Hit::Window
        })
    }

    /// Glass: a button's place in the window (see `buttons`).
    fn button_at(&self, button: usize) -> Option<[f32; 4]> {
        let [x, width] = self.buttons[button]?;
        Some(match button {
            0 => [x, GLASS_CHIPS_Y + self.name_down(), width, GLASS_CHIP_H],
            3 => [x, GLASS_PREVIEW[1], width, GLASS_PREVIEW[3]],
            _ => [x, self.total() - GLASS_FOOT + 9.0, width, GLASS_BUTTON_H],
        })
    }

    /// Glass: how far a name on two lines moves what's under it, and where the body starts.
    fn name_down(&self) -> f32 {
        if self.name.len() > 1 { GLASS_NAME_LINE } else { 0.0 }
    }

    fn body_y(&self) -> f32 {
        GLASS_BODY[1] + if self.piece.is_some() { GLASS_PREVIEW_DOWN } else { 0.0 }
    }

    /// The strip's cell under `local`: below the strip's top + 3, every 25 px from x 3 (or active 34×34 cells in Glass).
    fn cell_at(&self, local: [f32; 2]) -> Option<usize> {
        if !self.shows_strip() {
            return None;
        }
        if crate::window::glass() {
            let y0 = self.total() - GLASS_CELL_UP;
            if local[1] < y0 || local[1] > y0 + GLASS_CELL {
                return None;
            }
            for (pos, &cell) in self.glass_cells.iter().enumerate() {
                let x0 = GLASS_CELL_X + pos as f32 * GLASS_CELL_STEP;
                if local[0] >= x0 && local[0] <= x0 + GLASS_CELL {
                    return Some(cell);
                }
            }
            return None;
        }
        if local[1] <= self.total() - (CELL_UP - 1.0) {
            return None;
        }
        let cell = ((local[0] - 3.0) / CELL_STEP).floor();
        (cell >= 0.0 && (cell as usize) < CELLS).then_some(cell as usize)
    }

    /// The card or enchant in a cell: a known item (none on forged or brewed pieces).
    fn card_in(&self, cell: usize, items: &HashMap<u32, ItemInfo>) -> Option<u32> {
        let card = self.shown.cards[cell];
        (!self.shown.forged() && card != 0 && items.contains_key(&card)).then_some(card)
    }

    /// What a strip cell shows: a card or enchant (its name white in a slot, past them in the enchants' colour), else
    /// an open slot or one past the slots; nothing on a forged or brewed piece.
    fn cell(&self, cell: usize, items: &HashMap<u32, ItemInfo>) -> Option<Cell> {
        if self.shown.forged() {
            return None;
        }
        let slots = self.slots(items);
        Some(match self.card_in(cell, items) {
            Some(card) if cell < slots => Cell::Card(card, [255; 3]),
            Some(card) => Cell::Card(card, inventory::ENCHANTED[inventory::enchants(&self.shown.as_item(), items).clamp(1, 4) - 1]),
            None if cell < slots => Cell::Open,
            None => Cell::Closed,
        })
    }

    /// The illustration button and the filled card cells, for the test driver.
    pub fn button_boxes(&self, items: &HashMap<u32, ItemInfo>) -> Vec<(String, [f32; 4])> {
        let mut boxes = Vec::new();
        if self.shown.card {
            let corner = offset(self.position, self.view_at());
            boxes.push(("card_picture".into(), [corner[0], corner[1], VIEW_SIZE[0], VIEW_SIZE[1]]));
        }
        if self.shows_strip() {
            if crate::window::glass() {
                for (pos, &cell) in self.glass_cells.iter().enumerate() {
                    if let Some(card) = self.card_in(cell, items) {
                        let corner = offset(self.position, [GLASS_CELL_X + pos as f32 * GLASS_CELL_STEP, self.total() - GLASS_CELL_UP]);
                        boxes.push((format!("card:{card}"), [corner[0], corner[1], GLASS_CELL, GLASS_CELL]));
                    }
                }
            } else {
                for cell in 0..CELLS {
                    if let Some(card) = self.card_in(cell, items) {
                        let corner = offset(self.position, [CELL_X + cell as f32 * CELL_STEP, self.total() - CELL_UP]);
                        boxes.push((format!("card:{card}"), [corner[0], corner[1], CELL, CELL]));
                    }
                }
            }
        }
        for (n, name) in ["item_id", "item_moves", "item_page", "item_preview"].into_iter().enumerate().filter(|_| crate::window::glass()) {
            boxes.extend(self.button_at(n).map(|[x, y, w, h]| (name.to_owned(), [self.position[0] + x, self.position[1] + y, w, h])));
        }
        let grip = offset(self.position, self.grip_at());
        boxes.push(("item_resize".into(), [grip[0], grip[1], GRIP_SIZE, GRIP_SIZE]));
        boxes
    }

    pub fn start_drag(&mut self, cursor: [f32; 2]) {
        self.drag = Some(offset(cursor, self.position.map(|value| -value)));
    }

    /// Held by the height grip.
    pub fn start_resize(&mut self, cursor: [f32; 2]) {
        self.resizing = Some((cursor[1], self.total() - self.rows as f32 * ROW));
    }

    /// The least height of its text and strip.
    fn least_height(&self) -> f32 {
        if crate::window::glass() {
            self.body_y() + GLASS_FOOT + 6.0 + GLASS_LEAST_BODY + if self.shows_strip() { GLASS_STRIP } else { 0.0 }
        } else if self.shown.has_strip() {
            LEAST_WITH_STRIP
        } else {
            BASE_HEIGHT
        }
    }

    fn most_height(&self) -> f32 {
        if crate::window::glass() { (crate::screen()[1] - self.position[1] - 12.0).clamp(GLASS_MOST_HEIGHT, GLASS_TALL) } else { MOST_HEIGHT }
    }

    /// The height of the window beside it, whose grip is held.
    fn take_height(&mut self, held: &ItemWindow) {
        self.height = (held.height + held.rows as f32 * ROW - self.rows as f32 * ROW).max(self.least_height());
        self.fitted = true;
    }

    /// Glass: how far down the scroll bar its thumb is, how long it is, and the bar's length; None when all shows.
    fn scroll_thumb(&self) -> Option<[f32; 3]> {
        let (lines, shown) = (self.glass_lines.get(), self.shown_lines());
        let last = lines.checked_sub(shown).filter(|&last| last > 0)?;
        let track = shown as f32 * GLASS_LINE;
        let thumb = (track * shown as f32 / lines as f32).clamp(16.0, track);
        Some([(track - thumb) * self.scroll.min(last) as f32 / last as f32, thumb, track])
    }

    /// Held by the scroll bar: by its thumb, or a press beside it brings the thumb there.
    pub fn start_thumb(&mut self, cursor: [f32; 2]) {
        let Some([down, thumb, _]) = self.scroll_thumb() else { return };
        let from = cursor[1] - self.position[1] - self.body_y() - down;
        self.thumb = Some(if (0.0..=thumb).contains(&from) { from } else { thumb * 0.5 });
        self.drag_to(cursor);
    }

    /// Follows the pointer: the window by its top band (`window::dragged_to`), or its height by the grip.
    pub fn drag_to(&mut self, cursor: [f32; 2]) {
        if let Some(grab) = self.drag {
            self.position = window::dragged_to(offset(cursor, grab.map(|value| -value)), [win_width(), self.total()]);
        }
        if let (Some(grab), Some([_, thumb, track])) = (self.thumb, self.scroll_thumb()) {
            let last = self.glass_lines.get() - self.shown_lines();
            let part = (cursor[1] - self.position[1] - self.body_y() - grab) / (track - thumb).max(1.0);
            self.scroll = (part.clamp(0.0, 1.0) * last as f32).round() as usize;
        }
        if let Some((from, height)) = self.resizing {
            self.height = (height + cursor[1] - from).clamp(self.least_height(), self.most_height());
            self.fitted = true;
        }
    }

    pub fn drop_drag(&mut self) -> bool {
        self.drag.take().is_some() | self.resizing.take().is_some() | self.thumb.take().is_some()
    }

    /// The wheel: 3 lines a notch, while the text is longer than the window shows.
    pub fn scroll_by(&mut self, notches: i32, lines: usize) {
        let total = if crate::window::glass() && self.glass_lines.get() > 0 { self.glass_lines.get() } else { lines };
        let last = total.saturating_sub(self.shown_lines());
        self.scroll = (self.scroll as i32 + notches * WHEEL_LINES).clamp(0, last as i32) as usize;
    }

    /// The description's lines, cut to their characters: a rental's time left (by `now`, Unix seconds) first. Its
    /// `<NAVI>`, `<ITEM>` and other link tags become links, as in NPC text. In Glass mode, lines stay as whole
    /// paragraphs here and wrap cleanly on word boundaries using actual font metrics in `draw()`.
    pub fn lines(&self, items: &HashMap<u32, ItemInfo>, messages: &[String], now: u64) -> LinkedLines {
        let Some(info) = items.get(&self.shown.item) else { return Vec::new() };
        let cols = if crate::window::glass() { usize::MAX } else { LINE_COLUMNS };
        let mut color = [0, 0, 0];
        let mut lines = LinkedLines::new();
        let name_of = |item: &links::ItemLink| inventory::item_name(items, item.id, true, item.refine);
        if let Some(rental) = rental_line(messages.get(TIME_LEFT).map_or("", String::as_str), self.shown.expires, now) {
            lines.extend(cut(&rental, RENTAL_COLUMNS.max(cols), &mut color));
        }
        for line in info.description(self.shown.identified) {
            lines.extend(cut(&links::mark(line, &name_of), cols, &mut color));
        }
        lines
    }

    /// Its item's picture file.
    pub fn picture(&self, items: &HashMap<u32, ItemInfo>) -> Option<String> {
        items.get(&self.shown.item).map(|info| picture_path(info, self.shown.identified))
    }

    /// The pictures to load: the item's, and its cards' icons.
    pub fn images(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let mut paths: Vec<String> = self.picture(items).into_iter().collect();
        paths.extend(self.shown.cards.iter().filter(|&&card| card > 0).filter_map(|card| items.get(card).map(|info| inventory::icon_path(info, true))));
        paths
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: Option<&'a crate::glass::Assets>,
        images: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        (cards, messages, makers): Naming,
        font: &Font,
        lines: &LinkedLines,
        options: &[String],
        previewed: bool,
        pointer: [f32; 2],
    ) -> Vec<([f32; 4], links::Target)> {
        let at = |local: [f32; 2]| offset(self.position, local);
        let [x, y] = self.position;
        let info = items.get(&self.shown.item);
        let item = self.shown.as_item();
        let (name, maker) = inventory::full_name_maker(items, cards, messages, makers, &item, false);
        let fitted = crate::window::fit(font, &name, TITLE_WIDTH);

        if let Some(glass) = glass {
            let (w, total_h) = (GLASS_WIDTH, self.total());
            let title = if self.compare { "EQUIPPED" } else { "ITEM INFO" };
            let title_width = font.ui_bold_width(title);
            if self.compare {
                glass.tech.draw_panel_frame(layer, [x, y], [w, total_h], title, title_width);
            } else {
                glass.tech.draw_closing_frame(layer, glass, [x, y], [w, total_h], title, title_width, pointer);
            }
            glass.item_card.draw_corners(layer, [x, y], [w, total_h]);
            let hit = self.hit(pointer);
            let art = &glass.item_card;

            // The portrait, gold round a graded piece.
            let frame_slot = if self.shown.grade > 0 { &glass.tech.node_gold } else { &glass.slot_hover };
            frame_slot.draw(layer, at(GLASS_PIC_BOX), GLASS_PIC_SIZE);
            glass.slot.draw(layer, at(offset(GLASS_PIC_BOX, [3.0; 2])), GLASS_PIC_SIZE.map(|side| side - 6.0));
            if let Some((_, color)) = self.card.tags.first() {
                layer.sprites.push((art.glow(*color), at(offset(GLASS_PIC_BOX, [4.0; 2])), GLASS_PIC_SIZE.map(|side| side - 8.0)));
            }
            if let Some(Some(picture)) = info.and_then(|info| images.get(&shown_key(&picture_path(info, self.shown.identified)))) {
                let [most_w, most_h] = GLASS_PIC_SIZE.map(|side| side - 10.0);
                let scale = (most_w / picture.size[0].max(1.0)).min(most_h / picture.size[1].max(1.0)).min(1.0);
                let size = picture.size.map(|side| (side * scale).floor());
                let corner = std::array::from_fn(|side| GLASS_PIC_BOX[side] + ((GLASS_PIC_SIZE[side] - size[side]) * 0.5).floor());
                layer.sprites.push((picture, at(corner), size));
            }
            if self.shown.card {
                crate::glass::draw_label_button(layer, glass, font, at(self.view_at()), VIEW_SIZE, "VIEW", false, true, hit == Some(Hit::View));
            }

            // The name, its tags, and the weight and number in chips.
            for (row, line) in self.name.iter().enumerate() {
                let mut left = GLASS_NAME[0];
                for piece in line {
                    let top = GLASS_NAME[1] + row as f32 * GLASS_NAME_LINE + ((26.0 - piece.size[1]) * 0.5).floor();
                    layer.sprites.push((piece, at([left, top]), piece.size));
                    left += piece.size[0];
                }
            }
            let middle = |height: f32| ((height - font.line_height()) * 0.5).floor();
            let mut left = GLASS_NAME[0];
            let (tags_y, chips_y) = (GLASS_TAGS_Y + self.name_down(), GLASS_CHIPS_Y + self.name_down());
            for (words, color) in &self.card.tags {
                let words = crate::glass::fit_bold(font, words, w - left - 36.0);
                let width = font.ui_bold_width(&words).ceil() + 18.0;
                art.pill(*color).draw(layer, at([left, tags_y]), [width, GLASS_TAG_H]);
                crate::glass::shadowed(layer, words, at([left + 9.0, tags_y + middle(GLASS_TAG_H)]), *color, true);
                left += width + 6.0;
            }
            let icon = |layer: &mut Layer<'a>, texture: &'a Texture, [x, y]: [f32; 2], height: f32| {
                layer.sprites.push((texture, at([x, y + ((height - texture.size[1]) * 0.5).floor()]), texture.size));
            };
            let pair = |layer: &mut Layer<'a>, key: &str, value: &str, [x, y]: [f32; 2]| {
                crate::glass::shadowed(layer, key.to_owned(), at([x, y]), crate::glass::MUTED, false);
                crate::glass::shadowed(layer, value.to_owned(), at([x + font.width(key), y]), crate::glass::TEXT, false);
            };
            if let Some(weight) = &self.card.weight {
                let width = font.width(&item_card::weight_words(weight)).ceil() + 34.0;
                glass.tech.tag_pill.draw(layer, at([GLASS_NAME[0], chips_y]), [width, GLASS_CHIP_H]);
                icon(layer, &art.weight, [GLASS_NAME[0] + 9.0, chips_y], GLASS_CHIP_H);
                pair(layer, "Weight: ", weight, [GLASS_NAME[0] + 25.0, chips_y + middle(GLASS_CHIP_H)]);
            }
            if let Some([x, y, width, height]) = self.button_at(0) {
                let lit = hit == Some(Hit::Id);
                (if lit { &glass.slot_cyan } else { &glass.tech.tag_pill }).draw(layer, at([x, y]), [width, height]);
                if self.copied.is_some_and(|at| at.elapsed() < COPIED) {
                    let place = crate::glass::centred_text(font, at([x, y]), [width, height], "Copied", true);
                    crate::glass::shadowed(layer, "Copied".to_owned(), place, item_card::GOOD, true);
                } else {
                    pair(layer, "Item ID: ", &self.shown.item.to_string(), [x + 9.0, y + middle(height)]);
                    icon(layer, &art.copy, [x + width - 20.0, y], height);
                }
            }
            if let Some(time) = &self.card.time {
                crate::glass::shadowed(layer, time.clone(), at([GLASS_NAME[0], GLASS_TIME_Y + self.name_down()]), crate::glass::GOLD_TEXT, false);
            }

            if let Some([x, y, width, height]) = self.button_at(3) {
                let lit = previewed || hit == Some(Hit::Preview);
                (if previewed { &glass.tech.node_selected } else { &glass.tech.btn_secondary[usize::from(lit)] }).draw(layer, at([x, y]), [width, height]);
                let from = x + ((width - font.ui_bold_width("PREVIEW") - 20.0) * 0.5).floor();
                icon(layer, &art.eye, [from, y], height);
                let color = if previewed { crate::glass::GOLD_TEXT } else { item_card::BLUE };
                crate::glass::shadowed(layer, "PREVIEW".to_owned(), at([from + 20.0, y + middle(height)]), color, true);
            }

            // The body, cut to its place, scrolled by whole steps.
            let last = self.glass_lines.get().saturating_sub(self.shown_lines());
            let scroll = self.scroll.min(last) as f32 * GLASS_LINE;
            let [body_x, body_y] = at([GLASS_BODY[0], self.body_y()]);
            let view = [body_x, body_y, item_card::WIDTH, self.upper() - self.body_y() - 2.0];
            layer.clipped(Some(view));
            let boxes = self.card.draw(layer, glass, [body_x, body_y - scroll], view, font);
            layer.clipped(None);
            if let Some([down, thumb, track]) = self.scroll_thumb() {
                let bar = [x + w - 12.0, body_y];
                layer.sprites.push((&glass.scroll_track, bar, [4.0, track]));
                // Wider under the pointer, to be seen as something to pull.
                let (left, width) = if self.thumb.is_some() || hit == Some(Hit::Thumb) { (-1.0, 6.0) } else { (0.0, 4.0) };
                layer.sprites.push((&glass.scroll_thumb, offset(bar, [left, down.floor()]), [width, thumb]));
            }

            // The buttons along the bottom.
            layer.sprites.push((&glass.tech.rule_line, at([16.0, total_h - GLASS_FOOT + 2.0]), [w - 32.0, 1.0]));
            for (n, words, over) in [(1, MOVES_WORDS, Hit::Moves), (2, PAGE_WORDS, Hit::Page)] {
                let Some([x, y, width, height]) = self.button_at(n) else { continue };
                let lit = hit == Some(over);
                glass.tech.btn_secondary[usize::from(lit || (n == 1 && self.moves_open))].draw(layer, at([x, y]), [width, height]);
                icon(layer, if n == 1 { &glass.tech.icon_lock[0] } else { &art.link }, [x + 10.0, y], height);
                let color = if lit {
                    crate::glass::GOLD_TEXT
                } else if n == 1 {
                    crate::glass::TEXT
                } else {
                    item_card::BLUE
                };
                crate::glass::shadowed(layer, words.to_owned(), at([x + 28.0, y + middle(height)]), color, false);
            }

            // Subtle gold corner resize indicator.
            let grip = at(self.grip_at());
            for step in 0..3 {
                let off = step as f32 * 4.0;
                layer.sprites.push((&glass.tech.line_gold, [grip[0] + 4.0 + off, grip[1] + 12.0 - off], [10.0 - off, 1.0]));
            }

            // Random option rows in sleek dark-glass strips.
            for row in 0..self.rows {
                let ry = self.row_at(row);
                glass.tech.row_bar.draw(layer, at([16.0, ry + 1.0]), [w - 32.0, ROW - 2.0]);
                if let Some(text) = options.get(row) {
                    crate::glass::shadowed(layer, text.clone(), at([24.0, ry + 3.0]), [0x9E, 0xDC, 0xFF], false);
                }
            }

            // 6. Bottom active sockets / enchants section (omitted cleanly when an item has 0 slots and 0 enchants).
            if !self.shows_strip() {
                return boxes;
            }
            let slots = self.slots(items);
            let has_slots = slots > 0;
            let has_enchants = self.glass_cells.iter().any(|&c| c >= slots);
            let strip_title = match (has_slots, has_enchants, self.card.costume) {
                (true, true, _) => "SOCKETS & ENCHANTS",
                (true, false, _) => "SOCKETS",
                (false, true, true) => "COSTUME ENCHANTS",
                (false, true, false) => "ENCHANTS",
                (false, false, _) => "SOCKETS & ENCHANTS",
            };
            let strip_top = total_h - GLASS_STRIP - GLASS_FOOT;
            crate::glass::shadowed(layer, strip_title.to_owned(), at([GLASS_CELL_X, strip_top + 8.0]), crate::glass::GOLD_TEXT, true);
            let filled = self.glass_cells.iter().filter(|&&cell| self.card_in(cell, items).is_some()).count();
            let filled = format!("{filled} / {} Occupied", self.glass_cells.len());
            let filled_at = w - 18.0 - font.width(&filled).ceil();
            let rule = GLASS_CELL_X + font.ui_bold_width(strip_title).ceil() + 8.0;
            layer.sprites.push((&glass.tech.rule_line, at([rule, strip_top + 8.0 + (font.line_height() * 0.5).floor()]), [filled_at - rule - 8.0, 1.0]));
            crate::glass::shadowed(layer, filled, at([filled_at, strip_top + 8.0]), crate::glass::MUTED, false);
            let hovered = self.cell_at(offset(pointer, self.position.map(|value| -value)));
            for (pos, &cell) in self.glass_cells.iter().enumerate() {
                let corner = at([GLASS_CELL_X + pos as f32 * GLASS_CELL_STEP, total_h - GLASS_CELL_UP]);
                match self.cell(cell, items) {
                    Some(Cell::Card(card, color)) => {
                        let tile = if hovered == Some(cell) { &glass.slot_hover } else { &glass.slot_cyan };
                        tile.draw(layer, corner, [GLASS_CELL, GLASS_CELL]);
                        if let Some(Some(icon)) = items.get(&card).and_then(|info| images.get(&inventory::icon_path(info, true))) {
                            layer.sprites.push((icon, [corner[0] + 5.0, corner[1] + 5.0], [GLASS_CELL - 10.0, GLASS_CELL - 10.0]));
                        }
                        if hovered == Some(cell) {
                            let cname = items.get(&card).map_or("", |info| info.name.as_str());
                            let place = at([GLASS_CELL_X + pos as f32 * GLASS_CELL_STEP, total_h - GLASS_CELL_UP - 22.0]);
                            crate::window::tooltip(tooltip, chrome, font, cname, place, color);
                        }
                    }
                    Some(Cell::Open) => {
                        let tile = if hovered == Some(cell) { &glass.slot_hover } else { &glass.slot };
                        tile.draw(layer, corner, [GLASS_CELL, GLASS_CELL]);
                        let dot = "◇";
                        let dx = corner[0] + ((GLASS_CELL - font.width(dot)) * 0.5).floor();
                        let dy = corner[1] + ((GLASS_CELL - font.line_height()) * 0.5).floor();
                        crate::glass::shadowed(layer, dot.to_owned(), [dx, dy], crate::glass::GOLD_TEXT, false);
                    }
                    Some(Cell::Closed) | None => {}
                }
            }
            return boxes;
        }

        // The sys box (its grade's for an enchant grade) with the background on it, and the strip's own box.
        // The compare window has its own.
        let grade = usize::from(self.shown.grade).min(4);
        let (sysbox, background) =
            if self.compare { (&assets.compare_box, &assets.compare_background) } else { (&assets.boxes[grade], &assets.backgrounds[grade]) };
        pickup::draw_sysbox(layer, chrome, sysbox, [x, y, WIDTH, self.upper()]);
        layer.sprites.push((background, at([0.0, 0.0]), background.size));
        if let Some(Some(picture)) = info.and_then(|info| images.get(&picture_path(info, self.shown.identified))) {
            layer.sprites.push((picture, at(PICTURE), picture.size));
        }
        // The title, each piece over its shadow, cut to 180 px: the whole name without " [slots]".
        let mut left = TITLE[0];
        for (piece, color, shadow) in title_pieces(&fitted, maker, &item, items) {
            layer.texts.push((piece.clone(), at([left + 1.0, TITLE[1] + 1.0]), shadow));
            layer.texts.push((piece.clone(), at([left, TITLE[1]]), color));
            left += font.width(&piece);
        }
        if self.shown.card {
            let view = &assets.view[usize::from(self.hit(pointer) == Some(Hit::View))];
            layer.sprites.push((view, at(self.view_at()), VIEW_SIZE));
        }
        let close = &assets.close[usize::from(self.hit(pointer) == Some(Hit::Close))];
        layer.sprites.push((close, at(CLOSE), close.size));
        // Links in the NPC text's link colour, underlined, and clickable.
        let mut boxes = Vec::new();
        for (row, pieces) in lines.iter().skip(self.scroll).take(self.shown_lines()).enumerate() {
            let mut x = TEXT[0];
            let y = TEXT[1] + row as f32 * LINE;
            for (color, piece, link) in pieces {
                let width = font.width(piece);
                let color = link.as_ref().map_or(*color, links::Target::npc_color);
                layer.texts.push((piece.clone(), at([x, y]), color));
                if let Some(link) = link {
                    layer.sprites.push((&assets.link_line, at([x, y + font.line_height() - 1.0]), [width, 1.0]));
                    let [left, top] = at([x, y]);
                    boxes.push(([left, top, width, font.line_height()], link.clone()));
                }
                x += width;
            }
        }
        let grip = if self.compare { &assets.compare_resize } else { &assets.resize };
        layer.sprites.push((grip, at(self.grip_at()), grip.size));

        // The option rows and the card strip take the plain box (the compare window's own), never a grade's.
        let inner = if self.compare { &assets.compare_box } else { &assets.boxes[0] };
        // A boxed row per random option, then empty ones to keep level with the window beside it.
        for row in 0..self.rows {
            pickup::draw_sysbox(layer, chrome, inner, [x, y + self.row_at(row), WIDTH, ROW]);
            if let Some(text) = options.get(row) {
                layer.texts.push((text.clone(), at(offset([0.0, self.row_at(row)], ROW_TEXT)), [0, 0, 0]));
            }
        }

        // The card strip: four cells, a card or enchant's icon, else an open slot or one past the slots; a forged or
        // brewed piece shows nothing in it. The name of the one under the pointer above it.
        if !self.shown.has_strip() {
            return boxes;
        }
        let height = self.total();
        pickup::draw_sysbox(layer, chrome, inner, [x, y + height - STRIP, WIDTH, STRIP]);
        let (empty, disabled) =
            if self.compare { (&assets.compare_empty_slot, &assets.compare_disabled_slot) } else { (&assets.empty_slot, &assets.disabled_slot) };
        let hovered = self.cell_at(offset(pointer, self.position.map(|value| -value)));
        for cell in 0..CELLS {
            let corner = at([CELL_X + cell as f32 * CELL_STEP, height - CELL_UP]);
            match self.cell(cell, items) {
                Some(Cell::Card(card, color)) => {
                    if let Some(Some(icon)) = items.get(&card).and_then(|info| images.get(&inventory::icon_path(info, true))) {
                        layer.sprites.push((icon, corner, [CELL, CELL]));
                    }
                    if hovered == Some(cell) {
                        let name = items.get(&card).map_or("", |info| info.name.as_str());
                        let place = at([CELL_X + cell as f32 * CELL_STEP, height - CELL_NAME_UP]);
                        crate::window::tooltip(tooltip, chrome, font, name, place, color);
                    }
                }
                Some(Cell::Open) => layer.sprites.push((empty, corner, [CELL, CELL])),
                Some(Cell::Closed) => layer.sprites.push((disabled, corner, [CELL, CELL])),
                None => {}
            }
        }
        boxes
    }
}

/// Picture names from the card-picture table. A line is `id#name#`, and some lines carry a second name.
pub struct CardPictures {
    names: HashMap<u32, Vec<String>>,
}

const CARD_ILLUST: &str = "data\\num2cardillustnametable.txt";
const CARD_ILLUST_ID: &str = "data\\idnum2cardillustnametable.txt";

impl CardPictures {
    pub fn load(grf: &Grf) -> Self {
        let text = |path: &str| grf.read(path).map(|bytes| encoding_rs::EUC_KR.decode_without_bom_handling(&bytes).0.into_owned()).unwrap_or_default();
        // ponytail: both file names show up in client data. The picture uses the first name on the line. Keeping the
        // file and the column the player's data.grf actually has would replace reading both.
        let mut pictures = Self::parse(&text(CARD_ILLUST));
        for (id, names) in Self::parse(&text(CARD_ILLUST_ID)).names {
            pictures.names.entry(id).or_insert(names);
        }
        pictures
    }

    pub fn parse(text: &str) -> Self {
        let mut names = HashMap::new();
        for line in text.lines() {
            let mut parts = line.split('#');
            let Some(id) = parts.next().and_then(|id| id.trim().parse::<u32>().ok()) else { continue };
            let found: Vec<String> = parts.map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect();
            if !found.is_empty() {
                names.insert(id, found);
            }
        }
        Self { names }
    }

    /// Every name on the card's line. The picture uses the first.
    pub fn names(&self, id: u32) -> &[String] {
        self.names.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The picture's name: the first one on the line.
    pub fn name(&self, id: u32) -> Option<&str> {
        self.names(id).first().map(String::as_str)
    }
}

/// `cardbmp\<name>.bmp` under the interface textures.
pub fn cardbmp_path(name: &str) -> String {
    format!("{UI}cardbmp\\{name}.bmp")
}

/// The card's picture: 300 × 417 at ((W − 640) / 2, 0), a title bar with the close button alone and the card's name,
/// the picture unscaled under it.
pub struct CardView {
    pub path: String,
    /// Which card, for its button to close it again.
    pub card: u32,
    pub name: String,
    pub position: [f32; 2],
    drag: Option<[f32; 2]>,
}

const CARD_VIEW: [f32; 2] = [300.0, 417.0];
const CARD_PICTURE: [f32; 2] = [0.0, 17.0];
const CARD_NAME: [f32; 2] = [10.0, 3.0];
const CARD_CLOSE: [f32; 2] = [CARD_VIEW[0] - 14.0, 3.0];

/// Where a card's picture opens on a screen this size.
pub fn card_view_place(screen: [f32; 2]) -> [f32; 2] {
    [((screen[0] - 640.0) / 2.0).floor(), 0.0]
}

#[derive(Debug, PartialEq)]
pub enum ViewHit {
    Close,
    Grip,
    Window,
}

impl CardView {
    pub fn new(path: String, card: u32, name: String, screen: [f32; 2]) -> Self {
        Self { path, card, name, position: card_view_place(screen), drag: None }
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<ViewHit> {
        let local = offset(cursor, self.position.map(|value| -value));
        if !contains([0.0; 2], CARD_VIEW, local) {
            return None;
        }
        Some(if contains(CARD_CLOSE, [11.0, 11.0], local) {
            ViewHit::Close
        } else if local[1] < CARD_PICTURE[1] {
            ViewHit::Grip
        } else {
            ViewHit::Window
        })
    }

    /// Where it is and how big, for the test driver.
    pub fn area(&self) -> [f32; 4] {
        [self.position[0], self.position[1], CARD_VIEW[0], CARD_VIEW[1]]
    }

    /// Its close button, for the test driver.
    pub fn close_box(&self) -> [f32; 4] {
        let [x, y] = offset(self.position, CARD_CLOSE);
        [x, y, 11.0, 11.0]
    }

    pub fn start_drag(&mut self, cursor: [f32; 2]) {
        self.drag = Some(offset(cursor, self.position.map(|value| -value)));
    }

    pub fn drag_to(&mut self, cursor: [f32; 2]) {
        if let Some(grab) = self.drag {
            self.position = window::dragged_to(offset(cursor, grab.map(|value| -value)), CARD_VIEW);
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn drop_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, chrome: &'a Chrome, assets: &'a Assets, images: &'a HashMap<String, Option<Texture>>, pointer: [f32; 2]) {
        let at = |local: [f32; 2]| offset(self.position, local);
        chrome.draw_title_bar(layer, at([0.0, 0.0]), CARD_VIEW[0]);
        layer.texts.push((self.name.clone(), at(offset(CARD_NAME, [1.0, 1.0])), chrome.look.title_shadow));
        layer.texts.push((self.name.clone(), at(CARD_NAME), chrome.look.title));
        let close = &assets.close[usize::from(self.hit(pointer) == Some(ViewHit::Close))];
        layer.sprites.push((close, at(CARD_CLOSE), close.size));
        layer.sprites.push((&chrome.white, at(CARD_PICTURE), [CARD_VIEW[0], CARD_VIEW[1] - CARD_PICTURE[1]]));
        if let Some(Some(picture)) = images.get(&self.path) {
            layer.sprites.push((picture, at(CARD_PICTURE), picture.size));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(item: u32, kind: u8, cards: [u32; 4]) -> Shown {
        Shown {
            item,
            identified: true,
            refine: 0,
            cards,
            kind,
            grade: 0,
            broken: false,
            expires: 0,
            card: false,
            location: 0,
            worn: false,
            options: Vec::new(),
        }
    }

    fn items() -> HashMap<u32, ItemInfo> {
        let info = |name: &str, slots| ItemInfo { name: name.into(), slots, ..Default::default() };
        HashMap::from([(1201, info("Knife", 3)), (2301, info("Cotton Shirt", 0)), (4001, info("Poring Card", 0)), (4700, info("STR+1", 0))])
    }

    #[test]
    fn the_same_item_is_its_id_refine_and_cards() {
        let sword = Shown { refine: 4, ..shown(1201, net::ITEM_WEAPON, [4035, 0, 0, 0]) };
        // Another stack, unidentified or broken: still the same.
        assert!(sword.same_item(&Shown { identified: false, broken: true, ..sword.clone() }));
        // A twin with other random options: the same too.
        assert!(sword.same_item(&Shown { options: vec![ItemOption { id: 3, value: 1, param: 0 }], ..sword.clone() }));
        assert!(!sword.same_item(&Shown { refine: 5, ..sword.clone() }));
        assert!(!sword.same_item(&Shown { cards: [0; 4], ..sword.clone() }));
        assert!(!sword.same_item(&Shown { item: 1202, ..sword.clone() }));
        // A link: equipment when it has slots.
        assert_eq!(Shown::of_link(1201, 0, [0; 4], false, &items()).kind, net::ITEM_ARMOR);
        assert_eq!(Shown::of_link(4001, 0, [0; 4], true, &items()).kind, 0);
        let link = crate::links::ItemLink { id: 1201, options: vec![[3, 0, 1]], ..Default::default() };
        let linked = Shown::of_link(1201, 0, [0; 4], false, &items()).with_link(&link);
        assert_eq!(linked.options, [ItemOption { id: 3, value: 1, param: 0 }]);
        // An <ITEML> says whether it's equipment, and its grade: a slotless +7 piece keeps its "+7 [A]".
        let link = crate::links::ItemLink { id: 4001, refine: 7, grade: 4, equip: true, ..Default::default() };
        let linked = Shown::of_link(4001, 7, [0; 4], false, &items()).with_link(&link);
        assert_eq!((linked.kind, linked.grade), (net::ITEM_ARMOR, 4));
    }

    #[test]
    fn opens_a_cards_window_from_the_strip() {
        let items = items();
        let mut knife = ItemWindow::new(shown(1201, net::ITEM_WEAPON, [4001, 0, 0, 4700]));
        knife.fit(4);
        let cell = |cell: f32| offset(knife.position, [CELL_X + 1.0 + cell * CELL_STEP, knife.height - 20.0]);
        // A card in a slot opens as a card; an enchant past the slots as an enchant, without the picture button.
        assert_eq!(knife.card_under(cell(0.0), &items), Some((4001, false)));
        assert_eq!(knife.card_under(cell(3.0), &items), Some((4700, true)));
        assert_eq!(knife.card_under(cell(1.0), &items), None);
        let card = ItemWindow::new(Shown::card(4001, false));
        let enchant = ItemWindow::new(Shown::card(4700, true));
        let view = offset(DEFAULT_PLACE, [VIEW[0] + 2.0, VIEW[1] + 2.0]);
        assert_eq!((card.hit(view), enchant.hit(view)), (Some(Hit::View), Some(Hit::Window)));
        assert!(!card.shown.has_strip());
        // The picture: 300 × 417 at ((W − 640) / 2, 0).
        assert_eq!((card_view_place([1024.0, 768.0]), card_view_place([1280.0, 720.0])), ([192.0, 0.0], [320.0, 0.0]));
        assert_eq!(CardView::new(String::new(), 4001, String::new(), [1024.0, 768.0]).area(), [192.0, 0.0, 300.0, 417.0]);
        assert_eq!((restored_card_place([300.0, 300.0], [1024.0, 768.0]), restored_card_place([2000.0, 300.0], [1024.0, 768.0])), ([300.0, 300.0], CARD_PLACE));
    }

    #[test]
    fn compares_with_whats_worn_in_the_same_slot() {
        let worn = |index, location| InventoryItem { index, location, worn: location, ..Default::default() };
        let items = [worn(1, 2), worn(2, 0x8000), InventoryItem { index: 3, location: 16, ..Default::default() }];
        let of = |location, worn| Shown { location, worn, ..shown(1101, net::ITEM_WEAPON, [0; 4]) };
        // A weapon with the Knife worn, arrows with arrows worn; no armor worn; the worn piece itself; a link.
        assert_eq!(compared(&of(2, false), &items).map(|item| item.index), Some(1));
        assert_eq!(compared(&of(0x8000, false), &items).map(|item| item.index), Some(2));
        assert_eq!(compared(&of(16, false), &items), None);
        assert_eq!(compared(&of(2, true), &items), None);
        assert_eq!(compared(&of(0, false), &items), None);
        // Flush left of the description.
        assert_eq!(compare_place([500.0, 126.0]), [220.0, 126.0]);
    }

    #[test]
    fn fills_in_an_options_text() {
        let texts = HashMap::from([(3, "STR +%d".to_owned()), (10, "MaxSP +%d%%".to_owned())]);
        let option = |id, value| ItemOption { id, value, param: 0 };
        assert_eq!(option_text(&texts, &option(3, 1)).as_deref(), Some("STR +1"));
        assert_eq!(option_text(&texts, &option(10, 3)).as_deref(), Some("MaxSP +3%"));
        assert_eq!(option_text(&texts, &option(99, 3)), None);
        // The rows: an identified item's options that have a text.
        let mut shown = shown(2101, net::ITEM_ARMOR, [0; 4]);
        shown.options = vec![option(3, 1), option(99, 2), option(10, 3)];
        assert_eq!(shown.option_lines(&texts), ["STR +1", "MaxSP +3%"]);
        assert!(Shown { identified: false, ..shown }.option_lines(&texts).is_empty());
    }

    #[test]
    fn grows_both_windows_to_the_longer_option_list() {
        let window = |rows| {
            let mut window = ItemWindow::new(shown(2101, net::ITEM_ARMOR, [0; 4]));
            window.fit(4);
            window.set_rows(rows);
            window
        };
        // No rows: as before.
        let (mut description, mut worn) = (window(0), window(0));
        pair(&mut description, &mut worn);
        assert_eq!((description.area()[3], worn.area()[3]), (175.0, 175.0));
        // Three beside five: both take five rows, so each row sits at the same height on both sides.
        let (mut description, mut worn) = (window(3), window(5));
        pair(&mut description, &mut worn);
        assert_eq!((description.rows, worn.rows), (5, 5));
        assert_eq!((description.area()[3], worn.area()[3]), (175.0 + 5.0 * ROW, 175.0 + 5.0 * ROW));
        assert_eq!(description.row_at(0), worn.row_at(0));
        // The text keeps its lines; the strip stays at the bottom.
        assert_eq!(description.shown_lines(), window(0).shown_lines());
        assert_eq!(description.upper() + 5.0 * ROW + STRIP, description.area()[3]);
        // A taller text on one side: the other grows to it, rows still level.
        let mut long = window(3);
        long.height = 300.0;
        let mut short = window(3);
        pair(&mut long, &mut short);
        assert_eq!(short.area()[3], long.area()[3]);
        assert_eq!(short.row_at(2), long.row_at(2));
        // An unidentified one beside it: no rows, no strip, its own height.
        let mut unknown = ItemWindow::new(Shown { identified: false, ..shown(2101, net::ITEM_ARMOR, [0; 4]) });
        unknown.fit(2);
        unknown.set_rows(0);
        let mut worn = window(3);
        pair(&mut unknown, &mut worn);
        assert_eq!((unknown.rows, unknown.area()[3]), (0, 120.0));
    }

    #[test]
    fn counts_a_rental_down() {
        let template = "Time Left: %d hours %d minutes";
        assert_eq!(rental_line(template, 0, 1_000).as_deref(), None);
        assert_eq!(rental_line(template, 1_000 + 7_500, 1_000).as_deref(), Some("^ff0000Time Left: 2 hours 5 minutes^000000"));
        assert_eq!(rental_line(template, 1_000 + 59, 1_000).as_deref(), Some("^ff0000Time Left: 0 hours 0 minutes^000000"));
        // Past its end: nothing left.
        assert_eq!(rental_line(template, 1_000, 5_000).as_deref(), Some("^ff0000Time Left: 0 hours 0 minutes^000000"));
    }

    #[test]
    fn fits_its_height_to_the_text() {
        assert_eq!(fitted_height(0, false), 120.0);
        assert_eq!(fitted_height(4, false), 120.0);
        assert_eq!(fitted_height(5, false), 138.0);
        assert_eq!(fitted_height(30, false), 450.0);
        // With the card strip: 29 more, at least 175.
        assert_eq!(fitted_height(4, true), 175.0);
        assert_eq!(fitted_height(7, true), 203.0);
        assert_eq!(fitted_height(30, true), 450.0);
        // Once per item: the grip's height then stays.
        let mut window = ItemWindow::new(shown(2301, net::ITEM_ARMOR, [0; 4]));
        window.fit(7);
        assert_eq!(window.height, 203.0);
        window.start_resize([0.0, 500.0]);
        window.drag_to([40.0, 400.0]);
        assert_eq!(window.height, 175.0);
        window.drag_to([40.0, 900.0]);
        assert_eq!(window.height, 450.0);
        assert!(window.drop_drag());
        window.fit(4);
        assert_eq!(window.height, 450.0);
    }

    #[test]
    fn cuts_lines_by_characters() {
        let text = |lines: LinkedLines| lines.iter().map(|line| line.iter().map(|(_, piece, _)| piece.as_str()).collect::<String>()).collect::<Vec<_>>();
        let mut color = [0, 0, 0];
        // Colour codes take no room, and the colour carries.
        let lines = cut("^ff0000Attack^000000 power of this sword is 100", 26, &mut color);
        assert_eq!(text(lines.clone()), ["Attack power of this sword", " is 100"]);
        assert_eq!(lines[0][0], ([0xFF, 0, 0], "Attack".to_owned(), None));
        assert_eq!(color, [0, 0, 0]);
        // A Korean character takes two and isn't split; "\r\n" breaks.
        assert_eq!(text(cut(&format!("{}가나", "a".repeat(23)), 26, &mut color)), [format!("{}가", "a".repeat(23)), "나".to_owned()]);
        assert_eq!(text(cut("one\r\ntwo", 26, &mut color)), ["one", "two"]);
    }

    #[test]
    fn cuts_navigation_links_by_their_words() {
        let line = links::mark("Reward at: <NAVI>[Commissary Officer]<INFO>prt_cas,165,255,0,101,0</INFO></NAVI>", &|_| String::new());
        let mut color = [0, 0, 0];
        let lines = cut(&line, 26, &mut color);
        // Only the words take room: no tag shows, and both pieces of the wrapped link keep its target.
        let shown: Vec<String> = lines.iter().map(|line| line.iter().map(|(_, piece, _)| piece.as_str()).collect()).collect();
        assert_eq!(shown, ["Reward at: [Commissary Off", "icer]"]);
        let navi = links::Target::Navi { map: "prt_cas".into(), cell: [165, 255], rest: Some([0, 101, 0, 0]) };
        assert_eq!(lines[0][1], ([0, 0, 0], "[Commissary Off".to_owned(), Some(navi.clone())));
        assert_eq!(lines[1][0], ([0, 0, 0], "icer]".to_owned(), Some(navi)));
    }

    #[test]
    fn drags_by_its_top_band_only() {
        // Jellopy: no card strip.
        let window = ItemWindow::new(shown(909, 3, [0; 4]));
        let at = |local: [f32; 2]| offset(DEFAULT_PLACE, local);
        assert_eq!(window.hit(at([61.0, 5.0])), Some(Hit::Grip));
        assert_eq!(window.hit(at([59.0, 5.0])), Some(Hit::Window));
        assert_eq!(window.hit(at([61.0, 17.0])), Some(Hit::Window));
        assert_eq!(window.hit(at([CLOSE[0] + 2.0, CLOSE[1] + 2.0])), Some(Hit::Close));
        assert_eq!(window.hit(at([WIDTH - 10.0, 120.0 - 10.0])), Some(Hit::Resize));
        assert_eq!(window.hit(at([WIDTH + 1.0, 5.0])), None);
        // Where it comes back to: as saved, or the game's spot when that's off the screen.
        assert_eq!(restored_place([300.0, 200.0], [1024.0, 768.0]), [300.0, 200.0]);
        assert_eq!(restored_place([1500.0, 200.0], [1024.0, 768.0]), [472.0, 201.0]);
        // Held, it follows the pointer as framed windows do: an edge within 10 px of the screen's goes flush.
        let mut window = window;
        window.start_drag(at([70.0, 5.0]));
        assert!(window.dragging());
        window.drag_to([76.0, 305.0]);
        assert_eq!(window.position, [0.0, 300.0]);
        window.drag_to([176.0, 305.0]);
        assert_eq!(window.position, [106.0, 300.0]);
    }

    #[test]
    fn shows_cards_and_enchants_in_the_strip() {
        let items = items();
        let knife = ItemWindow::new(shown(1201, net::ITEM_WEAPON, [4001, 0, 0, 4700]));
        let cells: Vec<_> = (0..CELLS).map(|cell| knife.cell(cell, &items)).collect();
        let one = inventory::ENCHANTED[0];
        assert_eq!(cells, [Some(Cell::Card(4001, [255; 3])), Some(Cell::Open), Some(Cell::Open), Some(Cell::Card(4700, one))]);
        // Its height grip sits above the strip, and a cell under the pointer is no button.
        let mut window = knife;
        window.fit(4);
        assert_eq!(window.grip_at(), [WIDTH - 17.0, 175.0 - 29.0 - 17.0]);
        // Below h - 26.
        assert_eq!(window.cell_at([CELL_X + 1.0, window.height - 26.0]), None);
        let cell = offset(window.position, [CELL_X + 1.0, window.height - 25.0]);
        assert_eq!(window.cell_at(offset(cell, window.position.map(|value| -value))), Some(0));
        assert_eq!(window.hit(cell), Some(Hit::Window));
        // A slotless shirt with two enchants: past the slots, both in the two-enchant colour.
        let shirt = ItemWindow::new(shown(2301, net::ITEM_ARMOR, [0, 0, 4700, 4700]));
        let two = inventory::ENCHANTED[1];
        assert_eq!(shirt.cell(0, &items), Some(Cell::Closed));
        assert_eq!(shirt.cell(2, &items), Some(Cell::Card(4700, two)));
        // Forged: the strip stays, empty. Unidentified, a card or a pet egg: no strip.
        let forged = ItemWindow::new(shown(1201, net::ITEM_WEAPON, [0x00FF, 5 << 8 | 3, 4, 2]));
        assert!(forged.shown.has_strip());
        assert_eq!(forged.cell(0, &items), None);
        assert!(!Shown { identified: false, ..shown(1201, net::ITEM_WEAPON, [0; 4]) }.has_strip());
        assert!(!shown(4001, net::ITEM_CARD, [0; 4]).has_strip());
        assert!(!shown(9001, net::ITEM_PET_EGG, [0; 4]).has_strip());
    }

    #[test]
    fn colours_the_title() {
        let items = items();
        let item = |cards, broken, identified| InventoryItem { id: 2301, kind: net::ITEM_ARMOR, cards, broken, identified, ..Default::default() };
        let pieces = |item: &InventoryItem, maker| title_pieces("Cotton Shirt", maker, item, &items);
        let black = [0, 0, 0];
        assert_eq!(pieces(&item([0; 4], false, true), None), [("Cotton Shirt".to_owned(), black, [255; 3])]);
        assert_eq!(pieces(&item([0, 0, 0, 4700], false, true), None)[0].1, ONE_ENCHANT);
        assert_eq!(pieces(&item([0, 0, 4700, 4700], false, true), None)[0].1, inventory::ENCHANTED[1]);
        assert_eq!(pieces(&item([0; 4], true, true), None), [("Cotton Shirt".to_owned(), black, BROKEN_SHADOW)]);
        assert_eq!(pieces(&item([0; 4], true, false), None)[0].1, UNIDENTIFIED_BROKEN);
        // The maker's name in its colour on light grey.
        let maker = [64, 64, 224];
        assert_eq!(
            pieces(&item([0; 4], false, true), Some((0..6, maker))),
            [("Cotton".to_owned(), maker, MAKER_SHADOW), (" Shirt".to_owned(), black, [255; 3])]
        );
    }

    #[test]
    fn scrolls_three_lines_a_notch() {
        let mut window = ItemWindow::new(shown(2301, net::ITEM_ARMOR, [0; 4]));
        window.fit(4);
        // 175 tall with the strip shows 5 lines.
        window.scroll_by(1, 20);
        assert_eq!(window.scroll, 3);
        window.scroll_by(5, 20);
        assert_eq!(window.scroll, 15);
        window.scroll_by(-9, 20);
        assert_eq!(window.scroll, 0);
    }

    #[test]
    fn names_a_cards_picture_from_a_small_table() {
        let table = CardPictures::parse("4001#poring_card#\n4002#fabre_card#fabre#\n#nope#\n");
        assert_eq!(table.name(4001), Some("poring_card"));
        assert_eq!(table.names(4002), ["fabre_card".to_string(), "fabre".to_string()]);
        assert_eq!(table.name(4002), Some("fabre_card"));
        assert!(table.name(9).is_none());
        assert_eq!(cardbmp_path("poring_card"), format!("{UI}cardbmp\\poring_card.bmp"));
    }

    #[test]
    fn the_glass_compare_window_takes_the_side_with_room() {
        crate::window::TEST_GLASS.set(true);
        let across = crate::screen()[0];
        assert_eq!(compare_place([GLASS_WIDTH + 5.0, 9.0]), [5.0, 9.0]);
        let two = across >= GLASS_WIDTH * 2.0;
        assert_eq!(compare_place([0.0, 9.0]), [if two { GLASS_WIDTH } else { -GLASS_WIDTH }, 9.0]);
        // Wherever it was left, both are on the screen when it opens.
        for x in [0.0, 100.0, 280.0, 439.0, 440.0, across - GLASS_WIDTH] {
            let place = place_for_two([x, 9.0]);
            let beside = compare_place(place)[0];
            assert!(!two || (beside >= 0.0 && beside + GLASS_WIDTH <= across), "{x}: {place:?} {beside}");
        }
        crate::window::TEST_GLASS.set(false);
        assert_eq!(compare_place([0.0, 9.0]), [-WIDTH, 9.0]);
    }

    /// The worn piece beside a description scrolls, by the wheel and by its bar, and either one's grip sizes both.
    #[test]
    fn the_glass_compare_window_scrolls_and_sizes_with_its_neighbour() {
        crate::window::TEST_GLASS.set(true);
        let long = vec!["A line of what it does."; 80].join("\n");
        let items = HashMap::from([
            (7, ItemInfo { name: "Sword".into(), description: long.into(), slots: 2, ..Default::default() }),
            (8, ItemInfo { name: "Lance".into(), description: "Short.".into(), ..Default::default() }),
        ]);
        let font = Font::load();
        let lay = |window: &mut ItemWindow| {
            let (lines, _) = window.layout(&items, &[], 0, &HashMap::new());
            window.arrange(&lines, &items, &item_card::Moves::new(), &font);
        };
        let mut item = ItemWindow::new(shown(8, net::ITEM_WEAPON, [0; 4]));
        let mut worn = ItemWindow { compare: true, ..ItemWindow::new(shown(7, net::ITEM_WEAPON, [0; 4])) };
        let frame = |item: &mut ItemWindow, worn: &mut ItemWindow| {
            lay(item);
            lay(worn);
            pair(item, worn);
        };
        frame(&mut item, &mut worn);
        assert_eq!(item.total(), worn.total());
        worn.scroll_by(1, 0);
        frame(&mut item, &mut worn);
        assert_eq!((worn.scroll, item.scroll), (3, 0));
        // Its bar, pulled to the end and back; the short text beside it has none.
        let at = |window: &ItemWindow, y: f32| offset(window.position, [GLASS_WIDTH - 10.0, window.body_y() + y]);
        assert_eq!((worn.hit(at(&worn, 2.0)), item.hit(at(&item, 2.0))), (Some(Hit::Thumb), Some(Hit::Window)));
        worn.start_thumb(at(&worn, 8.0));
        worn.drag_to(at(&worn, 5000.0));
        assert_eq!(worn.scroll, worn.glass_lines.get() - worn.shown_lines());
        worn.drag_to(at(&worn, -5000.0));
        assert_eq!(worn.scroll, 0);
        assert!(worn.drop_drag());
        // No close button, though its place is on the title bar.
        let [x, y, w, h] = crate::glass::tech_title_buttons(GLASS_WIDTH)[1];
        let close = offset(worn.position, [x + w * 0.5, y + h * 0.5]);
        assert_eq!((item.hit(close), worn.hit(close)), (Some(Hit::Close), Some(Hit::Grip)));
        // Shorter by the short one's grip: both.
        let before = worn.total();
        item.start_resize([0.0, 500.0]);
        drag_pair(&mut item, &mut worn, [0.0, 400.0]);
        item.drop_drag();
        frame(&mut item, &mut worn);
        assert_eq!((item.total(), worn.total()), (before - 100.0, before - 100.0));
        crate::window::TEST_GLASS.set(false);
    }

    #[test]
    fn the_glass_buttons_are_where_they_are_pressed() {
        crate::window::TEST_GLASS.set(true);
        let info = ItemInfo { name: "Hat".into(), description: "A hat.".into(), class_num: 9, costume: true, ..Default::default() };
        let items = HashMap::from([(7, info)]);
        let mut window = ItemWindow::new(Shown::of(&InventoryItem { id: 7, identified: true, kind: net::ITEM_ARMOR, location: 0x0400, ..Default::default() }));
        let font = Font::load();
        let (lines, _) = window.layout(&items, &[], 0, &HashMap::new());
        let moves = item_card::Moves::from([(7, [true; 8])]);
        window.arrange(&lines, &items, &moves, &font);
        let hits: Vec<_> = window.button_boxes(&items).iter().filter_map(|(_, [x, y, w, h])| window.hit([x + w * 0.5, y + h * 0.5])).collect();
        assert_eq!(hits, [Hit::Id, Hit::Moves, Hit::Page, Hit::Preview, Hit::Resize]);
        assert_eq!(window.copy_id(), "7");
        let shut = window.total();
        window.toggle_moves();
        window.arrange(&lines, &items, &moves, &font);
        assert!(window.total() > shut);
        // Without the table there is nothing to tell, so no button.
        window.arrange(&lines, &items, &item_card::Moves::new(), &font);
        assert_eq!(window.buttons[1], None);
        crate::window::TEST_GLASS.set(false);
    }

    #[test]
    fn distinguishes_pet_eggs_and_costumes_from_equipment() {
        // rAthena sends unhatched pet eggs as ITEM_ARMOR with location == 0; layout() normalizes via Type: Monster Egg.
        let egg_inv = InventoryItem { id: 9066, identified: true, kind: net::ITEM_ARMOR, location: 0, ..Default::default() };
        let items = HashMap::from([(
            9066,
            ItemInfo {
                name: "Taini Egg".into(),
                description: "An egg in which a Tiny Pet rests.\n------------------------\nType: Monster Egg\nDiet: Apple".into(),
                ..Default::default()
            },
        )]);
        let mut egg_win = ItemWindow::new(Shown::of(&egg_inv));
        let (egg_lines, _) = egg_win.layout(&items, &[], 0, &HashMap::new());
        assert_eq!(egg_win.shown.kind, net::ITEM_PET_EGG);
        assert!(!egg_win.shown.has_strip());

        let cat = glass_category(&egg_win.shown, items.get(&9066), &egg_lines);
        assert_eq!(cat.subtitle, "MONSTER EGG");
        assert_eq!(cat.section_title, "PET DETAILS");
        assert!(!cat.is_equipment);

        // Hatched pet egg with CARD0_PET (0x0100) is recognized immediately in Shown::of.
        let hatched = Shown::of(&InventoryItem { id: 9066, identified: true, kind: net::ITEM_ARMOR, cards: [0x0100, 1, 0, 0], ..Default::default() });
        assert_eq!(hatched.kind, net::ITEM_PET_EGG);
        assert!(!hatched.has_strip());

        // An NPC shop armor (location == 0, Type: Armor) stays armor and keeps its sockets strip.
        let shop_armor = InventoryItem { id: 2301, identified: true, kind: net::ITEM_ARMOR, location: 0, grade: 4, ..Default::default() };
        let armor_items = HashMap::from([(2301, ItemInfo { name: "Suit".into(), description: "Type : Armor".into(), ..Default::default() })]);
        let mut armor_win = ItemWindow::new(Shown::of(&shop_armor));
        let (armor_lines, _) = armor_win.layout(&armor_items, &[], 0, &HashMap::new());
        assert!(armor_win.shown.has_strip());
        let armor_cat = glass_category(&armor_win.shown, armor_items.get(&2301), &armor_lines);
        assert_eq!(armor_cat.subtitle, "ARMOR • GRADE A");
        assert_eq!(armor_cat.section_title, "EQUIPMENT STATS");
        assert!(armor_cat.is_equipment);

        // A costume uses ItemInfo.costume or costume equip location (0x0400..=0x2000) to distinguish itself.
        let costume_info = ItemInfo { costume: true, ..Default::default() };
        let costume_cat = glass_category(&armor_win.shown, Some(&costume_info), &LinkedLines::new());
        assert_eq!(costume_cat.subtitle, "COSTUME • GRADE A");
        assert_eq!(costume_cat.section_title, "COSTUME DETAILS");
        assert!(!costume_cat.is_equipment);
        assert!(costume_cat.is_costume);

        // Costume garment detected purely by location bitmask (0x2000) with 1 enchant stone in slot 3.
        let garment_inv = InventoryItem { id: 20500, identified: true, kind: net::ITEM_ARMOR, location: 0x2000, cards: [0, 0, 0, 4700], ..Default::default() };
        let db = HashMap::from([
            (20500, ItemInfo { name: "Costume Wing".into(), slots: 0, ..Default::default() }),
            (2301, ItemInfo { name: "Cotton Shirt".into(), slots: 0, ..Default::default() }),
            (1201, ItemInfo { name: "Knife".into(), slots: 2, ..Default::default() }),
            (4700, ItemInfo { name: "Garment Stone".into(), slots: 0, ..Default::default() }),
        ]);
        let mut garment_win = ItemWindow::new(Shown::of(&garment_inv));
        let (g_lines, _) = garment_win.layout(&db, &[], 0, &HashMap::new());
        let g_cat = glass_category(&garment_win.shown, db.get(&20500), &g_lines);
        assert_eq!(g_cat.subtitle, "COSTUME • GARMENT");
        assert!(g_cat.is_costume);
        // Only the 1 active enchant slot (index 3) is shown — no 3 empty boxes!
        assert_eq!(garment_win.glass_cells, [3]);

        // Unslotted armor with 0 enchants hides the Glass bottom strip completely.
        let mut plain_shirt =
            ItemWindow::new(Shown::of(&InventoryItem { id: 2301, identified: true, kind: net::ITEM_ARMOR, location: 16, ..Default::default() }));
        plain_shirt.layout(&db, &[], 0, &HashMap::new());
        assert!(plain_shirt.glass_cells.is_empty());

        // A 2-slot weapon with 0 enchants shows only its 2 open sockets (no 2 dead boxes).
        let mut knife = ItemWindow::new(Shown::of(&InventoryItem { id: 1201, identified: true, kind: net::ITEM_WEAPON, location: 2, ..Default::default() }));
        knife.layout(&db, &[], 0, &HashMap::new());
        assert_eq!(knife.glass_cells, [0, 1]);
    }
}
