//! Chat rooms: the sign over a room owner's head (title and how full), the room window once inside (talk on the left,
//! who's there on the right), and the window that makes one (Alt+C).

use std::path::{Path, PathBuf};

use rustnarok_client::grf::Grf;
use rustnarok_client::text::Font;

use crate::render::{Gpu, Texture};
use crate::window::{self, Chrome, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, contains, offset, screen};

// ponytail: places are estimates; calibrate against the real client.
/// The board over an owner's head, and where its text starts inside.
pub const SIGN: [f32; 2] = [140.0, 34.0];
const SIGN_TEXT: [f32; 2] = [31.0, 8.0];
/// How far over the feet a shop board's bottom sits, in sprite pixels (the head height); a chat room's sits 17 screen
/// pixels lower.
pub const SIGN_ABOVE: f32 = 96.0;
const ROOM_DROP: f32 = 17.0;
/// A shop board: a white box with rounded corners over all but its bottom 6 px (yellow for the one picked), a grey
/// line with rounded corners inset 2 inside it.
const SHOP_LINE: [u8; 4] = [0xC3, 0xC3, 0xC3, 0xFF];
const SHOP_PICKED: [u8; 4] = [0xFF, 0xFA, 0x7D, 0xFF];
const SHOP_BOTTOM: f32 = 6.0;
const SHOP_INSET: f32 = 2.0;
/// The icon's corner on both boards.
const ICON: [f32; 2] = [3.0, 3.0];
/// The chat room board: the system box's 14-px pieces in two rows, the edges tiled every 12 px from 12. The bottom row
/// ends 6 px over the board's bottom (a box 28 high), and the tail's 14-px piece hangs from it down to the bottom.
const PIECE: f32 = 14.0;
const TILE: f32 = 12.0;
const BOTTOM_ROW: f32 = SIGN[1] - 6.0 - PIECE;
/// The room window, as the game's: 280 × 120 at first, and its corner grip takes it 280 to 504 wide and 120 to 376
/// high, 32 px a step. Under the title bar the talk and the member list (a fifth of the width) stand side by side
/// over the 21 px footer, which holds the line to type on: a box 30 px narrower than the window, 16 high, 18 px up.
pub const ROOM_SIZE: [f32; 2] = [280.0, 120.0];
const ROOM_STEP: f32 = 32.0;
const ROOM_STEPS: [usize; 2] = [7, 8];
const ROOM_FOOTER: f32 = 21.0;
const TYPED_BOX: [f32; 2] = [3.0, 18.0];
const TYPED_FILL: [u8; 4] = [0xF2, 0xF2, 0xF2, 0xFF];
const LINE: f32 = 14.0;
/// Where the room window first opens; after that, where it was left.
pub const ROOM_POSITION: [f32; 2] = [500.0, 180.0];
/// The room's colours: our talk, others' talk, "(name) has entered." and the owner's name, "has left." and
/// "was kicked out.".
pub const OWN_LINE: [u8; 3] = [0, 120, 0];
pub const OTHER_LINE: [u8; 3] = [34, 34, 34];
pub const JOIN_LINE: [u8; 3] = [0, 128, 128];
pub const LEAVE_LINE: [u8; 3] = [128, 0, 0];
const OWNER: [u8; 3] = [0, 128, 128];
/// What the room's line takes, in code-page bytes.
const LINE_BYTES: usize = 234;
// ponytail: the member list's picked row is drawn as the friends list's; the game's list look isn't read.
const PICKED: [u8; 4] = [0x73, 0x9C, 0xEF, 0xFF];
/// The room maker and Room Setup: 280 x 120, its picture (labels, box outlines, footer) under the title bar, the
/// controls over it, each a place and a size: the title (36 bytes), the limit box and its drop button, the kind box
/// ("Chat Room", its only entry) and its button, the Public and Private radios, the password (8 bytes, always shown),
/// OK and Cancel.
const MAKE_SIZE: [f32; 2] = [280.0, 120.0];
const BUTTON: [f32; 2] = [42.0, 20.0];
const MAKE_TITLE_BOX: ([f32; 2], [f32; 2]) = ([45.0, 24.0], [228.0, 16.0]);
const MAKE_LIMIT_BOX: ([f32; 2], [f32; 2]) = ([48.0, 49.0], [68.0, 14.0]);
const MAKE_LIMIT_DROP: [f32; 2] = [119.0, 46.0];
const MAKE_KIND_BOX: ([f32; 2], [f32; 2]) = ([187.0, 49.0], [68.0, 14.0]);
const MAKE_KIND_DROP: [f32; 2] = [256.0, 46.0];
const MAKE_PUBLIC: ([f32; 2], [f32; 2]) = ([44.0, 70.0], [40.0, 12.0]);
const MAKE_PRIVATE: ([f32; 2], [f32; 2]) = ([96.0, 70.0], [52.0, 12.0]);
const MAKE_PASSWORD: ([f32; 2], [f32; 2]) = ([182.0, 70.0], [90.0, 16.0]);
const MAKE_OK: [f32; 2] = [189.0, 96.0];
const MAKE_CANCEL: [f32; 2] = [234.0, 96.0];
const TITLE_BYTES: usize = 36;
/// The limit's pick list opens here in the window.
const LIMIT_LIST: [f32; 2] = [45.0, 64.0];
/// "Chat Room", the kind box's one entry.
const KIND: usize = 130;
/// Room sizes the limit drop-down offers, as "N Ppl" (131); a new room starts at the last.
pub const LIMITS: [u16; 6] = [2, 3, 5, 10, 15, 20];
const PPL: usize = 131;
/// The limit and kind boxes' drop buttons.
const DROP_BUTTON: [f32; 2] = [18.0, 18.0];
/// The password box: 176 x 46, "Please enter Password." (15) over an 8-byte line, OK at (w - 55, h - 32).
const PASSWORD_SIZE: [f32; 2] = [176.0, 46.0];
const PASSWORD_BYTES: usize = 8;
const PASSWORD_LABEL: [f32; 2] = [15.0, 6.0];
const PASSWORD_FIELD: [f32; 2] = [15.0, 22.0];
const PASSWORD_FIELD_SIZE: [f32; 2] = [90.0, 16.0];
const PASSWORD_FILL: [u8; 4] = [0xE8, 0xE8, 0xE8, 0xFF];
const PASSWORD_OK: [f32; 2] = [PASSWORD_SIZE[0] - 55.0, PASSWORD_SIZE[1] - 32.0];
const PASSWORD_MESSAGE: usize = 15;
/// "Create Chat Room", "Private", "Public", "Chat Room".
const MAKE_TITLE: usize = 125;
/// "Room Setup": the owner's menu entry, and the make window's title when it changes the room.
pub const ROOM_SETUP: usize = 126;
const PRIVATE: usize = 200;
const PUBLIC: usize = 201;

/// A chat room seen over its owner's head.
#[derive(Debug, Clone, PartialEq)]
pub struct Sign {
    pub id: u32,
    pub limit: u16,
    pub users: u16,
    /// 0 needs a password, 1 is open, 2 an NPC's waiting room, 3 shows no count; SHOP is a vendor's.
    pub kind: u8,
    pub title: String,
}

/// A vendor's sign, not a room's.
pub const SHOP: u8 = 100;
/// A buying store's sign.
pub const BUYING_STORE: u8 = 101;

impl Sign {
    /// The words on the sign: the title and how full it is (a shop or buying store just its name).
    pub fn text(&self) -> String {
        if matches!(self.kind, 3 | SHOP | BUYING_STORE) { self.title.clone() } else { format!("{} ({}/{})", self.title, self.users, self.limit) }
    }

    /// A vendor's sign for a shop's name.
    pub fn shop(vendor: u32, title: String) -> Self {
        Self { id: vendor, limit: 0, users: 0, kind: SHOP, title }
    }

    /// A buying store's sign for a store's name.
    pub fn buying_store(owner: u32, title: String) -> Self {
        Self { id: owner, limit: 0, users: 0, kind: BUYING_STORE, title }
    }
}

pub struct Assets {
    /// Open and password-locked room icons, a vendor's shop, and a buying store.
    icons: [Texture; 4],
    white: Texture,
    /// A shop board's grey line, and the picked shop's yellow.
    line: Texture,
    picked: Texture,
    /// The chat room board's tail.
    tail: Texture,
    /// The system box's top and bottom rows (lu, mu, ru, ld, md, rd).
    pieces: [Texture; 6],
    ok: [Texture; 3],
    cancel: [Texture; 3],
    radio: [Texture; 2],
    /// The limit's drop button: normal, under the pointer, pressed.
    drop: [Texture; 3],
    /// The room window's box to type in.
    typed: Texture,
    /// The member list's picked row.
    member_picked: Texture,
    /// The password box's line.
    password_fill: Texture,
    /// The room maker's picture under its title bar.
    make_back: Texture,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.load_texture(grf, &format!("{UI}{name}.bmp"), false);
        Self {
            icons: [image("chat_open"), image("chat_close"), image("shop"), image("buyingshop")],
            white: gpu.solid([255; 4]),
            line: gpu.solid(SHOP_LINE),
            picked: gpu.solid(SHOP_PICKED),
            tail: image("sysbox_arr_l"),
            pieces: ["lu", "mu", "ru", "ld", "md", "rd"].map(|name| image(&format!("sysbox_{name}"))),
            ok: ["btn_ok", "btn_ok_a", "btn_ok_b"].map(image),
            cancel: ["btn_cancel", "btn_cancel_a", "btn_cancel_b"].map(image),
            radio: [image("radiobtn_off"), image("radiobtn_on")],
            drop: ["a", "b", "c"].map(|look| image(&format!("basic_interface\\txtbox_btn_{look}"))),
            typed: gpu.solid(TYPED_FILL),
            member_picked: gpu.solid(PICKED),
            password_fill: gpu.solid(PASSWORD_FILL),
            make_back: image("basic_interface\\chatwin0_bg"),
        }
    }
}

/// Whether a sign is a shop's board (a vendor's or a buying store's), not a chat room's.
fn is_shop(kind: u8) -> bool {
    matches!(kind, SHOP | BUYING_STORE)
}

/// The board's box for a unit whose head point (`SIGN_ABOVE` over its feet) is `head`: centred on it, a shop's bottom
/// there and a chat room's 17 lower.
pub fn sign_rect(kind: u8, head: [f32; 2]) -> [f32; 4] {
    let bottom = head[1] + if is_shop(kind) { 0.0 } else { ROOM_DROP };
    let corner = [(head[0] - SIGN[0] / 2.0).round(), (bottom - SIGN[1]).round()];
    [corner[0], corner[1], corner[0] + SIGN[0], corner[1] + SIGN[1]]
}

/// A shop board's pieces inside the board: the filled box's and the grey line's rectangles, the icon's corner.
fn shop_pieces() -> ([[f32; 4]; 4], [[f32; 4]; 12], [f32; 2]) {
    let [w, h] = [SIGN[0], SIGN[1] - SHOP_BOTTOM];
    let line = window::rounded_outline([w - 2.0 * SHOP_INSET, h - 2.0 * SHOP_INSET]).map(|[x, y, lw, lh]| [x + SHOP_INSET, y + SHOP_INSET, lw, lh]);
    (window::rounded_fill([w, h]), line, ICON)
}

/// Where the chat room board's tiled edge pieces go across, inside the board: every 12 px from 12 while a piece fits
/// before the right corner.
fn edge_tiles() -> Vec<f32> {
    let last = SIGN[0] - PIECE;
    (1..).map(|step| step as f32 * TILE).take_while(|&x| x < last).collect()
}

/// Draws a sign over the unit whose head point is `head`, and gives its box. A `picked` shop board is yellow.
pub fn draw_sign<'a>(layer: &mut Layer<'a>, assets: &'a Assets, font: &Font, sign: &Sign, head: [f32; 2], picked: bool) -> [f32; 4] {
    let rect = sign_rect(sign.kind, head);
    let [x, y] = [rect[0], rect[1]];
    let at = |local: [f32; 2]| [x + local[0], y + local[1]];
    let w = SIGN[0];
    if is_shop(sign.kind) {
        let (fill, line, _) = shop_pieces();
        for [fx, fy, fw, fh] in fill {
            layer.sprites.push((if picked { &assets.picked } else { &assets.white }, at([fx, fy]), [fw, fh]));
        }
        for [lx, ly, lw, lh] in line {
            layer.sprites.push((&assets.line, at([lx, ly]), [lw, lh]));
        }
    } else {
        let [lu, mu, ru, ld, md, rd] = &assets.pieces;
        let piece = [PIECE; 2];
        // The two rows, then the tail over the bottom row's middle.
        for (row, [left, middle, right]) in [(0.0, [lu, mu, ru]), (BOTTOM_ROW, [ld, md, rd])] {
            for tile in edge_tiles() {
                layer.sprites.push((middle, at([tile, row]), piece));
            }
            layer.sprites.push((left, at([0.0, row]), piece));
            layer.sprites.push((right, at([w - PIECE, row]), piece));
        }
        layer.sprites.push((&assets.tail, at([((w - assets.tail.size[0]) / 2.0).floor(), SIGN[1] - assets.tail.size[1]]), assets.tail.size));
    }
    let icon = &assets.icons[match sign.kind {
        0 => 1,
        SHOP => 2,
        BUYING_STORE => 3,
        _ => 0,
    }];
    layer.sprites.push((icon, at(ICON), icon.size));
    layer.texts.push((shown_text(font, sign), at(SIGN_TEXT), [0, 0, 0]));
    rect
}

/// The words as the sign's text strip fits them, cut with "..." when too long.
// ponytail: the client's 12-px font for the board isn't ours; the text keeps the window font in its box.
fn shown_text(font: &Font, sign: &Sign) -> String {
    window::fit(font, &sign.text(), SIGN[0] - SIGN_TEXT[0] - 3.0)
}

/// The text strip of the sign in `rect`: (31, 8), 34 px narrower than the board, 15 high. With the pointer on it, cut
/// words show whole.
pub fn text_strip(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] + SIGN_TEXT[0], rect[1] + SIGN_TEXT[1], rect[2] - rect[0] - 34.0, 15.0]
}

/// The sign's whole words, when its strip cuts them.
pub fn whole_text(font: &Font, sign: &Sign) -> Option<String> {
    let text = sign.text();
    (shown_text(font, sign) != text).then_some(text)
}

/// The room the player is in.
pub struct Room {
    pub frame: Frame,
    pub sign: Sign,
    /// Who's in, and whether they own it.
    pub members: Vec<(String, bool)>,
    pub lines: Vec<(String, [u8; 3])>,
    /// What's typed into its line.
    pub input: String,
    /// The member row picked by the last left click: the line goes to them as a whisper, and the right-click menu is
    /// about them. A change to the list unpicks it.
    pub picked: Option<usize>,
    /// Its size, and the corner grip while held.
    pub size: [f32; 2],
    /// How many wrapped talk lines above the bottom the view is scrolled (0 = pinned to newest).
    pub scroll: usize,
    /// Whether the Glass chat log scrollbar thumb is currently being dragged.
    scroll_drag: bool,
    grip: window::Grip,
}

/// Adds `text` to `field`, control characters left out, while it stays within `most` bytes of the code page.
fn type_within(field: &mut String, text: &str, most: usize) {
    let mut bytes: usize = field.chars().map(rustnarok_client::net::text_bytes).sum();
    for character in text.chars().filter(|character| !character.is_control()) {
        bytes += rustnarok_client::net::text_bytes(character);
        if bytes > most {
            break;
        }
        field.push(character);
    }
}

/// A private room's password box, asked by a double click on its board: the system box with no title bar at
/// ((W - 640)/2 + 200, 200 H / 480), its label, the typed line shown as `*` (8 bytes at most) and OK, which asks to
/// enter with it. Enter presses OK; Esc closes it.
pub struct Password {
    pub room: u32,
    pub typed: String,
}

impl Password {
    pub fn new(room: u32) -> Self {
        Self { room, typed: String::new() }
    }

    fn corner() -> [f32; 2] {
        let [width, height] = screen();
        [((width - 640.0) / 2.0 + 200.0).floor(), (200.0 * height / 480.0).floor()]
    }

    /// Adds what's typed while the line stays within 8 bytes of the code page.
    pub fn type_text(&mut self, text: &str) {
        type_within(&mut self.typed, text, PASSWORD_BYTES);
    }

    /// Over the box: Some(true) on OK, Some(false) elsewhere on it.
    pub fn hit(&self, cursor: [f32; 2]) -> Option<bool> {
        let corner = Self::corner();
        if contains(offset(corner, PASSWORD_OK), BUTTON, cursor) {
            return Some(true);
        }
        contains(corner, PASSWORD_SIZE, cursor).then_some(false)
    }

    /// The control socket's target: its OK button.
    pub fn button_boxes() -> Vec<(String, [f32; 4])> {
        let [x, y] = offset(Self::corner(), PASSWORD_OK);
        vec![("room_password_ok".to_owned(), [x, y, BUTTON[0], BUTTON[1]])]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        sysbox: &'a crate::pickup::Assets,
        assets: &'a Assets,
        messages: &[String],
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        let corner = Self::corner();
        let at = |local: [f32; 2]| offset(corner, local);
        crate::pickup::draw_sysbox(layer, chrome, sysbox, [corner[0], corner[1], PASSWORD_SIZE[0], PASSWORD_SIZE[1]]);
        layer.texts.push((messages.get(PASSWORD_MESSAGE).cloned().unwrap_or_default(), at(PASSWORD_LABEL), [0, 0, 0]));
        layer.sprites.push((&assets.password_fill, at(PASSWORD_FIELD), PASSWORD_FIELD_SIZE));
        let stars = "*".repeat(self.typed.chars().count());
        layer.texts.push((if caret { format!("{stars}|") } else { stars }, at(offset(PASSWORD_FIELD, [2.0, 1.0])), [0, 0, 0]));
        let look = if self.hit(pointer.0) == Some(true) { 1 + usize::from(pointer.1) } else { 0 };
        layer.sprites.push((&assets.ok[look], at(PASSWORD_OK), BUTTON));
    }
}

/// The member list's right-click choices, each with its words' message.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum RoomChoice {
    Kick,
    HandOver,
    /// "View Information": the game only says it isn't there yet (box 191).
    Information,
    Friend,
    Setup,
    /// Save the room's talk to a text file.
    Save,
}

impl RoomChoice {
    pub fn message(self) -> usize {
        match self {
            Self::Kick => 127,
            Self::HandOver => 128,
            Self::Information => 129,
            Self::Friend => 358,
            Self::Setup => ROOM_SETUP,
            Self::Save => 312,
        }
    }
}

/// "This is not implemented yet.": View Information's box.
pub const NOT_YET: usize = 191;
/// Where Save Chat as Text File puts the room's talk, next to the client.
pub const SAVE_FOLDER: &str = "Chat";

/// The file a room titled `title` saves its talk to: `<folder>/<title>.txt`, the title's \ / : * ? " < > | made _,
/// numbered 001, 002, ... while the name is taken.
pub fn save_path(folder: &Path, title: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let name: String = title.chars().map(|character| if "\\/:*?\"<>|".contains(character) { '_' } else { character }).collect();
    let first = folder.join(format!("{name}.txt"));
    if !taken(&first) {
        return first;
    }
    (1..).map(|number| folder.join(format!("{name}{number:03}.txt"))).find(|path| !taken(path)).unwrap()
}

impl Room {
    /// Saves the room's talk, one line each in the data's code page, and gives the file.
    pub fn save(&self, folder: &Path) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(folder)?;
        let path = save_path(folder, &self.sign.title, Path::exists);
        let mut bytes = Vec::new();
        for (line, _) in &self.lines {
            bytes.extend(rustnarok_client::net::encode_text(line));
            bytes.extend(b"\r\n");
        }
        std::fs::write(&path, bytes)?;
        Ok(path)
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum RoomHit {
    Title(TitleHit),
    /// The corner grip.
    Resize,
    /// The member list: a name by its row, or the room under the names.
    Members(Option<usize>),
    /// The Glass `SEND` button.
    Send,
    /// The Glass chat log scrollbar controls (`▲`, `▼`, and track/thumb).
    ScrollUp,
    ScrollDown,
    ScrollTrack,
    Window,
}

/// Minimum window size under the Glass skin (`540×290`, dual gold-corner cards + input bar).
const GLASS_ROOM_MIN: [f32; 2] = [540.0, 290.0];
const GLASS_ROOM_MAX: [f32; 2] = [700.0, 482.0];

/// A room window's size as far as the grip would take it.
pub fn room_size(asked: [f32; 2]) -> [f32; 2] {
    if crate::window::glass() {
        return [asked[0].clamp(GLASS_ROOM_MIN[0], GLASS_ROOM_MAX[0]).round(), asked[1].clamp(GLASS_ROOM_MIN[1], GLASS_ROOM_MAX[1]).round()];
    }
    [0, 1].map(|axis| ROOM_SIZE[axis] + ROOM_STEP * window::steps(asked[axis], ROOM_SIZE[axis], ROOM_STEP, ROOM_STEPS[axis]) as f32)
}

impl Room {
    pub fn new(sign: Sign, members: Vec<(String, bool)>, size: [f32; 2]) -> Self {
        let initial_w = if crate::window::glass() { size[0].max(GLASS_ROOM_MIN[0]) } else { size[0] };
        let mut frame = Frame::new(ROOM_POSITION, initial_w);
        frame.open = true;
        Self { frame, sign, members, lines: Vec::new(), input: String::new(), picked: None, size, scroll: 0, scroll_drag: false, grip: window::Grip::default() }
    }

    /// Rendered window size: at least `GLASS_ROOM_MIN` under Glass, or `self.size` in classic.
    pub fn visual_size(&self) -> [f32; 2] {
        if crate::window::glass() { [self.size[0].max(GLASS_ROOM_MIN[0]), self.size[1].max(GLASS_ROOM_MIN[1])] } else { self.size }
    }

    pub fn height(&self) -> f32 {
        self.visual_size()[1]
    }

    /// Wrapped talk lines (including Glass's display-only `[System]` welcome lines), visible row count, and max scroll.
    fn glass_wrapped(&self, font: &Font) -> (Vec<(String, [u8; 3])>, usize, usize) {
        let (log_rect, _, _, _) = self.glass_layout();
        let text_w = (log_rect[2] - 32.0).max(80.0);
        let text_h = (log_rect[3] - 24.0).max(20.0);
        let visible_rows = (text_h / 18.0).floor().max(1.0) as usize;

        let map_color = |color: [u8; 3]| -> [u8; 3] {
            if color == OTHER_LINE {
                [0xEC, 0xF2, 0xFC]
            } else if color == OWN_LINE {
                [0x88, 0xF0, 0xAE]
            } else if color == JOIN_LINE {
                [0x84, 0xD4, 0xF8]
            } else if color == LEAVE_LINE {
                [0xF5, 0x8E, 0x8E]
            } else {
                color
            }
        };

        let sys_col = [0xB4, 0xC4, 0xDC];
        let sys_lines = [
            (format!("[System] Chat room \"{}\" has been created.", self.sign.title), sys_col),
            (format!("[System] Welcome to the chat room. Max capacity: {}.", self.sign.limit), sys_col),
        ];
        let wrapped: Vec<(String, [u8; 3])> = sys_lines
            .iter()
            .map(|(l, c)| (l.as_str(), *c))
            .chain(self.lines.iter().map(|(l, c)| (l.as_str(), map_color(*c))))
            .flat_map(|(line, color)| window::wrap(font, line, text_w, usize::MAX).into_iter().map(move |piece| (piece, color)))
            .collect();
        let max_scroll = wrapped.len().saturating_sub(visible_rows);
        (wrapped, visible_rows, max_scroll)
    }

    /// Scrolls the talk log by `rows` wheel notches (`rows < 0` scrolls UP into older messages, `rows > 0` scrolls DOWN
    /// toward newest, matching `App::wheel`'s convention).
    pub fn scroll_by(&mut self, rows: i32, font: &Font) {
        let (_, _, max_scroll) = self.glass_wrapped(font);
        if rows < 0 {
            self.scroll = self.scroll.saturating_add((-rows) as usize).min(max_scroll);
        } else if rows > 0 {
            self.scroll = self.scroll.saturating_sub(rows as usize).min(max_scroll);
        }
    }

    /// Updates `self.scroll` from a screen-space cursor position along the Glass chat log scrollbar track.
    fn scroll_to_cursor(&mut self, cursor: [f32; 2], font: &Font) {
        let (log_rect, _, _, _) = self.glass_layout();
        let (_, _, max_scroll) = self.glass_wrapped(font);
        if max_scroll == 0 {
            self.scroll = 0;
            return;
        }
        let local_y = cursor[1] - self.frame.position[1];
        let sb_y = log_rect[1] + 18.0;
        let sb_h = (log_rect[3] - 36.0).max(20.0);
        let frac = ((local_y - sb_y) / sb_h).clamp(0.0, 1.0);
        self.scroll = ((1.0 - frac) * max_scroll as f32).round() as usize;
    }

    pub fn start_scroll(&mut self, cursor: [f32; 2], font: &Font) {
        self.scroll_drag = true;
        self.scroll_to_cursor(cursor, font);
    }

    pub fn drag_scroll(&mut self, cursor: [f32; 2], font: &Font) -> bool {
        if !self.scroll_drag {
            return false;
        }
        self.scroll_to_cursor(cursor, font);
        true
    }

    pub fn stop_scroll(&mut self) -> bool {
        std::mem::take(&mut self.scroll_drag)
    }

    /// Glass layout geometry `(log_rect, members_rect, input_rect, send_rect)` in window-local coordinates.
    fn glass_layout(&self) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
        let [w, h] = self.visual_size();
        let cards_y = 44.0;
        let cards_h = (h - cards_y - 48.0).max(96.0);
        let members_w = (w * 0.285).round().clamp(146.0, 186.0);
        let log_w = (w - 28.0 - 10.0 - members_w).max(160.0);
        let log_rect = [14.0, cards_y, log_w, cards_h];
        let mem_rect = [14.0 + log_w + 10.0, cards_y, members_w, cards_h];
        let foot_y = h - 38.0;
        let send_w = 82.0;
        let input_rect = [14.0, foot_y, (w - 28.0 - send_w - 8.0).max(120.0), 26.0];
        let send_rect = [w - 14.0 - send_w, foot_y, send_w, 26.0];
        (log_rect, mem_rect, input_rect, send_rect)
    }

    /// Where the line between the talk and the member list stands; the list is a fifth of the width.
    fn divider(&self) -> f32 {
        self.size[0] - (self.size[0] / 5.0).floor() - 2.0
    }

    /// Whether `name` owns the room.
    pub fn owned_by(&self, name: &str) -> bool {
        self.members.iter().any(|(member, owner)| member == name && *owner)
    }

    /// What `cursor` is on.
    pub fn hit(&self, cursor: [f32; 2]) -> Option<RoomHit> {
        let size = self.visual_size();
        if crate::window::glass() {
            let local = offset(cursor, self.frame.position.map(|v| -v));
            let h = if self.frame.minimized { crate::glass::TECH_HEADER_H } else { size[1] };
            if !self.frame.open || !contains([0.0; 2], [size[0], h], local) {
                return None;
            }
            let [min_btn, close_btn] = crate::glass::tech_title_buttons(size[0]);
            if contains([close_btn[0], close_btn[1]], [close_btn[2], close_btn[3]], local) {
                return Some(RoomHit::Title(TitleHit::Close));
            }
            if contains([min_btn[0], min_btn[1]], [min_btn[2], min_btn[3]], local) {
                return Some(RoomHit::Title(TitleHit::Minimize));
            }
            if local[1] < crate::glass::TECH_HEADER_H {
                return Some(RoomHit::Title(TitleHit::Title));
            }
            if self.frame.minimized {
                return Some(RoomHit::Window);
            }
            let (log_rect, mem_rect, _, send_rect) = self.glass_layout();
            if contains([send_rect[0], send_rect[1]], [send_rect[2], send_rect[3]], local) {
                return Some(RoomHit::Send);
            }
            if window::on_grip(size, local) {
                return Some(RoomHit::Resize);
            }
            // Generous 18 px scrollbar hit strip inside the right edge of the chat log card.
            let sb_left = log_rect[0] + log_rect[2] - 18.0;
            if contains([sb_left, log_rect[1]], [18.0, log_rect[3]], local) {
                if local[1] < log_rect[1] + 18.0 {
                    return Some(RoomHit::ScrollUp);
                }
                if local[1] > log_rect[1] + log_rect[3] - 18.0 {
                    return Some(RoomHit::ScrollDown);
                }
                return Some(RoomHit::ScrollTrack);
            }
            if contains([mem_rect[0], mem_rect[1]], [mem_rect[2], mem_rect[3]], local) {
                let y0 = mem_rect[1] + 34.0;
                let rel_y = local[1] - y0;
                if rel_y >= 0.0 {
                    let row = (rel_y / 26.0).floor() as usize;
                    let within = rel_y - row as f32 * 26.0;
                    if within <= 22.0 && row < self.members.len() {
                        return Some(RoomHit::Members(Some(row)));
                    }
                }
                return Some(RoomHit::Members(None));
            }
            return Some(RoomHit::Window);
        }
        let local = self.frame.local(cursor, self.height())?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(RoomHit::Title(hit));
        }
        if window::on_grip(self.size, local) {
            return Some(RoomHit::Resize);
        }
        if local[0] > self.divider() && local[1] < self.size[1] - ROOM_FOOTER {
            let row = ((local[1] - TITLE_HEIGHT - 5.0) / LINE).floor();
            return Some(RoomHit::Members((row >= 0.0 && (row as usize) < self.members.len()).then_some(row as usize)));
        }
        Some(RoomHit::Window)
    }

    /// The picked member's name.
    pub fn picked_name(&self) -> Option<&str> {
        self.members.get(self.picked?).map(|(name, _)| name.as_str())
    }

    /// Who a line typed in the room goes to: the picked member as a whisper, unless it's us or a / command.
    pub fn whisper_to(&self, me: &str, line: &str) -> Option<String> {
        self.picked_name().filter(|name| *name != me && !line.starts_with('/')).map(str::to_owned)
    }

    /// The right-click menu in the member list, by our role and the picked row: with no row the owner's Room Setup and
    /// everyone's save; on a row the owner's kick and hand over (not on us), the information, register as a friend (not
    /// us, not a friend already), and the owner's Room Setup.
    pub fn menu(&self, me: &str, friend: impl Fn(&str) -> bool) -> Vec<RoomChoice> {
        let owner = self.owned_by(me);
        let Some(name) = self.picked_name() else {
            return [owner.then_some(RoomChoice::Setup), Some(RoomChoice::Save)].into_iter().flatten().collect();
        };
        let others = name != me;
        [
            (owner && others).then_some(RoomChoice::Kick),
            (owner && others).then_some(RoomChoice::HandOver),
            Some(RoomChoice::Information),
            (others && !friend(name)).then_some(RoomChoice::Friend),
            owner.then_some(RoomChoice::Setup),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The owner's choices for member `row`: kick, hand over (none for the owner's own name or a non-owner).
    pub fn member_choices(&self, row: usize, me: &str) -> Option<String> {
        let (name, _) = self.members.get(row)?;
        (self.owned_by(me) && name != me).then(|| name.clone())
    }

    pub fn start_resize(&mut self, cursor: [f32; 2]) {
        self.grip.start(cursor, self.visual_size());
    }

    /// While held by its grip, takes the size the pointer asks for; returns whether it's held.
    pub fn resize_to(&mut self, cursor: [f32; 2]) -> bool {
        let Some(asked) = self.grip.asked(cursor) else { return false };
        self.size = room_size(asked);
        self.frame.set_width(self.visual_size()[0]);
        true
    }

    pub fn stop_resize(&mut self) -> bool {
        self.grip.stop()
    }

    /// The corner grip, the title's close button and the member rows on screen (for the test driver).
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        if crate::window::glass() {
            let size = self.visual_size();
            let (_, mem_rect, _, send_rect) = self.glass_layout();
            let [x, y] = self.frame.at([size[0] - window::GRIP, size[1] - window::GRIP]);
            let mut boxes = vec![("room_resize".to_owned(), [x, y, window::GRIP, window::GRIP])];
            for (row, (name, _)) in self.members.iter().enumerate() {
                let [mx, my] = self.frame.at([mem_rect[0] + 8.0, mem_rect[1] + 34.0 + row as f32 * 26.0]);
                boxes.push((format!("room_member_{name}"), [mx, my, mem_rect[2] - 16.0, 22.0]));
            }
            let [sx, sy] = self.frame.at([send_rect[0], send_rect[1]]);
            boxes.push(("room_send".to_owned(), [sx, sy, send_rect[2], send_rect[3]]));
            let [_, close] = crate::glass::tech_title_buttons(size[0]);
            let [cx, cy] = self.frame.at([close[0], close[1]]);
            boxes.push(("room_close".to_owned(), [cx, cy, close[2], close[3]]));
            return boxes;
        }
        let [x, y] = self.frame.at([self.size[0] - window::GRIP, self.size[1] - window::GRIP]);
        let mut boxes = vec![("room_resize".to_owned(), [x, y, window::GRIP, window::GRIP])];
        for (row, (name, _)) in self.members.iter().enumerate() {
            let [x, y] = self.frame.at([self.divider() + 2.0, TITLE_HEIGHT + 5.0 + row as f32 * LINE]);
            boxes.push((format!("room_member_{name}"), [x, y, self.size[0] - self.divider() - 4.0, LINE]));
        }
        let [x, y] = self.frame.at(self.frame.close_button());
        boxes.push(("room_close".to_owned(), [x, y, window::BUTTON_SIZE[0], window::BUTTON_SIZE[1]]));
        boxes
    }

    /// The window's title: "Pub:" (90) or "Pri:" (89), the room's title, " (users/limit)". The board over the owner's
    /// head has no such prefix.
    pub fn title(&self, messages: &[String]) -> String {
        let prefix = messages.get(if self.sign.kind == 0 { 89 } else { 90 }).map_or("", String::as_str);
        format!("{prefix}{} ({}/{})", self.sign.title, self.sign.users, self.sign.limit)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        grip: &'a Texture,
        font: &Font,
        messages: &[String],
        pointer: [f32; 2],
        caret: bool,
    ) {
        if crate::window::glass() {
            return self.draw_glass(layer, glass, font, pointer, caret);
        }
        let at = |local: [f32; 2]| self.frame.at(local);
        self.frame.draw_title(layer, chrome, &self.title(messages), pointer);
        if self.frame.minimized {
            return;
        }
        let ([width, height], divider) = (self.size, self.divider());
        let lists = height - TITLE_HEIGHT - ROOM_FOOTER;
        chrome.draw_body(layer, self.frame.position, self.size);
        chrome.draw_footer(layer, at([0.0, height]), width, ROOM_FOOTER);
        layer.sprites.push((&chrome.border, at([divider, TITLE_HEIGHT]), [1.0, lists]));
        // The newest lines that fit, wrapped to the talk column.
        let rows = ((lists - 5.0) / LINE) as usize;
        let wrapped: Vec<_> = self
            .lines
            .iter()
            .flat_map(|(line, color)| window::wrap(font, line, divider - 8.0, usize::MAX).into_iter().map(move |piece| (piece, *color)))
            .collect();
        for (row, (line, color)) in wrapped.iter().skip(wrapped.len().saturating_sub(rows)).enumerate() {
            layer.texts.push((line.clone(), at([4.0, TITLE_HEIGHT + 5.0 + row as f32 * LINE]), *color));
        }
        let typed_box = [TYPED_BOX[0], height - TYPED_BOX[1]];
        layer.sprites.push((&assets.typed, at(typed_box), [width - 30.0, 16.0]));
        let typed = if caret { format!("{}|", self.input) } else { self.input.clone() };
        layer.texts.push((typed, at(offset(typed_box, [2.0, ((16.0 - font.line_height()) / 2.0).floor()])), [0, 0, 0]));
        layer.sprites.push((grip, at([width - window::GRIP, height - window::GRIP]), grip.size));
        // The members, whole names cut at the list's edge (no "...").
        let [x, y] = at([divider + 1.0, TITLE_HEIGHT]);
        layer.clipped(Some([x, y, width - divider - 2.0, lists]));
        for (row, (name, owner)) in self.members.iter().enumerate().take(rows) {
            if self.picked == Some(row) {
                layer.sprites.push((&assets.member_picked, at([divider + 2.0, TITLE_HEIGHT + 5.0 + row as f32 * LINE]), [width - divider - 4.0, LINE]));
            }
            layer.texts.push((name.clone(), at([divider + 4.0, TITLE_HEIGHT + 5.0 + row as f32 * LINE]), if *owner { OWNER } else { [0, 0, 0] }));
        }
        layer.clipped(None);
    }

    /// Vigrid 2026 Glass Chat Room window: `TechWindow` chrome with gold `PUB:`/`PRV:` + ice-blue `[ n / limit ]`,
    /// dual gold-corner chamfered cards (chat log + scrollbar on left, `MEMBERS (n)` with green dots & owner crown
    /// on right), and dark glass message input + glowing `SEND` button along the bottom.
    fn draw_glass<'a>(&self, layer: &mut Layer<'a>, glass: &'a crate::glass::Assets, font: &Font, pointer: [f32; 2], caret: bool) {
        let corner = self.frame.position;
        let at = |local: [f32; 2]| offset(corner, local);
        let size = self.visual_size();
        let [w, _h] = size;
        let tech = &glass.tech;

        // Header banner: `PUB: <TITLE>` (gold) + `[ users / limit ]` (ice-blue).
        let prefix = if self.sign.kind == 0 { "PRV:" } else { "PUB:" };
        let count_text = format!("[ {} / {} ]", self.sign.users, self.sign.limit);
        let count_w = font.bold_width(&count_text);
        let max_title_w = (w - 150.0 - count_w).max(60.0);
        let raw_title = format!("{prefix} {}", self.sign.title);
        let shown_title = window::fit(font, &raw_title, max_title_w);
        let title_w = font.bold_width(&shown_title);
        let banner_text_w = title_w + 10.0 + count_w;
        tech.draw_frame(layer, glass, corner, size, &shown_title, banner_text_w, self.frame.minimized, pointer);
        crate::glass::shadowed(layer, count_text, at([45.0 + title_w + 10.0, 11.0]), [0x88, 0xD6, 0xFF], true);

        if self.frame.minimized {
            return;
        }

        let (log_rect, mem_rect, input_rect, send_rect) = self.glass_layout();

        // Left card: Chat log + slim right scrollbar.
        tech.tab_gold.draw(layer, at([log_rect[0], log_rect[1]]), [log_rect[2], log_rect[3]]);
        let text_x = log_rect[0] + 12.0;
        let text_y = log_rect[1] + 12.0;
        let line_h = 18.0;
        let (wrapped, visible_rows, max_scroll) = self.glass_wrapped(font);

        let total = wrapped.len();
        let scroll = self.scroll.min(max_scroll);
        let start = max_scroll - scroll;
        let [clip_x, clip_y] = at([log_rect[0] + 6.0, log_rect[1] + 6.0]);
        layer.clipped(Some([clip_x, clip_y, log_rect[2] - 20.0, log_rect[3] - 12.0]));
        for (row, (line, color)) in wrapped.iter().skip(start).take(visible_rows).enumerate() {
            crate::glass::shadowed(layer, line.clone(), at([text_x, text_y + row as f32 * line_h]), *color, false);
        }
        layer.clipped(None);

        // Slim vertical scrollbar with subtle top `▲` / bottom `▼` arrows inside the left card's right edge.
        let sb_x = log_rect[0] + log_rect[2] - 11.0;
        let sb_y = log_rect[1] + 18.0;
        let sb_h = (log_rect[3] - 36.0).max(20.0);
        // Subtle 5×3 top/bottom chevrons.
        for (i, half) in [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)] {
            layer.sprites.push((&glass.arrow, at([sb_x + 1.0 - half, log_rect[1] + 10.0 + i]), [1.0 + half * 2.0, 1.0]));
            layer.sprites.push((&glass.arrow, at([sb_x + 1.0 - half, log_rect[1] + log_rect[3] - 11.0 - i]), [1.0 + half * 2.0, 1.0]));
        }
        layer.sprites.push((&glass.scroll_track, at([sb_x, sb_y]), [3.0, sb_h]));
        let thumb_h = if total <= visible_rows { sb_h } else { ((visible_rows as f32 / total as f32) * sb_h).clamp(20.0, sb_h) };
        let thumb_y = if max_scroll == 0 {
            sb_y
        } else {
            let frac = 1.0 - (scroll as f32 / max_scroll as f32);
            sb_y + ((sb_h - thumb_h) * frac).round()
        };
        layer.sprites.push((&glass.scroll_thumb, at([sb_x, thumb_y]), [3.0, thumb_h]));

        // Right card: `MEMBERS (n)` header + member pills + empty slots.
        tech.tab_gold.draw(layer, at([mem_rect[0], mem_rect[1]]), [mem_rect[2], mem_rect[3]]);
        layer.sprites.push((&tech.icon_guild, at([mem_rect[0] + 10.0, mem_rect[1] + 8.0]), tech.icon_guild.size));
        let mem_title = format!("MEMBERS ({})", self.members.len());
        crate::glass::shadowed(layer, mem_title, at([mem_rect[0] + 26.0, mem_rect[1] + 8.0]), [0xA8, 0xBE, 0xDC], true);
        layer.sprites.push((&tech.rule_line, at([mem_rect[0] + 8.0, mem_rect[1] + 26.0]), [mem_rect[2] - 16.0, 1.0]));

        let slot_x = mem_rect[0] + 8.0;
        let slot_w = (mem_rect[2] - 16.0).max(40.0);
        let slot_y0 = mem_rect[1] + 34.0;
        let slot_h = 22.0;
        let slot_stride = 26.0;
        let visible_slots = ((mem_rect[3] - 40.0) / slot_stride).floor().max(1.0) as usize;
        let text_dy = ((slot_h - font.line_height()) * 0.5).floor();
        for row in 0..visible_slots {
            let sy = slot_y0 + row as f32 * slot_stride;
            if let Some((name, owner)) = self.members.get(row) {
                if self.picked == Some(row) {
                    glass.slot_cyan.draw(layer, at([slot_x, sy]), [slot_w, slot_h]);
                } else {
                    tech.btn_secondary[0].draw(layer, at([slot_x, sy]), [slot_w, slot_h]);
                }
                layer.sprites.push((&tech.dot_online, at([slot_x + 6.0, sy + ((slot_h - tech.dot_online.size[1]) * 0.5).floor()]), tech.dot_online.size));
                let crown_space = if *owner { glass.status_hud.crown.size[0] + 6.0 } else { 0.0 };
                let shown = window::fit(font, name, (slot_w - 26.0 - crown_space).max(20.0));
                let name_x = slot_x + 20.0;
                crate::glass::shadowed(layer, shown.clone(), at([name_x, sy + text_dy]), crate::glass::TEXT, *owner);
                if *owner {
                    let crown = &glass.status_hud.crown;
                    let cx = name_x + font.bold_width(&shown) + 5.0;
                    let cy = sy + ((slot_h - crown.size[1]) * 0.5).floor();
                    layer.sprites.push((crown, at([cx, cy]), crown.size));
                }
            } else {
                tech.row_bar.draw(layer, at([slot_x, sy]), [slot_w, slot_h]);
            }
        }

        // Bottom input bar + glowing `SEND` button.
        tech.row_bar.draw(layer, at([input_rect[0], input_rect[1]]), [input_rect[2], input_rect[3]]);
        let iy = input_rect[1] + ((input_rect[3] - font.line_height()) * 0.5).floor();
        if self.input.is_empty() {
            let placeholder = if caret { "|Type a message..." } else { "Type a message..." };
            layer.texts.push((placeholder.to_owned(), at([input_rect[0] + 10.0, iy]), crate::glass::MUTED));
        } else {
            let max_in_w = (input_rect[2] - 20.0).max(20.0);
            let mut shown = if caret { format!("{}|", self.input) } else { self.input.clone() };
            while font.width(&shown) > max_in_w && shown.chars().count() > 1 {
                shown.remove(0);
            }
            crate::glass::shadowed(layer, shown, at([input_rect[0] + 10.0, iy]), crate::glass::TEXT, false);
        }

        let send_hov = self.hit(pointer) == Some(RoomHit::Send);
        tech.btn_primary[usize::from(send_hov)].draw(layer, at([send_rect[0], send_rect[1]]), [send_rect[2], send_rect[3]]);
        let pip_y = send_rect[1] + (send_rect[3] * 0.5).floor() - 1.0;
        layer.sprites.push((&tech.line_cyan, at([send_rect[0] + 5.0, pip_y]), [3.0, 3.0]));
        layer.sprites.push((&tech.line_cyan, at([send_rect[0] + send_rect[2] - 8.0, pip_y]), [3.0, 3.0]));
        let sx = send_rect[0] + ((send_rect[2] - font.bold_width("SEND")) * 0.5).floor();
        let sy = send_rect[1] + ((send_rect[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, "SEND".to_owned(), at([sx, sy]), crate::glass::TEXT, true);
    }

    /// Typing in the room's line: 234 bytes of the code page at most.
    pub fn type_line(&mut self, text: &str) {
        type_within(&mut self.input, text, LINE_BYTES);
    }
}

/// A room's settings as this client last sent them, or as its board showed them on entering (no password then): Room
/// Setup starts from them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    pub title: String,
    pub password: String,
    pub public: bool,
    pub limit: u16,
}

impl Settings {
    /// What entering a room tells of it: its board's title, kind and limit.
    pub fn from_sign(sign: &Sign) -> Self {
        Self { title: sign.title.clone(), password: String::new(), public: sign.kind != 0, limit: sign.limit }
    }

    /// The room these settings make, with us alone in it (its ID unknown yet).
    pub fn sign(&self) -> Sign {
        Sign { id: 0, limit: self.limit, users: 1, kind: u8::from(self.public), title: self.title.clone() }
    }
}

/// The limit drop-down's words for a size: "20 Ppl".
pub fn limit_label(limit: u16, messages: &[String]) -> String {
    format!("{limit} {}", messages.get(PPL).map_or("", String::as_str))
}

/// "Please Enter Room Title.", "Please enter Password.", "... at least 4 characters long.", and Alt+C while vending.
const NO_TITLE: usize = 13;
const NO_PASSWORD: usize = 15;
const SHORT_PASSWORD: usize = 16;
pub const VENDING: usize = 587;

/// What Alt+C does: closes the room maker when it is open; nothing while in a room; refuses while vending (box 587);
/// otherwise opens it.
#[derive(Debug, PartialEq)]
pub enum Toggle {
    Close,
    Nothing,
    Refuse,
    Open,
}

pub fn toggle(maker_open: bool, in_room: bool, vending: bool) -> Toggle {
    if maker_open {
        Toggle::Close
    } else if in_room {
        Toggle::Nothing
    } else if vending {
        Toggle::Refuse
    } else {
        Toggle::Open
    }
}

/// The window making a room: title, size, open or with a password.
pub struct Make {
    pub title: String,
    /// The room's size: one of LIMITS, or what Room Setup found.
    pub limit: u16,
    pub public: bool,
    pub password: String,
    /// Typing goes to the password, not the title.
    pub on_password: bool,
    /// It changes the room the player owns, not a new one.
    pub editing: bool,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum MakeHit {
    Title,
    /// The limit's drop button: the sizes to pick from.
    Limit,
    Public(bool),
    Password,
    Ok,
    Cancel,
    Window,
}

impl Default for Make {
    fn default() -> Self {
        Self { title: String::new(), limit: LIMITS[LIMITS.len() - 1], public: true, password: String::new(), on_password: false, editing: false }
    }
}

impl Make {
    /// Room Setup: the window filled from the room's kept settings, its password and real size included.
    pub fn setup(settings: &Settings) -> Self {
        let Settings { title, password, public, limit } = settings.clone();
        Self { title, limit, public, password, editing: true, ..Self::default() }
    }

    /// What OK sends.
    pub fn settings(&self) -> Settings {
        Settings { title: self.title.clone(), password: self.password.clone(), public: self.public, limit: self.limit }
    }

    /// Why OK can't send, as the message its box shows: no title; a private room with no password, or one under 4 bytes.
    pub fn refusal(&self) -> Option<usize> {
        let password = self.password.chars().map(rustnarok_client::net::text_bytes).sum::<usize>();
        if self.title.is_empty() {
            Some(NO_TITLE)
        } else if !self.public && password < 4 {
            Some(if password == 0 { NO_PASSWORD } else { SHORT_PASSWORD })
        } else {
            None
        }
    }

    fn size() -> [f32; 2] {
        if crate::window::glass() { GLASS_MAKE_SIZE } else { MAKE_SIZE }
    }

    /// At ((W - 640)/2 + 185, 300 H / 480) in classic; centered cleanly under Glass.
    fn corner() -> [f32; 2] {
        let [width, height] = screen();
        if crate::window::glass() {
            return [((width - GLASS_MAKE_SIZE[0]) * 0.5).floor().max(0.0), ((height - GLASS_MAKE_SIZE[1]) * 0.5).floor().max(0.0)];
        }
        [((width - 640.0) / 2.0 + 185.0).floor(), (300.0 * height / 480.0).floor()]
    }

    /// What each place in the window is, in the window: the title bar's close and Cancel cancel.
    fn targets() -> [(&'static str, [f32; 2], [f32; 2], MakeHit); 8] {
        if crate::window::glass() {
            let [_, close] = crate::glass::tech_title_buttons(GLASS_MAKE_SIZE[0]);
            return [
                ("room_make_close", [close[0], close[1]], [close[2], close[3]], MakeHit::Cancel),
                ("room_make_ok", [GLASS_MAKE_OK[0], GLASS_MAKE_OK[1]], [GLASS_MAKE_OK[2], GLASS_MAKE_OK[3]], MakeHit::Ok),
                ("room_make_cancel", [GLASS_MAKE_CANCEL[0], GLASS_MAKE_CANCEL[1]], [GLASS_MAKE_CANCEL[2], GLASS_MAKE_CANCEL[3]], MakeHit::Cancel),
                ("room_make_title", [GLASS_MAKE_TITLE[0], GLASS_MAKE_TITLE[1]], [GLASS_MAKE_TITLE[2], GLASS_MAKE_TITLE[3]], MakeHit::Title),
                ("room_make_limit", [GLASS_MAKE_LIMIT[0], GLASS_MAKE_LIMIT[1]], [GLASS_MAKE_LIMIT[2], GLASS_MAKE_LIMIT[3]], MakeHit::Limit),
                ("room_make_public", [GLASS_MAKE_PUBLIC[0], GLASS_MAKE_PUBLIC[1]], [GLASS_MAKE_PUBLIC[2], GLASS_MAKE_PUBLIC[3]], MakeHit::Public(true)),
                ("room_make_private", [GLASS_MAKE_PRIVATE[0], GLASS_MAKE_PRIVATE[1]], [GLASS_MAKE_PRIVATE[2], GLASS_MAKE_PRIVATE[3]], MakeHit::Public(false)),
                ("room_make_password", [GLASS_MAKE_PASS[0], GLASS_MAKE_PASS[1]], [GLASS_MAKE_PASS[2], GLASS_MAKE_PASS[3]], MakeHit::Password),
            ];
        }
        let close = Frame::new([0.0; 2], MAKE_SIZE[0]).close_button();
        [
            ("room_make_close", close, window::BUTTON_SIZE, MakeHit::Cancel),
            ("room_make_ok", MAKE_OK, BUTTON, MakeHit::Ok),
            ("room_make_cancel", MAKE_CANCEL, BUTTON, MakeHit::Cancel),
            ("room_make_title", MAKE_TITLE_BOX.0, MAKE_TITLE_BOX.1, MakeHit::Title),
            ("room_make_limit", MAKE_LIMIT_DROP, DROP_BUTTON, MakeHit::Limit),
            ("room_make_public", MAKE_PUBLIC.0, MAKE_PUBLIC.1, MakeHit::Public(true)),
            ("room_make_private", MAKE_PRIVATE.0, MAKE_PRIVATE.1, MakeHit::Public(false)),
            ("room_make_password", MAKE_PASSWORD.0, MAKE_PASSWORD.1, MakeHit::Password),
        ]
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<MakeHit> {
        let local = offset(cursor, Self::corner().map(|value| -value));
        // ponytail: the kind box has one entry, so its drop button opens nothing.
        contains([0.0; 2], Self::size(), local)
            .then(|| Self::targets().into_iter().find(|&(_, place, size, _)| contains(place, size, local)).map_or(MakeHit::Window, |(.., hit)| hit))
    }

    /// A click; true when OK asks to make the room.
    pub fn click(&mut self, hit: MakeHit) -> bool {
        match hit {
            MakeHit::Title => self.on_password = false,
            MakeHit::Password => self.on_password = true,
            // The pick list under the box is the caller's (see `limit_list`).
            MakeHit::Limit => {}
            MakeHit::Public(public) => {
                self.public = public;
                self.on_password = !public;
            }
            MakeHit::Ok => return true,
            MakeHit::Cancel | MakeHit::Window => {}
        }
        false
    }

    /// Where the limit's pick list opens: under its box.
    pub fn limit_list() -> [f32; 2] {
        if crate::window::glass() {
            return offset(Self::corner(), [GLASS_MAKE_LIMIT[0], GLASS_MAKE_LIMIT[1] + GLASS_MAKE_LIMIT[3] + 2.0]);
        }
        offset(Self::corner(), LIMIT_LIST)
    }

    /// The window's boxes and buttons on screen (for the test driver).
    pub fn button_boxes() -> Vec<(String, [f32; 4])> {
        Self::targets()
            .into_iter()
            .skip(1)
            .map(|(name, place, size, _)| {
                let [x, y] = offset(Self::corner(), place);
                (name.to_owned(), [x, y, size[0], size[1]])
            })
            .collect()
    }

    /// Typing: the title takes 36 bytes of the code page, the password 8.
    pub fn type_text(&mut self, text: &str) {
        if self.on_password {
            type_within(&mut self.password, text, PASSWORD_BYTES);
        } else {
            type_within(&mut self.title, text, TITLE_BYTES);
        }
    }

    pub fn backspace(&mut self) {
        if self.on_password {
            self.password.pop()
        } else {
            self.title.pop()
        };
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        pointer: ([f32; 2], bool),
        caret: bool,
    ) {
        if crate::window::glass() {
            return self.draw_glass(layer, glass, font, messages, pointer, caret);
        }
        let corner = Self::corner();
        let at = |local: [f32; 2]| offset(corner, local);
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let frame = {
            let mut frame = Frame::new(corner, MAKE_SIZE[0]);
            frame.open = true;
            frame
        };
        frame.draw_title(layer, chrome, message(if self.editing { ROOM_SETUP } else { MAKE_TITLE }), pointer.0);
        layer.sprites.push((&assets.make_back, at([0.0, TITLE_HEIGHT]), assets.make_back.size));
        let typed = |text: String, on: bool| if on && caret { format!("{text}|") } else { text };
        let stars = "*".repeat(self.password.chars().count());
        for ((place, size), text) in [
            (MAKE_TITLE_BOX, typed(self.title.clone(), !self.on_password)),
            (MAKE_LIMIT_BOX, limit_label(self.limit, messages)),
            (MAKE_KIND_BOX, message(KIND).to_owned()),
            (MAKE_PASSWORD, typed(stars, self.on_password)),
        ] {
            layer.sprites.push((&assets.typed, at(place), size));
            layer.texts.push((text, at(offset(place, [3.0, size[1] - 15.0])), [0, 0, 0]));
        }
        let hit = self.hit(pointer.0);
        let look = |target: MakeHit| if hit == Some(target) { 1 + usize::from(pointer.1) } else { 0 };
        layer.sprites.push((&assets.drop[look(MakeHit::Limit)], at(MAKE_LIMIT_DROP), DROP_BUTTON));
        layer.sprites.push((&assets.drop[0], at(MAKE_KIND_DROP), DROP_BUTTON));
        for ((place, _), public, label) in [(MAKE_PUBLIC, true, PUBLIC), (MAKE_PRIVATE, false, PRIVATE)] {
            let radio = &assets.radio[usize::from(self.public == public)];
            layer.sprites.push((radio, at(place), radio.size));
            layer.texts.push((message(label).to_owned(), at(offset(place, [radio.size[0] + 2.0, -1.0])), [0, 0, 0]));
        }
        for (images, place, target) in [(&assets.ok, MAKE_OK, MakeHit::Ok), (&assets.cancel, MAKE_CANCEL, MakeHit::Cancel)] {
            layer.sprites.push((&images[look(target)], at(place), BUTTON));
        }
    }

    fn draw_glass<'a>(&self, layer: &mut Layer<'a>, glass: &'a crate::glass::Assets, font: &Font, messages: &[String], pointer: ([f32; 2], bool), caret: bool) {
        let corner = Self::corner();
        let at = |local: [f32; 2]| offset(corner, local);
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let tech = &glass.tech;
        let hit = self.hit(pointer.0);

        let header_title = if self.editing { "ROOM SETUP" } else { "CREATE CHAT ROOM" };
        tech.draw_frame(layer, glass, corner, GLASS_MAKE_SIZE, header_title, font.width(header_title), false, pointer.0);

        // Inner gold-trimmed chamfered card.
        tech.tab_gold.draw(layer, at([GLASS_MAKE_CARD[0], GLASS_MAKE_CARD[1]]), [GLASS_MAKE_CARD[2], GLASS_MAKE_CARD[3]]);

        let label_col = [0xA8, 0xBE, 0xDC];
        // Row 1: Title input (`Enter room title...`).
        layer.texts.push(("Title".to_owned(), at([28.0, 54.0]), label_col));
        let title_active = !self.on_password;
        (if title_active { &tech.tab_gold } else { &tech.row_bar }).draw(
            layer,
            at([GLASS_MAKE_TITLE[0], GLASS_MAKE_TITLE[1]]),
            [GLASS_MAKE_TITLE[2], GLASS_MAKE_TITLE[3]],
        );
        let ty = GLASS_MAKE_TITLE[1] + ((GLASS_MAKE_TITLE[3] - font.line_height()) * 0.5).floor();
        if self.title.is_empty() && !title_active {
            layer.texts.push(("Enter room title...".to_owned(), at([GLASS_MAKE_TITLE[0] + 10.0, ty]), crate::glass::MUTED));
        } else if self.title.is_empty() {
            let shown = if caret { "|Enter room title..." } else { "Enter room title..." };
            layer.texts.push((shown.to_owned(), at([GLASS_MAKE_TITLE[0] + 10.0, ty]), crate::glass::MUTED));
        } else {
            let shown = if title_active && caret { format!("{}|", self.title) } else { self.title.clone() };
            let fit = window::fit(font, &shown, GLASS_MAKE_TITLE[2] - 20.0);
            crate::glass::shadowed(layer, fit, at([GLASS_MAKE_TITLE[0] + 10.0, ty]), crate::glass::TEXT, false);
        }

        // Row 2: Limit & Type dropdown selectors.
        layer.texts.push(("Limit".to_owned(), at([28.0, 108.0]), label_col));
        let limit_hov = hit == Some(MakeHit::Limit);
        (if limit_hov { &tech.tab_gold } else { &tech.row_bar }).draw(
            layer,
            at([GLASS_MAKE_LIMIT[0], GLASS_MAKE_LIMIT[1]]),
            [GLASS_MAKE_LIMIT[2], GLASS_MAKE_LIMIT[3]],
        );
        let limit_text = limit_label(self.limit, messages);
        let ly = GLASS_MAKE_LIMIT[1] + ((GLASS_MAKE_LIMIT[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, limit_text, at([GLASS_MAKE_LIMIT[0] + 10.0, ly]), crate::glass::TEXT, false);
        layer.sprites.push((
            &tech.icon_down_cyan,
            at([GLASS_MAKE_LIMIT[0] + GLASS_MAKE_LIMIT[2] - 18.0, GLASS_MAKE_LIMIT[1] + ((GLASS_MAKE_LIMIT[3] - tech.icon_down_cyan.size[1]) * 0.5).floor()]),
            tech.icon_down_cyan.size,
        ));

        layer.texts.push(("Type".to_owned(), at([226.0, 108.0]), label_col));
        tech.row_bar.draw(layer, at([GLASS_MAKE_TYPE[0], GLASS_MAKE_TYPE[1]]), [GLASS_MAKE_TYPE[2], GLASS_MAKE_TYPE[3]]);
        let kind_raw = message(KIND);
        let kind_text = if kind_raw.is_empty() { "Chat Room" } else { kind_raw };
        crate::glass::shadowed(layer, kind_text.to_owned(), at([GLASS_MAKE_TYPE[0] + 10.0, ly]), crate::glass::TEXT, false);
        layer.sprites.push((
            &tech.icon_down_cyan,
            at([GLASS_MAKE_TYPE[0] + GLASS_MAKE_TYPE[2] - 18.0, GLASS_MAKE_TYPE[1] + ((GLASS_MAKE_TYPE[3] - tech.icon_down_cyan.size[1]) * 0.5).floor()]),
            tech.icon_down_cyan.size,
        ));

        // Row 3: Access radio buttons (`Public` / `Private`) + `Sign (Password)` input.
        layer.texts.push(("Access".to_owned(), at([28.0, 162.0]), label_col));
        for (rect, is_public, msg_id, fallback) in [(GLASS_MAKE_PUBLIC, true, PUBLIC, "Public"), (GLASS_MAKE_PRIVATE, false, PRIVATE, "Private")] {
            let on = self.public == is_public;
            let radio = &tech.radio[usize::from(on)];
            layer.sprites.push((radio, at([rect[0], rect[1] + 2.0]), radio.size));
            let raw = message(msg_id);
            let lbl = if raw.is_empty() { fallback } else { raw };
            let col = if on { crate::glass::TEXT } else { crate::glass::MUTED };
            crate::glass::shadowed(layer, lbl.to_owned(), at([rect[0] + 22.0, rect[1] + 3.0]), col, on);
        }

        layer.texts.push(("Sign (Password)".to_owned(), at([226.0, 162.0]), label_col));
        (if self.on_password { &tech.tab_gold } else { &tech.row_bar }).draw(
            layer,
            at([GLASS_MAKE_PASS[0], GLASS_MAKE_PASS[1]]),
            [GLASS_MAKE_PASS[2], GLASS_MAKE_PASS[3]],
        );
        let py = GLASS_MAKE_PASS[1] + ((GLASS_MAKE_PASS[3] - font.line_height()) * 0.5).floor();
        if self.password.is_empty() {
            let shown = if self.on_password && caret { "|Optional password..." } else { "Optional password..." };
            layer.texts.push((shown.to_owned(), at([GLASS_MAKE_PASS[0] + 10.0, py]), crate::glass::MUTED));
        } else {
            let stars = "*".repeat(self.password.chars().count());
            let shown = if self.on_password && caret { format!("{stars}|") } else { stars };
            crate::glass::shadowed(layer, shown, at([GLASS_MAKE_PASS[0] + 10.0, py]), crate::glass::TEXT, false);
        }

        // Footer buttons: glowing blue-gold `OK` + dark `CANCEL`.
        let ok_hov = hit == Some(MakeHit::Ok);
        tech.btn_primary[usize::from(ok_hov)].draw(layer, at([GLASS_MAKE_OK[0], GLASS_MAKE_OK[1]]), [GLASS_MAKE_OK[2], GLASS_MAKE_OK[3]]);
        let mid_y = GLASS_MAKE_OK[1] + (GLASS_MAKE_OK[3] * 0.5).floor() - 1.0;
        layer.sprites.push((&tech.line_cyan, at([GLASS_MAKE_OK[0] + 5.0, mid_y]), [3.0, 3.0]));
        layer.sprites.push((&tech.line_cyan, at([GLASS_MAKE_OK[0] + GLASS_MAKE_OK[2] - 8.0, mid_y]), [3.0, 3.0]));
        let ok_x = GLASS_MAKE_OK[0] + ((GLASS_MAKE_OK[2] - font.ui_bold_width("OK")) * 0.5).floor();
        let btn_ty = GLASS_MAKE_OK[1] + ((GLASS_MAKE_OK[3] - font.line_height()) * 0.5).floor();
        crate::glass::shadowed(layer, "OK".to_owned(), at([ok_x, btn_ty]), crate::glass::TEXT, true);

        let cancel_hov = hit == Some(MakeHit::Cancel);
        tech.btn_secondary[usize::from(cancel_hov)].draw(layer, at([GLASS_MAKE_CANCEL[0], GLASS_MAKE_CANCEL[1]]), [GLASS_MAKE_CANCEL[2], GLASS_MAKE_CANCEL[3]]);
        let cx = GLASS_MAKE_CANCEL[0] + ((GLASS_MAKE_CANCEL[2] - font.ui_bold_width("CANCEL")) * 0.5).floor();
        crate::glass::shadowed(layer, "CANCEL".to_owned(), at([cx, btn_ty]), crate::glass::TEXT, true);
    }
}

/// Under the Glass skin: Vigrid TechWindow chamfered Create Chat Room modal (`440×266`).
const GLASS_MAKE_SIZE: [f32; 2] = [440.0, 266.0];
const GLASS_MAKE_CARD: [f32; 4] = [16.0, 44.0, 408.0, 174.0];
const GLASS_MAKE_TITLE: [f32; 4] = [28.0, 72.0, 384.0, 28.0];
const GLASS_MAKE_LIMIT: [f32; 4] = [28.0, 126.0, 186.0, 26.0];
const GLASS_MAKE_TYPE: [f32; 4] = [226.0, 126.0, 186.0, 26.0];
const GLASS_MAKE_PUBLIC: [f32; 4] = [28.0, 182.0, 82.0, 22.0];
const GLASS_MAKE_PRIVATE: [f32; 4] = [118.0, 182.0, 82.0, 22.0];
const GLASS_MAKE_PASS: [f32; 4] = [226.0, 179.0, 186.0, 26.0];
const GLASS_MAKE_OK: [f32; 4] = [272.0, 228.0, 72.0, 26.0];
const GLASS_MAKE_CANCEL: [f32; 4] = [352.0, 228.0, 72.0, 26.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_cut_sign_its_whole_words() {
        let font = Font::load();
        assert_eq!(whole_text(&font, &Sign::shop(7, "Cheap pots".to_owned())), None);
        let long = Sign::shop(7, "Selling cheap Jellopy for every adve".to_owned());
        assert!(shown_text(&font, &long).ends_with("..."));
        assert_eq!(whole_text(&font, &long).as_deref(), Some(long.title.as_str()));
        // The strip on a board at (430, 266): (461, 274), 106 x 15.
        assert_eq!(text_strip([430.0, 266.0, 570.0, 300.0]), [461.0, 274.0, 106.0, 15.0]);
    }

    #[test]
    fn places_the_boards() {
        // A head point at (500, 300): both 140x34 and centred, a shop's bottom on it, a chat room's 17 lower.
        assert_eq!(sign_rect(SHOP, [500.0, 300.0]), [430.0, 266.0, 570.0, 300.0]);
        assert_eq!(sign_rect(BUYING_STORE, [500.0, 300.0]), [430.0, 266.0, 570.0, 300.0]);
        assert_eq!(sign_rect(1, [500.0, 300.0]), [430.0, 283.0, 570.0, 317.0]);
        assert_eq!(sign_rect(0, [500.5, 300.0]), [431.0, 283.0, 571.0, 317.0]);
        // A shop board: white over 140 x 28, the grey line 136 x 24 at (2, 2), both with rounded corners; the icon at (3, 3).
        let (fill, line, icon) = shop_pieces();
        assert_eq!([fill[0], fill[2]], [[3.0, 0.0, 134.0, 1.0], [0.0, 3.0, 140.0, 22.0]]);
        assert_eq!(line[..4], [[5.0, 2.0, 130.0, 1.0], [5.0, 25.0, 130.0, 1.0], [2.0, 5.0, 1.0, 18.0], [137.0, 5.0, 1.0, 18.0]]);
        assert_eq!(icon, [3.0, 3.0]);
        // The chat room board's edges: tiles every 12 px from 12 up to the right corner at 126; the bottom row under the top one.
        assert_eq!(edge_tiles(), (1..=10).map(|step| step as f32 * 12.0).collect::<Vec<_>>());
        assert_eq!(BOTTOM_ROW, PIECE);
    }

    #[test]
    fn gives_the_owner_its_tools() {
        let sign = Sign { id: 7, limit: 12, users: 2, kind: 0, title: "QA room".into() };
        let mut room = Room::new(sign.clone(), vec![("LaneA1".into(), true), ("LaneA2".into(), false)], ROOM_SIZE);
        assert!(room.owned_by("LaneA1") && !room.owned_by("LaneA2"));
        // The owner's menu is for the others; the others have none.
        assert_eq!(room.member_choices(1, "LaneA1"), Some("LaneA2".into()));
        assert_eq!([room.member_choices(0, "LaneA1"), room.member_choices(0, "LaneA2")], [None, None]);
        // The member rows hit, and the list under them (where the owner's menu is Room Setup alone).
        let boxes = room.button_boxes();
        let middle = |area: [f32; 4]| [area[0] + area[2] / 2.0, area[1] + area[3] / 2.0];
        assert_eq!((boxes[2].0.as_str(), room.hit(middle(boxes[2].1))), ("room_member_LaneA2", Some(RoomHit::Members(Some(1)))));
        assert_eq!(room.hit(offset(middle(boxes[2].1), [0.0, LINE])), Some(RoomHit::Members(None)));
        // The line between the talk and the list is at 222 of 280; the footer under them is the window's.
        assert_eq!(room.divider(), 222.0);
        assert_eq!(room.hit(room.frame.at([250.0, ROOM_SIZE[1] - ROOM_FOOTER])), Some(RoomHit::Window));
        // The corner grip: 32 px steps from 280 x 120 up to 504 x 376.
        assert_eq!(room.hit(middle(boxes[0].1)), Some(RoomHit::Resize));
        assert_eq!([room_size([100.0, 100.0]), room_size([311.0, 152.0]), room_size([900.0, 900.0])], [ROOM_SIZE, [280.0, 152.0], [504.0, 376.0]]);
        room.start_resize([0.0; 2]);
        assert!(room.resize_to([40.0, 70.0]) && room.stop_resize() && !room.resize_to([0.0; 2]));
        assert_eq!((room.size, room.divider()), ([312.0, 184.0], 248.0));
        // Room Setup starts from the kept settings: the password and a size not in the list are kept; entering keeps the
        // board's words with no password.
        let kept = Settings { title: "QA room".into(), password: "pw12".into(), public: false, limit: 12 };
        let make = Make::setup(&kept);
        assert_eq!((make.title.as_str(), make.limit, make.public, make.password.as_str(), make.editing), ("QA room", 12, false, "pw12", true));
        assert_eq!(make.settings(), kept);
        assert_eq!(kept.sign(), Sign { id: 0, users: 1, ..sign.clone() });
        assert_eq!(Settings::from_sign(&sign), Settings { password: String::new(), ..kept });
    }

    #[test]
    fn asks_a_password_in_its_own_box() {
        // At 1024 x 768 the box is at (392, 320), OK at (121, 14) in it; the rest of the box is just the box.
        let mut password = Password::new(7);
        assert_eq!(Password::corner(), [392.0, 320.0]);
        assert_eq!([password.hit([513.0, 334.0]), password.hit([400.0, 330.0]), password.hit([391.0, 330.0])], [Some(true), Some(false), None]);
        assert_eq!(Password::button_boxes(), vec![("room_password_ok".to_owned(), [513.0, 334.0, 42.0, 20.0])]);
        // 8 bytes at most, control characters left out.
        password.type_text("abc\r");
        password.type_text("defghij");
        assert_eq!(password.typed, "abcdefgh");
    }

    #[test]
    fn takes_a_room_line_of_234_bytes() {
        let mut room = Room::new(Sign { id: 1, limit: 20, users: 1, kind: 1, title: "Hi".into() }, Vec::new(), ROOM_SIZE);
        assert_eq!(room.frame.position, ROOM_POSITION);
        room.type_line(&"y".repeat(230));
        room.type_line("z\rzzzzzz");
        assert_eq!((room.input.len(), room.input.ends_with("zzzz")), (234, true));
    }

    #[test]
    fn titles_the_window_public_or_private() {
        let messages: Vec<String> = (0..=90)
            .map(|id| match id {
                89 => "Pri:".to_owned(),
                90 => "Pub:".to_owned(),
                _ => String::new(),
            })
            .collect();
        let sign = Sign { id: 7, limit: 20, users: 2, kind: 0, title: "QA".into() };
        let room = Room::new(sign.clone(), Vec::new(), ROOM_SIZE);
        assert_eq!(room.title(&messages), "Pri:QA (2/20)");
        // Any other kind is public, an NPC's too; the board keeps no prefix.
        for kind in [1, 3] {
            assert_eq!(Room::new(Sign { kind, ..sign.clone() }, Vec::new(), ROOM_SIZE).title(&messages), "Pub:QA (2/20)");
        }
        assert_eq!(sign.text(), "QA (2/20)");
    }

    #[test]
    fn picks_a_member_for_whispers_and_the_menu() {
        use RoomChoice::*;
        let sign = Sign { id: 7, limit: 20, users: 3, kind: 1, title: "QA room".into() };
        let mut room = Room::new(sign, vec![("Owner".into(), true), ("Guest".into(), false), ("Pal".into(), false)], ROOM_SIZE);
        let friend = |name: &str| name == "Pal";
        // No row picked: the owner's Room Setup and everyone's save; lines go to the room.
        assert_eq!((room.menu("Owner", friend), room.menu("Guest", friend)), (vec![Setup, Save], vec![Save]));
        assert_eq!(room.whisper_to("Guest", "hi"), None);
        // The owner picks a guest: kick, hand over, information, friend, Room Setup; a friend already isn't offered again.
        room.picked = Some(1);
        assert_eq!(room.menu("Owner", friend), vec![Kick, HandOver, Information, Friend, Setup]);
        room.picked = Some(2);
        assert_eq!(room.menu("Owner", friend), vec![Kick, HandOver, Information, Setup]);
        // A member on another member, and anyone on their own row.
        assert_eq!(room.menu("Guest", friend), vec![Information]);
        room.picked = Some(0);
        assert_eq!((room.menu("Guest", friend), room.menu("Owner", friend)), (vec![Information, Friend], vec![Information, Setup]));
        // A picked member gets the line as a whisper, unless it's us or a / command.
        assert_eq!(room.whisper_to("Guest", "hi"), Some("Owner".into()));
        assert_eq!([room.whisper_to("Owner", "hi"), room.whisper_to("Guest", "/q")], [None, None]);
        assert_eq!([Kick, HandOver, Information, Friend, Setup, Save].map(RoomChoice::message), [127, 128, 129, 358, 126, 312]);
    }

    #[test]
    fn names_the_saved_talk_after_the_room() {
        let folder = Path::new("Chat");
        assert_eq!(save_path(folder, "QA room", |_| false), folder.join("QA room.txt"));
        // Characters a file name can't hold become _, and a taken name is numbered.
        assert_eq!(save_path(folder, "a/b:c*?\"<>|\\", |_| false), folder.join("a_b_c_______.txt"));
        let taken = [folder.join("QA.txt"), folder.join("QA001.txt")];
        assert_eq!(save_path(folder, "QA", |path| taken.iter().any(|taken| taken == path)), folder.join("QA002.txt"));
    }

    #[test]
    fn signs_count_and_makes_pick_sizes() {
        let sign = Sign { id: 1, limit: 20, users: 3, kind: 1, title: "Hi".into() };
        assert_eq!(sign.text(), "Hi (3/20)");
        assert_eq!(Sign { kind: 3, ..sign }.text(), "Hi");
        assert_eq!(Sign::buying_store(7, "Buying Jellopy".into()).text(), "Buying Jellopy");
        let mut make = Make::default();
        make.type_text("Trade\u{8} room");
        assert_eq!(make.title, "Trade room");
        // A new room is for 20; the drop button offers 2 to 20 and a click leaves the size as it was.
        assert_eq!(make.limit, 20);
        assert!(!make.click(MakeHit::Limit));
        assert_eq!(make.limit, 20);
        let messages: Vec<String> = (0..=PPL).map(|id| if id == PPL { "Ppl".into() } else { String::new() }).collect();
        assert_eq!(LIMITS.map(|limit| limit_label(limit, &messages)), ["2 Ppl", "3 Ppl", "5 Ppl", "10 Ppl", "15 Ppl", "20 Ppl"]);
        let boxes = Make::button_boxes();
        let drop = boxes.iter().find(|(name, _)| name == "room_make_limit").unwrap().1;
        assert_eq!(make.hit([drop[0] + 9.0, drop[1] + 9.0]), Some(MakeHit::Limit));
        assert_eq!(make.hit([drop[0] - 9.0, drop[1] + 9.0]), Some(MakeHit::Window));
        // At 1024 x 768 the window is at (377, 480); the pick list opens under the limit box.
        assert_eq!(Make::corner(), [377.0, 480.0]);
        assert_eq!(drop, [377.0 + 119.0, 480.0 + 46.0, 18.0, 18.0]);
        assert_eq!(Make::limit_list(), [377.0 + 45.0, 480.0 + 64.0]);
        // The password box is there for a public room too; the kind box's button opens nothing.
        assert_eq!(make.hit([377.0 + 183.0, 480.0 + 71.0]), Some(MakeHit::Password));
        assert_eq!(make.hit([377.0 + 260.0, 480.0 + 50.0]), Some(MakeHit::Window));
        assert_eq!(make.hit([377.0 + 46.0, 480.0 + 25.0]), Some(MakeHit::Title));
        // The title takes 36 bytes.
        make.type_text(&"x".repeat(40));
        assert_eq!(make.title.len(), 36);
        make.title = "Trade room".into();
        make.click(MakeHit::Public(false));
        make.type_text("123456789");
        assert_eq!(make.password, "12345678");
        assert!(make.click(MakeHit::Ok));
        assert_eq!(make.refusal(), None);
        // OK's checks: a title, then a private room's password of 4 bytes or more.
        assert_eq!(Make::default().refusal(), Some(NO_TITLE));
        let private = |password: &str| Make { title: "Hi".into(), public: false, password: password.into(), ..Make::default() };
        assert_eq!([private("").refusal(), private("abc").refusal(), private("abcd").refusal()], [Some(NO_PASSWORD), Some(SHORT_PASSWORD), None]);
        assert_eq!(Make { public: true, ..private("") }.refusal(), None);
        // Alt+C: a toggle, then nothing in a room, then the vending refusal.
        assert_eq!(
            [toggle(true, true, true), toggle(false, true, true), toggle(false, false, true), toggle(false, false, false)],
            [Toggle::Close, Toggle::Nothing, Toggle::Refuse, Toggle::Open]
        );
        // The title bar's close is Cancel.
        let close = offset(Make::corner(), [MAKE_SIZE[0] - 14.0 + 5.0, 3.0 + 5.0]);
        assert_eq!(make.hit(close), Some(MakeHit::Cancel));
    }

    #[test]
    fn scrolls_chat_log_with_wheel_and_clamps() {
        let font = Font::load();
        let mut room = Room::new(Sign { id: 1, limit: 20, users: 1, kind: 1, title: "TEST".into() }, Vec::new(), GLASS_ROOM_MIN);
        for i in 0..15 {
            room.lines.push((format!("Admin : line {i}"), OWN_LINE));
        }
        let (_, _, max_scroll) = room.glass_wrapped(&font);
        assert!(max_scroll > 0);
        // Wheel away from player (negative rows) scrolls up into older messages; wheel toward player (positive) scrolls back down.
        room.scroll_by(-2, &font);
        assert_eq!(room.scroll, 2);
        room.scroll_by(-100, &font);
        assert_eq!(room.scroll, max_scroll);
        room.scroll_by(1, &font);
        assert_eq!(room.scroll, max_scroll - 1);
        room.scroll_by(100, &font);
        assert_eq!(room.scroll, 0);
    }
}
