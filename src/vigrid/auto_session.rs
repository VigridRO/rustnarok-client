//! The Auto window's talk with the server (Caravan's `core/auto_session`, plus the small state its tabs kept beside
//! their drawing: `auto_log`, `row_lock`, `tab_logic` and `profiles`). `set` then `get`, a `get` every 2 s while the
//! window is open, lists and bags read at most every 2 s, a 3 s banner for what the player did. No clock or socket of
//! its own: both come in through `db_client::Io`.
//!
//! ponytail: Caravan's `revision()` counters (its retained rows redraw on a change) are gone: this window draws every
//! frame from the model.

use std::collections::{BTreeMap, HashMap};

use super::Reply;
use super::auto_model::{
    self as model, Model, ProfileListKind, PushKind, RatePacer, ReplyKind, RequestTracker, Row, list, parse_profile_result, profile_list_reply,
    profile_name_ok, profile_refuse_text, push_kind, set_text,
};
use super::db_client::Io;

/// `get`, lists and bags while the window is open.
pub const REFRESH_MS: u64 = 2000;
pub const BANNER_MS: u64 = 3000;

#[derive(Default)]
pub struct Session {
    pub model: Model,
    ready: bool,
    open: bool,
    last_get: u64,
    get_due: bool,
    last_get_id: u16,
    get_track: RequestTracker,
    user_req: RequestTracker,
    list_read: HashMap<i32, u64>,
    bag_read: HashMap<i32, u64>,
    bag_req: HashMap<u16, i32>,
    /// Filtered list requests: id -> (kind, filter).
    list_req: HashMap<u16, (i32, i32)>,
    list_filter: HashMap<i32, i32>,
    banner_until: u64,
    epoch: u64,
    open_epoch: u64,
    close_request: bool,
}

impl Session {
    /// Ready and this session's first `get` is in: only then may anything be set.
    pub fn connected(&self) -> bool {
        self.ready && self.model.loaded()
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn open_epoch(&self) -> u64 {
        self.open_epoch
    }

    pub fn get(&self, field: &str, def: i32, index: i32) -> i32 {
        self.model.get(field, def, index)
    }

    #[cfg(test)]
    pub fn list(&self, kind: i32) -> &[Row] {
        self.model.list(kind)
    }

    pub fn bag(&self, kind: i32) -> &[Row] {
        self.model.bags.get(&kind).map_or(&[], Vec::as_slice)
    }

    pub fn bag_loaded(&self, kind: i32) -> bool {
        self.model.bags.contains_key(&kind)
    }

    pub fn banner(&self) -> &str {
        &self.model.banner
    }

    /// The id of the `get` after the last set (0 when another set came since): a row stays locked while it waits.
    pub fn last_get_id(&self) -> u16 {
        self.last_get_id
    }

    pub fn get_waiting(&self, id: u16) -> bool {
        self.get_track.waiting(id)
    }

    fn send_get(&mut self, io: &mut dyn Io) {
        if !self.ready {
            return;
        }
        if let Some(id) = io.send("get") {
            self.last_get = io.now();
            self.get_due = false;
            self.last_get_id = id;
            self.get_track.sent(id);
        }
    }

    fn set_banner(&mut self, text: String, now: u64) {
        self.model.banner = text;
        self.banner_until = now + BANNER_MS;
    }

    /// Every "already read" / "waiting for": everything is read again.
    fn forget_reads(&mut self) {
        self.get_due = true;
        self.last_get_id = 0;
        self.list_read.clear();
        self.bag_read.clear();
        self.bag_req.clear();
        self.get_track.clear();
        self.user_req.clear();
        self.list_req.clear();
        self.list_filter.clear();
    }

    /// `hello ok`: possibly another character. The whole model goes; the window waits for the first `get`.
    pub fn new_session(&mut self) {
        self.model.reset();
        self.model.open = self.open;
        self.forget_reads();
        self.close_request = false;
        self.epoch += 1;
    }

    pub fn on_bridge_state(&mut self, ready: bool) {
        if ready == self.ready {
            return;
        }
        self.ready = ready;
        if !ready {
            // Requests queued on a lost connection are never answered.
            self.get_track.clear();
            self.user_req.clear();
        }
    }

    /// A reply that isn't the Profiles' (route those to `Profiles::on_reply` first).
    pub fn on_reply(&mut self, reply: &Reply, now: u64) {
        // Only a reply to something the player did may raise the banner: the window's own re-reads are refused while
        // an NPC dialog is open, and the next re-read retries them.
        let user = self.user_req.waiting(reply.req_id);
        self.user_req.done(reply.req_id);
        self.get_track.done(reply.req_id);
        if reply.req_id == 0 {
            let mut state = Vec::new();
            for line in &reply.lines {
                match push_kind(line) {
                    PushKind::HelloOk => self.new_session(),
                    // Routed by tick.rs (Open, DbOpen) or not this window's.
                    PushKind::Open | PushKind::DbOpen | PushKind::GachaOpen | PushKind::OfflineSummary => {}
                    // "[vgauto] running=1 mapok=0": started / stopped / changed map.
                    PushKind::Other => state.push(line.as_str()),
                }
            }
            if !state.is_empty() && self.model.loaded() {
                self.model.apply(&state);
            }
            return;
        }
        if let Some(kind) = self.bag_req.remove(&reply.req_id) {
            // A busy reply is no answer: keep what is there; the next read retries.
            if model::classify_reply(&reply.lines).kind != ReplyKind::Busy {
                self.model.apply_bag(kind, &reply.lines);
            }
            return;
        }
        if let Some((kind, filter)) = self.list_req.remove(&reply.req_id)
            && self.list_filter.get(&kind).is_some_and(|&wanted| wanted != filter)
        {
            return; // the answer to a filter the picker has moved on from
        }
        // Any reply with settings in it refreshes the model, whoever asked (the worker's own post-hello `get` has an
        // id this session never issued).
        let outcome = self.model.apply(&reply.lines);
        let banner = model::reply_banner(&outcome, user);
        if !banner.is_empty() {
            self.set_banner(banner, now);
        }
        if outcome.kind == ReplyKind::PanelOpened {
            self.close_request = true; // out of the way of the NPC panel
        }
    }

    pub fn tick(&mut self, window_open: bool, io: &mut dyn Io) {
        if window_open != self.open {
            self.open = window_open;
            self.model.open = window_open;
            if window_open {
                self.open_epoch += 1;
                self.forget_reads();
                self.model.bags.clear();
                self.model.learned_mark_stale(); // skills may have been levelled while closed
            }
        }
        let now = io.now();
        if !self.model.banner.is_empty() && now >= self.banner_until {
            self.model.banner.clear();
        }
        if self.open && self.ready && (self.get_due || now.saturating_sub(self.last_get) >= REFRESH_MS) {
            self.send_get(io);
        }
    }

    /// `set <field> <value> [index]`, then a `get`. Not before this session's first `get`: a picker left open across a
    /// character switch must not write to the new character.
    pub fn set(&mut self, field: &str, value: i32, index: i32, io: &mut dyn Io) {
        if !self.connected() {
            return;
        }
        self.last_get_id = 0;
        let Some(id) = io.send(&set_text(field, value, index)) else { return };
        self.user_req.sent(id);
        // Show the click at once; the `get` below confirms it or snaps it back.
        let key = if index != 0 { format!("{field}.{index}") } else { field.to_owned() };
        let key = if !self.model.kv.contains_key(&key) && index == 0 { format!("{key}.0") } else { key };
        if let Some(slot) = self.model.kv.get_mut(&key) {
            *slot = value;
        }
        self.send_get(io);
        self.list_read.clear(); // a set may change what the lists show
    }

    /// A verb (`start`, `stop`, `panel`), then a `get`.
    /// ponytail: Caravan's Auto window has no Start / Stop (the Quick bar's sends straight through the bridge), so
    /// only the tests use this.
    #[cfg(test)]
    pub fn command(&mut self, text: &str, io: &mut dyn Io) {
        if !self.connected() {
            return;
        }
        if let Some(id) = io.send(text) {
            self.user_req.sent(id);
            self.send_get(io);
        }
    }

    /// A read with no `get` after it (`lv <id>`).
    pub fn query(&self, text: &str, io: &mut dyn Io) -> bool {
        self.connected() && io.send(text).is_some()
    }

    /// Reads `list <kind>` unless read in the last 2 s. Only the bag lists (17, 19) take a filter 0-4; another filter
    /// is read at once.
    pub fn want_list(&mut self, kind: i32, filter: i32, io: &mut dyn Io) {
        if !self.open || !self.ready {
            return;
        }
        let filterable = kind == list::SELLINV || kind == list::STOREINV;
        let filter = if filterable && (0..=4).contains(&filter) { filter } else { 0 };
        let now = io.now();
        let other_filter = filterable && self.list_filter.get(&kind) != Some(&filter);
        if !other_filter && self.list_read.get(&kind).is_some_and(|&at| now.saturating_sub(at) < REFRESH_MS) {
            return;
        }
        let text = if filter != 0 { format!("list {kind} {filter}") } else { format!("list {kind}") };
        if let Some(id) = io.send(&text) {
            self.list_read.insert(kind, now);
            if filterable {
                self.list_filter.insert(kind, filter);
                self.list_req.insert(id, (kind, filter));
            }
        }
    }

    pub fn want_bag(&mut self, kind: i32, io: &mut dyn Io) {
        if !self.open || !self.ready {
            return;
        }
        let now = io.now();
        if self.bag_read.get(&kind).is_some_and(|&at| now.saturating_sub(at) < REFRESH_MS) {
            return;
        }
        if let Some(id) = io.send(&format!("bag {kind}")) {
            self.bag_read.insert(kind, now);
            self.bag_req.insert(id, kind);
        }
    }

    /// `panel 1` came: the window should close, out of the NPC panel's way.
    pub fn take_close_request(&mut self) -> bool {
        std::mem::take(&mut self.close_request)
    }

    /// A request whose reply someone else reads (Profiles): no `get` after it.
    pub fn send_owned(&self, text: &str, io: &mut dyn Io) -> Option<u16> {
        if self.ready { io.send(text) } else { None }
    }

    /// Every setting may have changed (a profile was loaded): read the whole window again.
    pub fn refresh_all(&mut self, io: &mut dyn Io) {
        self.forget_reads();
        self.send_get(io);
    }

    /// Flips a list row's flag at once (a roster tick); the next read confirms it.
    pub fn toggle_list_flag(&mut self, kind: i32, id: i32) {
        if let Some(row) = self.model.lists.get_mut(&kind).and_then(|rows| rows.iter_mut().find(|row| row.id == id)) {
            row.flag = i32::from(row.flag == 0);
        }
    }
}

// ---- The Log ----

#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    /// "HH:MM:SS", local time.
    pub when: String,
    pub text: String,
    /// A new target: drawn "Fighting <name>" (looked up when drawn, the roster may come later). 0 for a text entry.
    pub mob: i32,
}

const LOG_MAX: usize = 100;

/// Starts, stops, map changes and each new target, newest first, at most 100.
#[derive(Debug, Default)]
pub struct AutoLog {
    entries: Vec<LogEntry>,
    seen: Option<(bool, bool, i32)>,
    epoch: u64,
}

fn now_text() -> String {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    rustnarok_client::lua::local_date("%H:%M:%S", unix)
}

impl AutoLog {
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    fn push(&mut self, text: &str, mob: i32) {
        self.entries.insert(0, LogEntry { when: now_text(), text: text.into(), mob });
        self.entries.truncate(LOG_MAX);
    }

    pub fn add(&mut self, text: &str) {
        self.push(text, 0);
    }

    pub fn reset(&mut self) {
        self.entries.clear();
        self.seen = None;
    }

    /// After each tick: a new session empties the log; then what changed since the last look is logged.
    pub fn observe(&mut self, session: &Session) {
        if session.epoch() != self.epoch {
            self.epoch = session.epoch();
            self.reset();
        }
        if !session.connected() {
            return;
        }
        let running = session.get("running", 0, 0) != 0;
        let mapok = session.get("mapok", 1, 0) != 0;
        let target = session.get("target_mob", 0, 0);
        if let Some((was_running, was_mapok, was_target)) = self.seen {
            if running != was_running {
                self.push(if running { "Auto started" } else { "Auto stopped" }, 0);
            }
            if mapok != was_mapok {
                self.push(if mapok { "Auto can run on this map" } else { "Auto cannot run on this map" }, 0);
            }
            // A new target while running (the target is only read while the window is open).
            if running && target != was_target && target != 0 {
                self.push("", target);
            }
        }
        self.seen = Some((running, mapok, target));
    }
}

// ---- Row locks ----

pub const LOCK_MS: u64 = 3000;

/// Lock keys: Auto Buy slot 0-6 as is; these bases plus the slot for the others.
pub mod lock_key {
    pub const SPECIES: i32 = 1000;
    pub const EXCLUDED: i32 = 2000;
    pub const SELL: i32 = 3000;
    pub const STORE: i32 = 3100;
}

/// A row that sent a set stays locked until the `get` after it is answered, at most 3 s.
#[derive(Debug, Default)]
pub struct RowLocks {
    locks: BTreeMap<i32, (u16, u64)>,
}

impl RowLocks {
    /// `get_id` is `Session::last_get_id` right after the set; 0 (no get went out) locks nothing.
    pub fn lock(&mut self, key: i32, get_id: u16, now: u64) {
        if get_id != 0 {
            self.locks.insert(key, (get_id, now + LOCK_MS));
        }
    }

    /// Read-only: whether `key` is still waiting. `release` drops the ones that aren't.
    pub fn locked(&self, key: i32, waiting: impl Fn(u16) -> bool, now: u64) -> bool {
        self.locks.get(&key).is_some_and(|&(id, until)| now < until && waiting(id))
    }

    pub fn release(&mut self, waiting: impl Fn(u16) -> bool, now: u64) {
        self.locks.retain(|_, &mut (id, until)| now < until && waiting(id));
    }

    pub fn clear(&mut self) {
        self.locks.clear();
    }
}

// ---- Sell Now, learned levels, the Add Items picker ----

const SELL_WAIT_MS: u64 = 5000;
const SELL_MSG_MS: u64 = 10_000;

/// After `set sell_now 1`: wait up to 5 s for the next `sold` reply, then show its text for 10 s. A refusal says
/// nothing here: the banner says why.
#[derive(Debug, Default)]
pub struct SellNow {
    wait: bool,
    seq: i32,
    wait_until: u64,
    msg: String,
    msg_until: u64,
}

impl SellNow {
    pub fn start(&mut self, sold_seq: i32, now: u64) {
        self.seq = sold_seq;
        self.wait = true;
        self.wait_until = now + SELL_WAIT_MS;
        self.msg.clear();
    }

    pub fn tick(&mut self, m: &Model, now: u64) {
        if !self.wait {
            return;
        }
        if m.sold_seq != self.seq {
            self.wait = false;
            self.msg = model::sold_text(m.sold_stacks, m.sold_zeny);
            self.msg_until = now + SELL_MSG_MS;
        } else if now > self.wait_until {
            self.wait = false;
        }
    }

    pub fn waiting(&self) -> bool {
        self.wait
    }

    pub fn text(&self, now: u64) -> &str {
        if now < self.msg_until { &self.msg } else { "" }
    }
}

const LV_RETRY_MS: u64 = 3000;

/// `lv <id>` asks: one skill a request, paced 4 a second (burst 4) to leave the bridge's 20 a second for clicks; a
/// skill is asked again only after 3 s without an answer.
#[derive(Debug)]
pub struct LearnedAsks {
    pacer: RatePacer,
    asked: HashMap<i32, u64>,
}

impl Default for LearnedAsks {
    fn default() -> Self {
        Self { pacer: RatePacer::new(4.0, 4.0), asked: HashMap::new() }
    }
}

impl LearnedAsks {
    /// True: send `lv <skill_id>` now (the ask is recorded).
    pub fn want(&mut self, m: &Model, skill_id: i32, now: u64) -> bool {
        if !m.learned_wanted(skill_id) || self.asked.get(&skill_id).is_some_and(|&at| now.saturating_sub(at) < LV_RETRY_MS) {
            return false;
        }
        if !self.pacer.take(now as f64 / 1000.0) {
            return false;
        }
        self.asked.insert(skill_id, now);
        true
    }

    /// Forgets the asks, keeps the pacer.
    pub fn reset(&mut self) {
        self.asked.clear();
    }
}

/// One row of the Add Items picker: greyed out when already listed or the list is full.
#[derive(Debug, Clone, PartialEq)]
pub struct AddPickRow {
    pub id: i32,
    pub name: String,
    pub listed: bool,
    pub enabled: bool,
}

pub fn add_pick_rows(rows: &[Row], search: &str, used: i32, slots: i32) -> Vec<AddPickRow> {
    let full = used >= slots;
    rows.iter()
        .filter(|row| row.id > 0 && model::name_matches(&row.name, search))
        .map(|row| AddPickRow { id: row.id, name: row.name.clone(), listed: row.flag != 0, enabled: row.flag == 0 && !full })
        .collect()
}

/// The page a segment shows: `current` when one of `values`, else the first (an index kept from another character).
pub fn segment_value(values: &[i32], current: i32) -> i32 {
    if values.is_empty() || values.contains(&current) { current } else { values[0] }
}

// ---- Profiles ----

const PROFILE_MSG_MS: u64 = 5000;
const PROFILE_LIST_LOST_MS: u64 = 6000;
const PROFILE_LIST_RETRY_MS: u64 = 3000;
pub const PROFILE_NAME_MAX: usize = 24;
pub const PROFILE_SLOTS: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Edit {
    #[default]
    None,
    Save,
    Rename,
    ConfirmOverwrite,
    ConfirmDelete,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileView {
    pub used: bool,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileMsg {
    pub text: String,
    pub ok: bool,
}

/// @auto Profiles: five slots read with `profile list`; `profile <op> N [name]` saves, loads, renames or deletes one.
/// Its requests go out with `Session::send_owned` and their replies come back here (tick.rs asks `owns` first), never
/// into the settings model.
#[derive(Debug, Default)]
pub struct Profiles {
    slots: [ProfileView; 5],
    msgs: [(ProfileMsg, u64); 5],
    have: bool,
    unsupported: bool,
    list_failed: bool,
    retry_at: u64,
    list_req: u16,
    list_sent: u64,
    actions: HashMap<u16, (&'static str, i32)>,
    pub edit: Edit,
    pub edit_slot: i32,
    pub name: String,
    epoch: u64,
    open_epoch: u64,
}

impl Profiles {
    pub fn loaded(&self) -> bool {
        self.have
    }

    pub fn unsupported(&self) -> bool {
        self.unsupported
    }

    pub fn slot(&self, n: i32) -> ProfileView {
        if (1..=PROFILE_SLOTS).contains(&n) { self.slots[n as usize - 1].clone() } else { ProfileView::default() }
    }

    /// An action on slot n isn't answered yet.
    pub fn busy(&self, n: i32) -> bool {
        self.actions.values().any(|&(_, slot)| slot == n)
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.chars().take(PROFILE_NAME_MAX).collect();
    }

    /// The result beside slot n, for 5 s.
    pub fn message(&self, n: i32, now: u64) -> Option<&ProfileMsg> {
        let (msg, until) = self.msgs.get((n - 1) as usize).filter(|_| n >= 1)?;
        (!msg.text.is_empty() && now < *until).then_some(msg)
    }

    pub fn hint(&self) -> &'static str {
        if self.unsupported {
            "Profiles need the next server update."
        } else if self.list_failed {
            "Your profiles could not be read right now - trying again."
        } else {
            "Save your whole @auto setup under a name and load it back in one click."
        }
    }

    /// Every tick: asks the list while the window is open and nothing is shown yet, forgets the list when the window
    /// reopens, starts over on a new session, drops pending actions when not connected.
    pub fn tick(&mut self, session: &Session, io: &mut dyn Io) {
        if session.epoch() != self.epoch {
            self.epoch = session.epoch();
            self.reset();
        }
        if session.open_epoch() != self.open_epoch {
            self.open_epoch = session.open_epoch();
            self.forget();
        }
        if !session.connected() {
            self.actions.clear();
            return;
        }
        if self.unsupported || !session.model.open {
            return;
        }
        let now = io.now();
        if self.list_req != 0 && now.saturating_sub(self.list_sent) > PROFILE_LIST_LOST_MS {
            self.list_req = 0; // never answered: ask again
        }
        if !self.have && self.list_req == 0 && now >= self.retry_at {
            self.ask_list(session, io);
        }
    }

    fn can_click(&self, n: i32, session: &Session) -> bool {
        (1..=PROFILE_SLOTS).contains(&n) && self.have && session.connected() && !self.busy(n)
    }

    fn used(&self, n: i32) -> bool {
        self.slot(n).used
    }

    pub fn click_load(&mut self, n: i32, session: &Session, io: &mut dyn Io) {
        if self.can_click(n, session) && self.used(n) {
            self.act("load", n, "", session, io);
        }
    }

    /// A used slot asks to overwrite first.
    pub fn click_save(&mut self, n: i32, session: &Session) {
        if self.can_click(n, session) {
            self.start_edit(if self.used(n) { Edit::ConfirmOverwrite } else { Edit::Save }, n);
        }
    }

    pub fn click_rename(&mut self, n: i32, session: &Session) {
        if self.can_click(n, session) && self.used(n) {
            self.start_edit(Edit::Rename, n);
        }
    }

    /// Asks first.
    pub fn click_delete(&mut self, n: i32, session: &Session) {
        if self.can_click(n, session) && self.used(n) {
            self.start_edit(Edit::ConfirmDelete, n);
        }
    }

    pub fn confirm_yes(&mut self, session: &Session, io: &mut dyn Io) {
        match self.edit {
            Edit::ConfirmOverwrite => self.start_edit(Edit::Save, self.edit_slot),
            Edit::ConfirmDelete => {
                self.act("delete", self.edit_slot, "", session, io);
                self.edit = Edit::None;
            }
            _ => {}
        }
    }

    pub fn confirm_no(&mut self) {
        if matches!(self.edit, Edit::ConfirmOverwrite | Edit::ConfirmDelete) {
            self.edit = Edit::None;
        }
    }

    /// Sends only a name the server accepts.
    pub fn submit_name(&mut self, session: &Session, io: &mut dyn Io) {
        if !matches!(self.edit, Edit::Save | Edit::Rename) || !profile_name_ok(&self.name) {
            return;
        }
        let op = if self.edit == Edit::Save { "save" } else { "rename" };
        let name = self.name.clone();
        self.act(op, self.edit_slot, &name, session, io);
        self.edit = Edit::None;
    }

    pub fn cancel_edit(&mut self) {
        self.edit = Edit::None;
    }

    fn start_edit(&mut self, edit: Edit, n: i32) {
        self.edit = edit;
        self.edit_slot = n;
        self.name = if edit == Edit::Rename { self.slot(n).name } else { String::new() };
    }

    fn ask_list(&mut self, session: &Session, io: &mut dyn Io) {
        if let Some(id) = session.send_owned("profile list", io) {
            self.list_req = id;
            self.list_sent = io.now();
        }
    }

    fn act(&mut self, op: &'static str, n: i32, name: &str, session: &Session, io: &mut dyn Io) {
        let text = if name.is_empty() { format!("profile {op} {n}") } else { format!("profile {op} {n} {name}") };
        match session.send_owned(&text, io) {
            Some(id) => {
                self.actions.insert(id, (op, n));
            }
            None => self.show(n, "Not connected", false, io.now()),
        }
    }

    fn show(&mut self, n: i32, text: &str, ok: bool, now: u64) {
        if (1..=PROFILE_SLOTS).contains(&n) {
            self.msgs[n as usize - 1] = (ProfileMsg { text: text.into(), ok }, now + PROFILE_MSG_MS);
        }
    }

    pub fn owns(&self, req_id: u16) -> bool {
        req_id != 0 && (req_id == self.list_req || self.actions.contains_key(&req_id))
    }

    pub fn on_reply(&mut self, reply: &Reply, session: &mut Session, log: &mut AutoLog, io: &mut dyn Io) {
        let now = io.now();
        if reply.req_id == self.list_req {
            self.list_req = 0;
            match profile_list_reply(&reply.lines) {
                (ProfileListKind::Rows, rows) => {
                    for (view, row) in self.slots.iter_mut().zip(rows) {
                        *view = ProfileView { used: row.used, name: row.name };
                    }
                    self.have = true;
                    self.list_failed = false;
                }
                // An old server: asking again would only spend the request bucket.
                (ProfileListKind::Unsupported, _) => self.unsupported = true,
                // Busy, a database error or unreadable: keep what is shown, ask again later.
                _ => {
                    self.retry_at = now + PROFILE_LIST_RETRY_MS;
                    self.list_failed = !self.have;
                }
            }
            return;
        }
        let Some((op, slot)) = self.actions.remove(&reply.req_id) else { return };
        let Some(result) = reply.lines.iter().find_map(|line| parse_profile_result(line)) else {
            if profile_list_reply(&reply.lines).0 == ProfileListKind::Unsupported {
                self.unsupported = true;
            }
            let busy = model::classify_reply(&reply.lines).kind == ReplyKind::Busy;
            self.show(slot, if busy { "Server busy - try again" } else { "Profiles aren't available on this server yet" }, false, now);
            return;
        };
        if !result.ok {
            self.show(slot, profile_refuse_text(&result.code), false, now);
            return;
        }
        if op == "load" {
            self.show(slot, "Loaded", true, now);
            log.add(&format!("Profile {slot} loaded: {}", self.slot(slot).name));
            session.refresh_all(io); // every setting changed: read the whole window again
        } else {
            let done = match op {
                "save" => "Saved",
                "rename" => "Renamed",
                _ => "Deleted",
            };
            self.show(slot, done, true, now);
            self.ask_list(session, io);
        }
    }

    /// The window reopened: read the list again; what is shown, pending actions and an open edit stay.
    fn forget(&mut self) {
        self.have = false;
        self.list_failed = false;
        self.list_req = 0;
        self.retry_at = 0;
    }

    /// Another character: nothing shown belongs to them.
    fn reset(&mut self) {
        self.forget();
        self.unsupported = false;
        self.actions.clear();
        self.edit = Edit::None;
        self.edit_slot = 0;
        self.name.clear();
        self.slots = Default::default();
        self.msgs = Default::default();
    }
}

#[cfg(test)]
mod tests;
