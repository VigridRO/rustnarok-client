//! The Auto window's model and the pure rules around it (Caravan's `core/ui_model` and `core/protocol`'s row and kv
//! parsers, the parts the Auto window uses): what a reply means, folding replies into the model, and what each tab
//! shows from it. No clock, no socket: `auto_session` drives it.
//!
//! ponytail: the Offline, MVP Hunt and Gacha parts of `ui_model` aren't here: Caravan's Auto window shows Offline and
//! MVP Hunt as "Coming in the next update", and the Gacha is another window.

use std::collections::{BTreeMap, BTreeSet};

const PREFIX: &str = "[vgauto] ";

/// One `list` / `bag` row: `id:name[:flag[:res]]`. `res` is the skill's lowercase resource name (empty when none).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: i32,
    pub name: String,
    pub flag: i32,
    pub res: String,
}

#[cfg(test)]
impl Row {
    pub fn new(id: i32, name: &str, flag: i32) -> Self {
        Self { id, name: name.into(), flag, res: String::new() }
    }
}

/// Server list kinds (rathena-vigrid `src/map/vigrid_auto.hpp` `e_vg_auto_list`).
pub mod list {
    pub const TARGET: i32 = 0;
    pub const GROUND: i32 = 1;
    pub const BUFF: i32 = 2;
    pub const SKILLSLOT: i32 = 3;
    pub const BUFFSLOT: i32 = 4;
    /// Row 0 the HP item, row 1 the SP item.
    pub const POTIONSLOT: i32 = 5;
    pub const ITEMSLOT: i32 = 6;
    /// id = 1-based slot, flag = mob id.
    pub const EXCLUDED: i32 = 7;
    pub const PREPSLOT: i32 = 8;
    /// This map's spawn roster: id = mob id, flag 1 when in the whitelist.
    pub const MAPMOBS: i32 = 9;
    pub const HEALSKILL: i32 = 12;
    pub const SUPPHEALSKILL: i32 = 13;
    pub const SELLSLOT: i32 = 14;
    /// The whole Target Monsters whitelist, every map: id = 1-based slot.
    pub const TARGETMONSTERS: i32 = 15;
    pub const CCSLOT: i32 = 16;
    pub const SELLINV: i32 = 17;
    pub const STORESLOT: i32 = 18;
    pub const STOREINV: i32 = 19;
    pub const APSLOT: i32 = 20;
    pub const APSKILL: i32 = 21;
}

/// `bag <kind>`: IT_HEALING items, and IT_HEALING / IT_USABLE / IT_DELAYCONSUME items.
pub const BAG_POTION: i32 = 0;
pub const BAG_BUFFITEM: i32 = 1;

/// What every tab reads: kv is the last `get` ("fly" -> 1, "skillslot.3" -> 28), lists the last `list <kind>` rows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub kv: BTreeMap<String, i32>,
    pub lists: BTreeMap<i32, Vec<Row>>,
    /// Skill id -> learned level, from `[vgauto] lv <id>=<n>` (absent: never asked).
    pub learned: BTreeMap<i32, i32>,
    /// Learned levels kept from before the window reopened: shown, but asked again.
    pub learned_stale: BTreeSet<i32>,
    /// `bag <kind>` candidates by kind (an empty bag still has an entry).
    pub bags: BTreeMap<i32, Vec<Row>>,
    /// Counts `[vgauto] sold <stacks> <zeny>` replies (Sell Now).
    pub sold_seq: i32,
    pub sold_stacks: i32,
    pub sold_zeny: i32,
    /// The red message under the banner; empty when none.
    pub banner: String,
    pub open: bool,
    /// The last `list` was refused (an NPC dialog is open); the next list that comes in clears it.
    pub lists_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ReplyKind {
    /// Nothing to tell (get / list replies, unknown verbs).
    #[default]
    None,
    Ok,
    Rejected,
    /// An NPC dialog is open.
    RejectedList,
    /// The server's request budget is spent.
    Busy,
    Started,
    StartFailed,
    PanelOpened,
    PanelFailed,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    pub kind: ReplyKind,
    /// Ok / Rejected: the key as the server echoed it.
    pub field: String,
    /// The banner's text, empty when there is nothing to say.
    pub banner: String,
}

/// `[-]digits` that fits an i32 (no `+`, at most 10 digits).
pub fn parse_int(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || digits.len() > 10 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok().and_then(|value| i32::try_from(value).ok())
}

/// A non-empty run of at most 9 digits.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.len() <= 9 && text.bytes().all(|b| b.is_ascii_digit())
}

fn is_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// The `key=int` words of `[vgauto] ...` lines; the last duplicate wins.
pub fn parse_kv<'a>(lines: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, i32> {
    let mut kv = BTreeMap::new();
    for rest in lines.into_iter().filter_map(|line| line.strip_prefix(PREFIX)) {
        for word in rest.split(' ') {
            let Some((key, value)) = word.split_once('=') else { continue };
            if let (true, Some(value)) = (is_key(key), parse_int(value)) {
                kv.insert(key.to_owned(), value);
            }
        }
    }
    kv
}

/// The rows of the lines `[vgauto] <word> <kind> <id>:<name>...` (`list` or `bag`); terminators (`list 3 end 8`) are
/// skipped. A name may hold ':', so only the trailing flag and resource fields are peeled off.
pub fn parse_rows<'a>(lines: impl IntoIterator<Item = &'a str>, word: &str) -> Vec<Row> {
    let head = format!("{PREFIX}{word} ");
    let mut rows = Vec::new();
    for line in lines {
        let Some(rest) = line.strip_prefix(&head) else { continue };
        let Some((_, rest)) = rest.split_once(' ') else { continue };
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() < 2 || !is_number(parts[0]) {
            continue;
        }
        let m = parts.len();
        let mut row = Row { id: parts[0].parse().unwrap_or(0), ..Row::default() };
        if m >= 3 && is_number(parts[m - 1]) {
            row.flag = parts[m - 1].parse().unwrap_or(0);
            row.name = parts[1..m - 1].join(":");
        } else if m >= 4 && is_number(parts[m - 2]) {
            row.flag = parts[m - 2].parse().unwrap_or(0);
            row.res = parts[m - 1].to_owned();
            row.name = parts[1..m - 2].join(":");
        } else {
            row.name = parts[1..].join(":");
        }
        rows.push(row);
    }
    rows
}

/// A leading number like C's strtol: digits, then what follows them.
fn leading_number(text: &str) -> Option<(i64, &str)> {
    let end = text.bytes().take_while(u8::is_ascii_digit).count();
    (end > 0 && end <= 12).then(|| (text[..end].parse().unwrap_or(0), &text[end..]))
}

/// `[vgauto] list <kind> ...` -> kind.
fn list_kind_of(line: &str) -> Option<i32> {
    let (kind, rest) = leading_number(line.strip_prefix("[vgauto] list ")?)?;
    ((rest.is_empty() || rest.starts_with(' ')) && kind <= 1000).then_some(kind as i32)
}

/// `[vgauto] lv <id>=<n>` -> (id, level).
fn parse_lv_line(line: &str) -> Option<(i32, i32)> {
    let (id, rest) = leading_number(line.strip_prefix("[vgauto] lv ")?)?;
    let (level, rest) = leading_number(rest.strip_prefix('=')?)?;
    (rest.is_empty() && (1..=65535).contains(&id) && level <= 1000).then_some((id as i32, level as i32))
}

/// `[vgauto] sold <stacks> <zeny>`.
fn parse_sold_line(line: &str) -> Option<(i32, i32)> {
    let (stacks, rest) = leading_number(line.strip_prefix("[vgauto] sold ")?)?;
    let (zeny, rest) = leading_number(rest.strip_prefix(' ')?)?;
    (rest.is_empty() && stacks <= 100_000 && zeny <= 2_000_000_000).then_some((stacks as i32, zeny as i32))
}

/// Lines that carry no settings: bag rows, the `ok <key>=<v>` echo of a set (it names actions like
/// `target_toggle=1002`), learned levels, sales, Offline, Profiles and warps. The `get` after every set refreshes.
fn is_not_state_line(line: &str) -> bool {
    ["[vgauto] bag ", "[vgauto] ok ", "[vgauto] lv ", "[vgauto] sold ", "[vgauto] offline", "[vgauto] profile ", "[vgauto] warp "]
        .iter()
        .any(|head| line.starts_with(head))
}

/// What one finished reply means: its first line that matters wins.
pub fn classify_reply<S: AsRef<str>>(lines: &[S]) -> Outcome {
    let mut out = Outcome::default();
    for line in lines {
        let Some(body) = line.as_ref().strip_prefix(PREFIX) else { continue };
        if body.starts_with("rejected list") {
            out.kind = ReplyKind::RejectedList;
            out.banner = "Close the NPC dialog first".into();
            return out;
        }
        if let Some(field) = body.strip_prefix("rejected ") {
            out.kind = ReplyKind::Rejected;
            out.field = field.into();
            out.banner = match field {
                "sell_now" => "Can't sell while trading or running a shop".into(),
                // The server refuses ON for a non-VIP.
                "townbuff" | "townsp" => "Town Buff is for VIP players".into(),
                _ => format!("Not accepted: {field}"),
            };
            return out;
        }
        if let Some(echo) = body.strip_prefix("ok ") {
            out.kind = ReplyKind::Ok;
            out.field = echo.split('=').next().unwrap_or_default().into();
            return out;
        }
        let (kind, banner) = match body {
            "busy" => (ReplyKind::Busy, "Too many requests - try again"),
            "started 1" => (ReplyKind::Started, ""),
            "started 0" => (ReplyKind::StartFailed, "Automation could not start here"),
            "panel 1" => (ReplyKind::PanelOpened, ""),
            "panel 0" => (ReplyKind::PanelFailed, "The classic panel could not open - see the game chat"),
            _ => continue,
        };
        out.kind = kind;
        out.banner = banner.into();
        return out;
    }
    out
}

/// The banner a reply raises: only for what the player asked (a `set`, start / stop), never for the window's own
/// re-reads, which the next read retries.
pub fn reply_banner(outcome: &Outcome, user: bool) -> String {
    if user { outcome.banner.clone() } else { String::new() }
}

impl Model {
    /// Folds a reply in: every `key=int` updates kv; each `list <kind>` block replaces `lists[kind]` (an empty one
    /// too). A refused list sets `lists_blocked`, any list block clears it. The banner isn't touched.
    pub fn apply<S: AsRef<str>>(&mut self, lines: &[S]) -> Outcome {
        let mut plain = Vec::new();
        let mut blocks: BTreeMap<i32, Vec<&str>> = BTreeMap::new();
        for line in lines.iter().map(AsRef::as_ref) {
            if let Some((id, level)) = parse_lv_line(line) {
                self.learned.insert(id, level);
                self.learned_stale.remove(&id);
            } else if let Some((stacks, zeny)) = parse_sold_line(line) {
                self.sold_stacks = stacks;
                self.sold_zeny = zeny;
                self.sold_seq += 1;
            } else if let Some(kind) = list_kind_of(line) {
                blocks.entry(kind).or_default().push(line);
            } else if !is_not_state_line(line) {
                plain.push(line);
            }
        }
        self.kv.extend(parse_kv(plain));
        let any_block = !blocks.is_empty();
        for (kind, block) in blocks {
            self.lists.insert(kind, parse_rows(block, "list"));
        }
        let outcome = classify_reply(lines);
        if outcome.kind == ReplyKind::RejectedList {
            self.lists_blocked = true;
        } else if any_block {
            self.lists_blocked = false;
        }
        outcome
    }

    /// The reply to `bag <kind>`: only that kind's rows. An empty reply is an answer and still makes the entry.
    pub fn apply_bag<S: AsRef<str>>(&mut self, kind: i32, lines: &[S]) {
        let head = format!("[vgauto] bag {kind} ");
        self.bags.insert(kind, parse_rows(lines.iter().map(AsRef::as_ref).filter(|line| line.starts_with(&head)), "bag"));
    }

    /// A new character: forget what was read for the last one. `open` and the Sell Now counter stay.
    pub fn reset(&mut self) {
        self.kv.clear();
        self.lists.clear();
        self.learned.clear();
        self.learned_stale.clear();
        self.bags.clear();
        self.lists_blocked = false;
    }

    /// A `get` dump was applied since the last reset (it always carries `running`).
    pub fn loaded(&self) -> bool {
        self.kv.contains_key("running")
    }

    /// kv with a default; `index` 0 reads the plain key, else `field.0` (Auto Buy's slot 0 is dumped that way).
    pub fn get(&self, field: &str, def: i32, index: i32) -> i32 {
        let key = if index != 0 { format!("{field}.{index}") } else { field.to_owned() };
        self.kv.get(&key).or_else(|| if index == 0 { self.kv.get(&format!("{key}.0")) } else { None }).copied().unwrap_or(def)
    }

    pub fn list(&self, kind: i32) -> &[Row] {
        self.lists.get(&kind).map_or(&[], Vec::as_slice)
    }

    /// What a tab shows while a list it needs isn't in: `reading`, or why lists are refused.
    pub fn list_wait_text(&self, reading: &str) -> String {
        if self.lists_blocked { "Close the NPC dialog to load this list.".into() } else { reading.into() }
    }

    /// The Log's status line, from running / mapok / target_mob / target_count.
    pub fn status_line(&self) -> String {
        if !self.loaded() {
            return "Reading...".into();
        }
        let running = self.get("running", 0, 0) != 0;
        let mapok = self.get("mapok", 1, 0) != 0;
        let mob = self.get("target_mob", 0, 0);
        let picked = self.get("target_count", 0, 0);
        let mut line = if !running {
            if mapok { "Stopped".to_owned() } else { "Stopped - Auto cannot run on this map".to_owned() }
        } else if !mapok {
            "Running - waiting, Auto cannot work on this map".to_owned()
        } else if mob != 0 {
            let name = self.mob_name(mob);
            format!("Running - fighting {}", if name.is_empty() { "a monster" } else { &name })
        } else {
            "Running - looking for a target".to_owned()
        };
        if picked > 0 {
            line += &format!("  |  Selected species: {picked}");
        }
        line
    }

    /// Monster `mob_id`'s name from this map's roster (list 9), empty when not on it.
    pub fn mob_name(&self, mob_id: i32) -> String {
        self.list(list::MAPMOBS).iter().find(|row| row.id == mob_id).map(|row| row.name.clone()).unwrap_or_default()
    }

    /// List 7 can't be trusted: not read, or its row count disagrees with `excluded_count`.
    pub fn excluded_pending(&self) -> bool {
        self.count_disagrees(list::EXCLUDED, "excluded_count")
    }

    /// List 15 can't be trusted: not read, or its row count disagrees with `target_count`.
    pub fn targets_pending(&self) -> bool {
        self.count_disagrees(list::TARGETMONSTERS, "target_count")
    }

    fn count_disagrees(&self, kind: i32, field: &str) -> bool {
        match (self.lists.get(&kind), self.kv.get(field)) {
            (Some(rows), Some(&count)) => count as usize != rows.len(),
            _ => true,
        }
    }

    /// The whitelist as "Selected species" shows it, in slot order. List 15 has no mob id, so "on this map" is
    /// matched by name against the roster's ticked rows, each used once.
    pub fn selected_species(&self) -> Vec<SelectedSpecies> {
        let Some(picked) = self.lists.get(&list::TARGETMONSTERS) else { return Vec::new() };
        let roster = self.lists.get(&list::MAPMOBS);
        let mut here: Vec<&str> = roster.map(|rows| rows.iter().filter(|row| row.flag != 0).map(|row| row.name.as_str()).collect()).unwrap_or_default();
        picked
            .iter()
            .filter(|row| row.id > 0)
            .map(|row| {
                let on_map = roster.is_none() || here.iter().position(|&name| name == row.name).map(|at| here.remove(at)).is_some();
                SelectedSpecies { slot: row.id, name: row.name.clone(), on_map }
            })
            .collect()
    }

    /// How many whitelisted species spawn here (roster rows with flag 1); None before the roster is read.
    pub fn selected_on_map(&self) -> Option<usize> {
        self.lists.get(&list::MAPMOBS).map(|rows| rows.iter().filter(|row| row.flag != 0).count())
    }

    pub fn learned_level(&self, skill: i32) -> i32 {
        self.learned.get(&skill).copied().unwrap_or(-1)
    }

    /// The window reopened: the known levels stay, but each is asked again.
    pub fn learned_mark_stale(&mut self) {
        self.learned_stale.extend(self.learned.keys().copied());
    }

    /// Should the Skill tab send `lv <skill>`: never asked, or stale.
    pub fn learned_wanted(&self, skill: i32) -> bool {
        !self.learned.contains_key(&skill) || self.learned_stale.contains(&skill)
    }
}

/// One entry of the Target Monsters whitelist.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedSpecies {
    /// 1-based whitelist slot: `set target_clear 0 <slot>` removes just this one.
    pub slot: i32,
    pub name: String,
    /// False only when this map's roster is read and lacks it.
    pub on_map: bool,
}

/// `set <field> <value>`, plus ` <index>` when index isn't 0.
pub fn set_text(field: &str, value: i32, index: i32) -> String {
    if index != 0 { format!("set {field} {value} {index}") } else { format!("set {field} {value}") }
}

/// "Emergency Escape below": button 0..4 <-> escape_hp 10..50; -1 for anything else.
pub fn escape_hp_for_choice(choice: i32) -> i32 {
    if (0..=4).contains(&choice) { (choice + 1) * 10 } else { -1 }
}

pub fn escape_choice_for_hp(hp: i32) -> i32 {
    if (10..=50).contains(&hp) && hp % 10 == 0 { hp / 10 - 1 } else { -1 }
}

/// A req_id 0 push line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PushKind {
    Other,
    /// `[vgauto] open`: @auto, show the window.
    Open,
    /// `[vgauto] hello ok <name>`: a (new) character's bridge is up.
    HelloOk,
    /// `[vgauto] gacha open[ <machine>]`.
    GachaOpen,
    /// `[vgauto] offline_summary ...`.
    OfflineSummary,
    /// `[vgauto] db open`.
    DbOpen,
}

pub fn push_kind(line: &str) -> PushKind {
    match line {
        "[vgauto] open" => PushKind::Open,
        "[vgauto] db open" => PushKind::DbOpen,
        "[vgauto] gacha open" | "[vgauto] gacha open mvp" => PushKind::GachaOpen,
        _ if line.starts_with("[vgauto] hello ok ") => PushKind::HelloOk,
        _ if line.starts_with("[vgauto] offline_summary ") => PushKind::OfflineSummary,
        _ => PushKind::Other,
    }
}

// ---- Skill tab ----

/// One page of the Skill tab: which fields and lists make up its slots.
#[derive(Debug, PartialEq)]
pub struct SkillPage {
    pub name: &'static str,
    /// The module switch's field; None for Preparation, which rides on Auto Skill.
    pub module: Option<&'static str>,
    /// `skillslot`...: the slot number is the set index (1-based).
    pub slot_field: &'static str,
    /// `skilllv`...: 0 = Auto (follow the learned level).
    pub lv_field: &'static str,
    pub slots: i32,
    /// The `list` of the configured slots (row N-1 = slot N).
    pub slot_list: i32,
    pub pick_a: i32,
    /// A second picker list (ground skills), -1 for none.
    pub pick_b: i32,
    /// Shows [TARGET] / [GROUND].
    pub ground_tag: bool,
    /// The picker marks skills another slot already holds.
    pub mark_used: bool,
    /// Hidden unless the character has a combat profile (Monk family).
    pub needs_profile: bool,
}

pub const SKILL_PAGES: [SkillPage; 5] = [
    SkillPage {
        name: "Attack",
        module: Some("skill"),
        slot_field: "skillslot",
        lv_field: "skilllv",
        slots: 8,
        slot_list: list::SKILLSLOT,
        pick_a: list::TARGET,
        pick_b: list::GROUND,
        ground_tag: true,
        mark_used: true,
        needs_profile: false,
    },
    SkillPage {
        name: "Preparation",
        module: None,
        slot_field: "prepslot",
        lv_field: "preplv",
        slots: 3,
        slot_list: list::PREPSLOT,
        pick_a: list::TARGET,
        pick_b: list::GROUND,
        ground_tag: true,
        mark_used: false,
        needs_profile: true,
    },
    SkillPage {
        name: "Buffs",
        module: Some("buff"),
        slot_field: "buffslot",
        lv_field: "bufflv",
        slots: 16,
        slot_list: list::BUFFSLOT,
        pick_a: list::BUFF,
        pick_b: -1,
        ground_tag: false,
        mark_used: true,
        needs_profile: false,
    },
    SkillPage {
        name: "AP Skill",
        module: Some("ap"),
        slot_field: "apslot",
        lv_field: "aplv",
        slots: 3,
        slot_list: list::APSLOT,
        pick_a: list::APSKILL,
        pick_b: -1,
        ground_tag: false,
        mark_used: false,
        needs_profile: false,
    },
    SkillPage {
        name: "Crowd Control",
        module: Some("cc"),
        slot_field: "ccslot",
        lv_field: "cclv",
        slots: 4,
        slot_list: list::CCSLOT,
        pick_a: list::TARGET,
        pick_b: list::GROUND,
        ground_tag: true,
        mark_used: false,
        needs_profile: false,
    },
];

/// What one skill slot shows: ids and levels from kv (they follow a click at once), names and icons from the slot
/// list, only while its row's id matches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlotView {
    pub slot: i32,
    pub skill_id: i32,
    /// 0 = Auto.
    pub level: i32,
    pub filled: bool,
    /// Filled, but the list isn't re-read yet: "..." and locked.
    pub pending: bool,
    pub unlearned: bool,
    pub ground: bool,
    pub name: String,
    pub res: String,
}

const UNLEARNED: &str = "[Unlearned]";

pub fn slot_view(model: &Model, page: &SkillPage, slot: i32) -> SlotView {
    let mut view = SlotView { slot, ..SlotView::default() };
    if slot < 1 || slot > page.slots {
        return view;
    }
    view.skill_id = model.get(page.slot_field, 0, slot);
    view.level = model.get(page.lv_field, 0, slot);
    view.filled = view.skill_id != 0;
    if !view.filled {
        return view;
    }
    match model.list(page.slot_list).get(slot as usize - 1).filter(|row| row.id == view.skill_id) {
        Some(row) => {
            view.name = row.name.clone();
            view.res = row.res.clone();
            view.ground = row.flag != 0;
            // "[Unlearned] Name" (older servers send the bare tag): keep the name so the player sees what to clear.
            if let Some(rest) = row.name.strip_prefix(UNLEARNED) {
                view.unlearned = true;
                let rest = rest.trim_start_matches(' ');
                view.name = if rest.is_empty() { UNLEARNED.into() } else { rest.into() };
            }
        }
        None => {
            // A click moved kv ahead of the list: wait for the re-read instead of showing the old skill.
            view.pending = true;
            view.name = "...".into();
        }
    }
    view
}

/// The slot (1-based) of `page` that holds `skill`, 0 when none.
pub fn slot_holding(model: &Model, page: &SkillPage, skill: i32) -> i32 {
    if skill <= 0 {
        return 0;
    }
    (1..=page.slots).find(|&slot| model.get(page.slot_field, 0, slot) == skill).unwrap_or(0)
}

/// One row of a skill picker.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PickRow {
    pub id: i32,
    pub name: String,
    pub res: String,
    pub ground: bool,
}

/// Target rows first, then ground rows; an id seen twice or <= 0 is dropped.
pub fn merge_picker(target: &[Row], ground: &[Row]) -> Vec<PickRow> {
    let mut out: Vec<PickRow> = Vec::new();
    for (rows, is_ground) in [(target, false), (ground, true)] {
        for row in rows {
            if row.id > 0 && !out.iter().any(|pick| pick.id == row.id) {
                out.push(PickRow { id: row.id, name: row.name.clone(), res: row.res.clone(), ground: is_ground });
            }
        }
    }
    out
}

/// Case-insensitive (ASCII) substring; an empty filter matches everything.
pub fn name_matches(name: &str, filter: &str) -> bool {
    name.to_ascii_lowercase().contains(&filter.to_ascii_lowercase())
}

/// A client-side token bucket: `burst` tokens refilled at `per_second`. Paces the window's own `lv` asks well inside
/// the server's 20 a second. Times are seconds; a clock that goes back refills nothing.
#[derive(Debug, Clone)]
pub struct RatePacer {
    rate: f64,
    burst: f64,
    tokens: f64,
    last: f64,
    started: bool,
}

impl RatePacer {
    pub fn new(per_second: f64, burst: f64) -> Self {
        Self { rate: per_second, burst, tokens: burst, last: 0.0, started: false }
    }

    pub fn take(&mut self, now: f64) -> bool {
        if !self.started {
            self.started = true;
            self.last = now;
        } else if now > self.last {
            self.tokens = (self.tokens + (now - self.last) * self.rate).min(self.burst);
            self.last = now;
        }
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }

    #[cfg(test)]
    pub fn reset(&mut self) {
        self.tokens = self.burst;
        self.started = false;
    }
}

/// A level a slot may be set to: 0 (Auto) to learned.
pub fn clamp_level(level: i32, learned: i32) -> i32 {
    level.clamp(0, learned.max(0))
}

pub fn level_label(level: i32) -> String {
    if level <= 0 { "Auto".into() } else { format!("Lv {level}") }
}

/// The level picker's lines: Auto, then 1 up to the learned level.
pub fn learned_level_lines(learned: i32) -> Vec<(i32, String)> {
    (0..=learned.max(0)).map(|level| (level, level_label(level))).collect()
}

// ---- Recovery, Items, Loot, Sell & Store ----

/// An item slot (HP / SP potion, a Buff Item): the id from kv, the name from the slot list while its row agrees.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemView {
    pub id: i32,
    pub filled: bool,
    pub pending: bool,
    pub name: String,
}

/// `field` with `index` (0 = the plain field) in kv; its name in row `row` (0-based) of `list_kind`.
pub fn item_view(model: &Model, field: &str, index: i32, list_kind: i32, row: usize) -> ItemView {
    let mut view = ItemView { id: model.get(field, 0, index), ..ItemView::default() };
    view.filled = view.id != 0;
    if !view.filled {
        return view;
    }
    match model.list(list_kind).get(row).filter(|listed| listed.id == view.id) {
        Some(listed) => view.name = listed.name.clone(),
        None => {
            view.pending = true;
            view.name = "...".into();
        }
    }
    view
}

/// The skill a heal-skill field holds; id 0 = Auto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HealView {
    pub id: i32,
    pub name: String,
    /// Empty for Auto, or a skill not in the learned list.
    pub res: String,
}

/// The NPC's HealSkillName (npc/custom/vigrid_auto_ui.txt), for a configured skill that was forgotten.
fn heal_skill_fallback(id: i32) -> Option<&'static str> {
    Some(match id {
        28 => "Heal",
        2051 => "Highness Heal",
        5268 => "Reparatio",
        2043 => "Coluceo Heal",
        5280 => "Dilectio Heal",
        5278 => "Competentia",
        _ => return None,
    })
}

pub fn heal_view(model: &Model, field: &str, list_kind: i32) -> HealView {
    let id = model.get(field, 0, 0);
    if id == 0 {
        return HealView { id, name: "Auto (recommended)".into(), res: String::new() };
    }
    if let Some(row) = model.list(list_kind).iter().find(|row| row.id == id) {
        return HealView { id, name: row.name.clone(), res: row.res.clone() };
    }
    HealView { id, name: heal_skill_fallback(id).map_or_else(|| format!("Skill {id}"), str::to_owned), res: String::new() }
}

/// Auto Pickup's Rarity (S_Pickup): mode 1 All Items, mode 2 with a rate Percentage, else Off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rarity {
    Off = 0,
    All = 1,
    Percent = 2,
}

impl Rarity {
    pub fn of(mode: i32, rate: i32) -> Self {
        match mode {
            1 => Self::All,
            2 if rate > 0 => Self::Percent,
            _ => Self::Off,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::All,
            2 => Self::Percent,
            _ => Self::Off,
        }
    }
}

/// One `set <field> <value>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetOp {
    pub field: &'static str,
    pub value: i32,
}

const fn op(field: &'static str, value: i32) -> SetOp {
    SetOp { field, value }
}

/// What choosing a Rarity sends, in order: Off = rate 0 then mode 2; All = mode 1; Percentage = rate (1..100) then mode 2.
pub fn rarity_ops(rarity: Rarity, percent: i32) -> Vec<SetOp> {
    match rarity {
        Rarity::All => vec![op("pickup_mode", 1)],
        Rarity::Percent => vec![op("pickup_rate", percent.clamp(1, 100)), op("pickup_mode", 2)],
        Rarity::Off => vec![op("pickup_rate", 0), op("pickup_mode", 2)],
    }
}

/// The rate Percentage starts at: the stored one, else 100.
pub fn percent_start(rate: i32) -> i32 {
    if (1..=100).contains(&rate) { rate } else { 100 }
}

/// The nine Loot Types in the NPC's order, with their `pickup_types` bit (IT_*: 1 and 9 are unused).
pub const LOOT_TYPES: [(&str, i32); 9] =
    [("Healing", 0), ("Usable", 2), ("Etc", 3), ("Armor", 4), ("Weapon", 5), ("Card", 6), ("Pet Egg", 7), ("Pet Armor", 8), ("Ammo", 10)];

pub fn loot_on(mask: i32, index: usize) -> bool {
    LOOT_TYPES.get(index).is_some_and(|&(_, bit)| mask & (1 << bit) != 0)
}

/// What toggling Loot Type `index` sends. The legacy mode 0 ignores Loot Types, so it first moves to Rarity Off.
pub fn loot_toggle_ops(mode: i32, mask: i32, index: usize) -> Vec<SetOp> {
    let Some(&(_, bit)) = LOOT_TYPES.get(index) else { return Vec::new() };
    let mut ops = if mode == 0 { rarity_ops(Rarity::Off, 0) } else { Vec::new() };
    ops.push(op("pickup_types", mask ^ (1 << bit)));
    ops
}

/// The weight trigger's buttons 50 / 70 / 80 / 90 <-> sell_pct.
pub fn weight_button(pct: i32) -> i32 {
    match pct {
        50 => 0,
        70 => 1,
        80 => 2,
        90 => 3,
        _ => -1,
    }
}

pub fn weight_for_button(button: i32) -> i32 {
    [50, 70, 80, 90].get(button as usize).copied().filter(|_| button >= 0).unwrap_or(-1)
}

/// Most slots one Sell / Store list can have: a row's lock key is (store ? 100 : 0) + slot.
pub const ITEMLIST_MAX_SLOTS: i32 = 100;

/// Sell and Store lists differ only in these names.
#[derive(Debug)]
pub struct ItemListKind {
    /// `sell` / `store`: the prefix of the _add _remove _enable _disable _clear fields.
    pub word: &'static str,
    pub slot_field: &'static str,
    /// Bit N-1 set = slot N is OFF, slots 1-31; slots 32+ in 31-bit words `selloff2`, `selloff3`, ...
    pub off_field: &'static str,
    pub slots_field: &'static str,
    pub list_kind: i32,
    pub inv_kind: i32,
}

pub const SELL: ItemListKind =
    ItemListKind { word: "sell", slot_field: "sellslot", off_field: "selloff", slots_field: "sell_slots", list_kind: list::SELLSLOT, inv_kind: list::SELLINV };
pub const STORE: ItemListKind = ItemListKind {
    word: "store",
    slot_field: "storeslot",
    off_field: "storeoff",
    slots_field: "store_slots",
    list_kind: list::STORESLOT,
    inv_kind: list::STOREINV,
};

pub fn itemlist_kind(store: bool) -> &'static ItemListKind {
    if store { &STORE } else { &SELL }
}

/// `sell_add`, `store_remove`, ...
pub fn itemlist_field(store: bool, op: &str) -> String {
    format!("{}_{op}", itemlist_kind(store).word)
}

/// One configured entry of the Sell / Store list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemListRow {
    pub slot: i32,
    pub id: i32,
    pub on: bool,
    /// kv and the slot list disagree about the id or ON/OFF: the re-read isn't done.
    pub pending: bool,
    /// The server no longer knows the item.
    pub invalid: bool,
    pub name: String,
}

/// How many slots the list has (30 on a server that doesn't say), at most 100.
pub fn itemlist_slots(model: &Model, store: bool) -> i32 {
    model.get(itemlist_kind(store).slots_field, 30, 0).min(ITEMLIST_MAX_SLOTS)
}

fn itemlist_slot_off(model: &Model, kind: &ItemListKind, slot: i32) -> bool {
    let (word, bit) = ((slot - 1) / 31, (slot - 1) % 31);
    let field = if word == 0 { kind.off_field.to_owned() } else { format!("{}{}", kind.off_field, word + 1) };
    model.get(&field, 0, 0) & (1 << bit) != 0
}

/// Filled slots only, in slot order: kv is the truth for ids and ON/OFF, the list names them and is cross-checked.
pub fn itemlist_rows(model: &Model, store: bool) -> Vec<ItemListRow> {
    let kind = itemlist_kind(store);
    let listed = model.list(kind.list_kind);
    (1..=itemlist_slots(model, store))
        .filter_map(|slot| {
            let id = model.get(kind.slot_field, 0, slot);
            (id > 0).then_some(())?;
            let on = !itemlist_slot_off(model, kind, slot);
            let mut row = ItemListRow { slot, id, on, ..ItemListRow::default() };
            match listed.get(slot as usize - 1).filter(|listed| listed.id == id) {
                Some(listed) => {
                    row.name = listed.name.clone();
                    row.invalid = listed.name == "[Invalid]";
                    row.pending = (listed.flag != 0) != on;
                }
                None => {
                    row.name = "...".into();
                    row.pending = true;
                }
            }
            Some(row)
        })
        .collect()
}

/// Requests sent and not answered yet, so a row can wait for the `get` after its set.
#[derive(Debug, Clone, Default)]
pub struct RequestTracker {
    ids: Vec<u16>,
}

impl RequestTracker {
    pub fn sent(&mut self, id: u16) {
        if id != 0 {
            self.ids.push(id);
        }
    }

    /// A reply came; another id changes nothing.
    pub fn done(&mut self, id: u16) {
        if let Some(at) = self.ids.iter().position(|&waiting| waiting == id) {
            self.ids.remove(at);
        }
    }

    pub fn waiting(&self, id: u16) -> bool {
        id != 0 && self.ids.contains(&id)
    }

    pub fn clear(&mut self) {
        self.ids.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.ids.len()
    }
}

/// 1234567 -> "1,234,567".
pub fn group_digits(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if value < 0 { format!("-{out}") } else { out }
}

pub fn sold_text(stacks: i32, zeny: i32) -> String {
    if stacks <= 0 {
        return "Nothing to sell - no Sell List item in your bag.".into();
    }
    format!("Sold {stacks} item stack(s) for {} zeny.", group_digits(zeny.into()))
}

/// The line beside an Auto Buy row (`price` the Tool Dealer's, 0 = not sold); the amount is capped at 500 as the
/// server does.
pub fn autobuy_hint(price: i32, below: i32, amount: i32) -> String {
    if price <= 0 {
        return "not sold by the Tool Dealer".into();
    }
    if below <= 0 || amount <= 0 {
        return "Off".into();
    }
    let amount = amount.min(500);
    format!("Below {below}, buy {amount} ({}z)", group_digits(i64::from(amount) * i64::from(price)))
}

// ---- Profiles ----

/// One row of `profile list`: `[vgauto] profile slot=<1-5> used=<0|1> saved=<unix> name=<name, may hold spaces>`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileSlot {
    pub slot: i32,
    pub used: bool,
    pub saved: i64,
    pub name: String,
}

pub fn parse_profile_line(line: &str) -> Option<ProfileSlot> {
    let rest = line.strip_prefix("[vgauto] profile slot=")?;
    let (slot, rest) = rest.split_once(" used=")?;
    let (used, rest) = rest.split_once(" saved=")?;
    let (saved, name) = rest.split_once(" name=").or_else(|| rest.strip_suffix(" name=").map(|saved| (saved, "")))?;
    let slot: i32 = slot.parse().ok().filter(|slot| (1..=5).contains(slot))?;
    let used = match used {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    let saved: i64 = saved.parse().ok().filter(|&saved| saved >= 0)?;
    Some(ProfileSlot { slot, used, saved, name: name.into() })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileListKind {
    /// Exactly slots 1-5.
    Rows,
    /// An old server (`[vgauto] unknown profile`): stop asking this session.
    Unsupported,
    /// The request bucket was empty: ask again later.
    Busy,
    Other,
}

pub fn profile_list_reply<S: AsRef<str>>(lines: &[S]) -> (ProfileListKind, Vec<ProfileSlot>) {
    let mut fresh: Vec<Option<ProfileSlot>> = vec![None; 5];
    for line in lines.iter().map(AsRef::as_ref) {
        match line {
            "[vgauto] unknown profile" => return (ProfileListKind::Unsupported, Vec::new()),
            "[vgauto] busy" => return (ProfileListKind::Busy, Vec::new()),
            _ => {}
        }
        if let Some(slot) = parse_profile_line(line) {
            let at = slot.slot as usize - 1;
            if fresh[at].is_some() {
                return (ProfileListKind::Other, Vec::new());
            }
            fresh[at] = Some(slot);
        }
    }
    match fresh.into_iter().collect::<Option<Vec<_>>>() {
        Some(rows) => (ProfileListKind::Rows, rows),
        None => (ProfileListKind::Other, Vec::new()),
    }
}

/// `[vgauto] profile ok <op> slot=N` or `[vgauto] profile refused <code>`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileResult {
    pub ok: bool,
    pub op: String,
    pub slot: i32,
    pub code: String,
}

pub fn parse_profile_result(line: &str) -> Option<ProfileResult> {
    if let Some(rest) = line.strip_prefix("[vgauto] profile ok ") {
        let (op, slot) = rest.split_once(" slot=")?;
        let digits: String = slot.chars().take_while(char::is_ascii_digit).collect();
        if op.is_empty() || op.contains(' ') || digits.is_empty() {
            return None;
        }
        return Some(ProfileResult { ok: true, op: op.into(), slot: digits.parse().ok()?, code: String::new() });
    }
    let code = line.strip_prefix("[vgauto] profile refused ").filter(|code| !code.is_empty())?;
    Some(ProfileResult { code: code.into(), ..ProfileResult::default() })
}

/// A refusal in words, as the @auto chat menu says it.
pub fn profile_refuse_text(code: &str) -> &'static str {
    match code {
        "empty" => "That slot is empty.",
        "hunt" => "Stop the MVP Hunt first.",
        "name" => "Names are 1-24 letters, digits, spaces or - _ . ( ) ' #.",
        "slot" => "No such profile slot.",
        "notloaded" => "Your settings are still loading - try again.",
        _ => "That profile could not be read or saved.",
    }
}

/// The server's name rule: trimmed, 1-24 of letters, digits, space, - _ . ( ) ' #.
pub fn profile_name_ok(name: &str) -> bool {
    let trimmed = name.trim_matches(' ');
    !trimmed.is_empty() && trimmed.len() <= 24 && trimmed.bytes().all(|b| b.is_ascii_alphanumeric() || b" -_.()'#".contains(&b))
}

#[cfg(test)]
mod tests;
