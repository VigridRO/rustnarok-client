//! The Offline tab's talk with the server (Vigrid's VIP Offline Farm): `offline status` while the tab is shown,
//! `offline start`, and the `[vgauto] offline_summary` push after the hello. The words and rules are the Auto window of
//! Vigrid's other client (rathena-vigrid's `tools/vigrid/autoui`, `ui_offline.cpp` and `ui_model.cpp`).
//!
//! `offline started` means the server has already let the character's connection go and farms on without it, so the
//! game closes. Only that reply closes it: a dropped connection alone never does.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use super::db_client::Io;

/// `offline status` while the tab is shown, and when an unanswered one is given up.
pub const POLL_MS: u64 = 2000;
const LOST_MS: u64 = 6000;
/// Start waits this long for its answer.
pub const START_WAIT_MS: u64 = 10_000;

const HEAD: &str = "[vgauto] offline ";
const SUMMARY_HEAD: &str = "[vgauto] offline_summary ";

/// The `key=value` words after `head`; None when the line doesn't start with it or a word has no key.
pub(super) fn words<'a>(line: &'a str, head: &str) -> Option<HashMap<&'a str, &'a str>> {
    line.strip_prefix(head)?.split(' ').filter(|word| !word.is_empty()).map(|word| word.split_once('=').filter(|(key, _)| !key.is_empty())).collect()
}

/// A whole number in `range`.
pub(super) fn number(words: &HashMap<&str, &str>, key: &str, range: RangeInclusive<i64>) -> Option<i64> {
    words.get(key)?.parse().ok().filter(|value| range.contains(value))
}

pub(super) fn flag(words: &HashMap<&str, &str>, key: &str) -> Option<bool> {
    number(words, key, 0..=1).map(|value| value != 0)
}

/// Seconds since 1970 now, the clock of the server's times.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// What Start needs, as the server checks it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub vip: bool,
    /// Auto Sell or Auto Store is on.
    pub sellstore: bool,
    /// Offline Farm may run here: stricter than Auto's own `mapok`.
    pub mapok: bool,
    pub map: String,
    pub cell: [i32; 2],
    /// The Monster Filter takes Normal monsters.
    pub filter: bool,
    /// The server has no room for one more.
    pub full: bool,
    pub buyset: bool,
    pub hours: i64,
}

pub fn parse_status(line: &str) -> Option<Status> {
    let words = words(line, HEAD)?;
    let on = |key| flag(&words, key);
    Some(Status {
        vip: on("vip")?,
        sellstore: on("sellstore")?,
        mapok: on("mapok")?,
        map: words.get("map").filter(|map| !map.is_empty())?.to_string(),
        cell: [number(&words, "x", 0..=65535)? as i32, number(&words, "y", 0..=65535)? as i32],
        filter: on("filter")?,
        full: on("full")?,
        buyset: on("buyset")?,
        hours: number(&words, "hours", 0..=10_000)?,
    })
}

/// How the last session went.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub secs: i64,
    pub kills: i64,
    /// Net: Auto Buy can spend more than was farmed.
    pub zeny: i64,
    pub bought: i64,
    pub spent: i64,
    pub deaths: i64,
    pub reason: String,
}

pub fn parse_summary(line: &str) -> Option<Summary> {
    const MAX: i64 = 1_000_000_000_000_000;
    let words = words(line, SUMMARY_HEAD)?;
    let count = |key| number(&words, key, 0..=MAX);
    Some(Summary {
        secs: count("secs")?,
        kills: count("kills")?,
        zeny: number(&words, "zeny", -MAX..=MAX)?,
        bought: count("bought")?,
        spent: count("spent")?,
        deaths: count("deaths")?,
        reason: words.get("reason").filter(|reason| !reason.is_empty())?.to_string(),
    })
}

#[derive(Debug, PartialEq)]
pub enum Started {
    Until(i64),
    Refused(String),
    Busy,
    Unclear,
}

pub fn start_result(lines: &[String]) -> Started {
    for line in lines {
        if let Some(end) = line.strip_prefix("[vgauto] offline started end=") {
            if let Some(end) = end.parse().ok().filter(|&end: &i64| end > 0) {
                return Started::Until(end);
            }
        } else if let Some(code) = line.strip_prefix("[vgauto] offline refused ") {
            if !code.is_empty() && !code.contains(' ') {
                return Started::Refused(code.to_owned());
            }
        } else if line == "[vgauto] busy" {
            return Started::Busy;
        }
    }
    Started::Unclear
}

/// "Mon 2 Nov, 00:09 (GMT+8)": the server's time, whatever the computer's zone.
pub fn end_text(unix: i64) -> String {
    const WEEK: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let day = (unix + 8 * 3600).div_euclid(86400);
    // Howard Hinnant's civil_from_days, without the year.
    let of_era = (day + 719_468).rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let of_month = of_year - (153 * month + 2) / 5 + 1;
    // 1970-01-01 was a Thursday.
    let week = WEEK[(day + 4).rem_euclid(7) as usize];
    format!("{week} {of_month} {}, {} (GMT+8)", MONTHS[((month + 2) % 12) as usize], clock_text(unix))
}

/// "HH:MM" in GMT+8.
pub fn clock_text(unix: i64) -> String {
    let secs = (unix + 8 * 3600).rem_euclid(86400);
    format!("{:02}:{:02}", secs / 3600, secs / 60 % 60)
}

/// Why it stopped.
pub fn reason_text(code: &str) -> &str {
    match code {
        "time" => "24 hours reached",
        "deaths" => "died 3 times in 10 minutes",
        "weight" => "bag too heavy (over 90%)",
        "nokill" => "no kill for 10 minutes",
        "vip" => "VIP expired",
        "login" => "you logged in",
        "kick" => "server restart or GM kick",
        "gmkick" => "by a GM",
        "web" => "from the website",
        "shutdown" | "crash" => "server restart",
        "leftmap" => "could not stay on the farm map",
        "townbuff" => "could not get back from the Town Buff trip",
        _ => code,
    }
}

pub fn refuse_text(code: &str) -> String {
    match code {
        "vip" => "Offline Farm is for VIP players only.",
        "dead" => "You are dead. Respawn first, then try again.",
        "map" => "Offline Farm is not allowed on this map.",
        "sellstore" => "Turn on Auto Sell or Auto Store first.",
        "filter" => "Your Monster Filter must include Normal monsters.",
        "full" => "The server has all the offline farmers it can take. Try again later.",
        "busy" => "First close the storage, NPC dialog, shop, trade or chat room (or wait for the warp), then try again.",
        _ => return format!("The server refused to start ({code})."),
    }
    .to_owned()
}

fn grouped(value: i64) -> String {
    crate::status::grouped(value)
}

pub fn zeny_text(zeny: i64) -> String {
    if zeny > 0 { format!("+{}", grouped(zeny)) } else { grouped(zeny) }
}

pub fn duration_text(secs: i64) -> String {
    format!("{}h {:02}m", secs / 3600, secs / 60 % 60)
}

/// The Log's line for it.
pub fn summary_line(s: &Summary) -> String {
    let many = |count: i64, one: &str| format!("{} {one}{}", grouped(count), if count == 1 { "" } else { "s" });
    let bought = if s.bought > 0 { format!(", {} bought (-{}z)", many(s.bought, "potion"), grouped(s.spent)) } else { String::new() };
    let (farmed, zeny, why) = (duration_text(s.secs), zeny_text(s.zeny), reason_text(&s.reason));
    format!("Offline Farm: {farmed}, {}, {zeny} zeny{bought}, {}. Stopped: {why}.", many(s.kills, "kill"), many(s.deaths, "death"))
}

/// The tab's state and requests.
#[derive(Default)]
pub struct Offline {
    pub status: Option<Status>,
    status_req: Option<u16>,
    status_sent: Option<u64>,
    /// Every `offline start` not answered yet: a late "started" still counts.
    start_reqs: Vec<u16>,
    start_until: Option<u64>,
    /// The line under Start.
    pub msg: String,
    /// "Started" came: when the farming ends.
    pub closing: Option<i64>,
    pub summary: Option<Summary>,
    /// Lines for the Log, taken by the window.
    notes: Vec<String>,
}

impl Offline {
    /// Another character, or a new connection.
    pub fn reset(&mut self) {
        *self = Self { notes: std::mem::take(&mut self.notes), ..Self::default() };
    }

    /// The window was opened again: the checks are read at once.
    pub fn forget(&mut self) {
        self.status_sent = None;
    }

    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    pub fn owns(&self, req_id: u16) -> bool {
        req_id != 0 && (self.status_req == Some(req_id) || self.start_reqs.contains(&req_id))
    }

    /// An `offline start` is out: the connection may drop before its answer is read.
    pub fn start_pending(&self) -> bool {
        !self.start_reqs.is_empty()
    }

    pub fn starting(&self) -> bool {
        self.start_until.is_some()
    }

    pub fn can_start(&self) -> bool {
        let passes = |s: &Status| s.vip && s.sellstore && s.mapok && s.filter && !s.full;
        self.status.as_ref().is_some_and(passes) && !self.starting() && self.closing.is_none()
    }

    pub fn hours(&self) -> i64 {
        self.status.as_ref().map(|status| status.hours).filter(|&hours| hours > 0).unwrap_or(24)
    }

    /// When a session started at `now` ends.
    pub fn end(&self, now: i64) -> i64 {
        self.closing.unwrap_or(now + self.hours() * 3600)
    }

    pub fn on_summary(&mut self, line: &str) {
        if let Some(summary) = parse_summary(line) {
            self.notes.push(summary_line(&summary));
            self.summary = Some(summary);
        }
    }

    pub fn on_reply(&mut self, req_id: u16, lines: &[String]) {
        if self.status_req == Some(req_id) {
            self.status_req = None;
            // "[vgauto] busy": the next poll asks again.
            if let Some(status) = lines.iter().find_map(|line| parse_status(line)) {
                self.status = Some(status);
            }
            return;
        }
        self.start_reqs.retain(|&id| id != req_id);
        self.start_until = None;
        self.msg = match start_result(lines) {
            Started::Until(end) => {
                self.closing = Some(end);
                self.summary = None;
                self.notes.push(format!("Offline Farm started, farming until {}", end_text(end)));
                "Offline Farm started. Closing the game...".into()
            }
            Started::Refused(code) => {
                self.status_sent = None;
                format!("Not started: {}", refuse_text(&code))
            }
            Started::Busy => "Too many requests - try again in a moment.".into(),
            Started::Unclear => "The server gave no answer this window understands - check the game chat.".into(),
        };
    }

    pub fn start(&mut self, io: &mut dyn Io) {
        if !self.can_start() {
            return;
        }
        match io.send("offline start") {
            Some(id) => {
                self.start_reqs.push(id);
                self.start_until = Some(io.now() + START_WAIT_MS);
                self.msg.clear();
            }
            None => self.msg = "Not connected to the server - try again.".into(),
        }
    }

    pub fn tick(&mut self, shown: bool, io: &mut dyn Io) {
        let now = io.now();
        if self.start_until.is_some_and(|until| now >= until) {
            self.start_until = None;
            self.msg = "No answer from the server yet - check the game chat, then try again.".into();
        }
        let wait = if self.status_req.is_some() { LOST_MS } else { POLL_MS };
        if !shown || self.status_sent.is_some_and(|sent| now.saturating_sub(sent) < wait) {
            return;
        }
        if let Some(id) = io.send("offline status") {
            self.status_req = Some(id);
            self.status_sent = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::auto_hunt::tests::{Fake, lines};
    use super::*;

    const GOOD: &str = "[vgauto] offline vip=1 sellstore=1 mapok=1 map=pay_fild04 x=120 y=80 filter=1 full=0 buyset=0 hours=24";

    #[test]
    fn status_lines() {
        let status = parse_status(GOOD).unwrap();
        assert_eq!((status.map.as_str(), status.cell, status.hours, status.buyset), ("pay_fild04", [120, 80], 24, false));
        for bad in ["", "[vgauto] offline", "[vgauto] offline vip=1", "[vgauto] running=1 mapok=1", "[vgauto] offline_summary secs=1"] {
            assert_eq!(parse_status(bad), None, "{bad}");
        }
        assert_eq!(parse_status(&GOOD.replace("vip=1", "vip=2")), None);
        assert_eq!(parse_status(&GOOD.replace("map=pay_fild04", "map=")), None);
    }

    #[test]
    fn times_are_the_servers() {
        assert_eq!(end_text(1793549347), "Mon 2 Nov, 00:09 (GMT+8)");
        assert_eq!(end_text(0), "Thu 1 Jan, 08:00 (GMT+8)");
        assert_eq!(end_text(1793491200 - 8 * 3600), "Sun 1 Nov, 00:00 (GMT+8)");
        assert_eq!(end_text(951782400), "Tue 29 Feb, 08:00 (GMT+8)");
    }

    #[test]
    fn the_summary_reads_as_one_line() {
        let line = "[vgauto] offline_summary secs=86400 kills=1234 zeny=-500 bought=1 spent=9000 deaths=2 reason=web";
        let text = "Offline Farm: 24h 00m, 1,234 kills, -500 zeny, 1 potion bought (-9,000z), 2 deaths. Stopped: from the website.";
        assert_eq!(summary_line(&parse_summary(line).unwrap()), text);
        assert_eq!(zeny_text(1500), "+1,500");
        assert_eq!(parse_summary(&line.replace(" reason=web", "")), None);
    }

    #[test]
    fn only_started_closes_the_game() {
        let mut io = Fake::default();
        let mut offline = Offline::default();
        offline.start(&mut io);
        assert!(io.sent.is_empty(), "no start before the checks are read");
        offline.tick(true, &mut io);
        offline.on_reply(1, &lines(&[GOOD, "[vgauto] end"]));
        offline.start(&mut io);
        assert!(offline.starting() && offline.start_pending() && offline.owns(2) && !offline.can_start());
        offline.on_reply(2, &lines(&["[vgauto] offline refused filter", "[vgauto] end"]));
        assert_eq!((offline.closing, offline.msg.as_str()), (None, "Not started: Your Monster Filter must include Normal monsters."));
        offline.start(&mut io);
        // No answer in time: Start unlocks, and a late "started" still counts.
        io.now += START_WAIT_MS;
        offline.tick(false, &mut io);
        assert!(offline.can_start() && offline.owns(3));
        offline.on_reply(3, &lines(&["[vgauto] offline started end=1793549347"]));
        assert_eq!((offline.closing, offline.can_start()), (Some(1793549347), false));
        assert_eq!(offline.take_notes(), ["Offline Farm started, farming until Mon 2 Nov, 00:09 (GMT+8)"]);
    }

    #[test]
    fn polls_only_while_shown() {
        let mut io = Fake::default();
        let mut offline = Offline::default();
        offline.tick(false, &mut io);
        assert!(io.sent.is_empty());
        offline.tick(true, &mut io);
        io.now += POLL_MS;
        offline.tick(true, &mut io);
        assert_eq!(io.sent.len(), 1, "still waiting for the first");
        offline.on_reply(1, &lines(&["[vgauto] busy"]));
        offline.tick(true, &mut io);
        assert_eq!((io.sent.len(), offline.status.is_none()), (2, true));
        io.now += LOST_MS;
        offline.tick(true, &mut io);
        assert_eq!(io.sent.len(), 3, "a lost one is asked again");
    }
}
