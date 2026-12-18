//! Vigrid's Gacha window: the Zeny Note Gacha Machine and the MVP Card Machine, opened by the bridge's
//! `[vgauto] gacha open[ mvp]` push when the player clicks a machine's NPC (rathena-vigrid's
//! `npc/custom/vigrid_gacha.txt`, `vigrid_mvp_gacha.txt`). A port of Caravan's `Port/vigrid` Gacha (its
//! `core/gacha_*` and `windows/UIVigridGacha*Wnd`), itself a port of the DLL's `ui_gacha.cpp`.
//!
//! The server rolls, charges and records each pull before anything spins: the window only animates the result and
//! then claims it. A window closed mid-spin (its Close or Esc) still claims.
//!
//! ponytail: Caravan's window sits locked in the screen's middle and ignores Esc. Here it is a draggable window like
//! the others (centred when it opens), and Esc closes it the way its Close does.
//!
//! Dev switches: `RUSTNAROK_CLIENT_VIGRID_GACHA_OPEN=zeny|mvp` opens a machine once the bridge (or the replay) is
//! ready, without its NPC; `RUSTNAROK_CLIENT_VIGRID_GACHA_REPLAY=<dir>` answers from fixtures (`replay`);
//! `RUSTNAROK_CLIENT_VIGRID_GACHA_TIMING=1` says on stderr how long each paint and upload took.

#[cfg(test)]
mod fixtures;
mod fx;
#[cfg(test)]
mod golden;
mod layout;
mod look;
mod model;
mod paint;
mod popup;
mod replay;
mod rewards;
mod state;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rustnarok_client::grf::Grf;
use rustnarok_client::text::Font;

use crate::render::{Canvas, Gpu};
use crate::vigrid::{self, Bridge, Reply};
use crate::window::Frame;
use crate::{Layer, screen};
pub use layout::REWARDS_H;
pub use look::Art as Assets;
use look::{Hot, Painter, Pointer, RHot, RPointer, Sources};
use state::{Phase, Req, State, request_kind};

/// Seconds on the animation clock (`control::now`, which the test driver can hold still).
pub fn secs(at: Instant) -> f64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(|| at.checked_sub(Duration::from_secs(1000)).unwrap_or(at));
    at.saturating_duration_since(epoch).as_secs_f64()
}

/// `RUSTNAROK_CLIENT_VIGRID_GACHA_TIMING`: a paint's time and with its upload, on stderr.
fn timing(what: &str, painted: Duration, total: Duration) {
    static ON: OnceLock<bool> = OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("RUSTNAROK_CLIENT_VIGRID_GACHA_TIMING").is_some()) {
        eprintln!("vigrid gacha paint {what}: {:.2} ms, {:.2} ms with the upload", painted.as_secs_f64() * 1e3, total.as_secs_f64() * 1e3);
    }
}

fn kind_index(kind: Req) -> usize {
    match kind {
        Req::Info => 0,
        Req::Pull => 1,
        Req::Claim => 2,
    }
}

pub struct Gacha {
    state: State,
    /// The machine's place: its top left (the popup's rows above an MVP machine are outside it).
    pub frame: Frame,
    /// The Gacha Rewards panel (Rewards & Odds), over the machine.
    pub rewards_frame: Frame,
    /// Its scroll bar is held: the rows follow the pointer.
    bar_held: bool,
    rewards_texture: Option<Canvas>,
    /// The newest request of each kind: only its reply is the state's.
    newest: [Option<u16>; 3],
    replay: Option<replay::Replay>,
    /// The bridge was ready at the last pump: a new session (a relog) resets the state.
    ready: bool,
    /// `RUSTNAROK_CLIENT_VIGRID_GACHA_OPEN`'s machine, opened once the bridge is.
    debug_open: Option<&'static model::Machine>,
    /// The machine the frame was placed for.
    placed: Option<&'static model::Machine>,
    painter: Painter,
    texture: Option<Canvas>,
    /// What the texture shows: painted again when it changes, or every frame while something moves.
    painted: Option<Look>,
}

/// What a paint shows (Caravan's `Look`): painted again when any of it changes.
#[derive(PartialEq)]
struct Look {
    machine: usize,
    numbers: [i32; 5],
    phase: Phase,
    results: bool,
    message: String,
    bad: bool,
    pointer: Pointer,
    can: [bool; 2],
}

impl Default for Gacha {
    fn default() -> Self {
        let debug_open = std::env::var("RUSTNAROK_CLIENT_VIGRID_GACHA_OPEN").ok().map(|key| if key == "mvp" { model::mvp() } else { model::zeny() });
        Self {
            state: State::default(),
            frame: Frame::new([0.0, 0.0], layout::ZENY.w),
            rewards_frame: Frame::new([0.0, 0.0], layout::REWARDS_W),
            bar_held: false,
            rewards_texture: None,
            newest: [None; 3],
            replay: replay::Replay::from_env(),
            ready: false,
            debug_open,
            placed: None,
            painter: Painter::default(),
            texture: None,
            painted: None,
        }
    }
}

impl Gacha {
    fn layout(&self) -> &'static layout::Layout {
        layout::layout(self.state.machine().art)
    }

    /// Rows over (and under) the machine the window has now: the MVP machine's popup reaches past it.
    fn pad(&self, now: f64) -> f32 {
        if self.state.show_results(now) { look::popup_pad(self.layout()) } else { 0.0 }
    }

    /// The machine's height, for keeping it on screen.
    pub fn height(&self) -> f32 {
        self.layout().h
    }

    fn open(&mut self, machine: &'static model::Machine, now: f64) {
        self.state.open(machine, now);
        self.place();
    }

    /// Centred on screen when it first opens and when it changes machine (the window's size does).
    fn place(&mut self) {
        let machine = self.state.machine();
        let l = self.layout();
        self.frame.set_width(l.w);
        if self.placed.is_none_or(|placed| !std::ptr::eq(placed, machine)) {
            let [w, h] = screen();
            self.frame.position = [((w - l.w) * 0.5).floor(), ((h - l.h) * 0.5).floor()];
            self.placed = Some(machine);
        }
        self.frame.open = self.state.visible();
    }

    pub fn visible(&self) -> bool {
        self.state.visible()
    }

    /// Close or Esc: a pull still on the reels is claimed.
    pub fn close(&mut self) {
        self.state.close(secs(crate::control::now()));
        self.frame.open = false;
        self.frame.drop_drag();
    }

    /// A bridge reply: the open push opens a machine; the answer to the newest request of its kind goes to the state.
    pub fn heard(&mut self, reply: &Reply, now: f64) {
        if reply.req_id == 0 {
            if let Some(line) = reply.lines.first().filter(|line| model::is_open_push(line)) {
                self.open(model::machine(line), now);
            }
            return;
        }
        if self.replay.is_none() {
            self.answer(reply.req_id, &reply.lines, now);
        }
    }

    fn answer(&mut self, id: u16, lines: &[String], now: f64) {
        for kind in [Req::Info, Req::Pull, Req::Claim] {
            if self.newest[kind_index(kind)] == Some(id) {
                self.newest[kind_index(kind)] = None;
                self.state.on_reply(kind, lines, now);
            }
        }
    }

    /// Once a tick: a new bridge session resets; the clock runs while shown; the state's requests go out (shown or not:
    /// a mid-spin close's claim).
    pub fn pump(&mut self, bridge: Option<&Bridge>, now: f64) {
        let ready = bridge.is_some_and(|bridge| bridge.state() == vigrid::State::Ready);
        if ready && !self.ready && self.replay.is_none() {
            self.state.reset();
            self.newest = [None; 3];
        }
        self.ready = ready;
        if let Some(machine) = self.debug_open
            && (ready || self.replay.is_some())
        {
            self.debug_open = None;
            self.open(machine, now);
        }
        if let Some(replay) = &mut self.replay {
            for answer in replay.take_answers() {
                if self.newest[kind_index(answer.kind)] == Some(answer.id) {
                    self.newest[kind_index(answer.kind)] = None;
                    self.state.on_reply(answer.kind, &answer.lines, now);
                }
            }
        }
        if self.state.visible() {
            self.state.tick(now);
            // A machine switch deferred until a pull was handed over happens in the tick: the window's size changes.
            self.place();
        }
        for line in self.state.take_requests() {
            let kind = request_kind(&line);
            let id = match &mut self.replay {
                Some(replay) => replay.send(&line),
                None => bridge.and_then(|bridge| bridge.send(&line)),
            };
            match id {
                Some(id) => self.newest[kind_index(kind)] = Some(id),
                None => self.state.send_failed(kind),
            }
        }
        self.frame.open = self.state.visible();
        // A new info reply with fewer tiers or prizes moves the tab and the row back.
        let tab = rewards::clamp_tab(self.state.rewards_tab(), rewards::tabs(&self.state));
        let max = rewards::max_scroll(rewards::list(&self.state, tab).len() as i32);
        self.state.set_rewards_tab(tab);
        self.state.set_rewards_scroll(rewards::clamp_scroll(self.state.rewards_scroll(), max));
        self.rewards_frame.open = self.rewards_shown();
    }

    fn rewards_shown(&self) -> bool {
        self.state.visible() && self.state.rewards_open()
    }

    pub fn rewards_visible(&self) -> bool {
        self.rewards_frame.open
    }

    /// Esc on the Rewards panel.
    pub fn close_rewards(&mut self) {
        self.state.set_rewards_open(false);
        self.rewards_frame.open = false;
        self.rewards_frame.drop_drag();
        self.bar_held = false;
    }

    pub fn rewards_covers(&self, cursor: [f32; 2]) -> bool {
        self.rewards_shown() && self.rewards_frame.local(cursor, layout::REWARDS_H).is_some()
    }

    fn rewards_local(&self, cursor: [f32; 2]) -> [f32; 2] {
        [cursor[0] - self.rewards_frame.position[0], cursor[1] - self.rewards_frame.position[1]]
    }

    /// The rows the shown tab can scroll by.
    fn max_scroll(&self) -> i32 {
        rewards::max_scroll(rewards::list(&self.state, self.state.rewards_tab()).len() as i32)
    }

    /// The panel's control at panel point `at`: Close, a tab, the bar (only when the tab has more than four rows).
    fn rhot_at(&self, at: [f32; 2]) -> Option<RHot> {
        if layout::RCLOSE.contains(at) {
            return Some(RHot::Close);
        }
        if let Some(tab) = rewards::tab_at(rewards::tabs(&self.state), at) {
            return Some(RHot::Tab(tab));
        }
        (self.max_scroll() > 0 && rewards::bar_hit().contains(at)).then_some(RHot::Bar)
    }

    /// The prize slot under panel point `at` (one that holds a prize) and its prize.
    fn slot_at(&self, at: [f32; 2]) -> Option<(i32, state::Prize)> {
        let slot = rewards::slot_at(&rewards::grid(), at)?;
        let list = rewards::list(&self.state, self.state.rewards_tab());
        list.get((self.state.rewards_scroll() * rewards::COLS + slot) as usize).map(|prize| (slot, prize.clone()))
    }

    /// A press on the panel: the bar takes hold of the rows; off the controls it grabs the panel.
    pub fn rewards_press(&mut self, cursor: [f32; 2]) {
        match self.rhot_at(self.rewards_local(cursor)) {
            Some(RHot::Bar) => {
                self.bar_held = true;
                self.bar_to(cursor);
            }
            Some(_) => {}
            None => self.rewards_frame.start_drag(cursor),
        }
    }

    /// The bar held: the thumb's middle follows the pointer.
    pub fn bar_to(&mut self, cursor: [f32; 2]) {
        if self.bar_held {
            let row = rewards::bar_row(self.rewards_local(cursor)[1], self.max_scroll());
            self.state.set_rewards_scroll(row);
        }
    }

    /// The left button let go.
    pub fn release(&mut self) {
        self.bar_held = false;
    }

    pub fn rewards_click(&mut self, cursor: [f32; 2]) {
        match self.rhot_at(self.rewards_local(cursor)) {
            Some(RHot::Close) => self.close_rewards(),
            // Another tier: from its first row.
            Some(RHot::Tab(tab)) if tab != self.state.rewards_tab() => {
                self.state.set_rewards_tab(tab);
                self.state.set_rewards_scroll(0);
            }
            _ => {}
        }
    }

    /// The wheel over the panel: a row a notch (rustnarok's `rows` > 0 is down).
    pub fn wheel(&mut self, rows: i32) {
        let row = rewards::wheel(self.state.rewards_scroll(), -rows, self.max_scroll());
        self.state.set_rewards_scroll(row);
    }

    /// The item a right press at `cursor` describes: a popup card's or a Rewards slot's, on the window on top there
    /// (`top`). Quest Points and mystery tiles have none.
    pub fn info_item_at(&self, cursor: [f32; 2], top: Option<crate::Top>) -> Option<u32> {
        use crate::escape::WindowId as W;
        let prize = match top? {
            crate::Top::Esc(W::VigridGachaRewards) => self.slot_at(self.rewards_local(cursor))?.1,
            crate::Top::Esc(W::VigridGacha) => {
                let now = secs(crate::control::now());
                let s = &self.state;
                if !s.show_results(now) {
                    return None;
                }
                let g = popup::grid(s.rolled().len() as i32, popup::origin(self.layout()));
                let t = now - s.phase_t0() - f64::from(state::POP_S);
                let i = popup::card_at(&g, s.phase(), s.rolled().len() as i32, t, self.local(cursor))?;
                s.rolled()[i as usize].clone()
            }
            _ => return None,
        };
        rewards::info_item(&prize)
    }

    pub fn rewards_tip(&self, cursor: [f32; 2]) -> Option<String> {
        let at = self.rewards_local(cursor);
        if self.rhot_at(at) == Some(RHot::Close) {
            return Some("Close".into());
        }
        self.slot_at(at).map(|(_, prize)| rewards::tip(&self.state, &prize))
    }

    /// The window's rect on screen now, [x, y, w, h].
    fn rect(&self, now: f64) -> [f32; 4] {
        let l = self.layout();
        let pad = self.pad(now);
        [self.frame.position[0], self.frame.position[1] - pad, l.w, l.h + 2.0 * pad]
    }

    pub fn covers(&self, cursor: [f32; 2]) -> bool {
        let [x, y, w, h] = self.rect(secs(crate::control::now()));
        self.state.visible() && crate::contains([x, y], [w, h], cursor)
    }

    /// `cursor` in the machine's own px.
    fn local(&self, cursor: [f32; 2]) -> [f32; 2] {
        [cursor[0] - self.frame.position[0], cursor[1] - self.frame.position[1]]
    }

    /// The control at machine point `at`. While the results are up only Close and the popup's OK take clicks.
    fn hot_at(&self, at: [f32; 2], now: f64) -> Option<Hot> {
        let l = self.layout();
        if l.close.contains(at) {
            return Some(Hot::Close);
        }
        if self.state.show_results(now) {
            return layout::POK.moved(popup::origin(l)).contains(at).then_some(Hot::Ok);
        }
        [(l.summon1, Hot::Summon1), (l.summon10, Hot::Summon10), (l.rodds, Hot::Odds)].into_iter().find(|(r, _)| r.contains(at)).map(|(_, hot)| hot)
    }

    /// A press on the window: on the reels while they roll (or the cards reveal) it skips to the prizes; off the
    /// controls it grabs the window.
    pub fn press(&mut self, cursor: [f32; 2]) {
        let now = secs(crate::control::now());
        let at = self.local(cursor);
        let l = self.layout();
        let span = layout::Rect { x0: l.reel[0].x0, y0: l.reel[0].y0, x1: l.reel[2].x1, y1: l.reel[2].y1 };
        if matches!(self.state.phase(), Phase::Spinning | Phase::Reveal) && span.contains(at) {
            self.state.skip(now);
            return;
        }
        if self.hot_at(at, now).is_none() {
            self.frame.start_drag(cursor);
        }
    }

    /// A click (press and release) at `cursor`.
    pub fn click(&mut self, cursor: [f32; 2]) {
        let now = secs(crate::control::now());
        match self.hot_at(self.local(cursor), now) {
            Some(Hot::Close) => self.close(),
            Some(hot @ (Hot::Summon1 | Hot::Summon10)) => {
                let n = if hot == Hot::Summon1 { 1 } else { 10 };
                // A disabled button ignores the click.
                if self.state.can_summon(n) {
                    self.state.summon(n, now);
                }
            }
            Some(Hot::Odds) => {
                self.state.set_rewards_open(!self.state.rewards_open());
                if self.state.rewards_open() {
                    let [w, h] = screen();
                    self.rewards_frame.position = [((w - layout::REWARDS_W) * 0.5).floor(), ((h - layout::REWARDS_H) * 0.5).floor()];
                }
                self.rewards_frame.open = self.state.rewards_open();
            }
            Some(Hot::Ok) if self.state.phase() == Phase::Done => self.state.ok(),
            _ => {}
        }
    }

    /// The tooltip at `cursor`: a control's, a card's, or the stats plate's.
    pub fn tip(&self, cursor: [f32; 2]) -> Option<String> {
        let now = secs(crate::control::now());
        let at = self.local(cursor);
        let l = self.layout();
        let state = &self.state;
        match self.hot_at(at, now) {
            Some(Hot::Close) => return Some("Close".into()),
            Some(hot @ (Hot::Summon1 | Hot::Summon10)) => {
                let n = if hot == Hot::Summon1 { 1 } else { 10 };
                let cost = model::amount_text(state.machine(), state.price() * n);
                let can = model::can_pull(state.notes(), state.price(), n);
                return Some(if !can {
                    format!("You need {cost}")
                } else if n == 1 {
                    format!("Pull once: {cost}")
                } else {
                    format!("Pull ten times: {cost}")
                });
            }
            Some(_) => return None,
            None => {}
        }
        if state.show_results(now) {
            let g = popup::grid(state.rolled().len() as i32, popup::origin(l));
            let t = now - state.phase_t0() - f64::from(state::POP_S);
            if let Some(i) = popup::card_at(&g, state.phase(), state.rolled().len() as i32, t, at) {
                let prize = &state.rolled()[i as usize];
                let name = if !prize.name.is_empty() {
                    prize.name.clone()
                } else if prize.id != 0 {
                    "Item".into()
                } else {
                    "Quest Points".into()
                };
                return Some(format!("[{}] {name}", state.tier_name(prize.tier)));
            }
        }
        l.stats.contains(at).then(|| model::pity_tip(state.machine(), state.pity_at()).replace('\n', " "))
    }

    /// Paints the window again if its look changed (or it animates), where it changed, and uploads it. `hover` is the control under the
    /// pointer when the window is on top there.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        (grf, items, font, art): (&Grf, &HashMap<u32, crate::ItemInfo>, &Font, &Assets),
        cursor: Option<[f32; 2]>,
        rewards_cursor: Option<[f32; 2]>,
        held: bool,
    ) {
        if !self.state.visible() {
            self.texture = None;
            self.rewards_texture = None;
            self.painted = None;
            return;
        }
        let now = secs(crate::control::now());
        // The Rewards panel: its shown tab breathes, so it is listed every frame it is up (and painted where it changed).
        let old_rewards = self.rewards_texture.take();
        self.rewards_texture = self.rewards_shown().then(|| {
            let at = rewards_cursor.map(|cursor| self.rewards_local(cursor));
            let hover = at.and_then(|at| self.rhot_at(at));
            let held = if self.bar_held { Some(RHot::Bar) } else { hover.filter(|_| held) };
            let pointer = RPointer { hover, held, slot: at.and_then(|at| self.slot_at(at)).map(|(slot, _)| slot) };
            let start = Instant::now();
            let changed = self.painter.paint_rewards(&self.state, now, pointer, &Sources { font, grf, items, art });
            let painted = start.elapsed();
            // Only the parts that change are painted again, and nothing is uploaded when none did.
            let texture = match old_rewards {
                Some(texture) if !changed => texture,
                old => gpu.canvas(old, self.painter.rewards_image()),
            };
            timing("rewards", painted, start.elapsed());
            texture
        });
        let hover = cursor.and_then(|cursor| self.hot_at(self.local(cursor), now));
        let pointer = Pointer { hover, held: held && hover.is_some() };
        let s = &self.state;
        let look = Look {
            machine: std::ptr::from_ref(s.machine()) as usize,
            numbers: [s.notes(), s.pity(), s.pity_at(), s.enabled(), s.price()],
            phase: s.phase(),
            results: s.show_results(now),
            message: s.message().to_owned(),
            bad: s.message_bad(),
            pointer,
            can: [s.can_summon(1), s.can_summon(10)],
        };
        // One more paint after the lights end takes the last of them away.
        let moving = look::animating(s, now);
        if !moving && self.texture.is_some() && self.painted.as_ref() == Some(&look) {
            return;
        }
        let start = Instant::now();
        let changed = self.painter.paint(&self.state, now, pointer, &Sources { font, grf, items, art });
        let painted = start.elapsed();
        if changed || self.texture.is_none() {
            self.texture = Some(gpu.canvas(self.texture.take(), self.painter.image()));
        }
        timing(&format!("machine {:?}{}", s.phase(), if look::fx_on(s, now) { " fx" } else { "" }), painted, start.elapsed());
        self.painted = if moving { None } else { Some(look) };
    }

    /// The painted window, where it is.
    pub fn draw<'a>(&'a self, layer: &mut Layer<'a>) {
        let Some(Canvas { picture: texture, .. }) = &self.texture else { return };
        let l = self.layout();
        let pad = look::popup_pad(l);
        layer.sprites.push((texture, [self.frame.position[0], self.frame.position[1] - pad], texture.size));
    }

    /// The Rewards panel, where it is.
    pub fn draw_rewards<'a>(&'a self, layer: &mut Layer<'a>) {
        if let Some(Canvas { picture: texture, .. }) = &self.rewards_texture {
            layer.sprites.push((texture, self.rewards_frame.position, texture.size));
        }
    }

    /// The test driver's view: the machine, the phase and the numbers.
    pub fn state_json(&self) -> serde_json::Value {
        let s = &self.state;
        let now = secs(crate::control::now());
        serde_json::json!({
            "open": s.visible(),
            "machine": s.machine().title,
            "phase": format!("{:?}", s.phase()),
            "notes": s.notes(),
            "pity": s.pity(),
            "pity_at": s.pity_at(),
            "price": s.price(),
            "enabled": s.enabled(),
            "pending": s.pending(),
            "pull_n": s.pull_n(),
            "granted": s.granted().len(),
            "tiers": s.tiers().len(),
            "rolled": s.rolled().iter().map(|prize| format!("{}:{}x{}", prize.tier, prize.amount, prize.name)).collect::<Vec<_>>(),
            "results": s.show_results(now),
            "message": s.message(),
            "rewards_open": s.rewards_open(),
            "rewards_tab": s.rewards_tab(),
            "rewards_scroll": s.rewards_scroll(),
            "rewards_rows": self.max_scroll(),
            "replay": self.replay.is_some(),
        })
    }

    /// The controls as click targets (screen boxes [x, y, w, h]).
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if !self.state.visible() {
            return Vec::new();
        }
        let l = self.layout();
        let now = secs(crate::control::now());
        let p = self.frame.position;
        let at = |r: layout::Rect| [p[0] + r.x0, p[1] + r.y0, r.width(), r.height()];
        let mut boxes = vec![("gacha_close".to_owned(), at(l.close))];
        if self.state.show_results(now) {
            boxes.push(("gacha_ok".into(), at(layout::POK.moved(popup::origin(l)))));
        } else {
            boxes.extend([("gacha_summon1", l.summon1), ("gacha_summon10", l.summon10), ("gacha_odds", l.rodds)].map(|(name, r)| (name.to_owned(), at(r))));
        }
        if self.rewards_shown() {
            let p = self.rewards_frame.position;
            let at = |r: layout::Rect| [p[0] + r.x0, p[1] + r.y0, r.width(), r.height()];
            boxes.push(("gacha_rewards_close".into(), at(layout::RCLOSE)));
            boxes.extend((0..rewards::tabs(&self.state)).map(|tab| (format!("gacha_tab:{tab}"), at(rewards::tab_rect(tab)))));
        }
        boxes.push(("gacha_reels".into(), at(layout::Rect { x0: l.reel[0].x0, y0: l.reel[0].y0, x1: l.reel[2].x1, y1: l.reel[2].y1 })));
        boxes
    }
}
