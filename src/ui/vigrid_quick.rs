//! Vigrid's Quick bar: Auto's state, then 44 px buttons, Start/Stop Auto and Config, talking to the server over the
//! Vigrid bridge (`crate::vigrid`). Caravan's `UIVigridQuickWnd` and `core/quick_logic` (the DLL's `ui_quick.cpp`).
//!
//! The state reads from across the room, for players who leave Auto on for hours: a navy panel saying "Auto on" with
//! how long it has run, under a hairline that is the title bars' gold while Auto is off and ice blue while it runs
//! (`Status`). The panel is the bar's handle: it only drags.
//! Shown only while the bridge is Ready, so a server without Vigrid never sees it. A press that moves 4 px drags it
//! (and doesn't click); its place is kept with the other windows' (`vigrid_quick` in the windows file).
//!
//! A third button, Database, shows while the server hasn't said it has no Database (`crate::vigrid_db`).
//!
//! Config opens and closes the Auto window (`crate::vigrid_auto`), which also opens on `[vgauto] open` (`@auto`).

use std::time::Instant;

use rustnarok_client::grf::Grf;

use crate::render::{Gpu, Texture};
use crate::vigrid::{Bridge, State};
use crate::window::Frame;
use crate::{Layer, UI, contains};

const BUTTON: f32 = 44.0;
const GAP: f32 = 4.0;
/// The state panel left of the buttons.
const STATUS_WIDTH: f32 = 112.0;
/// Its two lines: the state, and how long or why, under the band.
const STATUS_LINES: [[f32; 2]; 2] = [[10.0, 11.0], [10.0, 26.0]];
/// The band along its top while Auto runs (else a 1 px hairline): what reads from across the room.
const BAND: f32 = 6.0;
/// The mark right of "Auto on": a filled square while Auto runs, a hollow one while it's off, so the state isn't
/// told by colour alone.
const MARK: [f32; 3] = [STATUS_WIDTH - 20.0, 13.0, 10.0];
/// The panel, Start/Stop and Config.
pub const WIDTH: f32 = STATUS_WIDTH + GAP + BUTTON * 2.0 + GAP;
/// With the Database button.
pub const WIDTH_DB: f32 = STATUS_WIDTH + GAP + BUTTON * 3.0 + GAP * 2.0;
pub const HEIGHT: f32 = BUTTON;
/// The DLL's first spot: right of the menu grid under Basic Information.
const PLACE: [f32; 2] = [232.0, 196.0];
/// The client's double click time.
const DOUBLE_CLICK_MS: u128 = 500;
/// How far a press must move before it drags the bar.
const DRAG_START: f32 = 4.0;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Button {
    StartStop,
    Config,
    Database,
}

impl Button {
    const ALL: [Self; 3] = [Self::StartStop, Self::Config, Self::Database];

    fn offset(self) -> f32 {
        STATUS_WIDTH
            + GAP
            + match self {
                Self::StartStop => 0.0,
                Self::Config => BUTTON + GAP,
                Self::Database => 2.0 * (BUTTON + GAP),
            }
    }
}

/// What the panel says Auto is doing.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Status {
    /// Running, for this long if the bar saw it start (not when it was on before this client came in).
    On(Option<u64>),
    Off,
    /// The server won't run it on this map.
    NotHere,
    /// No answer yet.
    Waiting,
}

impl Status {
    fn of(running: Option<i32>, mapok: Option<i32>, since: Option<Instant>, now: Instant) -> Self {
        match running {
            None => Self::Waiting,
            Some(running) if running != 0 => Self::On(since.map(|since| now.saturating_duration_since(since).as_secs())),
            Some(_) if mapok == Some(0) => Self::NotHere,
            Some(_) => Self::Off,
        }
    }

    /// The panel's two lines.
    fn lines(self) -> (&'static str, String) {
        match self {
            Self::On(Some(seconds)) => ("Auto on", elapsed(seconds)),
            Self::On(None) => ("Auto on", "Running".into()),
            Self::Off => ("Auto off", "Ready".into()),
            Self::NotHere => ("Auto off", "Not on this map".into()),
            Self::Waiting => ("Auto", "Connecting".into()),
        }
    }
}

/// How long Auto has run, as it reads at a glance: "under 1m", "42m", "1h 05m".
fn elapsed(seconds: u64) -> String {
    let minutes = seconds / 60;
    match minutes {
        0 => "under 1m".into(),
        1..=59 => format!("{minutes}m"),
        _ => format!("{}h {:02}m", minutes / 60, minutes % 60),
    }
}

/// Which Start/Stop picture: red while running, else green where Auto may run, grey where it may not (or not known yet).
fn icon(running: Option<i32>, mapok: Option<i32>) -> usize {
    match (running, mapok.unwrap_or(1)) {
        (Some(running), _) if running != 0 => 1,
        (Some(_), mapok) if mapok != 0 => 0,
        _ => 2,
    }
}

/// Start/Stop sends once per change, so the second press of a double click doesn't undo the first.
#[derive(Default)]
struct Gate {
    /// The last command: when, and whether Auto was running then. None: nothing sent yet.
    sent: Option<(Instant, bool)>,
}

impl Gate {
    /// Whether a press now may send, with Auto `running` as last heard.
    ///
    /// TODO(Razi): the rule. Caravan's `StartStopGate::allow` (core/quick_logic.cpp:95) is: always after 2 s or with
    /// nothing sent; otherwise only once `running` has changed AND the double click time (500 ms) has passed, because a
    /// local server answers before the second press lands.
    fn allow(&self, running: bool, now: Instant) -> bool {
        let _ = (running, now, DOUBLE_CLICK_MS);
        true
    }

    fn sent(&mut self, running: bool, now: Instant) {
        self.sent = Some((now, running));
    }
}

pub struct QuickBar {
    /// Its place; open while the bridge is Ready (`sync`).
    pub frame: Frame,
    /// Where the left button went down on it, until the press drags the bar or is let go.
    press: Option<[f32; 2]>,
    gate: Gate,
    /// The Database button shows (the bar is `WIDTH_DB` wide, else `WIDTH`).
    with_db: bool,
    /// Auto as last heard, and since when it has run if the bar saw it start.
    running: Option<bool>,
    since: Option<Instant>,
}

impl Default for QuickBar {
    fn default() -> Self {
        Self { frame: Frame::new(PLACE, WIDTH), press: None, gate: Gate::default(), with_db: false, running: None, since: None }
    }
}

impl QuickBar {
    /// Every tick: shown while the bridge is Ready; the Database button unless the server said it has none. The bar
    /// grows or shrinks with it, and stays on screen.
    pub fn sync(&mut self, bridge: Option<&Bridge>, database: bool) {
        self.frame.open = bridge.is_some_and(|bridge| bridge.state() == State::Ready);
        self.heard_running(bridge.and_then(|bridge| bridge.value("running")).map(|running| running != 0), Instant::now());
        if database != self.with_db {
            self.with_db = database;
            let width = if database { WIDTH_DB } else { WIDTH };
            self.frame.set_width(width);
            self.frame.position[0] = self.frame.position[0].min(crate::screen()[0] - width).max(0.0);
        }
    }

    /// Auto's state as heard now: the clock starts when it turns on after the bar knew it off.
    fn heard_running(&mut self, running: Option<bool>, now: Instant) {
        match (self.running, running) {
            (Some(false), Some(true)) => self.since = Some(now),
            (_, Some(false) | None) => self.since = None,
            _ => {}
        }
        self.running = running;
    }

    fn corner(&self, button: Button) -> [f32; 2] {
        [self.frame.position[0] + button.offset(), self.frame.position[1]]
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Button> {
        self.frame.open.then_some(())?;
        Button::ALL.into_iter().filter(|&button| button != Button::Database || self.with_db).find(|&button| contains(self.corner(button), [BUTTON; 2], cursor))
    }

    /// The left button went down on the bar.
    pub fn press(&mut self, cursor: [f32; 2]) {
        self.press = Some(cursor);
    }

    /// The pointer moved: a press that went 4 px becomes a drag (`Game::frames` moves it and lets it go), which never
    /// clicks.
    pub fn moved(&mut self, cursor: [f32; 2]) {
        let Some(from) = self.press else { return };
        if (cursor[0] - from[0]).abs() >= DRAG_START || (cursor[1] - from[1]).abs() >= DRAG_START {
            self.press = None;
            // Held where the press went down, so the bar catches up with the 4 px at once.
            self.frame.start_drag(from);
        }
    }

    /// A reply or push from the bridge. The bar reads its state from the bridge's values; nothing else to do yet.
    pub fn heard(&mut self, _reply: &crate::vigrid::Reply) {}

    /// A click on `button`: Start/Stop asks the server, then reads the state back.
    pub fn click(&mut self, button: Button, bridge: Option<&Bridge>) {
        self.press = None;
        let (Button::StartStop, Some(bridge)) = (button, bridge) else { return };
        // Not before the first `get` came back: we wouldn't know which way to switch.
        let Some(running) = bridge.value("running").map(|running| running != 0) else { return };
        let now = Instant::now();
        // Off the map rules the server refuses, and says why in the chat.
        if self.gate.allow(running, now) && bridge.send(if running { "stop" } else { "start" }).is_some() {
            bridge.send("get");
            self.gate.sent(running, now);
        }
    }

    /// The hover text over `button`, with its corner.
    pub fn tip(&self, button: Button, bridge: Option<&Bridge>, database_open: bool) -> (&'static str, [f32; 2]) {
        let value = |key| bridge.and_then(|bridge| bridge.value(key));
        let text = match button {
            Button::StartStop if value("running").is_some_and(|running| running != 0) => "Stop Auto (drag to move)",
            Button::StartStop if value("mapok") == Some(0) => "Auto cannot run on this map (drag to move)",
            Button::StartStop => "Start Auto (drag to move)",
            Button::Config => "Auto settings (drag to move)",
            Button::Database if database_open => "Close Vigrid Database (drag to move)",
            Button::Database => "Vigrid Database (drag to move)",
        };
        let [x, y] = self.corner(button);
        (text, [x, y - 20.0])
    }

    /// The buttons on screen (for the test driver): `vigrid_start_stop`, `vigrid_config`, `vigrid_database`.
    pub fn button_boxes(&self) -> Vec<(&'static str, [f32; 4])> {
        if !self.frame.open {
            return Vec::new();
        }
        [(Button::StartStop, "vigrid_start_stop"), (Button::Config, "vigrid_config"), (Button::Database, "vigrid_database")]
            .into_iter()
            .filter(|&(button, _)| button != Button::Database || self.with_db)
            .map(|(button, name)| {
                let [x, y] = self.corner(button);
                (name, [x, y, BUTTON, BUTTON])
            })
            .collect()
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, bridge: Option<&Bridge>) {
        let Some(bridge) = bridge.filter(|_| self.frame.open) else { return };
        let status = Status::of(bridge.value("running"), bridge.value("mapok"), self.since, Instant::now());
        self.draw_status(layer, assets, status);
        // Each button on the panel's tile, so the bar reads as one strip.
        let buttons: &[Button] = if self.with_db { &[Button::StartStop, Button::Config, Button::Database] } else { &[Button::StartStop, Button::Config] };
        for &button in buttons {
            let [bx, by] = self.corner(button);
            layer.sprites.push((&assets.ink, [bx, by], [BUTTON; 2]));
            layer.sprites.push((&assets.panel, [bx + 1.0, by + 1.0], [BUTTON - 2.0; 2]));
        }
        let start_stop = &assets.start_stop[icon(bridge.value("running"), bridge.value("mapok"))];
        layer.sprites.push((start_stop, self.corner(Button::StartStop), [BUTTON; 2]));
        layer.sprites.push((&assets.config, self.corner(Button::Config), [BUTTON; 2]));
        if self.with_db {
            layer.sprites.push((&assets.database, self.corner(Button::Database), [BUTTON; 2]));
        }
    }
}

impl QuickBar {
    /// The panel: navy in an ink frame; while Auto runs an ice band and a filled ice mark, else a hairline (gold when
    /// off, dim when it can't run) and a hollow mark; then its two lines.
    fn draw_status<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, status: Status) {
        let [x, y] = self.frame.position;
        let (hairline, state_colour) = match status {
            Status::On(_) => (&assets.ice, ICE),
            Status::Off => (&assets.gold, TEXT),
            Status::NotHere | Status::Waiting => (&assets.dim, MUTED),
        };
        layer.sprites.push((&assets.ink, [x, y], [STATUS_WIDTH, BUTTON]));
        layer.sprites.push((&assets.panel, [x + 1.0, y + 1.0], [STATUS_WIDTH - 2.0, BUTTON - 2.0]));
        let [mx, my, side] = [x + MARK[0], y + MARK[1], MARK[2]];
        if matches!(status, Status::On(_)) {
            layer.sprites.push((hairline, [x, y], [STATUS_WIDTH, BAND]));
            layer.sprites.push((&assets.ice, [mx, my], [side, side]));
        } else {
            layer.sprites.push((hairline, [x, y], [STATUS_WIDTH, 1.0]));
            for (at, size) in [([mx, my], [side, 1.0]), ([mx, my + side - 1.0], [side, 1.0]), ([mx, my], [1.0, side]), ([mx + side - 1.0, my], [1.0, side])] {
                layer.sprites.push((&assets.dim, at, size));
            }
        }
        let (state, detail) = status.lines();
        let line = |at: [f32; 2]| [x + at[0], y + at[1]];
        layer.texts.push((state.to_owned(), line(STATUS_LINES[0]), state_colour));
        layer.texts.push((detail, line(STATUS_LINES[1]), MUTED));
    }
}

/// The Vigrid homepage's colours (`window::Look::VIGRID` and the skin's).
const TEXT: [u8; 3] = [0xF3, 0xF5, 0xFA];
const MUTED: [u8; 3] = [0xA7, 0xB2, 0xC5];
const ICE: [u8; 3] = [0xA3, 0xF4, 0xFF];

pub struct Assets {
    /// Green, red, grey.
    start_stop: [Texture; 3],
    config: Texture,
    database: Texture,
    /// The state panel's colours.
    ink: Texture,
    panel: Texture,
    gold: Texture,
    ice: Texture,
    dim: Texture,
}

impl Assets {
    /// From Vigrid's own GRF (vigrid_ui.grf); a data folder without it gets empty squares.
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.try_load_texture(grf, &format!("{UI}vigrid\\{name}.png"), true).unwrap_or_else(|_| gpu.solid([40, 40, 40, 200]));
        let solid = |[r, g, b]: [u8; 3]| gpu.solid([r, g, b, 0xFF]);
        Self {
            start_stop: [image("quick_green"), image("quick_red"), image("quick_grey")],
            config: image("quick_config"),
            database: image("quick_db"),
            ink: solid([0x05, 0x0B, 0x18]),
            panel: solid([0x0D, 0x1A, 0x2F]),
            gold: solid([0xD7, 0xA9, 0x57]),
            ice: solid(ICE),
            dim: solid([0x7F, 0x8D, 0xA6]),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_panel_says_what_auto_is_doing() {
        let now = Instant::now();
        let ago = |seconds| now.checked_sub(std::time::Duration::from_secs(seconds));
        assert_eq!(Status::of(None, None, None, now), Status::Waiting);
        assert_eq!(Status::of(Some(0), Some(1), None, now), Status::Off);
        assert_eq!(Status::of(Some(0), Some(0), None, now), Status::NotHere);
        assert_eq!(Status::of(Some(1), Some(1), ago(3_900), now), Status::On(Some(3_900)));
        assert_eq!(Status::On(Some(3_900)).lines(), ("Auto on", "1h 05m".into()));
        assert_eq!(Status::On(Some(42 * 60 + 5)).lines().1, "42m");
        assert_eq!(Status::On(Some(30)).lines().1, "under 1m");
        assert_eq!(Status::On(None).lines().1, "Running");
    }

    #[test]
    fn times_auto_only_from_a_start_it_saw() {
        let mut bar = QuickBar::default();
        let start = Instant::now();
        // On already when the bar first heard: no clock.
        bar.heard_running(Some(true), start);
        assert_eq!(bar.since, None);
        bar.heard_running(Some(false), start);
        bar.heard_running(Some(true), start);
        assert_eq!(bar.since, Some(start));
        // Still on: the clock keeps its start.
        bar.heard_running(Some(true), start + std::time::Duration::from_secs(60));
        assert_eq!(bar.since, Some(start));
        bar.heard_running(None, start);
        assert_eq!(bar.since, None);
    }

    #[test]
    fn picks_the_start_stop_picture() {
        assert_eq!(icon(None, None), 2);
        assert_eq!(icon(Some(0), None), 0);
        assert_eq!(icon(Some(0), Some(0)), 2);
        assert_eq!(icon(Some(1), Some(0)), 1);
    }

    #[test]
    fn a_press_drags_only_past_4_px() {
        let mut bar = QuickBar::default();
        bar.frame.open = true;
        // The panel (232 to 344) only drags; Start/Stop from 348, Config from 396.
        assert_eq!(bar.hit([240.0, 200.0]), None);
        assert_eq!(bar.hit([356.0, 200.0]), Some(Button::StartStop));
        assert_eq!(bar.hit([416.0, 200.0]), Some(Button::Config));
        assert_eq!(bar.hit([394.0, 200.0]), None);
        bar.press([356.0, 200.0]);
        bar.moved([359.0, 202.0]);
        assert!(!bar.frame.dragging());
        bar.moved([360.0, 200.0]);
        assert!(bar.frame.dragging());
        // The whole way from the press, as `Game::frames` moves it.
        assert!(bar.frame.drag_to([456.0, 300.0], HEIGHT));
        assert_eq!(bar.frame.position, [332.0, 296.0]);
    }

    #[test]
    fn the_database_button_shows_while_the_server_may_have_one() {
        let mut bar = QuickBar::default();
        bar.frame.open = true;
        // 232 + 116 + 96 = 444 to 488.
        assert_eq!(bar.hit([446.0, 200.0]), None);
        assert_eq!(bar.button_boxes().len(), 2);
        bar.with_db = true;
        assert_eq!(bar.hit([446.0, 200.0]), Some(Button::Database));
        assert_eq!(bar.hit([487.0, 200.0]), Some(Button::Database));
        assert_eq!(bar.hit([488.0, 200.0]), None);
        // The gap.
        assert_eq!(bar.hit([442.0, 200.0]), None);
        assert_eq!(bar.button_boxes().len(), 3);
        assert_eq!(bar.tip(Button::Database, None, false).0, "Vigrid Database (drag to move)");
        assert_eq!(bar.tip(Button::Database, None, true).0, "Close Vigrid Database (drag to move)");
        assert_eq!(WIDTH_DB, 256.0);
    }

    /// Fails until `Gate::allow` holds Caravan's rule.
    #[test]
    #[ignore = "TODO(Razi): Gate::allow"]
    fn a_double_click_sends_once() {
        let mut gate = Gate::default();
        let t0 = Instant::now();
        assert!(gate.allow(false, t0));
        gate.sent(false, t0);
        // The second press of a double click: the server already said running=1, but it's within 500 ms.
        assert!(!gate.allow(true, t0 + Duration::from_millis(200)));
        // Unchanged after 1 s (the server hasn't answered): still waiting.
        assert!(!gate.allow(false, t0 + Duration::from_millis(1000)));
        // Changed, after the double click time: a real second press.
        assert!(gate.allow(true, t0 + Duration::from_millis(700)));
        // Anything after 2 s (refused, off the map).
        assert!(gate.allow(false, t0 + Duration::from_millis(2100)));
    }
}
