//! Game Settings (2374): one 400×350 window, centred and made fresh each time it opens, with the game's five tabs and
//! this client's Extras. Basic has the music and effect sound rows, Effect the effect switches this client has,
//! Control the Quick Slots switch, Graphics the screen mode and Start maximized; Other stays empty here. Extras has switches
//! the game doesn't have, all off at first, the UI scale's size and the font the text is drawn in; once it has more rows
//! than its page shows, they scroll. The Glass look lays the same settings out in cards (`GLASS_SIZE`); its Auto-Hunt
//! tab, the classic look's empty Other, opens the Vigrid Auto window.

use std::path::{Path, PathBuf};

use rustnarok_client::grf::Grf;
use rustnarok_client::text::{self, Font};

use crate::glass::{CardIcon, GOLD_TEXT, HEX_SIZE, HexLook, MUTED, SettingsArt, TEXT, centred_text, shadowed};
use crate::options::{self, GraphicsSettings};
use crate::render::{Gpu, Texture};
use crate::sound::{MAX_VOLUME, Settings};
use crate::window::{self, Chrome, Frame, ScrollBar, TITLE_HEIGHT, Thumb, TitleHit};
use crate::{Layer, UI, contains, offset};

const SIZE: [f32; 2] = [400.0, 350.0];
const TITLE: usize = 2374;
/// The tabs (x, width), 18 high at y 17 and overlapping by a pixel: the game's Basic, Effect, Control, Graphics and
/// Other, 72 wide, then this client's Extras in the 45 px left.
// The English message table lacks the newer lines; these words stand in for an empty one.
const TABS: [(f32, f32, usize, &str); 6] = [
    (0.0, 72.0, 4142, "Basic"),
    (71.0, 72.0, 4143, "Effect"),
    (142.0, 72.0, 4144, "Control"),
    (213.0, 72.0, 4145, "Graphics"),
    (284.0, 72.0, 4222, "Other"),
    (355.0, 45.0, usize::MAX, "Extras"),
];
const TAB_HEIGHT: f32 = 18.0;
const TAB_TOP: f32 = 17.0;
pub const BASIC: usize = 0;
pub const EFFECT: usize = 1;
pub const CONTROL: usize = 2;
pub const GRAPHICS: usize = 3;
/// The game's Other, empty here; the Glass look's Auto-Hunt.
const OTHER: usize = 4;
pub const EXTRAS: usize = 5;
/// The pages: 400×288 at (0, 34), outlined in #CECECE (`options::OUTLINE`).
const PAGE_TOP: f32 = 34.0;
const PAGE_HEIGHT: f32 = 288.0;
/// Reset, Apply and Close, 42×20 at y 326.
const BUTTONS: [f32; 3] = [5.0, 301.0, 348.0];
const BUTTON: [f32; 2] = [42.0, 20.0];
const BUTTON_TOP: f32 = 326.0;
/// Every group's heading at (19, 12) inside it.
const HEADING: [f32; 2] = [19.0, 12.0];
/// The skin group, page y 0: "Skin" and the combo box at (110, 9), 182×18 in all: white in a 1 px edge, the skin in
/// use from x 4, and the drop button 18×18 at x 164 (the box opens the list too). The list opens 1 px over the box's
/// bottom (at y 17): 177 wide, white in the same edge, rows 16 high from (1, 1), 5 shown: "<Basic Skin>", then the
/// skins.
const SKIN_TITLE: usize = 1497;
const BASIC_SKIN: usize = 3090;
const COMBO: [f32; 2] = [110.0, 9.0];
const COMBO_SIZE: [f32; 2] = [182.0, 18.0];
const DROP: [f32; 2] = [164.0, 0.0];
const COMBO_TEXT: f32 = 4.0;
const LIST_TOP: f32 = 17.0;
const LIST_WIDTH: f32 = 177.0;
const LIST_ROW: f32 = 16.0;
const LIST_ROWS: usize = 5;
/// The box's and the list's edge, the row of the skin in use, the row under the pointer (but on the one in use).
const COMBO_EDGE: [u8; 4] = [0xC6, 0xC6, 0xC6, 0xFF];
const LIST_IN_USE: [u8; 4] = [0xCE, 0xDE, 0xFF, 0xFF];
const LIST_HOVER: [u8; 4] = [0x73, 0x9C, 0xEF, 0xFF];
/// The sound group, page y 36: "Audio Settings"; rows at y 12 and 36, each with its label (BGM, SFX) at x 110, a
/// slider 174×13 at (152, y − 1), the Off box at (334, y + 1) and "Off" at (348, y).
const SOUND_TOP: f32 = 36.0;
const SOUND_TITLE: usize = 1485;
const SOUND_ROWS: [f32; 2] = [12.0, 36.0];
const SOUND_LABELS: [usize; 2] = [1495, 1496];
const LABEL_X: f32 = 110.0;
const SLIDER_X: f32 = 152.0;
const SLIDER: f32 = 174.0;
const ARROW: f32 = 13.0;
// ponytail: a 24 px thumb with the volume on it; the game's is sized by the bar's page.
const THUMB: f32 = 24.0;
const OFF_BOX: f32 = 334.0;
const OFF_X: f32 = 348.0;
const OFF: (usize, &str) = (4148, "Off");
/// The Effect page's rows, 387×26 from page y 1: the switch at (8, 5), the title at (47, 6), the description 252
/// wide at (138, 6).
const ROW: f32 = 26.0;
/// The Extras page's rows are shorter, 14 of them on the page (`EXTRA_SHOWN`); the rest scroll.
const EXTRA_ROW: f32 = 20.0;
const SWITCH: [f32; 2] = [8.0, 5.0];
const ROW_TITLE: f32 = 47.0;
const ROW_TEXT: f32 = 138.0;
const ROW_TEXT_WIDTH: f32 = 252.0;
// ponytail: the game's rows come from GameSettings.lub, which this data lacks; these are the switches this client
// has, titled and described by their messages, with checkboxes for the game's toggle images.
/// A message id and the words that stand in when the table's line is empty.
type Worded = (usize, &'static str);
/// Effects (/effect), the aura shown (/aura2), the mini aura (/aura), the screen shaking (/quake), the extended damage
/// numbers (the English table lacks their lines, 4164–4166).
const SWITCHES: [(Worded, Worded); 6] = [
    ((3172, "Effects"), (37, "")),
    ((4160, "Show aura"), (3162, "")),
    ((4163, "Mini aura"), (710, "")),
    ((2805, "Screen shake"), (3161, "")),
    ((4164, "Extended damage"), (usize::MAX, "Big damage in thousands (K) or millions (M)")),
    ((usize::MAX, "Reduce flashes"), (usize::MAX, "Casting effects without pulses and bursts of light")),
];
/// The Effect page's row under its switches: how strong the casting effects are, between two arrows.
const VFX_ROW: usize = SWITCHES.len();
const VFX_TITLE: &str = "Casting effects";
/// The Control page's row, laid out as the Effect page's: the game's Quick Slots (TT_QUICK_SLOT_ON_OFF, on at first),
/// the quick slot window. Its words are ours; the game's come from GameSettings.lub, which this data lacks.
const CONTROL_ROWS: [(&str, &str); 1] = [("Quick Slots", "The two quick slots in a window of their own")];
/// The Extras page's rows, laid out as the Effect page's: title and description (`extras`, `extra`).
const EXTRA_ROWS: [(&str, &str); 12] = [
    ("Monster HP", "A hurt monster's HP in numbers under its bar"),
    ("Monster level", "A monster's level after its name"),
    ("Far zoom", "The camera goes out much further"),
    ("Item options", "An item's random options in its name box"),
    ("Cooldown numbers", "Seconds left on a cooling skill's hotkey"),
    ("Exp to 0.01%", "The exp bar's hover with two decimals"),
    ("Kill exp", "Base and job exp over each monster killed"),
    ("UI scale", "The interface grows with the window"),
    ("FPS and ping", "Frames a second and the server's round trip"),
    ("WASD walk", "W A S D walk while battle mode's chat is shut"),
    ("Wheel target", "The wheel picks a monster; Ctrl+wheel zooms"),
    ("Target ring", "A ring under the monster being attacked"),
];
/// The Extras rows under the switches, each a value between a left and a right arrow that step through its choices:
/// the UI scale's size (`options::UI_SIZES`, the right arrow a bigger interface), then the font's name
/// (`text::choices`).
const SIZE_ROW: usize = EXTRA_ROWS.len();
const SIZE_TITLE: &str = "UI size";
const FONT_ROW: usize = SIZE_ROW + 1;
const FONT_TITLE: &str = "Font";
/// The Extras page's rows (the switches, the UI size and the font), the 14 its page shows from the one scrolled to, and
/// its scroll bar at the page's right inside the outline. The bar shows (`ScrollBar` draws nothing while every row
/// fits) once there are more rows than that; then the descriptions and the value rows' arrows end the bar's width sooner
/// than the Effect page's, so keep the descriptions short.
const EXTRA_LINES: usize = FONT_ROW + 1;
const EXTRA_SHOWN: usize = 14;
const BAR_X: f32 = SIZE[0] - 1.0 - ScrollBar::WIDTH;
const EXTRA_TEXT_WIDTH: f32 = if EXTRA_LINES > EXTRA_SHOWN { ROW_TEXT_WIDTH - ScrollBar::WIDTH } else { ROW_TEXT_WIDTH };
const BAR_NAMES: [&str; 3] = ["settings_scroll_up", "settings_scroll_down", "settings_scroll_thumb"];
const FONT_LESS: f32 = ROW_TEXT;
const FONT_MORE: f32 = ROW_TEXT + EXTRA_TEXT_WIDTH - ARROW;
/// The screen mode group, Graphics page y 160: "Screen mode", the Full screen and Window radios at (150, 12) and
/// (270, 12), their labels 17 px right.
const SCREEN_TOP: f32 = 160.0;
const SCREEN_TITLE: (usize, &str) = (4183, "Screen mode");
const SCREEN_RADIOS: [(f32, (usize, &str)); 2] = [(150.0, (4184, "Full screen")), (270.0, (4185, "Window"))];
/// This client's Start maximized under them, in the group at (150, 36): its box, its words 17 px right (under the Full
/// screen radio's). It takes effect at the next start. It's no game option, yet it sits here and not in the Extras: it's
/// about the OS window (as the window's place kept between runs is), not the game's look or play.
const MAXIMIZED: [f32; 2] = [150.0, 36.0];
const MAXIMIZED_WIDTH: f32 = 120.0;
const MAXIMIZED_TITLE: &str = "Start maximized";
/// Real-time HD graphics mode picker on the Graphics page (`Smooth HD` / `Crisp HD` / `Classic`).
const HD_TOP: f32 = 104.0;
const HD_TITLE: &str = "HD graphics";
const HD_LESS: f32 = 150.0;
const HD_MORE: f32 = 310.0;
/// Reset asks first.
pub const RESET_ASKS: usize = 3166;

/// The Glass look, window-local: the tabs under the header, the page's cards, the pointed buttons along the bottom.
const GLASS_SIZE: [f32; 2] = [640.0, 438.0];
const GLASS_TABS: [&str; 6] = ["BASIC", "EFFECTS", "CONTROLS", "GRAPHICS", "AUTO-HUNT", "EXTRAS"];
const GLASS_TAB: [f32; 4] = [18.0, 44.0, 99.0, 26.0];
const GLASS_TAB_STEP: f32 = 101.0;
const GLASS_BUTTONS: [(f32, &str, HexLook, Hit); 3] =
    [(18.0, "RESET", HexLook::Steel, Hit::Reset), (446.0, "APPLY", HexLook::Blue, Hit::Apply), (538.0, "CLOSE", HexLook::Steel, Hit::CloseButton)];
const GLASS_BUTTON_TOP: f32 = 400.0;
/// The cards, each under a heading `GLASS_HEAD` tall.
const GLASS_HEAD: f32 = 36.0;
const GLASS_SKIN_CARD: [f32; 4] = [18.0, 80.0, 604.0, 102.0];
const GLASS_SOUND_CARD: [f32; 4] = [18.0, 194.0, 604.0, 168.0];
const GLASS_HD_CARD: [f32; 4] = [18.0, 80.0, 604.0, 84.0];
const GLASS_SCREEN_CARD: [f32; 4] = [18.0, 176.0, 604.0, 110.0];
const GLASS_AUTO_CARD: [f32; 4] = [18.0, 80.0, 604.0, 130.0];
const GLASS_LABEL_X: f32 = 34.0;
/// The skin's box, and the rows of its list, which opens over the box's bottom edge.
const GLASS_COMBO: [f32; 4] = [194.0, 134.0, 414.0, 30.0];
const GLASS_LIST_ROW: f32 = 22.0;
/// The sound rows, and what stands in each: the arrows, the slider, the volume's box, the Off box with its word.
const GLASS_SOUND_TOP: f32 = 230.0;
const GLASS_SOUND_ROW: f32 = 66.0;
const GLASS_LESS: [f32; 2] = [194.0, 25.0];
const GLASS_MORE: [f32; 2] = [486.0, 25.0];
const GLASS_TRACK: [f32; 4] = [216.0, 23.0, 266.0, 20.0];
const GLASS_VOLUME: [f32; 4] = [514.0, 22.0, 40.0, 22.0];
const GLASS_OFF: [f32; 4] = [566.0, 23.0, 46.0, 20.0];
/// The slider's thumb: it leaves 254 px to go, two a step of the volume.
const GLASS_THUMB: f32 = 12.0;
const GLASS_ARROW: [f32; 2] = [18.0, 16.0];
/// The pages' rows: Effects' and Controls' (`GLASS_ROW_STEP` apart), Extras' (`GLASS_EXTRA_STEP`), and in each the
/// tick, the title and the description, or a value between two arrows.
const GLASS_ROW: [f32; 4] = [28.0, 122.0, 584.0, 26.0];
const GLASS_ROW_STEP: f32 = 30.0;
const GLASS_EXTRA_ROW: [f32; 4] = [28.0, 118.0, if EXTRA_LINES > EXTRA_SHOWN { 570.0 } else { 584.0 }, 18.0];
const GLASS_EXTRA_STEP: f32 = 19.0;
const GLASS_ROW_TITLE: f32 = 30.0;
const GLASS_ROW_TEXT: f32 = 166.0;
const GLASS_BAR: [f32; 2] = [605.0, 11.0];
/// The Graphics page's rows: the HD mode, the two screen modes, Start maximized.
const GLASS_HD_ROW: [f32; 4] = [28.0, 127.0, 584.0, 26.0];
const GLASS_SCREENS: [[f32; 4]; 2] = [[28.0, 220.0, 170.0, 26.0], [204.0, 220.0, 170.0, 26.0]];
const GLASS_SCREEN_NOTE: [f32; 2] = [390.0, 220.0];
const GLASS_SCREEN_WORDS: &str = "Changes when you press APPLY";
const GLASS_MAXIMIZED: [f32; 4] = [28.0, 252.0, 584.0, 26.0];
/// The Auto-Hunt page: this client keeps no such settings, so it says where they are and opens that window.
const GLASS_AUTO_TEXT: [(f32, &str); 2] =
    [(128.0, "Auto-hunt has a window of its own, Vigrid Auto."), (146.0, "The server keeps its settings, so they aren't part of these pages.")];
const GLASS_AUTO_OPEN: [f32; 4] = [34.0, 172.0, HEX_SIZE[0], HEX_SIZE[1]];

/// The window's size in the look shown.
pub fn size() -> [f32; 2] {
    if window::glass() { GLASS_SIZE } else { SIZE }
}

pub struct Assets {
    radio: [Texture; 2],
    /// The skin box's drop button (one look whatever the pointer does).
    drop: Texture,
    /// The skin box's and list's edge, the row in use, the row under the pointer.
    edge: Texture,
    in_use: Texture,
    hover: Texture,
    reset: [Texture; 3],
    apply: [Texture; 3],
    close: [Texture; 3],
    /// The Glass look's own pictures.
    pub art: SettingsArt,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: String| gpu.load_texture(grf, &format!("{UI}{name}.bmp"), false);
        let button = |name: &str| ["", "_a", "_b"].map(|look| image(format!("btn_{name}{look}")));
        Self {
            radio: ["radiobtn_off", "radiobtn_on"].map(|name| image(name.into())),
            drop: image("basic_interface\\txtbox_btn_a".into()),
            edge: gpu.solid(COMBO_EDGE),
            in_use: gpu.solid(LIST_IN_USE),
            hover: gpu.solid(LIST_HOVER),
            reset: button("reset"),
            apply: button("apply"),
            close: button("close"),
            art: SettingsArt::load(gpu),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Close,
    Tab(usize),
    Reset,
    Apply,
    CloseButton,
    /// A sound row's left or right arrow, its track at a volume, its Off box.
    Less(usize),
    More(usize),
    Track(usize, u8),
    Off(usize),
    /// An Effect page switch.
    Switch(usize),
    /// A screen mode radio: full screen or not.
    Screen(bool),
    /// The Start maximized box.
    Maximized,
    /// The HD graphics mode row's left (-1) or right (1) arrow.
    HdMode(isize),
    /// The Extras page's scroll bar.
    Bar,
    /// The font row's left (-1) or right (1) arrow.
    Font(isize),
    /// The UI size row's left (-1, smaller) or right (1, bigger) arrow.
    Size(isize),
    /// The casting effects' left (-1, weaker) or right (1, stronger) arrow.
    Vfx(isize),
    /// The skin's combo box, which opens and shuts its list, and a row of the open list (0 the basic look, then the
    /// skins).
    SkinBox,
    Skin(usize),
    /// The Glass look's minimize button, and its Auto-Hunt page's Open.
    Minimize,
    Auto,
    Title,
    Window,
}

impl Hit {
    /// Its name among the test driver's targets, in the Glass look.
    fn name(self) -> Option<String> {
        let step = |what: &str, by: isize| format!("{what}_{}", if by < 0 { "less" } else { "more" });
        Some(match self {
            Self::Minimize => "settings_minimize".into(),
            Self::Close => "settings_title_close".into(),
            Self::Tab(tab) => format!("settings_tab:{tab}"),
            Self::Reset => "settings_reset".into(),
            Self::Apply => "settings_apply".into(),
            Self::CloseButton => "settings_close".into(),
            Self::Less(row) => format!("sound_less:{row}"),
            Self::More(row) => format!("sound_more:{row}"),
            Self::Track(row, _) => format!("sound_track:{row}"),
            Self::Off(row) => format!("sound_off:{row}"),
            Self::Switch(row) => format!("switch:{row}"),
            Self::Screen(fullscreen) => format!("screen:{}", usize::from(!fullscreen)),
            Self::Maximized => "start_maximized".into(),
            Self::HdMode(by) => step("hd", by),
            Self::Font(by) => step("font", by),
            Self::Size(by) => step("ui_size", by),
            Self::Vfx(by) => step("vfx", by),
            Self::SkinBox => "skin_box".into(),
            Self::Skin(row) => format!("skin:{row}"),
            Self::Auto => "settings_auto_open".into(),
            Self::Bar | Self::Title | Self::Window => return None,
        })
    }
}

/// What a click asks the client to do.
#[derive(Debug, PartialEq)]
pub enum Action {
    /// The sound settings changed.
    Sound,
    /// The effect switches changed.
    Graphics,
    /// Reset asks first (3166).
    AskReset,
    /// Apply: full screen or not.
    Screen(bool),
    /// Opens the Vigrid Auto window.
    OpenAuto,
    Close,
}

pub struct GameSettings {
    pub frame: Frame,
    pub tab: usize,
    /// The slider whose thumb is held.
    dragging: Option<usize>,
    /// The screen mode picked on the Graphics page, until Apply.
    pub fullscreen: bool,
    /// The skins the list offers after the basic look, found when the window opens.
    skins: Vec<String>,
    /// The skin list while it's open: the rows scrolled past.
    list: Option<usize>,
    /// The Extras page's first row shown, and its scroll bar's thumb while held.
    pub extras_first: usize,
    thumb: Thumb,
}

impl GameSettings {
    /// Opens centred on Basic, the screen mode as it is.
    pub fn new(screen: [f32; 2], fullscreen: bool) -> Self {
        let [width, height] = size();
        let mut frame = Frame::new([((screen[0] - width) / 2.0).floor(), ((screen[1] - height) / 2.0).floor()], width);
        frame.open = true;
        Self { frame, tab: BASIC, dragging: None, fullscreen, skins: skins().to_vec(), list: None, extras_first: 0, thumb: Thumb::default() }
    }

    /// The Extras page's scroll bar on screen.
    fn bar(&self) -> ScrollBar {
        if window::glass() {
            let [x, size] = GLASS_BAR;
            let height = EXTRA_SHOWN as f32 * GLASS_EXTRA_STEP - (GLASS_EXTRA_STEP - GLASS_EXTRA_ROW[3]);
            return ScrollBar { at: self.frame.at([x, GLASS_EXTRA_ROW[1]]), height, shown: EXTRA_SHOWN, rows: EXTRA_LINES, first: self.extras_first, size };
        }
        let at = self.frame.at([BAR_X, PAGE_TOP + 1.0]);
        ScrollBar { at, height: PAGE_HEIGHT - 2.0, shown: EXTRA_SHOWN, rows: EXTRA_LINES, first: self.extras_first, size: ScrollBar::WIDTH }
    }

    /// The screen changed size under the window (the Extras' UI scale) and the pointer went from `pointer[0]` to
    /// `pointer[1]`: the window goes with it, so what was under the pointer still is, as far as it stays on `screen`.
    pub fn keep_under(&mut self, pointer: [[f32; 2]; 2], screen: [f32; 2]) {
        let moved = |axis: usize| (self.frame.position[axis] + pointer[1][axis] - pointer[0][axis]).round().min(screen[axis] - size()[axis]).max(0.0);
        self.frame.position = [moved(0), moved(1)];
    }

    /// The look changed while the window is open (a skin picked in it, or Reset): it takes the new look's size about its
    /// middle and stays on `screen`, and lets go of what was held or open in the old one. The classic look has no
    /// minimize button to open it again, so it opens.
    pub fn fit_look(&mut self, screen: [f32; 2]) {
        let [width, height] = size();
        let was = self.frame.rect(height)[2];
        if was == width {
            return;
        }
        let [x, y] = self.frame.position;
        self.frame.set_width(width);
        self.frame.position = [(x + (was - width) / 2.0).floor().min(screen[0] - width).max(0.0), y.min(screen[1] - height).max(0.0)];
        self.frame.minimized &= window::glass();
        self.drop_drag();
        self.drop_thumb();
        self.list = None;
        self.extras_first = self.extras_first.min(self.bar().range());
    }

    /// Where `cursor` is inside the window, if it is.
    fn local(&self, cursor: [f32; 2]) -> Option<[f32; 2]> {
        if window::glass() { crate::glass::tech_local(&self.frame, GLASS_SIZE, cursor) } else { self.frame.local(cursor, SIZE[1]) }
    }

    /// The volume at `x` across the window (the thumb's middle there).
    fn volume_at(x: f32) -> u8 {
        let along = if window::glass() {
            ((x - GLASS_TRACK[0] - GLASS_THUMB / 2.0) / (GLASS_TRACK[2] - GLASS_THUMB)).clamp(0.0, 1.0)
        } else {
            ((x - SLIDER_X - ARROW - THUMB / 2.0) / (SLIDER - 2.0 * ARROW - THUMB)).clamp(0.0, 1.0)
        };
        (along * f32::from(MAX_VOLUME)).round() as u8
    }

    /// The Glass look's controls on screen, window-local, the open skin list's rows before what they cover: what's drawn,
    /// pressed and told to the test driver. A slider's volume here is 0.
    fn glass_controls(&self) -> Vec<(Hit, [f32; 4])> {
        let [minimize, close] = crate::glass::tech_title_buttons(GLASS_SIZE[0]);
        let mut controls = vec![(Hit::Minimize, minimize), (Hit::Close, close)];
        if self.frame.minimized {
            return controls;
        }
        if self.tab == BASIC {
            controls.extend(self.shown_rows().map(|(row, line)| (Hit::Skin(row), glass_list_row(line))));
        }
        let [x, y, width, height] = GLASS_TAB;
        controls.extend((0..GLASS_TABS.len()).map(|tab| (Hit::Tab(tab), [x + tab as f32 * GLASS_TAB_STEP, y, width, height])));
        controls.extend(GLASS_BUTTONS.map(|(x, _, _, hit)| (hit, [x, GLASS_BUTTON_TOP, HEX_SIZE[0], HEX_SIZE[1]])));
        match self.tab {
            BASIC => {
                controls.push((Hit::SkinBox, GLASS_COMBO));
                for row in 0..SOUND_ROWS.len() {
                    let arrow = |[x, y]: [f32; 2]| glass_sound(row, [x, y, GLASS_ARROW[0], GLASS_ARROW[1]]);
                    controls.extend([
                        (Hit::Less(row), arrow(GLASS_LESS)),
                        (Hit::Track(row, 0), glass_sound(row, GLASS_TRACK)),
                        (Hit::More(row), arrow(GLASS_MORE)),
                        (Hit::Off(row), glass_sound(row, GLASS_OFF)),
                    ]);
                }
            }
            EFFECT | CONTROL => {
                controls.extend((0..row_count(self.tab)).map(|row| (Hit::Switch(row), glass_row(self.tab, row))));
                if self.tab == EFFECT {
                    controls.extend([-1, 1].map(Hit::Vfx).into_iter().zip(glass_arrows(glass_row(EFFECT, VFX_ROW))));
                }
            }
            GRAPHICS => {
                controls.extend([-1, 1].map(Hit::HdMode).into_iter().zip(glass_arrows(GLASS_HD_ROW)));
                controls.extend([true, false].map(Hit::Screen).into_iter().zip(GLASS_SCREENS));
                controls.push((Hit::Maximized, GLASS_MAXIMIZED));
            }
            EXTRAS => {
                for (line, row) in self.extras_shown() {
                    let place = glass_row(EXTRAS, line);
                    match row {
                        SIZE_ROW => controls.extend([-1, 1].map(Hit::Size).into_iter().zip(glass_arrows(place))),
                        FONT_ROW => controls.extend([-1, 1].map(Hit::Font).into_iter().zip(glass_arrows(place))),
                        _ => controls.push((Hit::Switch(row), place)),
                    }
                }
            }
            OTHER => controls.push((Hit::Auto, GLASS_AUTO_OPEN)),
            _ => {}
        }
        controls
    }

    /// The Glass look's open skin list, window-local.
    fn glass_list(&self) -> Option<[f32; 4]> {
        let [x, top, width, _] = glass_list_row(0);
        (self.tab == BASIC && self.list.is_some()).then(|| [x - 1.0, top - 1.0, width + 2.0, self.shown_rows().count() as f32 * GLASS_LIST_ROW + 2.0])
    }

    fn hit_glass(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = self.local(cursor)?;
        let hit = self.glass_controls().into_iter().find(|&(_, place)| within(place, local)).map(|(hit, _)| hit);
        Some(match hit {
            Some(hit @ (Hit::Minimize | Hit::Close | Hit::Skin(_))) => hit,
            _ if local[1] < crate::glass::TECH_HEADER_H => Hit::Title,
            // The list's own edge.
            _ if self.glass_list().is_some_and(|list| within(list, local)) => Hit::Window,
            _ if self.tab == EXTRAS && self.bar().hit(cursor).is_some() => Hit::Bar,
            Some(Hit::Track(row, _)) => Hit::Track(row, Self::volume_at(local[0])),
            hit => hit.unwrap_or(Hit::Window),
        })
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        if window::glass() {
            return self.hit_glass(cursor);
        }
        let local = self.local(cursor)?;
        if contains(self.frame.close_button(), window::BUTTON_SIZE, local) {
            return Some(Hit::Close);
        }
        if local[1] < TITLE_HEIGHT {
            return Some(Hit::Title);
        }
        if (TAB_TOP..PAGE_TOP).contains(&local[1]) {
            // The later tab is on top where they overlap.
            return Some(TABS.iter().rposition(|&(x, width, ..)| (x..x + width).contains(&local[0])).map_or(Hit::Window, Hit::Tab));
        }
        for (button, hit) in BUTTONS.into_iter().zip([Hit::Reset, Hit::Apply, Hit::CloseButton]) {
            if contains([button, BUTTON_TOP], BUTTON, local) {
                return Some(hit);
            }
        }
        if self.tab == EXTRAS && self.bar().hit(cursor).is_some() {
            return Some(Hit::Bar);
        }
        let [x, y] = [local[0], local[1] - PAGE_TOP];
        if self.tab == BASIC {
            if let Some(row) = self.list_row([x, y]) {
                return Some(Hit::Skin(row));
            }
            if contains(COMBO, COMBO_SIZE, [x, y]) {
                return Some(Hit::SkinBox);
            }
        }
        Some(match self.tab {
            BASIC => SOUND_ROWS
                .iter()
                .position(|&row| (SOUND_TOP + row - 1.0..SOUND_TOP + row + ARROW).contains(&y))
                .and_then(|row| match x {
                    x if (SLIDER_X..SLIDER_X + ARROW).contains(&x) => Some(Hit::Less(row)),
                    x if (SLIDER_X + SLIDER - ARROW..SLIDER_X + SLIDER).contains(&x) => Some(Hit::More(row)),
                    x if (SLIDER_X..SLIDER_X + SLIDER).contains(&x) => Some(Hit::Track(row, Self::volume_at(x))),
                    x if (OFF_BOX..SIZE[0]).contains(&x) => Some(Hit::Off(row)),
                    _ => None,
                })
                .unwrap_or(Hit::Window),
            // The line on the page, and the row on it as scrolled.
            EXTRAS => {
                let line = ((y - 1.0) / EXTRA_ROW).floor();
                let row =
                    (0.0..EXTRA_SHOWN as f32).contains(&line).then(|| (line as usize, self.extras_first + line as usize)).filter(|&(_, row)| row < EXTRA_LINES);
                let arrow = |line| {
                    [(FONT_LESS, -1), (FONT_MORE, 1)]
                        .into_iter()
                        .find(|&(left, _)| (left..left + ARROW).contains(&x) && (5.0..5.0 + ARROW).contains(&(y - row_top(EXTRAS, line))))
                        .map(|(_, by)| by)
                };
                match row {
                    Some((line, SIZE_ROW)) => arrow(line).map_or(Hit::Window, Hit::Size),
                    Some((line, FONT_ROW)) => arrow(line).map_or(Hit::Window, Hit::Font),
                    Some((_, row)) if x < ROW_TITLE => Hit::Switch(row),
                    _ => Hit::Window,
                }
            }
            EFFECT | CONTROL => {
                let row = ((y - 1.0) / ROW).floor();
                if self.tab == EFFECT && row == VFX_ROW as f32 {
                    let arrow = [(FONT_LESS, -1), (FONT_MORE, 1)].into_iter().find(|&(left, _)| (left..left + ARROW).contains(&x));
                    return Some(arrow.map_or(Hit::Window, |(_, by)| Hit::Vfx(by)));
                }
                if (0.0..row_count(self.tab) as f32).contains(&row) && x < ROW_TITLE { Hit::Switch(row as usize) } else { Hit::Window }
            }
            GRAPHICS if (SCREEN_TOP..SCREEN_TOP + 32.0).contains(&y) => {
                SCREEN_RADIOS.iter().position(|&(radio, _)| (radio..radio + 90.0).contains(&x)).map_or(Hit::Window, |radio| Hit::Screen(radio == 0))
            }
            GRAPHICS if contains([MAXIMIZED[0], SCREEN_TOP + MAXIMIZED[1] - 2.0], [MAXIMIZED_WIDTH, 16.0], [x, y]) => Hit::Maximized,
            GRAPHICS if (HD_TOP + 6.0..HD_TOP + 6.0 + ARROW).contains(&y) => {
                [(HD_LESS, -1), (HD_MORE, 1)].into_iter().find(|&(left, _)| (left..left + ARROW).contains(&x)).map_or(Hit::Window, |(_, by)| Hit::HdMode(by))
            }
            _ => Hit::Window,
        })
    }

    /// The open skin list's row (0 the basic look) at a point on the page.
    fn list_row(&self, [x, y]: [f32; 2]) -> Option<usize> {
        let scroll = self.list?;
        if window::glass() {
            return self.shown_rows().find(|&(_, line)| within(glass_list_row(line), [x, y + PAGE_TOP])).map(|(row, _)| row);
        }
        let line = ((y - list_row_top(0)) / LIST_ROW).floor();
        let shown = self.list_len().saturating_sub(scroll).min(LIST_ROWS);
        ((COMBO[0] + 1.0..COMBO[0] + LIST_WIDTH - 1.0).contains(&x) && (0.0..shown as f32).contains(&line)).then(|| scroll + line as usize)
    }

    /// The open list's rows on screen: (row, line).
    fn shown_rows(&self) -> impl Iterator<Item = (usize, usize)> {
        let scroll = self.list.unwrap_or(usize::MAX);
        (scroll..self.list_len().min(scroll.saturating_add(LIST_ROWS))).map(move |row| (row, row - scroll))
    }

    /// The row of the skin in use: 0 for the basic look, or a skin not in the list.
    fn in_use(&self, graphics: &GraphicsSettings) -> usize {
        self.skins.iter().position(|skin| *skin == graphics.skin).map_or(0, |row| row + 1)
    }

    /// A row of the skin list: the basic look's words (`basic`), then the skins' names.
    fn row_name<'a>(&'a self, row: usize, basic: &'a str) -> &'a str {
        row.checked_sub(1).and_then(|row| self.skins.get(row)).map_or(basic, String::as_str)
    }

    /// The list's rows: the basic look, then the skins.
    fn list_len(&self) -> usize {
        1 + self.skins.len()
    }

    /// The Extras page's rows shown, each with its line on the page: (line, row).
    fn extras_shown(&self) -> impl Iterator<Item = (usize, usize)> {
        let first = self.extras_first;
        (0..EXTRA_SHOWN).map(move |line| (line, first + line)).filter(|&(_, row)| row < EXTRA_LINES)
    }

    /// The mouse wheel over the open skin list scrolls it, and over the window on the Extras page, once that has more rows
    /// than it shows, the page's rows, a row a notch; returns whether it took the wheel.
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32) -> bool {
        let Some(local) = self.local(cursor).filter(|_| !self.frame.minimized) else { return false };
        let over = self.list_row([local[0], local[1] - PAGE_TOP]).is_some();
        let most = self.list_len().saturating_sub(LIST_ROWS);
        let range = self.bar().range();
        match &mut self.list {
            Some(scroll) if over => *scroll = scroll.saturating_add_signed(rows as isize).min(most),
            _ if self.tab == EXTRAS && range > 0 => self.extras_first = self.extras_first.saturating_add_signed(rows as isize).min(range),
            _ => return false,
        }
        true
    }

    /// A press: the title bar grabs the window, a track the thumb there; on the Extras page's scroll bar, an arrow steps
    /// a row, the track pages and the thumb is held. Returns whether the sound changed.
    pub fn press(&mut self, hit: Hit, cursor: [f32; 2], sound: &mut Settings) -> bool {
        match hit {
            Hit::Title => self.frame.start_drag(cursor),
            Hit::Bar => {
                if let Some(first) = self.bar().press(cursor, &mut self.thumb) {
                    self.extras_first = first;
                }
            }
            // An Off sound doesn't move.
            Hit::Track(row, volume) if sound.on[row] => {
                self.dragging = Some(row);
                sound.volume[row] = volume;
                return true;
            }
            _ => {}
        }
        false
    }

    /// A click. The sound and the switches change at once (Start maximized too: it waits for the next start anyway);
    /// the screen mode waits for Apply.
    pub fn click(&mut self, hit: Hit, sound: &mut Settings, graphics: &mut GraphicsSettings) -> Option<Action> {
        // The skin list shuts at any click but on itself.
        let list = self.list.take();
        match hit {
            Hit::SkinBox if list.is_none() => {
                self.list = Some(0);
                None
            }
            Hit::Skin(row) => {
                graphics.skin = self.row_name(row, "").to_owned();
                Some(Action::Graphics)
            }
            Hit::Close | Hit::CloseButton => {
                self.frame.open = false;
                Some(Action::Close)
            }
            Hit::Minimize => {
                self.frame.click_title(TitleHit::Minimize);
                None
            }
            Hit::Auto => Some(Action::OpenAuto),
            Hit::Tab(tab) => {
                self.tab = tab;
                None
            }
            Hit::Reset => Some(Action::AskReset),
            Hit::Apply if self.tab == GRAPHICS => Some(Action::Screen(self.fullscreen)),
            Hit::Less(row) if sound.on[row] => {
                sound.volume[row] = sound.volume[row].saturating_sub(1);
                Some(Action::Sound)
            }
            Hit::More(row) if sound.on[row] => {
                sound.volume[row] = (sound.volume[row] + 1).min(MAX_VOLUME);
                Some(Action::Sound)
            }
            Hit::Off(row) => {
                sound.on[row] = !sound.on[row];
                Some(Action::Sound)
            }
            Hit::Switch(_) if self.tab == CONTROL => {
                graphics.quick_slot = !graphics.quick_slot;
                Some(Action::Graphics)
            }
            Hit::Switch(row) if self.tab == EXTRAS => {
                let on = extra(graphics, row);
                *on = !*on;
                Some(Action::Graphics)
            }
            Hit::Switch(row) => {
                let on = !switch_on(graphics, row);
                set_switch(graphics, row, on);
                Some(Action::Graphics)
            }
            Hit::Screen(fullscreen) => {
                self.fullscreen = fullscreen;
                None
            }
            Hit::Maximized => {
                graphics.start_maximized = !graphics.start_maximized;
                Some(Action::Graphics)
            }
            Hit::HdMode(by) => {
                graphics.hd_mode = options::hd_mode_stepped(graphics.hd_mode, by);
                Some(Action::Graphics)
            }
            Hit::Font(by) => {
                graphics.font = text::stepped(text::choices(), &graphics.font, by).to_owned();
                Some(Action::Graphics)
            }
            Hit::Vfx(by) => {
                graphics.vfx_intensity = options::vfx_stepped(graphics.vfx_intensity, by);
                Some(Action::Graphics)
            }
            // Picking a size turns the UI scale on: off, no size shows.
            Hit::Size(by) => {
                graphics.ui_size = options::ui_size_stepped(graphics.ui_size, by);
                graphics.ui_scale = true;
                Some(Action::Graphics)
            }
            _ => None,
        }
    }

    /// The held thumb (or the window) follows the pointer; returns whether the sound changed.
    pub fn drag_to(&mut self, cursor: [f32; 2], sound: &mut Settings) -> bool {
        self.frame.drag_to(cursor, size()[1]);
        if let Some(first) = self.thumb.first(cursor[1]) {
            self.extras_first = first;
        }
        let Some(row) = self.dragging else { return false };
        let volume = Self::volume_at(cursor[0] - self.frame.position[0]);
        std::mem::replace(&mut sound.volume[row], volume) != volume
    }

    /// Lets go of a slider's thumb or the window; returns whether a slider's thumb was held.
    pub fn drop_drag(&mut self) -> bool {
        self.frame.drop_drag();
        self.dragging.take().is_some()
    }

    /// Lets go of the Extras page's scroll thumb; returns whether it was held.
    pub fn drop_thumb(&mut self) -> bool {
        self.thumb.stop()
    }

    /// The tabs and buttons on screen (for the test driver).
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        let place = |[x, y]: [f32; 2], [width, height]: [f32; 2]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, width, height]
        };
        if window::glass() {
            // The open skin list hides what's under it.
            let covered = |hit: Hit, [x, y, width, height]: [f32; 4]| {
                !matches!(hit, Hit::Skin(_)) && self.glass_list().is_some_and(|list| within(list, [x + width / 2.0, y + height / 2.0]))
            };
            let controls = self.glass_controls().into_iter().filter(|&(hit, at)| !covered(hit, at));
            let mut boxes: Vec<_> = controls.filter_map(|(hit, [x, y, width, height])| Some((hit.name()?, place([x, y], [width, height])))).collect();
            if self.tab == EXTRAS && !self.frame.minimized {
                boxes.extend(BAR_NAMES.map(str::to_owned).into_iter().zip(self.bar().boxes().into_iter().flatten()));
            }
            return boxes;
        }
        let mut boxes: Vec<_> = TABS
            .iter()
            .enumerate()
            .map(|(tab, &(x, width, ..))| (format!("settings_tab:{tab}"), place([x + 1.0, TAB_TOP], [width - 2.0, TAB_HEIGHT])))
            .collect();
        boxes.extend(
            ["settings_reset", "settings_apply", "settings_close"].into_iter().zip(BUTTONS).map(|(name, x)| (name.to_owned(), place([x, BUTTON_TOP], BUTTON))),
        );
        match self.tab {
            BASIC => {
                boxes.extend(
                    SOUND_ROWS.iter().enumerate().map(|(row, &y)| (format!("sound_off:{row}"), place([OFF_BOX, PAGE_TOP + SOUND_TOP + y + 1.0], [10.0, 10.0]))),
                );
                // The skin's box (`skin_box`) and the open list's rows (`skin:<row>`, 0 the basic look).
                boxes.push(("skin_box".into(), place([COMBO[0], PAGE_TOP + COMBO[1]], COMBO_SIZE)));
                boxes.extend(
                    self.shown_rows()
                        .map(|(row, line)| (format!("skin:{row}"), place([COMBO[0] + 1.0, PAGE_TOP + list_row_top(line)], [LIST_WIDTH - 2.0, LIST_ROW]))),
                );
            }
            EFFECT | CONTROL => {
                boxes.extend(
                    (0..row_count(self.tab))
                        .map(|row| (format!("switch:{row}"), place([SWITCH[0], PAGE_TOP + row_top(self.tab, row) + SWITCH[1]], [20.0, 15.0]))),
                );
                if self.tab == EFFECT {
                    let top = PAGE_TOP + row_top(EFFECT, VFX_ROW) + 5.0;
                    boxes.extend([("vfx_less", FONT_LESS), ("vfx_more", FONT_MORE)].map(|(name, x)| (name.to_owned(), place([x, top], [ARROW, ARROW]))));
                }
            }
            // The rows shown: the switches (`switch:<row>`, by their row in the page, scrolled or not), the UI size's
            // and the font's arrows; and the scroll bar's `settings_scroll_up`, `_down` and `_thumb`.
            EXTRAS => {
                for (line, row) in self.extras_shown() {
                    let top = PAGE_TOP + row_top(EXTRAS, line);
                    let names = match row {
                        SIZE_ROW => ["ui_size_less", "ui_size_more"],
                        FONT_ROW => ["font_less", "font_more"],
                        _ => {
                            boxes.push((format!("switch:{row}"), place([SWITCH[0], top + SWITCH[1]], [20.0, 15.0])));
                            continue;
                        }
                    };
                    boxes.extend(names.into_iter().zip([FONT_LESS, FONT_MORE]).map(|(name, x)| (name.to_owned(), place([x, top + 5.0], [ARROW, ARROW]))));
                }
                let bar = self.bar().boxes().into_iter().flatten();
                boxes.extend(BAR_NAMES.map(str::to_owned).into_iter().zip(bar));
            }
            GRAPHICS => {
                boxes.extend(
                    SCREEN_RADIOS
                        .iter()
                        .enumerate()
                        .map(|(radio, &(x, _))| (format!("screen:{radio}"), place([x, PAGE_TOP + SCREEN_TOP + 12.0], [12.0, 12.0]))),
                );
                boxes.push(("start_maximized".into(), place([MAXIMIZED[0], PAGE_TOP + SCREEN_TOP + MAXIMIZED[1] + 1.0], [12.0, 12.0])));
            }
            _ => {}
        }
        boxes
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        options: &'a crate::options::Assets,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        (sound, graphics): (&Settings, &GraphicsSettings),
        pointer: ([f32; 2], bool),
    ) {
        if window::glass() {
            return self.draw_glass(layer, &assets.art, glass, font, messages, (sound, graphics), pointer.0);
        }
        let at = |local: [f32; 2]| self.frame.at(local);
        let message = |id: usize| messages.get(id).map_or("", String::as_str);
        let worded = |words| worded(messages, words);
        let black = [0, 0, 0];
        self.frame.draw_bar(layer, chrome);
        self.frame.draw_bare_title(layer, chrome, message(TITLE), pointer.0);
        let [width, height] = SIZE;
        layer.sprites.push((&chrome.white, at([0.0, TITLE_HEIGHT]), [width, height - TITLE_HEIGHT]));
        // The tabs: white with a #CECECE edge, the open one joined to its page.
        let outline = &options.outline;
        for (tab, &(x, width, label, words)) in TABS.iter().enumerate() {
            let open = tab == self.tab;
            layer.sprites.push((outline, at([x, TAB_TOP]), [width, 1.0]));
            layer.sprites.push((outline, at([x, TAB_TOP]), [1.0, TAB_HEIGHT]));
            layer.sprites.push((outline, at([x + width - 1.0, TAB_TOP]), [1.0, TAB_HEIGHT]));
            layer.sprites.push((&chrome.white, at([x + 1.0, TAB_TOP + 1.0]), [width - 2.0, TAB_HEIGHT - 1.0 + f32::from(u8::from(open))]));
            let text = window::fit(font, &worded((label, words)), width - 6.0);
            let color = if open { black } else { [0x70, 0x70, 0x70] };
            layer.texts.push((text.clone(), at([x + ((width - font.width(&text)) / 2.0).floor(), TAB_TOP + 3.0]), color));
        }
        // The page's outline, under the open tab left open.
        let page = |local: [f32; 2]| at([local[0], PAGE_TOP + local[1]]);
        let (open_x, open_width, ..) = TABS[self.tab];
        layer.sprites.push((outline, page([0.0, 0.0]), [open_x, 1.0]));
        layer.sprites.push((outline, page([open_x + open_width - 1.0, 0.0]), [width - open_x - open_width + 1.0, 1.0]));
        layer.sprites.push((outline, page([0.0, 0.0]), [1.0, PAGE_HEIGHT]));
        layer.sprites.push((outline, page([width - 1.0, 0.0]), [1.0, PAGE_HEIGHT]));
        layer.sprites.push((outline, page([0.0, PAGE_HEIGHT - 1.0]), [width, 1.0]));
        let hit = self.hit(pointer.0);
        match self.tab {
            BASIC => {
                // The skin's box: the skin in use, the drop button over its right end.
                layer.texts.push((message(SKIN_TITLE).to_owned(), page(HEADING), black));
                outlined(layer, page(COMBO), COMBO_SIZE, &assets.edge, &chrome.white);
                let text = window::fit(font, self.row_name(self.in_use(graphics), message(BASIC_SKIN)), DROP[0] - COMBO_TEXT - 5.0);
                layer.texts.push((text, page([COMBO[0] + COMBO_TEXT, COMBO[1] + 1.0 + ((LIST_ROW - font.line_height()) / 2.0).trunc()]), black));
                layer.sprites.push((&assets.drop, page([COMBO[0] + DROP[0], COMBO[1] + DROP[1]]), assets.drop.size));
                let group = |local: [f32; 2]| page([local[0], SOUND_TOP + local[1]]);
                layer.texts.push((message(SOUND_TITLE).to_owned(), group(HEADING), black));
                for (row, (&y, &label)) in SOUND_ROWS.iter().zip(&SOUND_LABELS).enumerate() {
                    layer.texts.push((message(label).trim().to_owned(), group([LABEL_X, y]), black));
                    let [less, more] = &options.arrows;
                    layer.sprites.push((less, group([SLIDER_X, y - 1.0]), less.size));
                    layer.sprites.push((&options.track, group([SLIDER_X + ARROW, y - 1.0]), [SLIDER - 2.0 * ARROW, ARROW]));
                    layer.sprites.push((more, group([SLIDER_X + SLIDER - ARROW, y - 1.0]), more.size));
                    // The thumb, placed by the volume, with the volume on it.
                    let left = SLIDER_X + ARROW + (SLIDER - 2.0 * ARROW - THUMB) * f32::from(sound.volume[row]) / f32::from(MAX_VOLUME);
                    let [start, body, end] = &options.thumb;
                    layer.sprites.push((start, group([left, y - 1.0]), start.size));
                    layer.sprites.push((body, group([left + start.size[0], y - 1.0]), [THUMB - start.size[0] - end.size[0], body.size[1]]));
                    layer.sprites.push((end, group([left + THUMB - end.size[0], y - 1.0]), end.size));
                    let volume = sound.volume[row].to_string();
                    layer.texts.push((volume.clone(), group([left + ((THUMB - font.width(&volume)) / 2.0).floor(), y]), black));
                    let check = &options.check[usize::from(!sound.on[row])];
                    layer.sprites.push((check, group([OFF_BOX, y + 1.0]), check.size));
                    layer.texts.push((worded(OFF), group([OFF_X, y]), black));
                }
            }
            EFFECT | CONTROL | EXTRAS => {
                let rows = switch_rows(self.tab, graphics, messages);
                // Each row on its line: Extras' as scrolled, narrower by the scroll bar.
                let (lines, width): (Vec<(usize, usize)>, _) = if self.tab == EXTRAS {
                    (self.extras_shown().collect(), EXTRA_TEXT_WIDTH)
                } else {
                    ((0..rows.len()).map(|row| (row, row)).collect(), ROW_TEXT_WIDTH)
                };
                for &(line, row) in &lines {
                    let Some((title, text, on)) = rows.get(row) else { continue };
                    let top = row_top(self.tab, line);
                    let check = &options.check[usize::from(*on)];
                    layer.sprites.push((check, page([SWITCH[0], top + SWITCH[1] + 2.0]), check.size));
                    layer.texts.push((window::fit(font, title, ROW_TEXT - ROW_TITLE - 4.0), page([ROW_TITLE, top + 6.0]), black));
                    layer.texts.push((window::fit(font, text, width), page([ROW_TEXT, top + 6.0]), black));
                }
                if self.tab == EFFECT {
                    let top = row_top(EFFECT, VFX_ROW);
                    layer.texts.push((VFX_TITLE.to_owned(), page([ROW_TITLE, top + 6.0]), black));
                    let [less, more] = &options.arrows;
                    layer.sprites.push((less, page([FONT_LESS, top + 5.0]), less.size));
                    layer.sprites.push((more, page([FONT_MORE, top + 5.0]), more.size));
                    let (value, room) = (options::vfx_label(graphics.vfx_intensity), FONT_MORE - FONT_LESS - ARROW);
                    layer.texts.push((value.to_owned(), page([FONT_LESS + ARROW + ((room - font.width(value)) / 2.0).floor(), top + 6.0]), black));
                }
                if self.tab == EXTRAS {
                    // The UI size (the 4:3 screen the interface is as large as on) and the font's name, each centred
                    // between its arrows, when shown.
                    for (row, title, value) in value_rows(graphics) {
                        let Some(&(line, _)) = lines.iter().find(|&&(_, shown)| shown == row) else { continue };
                        let top = row_top(EXTRAS, line);
                        layer.texts.push((title.to_owned(), page([ROW_TITLE, top + 6.0]), black));
                        let [less, more] = &options.arrows;
                        layer.sprites.push((less, page([FONT_LESS, top + 5.0]), less.size));
                        layer.sprites.push((more, page([FONT_MORE, top + 5.0]), more.size));
                        let room = FONT_MORE - FONT_LESS - ARROW;
                        let value = window::fit(font, &value, room - 4.0);
                        layer.texts.push((value.clone(), page([FONT_LESS + ARROW + ((room - font.width(&value)) / 2.0).floor(), top + 6.0]), black));
                    }
                    self.bar().draw(layer, chrome);
                }
            }
            GRAPHICS => {
                let hd_group = |local: [f32; 2]| page([local[0], HD_TOP + local[1]]);
                layer.texts.push((HD_TITLE.to_owned(), hd_group(HEADING), black));
                let [less, more] = &options.arrows;
                layer.sprites.push((less, hd_group([HD_LESS, 6.0]), less.size));
                layer.sprites.push((more, hd_group([HD_MORE, 6.0]), more.size));
                let hd_label = options::HD_MODES[usize::from(graphics.hd_mode.min(2))];
                let room = HD_MORE - HD_LESS - ARROW;
                layer.texts.push((hd_label.to_owned(), hd_group([HD_LESS + ARROW + ((room - font.width(hd_label)) / 2.0).floor(), 7.0]), black));

                let group = |local: [f32; 2]| page([local[0], SCREEN_TOP + local[1]]);
                layer.texts.push((worded(SCREEN_TITLE), group(HEADING), black));
                for (radio, &(x, label)) in SCREEN_RADIOS.iter().enumerate() {
                    let image = &assets.radio[usize::from(self.fullscreen == (radio == 0))];
                    layer.sprites.push((image, group([x, 12.0]), image.size));
                    layer.texts.push((worded(label), group([x + 17.0, 12.0]), black));
                }
                let check = &options.check[usize::from(graphics.start_maximized)];
                layer.sprites.push((check, group([MAXIMIZED[0], MAXIMIZED[1] + 1.0]), check.size));
                layer.texts.push((MAXIMIZED_TITLE.to_owned(), group([MAXIMIZED[0] + 17.0, MAXIMIZED[1]]), black));
            }
            _ => {}
        }
        // The open skin list, over the page and its text (the sound rows' labels and volumes under it): the row in use
        // and the one under the pointer filled.
        // ponytail: more than 5 rows scroll by the wheel alone; the game also has a 13 px scroll bar at the list's right.
        if self.tab == BASIC && self.list.is_some() {
            // Its own segment at this window's place: `window()` would take the shared layer's, above every window.
            let layer = layer.esc(crate::escape::WindowId::GameSettings);
            let shown = self.shown_rows().count() as f32;
            outlined(layer, page([COMBO[0], COMBO[1] + LIST_TOP]), [LIST_WIDTH, shown * LIST_ROW + 2.0], &assets.edge, &chrome.white);
            let in_use = self.in_use(graphics);
            for (row, line) in self.shown_rows() {
                let top = list_row_top(line);
                let fill = if row == in_use { Some(&assets.in_use) } else { (hit == Some(Hit::Skin(row))).then_some(&assets.hover) };
                if let Some(fill) = fill {
                    layer.sprites.push((fill, page([COMBO[0] + 1.0, top]), [LIST_WIDTH - 2.0, LIST_ROW]));
                }
                let text = window::fit(font, self.row_name(row, message(BASIC_SKIN)), LIST_WIDTH - COMBO_TEXT - 4.0);
                layer.texts.push((text, page([COMBO[0] + COMBO_TEXT, top + ((LIST_ROW - font.line_height()) / 2.0).trunc()]), black));
            }
        }
        for ((images, x), target) in [&assets.reset, &assets.apply, &assets.close].into_iter().zip(BUTTONS).zip([Hit::Reset, Hit::Apply, Hit::CloseButton]) {
            let look = if hit == Some(target) { 1 + usize::from(pointer.1) } else { 0 };
            layer.sprites.push((&images[look], at([x, BUTTON_TOP]), BUTTON));
        }
    }

    /// The Glass look: the page's cards, then every control where `glass_controls` has it, the open skin list last.
    #[allow(clippy::too_many_arguments)]
    fn draw_glass<'a>(
        &self,
        layer: &mut Layer<'a>,
        art: &'a SettingsArt,
        glass: &'a crate::glass::Assets,
        font: &Font,
        messages: &[String],
        (sound, graphics): (&Settings, &GraphicsSettings),
        pointer: [f32; 2],
    ) {
        use crate::glass::{draw_hex_button, draw_scroll_bar, draw_tab, heading};
        let at = |local: [f32; 2]| self.frame.at(local);
        let message = |id: usize| messages.get(id).map_or("", |text| text.trim());
        // A line of text in the middle of a row from `y`, `height` tall.
        let line = |[x, y]: [f32; 2], height: f32| at([x, y + ((height - font.line_height()) * 0.5).floor()]);
        let title = heading(messages, TITLE, "GAME SETTINGS");
        // The game menu it's opened from stays up under it: a second panel keeps that from showing through.
        if !self.frame.minimized {
            glass.tech.panel.draw(layer, at([0.0, 8.0]), [GLASS_SIZE[0], GLASS_SIZE[1] - 8.0]);
        }
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), GLASS_SIZE, &title, font.ui_bold_width(&title), self.frame.minimized, pointer);
        if self.frame.minimized {
            return;
        }
        let hit = self.hit(pointer);
        let card = |layer: &mut Layer<'a>, place, icon, words: &str| draw_card(layer, art, glass, font, self.frame.position, place, icon, words);
        // A row with a value between two arrows.
        let value_row = |layer: &mut Layer<'a>, place: [f32; 4], title: &str, value: &str| {
            let [x, y, width, height] = place;
            glass.tech.row_bar.draw(layer, at([x, y]), [width, height]);
            shadowed(layer, title.to_owned(), line([x + GLASS_ROW_TITLE, y], height), TEXT, false);
            let [less, more] = glass_arrows(place);
            let left = less[0] + less[2];
            let value = window::fit(font, value, more[0] - left - 8.0);
            shadowed(layer, value.clone(), centred_text(font, at([left, y]), [more[0] - left, height], &value, false), GOLD_TEXT, false);
        };
        // A row with a tick, a title and what it does.
        let switch_row = |layer: &mut Layer<'a>, [x, y, width, height]: [f32; 4], (title, text, on): (&str, &str, bool), hovered: bool| {
            (if hovered { &glass.slot_hover } else { &glass.tech.row_bar }).draw(layer, at([x, y]), [width, height]);
            let tick = &glass.tech.tick[usize::from(on)];
            layer.sprites.push((tick, at([x + 8.0, y + ((height - tick.size[1]) * 0.5).floor()]), tick.size));
            let title = window::fit(font, title, GLASS_ROW_TEXT - GLASS_ROW_TITLE - 6.0);
            shadowed(layer, title, line([x + GLASS_ROW_TITLE, y], height), if hovered { GOLD_TEXT } else { TEXT }, false);
            shadowed(layer, window::fit(font, text, width - GLASS_ROW_TEXT - 8.0), line([x + GLASS_ROW_TEXT, y], height), MUTED, false);
        };
        let rows = switch_rows(self.tab, graphics, messages);
        // The cards and what isn't a control.
        match self.tab {
            BASIC => {
                card(layer, GLASS_SKIN_CARD, CardIcon::Theme, "INTERFACE THEME");
                let label = worded(messages, (SKIN_TITLE, "Skin"));
                shadowed(layer, label.trim().to_owned(), line([GLASS_LABEL_X, GLASS_COMBO[1]], GLASS_COMBO[3]), TEXT, true);
                card(layer, GLASS_SOUND_CARD, CardIcon::Speaker, &heading(messages, SOUND_TITLE, "AUDIO SETTINGS"));
                for (row, &label) in SOUND_LABELS.iter().enumerate() {
                    let [x, y, width, height] = glass_sound(row, [GLASS_LABEL_X, 0.0, 572.0, GLASS_SOUND_ROW]);
                    if row > 0 {
                        layer.sprites.push((&glass.tech.rule_line, at([x, y]), [width, 1.0]));
                    }
                    shadowed(layer, message(label).to_owned(), line([x, y], height), TEXT, true);
                    let [x, y, width, height] = glass_sound(row, GLASS_VOLUME);
                    glass.input.draw(layer, at([x, y]), [width, height]);
                    let volume = sound.volume[row].to_string();
                    let color = if sound.on[row] { TEXT } else { crate::glass::DISABLED };
                    shadowed(layer, volume.clone(), centred_text(font, at([x, y]), [width, height], &volume, true), color, true);
                }
            }
            EFFECT | CONTROL => {
                let (icon, words) = if self.tab == EFFECT { (CardIcon::Sparkle, "EFFECTS") } else { (CardIcon::Keyboard, "CONTROLS") };
                card(layer, glass_rows_card(rows.len() + usize::from(self.tab == EFFECT)), icon, words);
                if self.tab == EFFECT {
                    value_row(layer, glass_row(EFFECT, VFX_ROW), VFX_TITLE, options::vfx_label(graphics.vfx_intensity));
                }
            }
            GRAPHICS => {
                card(layer, GLASS_HD_CARD, CardIcon::Sparkle, "GRAPHICS");
                value_row(layer, GLASS_HD_ROW, HD_TITLE, options::HD_MODES[usize::from(graphics.hd_mode.min(2))]);
                card(layer, GLASS_SCREEN_CARD, CardIcon::Monitor, &worded(messages, SCREEN_TITLE).trim().to_uppercase());
                shadowed(layer, GLASS_SCREEN_WORDS.to_owned(), line(GLASS_SCREEN_NOTE, GLASS_SCREENS[0][3]), MUTED, false);
            }
            EXTRAS => {
                card(layer, GLASS_EXTRAS_CARD, CardIcon::Gear, "EXTRAS");
                for (row, title, value) in value_rows(graphics) {
                    if let Some((line, _)) = self.extras_shown().find(|&(_, shown)| shown == row) {
                        value_row(layer, glass_row(EXTRAS, line), title, &value);
                    }
                }
                draw_scroll_bar(layer, glass, &self.bar());
            }
            _ => {
                card(layer, GLASS_AUTO_CARD, CardIcon::Target, "AUTO-HUNT");
                for ((y, words), color) in GLASS_AUTO_TEXT.into_iter().zip([TEXT, MUTED]) {
                    shadowed(layer, words.to_owned(), at([GLASS_LABEL_X, y]), color, false);
                }
            }
        }
        layer.sprites.push((&glass.tech.rule_line, at([10.0, GLASS_BUTTON_TOP - 7.0]), [GLASS_SIZE[0] - 20.0, 1.0]));
        for (control, place) in self.glass_controls() {
            let [x, y, width, height] = place;
            let (corner, extent) = (at([x, y]), [width, height]);
            let hovered = hit == Some(control);
            match control {
                Hit::Tab(tab) => draw_tab(layer, glass, font, corner, extent, GLASS_TABS[tab], tab == self.tab, hovered),
                Hit::Reset | Hit::Apply | Hit::CloseButton => {
                    if let Some(&(_, label, look, _)) = GLASS_BUTTONS.iter().find(|(.., button)| *button == control) {
                        draw_hex_button(layer, glass, font, corner, label, look, true, hovered);
                    }
                }
                Hit::Auto => draw_hex_button(layer, glass, font, corner, "OPEN", HexLook::Gold, true, hovered),
                Hit::Less(_) | Hit::More(_) | Hit::HdMode(_) | Hit::Size(_) | Hit::Font(_) | Hit::Vfx(_) => {
                    glass.tech.btn_secondary[usize::from(hovered)].draw(layer, corner, extent);
                    let arrow = &art.arrows[usize::from(matches!(control, Hit::More(_) | Hit::HdMode(1) | Hit::Size(1) | Hit::Font(1) | Hit::Vfx(1)))];
                    layer.sprites.push((arrow, middle(corner, extent, arrow.size), arrow.size));
                }
                Hit::Track(row, _) => {
                    let track = [corner[0], corner[1] + ((height - TRACK_HEIGHT) * 0.5).floor()];
                    glass.input.draw(layer, track, [width, TRACK_HEIGHT]);
                    let left = glass_thumb(sound.volume[row]);
                    // The part up to the thumb glows; an Off sound's doesn't.
                    if sound.on[row] {
                        let filled = [left + GLASS_THUMB / 2.0 - 2.0, TRACK_HEIGHT - 4.0];
                        art.glow.draw(layer, offset(track, [-1.0, -2.0]), [filled[0] + 6.0, TRACK_HEIGHT + 4.0]);
                        art.fill.draw(layer, offset(track, [2.0, 2.0]), filled);
                    }
                    layer.sprites.push((&art.thumb[usize::from(sound.on[row])], offset(corner, [left, 0.0]), art.thumb[0].size));
                }
                Hit::Off(row) => {
                    let tick = &glass.tech.tick[usize::from(!sound.on[row])];
                    layer.sprites.push((tick, offset(corner, [0.0, ((height - tick.size[1]) * 0.5).floor()]), tick.size));
                    let label = window::fit(font, &worded(messages, OFF), width - 18.0);
                    shadowed(layer, label, line([x + 18.0, y], height), if hovered { GOLD_TEXT } else { TEXT }, false);
                }
                Hit::Switch(row) => {
                    if let Some((title, text, on)) = rows.get(row) {
                        switch_row(layer, place, (title, text, *on), hovered);
                    }
                }
                Hit::Maximized => switch_row(layer, place, (MAXIMIZED_TITLE, "From the next start", graphics.start_maximized), hovered),
                Hit::Screen(fullscreen) => {
                    (if hovered { &glass.slot_hover } else { &glass.tech.row_bar }).draw(layer, corner, extent);
                    let radio = &glass.tech.radio[usize::from(self.fullscreen == fullscreen)];
                    layer.sprites.push((radio, offset(corner, [7.0, ((height - radio.size[1]) * 0.5).floor()]), radio.size));
                    let label = window::fit(font, &worded(messages, SCREEN_RADIOS[usize::from(!fullscreen)].1), width - GLASS_ROW_TITLE - 6.0);
                    shadowed(layer, label, line([x + GLASS_ROW_TITLE, y], height), if hovered { GOLD_TEXT } else { TEXT }, false);
                }
                Hit::SkinBox => {
                    glass.tech.node_gold.draw(layer, corner, extent);
                    let drop = [height - 4.0; 2];
                    let drop_at = offset(corner, [width - drop[0] - 2.0, 2.0]);
                    glass.tech.btn_secondary[usize::from(hovered)].draw(layer, drop_at, drop);
                    let arrow = &glass.tech.icon_down_cyan;
                    layer.sprites.push((arrow, middle(drop_at, drop, arrow.size), arrow.size));
                    let name = window::fit(font, self.row_name(self.in_use(graphics), message(BASIC_SKIN)), width - drop[0] - 20.0);
                    shadowed(layer, name, line([x + 10.0, y], height), TEXT, false);
                }
                // The frame draws its own; the list goes over everything.
                _ => {}
            }
        }
        // ponytail: more than 5 rows scroll by the wheel alone, as in the classic look.
        if let Some([x, y, width, height]) = self.glass_list() {
            // Its own segment at this window's place, over the page's text.
            let layer = layer.esc(crate::escape::WindowId::GameSettings);
            // Twice: one alone lets the page's text through.
            for _ in 0..2 {
                glass.tech.node_gold.draw(layer, at([x, y]), [width, height]);
            }
            for (row, place) in self.shown_rows().map(|(row, line)| (row, glass_list_row(line))) {
                let [x, y, width, height] = place;
                let (in_use, hovered) = (row == self.in_use(graphics), hit == Some(Hit::Skin(row)));
                if in_use || hovered {
                    let skin = if in_use { &glass.tech.btn_primary[usize::from(hovered)] } else { &glass.tech.btn_secondary[1] };
                    skin.draw(layer, at([x, y]), [width, height]);
                }
                let name = window::fit(font, self.row_name(row, message(BASIC_SKIN)), width - 18.0);
                shadowed(layer, name, line([x + 9.0, y], height), if hovered { GOLD_TEXT } else { TEXT }, false);
            }
        }
    }
}

/// How thick a Glass slider's track is drawn, in the middle of what takes the press.
const TRACK_HEIGHT: f32 = 10.0;
const GLASS_EXTRAS_CARD: [f32; 4] = [18.0, 80.0, 604.0, 308.0];

/// Whether window-local `point` is in `[x, y, width, height]`.
fn within([x, y, width, height]: [f32; 4], point: [f32; 2]) -> bool {
    contains([x, y], [width, height], point)
}

/// Where a picture `size` big goes to sit in the middle of a box.
fn middle(corner: [f32; 2], extent: [f32; 2], size: [f32; 2]) -> [f32; 2] {
    offset(corner, [((extent[0] - size[0]) * 0.5).floor(), ((extent[1] - size[1]) * 0.5).floor()])
}

/// The Glass look's open skin list's `line`th row.
fn glass_list_row(line: usize) -> [f32; 4] {
    let [x, y, width, height] = GLASS_COMBO;
    [x + 1.0, y + height + line as f32 * GLASS_LIST_ROW, width - 2.0, GLASS_LIST_ROW]
}

/// A place in the Glass look's sound row `row`, from its place in the row.
fn glass_sound(row: usize, [x, y, width, height]: [f32; 4]) -> [f32; 4] {
    [x, GLASS_SOUND_TOP + row as f32 * GLASS_SOUND_ROW + y, width, height]
}

/// How far along its track a Glass slider's thumb starts.
fn glass_thumb(volume: u8) -> f32 {
    ((GLASS_TRACK[2] - GLASS_THUMB) * f32::from(volume) / f32::from(MAX_VOLUME)).round()
}

/// The Glass look's row on a page's `line`.
fn glass_row(tab: usize, line: usize) -> [f32; 4] {
    let ([x, y, width, height], step) = if tab == EXTRAS { (GLASS_EXTRA_ROW, GLASS_EXTRA_STEP) } else { (GLASS_ROW, GLASS_ROW_STEP) };
    [x, y + line as f32 * step, width, height]
}

/// The card round Effects' or Controls' rows.
fn glass_rows_card(rows: usize) -> [f32; 4] {
    let [x, y, width, _] = GLASS_EXTRAS_CARD;
    [x, y, width, GLASS_ROW[1] - y + rows as f32 * GLASS_ROW_STEP + 4.0]
}

/// The left and the right arrow of a Glass row with a value.
fn glass_arrows([x, y, width, height]: [f32; 4]) -> [[f32; 4]; 2] {
    let top = y + ((height - GLASS_ARROW[1]) * 0.5).floor();
    [x + GLASS_ROW_TEXT, x + width - 8.0 - GLASS_ARROW[0]].map(|x| [x, top, GLASS_ARROW[0], GLASS_ARROW[1]])
}

/// A card at `place` in the window at `window`: its heading's strip with a gold icon, gold words and a thin gold line.
#[allow(clippy::too_many_arguments)]
fn draw_card<'a>(
    layer: &mut Layer<'a>,
    art: &'a SettingsArt,
    glass: &'a crate::glass::Assets,
    font: &Font,
    window: [f32; 2],
    [x, y, width, height]: [f32; 4],
    icon: CardIcon,
    words: &str,
) {
    let corner = offset(window, [x, y]);
    glass.tech.row_bar.draw(layer, corner, [width, height]);
    glass.tech.section_bar.draw(layer, corner, [width, GLASS_HEAD]);
    let icon = art.icon(icon);
    layer.sprites.push((icon, offset(corner, [14.0, ((GLASS_HEAD - icon.size[1]) * 0.5).floor()]), icon.size));
    shadowed(layer, words.to_owned(), offset(corner, [38.0, ((GLASS_HEAD - font.line_height()) * 0.5).floor()]), GOLD_TEXT, true);
    let left = 38.0 + font.label_width(words, true).ceil() + 10.0;
    let bullet = &glass.tech.bullet_diamond;
    layer.sprites.push((bullet, offset(corner, [left, ((GLASS_HEAD - bullet.size[1]) * 0.5).floor()]), bullet.size));
    let rule = left + bullet.size[0].ceil() + 2.0;
    layer.sprites.push((&glass.tech.line_gold, offset(corner, [rule, GLASS_HEAD / 2.0]), [(width - 14.0 - rule).max(0.0), 1.0]));
}

/// A message, or the words that stand in for an empty one.
fn worded(messages: &[String], (id, words): Worded) -> String {
    messages.get(id).filter(|text| !text.trim().is_empty()).map_or(words, String::as_str).to_owned()
}

/// A page's switches: title, description, and whether each is on.
fn switch_rows(tab: usize, graphics: &GraphicsSettings, messages: &[String]) -> Vec<(String, String, bool)> {
    let title = |title| worded(messages, title).trim_end_matches(" ON").to_owned();
    match tab {
        EFFECT => SWITCHES.iter().enumerate().map(|(row, &(name, text))| (title(name), worded(messages, text), switch_on(graphics, row))).collect(),
        CONTROL => CONTROL_ROWS.iter().map(|&(title, text)| (title.to_owned(), text.to_owned(), graphics.quick_slot)).collect(),
        EXTRAS => EXTRA_ROWS.iter().zip(extras(graphics)).map(|(&(title, text), on)| (title.to_owned(), text.to_owned(), on)).collect(),
        _ => Vec::new(),
    }
}

/// The Extras page's rows with a value: (row, title, value).
fn value_rows(graphics: &GraphicsSettings) -> [(usize, &'static str, String); 2] {
    let choices = text::choices();
    [(SIZE_ROW, SIZE_TITLE, size_label(graphics.ui_size)), (FONT_ROW, FONT_TITLE, choices[text::index_of(choices, &graphics.font)].name.clone())]
}

/// The page y of the open skin list's `line`th row.
fn list_row_top(line: usize) -> f32 {
    COMBO[1] + LIST_TOP + 1.0 + line as f32 * LIST_ROW
}

/// A box `size` at `corner`: `fill` inside a 1 px `edge`.
fn outlined<'a>(layer: &mut Layer<'a>, corner: [f32; 2], size: [f32; 2], edge: &'a Texture, fill: &'a Texture) {
    layer.sprites.push((edge, corner, size));
    layer.sprites.push((fill, [corner[0] + 1.0, corner[1] + 1.0], [size[0] - 2.0, size[1] - 2.0]));
}

/// The client folder with the game's files: `RUSTNAROK_CLIENT_DATA`, or the folder `RUSTNAROK_CLIENT_GRF` is in.
pub fn client_folder() -> PathBuf {
    std::env::var("RUSTNAROK_CLIENT_DATA")
        .ok()
        .filter(|root| !root.is_empty() && root != "none")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("RUSTNAROK_CLIENT_GRF").ok().filter(|path| !path.is_empty()).and_then(|path| Path::new(&path).parent().map(Path::to_path_buf))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The client folder's `Skin` folder: each directory in it is a skin.
fn skins_root() -> PathBuf {
    let base = client_folder();
    let upper = base.join("Skin");
    if upper.is_dir() {
        upper
    } else {
        let lower = base.join("skin");
        if lower.is_dir() { lower } else { upper }
    }
}

/// Where the skin named `name` keeps its images.
pub fn skin_folder(name: &str) -> PathBuf {
    skins_root().join(name)
}

/// The skins the list offers after the basic look: the built-in Vigrid `Glass` skin plus the folders in `Skin`, found
/// once (new folders show after a restart).
// ponytail: folders only; the game also takes a skin packed in a .zip there.
pub fn skins() -> &'static [String] {
    static SKINS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SKINS.get_or_init(|| with_builtin_skins(skins_in(&skins_root())))
}

fn with_builtin_skins(mut names: Vec<String>) -> Vec<String> {
    if !names.iter().any(|name| name.eq_ignore_ascii_case(crate::window::GLASS_SKIN)) {
        names.insert(0, crate::window::GLASS_SKIN.to_owned());
    }
    names
}

fn skins_in(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    // By name, as Windows lists them.
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// Reset: the sound, the effect switches and the Extras back to their defaults (the screen mode and Start maximized stay).
pub fn reset(sound: &mut Settings, graphics: &mut GraphicsSettings) {
    *sound = Settings::default();
    *graphics = GraphicsSettings { fullscreen: graphics.fullscreen, start_maximized: graphics.start_maximized, ..GraphicsSettings::default() };
}

/// The UI size row's words for a size of `rows`: the 4:3 screen the interface is as large as on.
fn size_label(rows: u16) -> String {
    format!("As at {}x{rows}", u32::from(rows) * 4 / 3)
}

/// A page's row height: Effect's and Control's are the game's 26 px, Extras' shorter.
fn row_height(tab: usize) -> f32 {
    if tab == EXTRAS { EXTRA_ROW } else { ROW }
}

/// Where the 26 px layout of the row on a page's `line` starts, its contents centred in the page's row height
/// (`row_height`).
fn row_top(tab: usize, line: usize) -> f32 {
    let height = row_height(tab);
    1.0 + line as f32 * height - (ROW - height) / 2.0
}

/// How many switch rows Effect or Control has.
fn row_count(tab: usize) -> usize {
    if tab == EFFECT { SWITCHES.len() } else { CONTROL_ROWS.len() }
}

/// Whether an Effect page switch is on: effects shown, the aura shown, the mini aura, the screen shaking, the extended
/// damage numbers, fewer flashes.
pub fn switch_on(graphics: &GraphicsSettings, row: usize) -> bool {
    match row {
        0 => graphics.effects_on,
        1 => !graphics.aura_off,
        2 => !graphics.aura,
        3 => graphics.quake,
        4 => graphics.extended_damage,
        _ => graphics.reduce_flash,
    }
}

/// The Extras page's switches, in its rows' order: monster HP, monster level, far zoom, item options, cooldown numbers,
/// exp to a hundredth, exp over monsters, the interface's scale, the frames a second and ping, WASD walking, the
/// wheel's target, the target ring.
fn extras(graphics: &GraphicsSettings) -> [bool; 12] {
    [
        graphics.monster_hp,
        graphics.monster_level,
        graphics.far_zoom,
        graphics.item_options,
        graphics.cooldown_numbers,
        graphics.exp_hundredths,
        graphics.kill_exp,
        graphics.ui_scale,
        graphics.fps_ping,
        graphics.wasd_walk,
        graphics.wheel_target,
        graphics.target_ring,
    ]
}

fn extra(graphics: &mut GraphicsSettings, row: usize) -> &mut bool {
    match row {
        0 => &mut graphics.monster_hp,
        1 => &mut graphics.monster_level,
        2 => &mut graphics.far_zoom,
        3 => &mut graphics.item_options,
        4 => &mut graphics.cooldown_numbers,
        5 => &mut graphics.exp_hundredths,
        6 => &mut graphics.kill_exp,
        7 => &mut graphics.ui_scale,
        8 => &mut graphics.fps_ping,
        9 => &mut graphics.wasd_walk,
        10 => &mut graphics.wheel_target,
        _ => &mut graphics.target_ring,
    }
}

fn set_switch(graphics: &mut GraphicsSettings, row: usize, on: bool) {
    match row {
        0 => graphics.effects_on = on,
        1 => graphics.aura_off = !on,
        2 => graphics.aura = !on,
        3 => graphics.quake = on,
        4 => graphics.extended_damage = on,
        _ => graphics.reduce_flash = on,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_centred_with_six_tabs_and_three_buttons() {
        let window = GameSettings::new([1024.0, 768.0], false);
        assert_eq!(window.frame.position, [312.0, 209.0]);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        assert_eq!(window.hit(at([386.0 + 5.0, 8.0])), Some(Hit::Close));
        assert_eq!(window.hit(at([71.5, 20.0])), Some(Hit::Tab(1)), "the later tab on top");
        assert_eq!(window.hit(at([300.0, 25.0])), Some(Hit::Tab(4)));
        assert_eq!(window.hit(at([355.5, 25.0])), Some(Hit::Tab(EXTRAS)), "Extras on top of Other");
        assert_eq!(window.hit(at([399.0, 25.0])), Some(Hit::Tab(EXTRAS)));
        assert_eq!(window.hit(at([10.0, 330.0])), Some(Hit::Reset));
        assert_eq!(window.hit(at([305.0, 330.0])), Some(Hit::Apply));
        assert_eq!(window.hit(at([350.0, 330.0])), Some(Hit::CloseButton));
        assert_eq!(window.hit([0.0, 0.0]), None);
    }

    #[test]
    fn sound_rows_step_by_one_and_turn_off() {
        let mut window = GameSettings::new([1024.0, 768.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        let row = |row: usize| PAGE_TOP + SOUND_TOP + SOUND_ROWS[row] + 4.0;
        assert_eq!(window.hit(at([SLIDER_X + 2.0, row(0)])), Some(Hit::Less(0)));
        assert_eq!(window.hit(at([SLIDER_X + SLIDER - 2.0, row(1)])), Some(Hit::More(1)));
        assert_eq!(window.hit(at([SLIDER_X + ARROW + 1.0, row(0)])), Some(Hit::Track(0, 0)));
        assert_eq!(window.hit(at([SLIDER_X + SLIDER - ARROW - 1.0, row(0)])), Some(Hit::Track(0, MAX_VOLUME)));
        assert_eq!(window.hit(at([OFF_BOX + 3.0, row(1)])), Some(Hit::Off(1)));
        assert_eq!(window.click(Hit::More(0), &mut sound, &mut graphics), Some(Action::Sound));
        assert_eq!(sound.volume[0], 101);
        assert_eq!(window.click(Hit::Off(0), &mut sound, &mut graphics), Some(Action::Sound));
        assert!(!sound.on[0]);
        // Off, the slider doesn't move.
        assert_eq!(window.click(Hit::Less(0), &mut sound, &mut graphics), None);
        assert!(!window.press(Hit::Track(0, 5), at([0.0, 0.0]), &mut sound));
        assert!(window.press(Hit::Track(1, 20), at([0.0, 0.0]), &mut sound));
        assert!(window.drag_to(at([SLIDER_X + SLIDER / 2.0, 0.0]), &mut sound));
        assert_eq!(sound.volume[1], 64);
        assert!(window.drop_drag());
    }

    #[test]
    fn switches_effects_and_waits_for_apply_on_the_screen_mode() {
        let mut window = GameSettings::new([1024.0, 768.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        window.click(Hit::Tab(EFFECT), &mut sound, &mut graphics);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        assert_eq!(window.hit(at([12.0, PAGE_TOP + 1.0 + ROW + 8.0])), Some(Hit::Switch(1)));
        assert_eq!(window.click(Hit::Switch(0), &mut sound, &mut graphics), Some(Action::Graphics));
        assert!(!graphics.effects_on);
        window.click(Hit::Switch(1), &mut sound, &mut graphics);
        assert!(graphics.aura_off);
        window.click(Hit::Switch(2), &mut sound, &mut graphics);
        assert!(!graphics.aura && switch_on(&graphics, 2));
        // The extended damage numbers start on, like the game's.
        assert!(switch_on(&graphics, 4));
        window.click(Hit::Switch(4), &mut sound, &mut graphics);
        assert!(!graphics.extended_damage);
        // Fewer flashes start off; under them the casting effects step down from full and stop there.
        window.click(Hit::Switch(5), &mut sound, &mut graphics);
        assert!(graphics.reduce_flash && switch_on(&graphics, 5));
        let row = PAGE_TOP + 1.0 + VFX_ROW as f32 * ROW + 8.0;
        assert_eq!((window.hit(at([FONT_LESS + 3.0, row])), window.hit(at([FONT_MORE + 3.0, row]))), (Some(Hit::Vfx(-1)), Some(Hit::Vfx(1))));
        assert_eq!(window.hit(at([12.0, row])), Some(Hit::Window), "no switch on that row");
        window.click(Hit::Vfx(-1), &mut sound, &mut graphics);
        assert_eq!((graphics.vfx_intensity, options::vfx_label(graphics.vfx_intensity)), (70, "Medium"));
        // Apply does nothing but on the Graphics page, where it sets the screen mode picked.
        assert_eq!(window.click(Hit::Apply, &mut sound, &mut graphics), None);
        window.click(Hit::Tab(GRAPHICS), &mut sound, &mut graphics);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        assert_eq!(window.hit(at([152.0, PAGE_TOP + SCREEN_TOP + 14.0])), Some(Hit::Screen(true)));
        window.click(Hit::Screen(true), &mut sound, &mut graphics);
        assert_eq!(window.click(Hit::Apply, &mut sound, &mut graphics), Some(Action::Screen(true)));
        // Start maximized, under the radios, changes at once; Reset keeps it.
        assert_eq!(window.hit(at([152.0, PAGE_TOP + SCREEN_TOP + MAXIMIZED[1] + 5.0])), Some(Hit::Maximized));
        assert_eq!(window.hit(at([200.0, PAGE_TOP + SCREEN_TOP + MAXIMIZED[1] + 5.0])), Some(Hit::Maximized), "its words too");
        assert_eq!(window.click(Hit::Maximized, &mut sound, &mut graphics), Some(Action::Graphics));
        assert!(graphics.start_maximized);
        assert!(window.button_boxes().iter().any(|(name, _)| name == "start_maximized"));
        reset(&mut sound, &mut graphics);
        assert!(graphics.start_maximized);
        assert_eq!(window.click(Hit::Reset, &mut sound, &mut graphics), Some(Action::AskReset));
        assert_eq!(window.click(Hit::CloseButton, &mut sound, &mut graphics), Some(Action::Close));
        assert!(!window.frame.open);
    }

    #[test]
    fn control_has_the_quick_slots_switch_on_at_first() {
        let mut window = GameSettings::new([1024.0, 768.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        assert!(graphics.quick_slot);
        window.click(Hit::Tab(CONTROL), &mut sound, &mut graphics);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        assert_eq!(window.hit(at([12.0, PAGE_TOP + 1.0 + 8.0])), Some(Hit::Switch(0)));
        assert_eq!(window.hit(at([12.0, PAGE_TOP + 1.0 + ROW + 8.0])), Some(Hit::Window), "one row only");
        assert_eq!(window.click(Hit::Switch(0), &mut sound, &mut graphics), Some(Action::Graphics));
        assert!(!graphics.quick_slot);
        assert_eq!(graphics, GraphicsSettings { quick_slot: false, ..GraphicsSettings::default() }, "nothing else moved");
        assert!(window.button_boxes().iter().any(|(name, _)| name == "switch:0"));
        reset(&mut sound, &mut graphics);
        assert!(graphics.quick_slot);
    }

    /// The font row's arrows step through the fonts found and back; Reset puts Tahoma back.
    #[test]
    fn the_font_row_steps_through_the_fonts() {
        let mut window = GameSettings::new([1024.0, 768.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        assert_eq!(graphics.font, text::DEFAULT);
        window.click(Hit::Tab(EXTRAS), &mut sound, &mut graphics);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        let row = PAGE_TOP + 1.0 + FONT_ROW as f32 * EXTRA_ROW + 6.0;
        assert_eq!(window.hit(at([FONT_LESS + 3.0, row])), Some(Hit::Font(-1)));
        assert_eq!(window.hit(at([FONT_MORE + 3.0, row])), Some(Hit::Font(1)));
        assert_eq!(window.hit(at([FONT_LESS + 40.0, row])), Some(Hit::Window), "the name itself does nothing");
        assert_eq!(window.hit(at([12.0, row])), Some(Hit::Window), "no switch on the font row");
        let names = ["font_less", "font_more"];
        assert!(names.iter().all(|name| window.button_boxes().iter().any(|(target, _)| target == name)));
        assert_eq!(window.click(Hit::Font(1), &mut sound, &mut graphics), Some(Action::Graphics));
        assert_eq!(graphics.font, text::stepped(text::choices(), text::DEFAULT, 1));
        assert_eq!(graphics, GraphicsSettings { font: graphics.font.clone(), ..GraphicsSettings::default() }, "nothing else moved");
        window.click(Hit::Font(-1), &mut sound, &mut graphics);
        assert_eq!(graphics.font, text::DEFAULT);
        window.click(Hit::Font(-1), &mut sound, &mut graphics);
        reset(&mut sound, &mut graphics);
        assert_eq!(graphics, GraphicsSettings::default());
        // Not on the other pages.
        window.click(Hit::Tab(EFFECT), &mut sound, &mut graphics);
        assert_eq!(window.hit(at([FONT_MORE + 3.0, row])), Some(Hit::Window));
        assert!(!window.button_boxes().iter().any(|(target, _)| target == "font_more"));
    }

    /// The UI size row's arrows step the interface's size, stopping at the ends, and turn the UI scale on; the window
    /// then stays under the pointer as the screen changes size, so the arrow can be clicked again.
    #[test]
    fn the_ui_size_row_steps_through_the_sizes() {
        let mut window = GameSettings::new([1440.0, 900.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        assert_eq!((graphics.ui_scale, graphics.ui_size), (false, 768));
        window.click(Hit::Tab(EXTRAS), &mut sound, &mut graphics);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        let row = PAGE_TOP + 1.0 + SIZE_ROW as f32 * EXTRA_ROW + 6.0;
        assert_eq!(window.hit(at([FONT_LESS + 3.0, row])), Some(Hit::Size(-1)));
        assert_eq!(window.hit(at([FONT_MORE + 3.0, row])), Some(Hit::Size(1)));
        assert_eq!(window.hit(at([FONT_MORE + 3.0, row + EXTRA_ROW])), Some(Hit::Font(1)), "the font row under it");
        // Under it the page ends (the footer's Close button is there): no third row of arrows.
        assert!(!matches!(window.hit(at([FONT_MORE + 3.0, row + 2.0 * EXTRA_ROW])), Some(Hit::Size(_) | Hit::Font(_))), "no third row");
        assert_eq!(window.hit(at([FONT_LESS + 40.0, row])), Some(Hit::Window));
        assert!(["ui_size_less", "ui_size_more", "font_less", "font_more"].iter().all(|name| window.button_boxes().iter().any(|(target, _)| target == name)));
        // A smaller size, and the UI scale is on at it.
        assert_eq!(window.click(Hit::Size(-1), &mut sound, &mut graphics), Some(Action::Graphics));
        assert_eq!((graphics.ui_scale, graphics.ui_size, graphics.ui_rows()), (true, 864, Some(864.0)));
        assert_eq!(graphics, GraphicsSettings { ui_scale: true, ui_size: 864, ..GraphicsSettings::default() }, "nothing else moved");
        window.click(Hit::Size(1), &mut sound, &mut graphics);
        window.click(Hit::Size(1), &mut sound, &mut graphics);
        assert_eq!(graphics.ui_size, 768, "the largest: the right arrow stops");
        assert_eq!([768, 864, 1440].map(size_label), ["As at 1024x768", "As at 1152x864", "As at 1920x1440"]);
        // The screen turns from 1440x900 to 1228x768 and the pointer, on the right arrow, from one place to another:
        // the arrow is under it still.
        let on_arrow = at([FONT_MORE + 3.0, row]);
        let now = [on_arrow[0] * 768.0 / 900.0, on_arrow[1] * 768.0 / 900.0];
        window.keep_under([on_arrow, now], [1228.0, 768.0]);
        assert_eq!(window.hit(now), Some(Hit::Size(1)));
        // But the window stays on the screen.
        window.keep_under([now, [2000.0, 2000.0]], [1228.0, 768.0]);
        assert_eq!(window.frame.position, [1228.0 - SIZE[0], 768.0 - SIZE[1]]);
        reset(&mut sound, &mut graphics);
        assert_eq!((graphics.ui_scale, graphics.ui_size), (false, 768));
    }

    /// Basic's skin box opens a list of the basic look then the skins (the folders in `Skin`, by name); a row picks
    /// one, any click shuts the list, and Reset puts the basic look back.
    #[test]
    fn the_skin_box_lists_the_skins_and_picks_one() {
        let root = std::env::temp_dir().join(format!("rustnarok-skins-{}", std::process::id()));
        for name in ["Spring", "Autumn", "dusk"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        std::fs::write(root.join("colorchip.bmp"), b"not a skin").unwrap();
        let found = skins_in(&root);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, ["Autumn", "dusk", "Spring"]);
        assert!(skins_in(&root).is_empty(), "no Skin folder, no skins");
        assert_eq!(with_builtin_skins(Vec::new()), ["Glass"]);
        assert_eq!(with_builtin_skins(vec!["valkyrie".into()]), ["Glass", "valkyrie"]);
        assert_eq!(with_builtin_skins(vec!["Glass".into(), "valkyrie".into()]), ["Glass", "valkyrie"]);

        let mut window = GameSettings::new([1024.0, 768.0], false);
        window.skins = (1..=6).map(|n| format!("skin {n}")).collect();
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        assert_eq!(graphics.skin, crate::window::GLASS_SKIN, "Vigrid Glass look at first");
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        let [x, y] = [COMBO[0] + DROP[0] + 5.0, PAGE_TOP + COMBO[1] + 5.0];
        assert_eq!(window.hit(at([x, y])), Some(Hit::SkinBox), "the drop button");
        assert_eq!(window.hit(at([COMBO[0] + 5.0, y])), Some(Hit::SkinBox), "the box");
        assert_eq!(window.hit(at([x, y + 2.0 * LIST_ROW])), Some(Hit::Window), "no list yet");
        assert_eq!(window.click(Hit::SkinBox, &mut sound, &mut graphics), None);
        // Five rows under the box: the basic look, then the first four skins; the wheel shows the rest.
        assert_eq!(window.hit(at([x, y + LIST_ROW])), Some(Hit::Skin(0)));
        assert_eq!(window.hit(at([x, y + 5.0 * LIST_ROW])), Some(Hit::Skin(4)));
        assert_eq!(window.hit(at([x, y + 6.0 * LIST_ROW])), Some(Hit::Window), "five rows shown");
        assert!(window.wheel(at([x, y + LIST_ROW]), 9));
        assert_eq!(window.hit(at([x, y + 5.0 * LIST_ROW])), Some(Hit::Skin(6)), "scrolled to the end");
        assert!(!window.wheel(at([x, y + 9.0 * LIST_ROW]), 1), "not over the list");
        let names: Vec<_> = window.button_boxes().into_iter().map(|(name, _)| name).filter(|name| name.starts_with("skin")).collect();
        assert_eq!(names, ["skin_box", "skin:2", "skin:3", "skin:4", "skin:5", "skin:6"]);
        assert_eq!(window.click(Hit::Skin(3), &mut sound, &mut graphics), Some(Action::Graphics));
        assert_eq!(graphics.skin, "skin 3");
        assert_eq!(window.hit(at([x, y + LIST_ROW])), Some(Hit::Window), "the list shut");
        assert_eq!(graphics, GraphicsSettings { skin: "skin 3".into(), ..GraphicsSettings::default() }, "nothing else moved");
        // A click on the box shuts an open list; one elsewhere does too.
        window.click(Hit::SkinBox, &mut sound, &mut graphics);
        window.click(Hit::SkinBox, &mut sound, &mut graphics);
        assert_eq!(window.hit(at([x, y + LIST_ROW])), Some(Hit::Window));
        window.click(Hit::SkinBox, &mut sound, &mut graphics);
        window.click(Hit::Window, &mut sound, &mut graphics);
        assert_eq!(window.hit(at([x, y + LIST_ROW])), Some(Hit::Window));
        window.click(Hit::SkinBox, &mut sound, &mut graphics);
        window.click(Hit::Skin(0), &mut sound, &mut graphics);
        assert_eq!(graphics.skin, "", "the basic look again");
        graphics.skin = "skin 1".into();
        reset(&mut sound, &mut graphics);
        assert_eq!(graphics.skin, crate::window::GLASS_SKIN);
        // Only on Basic.
        window.click(Hit::Tab(EFFECT), &mut sound, &mut graphics);
        assert_eq!(window.hit(at([x, y])), Some(Hit::Window));
    }

    #[test]
    fn extras_start_off_and_switch_on_their_own_page() {
        let mut window = GameSettings::new([1024.0, 768.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        assert_eq!(extras(&graphics), [false; 12]);
        window.click(Hit::Tab(EXTRAS), &mut sound, &mut graphics);
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        let row = |row: f32| PAGE_TOP + 1.0 + row * EXTRA_ROW + 6.0;
        assert_eq!(window.hit(at([12.0, row(2.0)])), Some(Hit::Switch(2)));
        assert_eq!(window.hit(at([12.0, row(11.0)])), Some(Hit::Switch(11)));
        assert_eq!(window.hit(at([12.0, row(12.0)])), Some(Hit::Window), "twelve switches, then the UI size");
        // The last line shown still ends inside the page, and one more wouldn't.
        let bottom = |line| row_top(EXTRAS, line) + ROW - (ROW - EXTRA_ROW) / 2.0;
        assert!(bottom(EXTRA_SHOWN - 1) <= PAGE_HEIGHT && bottom(EXTRA_SHOWN) > PAGE_HEIGHT);
        assert_eq!(window.click(Hit::Switch(2), &mut sound, &mut graphics), Some(Action::Graphics));
        assert!(graphics.far_zoom);
        window.click(Hit::Switch(0), &mut sound, &mut graphics);
        window.click(Hit::Switch(1), &mut sound, &mut graphics);
        window.click(Hit::Switch(3), &mut sound, &mut graphics);
        window.click(Hit::Switch(4), &mut sound, &mut graphics);
        window.click(Hit::Switch(5), &mut sound, &mut graphics);
        window.click(Hit::Switch(6), &mut sound, &mut graphics);
        window.click(Hit::Switch(7), &mut sound, &mut graphics);
        for switch in 8..12 {
            window.click(Hit::Switch(switch), &mut sound, &mut graphics);
        }
        assert_eq!(extras(&graphics), [true; 12]);
        // The Effect page's switches didn't move.
        let all = GraphicsSettings {
            monster_hp: true,
            monster_level: true,
            far_zoom: true,
            item_options: true,
            cooldown_numbers: true,
            exp_hundredths: true,
            kill_exp: true,
            ui_scale: true,
            fps_ping: true,
            wasd_walk: true,
            wheel_target: true,
            target_ring: true,
            ..GraphicsSettings::default()
        };
        assert_eq!(graphics, all);
        assert!(window.button_boxes().iter().any(|(name, _)| name == "switch:2"));
        reset(&mut sound, &mut graphics);
        assert_eq!(extras(&graphics), [false; 12]);
    }

    /// Every Extras row fits its page for now: no scroll bar, and the wheel passes on. Scrolled (once a row more comes),
    /// each row's switch or arrows are on the line it's drawn on.
    #[test]
    fn the_extras_page_scrolls_once_it_has_more_rows() {
        let mut window = GameSettings::new([1024.0, 768.0], false);
        let (mut sound, mut graphics) = (Settings::default(), GraphicsSettings::default());
        let corner = window.frame.position;
        let at = |local: [f32; 2]| [corner[0] + local[0], corner[1] + local[1]];
        let line = |line: usize| PAGE_TOP + 1.0 + line as f32 * EXTRA_ROW + 6.0;
        let named = |window: &GameSettings, name: &str| window.button_boxes().iter().any(|(target, _)| target == name);
        window.click(Hit::Tab(EXTRAS), &mut sound, &mut graphics);
        // A row more and the bar shows: bring back the bar, wheel and thumb test of 5d97c034 then.
        assert_eq!(EXTRA_LINES, EXTRA_SHOWN, "a row more than the page shows");
        assert_eq!((window.bar().range(), EXTRA_TEXT_WIDTH), (0, ROW_TEXT_WIDTH), "no bar, and the text as wide as Effect's");
        assert!(!named(&window, "settings_scroll_down") && !named(&window, "settings_scroll_thumb"));
        assert!(!window.wheel(at([200.0, line(3)]), 1), "nothing to scroll: the wheel passes on");
        assert_eq!(window.extras_first, 0);
        // Scrolled a row: each row a line up, the first out of sight, nothing under the last.
        window.extras_first = 1;
        assert_eq!(window.hit(at([12.0, line(0)])), Some(Hit::Switch(1)));
        assert_eq!(window.hit(at([FONT_LESS + 3.0, line(SIZE_ROW - 1)])), Some(Hit::Size(-1)));
        assert_eq!(window.hit(at([FONT_MORE + 3.0, line(FONT_ROW - 1)])), Some(Hit::Font(1)));
        assert_eq!(window.hit(at([12.0, line(FONT_ROW)])), Some(Hit::Window), "past the last row");
        assert!(!named(&window, "switch:0") && named(&window, "switch:1") && named(&window, "font_more"));
    }

    fn glass_window() -> (GameSettings, Settings, GraphicsSettings) {
        window::TEST_GLASS.set(true);
        (GameSettings::new([1024.0, 768.0], false), Settings::default(), GraphicsSettings::default())
    }

    fn centre([x, y, width, height]: [f32; 4]) -> [f32; 2] {
        [x + width / 2.0, y + height / 2.0]
    }

    /// Each page of the Glass look, with the skin list shut and open: every control answers all over its place, is on
    /// whole pixels inside the window, covers no other, and is told to the test driver there.
    #[test]
    fn the_glass_look_takes_presses_where_it_draws() {
        let (mut window, ..) = glass_window();
        window.skins = (1..=6).map(|n| format!("skin {n}")).collect();
        assert_eq!(window.frame.position, [192.0, 165.0]);
        for (tab, list) in (0..GLASS_TABS.len()).map(|tab| (tab, None)).chain([(BASIC, Some(0)), (BASIC, Some(2))]) {
            (window.tab, window.list) = (tab, list);
            let covered = |at| window.glass_list().is_some_and(|list| within(list, at));
            let same = |a: Hit, b: Hit| a == b || matches!((a, b), (Hit::Track(a, _), Hit::Track(b, _)) if a == b);
            let controls = window.glass_controls();
            for (n, &(control, place)) in controls.iter().enumerate() {
                let [x, y, width, height] = place;
                assert!(place.iter().all(|side| side.fract() == 0.0), "{control:?} at {place:?}");
                assert!(x >= 0.0 && y >= 0.0 && x + width <= GLASS_SIZE[0] && y + height <= GLASS_SIZE[1], "{control:?} at {place:?}");
                for at in [[x, y], [x + width - 1.0, y], [x, y + height - 1.0], [x + width - 1.0, y + height - 1.0], centre(place)] {
                    if matches!(control, Hit::Skin(_)) || !covered(at) {
                        let hit = window.hit(window.frame.at(at)).unwrap();
                        assert!(same(hit, control), "{control:?} hits {hit:?} at {at:?}");
                    }
                }
                for &(other, [left, top, wide, tall]) in &controls[n + 1..] {
                    let apart = x + width <= left || left + wide <= x || y + height <= top || top + tall <= y;
                    assert!(apart || matches!(control, Hit::Skin(_)), "{control:?} over {other:?}");
                }
            }
            for (name, place) in window.button_boxes() {
                assert_eq!(window.hit(centre(place)).and_then(Hit::name).as_ref(), Some(&name));
            }
        }
    }

    /// Every control of the classic look is on the Glass look's pages, under the same name.
    #[test]
    fn the_glass_look_keeps_every_control() {
        let mut classic = GameSettings::new([1024.0, 768.0], false);
        let names = |window: &GameSettings| window.button_boxes().into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        let mut wanted = Vec::new();
        for tab in 0..TABS.len() {
            classic.tab = tab;
            wanted.push(names(&classic));
        }
        let (mut glass, ..) = glass_window();
        for (tab, wanted) in wanted.into_iter().enumerate() {
            glass.tab = tab;
            let shown = names(&glass);
            assert!(wanted.iter().all(|name| shown.contains(name)), "page {tab}: {wanted:?} in {shown:?}");
        }
        glass.tab = BASIC;
        assert!(["sound_less:0", "sound_more:1", "sound_track:0"].iter().all(|name| names(&glass).iter().any(|shown| shown == name)));
        glass.tab = GRAPHICS;
        assert!(["hd_less", "hd_more"].iter().all(|name| names(&glass).iter().any(|shown| shown == name)));
    }

    /// The Glass slider's thumb has each volume under its middle, and follows the pointer.
    #[test]
    fn the_glass_slider_reaches_every_volume() {
        let (mut window, mut sound, _) = glass_window();
        let row = glass_sound(1, GLASS_TRACK);
        let on_thumb = |window: &GameSettings, volume| window.frame.at([row[0] + glass_thumb(volume) + GLASS_THUMB / 2.0, row[1] + 5.0]);
        for volume in 0..=MAX_VOLUME {
            assert_eq!(window.hit(on_thumb(&window, volume)), Some(Hit::Track(1, volume)));
            assert!(glass_thumb(volume).fract() == 0.0 && glass_thumb(volume) + GLASS_THUMB <= GLASS_TRACK[2]);
        }
        let at = on_thumb(&window, 20);
        assert!(window.press(window.hit(at).unwrap(), at, &mut sound));
        assert_eq!(sound.volume[1], 20);
        assert!(window.drag_to(on_thumb(&window, 90), &mut sound));
        assert_eq!(sound.volume[1], 90);
        assert!(window.drop_drag());
        // An Off sound doesn't move.
        sound.on[1] = false;
        assert!(!window.press(window.hit(at).unwrap(), at, &mut sound));
        assert_eq!(sound.volume[1], 90);
    }

    #[test]
    fn the_glass_header_minimizes_closes_and_drags() {
        let (mut window, mut sound, mut graphics) = glass_window();
        let [minimize, close] = crate::glass::tech_title_buttons(GLASS_SIZE[0]).map(|place| window.frame.at(centre(place)));
        assert_eq!((window.hit(minimize), window.hit(close)), (Some(Hit::Minimize), Some(Hit::Close)));
        window.tab = EXTRAS;
        window.click(Hit::Minimize, &mut sound, &mut graphics);
        let title = window.frame.at([200.0, 30.0]);
        assert_eq!((window.hit(title), window.hit(window.frame.at([200.0, 60.0]))), (Some(Hit::Title), None));
        assert!(!window.wheel(title, 1));
        assert_eq!(window.button_boxes().iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["settings_minimize", "settings_title_close"]);
        // By the lower part of its header too.
        window.press(Hit::Title, title, &mut sound);
        window.drag_to([title[0] + 60.0, title[1] + 50.0], &mut sound);
        assert_eq!(window.frame.position, [252.0, 215.0]);
        window.drop_drag();
        window.click(Hit::Minimize, &mut sound, &mut graphics);
        assert_eq!(window.hit(window.frame.at([20.0, 50.0])), Some(Hit::Tab(BASIC)));
        assert_eq!(window.click(Hit::Close, &mut sound, &mut graphics), Some(Action::Close));
    }

    /// The Glass skin list: 5 rows under the box, the wheel shows the rest, a row picks.
    #[test]
    fn the_glass_skin_list_scrolls_and_picks() {
        let (mut window, mut sound, mut graphics) = glass_window();
        window.skins = (1..=6).map(|n| format!("skin {n}")).collect();
        let row = |window: &GameSettings, line| window.frame.at(centre(glass_list_row(line)));
        window.click(Hit::SkinBox, &mut sound, &mut graphics);
        assert_eq!((window.hit(row(&window, 0)), window.hit(row(&window, 4))), (Some(Hit::Skin(0)), Some(Hit::Skin(4))));
        assert!(window.wheel(row(&window, 1), 9));
        assert_eq!(window.hit(row(&window, 4)), Some(Hit::Skin(6)));
        assert!(!window.wheel(row(&window, 6), 1), "not over the list");
        assert_eq!(window.click(Hit::Skin(6), &mut sound, &mut graphics), Some(Action::Graphics));
        assert_eq!((graphics.skin.as_str(), window.glass_list()), ("skin 6", None));
    }

    /// Scrolled (once Extras has more rows than it shows), each row's switch or arrows are on the line it's drawn on.
    #[test]
    fn the_glass_extras_scroll_by_rows() {
        let (mut window, ..) = glass_window();
        window.tab = EXTRAS;
        let on = |window: &GameSettings, line| window.hit(window.frame.at(centre(glass_row(EXTRAS, line))));
        let arrow = |window: &GameSettings, line, side: usize| window.hit(window.frame.at(centre(glass_arrows(glass_row(EXTRAS, line))[side])));
        assert_eq!((on(&window, 0), on(&window, 11)), (Some(Hit::Switch(0)), Some(Hit::Switch(11))));
        assert_eq!((arrow(&window, SIZE_ROW, 0), arrow(&window, FONT_ROW, 1)), (Some(Hit::Size(-1)), Some(Hit::Font(1))));
        window.extras_first = 1;
        assert_eq!((on(&window, 0), arrow(&window, FONT_ROW - 1, 0)), (Some(Hit::Switch(1)), Some(Hit::Font(-1))));
        assert_eq!(on(&window, EXTRA_SHOWN - 1), Some(Hit::Window), "past the last row");
        // The bar stands beside the rows as high as they are, in the card.
        let bar = window.bar();
        let [x, y, _, height] = glass_row(EXTRAS, EXTRA_SHOWN - 1);
        assert_eq!(bar.at[1] + bar.height, window.frame.at([x, y + height])[1]);
        assert!(y + height <= GLASS_EXTRAS_CARD[1] + GLASS_EXTRAS_CARD[3] && GLASS_BAR[0] + GLASS_BAR[1] <= GLASS_EXTRAS_CARD[0] + GLASS_EXTRAS_CARD[2]);
        const { assert!(GLASS_EXTRAS_CARD[1] + GLASS_EXTRAS_CARD[3] < GLASS_BUTTON_TOP - 7.0) };
    }

    /// Other is empty in the classic look; the Glass look's Auto-Hunt opens the Vigrid Auto window.
    #[test]
    fn the_glass_auto_hunt_page_opens_the_auto_window() {
        let (mut window, mut sound, mut graphics) = glass_window();
        window.click(Hit::Tab(OTHER), &mut sound, &mut graphics);
        assert_eq!(window.hit(window.frame.at(centre(GLASS_AUTO_OPEN))), Some(Hit::Auto));
        assert_eq!(window.click(Hit::Auto, &mut sound, &mut graphics), Some(Action::OpenAuto));
        assert_eq!((sound, graphics), (Settings::default(), GraphicsSettings::default()));
    }

    /// A skin picked in the window changes its look while it's open: it takes the new size, on the screen, and opens if
    /// the new look couldn't.
    #[test]
    fn the_window_fits_a_look_picked_in_it() {
        let (mut window, mut sound, _) = glass_window();
        window.list = Some(0);
        let at = window.frame.at([300.0, 20.0]);
        window.press(Hit::Title, at, &mut sound);
        window.frame.minimized = true;
        window::TEST_GLASS.set(false);
        window.fit_look([1024.0, 768.0]);
        assert_eq!((window.frame.position, window.frame.rect(SIZE[1])), ([312.0, 165.0], [312.0, 165.0, SIZE[0], SIZE[1]]));
        assert!(!window.frame.dragging() && window.list.is_none());
        assert_eq!(window.hit(window.frame.at([391.0, 8.0])), Some(Hit::Close));
        window.frame.position = [620.0, 410.0];
        window::TEST_GLASS.set(true);
        window.fit_look([1024.0, 768.0]);
        assert_eq!(window.frame.position, [1024.0 - GLASS_SIZE[0], 768.0 - GLASS_SIZE[1]]);
        // The same look: it stays.
        window.frame.position = [5.0, 6.0];
        window.fit_look([1024.0, 768.0]);
        assert_eq!(window.frame.position, [5.0, 6.0]);
        // The UI scale keeps it on the screen by its own size.
        window.keep_under([[0.0; 2], [2000.0; 2]], [1228.0, 768.0]);
        assert_eq!(window.frame.position, [1228.0 - GLASS_SIZE[0], 768.0 - GLASS_SIZE[1]]);
    }

    /// The Glass look's words fit where they're drawn.
    #[test]
    fn the_glass_words_fit() {
        let font = Font::load();
        for label in GLASS_TABS {
            assert!(font.label_width(label, true) + 12.0 <= GLASS_TAB[2] - 4.0, "{label} {}", font.label_width(label, true));
        }
        for label in GLASS_BUTTONS.map(|(_, label, ..)| label).into_iter().chain(["OPEN"]) {
            assert!(font.label_width(label, true) <= HEX_SIZE[0] - 26.0, "{label}");
        }
        for tab in [EFFECT, CONTROL, EXTRAS] {
            for (title, text, _) in switch_rows(tab, &GraphicsSettings::default(), &[]) {
                assert!(font.width(&title) <= GLASS_ROW_TEXT - GLASS_ROW_TITLE - 6.0, "{title}");
                assert!(font.width(&text) <= GLASS_EXTRA_ROW[2] - GLASS_ROW_TEXT - 8.0, "{text}");
            }
        }
        assert!(font.width(&MAX_VOLUME.to_string()) + 4.0 <= GLASS_VOLUME[2]);
        assert!(font.width(OFF.1) + 18.0 <= GLASS_OFF[2]);
        for (_, words) in GLASS_AUTO_TEXT {
            assert!(GLASS_LABEL_X + font.width(words) <= GLASS_AUTO_CARD[0] + GLASS_AUTO_CARD[2] - 16.0, "{words}");
        }
        assert!(GLASS_SCREEN_NOTE[0] + font.width(GLASS_SCREEN_WORDS) <= GLASS_SCREEN_CARD[0] + GLASS_SCREEN_CARD[2] - 10.0);
        assert!(font.line_height() <= GLASS_EXTRA_ROW[3]);
    }
}
