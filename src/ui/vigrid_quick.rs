//! Vigrid's Quick bar: a strip of two 44 px buttons, Start/Stop Auto and Config, talking to the server over the Vigrid
//! bridge (`crate::vigrid`). Caravan's `UIVigridQuickWnd` and `core/quick_logic` (the DLL's `ui_quick.cpp`).
//! Shown only while the bridge is Ready, so a server without Vigrid never sees it. A press that moves 4 px drags it
//! (and doesn't click); its place is kept with the other windows' (`vigrid_quick` in the windows file).
//!
//! ponytail: Config opens nothing: the Auto window isn't ported. No Database button.

use std::time::Instant;

use rustnarok_client::grf::Grf;

use crate::render::{Gpu, Texture};
use crate::vigrid::{Bridge, State};
use crate::window::Frame;
use crate::{Layer, UI, contains};

const BUTTON: f32 = 44.0;
const GAP: f32 = 4.0;
/// Start/Stop and Config.
pub const WIDTH: f32 = BUTTON * 2.0 + GAP;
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
}

impl Button {
    const ALL: [Self; 2] = [Self::StartStop, Self::Config];

    fn offset(self) -> f32 {
        match self {
            Self::StartStop => 0.0,
            Self::Config => BUTTON + GAP,
        }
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
}

impl Default for QuickBar {
    fn default() -> Self {
        Self { frame: Frame::new(PLACE, WIDTH), press: None, gate: Gate::default() }
    }
}

impl QuickBar {
    /// Every tick: shown while the bridge is Ready.
    pub fn sync(&mut self, bridge: Option<&Bridge>) {
        self.frame.open = bridge.is_some_and(|bridge| bridge.state() == State::Ready);
    }

    fn corner(&self, button: Button) -> [f32; 2] {
        [self.frame.position[0] + button.offset(), self.frame.position[1]]
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Button> {
        self.frame.open.then_some(())?;
        Button::ALL.into_iter().find(|&button| contains(self.corner(button), [BUTTON; 2], cursor))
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
    // ponytail: Caravan's bar also opens the Auto window on `[vgauto] open`, which isn't ported.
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
    pub fn tip(&self, button: Button, bridge: Option<&Bridge>) -> (&'static str, [f32; 2]) {
        let value = |key| bridge.and_then(|bridge| bridge.value(key));
        let text = match button {
            Button::StartStop if value("running").is_some_and(|running| running != 0) => "Stop Auto (drag to move)",
            Button::StartStop if value("mapok") == Some(0) => "Auto cannot run on this map (drag to move)",
            Button::StartStop => "Start Auto (drag to move)",
            Button::Config => "Auto settings (drag to move)",
        };
        let [x, y] = self.corner(button);
        (text, [x, y - 20.0])
    }

    /// The buttons on screen (for the test driver): `vigrid_start_stop`, `vigrid_config`.
    pub fn button_boxes(&self) -> Vec<(&'static str, [f32; 4])> {
        if !self.frame.open {
            return Vec::new();
        }
        [(Button::StartStop, "vigrid_start_stop"), (Button::Config, "vigrid_config")]
            .into_iter()
            .map(|(button, name)| {
                let [x, y] = self.corner(button);
                (name, [x, y, BUTTON, BUTTON])
            })
            .collect()
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, bridge: Option<&Bridge>) {
        let Some(bridge) = bridge.filter(|_| self.frame.open) else { return };
        let start_stop = &assets.start_stop[icon(bridge.value("running"), bridge.value("mapok"))];
        layer.sprites.push((start_stop, self.corner(Button::StartStop), [BUTTON; 2]));
        layer.sprites.push((&assets.config, self.corner(Button::Config), [BUTTON; 2]));
    }
}

pub struct Assets {
    /// Green, red, grey.
    start_stop: [Texture; 3],
    config: Texture,
}

impl Assets {
    /// From Vigrid's own GRF (vigrid_ui.grf); a data folder without it gets empty squares.
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.try_load_texture(grf, &format!("{UI}vigrid\\{name}.png"), true).unwrap_or_else(|_| gpu.solid([40, 40, 40, 200]));
        Self { start_stop: [image("quick_green"), image("quick_red"), image("quick_grey")], config: image("quick_config") }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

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
        assert_eq!(bar.hit([240.0, 200.0]), Some(Button::StartStop));
        assert_eq!(bar.hit([300.0, 200.0]), Some(Button::Config));
        assert_eq!(bar.hit([278.0, 200.0]), None);
        bar.press([240.0, 200.0]);
        bar.moved([243.0, 202.0]);
        assert!(!bar.frame.dragging());
        bar.moved([244.0, 200.0]);
        assert!(bar.frame.dragging());
        // The whole way from the press, as `Game::frames` moves it.
        assert!(bar.frame.drag_to([340.0, 300.0], HEIGHT));
        assert_eq!(bar.frame.position, [332.0, 296.0]);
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
