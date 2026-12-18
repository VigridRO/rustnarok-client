//! Vigrid's Quick bar: a strip of two 44 px buttons, Start/Stop Auto and Config, talking to the server over the Vigrid
//! bridge (`crate::vigrid`). Caravan's `UIVigridQuickWnd` and `core/quick_logic` (the DLL's `ui_quick.cpp`).
//! Shown only while the bridge is Ready, so a server without Vigrid never sees it.
//!
//! ponytail: a fixed place (the DLL's first spot); Caravan drags it and saves where it was left. No tooltips, and Config
//! opens nothing: the Auto window isn't ported. No Database button.

use std::time::Instant;

use rustnarok_client::grf::Grf;

use crate::render::{Gpu, Texture};
use crate::vigrid::{Bridge, State};
use crate::{Layer, UI, contains};

const BUTTON: f32 = 44.0;
const GAP: f32 = 4.0;
/// The DLL's first spot: right of the menu grid under Basic Information.
const PLACE: [f32; 2] = [232.0, 196.0];
/// The client's double click time.
const DOUBLE_CLICK_MS: u128 = 500;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Button {
    StartStop,
    Config,
}

impl Button {
    fn corner(self) -> [f32; 2] {
        match self {
            Self::StartStop => PLACE,
            Self::Config => [PLACE[0] + BUTTON + GAP, PLACE[1]],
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

#[derive(Default)]
pub struct QuickBar {
    gate: Gate,
}

impl QuickBar {
    fn shown(bridge: Option<&Bridge>) -> bool {
        bridge.is_some_and(|bridge| bridge.state() == State::Ready)
    }

    pub fn hit(&self, bridge: Option<&Bridge>, cursor: [f32; 2]) -> Option<Button> {
        Self::shown(bridge).then_some(())?;
        [Button::StartStop, Button::Config].into_iter().find(|button| contains(button.corner(), [BUTTON; 2], cursor))
    }

    /// A reply or push from the bridge. The bar reads its state from the bridge's values; nothing else to do yet.
    // ponytail: Caravan's bar also opens the Auto window on `[vgauto] open`, which isn't ported.
    pub fn heard(&mut self, _reply: &crate::vigrid::Reply) {}

    /// A click on `button`: Start/Stop asks the server, then reads the state back.
    pub fn click(&mut self, button: Button, bridge: Option<&Bridge>) {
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

    /// The buttons on screen (for the test driver): `vigrid_start_stop`, `vigrid_config`.
    pub fn button_boxes(&self, bridge: Option<&Bridge>) -> Vec<(&'static str, [f32; 4])> {
        if !Self::shown(bridge) {
            return Vec::new();
        }
        [(Button::StartStop, "vigrid_start_stop"), (Button::Config, "vigrid_config")]
            .into_iter()
            .map(|(button, name)| {
                let [x, y] = button.corner();
                (name, [x, y, BUTTON, BUTTON])
            })
            .collect()
    }

    pub fn draw<'a>(&self, layer: &mut Layer<'a>, assets: &'a Assets, bridge: Option<&Bridge>) {
        let Some(bridge) = bridge.filter(|bridge| Self::shown(Some(bridge))) else { return };
        let start_stop = &assets.start_stop[icon(bridge.value("running"), bridge.value("mapok"))];
        layer.sprites.push((start_stop, Button::StartStop.corner(), [BUTTON; 2]));
        layer.sprites.push((&assets.config, Button::Config.corner(), [BUTTON; 2]));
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
