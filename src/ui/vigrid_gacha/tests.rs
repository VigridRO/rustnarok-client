//! The state machine fed the server's real reply text (Caravan's `tests/test_gacha_state.cpp`), and the replay mode.

use super::fixtures::*;
use super::model::{self, mvp, zeny};
use super::replay::Replay;
use super::state::*;

/// Frames of 1/60 s after `from` up to `to`; every request taken on the way, with the time it came.
fn run(s: &mut State, from: f64, to: f64) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    let mut f = 1;
    while from + f64::from(f) / 60.0 <= to + 1e-9 {
        let now = from + f64::from(f) / 60.0;
        s.tick(now);
        out.extend(s.take_requests().into_iter().map(|line| (now, line)));
        f += 1;
    }
    out
}

fn opened_zeny() -> State {
    let mut s = State::default();
    s.open(zeny(), 0.0);
    assert_eq!(s.take_requests(), ["gacha info"]);
    s.on_reply(Req::Info, &lines(INFO), 0.1);
    assert!(s.take_requests().is_empty());
    s
}

/// Opened, then Summon 1x at 1 answered at 1.2 with PULL1_COMMON.
fn spinning() -> State {
    let mut s = opened_zeny();
    s.summon(1, 1.0);
    assert_eq!(s.take_requests(), ["gacha pull 1"]);
    s.on_reply(Req::Pull, &lines(PULL1_COMMON), 1.2);
    s
}

fn info_pending(n: i32) -> Vec<String> {
    vec![format!("[vgauto] gacha notes=11 pity=38 pity_at=100 enabled=1 pending={n} price=1")]
}

#[test]
fn request_kinds() {
    assert_eq!(request_kind("gacha info"), Req::Info);
    assert_eq!(request_kind("gacha mvp info"), Req::Info);
    assert_eq!(request_kind("gacha pull 1"), Req::Pull);
    assert_eq!(request_kind("gacha mvp pull 10"), Req::Pull);
    assert_eq!(request_kind("gacha claim"), Req::Claim);
    assert_eq!(request_kind("gacha mvp claim"), Req::Claim);
}

#[test]
fn info_parsed() {
    assert!(!State::default().visible());
    let mut s = opened_zeny();
    assert!(s.visible() && std::ptr::eq(s.machine(), zeny()));
    assert_eq!((s.notes(), s.pity(), s.pity_at(), s.price(), s.enabled(), s.pending()), (12, 37, 100, 1, 1, 0));
    assert_eq!(s.phase(), Phase::Idle);
    assert!(s.message().is_empty());
    let t = s.tiers();
    assert_eq!(t.len(), 6);
    assert!(t[0].name == "Common" && t[0].pct == "82%" && t[0].count == 11);
    assert!(t[3].name == "Very rare" && t[3].pct == "2.5%" && t[3].count == 6);
    assert!(t[5].name == "Costume" && t[5].pct == "1%" && t[5].count == 43);
    assert_eq!(s.prizes(0).len(), 4);
    assert_eq!(s.prizes(0)[0], Prize { tier: 0, id: 607, amount: 3, qp: 0, name: "Yggdrasil Berry".into() });
    assert_eq!(s.prizes(4).len(), 2);
    assert!(s.prizes(4)[1].id == 0 && s.prizes(4)[1].amount == 100 && s.prizes(4)[1].name == "100 Quest Points");
    assert_eq!(s.prizes(5).len(), 3);
    assert!(s.prizes(9).is_empty());
    // An older server sent only the costume tier's count: a mystery tier, no rows.
    let old: Vec<String> = lines(INFO).into_iter().filter(|line| !line.starts_with("[vgauto] gacha prize 5:")).collect();
    s.open(zeny(), 1.0);
    assert_eq!(s.take_requests(), ["gacha info"]);
    s.on_reply(Req::Info, &old, 1.1);
    assert!(s.tiers().len() == 6 && s.tiers()[5].count == 43);
    assert!(s.prizes(5).is_empty());
    assert_eq!(s.prizes(0).len(), 4, "read afresh, not appended");
}

#[test]
fn info_busy_and_off() {
    let mut s = opened_zeny();
    s.open(zeny(), 1.0);
    assert_eq!(s.take_requests(), ["gacha info"]);
    s.on_reply(Req::Info, &lines("[vgauto] busy"), 1.1);
    assert!(s.message() == model::error_text(zeny(), 6) && s.message_bad());
    assert_eq!(s.tiers().len(), 6, "a busy reply carries no tiers: keep what was read");
    assert_eq!(s.notes(), 12);
    s.open(zeny(), 2.0);
    assert_eq!(s.take_requests(), ["gacha info"]);
    assert!(s.message().is_empty());
    s.on_reply(Req::Info, &lines("[vgauto] gacha notes=3 pity=1 pity_at=0 enabled=0 pending=0 price=1"), 2.1);
    assert_eq!(s.enabled(), 0);
    assert!(s.message() == model::error_text(zeny(), 1) && s.message_bad());
    assert!(s.tiers().is_empty());
    assert!(!s.can_summon(1));
}

#[test]
fn pull_spins_then_claims() {
    let mut s = opened_zeny();
    assert!(s.can_summon(1) && s.can_summon(10));
    s.summon(1, 1.0);
    assert_eq!(s.phase(), Phase::Pulling);
    assert!(s.phase_t0() == 1.0 && s.spin_t0() == 1.0 && s.pull_n() == 1);
    assert!(s.pull_in_flight() && !s.can_summon(1));
    assert_eq!(s.take_requests(), ["gacha pull 1"]);

    s.on_reply(Req::Pull, &lines(PULL1_COMMON), 1.2);
    assert_eq!(s.phase(), Phase::Spinning);
    assert_eq!([0, 1, 2].map(|r| s.reel_final(r)), [SYM_CHERRY_BLUE, SYM_7_PURPLE, SYM_STAR_RED]);
    assert!(s.fx_level() == 0 && s.fx_rgb() == model::fx_colour(0));
    assert_eq!(s.stop_base(), f64::from(SPIN_S), "a quick reply: the normal spin");
    assert_eq!((s.notes(), s.pity()), (11, 38));
    assert_eq!(s.rolled(), [Prize { tier: 0, id: 607, amount: 3, qp: 0, name: "Yggdrasil Berry".into() }]);
    assert!(s.take_requests().is_empty());
    assert!(!s.show_results(1.3));

    // Reveal once the third reel stopped 0.35 s ago, the claim POP_S + REVEAL_STEP_S a card + 0.5 s later.
    let reveal_at = 1.0 + s.stop_base() + 2.0 * f64::from(REEL_GAP_S) + 0.35;
    let claim_at = reveal_at + f64::from(POP_S) + f64::from(REVEAL_STEP_S) + 0.5;
    assert!(run(&mut s, 1.2, reveal_at + 0.02).is_empty());
    assert_eq!(s.phase(), Phase::Reveal);
    assert!((s.phase_t0() - reveal_at).abs() < 0.02);
    assert!(!s.show_results(s.phase_t0() + 0.5));
    assert!(s.show_results(s.phase_t0() + f64::from(POP_S) + 0.01));

    let t = run(&mut s, reveal_at + 0.02, claim_at + 0.05);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].1, "gacha claim");
    assert!(t[0].0 > claim_at - 0.02 && t[0].0 < claim_at + 0.04);
    assert_eq!(s.phase(), Phase::Claiming);
    assert!(s.show_results(claim_at + 0.1));

    s.on_reply(Req::Claim, &lines(CLAIM_OK), claim_at + 0.2);
    assert_eq!(s.phase(), Phase::Done);
    assert!(s.message().is_empty());
    assert!(s.granted().len() == 1 && s.rolled().len() == 1);
    assert_eq!(s.take_requests(), ["gacha info"], "notes and pity after the pull");
    assert!(!s.pull_in_flight());
    assert!(s.show_results(claim_at + 0.3));

    s.ok();
    assert!(s.phase() == Phase::Idle && s.rolled().is_empty());
    assert!(!s.show_results(claim_at + 0.4));
}

#[test]
fn a_slow_reply_spins_longer() {
    let mut s = opened_zeny();
    s.summon(1, 1.0);
    s.take_requests();
    s.on_reply(Req::Pull, &lines(PULL1_COMMON), 2.5);
    assert_eq!(s.phase(), Phase::Spinning);
    assert!((s.stop_base() - 1.9).abs() < 1e-9, "1.5 s waited + 0.4");
}

#[test]
fn a_costume_stops_on_red_sevens() {
    let mut s = opened_zeny();
    s.summon(10, 1.0);
    assert_eq!(s.pull_n(), 10);
    assert_eq!(s.take_requests(), ["gacha pull 10"]);
    s.on_reply(Req::Pull, &lines(PULL10_COSTUME), 1.3);
    assert_eq!(s.phase(), Phase::Spinning);
    assert_eq!(s.rolled().len(), 10);
    assert_eq!([0, 1, 2].map(|r| s.reel_final(r)), [SYM_7_RED; 3]);
    assert!(s.fx_level() == 4 && s.fx_rgb() == model::fx_colour(4));
    assert_eq!((s.notes(), s.pity()), (2, 0));
    assert_eq!(s.rolled()[4], Prize { tier: 4, id: 0, amount: 50, qp: 50, name: "50 Quest Points".into() });
    // Ten cards: the claim waits for every one to be revealed.
    let reveal_at = 1.0 + s.stop_base() + 2.0 * f64::from(REEL_GAP_S) + 0.35;
    let claim_at = reveal_at + f64::from(POP_S) + f64::from(REVEAL_STEP_S) * 10.0 + 0.5;
    let t = run(&mut s, 1.3, claim_at + 0.05);
    assert_eq!(t.len(), 1);
    assert!(t[0].1 == "gacha claim" && t[0].0 > claim_at - 0.02);
}

#[test]
fn a_pull_error_shows_its_text_and_nothing_spins() {
    let mut s = opened_zeny();
    s.summon(10, 1.0);
    s.take_requests();
    s.on_reply(Req::Pull, &lines(PULL_ERR3), 1.2);
    assert_eq!(s.phase(), Phase::Idle);
    assert_eq!(s.message(), "You don't have enough Zeny Notes.");
    assert!(s.message_bad() && s.rolled().is_empty());
    assert_eq!(s.notes(), 0);
    assert!(s.take_requests().is_empty());
    assert!(run(&mut s, 1.2, 20.0).is_empty(), "nothing spins, nothing times out");
    assert_eq!(s.phase(), Phase::Idle);
    // A reply that says nothing (no pulled line): the generic text, code 99.
    s.summon(1, 21.0);
    s.take_requests();
    s.on_reply(Req::Pull, &lines("[vgauto] usage gacha [mvp] <info|pull 1|pull 10|claim>"), 21.1);
    assert_eq!(s.phase(), Phase::Idle);
    assert!(s.message() == model::error_text(zeny(), 99) && s.message_bad());
    // Busy.
    s.summon(1, 22.0);
    s.take_requests();
    s.on_reply(Req::Pull, &lines("[vgauto] busy\n[vgauto] gacha pulled err=6 pity=37 notes=12"), 22.1);
    assert!(s.message() == model::error_text(zeny(), 6) && s.phase() == Phase::Idle);
}

#[test]
fn closing_mid_spin_claims() {
    let mut s = spinning();
    assert_eq!(s.phase(), Phase::Spinning);
    s.close(1.5);
    assert!(!s.visible());
    assert_eq!(s.phase(), Phase::Claiming);
    assert_eq!(s.take_requests(), ["gacha claim"]);
    assert!(run(&mut s, 1.5, 5.0).is_empty(), "sent once");
    // The next open while the claim is out: info only; its pending=1 doesn't claim twice.
    s.open(zeny(), 5.0);
    assert_eq!(s.take_requests(), ["gacha info"]);
    s.on_reply(Req::Info, &info_pending(1), 5.1);
    assert!(s.take_requests().is_empty());
    assert_eq!(s.phase(), Phase::Claiming);

    // Closed in the Reveal: claimed too.
    let mut r = spinning();
    run(&mut r, 1.2, 4.0);
    assert_eq!(r.phase(), Phase::Reveal);
    r.take_requests();
    r.close(4.0);
    assert_eq!(r.take_requests(), ["gacha claim"]);

    // Closed while the pull was on its way: claimed as soon as it lands, no reels.
    let mut p = opened_zeny();
    p.summon(1, 1.0);
    p.take_requests();
    p.close(1.1);
    assert!(p.take_requests().is_empty());
    p.on_reply(Req::Pull, &lines(PULL1_COMMON), 1.3);
    assert_eq!(p.phase(), Phase::Claiming);
    assert_eq!(p.take_requests(), ["gacha claim"]);
}

#[test]
fn a_click_on_the_reels_claims() {
    let mut s = spinning();
    s.skip(1.5);
    assert_eq!(s.phase(), Phase::Claiming);
    assert_eq!(s.take_requests(), ["gacha claim"]);
    s.skip(1.6);
    assert!(s.take_requests().is_empty(), "only while the reels roll or the cards reveal");
}

#[test]
fn a_lost_reply_times_out() {
    let mut s = opened_zeny();
    s.summon(1, 1.0);
    s.take_requests();
    let t = run(&mut s, 1.0, 11.02);
    assert_eq!(s.phase(), Phase::Idle);
    assert!(s.message() == "The machine didn't answer - checking again..." && s.message_bad());
    assert_eq!(t.len(), 1);
    assert!(t[0].1 == "gacha info" && t[0].0 > 11.0);
    // The lost reply turns up after all: ignored (the info reply claims what was charged).
    s.on_reply(Req::Pull, &lines(PULL1_COMMON), 11.5);
    assert!(s.phase() == Phase::Idle && s.rolled().is_empty());
    s.on_reply(Req::Info, &info_pending(1), 11.6);
    assert_eq!(s.phase(), Phase::Claiming);
    assert!(s.message() == model::error_text(zeny(), 8) && !s.message_bad());
    assert_eq!(s.take_requests(), ["gacha claim"]);
    // A claim that never answers times out the same way.
    let t = run(&mut s, 11.6, 21.62);
    assert_eq!(s.phase(), Phase::Idle);
    assert!(t.len() == 1 && t[0].1 == "gacha info");
    s.on_reply(Req::Claim, &lines(CLAIM_OK), 22.0);
    assert_eq!(s.phase(), Phase::Idle, "late: ignored");
    // Opening after a lost reply starts over at once.
    let mut o = opened_zeny();
    o.summon(1, 1.0);
    o.take_requests();
    o.open(zeny(), 12.0);
    assert_eq!(o.phase(), Phase::Idle);
    assert_eq!(o.take_requests(), ["gacha info"]);
}

#[test]
fn a_refused_send_spins_nothing() {
    let mut s = opened_zeny();
    s.summon(1, 1.0);
    assert_eq!(s.take_requests(), ["gacha pull 1"]);
    s.send_failed(Req::Pull);
    assert_eq!(s.phase(), Phase::Idle);
    assert!(s.message() == "Not connected - try again in a moment." && s.message_bad());
    assert_eq!(s.spin_t0(), -100.0);
    assert!(!s.pull_in_flight());
    assert!(run(&mut s, 1.0, 12.0).is_empty());
}

#[test]
fn the_other_machine_waits_for_the_claim() {
    let mut s = spinning();
    s.open(mvp(), 1.5);
    assert!(std::ptr::eq(s.machine(), zeny()));
    assert!(s.take_requests().is_empty());
    assert_eq!(s.phase(), Phase::Spinning);
    let t = run(&mut s, 1.5, 6.0);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].1, "gacha claim", "the machine that rolled it");
    assert!(std::ptr::eq(s.machine(), zeny()));
    s.on_reply(Req::Claim, &lines(CLAIM_OK), 6.1);
    assert_eq!(s.phase(), Phase::Done);
    assert_eq!(s.take_requests(), ["gacha info"]);
    assert!(run(&mut s, 6.1, 7.0).is_empty(), "the popup waits for its OK");
    assert!(std::ptr::eq(s.machine(), zeny()));
    s.ok();
    let t = run(&mut s, 7.0, 7.1);
    assert!(std::ptr::eq(s.machine(), mvp()));
    assert!(t.len() == 1 && t[0].1 == "gacha mvp info");
    assert!(s.tiers().is_empty() && s.notes() == 0 && s.price() == 1 && s.phase() == Phase::Idle);
    assert_eq!(s.rewards_tab(), 0);
    // With nothing in flight the other machine switches at once.
    let mut q = opened_zeny();
    q.set_rewards_tab(3);
    q.open(mvp(), 1.0);
    assert!(std::ptr::eq(q.machine(), mvp()));
    assert_eq!(q.take_requests(), ["gacha mvp info"]);
    assert!(q.tiers().is_empty() && q.rewards_tab() == 0);
}

/// A claim that fails with err 4 (bag full) while the rows stay pending: every info reply that still shows them claims
/// again (the DLL's known loop, kept as it is).
#[test]
fn a_bag_full_claim_loops() {
    let mut s = State::default();
    s.open(zeny(), 0.0);
    s.take_requests();
    let pending2 = lines("[vgauto] gacha notes=12 pity=37 pity_at=100 enabled=1 pending=2 price=1");
    s.on_reply(Req::Info, &pending2, 0.1);
    assert_eq!(s.phase(), Phase::Claiming);
    assert_eq!(s.take_requests(), ["gacha claim"]);
    for round in 0..3 {
        let t = 0.2 + f64::from(round) * 0.4;
        s.on_reply(Req::Claim, &lines(CLAIM_ERR4), t);
        assert_eq!(s.phase(), Phase::Done);
        assert!(s.message() == model::claim_error_text(4) && s.message_bad());
        assert!(s.granted().is_empty());
        assert_eq!(s.take_requests(), ["gacha info"]);
        s.on_reply(Req::Info, &pending2, t + 0.2);
        assert_eq!(s.phase(), Phase::Claiming);
        assert!(s.message() == model::error_text(zeny(), 8) && !s.message_bad());
        assert_eq!(s.take_requests(), ["gacha claim"]);
    }
    s.on_reply(Req::Claim, &lines(CLAIM_OK), 2.0);
    assert!(s.phase() == Phase::Done && s.message().is_empty());
    assert_eq!(s.take_requests(), ["gacha info"]);
    s.on_reply(Req::Info, &lines(INFO), 2.2);
    assert_eq!(s.phase(), Phase::Done);
    assert!(s.take_requests().is_empty());
}

#[test]
fn pending_prizes_block_a_pull() {
    let mut s = opened_zeny();
    s.summon(1, 1.0);
    s.take_requests();
    s.on_reply(Req::Pull, &lines(PULL_ERR8), 1.2);
    assert_eq!(s.message(), model::error_text(zeny(), 8));
    assert!(!s.message_bad() && s.rolled().is_empty());
    assert_eq!(s.phase(), Phase::Claiming);
    assert_eq!(s.take_requests(), ["gacha claim"]);
    // The leftovers are what the popup shows.
    s.on_reply(Req::Claim, &lines(CLAIM_OK), 1.4);
    assert_eq!(s.phase(), Phase::Done);
    assert!(s.rolled().len() == 1 && s.granted().len() == 1 && s.message().is_empty());
    assert_eq!(s.take_requests(), ["gacha info"]);
    // The info reply on opening claims pending prizes too.
    let mut o = State::default();
    o.open(zeny(), 0.0);
    o.take_requests();
    o.on_reply(Req::Info, &lines("[vgauto] gacha notes=12 pity=37 pity_at=100 enabled=1 pending=2 price=1"), 0.1);
    assert_eq!(o.pending(), 2);
    assert_eq!(o.phase(), Phase::Claiming);
    assert_eq!(o.take_requests(), ["gacha claim"]);
    // A claim that fails keeps the popup up with the reason.
    o.on_reply(Req::Claim, &lines("[vgauto] gacha claimed err=4"), 0.3);
    assert_eq!(o.phase(), Phase::Done);
    assert!(o.message() == model::claim_error_text(4) && o.message_bad());
    assert_eq!(o.take_requests(), ["gacha info"]);
}

#[test]
fn reset_forgets_everything() {
    let mut s = spinning();
    s.open(mvp(), 1.3);
    s.set_rewards_open(true);
    s.reset();
    assert!(!s.visible() && !s.rewards_open());
    assert_eq!(s.phase(), Phase::Idle);
    assert!(std::ptr::eq(s.machine(), zeny()));
    assert!(s.tiers().is_empty() && s.rolled().is_empty() && s.notes() == 0 && s.price() == 1);
    assert!(s.take_requests().is_empty());
    assert!(run(&mut s, 1.3, 3.0).is_empty(), "no deferred switch left");
    assert!(std::ptr::eq(s.machine(), zeny()));
    // Replies to requests from before the reset aren't this session's.
    s.on_reply(Req::Claim, &lines(CLAIM_OK), 3.1);
    s.on_reply(Req::Pull, &lines(PULL1_COMMON), 3.1);
    s.on_reply(Req::Info, &lines(INFO), 3.1);
    assert!(s.phase() == Phase::Idle && s.tiers().is_empty());
}

#[test]
fn fixtures_give_every_effect_level() {
    let cases = [
        (PULL1_COMMON, 1, 0, [SYM_CHERRY_BLUE, SYM_7_PURPLE, SYM_STAR_RED]),
        (PULL1_UNCOMMON, 1, 1, [SYM_CHERRY_RED, SYM_STAR_PURPLE, SYM_CHERRY_RED]),
        (PULL1_RARE, 1, 2, [SYM_STAR_BLUE; 3]),
        (PULL1_VERYRARE, 1, 3, [SYM_7_PURPLE; 3]),
        (PULL10_COSTUME, 10, 4, [SYM_7_RED; 3]),
    ];
    for (reply, n, level, reels) in cases {
        let mut s = opened_zeny();
        s.summon(n, 1.0);
        assert_eq!(s.take_requests(), [format!("gacha pull {n}")]);
        s.on_reply(Req::Pull, &lines(reply), 1.2);
        assert_eq!(s.phase(), Phase::Spinning);
        assert_eq!(s.rolled().len() as i32, n);
        assert_eq!((s.fx_level(), s.fx_rgb()), (level, model::fx_colour(level)));
        assert_eq!([0, 1, 2].map(|r| s.reel_final(r)), reels);
    }
    let _ = SYM_CHERRY_PURPLE;
}

/// A fixture folder like Caravan's `fixtures/gacha`, in a temporary directory.
fn fixture_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rustnarok-gacha-replay-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files = [
        ("replay.txt", "# <key> <file>\ninfo\tinfo.txt\npull1\tpull1_common.txt\npull10\tpull10_costume.txt\nclaim\tclaim_ok.txt\n"),
        ("info.txt", INFO),
        ("pull1_common.txt", PULL1_COMMON),
        ("pull10_costume.txt", PULL10_COSTUME),
        ("pull_err3.txt", PULL_ERR3),
        ("claim_ok.txt", CLAIM_OK),
    ];
    for (file, text) in files {
        std::fs::write(dir.join(file), text.replace('\n', "\r\n")).unwrap();
    }
    dir
}

/// Sends the state's requests to the replay and hands every answer back, as the window does a tick later.
fn answer(s: &mut State, r: &mut Replay, now: f64) {
    for line in s.take_requests() {
        if r.send(&line).is_none() {
            s.send_failed(request_kind(&line));
        }
    }
    for a in r.take_answers() {
        s.on_reply(a.kind, &a.lines, now);
    }
}

#[test]
fn the_replay_answers_a_pull() {
    assert_eq!(Replay::key("gacha info"), "info");
    assert_eq!(Replay::key("gacha mvp info"), "info");
    assert_eq!(Replay::key("gacha pull 1"), "pull1");
    assert_eq!(Replay::key("gacha mvp pull 10"), "pull10");
    assert_eq!(Replay::key("gacha claim"), "claim");
    assert_eq!(Replay::key("gacha spin"), "");
    let dir = fixture_dir("pull");
    let mut r = Replay::new(&dir, &[]);
    assert_eq!(r.file_for("gacha info"), Some("info.txt"));
    assert_eq!(r.file_for("gacha pull 1"), Some("pull1_common.txt"));
    assert_eq!(r.file_for("gacha pull 10"), Some("pull10_costume.txt"));
    assert_eq!(r.file_for("gacha claim"), Some("claim_ok.txt"));
    assert_eq!(r.file_for("gacha mvp info"), Some("info.txt"), "both machines from the same files");

    let mut s = State::default();
    s.open(zeny(), 0.0);
    answer(&mut s, &mut r, 0.1);
    assert!(s.notes() == 12 && s.pity() == 37 && s.tiers().len() == 6 && s.can_summon(1));
    s.summon(1, 1.0);
    answer(&mut s, &mut r, 1.02);
    assert_eq!(s.phase(), Phase::Spinning);
    assert!(s.rolled().len() == 1 && s.notes() == 11 && s.pity() == 38);
    let taken = run(&mut s, 1.02, 5.5);
    assert!(taken.len() == 1 && taken[0].1 == "gacha claim");
    for (_, line) in &taken {
        assert!(r.send(line).is_some());
    }
    answer(&mut s, &mut r, 5.5);
    assert!(s.phase() == Phase::Done && s.granted().len() == 1 && s.notes() == 11);
    answer(&mut s, &mut r, 5.6);
    assert_eq!(s.notes(), 12, "the info the claim's reply asked for");
    assert!(s.take_requests().is_empty() && r.take_answers().is_empty());

    let mut r2 = Replay::new(&dir, &[]);
    let (a, b) = (r2.send("gacha info").unwrap(), r2.send("gacha info").unwrap());
    assert!(a != 0 && b != 0 && a != b);
    let got = r2.take_answers();
    assert!(got.len() == 2 && got[0].id == a && got[1].id == b);
    assert!(got[0].kind == Req::Info && got[0].lines == lines(INFO));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_replay_takes_a_named_pull_file() {
    let dir = fixture_dir("named");
    let mut r = Replay::new(&dir, &[("pull10", "pull_err3.txt")]);
    assert_eq!(r.file_for("gacha pull 10"), Some("pull_err3.txt"));
    assert_eq!(r.file_for("gacha pull 1"), Some("pull1_common.txt"));
    let mut s = State::default();
    s.open(zeny(), 0.0);
    answer(&mut s, &mut r, 0.1);
    s.summon(10, 1.0);
    answer(&mut s, &mut r, 1.02);
    assert_eq!(s.phase(), Phase::Idle);
    assert!(s.message() == model::error_text(zeny(), 3) && s.message_bad());
    assert_eq!(s.notes(), 0);
    let mut none = Replay::new(&dir, &[("claim", "no_such_file.txt")]);
    assert!(none.send("gacha claim").is_none() && none.send("gacha spin").is_none());
    assert!(none.take_answers().is_empty());
    let mut bare = Replay::new(dir.join("no_such_dir"), &[]);
    assert!(bare.send("gacha info").is_none());
    let _ = std::fs::remove_dir_all(dir);
}
