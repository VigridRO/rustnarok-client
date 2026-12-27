//! The MVP Hunt tab's talk with the server (VIP): `mvphunt status`, `list`, `tick`, `start` and `stop`. The words and
//! rules are the Auto window of Vigrid's other client (rathena-vigrid's `tools/vigrid/autoui`, `ui_mvphunt.cpp` and
//! `ui_model.cpp`).
//!
//! A tick shows at once and is pending until its answer: a list that comes in between keeps it. The server takes a
//! tick request whole or not at all, so a rejected one puts all its rows back. "[vgauto] busy" is no answer: a tick, a
//! Start or a Stop goes out again with the next status.

use std::collections::{HashMap, HashSet};

use super::auto_offline::{clock_text, flag, number, unix_now, words};
use super::db_client::Io;

/// `mvphunt status` with the tab shown, and on the other tabs while a hunt is on.
pub const STATUS_MS: u64 = 5000;
pub const STATUS_AWAY_MS: u64 = 10_000;
pub const LIST_MS: u64 = 30_000;
/// An unanswered status or list is asked again.
const LOST_MS: u64 = 15_000;
/// Start, Stop and ticks count as on their way this long.
pub const ACTION_MS: u64 = 10_000;
/// A late answer still finds its request this long.
const FORGET_MS: u64 = 60_000;
/// Rows in one tick request: the bridge takes 512 bytes.
const PER_REQUEST: usize = 60;

const ROW_HEAD: &str = "[vgauto] mvprow ";
const HEAD: &str = "[vgauto] mvphunt ";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    /// The server's place for it: what a tick names.
    pub idx: i32,
    pub mob: u32,
    pub map: String,
    pub ticked: bool,
    pub alive: bool,
    /// When it's due back, unix time; 0 unknown.
    pub next: i64,
    pub name: String,
    /// The map's name for players (`Hunt::name_maps`).
    pub place: String,
}

pub fn parse_row(line: &str) -> Option<Row> {
    // The name is the rest of the line: it has spaces.
    let (head, name) = line.split_once(" name=")?;
    let words = words(head, ROW_HEAD)?;
    let map = words.get("map").filter(|map| !map.is_empty())?.to_string();
    (!name.is_empty()).then_some(())?;
    Some(Row {
        idx: number(&words, "i", 0..=1_000_000)? as i32,
        mob: number(&words, "mob", 0..=1_000_000)? as u32,
        ticked: flag(&words, "ticked")?,
        alive: flag(&words, "alive")?,
        next: number(&words, "next", 0..=1_000_000_000_000)?,
        name: name.to_owned(),
        place: String::new(),
        map,
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub on: bool,
    pub state: String,
    /// The row hunted; -1 none.
    pub row: i32,
    /// Waiting until then, unix time.
    pub until: i64,
    pub mirrors: i64,
    pub boxes: i64,
    pub vip: bool,
    /// MVP loot taken today, and the day's limit.
    pub cap: [i64; 2],
    pub ticked: i64,
    /// Why the last one stopped, empty if it didn't.
    pub why: String,
}

pub fn parse_status(line: &str) -> Option<Status> {
    let words = words(line, HEAD)?;
    let text = |key| words.get(key).filter(|value| !value.is_empty()).copied();
    let (count, limit) = text("cap")?.split_once('/')?;
    Some(Status {
        on: flag(&words, "on")?,
        state: text("state")?.to_owned(),
        row: number(&words, "row", -1..=1_000_000)? as i32,
        until: number(&words, "until", 0..=1_000_000_000_000)?,
        mirrors: number(&words, "mirrors", 0..=1_000_000)?,
        boxes: number(&words, "boxes", 0..=1_000_000)?,
        vip: flag(&words, "vip")?,
        cap: [count.parse().ok()?, limit.parse().ok()?],
        ticked: number(&words, "ticked", 0..=1_000_000)?,
        why: text("why").map(|why| if why == "-" { "" } else { why })?.to_owned(),
    })
}

#[derive(Debug, PartialEq)]
pub enum Answer {
    Started,
    Stopped,
    Refused(String),
    /// How many are ticked now.
    Ticked(i64),
    /// The row that can't be.
    Rejected(i32),
    Busy,
    /// A server without MVP Hunt.
    Unknown,
    Unclear,
}

pub fn answer(lines: &[String]) -> Answer {
    let of = |line: &str| {
        let rest = line.strip_prefix("[vgauto] ")?;
        Some(match rest {
            "mvphunt started" => Answer::Started,
            "mvphunt stopped" => Answer::Stopped,
            "busy" => Answer::Busy,
            "unknown mvphunt" => Answer::Unknown,
            _ => {
                if let Some(code) = rest.strip_prefix("mvphunt refused ") {
                    Answer::Refused(Some(code).filter(|code| !code.is_empty() && !code.contains(' '))?.to_owned())
                } else if let Some(count) = rest.strip_prefix("ok ticked=") {
                    Answer::Ticked(count.parse().ok()?)
                } else {
                    Answer::Rejected(rest.strip_prefix("rejected tick ")?.parse().ok()?)
                }
            }
        })
    };
    lines.iter().find_map(|line| of(line)).unwrap_or(Answer::Unclear)
}

pub fn refuse_text(code: &str) -> String {
    match code {
        "vip" => "MVP Hunt is for VIP players.",
        "offline" => "Not while Offline Farm is running.",
        "busy" => "Close the NPC dialog, shop or chat first.",
        "cap" => "Daily MVP loot limit reached.",
        "none" => "Tick at least one MVP that can be hunted.",
        "mirror" => "You need a Convex Mirror or a Convex Mirror box (Premium NPC, 20 VP).",
        "bagfull" => "Make room in your bag to open a Convex Mirror box.",
        "auto" => "Auto could not start here.",
        _ => return format!("The server refused to start MVP Hunt ({code})."),
    }
    .to_owned()
}

/// Why it stopped.
pub fn why_text(code: &str) -> &str {
    match code {
        "user" => "stopped by you",
        "auto" => "Auto stopped",
        "offline" => "Offline Farm started",
        "vip" => "VIP has ended",
        "cap" => "daily MVP loot limit reached",
        "nothing" => "no ticked MVP can be hunted",
        "warp" => "could not reach the MVP map",
        "nomirror" => "no Convex Mirror left",
        "bagfull" => "no room to open a Convex Mirror box",
        "mirrorfail" => "could not use a Convex Mirror here",
        _ => code,
    }
}

/// What it does now; `name` is the MVP's.
pub fn state_text(status: &Status, name: &str, now: i64) -> String {
    match status.state.as_str() {
        "town" => "Going to town".into(),
        // Late or unknown: no "until" in the past.
        "waiting" if status.until <= now => format!("Waiting in Amatsu for {name} (respawn overdue)"),
        "waiting" => format!("Waiting in Amatsu until {} (GMT+8)", clock_text(status.until)),
        "travel" | "arrive" => format!("Travelling to {name}"),
        "fight" => format!("Fighting {name}"),
        "loot" => "Looting".into(),
        _ => "Off".into(),
    }
}

/// "00:09 (+8 min)" until it's back, "due" from then on.
pub fn time_text(next: i64, now: i64) -> String {
    if next <= now { "due".into() } else { format!("{} (+{} min)", clock_text(next), (next - now + 59) / 60) }
}

/// The list's regions, in order.
pub const REGIONS: [&str; 7] = ["Rune-Midgarts", "Schwarzwald", "Arunafeltz", "Eastern lands", "Episodes / New World", "Bio Lab & Illusion", "Guild"];

/// Which of `REGIONS` a map is in, by how the game names its maps; Rune-Midgarts when nothing else fits.
pub fn region(map: &str) -> usize {
    const BY_NAME: [(usize, &[&str]); 5] = [
        (5, &["lhz_", "bl_"]),
        (1, &["ein_", "yuno", "jupe_", "kh_", "abyss_", "odin_", "thor_", "mag_"]),
        (2, &["ra_", "ve_", "ice_", "thana_", "rachel"]),
        (3, &["ama_", "gon_", "lou_", "ayo_", "mosk_", "dew_", "bra_", "iz_dun05", "mal"]),
        (4, &["dic_", "abbey", "sp_", "nif_", "c_tower", "moc_prydn", "gl_cas", "jor_", "lasa_", "hero_", "amicitia", "rockmi", "oz_", "slabw"]),
    ];
    if ["gld_", "gld2_", "teg_"].iter().any(|head| map.starts_with(head)) {
        6
    } else if map.ends_with("_i") {
        5
    } else {
        BY_NAME.iter().find(|(_, heads)| heads.iter().any(|head| map.starts_with(head))).map_or(0, |&(region, _)| region)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Filter {
    #[default]
    All,
    Alive,
    Ticked,
}

pub const FILTERS: [(&str, Filter); 3] = [("All", Filter::All), ("Alive now", Filter::Alive), ("Ticked", Filter::Ticked)];

/// A region and its shown rows, by their place in `Hunt::rows`.
#[derive(Debug, PartialEq)]
pub struct Group {
    pub region: usize,
    pub rows: Vec<usize>,
}

/// The rows that pass the filter and the search, by region, each sorted by place and name.
pub fn groups(rows: &[Row], filter: Filter, search: &str) -> Vec<Group> {
    let search = search.trim().to_lowercase();
    let shown = |row: &Row| match filter {
        Filter::All => true,
        Filter::Alive => row.alive,
        Filter::Ticked => row.ticked,
    };
    let found = |row: &Row| search.is_empty() || [&row.name, &row.place, &row.map].iter().any(|text| text.to_lowercase().contains(&search));
    let mut places: Vec<usize> = (0..rows.len()).filter(|&at| shown(&rows[at]) && found(&rows[at])).collect();
    places.sort_by(|&a, &b| (&rows[a].place, &rows[a].name).cmp(&(&rows[b].place, &rows[b].name)));
    let of = |region: usize| Group { region, rows: places.iter().copied().filter(|&at| self::region(&rows[at].map) == region).collect() };
    (0..REGIONS.len()).map(of).filter(|group| !group.rows.is_empty()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Status,
    List,
    Start,
    Stop,
    Tick,
}

#[derive(Debug, Clone)]
struct Req {
    kind: Kind,
    /// As sent: a busy one goes out again.
    text: String,
    sent: u64,
    /// First sent; a retry keeps it.
    born: u64,
    /// The order of every send, retries too.
    seq: u64,
    /// A tick's rows and what they were before the click.
    before: Vec<(i32, bool)>,
    /// A tick's rows no longer wait for it.
    released: bool,
}

impl Req {
    fn is_action(&self) -> bool {
        matches!(self.kind, Kind::Start | Kind::Stop)
    }
}

/// The tab's state and requests.
#[derive(Default)]
pub struct Hunt {
    pub status: Option<Status>,
    pub rows: Vec<Row>,
    pub listed: bool,
    pub filter: Filter,
    pub search: String,
    /// The regions folded or unfolded by hand: the first one shown starts open.
    turned: HashSet<usize>,
    /// The line under Start: why it didn't.
    pub msg: String,
    /// Why ticks were undone.
    pub tick_msg: String,
    /// The server has no MVP Hunt: nothing more is sent.
    pub unsupported: bool,
    reqs: HashMap<u16, Req>,
    /// Busy ones, sent again with the next status.
    retry: Vec<Req>,
    seq: u64,
    status_req: Option<u16>,
    status_sent: Option<u64>,
    list_req: Option<u16>,
    list_sent: u64,
    list_due: u64,
    /// Row -> tick requests on their way for it.
    pending: HashMap<i32, u32>,
    action_until: Option<u64>,
    stopping: bool,
    /// Start or Stop was answered at this place in the order and time: locked until a later status.
    awaiting: Option<(u64, u64)>,
    notes: Vec<String>,
}

impl Hunt {
    /// Another character, or a new connection. The search and the filter stay.
    pub fn reset(&mut self) {
        let old = std::mem::take(self);
        *self = Self { filter: old.filter, search: old.search, turned: old.turned, notes: old.notes, ..Self::default() };
    }

    /// The window was opened again: both are read at once, and a Start or Stop from before isn't sent any more.
    pub fn forget(&mut self) {
        self.status_sent = None;
        self.list_due = 0;
        self.drop_retries(|_| true);
    }

    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    pub fn owns(&self, req_id: u16) -> bool {
        self.reqs.contains_key(&req_id)
    }

    /// Names the maps of rows that have none yet.
    pub fn name_maps(&mut self, name: impl Fn(&str) -> Option<String>) {
        for row in self.rows.iter_mut().filter(|row| row.place.is_empty()) {
            row.place = name(&row.map).filter(|name| !name.is_empty()).unwrap_or_else(|| row.map.clone());
        }
    }

    pub fn groups(&self) -> Vec<Group> {
        groups(&self.rows, self.filter, &self.search)
    }

    /// Whether the `place`th group shown is unfolded: a search or a filter unfolds them all.
    pub fn unfolded(&self, place: usize, region: usize) -> bool {
        self.narrowed() || (place == 0) != self.turned.contains(&region)
    }

    pub fn narrowed(&self) -> bool {
        self.filter != Filter::All || !self.search.is_empty()
    }

    pub fn turn(&mut self, region: usize) {
        if !self.turned.remove(&region) {
            self.turned.insert(region);
        }
    }

    pub fn ticked(&self) -> usize {
        if self.listed { self.rows.iter().filter(|row| row.ticked).count() } else { self.status.as_ref().map_or(0, |status| status.ticked as usize) }
    }

    fn name_of(&self, idx: i32) -> &str {
        self.rows.iter().find(|row| row.idx == idx).map_or("the MVP", |row| &row.name)
    }

    pub fn state_text(&self) -> String {
        self.status.as_ref().map(|status| state_text(status, self.name_of(status.row), unix_now())).unwrap_or_default()
    }

    /// Start or Stop isn't settled: no answer yet, waiting to go again, or no status since.
    pub fn acting(&self) -> bool {
        self.action_until.is_some() || self.awaiting.is_some() || self.retry.iter().any(Req::is_action)
    }

    pub fn on(&self) -> bool {
        self.status.as_ref().is_some_and(|status| status.on)
    }

    /// The Start / Stop button's words.
    pub fn button(&self) -> &'static str {
        match (self.acting(), self.stopping, self.on()) {
            (true, true, _) => "Stopping...",
            (true, false, _) => "Starting...",
            (false, _, true) => "Stop",
            (false, _, false) => "Start MVP Hunt",
        }
    }

    /// Why the button is greyed, if it is. Ticks on their way hold Start, never Stop.
    pub fn blocked(&self) -> Option<String> {
        let waiting = || Some("Waiting for the server...".to_owned());
        let Some(status) = &self.status else { return Some("Reading your MVP Hunt status...".into()) };
        if status.on {
            return if self.acting() { waiting() } else { None };
        }
        if !status.vip {
            Some(refuse_text("vip"))
        } else if status.mirrors + status.boxes <= 0 {
            Some(refuse_text("mirror"))
        } else if self.ticked() == 0 {
            Some(refuse_text("none"))
        } else if self.acting() || !self.retry.is_empty() || !self.pending.is_empty() {
            waiting()
        } else {
            None
        }
    }

    // ---- Requests ----

    fn send(&mut self, kind: Kind, text: &str, before: Vec<(i32, bool)>, io: &mut dyn Io) -> Option<u16> {
        let (id, now) = (io.send(text)?, io.now());
        self.seq += 1;
        self.reqs.insert(id, Req { kind, text: text.to_owned(), sent: now, born: now, seq: self.seq, before, released: false });
        Some(id)
    }

    /// Start, or Stop while it hunts.
    pub fn act(&mut self, io: &mut dyn Io) {
        if self.unsupported || self.blocked().is_some() {
            return;
        }
        self.stopping = self.on();
        let (kind, text) = if self.stopping { (Kind::Stop, "mvphunt stop") } else { (Kind::Start, "mvphunt start") };
        if self.send(kind, text, Vec::new(), io).is_some() {
            self.action_until = Some(io.now() + ACTION_MS);
            self.msg.clear();
        } else {
            self.msg = "Not connected to the server - try again.".into();
        }
    }

    /// Ticks or unticks the rows at `places`: here at once, then on the server.
    pub fn tick_rows(&mut self, places: &[usize], on: bool, io: &mut dyn Io) {
        if self.unsupported {
            return;
        }
        let mut before = Vec::new();
        for &at in places {
            if let Some(row) = self.rows.get_mut(at).filter(|row| row.ticked != on) {
                before.push((row.idx, row.ticked));
                row.ticked = on;
            }
        }
        self.tick_msg.clear();
        for part in before.chunks(PER_REQUEST) {
            let list = part.iter().map(|(idx, _)| idx.to_string()).collect::<Vec<_>>().join(",");
            if self.send(Kind::Tick, &format!("mvphunt tick {list} {}", u8::from(on)), part.to_vec(), io).is_some() {
                for (idx, _) in part {
                    *self.pending.entry(*idx).or_default() += 1;
                }
            } else {
                self.put_back(part);
                self.tick_msg = "Not connected to the server - your ticks were not saved.".into();
            }
        }
    }

    pub fn tick_idx(&mut self, idx: i32, io: &mut dyn Io) {
        if let Some(at) = self.rows.iter().position(|row| row.idx == idx) {
            self.tick_rows(&[at], !self.rows[at].ticked, io);
        }
    }

    /// Ticks a region's shown rows, or unticks them when all are.
    pub fn tick_group(&mut self, region: usize, io: &mut dyn Io) {
        if let Some(group) = self.groups().into_iter().find(|group| group.region == region) {
            let all = group.rows.iter().all(|&at| self.rows[at].ticked);
            self.tick_rows(&group.rows, !all, io);
        }
    }

    pub fn tick_shown(&mut self, io: &mut dyn Io) {
        let shown: Vec<usize> = self.groups().into_iter().flat_map(|group| group.rows).collect();
        self.tick_rows(&shown, true, io);
    }

    /// Unticks every MVP, the hidden ones too.
    pub fn clear(&mut self, io: &mut dyn Io) {
        let all: Vec<usize> = (0..self.rows.len()).collect();
        self.tick_rows(&all, false, io);
    }

    /// The rows of a tick no longer wait for it.
    fn release(&mut self, req: &mut Req) {
        if std::mem::replace(&mut req.released, true) {
            return;
        }
        for (idx, _) in &req.before {
            if let Some(count) = self.pending.get_mut(idx) {
                *count -= 1;
                if *count == 0 {
                    self.pending.remove(idx);
                }
            }
        }
    }

    /// Rows as they were before a tick; one another tick still waits on keeps that newer click.
    fn put_back(&mut self, before: &[(i32, bool)]) {
        for (idx, ticked) in before {
            if !self.pending.contains_key(idx)
                && let Some(row) = self.rows.iter_mut().find(|row| row.idx == *idx)
            {
                row.ticked = *ticked;
            }
        }
    }

    fn drop_retries(&mut self, old: impl Fn(&Req) -> bool) {
        let before = self.retry.len();
        self.retry.retain(|req| !(req.is_action() && old(req)));
        if self.retry.len() != before {
            self.msg = "The server was busy - try again.".into();
        }
    }

    /// What got no answer in time is given up.
    fn expire(&mut self, now: u64) {
        let since = |at: u64| now.saturating_sub(at);
        self.drop_retries(|req| since(req.born) >= ACTION_MS);
        if self.action_until.is_some_and(|until| now >= until) {
            self.action_until = None;
            self.msg = "No answer from the server yet - check the game chat, then try again.".into();
        }
        self.awaiting = self.awaiting.filter(|&(_, at)| since(at) < LOST_MS);
        let late: Vec<u16> =
            self.reqs.iter().filter(|(_, req)| req.kind == Kind::Tick && !req.released && since(req.sent) >= ACTION_MS).map(|(&id, _)| id).collect();
        for id in late {
            let mut req = self.reqs.remove(&id).unwrap();
            self.release(&mut req);
            self.reqs.insert(id, req);
            self.list_due = 0; // the next list says what was saved
        }
        self.reqs.retain(|_, req| since(req.sent) < FORGET_MS);
    }

    fn want_status(&mut self, period: u64, io: &mut dyn Io) {
        let now = io.now();
        let wait = if self.status_req.is_some() { LOST_MS } else { period };
        if self.status_sent.is_some_and(|sent| now.saturating_sub(sent) < wait) {
            return;
        }
        let Some(id) = self.send(Kind::Status, "mvphunt status", Vec::new(), io) else { return };
        (self.status_req, self.status_sent) = (Some(id), Some(now));
        for mut req in std::mem::take(&mut self.retry) {
            let Some(id) = io.send(&req.text) else {
                self.retry.push(req);
                continue;
            };
            self.seq += 1;
            (req.sent, req.seq) = (now, self.seq);
            if req.is_action() {
                self.action_until = Some(now + ACTION_MS);
            }
            self.reqs.insert(id, req);
        }
    }

    fn want_list(&mut self, io: &mut dyn Io) {
        let now = io.now();
        if if self.list_req.is_some() { now.saturating_sub(self.list_sent) < LOST_MS } else { now < self.list_due } {
            return;
        }
        if let Some(id) = self.send(Kind::List, "mvphunt list", Vec::new(), io) {
            (self.list_req, self.list_sent, self.list_due) = (Some(id), now, now + LIST_MS);
        }
    }

    /// `open`: the window is up; `shown`: with this tab.
    pub fn tick(&mut self, open: bool, shown: bool, io: &mut dyn Io) {
        self.expire(io.now());
        if self.unsupported {
            return;
        }
        if shown {
            self.want_status(STATUS_MS, io);
            self.want_list(io);
        } else if open && (self.on() || self.awaiting.is_some()) {
            // For the Log.
            self.want_status(STATUS_AWAY_MS, io);
        }
    }

    // ---- Replies ----

    pub fn on_reply(&mut self, req_id: u16, lines: &[String], now: u64) {
        let Some(mut req) = self.reqs.remove(&req_id) else { return };
        let answer = answer(lines);
        if answer == Answer::Unknown {
            self.unsupported = true;
            self.retry.clear();
            self.pending.clear();
            (self.action_until, self.awaiting) = (None, None);
            return;
        }
        match req.kind {
            Kind::Status => {
                if self.status_req == Some(req_id) {
                    self.status_req = None;
                }
                if let Some(status) = lines.iter().find_map(|line| parse_status(line)) {
                    self.awaiting = self.awaiting.filter(|&(seq, _)| req.seq <= seq);
                    self.apply_status(status);
                }
            }
            Kind::List => {
                if self.list_req == Some(req_id) {
                    self.list_req = None;
                }
                if answer == Answer::Busy {
                    self.list_due = self.list_due.min(now + STATUS_MS);
                } else {
                    self.apply_list(lines.iter().filter_map(|line| parse_row(line)).collect());
                }
            }
            Kind::Tick => match answer {
                Answer::Busy => self.retry.push(req),
                Answer::Ticked(count) => {
                    self.release(&mut req);
                    if let Some(status) = &mut self.status {
                        status.ticked = count;
                    }
                    if self.pending.is_empty() && self.status_req.is_none() {
                        self.status_sent = None;
                    }
                }
                Answer::Rejected(idx) => {
                    self.release(&mut req);
                    self.put_back(&req.before);
                    self.tick_msg = format!("{} cannot be ticked right now - those ticks were undone.", self.name_of(idx));
                    self.list_due = 0;
                }
                _ => {
                    self.release(&mut req);
                    self.list_due = 0;
                }
            },
            Kind::Start | Kind::Stop => {
                self.action_until = None;
                self.msg.clear();
                match answer {
                    Answer::Started | Answer::Stopped => {
                        self.awaiting = Some((self.seq, now));
                        (self.status_req, self.status_sent) = (None, None);
                    }
                    Answer::Refused(code) => {
                        self.msg = format!("Not started: {}", refuse_text(&code));
                        self.status_sent = None;
                    }
                    Answer::Busy => self.retry.push(req),
                    _ => self.msg = "The server gave no answer this window understands - check the game chat.".into(),
                }
            }
        }
    }

    /// One Log line when it starts, turns to something else or stops, never one a poll.
    fn apply_status(&mut self, status: Status) {
        // "travel" and "arrive" read the same.
        let doing = |status: &Status| (if status.state == "arrive" { "travel".to_owned() } else { status.state.clone() }, status.row);
        let before = self.status.replace(status.clone());
        let (was_on, moved) = before.as_ref().map_or((false, true), |old| (old.on, doing(old) != doing(&status)));
        if was_on && !status.on {
            let why = if status.why.is_empty() { String::new() } else { format!(": {}", why_text(&status.why)) };
            self.notes.push(format!("MVP Hunt stopped{why}"));
        } else if status.on && (!was_on || moved) {
            let text = self.state_text();
            let lower = text.chars().next().map(|first| first.to_ascii_lowercase()).into_iter().chain(text.chars().skip(1)).collect::<String>();
            self.notes.push(format!("MVP Hunt: {lower}"));
        }
        if before.is_some_and(|old| (old.on, &old.state, old.row) != (status.on, &status.state, status.row)) {
            self.list_due = 0; // the rows moved on too
        }
    }

    /// A new list, with the ticks still on their way as clicked.
    fn apply_list(&mut self, mut fresh: Vec<Row>) {
        for row in &mut fresh {
            if let Some(old) = self.rows.iter().find(|old| old.idx == row.idx) {
                if self.pending.contains_key(&row.idx) {
                    row.ticked = old.ticked;
                }
                if old.map == row.map {
                    row.place.clone_from(&old.place);
                }
            }
        }
        (self.rows, self.listed) = (fresh, true);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Records what's sent; ids from 1.
    #[derive(Default)]
    pub struct Fake {
        pub now: u64,
        pub sent: Vec<String>,
        pub down: bool,
    }

    impl Io for Fake {
        fn send(&mut self, text: &str) -> Option<u16> {
            if self.down {
                return None;
            }
            self.sent.push(text.into());
            Some(self.sent.len() as u16)
        }

        fn now(&self) -> u64 {
            self.now
        }
    }

    impl Fake {
        fn last(&self) -> u16 {
            self.sent.len() as u16
        }
    }

    pub fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|&line| line.into()).collect()
    }

    fn status(on: bool, state: &str, row: i32, why: &str) -> String {
        format!("[vgauto] mvphunt on={} state={state} row={row} until=0 mirrors=2 boxes=1 vip=1 cap=12/50 ticked=1 why={why}", u8::from(on))
    }

    const ROWS: [&str; 3] = [
        "[vgauto] mvprow i=4 mob=1039 map=prt_maze03 ticked=1 alive=1 next=0 name=Baphomet",
        "[vgauto] mvprow i=9 mob=1086 map=prt_sewb4 ticked=0 alive=0 next=1793549347 name=Golden Thief Bug",
        "[vgauto] mvprow i=11 mob=1658 map=lhz_dun03 ticked=0 alive=0 next=0 name=Random MVP",
    ];

    /// The status and the list read, everything answered.
    fn ready() -> (Hunt, Fake) {
        let (mut hunt, mut io) = (Hunt::default(), Fake { now: 1000, ..Fake::default() });
        hunt.tick(true, true, &mut io);
        assert_eq!(io.sent, ["mvphunt status", "mvphunt list"]);
        hunt.on_reply(1, &lines(&[&status(false, "off", -1, "-"), "[vgauto] end"]), io.now);
        hunt.on_reply(2, &lines(&ROWS), io.now);
        hunt.name_maps(|map| (map == "prt_sewb4").then(|| "Prontera Culvert F4".to_owned()));
        (hunt, io)
    }

    #[test]
    fn rows_and_statuses() {
        let row = parse_row(ROWS[1]).unwrap();
        assert_eq!((row.idx, row.mob, row.next, row.name.as_str()), (9, 1086, 1793549347, "Golden Thief Bug"));
        assert_eq!(parse_row("[vgauto] mvphunt on=1"), None);
        assert_eq!(parse_row(&ROWS[1].replace("map=prt_sewb4", "map=")), None);
        let line = status(true, "fight", 4, "-");
        let read = parse_status(&line).unwrap();
        assert_eq!((read.on, read.row, read.cap, read.why.as_str()), (true, 4, [12, 50], ""));
        for bad in [line.replace(" why=-", ""), line.replace("12/50", "12"), line.replace("12/50", "a/b"), "[vgauto] mvphunt started".into(), String::new()] {
            assert_eq!(parse_status(&bad), None, "{bad}");
        }
    }

    #[test]
    fn answers() {
        let of = |line: &str| answer(&lines(&[line, "[vgauto] end"]));
        assert_eq!(of("[vgauto] mvphunt refused cap"), Answer::Refused("cap".into()));
        assert_eq!(of("[vgauto] ok ticked=3"), Answer::Ticked(3));
        assert_eq!(of("[vgauto] rejected tick 9"), Answer::Rejected(9));
        for unclear in ["[vgauto] mvphunt refused", "[vgauto] ok ticked=x", "[vgauto] rejected tick ", "[vgauto] frob"] {
            assert_eq!(of(unclear), Answer::Unclear, "{unclear}");
        }
    }

    #[test]
    fn texts() {
        let next = 1793549347;
        assert_eq!(time_text(next, next - 480), "00:09 (+8 min)");
        assert_eq!(time_text(next, next - 481), "00:09 (+9 min)");
        assert_eq!((time_text(next, next), time_text(0, 0)), ("due".into(), "due".into()));
        let waiting = Status { state: "waiting".into(), until: next, ..Status::default() };
        assert_eq!(state_text(&waiting, "Baphomet", next - 1), "Waiting in Amatsu until 00:09 (GMT+8)");
        assert_eq!(state_text(&waiting, "Baphomet", next), "Waiting in Amatsu for Baphomet (respawn overdue)");
        assert!(refuse_text("xyz").contains("xyz") && why_text("xyz") == "xyz");
    }

    #[test]
    fn regions_by_map_name() {
        let of = |map| REGIONS[region(map)];
        assert_eq!(of("prt_maze03"), "Rune-Midgarts");
        assert_eq!(of("teg_dun01"), "Guild");
        assert_eq!(of("gld_dun01_2"), "Guild");
        assert_eq!(of("ice_d03_i"), "Bio Lab & Illusion");
        assert_eq!(of("ice_dun03"), "Arunafeltz");
        assert_eq!(of("iz_dun05"), "Eastern lands");
        assert_eq!(of("moc_prydn2"), "Episodes / New World");
        assert_eq!(of("moc_pryd04"), "Rune-Midgarts");
    }

    #[test]
    fn the_filter_and_the_search_narrow_the_list() {
        let (hunt, _) = ready();
        let shown = |filter, search| groups(&hunt.rows, filter, search).iter().map(|group| (group.region, group.rows.clone())).collect::<Vec<_>>();
        assert_eq!(shown(Filter::All, ""), [(0, vec![1, 0]), (5, vec![2])]);
        assert_eq!(shown(Filter::Alive, ""), [(0, vec![0])]);
        assert_eq!(shown(Filter::All, "BAPHO"), [(0, vec![0])]);
        assert_eq!(shown(Filter::All, "culvert"), [(0, vec![1])]);
        assert_eq!(shown(Filter::All, "lhz_"), [(5, vec![2])]);
        assert_eq!(shown(Filter::Ticked, "culvert"), []);
        assert!(hunt.unfolded(0, 0) && !hunt.unfolded(1, 5));
    }

    #[test]
    fn a_tick_outlives_a_list_and_a_rejected_one_is_undone() {
        let (mut hunt, mut io) = ready();
        hunt.tick_idx(9, &mut io);
        assert_eq!((io.sent.last().unwrap().as_str(), hunt.ticked()), ("mvphunt tick 9 1", 2));
        assert_eq!(hunt.blocked().as_deref(), Some("Waiting for the server..."));
        // A list read before the server had the tick.
        let tick = io.last();
        io.now += LIST_MS;
        hunt.reqs.get_mut(&tick).unwrap().sent = io.now;
        hunt.tick(true, true, &mut io);
        hunt.on_reply(io.last(), &lines(&ROWS), io.now);
        assert_eq!((hunt.ticked(), hunt.rows[1].place.as_str()), (2, "Prontera Culvert F4"));
        hunt.on_reply(tick, &lines(&["[vgauto] rejected tick 9"]), io.now);
        assert_eq!((hunt.ticked(), hunt.tick_msg.as_str()), (1, "Golden Thief Bug cannot be ticked right now - those ticks were undone."));
    }

    #[test]
    fn many_ticks_go_in_parts() {
        let (mut hunt, mut io) = (Hunt::default(), Fake::default());
        hunt.apply_list((0..130).map(|idx| Row { idx, name: "MVP".into(), map: "prontera".into(), ..Row::default() }).collect());
        hunt.tick_shown(&mut io);
        assert_eq!((io.sent.len(), hunt.pending.len(), hunt.ticked()), (3, 130, 130));
        assert!(io.sent.iter().all(|text| text.len() < 512));
        // Not connected: nothing changes.
        io.down = true;
        hunt.pending.clear();
        hunt.clear(&mut io);
        assert_eq!((hunt.ticked(), hunt.tick_msg.is_empty()), (130, false));
    }

    #[test]
    fn start_stays_locked_until_the_status_after_it() {
        let (mut hunt, mut io) = ready();
        assert_eq!((hunt.blocked(), hunt.button()), (None, "Start MVP Hunt"));
        hunt.act(&mut io);
        assert_eq!((io.sent.last().unwrap().as_str(), hunt.button()), ("mvphunt start", "Starting..."));
        hunt.on_reply(io.last(), &lines(&["[vgauto] mvphunt started"]), io.now);
        assert!(hunt.acting());
        hunt.tick(true, false, &mut io); // on another tab too
        hunt.on_reply(io.last(), &lines(&[&status(true, "travel", 4, "-")]), io.now);
        assert_eq!((hunt.blocked(), hunt.button()), (None, "Stop"));
        // Arriving reads as travelling: no second line.
        io.now += STATUS_AWAY_MS;
        hunt.tick(true, false, &mut io);
        hunt.on_reply(io.last(), &lines(&[&status(true, "arrive", 4, "-")]), io.now);
        io.now += STATUS_AWAY_MS;
        hunt.tick(true, false, &mut io);
        hunt.on_reply(io.last(), &lines(&[&status(false, "off", -1, "cap")]), io.now);
        assert_eq!(hunt.take_notes(), ["MVP Hunt: travelling to Baphomet", "MVP Hunt stopped: daily MVP loot limit reached"]);
        // Off, on another tab or closed: nothing is asked.
        let sent = io.sent.len();
        io.now += STATUS_AWAY_MS;
        hunt.tick(true, false, &mut io);
        assert_eq!(io.sent.len(), sent);
    }

    #[test]
    fn a_busy_start_goes_again_then_is_given_up() {
        let (mut hunt, mut io) = ready();
        hunt.act(&mut io);
        hunt.on_reply(io.last(), &lines(&["[vgauto] busy"]), io.now);
        io.now += STATUS_MS;
        hunt.tick(true, true, &mut io);
        assert_eq!(io.sent[io.sent.len() - 2..], ["mvphunt status", "mvphunt start"]);
        hunt.on_reply(io.last() - 1, &lines(&[&status(false, "off", -1, "-")]), io.now);
        hunt.on_reply(io.last(), &lines(&["[vgauto] busy"]), io.now);
        io.now += ACTION_MS;
        hunt.tick(true, true, &mut io);
        assert!(!hunt.acting() && io.sent.last().unwrap() == "mvphunt status");
        assert_eq!(hunt.msg, "The server was busy - try again.");
    }

    #[test]
    fn an_old_server_is_left_alone() {
        let (mut hunt, mut io) = (Hunt::default(), Fake::default());
        hunt.tick(true, true, &mut io);
        hunt.on_reply(1, &lines(&["[vgauto] unknown mvphunt"]), 0);
        io.now += LIST_MS;
        hunt.tick(true, true, &mut io);
        assert!(hunt.unsupported && io.sent.len() == 2);
        hunt.reset();
        assert!(!hunt.unsupported);
    }
}
