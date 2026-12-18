//! The painter's gate: fixed runs of frames through every phase, painted at fixed `now`s by one long-lived painter (as
//! the window does), each frame also painted by a fresh painter (no caches) and compared, and every image hashed. The
//! hashes were taken from the painter before it kept anything between frames: a cache may make it faster, never change
//! a pixel. The art is Vigrid's, so the test reads the game's data: `DATA_INI` (or `RUSTNAROK_CLIENT_VIGRID_GACHA_INI`).
//!
//! `cargo test --release --bin rustnarok-client vigrid_gacha::golden -- --ignored --nocapture --test-threads 1`
//! (`paint_timing` prints each phase's paint time, median and max, over the same runs; with
//! `RUSTNAROK_CLIENT_VIGRID_GACHA_SLOW` set, also each paint over 8 ms).

use std::collections::HashMap;
use std::time::Instant;

use rustnarok_client::grf::Grf;
use rustnarok_client::text::Font;

use super::fixtures::*;
use super::look::{self, Art, Hot, Painter, Pointer, RHot, RPointer, Sources};
use super::model;
use super::state::{Phase, Req, State, request_kind};

const DATA_INI: &str = "/home/razi/vigrid-ro-0219/DATA.INI";

/// Each run's hash, from the painter as it was before any caching.
const EXPECTED: &[(&str, u64)] = &[
    ("zeny idle", 0x732589c7f2b814c5),
    ("zeny pull 10 costume", 0xce7f8333cd31bf20),
    ("zeny pull 1 very rare", 0x91f8e6c4a202bde5),
    ("zeny pull 1 rare", 0x7b76eb4ad8e694e8),
    ("zeny pull 1 uncommon", 0xf0e0472049b2b43a),
    ("zeny pull 1 common", 0x03589599e9dd0ba9),
    ("zeny skip mid-spin", 0x1e1f667b04844f0b),
    ("zeny errors", 0x13ee9930dd8f15b9),
    ("mvp", 0x99a659d87245e567),
    ("rewards", 0x8ff407b9166721ca),
    ("machine and rewards", 0xa8f7e0dca9895156),
];

struct Env {
    grf: Grf,
    items: HashMap<u32, crate::ItemInfo>,
    font: Font,
    art: Art,
}

impl Env {
    fn load() -> Self {
        let ini = std::env::var("RUSTNAROK_CLIENT_VIGRID_GACHA_INI").unwrap_or_else(|_| DATA_INI.into());
        let ini = std::path::Path::new(&ini);
        let mut grf = Grf::open_data_ini(ini, None).unwrap_or_else(|error| panic!("{}: {error}", ini.display()));
        grf.add_overlay(ini.parent().unwrap());
        crate::set_langtype(rustnarok_client::clientinfo::load(&grf).first());
        let items = rustnarok_client::lua::item_info(&grf).expect("item info");
        let art = Art::load(&grf);
        Self { grf, items, font: Font::load(), art }
    }

    fn sources(&self) -> Sources<'_> {
        Sources { font: &self.font, grf: &self.grf, items: &self.items, art: &self.art }
    }
}

fn fnv(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
}

fn image_hash(image: &image::RgbaImage) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    fnv(&mut hash, &image.width().to_le_bytes());
    fnv(&mut hash, &image.height().to_le_bytes());
    fnv(&mut hash, image.as_raw());
    hash
}

struct Run<'a> {
    env: &'a Env,
    painter: Painter,
    /// Compare each frame with a fresh painter's.
    check: bool,
    name: &'static str,
    hash: u64,
    frames: usize,
    hashes: Vec<(&'static str, u64, usize)>,
    times: HashMap<String, Vec<f64>>,
}

impl<'a> Run<'a> {
    fn new(env: &'a Env, check: bool) -> Self {
        Self { env, painter: Painter::default(), check, name: "", hash: 0, frames: 0, hashes: Vec::new(), times: HashMap::new() }
    }

    fn begin(&mut self, name: &'static str) {
        self.name = name;
        self.hash = 0xcbf2_9ce4_8422_2325;
        self.frames = 0;
    }

    fn end(&mut self) {
        self.hashes.push((self.name, self.hash, self.frames));
    }

    fn add(&mut self, what: String, ms: f64, image: &image::RgbaImage, cold: Option<image::RgbaImage>, now: f64) {
        if let Some(cold) = cold
            && cold != *image
        {
            // Where: (x, y, fresh, kept).
            let diff: Vec<_> =
                cold.enumerate_pixels().filter(|(x, y, p)| image.get_pixel(*x, *y) != *p).map(|(x, y, p)| (x, y, p.0, image.get_pixel(x, y).0)).collect();
            panic!(
                "{}: {what} at {now}: the kept painter's frame differs from a fresh one's in {} px: {:?}",
                self.name,
                diff.len(),
                &diff[..diff.len().min(5)]
            );
        }
        if !self.check && std::env::var_os("RUSTNAROK_CLIENT_VIGRID_GACHA_SLOW").is_some() && ms > 8.0 {
            println!("slow: {} {what} at {now:.3}: {ms:.1} ms", self.name);
        }
        fnv(&mut self.hash, &image_hash(image).to_le_bytes());
        self.frames += 1;
        self.times.entry(what).or_default().push(ms);
    }

    fn machine(&mut self, s: &State, now: f64, pointer: Pointer) {
        let sources = self.env.sources();
        let start = Instant::now();
        self.painter.paint(s, now, pointer, &sources);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let image = self.painter.image().clone();
        let cold = self.check.then(|| {
            let mut cold = Painter::default();
            cold.paint(s, now, pointer, &sources);
            cold.image().clone()
        });
        let what = format!("machine {:?}{}", s.phase(), if look::fx_on(s, now) { " fx" } else { "" });
        self.add(what, ms, &image, cold, now);
    }

    fn rewards(&mut self, s: &State, now: f64, pointer: RPointer) {
        let sources = self.env.sources();
        let start = Instant::now();
        self.painter.paint_rewards(s, now, pointer, &sources);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let image = self.painter.rewards_image().clone();
        let cold = self.check.then(|| {
            let mut cold = Painter::default();
            cold.paint_rewards(s, now, pointer, &sources);
            cold.rewards_image().clone()
        });
        self.add("rewards".into(), ms, &image, cold, now);
    }
}

/// A state answered as the replay answers: info, the pull's and the claim's replies some frames after each request.
struct Sim {
    state: State,
    pull: &'static str,
    claim: &'static str,
    info: String,
    due: Vec<(f64, Req, String)>,
}

impl Sim {
    fn opened(machine: &'static model::Machine, info: &str, now: f64) -> Self {
        let mut sim = Self { state: State::default(), pull: PULL1_COMMON, claim: CLAIM_OK, info: info.to_owned(), due: Vec::new() };
        sim.state.open(machine, now);
        sim.step(now);
        sim
    }

    /// One frame's pump: replies that are due, the tick, the requests.
    fn step(&mut self, now: f64) {
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.due).into_iter().partition(|(at, _, _)| *at <= now);
        self.due = later;
        for (_, kind, text) in due {
            self.state.on_reply(kind, &lines(&text), now);
        }
        self.state.tick(now);
        for line in self.state.take_requests() {
            let kind = request_kind(&line);
            let (delay, text) = match kind {
                Req::Info => (0.1, self.info.clone()),
                Req::Pull => (0.2, self.pull.to_owned()),
                Req::Claim => (0.3, self.claim.to_owned()),
            };
            self.due.push((now + delay, kind, text));
        }
    }
}

/// 60 frames a second (every `every`th painted), from `from` for `secs`, each `now` a little off the whole frame.
fn frames(run: &mut Run, sim: &mut Sim, from: f64, secs: f64, every: usize, pointer: Pointer) -> f64 {
    let n = (secs * 60.0).round() as usize;
    for k in 0..n {
        let now = from + k as f64 / 60.0 + 0.0137;
        sim.step(now);
        if k % every == 0 {
            run.machine(&sim.state, now, pointer);
        }
    }
    from + n as f64 / 60.0
}

/// Until the phase is `phase` (at most 20 s), then `after` s more.
fn until(run: &mut Run, sim: &mut Sim, t: f64, phase: Phase, after: f64, every: usize, pointer: Pointer) -> f64 {
    let mut k = 0;
    let mut left = None;
    loop {
        let now = t + k as f64 / 60.0 + 0.0137;
        sim.step(now);
        if left.is_none() && sim.state.phase() == phase {
            left = Some((after * 60.0).round() as usize);
        }
        if k % every == 0 || left.is_some() {
            run.machine(&sim.state, now, pointer);
        }
        k += 1;
        match &mut left {
            Some(0) => return t + k as f64 / 60.0,
            Some(n) => *n -= 1,
            None => assert!(k < 20 * 60, "{}: never {phase:?}", run.name),
        }
    }
}

const NONE: Pointer = Pointer { hover: None, held: false };

fn hover(hot: Hot) -> Pointer {
    Pointer { hover: Some(hot), held: false }
}

fn held(hot: Hot) -> Pointer {
    Pointer { hover: Some(hot), held: true }
}

/// A pull of `n` answered with `pull` and `claim`, watched to its popup's OK (hovered, held), then idle again.
fn pull(run: &mut Run, sim: &mut Sim, t: f64, n: i32, pull: &'static str, claim: &'static str, every: usize) -> f64 {
    (sim.pull, sim.claim) = (pull, claim);
    sim.state.summon(n, t);
    let mut t = until(run, sim, t, Phase::Done, 0.6, every, NONE);
    t = frames(run, sim, t, 0.2, 1, hover(Hot::Ok));
    t = frames(run, sim, t, 0.1, 1, held(Hot::Ok));
    sim.state.ok();
    frames(run, sim, t, 0.3, 1, NONE)
}

fn machine_runs(run: &mut Run) {
    run.begin("zeny idle");
    let mut sim = Sim::opened(model::zeny(), INFO, 0.0137);
    let mut t = frames(run, &mut sim, 0.0, 0.4, 1, NONE);
    for pointer in [hover(Hot::Summon1), held(Hot::Summon1), hover(Hot::Summon10), held(Hot::Summon10), hover(Hot::Odds), hover(Hot::Close), NONE] {
        t = frames(run, &mut sim, t, 0.1, 1, pointer);
    }
    run.end();

    run.begin("zeny pull 10 costume");
    t = pull(run, &mut sim, t + 0.003, 10, PULL10_COSTUME, CLAIM_OK, 1);
    run.end();

    for (name, fixture, every) in [
        ("zeny pull 1 very rare", PULL1_VERYRARE, 1),
        ("zeny pull 1 rare", PULL1_RARE, 2),
        ("zeny pull 1 uncommon", PULL1_UNCOMMON, 3),
        ("zeny pull 1 common", PULL1_COMMON, 3),
    ] {
        run.begin(name);
        t = pull(run, &mut sim, t + 0.011, 1, fixture, CLAIM_OK, every);
        run.end();
    }

    run.begin("zeny skip mid-spin");
    (sim.pull, sim.claim) = (PULL1_RARE, CLAIM_OK);
    sim.state.summon(1, t);
    t = until(run, &mut sim, t, Phase::Spinning, 0.9, 1, NONE);
    sim.state.skip(t);
    t = until(run, &mut sim, t, Phase::Done, 0.3, 1, NONE);
    sim.state.ok();
    t = frames(run, &mut sim, t, 0.2, 1, NONE);
    run.end();

    run.begin("zeny errors");
    (sim.pull, sim.claim) = (PULL_ERR3, CLAIM_OK);
    sim.state.summon(10, t);
    t = frames(run, &mut sim, t, 0.6, 1, hover(Hot::Summon10));
    (sim.pull, sim.claim) = (PULL_ERR8, CLAIM_ERR4);
    sim.state.summon(1, t);
    t = until(run, &mut sim, t, Phase::Done, 0.4, 1, NONE);
    (sim.pull, sim.claim) = (PULL_ERR8, CLAIM_OK);
    sim.state.summon(1, t);
    t = until(run, &mut sim, t, Phase::Done, 0.5, 1, hover(Hot::Ok));
    sim.state.ok();
    t = frames(run, &mut sim, t, 0.2, 1, NONE);
    run.end();

    run.begin("mvp");
    sim.state.open(model::mvp(), t);
    t = frames(run, &mut sim, t, 0.4, 1, hover(Hot::Summon1));
    t = pull(run, &mut sim, t + 0.007, 10, PULL10_COSTUME, CLAIM_OK, 1);
    t = pull(run, &mut sim, t + 0.007, 1, PULL1_VERYRARE, CLAIM_OK, 1);
    sim.state.open(model::zeny(), t);
    frames(run, &mut sim, t, 0.3, 1, NONE);
    run.end();
}

fn rewards_runs(run: &mut Run) {
    let env_frames = |run: &mut Run, s: &State, t: &mut f64, secs: f64, pointer: RPointer| {
        for k in 0..(secs * 60.0).round() as usize {
            run.rewards(s, *t + k as f64 / 60.0 + 0.0071, pointer);
        }
        *t += secs;
    };
    let none = RPointer { hover: None, held: None, slot: None };
    run.begin("rewards");
    let mut s = opened(&info_full());
    let mut t = 0.0;
    env_frames(run, &s, &mut t, 0.5, none);
    for slot in [0, 1, 12, 13, 13, 40] {
        env_frames(run, &s, &mut t, 0.05, RPointer { slot: Some(slot), ..none });
    }
    env_frames(run, &s, &mut t, 0.1, RPointer { hover: Some(RHot::Tab(2)), ..none });
    env_frames(run, &s, &mut t, 0.1, RPointer { hover: Some(RHot::Tab(2)), held: Some(RHot::Tab(2)), slot: None });
    s.set_rewards_tab(1);
    env_frames(run, &s, &mut t, 0.2, none);
    for row in [1, 2, 3, 2] {
        s.set_rewards_scroll(row);
        env_frames(run, &s, &mut t, 0.05, RPointer { hover: Some(RHot::Bar), held: Some(RHot::Bar), slot: None });
    }
    env_frames(run, &s, &mut t, 0.1, RPointer { hover: Some(RHot::Bar), ..none });
    env_frames(run, &s, &mut t, 0.1, RPointer { hover: Some(RHot::Close), ..none });
    env_frames(run, &s, &mut t, 0.1, RPointer { hover: Some(RHot::Close), held: Some(RHot::Close), slot: None });
    s.set_rewards_scroll(0);
    for tab in [4, 5, 0] {
        s.set_rewards_tab(tab);
        env_frames(run, &s, &mut t, 0.2, RPointer { slot: Some(1), ..none });
    }
    let mut s = opened(&info_mystery());
    s.set_rewards_tab(5);
    env_frames(run, &s, &mut t, 0.3, RPointer { slot: Some(3), ..none });
    let s = opened(INFO);
    env_frames(run, &s, &mut t, 0.3, none);
    run.end();

    // The two painted in the same frames, as when the panel is up over the machine.
    run.begin("machine and rewards");
    let mut sim = Sim::opened(model::zeny(), &info_full(), 0.0137);
    sim.state.set_rewards_tab(3);
    for k in 0..40 {
        let now = 0.5 + k as f64 / 60.0 + 0.0049;
        sim.step(now);
        run.machine(&sim.state, now, if k < 20 { NONE } else { hover(Hot::Odds) });
        run.rewards(&sim.state, now, RPointer { slot: (k >= 10).then_some(k % 7), ..none });
    }
    run.end();
}

/// Each run's name, hash and frames; each kind of paint's times in ms.
type Results = (Vec<(&'static str, u64, usize)>, HashMap<String, Vec<f64>>);

fn runs(env: &Env, check: bool) -> Results {
    let mut run = Run::new(env, check);
    machine_runs(&mut run);
    rewards_runs(&mut run);
    (run.hashes, run.times)
}

#[test]
#[ignore = "needs Vigrid's game data"]
fn paints_the_same_pixels() {
    let (hashes, _) = runs(&Env::load(), true);
    for (name, hash, frames) in &hashes {
        println!("        (\"{name}\", {hash:#018x}), // {frames} frames");
    }
    let got: Vec<(&str, u64)> = hashes.iter().map(|(name, hash, _)| (*name, *hash)).collect();
    assert_eq!(got, EXPECTED);
}

#[test]
#[ignore = "needs Vigrid's game data; a benchmark"]
fn paint_timing() {
    // Each frame's fastest of three: what the paint costs, less what else the machine was doing.
    let env = Env::load();
    let mut times = runs(&env, false).1;
    for _ in 0..2 {
        for (what, again) in runs(&env, false).1 {
            for (ms, again) in times.get_mut(&what).unwrap().iter_mut().zip(again) {
                *ms = ms.min(again);
            }
        }
    }
    let mut rows: Vec<_> = times.into_iter().collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (what, mut ms) in rows {
        ms.sort_by(f64::total_cmp);
        println!("{what:28} {:4} frames  median {:6.2} ms  max {:6.2} ms", ms.len(), ms[ms.len() / 2], ms[ms.len() - 1]);
    }
}
