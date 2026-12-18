//! Caravan's `test_auto_session.cpp`, `test_auto_log.cpp`, `test_row_lock.cpp`, `test_tab_logic.cpp` and the
//! Profiles' tests.

use super::*;

/// Records every sent text with its id and the clock when sent; ids from 1, the clock from 1000.
struct Fake {
    now: u64,
    next_id: u16,
    sent: Vec<(u16, String, u64)>,
}

impl Default for Fake {
    fn default() -> Self {
        Self { now: 1000, next_id: 1, sent: Vec::new() }
    }
}

impl Io for Fake {
    fn send(&mut self, text: &str) -> Option<u16> {
        let id = self.next_id;
        self.sent.push((id, text.into(), self.now));
        self.next_id += 1;
        Some(id)
    }

    fn now(&self) -> u64 {
        self.now
    }
}

impl Fake {
    fn count(&self, text: &str) -> usize {
        self.sent.iter().filter(|sent| sent.1 == text).count()
    }

    fn last_id(&self, text: &str) -> u16 {
        self.sent.iter().rev().find(|sent| sent.1 == text).map_or(0, |sent| sent.0)
    }

    fn texts(&self) -> Vec<&str> {
        self.sent.iter().map(|sent| sent.1.as_str()).collect()
    }
}

/// No bridge: every send fails.
struct Down;

impl Io for Down {
    fn send(&mut self, _: &str) -> Option<u16> {
        None
    }

    fn now(&self) -> u64 {
        1
    }
}

fn reply(req_id: u16, lines: &[&str]) -> Reply {
    Reply { req_id, lines: lines.iter().map(|&line| line.into()).collect() }
}

const GET_LINES: &[&str] = &["[vgauto] running=0 mapok=1 fly=0 townbuff=0 idle=2"];

/// Ready, window open, first get answered.
fn load(f: &mut Fake, s: &mut Session) {
    s.on_bridge_state(true);
    s.tick(true, f);
    s.on_reply(&reply(f.last_id("get"), GET_LINES), f.now);
}

fn loaded() -> (Fake, Session) {
    let (mut f, mut s) = (Fake::default(), Session::default());
    load(&mut f, &mut s);
    (f, s)
}

#[test]
fn first_get_on_ready() {
    let (mut f, mut s) = (Fake::default(), Session::default());
    s.on_bridge_state(true);
    s.tick(true, &mut f);
    assert_eq!(f.texts(), ["get"]);
    assert!(!s.connected());
    s.on_reply(&reply(f.sent[0].0, GET_LINES), f.now);
    assert!(s.connected());
    assert_eq!(s.get("idle", 0, 0), 2);
}

#[test]
fn set_sends_set_then_get() {
    let (mut f, mut s) = loaded();
    f.sent.clear();
    s.set("fly", 1, 0, &mut f);
    assert_eq!(f.texts(), ["set fly 1", "get"]);
    assert_eq!(s.get("fly", 0, 0), 1);
    let g = s.last_get_id();
    assert_eq!(g, f.sent[1].0);
    assert!(s.get_waiting(g));
    s.on_reply(&reply(g, &["[vgauto] running=0 mapok=1 fly=1 townbuff=0 idle=2"]), f.now);
    assert!(!s.get_waiting(g));
}

#[test]
fn rejected_set_shows_banner_and_rereads() {
    let (mut f, mut s) = loaded();
    f.sent.clear();
    s.set("townbuff", 1, 0, &mut f);
    s.on_reply(&reply(f.sent[0].0, &["[vgauto] rejected townbuff"]), f.now);
    assert_eq!(s.banner(), "Town Buff is for VIP players");
    s.on_reply(&reply(f.sent[1].0, GET_LINES), f.now);
    assert_eq!(s.get("townbuff", 0, 0), 0);
    f.now += 2999;
    s.tick(true, &mut f);
    assert!(!s.banner().is_empty());
    f.now += 1;
    s.tick(true, &mut f);
    assert!(s.banner().is_empty());
}

#[test]
fn background_reject_raises_no_banner() {
    let (mut f, mut s) = loaded();
    s.want_list(3, 0, &mut f);
    s.on_reply(&reply(f.last_id("list 3"), &["[vgauto] rejected list busy"]), f.now);
    assert!(s.banner().is_empty());
}

#[test]
fn refresh_every_2s() {
    let (mut f, mut s) = loaded();
    let gets = f.count("get");
    f.now += 1999;
    s.tick(true, &mut f);
    assert_eq!(f.count("get"), gets);
    f.now += 1;
    s.tick(true, &mut f);
    assert_eq!(f.count("get"), gets + 1);
}

#[test]
fn closed_window_sends_nothing() {
    let (mut f, mut s) = loaded();
    f.sent.clear();
    for _ in 0..3750 {
        f.now += 16;
        s.tick(false, &mut f);
    }
    s.want_list(3, 0, &mut f);
    s.want_bag(0, &mut f);
    assert!(f.sent.is_empty());
}

#[test]
fn not_ready_sends_nothing() {
    let (mut f, mut s) = loaded();
    s.on_bridge_state(false);
    f.sent.clear();
    s.set("fly", 1, 0, &mut f);
    s.command("start", &mut f);
    s.want_list(3, 0, &mut f);
    assert!(!s.query("lv 5", &mut f));
    f.now += 5000;
    s.tick(true, &mut f);
    assert!(f.sent.is_empty());
    assert!(!s.connected());
}

#[test]
fn want_list_throttled() {
    let (mut f, mut s) = loaded();
    s.want_list(3, 0, &mut f);
    f.now += 1999;
    s.want_list(3, 0, &mut f);
    assert_eq!(f.count("list 3"), 1);
    s.set("fly", 1, 0, &mut f); // lists may have changed
    s.want_list(3, 0, &mut f);
    assert_eq!(f.count("list 3"), 2);
    s.want_list(17, 2, &mut f);
    s.want_list(17, 3, &mut f); // another filter is read at once
    assert!(f.count("list 17 2") == 1 && f.count("list 17 3") == 1);
    // The answer to the filter the picker left is dropped.
    s.on_reply(&reply(f.last_id("list 17 2"), &["[vgauto] list 17 501:Red Potion:0", "[vgauto] list 17 end 1"]), f.now);
    assert!(s.list(17).is_empty());
    s.on_reply(&reply(f.last_id("list 17 3"), &["[vgauto] list 17 909:Jellopy:0", "[vgauto] list 17 end 1"]), f.now);
    assert_eq!(s.list(17)[0].id, 909);
}

#[test]
fn new_session_forgets_everything() {
    let (mut f, mut s) = loaded();
    s.want_list(3, 0, &mut f);
    s.on_reply(&reply(f.last_id("list 3"), &["[vgauto] list 3 1002:Poring:1", "[vgauto] list 3 end 1"]), f.now);
    let epoch = s.epoch();
    s.on_bridge_state(false);
    s.on_bridge_state(true);
    assert_eq!(s.epoch(), epoch);
    s.on_reply(&reply(0, &["[vgauto] hello ok Other"]), f.now);
    assert_ne!(s.epoch(), epoch);
    assert!(!s.connected());
    assert!(s.list(3).is_empty());
    let gets = f.count("get");
    s.tick(true, &mut f);
    assert_eq!(f.count("get"), gets + 1);
}

#[test]
fn pushes_update_a_loaded_model_only() {
    let (f, mut s) = loaded();
    s.on_reply(&reply(0, &["[vgauto] running=1 mapok=0", "[vgauto] open"]), f.now);
    assert_eq!((s.get("running", 0, 0), s.get("mapok", 1, 0)), (1, 0));
    let mut fresh = Session::default();
    fresh.on_reply(&reply(0, &["[vgauto] running=1"]), f.now);
    assert!(!fresh.model.loaded());
}

#[test]
fn panel_opened_asks_to_close() {
    let (mut f, mut s) = loaded();
    assert!(!s.take_close_request());
    s.command("panel", &mut f);
    s.on_reply(&reply(f.last_id("panel"), &["[vgauto] panel 1"]), f.now);
    assert!(s.take_close_request());
    assert!(!s.take_close_request());
}

#[test]
fn rate_under_20_per_second() {
    let (mut f, mut s) = loaded();
    f.sent.clear();
    let start = f.now;
    for t in (0..10_000).step_by(16) {
        f.now = start + t;
        s.tick(true, &mut f);
        s.want_list(3, 0, &mut f);
        s.want_list(17, 0, &mut f);
        s.want_list(19, 0, &mut f);
        if t % 1000 < 16 {
            s.set("fly", (t / 1000 % 2) as i32, 0, &mut f);
        }
    }
    let worst = (0..f.sent.len()).map(|i| f.sent[i..].iter().take_while(|sent| sent.2 < f.sent[i].2 + 1000).count()).max().unwrap();
    assert!(worst <= 20, "{worst}");
}

#[test]
fn send_owned_has_no_get() {
    let (mut f, s) = loaded();
    f.sent.clear();
    let id = s.send_owned("profile list", &mut f);
    assert_eq!(f.texts(), ["profile list"]);
    assert_eq!(id, Some(f.sent[0].0));
}

#[test]
fn open_epoch_counts_reopen() {
    let (mut f, mut s) = loaded();
    s.tick(true, &mut f);
    let e = s.open_epoch();
    s.tick(true, &mut f);
    assert_eq!(s.open_epoch(), e);
    s.tick(false, &mut f);
    s.tick(true, &mut f);
    assert_eq!(s.open_epoch(), e + 1);
}

#[test]
fn toggle_list_flag() {
    let (mut f, mut s) = loaded();
    s.want_list(9, 0, &mut f);
    s.on_reply(&reply(f.last_id("list 9"), &["[vgauto] list 9 1002:Poring:0", "[vgauto] list 9 end 1"]), f.now);
    assert_eq!(s.list(9)[0].flag, 0);
    s.toggle_list_flag(9, 1002);
    assert_eq!(s.list(9)[0].flag, 1);
}

#[test]
fn set_before_first_get_sends_nothing() {
    let (mut f, mut s) = (Fake::default(), Session::default());
    s.on_bridge_state(true);
    s.tick(true, &mut f);
    f.sent.clear();
    s.set("fly", 1, 0, &mut f);
    s.command("start", &mut f);
    assert!(!s.query("lv 5", &mut f));
    assert!(f.sent.is_empty());
}

#[test]
fn bags_keep_their_rows_on_busy() {
    let (mut f, mut s) = loaded();
    s.want_bag(0, &mut f);
    s.on_reply(&reply(f.last_id("bag 0"), &["[vgauto] bag 0 501:Red Potion"]), f.now);
    assert_eq!(s.bag(0).len(), 1);
    f.now += REFRESH_MS;
    s.want_bag(0, &mut f);
    s.on_reply(&reply(f.last_id("bag 0"), &["[vgauto] busy"]), f.now);
    assert_eq!(s.bag(0).len(), 1);
}

// ---- The Log ----

fn log_state(f: &mut Fake, s: &mut Session, log: &mut AutoLog, running: i32, mapok: i32, target: i32) {
    s.on_reply(&reply(9999, &[&format!("[vgauto] running={running} mapok={mapok} target_mob={target}")]), f.now);
    log.observe(s);
}

fn log_rig() -> (Fake, Session, AutoLog) {
    let (mut f, mut s) = (Fake::default(), Session::default());
    s.on_bridge_state(true);
    s.tick(true, &mut f);
    (f, s, AutoLog::default())
}

#[test]
fn log_first_observe_adds_nothing() {
    let (mut f, mut s, mut log) = log_rig();
    log_state(&mut f, &mut s, &mut log, 1, 1, 0);
    assert!(log.entries().is_empty());
}

#[test]
fn log_start_stop_lines() {
    let (mut f, mut s, mut log) = log_rig();
    for running in [0, 1, 0] {
        log_state(&mut f, &mut s, &mut log, running, 1, 0);
    }
    let texts: Vec<_> = log.entries().iter().map(|entry| entry.text.as_str()).collect();
    assert_eq!(texts, ["Auto stopped", "Auto started"]);
    assert_eq!(log.entries()[0].when.len(), 8);
}

#[test]
fn log_new_target_while_running() {
    let (mut f, mut s, mut log) = log_rig();
    log_state(&mut f, &mut s, &mut log, 1, 1, 0);
    log_state(&mut f, &mut s, &mut log, 1, 1, 1002);
    assert!(log.entries().len() == 1 && log.entries()[0].mob == 1002 && log.entries()[0].text.is_empty());
    log_state(&mut f, &mut s, &mut log, 0, 1, 1113);
    assert!(log.entries().len() == 2 && log.entries()[0].text == "Auto stopped");
}

#[test]
fn log_map_not_allowed() {
    let (mut f, mut s, mut log) = log_rig();
    log_state(&mut f, &mut s, &mut log, 0, 1, 0);
    log_state(&mut f, &mut s, &mut log, 0, 0, 0);
    assert_eq!(log.entries()[0].text, "Auto cannot run on this map");
    log_state(&mut f, &mut s, &mut log, 0, 1, 0);
    assert!(log.entries().len() == 2 && log.entries()[0].text == "Auto can run on this map");
}

#[test]
fn log_caps_at_100_and_resets() {
    let (mut f, mut s, mut log) = log_rig();
    log_state(&mut f, &mut s, &mut log, 0, 1, 0);
    for i in 0..130 {
        log_state(&mut f, &mut s, &mut log, (i + 1) % 2, 1, 0);
    }
    assert_eq!(log.entries().len(), 100);
    log.reset();
    assert!(log.entries().is_empty());
    log_state(&mut f, &mut s, &mut log, 1, 1, 0);
    assert!(log.entries().is_empty());
    // A new session empties it too.
    log_state(&mut f, &mut s, &mut log, 0, 1, 0);
    s.on_reply(&reply(0, &["[vgauto] hello ok Other"]), f.now);
    log.observe(&s);
    assert!(log.entries().is_empty());
}

#[test]
fn log_add_and_not_connected() {
    let mut log = AutoLog::default();
    log.add("Hello");
    assert_eq!(log.entries()[0].text, "Hello");
    log.observe(&Session::default());
    assert_eq!(log.entries().len(), 1);
}

// ---- Row locks ----

#[test]
fn lock_holds_until_get_answered() {
    let mut locks = RowLocks::default();
    locks.lock(5, 7, 1000);
    let waiting = |id| id == 7;
    assert!(locks.locked(5, waiting, 1500));
    assert!(!locks.locked(6, waiting, 1500));
    assert!(!locks.locked(5, |_| false, 1600));
    locks.release(|_| false, 1600);
    assert!(!locks.locked(5, waiting, 1700)); // erased once released
}

#[test]
fn lock_expires_after_3s_and_needs_a_get() {
    let mut locks = RowLocks::default();
    locks.lock(5, 7, 1000);
    assert!(locks.locked(5, |_| true, 3999));
    assert!(!locks.locked(5, |_| true, 4000));
    locks.lock(6, 0, 1000);
    assert!(!locks.locked(6, |_| true, 1001));
    locks.clear();
    assert!(!locks.locked(5, |_| true, 1001));
}

// ---- Tab logic ----

#[test]
fn sell_now_shows_sold_text() {
    let mut m = Model { sold_seq: 3, ..Model::default() };
    let mut s = SellNow::default();
    s.start(m.sold_seq, 1000);
    assert!(s.waiting());
    s.tick(&m, 1200);
    assert!(s.waiting() && s.text(1200).is_empty());
    m.sold_seq = 4;
    m.sold_stacks = 2;
    m.sold_zeny = 1500;
    s.tick(&m, 1300);
    assert!(!s.waiting());
    assert_eq!(s.text(1300), model::sold_text(2, 1500));
    assert!(!s.text(11_299).is_empty());
    assert!(s.text(11_300).is_empty());
}

#[test]
fn sell_now_times_out_silently() {
    let m = Model::default();
    let mut s = SellNow::default();
    s.start(m.sold_seq, 1000);
    s.tick(&m, 6000);
    assert!(s.waiting());
    s.tick(&m, 6001);
    assert!(!s.waiting() && s.text(6001).is_empty());
}

#[test]
fn learned_asks_are_paced() {
    let m = Model::default();
    let mut asks = LearnedAsks::default();
    let (mut first_second, mut total) = (0, 0);
    for t in (0..3000).step_by(16) {
        for id in 1..=16 {
            if asks.want(&m, id, 1000 + t) {
                total += 1;
                if t < 1000 {
                    first_second += 1;
                }
            }
        }
    }
    assert!((4..=8).contains(&first_second));
    assert!(total <= 4 + 3 * 4 + 1);
}

#[test]
fn learned_not_asked_again_within_3s() {
    let m = Model::default();
    let mut asks = LearnedAsks::default();
    assert!(asks.want(&m, 7, 1000));
    assert!(!asks.want(&m, 7, 3999));
    assert!(asks.want(&m, 7, 4000));
    asks.reset();
    assert!(asks.want(&m, 7, 4001));
}

fn pick_rows() -> Vec<Row> {
    vec![Row::new(909, "Jellopy", 0), Row::new(0, "Nothing", 0), Row::new(512, "Apple", 1), Row::new(7038, "Yellow Gemstone", 0)]
}

#[test]
fn picks_add_rows() {
    let full = add_pick_rows(&pick_rows(), "", 100, 100);
    assert!(full.len() == 3 && full.iter().all(|row| !row.enabled));
    let out = add_pick_rows(&pick_rows(), "", 3, 100);
    assert!(out[0].id == 909 && out[0].enabled && !out[0].listed);
    assert!(out[1].id == 512 && out[1].listed && !out[1].enabled);
    let found = add_pick_rows(&pick_rows(), "jell", 3, 100);
    assert!(found.len() == 1 && found[0].id == 909);
}

#[test]
fn segment_value_falls_back_to_first() {
    assert_eq!(segment_value(&[0, 1, 2], 3), 0);
    assert_eq!(segment_value(&[0, 2], 1), 0);
    assert_eq!(segment_value(&[0, 1, 2], 2), 2);
    assert_eq!(segment_value(&[], 4), 4);
}

// ---- Profiles ----

fn five(used_third: bool) -> Vec<String> {
    let mut lines: Vec<String> = (1..=5)
        .map(|i| {
            if i == 3 && used_third {
                format!("[vgauto] profile slot={i} used=1 saved=5 name=Farm")
            } else {
                format!("[vgauto] profile slot={i} used=0 saved=0 name=")
            }
        })
        .collect();
    lines.push("[vgauto] end".into());
    lines
}

fn profiles_rig() -> (Fake, Session, Profiles, AutoLog) {
    let (mut f, s) = loaded();
    let mut p = Profiles::default();
    p.tick(&s, &mut f);
    (f, s, p, AutoLog::default())
}

fn answer(f: &mut Fake, s: &mut Session, p: &mut Profiles, log: &mut AutoLog, text: &str, lines: Vec<String>) {
    let r = Reply { req_id: f.last_id(text), lines };
    assert!(p.owns(r.req_id), "{text}");
    p.on_reply(&r, s, log, f);
}

#[test]
fn profiles_read_the_list_once_open() {
    let (mut f, mut s, mut p, mut log) = profiles_rig();
    assert_eq!(f.count("profile list"), 1);
    p.tick(&s, &mut f);
    assert_eq!(f.count("profile list"), 1);
    answer(&mut f, &mut s, &mut p, &mut log, "profile list", five(true));
    assert!(p.loaded() && p.slot(3).used && p.slot(3).name == "Farm" && !p.slot(1).used);
    // A reopen reads it again.
    s.tick(false, &mut f);
    s.tick(true, &mut f);
    p.tick(&s, &mut f);
    assert_eq!(f.count("profile list"), 2);
}

#[test]
fn profiles_load_logs_and_rereads() {
    let (mut f, mut s, mut p, mut log) = profiles_rig();
    answer(&mut f, &mut s, &mut p, &mut log, "profile list", five(true));
    p.click_load(1, &s, &mut f); // empty: nothing
    assert_eq!(f.count("profile load 1"), 0);
    p.click_load(3, &s, &mut f);
    assert!(p.busy(3));
    let gets = f.count("get");
    answer(&mut f, &mut s, &mut p, &mut log, "profile load 3", vec!["[vgauto] profile ok load slot=3".into()]);
    assert!(!p.busy(3));
    assert_eq!(p.message(3, f.now).unwrap().text, "Loaded");
    assert!(p.message(3, f.now + PROFILE_MSG_MS).is_none());
    assert_eq!(log.entries()[0].text, "Profile 3 loaded: Farm");
    assert_eq!(f.count("get"), gets + 1);
}

#[test]
fn profiles_save_asks_before_overwriting_and_checks_the_name() {
    let (mut f, mut s, mut p, mut log) = profiles_rig();
    answer(&mut f, &mut s, &mut p, &mut log, "profile list", five(true));
    p.click_save(3, &s);
    assert_eq!(p.edit, Edit::ConfirmOverwrite);
    p.confirm_yes(&s, &mut f);
    assert_eq!(p.edit, Edit::Save);
    p.set_name("bad|name");
    p.submit_name(&s, &mut f);
    assert_eq!(p.edit, Edit::Save);
    p.set_name("Farm 2");
    p.submit_name(&s, &mut f);
    assert_eq!(p.edit, Edit::None);
    assert_eq!(f.count("profile save 3 Farm 2"), 1);
    answer(&mut f, &mut s, &mut p, &mut log, "profile save 3 Farm 2", vec!["[vgauto] profile refused hunt".into()]);
    assert_eq!(p.message(3, f.now).unwrap().text, "Stop the MVP Hunt first.");
    p.click_delete(3, &s);
    p.confirm_no();
    assert_eq!(p.edit, Edit::None);
    p.click_rename(3, &s);
    assert!(p.edit == Edit::Rename && p.name == "Farm");
    p.set_name(&"x".repeat(40));
    assert_eq!(p.name.len(), PROFILE_NAME_MAX);
}

#[test]
fn profiles_unsupported_and_busy() {
    let (mut f, mut s, mut p, mut log) = profiles_rig();
    answer(&mut f, &mut s, &mut p, &mut log, "profile list", vec!["[vgauto] busy".into()]);
    assert_eq!(p.hint(), "Your profiles could not be read right now - trying again.");
    p.tick(&s, &mut f);
    assert_eq!(f.count("profile list"), 1);
    f.now += PROFILE_LIST_RETRY_MS;
    p.tick(&s, &mut f);
    assert_eq!(f.count("profile list"), 2);
    answer(&mut f, &mut s, &mut p, &mut log, "profile list", vec!["[vgauto] unknown profile".into()]);
    assert!(p.unsupported());
    assert_eq!(p.hint(), "Profiles need the next server update.");
    f.now += 60_000;
    p.tick(&s, &mut f);
    assert_eq!(f.count("profile list"), 2);
    // A new character starts over.
    s.on_reply(&reply(0, &["[vgauto] hello ok Other"]), f.now);
    p.tick(&s, &mut f);
    assert!(!p.unsupported());
}

#[test]
fn profiles_without_a_bridge_say_so() {
    let (mut f, mut s, mut p, mut log) = profiles_rig();
    answer(&mut f, &mut s, &mut p, &mut log, "profile list", five(true));
    s.on_bridge_state(false);
    p.click_load(3, &s, &mut Down);
    assert!(f.count("profile load 3") == 0 && p.message(3, f.now).is_none());
}
