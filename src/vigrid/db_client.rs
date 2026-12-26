//! The Database window's talk with the server (Caravan's `core/db_client`, the DLL's `ui_db.cpp` without the
//! drawing): the once-a-session probe, the search tabs with their 300 ms typing delay and paging, one retry after
//! `busy`, a 15 s timeout, and ids given up on kept for a minute so a late reply is swallowed instead of read as
//! Auto settings. Sequence numbers drop replies to searches the player has moved past. No clock or socket of its
//! own: both come in through `Io`, so it's tested alone.

use std::collections::HashMap;

use super::db_handbook as handbook;
use super::db_model::{self as model, Nav, Page, Row, field};
use super::db_page_view::{Act, ActKind};

pub const DEBOUNCE_MS: u64 = 300;
pub const TIMEOUT_MS: u64 = 15_000;
pub const BUSY_RETRY_MS: u64 = 1000;
pub const CACHE_MS: u64 = 60_000;
pub const DEAD_MS: u64 = 60_000;
/// The tab of monsters, and how far from the player's own level its list goes until they pick the levels.
pub const MONSTERS: usize = 2;
const NEAR: i32 = 10;
/// A list this far on both sides is every monster.
const FAR: i32 = 1000;
pub const CACHE_MAX: usize = 32;
pub const DEAD_MAX: usize = 64;
/// How long a Warp / Hunt result note stays beside its button.
pub const ACT_NOTE_MS: u64 = 4000;

const PROBE: &str = "db search map all 0 x";
const BUSY: &str = "[vgauto] busy";

/// The bridge and the clock, as the client sees them.
pub trait Io {
    /// Sends a request; its id, or None when it can't go out (the bridge isn't up).
    fn send(&mut self, text: &str) -> Option<u16>;
    /// Milliseconds on a steady clock.
    fn now(&self) -> u64;
}

/// A Warp / Hunt result beside its button: green when ok, red otherwise.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActNote {
    pub text: String,
    pub ok: bool,
}

/// The text for a warp refusal's reason.
fn warp_refuse_text(why: &str) -> &'static str {
    match why {
        "dialog" => "Close the NPC dialog first",
        "map" => "Commands are off on this map",
        "permission" => "You can't use @warp",
        "name" | "notfound" => "Can't find that place",
        "nocell" => "No free spot next to that NPC",
        _ => "Can't warp there (see chat)",
    }
}

/// A `warp` / `warpnpc` reply line: Some(Ok) for `ok map=<map>`, Some(Err(why)) for `refused [why]`.
fn warp_reply(line: &str) -> Option<Result<(), &str>> {
    for verb in ["warp", "warpnpc"] {
        let Some(rest) = line.strip_prefix("[vgauto] ").and_then(|rest| rest.strip_prefix(verb)) else { continue };
        if rest == " refused" {
            return Some(Err(""));
        }
        if let Some(why) = rest.strip_prefix(" refused ").filter(|why| !why.is_empty()) {
            return Some(Err(why));
        }
        if rest.strip_prefix(" ok map=").is_some_and(|map| !map.is_empty() && !map.starts_with(' ')) {
            return Some(Ok(()));
        }
    }
    None
}

/// What the reply to an action says: a warp's `warp ok` / `warpnpc ok` is "Warped", `refused <why>` the reason,
/// anything else means the server has no warp verb; a hunt's `ok` / `rejected`.
pub fn act_result(kind: ActKind, lines: &[String]) -> ActNote {
    if kind == ActKind::Pin {
        let ok = lines.iter().any(|line| line.starts_with("[vgauto] ok target_toggle"));
        let refused = lines.iter().any(|line| line.starts_with("[vgauto] rejected target_toggle"));
        let text = if ok {
            "Auto's target list changed"
        } else if refused {
            "Auto's target list is full"
        } else {
            "Vigrid Auto can't take that right now"
        };
        return ActNote { text: text.into(), ok };
    }
    if kind == ActKind::Hunt {
        // The first `[vgauto] ok ...` or `rejected ...` line decides (Caravan's ui_classify_reply).
        let verdict = lines.iter().filter_map(|line| line.strip_prefix("[vgauto] ")).find_map(|body| {
            if body.starts_with("ok ") {
                Some(true)
            } else if body.starts_with("rejected ") {
                Some(false)
            } else {
                None
            }
        });
        return match verdict {
            Some(true) => ActNote { text: "Added to your MVP Hunt".into(), ok: true },
            Some(false) => ActNote { text: "Can't be added right now".into(), ok: false },
            None => ActNote { text: "MVP Hunt didn't answer".into(), ok: false },
        };
    }
    // Either verb's reply is read for either button, as the DLL does.
    match lines.iter().find_map(|line| warp_reply(line)) {
        Some(Ok(())) => ActNote { text: "Warped".into(), ok: true },
        Some(Err(why)) => ActNote { text: warp_refuse_text(why).into(), ok: false },
        None => ActNote { text: "Warp isn't available on this server yet".into(), ok: false },
    }
}

pub struct FilterDef {
    pub label: &'static str,
    pub wire: &'static str,
}

pub struct TabDef {
    pub label: &'static str,
    /// `db search <verb> ...`
    pub verb: &'static str,
    /// The page a row opens: item|mob|npc|map.
    pub page_kind: &'static str,
    /// Grey text in the empty search box.
    pub placeholder: &'static str,
    /// One entry (All) is no filter row.
    pub filters: &'static [FilterDef],
    /// Items and Equipment: item icons on rows.
    pub icons: bool,
}

const fn filter(label: &'static str, wire: &'static str) -> FilterDef {
    FilterDef { label, wire }
}

/// `db search <this> ...`: monsters of some levels, the lowest first.
const BY_LEVEL: &str = "moblv";

/// The five tabs, in the window's order: Items, Equipment, Monsters, NPCs, Maps.
pub const TABS: [TabDef; 5] = [
    TabDef {
        label: "Items",
        verb: "item",
        page_kind: "item",
        placeholder: "Search by name or id",
        filters: &[filter("All", "all"), filter("Usable", "usable"), filter("Etc", "etc"), filter("Card", "card")],
        icons: true,
    },
    TabDef {
        label: "Equipment",
        verb: "equip",
        page_kind: "item",
        placeholder: "Search by name or id",
        filters: &[
            filter("All", "all"),
            filter("Weapon", "weapon"),
            filter("Armor", "armor"),
            filter("Headgear", "headgear"),
            filter("Shadow", "shadow"),
            filter("Costume", "costume"),
            filter("My job only", "myjob"),
        ],
        icons: true,
    },
    TabDef {
        label: "Monsters",
        verb: "mob",
        page_kind: "mob",
        placeholder: "Search by name or id",
        filters: &[filter("All", "all"), filter("MVP", "mvp"), filter("Boss", "boss"), filter("Normal", "normal"), filter("Hell", "hell")],
        icons: false,
    },
    TabDef {
        label: "NPCs",
        verb: "npc",
        page_kind: "npc",
        placeholder: "Search by name",
        filters: &[filter("All", "all"), filter("Shops", "shop")],
        icons: false,
    },
    TabDef { label: "Maps", verb: "map", page_kind: "map", placeholder: "Search by map name", filters: &[filter("All", "all")], icons: false },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Support {
    Unknown,
    Yes,
    No,
}

#[derive(Debug, Clone, Default)]
pub struct TabState {
    /// What the box holds (searched after the delay).
    pub text: String,
    pub filter: usize,
    pub rows: Vec<Row>,
    pub more: bool,
    /// The last page applied.
    pub page: i32,
    /// A reply was applied once.
    pub loaded: bool,
    pub searching: bool,
    /// An error; the tab doesn't search by itself while set.
    pub msg: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Probe,
    Search,
    Page,
    /// One of the Handbook's own pages.
    Guide,
    Action,
}

#[derive(Debug, Clone)]
struct Req {
    kind: Kind,
    tab: usize,
    page: i32,
    seq: u64,
    sent_at: u64,
    retried: bool,
    text: String,
    /// A page's "kind|id"; what of the Handbook; an action's note key.
    key: String,
    act: ActKind,
}

impl Req {
    fn new(kind: Kind, text: String) -> Self {
        Self { kind, tab: 0, page: 0, seq: 0, sent_at: 0, retried: false, text, key: String::new(), act: ActKind::Warp }
    }
}

#[derive(Default, Clone)]
struct TabRun {
    st: TabState,
    /// The latest search; older replies are dropped.
    seq: u64,
    edit_at: u64,
    edit_pending: bool,
    failed_page: i32,
}

fn key_of((kind, id): &(String, String)) -> String {
    format!("{kind}|{id}")
}

/// One of the Handbook's replies: "index", "page <id>", "leveling", "farming" or "rates".
#[derive(Debug, Clone, Default)]
pub struct Guide {
    pub reply: Option<handbook::Reply>,
    /// Why there's none; it's asked for again only by `retry_guide`.
    pub msg: String,
    at: u64,
    loading: bool,
    /// To be asked for again, shown meanwhile.
    stale: bool,
}

/// The numbers in these are the player's own and change; the rest only changes with the text's version.
fn is_live(what: &str) -> bool {
    matches!(what, "leveling" | "me" | "rates" | "farming") || what.starts_with("farm ") || what.starts_with("zeny")
}

pub struct Client {
    ready: bool,
    support: Support,
    probe_sent: bool,
    tab: usize,
    /// The tabs' own searches, then the one search over them all.
    tabs: Vec<TabRun>,
    /// The shown tab's list is on screen.
    pub listing: bool,
    /// Whether the server has the Handbook's own pages, and those read so far.
    handbook: Support,
    guides: HashMap<String, Guide>,
    level: i32,
    /// Whether the server lists monsters by level. Which levels: so far from the player's own, else as typed.
    leveled: Support,
    near: Option<i32>,
    levels: [String; 2],
    /// Waiting: req_id -> request.
    reqs: HashMap<u16, Req>,
    /// Answered `busy` once: the request and when it goes again.
    retries: Vec<(Req, u64)>,
    /// Given up: req_id, when.
    dead: Vec<(u16, u64)>,
    revision: u64,
    nav: Nav,
    /// "kind|id" -> the last reply and when.
    cache: HashMap<String, (Page, u64)>,
    /// "kind|id" -> a name seen for it.
    names: HashMap<String, String>,
    /// The latest page asked for or shown.
    page_seq: u64,
    page_loading: bool,
    page_msg: String,
    page: Page,
    page_key: String,
    /// Action note key -> its last result and when.
    notes: HashMap<String, (ActNote, u64)>,
    /// The clock at the last tick, 0 before one.
    last_tick: u64,
    top_key: String,
    page_top: usize,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            ready: false,
            support: Support::Unknown,
            probe_sent: false,
            tab: 0,
            tabs: vec![TabRun::default(); 2 * TABS.len()],
            listing: true,
            handbook: Support::Unknown,
            guides: HashMap::new(),
            level: 0,
            leveled: Support::Unknown,
            near: Some(NEAR),
            levels: Default::default(),
            reqs: HashMap::new(),
            retries: Vec::new(),
            dead: Vec::new(),
            revision: 1,
            nav: Nav::default(),
            cache: HashMap::new(),
            names: HashMap::new(),
            page_seq: 0,
            page_loading: false,
            page_msg: String::new(),
            page: Page::default(),
            page_key: String::new(),
            notes: HashMap::new(),
            last_tick: 0,
            top_key: String::new(),
            page_top: 0,
        }
    }
}

impl Client {
    fn changed(&mut self) {
        self.revision += 1;
    }

    /// Bumps on every change the window shows.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn support(&self) -> Support {
        self.support
    }

    pub fn tab(&self) -> usize {
        self.tab
    }

    pub fn nav(&self) -> &Nav {
        &self.nav
    }

    pub fn page_loading(&self) -> bool {
        self.page_loading
    }

    /// "" or the current entry's error.
    pub fn page_msg(&self) -> &str {
        &self.page_msg
    }

    /// Every tick: whether the bridge is up. Leaving it fails everything pending with "Not connected".
    pub fn on_bridge_state(&mut self, ready: bool, io: &mut dyn Io) {
        if self.ready && !ready {
            for (id, req) in std::mem::take(&mut self.reqs) {
                self.bury(id, io.now());
                self.fail(&req, "Not connected", io.now());
            }
            for (req, _) in std::mem::take(&mut self.retries) {
                self.fail(&req, "Not connected", io.now());
            }
        }
        self.ready = ready;
    }

    /// `hello ok`: a new character or relog. Everything is forgotten.
    pub fn new_session(&mut self, now: u64) {
        for id in self.reqs.keys().copied().collect::<Vec<_>>() {
            self.bury(id, now);
        }
        self.reqs.clear();
        self.retries.clear();
        self.notes.clear();
        self.top_key.clear();
        self.page_top = 0;
        self.support = Support::Unknown;
        self.probe_sent = false;
        self.tab = 0;
        self.tabs = vec![TabRun::default(); 2 * TABS.len()];
        self.handbook = Support::Unknown;
        self.leveled = Support::Unknown;
        (self.near, self.levels) = (Some(NEAR), Default::default());
        self.guides.clear();
        self.nav.clear();
        self.cache.clear();
        self.names.clear();
        self.page_seq += 1;
        self.page_loading = false;
        self.page_msg.clear();
        self.page = Page::default();
        self.page_key.clear();
        self.changed();
    }

    /// A reply to one of this client's requests: waiting, or given up less than a minute ago (then swallowed). Never a
    /// push (req_id 0).
    pub fn owns(&self, req_id: u16) -> bool {
        req_id != 0 && (self.reqs.contains_key(&req_id) || self.dead.iter().any(|&(id, _)| id == req_id))
    }

    fn bury(&mut self, id: u16, now: u64) {
        self.dead.push((id, now));
        if self.dead.len() > DEAD_MAX {
            self.dead.remove(0);
        }
    }

    fn send(&mut self, mut req: Req, io: &mut dyn Io) -> bool {
        let Some(id) = io.send(&req.text) else {
            self.fail(&req, "Not connected", io.now());
            return false;
        };
        req.sent_at = io.now();
        self.reqs.insert(id, req);
        true
    }

    fn fail(&mut self, req: &Req, msg: &str, now: u64) {
        match req.kind {
            Kind::Action => {
                self.notes.insert(req.key.clone(), (ActNote { text: msg.into(), ok: false }, now));
                self.changed();
            }
            Kind::Page => {
                if req.seq == self.page_seq {
                    self.page_loading = false;
                    self.page_msg = msg.into();
                    self.changed();
                }
            }
            Kind::Guide => {
                let guide = self.guides.entry(req.key.clone()).or_default();
                guide.loading = false;
                if guide.reply.is_some() {
                    // What's there stays; asked for again in a minute.
                    (guide.stale, guide.at) = (false, now);
                } else {
                    guide.msg = msg.into();
                }
                self.changed();
            }
            // A lost probe leaves the support unknown (the button stays).
            Kind::Probe => {}
            Kind::Search => {
                let run = &mut self.tabs[req.tab];
                // A search the player has moved past.
                if req.seq != run.seq {
                    return;
                }
                run.st.searching = false;
                run.st.msg = msg.into();
                run.failed_page = req.page;
                self.changed();
            }
        }
    }

    fn search(&mut self, tab: usize, page: i32, io: &mut dyn Io) {
        let def = &TABS[tab % TABS.len()];
        let levels = (tab == MONSTERS && self.leveled != Support::No).then(|| self.level_range());
        let run = &mut self.tabs[tab];
        run.edit_pending = false;
        run.seq += 1;
        let (verb, text) = match levels {
            Some([low, high]) => (BY_LEVEL, format!("{low}-{high} {}", run.st.text)),
            None => (def.verb, run.st.text.clone()),
        };
        let mut req = Req::new(Kind::Search, model::req_search(verb, def.filters[run.st.filter].wire, page, &text));
        req.tab = tab;
        req.page = page;
        req.seq = run.seq;
        run.st.msg.clear();
        // The old rows stay on screen meanwhile.
        run.st.searching = true;
        self.changed();
        self.send(req, io);
    }

    pub fn on_reply(&mut self, req_id: u16, lines: &[String], now: u64) {
        let Some(mut req) = self.reqs.remove(&req_id) else {
            // Given up on: swallow it, once.
            if let Some(at) = self.dead.iter().position(|&(id, _)| id == req_id) {
                self.dead.remove(at);
            }
            return;
        };
        // `warp` and `mvphunt` are other verbs: their replies say nothing about the Database.
        if req.kind != Kind::Action && model::reply_unsupported(lines) {
            self.support = Support::No;
            self.fail(&req, "This server has no Database yet.", now);
            self.changed();
            return;
        }
        if lines.iter().any(|line| line == BUSY) {
            if req.retried {
                self.fail(&req, "Server busy - try again", now);
            } else {
                req.retried = true;
                self.retries.push((req, now + BUSY_RETRY_MS));
            }
            return;
        }
        if req.kind == Kind::Action {
            let note = act_result(req.act, lines);
            if req.act == ActKind::Pin && note.ok {
                self.retake("zeny");
            }
            self.notes.insert(req.key.clone(), (note, now));
            self.changed();
            return;
        }
        if self.support != Support::Yes {
            self.support = Support::Yes;
            self.changed();
        }
        match req.kind {
            Kind::Search => self.apply_search(&req, lines, now),
            Kind::Page => self.apply_page(&req, lines, now),
            Kind::Guide => self.apply_guide(&req, lines, now),
            _ => {}
        }
    }

    fn apply_search(&mut self, req: &Req, lines: &[String], now: u64) {
        // An older search's reply.
        if req.seq != self.tabs[req.tab].seq {
            return;
        }
        let by_level = req.tab == MONSTERS && self.leveled != Support::No;
        if model::reply_error(lines) {
            // An older server has no list by level: the plain one, at the next tick.
            if by_level && self.leveled == Support::Unknown {
                self.leveled = Support::No;
                self.tabs[req.tab].edit_pending = true;
                return self.changed();
            }
            return self.fail(req, "The server refused that search.", now);
        }
        let search = model::parse_search(lines);
        if by_level {
            self.leveled = Support::Yes;
            // None about the player's level: further from it.
            if let Some(near) = self.near.filter(|near| search.rows.is_empty() && req.page == 0 && *near < FAR) {
                self.near = Some(near * 2);
                self.tabs[req.tab].edit_pending = true;
                return self.changed();
            }
        }
        for row in &search.rows {
            self.names.insert(format!("{}|{}", TABS[req.tab % TABS.len()].page_kind, row.id), row.name.clone());
        }
        let st = &mut self.tabs[req.tab].st;
        if req.page == 0 {
            st.rows = search.rows;
        } else {
            st.rows.extend(search.rows);
        }
        st.more = search.more;
        st.page = req.page;
        st.loaded = true;
        st.searching = false;
        st.msg.clear();
        self.changed();
    }

    fn apply_guide(&mut self, req: &Req, lines: &[String], now: u64) {
        // An older server: `db guide` is no request of its Database, or it has the Handbook but not this page of it.
        if model::reply_error(lines) {
            if req.key == "index" {
                self.handbook = Support::No;
            }
            return self.fail(req, "This server has no guides yet.", now);
        }
        let Some(reply) = handbook::parse(&req.key, lines) else {
            return self.fail(req, "The server could not read that page.", now);
        };
        self.handbook = Support::Yes;
        if let handbook::Reply::Index { version, .. } = &reply {
            let had = match self.guides.get("index").and_then(|guide| guide.reply.as_ref()) {
                Some(handbook::Reply::Index { version, .. }) => Some(*version),
                _ => None,
            };
            if had.is_some_and(|had| had != *version) {
                self.guides.values_mut().for_each(|guide| guide.stale = true);
            }
        }
        self.guides.insert(req.key.clone(), Guide { reply: Some(reply), at: now, ..Guide::default() });
        self.changed();
    }

    /// Whether the server has the Handbook's own pages.
    pub fn handbook(&self) -> Support {
        self.handbook
    }

    /// Asks for one of the Handbook's pages when it isn't here, or is too old. For what's on screen, every tick.
    pub fn want_guide(&mut self, what: &str, io: &mut dyn Io) {
        if !self.ready || self.handbook == Support::No || self.support == Support::No {
            return;
        }
        let now = io.now();
        let guide = self.guides.entry(what.to_owned()).or_default();
        let old = guide.stale || (is_live(what) && now >= guide.at + CACHE_MS);
        if guide.loading || !guide.msg.is_empty() || (guide.reply.is_some() && !old) {
            return;
        }
        guide.loading = true;
        let mut req = Req::new(Kind::Guide, format!("db guide {what}"));
        req.key = what.to_owned();
        self.send(req, io);
    }

    /// Every page read whose name starts so is asked for again; what it said stays until then.
    pub fn retake(&mut self, what: &str) {
        self.guides.iter_mut().filter(|(own, _)| own.starts_with(what)).for_each(|(_, guide)| guide.stale = true);
        self.changed();
    }

    /// The page is being read again.
    pub fn retaking(&self, what: &str) -> bool {
        self.guides.get(what).is_some_and(|guide| guide.stale || guide.loading)
    }

    pub fn guide(&self, what: &str) -> Option<&Guide> {
        self.guides.get(what)
    }

    /// After an error: `want_guide` asks again.
    pub fn retry_guides(&mut self) {
        self.guides.values_mut().for_each(|guide| guide.msg.clear());
        self.changed();
    }

    /// The window opened: the text may have a new version.
    pub fn check_guides(&mut self) {
        if let Some(index) = self.guides.get_mut("index") {
            index.stale = true;
        }
        self.retry_guides();
    }

    /// The player's base level: the pages read for another one are asked for again.
    pub fn set_level(&mut self, level: i32) {
        if level != self.level {
            self.level = level;
            self.tabs[MONSTERS].edit_pending |= self.near.is_some() && self.tabs[MONSTERS].st.loaded;
            self.guides.iter_mut().filter(|(what, _)| is_live(what)).for_each(|(_, guide)| guide.stale = true);
            self.changed();
        }
    }

    pub fn level(&self) -> i32 {
        self.level
    }

    /// The one search over every tab, after the typing delay; an empty text finds nothing.
    pub fn search_all(&mut self, text: &str, now: u64) {
        for run in &mut self.tabs[TABS.len()..] {
            if run.st.text == text {
                continue;
            }
            run.st.text = text.to_owned();
            run.edit_at = now;
            run.edit_pending = !text.trim().is_empty() && handbook::level_query(text).is_none();
            if !run.edit_pending {
                // What's on its way is for a text that's gone.
                run.seq += 1;
                run.st = TabState { text: text.to_owned(), ..TabState::default() };
            }
        }
        self.changed();
    }

    /// What the search over every tab found in `tab`.
    pub fn found(&self, tab: usize) -> &TabState {
        &self.tabs[TABS.len() + tab].st
    }

    /// The text of the search over every tab.
    pub fn found_text(&self) -> &str {
        &self.found(0).text
    }

    /// The search over every tab hasn't heard from `tab` yet.
    pub fn found_waits(&self, tab: usize) -> bool {
        let run = &self.tabs[TABS.len() + tab];
        run.edit_pending || run.st.searching
    }

    /// Closes the open page and its history.
    pub fn leave_page(&mut self) {
        self.nav.clear();
        self.page_seq += 1;
        self.page_loading = false;
        self.page_msg.clear();
        self.changed();
    }

    fn apply_page(&mut self, req: &Req, lines: &[String], now: u64) {
        let page = model::parse_page(lines);
        if model::reply_error(lines) || page.kind.is_empty() {
            return self.fail(req, "The server could not read that entry.", now);
        }
        if page.kind != "none" {
            // The head names the entry: field 1, or a map page's field 0.
            let name = field(&page.head, if page.kind == "map" { 0 } else { 1 });
            if !name.is_empty() {
                self.names.insert(req.key.clone(), name.to_owned());
            }
        }
        // Cached even when the player has moved on: going back shows it at once.
        self.cache.insert(req.key.clone(), (page.clone(), now));
        if self.cache.len() > CACHE_MAX
            && let Some(oldest) = self.cache.iter().min_by_key(|(_, (_, at))| *at).map(|(key, _)| key.clone())
        {
            self.cache.remove(&oldest);
        }
        if req.seq == self.page_seq {
            self.page = page;
            self.page_key = req.key.clone();
            self.page_loading = false;
            self.page_msg.clear();
        }
        self.changed();
    }

    fn show_current(&mut self, io: &mut dyn Io) {
        // A reply on its way is no longer shown.
        self.page_seq += 1;
        self.page_msg.clear();
        self.page_loading = false;
        self.changed();
        if self.nav.crumbs().is_empty() {
            return;
        }
        let entry = self.nav.current();
        let key = key_of(&entry);
        if let Some((page, at)) = self.cache.get(&key)
            && io.now() < at + CACHE_MS
        {
            self.page = page.clone();
            self.page_key = key;
            return;
        }
        let id = model::atoi(&entry.1);
        let text = match entry.0.as_str() {
            "item" => model::req_item(id),
            "mob" => model::req_mob(id),
            "npc" => model::req_npc(id),
            _ => model::req_map(&entry.1),
        };
        let mut req = Req::new(Kind::Page, text);
        req.seq = self.page_seq;
        req.key = key;
        self.page_loading = true;
        self.send(req, io);
    }

    /// Opens (kind, id): kind item|mob|npc|map; `name` for the breadcrumb ("" keeps a known one). Nothing for an empty
    /// id. A page read less than a minute ago is shown without asking.
    pub fn go(&mut self, kind: &str, id: &str, name: &str, io: &mut dyn Io) {
        if id.is_empty() {
            return;
        }
        if !name.is_empty() {
            self.names.insert(format!("{kind}|{id}"), name.to_owned());
        }
        self.nav.open(kind, id);
        self.show_current(io);
    }

    /// One step back; nothing at the first entry.
    pub fn back(&mut self, io: &mut dyn Io) {
        if self.nav.back() {
            self.show_current(io);
        }
    }

    /// Back to `crumbs()[index]`.
    pub fn crumb(&mut self, index: usize, io: &mut dyn Io) {
        let count = self.nav.crumbs().len();
        // The current entry, or none.
        if index + 1 >= count {
            return;
        }
        for _ in index + 1..count {
            self.nav.back();
        }
        self.show_current(io);
    }

    pub fn retry_page(&mut self, io: &mut dyn Io) {
        self.show_current(io);
    }

    /// A name seen for the entry (search row, link, page head), else its id.
    pub fn name_of(&self, entry: &(String, String)) -> String {
        self.names.get(&key_of(entry)).cloned().unwrap_or_else(|| entry.1.clone())
    }

    /// The current entry's page (kind "none" for `db none`); None while loading, on an error, with no history, or
    /// when the stored page is another entry's.
    pub fn page(&self) -> Option<&Page> {
        let shown = !self.page_loading && self.page_msg.is_empty() && !self.nav.crumbs().is_empty() && self.page_key == key_of(&self.nav.current());
        shown.then_some(&self.page)
    }

    /// Every tick: the probe (once a session, while the bridge is up, window open or not), the shown tab's due
    /// search, busy retries, timeouts, the dead ids' expiry.
    pub fn tick(&mut self, window_shown: bool, io: &mut dyn Io) {
        let now = io.now();
        // A note counts down only while the window is shown.
        if !window_shown && self.last_tick != 0 {
            for (_, at) in self.notes.values_mut() {
                *at += now - self.last_tick;
            }
        }
        self.last_tick = now;
        self.dead.retain(|&(_, at)| now < at + DEAD_MS);
        if !self.ready {
            return;
        }
        if !self.probe_sent {
            self.probe_sent = self.send(Req::new(Kind::Probe, PROBE.into()), io);
        }
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.retries).into_iter().partition(|&(_, at)| now >= at);
        self.retries = waiting;
        for (req, _) in due {
            // A new req_id.
            self.send(req, io);
        }
        let late: Vec<u16> = self.reqs.iter().filter(|(_, req)| now >= req.sent_at + TIMEOUT_MS).map(|(&id, _)| id).collect();
        for id in late {
            let req = self.reqs.remove(&id).unwrap();
            self.bury(id, now);
            self.fail(&req, "No answer from the server - try again", now);
        }
        if window_shown {
            // One after the other, so five at once don't meet the server's request limit.
            let all = TABS.len()..self.tabs.len();
            if !self.tabs[all.clone()].iter().any(|run| run.st.searching)
                && let Some(tab) = all.into_iter().find(|&tab| self.tabs[tab].edit_pending && now >= self.tabs[tab].edit_at + DEBOUNCE_MS)
            {
                self.search(tab, 0, io);
            }
        }
        if window_shown && self.listing {
            let run = &self.tabs[self.tab];
            if run.edit_pending {
                if now >= run.edit_at + DEBOUNCE_MS {
                    self.search(self.tab, 0, io);
                }
            } else if !run.st.loaded && !run.st.searching && run.st.msg.is_empty() {
                self.search(self.tab, 0, io);
            }
        }
    }

    /// The shown tab; its first look searches page 0.
    pub fn set_tab(&mut self, tab: usize) {
        if tab < TABS.len() && tab != self.tab {
            self.tab = tab;
            self.changed();
        }
    }

    pub fn tab_state(&self, tab: usize) -> &TabState {
        &self.tabs[tab.min(self.tabs.len() - 1)].st
    }

    /// The shown tab's box changed: searched 300 ms after the last edit.
    pub fn edit_text(&mut self, text: &str, now: u64) {
        let run = &mut self.tabs[self.tab];
        if text == run.st.text {
            return;
        }
        run.st.text = text.to_owned();
        run.edit_at = now;
        run.edit_pending = true;
        // A name is looked for among all of them, until the player says which levels.
        if self.tab == MONSTERS && !text.is_empty() {
            self.near = None;
        }
        self.changed();
    }

    /// The shown tab's list is of what was asked for before; the new one is on its way.
    pub fn waits(&self) -> bool {
        self.tabs[self.tab].edit_pending
    }

    /// Whether the player can pick the monsters' levels here.
    pub fn picks_levels(&self) -> bool {
        self.leveled != Support::No
    }

    /// The list is of the levels about the player's own.
    pub fn near(&self) -> bool {
        self.picks_levels() && self.near.is_some()
    }

    /// The lowest and the highest level listed.
    fn level_range(&self) -> [i32; 2] {
        match self.near {
            Some(near) => [(self.level - near).max(1), self.level + near],
            None => {
                let [low, high] = [0, 1].map(|end: usize| self.levels[end].parse::<i32>().ok());
                let [low, high] = [low.unwrap_or(0), high.unwrap_or(99_999)];
                [low.min(high), high.max(low)]
            }
        }
    }

    /// What the two level boxes hold; "" = no limit.
    pub fn levels(&self) -> [String; 2] {
        if self.near.is_some_and(|near| near >= FAR) {
            Default::default()
        } else if self.near.is_some() {
            self.level_range().map(|level| level.to_string())
        } else {
            self.levels.clone()
        }
    }

    /// One of the level boxes changed: searched after the delay.
    pub fn edit_level(&mut self, end: usize, text: &str, now: u64) {
        let mut levels = self.levels();
        text.clone_into(&mut levels[end.min(1)]);
        self.pick_levels(None, levels, now);
    }

    /// The monsters about the player's level, or all of them.
    pub fn list_near(&mut self, near: bool, now: u64) {
        self.pick_levels(near.then_some(NEAR), Default::default(), now.saturating_sub(DEBOUNCE_MS));
    }

    fn pick_levels(&mut self, near: Option<i32>, levels: [String; 2], now: u64) {
        if self.near != near || self.levels != levels {
            (self.near, self.levels) = (near, levels);
            let run = &mut self.tabs[MONSTERS];
            (run.edit_at, run.edit_pending) = (now, true);
            self.changed();
        }
    }

    /// The shown tab's filter: page 0 at once; nothing when unchanged.
    pub fn set_filter(&mut self, filter: usize, io: &mut dyn Io) {
        let run = &mut self.tabs[self.tab];
        if filter >= TABS[self.tab].filters.len() || filter == run.st.filter {
            return;
        }
        run.st.filter = filter;
        if self.tab == MONSTERS {
            self.near = self.near.map(|_| NEAR);
        }
        self.search(self.tab, 0, io);
    }

    /// The next page, or page 0 while an edit waits for its delay.
    pub fn more(&mut self, io: &mut dyn Io) {
        let run = &self.tabs[self.tab];
        if run.edit_pending {
            self.search(self.tab, 0, io);
        } else if run.st.more && !run.st.searching {
            self.search(self.tab, run.st.page + 1, io);
        }
    }

    /// Again after an error: the page that failed, or page 0 while an edit waits.
    pub fn retry_search(&mut self, io: &mut dyn Io) {
        let run = &self.tabs[self.tab];
        let page = if run.edit_pending { 0 } else { run.failed_page };
        self.search(self.tab, page, io);
    }

    /// Sends a row's action. Nothing when it's disabled or its key already has one out (the player clicked twice, or
    /// two rows warp to one map).
    pub fn act(&mut self, act: &Act, io: &mut dyn Io) {
        if !act.enabled || self.act_busy(&act.key) {
            return;
        }
        let mut req = Req::new(Kind::Action, act.command.clone());
        req.act = act.kind;
        req.key = act.key.clone();
        // The old result goes; "Warping..." shows instead.
        self.notes.remove(&act.key);
        self.changed();
        self.send(req, io);
    }

    pub fn act_busy(&self, key: &str) -> bool {
        let busy = |req: &Req| req.kind == Kind::Action && req.key == key;
        self.reqs.values().any(busy) || self.retries.iter().any(|(req, _)| busy(req))
    }

    /// The key's last result; empty once it has been up 4 s while the window was shown.
    pub fn act_note(&self, key: &str, now: u64) -> ActNote {
        match self.notes.get(key) {
            Some((note, at)) if now < at + ACT_NOTE_MS => note.clone(),
            _ => ActNote::default(),
        }
    }

    /// The page's scroll (first row shown) for the current entry; 0 for another entry.
    pub fn page_top(&self) -> usize {
        if self.top_key == key_of(&self.nav.current()) { self.page_top } else { 0 }
    }

    pub fn set_page_top(&mut self, top: usize) {
        self.top_key = key_of(&self.nav.current());
        self.page_top = top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records every sent text with its id; the clock starts at 1000.
    struct Fake {
        now: u64,
        next_id: u16,
        sent: Vec<(u16, String)>,
    }

    impl Fake {
        fn new() -> Self {
            Self { now: 1000, next_id: 1, sent: Vec::new() }
        }

        fn count(&self, text: &str) -> usize {
            self.sent.iter().filter(|(_, sent)| sent == text).count()
        }

        fn last_id(&self, text: &str) -> u16 {
            self.sent.iter().rev().find(|(_, sent)| sent == text).map_or(0, |&(id, _)| id)
        }
    }

    impl Io for Fake {
        fn send(&mut self, text: &str) -> Option<u16> {
            self.sent.push((self.next_id, text.to_owned()));
            self.next_id += 1;
            Some(self.next_id - 1)
        }

        fn now(&self) -> u64 {
            self.now
        }
    }

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    fn ready() -> (Fake, Client) {
        let mut fake = Fake::new();
        let mut client = Client::default();
        client.on_bridge_state(true, &mut fake);
        (fake, client)
    }

    fn reply(c: &mut Client, f: &Fake, text: &str, reply: &[&str]) {
        c.on_reply(f.last_id(text), &lines(reply), f.now);
    }

    #[test]
    fn probes_once_a_session() {
        let (mut f, mut c) = ready();
        // Even with the window closed.
        c.tick(false, &mut f);
        c.tick(false, &mut f);
        assert_eq!(f.count(PROBE), 1);
        c.new_session(f.now);
        c.tick(false, &mut f);
        assert_eq!(f.count(PROBE), 2);
        let (mut f, mut c) = ready();
        c.tick(false, &mut f);
        assert_eq!(c.support(), Support::Unknown);
        reply(&mut c, &f, PROBE, &["[vgauto] unknown db"]);
        assert_eq!(c.support(), Support::No);
        let (mut f, mut c) = ready();
        c.tick(false, &mut f);
        reply(&mut c, &f, PROBE, &["[vgauto] db more 0"]);
        assert_eq!(c.support(), Support::Yes);
    }

    #[test]
    fn first_look_searches_page_zero() {
        let (mut f, mut c) = ready();
        c.set_tab(0);
        c.tick(true, &mut f);
        // Empty text: a trailing space.
        assert_eq!(f.count("db search item all 0 "), 1);
        reply(&mut c, &f, "db search item all 0 ", &["[vgauto] db row 607|Yggdrasil Berry|Healing", "[vgauto] db more 1"]);
        assert!(c.tab_state(0).loaded && c.tab_state(0).rows.len() == 1 && c.tab_state(0).more);
        c.set_tab(2);
        c.tick(true, &mut f);
        c.set_tab(0);
        c.tick(true, &mut f);
        // Coming back doesn't search again.
        assert_eq!(f.count("db search item all 0 "), 1);
    }

    #[test]
    fn typing_searches_after_the_delay() {
        let (mut f, mut c) = ready();
        c.set_tab(2);
        c.tick(true, &mut f);
        c.edit_text("bap", f.now);
        f.now += 299;
        c.tick(true, &mut f);
        assert_eq!(f.count("db search moblv all 0 0-99999 bap"), 0);
        f.now += 1;
        c.tick(true, &mut f);
        assert_eq!(f.count("db search moblv all 0 0-99999 bap"), 1);
    }

    #[test]
    fn a_filter_searches_at_once() {
        let (mut f, mut c) = ready();
        c.set_tab(1);
        c.tick(true, &mut f);
        c.set_filter(6, &mut f);
        assert_eq!(f.count("db search equip myjob 0 "), 1);
        c.set_filter(6, &mut f);
        assert_eq!(f.count("db search equip myjob 0 "), 1);
    }

    #[test]
    fn monsters_are_listed_by_level() {
        let (mut f, mut c) = ready();
        c.set_level(80);
        c.set_tab(MONSTERS);
        c.tick(true, &mut f);
        // None there: twice as far.
        reply(&mut c, &f, "db search moblv all 0 70-90 ", &["[vgauto] db more 0"]);
        assert!(!c.tab_state(MONSTERS).loaded);
        c.tick(true, &mut f);
        reply(&mut c, &f, "db search moblv all 0 60-100 ", &["[vgauto] db row 1143|Marionette|Lv 90", "[vgauto] db more 0"]);
        assert_eq!((c.levels(), c.tab_state(MONSTERS).rows.len()), (["60".into(), "100".into()], 1));
        // The player's own levels, then a name with them.
        c.edit_level(0, "85", f.now);
        c.edit_text("doll", f.now);
        f.now += DEBOUNCE_MS;
        c.tick(true, &mut f);
        assert_eq!(f.count("db search moblv all 0 85-100 doll"), 1);
        // A name alone is looked for in every level.
        c.edit_text("", f.now);
        c.list_near(true, f.now);
        c.edit_text("poring", f.now);
        f.now += DEBOUNCE_MS;
        c.tick(true, &mut f);
        assert_eq!((c.near(), c.levels()), (false, Default::default()));
        assert_eq!(f.count("db search moblv all 0 0-99999 poring"), 1);
    }

    #[test]
    fn an_older_server_lists_monsters_its_way() {
        let (mut f, mut c) = ready();
        c.set_tab(MONSTERS);
        c.tick(true, &mut f);
        let asked = f.last_id("db search moblv all 0 1-10 ");
        c.on_reply(asked, &lines(&["[vgauto] usage db search <item|equip|mob|npc|map> <filter> <page> <text...>"]), f.now);
        assert!(!c.picks_levels() && !c.near() && c.tab_state(MONSTERS).msg.is_empty());
        c.tick(true, &mut f);
        reply(&mut c, &f, "db search mob all 0 ", &["[vgauto] db row 1002|Poring|Lv 1", "[vgauto] db more 0"]);
        assert_eq!(c.tab_state(MONSTERS).rows.len(), 1);
    }

    #[test]
    fn a_stale_search_reply_is_dropped() {
        let (mut f, mut c) = ready();
        c.tick(true, &mut f);
        let first = f.last_id("db search item all 0 ");
        c.set_filter(3, &mut f);
        c.on_reply(first, &lines(&["[vgauto] db row 607|Yggdrasil Berry|Healing", "[vgauto] db more 0"]), f.now);
        assert!(c.tab_state(0).rows.is_empty() && c.tab_state(0).searching);
        reply(&mut c, &f, "db search item card 0 ", &["[vgauto] db row 4001|Poring Card|Card", "[vgauto] db more 0"]);
        assert!(c.tab_state(0).rows.len() == 1 && c.tab_state(0).rows[0].id == "4001");
    }

    #[test]
    fn more_appends_or_starts_over_after_an_edit() {
        let (mut f, mut c) = ready();
        c.set_tab(4);
        c.tick(true, &mut f);
        reply(&mut c, &f, "db search map all 0 ", &["[vgauto] db row prontera|prontera|", "[vgauto] db more 1"]);
        c.more(&mut f);
        reply(&mut c, &f, "db search map all 1 ", &["[vgauto] db row payon|payon|", "[vgauto] db more 0"]);
        let st = c.tab_state(4);
        assert!(st.rows.len() == 2 && !st.more && st.page == 1);
        let (mut f, mut c) = ready();
        c.set_tab(4);
        c.tick(true, &mut f);
        reply(&mut c, &f, "db search map all 0 ", &["[vgauto] db row prontera|prontera|", "[vgauto] db more 1"]);
        c.edit_text("pay", f.now);
        c.more(&mut f);
        assert!(f.count("db search map all 0 pay") == 1 && f.count("db search map all 1 pay") == 0);
    }

    #[test]
    fn busy_retries_once_then_gives_up() {
        let (mut f, mut c) = ready();
        c.tick(true, &mut f);
        reply(&mut c, &f, "db search item all 0 ", &["[vgauto] busy"]);
        f.now += 999;
        c.tick(true, &mut f);
        assert_eq!(f.count("db search item all 0 "), 1);
        f.now += 1;
        c.tick(true, &mut f);
        // A new req_id.
        assert_eq!(f.count("db search item all 0 "), 2);
        reply(&mut c, &f, "db search item all 0 ", &["[vgauto] busy"]);
        assert!(c.tab_state(0).msg == "Server busy - try again" && !c.tab_state(0).searching);
    }

    #[test]
    fn a_late_reply_after_the_timeout_is_swallowed() {
        let (mut f, mut c) = ready();
        c.tick(true, &mut f);
        let id = f.last_id("db search item all 0 ");
        f.now += 15_000;
        c.tick(true, &mut f);
        assert_eq!(c.tab_state(0).msg, "No answer from the server - try again");
        assert!(c.owns(id));
        c.on_reply(id, &lines(&["[vgauto] db row 607|Yggdrasil Berry|Healing", "[vgauto] db more 0"]), f.now);
        assert!(c.tab_state(0).rows.is_empty());
        f.now += 60_000;
        c.tick(true, &mut f);
        // The bridge may hand the id out again.
        assert!(!c.owns(id));
    }

    #[test]
    fn the_bridge_going_down_fails_what_waits() {
        let (mut f, mut c) = ready();
        c.tick(true, &mut f);
        c.on_bridge_state(false, &mut f);
        assert!(c.tab_state(0).msg == "Not connected" && !c.tab_state(0).searching);
        c.on_bridge_state(true, &mut f);
        f.now += 1000;
        c.tick(true, &mut f);
        // A tab with a message waits for Try again.
        assert_eq!(f.count("db search item all 0 "), 1);
        c.retry_search(&mut f);
        assert_eq!(f.count("db search item all 0 "), 2);
    }

    #[test]
    fn a_usage_reply_is_a_search_error() {
        let (mut f, mut c) = ready();
        c.tick(true, &mut f);
        reply(&mut c, &f, "db search item all 0 ", &["[vgauto] usage db search <tab> <filter> <page> <text>"]);
        assert_eq!(c.tab_state(0).msg, "The server refused that search.");
    }

    const ITEM_607: &[&str] = &["[vgauto] db item 607|Yggdrasil Berry|Healing|0|30|0|0|0|0|2"];

    #[test]
    fn go_asks_and_shows_the_page() {
        let (mut f, mut c) = ready();
        c.go("item", "607", "Yggdrasil Berry", &mut f);
        assert!(f.count("db item 607") == 1 && c.page_loading() && c.page().is_none());
        reply(&mut c, &f, "db item 607", ITEM_607);
        assert!(!c.page_loading() && c.page().is_some_and(|page| page.kind == "item"));
    }

    #[test]
    fn the_cache_serves_for_a_minute() {
        let (mut f, mut c) = ready();
        c.go("item", "607", "", &mut f);
        reply(&mut c, &f, "db item 607", ITEM_607);
        c.go("mob", "1039", "Baphomet", &mut f);
        c.back(&mut f);
        assert!(f.count("db item 607") == 1 && c.page().is_some());
        f.now += 60_000;
        c.go("mob", "1039", "", &mut f);
        c.back(&mut f);
        assert_eq!(f.count("db item 607"), 2);
    }

    #[test]
    fn a_reply_for_an_earlier_entry_is_not_shown() {
        let (mut f, mut c) = ready();
        c.go("item", "607", "", &mut f);
        let first = f.last_id("db item 607");
        c.go("mob", "1039", "", &mut f);
        c.on_reply(first, &lines(ITEM_607), f.now);
        assert!(c.page().is_none() && c.page_loading());
        // The item page was cached by its late reply: shown at once.
        c.back(&mut f);
        assert!(c.page().is_some_and(|page| page.kind == "item"));
    }

    #[test]
    fn none_and_unreadable_pages() {
        let (mut f, mut c) = ready();
        c.go("item", "1", "", &mut f);
        reply(&mut c, &f, "db item 1", &["[vgauto] db none"]);
        assert!(c.page().is_some_and(|page| page.kind == "none"));
        c.go("map", "x", "", &mut f);
        reply(&mut c, &f, "db map x", &["[vgauto] usage db map <mapname>"]);
        assert!(c.page().is_none() && c.page_msg() == "The server could not read that entry.");
        c.retry_page(&mut f);
        assert_eq!(f.count("db map x"), 2);
    }

    #[test]
    fn crumbs_and_names() {
        let (mut f, mut c) = ready();
        c.go("item", "607", "Yggdrasil Berry", &mut f);
        c.go("mob", "1039", "", &mut f);
        c.go("map", "prt_maze03", "", &mut f);
        // No name seen yet: the id.
        assert_eq!(c.name_of(&("mob".into(), "1039".into())), "1039");
        c.crumb(0, &mut f);
        assert_eq!(c.nav().current(), ("item".into(), "607".into()));
        assert_eq!(c.nav().crumbs().len(), 1);
        assert_eq!(c.name_of(&c.nav().current()), "Yggdrasil Berry");
    }

    #[test]
    fn a_new_session_forgets_everything() {
        let (mut f, mut c) = ready();
        c.set_tab(3);
        c.tick(true, &mut f);
        c.edit_text("kafra", f.now);
        c.go("item", "607", "", &mut f);
        reply(&mut c, &f, "db item 607", ITEM_607);
        c.new_session(f.now);
        assert!(c.tab() == 0 && c.tab_state(3).text.is_empty() && c.nav().crumbs().is_empty());
        assert!(c.support() == Support::Unknown && c.page().is_none());
        c.go("item", "607", "", &mut f);
        // The cache went too.
        assert_eq!(f.count("db item 607"), 2);
    }

    fn warp_here(map: &str) -> Act {
        Act { kind: ActKind::Warp, label: "Warp here".into(), command: format!("warp {map}"), key: format!("map:{map}"), enabled: true, ..Act::default() }
    }

    fn hunt_here(row: i32, enabled: bool) -> Act {
        Act { kind: ActKind::Hunt, label: "Hunt here".into(), command: format!("mvphunt tick {row} 1"), key: format!("hunt:{row}"), enabled, ..Act::default() }
    }

    #[test]
    fn an_act_sends_once_per_key() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        assert_eq!(f.count("warp prontera"), 1);
        assert!(c.act_busy("map:prontera") && !c.act_busy("map:geffen"));
        c.act(&warp_here("prontera"), &mut f);
        assert_eq!(f.count("warp prontera"), 1);
    }

    #[test]
    fn a_warp_notes_its_result_for_4_seconds() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        reply(&mut c, &f, "warp prontera", &["[vgauto] warp ok map=prontera"]);
        assert_eq!(c.act_note("map:prontera", f.now), ActNote { text: "Warped".into(), ok: true });
        assert!(!c.act_busy("map:prontera"));
        assert_eq!(c.act_note("map:prontera", f.now + 3999).text, "Warped");
        assert_eq!(c.act_note("map:prontera", f.now + 4001).text, "");
    }

    #[test]
    fn reads_warp_and_hunt_results() {
        let note = |kind, line: &str| act_result(kind, &lines(&[line]));
        assert_eq!(note(ActKind::Warp, "[vgauto] warp refused map"), ActNote { text: "Commands are off on this map".into(), ok: false });
        assert_eq!(note(ActKind::WarpNpc, "[vgauto] warpnpc refused nocell").text, "No free spot next to that NPC");
        assert_eq!(note(ActKind::Warp, "[vgauto] warp refused").text, "Can't warp there (see chat)");
        assert_eq!(note(ActKind::Warp, "[vgauto] unknown warp").text, "Warp isn't available on this server yet");
        assert_eq!(note(ActKind::WarpNpc, "[vgauto] warpnpc ok map=prontera x=150 y=180"), ActNote { text: "Warped".into(), ok: true });
        assert_eq!(note(ActKind::Pin, "[vgauto] ok target_toggle=1884"), ActNote { text: "Auto's target list changed".into(), ok: true });
        assert_eq!(note(ActKind::Pin, "[vgauto] rejected target_toggle").text, "Auto's target list is full");
        assert!(!note(ActKind::Pin, "[vgauto] busy").ok);
        assert_eq!(note(ActKind::Hunt, "[vgauto] ok tick"), ActNote { text: "Added to your MVP Hunt".into(), ok: true });
        assert_eq!(note(ActKind::Hunt, "[vgauto] rejected tick"), ActNote { text: "Can't be added right now".into(), ok: false });
        assert_eq!(act_result(ActKind::Hunt, &[]), ActNote { text: "MVP Hunt didn't answer".into(), ok: false });
    }

    #[test]
    fn an_act_retries_busy_once() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        reply(&mut c, &f, "warp prontera", &["[vgauto] busy"]);
        // Waiting for its retry.
        assert!(c.act_busy("map:prontera"));
        f.now += 1000;
        c.tick(false, &mut f);
        assert_eq!(f.count("warp prontera"), 2);
        reply(&mut c, &f, "warp prontera", &["[vgauto] busy"]);
        assert_eq!(c.act_note("map:prontera", f.now), ActNote { text: "Server busy - try again".into(), ok: false });
        assert!(!c.act_busy("map:prontera"));
    }

    #[test]
    fn a_late_act_reply_is_swallowed() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        let id = f.last_id("warp prontera");
        f.now += 15_000;
        c.tick(false, &mut f);
        assert_eq!(c.act_note("map:prontera", f.now).text, "No answer from the server - try again");
        assert!(c.owns(id));
        c.on_reply(id, &lines(&["[vgauto] warp ok map=prontera"]), f.now);
        assert_eq!(c.act_note("map:prontera", f.now).text, "No answer from the server - try again");
    }

    #[test]
    fn a_disabled_act_sends_nothing() {
        let (mut f, mut c) = ready();
        c.act(&hunt_here(2, false), &mut f);
        assert!(f.sent.is_empty() && !c.act_busy("hunt:2"));
        c.act(&hunt_here(2, true), &mut f);
        assert_eq!(f.count("mvphunt tick 2 1"), 1);
    }

    #[test]
    fn a_new_session_forgets_acts() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        c.act(&warp_here("geffen"), &mut f);
        reply(&mut c, &f, "warp geffen", &["[vgauto] warp ok map=geffen"]);
        c.new_session(f.now);
        assert!(!c.act_busy("map:prontera"));
        assert!(c.act_note("map:geffen", f.now).text.is_empty());
    }

    #[test]
    fn a_note_waits_while_the_window_is_closed() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        reply(&mut c, &f, "warp prontera", &["[vgauto] warp ok map=prontera"]);
        c.tick(true, &mut f);
        f.now += 1000;
        c.tick(true, &mut f);
        // 6 s with no window.
        f.now += 6000;
        c.tick(false, &mut f);
        c.tick(true, &mut f);
        assert_eq!(c.act_note("map:prontera", f.now).text, "Warped");
        f.now += 2999;
        c.tick(true, &mut f);
        assert_eq!(c.act_note("map:prontera", f.now).text, "Warped");
        f.now += 2;
        c.tick(true, &mut f);
        assert!(c.act_note("map:prontera", f.now).text.is_empty());
    }

    #[test]
    fn keeps_the_page_scroll_for_its_entry() {
        let (mut f, mut c) = ready();
        c.go("item", "501", "Red Potion", &mut f);
        assert_eq!(c.page_top(), 0);
        c.set_page_top(5);
        assert_eq!(c.page_top(), 5);
        c.go("item", "502", "Orange Potion", &mut f);
        assert_eq!(c.page_top(), 0);
        c.new_session(f.now);
        assert_eq!(c.page_top(), 0);
    }

    #[test]
    fn an_action_reply_never_marks_unsupported() {
        let (mut f, mut c) = ready();
        c.act(&warp_here("prontera"), &mut f);
        reply(&mut c, &f, "warp prontera", &["[vgauto] unknown db"]);
        assert_eq!(c.support(), Support::Unknown);
        assert_eq!(c.act_note("map:prontera", f.now).text, "Warp isn't available on this server yet");
    }

    #[test]
    fn an_older_server_has_no_handbook() {
        let (mut f, mut c) = ready();
        c.want_guide("index", &mut f);
        c.want_guide("index", &mut f);
        assert_eq!(f.count("db guide index"), 1);
        reply(&mut c, &f, "db guide index", &["[vgauto] usage db <search|item|mob|npc|map>"]);
        assert_eq!((c.handbook(), c.support()), (Support::No, Support::Yes));
        c.want_guide("leveling", &mut f);
        assert_eq!(f.count("db guide leveling"), 0);
    }

    #[test]
    fn guides_are_read_again_for_a_new_version_level_or_minute() {
        let (mut f, mut c) = ready();
        let ask = |c: &mut Client, f: &mut Fake, what: &str| c.want_guide(what, f);
        for (what, line) in [("index", "gver 1"), ("page a", "ghead a|A|"), ("leveling", "gband 1|30|")] {
            ask(&mut c, &mut f, what);
            reply(&mut c, &f, &format!("db guide {what}"), &[&format!("[vgauto] db {line}")]);
        }
        f.now += CACHE_MS;
        ask(&mut c, &mut f, "page a");
        ask(&mut c, &mut f, "leveling");
        assert_eq!((f.count("db guide page a"), f.count("db guide leveling")), (1, 2));
        // The old one is shown meanwhile.
        assert!(c.guide("leveling").unwrap().reply.is_some());
        reply(&mut c, &f, "db guide leveling", &["[vgauto] db gband 1|30|"]);
        c.set_level(50);
        ask(&mut c, &mut f, "leveling");
        assert_eq!(f.count("db guide leveling"), 3);
        c.check_guides();
        ask(&mut c, &mut f, "index");
        reply(&mut c, &f, "db guide index", &["[vgauto] db gver 2"]);
        ask(&mut c, &mut f, "page a");
        assert_eq!(f.count("db guide page a"), 2);
    }

    #[test]
    fn a_guide_that_fails_waits_for_a_retry() {
        let (mut f, mut c) = ready();
        c.want_guide("rates", &mut f);
        reply(&mut c, &f, "db guide rates", &["[vgauto] db none"]);
        c.want_guide("rates", &mut f);
        assert_eq!((f.count("db guide rates"), c.guide("rates").unwrap().msg.is_empty()), (1, false));
        c.retry_guides();
        c.want_guide("rates", &mut f);
        assert_eq!(f.count("db guide rates"), 2);
    }

    #[test]
    fn a_page_an_older_handbook_lacks_leaves_the_rest() {
        let (mut f, mut c) = ready();
        c.want_guide("index", &mut f);
        c.want_guide("me", &mut f);
        reply(&mut c, &f, "db guide index", &["[vgauto] db gver 1"]);
        reply(&mut c, &f, "db guide me", &["[vgauto] usage db guide <index|page|leveling>"]);
        assert_eq!((c.handbook(), c.guide("me").unwrap().msg.is_empty()), (Support::Yes, false));
    }

    #[test]
    fn the_one_search_asks_tab_by_tab() {
        let (mut f, mut c) = ready();
        c.listing = false;
        c.search_all("poring", f.now);
        f.now += DEBOUNCE_MS;
        c.tick(true, &mut f);
        c.tick(true, &mut f);
        assert_eq!((f.count("db search item all 0 poring"), f.count("db search equip all 0 poring")), (1, 0));
        reply(&mut c, &f, "db search item all 0 poring", &["[vgauto] db row 741|Poring Doll|Etc", "[vgauto] db more 0"]);
        c.tick(true, &mut f);
        assert_eq!((c.found(0).rows.len(), f.count("db search equip all 0 poring")), (1, 1));
        c.search_all("", f.now);
        reply(&mut c, &f, "db search equip all 0 poring", &["[vgauto] db row 5|X|y"]);
        assert!(c.found(0).rows.is_empty() && c.found(1).rows.is_empty());
        // The tab's own list is another search.
        assert_eq!(c.tab_state(0).text, "");
    }
}
