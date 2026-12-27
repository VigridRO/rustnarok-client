//! The Offline tab: how the last session went, Start with the time it would end, the checks the server makes, and the
//! rules.

use super::*;
use crate::vigrid::auto_offline::{self as offline, duration_text, end_text, reason_text, unix_now, zeny_text};

const CARD_H: i32 = 52;
const START_W: i32 = 170;
const START_H: i32 = 34;
const STAT_H: i32 = 36;
const CHECK_H: i32 = 28;
/// Where a check's mark is, from the row's left.
const MARK_X: i32 = 230;

pub(super) fn rows<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    if let Some(summary) = &k.w.offline.summary {
        rows.extend([summary_band(k), stats(summary)]);
    }
    rows.extend([k.band("Offline Farm"), start(k), k.band("Before you start")]);
    rows.extend(checks(k));
    rows.push(k.band("Rules"));
    rows.extend(rules(k));
    rows
}

fn summary_band<'a>(k: &Kit<'a>) -> Row<'a> {
    let title = k.band("Your last offline session");
    let draw = title.paint;
    let mut row = Row::new(title.h, title.space, move |p, rect| {
        draw(p, rect);
        let [x, y, w, h] = rect;
        let bw = p.width("Dismiss") + 16;
        button(p, [x + w - bw - 8, y + (h - SMALL_BUTTON_H) / 2 - 1, bw, SMALL_BUTTON_H], "Dismiss", Some(Hit::Offline(OfflineOp::Dismiss)));
    });
    row.band = true;
    row
}

fn stats(s: &offline::Summary) -> Row<'static> {
    let grouped = crate::status::grouped;
    let bought = if s.spent > 0 { format!("{} (-{}z)", grouped(s.bought), grouped(s.spent)) } else { grouped(s.bought) };
    let cells = [
        ("Farmed", duration_text(s.secs), TEXT),
        ("Kills", grouped(s.kills), TEXT),
        ("Zeny (net)", zeny_text(s.zeny), if s.zeny < 0 { DANGER } else { OK }),
        ("Potions bought", bought, TEXT),
        ("Deaths", grouped(s.deaths), TEXT),
        ("Stopped because", reason_text(&s.reason).to_owned(), TEXT),
    ];
    Row::new(2 * STAT_H, lay::SPACING, move |p, [x, y, w, _]| {
        for (i, (label, value, rgb)) in cells.iter().enumerate() {
            let (col, line) = (i as i32 % 3, i as i32 / 3);
            let (at, top) = (x + 8 + col * w / 3, y + line * STAT_H);
            p.text(at, top, label, HINT);
            let value = p.fit(value, w / 3 - 16);
            p.bold(at, top + 15, &value, *rgb);
        }
    })
}

/// When it would end, what's in the way, and the button.
fn start<'a>(k: &Kit<'a>) -> Row<'a> {
    let (o, connected) = (&k.w.offline, k.on);
    Row::new(CARD_H, lay::SPACING, move |p, [x, y, w, h]| {
        let label = p.text(x + 8, y + 8, "Will end at", HINT);
        p.bold(x + 8 + label + 8, y + 8, &end_text(o.end(unix_now())), SECTION_TITLE);
        let ready = connected && o.can_start();
        let (note, rgb) = if !o.msg.is_empty() {
            (o.msg.as_str(), if o.closing.is_some() { OK } else { DANGER })
        } else if o.status.is_none() {
            ("Reading the checks...", HINT)
        } else if o.can_start() || o.starting() {
            ("Your game closes; your character stays and keeps farming.", HINT)
        } else {
            ("Fix what is marked with a red cross below to unlock.", HINT)
        };
        let note = p.fit(note, w - START_W - 28);
        let note_w = p.text(x + 8, y + 30, &note, rgb);
        if o.msg.is_empty() && o.status.as_ref().is_some_and(|status| !status.vip) {
            p.link(x + 8 + note_w + 10, y + 30, "Get VIP", 80, Hit::Offline(OfflineOp::Vip));
        }
        let label = match (o.closing, o.starting()) {
            (Some(_), _) => "Closing the game...",
            (None, true) => "Starting...",
            (None, false) => "Start Offline Farm",
        };
        action(p, [x + w - START_W - 8, y + (h - START_H) / 2, START_W, START_H], label, false, ready.then_some(Hit::Offline(OfflineOp::Start)));
    })
}

fn checks<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let session = &k.w.session;
    let Some(s) = &k.w.offline.status else { return vec![k.hint("Checking...")] };
    let on = match ["sell", "store"].map(|field| session.get(field, 0, 0) != 0) {
        [true, true] => "Auto Sell + Auto Store",
        [true, false] => "Auto Sell",
        [false, true] => "Auto Store",
        [false, false] => "ON",
    };
    let place = &k.w.offline_place.1;
    let place = if place.is_empty() || *place == s.map { s.map.clone() } else { format!("{place} ({})", s.map) };
    let bought = (0..7).filter(|&slot| ["buy_below", "buy_amount"].iter().all(|field| session.get(field, 0, slot) > 0)).count();
    let must = |passes| if passes { Mark::Tick } else { Mark::Cross };
    let said = |passes, yes: &str, no: &str| if passes { yes.to_owned() } else { no.to_owned() };
    let mut rows = vec![
        check("VIP active", must(s.vip), said(s.vip, "Active", "VIP only")),
        check("Auto Sell or Auto Store ON", must(s.sellstore), said(s.sellstore, on, "Both OFF (Sell & Store tab)")),
        check(
            "Farm map (where you are)",
            must(s.mapok),
            if s.mapok { format!("{place} {}, {}", s.cell[0], s.cell[1]) } else { format!("{place}: not allowed (town, instance, PvP/GvG, guild dungeon)") },
        ),
        check("Monster Filter", must(s.filter), said(s.filter, "Includes Normal monsters", "Must include Normal monsters (Target tab)")),
    ];
    if s.full {
        rows.push(check("Server space", Mark::Cross, "All offline slots are taken - try again later".into()));
    }
    let buy = match (s.buyset, bought) {
        (false, _) => "Not set (optional)".into(),
        (true, 0) => "Set".into(),
        (true, 1) => "1 item".into(),
        (true, count) => format!("{count} items"),
    };
    rows.push(check("Auto Buy (potions)", if s.buyset { Mark::Tick } else { Mark::Dash }, buy));
    rows
}

/// A check: its name, a mark, and what the server found.
fn check(label: &'static str, state: Mark, value: String) -> Row<'static> {
    Row::new(CHECK_H, 0, move |p, [x, y, w, h]| {
        let rgb = match state {
            Mark::Tick => OK,
            Mark::Cross => DANGER,
            _ => HINT,
        };
        let text_y = y + (h - SMALL_H) / 2 + 1;
        p.bold(x + 8, text_y, label, TEXT);
        mark(p, [x + MARK_X, y + (h - MARK) / 2], rgb, state);
        let value = p.fit(&value, w - MARK_X - MARK - 16);
        p.text(x + MARK_X + MARK + 10, text_y, &value, if state == Mark::Tick { TEXT } else { rgb });
    })
}

fn rules<'a>(k: &Kit<'a>) -> Vec<Row<'a>> {
    let hours = format!("Offline farming runs for up to {} hours, then automatically logs out. You can start a new session anytime.", k.w.offline.hours());
    [
        "Your Monster Filter (Target tab) decides what is farmed: Normal monsters, Mini-Bosses and MVPs, the same as online.",
        &hours,
        "If your character dies, it respawns, returns to the farming location and farms on. 3 deaths within 10 minutes end the session.",
        "With Town Buff on (Basic tab), the character goes to Amatsu for the Healer's buffs and a full heal when they run out, then returns to the \
         farming location. A death's respawn gives them too.",
        "If your weight stays above 90% after selling or storing items, offline farming stops.",
        "If no monster is killed for 10 minutes, the session stops.",
        "Offline farming ends when your VIP expires or the server restarts.",
        "Only one character per account can farm offline. Logging in with any character on the same account ends the session.",
        "Your Homunculus and Pet are inactive while offline farming is running.",
    ]
    .into_iter()
    .map(|rule| {
        let lines = k.wrap(rule, ROW_W - 40);
        Row::new(lines.len() as i32 * HINT_LINE, 6, move |p, [x, y, ..]| {
            p.fill(x + 10, y + 5, 4, 4, SECTION_TITLE);
            for (i, line) in lines.iter().enumerate() {
                p.text(x + 24, y + i as i32 * HINT_LINE, line, TEXT);
            }
        })
    })
    .collect()
}
