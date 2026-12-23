//! The chat window at the bottom of the screen: two tabs each with its own log, the log and the input line, and the
//! tab settings window that picks which kinds of lines each tab shows.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rustnarok_client::grf::Grf;
use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, LogIcon, MUTED, TEXT, shadowed};
use crate::item_card::BLUE;
use crate::line_edit::{Caret, History, Move};
use crate::links::{self, ItemLink, Target};
use crate::render::{Gpu, Texture};
use crate::window::{Chrome, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, contains, screen};

mod torn;
pub use torn::Torn;

/// The size steps go 0 to 15; F10 walks 0 → 1 → 4 → 7 → 10 → 13 → 0, dragging the top edge gives any.
const MOST_STEP: usize = 15;
/// The step a new window has: 96 tall.
const DEFAULT_STEP: usize = 1;
const WIDTH: f32 = 600.0;
const LINE: f32 = 14.0;
const TAB_HEIGHT: f32 = 16.0;
/// The tab strip starts at x 3; a tab is as wide as its label and 10, the label cut to 600 / tabs less 10.
const STRIP_X: f32 = 3.0;
const TAB_PADDING: f32 = 10.0;
/// A tab's width before the first frame measures its label.
const UNMEASURED_TAB: f32 = 50.0;
/// The most tabs and torn-off windows together, and "Cannot add more." past it; new tabs are "NewTab_<n>".
const MOST_TABS: usize = 10;
pub const CANNOT_ADD_MORE: usize = 1578;
const NEW_TAB: &str = "NewTab_";
/// A new tab must leave this much of the window's width to the buttons.
const STRIP_ROOM: f32 = 90.0;
/// The log box under the tabs, window-local; it is the window's height less 44 tall.
const LOG_BOX: [f32; 2] = [5.0, 18.0];
const LOG_WIDTH: f32 = 592.0;
const LOG_UNDER: f32 = 44.0;
/// A line's text in the log box, and its black copy one down and right.
const LINE_TEXT: [f32; 2] = [2.0, 3.0];
/// The input bar, its bottom 24: the whisper name box, its list button, the message box and the two buttons, from
/// the bar's top left.
const INPUT_HEIGHT: f32 = 24.0;
const NAME_BOX: ([f32; 2], [f32; 2]) = ([6.0, 4.0], [90.0, 16.0]);
const LIST_BUTTON: [f32; 2] = [97.0, 3.0];
/// The whisper-name list that drops from the list button. It grows upward: the bar sits on the screen's bottom.
// ponytail: this button's job is the session's recent whisper names. The list opens upward so it stays on screen.
const LIST_BUTTON_SIZE: [f32; 2] = [8.0, 18.0];
/// The whisper-name list: 112 wide, 16 px rows, five shown at most (the names, then a blank one); the wheel scrolls it.
const LIST_ROW: f32 = 16.0;
const LIST_WIDTH: f32 = 112.0;
const LIST_ROWS: usize = 5;
/// "No Whisper List.", in red.
pub const NO_WHISPER_LIST: usize = 192;
/// Each tab keeps this many lines; a line is cut into pieces of at most this many bytes, then wrapped at this width.
pub const MOST_LINES: usize = 240;
const PIECE_BYTES: usize = 94;
#[cfg(test)]
const WRAP_WIDTH: f32 = 576.0;
/// The scrollbar at the log's right: its width and its arrows' height.
const SCROLLBAR: f32 = 13.0;
const ARROW: f32 = 10.0;
/// The lock, at the right of the top row. A press in the 9×9 just right of x 580 toggles it (y 1 to 13).
const LOCK_AT: [f32; 2] = [WIDTH - 20.0, 4.0];
const LOCK_HIT: [f32; 2] = [9.0, 9.0];
/// The invisible strip along the top that resizes the window, and the tallest it goes.
const RESIZE: ([f32; 2], [f32; 2]) = ([3.0, 16.0], [574.0, 6.0]);
const TOP_ROW: f32 = 20.0;
const MESSAGE_BOX: ([f32; 2], [f32; 2]) = ([110.0, 4.0], [460.0, 16.0]);
const SEND_TO_BUTTON: [f32; 2] = [572.0, 7.0];
const SIZE_BUTTON: [f32; 2] = [586.0, 7.0];
const BUTTON_SIZE: [f32; 2] = [11.0, 11.0];
/// The input bar buttons' tooltips: the whisper list, the receiving group, the size.
const TOOLTIPS: [usize; 3] = [3187, 3188, 3189];
const TAB_MESSAGES: [usize; 2] = [1291, 1292];
/// The line over the input bar.
const FRAME_LINE: [u8; 4] = [142, 142, 142, 0xFF];
/// The most the whisper name and the message take, in bytes as sent (CP949).
// ponytail: counted in CP949 bytes, as the server reads them, not in characters.
pub const NAME_MOST: usize = 24;
pub const MESSAGE_MOST: usize = 234;
/// Battle messages (category 16), the party members' (17) in party chat's pink.
pub const BATTLE_OWN: [u8; 3] = [255, 255, 0];
/// Party chat: the player's own lines and the others'.
pub const PARTY_OURS: [u8; 3] = [255, 200, 0];
pub const PARTY: [u8; 3] = [255, 200, 200];
/// Chat colours the kinds are read from: the player's own line, the guild's and the clan's, a skill's message.
const OWN: [u8; 3] = [0x00, 0xFF, 0x00];
const PUBLIC: [u8; 3] = [255, 255, 255];
const GUILD: [u8; 3] = [180, 255, 180];
pub const CLAN: [u8; 3] = [255, 180, 180];
const SKILL_MESSAGE: [u8; 3] = [0xCD, 0xCD, 0xFF];
/// Pure red: an error line the game shows in every tab.
const ERROR_RED: [u8; 3] = [0xFF, 0x00, 0x00];
/// The log's and the shown tab's black, the other tabs' darker one; the caret.
const DARK: [u8; 4] = [0, 0, 0, 0x66];
const TAB_DARK: [u8; 4] = [0, 0, 0, 0x99];
const DARKER: [u8; 4] = [0, 0, 0, 0xBF];
const TAB_BORDER: [u8; 4] = [0x95, 0x95, 0x95, 0xFF];

/// Minimalist PvP Glass main Chat metrics: frameless smoke log + single slim bottom chamfered bar (`26 px`).
const GLASS_BAR_H: f32 = 26.0;
const GLASS_FOOT_H: f32 = 30.0;
const GLASS_TAB_H: f32 = 18.0;
const GLASS_TAB_GAP: f32 = 4.0;
const GLASS_ICON_SIZE: [f32; 2] = [18.0, 18.0];
const GLASS_ICON_GAP: f32 = 2.0;
const GLASS_CHAN_W: f32 = 58.0;

/// Three compact minimalist icons at the right end of the Glass bottom bar (`⚙`, `🔒`, `⤢`).
fn glass_bar_icons(h: f32) -> [(Hit, [f32; 4], &'static str); 3] {
    let y = h - GLASS_FOOT_H + 4.0;
    let x2 = WIDTH - 14.0 - GLASS_ICON_SIZE[0];
    let x1 = x2 - GLASS_ICON_SIZE[0] - GLASS_ICON_GAP;
    let x0 = x1 - GLASS_ICON_SIZE[0] - GLASS_ICON_GAP;
    [
        (Hit::Options, [x0, y, GLASS_ICON_SIZE[0], GLASS_ICON_SIZE[1]], "chat_options"),
        (Hit::Lock, [x1, y, GLASS_ICON_SIZE[0], GLASS_ICON_SIZE[1]], "chat_lock"),
        (Hit::Size, [x2, y, GLASS_ICON_SIZE[0], GLASS_ICON_SIZE[1]], "chat_size"),
    ]
}

/// The window's height at step `step`: the input bar alone at 0, else the tabs, the log and the bar.
fn height(step: usize) -> f32 {
    if crate::window::glass() {
        return if step == 0 { GLASS_FOOT_H + 2.0 } else { GLASS_FOOT_H + 18.0 + LINE * (step + 5) as f32 };
    }
    if step == 0 { INPUT_HEIGHT } else { INPUT_HEIGHT + TAB_HEIGHT + LINE * (step + 3) as f32 }
}

/// F10's next step: 0 → 1, else up to the next of 1, 4, 7, 10, 13 (a dragged step snaps to it), past 15 back to 0.
fn next_step(step: usize) -> usize {
    match step {
        0 => 1,
        _ => Some(3 * ((step + 3) / 3) + 1).filter(|&next| next <= MOST_STEP).unwrap_or(0),
    }
}

/// The step a window dragged to `height` gets: 0 under 72, else one per 14 px, at most 15.
fn step_for(height: f32) -> usize {
    if crate::window::glass() {
        return if height < 72.0 { 0 } else { (((height - 72.0) / LINE) as usize + 1).min(MOST_STEP) };
    }
    if height < 72.0 { 0 } else { (((height - 72.0) / 14.0) as usize + 1).min(MOST_STEP) }
}

/// The lines the log box shows at step `step`: those whose 14 rows fit in it.
fn rows(step: usize) -> usize {
    if step == 0 {
        0
    } else if crate::window::glass() {
        ((height(step) - GLASS_FOOT_H - 16.0 - LINE_TEXT[1]) / LINE) as usize
    } else {
        ((height(step) - LOG_UNDER - LINE_TEXT[1]) / LINE) as usize
    }
}

/// Where line `row` of the log box puts its text, window-local; the black copy goes one down and right.
#[cfg(test)]
fn line_at(row: usize) -> [f32; 2] {
    [LOG_BOX[0] + LINE_TEXT[0], LOG_BOX[1] + LINE_TEXT[1] + LINE * row as f32]
}

/// The game's category of a chat line (its t, 0 to 25), for which tab shows it.
// ponytail: how a line's colour tells its kind (whispers say so themselves) is ours; the kinds the call sites name are the game's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// 0: system notices and errors.
    General,
    /// 1: others' chat, and ours (`Own`, shown with it).
    Public,
    Whisper,
    Party,
    Guild,
    /// 5: ally chat (nothing sends it yet).
    Ally,
    /// 6: "You got %s (%d)."
    ItemLog,
    Equipment,
    Status,
    PartyItemLog,
    PartyStatus,
    SkillFailure,
    PartyConfig,
    DamagedEquipment,
    /// 14: the woe broadcasts.
    Woe,
    /// 15: party booking's search messages (nothing sends these yet).
    PartySearch,
    /// 16 and 17: damage lines, ours and party members'.
    Battle,
    PartyBattle,
    Experience,
    Quest,
    Battlefield,
    Clan,
    DisplayCall,
    GuildExp,
    EquipProperties,
    /// 25: broadcasts, in every tab.
    Broadcast,
    /// Our own chat line: category 1, but its speaker isn't ours to pick (a double click does nothing).
    Own,
    /// What an agent on the control socket does, shown in its own tab (not in `ALL`: no settings, nothing saved).
    Mcp,
}

impl Kind {
    /// The game's categories in order, 0 to 25.
    pub const ALL: [Kind; 26] = [
        Kind::General,
        Kind::Public,
        Kind::Whisper,
        Kind::Party,
        Kind::Guild,
        Kind::Ally,
        Kind::ItemLog,
        Kind::Equipment,
        Kind::Status,
        Kind::PartyItemLog,
        Kind::PartyStatus,
        Kind::SkillFailure,
        Kind::PartyConfig,
        Kind::DamagedEquipment,
        Kind::Woe,
        Kind::PartySearch,
        Kind::Battle,
        Kind::PartyBattle,
        Kind::Experience,
        Kind::Quest,
        Kind::Battlefield,
        Kind::Clan,
        Kind::DisplayCall,
        Kind::GuildExp,
        Kind::EquipProperties,
        Kind::Broadcast,
    ];

    /// The kind a line in `color` is.
    pub fn of_color(color: [u8; 3]) -> Self {
        match color {
            PUBLIC => Kind::Public,
            OWN => Kind::Own,
            PARTY | PARTY_OURS => Kind::Party,
            GUILD => Kind::Guild,
            CLAN => Kind::Clan,
            SKILL_MESSAGE => Kind::SkillFailure,
            _ => Kind::General,
        }
    }

    /// The category a tab's options are about: our own chat is public chat.
    fn category(self) -> Kind {
        if self == Kind::Own { Kind::Public } else { self }
    }

    /// Its name in the tab settings window: the game's message, or ours where the data has none (4028-4031 are past the
    /// end of its table).
    pub fn label(self, messages: &[String]) -> String {
        let (id, fallback) = match self {
            Kind::General => (1291, "Chat"),
            Kind::Public | Kind::Own => (1277, "Public Chat"),
            Kind::Whisper => (1278, "Whisper"),
            Kind::Party => (1279, "Party Chat"),
            Kind::Guild => (1280, "Guild Chat"),
            Kind::Ally => (4031, "Ally Chat"),
            Kind::ItemLog => (1281, "Item Log"),
            Kind::Equipment => (1282, "Equipment On/Off"),
            Kind::Status => (1283, "Status Log"),
            Kind::PartyItemLog => (1284, "Party Member Item Log"),
            Kind::PartyStatus => (1285, "Party Member Status Log"),
            Kind::SkillFailure => (1286, "Skill Failure"),
            Kind::PartyConfig => (1287, "Party Configuration"),
            Kind::DamagedEquipment => (1288, "Damaged Equipment"),
            Kind::Woe => (1331, "WOE Information"),
            Kind::PartySearch => (1549, "Party member search"),
            Kind::Battle => (1618, "Battle message"),
            Kind::PartyBattle => (1619, "Party member's battle message"),
            Kind::Experience => (1620, "Experience message"),
            Kind::Quest => (1622, "Quest information"),
            Kind::Battlefield => (1623, "Battlefield message"),
            Kind::Clan => (2365, "Clan Chat"),
            Kind::DisplayCall => (2980, "Display Call messages"),
            Kind::GuildExp => (4028, "Guild EXP tribute"),
            Kind::EquipProperties => (4030, "Equipment properties"),
            Kind::Broadcast => (0, "Broadcasts"),
            Kind::Mcp => (0, "MCP"),
        };
        messages.get(id).filter(|text| id != 0 && !text.is_empty()).cloned().unwrap_or_else(|| fallback.to_owned())
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::General => "general",
            Kind::Public => "public",
            Kind::Own => "own",
            Kind::Whisper => "whisper",
            Kind::Party => "party",
            Kind::Guild => "guild",
            Kind::Ally => "ally",
            Kind::ItemLog => "item_log",
            Kind::Equipment => "equipment",
            Kind::Status => "status",
            Kind::PartyItemLog => "party_item_log",
            Kind::PartyStatus => "party_status",
            Kind::SkillFailure => "skill_failure",
            Kind::PartyConfig => "party_config",
            Kind::DamagedEquipment => "damaged_equipment",
            Kind::Woe => "woe",
            Kind::PartySearch => "party_search",
            Kind::Battle => "battle",
            Kind::PartyBattle => "party_battle",
            Kind::Experience => "experience",
            Kind::Quest => "quest",
            Kind::Battlefield => "battlefield",
            Kind::Clan => "clan",
            Kind::DisplayCall => "display_call",
            Kind::GuildExp => "guild_exp",
            Kind::EquipProperties => "equip_properties",
            Kind::Broadcast => "broadcast",
            Kind::Mcp => "mcp",
        }
    }
}

/// A tab's name: one of the game's messages (its first two tabs), or a text (new and renamed tabs, the MCP tab).
#[derive(Debug, Clone, PartialEq)]
pub enum Label {
    Message(usize),
    Text(String),
}

impl Label {
    pub fn text<'a>(&'a self, messages: &'a [String]) -> &'a str {
        match self {
            Label::Message(id) => messages.get(*id).map_or("", String::as_str),
            Label::Text(text) => text,
        }
    }

    /// As saved: "#<id>" for a message.
    fn saved(&self) -> String {
        match self {
            Label::Message(id) => format!("#{id}"),
            Label::Text(text) => text.clone(),
        }
    }

    fn from_saved(text: &str) -> Self {
        text.strip_prefix('#').and_then(|id| id.parse().ok()).map_or_else(|| Label::Text(text.to_owned()), Label::Message)
    }
}

/// A tab: its name, the kinds of lines it shows, and how far its log is scrolled back.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub label: Label,
    pub kinds: HashSet<Kind>,
    /// Its log, wrapped, oldest first (the last 240); pieces still to wrap; how many rows back it is scrolled.
    rows: Vec<Row>,
    fresh: Vec<Row>,
    scroll: usize,
    /// The pieces already wrapped into `rows` (the last 240), and the width they were wrapped to: another width (a
    /// torn-off window, its grip, putting it back) wraps them all again.
    pieces: Vec<Row>,
    width: f32,
}

impl Tab {
    fn new(label: Label, kinds: HashSet<Kind>) -> Self {
        Self { label, kinds, rows: Vec::new(), fresh: Vec::new(), scroll: 0, pieces: Vec::new(), width: 0.0 }
    }

    /// The MCP tab, for what an agent on the control socket does: not saved, no settings.
    fn is_mcp(&self) -> bool {
        self.kinds.contains(&Kind::Mcp)
    }

    /// Wraps the new pieces to fit `log`; a log holds 240 lines at most (then the newest 120 stay). At the bottom it
    /// follows the new lines; scrolled back, it stays on what it shows.
    fn layout(&mut self, log: LogBox, measure: &dyn Fn(&str) -> f32, name_of: &dyn Fn(&ItemLink) -> String) {
        if self.width != log.wrap_width() {
            self.width = log.wrap_width();
            self.rows.clear();
            self.scroll = 0;
            let fresh = std::mem::take(&mut self.fresh);
            self.fresh = std::mem::take(&mut self.pieces);
            self.fresh.extend(fresh);
        }
        for (piece, color, kind, speaker) in std::mem::take(&mut self.fresh) {
            if self.pieces.len() >= MOST_LINES {
                self.pieces.drain(..MOST_LINES / 2);
            }
            self.pieces.push((piece.clone(), color, kind, speaker.clone()));
            let wrapped =
                if links::has_links(&piece) { wrap_linked(&piece, log.wrap_width(), measure, name_of) } else { wrap(&piece, log.wrap_width(), measure) };
            if self.scroll > 0 {
                self.scroll += wrapped.len();
            }
            for row in wrapped {
                // A full log drops its oldest half.
                if self.rows.len() >= MOST_LINES {
                    self.rows.drain(..MOST_LINES / 2);
                }
                self.rows.push((row, color, kind, speaker.clone()));
            }
        }
        self.scroll = self.scroll.min(self.room(log));
    }

    /// How many rows the log can scroll in `log`: its scrollbar shows only when there are some.
    fn room(&self, log: LogBox) -> usize {
        self.rows.len().saturating_sub(log.rows())
    }

    /// Scrolls by `rows` (negative: back in time).
    fn scroll_by(&mut self, rows: i32, log: LogBox) {
        self.scroll = (self.scroll as i32 - rows).clamp(0, self.room(log) as i32) as usize;
    }

    /// The rows on screen: from the scroll back, filling from the top.
    fn shown_range(&self, log: LogBox) -> (usize, usize) {
        let end = self.rows.len().saturating_sub(self.scroll);
        (end.saturating_sub(log.rows()), end)
    }

    /// The thumb between the scrollbar's arrows: its top on screen and its height. It is the track's length times the
    /// rows shown over all the rows, at least 8, drawn a pixel short, one under the track's top.
    fn thumb(&self, log: LogBox) -> (f32, f32) {
        let track = log.size[1] - 2.0 * ARROW;
        let total = self.rows.len().max(1);
        let shown = log.rows().min(total);
        let length = (track * shown as f32 / total as f32).max(8.0).min(track);
        let room = self.room(log);
        let first = room - self.scroll.min(room);
        let top = if room == 0 { 0.0 } else { (track - length) * first as f32 / room as f32 };
        (log.corner[1] + ARROW + top + 1.0, length - 1.0)
    }

    /// The thumb held since the pointer was at `start` with the log scrolled `scroll`, the pointer now at `y`: the rows
    /// it passed over the track's free length are the rows scrolled.
    fn drag_thumb(&mut self, log: LogBox, (start, scroll): (f32, usize), y: f32) {
        let room = self.room(log);
        let free = log.size[1] - 2.0 * ARROW - (self.thumb(log).1 + 1.0);
        let moved = if free > 0.0 { ((y - start) / free * room as f32).round() as i32 } else { 0 };
        self.scroll = (scroll as i32 - moved).clamp(0, room as i32) as usize;
    }

    /// What `cursor` is on in `log`: the scrollbar's arrows, track or thumb (while it shows), else the log.
    fn log_hit(&self, log: LogBox, cursor: [f32; 2]) -> Option<Hit> {
        if !log.contains(cursor) {
            return None;
        }
        let bar = log.scrollbar();
        if self.room(log) == 0 || cursor[0] < bar[0] {
            return Some(Hit::Log);
        }
        let y = cursor[1] - bar[1];
        let (thumb_top, thumb_height) = self.thumb(log);
        Some(if y < ARROW {
            Hit::ScrollUp
        } else if y >= log.size[1] - ARROW {
            Hit::ScrollDown
        } else if (thumb_top..thumb_top + thumb_height).contains(&cursor[1]) {
            Hit::Thumb
        } else {
            Hit::Track(cursor[1] < thumb_top)
        })
    }

    /// The speaker of the row under `cursor` in `log`, if it has one.
    fn speaker_at(&self, log: LogBox, cursor: [f32; 2]) -> Option<&str> {
        let row = log.row_at(cursor)?;
        let (start, end) = self.shown_range(log);
        (start + row < end).then(|| self.rows[start + row].3.as_deref()).flatten()
    }

    /// The scrollbar's up and down arrows and its thumb, while it shows (for the test driver).
    fn scrollbar_boxes(&self, log: LogBox) -> Option<[[f32; 4]; 3]> {
        let [x, y] = log.scrollbar();
        let (thumb_top, thumb_height) = self.thumb(log);
        (self.room(log) > 0).then_some([[x, y, SCROLLBAR, ARROW], [x, y + log.size[1] - ARROW, SCROLLBAR, ARROW], [x, thumb_top, SCROLLBAR, thumb_height]])
    }

    /// The rows in `log` from the top, links in their colour and underlined (their boxes go to `link_boxes`), then
    /// the scrollbar while there's something to scroll: 10 wide, the arrows at its ends, a black track, the thumb.
    #[allow(clippy::too_many_arguments)]
    fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        log: LogBox,
        name_of: &dyn Fn(&ItemLink) -> String,
        link_boxes: &mut Vec<([f32; 4], Target)>,
    ) {
        let (start, end) = self.shown_range(log);
        for (row, (line, color, ..)) in self.rows[start..end].iter().enumerate() {
            let [mut x, y] = log.line_at(row);
            for (piece, item) in links::pieces(&links::mark(line, name_of)) {
                let width = font.width(&piece);
                let color = item.as_ref().map_or(*color, Target::color);
                layer.texts.push((piece.clone(), [x + 1.0, y + 1.0], [0, 0, 0]));
                layer.texts.push((piece, [x, y], color));
                if let Some(item) = item {
                    let under = y + font.line_height() - 1.0;
                    let line = if item.item().is_some() { &assets.link } else { &assets.navi_link[usize::from(crate::window::glass())] };
                    layer.sprites.push((line, [x, under], [width, 1.0]));
                    link_boxes.push(([x, y, width, font.line_height()], item));
                }
                x += width;
            }
        }
        if crate::window::glass() {
            let [x, y] = log.scrollbar();
            let height = log.size[1];
            let sb_x = x + 6.0;
            let track_y = y + 11.0;
            let track_h = (height - 22.0).max(8.0);
            // Subtle 5×3 top `▲` / bottom `▼` chevrons inside the right edge of the log box.
            for (i, half) in [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)] {
                layer.sprites.push((&glass.arrow, [sb_x + 1.0 - half, y + 4.0 + i], [1.0 + half * 2.0, 1.0]));
                layer.sprites.push((&glass.arrow, [sb_x + 1.0 - half, y + height - 5.0 - i], [1.0 + half * 2.0, 1.0]));
            }
            layer.sprites.push((&glass.scroll_track, [sb_x, track_y], [3.0, track_h]));
            if self.room(log) > 0 {
                let (thumb_top, thumb_height) = self.thumb(log);
                layer.sprites.push((&glass.scroll_thumb, [sb_x, thumb_top.clamp(track_y, track_y + track_h - 10.0)], [3.0, thumb_height.clamp(12.0, track_h)]));
            } else {
                layer.sprites.push((&glass.scroll_thumb, [sb_x, track_y], [3.0, (track_h * 0.78).round().max(12.0)]));
            }
        } else if self.room(log) > 0 {
            let [x, y] = log.scrollbar();
            let height = log.size[1];
            let (thumb_top, thumb_height) = self.thumb(log);
            layer.sprites.push((&assets.track, [x, y + ARROW + 1.0], [ARROW, height - 2.0 * ARROW - 1.0]));
            layer.sprites.push((&assets.thumb, [x, thumb_top], [ARROW, thumb_height]));
            layer.sprites.push((&assets.arrows[0], [x, y], [ARROW; 2]));
            layer.sprites.push((&assets.arrows[1], [x, y + height - ARROW - 1.0], [ARROW; 2]));
        }
    }
}

/// A log on screen: its box's top left and size. Rows are 14 apart from the top, the scrollbar at the box's right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogBox {
    pub corner: [f32; 2],
    pub size: [f32; 2],
}

impl LogBox {
    /// The rows whose 14 px fit under the first one's 3 px.
    fn rows(self) -> usize {
        ((self.size[1] - LINE_TEXT[1]) / LINE).max(0.0) as usize
    }

    fn scrollbar(self) -> [f32; 2] {
        [self.corner[0] + self.size[0] - SCROLLBAR, self.corner[1]]
    }

    /// Lines wrap this wide: the box less the scrollbar's room (576 in the main window).
    fn wrap_width(self) -> f32 {
        self.size[0] - 16.0
    }

    /// Where row `row` puts its text; the black copy goes one down and right.
    fn line_at(self, row: usize) -> [f32; 2] {
        [self.corner[0] + LINE_TEXT[0], self.corner[1] + LINE_TEXT[1] + LINE * row as f32]
    }

    fn contains(self, cursor: [f32; 2]) -> bool {
        contains(self.corner, self.size, cursor)
    }

    /// The row under `cursor`, from the top.
    fn row_at(self, cursor: [f32; 2]) -> Option<usize> {
        self.contains(cursor).then(|| ((cursor[1] - self.corner[1] - LINE_TEXT[1]) / LINE).floor().max(0.0) as usize)
    }
}

/// A broadcast's kind: "ssss" (War of Emperium) lines are WoE Information, shown where that option is on; a speaker's
/// ("micc") lines are general; the rest are broadcasts, in every tab.
pub fn broadcast_kind(kind: &rustnarok_client::net::BroadcastKind) -> Kind {
    match kind {
        rustnarok_client::net::BroadcastKind::Woe => Kind::Woe,
        rustnarok_client::net::BroadcastKind::Speaker(_) => Kind::General,
        rustnarok_client::net::BroadcastKind::Normal => Kind::Broadcast,
    }
}

/// A row of a log: its text, colour, kind and speaker (public, party, guild and clan lines).
pub type Row = (String, [u8; 3], Kind, Option<String>);

/// Who said a line: for public, party, guild and clan lines, what comes before the first " :" if under 24 bytes in the
/// data's code page (a Thai letter is 1, a Hangul letter 2).
pub fn speaker(text: &str, kind: Kind) -> Option<String> {
    if !matches!(kind, Kind::Public | Kind::Party | Kind::Guild | Kind::Clan) {
        return None;
    }
    let name = &text[..text.find(" :")?];
    let bytes: usize = name.chars().map(rustnarok_client::net::text_bytes).sum();
    (!name.is_empty() && bytes < NAME_MOST).then(|| name.to_owned())
}

/// A line cut into pieces of at most 94 bytes as the data's code page counts them (a Thai letter 1, a Hangul letter 2),
/// at a space or a newline where it can, or between Thai letters; a line with links stays whole.
pub fn pieces(text: &str) -> Vec<String> {
    if links::has_links(text) {
        return vec![text.to_owned()];
    }
    let bytes = |text: &str| text.chars().map(rustnarok_client::net::text_bytes).sum::<usize>();
    let mut pieces = Vec::new();
    let mut rest = text;
    while bytes(rest) > PIECE_BYTES {
        // The most whole characters that fit.
        let (mut used, mut cut) = (0, 0);
        for (at, character) in rest.char_indices() {
            used += rustnarok_client::net::text_bytes(character);
            if used > PIECE_BYTES {
                break;
            }
            cut = at + character.len_utf8();
        }
        let thai = rustnarok_client::text::last_break(rest, cut);
        let at = rest[..cut].rfind([' ', '\n']).filter(|&at| at > 0).max(thai).unwrap_or(cut);
        pieces.push(rest[..at].to_owned());
        rest = rest[at..].trim_start_matches([' ', '\n']);
    }
    pieces.push(rest.trim_end_matches('\n').to_owned());
    pieces
}

/// A piece wrapped at `width` as `measure` measures it: at the last space that fits (in Thai, the last letter with
/// its marks), else between characters.
pub fn wrap(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = text;
    while measure(rest) > width {
        // The longest start that fits, at least one character.
        let first = rest.chars().next().map_or(rest.len(), char::len_utf8);
        let fit =
            rest.char_indices().map(|(at, character)| at + character.len_utf8()).take_while(|&end| measure(&rest[..end]) <= width).last().unwrap_or(first);
        // The last space that fits or, in Thai (no spaces between its words), the last letter that does.
        let thai = rustnarok_client::text::last_break(rest, fit).filter(|_| fit < rest.len());
        let at = rest[..fit].rfind(' ').filter(|&at| at > 0).max(thai).unwrap_or(fit);
        lines.push(rest[..at].to_owned());
        rest = rest[at..].trim_start_matches(' ');
    }
    lines.push(rest.to_owned());
    lines
}

/// A piece with links wrapped at `width` like any other (by its words as shown, `name_of` naming an `<ITEML>`): each
/// row keeps its links, a link cut across two rows a link on both. A piece that fits stays as it came.
fn wrap_linked(text: &str, width: f32, measure: &dyn Fn(&str) -> f32, name_of: &dyn Fn(&ItemLink) -> String) -> Vec<String> {
    let (shown, runs) = links::split(&links::mark(text, name_of));
    if measure(&shown) <= width {
        return vec![text.to_owned()];
    }
    let mut start = 0;
    let mut rows = Vec::new();
    for (index, line) in wrap(&shown, width, measure).into_iter().enumerate() {
        // `wrap` drops the spaces at each break.
        if index > 0 {
            start = shown.len() - shown[start..].trim_start_matches(' ').len();
        }
        let end = start + line.len();
        let mut row = String::new();
        let mut at = start;
        for (range, target) in &runs {
            let (from, to) = (range.start.max(start), range.end.min(end));
            if from < to {
                row.push_str(&shown[at..from]);
                row.push_str(&links::marked(&shown[from..to], target));
                at = to;
            }
        }
        row.push_str(&shown[at..end]);
        rows.push(row);
        start = end;
    }
    rows
}

/// The tabs' kinds when nothing is saved: the game's tab 1 shows its first 14 options (categories 0 to 13); its tab 2
/// starts with every option off.
pub fn default_kinds() -> [HashSet<Kind>; 2] {
    [Kind::ALL[..14].iter().copied().collect(), HashSet::new()]
}

/// The first line of a saved tabs file: "v2" holds the game's two tabs' kinds (25 categories; the first version's
/// weren't), "v3" the lock and every tab's name and kinds.
const KINDS_HEADER: &str = "v2";
const TABS_HEADER: &str = "v3";

fn kinds_of(names: &str) -> HashSet<Kind> {
    names.split_whitespace().filter_map(|name| Kind::ALL.into_iter().find(|kind| kind.name() == name)).collect()
}

fn kinds_names(kinds: &HashSet<Kind>) -> String {
    Kind::ALL.into_iter().filter(|kind| kinds.contains(kind)).map(Kind::name).collect::<Vec<_>>().join(" ")
}

/// The tabs and torn-off windows as kept.
#[derive(Debug, PartialEq)]
pub struct Saved {
    pub tabs: Vec<Tab>,
    /// Each torn-off window's tab and place (x, y, width, height).
    pub torn: Vec<(Tab, [f32; 4])>,
    pub locked: bool,
}

/// The tabs as saved: "v3", "locked 0|1", then a line a tab ("tab", its name, its kinds) or torn-off window
/// ("window", its name, its kinds, "x y w h"), the fields between tab characters. A "v2" file is the game's two tabs'
/// kinds, unlocked.
pub fn tabs_from(text: &str) -> Option<Saved> {
    let mut lines = text.lines();
    match lines.next()? {
        KINDS_HEADER => {
            let mut next = || lines.next().map(kinds_of);
            let tabs = TAB_MESSAGES.map(|id| next().map(|kinds| Tab::new(Label::Message(id), kinds)));
            Some(Saved { tabs: tabs.into_iter().collect::<Option<_>>()?, torn: Vec::new(), locked: false })
        }
        TABS_HEADER => {
            let locked = lines.next()?.strip_prefix("locked ")? == "1";
            let mut saved = Saved { tabs: Vec::new(), torn: Vec::new(), locked };
            for line in lines {
                let fields: Vec<&str> = line.split('\t').collect();
                let tab = |fields: &[&str]| Tab::new(Label::from_saved(fields[1]), kinds_of(fields.get(2).copied().unwrap_or("")));
                match fields[..] {
                    ["tab", _, ..] => saved.tabs.push(tab(&fields)),
                    ["window", _, _, rect] => {
                        let rect: Vec<f32> = rect.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                        if let [x, y, w, h] = rect[..] {
                            saved.torn.push((tab(&fields), [x, y, w, h]));
                        }
                    }
                    _ => {}
                }
            }
            (!saved.tabs.is_empty()).then_some(saved)
        }
        _ => None,
    }
}

/// The tabs and torn-off windows as `tabs_from` reads them; the MCP tab isn't kept.
pub fn tabs_text(tabs: &[Tab], torn: &[Torn], locked: bool) -> String {
    let tabs = tabs.iter().filter(|tab| !tab.is_mcp()).map(|tab| format!("tab\t{}\t{}", tab.label.saved(), kinds_names(&tab.kinds)));
    let windows = torn.iter().filter(|window| !window.tab.is_mcp()).map(|window| {
        let [x, y, w, h] = window.rect().map(|number| number as i32);
        format!("window\t{}\t{}\t{x} {y} {w} {h}", window.tab.label.saved(), kinds_names(&window.tab.kinds))
    });
    [TABS_HEADER.to_owned(), format!("locked {}", u8::from(locked))].into_iter().chain(tabs).chain(windows).collect::<Vec<_>>().join("\n")
}

/// The game's two tabs, with their kinds when nothing is saved.
pub(crate) fn default_tabs() -> Vec<Tab> {
    TAB_MESSAGES.into_iter().zip(default_kinds()).map(|(id, kinds)| Tab::new(Label::Message(id), kinds)).collect()
}

fn settings_path() -> Option<PathBuf> {
    crate::settings_path("chattabs")
}

/// Where the line typed goes when no key says otherwise: the send-to list of the button at the input bar's right.
// ponytail: the game's list also has Ally; rathena has no ally chat, so it isn't offered.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SendTo {
    #[default]
    Public,
    Party,
    Guild,
    Clan,
}

impl SendTo {
    pub const ALL: [SendTo; 4] = [SendTo::Public, SendTo::Party, SendTo::Guild, SendTo::Clan];

    /// "Send to All", "Send to Party", "Send to Guild", "Send to Clan".
    fn message(self) -> usize {
        match self {
            SendTo::Public => 85,
            SendTo::Party => 86,
            SendTo::Guild => 437,
            SendTo::Clan => 2361,
        }
    }

    /// The message box's text colour while it's picked; Clan keeps the one before.
    fn ink(self) -> Option<[u8; 3]> {
        match self {
            SendTo::Public => Some([0, 0, 0]),
            SendTo::Party => Some([128, 0, 128]),
            SendTo::Guild => Some([0, 128, 128]),
            SendTo::Clan => None,
        }
    }
}

/// Where a typed line goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Route {
    Public,
    Party,
    Guild,
    Clan,
}

/// Where `text` goes and what of it is sent, from the send-to group, a `%` (party) or `$` (guild) in front (taken
/// off), Ctrl (party) or Alt (guild) held, and whether the player is in a party, a guild and a clan. In the Party or
/// Guild group, its own mark sends to everyone instead. A lone `%` or `$` sends nothing.
pub fn route(group: SendTo, text: &str, party_key: bool, guild_key: bool, member: [bool; 3]) -> Option<(Route, &str)> {
    if text == "%" || text == "$" {
        return None;
    }
    let [in_party, in_guild, in_clan] = member;
    let (party, guild, body) = match text.as_bytes().first() {
        Some(b'%') => (true, guild_key, &text[1..]),
        Some(b'$') => (party_key, true, &text[1..]),
        _ => (party_key, guild_key, text),
    };
    let all = if party && in_party {
        Route::Party
    } else if guild {
        Route::Guild
    } else {
        Route::Public
    };
    let to = match group {
        SendTo::Public => all,
        SendTo::Party if party => Route::Public,
        SendTo::Guild if guild => Route::Public,
        SendTo::Party | SendTo::Guild if party || guild => all,
        SendTo::Clan if party || guild => all,
        SendTo::Party if in_party => Route::Party,
        SendTo::Guild if in_guild => Route::Guild,
        SendTo::Clan if in_clan => Route::Clan,
        _ => Route::Public,
    };
    Some((to, body))
}

/// Who a unit in a hit is to the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    Me,
    Party,
    Other,
}

/// The battle message of a hit (categories 16 and 17), if the player or a party member is in it: damage we take
/// (" [name] inflicts 'N' damage points on you."), damage we deal ("[name] receives 'N' damage points."), and a member
/// attacked or attacking.
// ponytail: the client picks the pair by the map's type (a table it reads); here both pairs show on every map.
pub fn battle_line(messages: &[String], source: (Role, &str), target: (Role, &str), amount: i32) -> Option<(String, [u8; 3], Kind)> {
    if amount <= 0 {
        return None;
    }
    let template = |id: usize| messages.get(id).map_or("", String::as_str);
    Some(match (source.0, target.0) {
        (_, Role::Me) => (crate::messages::fill(template(crate::BATTLE_ON_YOU), &[&source.1, &amount]), BATTLE_OWN, Kind::Battle),
        (Role::Me, _) => (crate::messages::fill(template(crate::BATTLE_RECEIVES), &[&target.1, &amount]), BATTLE_OWN, Kind::Battle),
        (_, Role::Party) => (crate::messages::fill(template(crate::BATTLE_ATTACKED_BY), &[&target.1, &source.1, &amount]), PARTY, Kind::PartyBattle),
        (Role::Party, _) => (crate::messages::fill(template(crate::BATTLE_ATTACKS), &[&source.1, &target.1, &amount]), PARTY, Kind::PartyBattle),
        _ => return None,
    })
}

/// How much of `text` fits in `most` bytes as sent (in the connection's code page), whole characters.
pub fn capped(text: &str, most: usize) -> &str {
    let mut used = 0;
    for (at, character) in text.char_indices() {
        let mut buffer = [0; 4];
        used += rustnarok_client::net::codepage().encode(character.encode_utf8(&mut buffer)).0.len();
        if used > most {
            return &text[..at];
        }
    }
    text
}

pub struct Assets {
    input: Texture,
    list: Texture,
    base: Texture,
    /// Remove tab, add tab, tear-off and tab settings: each normal and pressed.
    remove_tab: [Texture; 2],
    add_tab: [Texture; 2],
    tear: [Texture; 2],
    tab_settings: [Texture; 2],
    /// A torn-off window's "put back" button and its resize grip.
    attach: [Texture; 2],
    pub grip: Texture,
    /// The lock at the strip's right: locked and not.
    lock: [Texture; 2],
    pub dark: Texture,
    tab_dark: Texture,
    darker: Texture,
    white: Texture,
    tab_border: Texture,
    frame_line: Texture,
    /// Item and navigation links' underlines.
    link: Texture,
    /// The classic look's, the Glass look's.
    navi_link: [Texture; 2],
    /// The scrollbar: its arrows (up, down), black track and thumb; the whisper list's picked row.
    arrows: [Texture; 2],
    track: Texture,
    thumb: Texture,
    picked: Texture,
    /// The selection behind typed text.
    selection: Texture,
    /// Battle mode's icon: the line open, closed.
    mode_icon: [Texture; 2],
    /// The tab settings window's rows, on and off, and its "all on" box, off and on; the box around its picked row.
    shown_kind: [Texture; 2],
    row_box: Texture,
    /// The tab settings window's side strips (left, right) and the line left of its rows.
    settings_sides: [Texture; 2],
    settings_line: Texture,
    pub all_box: [Texture; 2],
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let basic = format!("{UI}basic_interface\\");
        let image = |name: &str| gpu.load_texture(grf, &format!("{basic}{name}.bmp"), false);
        let chip = crate::render::load_image(grf, &format!("{UI}colorchip.bmp")).ok();
        Self {
            input: image("dialog_bg"),
            list: image("dialog_btn0"),
            base: image("sys_base_off"),
            // ponytail: _a is the normal look and _b the pressed one.
            remove_tab: [image("wnd_mini_a"), image("wnd_mini_b")],
            add_tab: [image("battle_option_a"), image("battle_option_b")],
            tear: [image("stickoff_a"), image("stickoff_b")],
            tab_settings: [image("battle_option2_a"), image("battle_option2_b")],
            attach: [image("stickon_a"), image("stickon_b")],
            grip: gpu.load_texture(grf, &format!("{UI}btn_resize.bmp"), false),
            lock: [image("lock_dragwnd"), image("unlock_dragwnd")],
            dark: gpu.solid(DARK),
            tab_dark: gpu.solid(TAB_DARK),
            darker: gpu.solid(DARKER),
            white: gpu.solid([255; 4]),
            tab_border: gpu.solid(TAB_BORDER),
            frame_line: gpu.solid(FRAME_LINE),
            link: gpu.solid([crate::links::COLOR[0], crate::links::COLOR[1], crate::links::COLOR[2], 0xFF]),
            navi_link: [crate::links::NAVI_COLOR, crate::links::GLASS_NAVI_COLOR].map(|[r, g, b]| gpu.solid([r, g, b, 0xFF])),
            arrows: [image("dialscr_up"), image("dialscr_down")],
            track: gpu.solid([0, 0, 0, 0xFF]),
            thumb: gpu.solid([165, 170, 175, 0xFF]),
            picked: gpu.solid([0x73, 0x9C, 0xEF, 0xFF]),
            // ponytail: the selection's colour is a choice.
            selection: gpu.solid([0xA8, 0xC8, 0xF0, 0xFF]),
            mode_icon: [image("chatmode_on"), image("chatmode_off")],
            shown_kind: [image("grp_online"), image("grp_offline")],
            row_box: gpu.solid(chip_color(chip.as_ref(), [6, 2], ROW_BOX_COLOR)),
            settings_sides: ["itemwin_left", "itemwin_right"].map(image),
            settings_line: gpu.solid(chip_color(chip.as_ref(), [14, 6], SETTINGS_LINE_COLOR)),
            all_box: ["checkbox_0", "checkbox_1"].map(|name| gpu.load_texture(grf, &format!("{UI}{name}.bmp"), false)),
        }
    }
}

/// What the input bar held while a macro line was sent through it (`Chat::macro_line`).
pub struct Held {
    input: String,
    whisper: String,
    carets: [Caret; 2],
    history: History,
}

/// A rename under way: of a tab of the strip or of a torn-off window, what's typed and its caret.
struct Rename {
    target: Renamed,
    text: String,
    caret: Caret,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Renamed {
    Tab(usize),
    Torn(usize),
}

/// The most a tab's name takes, in bytes; "Not very long to change the name of the specified tab." when it's too wide,
/// and "Failed to add because you have reached the limit." when a torn-off window's tab can't go back.
const NAME_LONGEST: usize = 255;
pub const NAME_TOO_LONG: usize = 1577;
pub const CANNOT_PUT_BACK: usize = 1776;
/// Torn-off windows' names count their double clicks from here (the tabs' from 0).
const TORN_CLICKS: u16 = 100;

/// What a click asks the game to show: a red chat line, or a notice box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    Line(usize),
    Notice(usize),
}

/// What a click on the chat window lands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Tab(usize),
    /// Remove the tab shown (when there's another).
    RemoveTab,
    /// Add a tab, "NewTab_<n>", showing nothing until its settings say.
    AddTab,
    /// Tear the tab off the bottom of the screen (back to the corner, here).
    Stick,
    /// Tab settings.
    Options,
    Lock,
    /// The bare window outside the top row (the margins beside the log, the input bar's gaps between its boxes, all
    /// of the bar while battle mode's line is closed): it focuses the message box and drags the window, unlocked.
    Strip,
    /// A torn-off window's button that puts its tab back, and the tab at its top left with its name.
    Attach,
    Title,
    /// The rest of the top row: nothing.
    TopRow,
    /// The strip along the top edge that resizes the window.
    Resize,
    /// Battle mode's icon: opens or closes the line.
    ModeIcon,
    /// The log's scrollbar: its arrows, and the track above or below the thumb.
    ScrollUp,
    ScrollDown,
    Track(bool),
    /// The thumb: it drags the log.
    Thumb,
    List,
    SendTo,
    Size,
    Name,
    Message,
    Log,
}

/// One button of the top row: where it sits, how big it is, and the driver's name for it.
struct RowButton {
    hit: Hit,
    x: f32,
    size: [f32; 2],
    name: &'static str,
}

const fn row_button(hit: Hit, x: f32, width: f32, height: f32, name: &'static str) -> RowButton {
    RowButton { hit, x, size: [width, height], name }
}

/// The driver's names for the tabs, left to right (ten and the MCP tab at most).
const TAB_NAMES: [&str; MOST_TABS + 1] =
    ["chat_tab_0", "chat_tab_1", "chat_tab_2", "chat_tab_3", "chat_tab_4", "chat_tab_5", "chat_tab_6", "chat_tab_7", "chat_tab_8", "chat_tab_9", "chat_tab_10"];

/// Unlocked, right to left from the lock: remove, add, tear-off, settings, the chat-mode icon.
const OPEN_ROW: [RowButton; 5] = [
    row_button(Hit::RemoveTab, 570.0, 8.0, 8.0, "chat_remove_tab"),
    row_button(Hit::AddTab, 560.0, 8.0, 8.0, "chat_add_tab"),
    row_button(Hit::Stick, 544.0, 14.0, 9.0, "chat_stick"),
    row_button(Hit::Options, 533.0, 9.0, 9.0, "chat_options"),
    row_button(Hit::ModeIcon, 517.0, 14.0, 9.0, "chat_mode"),
];
/// Locked: only tab settings, then the icon.
const LOCKED_ROW: [RowButton; 2] = [row_button(Hit::Options, 569.0, 9.0, 9.0, "chat_options"), row_button(Hit::ModeIcon, 553.0, 14.0, 9.0, "chat_mode")];

fn top_row(locked: bool) -> &'static [RowButton] {
    if locked { &LOCKED_ROW } else { &OPEN_ROW }
}

pub struct Chat {
    /// Every line so far with its color and kind.
    pub lines: Vec<(String, [u8; 3], Kind)>,
    /// What's being typed, and the syllable the input method is still composing.
    pub input: String,
    pub preedit: String,
    /// The whisper name box, and whether typing goes there.
    pub whisper: String,
    pub naming: bool,
    /// The carets of the message box and the name box, and the lines sent for Up / Down.
    carets: [Caret; 2],
    history: History,
    /// The whisper-name list, in the order names came, and whether it is dropped down.
    pub recent: Vec<String>,
    list_open: bool,
    /// The list's first row shown (kept within it when drawn).
    list_top: usize,
    /// The send-to list, while dropped down; the message box's text colour (the group picked shows in it).
    groups_open: bool,
    ink: [u8; 3],
    /// The size step, 0 to 15.
    size: usize,
    pub tabs: Vec<Tab>,
    /// The tab shown.
    pub tab: usize,
    /// Each tab's width, from its label as last measured.
    tab_widths: Vec<f32>,
    /// Where the window's bottom left corner is, once moved (else the screen's bottom left).
    corner: Option<[f32; 2]>,
    /// The pointer's offset from the corner while the window is held (it moves only unlocked), and when it was
    /// grabbed or let go (and how faded it was then): it's half see-through while held.
    drag: Option<[f32; 2]>,
    held: Option<std::time::Instant>,
    let_go: Option<(std::time::Instant, f32)>,
    /// While the top edge is dragged: the pointer's height and the window's when it started.
    resize: Option<(f32, f32)>,
    /// The tabs torn off into windows of their own, drawn in this order (the last on top).
    pub torn: Vec<Torn>,
    /// A press on a tab: where, and which; dragged 5 px up or left it tears the tab off.
    tab_press: Option<([f32; 2], usize)>,
    /// Clicks on the tabs and on torn-off windows' names, for double clicks (a rename).
    tab_clicks: crate::window::Clicks,
    /// A tab being renamed, and each tab's label as last drawn (a rename starts from it).
    rename: Option<Rename>,
    labels: Vec<String>,
    /// While the scrollbar's thumb is dragged: the pointer's height and the scroll when it started.
    thumb_drag: Option<(f32, usize)>,
    /// Clicks on the log's rows, for double clicks.
    clicks: crate::window::Clicks,
    /// The lock: no dragging.
    pub locked: bool,
    pub send_to: SendTo,
    /// The tab settings window, while open.
    pub settings: Option<Settings>,
    /// Alt+F10 hides the window. Typing still goes to the line.
    pub hidden: bool,
    /// Battle mode's icon, while battle mode is on: whether the line is open.
    pub mode_icon: Option<bool>,
    /// What a drop said (a torn-off window too wide to go back), for the game to print.
    pub dropped: Option<Said>,
    /// Esc closed the line with text in it: the next key no shortcut takes empties the box.
    stale: bool,
    /// Whether the chat is the window keys go to (PageUp / PageDown page its log): after the line opens or a click on
    /// it, until the battle line closes or another window is clicked.
    pub keyed: bool,
    /// What was last kept of the window's place.
    saved: String,
}

impl Default for Chat {
    fn default() -> Self {
        let saved = settings_path().and_then(|path| std::fs::read_to_string(path).ok()).and_then(|text| tabs_from(&text));
        let saved = saved.unwrap_or_else(|| Saved { tabs: default_tabs(), torn: Vec::new(), locked: false });
        let mut chat = Self::with_tabs(saved.tabs);
        chat.locked = saved.locked;
        chat.torn = saved
            .torn
            .into_iter()
            .enumerate()
            .map(|(nth, (tab, [x, y, w, h]))| {
                let [x, y] = Torn::restored_at([x, y], w, screen());
                Torn::new(tab, nth, Some([x, y, w, h]))
            })
            .collect();
        let kept = crate::settings_path("chat_window").filter(|_| crate::keeps_windows()).and_then(|path| std::fs::read_to_string(path).ok());
        if let Some((corner, size, hidden)) = kept.as_deref().and_then(|text| Self::from_saved(text, screen())) {
            (chat.corner, chat.size, chat.hidden) = (corner, size, hidden);
        }
        chat.saved = chat.saved_text();
        if crate::mcp::shared() {
            chat.add_mcp_tab();
        }
        chat
    }
}

impl Chat {
    /// Whether the MCP tab is the one shown: what is typed then goes to the agent.
    pub fn on_mcp_tab(&self) -> bool {
        self.tabs[self.tab].is_mcp()
    }

    /// A tab after the others for what an agent on the control socket does (`Kind::Mcp` lines).
    pub fn add_mcp_tab(&mut self) {
        if !self.tabs.iter().any(Tab::is_mcp) {
            self.tabs.push(Tab::new(Label::Text("MCP".into()), HashSet::from([Kind::Mcp])));
        }
    }

    pub fn with_tabs(tabs: Vec<Tab>) -> Self {
        Self {
            lines: Vec::new(),
            input: String::new(),
            preedit: String::new(),
            whisper: String::new(),
            naming: false,
            carets: [Caret::default(); 2],
            history: History::default(),
            recent: Vec::new(),
            list_open: false,
            list_top: 0,
            groups_open: false,
            ink: [0, 0, 0],
            size: DEFAULT_STEP,
            tabs,
            tab: 0,
            tab_widths: Vec::new(),
            corner: None,
            drag: None,
            held: None,
            let_go: None,
            resize: None,
            thumb_drag: None,
            torn: Vec::new(),
            tab_press: None,
            tab_clicks: crate::window::Clicks::default(),
            rename: None,
            labels: Vec::new(),
            clicks: crate::window::Clicks::default(),
            locked: false,
            send_to: SendTo::default(),
            settings: None,
            hidden: false,
            mode_icon: None,
            stale: false,
            keyed: true,
            dropped: None,
            saved: String::new(),
        }
    }

    /// The window as kept between logins (the game's M_CHATWNDX/Y, HEIGHT, STATUS, SHOW): its bottom left corner once
    /// moved ("-" where it never was), its F10 step and whether Alt+F10 hid it.
    pub fn saved_text(&self) -> String {
        let place = self.corner.map_or_else(|| "- -".to_owned(), |[x, y]| format!("{} {}", x as i32, y as i32));
        format!("{place} {} {}", self.size, u8::from(self.hidden))
    }

    /// A kept window: its corner (None, the screen's bottom left, when it never moved or wouldn't be wholly on
    /// `screen` at that step), its size step and whether it was hidden.
    pub fn from_saved(text: &str, screen: [f32; 2]) -> Option<(Option<[f32; 2]>, usize, bool)> {
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [x, y, size, hidden] = fields[..] else { return None };
        let size: usize = size.parse().ok().filter(|&size| size <= MOST_STEP)?;
        let corner = match (x.parse::<f32>(), y.parse::<f32>()) {
            (Ok(x), Ok(y)) => Some([x, y]).filter(|&[x, y]| x >= 0.0 && x + WIDTH <= screen[0] && y - height(size) >= 0.0 && y <= screen[1]),
            _ => None,
        };
        Some((corner, size, hidden == "1"))
    }

    /// Keeps the window's place, size and hiding when they changed.
    pub fn save_if_changed(&mut self) {
        let text = self.saved_text();
        if text != self.saved
            && crate::keeps_windows()
            && let Some(path) = crate::settings_path("chat_window")
        {
            let _ = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, &text));
            self.saved = text;
        }
    }

    fn step(&self) -> usize {
        self.size
    }

    pub fn height(&self) -> f32 {
        height(self.step())
    }

    /// The window's bottom left corner (never below the screen's bottom edge).
    fn corner(&self) -> [f32; 2] {
        let s = screen();
        match self.corner {
            Some([x, bottom]) => [x, bottom.min(s[1])],
            None => [0.0, s[1]],
        }
    }

    /// Where the window's bottom left corner was moved to (None: the screen's bottom left).
    pub fn corner_moved(&self) -> Option<[f32; 2]> {
        self.corner
    }

    /// The screen turned from `old` to `new` (OS window resize or UI scale change): a moved chat window keeps its gap
    /// to the screen edge it was nearer (bottom-anchored when sitting near the bottom), and torn-off tabs stay on-screen.
    pub fn refit(&mut self, old: [f32; 2], new: [f32; 2]) {
        if let Some([x, bottom]) = self.corner {
            let height = self.height();
            let near_bottom = bottom >= old[1] - 24.0 || (bottom - height * 0.5) > old[1] * 0.5;
            let raw_bottom = if near_bottom { bottom + new[1] - old[1] } else { bottom };
            let new_bottom = raw_bottom.clamp(height.min(new[1]), new[1]);
            let near_right = x + WIDTH * 0.5 > old[0] * 0.5;
            let raw_x = if near_right { x + new[0] - old[0] } else { x };
            let new_x = raw_x.clamp(0.0, (new[0] - WIDTH).max(0.0));
            if new_x <= 0.5 && (new[1] - new_bottom).abs() <= 0.5 {
                self.corner = None;
            } else {
                self.corner = Some([new_x, new_bottom]);
            }
        }
        for window in &mut self.torn {
            let pos = crate::window::refitted(window.position, window.size[0], old, new);
            window.position = [pos[0], pos[1].min((new[1] - window.size[1]).max(0.0))];
        }
    }

    /// Tab `tab`'s width: its label's and 10 (measured in `layout`), or compact inline capsule width under Glass.
    fn tab_width(&self, tab: usize) -> f32 {
        let base = self.tab_widths.get(tab).copied().unwrap_or(UNMEASURED_TAB);
        if crate::window::glass() {
            let max_total = 210.0;
            let raw = (base + 10.0).clamp(54.0, 100.0);
            let max_each = ((max_total - self.tabs.len().saturating_sub(1) as f32 * GLASS_TAB_GAP) / self.tabs.len().max(1) as f32).max(40.0);
            return raw.min(max_each).round();
        }
        base
    }

    /// X coordinate where the inline Glass tab pills start inside the bottom bar (just left of the right-hand controls).
    fn glass_tabs_start(&self) -> f32 {
        let right_edge = if self.locked { glass_bar_icons(self.height())[0].1[0] - 8.0 } else { glass_bar_icons(self.height())[0].1[0] - 26.0 };
        let total: f32 = (0..self.tabs.len()).map(|i| self.tab_width(i)).sum::<f32>() + self.tabs.len().saturating_sub(1) as f32 * GLASS_TAB_GAP;
        (right_edge - total).max(168.0)
    }

    /// Subtle `+` button rect right after the last inline tab pill under Glass (when unlocked).
    fn glass_add_tab_rect(&self) -> Option<[f32; 4]> {
        if self.locked {
            return None;
        }
        let x = glass_bar_icons(self.height())[0].1[0] - 22.0;
        let y = self.height() - GLASS_FOOT_H + 4.0;
        Some([x, y, 16.0, GLASS_TAB_H])
    }

    /// Tab `tab`'s top left corner, window-local: side by side at the top in classic, or inline inside the bottom bar under Glass.
    fn tab_corner(&self, tab: usize) -> [f32; 2] {
        if crate::window::glass() {
            let x = self.glass_tabs_start() + (0..tab).map(|i| self.tab_width(i) + GLASS_TAB_GAP).sum::<f32>();
            return [x, self.height() - GLASS_FOOT_H + 4.0];
        }
        [STRIP_X + (0..tab).map(|tab| self.tab_width(tab)).sum::<f32>(), 0.0]
    }

    /// The tabs' average width: their backgrounds are drawn this far apart.
    fn average_tab(&self) -> f32 {
        (0..self.tabs.len()).map(|tab| self.tab_width(tab)).sum::<f32>() / self.tabs.len() as f32
    }

    /// How see-through to draw the window now: half while it's held.
    pub fn faded(&self) -> f32 {
        crate::window::hold_fade(self.held, self.let_go, crate::control::now())
    }

    /// A window-local point on screen.
    fn at(&self, local: [f32; 2]) -> [f32; 2] {
        let [left, bottom] = self.corner();
        [left + local[0], bottom - self.height() + local[1]]
    }

    pub fn contains(&self, cursor: [f32; 2]) -> bool {
        !self.hidden && contains(self.at([0.0, 0.0]), [WIDTH, self.height()], cursor)
    }

    /// Where the window is (x, y, width, height) while it shows and isn't held: what /window docks others to.
    pub fn dock_rect(&self) -> Option<[f32; 4]> {
        let [x, y] = self.at([0.0, 0.0]);
        (!self.hidden && self.drag.is_none()).then_some([x, y, WIDTH, self.height()])
    }

    /// Alt+F10: the log and the input bar leave the screen, or come back.
    pub fn toggle_hidden(&mut self) {
        self.hidden = !self.hidden;
    }

    /// F10: the next size, the same cycle as the size button; the bottom edge stays.
    pub fn cycle_size(&mut self) {
        self.set_step(next_step(self.size));
    }

    fn set_step(&mut self, step: usize) {
        self.size = step;
        self.tabs.iter_mut().for_each(|tab| tab.scroll = 0);
        self.keep_on_screen();
    }

    /// Whether a press here is the window's alone: its tabs, the strips around the log and the input bar. The log
    /// box's lines let presses through to the world (the wheel still scrolls them).
    pub fn blocks(&self, cursor: [f32; 2]) -> bool {
        match self.torn_at(cursor) {
            Some(index) => self.torn[index].hit(cursor, self.locked) != Some(Hit::Log),
            None => self.contains(cursor) && self.hit(cursor) != Some(Hit::Log),
        }
    }

    /// Whether the pointer is on the top edge's resize strip or a torn-off window's grip, or one is held: the
    /// pointer then shows the hand.
    pub fn on_grip(&self, cursor: [f32; 2]) -> bool {
        if self.resize.is_some() || self.torn.iter().any(Torn::resizing) {
            return true;
        }
        match self.torn_at(cursor) {
            Some(index) => self.torn[index].hit(cursor, self.locked) == Some(Hit::Resize),
            None => self.hit(cursor) == Some(Hit::Resize),
        }
    }

    /// Torn-off window `index` goes over the others (last in the list); what points at the windows by place follows.
    /// Its new place.
    fn raise_torn(&mut self, index: usize) -> usize {
        let last = self.torn.len() - 1;
        if index == last {
            return index;
        }
        let window = self.torn.remove(index);
        self.torn.push(window);
        let moved = |old: usize| {
            if old == index {
                last
            } else if old > index {
                old - 1
            } else {
                old
            }
        };
        let base = self.tabs.len();
        if let Some(settings) = &mut self.settings
            && settings.tab >= base
        {
            settings.tab = base + moved(settings.tab - base);
        }
        if let Some(Rename { target: Renamed::Torn(at), .. }) = &mut self.rename {
            *at = moved(*at);
        }
        last
    }

    /// The topmost torn-off window under `cursor`.
    fn torn_at(&self, cursor: [f32; 2]) -> Option<usize> {
        self.torn.iter().rposition(|window| window.contains(cursor))
    }

    /// The wheel over the chat window or a torn-off one scrolls its log by `rows`; whether it was over one.
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32) -> bool {
        // Over the dropped whisper list: a row a notch.
        if self.list_row(cursor).is_some() {
            self.list_top = self.shown_top().saturating_add_signed(rows.signum() as isize).min(self.list_len().saturating_sub(LIST_ROWS));
            return true;
        }
        if let Some(index) = self.torn_at(cursor) {
            let window = &mut self.torn[index];
            let log = window.log_box();
            window.tab.scroll_by(rows, log);
        } else if self.contains(cursor) {
            self.scroll_by(rows);
        } else {
            return false;
        }
        true
    }

    /// What `cursor` is on. The bare window grabs only outside y 1 to 20 (at step 0, where the window is the input
    /// bar alone, that leaves its top and bottom few pixels).
    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let hit = self.hit_anywhere(cursor)?;
        let local_y = cursor[1] - self.at([0.0, 0.0])[1];
        Some(if hit == Hit::Strip && (1.0..=TOP_ROW).contains(&local_y) { Hit::TopRow } else { hit })
    }

    fn hit_anywhere(&self, cursor: [f32; 2]) -> Option<Hit> {
        if !self.contains(cursor) {
            return None;
        }
        let top = self.at([0.0, 0.0]);
        let local = [cursor[0] - top[0], cursor[1] - top[1]];
        let on = |corner: [f32; 2], size: [f32; 2]| contains(corner, size, local);
        if crate::window::glass() {
            let h = self.height();
            let bar_top = h - GLASS_FOOT_H;
            if local[1] >= bar_top {
                for (hit, rect, _) in glass_bar_icons(h) {
                    if on([rect[0], rect[1]], [rect[2], rect[3]]) {
                        return Some(hit);
                    }
                }
                if let Some(rect) = self.glass_add_tab_rect()
                    && on([rect[0], rect[1]], [rect[2], rect[3]])
                {
                    return Some(Hit::AddTab);
                }
                if let Some(tab) = (0..self.tabs.len()).find(|&tab| on(self.tab_corner(tab), [self.tab_width(tab), GLASS_TAB_H])) {
                    return Some(Hit::Tab(tab));
                }
                let chan_rect = [12.0, bar_top + 4.0, GLASS_CHAN_W, 18.0];
                if on([chan_rect[0], chan_rect[1]], [chan_rect[2], chan_rect[3]]) {
                    return Some(Hit::SendTo);
                }
                let line_open = self.mode_icon != Some(false);
                let whisper_shown = line_open && (self.naming || !self.whisper.is_empty());
                if whisper_shown && on([72.0, bar_top + 4.0], [78.0, 18.0]) {
                    return Some(Hit::Name);
                }
                let msg_x = if whisper_shown { 154.0 } else { 72.0 };
                let msg_end = (self.glass_tabs_start() - 6.0).max(msg_x + 20.0);
                if on([msg_x, bar_top + 4.0], [msg_end - msg_x, 18.0]) {
                    return Some(if line_open { Hit::Message } else { Hit::ModeIcon });
                }
                return Some(Hit::Strip);
            }
            if self.step() > 0 && on([12.0, 0.0], [WIDTH - 24.0, 10.0]) {
                return Some(Hit::Resize);
            }
            if let Some(hit) = self.tabs[self.tab].log_hit(self.log_box(), cursor) {
                return Some(hit);
            }
            // Frameless log area passes clicks through to the world for PvP/WoE.
            return Some(Hit::Log);
        }
        let bar = self.height() - INPUT_HEIGHT;
        let in_bar = |offset: [f32; 2], size: [f32; 2]| on([offset[0], bar + offset[1]], size);
        if local[1] >= bar {
            // Battle mode's closed line takes the bar's boxes and buttons away: all of it is the bare window then.
            let line_open = self.mode_icon != Some(false);
            return Some(if !line_open {
                Hit::Strip
            } else if in_bar(SIZE_BUTTON, BUTTON_SIZE) {
                Hit::Size
            } else if in_bar(SEND_TO_BUTTON, BUTTON_SIZE) {
                Hit::SendTo
            } else if in_bar(LIST_BUTTON, LIST_BUTTON_SIZE) {
                Hit::List
            } else if in_bar(NAME_BOX.0, NAME_BOX.1) {
                Hit::Name
            } else if in_bar(MESSAGE_BOX.0, MESSAGE_BOX.1) {
                Hit::Message
            } else {
                Hit::Strip
            });
        }
        if self.step() > 0 && on(RESIZE.0, RESIZE.1) {
            return Some(Hit::Resize);
        }
        if let Some(hit) = self.tabs[self.tab].log_hit(self.log_box(), cursor) {
            return Some(hit);
        }
        if local[1] < TAB_HEIGHT {
            if let Some(tab) = (0..self.tabs.len()).find(|&tab| on(self.tab_corner(tab), [self.tab_width(tab), TAB_HEIGHT])) {
                return Some(Hit::Tab(tab));
            }
            let on_row = (1.0..=13.0).contains(&local[1]);
            if on_row && local[0] > LOCK_AT[0] && local[0] < LOCK_AT[0] + LOCK_HIT[0] {
                return Some(Hit::Lock);
            }
            for button in top_row(self.locked) {
                let hit = if button.hit == Hit::ModeIcon {
                    self.mode_icon.is_some() && on_row && (button.x..button.x + button.size[0]).contains(&local[0])
                } else {
                    on([button.x, 4.0], button.size)
                };
                if hit {
                    return Some(button.hit);
                }
            }
            return Some(Hit::TopRow);
        }
        Some(if local[1] <= TOP_ROW { Hit::TopRow } else { Hit::Strip })
    }

    /// The tabs and buttons on screen (for the test driver).
    pub fn button_boxes(&self) -> Vec<(&'static str, [f32; 4])> {
        if self.hidden {
            return Vec::new();
        }
        let area = |local: [f32; 2], size: [f32; 2]| {
            let [x, y] = self.at(local);
            [x, y, size[0], size[1]]
        };
        if crate::window::glass() {
            let h = self.height();
            let bar_top = h - GLASS_FOOT_H;
            let mut boxes = vec![("chat_send_to", area([12.0, bar_top + 4.0], [GLASS_CHAN_W, 18.0]))];
            boxes.extend(
                (0..self.tabs.len()).map(|tab| (TAB_NAMES[tab.min(TAB_NAMES.len() - 1)], area(self.tab_corner(tab), [self.tab_width(tab), GLASS_TAB_H]))),
            );
            if let Some(rect) = self.glass_add_tab_rect() {
                boxes.push(("chat_add_tab", area([rect[0], rect[1]], [rect[2], rect[3]])));
            }
            for (_, rect, name) in glass_bar_icons(h) {
                boxes.push((name, area([rect[0], rect[1]], [rect[2], rect[3]])));
            }
            if self.step() > 0 {
                boxes.push(("chat_resize", area([250.0, 0.0], [100.0, 10.0])));
                if let Some([up, down, thumb]) = self.tabs[self.tab].scrollbar_boxes(self.log_box()) {
                    boxes.extend([("chat_scroll_up", up), ("chat_scroll_down", down), ("chat_thumb", thumb)]);
                }
            }
            boxes.push(("chat_grip", area([4.0, bar_top], [8.0, GLASS_BAR_H])));
            return boxes;
        }
        let bar = self.height() - INPUT_HEIGHT;
        let mut boxes = vec![
            ("chat_send_to", area([SEND_TO_BUTTON[0], bar + SEND_TO_BUTTON[1]], BUTTON_SIZE)),
            ("chat_size", area([SIZE_BUTTON[0], bar + SIZE_BUTTON[1]], BUTTON_SIZE)),
        ];
        if self.step() > 0 {
            boxes.extend(
                (0..self.tabs.len()).map(|tab| (TAB_NAMES[tab.min(TAB_NAMES.len() - 1)], area(self.tab_corner(tab), [self.tab_width(tab), TAB_HEIGHT]))),
            );
            boxes.extend([
                ("chat_lock", area(LOCK_AT, LOCK_HIT)),
                ("chat_strip", area([0.0, TOP_ROW + 4.0], [LOG_BOX[0] - 1.0, 12.0])),
                ("chat_resize", area([RESIZE.0[0] + 300.0, RESIZE.0[1]], [100.0, RESIZE.1[1]])),
            ]);
            if let Some([up, down, thumb]) = self.tabs[self.tab].scrollbar_boxes(self.log_box()) {
                boxes.extend([("chat_scroll_up", up), ("chat_scroll_down", down), ("chat_thumb", thumb)]);
            }
            // The mode icon only while it's drawn (`hit` takes it only then).
            let shown = |button: &&RowButton| button.hit != Hit::ModeIcon || self.mode_icon.is_some();
            boxes.extend(top_row(self.locked).iter().filter(shown).map(|button| (button.name, area([button.x, 4.0], button.size))));
        }
        // The input bar's gap left of the name box: the bare window, which drags it.
        boxes.push(("chat_grip", area([0.0, bar + NAME_BOX.0[1]], [NAME_BOX.0[0], NAME_BOX.1[1]])));
        boxes
    }

    /// The tooltip for the input bar button under `cursor`, and its corner: 20 px over the button's.
    pub fn tooltip(&self, cursor: [f32; 2]) -> Option<(usize, [f32; 2])> {
        let (id, local) = match self.hit(cursor)? {
            Hit::List if !self.list_open => (TOOLTIPS[0], LIST_BUTTON),
            Hit::SendTo if !self.groups_open => {
                if crate::window::glass() {
                    let [x, y] = self.at([12.0, self.height() - GLASS_FOOT_H]);
                    return Some((TOOLTIPS[1], [x, y - 20.0]));
                }
                (TOOLTIPS[1], SEND_TO_BUTTON)
            }
            Hit::Size => {
                if crate::window::glass() {
                    let rect = glass_bar_icons(self.height())[2].1;
                    let [x, y] = self.at([rect[0] - 60.0, rect[1]]);
                    return Some((TOOLTIPS[2], [x, y - 20.0]));
                }
                (TOOLTIPS[2], SIZE_BUTTON)
            }
            _ => return None,
        };
        let [x, y] = self.at([local[0], self.height() - INPUT_HEIGHT + local[1]]);
        Some((id, [x, y - 20.0]))
    }

    /// A press: on the top edge's strip it starts resizing (locked or not); on the bare window outside the top row
    /// it focuses the message box and grabs the window, which goes half see-through and, unlocked, follows the pointer.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        if let Some(index) = self.torn_at(cursor) {
            let index = self.raise_torn(index);
            let hit = self.torn[index].hit(cursor, self.locked);
            // Grabbed with the tab settings window open, that window switches to it.
            if !self.locked
                && matches!(hit, Some(Hit::Strip | Hit::Title))
                && let Some(settings) = &mut self.settings
            {
                settings.tab = self.tabs.len() + index;
            }
            self.torn[index].press(cursor, self.locked);
            return hit != Some(Hit::Log);
        }
        match self.hit(cursor) {
            // A press shows the tab (and cancels a rename); dragged up or left it tears off.
            Some(Hit::Tab(tab)) => {
                if self.rename.as_ref().is_some_and(|rename| matches!(rename.target, Renamed::Tab(_))) {
                    self.rename = None;
                }
                self.select_tab(tab);
                self.tab_press = Some((cursor, tab));
                true
            }
            Some(Hit::Resize) => {
                self.resize = Some((cursor[1], self.height()));
                true
            }
            Some(Hit::Thumb) => {
                self.thumb_drag = Some((cursor[1], self.scroll()));
                true
            }
            Some(Hit::Strip) => {
                let corner = self.corner();
                self.drag = Some([cursor[0] - corner[0], cursor[1] - corner[1]]);
                self.held = Some(crate::control::now());
                self.let_go = None;
                self.naming = false;
                true
            }
            _ => false,
        }
    }

    /// The pointer moved: a dragged window follows it (unlocked), its edges snapping to the screen's and kept where it
    /// can be grabbed again; a resized one takes the step its new height gives (the bottom edge stays).
    pub fn drag_to(&mut self, cursor: [f32; 2]) {
        if let Some((start, height)) = self.resize {
            let step = step_for(height + start - cursor[1]);
            if step != self.size {
                self.set_step(step);
            }
        }
        if let Some(held) = self.thumb_drag {
            let log = self.log_box();
            self.tabs[self.tab].drag_thumb(log, held, cursor[1]);
        }
        // A tab pulled more than 5 px up or left tears off: its window starts where the tab sat and follows the pointer.
        if let Some((from, tab)) = self.tab_press
            && (cursor[0] < from[0] - 5.0 || cursor[1] < from[1] - 5.0)
        {
            self.tab_press = None;
            let spot =
                if crate::window::glass() { [(from[0] - 40.0).max(0.0), (from[1] - 12.0).max(0.0)] } else { self.at([self.average_tab() * tab as f32, 0.0]) };
            if self.tab == tab
                && let Some(index) = self.tear_off()
            {
                let window = &mut self.torn[index];
                window.position = spot;
                window.grab(from);
            }
        }
        for window in &mut self.torn {
            window.drag_to(cursor);
        }
        if let Some(offset) = self.drag.filter(|_| !self.locked) {
            let height = self.height();
            let [x, top] = crate::window::dragged_to([cursor[0] - offset[0], cursor[1] - offset[1] - height], [WIDTH, height]);
            self.corner = Some([x, top + height]);
        }
    }

    /// The drag ends; whether there was one.
    pub fn drop_drag(&mut self) -> bool {
        if let Some(held) = self.held.take() {
            let now = crate::control::now();
            self.let_go = Some((now, crate::window::hold_fade(Some(held), None, now)));
        }
        self.tab_press = None;
        // A torn-off window let go with its bottom left corner on the chat window goes back to the strip.
        let mut moved = false;
        let mut put_back = None;
        let (chat_top, chat_size, drops) = (self.at([0.0, 0.0]), [WIDTH, self.height()], !self.locked && !self.hidden);
        for (index, window) in self.torn.iter_mut().enumerate() {
            let held = window.dragging();
            moved |= window.drop_drag();
            if held && drops && contains_inclusive(chat_top, chat_size, window.bottom_left()) {
                put_back = Some(index);
            }
        }
        // Dropped back with a name too wide, it stays out and says so, as the button does.
        if let Some(index) = put_back {
            self.dropped = self.attach(index);
        } else if moved {
            self.save_tabs();
        }
        self.resize.take().is_some() | self.drag.take().is_some() | self.thumb_drag.take().is_some() | moved
    }

    /// A taller step keeps the bottom edge, but not past the screen's top: the tabs stay where they can be reached.
    fn keep_on_screen(&mut self) {
        let height = self.height();
        if let Some([_, bottom]) = &mut self.corner {
            *bottom = bottom.max(height);
        }
    }

    /// Adds a line of the kind its colour tells.
    pub fn push(&mut self, text: String, color: [u8; 3]) {
        self.push_kind(text, color, Kind::of_color(color));
    }

    /// A line no tab shows but the full log keeps (the control socket's `chat` and `chat_recent`): a whisper a 1:1 window
    /// took.
    pub fn record(&mut self, text: String, color: [u8; 3], kind: Kind) {
        self.lines.push((text, color, kind));
    }

    /// A line for the tabs that show its kind, cut into pieces; `layout` wraps them.
    pub fn push_kind(&mut self, text: String, color: [u8; 3], kind: Kind) {
        self.show(&text, color, kind);
        self.lines.push((text, color, kind));
    }

    /// A line for the tabs only (see `push_kind`): the full log keeps another form of it (`record`), as a whisper's.
    pub fn show(&mut self, text: &str, color: [u8; 3], kind: Kind) {
        let speaker = speaker(text, kind);
        // Broadcasts and the pure red errors are in every tab.
        let forced = kind == Kind::Broadcast || (kind == Kind::General && color == ERROR_RED);
        for tab in self.tabs.iter_mut().filter(|tab| forced || tab.kinds.contains(&kind.category())) {
            tab.fresh.extend(pieces(text).into_iter().map(|piece| (piece, color, kind, speaker.clone())));
        }
        // Torn-off windows take the whole line by the same rule.
        for window in self.torn.iter_mut().filter(|window| forced || window.tab.kinds.contains(&kind.category())) {
            window.tab.fresh.push((text.to_owned(), color, kind, speaker.clone()));
        }
    }

    /// Wraps the new lines of every tab (at 576 px) and torn-off window (see `Tab::layout`); `name_of` names an item a
    /// link carries without words.
    pub fn layout(&mut self, measure: &dyn Fn(&str) -> f32, name_of: &dyn Fn(&ItemLink) -> String) {
        let log = self.log_box();
        for tab in &mut self.tabs {
            tab.layout(log, measure, name_of);
        }
        for window in &mut self.torn {
            let log = window.log_box();
            window.tab.layout(log, measure, name_of);
        }
    }

    /// Measures the tabs' labels: each tab is its label's width and 10, the label cut to 600 / tabs less 10.
    pub fn measure_tabs(&mut self, messages: &[String], measure: &dyn Fn(&str) -> f32) {
        let most = self.label_room();
        self.labels = self.tabs.iter().map(|tab| tab.label.text(messages).to_owned()).collect();
        self.tab_widths = self.labels.iter().map(|label| measure(label).min(most) + TAB_PADDING).collect();
        for window in &mut self.torn {
            window.measure(messages, measure);
        }
    }

    /// The widest a tab's label is drawn.
    fn label_room(&self) -> f32 {
        WIDTH / self.tabs.len() as f32 - TAB_PADDING
    }

    /// /savechat: each tab's log, the torn-off windows' too (not the MCP tab), written to `folder/Chat_<name>.txt`, or
    /// `Chat_<name>_001.txt` and on when that is taken. The files written (one that fails is left out).
    pub fn save_logs(&self, folder: &Path, messages: &[String]) -> Vec<PathBuf> {
        let _ = std::fs::create_dir_all(folder);
        let tabs = self.tabs.iter().chain(self.torn.iter().map(|torn| &torn.tab)).filter(|tab| !tab.is_mcp());
        let mut written = Vec::new();
        for tab in tabs {
            let name = tab.label.text(messages);
            if name.is_empty() {
                continue;
            }
            let path = free_log_path(folder, name);
            // A wrapped link's words as shown.
            let lines: Vec<String> = tab.rows.iter().chain(&tab.fresh).map(|(text, ..)| links::split(text).0).collect();
            if std::fs::write(&path, lines.join("\n")).is_ok() {
                written.push(path);
            }
        }
        written
    }

    /// The rows tab `tab` shows, oldest first (pieces not yet wrapped at the end).
    pub fn tab_lines(&self, tab: usize) -> Vec<&Row> {
        self.tabs[tab].rows.iter().chain(&self.tabs[tab].fresh).collect()
    }

    /// Scrolls the shown tab's log by `rows` lines (negative: back in time).
    pub fn scroll_by(&mut self, rows: i32) {
        let log = self.log_box();
        self.tabs[self.tab].scroll_by(rows, log);
    }

    /// How far the shown tab is scrolled back, in rows.
    pub fn scroll(&self) -> usize {
        self.tabs[self.tab].scroll
    }

    /// PageUp / PageDown: the shown rows less one; with Ctrl, to the top or the bottom.
    pub fn page(&mut self, down: bool, to_end: bool) {
        let rows = if to_end { MOST_LINES as i32 } else { (self::rows(self.step()) as i32 - 1).max(1) };
        self.scroll_by(if down { rows } else { -rows });
    }

    /// The main window's log box on screen; frameless smoky area above the single bottom bar under Glass.
    fn log_box(&self) -> LogBox {
        if crate::window::glass() {
            return LogBox { corner: self.at([14.0, 12.0]), size: [WIDTH - 24.0, (self.height() - GLASS_FOOT_H - 16.0).max(0.0)] };
        }
        LogBox { corner: self.at(LOG_BOX), size: [LOG_WIDTH, self.height() - LOG_UNDER] }
    }

    /// The speaker of the log row under `cursor`, if it has one: in the main window, or in a torn-off window on top.
    pub fn speaker_at(&self, cursor: [f32; 2]) -> Option<&str> {
        if let Some(index) = self.torn_at(cursor) {
            let window = &self.torn[index];
            return (window.hit(cursor, self.locked) == Some(Hit::Log)).then(|| window.tab.speaker_at(window.log_box(), cursor)).flatten();
        }
        (self.hit(cursor) == Some(Hit::Log)).then(|| self.tabs[self.tab].speaker_at(self.log_box(), cursor)).flatten()
    }

    /// A click on a log: the speaker of the row when it completes a double click there.
    /// A double click on a row: its speaker, unless that's `me` (our own party, guild or clan line).
    pub fn log_click(&mut self, cursor: [f32; 2], me: &str) -> Option<String> {
        let row = match self.torn_at(cursor) {
            Some(index) => {
                let window = &self.torn[index];
                (window.hit(cursor, self.locked) == Some(Hit::Log)).then(|| window.log_box().row_at(cursor)).flatten().map(|row| 1000 * (index + 1) + row)
            }
            None => (self.hit(cursor) == Some(Hit::Log)).then(|| self.log_box().row_at(cursor)).flatten(),
        }?;
        if !self.clicks.double(row as u16) {
            return None;
        }
        self.speaker_at(cursor).filter(|name| *name != me).map(str::to_owned)
    }

    /// Adds a name to the end of the whisper-name list, if it isn't there.
    pub fn note_recent(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() && !self.recent.iter().any(|known| known.eq_ignore_ascii_case(name)) {
            self.recent.push(name.to_owned());
        }
    }

    /// A double click on a speaker's line: the name joins the list and the name box, the caret goes to the message.
    pub fn whisper_to(&mut self, name: &str) {
        self.note_recent(name);
        self.whisper = name.to_owned();
        self.naming = false;
    }

    /// A whisper came in: the window shows, and so does the log if it was down to the input bar.
    pub fn whispered_by(&mut self, name: &str) {
        self.note_recent(name);
        self.wake();
    }

    /// A received whisper or someone's party chat shows a hidden chat window and opens a closed one to its first step.
    pub fn wake(&mut self) {
        self.hidden = false;
        if self.size == 0 {
            self.set_step(1);
        }
    }

    /// A row of the open recent-name list or of the send-to list.
    pub fn on_list(&self, cursor: [f32; 2]) -> bool {
        self.list_row(cursor).is_some() || self.group_at(cursor).is_some()
    }

    /// A row of the dropped send-to list: 112 wide at the window's right (or over the channel button under Glass).
    // ponytail: the game's list is 48 tall and scrolls (it has Ally too); here its four rows all show.
    fn group_box(&self, row: usize) -> [f32; 4] {
        let height = SendTo::ALL.len() as f32 * LIST_ROW;
        let [x, y] = if crate::window::glass() {
            self.at([12.0, self.height() - GLASS_FOOT_H - height - 2.0])
        } else {
            self.at([WIDTH - LIST_WIDTH - 2.0, self.height() - INPUT_HEIGHT - height + 1.0])
        };
        [x, y + row as f32 * LIST_ROW, LIST_WIDTH, LIST_ROW]
    }

    fn group_at(&self, cursor: [f32; 2]) -> Option<SendTo> {
        let rows = SendTo::ALL.into_iter().enumerate();
        self.groups_open.then(|| rows.into_iter().find(|&(row, _)| contains_box(self.group_box(row), cursor)).map(|(_, group)| group)).flatten()
    }

    /// The list button and each open row, for the test driver.
    pub fn list_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.hidden {
            return Vec::new();
        }
        let mut boxes = vec![("whisper_list".into(), self.list_button_box())];
        if self.list_open {
            for (row, name) in self.list_entries().into_iter().enumerate() {
                boxes.push((if name.is_empty() { "recent:".to_owned() } else { format!("recent:{name}") }, self.row_box(row)));
            }
        }
        if self.groups_open {
            boxes.extend(SendTo::ALL.into_iter().enumerate().map(|(row, group)| (format!("send_to:{group:?}"), self.group_box(row))));
        }
        boxes
    }

    fn list_button_box(&self) -> [f32; 4] {
        let origin = self.at([LIST_BUTTON[0], self.height() - INPUT_HEIGHT + LIST_BUTTON[1]]);
        [origin[0], origin[1], LIST_BUTTON_SIZE[0], LIST_BUTTON_SIZE[1]]
    }

    /// The list's length: the names then a blank one.
    fn list_len(&self) -> usize {
        self.recent.len() + 1
    }

    /// The first row shown: where the list is scrolled to, five from the end at most.
    fn shown_top(&self) -> usize {
        self.list_top.min(self.list_len().saturating_sub(LIST_ROWS))
    }

    /// The rows shown: five of the names and the blank one, from `shown_top`; min((n + 1)·16, 80) px tall.
    fn list_entries(&self) -> Vec<&str> {
        let entries: Vec<&str> = self.recent.iter().map(String::as_str).chain([""]).collect();
        let top = self.shown_top();
        entries[top..(top + LIST_ROWS).min(entries.len())].to_vec()
    }

    /// A row of the dropped list: its bottom one pixel over the input bar's top, at x 1.
    fn row_box(&self, row: usize) -> [f32; 4] {
        let height = self.list_entries().len() as f32 * LIST_ROW;
        let [x, y] = self.at([1.0, self.height() - INPUT_HEIGHT - height + 1.0]);
        [x, y + row as f32 * LIST_ROW, LIST_WIDTH, LIST_ROW]
    }

    fn list_row(&self, cursor: [f32; 2]) -> Option<usize> {
        if !self.list_open {
            return None;
        }
        (0..self.list_entries().len()).find(|&row| contains_box(self.row_box(row), cursor))
    }

    /// A click on the window: a tab shows its log; the buttons do what they say; the boxes of the input bar take the
    /// caret. The list button drops the whisper names (an empty list says so); a row fills the name box, the blank
    /// one empties it. What the game should show for it, if anything.
    pub fn click(&mut self, cursor: [f32; 2]) -> Option<Said> {
        // Rows sit above the button and can fall outside the window, so they come before `hit`.
        if let Some(row) = self.list_row(cursor) {
            self.whisper = self.list_entries()[row].to_owned();
            self.naming = false;
            self.list_open = false;
            return None;
        }
        // A group picked: lines go there, the message box's text shows it, the caret goes to the message.
        if let Some(group) = self.group_at(cursor) {
            self.send_to = group;
            self.ink = group.ink().unwrap_or(self.ink);
            self.groups_open = false;
            self.naming = false;
            return None;
        }
        if self.hit(cursor) != Some(Hit::SendTo) {
            self.groups_open = false;
        }
        if let Some(index) = self.torn_at(cursor) {
            self.list_open = false;
            return self.click_torn(index, cursor);
        }
        if self.hit(cursor) == Some(Hit::List) {
            if self.recent.is_empty() {
                return Some(Said::Line(NO_WHISPER_LIST));
            }
            self.list_open = !self.list_open;
            // It opens on the newest names, at the end.
            self.list_top = usize::MAX;
            return None;
        }
        self.list_open = false;
        match self.hit(cursor) {
            Some(Hit::ScrollUp) => self.scroll_by(-1),
            Some(Hit::ScrollDown) => self.scroll_by(1),
            Some(Hit::Track(above)) => self.page(!above, false),
            // A double click on a tab renames it, starting from its name.
            Some(Hit::Tab(tab)) => {
                self.select_tab(tab);
                if self.tab_clicks.double(tab as u16) {
                    let text = self.labels.get(tab).cloned().unwrap_or_default();
                    self.rename = Some(Rename { target: Renamed::Tab(tab), caret: Caret::default(), text });
                }
            }
            // Locked, these buttons aren't there.
            Some(Hit::AddTab) if !self.locked => return self.add_tab().err().map(Said::Notice),
            Some(Hit::RemoveTab) if !self.locked => self.remove_tab(),
            Some(Hit::Stick) if !self.locked => drop(self.tear_off()),
            // It opens the settings for the tab shown (a torn-off window's give way); open for that tab, it closes them.
            // The MCP tab has none.
            Some(Hit::Options) => {
                self.settings = (self.settings.as_ref().map(|settings| settings.tab) != Some(self.tab) && !self.on_mcp_tab()).then(|| Settings::new(self.tab));
            }
            Some(Hit::Lock) => {
                self.locked = !self.locked;
                self.save_tabs();
            }
            Some(Hit::Size) => self.cycle_size(),
            // "Select receiving group": the list of groups drops down, or goes up again.
            Some(Hit::SendTo) => self.groups_open = !std::mem::take(&mut self.groups_open),
            Some(Hit::Name) => self.naming = true,
            Some(Hit::Message | Hit::Strip) => self.naming = false,
            _ => {}
        }
        None
    }

    /// A click on torn-off window `index`: its buttons (close and put back only unlocked), a double click on its name
    /// (unlocked) renames it from empty, its scrollbar scrolls.
    fn click_torn(&mut self, index: usize, cursor: [f32; 2]) -> Option<Said> {
        let window = &mut self.torn[index];
        let log = window.log_box();
        match window.hit(cursor, self.locked) {
            Some(Hit::RemoveTab) if !self.locked => self.close_torn(index),
            Some(Hit::Attach) if !self.locked => return self.attach(index),
            Some(Hit::Options) => {
                let key = self.tabs.len() + index;
                self.settings = (self.settings.as_ref().map(|settings| settings.tab) != Some(key)).then(|| Settings::new(key));
            }
            Some(Hit::Title) if !self.locked && self.tab_clicks.double(TORN_CLICKS + index as u16) => {
                self.rename = Some(Rename { target: Renamed::Torn(index), text: String::new(), caret: Caret::default() });
            }
            Some(Hit::ScrollUp) => window.tab.scroll_by(-1, log),
            Some(Hit::ScrollDown) => window.tab.scroll_by(1, log),
            Some(Hit::Track(above)) => {
                let rows = (log.rows() as i32 - 1).max(1);
                window.tab.scroll_by(if above { -rows } else { rows }, log);
            }
            _ => {}
        }
        None
    }

    /// Tears the tab shown off into a window of its own (unlocked, with another tab left), the tab before it shown
    /// next; the new window's index.
    pub fn tear_off(&mut self) -> Option<usize> {
        if self.locked || self.tabs.len() < 2 {
            return None;
        }
        let tab = self.tabs.remove(self.tab);
        if self.tab < self.tab_widths.len() {
            self.tab_widths.remove(self.tab);
        }
        self.tab = self.tab.saturating_sub(1);
        self.torn.push(Torn::new(tab, self.torn.len(), None));
        (self.settings, self.rename) = (None, None);
        self.save_tabs();
        Some(self.torn.len() - 1)
    }

    /// Puts torn-off window `index`'s tab back at the end of the strip, shown (unlocked). Refused without a word when
    /// the strip has no room for another tab, and with "Failed to add..." when its name is too wide for one more.
    pub fn attach(&mut self, index: usize) -> Option<Said> {
        let strip: f32 = (0..self.tabs.len()).map(|tab| self.tab_width(tab)).sum();
        if self.locked || strip + self.average_tab() > WIDTH - STRIP_ROOM {
            return None;
        }
        if self.torn[index].name_width() * (self.tabs.len() + 1) as f32 > WIDTH - STRIP_ROOM {
            return Some(Said::Line(CANNOT_PUT_BACK));
        }
        let window = self.torn.remove(index);
        let at = self.tabs.iter().position(Tab::is_mcp).unwrap_or(self.tabs.len());
        self.tabs.insert(at, window.tab);
        self.tab = at;
        (self.settings, self.rename) = (None, None);
        self.save_tabs();
        None
    }

    /// Closes torn-off window `index`: its lines and what it showed go.
    fn close_torn(&mut self, index: usize) {
        self.torn.remove(index);
        (self.settings, self.rename) = (None, None);
        self.save_tabs();
    }

    /// The tab the settings window is about: a tab of the strip, or past them a torn-off window's.
    pub fn settings_tab(&self) -> Option<&Tab> {
        let key = self.settings.as_ref()?.tab;
        self.tabs.get(key).or_else(|| self.torn.get(key - self.tabs.len()).map(|window| &window.tab))
    }

    fn settings_tab_mut(&mut self) -> Option<&mut Tab> {
        let key = self.settings.as_ref()?.tab;
        let tabs = self.tabs.len();
        if key < tabs { self.tabs.get_mut(key) } else { self.torn.get_mut(key - tabs).map(|window| &mut window.tab) }
    }

    /// Shows tab `tab`; the tab settings window, if open, switches to it where it is (the MCP tab has none).
    fn select_tab(&mut self, tab: usize) {
        self.tab = tab;
        if self.on_mcp_tab() {
            self.settings = None;
        } else if let Some(settings) = &mut self.settings {
            settings.tab = tab;
        }
    }

    /// A tab "NewTab_<n>" after the others (n counts it and the torn-off windows), shown, showing nothing until its
    /// settings say; a torn-off window when the strip has no room for it. Refused with the message to show when there
    /// are ten tabs and windows.
    pub fn add_tab(&mut self) -> Result<(), usize> {
        let fits = (self.tabs.len() + 1) as f32 * self.average_tab() <= WIDTH - STRIP_ROOM;
        // The agent's tab isn't the game's: it doesn't count.
        let tabs = self.tabs.iter().filter(|tab| !tab.is_mcp()).count() + self.torn.len();
        if tabs >= MOST_TABS {
            return Err(CANNOT_ADD_MORE);
        }
        let label = Label::Text(format!("{NEW_TAB}{}", tabs + 1));
        self.rename = None;
        if !fits {
            self.torn.push(Torn::new(Tab::new(label, HashSet::new()), self.torn.len(), None));
            self.save_tabs();
            return Ok(());
        }
        // After the agent's tab it would sit past the game's; before it, with the others.
        let at = self.tabs.iter().position(Tab::is_mcp).unwrap_or(self.tabs.len());
        self.tabs.insert(at, Tab::new(label, HashSet::new()));
        self.select_tab(at);
        self.save_tabs();
        Ok(())
    }

    /// Removes the tab shown, if it isn't the last; the one before it shows next.
    pub fn remove_tab(&mut self) {
        if self.tabs.len() <= 1 {
            return;
        }
        self.tabs.remove(self.tab);
        if self.tab < self.tab_widths.len() {
            self.tab_widths.remove(self.tab);
        }
        self.tab = self.tab.saturating_sub(1);
        (self.settings, self.rename) = (None, None);
        self.save_tabs();
    }

    /// The control socket's `chat_focus`: which box has the caret, "name", "message" or "rename" (a tab's name).
    pub fn focus(&self) -> &'static str {
        if self.rename.is_some() {
            "rename"
        } else if self.naming {
            "name"
        } else {
            "message"
        }
    }

    /// The box with the caret, its caret, and the most it takes: a tab's new name while one is renamed.
    fn focused(&mut self) -> (&mut String, &mut Caret, usize) {
        if let Some(rename) = &mut self.rename {
            return (&mut rename.text, &mut rename.caret, NAME_LONGEST);
        }
        if self.naming { (&mut self.whisper, &mut self.carets[1], NAME_MOST) } else { (&mut self.input, &mut self.carets[0], MESSAGE_MOST) }
    }

    fn focused_ref(&self) -> (&String, &Caret) {
        match &self.rename {
            Some(rename) => (&rename.text, &rename.caret),
            None => self.box_ref(),
        }
    }

    /// The input bar's box with the caret.
    fn box_ref(&self) -> (&String, &Caret) {
        if self.naming { (&self.whisper, &self.carets[1]) } else { (&self.input, &self.carets[0]) }
    }

    /// Types `text` at the caret of the box that has it (over the selection), up to that box's most.
    pub fn type_text(&mut self, text: &str) {
        let (typing, caret, most) = self.focused();
        caret.insert(typing, text, &|candidate: &str| capped(candidate, most).len() == candidate.len());
    }

    /// Types `text` whole at the caret if the box still takes it all (an item link); else nothing.
    pub fn type_whole(&mut self, text: &str) {
        let (typing, caret, most) = self.focused();
        let mut trial = typing.clone();
        let mut trial_caret = *caret;
        trial_caret.insert(&mut trial, text, &|_: &str| true);
        if capped(&trial, most).len() == trial.len() {
            (*typing, *caret) = (trial, trial_caret);
        }
    }

    /// Backspace and Delete in the box with the caret.
    pub fn backspace(&mut self) {
        let (typing, caret, _) = self.focused();
        caret.backspace(typing);
    }

    pub fn delete(&mut self) {
        let (typing, caret, _) = self.focused();
        caret.delete(typing);
    }

    /// Left, Right, Home, End; with Shift they select.
    pub fn go(&mut self, to: Move, select: bool) {
        let (typing, caret, _) = self.focused();
        caret.go(typing, to, select);
    }

    pub fn select_all(&mut self) {
        let (typing, caret, _) = self.focused();
        caret.select_all(typing);
    }

    /// The selected text, for the clipboard.
    pub fn selected(&self) -> String {
        let (typing, caret) = self.focused_ref();
        caret.selection(typing).map(|range| typing[range].to_owned()).unwrap_or_default()
    }

    /// Takes the selection out (Ctrl+X); returns it.
    pub fn cut(&mut self) -> String {
        let (typing, caret, _) = self.focused();
        caret.take_selection(typing)
    }

    /// Where the caret and the selection are in the box with the caret, in bytes.
    #[cfg(test)]
    pub fn caret(&self) -> (usize, Option<std::ops::Range<usize>>) {
        let (typing, caret) = self.focused_ref();
        (caret.at(typing), caret.selection(typing))
    }

    /// The input bar's caret and selection, in bytes.
    fn box_caret(&self) -> (usize, Option<std::ops::Range<usize>>) {
        let (typing, caret) = self.box_ref();
        (caret.at(typing), caret.selection(typing))
    }

    /// Whether a tab's name is being typed.
    pub fn renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// Enter in a rename: a tab of the strip takes the name unless it's empty (the box stays) or too wide for the
    /// strip ("Not very long to change the name...", the name kept); a torn-off window's unless it's empty (kept) or
    /// too wide for the window. What to show, if anything.
    pub fn finish_rename(&mut self, measure: &dyn Fn(&str) -> f32) -> Option<Said> {
        let rename = self.rename.as_ref()?;
        let text = rename.text.clone();
        match rename.target {
            Renamed::Tab(index) => {
                if text.is_empty() {
                    return None;
                }
                self.rename = None;
                if (measure(&text) + TAB_PADDING) * self.tabs.len() as f32 >= WIDTH - STRIP_ROOM {
                    return Some(Said::Notice(NAME_TOO_LONG));
                }
                if let Some(tab) = self.tabs.get_mut(index) {
                    tab.label = Label::Text(text);
                }
                self.naming = false;
            }
            Renamed::Torn(index) => {
                self.rename = None;
                let window = self.torn.get_mut(index).filter(|_| !text.is_empty())?;
                if !window.fits(measure(&text)) {
                    return Some(Said::Notice(NAME_TOO_LONG));
                }
                window.tab.label = Label::Text(text);
            }
        }
        self.save_tabs();
        None
    }

    /// Esc in a rename: a tab of the strip keeps its name; a torn-off window takes the typed one as Enter does.
    pub fn escape_rename(&mut self, measure: &dyn Fn(&str) -> f32) -> Option<Said> {
        match self.rename.as_ref()?.target {
            Renamed::Tab(_) => {
                self.rename = None;
                None
            }
            Renamed::Torn(_) => self.finish_rename(measure),
        }
    }

    /// Where the rename box is on screen: over the tab, its width less 4 and 14 tall from 2 in; on a torn-off window
    /// over its name.
    fn rename_box(&self) -> Option<[f32; 4]> {
        Some(match self.rename.as_ref()?.target {
            Renamed::Tab(index) => {
                let [x, y] = self.at(self.tab_corner(index));
                [x + 2.0, y + 2.0, self.tab_width(index) - 4.0, 14.0]
            }
            Renamed::Torn(index) => self.torn.get(index)?.rename_box(),
        })
    }

    /// The rename box: white, the name typed, the caret when it blinks on.
    fn draw_rename<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, font: &Font, caret: bool) {
        let (Some(rename), Some([x, y, w, h])) = (&self.rename, self.rename_box()) else { return };
        layer.sprites.push((&assets.white, [x, y], [w, h]));
        let text_y = y + ((h - font.line_height()) / 2.0).round();
        layer.texts.push((format!("{}{}", rename.text, self.preedit), [x + 1.0, text_y], [0, 0, 0]));
        if caret {
            let at = rename.caret.at(&rename.text);
            layer.sprites.push((&assets.darker, [x + 2.0 + font.width(&rename.text[..at]), text_y + 1.0], [1.0, font.line_height() - 2.0]));
        }
    }

    /// A line was sent: kept for Up / Down.
    pub fn sent(&mut self, line: &str) {
        if let Some(next) = self.history.sent(line) {
            self.input = next;
        }
        self.carets[0].reset();
    }

    /// Up / Down: in the message box the lines sent (the unsent text comes back past the newest); in the name box
    /// the whisper names, a blank after the last.
    pub fn recall(&mut self, up: bool) {
        if self.naming {
            let names: Vec<&str> = self.recent.iter().map(String::as_str).chain([""]).collect();
            let at = names.iter().position(|name| *name == self.whisper);
            let next = match (at, up) {
                (None, true) => names.len().saturating_sub(2),
                (None, false) => 0,
                (Some(at), true) => at.saturating_sub(1),
                (Some(at), false) => (at + 1).min(names.len() - 1),
            };
            self.whisper = names[next].to_owned();
            self.carets[1].reset();
            return;
        }
        let line = if up { self.history.up(&self.input) } else { self.history.down() };
        if let Some(line) = line {
            self.input = line.to_owned();
            self.carets[0].reset();
        }
    }

    /// Ticks or unticks `kind` for the settings window's tab, and saves the tabs.
    pub fn toggle_kind(&mut self, kind: Kind) {
        let Some(tab) = self.settings_tab_mut() else { return };
        if !tab.kinds.remove(&kind) {
            tab.kinds.insert(kind);
        }
        tab.scroll = 0;
        self.save_tabs();
    }

    /// The "all on" box: every option on, or off when they all were on. Saves the tabs.
    pub fn set_all(&mut self) {
        let Some(tab) = self.settings_tab_mut() else { return };
        flip_all(&mut tab.kinds);
        tab.scroll = 0;
        self.save_tabs();
    }

    /// Keeps the tabs and the lock for the next login.
    fn save_tabs(&self) {
        if let Some(path) = settings_path().filter(|_| !cfg!(test)) {
            self.save_to(&path);
        }
    }

    pub fn save_to(&self, path: &Path) {
        let _ = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, tabs_text(&self.tabs, &self.torn, self.locked)));
    }

    /// Closes the battle-mode line: the typed text stays in the box until a key no shortcut takes, and the
    /// whisper-name list goes with the line.
    pub fn close_battle_line(&mut self) {
        self.keyed = false;
        self.preedit.clear();
        self.naming = false;
        self.stale = !self.input.is_empty();
        self.list_open = false;
        self.groups_open = false;
    }

    /// A macro line goes out as if typed: it takes the message box, the whisper box is emptied (a macro is never a
    /// whisper) and sending it leaves no history. `put_back` restores what the bar held.
    pub fn macro_line(&mut self, line: String) -> Held {
        Held {
            input: std::mem::replace(&mut self.input, line),
            whisper: std::mem::take(&mut self.whisper),
            carets: self.carets,
            history: std::mem::take(&mut self.history),
        }
    }

    pub fn put_back(&mut self, held: Held) {
        (self.input, self.whisper, self.carets, self.history) = (held.input, held.whisper, held.carets, held.history);
    }

    /// The message box's text replaced from outside (an emotion list click): the caret goes there, at its end.
    pub fn put_input(&mut self, text: &str) {
        self.input = text.to_owned();
        self.carets[0].reset();
        self.reopened();
    }

    /// The line opened again: what was typed is kept.
    /// The battle line opened or closed by the mode icon: as Enter opens it, or as Esc closes it (the lists go, the
    /// text is dropped by the next key).
    pub fn line_toggled(&mut self, open: bool) {
        if open {
            self.reopened();
        } else {
            self.close_battle_line();
        }
    }

    pub fn reopened(&mut self) {
        self.keyed = true;
        self.stale = false;
        self.naming = false;
    }

    /// A key reached the closed line and no shortcut took it: text left by Esc goes.
    pub fn drop_stale(&mut self) {
        if std::mem::take(&mut self.stale) {
            self.input.clear();
            self.carets[0].reset();
        }
    }

    /// The window, and the boxes of the links in its log with their targets; the input bar only while the line is
    /// `open`. `name_of` names an item a link carries without words.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        open: bool,
        caret: bool,
        pointer: [f32; 2],
        name_of: &dyn Fn(&ItemLink) -> String,
    ) -> Vec<([f32; 4], Target)> {
        let mut link_boxes = Vec::new();
        if self.hidden {
            return link_boxes;
        }
        if crate::window::glass() {
            return self.draw_glass(layer, assets, glass, font, messages, open, caret, pointer, name_of);
        }
        let is_glass = false;
        let at = |local: [f32; 2]| self.at(local);
        if self.step() > 0 {
            let height = self.height();
            if is_glass {
                glass.panel.draw(layer, at([3.0, 16.0]), [WIDTH - 6.0, height - 16.0]);
            }
            let spacing = self.average_tab();
            for tab in 0..self.tabs.len() {
                let shown = tab == self.tab;
                let [left, top] = at(self.tab_corner(tab));
                let width = self.tab_width(tab);
                if is_glass {
                    let skin = if shown { &glass.tab_active } else { &glass.tab_inactive };
                    let y = top + if shown { 0.0 } else { 1.0 };
                    skin.draw(layer, [left, y], [width, TAB_HEIGHT + if shown { 2.0 } else { 0.0 }]);
                } else {
                    let [bg_left, bg_top] = at([4.0 + spacing * tab as f32, 0.0]);
                    let (fill, lower) = if shown { (&assets.dark, 1.0) } else { (&assets.tab_dark, 2.0) };
                    layer.sprites.push((fill, [bg_left, bg_top + lower], [spacing - 1.0, TAB_HEIGHT + 1.0 - lower]));
                    let border = if shown { &assets.white } else { &assets.tab_border };
                    layer.sprites.push((border, [left, top], [width, 1.0]));
                    layer.sprites.push((border, [left, top], [1.0, TAB_HEIGHT]));
                    layer.sprites.push((border, [left + width - 1.0, top], [1.0, TAB_HEIGHT]));
                    if !shown {
                        layer.sprites.push((&assets.white, [left, top + TAB_HEIGHT - 1.0], [width, 1.0]));
                    }
                }
                let label = crate::window::fit(font, self.tabs[tab].label.text(messages), self.label_room());
                let x = (left + (width - font.label_width(&label, is_glass && shown)) / 2.0).round();
                let y = top + if shown { 1.0 } else { 2.0 };
                if is_glass {
                    crate::glass::shadowed(layer, label, [x, y], if shown { crate::glass::TEXT } else { crate::glass::MUTED }, shown);
                } else {
                    layer.texts.push((label.clone(), [x + 1.0, y + 1.0], [0, 0, 0]));
                    layer.texts.push((label, [x, y], [255; 3]));
                }
            }
            // The row, right to left from the lock. Locking leaves only tab settings and moves the icon.
            for button in top_row(self.locked) {
                let images = match button.hit {
                    Hit::RemoveTab => &assets.remove_tab,
                    Hit::AddTab => &assets.add_tab,
                    Hit::Stick => &assets.tear,
                    Hit::Options => &assets.tab_settings,
                    Hit::ModeIcon => {
                        if let Some(open) = self.mode_icon {
                            let icon = &assets.mode_icon[usize::from(!open)];
                            layer.sprites.push((icon, at([button.x, 4.0]), button.size));
                        }
                        continue;
                    }
                    _ => continue,
                };
                let pressed = (button.hit == Hit::Stick && self.corner.is_none()) || (button.hit == Hit::Options && self.settings.is_some());
                let image = &images[usize::from(pressed)];
                layer.sprites.push((image, at([button.x, 4.0]), image.size));
            }
            let lock = &assets.lock[usize::from(!self.locked)];
            layer.sprites.push((lock, at(LOCK_AT), lock.size));

            if !is_glass {
                // The log: translucent black from (4, 17) to the window's bottom (behind the input bar too, seen when
                // battle mode closes the line), newest line at the bottom. White down x 3 and along y 16 from the tabs'
                // end to w - 7, then a grey cut corner and grey down x w - 4.
                let tabs_end = self.tab_corner(self.tabs.len())[0];
                layer.sprites.push((&assets.dark, at([4.0, 17.0]), [WIDTH - 8.0, height - 17.0]));
                layer.sprites.push((&assets.white, at([3.0, 16.0]), [1.0, height - 16.0]));
                layer.sprites.push((&assets.white, at([tabs_end, 16.0]), [WIDTH - 7.0 - tabs_end, 1.0]));
                layer.sprites.push((&assets.frame_line, at([WIDTH - 6.0, 16.0]), [1.0, 1.0]));
                layer.sprites.push((&assets.frame_line, at([WIDTH - 5.0, 17.0]), [1.0, 1.0]));
                layer.sprites.push((&assets.frame_line, at([WIDTH - 4.0, 18.0]), [1.0, height - 18.0]));
            }
            // The rows from the top down, then the scrollbar at the right.
            self.tabs[self.tab].draw(layer, assets, glass, font, self.log_box(), name_of, &mut link_boxes);
            if self.rename.as_ref().is_some_and(|rename| matches!(rename.target, Renamed::Tab(_))) {
                self.draw_rename(layer, assets, font, caret);
            }
        }
        // The divider over the input bar, whatever the size, the line open or not.
        if is_glass {
            if self.step() > 0 {
                layer.sprites.push((&glass.divider, at([10.0, self.height() - INPUT_HEIGHT]), [WIDTH - 20.0, 1.0]));
            }
        } else {
            layer.sprites.push((&assets.frame_line, at([4.0, self.height() - INPUT_HEIGHT]), [WIDTH - 8.0, 1.0]));
        }
        if !open {
            return link_boxes;
        }

        // The input bar with what's being typed and the caret.
        let bar = self.height() - INPUT_HEIGHT;
        let in_bar = |offset: [f32; 2]| at([offset[0], bar + offset[1]]);
        if is_glass {
            if self.step() == 0 {
                glass.panel.draw(layer, in_bar([3.0, 0.0]), [WIDTH - 6.0, INPUT_HEIGHT]);
            }
            glass.input.draw(layer, in_bar([NAME_BOX.0[0] - 1.0, NAME_BOX.0[1] - 1.0]), [NAME_BOX.1[0] + 2.0, NAME_BOX.1[1] + 2.0]);
            glass.input.draw(layer, in_bar([MESSAGE_BOX.0[0] - 2.0, MESSAGE_BOX.0[1] - 1.0]), [MESSAGE_BOX.1[0] + 2.0, MESSAGE_BOX.1[1] + 2.0]);
            glass.button.draw(layer, in_bar(LIST_BUTTON), LIST_BUTTON_SIZE);
            layer.sprites.push((&glass.arrow, in_bar([LIST_BUTTON[0] + 2.0, LIST_BUTTON[1] + 8.0]), [4.0, 1.0]));
            layer.sprites.push((&glass.arrow, in_bar([LIST_BUTTON[0] + 3.0, LIST_BUTTON[1] + 9.0]), [2.0, 1.0]));
            for button in [SEND_TO_BUTTON, SIZE_BUTTON] {
                glass.button.draw(layer, in_bar(button), BUTTON_SIZE);
                layer.sprites.push((&glass.arrow, in_bar([button[0] + 3.0, button[1] + 5.0]), [5.0, 1.0]));
            }
            layer.sprites.push((&glass.arrow, in_bar([SIZE_BUTTON[0] + 5.0, SIZE_BUTTON[1] + 3.0]), [1.0, 5.0]));
        } else {
            layer.sprites.push((&assets.input, in_bar([0.0, 0.0]), assets.input.size));
            layer.sprites.push((&assets.list, in_bar(LIST_BUTTON), assets.list.size));
            for button in [SEND_TO_BUTTON, SIZE_BUTTON] {
                layer.sprites.push((&assets.base, in_bar(button), assets.base.size));
            }
        }
        let [name_x, text_top] = in_bar([NAME_BOX.0[0], NAME_BOX.0[1] + ((NAME_BOX.1[1] - font.line_height()) / 2.0).round()]);
        let message_x = in_bar(MESSAGE_BOX.0)[0];
        // The box with the caret shows what the input method is composing at the caret, and its selection; a rename
        // has them instead.
        let (at, selection) = self.box_caret();
        let (focused, focused_x) = if self.naming { (&self.whisper, name_x) } else { (&self.input, message_x) };
        let renaming = self.rename.is_some();
        let preedit = if renaming { "" } else { self.preedit.as_str() };
        let shown = format!("{}{preedit}{}", &focused[..at], &focused[at..]);
        if let Some(range) = selection {
            let left = focused_x + font.width(&focused[..range.start]);
            let sel = if is_glass { &glass.selection } else { &assets.selection };
            layer.sprites.push((sel, [left, text_top], [font.width(&focused[range]), font.line_height()]));
        }
        let (name, typed) = if self.naming { (shown, self.input.clone()) } else { (self.whisper.clone(), shown) };
        let name_color = if is_glass { crate::glass::MUTED } else { [0, 0, 0] };
        let typed_color = if is_glass && self.ink == [0, 0, 0] { crate::glass::TEXT } else { self.ink };
        layer.texts.push((name, [name_x + if is_glass { 3.0 } else { 0.0 }, text_top], name_color));
        layer.texts.push((typed, [message_x + if is_glass { 3.0 } else { 0.0 }, text_top], typed_color));
        if caret && !renaming {
            let x = focused_x + if is_glass { 3.0 } else { 0.0 } + font.width(&format!("{}{preedit}", &focused[..at]));
            let caret_tex = if is_glass { &glass.caret } else { &assets.darker };
            layer.sprites.push((caret_tex, [x + 1.0, text_top + 1.0], [1.0, font.line_height() - 2.0]));
        }
        link_boxes
    }

    /// Minimalist PvP/WoE Glass main Chat: frameless soft smoke-fade log with delicate gold left hairline & diamond
    /// tips, paired with a single slim chamfered bottom bar holding the channel, input, inline tab pills (`PUBLIC`,
    /// `BATTLE`, …), and 3 compact icons (`⚙`, `🔒`, `⤢`).
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        open: bool,
        caret: bool,
        pointer: [f32; 2],
        name_of: &dyn Fn(&ItemLink) -> String,
    ) -> Vec<([f32; 4], Target)> {
        let mut link_boxes = Vec::new();
        let at = |local: [f32; 2]| self.at(local);
        let h = self.height();
        let tech = &glass.tech;
        let hovered = self.hit(pointer);

        if self.step() > 0 {
            let log_h = (h - GLASS_FOOT_H).max(0.0);
            // Frameless soft smoke vignette behind the chat log, fading out cleanly at the top and right edges.
            layer.sprites.push((&tech.chat_smoke, at([0.0, 0.0]), [WIDTH, log_h + 4.0]));

            // Delicate vertical antique-gold left hairline with tiny diamond tips + lower cyan shimmer.
            let line_top = 12.0;
            let line_bot = (log_h - 6.0).max(line_top + 6.0);
            let line_h = line_bot - line_top;
            layer.sprites.push((&tech.line_gold, at([6.0, line_top]), [1.0, line_h]));
            let glow_h = (line_h * 0.34).clamp(6.0, 28.0);
            layer.sprites.push((&tech.line_cyan, at([6.0, line_bot - glow_h]), [1.0, glow_h]));
            for tip_y in [line_top - 1.0, line_bot] {
                layer.sprites.push((&tech.line_gold, at([6.0, tip_y - 1.0]), [1.0, 3.0]));
                layer.sprites.push((&tech.line_gold, at([5.0, tip_y]), [3.0, 1.0]));
            }

            // Chat log lines + subtle slim right scrollbar.
            self.tabs[self.tab].draw(layer, assets, glass, font, self.log_box(), name_of, &mut link_boxes);
            if self.rename.as_ref().is_some_and(|rename| matches!(rename.target, Renamed::Tab(_))) {
                self.draw_rename(layer, assets, font, caret);
            }
        }

        // Single-row chamfered bottom bar (`(Public) [Press Enter to chat...]  [PUBLIC] [BATTLE]  ⚙ 🔒 ⤢`).
        let bar_y = h - GLASS_FOOT_H;
        tech.chat_bar.draw(layer, at([4.0, bar_y]), [WIDTH - 8.0, GLASS_BAR_H]);
        let text_top = bar_y + ((GLASS_BAR_H - font.line_height()) * 0.5).floor();

        // Channel button (`Public`, `Party`, `Guild`, `Clan`).
        let chan_active = self.groups_open || hovered == Some(Hit::SendTo);
        tech.chat_pill[usize::from(chan_active)].draw(layer, at([12.0, bar_y + 4.0]), [GLASS_CHAN_W, 18.0]);
        let (chan_label, chan_col) = match self.send_to {
            SendTo::Public => ("Public", [0x88, 0xD6, 0xFF]),
            SendTo::Party => ("Party", [0xFF, 0xCA, 0x80]),
            SendTo::Guild => ("Guild", [0x88, 0xF0, 0xAE]),
            SendTo::Clan => ("Clan", [0xFF, 0xB4, 0xB4]),
        };
        let chan_x = 12.0 + ((GLASS_CHAN_W - font.ui_bold_width(chan_label)) * 0.5).floor();
        crate::glass::shadowed(layer, chan_label.to_owned(), at([chan_x, text_top]), chan_col, true);

        // Inline compact tab pills (`PUBLIC`, `BATTLE`, …).
        for tab in 0..self.tabs.len() {
            let shown = tab == self.tab;
            let [tx, ty] = self.tab_corner(tab);
            let tw = self.tab_width(tab);
            tech.chat_pill[usize::from(shown)].draw(layer, at([tx, ty]), [tw, GLASS_TAB_H]);
            let upper = self.tabs[tab].label.text(messages).to_uppercase();
            let label = crate::window::fit(font, &upper, (tw - 12.0).max(16.0));
            let lw = font.label_width(&label, shown);
            let lx = tx + ((tw - lw) * 0.5).floor();
            let ly = ty + ((GLASS_TAB_H - font.line_height()) * 0.5).floor();
            crate::glass::shadowed(layer, label, at([lx, ly]), if shown { [0xF6, 0xEC, 0xCE] } else { [0x92, 0xA8, 0xC6] }, shown);
        }

        // Subtle `+` tab button right beside the inline pills when unlocked.
        if let Some(rect) = self.glass_add_tab_rect() {
            if hovered == Some(Hit::AddTab) {
                tech.chat_pill[0].draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
            }
            let cx = rect[0] + (rect[2] * 0.5).floor();
            let cy = rect[1] + (rect[3] * 0.5).floor();
            layer.sprites.push((&glass.arrow, at([cx - 3.0, cy - 1.0]), [7.0, 1.0]));
            layer.sprites.push((&glass.arrow, at([cx, cy - 4.0]), [1.0, 7.0]));
        }

        // Three compact right-side icons (`⚙` settings, `🔒` lock, `⤢` expand/cycle height).
        for (hit, rect, _) in glass_bar_icons(h) {
            let active = (hit == Hit::Options && self.settings.is_some()) || (hit == Hit::Lock && self.locked) || hovered == Some(hit);
            if active {
                tech.chat_pill[0].draw(layer, at([rect[0], rect[1]]), [rect[2], rect[3]]);
            }
            let ic = match hit {
                Hit::Options => &tech.icon_gear,
                Hit::Lock => &tech.icon_lock[usize::from(self.locked)],
                _ => &tech.icon_expand,
            };
            layer.sprites.push((ic, at([rect[0] + ((rect[2] - ic.size[0]) * 0.5).floor(), rect[1] + ((rect[3] - ic.size[1]) * 0.5).floor()]), ic.size));
        }

        // Optional contextual whisper box + message input area cleanly bounded left of the inline tab pills.
        let tabs_left = self.glass_tabs_start();
        let whisper_shown = open && (self.naming || !self.whisper.is_empty());
        let msg_x_local = if whisper_shown { 160.0 } else { 82.0 };
        if whisper_shown {
            (if self.naming { &glass.slot_cyan } else { &glass.input }).draw(layer, at([72.0, bar_y + 4.0]), [78.0, 18.0]);
        }
        // The line you type in, lit while it's open.
        let field_x = if whisper_shown { 152.0 } else { 74.0 };
        let field = if open && !self.naming { &glass.slot_cyan } else { &glass.input };
        field.draw(layer, at([field_x, bar_y + 4.0]), [(tabs_left - 6.0 - field_x).max(40.0), 18.0]);
        let max_msg_w = (tabs_left - 14.0 - msg_x_local).max(40.0);
        let name_x = at([76.0, text_top])[0];
        let message_x = at([msg_x_local, text_top])[0];
        let text_y = at([0.0, text_top])[1];
        if !open {
            layer.texts.push((crate::window::fit(font, "Press Enter to chat...", max_msg_w), [message_x, text_y], crate::glass::MUTED));
            return link_boxes;
        }

        let (at_idx, selection) = self.box_caret();
        let (focused, focused_x) = if self.naming { (&self.whisper, name_x) } else { (&self.input, message_x) };
        let renaming = self.rename.is_some();
        let preedit = if renaming { "" } else { self.preedit.as_str() };
        let shown = format!("{}{preedit}{}", &focused[..at_idx], &focused[at_idx..]);
        if let Some(range) = selection {
            let left = focused_x + font.width(&focused[..range.start]);
            layer.sprites.push((&glass.selection, [left, text_y], [font.width(&focused[range]), font.line_height()]));
        }
        let (name, typed) = if self.naming { (shown, self.input.clone()) } else { (self.whisper.clone(), shown) };
        if whisper_shown {
            crate::glass::shadowed(layer, crate::window::fit(font, &name, 70.0), [name_x, text_y], [0xF6, 0xDF, 0xA8], false);
        }
        let typed_col = match self.ink {
            [0, 0, 0] => crate::glass::TEXT,
            [128, 0, 128] => [0xFF, 0xC8, 0xFF],
            [0, 128, 128] => [0x88, 0xF0, 0xC8],
            other => other,
        };
        if typed.is_empty() && !self.naming {
            // The caret stands where the words will go, the hint after it.
            let hint = match self.send_to {
                _ if !self.whisper.is_empty() => format!("Whisper to {}...", self.whisper),
                SendTo::Public => "Say something...".to_owned(),
                SendTo::Party => "Message your party...".to_owned(),
                SendTo::Guild => "Message your guild...".to_owned(),
                SendTo::Clan => "Message your clan...".to_owned(),
            };
            layer.texts.push((crate::window::fit(font, &hint, max_msg_w - 5.0), [message_x + 5.0, text_y], crate::glass::MUTED));
            if caret && !renaming {
                layer.sprites.push((&glass.caret, [message_x, text_y + 1.0], [1.0, font.line_height() - 2.0]));
            }
        } else {
            let mut display = typed;
            while font.width(&display) > max_msg_w && display.chars().count() > 1 {
                display.remove(0);
            }
            crate::glass::shadowed(layer, display, [message_x, text_y], typed_col, false);
            if caret && !renaming {
                let x = focused_x + font.width(&format!("{}{preedit}", &focused[..at_idx])).min(max_msg_w);
                layer.sprites.push((&glass.caret, [x + 1.0, text_y + 1.0], [1.0, font.line_height() - 2.0]));
            }
        }
        link_boxes
    }

    /// The dropped whisper-name and send-to lists, on their own layer over the window (a layer draws its texts after
    /// its sprites, so on the window's they'd sit under the log's lines).
    // ponytail: the lists' look (white rows, the picked one blue) is ours.
    pub fn draw_lists<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, glass: &'a crate::glass::Assets, messages: &[String]) {
        if self.hidden {
            return;
        }
        let is_glass = crate::window::glass();
        if self.list_open {
            let entries = self.list_entries();
            if is_glass && !entries.is_empty() {
                let first = self.row_box(0);
                let total_h = entries.len() as f32 * LIST_ROW;
                glass.tech.tab_gold.draw(layer, [first[0] - 2.0, first[1] - 2.0], [first[2] + 4.0, total_h + 4.0]);
            }
            for (row, name) in entries.into_iter().enumerate() {
                let [x, y, w, h] = self.row_box(row);
                let picked = !name.is_empty() && name == self.whisper;
                if is_glass {
                    if picked {
                        glass.tech.btn_primary[0].draw(layer, [x, y], [w, h]);
                    }
                    crate::glass::shadowed(
                        layer,
                        name.to_owned(),
                        [x + 6.0, y + 2.0],
                        if picked { crate::glass::GOLD_TEXT } else { crate::glass::TEXT },
                        picked,
                    );
                } else {
                    layer.sprites.push((if picked { &assets.picked } else { &assets.white }, [x, y], [w, h]));
                    layer.texts.push((name.to_owned(), [x + 3.0, y + 2.0], [0, 0, 0]));
                }
            }
        }
        if self.groups_open {
            if is_glass {
                let first = self.group_box(0);
                let total_h = SendTo::ALL.len() as f32 * LIST_ROW;
                glass.tech.tab_gold.draw(layer, [first[0] - 2.0, first[1] - 2.0], [first[2] + 4.0, total_h + 4.0]);
            }
            for (row, group) in SendTo::ALL.into_iter().enumerate() {
                let [x, y, w, h] = self.group_box(row);
                let picked = group == self.send_to;
                let label = messages.get(group.message()).cloned().unwrap_or_default();
                if is_glass {
                    if picked {
                        glass.tech.btn_primary[0].draw(layer, [x, y], [w, h]);
                    }
                    crate::glass::shadowed(layer, label, [x + 6.0, y + 2.0], if picked { crate::glass::GOLD_TEXT } else { crate::glass::TEXT }, picked);
                } else {
                    layer.sprites.push((if picked { &assets.picked } else { &assets.white }, [x, y], [w, h]));
                    layer.texts.push((label, [x + 3.0, y + 2.0], [0, 0, 0]));
                }
            }
        }
    }

    /// Torn-off window `index`, and the boxes of the links in its log; its rename box over its name while renamed.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_torn<'a>(
        &self,
        index: usize,
        layer: &mut Layer<'a>,
        assets: &'a Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        caret: bool,
        pointer: [f32; 2],
        name_of: &dyn Fn(&ItemLink) -> String,
    ) -> Vec<([f32; 4], Target)> {
        let mut link_boxes = Vec::new();
        self.torn[index].draw(layer, assets, glass, font, messages, self.locked, pointer, name_of, &mut link_boxes);
        if self.rename.as_ref().is_some_and(|rename| rename.target == Renamed::Torn(index)) {
            self.draw_rename(layer, assets, font, caret);
        }
        link_boxes
    }

    /// The torn-off windows' buttons and grips, for the test driver.
    pub fn torn_boxes(&self) -> Vec<(String, [f32; 4])> {
        self.torn.iter().enumerate().flat_map(|(nth, window)| window.button_boxes(nth, self.locked)).collect()
    }
}

/// Whether `point` is in the box, its edges included.
fn contains_inclusive(corner: [f32; 2], size: [f32; 2], point: [f32; 2]) -> bool {
    (corner[0]..=corner[0] + size[0]).contains(&point[0]) && (corner[1]..=corner[1] + size[1]).contains(&point[1])
}

fn contains_box(box_: [f32; 4], cursor: [f32; 2]) -> bool {
    contains([box_[0], box_[1]], [box_[2], box_[3]], cursor)
}

/// The tab settings window: a box per kind of line for the tab it was opened from.
// ponytail: its layout is ours over the client's chrome.
pub struct Settings {
    pub frame: Frame,
    pub tab: usize,
    /// The first row shown of `SETTINGS_KINDS`.
    first: usize,
    /// The row the pointer last rested on or pressed, boxed while it shows (whatever tab the window is for).
    pub picked: Option<Kind>,
}

const SETTINGS_WIDTH: f32 = 280.0;
pub const SETTINGS_HEIGHT: f32 = 200.0;
const SETTINGS_ROW: f32 = 20.0;
const SETTINGS_TOP: f32 = TITLE_HEIGHT + 5.0;
const SETTINGS_SHOWN: usize = 8;
const SETTINGS_ARROW: f32 = 12.0;
/// The "all on" box: ticked when every option is on, and a press sets all.
const SETTINGS_ALL: ([f32; 2], [f32; 2]) = ([20.0, SETTINGS_HEIGHT - 16.0], [70.0, 12.0]);
/// The picked row's box from its text's top left: 1 px in colorchip.bmp's pixel (6, 2) (#709FED without it) around
/// white, as wide as the window less 40.
const ROW_BOX: [f32; 4] = [25.0, -3.0, SETTINGS_WIDTH - 40.0, 20.0];
const ROW_BOX_COLOR: [u8; 4] = [0x70, 0x9F, 0xED, 0xFF];
/// The 1 px line left of the rows, at (18, 17) down to 21 px above the bottom: colorchip.bmp's pixel (14, 6) (#C8C8C8
/// without it).
const SETTINGS_LINE: [f32; 4] = [18.0, 17.0, 1.0, SETTINGS_HEIGHT - 21.0];
const SETTINGS_LINE_COLOR: [u8; 4] = [0xC8, 0xC8, 0xC8, 0xFF];
/// The plain footer strip's height.
const SETTINGS_FOOTER: f32 = 21.0;
/// The message after the tab's name in the title.
const SETTINGS_TITLE: usize = 1777;
/// The kinds the settings window lists, in the game's order. Party search stays a kind; the game skips that row.
const SETTINGS_KINDS: [Kind; 24] = [
    Kind::General,
    Kind::Public,
    Kind::Whisper,
    Kind::Party,
    Kind::Guild,
    Kind::Ally,
    Kind::ItemLog,
    Kind::Equipment,
    Kind::Status,
    Kind::PartyItemLog,
    Kind::PartyStatus,
    Kind::SkillFailure,
    Kind::PartyConfig,
    Kind::DamagedEquipment,
    Kind::Woe,
    Kind::Battle,
    Kind::PartyBattle,
    Kind::Experience,
    Kind::Quest,
    Kind::Battlefield,
    Kind::Clan,
    Kind::DisplayCall,
    Kind::GuildExp,
    Kind::EquipProperties,
];

/// The Glass look shows every kind at once: three cards of eight, a switch a row.
const GLASS_SETTINGS: [f32; 2] = [872.0, 446.0];
const LOG_META: [f32; 4] = [16.0, 47.0, 840.0, 26.0];
const LOG_CARD: [f32; 4] = [16.0, 81.0, 272.0, 306.0];
const LOG_CARD_PITCH: f32 = 284.0;
/// The first row's top in a card, and how tall each is.
const LOG_ROWS: f32 = 30.0;
const LOG_ROW: f32 = 34.0;
const LOG_SWITCH: [f32; 2] = [46.0, 18.0];
const LOG_FOOT: f32 = 399.0;
const LOG_ALL: [f32; 4] = [18.0, 410.0, 170.0, 20.0];
const LOG_CLOSE: [f32; 4] = [772.0, 408.0, 84.0, 25.0];
const LOG_CARDS: [(&str, [(Kind, LogIcon); 8]); 3] = [
    (
        "CHAT & SOCIAL",
        [
            (Kind::General, LogIcon::Bubble),
            (Kind::Public, LogIcon::Bubble),
            (Kind::Whisper, LogIcon::Bubble),
            (Kind::Party, LogIcon::People),
            (Kind::Guild, LogIcon::Shield),
            (Kind::Ally, LogIcon::Flag),
            (Kind::Clan, LogIcon::People),
            (Kind::DisplayCall, LogIcon::Horn),
        ],
    ),
    (
        "COMBAT & GEAR",
        [
            (Kind::Battle, LogIcon::Swords),
            (Kind::PartyBattle, LogIcon::Swords),
            (Kind::Battlefield, LogIcon::Shield),
            (Kind::SkillFailure, LogIcon::Pulse),
            (Kind::Status, LogIcon::Pulse),
            (Kind::Equipment, LogIcon::Armor),
            (Kind::DamagedEquipment, LogIcon::Armor),
            (Kind::EquipProperties, LogIcon::Armor),
        ],
    ),
    (
        "PROGRESSION & PARTY",
        [
            (Kind::Experience, LogIcon::Star),
            (Kind::Quest, LogIcon::Scroll),
            (Kind::ItemLog, LogIcon::Bag),
            (Kind::Woe, LogIcon::Flag),
            (Kind::PartyItemLog, LogIcon::Bag),
            (Kind::PartyStatus, LogIcon::Pulse),
            (Kind::PartyConfig, LogIcon::People),
            (Kind::GuildExp, LogIcon::Gauge),
        ],
    ),
];

/// The settings window's size in the look shown.
pub fn settings_size() -> [f32; 2] {
    if crate::window::glass() { GLASS_SETTINGS } else { [SETTINGS_WIDTH, SETTINGS_HEIGHT] }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsHit {
    Title(TitleHit),
    Kind(Kind),
    /// The "all on" box.
    All,
    ScrollUp,
    ScrollDown,
    Window,
}

impl Settings {
    /// At ((W − 640) / 2 + 400, 200·H / 480): (592, 320) on 1024×768.
    pub fn new(tab: usize) -> Self {
        let [width, height] = screen();
        let [own_width, own_height] = settings_size();
        let place = if crate::window::glass() {
            [((width - own_width) * 0.5).floor().max(0.0), ((height - own_height) * 0.4).floor().max(0.0)]
        } else {
            [(width - 640.0) / 2.0 + 400.0, 200.0 * height / 480.0]
        };
        let mut frame = Frame::new(place, own_width);
        frame.open = true;
        Self { frame, tab, first: 0, picked: None }
    }

    /// The rows on screen: their place in the window and their kind.
    fn rows(&self) -> impl Iterator<Item = (usize, Kind)> + '_ {
        SETTINGS_KINDS.iter().copied().skip(self.first).take(SETTINGS_SHOWN).enumerate()
    }

    /// Scrolls the list by `rows`.
    pub fn scroll(&mut self, rows: i32) {
        self.first = (self.first as i32 + rows).clamp(0, (SETTINGS_KINDS.len() - SETTINGS_SHOWN) as i32) as usize;
    }

    fn arrow(&self, down: bool) -> ([f32; 2], [f32; 2]) {
        let y = if down { SETTINGS_TOP + SETTINGS_SHOWN as f32 * SETTINGS_ROW - SETTINGS_ARROW } else { SETTINGS_TOP };
        ([SETTINGS_WIDTH - 15.0, y], [SETTINGS_ARROW, SETTINGS_ARROW])
    }

    /// Glass: each kind's row, with its icon and its corner in the window.
    fn glass_rows() -> impl Iterator<Item = (Kind, LogIcon, [f32; 2])> {
        LOG_CARDS.iter().enumerate().flat_map(|(card, (_, kinds))| {
            let x = LOG_CARD[0] + card as f32 * LOG_CARD_PITCH;
            kinds.iter().enumerate().map(move |(row, &(kind, icon))| (kind, icon, [x, LOG_CARD[1] + LOG_ROWS + row as f32 * LOG_ROW]))
        })
    }

    fn glass_hit(&self, cursor: [f32; 2]) -> Option<SettingsHit> {
        let local = glass::tech_local(&self.frame, GLASS_SETTINGS, cursor)?;
        if let Some(hit) = glass::tech_title_hit(GLASS_SETTINGS[0], local) {
            return Some(SettingsHit::Title(hit));
        }
        if contains_box(LOG_ALL, local) {
            return Some(SettingsHit::All);
        }
        if contains_box(LOG_CLOSE, local) {
            return Some(SettingsHit::Title(TitleHit::Close));
        }
        let row = Self::glass_rows().find(|&(.., corner)| contains(corner, [LOG_CARD[2], LOG_ROW], local));
        Some(row.map_or(SettingsHit::Window, |(kind, ..)| SettingsHit::Kind(kind)))
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<SettingsHit> {
        if crate::window::glass() {
            return self.glass_hit(cursor);
        }
        let local = self.frame.local(cursor, SETTINGS_HEIGHT)?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(SettingsHit::Title(hit));
        }
        let on = |(at, size): ([f32; 2], [f32; 2])| local[0] >= at[0] && local[0] < at[0] + size[0] && local[1] >= at[1] && local[1] < at[1] + size[1];
        if on(SETTINGS_ALL) {
            return Some(SettingsHit::All);
        }
        if on(self.arrow(false)) {
            return Some(SettingsHit::ScrollUp);
        }
        if on(self.arrow(true)) {
            return Some(SettingsHit::ScrollDown);
        }
        // A row takes the 20 px from 5 over its text.
        let row = ((local[1] - TITLE_HEIGHT) / SETTINGS_ROW).floor();
        Some(match self.rows().nth(row.max(0.0) as usize) {
            Some((_, kind)) if local[1] >= TITLE_HEIGHT && local[0] < SETTINGS_WIDTH - 17.0 => SettingsHit::Kind(kind),
            _ => SettingsHit::Window,
        })
    }

    /// The pointer resting at `cursor` over the window: the row there is picked; off the rows (the title bar, under
    /// them) none is. Its buttons, scroll arrows and column and the "all on" box keep the one picked.
    pub fn rest(&mut self, cursor: [f32; 2]) {
        if crate::window::glass() {
            self.picked = if let Some(SettingsHit::Kind(kind)) = self.hit(cursor) { Some(kind) } else { None };
            return;
        }
        match self.hit(cursor) {
            Some(SettingsHit::Kind(kind)) => self.picked = Some(kind),
            Some(SettingsHit::Title(TitleHit::Title)) => self.picked = None,
            Some(SettingsHit::Window) if self.frame.local(cursor, SETTINGS_HEIGHT).is_some_and(|local| !Self::in_scroll_column(local)) => self.picked = None,
            _ => {}
        }
    }

    fn in_scroll_column(local: [f32; 2]) -> bool {
        local[0] >= SETTINGS_WIDTH - 17.0 && (TITLE_HEIGHT..SETTINGS_TOP + SETTINGS_SHOWN as f32 * SETTINGS_ROW).contains(&local[1])
    }

    /// Each kind's row on screen (for the test driver), named "tab_<kind>", and the scroll arrows and the all box.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        let boxed = |name: String, at: [f32; 2], size: [f32; 2]| {
            let [x, y] = self.frame.at(at);
            (name, [x, y, size[0], size[1]])
        };
        if crate::window::glass() {
            if self.frame.minimized {
                return Vec::new();
            }
            let rows = Self::glass_rows().map(|(kind, _, corner)| boxed(format!("tab_{}", kind.name()), corner, [LOG_CARD[2], LOG_ROW]));
            let buttons = [("tab_all", LOG_ALL), ("tab_close", LOG_CLOSE)].map(|(name, [x, y, w, h])| boxed(name.to_owned(), [x, y], [w, h]));
            return rows.chain(buttons).collect();
        }
        let mut boxes: Vec<_> = self
            .rows()
            .map(|(row, kind)| boxed(format!("tab_{}", kind.name()), [8.0, TITLE_HEIGHT + row as f32 * SETTINGS_ROW], [SETTINGS_WIDTH - 26.0, SETTINGS_ROW]))
            .collect();
        for (name, (at, size)) in [("tab_all", SETTINGS_ALL), ("tab_scroll_up", self.arrow(false)), ("tab_scroll_down", self.arrow(true))] {
            boxes.push(boxed(name.to_owned(), at, size));
        }
        boxes
    }

    /// The Glass look. A kind's switch shows whether the tab has its lines.
    pub fn draw_glass<'a>(&self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, messages: &[String], tab: &Tab, pointer: [f32; 2]) {
        let at = |local: [f32; 2]| self.frame.at(local);
        let line = font.line_height();
        let name = tab.label.text(messages).trim().to_uppercase();
        let title = glass::fit_bold(font, &format!("{name} LOG SETTINGS"), 300.0);
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), GLASS_SETTINGS, &title, font.ui_bold_width(&title), self.frame.minimized, pointer);
        if self.frame.minimized {
            return;
        }
        glass.item_card.draw_corners(layer, at([0.0; 2]), GLASS_SETTINGS);
        // Which tab it's about, and how many kinds that shows.
        let [x, y, w, h] = LOG_META;
        glass.tech.row_bar.draw(layer, at([x, y]), [w, h]);
        let bubble = glass.log.icon(LogIcon::Bubble);
        let words = glass::fit_bold(font, &format!("TAB: {name}"), 260.0);
        glass.slot.draw(layer, at([x + 4.0, y + 3.0]), [font.ui_bold_width(&words).ceil() + 38.0, h - 6.0]);
        layer.sprites.push((bubble, at([x + 11.0, y + 5.0]), bubble.size));
        let middle = |top: f32, height: f32| top + ((height - line) * 0.5).floor();
        shadowed(layer, words, at([x + 32.0, middle(y, h)]), BLUE, true);
        let on = SETTINGS_KINDS.iter().filter(|kind| tab.kinds.contains(kind)).count();
        let words = format!("{on} / {} ENABLED", SETTINGS_KINDS.len());
        let color = if on == 0 { MUTED } else { BLUE };
        shadowed(layer, words.clone(), at([x + w - 12.0 - font.ui_bold_width(&words).ceil(), middle(y, h)]), color, true);

        let [x, y, w, h] = LOG_CARD;
        for (card, (heading, _)) in LOG_CARDS.iter().enumerate() {
            let x = x + card as f32 * LOG_CARD_PITCH;
            glass.tech.row_bar.draw(layer, at([x, y]), [w, h]);
            shadowed(layer, (*heading).to_owned(), at([x + 12.0, y + 8.0]), GOLD_TEXT, true);
            let from = x + 22.0 + font.ui_bold_width(heading).ceil();
            layer.sprites.push((&glass.log.rule, at([from, y + 15.0]), [x + w - 12.0 - from, 1.0]));
        }
        // The row under the pointer, while no other window is over it.
        let hit = self.hit(pointer);
        let lit = self.picked.filter(|kind| hit == Some(SettingsHit::Kind(*kind)));
        for (row, (kind, icon, [x, y])) in Self::glass_rows().enumerate() {
            let over = lit == Some(kind);
            if over {
                glass.slot_cyan.draw(layer, at([x + 3.0, y + 1.0]), [w - 6.0, LOG_ROW - 2.0]);
            } else if row % 8 > 0 && lit != Self::glass_rows().nth(row - 1).map(|(kind, ..)| kind) {
                layer.sprites.push((&glass.tech.line_slate, at([x + 12.0, y]), [w - 24.0, 1.0]));
            }
            let on = tab.kinds.contains(&kind);
            let icon = glass.log.icon(icon);
            layer.sprites.push((icon, at([x + 12.0, y + 9.0]), icon.size));
            let switch = [x + w - 12.0 - LOG_SWITCH[0], y + 8.0];
            let room = switch[0] - x - 42.0;
            let ink = if over { GOLD_TEXT } else { TEXT };
            let (label, note) = glass_label(kind, messages);
            let top = if note.is_empty() { middle(y, LOG_ROW) } else { y + 2.0 };
            shadowed(layer, glass::fit_text(&label, room, font), at([x + 36.0, top]), ink, false);
            if !note.is_empty() {
                shadowed(layer, glass::fit_text(note, room, font), at([x + 36.0, top + line]), MUTED, false);
            }
            layer.sprites.push((&glass.log.switch[usize::from(on)], at(switch), LOG_SWITCH));
            // The word is on the side the knob isn't.
            let word = if on { "ON" } else { "OFF" };
            let from = if on { switch[0] + 9.0 } else { switch[0] + 19.0 };
            shadowed(layer, word.to_owned(), at([from, middle(switch[1], LOG_SWITCH[1])]), if on { TEXT } else { MUTED }, false);
        }

        layer.sprites.push((&glass.tech.line_slate, at([16.0, LOG_FOOT]), [GLASS_SETTINGS[0] - 32.0, 1.0]));
        let [x, y, _, h] = LOG_ALL;
        let tick = &glass.tech.tick[usize::from(all_on(&tab.kinds))];
        layer.sprites.push((tick, at([x, y + ((h - tick.size[1]) * 0.5).floor()]), tick.size));
        shadowed(layer, "All".into(), at([x + 22.0, middle(y, h)]), if hit == Some(SettingsHit::All) { GOLD_TEXT } else { TEXT }, true);
        shadowed(layer, "Toggle all options".into(), at([x + 46.0, middle(y, h)]), MUTED, false);
        let [x, y, w, h] = LOG_CLOSE;
        glass::draw_label_button(layer, glass, font, at([x, y]), [w, h], "CLOSE", false, true, contains(at([x, y]), [w, h], pointer));
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, chrome: &'a Chrome, assets: &'a Assets, messages: &[String], tab: &Tab, pointer: [f32; 2]) {
        let at = |local: [f32; 2]| self.frame.at(local);
        let kinds = &tab.kinds;
        let title = format!("{} {}", tab.label.text(messages), messages.get(SETTINGS_TITLE).map_or("", |text| text.trim())).trim().to_owned();
        self.frame.draw_title(layer, chrome, &title, pointer);
        if self.frame.minimized {
            return;
        }
        // The body, the side strips (8 px pieces down each side), the line left of the rows, then the footer over
        // their lower ends.
        chrome.draw_body(layer, at([0.0, 0.0]), [SETTINGS_WIDTH, SETTINGS_HEIGHT]);
        let [left, right] = &assets.settings_sides;
        let [lefts, rights] = side_pieces(SETTINGS_HEIGHT);
        for (piece, x, top, count) in [(left, 0.0, 19.0, lefts), (right, SETTINGS_WIDTH - right.size[0], 17.0, rights)] {
            for step in 0..count {
                layer.sprites.push((piece, at([x, top + step as f32 * 8.0]), piece.size));
            }
        }
        let [x, y, width, height] = SETTINGS_LINE;
        layer.sprites.push((&assets.settings_line, at([x, y]), [width, height]));
        chrome.draw_footer(layer, at([0.0, SETTINGS_HEIGHT]), SETTINGS_WIDTH, SETTINGS_FOOTER);
        // Each row: the picked one's box, the on or off icon at x 27, its label at x 50.
        for (row, kind) in self.rows() {
            let y = SETTINGS_TOP + row as f32 * SETTINGS_ROW;
            if self.picked == Some(kind) {
                let [x, top, width, height] = ROW_BOX;
                layer.sprites.push((&assets.row_box, at([x, y + top]), [width, height]));
                layer.sprites.push((&chrome.white, at([x + 1.0, y + top + 1.0]), [width - 2.0, height - 2.0]));
            }
            let icon = &assets.shown_kind[usize::from(!kinds.contains(&kind))];
            layer.sprites.push((icon, at([27.0, y]), icon.size));
            layer.texts.push((kind.label(messages), at([50.0, y]), [0, 0, 0]));
        }
        for (down, mark) in [(false, "▲"), (true, "▼")] {
            layer.texts.push((
                mark.to_owned(),
                at(self.arrow(down).0),
                if (down && self.first + SETTINGS_SHOWN < SETTINGS_KINDS.len()) || (!down && self.first > 0) { [0, 0, 0] } else { [160; 3] },
            ));
        }
        let check = &assets.all_box[usize::from(all_on(kinds))];
        layer.sprites.push((check, at(SETTINGS_ALL.0), check.size));
        // ponytail: the box's label is ours.
        layer.texts.push(("All".into(), at([SETTINGS_ALL.0[0] + check.size[0] + 4.0, SETTINGS_ALL.0[1] - 1.0]), [0, 0, 0]));
    }
}

/// A kind's name in the Glass look, and a line under it: some of the data's names are too long for a row.
fn glass_label(kind: Kind, messages: &[String]) -> (String, &'static str) {
    match kind {
        // The data calls this one "Public", as the chat.
        Kind::General => ("System messages".into(), ""),
        Kind::Ally => ("Alliance Chat".into(), ""),
        Kind::GuildExp => ("Max repayment experience".into(), "When repaid EXP is at its most"),
        Kind::EquipProperties => ("Equipment attribute changes".into(), "When gear is put on or off"),
        _ => (kind.label(messages), ""),
    }
}

/// colorchip.bmp's pixel `at`, opaque, or `fallback` without the picture.
fn chip_color(chip: Option<&image::RgbaImage>, [x, y]: [u32; 2], fallback: [u8; 4]) -> [u8; 4] {
    chip.and_then(|chip| chip.get_pixel_checked(x, y)).map_or(fallback, |pixel| {
        let [red, green, blue, _] = pixel.0;
        [red, green, blue, 255]
    })
}

/// How many 8 px pieces of the left and right side strips the tab settings window draws at `height`: the left from
/// y 19, ⌈(h − 42) / 8⌉ of them, the right from y 17, ⌈(h − 38) / 8⌉.
fn side_pieces(height: f32) -> [usize; 2] {
    [42.0, 38.0].map(|less| ((height - less) / 8.0).ceil().max(0.0) as usize)
}

/// The "all on" box's press: all on, or all off when they were.
fn flip_all(kinds: &mut HashSet<Kind>) {
    if all_on(kinds) {
        kinds.clear();
    } else {
        kinds.extend(SETTINGS_KINDS.iter().chain(&[Kind::PartySearch]));
    }
}

/// Whether every option the window lists is on (the party search row too, which it hides).
fn all_on(kinds: &HashSet<Kind>) -> bool {
    SETTINGS_KINDS.iter().chain(&[Kind::PartySearch]).all(|kind| kinds.contains(kind))
}

/// The chat commands the client answers itself (the sound, party and emotion ones are elsewhere).
#[derive(Debug, PartialEq)]
pub enum Command {
    /// /h, /help, /ㅗ: the help lines.
    Help,
    /// /w, /who, /player: how many are online.
    Who,
    /// /where: the map and the player's cell.
    Where,
    /// /ex or /in and a name: block or allow that one's whispers.
    Whispers {
        name: String,
        allow: bool,
    },
    /// /ex alone: the names blocked.
    BlockList,
    /// /exall, /inall: block or allow everyone's whispers.
    AllWhispers {
        allow: bool,
    },
    /// /effect: effects off or on.
    Effect,
    /// /quake: camera shakes on or off.
    Quake,
    /// /mineffect: lighter effects on or off.
    MinEffect,
    /// /goldpc: the Gold PC Cafe points box shown or hidden.
    GoldPc,
    /// /fog: the map's depth fog on or off.
    Fog,
    /// /mable: Spirit Marble's spirits shown or hidden.
    Mable,
    /// /aura: the max-level aura in full or simplified; /aura2: none at all.
    Aura,
    AuraOff,
    /// /emo: the emotion list, open or closed.
    EmotionList,
    /// `/tip`: the Tip Box.
    TipBox,
    /// /emotion, /이모션: the emotion commands, a line each.
    EmotionHelp,
    /// /memo: where the player stands becomes a Warp Portal destination.
    Memo,
    /// /achievement: the achievement window, open or closed.
    Achievements,
    /// /noshift: a click on a player attacks without Shift, on or off.
    NoShift,
    /// /shopping, /sh: a shop's sign opens on one click (on) or only on a double click (off).
    Shopping,
    /// /loginout (/li): the guild notice and members' log-in lines on or off. /notalkmsg (/nm): others' public chat
    /// left out of the log (their balloons stay); /notalkmsg2 (/nm2): that and guild and clan chat.
    LoginOut,
    NoTalk,
    NoGuildTalk,
    /// /savechat: every tab's log written to a file.
    SaveChat,
    /// /emblem: guild and clan emblems next to hovered players' names, on or off.
    Emblem,
    /// /notrade, /nt: deal requests are refused at once, on or off.
    NoTrade,
    /// /camera: the camera sticks to the player instead of gliding after them, on or off.
    Camera,
    /// /zoom: the camera can go further out outdoors, on or off.
    Zoom,
    /// /noctrl, /nc: a click on a monster keeps attacking without Ctrl, on or off.
    NoCtrl,
    /// /skillfail, /sf: the red lines for some skill failures, on or off.
    SkillFail,
    /// /snap, /itemsnap, /skillsnap: the cursor jumps to the middle of a monster, of an item, or of a monster while
    /// aiming a skill; each on or off.
    Snap,
    ItemSnap,
    SkillSnap,
    /// /battlemode, /bm: battle mode. The chat line closes and letter keys are shortcuts.
    BattleMode,
    /// /battlechat: typed lines go to the battleground team, on or off.
    BattleChat,
    /// /dressroom: the dress room.
    DressRoom,
    /// /blacksmith, /alchemist, /taekwon, /pk: a ranking's top ten (0 to 3).
    Ranking(u16),
    /// /am, /automsg: the away message on (its box opens) or off.
    Away,
    /// /cashshop: the cash shop button shown or hidden.
    CashShop,
    /// /eqopen: whether others may see our equipment, flipped (as the equipment window's box).
    ShowEquipment,
    /// /miss: MISS over an attack that misses; /stateinfo: a status icon's description under the pointer; /minimap:
    /// the minimap's buttons; /monsterhp: monsters' HP bars. Each shown or hidden.
    Miss,
    StateInfo,
    MinimapButtons,
    MonsterHp,
    /// /q1: a right press also presses F9; /q2: the wheel presses F7 and F8. Each on or off.
    QuickSpell,
    QuickWheel,
    /// /window: windows dock to each other, or not.
    WindowDocking,
    /// /showname: the name style, type 1 or type 2 (only the switch and its line so far; issue #1599 has the look).
    ShowName,
    /// /set1, /set2, /set3 and /q3: each of these commands in turn, as if typed (so each flips and says its line).
    Bundle(&'static [&'static str]),
    /// /str+ N and the other stats: put N status points into `stat` (13 STR to 18 LUK).
    RaiseStat {
        stat: u16,
        amount: u8,
    },
    /// /pow+ N and the other traits: put N trait points into `stat` (219 POW to 224 CRT), N sent as 16 bits.
    RaiseTrait {
        stat: u16,
        amount: u16,
    },
    /// /battleground: the battleground queue, open or closed. The game opens it from elsewhere than the menu.
    // ponytail: the command's name is ours.
    BattleQueue,
    /// /q: leave the chat room we're in. /chat: the room maker, as Alt+C opens it.
    LeaveRoom,
    MakeRoom,
}

/// The trait raises, in their status ids' order (219 POW to 224 CRT).
const TRAIT_COMMANDS: [&str; 6] = ["/pow+", "/sta+", "/wis+", "/spl+", "/con+", "/crt+"];

/// Where a sent line goes, in the game's order.
#[derive(Debug, PartialEq)]
pub enum Goes {
    /// A name in the whisper box whispers any line that isn't a `/` command.
    Whisper,
    /// A `/` line is a command, never chat (an unknown one only prints "Invalid Command").
    Command,
    /// With `/battlechat` on, every chat line goes to the battleground team.
    Team,
    /// Otherwise chat: public, party, guild or clan by the send-to group and the line's prefix.
    Chat,
}

/// Where `text` goes with `whisper_to` in the name box and `/battlechat` on or off.
pub fn goes(text: &str, whisper_to: &str, battle_chat: bool) -> Goes {
    if text.starts_with('/') {
        Goes::Command
    } else if !whisper_to.is_empty() {
        Goes::Whisper
    } else if battle_chat {
        Goes::Team
    } else {
        Goes::Chat
    }
}

/// The commands that sit down or stand up (all toggle, like Insert).
pub const SIT_COMMANDS: [&str; 8] = ["/sit", "/stand", "/앉기", "/서기", "/dkswrl", "/tjrl", "/냣", "/ㄴㅅ뭉"];

/// Whether /notalkmsg or /notalkmsg2 keeps a public line out of the log: someone else's plain chat (0x008d), not our
/// own and not an NPC's coloured line.
pub fn talk_hidden(from_other: bool, colored: bool, no_talk: bool, no_guild_talk: bool) -> bool {
    from_other && !colored && (no_talk || no_guild_talk)
}

/// Where /savechat writes, next to the client.
pub const SAVE_FOLDER: &str = "Chat";

/// `folder/Chat_<name>.txt`, or the first of `Chat_<name>_001.txt`, `_002`, ... not taken.
fn free_log_path(folder: &Path, name: &str) -> PathBuf {
    let safe: String = name.chars().filter(|character| !matches!(character, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    std::iter::once(folder.join(format!("Chat_{safe}.txt")))
        .chain((1..).map(|n| folder.join(format!("Chat_{safe}_{n:03}.txt"))))
        .find(|path| !path.exists())
        .unwrap_or_default()
}

/// A typed line as the game matches commands: a `/` line's first word lower-cased (ASCII letters only), so `/WHO` is
/// `/who`. Any other line comes back as it is.
pub fn lower_command(text: &str) -> String {
    let end = if text.starts_with('/') { text.find(' ').unwrap_or(text.len()) } else { 0 };
    text[..end].to_ascii_lowercase() + &text[end..]
}

/// A line's first word (up to a space): what a command without an argument matches on, the words after it ignored.
pub fn first_word(text: &str) -> &str {
    text.split(' ').next().unwrap_or_default()
}

/// The argument of a command that takes one word (`/organize name`): the line is one of `commands` and exactly one
/// word more; any other count is not that command.
pub fn one_word<'a>(text: &'a str, commands: &[&str]) -> Option<&'a str> {
    let mut words = text.split(' ').filter(|word| !word.is_empty());
    match (words.next(), words.next(), words.next()) {
        (Some(command), Some(word), None) if commands.contains(&command) => Some(word),
        _ => None,
    }
}

/// The argument of a command that takes the rest of the line (`/cl text`): what follows `command` and its spaces, when
/// there is something.
pub fn rest<'a>(text: &'a str, command: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(command)?.strip_prefix(' ')?.trim_start_matches(' ');
    (!rest.is_empty()).then_some(rest)
}

/// What /emotion prints, a line each: msg 605, then the commands in msgs 548 and 555–573, 772–783.
pub fn emotion_help() -> impl Iterator<Item = usize> {
    [605, 548].into_iter().chain(555..=573).chain(772..=783)
}

/// An option command's lines (msg ids) for turning on and off, by the command's name.
pub fn option_lines(name: &str) -> Option<[usize; 2]> {
    Some(match name {
        "notrade" => [805, 806],
        "shopping" => [1108, 1109],
        "noshift" => [701, 702],
        "loginout" => [1044, 1045],
        "notalkmsg" => [734, 733],
        "notalkmsg2" => [909, 908],
        "snap" => [271, 272],
        "skillsnap" => [273, 274],
        "itemsnap" => [276, 277],
        "fog" => [4218, 4219],
        "mable" => [3451, 3452],
        "emblem" => [4220, 4221],
        "effect" => [23, 24],
        "quake" => [2805, 2806],
        "camera" => [319, 320],
        "zoom" => [3511, 3512],
        "noctrl" => [717, 718],
        "skillfail" => [730, 731],
        "aura2" => [2994, 2995],
        "mineffect" => [687, 688],
        "miss" => [317, 318],
        "stateinfo" => [1702, 1703],
        "minimap" => [2862, 2863],
        "monsterhp" => [2180, 2181],
        "q1" => [765, 766],
        "q2" => [768, 769],
        "window" => [850, 851],
        "showname" => [722, 723],
        _ => return None,
    })
}

/// An option command's line for `on`: its message, or "name: On" / "name: Off" where the data has none.
pub fn option_text(messages: &[String], name: &str, on: bool) -> String {
    option_lines(name)
        .and_then(|lines| messages.get(lines[usize::from(!on)]))
        .filter(|line| !line.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("{name}: {}", if on { "On" } else { "Off" }))
}

/// /where's line: "Display name(mapname) : x, y", the map's own name when it has no display name.
pub fn where_line(display: &str, map: &str, [x, y]: [i32; 2]) -> String {
    format!("{}({map}) : {x}, {y}", if display.is_empty() { map } else { display })
}

/// The command typed, if `text` is one; a name is the rest of the line, quotes taken off.
pub fn command(text: &str) -> Option<Command> {
    let (command, name) = text.split_once(' ').map_or((text, ""), |(command, rest)| (command, rest.trim().trim_matches('"')));
    Some(match command {
        "/h" | "/help" | "/ㅗ" => Command::Help,
        "/w" | "/who" | "/player" => Command::Who,
        "/where" => Command::Where,
        "/ex" | "/차단" if name.is_empty() => Command::BlockList,
        // The name is the rest of the line as typed, quotes and spaces kept.
        "/ex" | "/in" | "/차단" | "/해제" if !name.is_empty() => {
            Command::Whispers { name: rest(text, command).unwrap_or_default().to_owned(), allow: matches!(command, "/in" | "/해제") }
        }
        "/exall" | "/차단전부" => Command::AllWhispers { allow: false },
        "/inall" | "/해제전부" => Command::AllWhispers { allow: true },
        "/effect" => Command::Effect,
        "/quake" => Command::Quake,
        "/mineffect" => Command::MinEffect,
        "/fog" => Command::Fog,
        "/mable" => Command::Mable,
        "/aura" => Command::Aura,
        "/aura2" => Command::AuraOff,
        "/emo" => Command::EmotionList,
        "/tip" => Command::TipBox,
        "/emotion" | "/이모션" => Command::EmotionHelp,
        "/achievement" => Command::Achievements,
        "/memo" => Command::Memo,
        "/noshift" => Command::NoShift,
        "/shopping" | "/sh" => Command::Shopping,
        "/loginout" | "/li" => Command::LoginOut,
        "/notalkmsg" | "/nm" => Command::NoTalk,
        "/notalkmsg2" | "/nm2" => Command::NoGuildTalk,
        "/savechat" | "/갈무리" | "/rkfanfl" => Command::SaveChat,
        "/emblem" => Command::Emblem,
        "/goldpc" => Command::GoldPc,
        "/notrade" | "/nt" => Command::NoTrade,
        "/noctrl" | "/nc" => Command::NoCtrl,
        "/skillfail" | "/sf" => Command::SkillFail,
        "/snap" => Command::Snap,
        "/itemsnap" => Command::ItemSnap,
        "/skillsnap" => Command::SkillSnap,
        "/camera" => Command::Camera,
        "/zoom" => Command::Zoom,
        "/battlemode" | "/bm" => Command::BattleMode,
        "/battlechat" => Command::BattleChat,
        "/dressroom" => Command::DressRoom,
        "/blacksmith" => Command::Ranking(0),
        "/alchemist" => Command::Ranking(1),
        "/taekwon" => Command::Ranking(2),
        // Only the bare /pk: /pk on and /pk off are another command.
        "/pk" if name.is_empty() => Command::Ranking(3),
        "/am" | "/automsg" | "/자동응답" => Command::Away,
        "/cashshop" => Command::CashShop,
        "/eqopen" | "/장비공개" | "/wkdqlrhdro" => Command::ShowEquipment,
        "/miss" => Command::Miss,
        "/stateinfo" | "/상태정보" => Command::StateInfo,
        "/minimap" => Command::MinimapButtons,
        "/monsterhp" | "/ㅡㅐㅜㄴㅅㄷ고ㅔ" => Command::MonsterHp,
        "/q1" | "/quickspell" => Command::QuickSpell,
        "/q2" | "/quickspell2" => Command::QuickWheel,
        "/window" | "/wi" => Command::WindowDocking,
        "/showname" | "/이름표시" => Command::ShowName,
        "/set1" => Command::Bundle(&["/skillfail", "/showname", "/noctrl", "/window"]),
        "/set2" => Command::Bundle(&["/skillfail", "/showname", "/noctrl", "/q1", "/q2", "/window"]),
        "/set3" => Command::Bundle(&["/skillfail", "/showname", "/noctrl", "/window", "/loginout", "/bm", "/shopping"]),
        "/q3" => Command::Bundle(&["/q1", "/q2"]),
        // A number must follow (only its leading digits count, the low byte is sent); alone it isn't the command.
        "/str+" | "/agi+" | "/vit+" | "/int+" | "/dex+" | "/luk+" if !name.is_empty() => {
            let stat = ["/str+", "/agi+", "/vit+", "/int+", "/dex+", "/luk+"].iter().position(|each| *each == command).unwrap_or(0) as u16 + 13;
            let digits: String = first_word(name).chars().take_while(char::is_ascii_digit).collect();
            Command::RaiseStat { stat, amount: digits.parse::<u64>().map_or(0, |amount| amount as u8) }
        }
        "/pow+" | "/sta+" | "/wis+" | "/spl+" | "/con+" | "/crt+" if !name.is_empty() => {
            let stat = TRAIT_COMMANDS.iter().position(|each| *each == command).unwrap_or(0) as u16 + 219;
            let digits: String = first_word(name).chars().take_while(char::is_ascii_digit).collect();
            Command::RaiseTrait { stat, amount: digits.parse::<u64>().map_or(0, |amount| amount as u16) }
        }
        "/battleground" => Command::BattleQueue,
        "/q" | "/ㅂ" => Command::LeaveRoom,
        "/chat" | "/채팅방" | "/coxldqkd" | "/촘ㅅ" => Command::MakeRoom,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chat with the default tabs (not the saved ones), measured at 6 px a character with "Public" and "Battle".
    fn fresh() -> Chat {
        let mut chat = Chat::with_tabs(default_tabs());
        chat.measure_tabs(&labels(), &six_px);
        chat
    }

    fn six_px(text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }

    fn no_name(_: &ItemLink) -> String {
        String::new()
    }

    fn labels() -> Vec<String> {
        let mut messages = vec![String::new(); 1300];
        messages[1291] = "Public".into();
        messages[1292] = "Battle".into();
        messages
    }

    fn middle_of(chat: &Chat, name: &str) -> [f32; 2] {
        let [x, y, w, h] = chat.button_boxes().into_iter().find(|(box_name, _)| *box_name == name).unwrap_or_else(|| panic!("{name}")).1;
        [x + w / 2.0, y + h / 2.0]
    }

    fn top(chat: &Chat) -> f32 {
        chat.at([0.0, 0.0])[1]
    }

    #[test]
    fn puts_an_emotion_command_in_the_message_box() {
        let mut chat = fresh();
        chat.input = "typed".into();
        chat.naming = true;
        chat.put_input("/ho");
        // The text is replaced, the message box has the caret, at its end.
        assert_eq!((chat.input.as_str(), chat.focus()), ("/ho", "message"));
        chat.type_text(" hi");
        assert_eq!(chat.input, "/ho hi");
    }

    #[test]
    fn sends_a_macro_line_without_touching_the_bar() {
        let mut chat = fresh();
        chat.input = "earlier".into();
        chat.sent("earlier");
        chat.input = "draft".into();
        chat.whisper = "Friend".into();
        let held = chat.macro_line("hello".into());
        assert_eq!((chat.input.as_str(), chat.whisper.as_str()), ("hello", ""));
        chat.sent("hello");
        chat.put_back(held);
        assert_eq!((chat.input.as_str(), chat.whisper.as_str()), ("draft", "Friend"));
        // Up recalls what was typed, not the macro.
        chat.recall(true);
        assert_eq!(chat.input, "earlier");
    }

    #[test]
    fn lets_presses_through_the_log() {
        let chat = fresh();
        let log_top = screen()[1] - 96.0 + LOG_BOX[1];
        // The log's lines: the window has them, the world too.
        assert!(chat.contains([300.0, log_top + 10.0]) && !chat.blocks([300.0, log_top + 10.0]));
        // The input bar and the tabs are the window's alone.
        assert!(chat.blocks([300.0, screen()[1] - 10.0]) && chat.blocks([20.0, top(&chat) + 5.0]));
        assert!(!chat.contains([700.0, log_top + 10.0]) && !chat.blocks([700.0, log_top + 10.0]));
    }

    #[test]
    fn steps_through_six_sizes() {
        assert_eq!([0, 1, 4, 7, 10, 13, 2, 3, 15].map(next_step), [1, 4, 7, 10, 13, 0, 4, 7, 0]);
        assert_eq!([60.0, 72.0, 96.0, 292.0, 400.0].map(step_for), [0, 1, 2, 15, 15]);
        assert_eq!([height(0), height(1), height(15)], [24.0, 96.0, 292.0]);
        let mut chat = fresh();
        let mut heights = Vec::new();
        for _ in 0..7 {
            heights.push((chat.height(), rows(chat.step()), top(&chat)));
            chat.cycle_size();
        }
        let tall = [96.0, 138.0, 180.0, 222.0, 264.0, 24.0, 96.0];
        assert_eq!(heights.iter().map(|&(height, ..)| height).collect::<Vec<_>>(), tall);
        assert_eq!(heights.iter().map(|&(_, rows, _)| rows).collect::<Vec<_>>(), [3, 6, 9, 12, 15, 0, 3]);
        // The bottom edge stays put.
        assert!(heights.iter().all(|&(height, _, top)| top + height == screen()[1]));
        // The input bar alone: no log to let presses through.
        let mut alone = fresh();
        (0..5).for_each(|_| alone.cycle_size());
        assert_eq!(alone.height(), 24.0);
        assert!(alone.blocks([300.0, screen()[1] - 10.0]) && !alone.contains([300.0, screen()[1] - 30.0]));
    }

    #[test]
    fn puts_lines_14_apart() {
        assert_eq!([line_at(0), line_at(1), line_at(2)], [[7.0, 21.0], [7.0, 35.0], [7.0, 49.0]]);
        // The last of 15 lines still ends inside the 220-tall box of the 264 window.
        assert!(line_at(14)[1] + LINE <= LOG_BOX[1] + height(13) - LOG_UNDER);
    }

    #[test]
    fn places_the_input_bar_controls() {
        let h = 96.0;
        let bar = h - INPUT_HEIGHT;
        let local = |offset: [f32; 2]| [offset[0], bar + offset[1]];
        assert_eq!((local(NAME_BOX.0), NAME_BOX.1), ([6.0, h - 20.0], [90.0, 16.0]));
        assert_eq!(local(LIST_BUTTON), [97.0, h - 21.0]);
        assert_eq!((local(MESSAGE_BOX.0), MESSAGE_BOX.1), ([110.0, h - 20.0], [460.0, 16.0]));
        assert_eq!([local(SEND_TO_BUTTON), local(SIZE_BUTTON)], [[572.0, h - 17.0], [586.0, h - 17.0]]);
        // The boxes take the caret, the size button the size, the receiving group turns.
        let mut chat = fresh();
        chat.click([50.0, screen()[1] - 12.0]);
        assert!(chat.naming);
        assert_eq!(chat.focus(), "name");
        chat.click([300.0, screen()[1] - 12.0]);
        assert!(!chat.naming);
        assert_eq!(chat.focus(), "message");
        // Its tooltip sits 20 px over the button's corner.
        let send_to = chat.button_boxes().into_iter().find(|(name, _)| *name == "chat_send_to").unwrap().1;
        assert_eq!(chat.tooltip([576.0, screen()[1] - 12.0]), Some((3188, [send_to[0], send_to[1] - 20.0])));
        chat.click([576.0, screen()[1] - 12.0]);
        assert!(chat.groups_open);
        chat.click([590.0, screen()[1] - 12.0]);
        assert_eq!(chat.height(), 138.0);
        assert!(!chat.groups_open, "a click elsewhere closes the list");
    }

    #[test]
    fn picks_where_lines_go() {
        let mut chat = fresh();
        let row = |chat: &Chat, name: &str| {
            let [x, y, w, h] = chat.list_boxes().into_iter().find(|(box_name, _)| box_name == name).unwrap_or_else(|| panic!("{name}")).1;
            [x + w / 2.0, y + h / 2.0]
        };
        // The button drops the four groups at the window's right, over the input bar.
        chat.click(middle_of(&chat, "chat_send_to"));
        let names: Vec<String> = chat.list_boxes().into_iter().skip(1).map(|(name, _)| name).collect();
        assert_eq!(names, ["send_to:Public", "send_to:Party", "send_to:Guild", "send_to:Clan"]);
        let [x, y, w, h] = chat.group_box(3);
        assert_eq!([x, x + w, y + h], [WIDTH - 114.0, WIDTH - 2.0, screen()[1] - INPUT_HEIGHT + 1.0]);
        // Picking one sets it, colours the message box, and closes the list; Clan keeps the colour before it.
        chat.click(row(&chat, "send_to:Party"));
        assert_eq!((chat.send_to, chat.ink, chat.groups_open), (SendTo::Party, [128, 0, 128], false));
        chat.click(middle_of(&chat, "chat_send_to"));
        chat.click(row(&chat, "send_to:Clan"));
        assert_eq!((chat.send_to, chat.ink), (SendTo::Clan, [128, 0, 128]));
        chat.click(middle_of(&chat, "chat_send_to"));
        chat.click(row(&chat, "send_to:Guild"));
        assert_eq!(chat.ink, [0, 128, 128]);
        // Where a line goes: in a party, a guild and a clan ...
        let all = [true; 3];
        let go = |group, text, party_key, guild_key| route(group, text, party_key, guild_key, all);
        assert_eq!(go(SendTo::Public, "hi", false, false), Some((Route::Public, "hi")));
        assert_eq!(go(SendTo::Public, "%hi", false, false), Some((Route::Party, "hi")));
        assert_eq!(go(SendTo::Public, "$hi", false, false), Some((Route::Guild, "hi")));
        assert_eq!(go(SendTo::Public, "hi", true, false), Some((Route::Party, "hi")));
        assert_eq!(go(SendTo::Public, "hi", false, true), Some((Route::Guild, "hi")));
        // ... the Party group sends plain lines to the party, and its own mark or Ctrl to everyone.
        assert_eq!(go(SendTo::Party, "hi", false, false), Some((Route::Party, "hi")));
        assert_eq!(go(SendTo::Party, "%hi", false, false), Some((Route::Public, "hi")));
        assert_eq!(go(SendTo::Party, "hi", true, false), Some((Route::Public, "hi")));
        assert_eq!(go(SendTo::Party, "$hi", false, false), Some((Route::Guild, "hi")));
        assert_eq!(go(SendTo::Guild, "hi", false, false), Some((Route::Guild, "hi")));
        assert_eq!(go(SendTo::Guild, "$hi", false, false), Some((Route::Public, "hi")));
        assert_eq!(go(SendTo::Guild, "hi", false, true), Some((Route::Public, "hi")));
        assert_eq!(go(SendTo::Clan, "hi", false, false), Some((Route::Clan, "hi")));
        assert_eq!(go(SendTo::Clan, "%hi", false, false), Some((Route::Party, "hi")));
        // Out of a party, guild or clan their group's plain lines go to everyone; a lone mark sends nothing.
        let alone = |group, text| route(group, text, false, false, [false; 3]);
        assert_eq!([SendTo::Party, SendTo::Guild, SendTo::Clan].map(|group| alone(group, "hi")), [Some((Route::Public, "hi")); 3]);
        assert_eq!(alone(SendTo::Public, "%hi"), Some((Route::Public, "hi")));
        assert_eq!([alone(SendTo::Public, "%"), alone(SendTo::Party, "$")], [None, None]);
    }

    #[test]
    fn recent_names_fill_the_whisper_box() {
        let mut chat = fresh();
        let middle = |chat: &Chat, name: &str| {
            let [x, y, w, h] = chat.list_boxes().into_iter().find(|(box_name, _)| box_name == name).unwrap().1;
            [x + w / 2.0, y + h / 2.0]
        };
        // An empty list says so.
        assert_eq!(chat.click(middle(&chat, "whisper_list")), Some(Said::Line(NO_WHISPER_LIST)));
        assert!(!chat.list_open);
        // Names go at the end, once each; a received whisper doesn't fill the box.
        chat.whispered_by("Drops");
        chat.note_recent("Poring");
        chat.note_recent("drops");
        assert_eq!(chat.recent, ["Drops", "Poring"]);
        assert_eq!(chat.whisper, "");
        assert_eq!(chat.click(middle(&chat, "whisper_list")), None);
        assert!(chat.list_open);
        let names: Vec<String> = chat.list_boxes().into_iter().skip(1).map(|(name, _)| name).collect();
        assert_eq!(names, ["recent:Drops", "recent:Poring", "recent:"]);
        // 112 wide, its bottom one pixel over the input bar's top, at x 1.
        let [x, y, w, h] = chat.row_box(2);
        assert_eq!([x, y + h, w], [1.0, screen()[1] - INPUT_HEIGHT + 1.0, 112.0]);
        chat.click(middle(&chat, "recent:Poring"));
        assert_eq!(chat.whisper, "Poring");
        assert!(!chat.list_open);
        // The blank row empties the box; at most five rows, the newest.
        chat.click(middle(&chat, "whisper_list"));
        chat.click(middle(&chat, "recent:"));
        assert_eq!(chat.whisper, "");
        (0..6).for_each(|index| chat.note_recent(&format!("N{index}")));
        chat.click(middle(&chat, "whisper_list"));
        assert_eq!(chat.list_entries(), ["N2", "N3", "N4", "N5", ""]);
        // The wheel over it scrolls a row a notch, up to the first name, down to the blank row.
        let over = middle(&chat, "recent:N3");
        assert!(chat.wheel(over, -3));
        assert_eq!(chat.list_entries(), ["N1", "N2", "N3", "N4", "N5"]);
        (0..20).for_each(|_| _ = chat.wheel(over, -3));
        assert_eq!(chat.list_entries(), ["Drops", "Poring", "N0", "N1", "N2"]);
        (0..20).for_each(|_| _ = chat.wheel(over, 3));
        assert_eq!(chat.list_entries(), ["N2", "N3", "N4", "N5", ""]);
        // Reopened, it shows the newest again.
        chat.wheel(over, -3);
        chat.click(middle(&chat, "whisper_list"));
        chat.click(middle(&chat, "whisper_list"));
        assert_eq!(chat.list_entries(), ["N2", "N3", "N4", "N5", ""]);
        chat.click(middle(&chat, "whisper_list"));
        // A whisper brings back a hidden window and a log down to the bar.
        chat.hidden = true;
        chat.size = 0;
        chat.whispered_by("Drops");
        assert!(!chat.hidden && chat.size == 1);
    }

    #[test]
    fn cuts_wraps_and_keeps_240_lines() {
        // Pieces of at most 94 bytes, at a space where there is one.
        let long = format!("{} {}", "a".repeat(90), "b".repeat(20));
        assert_eq!(pieces(&long), ["a".repeat(90), "b".repeat(20)]);
        assert_eq!(pieces(&"c".repeat(100)), ["c".repeat(94), "c".repeat(6)]);
        // A Hangul letter is two bytes of the 94: 47 to a piece.
        assert_eq!(pieces(&"가".repeat(50)).iter().map(|piece| piece.chars().count()).collect::<Vec<_>>(), [47, 3]);
        // Thai is cut between letters, a mark staying on its letter, not sent down whole after the last space.
        let thai = pieces(&format!("abc {}", "นี่".repeat(40)));
        assert!(thai[0].len() > "abc".len() && thai.iter().all(|piece| !piece.starts_with(rustnarok_client::text::is_thai_mark)), "{thai:?}");
        let link = format!("{} <ITEM>Apple<INFO>512</INFO></ITEM>", "x".repeat(100));
        assert_eq!(pieces(&link).len(), 1);
        // Wrapped at 576 px: 6 px a character here, so 96 to a row.
        let measure = |text: &str| text.chars().count() as f32 * 6.0;
        let words = vec!["word"; 30].join(" ");
        let rows = wrap(&words, WRAP_WIDTH, &measure);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| measure(row) <= WRAP_WIDTH && !row.starts_with(' ')));
        // 240 lines fill a log; the next drops the oldest 120, so 300 leave 180, from line 120.
        let mut chat = fresh();
        for line in 0..240 {
            chat.push(format!("line {line}"), PUBLIC);
        }
        chat.layout(&measure, &no_name);
        assert_eq!(chat.tab_lines(0).len(), MOST_LINES);
        for line in 240..300 {
            chat.push(format!("line {line}"), PUBLIC);
        }
        chat.layout(&measure, &no_name);
        let tab = chat.tab_lines(0);
        assert_eq!((tab.len(), tab[0].0.as_str()), (180, "line 120"));
        // A 120-byte line takes two rows (cut at 94 bytes).
        chat.push("z ".repeat(60), PUBLIC);
        chat.layout(&measure, &no_name);
        assert_eq!(chat.tab_lines(0).len(), 182);
        assert_eq!(chat.tab_lines(0).last().unwrap().0, "z ".repeat(13));
    }

    #[test]
    fn fills_from_the_top_and_names_speakers() {
        let mut chat = fresh();
        chat.push("Bob : hi".into(), PUBLIC);
        chat.push_kind("( From Ann ) : psst".into(), [0xFF, 0xFF, 0x00], Kind::Whisper);
        chat.layout(&|text: &str| text.len() as f32, &no_name);
        assert_eq!(chat.tabs[0].shown_range(chat.log_box()), (0, 2));
        // The first row sits at the top of the log, the second under it.
        let rows: Vec<[f32; 2]> = (0..3)
            .map(|index| {
                let [x, y] = chat.at(line_at(index));
                [x + 4.0, y + 4.0]
            })
            .collect();
        let row = |index: usize| rows[index];
        assert_eq!(chat.speaker_at(row(0)), Some("Bob"));
        assert_eq!(chat.speaker_at(row(1)), None, "a whisper names no speaker");
        assert_eq!(chat.speaker_at(row(2)), None, "an empty row");
        assert_eq!(chat.log_click(row(0), "Me"), None);
        assert_eq!(chat.log_click(row(0), "Me").as_deref(), Some("Bob"));
        // Our own name as the speaker (our party, guild or clan line) fills nothing.
        assert_eq!(chat.log_click(row(0), "Bob"), None);
        assert_eq!(chat.log_click(row(0), "Bob"), None);
        chat.whisper_to("Bob");
        assert_eq!((chat.whisper.as_str(), chat.recent.as_slice()), ("Bob", ["Bob".to_owned()].as_slice()));
        assert_eq!([speaker("Leader : party", Kind::Party), speaker("You used Bash.", Kind::General)], [Some("Leader".into()), None]);
        assert_eq!(speaker(&format!("{} : long", "n".repeat(24)), Kind::Public), None);
        // Counted in the code page, not in UTF-8: ten Thai letters are 30 bytes of UTF-8 but fewer than 24 here.
        assert_eq!(speaker("สวัสดีครับ : hi", Kind::Public).as_deref(), Some("สวัสดีครับ"));
    }

    #[test]
    fn broadcasts_go_by_their_prefix() {
        use rustnarok_client::net::BroadcastKind;
        assert_eq!(broadcast_kind(&BroadcastKind::Woe), Kind::Woe);
        assert_eq!(broadcast_kind(&BroadcastKind::Speaker("Bob".into())), Kind::General);
        assert_eq!(broadcast_kind(&BroadcastKind::Normal), Kind::Broadcast);
        // A WoE line skips the tabs without its option (both default tabs); a plain broadcast is in every tab.
        let mut chat = fresh();
        chat.push_kind("The castle is taken".into(), [255, 255, 0], Kind::Woe);
        chat.push_kind("Server notice".into(), [255, 255, 0], Kind::Broadcast);
        chat.layout(&|text: &str| text.len() as f32, &no_name);
        let texts = |tab: usize| chat.tab_lines(tab).iter().map(|row| row.0.clone()).collect::<Vec<_>>();
        assert_eq!((texts(0), texts(1)), (vec!["Server notice".to_owned()], vec!["Server notice".to_owned()]));
    }

    #[test]
    fn a_hidden_chat_wakes_up() {
        let mut chat = fresh();
        chat.hidden = true;
        chat.set_step(0);
        chat.wake();
        assert!(!chat.hidden && chat.size == 1);
    }

    #[test]
    fn picks_tabs_and_routes_lines_by_kind() {
        let mut chat = fresh();
        let strip = top(&chat) + 8.0;
        // "Public" and "Battle" are 36 px here: tabs 46 wide from x 3.
        assert_eq!([chat.hit([20.0, strip]), chat.hit([70.0, strip]), chat.hit([400.0, strip])], [Some(Hit::Tab(0)), Some(Hit::Tab(1)), Some(Hit::TopRow)]);
        assert_eq!([chat.tab_corner(1), chat.tab_corner(2)], [[49.0, 0.0], [95.0, 0.0]]);
        chat.push("Poring : hi".into(), PUBLIC);
        chat.push("Leader : party".into(), PARTY);
        chat.push_kind("( From A ) : psst".into(), [0xFF, 0xFF, 0x00], Kind::Whisper);
        chat.push("You used Bash.".into(), SKILL_MESSAGE);
        chat.push_kind("Poring hits you".into(), [0xFF, 0xFF, 0x00], Kind::Battle);
        let texts = |chat: &Chat, tab: usize| chat.tab_lines(tab).iter().map(|(text, ..)| text.clone()).collect::<Vec<_>>();
        // Tab 1 has the first 14 categories (a skill failure is one), tab 2 nothing until a category is ticked.
        assert_eq!(texts(&chat, 0), ["Poring : hi", "Leader : party", "( From A ) : psst", "You used Bash."]);
        assert!(texts(&chat, 1).is_empty());
        // Battle ticked there: the battle lines from then on.
        chat.tabs[1].kinds.insert(Kind::Battle);
        chat.push_kind("Poring hits you again".into(), [0xFF, 0xFF, 0x00], Kind::Battle);
        assert_eq!(texts(&chat, 1), ["Poring hits you again"]);
        chat.click([70.0, strip]);
        assert_eq!(chat.tab, 1);
        // Party unticked for Public: new party lines stay out of its log.
        chat.tabs[0].kinds.remove(&Kind::Party);
        chat.push("Leader : again".into(), PARTY);
        assert_eq!(texts(&chat, 0), ["Poring : hi", "Leader : party", "( From A ) : psst", "You used Bash."]);
        // Ticked for Battle: it gets them.
        chat.tabs[1].kinds.insert(Kind::Party);
        chat.push("Leader : third".into(), PARTY);
        assert_eq!(texts(&chat, 1).last().map(String::as_str), Some("Leader : third"));
    }

    #[test]
    fn words_the_battle_messages() {
        let mut messages = vec![String::new(); 1700];
        messages[crate::BATTLE_ON_YOU] = " [%s] inflicts '%d' damage points on you.".into();
        messages[crate::BATTLE_ATTACKED_BY] = " [%s] attacked by [%s] with '%d' damage points.".into();
        messages[crate::BATTLE_RECEIVES] = " [%s] receives '%d' damage points.".into();
        messages[crate::BATTLE_ATTACKS] = " [%s] attacks [%s] with '%d' damage points.".into();
        let line = |source: (Role, &str), target: (Role, &str), amount| battle_line(&messages, source, target, amount);
        let (me, ann, poring) = ((Role::Me, "Me"), (Role::Party, "Ann"), (Role::Other, "Poring"));
        assert_eq!(line(poring, me, 12), Some((" [Poring] inflicts '12' damage points on you.".into(), BATTLE_OWN, Kind::Battle)));
        assert_eq!(line(me, poring, 40), Some((" [Poring] receives '40' damage points.".into(), BATTLE_OWN, Kind::Battle)));
        assert_eq!(line(poring, ann, 7), Some((" [Ann] attacked by [Poring] with '7' damage points.".into(), PARTY, Kind::PartyBattle)));
        assert_eq!(line(ann, poring, 9), Some((" [Ann] attacks [Poring] with '9' damage points.".into(), PARTY, Kind::PartyBattle)));
        // Neither of us, a miss, and a party member hitting us all work out as the player's own.
        assert_eq!([line(poring, (Role::Other, "Drops"), 5), line(poring, me, 0), line(poring, me, -1)], [None, None, None]);
        assert_eq!(line(ann, me, 3).map(|line| line.2), Some(Kind::Battle));
    }

    #[test]
    fn shows_broadcasts_and_red_errors_in_every_tab() {
        let mut chat = fresh();
        chat.tabs[0].kinds.clear();
        chat.push_kind("Server: hello".into(), [0xFF, 0xFF, 0x00], Kind::Broadcast);
        chat.push("Cannot do that".into(), ERROR_RED);
        chat.push("Notice".into(), [0xFF, 0xFF, 0x64]);
        let texts = |chat: &Chat, tab: usize| chat.tab_lines(tab).iter().map(|(text, ..)| text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&chat, 0), ["Server: hello", "Cannot do that"]);
        assert_eq!(texts(&chat, 1), ["Server: hello", "Cannot do that"]);
        // Our own chat is public chat for the tabs.
        chat.tabs[0].kinds.insert(Kind::Public);
        chat.push("Me : hi".into(), OWN);
        assert_eq!(texts(&chat, 0).last().map(String::as_str), Some("Me : hi"));
    }

    #[test]
    fn has_an_mcp_tab_only_when_added() {
        let mut chat = fresh();
        let strip = top(&chat) + 8.0;
        let texts = |chat: &Chat, tab: usize| chat.tab_lines(tab).iter().map(|(text, ..)| text.clone()).collect::<Vec<_>>();
        // Without it the third tab's place is the strip, and an MCP line shows nowhere.
        assert_eq!(chat.hit([250.0, strip]), Some(Hit::TopRow));
        chat.push_kind("click (1, 2)".into(), [200, 170, 255], Kind::Mcp);
        assert!(chat.tabs.iter().all(|tab| texts(&chat, chat.tabs.iter().position(|other| other == tab).unwrap()).is_empty()));
        chat.add_mcp_tab();
        chat.add_mcp_tab();
        assert_eq!(chat.tabs.len(), 3);
        chat.measure_tabs(&labels(), &six_px);
        assert_eq!(chat.hit([110.0, strip]), Some(Hit::Tab(2)));
        assert!(chat.button_boxes().iter().any(|(name, _)| *name == "chat_tab_2"));
        // Its lines go to it alone, and nothing else goes to it.
        chat.push_kind("click (1, 2)".into(), [200, 170, 255], Kind::Mcp);
        chat.push("Poring : hi".into(), PUBLIC);
        assert_eq!(texts(&chat, 2), ["click (1, 2)"]);
        assert_eq!(texts(&chat, 0), ["Poring : hi"]);
        assert_eq!(texts(&chat, 1), Vec::<String>::new());
        // Picking it: it has no tab settings, and it isn't saved.
        chat.click([110.0, strip]);
        assert_eq!(chat.tab, 2);
        assert!(chat.on_mcp_tab());
        chat.click(middle_of(&chat, "chat_options"));
        assert!(chat.settings.is_none());
        assert_eq!(tabs_from(&tabs_text(&chat.tabs, &[], false)).map(|saved| saved.tabs.len()), Some(2));
        assert_eq!(chat.tabs[2].label.text(&[]), "MCP");
    }

    #[test]
    fn scrolls_each_tab_on_its_own() {
        let measure = |text: &str| text.len() as f32;
        let mut chat = fresh();
        for line in 0..20 {
            chat.push(format!("line {line}"), PUBLIC);
        }
        chat.layout(&measure, &no_name);
        chat.scroll_by(-4);
        assert_eq!((chat.tabs[0].scroll, chat.tabs[1].scroll), (4, 0));
        // A new public line keeps Public where it was scrolled; Battle doesn't show it.
        chat.push("line 20".into(), PUBLIC);
        chat.layout(&measure, &no_name);
        assert_eq!((chat.tabs[0].scroll, chat.tabs[1].scroll), (5, 0));
        // Three wheel notches: nine rows; PageUp the shown rows less one; Ctrl+PageDown the bottom.
        chat.scroll_by(-9);
        assert_eq!(chat.tabs[0].scroll, 14);
        chat.page(true, false);
        assert_eq!(chat.tabs[0].scroll, 12);
        chat.page(true, true);
        assert_eq!(chat.tabs[0].scroll, 0);
        chat.page(false, true);
        assert_eq!(chat.tabs[0].scroll, 21 - 3);
        // At the bottom it follows new lines.
        chat.page(true, true);
        chat.push("line 21".into(), PUBLIC);
        chat.layout(&measure, &no_name);
        assert_eq!(chat.tabs[0].scroll, 0);
        chat.tab = 1;
        chat.scroll_by(-4);
        assert_eq!(chat.tabs[1].scroll, 0, "nothing to scroll back to");
    }

    #[test]
    fn recalls_lines_and_edits_at_the_caret() {
        let mut chat = fresh();
        for line in ["a", "b", "c"] {
            chat.type_text(line);
            let typed = std::mem::take(&mut chat.input);
            chat.sent(&typed);
        }
        chat.type_text("draft");
        chat.recall(true);
        chat.recall(true);
        assert_eq!(chat.input, "b");
        chat.recall(false);
        chat.recall(false);
        assert_eq!(chat.input, "draft");
        // Shift+Home selects to the start, Ctrl+X cuts it, a paste goes in at the caret.
        chat.go(Move::Left, false);
        chat.go(Move::Home, true);
        assert_eq!(chat.selected(), "draf");
        assert_eq!(chat.cut(), "draf");
        assert_eq!((chat.input.as_str(), chat.caret().0), ("t", 0));
        chat.type_text("pas");
        chat.delete();
        assert_eq!(chat.input, "pas");
        chat.select_all();
        chat.backspace();
        assert_eq!(chat.input, "");
        // Up / Down in the name box walk the whisper names, a blank after the last.
        chat.naming = true;
        chat.note_recent("Ann");
        chat.note_recent("Bob");
        chat.recall(true);
        assert_eq!(chat.whisper, "Bob");
        chat.recall(true);
        assert_eq!(chat.whisper, "Ann");
        chat.recall(false);
        chat.recall(false);
        assert_eq!(chat.whisper, "");
    }

    #[test]
    fn shows_the_battle_mode_icon_and_keeps_text_esc_left() {
        let mut chat = fresh();
        let at = |chat: &Chat, local: [f32; 2]| [local[0], top(chat) + local[1]];
        let x_of = |chat: &Chat, name: &str| chat.button_boxes().into_iter().find(|(button, _)| *button == name).map(|(_, box_)| box_[0]);
        // Out of battle mode there's no icon to press, so no target for it.
        assert_eq!(x_of(&chat, "chat_mode"), None);
        chat.mode_icon = Some(true);
        // Unlocked, right to left from the lock: remove, add, tear-off, settings, icon.
        assert_eq!(
            ["chat_remove_tab", "chat_add_tab", "chat_stick", "chat_options", "chat_mode", "chat_lock"].map(|name| x_of(&chat, name)),
            [Some(570.0), Some(560.0), Some(544.0), Some(533.0), Some(517.0), Some(580.0)]
        );
        // Locking leaves only settings and moves the icon.
        chat.locked = true;
        assert_eq!(["chat_options", "chat_mode", "chat_remove_tab", "chat_stick"].map(|name| x_of(&chat, name)), [Some(569.0), Some(553.0), None, None]);
        chat.locked = false;
        chat.mode_icon = None;
        // Out of battle mode the icon's place is empty; in it, (518, 5) hits it unlocked and (554, 5) locked.
        assert_ne!(chat.hit(at(&chat, [518.0, 5.0])), Some(Hit::ModeIcon));
        chat.mode_icon = Some(true);
        assert_eq!(chat.hit(at(&chat, [518.0, 5.0])), Some(Hit::ModeIcon));
        assert_ne!(chat.hit(at(&chat, [518.0, 14.0])), Some(Hit::ModeIcon));
        chat.locked = true;
        assert_eq!(chat.hit(at(&chat, [554.0, 5.0])), Some(Hit::ModeIcon));
        assert_ne!(chat.hit(at(&chat, [518.0, 5.0])), Some(Hit::ModeIcon));
        // Not while the log is down to the input bar.
        chat.locked = false;
        chat.size = 0;
        assert_eq!(chat.hit(at(&chat, [518.0, 5.0])), Some(Hit::Message));
        // Esc keeps "abc" and closes the whisper list; opening again keeps the text; a key on the closed line empties it.
        chat.input = "abc".into();
        chat.note_recent("Ann");
        chat.click(at(&chat, [LIST_BUTTON[0] + 1.0, chat.height() - INPUT_HEIGHT + LIST_BUTTON[1] + 1.0]));
        assert!(chat.list_open);
        chat.close_battle_line();
        assert!(!chat.list_open);
        chat.reopened();
        assert_eq!(chat.input, "abc");
        chat.close_battle_line();
        chat.drop_stale();
        assert_eq!(chat.input, "");
        // The mode icon closes the line the same way: the list goes, the next key drops the text.
        chat.input = "def".into();
        chat.line_toggled(true);
        chat.click(at(&chat, [LIST_BUTTON[0] + 1.0, chat.height() - INPUT_HEIGHT + LIST_BUTTON[1] + 1.0]));
        assert!(chat.list_open);
        chat.line_toggled(false);
        assert!(!chat.list_open && !chat.keyed, "a closed line isn't where keys go");
        chat.drop_stale();
        assert_eq!(chat.input, "");
        assert!(Settings::new(0).button_boxes().iter().all(|(name, _)| name != "tab_party_search"));
    }

    #[test]
    fn the_glass_settings_show_every_kind_at_once() {
        crate::window::TEST_GLASS.set(true);
        let settings = Settings::new(0);
        let listed: HashSet<Kind> = Settings::glass_rows().map(|(kind, ..)| kind).collect();
        assert_eq!((listed.len(), &listed), (SETTINGS_KINDS.len(), &SETTINGS_KINDS.into_iter().collect()));
        for (name, [x, y, w, h]) in settings.button_boxes() {
            let hit = settings.hit([x + w * 0.5, y + h * 0.5]).unwrap();
            match hit {
                SettingsHit::Kind(kind) => assert_eq!(name, format!("tab_{}", kind.name())),
                SettingsHit::All => assert_eq!(name, "tab_all"),
                _ => assert_eq!((name.as_str(), hit), ("tab_close", SettingsHit::Title(TitleHit::Close))),
            }
        }
        crate::window::TEST_GLASS.set(false);
    }

    /// The tab settings window's side strips: 20 pieces down the left, 21 down the right at its 200 px; none on a
    /// window too short for them.
    #[test]
    fn counts_the_settings_side_strip_pieces() {
        assert_eq!(side_pieces(SETTINGS_HEIGHT), [20, 21]);
        assert_eq!(side_pieces(50.0), [1, 2]);
        assert_eq!(side_pieces(30.0), [0, 0]);
    }

    #[test]
    fn boxes_the_row_the_pointer_rests_on() {
        let mut settings = Settings::new(0);
        let at = |settings: &Settings, local: [f32; 2]| settings.frame.at(local);
        // Rows are 20 px from the title bar's bottom (17): 17..37 is the first, its text at 22, its box at 19.
        settings.rest(at(&settings, [100.0, 17.0]));
        assert_eq!(settings.picked, Some(Kind::General));
        settings.rest(at(&settings, [100.0, 36.0]));
        assert_eq!(settings.picked, Some(Kind::General));
        settings.rest(at(&settings, [100.0, 37.0 + 20.0 * 3.0]));
        assert_eq!(settings.picked, Some(Kind::Guild));
        // The scroll column, the all box and a pointer off the window keep it; it moves with the list.
        for local in [[SETTINGS_WIDTH - 10.0, 100.0], [SETTINGS_ALL.0[0] + 5.0, SETTINGS_ALL.0[1] + 5.0], [-20.0, 100.0]] {
            settings.rest(at(&settings, local));
        }
        assert_eq!(settings.picked, Some(Kind::Guild));
        settings.scroll(2);
        assert_eq!(settings.rows().find(|(_, kind)| settings.picked == Some(*kind)).map(|(row, _)| row), Some(2));
        // The title bar and the room under the rows drop it.
        settings.rest(at(&settings, [100.0, 8.0]));
        assert_eq!(settings.picked, None);
        settings.picked = Some(Kind::Party);
        settings.rest(at(&settings, [150.0, SETTINGS_HEIGHT - 10.0]));
        assert_eq!(settings.picked, None);
        // The box's colour is the skin's, else #709FED.
        assert_eq!(chip_color(None, [6, 2], ROW_BOX_COLOR), [0x70, 0x9F, 0xED, 0xFF]);
        let chip = image::RgbaImage::from_fn(32, 32, |x, y| image::Rgba([x as u8, y as u8, 3, 0]));
        assert_eq!(chip_color(Some(&chip), [6, 2], ROW_BOX_COLOR), [6, 2, 3, 255]);
        assert_eq!(chip_color(Some(&chip), [14, 6], SETTINGS_LINE_COLOR), [14, 6, 3, 255]);
        assert_eq!(chip_color(Some(&chip), [40, 6], SETTINGS_LINE_COLOR), SETTINGS_LINE_COLOR, "off the picture");
        assert_eq!(ROW_BOX, [25.0, -3.0, 240.0, 20.0]);
    }

    #[test]
    fn lists_the_games_categories_in_a_scrolling_window() {
        let mut settings = Settings::new(0);
        settings.frame.open = true;
        let at = |settings: &Settings, name: &str| {
            let (_, [x, y, width, height]) = settings.button_boxes().into_iter().find(|(box_name, _)| box_name == name).unwrap_or_else(|| panic!("{name}"));
            [x + width / 2.0, y + height / 2.0]
        };
        // Eight rows at a time, the game's first eight.
        let names: Vec<String> =
            settings.button_boxes().into_iter().map(|(name, _)| name).filter(|name| !name.starts_with("tab_scroll") && name != "tab_all").collect();
        assert_eq!(names, ["tab_general", "tab_public", "tab_whisper", "tab_party", "tab_guild", "tab_ally", "tab_item_log", "tab_equipment"]);
        assert_eq!(settings.hit(at(&settings, "tab_guild")), Some(SettingsHit::Kind(Kind::Guild)));
        assert_eq!(settings.hit(at(&settings, "tab_all")), Some(SettingsHit::All));
        assert_eq!(settings.hit(at(&settings, "tab_scroll_down")), Some(SettingsHit::ScrollDown));
        // Scrolling stops at both ends; the last row is the equipment properties, and the party search row isn't listed.
        settings.scroll(100);
        let names: Vec<String> = settings.button_boxes().into_iter().map(|(name, _)| name).collect();
        assert!(names.contains(&"tab_equip_properties".to_owned()) && !names.contains(&"tab_general".to_owned()));
        assert_eq!(settings.hit(at(&settings, "tab_party_battle")), Some(SettingsHit::Kind(Kind::PartyBattle)));
        settings.scroll(-100);
        assert_eq!(settings.rows().next(), Some((0, Kind::General)));
        assert!(SETTINGS_KINDS.iter().all(|kind| *kind != Kind::PartySearch) && SETTINGS_KINDS.len() + 1 == Kind::ALL.len() - 1);
        // The all box: everything on, then everything off.
        let mut kinds = default_kinds()[0].clone();
        assert!(!all_on(&kinds));
        flip_all(&mut kinds);
        assert!(all_on(&kinds));
        flip_all(&mut kinds);
        assert!(kinds.is_empty());
        // Labels come from the game's table, else ours.
        let mut messages = vec![String::new(); 1700];
        messages[1618] = "Battle message".into();
        assert_eq!(
            [Kind::Battle.label(&messages), Kind::Ally.label(&messages), Kind::Experience.label(&messages)],
            ["Battle message", "Ally Chat", "Experience message"]
        );
    }

    #[test]
    fn caps_what_is_typed() {
        let mut chat = fresh();
        chat.type_text(&"a".repeat(300));
        assert_eq!(chat.input.len(), MESSAGE_MOST);
        // Korean counts two bytes a syllable as sent.
        chat.naming = true;
        chat.type_text(&"가".repeat(20));
        assert_eq!(chat.whisper.chars().count(), NAME_MOST / 2);
        assert_eq!(capped("ab가", 3), "ab");
        // A link goes in whole or not at all.
        chat.naming = false;
        chat.input.clear();
        chat.type_text(&"a".repeat(230));
        chat.type_whole("<ITEM>Apple<INFO>512</INFO></ITEM>");
        assert_eq!(chat.input.len(), 230);
    }

    #[test]
    fn drags_by_the_bare_window_and_resizes_by_the_top_edge() {
        let mut chat = fresh();
        // The top row, the log and the boxes never drag; the margin beside the log does.
        assert!(!chat.press([400.0, top(&chat) + 8.0]));
        assert!(!chat.press([300.0, top(&chat) + 40.0]));
        let margin = [2.0, top(&chat) + 40.0];
        assert_eq!(chat.hit(margin), Some(Hit::Strip));
        assert!(chat.press(margin));
        chat.drag_to([102.0, margin[1] - 200.0]);
        assert!(chat.drop_drag());
        assert_eq!(chat.corner(), [100.0, screen()[1] - 200.0]);
        // So do the input bar's gaps: left of the name box, between the boxes, under them; the press also takes the
        // caret to the message box.
        let bar = screen()[1] - 200.0 - INPUT_HEIGHT;
        let gaps = [[103.0, bar + 12.0], [207.0, bar + 12.0], [400.0, bar + 22.0], [400.0, bar + 2.0], [684.0, bar + 12.0]];
        assert_eq!(gaps.map(|gap| chat.hit(gap)), [Some(Hit::Strip); 5]);
        assert_eq!([chat.hit([300.0, bar + 12.0]), chat.hit([150.0, bar + 12.0])], [Some(Hit::Message), Some(Hit::Name)]);
        chat.naming = true;
        assert!(chat.press(gaps[0]));
        assert!(!chat.naming);
        // Within 10 px of the screen's edge it snaps flush; out past it, it stays where it can be grabbed.
        // Grabbed 3 right of the left edge and 12 over the bottom: a corner at (5, 761) is 5 and 7 off.
        chat.drag_to([8.0, screen()[1] - 7.0 - 12.0]);
        assert_eq!(chat.corner(), [0.0, screen()[1]]);
        chat.drag_to([-900.0, -500.0]);
        chat.drop_drag();
        assert_eq!(chat.corner(), [-560.0, chat.height()]);
        // With battle mode's line closed the boxes are gone: all of the bar grabs.
        chat.corner = None;
        chat.mode_icon = Some(false);
        assert_eq!(chat.hit([300.0, screen()[1] - 12.0]), Some(Hit::Strip));
        // The input bar alone (step 0): only its top pixel and bottom three, outside y 1 to 20.
        chat.size = 0;
        let rows = [0.0, 1.0, 12.0, 20.0, 21.0, 23.0].map(|y| chat.hit([300.0, screen()[1] - 24.0 + y]));
        assert_eq!(rows, [Some(Hit::Strip), Some(Hit::TopRow), Some(Hit::TopRow), Some(Hit::TopRow), Some(Hit::Strip), Some(Hit::Strip)]);
        chat.size = DEFAULT_STEP;
        chat.mode_icon = None;
        // Locked it is held (and fades) but stays.
        chat.locked = true;
        let grip = middle_of(&chat, "chat_grip");
        assert!(chat.press(grip));
        assert!(chat.held.is_some());
        chat.drag_to([grip[0] + 100.0, grip[1] - 100.0]);
        assert!(chat.drop_drag());
        assert_eq!(chat.corner_moved(), None);
        // The strip along the top resizes, locked too, keeping the bottom edge: 152 px tall makes step 6.
        chat.corner = None;
        let edge = [300.0, top(&chat) + 18.0];
        assert_eq!(chat.hit(edge), Some(Hit::Resize));
        // The pointer shows the hand there, and while it's held anywhere.
        assert!(chat.on_grip(edge) && !chat.on_grip([300.0, top(&chat) + 40.0]));
        assert!(chat.press(edge));
        assert!(chat.on_grip([0.0, 0.0]));
        chat.drag_to([300.0, edge[1] - 56.0]);
        assert_eq!((chat.size, chat.height()), (6, 166.0));
        chat.drag_to([300.0, edge[1] - 1000.0]);
        assert_eq!(chat.height(), 292.0);
        chat.drag_to([300.0, edge[1] + 50.0]);
        assert_eq!(chat.size, 0);
        assert!(chat.drop_drag());
        assert_eq!(top(&chat) + chat.height(), screen()[1]);
    }

    #[test]
    fn adds_and_removes_tabs() {
        let mut chat = fresh();
        // A new tab after the two, as wide as its label and 10 ("NewTab_3" is 48 px here), showing nothing.
        assert_eq!(chat.click(middle_of(&chat, "chat_add_tab")), None);
        chat.measure_tabs(&labels(), &six_px);
        assert_eq!((chat.tabs[2].label.clone(), chat.tab), (Label::Text("NewTab_3".into()), 2));
        assert!(chat.tabs[2].kinds.is_empty());
        assert_eq!((chat.tab_corner(2), chat.tab_width(2)), ([95.0, 0.0], 58.0));
        chat.push("Poring : hi".into(), PUBLIC);
        assert!(chat.tab_lines(2).is_empty());
        // Its settings tick what it shows.
        chat.click(middle_of(&chat, "chat_tab_2"));
        chat.click(middle_of(&chat, "chat_options"));
        assert_eq!(chat.settings.as_ref().map(|settings| settings.tab), Some(2));
        chat.toggle_kind(Kind::Public);
        chat.push("Poring : again".into(), PUBLIC);
        assert_eq!(chat.tab_lines(2).len(), 1);
        // Picking another tab moves the settings window to it.
        chat.click(middle_of(&chat, "chat_tab_0"));
        assert_eq!(chat.settings.as_ref().map(|settings| settings.tab), Some(0));
        // Ten at most: then "Cannot add more." in a box. Before the MCP tab, which stays last.
        chat.add_mcp_tab();
        let four_px = |text: &str| text.chars().count() as f32 * 4.0;
        let mut said = None;
        for _ in 0..10 {
            chat.measure_tabs(&labels(), &four_px);
            said = chat.click(middle_of(&chat, "chat_add_tab"));
        }
        assert_eq!(said, Some(Said::Notice(CANNOT_ADD_MORE)));
        assert_eq!(chat.tabs.len(), MOST_TABS + 1);
        assert!(chat.tabs.last().unwrap().is_mcp() && chat.tabs[9].label == Label::Text("NewTab_10".into()));
        // Wider labels fill the strip first: a tab that wouldn't leave 90 px to the buttons isn't made either.
        let mut full = fresh();
        let wide = |text: &str| text.chars().count() as f32 * 12.0;
        while full.add_tab().is_ok() {
            full.measure_tabs(&labels(), &wide);
        }
        assert!(full.tabs.len() < MOST_TABS && (full.tabs.len() + 1) as f32 * full.average_tab() > WIDTH - STRIP_ROOM);
        // Eleven tabs share the strip: the labels are cut to 600 / 11 less 10.
        chat.tabs[3].label = Label::Text("a long name for a tab".into());
        chat.measure_tabs(&labels(), &six_px);
        assert_eq!(chat.tab_width(3), WIDTH / 11.0);
        // Remove takes the tab shown; the one before it shows next; the last tab stays.
        chat.click(middle_of(&chat, "chat_tab_3"));
        chat.click(middle_of(&chat, "chat_remove_tab"));
        assert_eq!((chat.tabs.len(), chat.tab, chat.settings.is_none()), (MOST_TABS, 2, true));
        assert!(chat.tabs.iter().all(|tab| tab.label != Label::Text("a long name for a tab".into())));
        while chat.tabs.len() > 1 {
            chat.remove_tab();
        }
        chat.remove_tab();
        assert_eq!((chat.tabs.len(), chat.tab), (1, 0));
        // Locked, add and remove aren't there.
        chat.locked = true;
        assert!(chat.button_boxes().iter().all(|(name, _)| !["chat_add_tab", "chat_remove_tab"].contains(name)));
    }

    fn torn_box(chat: &Chat, name: &str) -> [f32; 2] {
        let [x, y, w, h] = chat.torn_boxes().into_iter().find(|(box_name, _)| box_name == name).unwrap_or_else(|| panic!("{name}")).1;
        [x + w / 2.0, y + h / 2.0]
    }

    #[test]
    fn rewraps_lines_to_the_torn_windows_width() {
        let mut chat = fresh();
        chat.add_tab().unwrap();
        chat.tabs[2].kinds.insert(Kind::Public);
        // 299 characters, 1794 px: four rows at 576 px.
        chat.push(vec!["word"; 60].join(" "), PUBLIC);
        chat.layout(&six_px, &no_name);
        chat.measure_tabs(&labels(), &six_px);
        assert_eq!(chat.tab_lines(2).len(), 4);
        // Torn off: wrapped again for its 292-px log, every row inside it.
        chat.click(middle_of(&chat, "chat_stick"));
        chat.layout(&six_px, &no_name);
        let width = chat.torn[0].log_box().size[0] - 16.0;
        let rows = chat.torn[0].tab_lines();
        assert!(rows.len() > 4 && rows.iter().all(|row| six_px(&row.0) <= width), "{rows:?}");
        // Put back: the main log's width again.
        chat.click(torn_box(&chat, "torn_0_attach"));
        chat.layout(&six_px, &no_name);
        assert_eq!(chat.tab_lines(2).len(), 4);
    }

    #[test]
    fn wraps_link_rows_keeping_their_links() {
        let name_of = |link: &ItemLink| if link.id == 1201 { "Long Knife".to_owned() } else { String::new() };
        // Each row as drawn: its pieces' words and link.
        let drawn = |text: &str, width: f32| -> Vec<Vec<(String, Option<Target>)>> {
            wrap_linked(text, width, &six_px, &name_of).iter().map(|row| links::pieces(&links::mark(row, &name_of))).collect()
        };
        let piece = |words: &str, target: Option<&Target>| (words.to_owned(), target.cloned());
        // A link cut by the break is a link on both rows, at 12 characters a row.
        let potion = Target::Item(ItemLink { id: 501, ..ItemLink::default() });
        assert_eq!(
            drawn("buy <ITEMLINK>[Red Potion]<INFO>501</INFO></ITEMLINK> now", 72.0),
            [vec![piece("buy ", None), piece("[Red", Some(&potion))], vec![piece("Potion]", Some(&potion)), piece(" now", None)]]
        );
        // An <ITEML> is measured by its item's name; a shared place by its words, its tag kept through drawing.
        let knife = Target::Item(ItemLink { id: 1201, ..ItemLink::default() });
        assert_eq!(
            drawn("look <ITEML>0000000jn</ITEML> here", 60.0),
            [vec![piece("look ", None), piece("Long", Some(&knife))], vec![piece("Knife", Some(&knife)), piece(" here", None)]]
        );
        let place = Target::Place { map: "prontera".into(), cell: Some([150, 61]) };
        assert_eq!(
            drawn("meet at <NAVIL>prontera2q0Z</NAVIL> now", 72.0),
            [vec![piece("meet at", None)], vec![piece("<prontera", Some(&place))], vec![piece("150,61>", Some(&place)), piece(" now", None)]]
        );
        // One that fits stays as it came.
        let short = "<ITEMLINK>Apple<INFO>512</INFO></ITEMLINK>";
        assert_eq!(wrap_linked(short, 576.0, &six_px, &name_of), [short]);

        // In a torn-off window: wrapped to its log, the link on every row; put back, one row again.
        let mut chat = fresh();
        chat.add_tab().unwrap();
        chat.tabs[2].kinds.insert(Kind::Public);
        chat.push(format!("{} <ITEMLINK>[Red Potion]<INFO>501</INFO></ITEMLINK>", vec!["w"; 33].join(" ")), PUBLIC);
        chat.layout(&six_px, &no_name);
        chat.measure_tabs(&labels(), &six_px);
        assert_eq!(chat.tab_lines(2).len(), 1);
        chat.click(middle_of(&chat, "chat_stick"));
        chat.layout(&six_px, &no_name);
        let width = chat.torn[0].log_box().size[0] - 16.0;
        let rows: Vec<String> = chat.torn[0].tab_lines().iter().map(|row| links::split(&row.0).0).collect();
        assert!(rows.len() > 1 && rows.iter().all(|row| six_px(row) <= width), "{rows:?}");
        let last = links::pieces(&links::mark(&chat.torn[0].tab_lines().last().unwrap().0, &no_name));
        assert!(last.iter().any(|(_, target)| target.as_ref() == Some(&potion)), "{last:?}");
        chat.click(torn_box(&chat, "torn_0_attach"));
        chat.layout(&six_px, &no_name);
        assert_eq!(chat.tab_lines(2).len(), 1);
    }

    #[test]
    fn a_pressed_torn_window_comes_up_and_one_dropped_back_too_wide_says_so() {
        let mut chat = fresh();
        let tab = |name: &str| Tab::new(Label::Text(name.into()), HashSet::new());
        chat.torn = vec![Torn::new(tab("A"), 0, None), Torn::new(tab("B"), 1, None)];
        chat.measure_tabs(&labels(), &six_px);
        // A press on the lower one's uncovered corner brings it over the other; a rename follows its window.
        chat.rename = Some(Rename { target: Renamed::Torn(1), text: String::new(), caret: Caret::default() });
        chat.press([102.0, 102.0]);
        chat.drop_drag();
        assert_eq!(chat.torn.iter().map(|window| window.tab.label.clone()).collect::<Vec<_>>(), [Label::Text("B".into()), Label::Text("A".into())]);
        assert!(matches!(chat.rename, Some(Rename { target: Renamed::Torn(0), .. })));
        assert!(chat.dropped.is_none());
        // Let go with its corner on the chat window and a name too wide for one more tab, it stays out and says so.
        chat.torn[1].measure(&labels(), &|_| 300.0);
        let (title, [x, y, _, h]) = (torn_box(&chat, "torn_1_title"), chat.torn[1].rect());
        let to = [50.0 - x, top(&chat) + 30.0 - (y + h)];
        chat.press(title);
        chat.drag_to([title[0] + to[0], title[1] + to[1]]);
        chat.drop_drag();
        assert_eq!((chat.torn.len(), chat.dropped.take()), (2, Some(Said::Line(CANNOT_PUT_BACK))));
        // The grip shows the hand.
        assert!(chat.on_grip(torn_box(&chat, "torn_1_grip")) && !chat.on_grip(torn_box(&chat, "torn_1_title")));
    }

    #[test]
    fn tears_tabs_off_and_puts_them_back() {
        let mut chat = fresh();
        chat.add_tab().unwrap();
        chat.tabs[2].kinds.insert(Kind::Public);
        chat.push("Poring : before".into(), PUBLIC);
        chat.layout(&six_px, &no_name);
        chat.measure_tabs(&labels(), &six_px);
        // The tear-off button: the tab shown goes into a 300×95 window at (100, 100) with its name, kinds and lines;
        // the tab before it shows.
        chat.click(middle_of(&chat, "chat_stick"));
        assert_eq!((chat.tabs.len(), chat.tab, chat.torn.len()), (2, 1, 1));
        assert_eq!(chat.torn[0].rect(), [100.0, 100.0, 300.0, 95.0]);
        assert_eq!((chat.torn[0].tab.label.clone(), chat.torn[0].tab_lines().len()), (Label::Text("NewTab_3".into()), 1));
        // New lines reach it by its kinds; the next one opens 10 right and 20 down.
        chat.push("Poring : after".into(), PUBLIC);
        chat.layout(&six_px, &no_name);
        chat.measure_tabs(&labels(), &six_px);
        assert_eq!(chat.torn[0].tab_lines().last().map(|row| row.0.as_str()), Some("Poring : after"));
        assert_eq!(chat.torn[0].log_box(), LogBox { corner: [105.0, 120.0], size: [292.0, 60.0] });
        assert_eq!(chat.torn[0].log_box().rows(), 4);
        // Its buttons right to left at y 4: close 290, put back 274, settings 263; locked only settings at 289.
        let x_of = |chat: &Chat, name: &str| chat.torn_boxes().into_iter().find(|(box_name, _)| box_name == name).map(|(_, area)| area[0] - 100.0);
        assert_eq!(["torn_0_close", "torn_0_attach", "torn_0_options"].map(|name| x_of(&chat, name)), [Some(290.0), Some(274.0), Some(263.0)]);
        chat.locked = true;
        assert_eq!(["torn_0_close", "torn_0_options", "torn_0_grip"].map(|name| x_of(&chat, name)), [None, Some(289.0), None]);
        // Locked, a press on it does nothing: it stays.
        assert!(chat.press(torn_box(&chat, "torn_0_title")));
        chat.drag_to([300.0, 300.0]);
        chat.drop_drag();
        assert_eq!(chat.torn[0].position, [100.0, 100.0]);
        chat.locked = false;
        // Its settings button opens the settings for it; what's ticked there is its own.
        chat.click(torn_box(&chat, "torn_0_options"));
        assert_eq!(chat.settings.as_ref().map(|settings| settings.tab), Some(2));
        chat.toggle_kind(Kind::Whisper);
        assert!(chat.torn[0].tab.kinds.contains(&Kind::Whisper) && !chat.tabs[0].kinds.is_empty());
        // The chat's own settings button switches them to the tab shown; again, it closes them.
        chat.click(middle_of(&chat, "chat_options"));
        assert_eq!(chat.settings.as_ref().map(|settings| settings.tab), Some(chat.tab));
        chat.click(middle_of(&chat, "chat_options"));
        assert!(chat.settings.is_none());
        // Grabbed by its name it follows the pointer; the grip resizes it in 32-px steps from 280×74.
        let title = torn_box(&chat, "torn_0_title");
        assert!(chat.press(title));
        chat.drag_to([title[0] + 50.0, title[1] + 200.0]);
        assert!(chat.drop_drag());
        assert_eq!(chat.torn[0].position, [150.0, 300.0]);
        let grip = torn_box(&chat, "torn_0_grip");
        chat.press(grip);
        chat.drag_to([grip[0] + 40.0, grip[1] + 40.0]);
        chat.drop_drag();
        assert_eq!(chat.torn[0].size, [312.0, 106.0]);
        // Put back by its button: at the end of the strip, shown, with its lines.
        assert_eq!(chat.click(torn_box(&chat, "torn_0_attach")), None);
        assert_eq!((chat.tabs.len(), chat.tab, chat.torn.len()), (3, 2, 0));
        assert_eq!(chat.tab_lines(2).len(), 2);
        // Pulled 6 px up by its tab, a tab tears off under the pointer and follows it; let go over the chat window it
        // goes straight back, let go above it stays out.
        chat.measure_tabs(&labels(), &six_px);
        let tab = middle_of(&chat, "chat_tab_2");
        assert!(chat.press(tab));
        chat.drag_to([tab[0], tab[1] - 6.0]);
        assert_eq!(chat.torn.len(), 1);
        chat.drag_to([tab[0], tab[1] - 20.0]);
        assert!(chat.drop_drag());
        assert_eq!((chat.torn.len(), chat.tabs.len()), (0, 3), "dropped onto the chat window");
        chat.measure_tabs(&labels(), &six_px);
        let tab = middle_of(&chat, "chat_tab_2");
        chat.press(tab);
        chat.drag_to([tab[0] + 2.0, tab[1] - 300.0]);
        chat.drop_drag();
        assert_eq!(chat.torn.len(), 1);
        assert!(chat.torn[0].bottom_left()[1] < top(&chat));
        // A tab pulled right or down stays put; the last tab can't be torn off.
        chat.measure_tabs(&labels(), &six_px);
        let tab = middle_of(&chat, "chat_tab_1");
        chat.press(tab);
        chat.drag_to([tab[0] + 40.0, tab[1] + 40.0]);
        chat.drop_drag();
        assert_eq!(chat.torn.len(), 1);
        chat.remove_tab();
        assert_eq!(chat.tear_off(), None);
        // Close: the window and its lines go.
        chat.click(torn_box(&chat, "torn_0_close"));
        assert!(chat.torn.is_empty());
        // Add tab with a full strip makes a window instead; tabs and windows count to ten together.
        let mut full = fresh();
        let wide = |text: &str| text.chars().count() as f32 * 12.0;
        while full.torn.is_empty() {
            full.add_tab().unwrap();
            full.measure_tabs(&labels(), &wide);
        }
        while full.add_tab().is_ok() {}
        assert_eq!(full.tabs.len() + full.torn.len(), MOST_TABS);
        assert_eq!(full.torn.last().map(|window| window.tab.label.clone()), Some(Label::Text("NewTab_10".into())));
    }

    #[test]
    fn renames_tabs() {
        let mut chat = fresh();
        let measure = six_px;
        // A double click on a tab: a box over it from its name, 4 narrower and 14 tall.
        let tab = middle_of(&chat, "chat_tab_1");
        chat.click(tab);
        assert!(!chat.renaming());
        chat.click(tab);
        assert_eq!((chat.focus(), chat.rename.as_ref().map(|rename| rename.text.clone())), ("rename", Some("Battle".into())));
        assert_eq!(chat.rename_box(), Some([49.0 + 2.0, top(&chat) + 2.0, 42.0, 14.0]));
        // Typing goes to it; an empty name keeps the box open; Enter takes the name and the caret goes to the message.
        chat.select_all();
        chat.backspace();
        assert_eq!(chat.finish_rename(&measure), None);
        assert!(chat.renaming());
        chat.type_text("Fights");
        assert_eq!(chat.finish_rename(&measure), None);
        assert_eq!((chat.tabs[1].label.clone(), chat.renaming(), chat.focus()), (Label::Text("Fights".into()), false, "message"));
        // Esc keeps the name; a name too wide for the strip says so and keeps the old one.
        chat.measure_tabs(&labels(), &measure);
        chat.click(tab);
        chat.click(tab);
        chat.type_text("x");
        chat.escape_rename(&measure);
        assert_eq!(chat.tabs[1].label, Label::Text("Fights".into()));
        chat.click(tab);
        chat.click(tab);
        chat.type_text(&"w".repeat(40));
        assert_eq!(chat.finish_rename(&measure), Some(Said::Notice(NAME_TOO_LONG)));
        assert_eq!(chat.tabs[1].label, Label::Text("Fights".into()));
        // A torn-off window: a double click on its name (unlocked) starts empty; Esc takes the name too.
        chat.measure_tabs(&labels(), &measure);
        chat.tear_off();
        chat.measure_tabs(&labels(), &measure);
        let title = torn_box(&chat, "torn_0_title");
        chat.click(title);
        chat.click(title);
        assert_eq!(chat.rename.as_ref().map(|rename| rename.text.as_str()), Some(""));
        chat.type_text("Loot");
        chat.escape_rename(&measure);
        assert_eq!(chat.torn[0].tab.label, Label::Text("Loot".into()));
        // Locked, its name doesn't open the box.
        chat.locked = true;
        chat.measure_tabs(&labels(), &measure);
        chat.click(title);
        chat.click(title);
        assert!(!chat.renaming());
    }

    #[test]
    fn pages_by_the_scrollbar() {
        let mut chat = fresh();
        // Three lines fit the three rows: no scrollbar, and its place is the log's (presses go through).
        for line in 0..3 {
            chat.push(format!("line {line}"), PUBLIC);
        }
        chat.layout(&|text: &str| text.len() as f32, &no_name);
        assert!(chat.button_boxes().iter().all(|(name, _)| !name.starts_with("chat_scroll") && *name != "chat_thumb"));
        let bar = [chat.log_box().scrollbar()[0] + 5.0, top(&chat) + 30.0];
        assert_eq!(chat.hit(bar), Some(Hit::Log));
        for line in 3..20 {
            chat.push(format!("line {line}"), PUBLIC);
        }
        chat.layout(&|text: &str| text.len() as f32, &no_name);
        chat.click(middle_of(&chat, "chat_scroll_up"));
        assert_eq!(chat.tabs[0].scroll, 1);
        chat.click(middle_of(&chat, "chat_scroll_down"));
        assert_eq!(chat.tabs[0].scroll, 0);
        assert!(chat.blocks(middle_of(&chat, "chat_scroll_up")), "the scrollbar is the window's");
        // The thumb: the 32-px track times 3 of 20 rows is under 8, so 8 (drawn 7), at the bottom one under the track.
        let (thumb_top, thumb_height) = chat.tabs[0].thumb(chat.log_box());
        assert_eq!((thumb_top, thumb_height), (top(&chat) + LOG_BOX[1] + ARROW + 24.0 + 1.0, 7.0));
        // Dragged to the top of the track it shows the oldest rows; halfway, about half.
        let grab = middle_of(&chat, "chat_thumb");
        assert_eq!(chat.hit(grab), Some(Hit::Thumb));
        assert!(chat.press(grab));
        chat.drag_to([grab[0], grab[1] - 24.0]);
        assert_eq!(chat.scroll(), 17);
        chat.drag_to([grab[0], grab[1] - 12.0]);
        assert_eq!(chat.scroll(), 9);
        chat.drag_to([grab[0], grab[1] + 100.0]);
        assert_eq!(chat.scroll(), 0);
        assert!(chat.drop_drag());
        // Above and below the thumb the track pages.
        assert_eq!(chat.hit([grab[0], chat.at([0.0, LOG_BOX[1] + ARROW + 2.0])[1]]), Some(Hit::Track(true)));
    }

    #[test]
    fn keeps_the_window_where_it_was() {
        let screen = [1024.0, 768.0];
        let mut chat = fresh();
        assert_eq!(chat.saved_text(), "- - 1 0");
        chat.cycle_size();
        chat.cycle_size();
        chat.corner = Some([100.0, 500.0]);
        chat.hidden = true;
        let text = chat.saved_text();
        assert_eq!(text, "100 500 7 1");
        assert_eq!(Chat::from_saved(&text, screen), Some((Some([100.0, 500.0]), 7, true)));
        // Off the screen at that step (the 180-tall log needs 180 above its bottom): back at the bottom left.
        assert_eq!(Chat::from_saved("100 100 7 0", screen), Some((None, 7, false)));
        assert_eq!(Chat::from_saved("900 500 1 0", screen), Some((None, 1, false)));
        assert_eq!((Chat::from_saved("- - 16 0", screen), Chat::from_saved("junk", screen)), (None, None));
    }

    #[test]
    fn saves_the_tabs_and_the_lock() {
        let mut tabs = default_tabs();
        tabs.push(Tab::new(Label::Text("Trade talk".into()), HashSet::from([Kind::Public, Kind::Whisper])));
        // A torn-off window keeps its place and size.
        let torn = vec![Torn::new(Tab::new(Label::Text("Loot".into()), HashSet::from([Kind::ItemLog])), 0, Some([120.0, 140.0, 312.0, 106.0]))];
        let text = tabs_text(&tabs, &torn, true);
        assert_eq!(text.lines().take(2).collect::<Vec<_>>(), ["v3", "locked 1"]);
        assert_eq!(text.lines().nth(3), Some("tab\t#1292\t"));
        assert_eq!(text.lines().nth(4), Some("tab\tTrade talk\tpublic whisper"));
        assert_eq!(text.lines().nth(5), Some("window\tLoot\titem_log\t120 140 312 106"));
        let windows = vec![(torn[0].tab.clone(), [120.0, 140.0, 312.0, 106.0])];
        assert_eq!(tabs_from(&text), Some(Saved { tabs, torn: windows, locked: true }));
        // A tab with nothing ticked keeps its empty kinds.
        let empty = vec![Tab::new(Label::Text("NewTab_3".into()), HashSet::new())];
        assert_eq!(tabs_from(&tabs_text(&empty, &[], false)), Some(Saved { tabs: empty, torn: Vec::new(), locked: false }));
        // The two-tab file before names and the lock: the game's two tabs, unlocked.
        let old = format!("v2\n{}\nbattle", kinds_names(&default_kinds()[0]));
        let saved = tabs_from(&old).unwrap();
        assert_eq!(
            (saved.tabs.iter().map(|tab| tab.label.clone()).collect::<Vec<_>>(), saved.locked),
            (vec![Label::Message(1291), Label::Message(1292)], false)
        );
        // A file from before the game's 25 categories, or cut short, is dropped for the defaults.
        assert_eq!(tabs_from("public own\nbattle"), None);
        assert_eq!(tabs_from("v2\npublic"), None);
        assert_eq!(tabs_from("v3\nlocked 0"), None);
    }

    #[test]
    fn colors_party_chat() {
        assert_eq!([PARTY_OURS, PARTY], [[255, 200, 0], [255, 200, 200]]);
        assert_eq!([Kind::of_color(PARTY), Kind::of_color(GUILD), Kind::of_color([0xFF, 0, 0])], [Kind::Party, Kind::Guild, Kind::General]);
        assert_eq!(Kind::of_color(SKILL_MESSAGE), Kind::SkillFailure);
    }

    #[test]
    fn option_and_help_lines() {
        let mut messages = vec![String::new(); 4300];
        messages[805] = "Automatically decline deal requests.".into();
        messages[806] = "Allow deal requests.".into();
        assert_eq!(option_text(&messages, "notrade", true), "Automatically decline deal requests.");
        assert_eq!(option_text(&messages, "notrade", false), "Allow deal requests.");
        // No line in the data (or no such option): the plain one.
        assert_eq!(option_text(&messages, "fog", true), "fog: On");
        assert_eq!(option_text(&messages, "nothing", false), "nothing: Off");
        assert_eq!(option_lines("aura2"), Some([2994, 2995]));
        assert_eq!(["miss", "stateinfo", "minimap", "monsterhp"].map(option_lines), [[317, 318], [1702, 1703], [2862, 2863], [2180, 2181]].map(Some));
        assert_eq!(["q1", "q2", "window"].map(option_lines), [[765, 766], [768, 769], [850, 851]].map(Some));
        assert_eq!(["/window", "/wi"].map(command), [Some(Command::WindowDocking), Some(Command::WindowDocking)]);
        assert_eq!(
            (command("/showname"), command("/이름표시"), option_lines("showname")),
            (Some(Command::ShowName), Some(Command::ShowName), Some([722, 723]))
        );
        // Each bundled command is a command of its own.
        for bundle in ["/set1", "/set2", "/set3", "/q3"] {
            let Some(Command::Bundle(each)) = command(bundle) else { panic!("{bundle}") };
            assert!(each.iter().all(|name| command(name).is_some_and(|each| !matches!(each, Command::Bundle(_)))), "{bundle}");
        }
        assert_eq!(command("/q3"), Some(Command::Bundle(&["/q1", "/q2"])));
        let help: Vec<usize> = emotion_help().collect();
        assert_eq!((help.len(), help[..3].to_vec(), help.last()), (33, vec![605, 548, 555], Some(&783)));
        assert_eq!(where_line("Prontera", "prontera", [156, 180]), "Prontera(prontera) : 156, 180");
        assert_eq!(where_line("", "prt_fild08", [1, 2]), "prt_fild08(prt_fild08) : 1, 2");
    }

    #[test]
    fn reads_the_clients_commands() {
        for text in ["/h", "/help"] {
            assert_eq!(command(text), Some(Command::Help));
        }
        for text in ["/q", "/ㅂ"] {
            assert_eq!(command(text), Some(Command::LeaveRoom));
        }
        for text in ["/chat", "/채팅방", "/coxldqkd", "/촘ㅅ"] {
            assert_eq!(command(text), Some(Command::MakeRoom));
        }
        assert_eq!([command("/quit"), command("/chatroom")], [None, None]);
        for text in ["/w", "/who", "/player"] {
            assert_eq!(command(text), Some(Command::Who));
        }
        assert_eq!(command("/where"), Some(Command::Where));
        assert_eq!(command("/memo"), Some(Command::Memo));
        assert_eq!(command("/noshift"), Some(Command::NoShift));
        assert_eq!(command("/goldpc"), Some(Command::GoldPc));
        assert_eq!(command("/shopping"), Some(Command::Shopping));
        assert_eq!(command("/sh"), Some(Command::Shopping));
        assert_eq!((command("/loginout"), command("/li")), (Some(Command::LoginOut), Some(Command::LoginOut)));
        assert_eq!((command("/notalkmsg2"), command("/nm2")), (Some(Command::NoGuildTalk), Some(Command::NoGuildTalk)));
        assert_eq!((command("/notalkmsg"), command("/nm")), (Some(Command::NoTalk), Some(Command::NoTalk)));
        assert_eq!(
            [command("/savechat"), command("/갈무리"), command("/rkfanfl")],
            [Some(Command::SaveChat), Some(Command::SaveChat), Some(Command::SaveChat)]
        );
        assert_eq!(command("/emblem"), Some(Command::Emblem));
        assert_eq!([command("/notrade"), command("/nt")], [Some(Command::NoTrade), Some(Command::NoTrade)]);
        assert_eq!([command("/noctrl"), command("/nc")], [Some(Command::NoCtrl), Some(Command::NoCtrl)]);
        assert_eq!([command("/skillfail"), command("/sf")], [Some(Command::SkillFail), Some(Command::SkillFail)]);
        assert_eq!([command("/snap"), command("/itemsnap"), command("/skillsnap")], [Some(Command::Snap), Some(Command::ItemSnap), Some(Command::SkillSnap)]);
        assert_eq!(command("/camera"), Some(Command::Camera));
        assert_eq!(command("/zoom"), Some(Command::Zoom));
        assert_eq!(command("/bm"), Some(Command::BattleMode));
        assert_eq!(command("/battlemode"), Some(Command::BattleMode));
        assert_eq!(command("/battlechat"), Some(Command::BattleChat));
        assert_eq!(command("/dressroom"), Some(Command::DressRoom));
        for (text, kind) in [("/blacksmith", 0), ("/alchemist", 1), ("/taekwon", 2), ("/pk", 3)] {
            assert_eq!(command(text), Some(Command::Ranking(kind)), "{text}");
        }
        assert_eq!(command("/pk on"), None);
        // A navigation command with too few words is no command (`navigation::typed` reads the whole ones first).
        assert!(["/navigation", "/navi", "/navigation2", "/navi2"].iter().all(|text| command(text).is_none()));
        assert_eq!([command("/cashshop"), command("/battleground")], [Some(Command::CashShop), Some(Command::BattleQueue)]);
        assert!(["/am", "/automsg", "/자동응답"].iter().all(|text| command(text) == Some(Command::Away)));
        assert_eq!(command("/away"), None);
        assert_eq!(command("/ex"), Some(Command::BlockList));
        assert_eq!(command("/ex Poring"), Some(Command::Whispers { name: "Poring".into(), allow: false }));
        assert_eq!(command("/in \"Big Poring\""), Some(Command::Whispers { name: "\"Big Poring\"".into(), allow: true }));
        assert_eq!(command("/ex Big Poring"), Some(Command::Whispers { name: "Big Poring".into(), allow: false }));
        assert_eq!(command("/차단"), Some(Command::BlockList));
        assert_eq!(command("/해제 Poring"), Some(Command::Whispers { name: "Poring".into(), allow: true }));
        assert_eq!(command("/exall"), Some(Command::AllWhispers { allow: false }));
        assert_eq!(command("/inall"), Some(Command::AllWhispers { allow: true }));
        assert_eq!([command("/차단전부"), command("/해제전부")], [Some(Command::AllWhispers { allow: false }), Some(Command::AllWhispers { allow: true })]);
        assert_eq!(command("/effect"), Some(Command::Effect));
        assert_eq!(command("/quake"), Some(Command::Quake));
        assert_eq!(command("/mineffect"), Some(Command::MinEffect));
        assert_eq!(command("/fog"), Some(Command::Fog));
        assert_eq!(command("/mable"), Some(Command::Mable));
        assert_eq!([command("/emo"), command("/tip")], [Some(Command::EmotionList), Some(Command::TipBox)]);
        assert_eq!([command("/eqopen"), command("/장비공개")], [Some(Command::ShowEquipment), Some(Command::ShowEquipment)]);
        assert_eq!(command("/str+ 5"), Some(Command::RaiseStat { stat: 13, amount: 5 }));
        assert_eq!(command("/luk+ 3 more"), Some(Command::RaiseStat { stat: 18, amount: 3 }));
        assert_eq!(command("/dex+ 2x"), Some(Command::RaiseStat { stat: 17, amount: 2 }));
        assert_eq!(command("/int+ 300"), Some(Command::RaiseStat { stat: 16, amount: 44 }), "the low byte");
        assert_eq!(command("/vit+ x"), Some(Command::RaiseStat { stat: 15, amount: 0 }));
        assert_eq!(command("/pow+ 5"), Some(Command::RaiseTrait { stat: 219, amount: 5 }));
        assert_eq!(
            ["/miss", "/stateinfo", "/상태정보", "/minimap", "/monsterhp", "/ㅡㅐㅜㄴㅅㄷ고ㅔ"].map(command),
            [Command::Miss, Command::StateInfo, Command::StateInfo, Command::MinimapButtons, Command::MonsterHp, Command::MonsterHp].map(Some)
        );
        assert_eq!(
            ["/q1", "/quickspell", "/q2", "/quickspell2"].map(command),
            [Command::QuickSpell, Command::QuickSpell, Command::QuickWheel, Command::QuickWheel].map(Some)
        );
        assert_eq!(command("/crt+ 2 more"), Some(Command::RaiseTrait { stat: 224, amount: 2 }));
        assert_eq!(command("/con+ 70000"), Some(Command::RaiseTrait { stat: 223, amount: 4464 }), "the low 16 bits");
        assert_eq!(["/sta+ 1", "/wis+ 1", "/spl+ 1"].map(command), [220, 221, 222].map(|stat| Some(Command::RaiseTrait { stat, amount: 1 })));
        assert_eq!(command("/pow+"), None, "a number must follow");
        assert_eq!(command("/agi+"), None, "no number: not the command");
        assert_eq!(command("/achievement"), Some(Command::Achievements));
        assert_eq!([command("/emotion"), command("/이모션")], [Some(Command::EmotionHelp), Some(Command::EmotionHelp)]);
        assert_eq!(command("/ㅗ"), Some(Command::Help));
        for text in ["/in", "/whom", "hello /who", "/sit", "/ho"] {
            assert_eq!(command(text), None, "{text}");
        }
        // Words after a command without an argument are ignored.
        assert_eq!(command("/who is on"), Some(Command::Who));
    }

    #[test]
    fn no_talk_hides_only_others_plain_chat() {
        assert!(talk_hidden(true, false, true, false) && talk_hidden(true, false, false, true));
        assert!(!talk_hidden(true, false, false, false), "both off");
        assert!(!talk_hidden(false, false, true, true), "our own line");
        assert!(!talk_hidden(true, true, true, true), "an NPC's coloured line");
    }

    #[test]
    fn saves_each_tab_to_a_free_file() {
        let folder = std::env::temp_dir().join(format!("rustnarok-savechat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut chat = fresh();
        chat.push("hello there".into(), PUBLIC);
        chat.layout(&six_px, &no_name);
        let names = |paths: Vec<PathBuf>| paths.iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(chat.save_logs(&folder, &labels())), ["Chat_Public.txt", "Chat_Battle.txt"]);
        assert_eq!(std::fs::read_to_string(folder.join("Chat_Public.txt")).unwrap(), "hello there");
        // Taken: the next free number.
        assert_eq!(names(chat.save_logs(&folder, &labels())), ["Chat_Public_001.txt", "Chat_Battle_001.txt"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn sends_a_line_in_the_games_order() {
        // /battlechat doesn't take whispers or commands: the whisper box and the slash come first.
        assert_eq!(goes("psst", "Poring", true), Goes::Whisper);
        assert_eq!(goes("/xyz", "Poring", true), Goes::Command);
        assert_eq!(goes("/deal Poring", "", true), Goes::Command);
        assert_eq!(goes("hello", "", true), Goes::Team);
        assert_eq!(goes("% hello", "", false), Goes::Chat);
        assert_eq!(goes("/who", "Poring", false), Goes::Command);
    }

    #[test]
    fn splits_command_lines_by_the_games_word_rules() {
        // Only a / line's first word is lower-cased, ASCII letters only.
        assert_eq!(lower_command("/WHO Is On"), "/who Is On");
        assert_eq!(lower_command("/HO"), "/ho");
        assert_eq!(lower_command("Hello /WHO"), "Hello /WHO");
        assert_eq!(lower_command("/วันนี้ OK"), "/วันนี้ OK");
        assert_eq!(first_word("/sit now"), "/sit");
        assert_eq!(first_word("/sit"), "/sit");
        // One word: exactly two words on the line.
        assert_eq!(one_word("/deal  Poring ", &["/deal"]), Some("Poring"));
        assert_eq!(one_word("/거래 Poring", &["/deal", "/거래"]), Some("Poring"));
        assert_eq!(one_word("/deal", &["/deal"]), None);
        assert_eq!(one_word("/deal Big Poring", &["/deal"]), None);
        assert_eq!(one_word("/dealer Poring", &["/deal"]), None);
        // The rest: everything after the command and its spaces, spaces inside kept.
        assert_eq!(rest("/cl  hello  clan", "/cl"), Some("hello  clan"));
        assert_eq!(rest("/cl", "/cl"), None);
        assert_eq!(rest("/cl ", "/cl"), None);
        assert_eq!(rest("/clan x", "/cl"), None);
    }

    #[test]
    fn refit_keeps_chat_anchored_on_resize() {
        // Saved at the bottom-left of a tall screen (1920x1009), then resized down to 1280x720:
        // stays docked to bottom-left (`corner == None`) so it tracks all further resizes too.
        let mut chat = Chat { corner: Some([0.0, 1009.0]), ..Default::default() };
        chat.refit([1920.0, 1009.0], [1280.0, 720.0]);
        assert_eq!(chat.corner_moved(), None);

        // Moved slightly right along the bottom edge (x=200, bottom=1009): keeps its bottom dock & x offset.
        chat.corner = Some([200.0, 1009.0]);
        chat.refit([1920.0, 1009.0], [1280.0, 720.0]);
        assert_eq!(chat.corner_moved(), Some([200.0, 720.0]));

        // Resized back up to 1920x1080: stays anchored to the bottom edge (1080).
        chat.refit([1280.0, 720.0], [1920.0, 1080.0]);
        assert_eq!(chat.corner_moved(), Some([200.0, 1080.0]));

        // A torn-off chat window also stays within the resized screen bounds.
        let tab = chat.tabs[0].clone();
        chat.torn.push(Torn::new(tab, 0, Some([1400.0, 800.0, 300.0, 150.0])));
        chat.refit([1920.0, 1080.0], [1280.0, 720.0]);
        assert!(chat.torn[0].position[0] + chat.torn[0].size[0] <= 1280.0);
        assert!(chat.torn[0].position[1] + chat.torn[0].size[1] <= 720.0);
    }
}
