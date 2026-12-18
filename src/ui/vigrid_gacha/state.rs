//! The Gacha's state machine, pure: no drawing, no bridge, no clock. Caravan's `core/gacha_state` (the DLL's
//! `ui_gacha_open`, `ui_gacha_reset`, `ui_gacha_reply`, `start_pull`, `claim`, `choose_reels`, `switch_machine` and the
//! phase steps of `ui_gacha_frame`), with the same messages and timings. `now` is seconds on any steady clock.
//!
//! The server rolls, charges and records every pull as pending before anything spins; this only animates the result
//! and then claims it. The window sends `take_requests()` after every call (telling `send_failed` when the bridge won't
//! take one), hands a reply to `on_reply` only when it answers the newest request of its kind, and ticks it once a
//! frame while shown.

use super::model::{self, Machine, TierClass, atoi};

/// Reel 1 stops this long after the Summon click.
pub const SPIN_S: f32 = 1.1;
/// Each next reel stops this much later.
pub const REEL_GAP_S: f32 = 0.55;
/// One more card in the popup every step.
pub const REVEAL_STEP_S: f32 = 0.16;
/// The last reel's stop light plays out before the cards.
pub const POP_S: f32 = 0.8;
/// Pulling / Claiming give up waiting after this.
pub const REPLY_TIMEOUT_S: f64 = 10.0;

/// One prize row: from `gacha prize` (no qp), `gacha rolled` / `gacha granted`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prize {
    pub tier: i32,
    /// 0 = Quest Points, -1 a mystery tile.
    pub id: i32,
    pub amount: i32,
    pub qp: i32,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tier {
    pub name: String,
    pub pct: String,
    /// Prizes in the tier (an older server sent only this for the costumes).
    pub count: i32,
}

/// The DLL's Phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Pulling,
    Spinning,
    Reveal,
    Claiming,
    Done,
}

/// Reel symbols, in the strip's order: 7, cherries, star; each red, blue, purple.
pub const SYM_7_RED: i32 = 0;
pub const SYM_7_BLUE: i32 = 1;
pub const SYM_7_PURPLE: i32 = 2;
pub const SYM_CHERRY_RED: i32 = 3;
pub const SYM_CHERRY_BLUE: i32 = 4;
#[cfg(test)]
pub const SYM_CHERRY_PURPLE: i32 = 5;
pub const SYM_STAR_RED: i32 = 6;
pub const SYM_STAR_BLUE: i32 = 7;
pub const SYM_STAR_PURPLE: i32 = 8;
pub const SYM_COUNT: i32 = 9;

/// What a request asks for; the window tags each sent line with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Req {
    Info,
    Pull,
    Claim,
}

/// The kind of a line `take_requests` gave.
pub fn request_kind(line: &str) -> Req {
    if line.ends_with(" info") {
        Req::Info
    } else if line.ends_with(" claim") {
        Req::Claim
    } else {
        Req::Pull
    }
}

/// `split` with at most `max_parts` parts, the last keeping any further separators (names).
fn split(text: &str, sep: char, max_parts: usize) -> Vec<&str> {
    text.splitn(max_parts, sep).collect()
}

/// "<t>:<id>:<amount>[:<qp>]:<name>" after `head`.
fn parse_prize(line: &str, head: &str, has_qp: bool) -> Option<Prize> {
    let fields = split(line.strip_prefix(head)?, ':', if has_qp { 5 } else { 4 });
    if fields.len() < 3 {
        return None;
    }
    let tier = atoi(fields[0]);
    // The tiers are indexed with it: never trust it out of range.
    if !(0..16).contains(&tier) {
        return None;
    }
    Some(Prize {
        tier,
        id: atoi(fields[1]),
        amount: atoi(fields[2]),
        qp: if has_qp && fields.len() > 3 { atoi(fields[3]) } else { 0 },
        name: if fields.len() > if has_qp { 4 } else { 3 } { fields.last().unwrap().to_string() } else { String::new() },
    })
}

pub struct State {
    open: bool,
    /// Requests not yet taken.
    out: Vec<String>,
    /// A reply of that kind is wanted (the DLL's g_*_req != 0).
    want_info: bool,
    want_pull: bool,
    want_claim: bool,
    /// The machine the window fronts; `want` the other one clicked while a pull was in flight, switched to once that
    /// pull is handed over (the claim must go to the machine that rolled it).
    machine: &'static Machine,
    want: Option<&'static Machine>,
    notes: i32,
    pity: i32,
    pity_at: i32,
    enabled: i32,
    pending: i32,
    price: i32,
    tiers: Vec<Tier>,
    /// Tier -> its prize rows (none: a mystery tier).
    prizes: std::collections::BTreeMap<i32, Vec<Prize>>,
    rolled: Vec<Prize>,
    granted: Vec<Prize>,
    phase: Phase,
    t0: f64,
    pull_n: i32,
    msg: String,
    msg_bad: bool,
    reel_final: [i32; 3],
    fx_level: i32,
    fx_rgb: u32,
    rewards_open: bool,
    spin_t0: f64,
    stop_base: f64,
    rtab: i32,
    rscroll: i32,
    /// Restored by `send_failed(Pull)`: the DLL's start_pull changes no phase when the send fails.
    pre_pull: (Phase, f64, f64),
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            out: Vec::new(),
            want_info: false,
            want_pull: false,
            want_claim: false,
            machine: model::zeny(),
            want: None,
            notes: 0,
            pity: 0,
            pity_at: 100,
            enabled: 1,
            pending: 0,
            price: 1,
            tiers: Vec::new(),
            prizes: Default::default(),
            rolled: Vec::new(),
            granted: Vec::new(),
            phase: Phase::Idle,
            t0: 0.0,
            pull_n: 0,
            msg: String::new(),
            msg_bad: false,
            reel_final: [SYM_7_RED; 3],
            fx_level: 0,
            fx_rgb: 0xffcf6a,
            rewards_open: false,
            spin_t0: -100.0,
            stop_base: f64::from(SPIN_S),
            rtab: 0,
            rscroll: 0,
            pre_pull: (Phase::Idle, 0.0, -100.0),
        }
    }
}

const NO_PRIZES: &[Prize] = &[];

impl State {
    // ------------------------------------------------------------ requests
    fn request_info(&mut self) {
        self.out.push(model::cmd(self.machine, "info"));
        self.want_info = true;
    }

    /// The bridge lines to send, oldest first.
    pub fn take_requests(&mut self) -> Vec<String> {
        std::mem::take(&mut self.out)
    }

    /// The bridge wouldn't take a request of `kind`: no reply will come. A pull says so and spins nothing.
    pub fn send_failed(&mut self, kind: Req) {
        match kind {
            Req::Info => self.want_info = false,
            // Stays Claiming until the reply timeout, as in the DLL.
            Req::Claim => self.want_claim = false,
            Req::Pull => {
                self.want_pull = false;
                self.msg = "Not connected - try again in a moment.".into();
                self.msg_bad = true;
                (self.phase, self.t0, self.spin_t0) = self.pre_pull;
            }
        }
    }

    /// start_pull: Summon 1x / 10x.
    pub fn summon(&mut self, n: i32, now: f64) {
        self.pull_n = n;
        self.rolled.clear();
        self.granted.clear();
        self.msg.clear();
        self.out.push(model::cmd(self.machine, &format!("pull {n}")));
        self.want_pull = true;
        self.pre_pull = (self.phase, self.t0, self.spin_t0);
        self.phase = Phase::Pulling;
        self.t0 = now;
        self.spin_t0 = now;
    }

    /// The Summon button's state: no pull shown, machine on, enough currency.
    pub fn can_summon(&self, n: i32) -> bool {
        matches!(self.phase, Phase::Idle | Phase::Done) && self.enabled != 0 && model::can_pull(self.notes, self.price, n)
    }

    fn claim(&mut self, now: f64) {
        self.out.push(model::cmd(self.machine, "claim"));
        self.want_claim = true;
        self.phase = Phase::Claiming;
        self.t0 = now;
    }

    /// What the reels stop on, from the best prize: red 7s for a costume, purple 7s for a Very rare, blue 7s for Quest
    /// Points, stars for a Rare, a pair of cherries for an Uncommon, else a mix.
    fn choose_reels(&mut self) {
        let best = self.rolled.iter().map(|prize| prize.tier).max().unwrap_or(-1);
        let best_name = usize::try_from(best).ok().and_then(|tier| self.tiers.get(tier)).map_or("", |tier| tier.name.as_str()).to_owned();
        self.fx_level = model::fx_level(self.machine, &best_name);
        self.fx_rgb = model::fx_colour(self.fx_level);
        self.reel_final = match model::tier_class(&best_name) {
            TierClass::Costume => [SYM_7_RED; 3],
            TierClass::VeryRare => [SYM_7_PURPLE; 3],
            TierClass::Quest => [SYM_7_BLUE; 3],
            TierClass::Rare => [SYM_STAR_BLUE; 3],
            TierClass::Uncommon => [SYM_CHERRY_RED, SYM_STAR_PURPLE, SYM_CHERRY_RED],
            TierClass::Common => [SYM_CHERRY_BLUE, SYM_7_PURPLE, SYM_STAR_RED],
        };
    }

    /// Shows the other machine, forgetting the first one's numbers. Only with no pull in flight.
    fn switch_machine(&mut self, machine: &'static Machine) {
        self.machine = machine;
        self.want = None;
        self.tiers.clear();
        self.prizes.clear();
        self.rolled.clear();
        self.granted.clear();
        (self.notes, self.pity, self.pending) = (0, 0, 0);
        self.pity_at = 100;
        self.enabled = 1;
        self.price = 1;
        (self.rtab, self.rscroll) = (0, 0);
        self.msg.clear();
        self.phase = Phase::Idle;
        (self.want_pull, self.want_claim) = (false, false);
    }

    /// A pull is between Summon and its claim's reply.
    pub fn pull_in_flight(&self) -> bool {
        matches!(self.phase, Phase::Pulling | Phase::Spinning | Phase::Reveal | Phase::Claiming)
    }

    // ------------------------------------------------------------ entry points
    /// ui_gacha_open: the "[vgauto] gacha open[ mvp]" push for `machine`.
    pub fn open(&mut self, machine: &'static Machine, now: f64) {
        self.open = true;
        if self.phase == Phase::Done {
            self.phase = Phase::Idle;
        }
        // Still waiting on a reply that will never come (the bridge dropped): start over; the info reply claims anything
        // that was charged.
        if matches!(self.phase, Phase::Pulling | Phase::Claiming) && now - self.t0 > REPLY_TIMEOUT_S {
            self.phase = Phase::Idle;
            (self.want_pull, self.want_claim) = (false, false);
        }
        if !std::ptr::eq(machine, self.machine) {
            // Not before the pull is handed over: `tick` switches then.
            if self.pull_in_flight() {
                self.want = Some(machine);
                return;
            }
            self.switch_machine(machine);
        } else {
            self.want = None;
        }
        self.msg.clear();
        self.request_info();
    }

    /// ui_gacha_reset: a new bridge session (relog). The window forgets its request ids.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn visible(&self) -> bool {
        self.open
    }

    /// A reply's lines (without the end line), for the newest request of `kind`.
    pub fn on_reply(&mut self, kind: Req, lines: &[String], now: f64) {
        let busy = lines.iter().any(|line| line.starts_with("[vgauto] busy") || line.contains("Too many requests"));
        match kind {
            Req::Info => {
                if !std::mem::take(&mut self.want_info) {
                    return;
                }
                // Keep what was read before: a busy reply carries no tiers.
                if busy {
                    self.msg = model::error_text(self.machine, 6);
                    self.msg_bad = true;
                    return;
                }
                self.tiers.clear();
                self.prizes.clear();
                for line in lines {
                    let mut info =
                        model::Info { notes: self.notes, pity: self.pity, pity_at: self.pity_at, enabled: self.enabled, pending: 0, price: self.price };
                    if model::parse_info(line, &mut info) {
                        (self.notes, self.pity, self.pity_at, self.enabled, self.pending, self.price) =
                            (info.notes, info.pity, info.pity_at, info.enabled, info.pending, info.price);
                    } else if let Some(rest) = line.strip_prefix("[vgauto] gacha tier ") {
                        if let [t, name, pct, count] = split(rest, ':', 4).as_slice()
                            && let Ok(t) = usize::try_from(atoi(t))
                            && t < 16
                        {
                            if self.tiers.len() <= t {
                                self.tiers.resize(t + 1, Tier::default());
                            }
                            self.tiers[t] = Tier { name: name.to_string(), pct: pct.to_string(), count: atoi(count) };
                        }
                    } else if let Some(prize) = parse_prize(line, "[vgauto] gacha prize ", false) {
                        self.prizes.entry(prize.tier).or_default().push(prize);
                    }
                }
                if self.enabled == 0 {
                    // The machine is off: say so.
                    self.msg = model::error_text(self.machine, 1);
                    self.msg_bad = true;
                } else if self.pending > 0 && self.phase != Phase::Claiming {
                    // Prizes left from an interrupted pull: hand them over before anything else.
                    self.msg = model::error_text(self.machine, 8);
                    self.msg_bad = false;
                    self.claim(now);
                }
            }
            Req::Pull => {
                if !std::mem::take(&mut self.want_pull) {
                    return;
                }
                let mut err = if busy { 6 } else { -1 };
                for line in lines {
                    if let Some(prize) = parse_prize(line, "[vgauto] gacha rolled ", true) {
                        self.rolled.push(prize);
                    } else if line.starts_with("[vgauto] gacha pulled") {
                        err = model::kv_int(line, "err", -1);
                        self.pity = model::kv_int(line, "pity", self.pity);
                        self.notes = model::kv_int(line, "notes", self.notes);
                    }
                }
                // An earlier pull is still pending: hand it over; the player pulls again after.
                if err == 8 {
                    self.rolled.clear();
                    self.msg = model::error_text(self.machine, 8);
                    self.msg_bad = false;
                    self.claim(now);
                    return;
                }
                if err != 0 || self.rolled.is_empty() {
                    self.rolled.clear();
                    self.msg = model::error_text(self.machine, if err < 0 { 99 } else { err });
                    self.msg_bad = true;
                    self.phase = Phase::Idle;
                    return;
                }
                // Closed while the pull was on its way: no reels to watch, hand it over now.
                if !self.open {
                    self.claim(now);
                    return;
                }
                self.choose_reels();
                self.phase = Phase::Spinning;
                // Spin a little after a slow reply.
                self.stop_base = f64::from(SPIN_S).max(now - self.spin_t0 + 0.4);
            }
            Req::Claim => {
                if !std::mem::take(&mut self.want_claim) {
                    return;
                }
                let mut err = if busy { 6 } else { -1 };
                for line in lines {
                    if let Some(prize) = parse_prize(line, "[vgauto] gacha granted ", true) {
                        self.granted.push(prize);
                    } else if line.starts_with("[vgauto] gacha claimed") {
                        err = model::kv_int(line, "err", -1);
                    }
                }
                self.phase = Phase::Done;
                if err == 0 {
                    self.msg.clear();
                    // Leftovers from an interrupted pull: show what was handed over.
                    if self.rolled.is_empty() {
                        self.rolled = self.granted.clone();
                    }
                } else {
                    // The rows stay pending server-side; Claim retries.
                    self.msg = model::claim_error_text(if err < 0 { 99 } else { err });
                    self.msg_bad = true;
                }
                // Notes and pity after the pull.
                self.request_info();
            }
        }
    }

    // ------------------------------------------------------------ user actions
    /// The popup's OK: back to Idle.
    pub fn ok(&mut self) {
        self.rolled.clear();
        self.msg.clear();
        self.phase = Phase::Idle;
    }

    /// A click on the reels while they roll or the cards reveal: straight to the prizes.
    pub fn skip(&mut self, now: f64) {
        if matches!(self.phase, Phase::Spinning | Phase::Reveal) {
            self.claim(now);
        }
    }

    /// The window's Close: closed mid-animation, the pull is claimed now.
    pub fn close(&mut self, now: f64) {
        self.open = false;
        self.rewards_open = false;
        if matches!(self.phase, Phase::Spinning | Phase::Reveal) {
            self.claim(now);
        }
    }

    /// Once a frame while shown: the deferred machine switch, the phase clock, the reply timeouts.
    pub fn tick(&mut self, now: f64) {
        let last_stop = self.stop_base + f64::from(REEL_GAP_S) * 2.0;
        // The other machine was clicked during a pull: its prizes are handed over now, switch (a popup waits for OK).
        if let Some(want) = self.want
            && !self.pull_in_flight()
            && (self.phase != Phase::Done || self.rolled.is_empty())
        {
            self.switch_machine(want);
            self.request_info();
        }
        // The reels stop one by one (each with its stop light) -> cards reveal -> claim.
        if self.phase == Phase::Spinning && now - self.spin_t0 > last_stop + 0.35 {
            self.phase = Phase::Reveal;
            self.t0 = now;
        }
        if self.phase == Phase::Reveal && now - self.t0 > f64::from(POP_S) + f64::from(REVEAL_STEP_S) * self.rolled.len() as f64 + 0.5 {
            self.claim(now);
        }
        // A pull or claim whose reply never came: stop waiting and ask again; the info reply claims what was charged.
        if matches!(self.phase, Phase::Pulling | Phase::Claiming) && now - self.t0 > REPLY_TIMEOUT_S {
            self.phase = Phase::Idle;
            (self.want_pull, self.want_claim) = (false, false);
            self.rolled.clear();
            self.msg = "The machine didn't answer - checking again...".into();
            self.msg_bad = true;
            self.request_info();
        }
    }

    /// The "Your Pull" popup is up: the last reel's light has played, or the claim is on its way / done.
    pub fn show_results(&self, now: f64) -> bool {
        !self.rolled.is_empty() && ((self.phase == Phase::Reveal && now - self.t0 > f64::from(POP_S)) || matches!(self.phase, Phase::Claiming | Phase::Done))
    }

    // ------------------------------------------------------------ getters
    pub fn rewards_open(&self) -> bool {
        self.rewards_open
    }
    pub fn set_rewards_open(&mut self, open: bool) {
        self.rewards_open = open;
    }
    pub fn rewards_tab(&self) -> i32 {
        self.rtab
    }
    pub fn set_rewards_tab(&mut self, tab: i32) {
        self.rtab = tab;
    }
    pub fn rewards_scroll(&self) -> i32 {
        self.rscroll
    }
    pub fn set_rewards_scroll(&mut self, row: i32) {
        self.rscroll = row;
    }
    pub fn machine(&self) -> &'static Machine {
        self.machine
    }
    pub fn notes(&self) -> i32 {
        self.notes
    }
    pub fn pity(&self) -> i32 {
        self.pity
    }
    pub fn pity_at(&self) -> i32 {
        self.pity_at
    }
    pub fn enabled(&self) -> i32 {
        self.enabled
    }
    pub fn pending(&self) -> i32 {
        self.pending
    }
    pub fn price(&self) -> i32 {
        self.price
    }
    pub fn tiers(&self) -> &[Tier] {
        &self.tiers
    }
    /// A tier's prize rows; empty for a mystery tier.
    pub fn prizes(&self, tier: i32) -> &[Prize] {
        self.prizes.get(&tier).map_or(NO_PRIZES, Vec::as_slice)
    }
    pub fn rolled(&self) -> &[Prize] {
        &self.rolled
    }
    pub fn granted(&self) -> &[Prize] {
        &self.granted
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    /// When the current phase started.
    pub fn phase_t0(&self) -> f64 {
        self.t0
    }
    /// When the reels started (the Summon click).
    pub fn spin_t0(&self) -> f64 {
        self.spin_t0
    }
    /// Reel 1 stops this long after spin_t0.
    pub fn stop_base(&self) -> f64 {
        self.stop_base
    }
    pub fn reel_final(&self, reel: usize) -> i32 {
        self.reel_final.get(reel).copied().unwrap_or(SYM_7_RED)
    }
    pub fn fx_level(&self) -> i32 {
        self.fx_level
    }
    pub fn fx_rgb(&self) -> u32 {
        self.fx_rgb
    }
    /// The line over the reels ("" none); bad = red.
    pub fn message(&self) -> &str {
        &self.msg
    }
    pub fn message_bad(&self) -> bool {
        self.msg_bad
    }
    pub fn pull_n(&self) -> i32 {
        self.pull_n
    }
    /// A tier's name, "" for none.
    pub fn tier_name(&self, tier: i32) -> &str {
        usize::try_from(tier).ok().and_then(|tier| self.tiers.get(tier)).map_or("", |tier| tier.name.as_str())
    }
}
