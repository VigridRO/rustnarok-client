//! A Database page as the flat list of rows the window draws below the head: the sections, strings and order of the
//! DLL's `ui_db_pages.cpp`, as Caravan's `core/db_page_view`. The window only places these rows.

use super::db_model::{Page, field, sells_title, thousands};
use super::text_wrap::wrap_px;

/// The DLL's text sizes, in its px: the page's regular and small fonts. The measure tells them apart.
pub const FONT_SIZE: i32 = 16;
pub const FONT_SMALL: i32 = 14;
/// The description box's padding: its text is this far in from each side, and wrapped to leave the room.
pub const DESC_PAD_X: i32 = 8;
pub const DESC_PAD_Y: i32 = 6;
/// The monster's stat grid: two rows of three cells, each the bold value over its small label, 4 px apart.
pub const STATS_CELL: i32 = FONT_SIZE + FONT_SMALL + 8;
pub const STATS_GAP: i32 = 4;

/// How tall the row of an NPC's place is.
pub const LOCATION: i32 = 164;

const DOT: &str = " · ";
const TIMES: &str = "×";
const FOOTNOTE: &str = "Base chance. VIP, Bubble Gum and gear bonuses not included.";
/// Where the server tells the viewer's whole own chance.
const OWN_FOOTNOTE: &str = "Your own chance now: server rates, level, VIP, gear and boosts. Base: the drop table's own.";
const MVP_LABEL: &str = "MVP reward - only the first winning roll is given";

/// The width of a text in the page's font of `size` (FONT_SIZE or FONT_SMALL), as the window draws it.
pub type Measure<'a> = &'a dyn Fn(&str, i32) -> i32;

/// What a link opens; kind "" is no link.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Link {
    pub kind: String,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum ActKind {
    #[default]
    Warp,
    WarpNpc,
    Hunt,
    /// A monster on or off Vigrid Auto's target list.
    Pin,
}

/// A button on a row: what it sends and where its result note goes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Act {
    pub kind: ActKind,
    /// "Warp here" | "Warp to NPC" | "Warp" | "Hunt here".
    pub label: String,
    /// "warp <map>" | "warpnpc <id>" | "mvphunt tick <row> 1".
    pub command: String,
    pub tooltip: String,
    /// The note's key: "map:<map>" | "npc:<id>" | "hunt:<row>".
    pub key: String,
    pub enabled: bool,
}

/// Title: a section heading. Text: regular. Note, Footnote, Mvp: small (grey, grey, gold). The description box runs
/// from DescTop to DescEnd: Desc lines, DescRule (a separator), Gap (an empty line) and DescStats (the item's stats).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum RowKind {
    Title,
    #[default]
    Text,
    Desc,
    DescRule,
    Gap,
    Note,
    Footnote,
    Mvp,
    Entry,
    /// An NPC's place, with its map (`roomy`): the link is its map, `info` its cell.
    Location,
    Stats,
    DescTop,
    DescStats,
    DescEnd,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewRow {
    pub kind: RowKind,
    /// Title, Text, Desc, Note, Footnote, Mvp; Entry: the link's label.
    pub text: String,
    /// Entry: what `text` opens.
    pub link: Link,
    /// Entry: the item id of a 24 px icon, 0 none.
    pub icon: u32,
    /// Entry line 1: grey text after the label (a rate).
    pub info: String,
    /// Entry line 1: right-aligned grey text (a price).
    pub right: String,
    /// Entry line 1, right-aligned, at most 2.
    pub acts: Vec<Act>,
    /// Entry line 2: grey text.
    pub sub: String,
    /// Entry line 2: a link (Sold by: the NPC's map), then `place_info` ("x,y").
    pub place: Link,
    pub place_info: String,
    /// Stats: (label, value) x 6.
    pub stats: Vec<(String, String)>,
    /// A wrapped text's last line: the spacing after the paragraph follows it.
    pub last: bool,
    /// Entry: the map with the most of a monster.
    pub best: bool,
    /// Entry: as tall as one with two lines (`roomy`).
    pub tall: bool,
}

impl Default for ViewRow {
    fn default() -> Self {
        Self {
            kind: RowKind::Text,
            text: String::new(),
            link: Link::default(),
            icon: 0,
            info: String::new(),
            right: String::new(),
            acts: Vec::new(),
            sub: String::new(),
            place: Link::default(),
            place_info: String::new(),
            stats: Vec::new(),
            last: true,
            best: false,
            tall: false,
        }
    }
}

impl ViewRow {
    fn marker(kind: RowKind) -> Self {
        Self { kind, ..Self::default() }
    }

    fn entry(kind: &str, id: &str, name: &str) -> Self {
        Self { kind: RowKind::Entry, text: name.into(), link: Link { kind: kind.into(), id: id.into(), name: name.into() }, ..Self::default() }
    }

    /// An entry with a second line.
    pub fn two_lines(&self) -> bool {
        !self.sub.is_empty() || !self.place.kind.is_empty()
    }
}

type Fields = Vec<String>;

/// "respawn 2h"; a board-slot MVP (empty respawn) is spawned by its map's script.
fn respawn_words(time: &str) -> String {
    if time.is_empty() { "respawn set by the map's script".into() } else { format!("respawn {time}") }
}

fn has(page: &Page, tag: &str) -> bool {
    page.lines.iter().any(|(t, _)| t == tag)
}

/// The fields of every `tag` line, in the server's order.
fn lines_of<'a>(page: &'a Page, tag: &'a str) -> impl Iterator<Item = &'a Fields> + 'a {
    page.lines.iter().filter(move |(t, _)| t == tag).map(|(_, fields)| fields)
}

fn number(text: &str) -> u32 {
    super::db_model::atoi(text).max(0) as u32
}

fn font_size(kind: RowKind) -> i32 {
    match kind {
        RowKind::Note | RowKind::Footnote | RowKind::Mvp | RowKind::DescStats => FONT_SMALL,
        _ => FONT_SIZE,
    }
}

struct Builder<'a> {
    rows: Vec<ViewRow>,
    measure: Measure<'a>,
}

impl Builder<'_> {
    fn title(&mut self, text: &str) {
        self.rows.push(ViewRow { kind: RowKind::Title, text: text.into(), ..ViewRow::default() });
    }

    /// One row of `kind` per line of `text` wrapped to `width` in its font; only the last carries the spacing.
    fn wrapped(&mut self, kind: RowKind, text: &str, width: i32) {
        let size = font_size(kind);
        let measure = self.measure;
        let mut lines = wrap_px(text, width, &|piece| measure(piece, size));
        if lines.is_empty() {
            lines.push(String::new());
        }
        let count = lines.len();
        for (i, line) in lines.into_iter().enumerate() {
            self.rows.push(ViewRow { kind, text: line, last: i + 1 == count, ..ViewRow::default() });
        }
    }

    fn marker(&mut self, kind: RowKind) {
        self.rows.push(ViewRow::marker(kind));
    }
}

/// What a warp button says under the pointer where the server wouldn't let the player in.
pub const NO_WARP: &str = "This map can't be warped to: walk in";

impl Act {
    /// A warp the server says this player can't make is off. One that says nothing lets them try.
    pub fn allowed(self, can: bool) -> Self {
        if can { self } else { Self { enabled: false, tooltip: NO_WARP.into(), ..self } }
    }
}

fn warp_npc(npc: &str, label: &str) -> Act {
    Act {
        kind: ActKind::WarpNpc,
        label: label.into(),
        command: format!("warpnpc {npc}"),
        tooltip: "Warp next to this NPC".into(),
        key: format!("npc:{npc}"),
        enabled: true,
    }
}

/// "ATK 180 · Weight 250 · Req. Lv 48" from the item head: zero stats left out, but Weight shown as sent (only an
/// empty one is left out).
fn item_stats(head: &[String]) -> String {
    let mut parts = Vec::new();
    for (label, i, skip_zero) in [("ATK", 5, true), ("MATK", 6, true), ("DEF", 7, true), ("Slots", 3, true), ("Weight", 4, false), ("Req. Lv", 8, true)] {
        let value = field(head, i);
        if value.is_empty() || (skip_zero && value.bytes().all(|byte| byte == b'0' || byte == b'.')) {
            continue;
        }
        parts.push(format!("{label} {}", thousands(value)));
    }
    parts.join(DOT)
}

/// The drop table's own chance and the viewer's whole one, of a `drop` or `loot` line; empty from a server without them
/// and for an MVP's rewards.
pub fn own_rate(fields: &[String]) -> [&str; 2] {
    [field(fields, 5), field(fields, 6)]
}

fn footnote(page: &Page, tag: &str) -> &'static str {
    if lines_of(page, tag).any(|fields| !own_rate(fields)[1].is_empty()) { OWN_FOOTNOTE } else { FOOTNOTE }
}

/// A `drop` (item page) or `loot` (mob page) row: the rate, then the viewer's own chance.
fn drop_entry(kind: &str, fields: &[String], icon: bool) -> ViewRow {
    let mut row = ViewRow::entry(kind, field(fields, 0), field(fields, 1));
    let [base, own] = own_rate(fields);
    row.info = if own.is_empty() { field(fields, 2) } else { own }.into();
    if !own.is_empty() {
        row.sub = format!("Base {base}");
    } else if !field(fields, 3).is_empty() {
        row.sub = format!("For you: {}", field(fields, 3));
    }
    if icon {
        row.icon = number(field(fields, 0));
    }
    row
}

fn item_rows(b: &mut Builder, page: &Page, description: &[String], width: i32) {
    // The client's description, then the stats, in a box drawn even when both are empty.
    let inside = width - 2 * DESC_PAD_X;
    b.marker(RowKind::DescTop);
    for line in description {
        if super::db_model::is_separator_line(line) {
            b.marker(RowKind::DescRule);
        } else if line.is_empty() {
            b.marker(RowKind::Gap);
        } else {
            b.wrapped(RowKind::Desc, line, inside);
        }
    }
    let stats = item_stats(&page.head);
    if !stats.is_empty() {
        b.wrapped(RowKind::DescStats, &stats, inside);
    }
    b.marker(RowKind::DescEnd);

    let mut any = false;
    if has(page, "drop") {
        b.title("Dropped by");
        for fields in lines_of(page, "drop") {
            b.rows.push(drop_entry("mob", fields, false));
            if field(fields, 4) == "1" {
                b.wrapped(RowKind::Mvp, MVP_LABEL, width);
            }
        }
    }
    if has(page, "mapdrop") {
        b.title("Map drops");
        for fields in lines_of(page, "mapdrop") {
            let mut row = ViewRow::entry("map", field(fields, 0), field(fields, 0));
            row.text = field(fields, 1).into();
            row.info = field(fields, 2).into();
            b.rows.push(row);
        }
    }
    if has(page, "drop") || has(page, "mapdrop") {
        let words = footnote(page, "drop");
        let maps = if words == OWN_FOOTNOTE && has(page, "mapdrop") { " A map's own drops: base chance." } else { "" };
        b.wrapped(RowKind::Footnote, &format!("{words}{maps}"), width);
        any = true;
    }
    if has(page, "shop") {
        b.title("Sold by");
        for fields in lines_of(page, "shop") {
            let mut row = ViewRow::entry("npc", field(fields, 0), field(fields, 1));
            row.right = field(fields, 6).into();
            if field(fields, 5) == "1" {
                row.place = Link { kind: "map".into(), id: field(fields, 2).into(), name: field(fields, 2).into() };
                row.place_info = format!("{},{}", field(fields, 3), field(fields, 4));
                row.acts.push(warp_npc(field(fields, 0), "Warp").allowed(field(fields, 7) != "0"));
            } else {
                row.sub = "Opened from another NPC".into();
            }
            b.rows.push(row);
        }
        any = true;
    }
    if has(page, "box") {
        b.title("In boxes");
        for fields in lines_of(page, "box") {
            let mut row = ViewRow::entry("item", field(fields, 0), field(fields, 1));
            row.icon = number(field(fields, 0));
            b.rows.push(row);
        }
        any = true;
    }
    if has(page, "craft") {
        b.title("Made by");
        for fields in lines_of(page, "craft") {
            b.wrapped(RowKind::Text, &format!("- {}", field(fields, 0)), width);
        }
        any = true;
    }
    if !any {
        b.title("How to get it");
        b.wrapped(RowKind::Note, "No source listed.", width);
    }
}

fn mob_rows(b: &mut Builder, page: &Page, width: i32) {
    let labels = ["Level", "HP", "Base EXP", "Job EXP", "DEF", "MDEF"];
    let stats = labels.iter().enumerate().map(|(i, label)| (label.to_string(), thousands(field(&page.head, i + 2)))).collect();
    b.rows.push(ViewRow { kind: RowKind::Stats, stats, ..ViewRow::default() });

    let vip = lines_of(page, "vip").any(|fields| field(fields, 0) == "1");
    b.title("Where to find");
    for fields in lines_of(page, "where") {
        let map = field(fields, 0);
        let count = super::db_model::atoi(field(fields, 1));
        let hunt_row = if field(fields, 3).is_empty() { -1 } else { super::db_model::atoi(field(fields, 3)) };
        let mut row = ViewRow::entry("map", map, map);
        row.sub = format!("{count} {}{DOT}{}", if count == 1 { "spawn" } else { "spawns" }, respawn_words(field(fields, 2)));
        row.acts.push(super::db_handbook::warp_to(map).allowed(field(fields, 4) != "0"));
        if hunt_row >= 0 {
            row.acts.push(Act {
                kind: ActKind::Hunt,
                label: "Hunt here".into(),
                command: format!("mvphunt tick {hunt_row} 1"),
                tooltip: if vip { String::new() } else { "VIP only".into() },
                key: format!("hunt:{hunt_row}"),
                enabled: vip,
            });
        }
        b.rows.push(row);
    }
    let counts: Vec<i32> = lines_of(page, "where").map(|fields| super::db_model::atoi(field(fields, 1))).collect();
    let most = counts.iter().copied().max().unwrap_or(0);
    // Said only where one map has more than every other.
    if counts.len() > 1
        && counts.iter().filter(|&&count| count == most).count() == 1
        && let Some(at) = counts.iter().position(|&count| count == most)
    {
        let first = b.rows.len() - counts.len();
        b.rows[first + at].best = true;
    }
    if !has(page, "where") {
        b.wrapped(RowKind::Note, "No permanent spawn.", width);
    }

    if let Some(hell) = lines_of(page, "hell").next() {
        b.title("Hell");
        b.wrapped(RowKind::Text, "On a Hell map this MVP is a Hell boss:", width);
        let note = format!(
            "{} HP bars of {} HP{DOT}DEF {}{DOT}MDEF {}{DOT}{}",
            thousands(field(hell, 0)),
            thousands(field(hell, 1)),
            thousands(field(hell, 2)),
            thousands(field(hell, 3)),
            respawn_words(field(hell, 4))
        );
        b.wrapped(RowKind::Note, &note, width);
    }

    b.title("Drops");
    let loot: Vec<&Fields> = lines_of(page, "loot").collect();
    let is_mvp = |fields: &Fields| field(fields, 4) == "1";
    for fields in loot.iter().filter(|fields| !is_mvp(fields)) {
        b.rows.push(drop_entry("item", fields, true));
    }
    if loot.iter().any(|fields| is_mvp(fields)) {
        b.wrapped(RowKind::Mvp, MVP_LABEL, width);
        for fields in loot.iter().filter(|fields| is_mvp(fields)) {
            b.rows.push(drop_entry("item", fields, true));
        }
    }
    if loot.is_empty() {
        b.wrapped(RowKind::Note, "No drops.", width);
    } else {
        b.wrapped(RowKind::Footnote, footnote(page, "loot"), width);
    }
}

fn npc_rows(b: &mut Builder, page: &Page, width: i32) {
    let head = &page.head;
    if field(head, 5) == "1" {
        b.wrapped(RowKind::Text, "Location:", width);
        let mut row = ViewRow::entry("map", field(head, 2), field(head, 2));
        row.info = format!("{},{}", field(head, 3), field(head, 4));
        row.acts.push(warp_npc(field(head, 0), "Warp to NPC").allowed(field(head, 7) != "0"));
        b.rows.push(row);
    } else {
        b.wrapped(RowKind::Note, "Opened from another NPC", width);
    }
    if field(head, 6) != "shop" && !has(page, "sell") {
        return;
    }
    b.title(&sells_title(page));
    for fields in lines_of(page, "sell") {
        let mut row = ViewRow::entry("item", field(fields, 0), field(fields, 1));
        row.icon = number(field(fields, 0));
        row.right = field(fields, 2).into();
        b.rows.push(row);
    }
    if !has(page, "sell") {
        b.wrapped(RowKind::Note, "Nothing listed.", width);
    }
}

fn map_rows(b: &mut Builder, page: &Page, width: i32) {
    if has(page, "mobhere") {
        b.title("Monsters");
        for fields in lines_of(page, "mobhere") {
            let mut row = ViewRow::entry("mob", field(fields, 0), field(fields, 1));
            row.info = format!("{TIMES}{}{DOT}{}", field(fields, 2), respawn_words(field(fields, 3)));
            b.rows.push(row);
        }
    }
    if has(page, "npchere") {
        b.title("NPCs");
        for fields in lines_of(page, "npchere") {
            let mut row = ViewRow::entry("npc", field(fields, 0), field(fields, 1));
            row.info = format!("{},{}", field(fields, 2), field(fields, 3));
            b.rows.push(row);
        }
    }
    if has(page, "mapdrop") {
        b.title("Map drops");
        for fields in lines_of(page, "mapdrop") {
            let mut row = ViewRow::entry("item", field(fields, 0), field(fields, 1));
            row.icon = number(field(fields, 0));
            row.info = field(fields, 2).into();
            b.rows.push(row);
        }
        b.wrapped(RowKind::Footnote, FOOTNOTE, width);
    }
    if b.rows.is_empty() {
        b.wrapped(RowKind::Note, "Nothing listed on this map.", width);
    }
}

/// The rows below the head of `page`. `description` (item pages) is `description_lines` output; text rows are wrapped
/// to `width` px by `measure` (description rows to `width - 2 * DESC_PAD_X`, for their box's padding).
pub fn page_rows(page: &Page, description: &[String], width: i32, measure: Measure) -> Vec<ViewRow> {
    let mut b = Builder { rows: Vec::new(), measure };
    match page.kind.as_str() {
        "item" => item_rows(&mut b, page, description, width),
        "mob" => mob_rows(&mut b, page, width),
        "npc" => npc_rows(&mut b, page, width),
        "map" => map_rows(&mut b, page, width),
        _ => {}
    }
    b.rows
}

/// The rows with room for a picture on every entry, and an NPC's place as one big row.
pub fn roomy(mut rows: Vec<ViewRow>, page: &Page) -> Vec<ViewRow> {
    if page.kind == "npc" && field(&page.head, 5) == "1" && rows.len() >= 2 {
        rows[0] = ViewRow { kind: RowKind::Title, text: "Location".into(), ..ViewRow::default() };
        rows[1].kind = RowKind::Location;
    }
    for row in &mut rows {
        row.tall = row.kind == RowKind::Entry;
    }
    rows
}

/// The DLL's pitches in its px (the page's ItemSpacing 6 x 5; 4 x 2 in the description box): Title 30; Text 16 and
/// Note / Footnote / Mvp 14, + 5 after a paragraph's last line; Desc 16 and DescStats 14, + 2 after the last line;
/// DescRule 8; Gap 6; DescTop 6; DescEnd 9; Entry 26 (40 with a second line); Stats 85.
pub fn row_height(row: &ViewRow) -> i32 {
    const PAGE_SPACING: i32 = 5;
    const BOX_SPACING: i32 = 2;
    let after = |spacing: i32| if row.last { spacing } else { 0 };
    match row.kind {
        RowKind::Title => 4 + FONT_SIZE + 5 + PAGE_SPACING,
        RowKind::DescTop => DESC_PAD_Y,
        RowKind::DescEnd => DESC_PAD_Y - BOX_SPACING + PAGE_SPACING,
        RowKind::DescRule => 6 + BOX_SPACING,
        RowKind::Gap => 4 + BOX_SPACING,
        RowKind::Desc => FONT_SIZE + after(BOX_SPACING),
        RowKind::DescStats => FONT_SMALL + after(BOX_SPACING),
        RowKind::Stats => 2 * STATS_CELL + STATS_GAP + PAGE_SPACING,
        RowKind::Location => LOCATION,
        RowKind::Entry if row.tall || row.two_lines() => 40,
        RowKind::Entry => 26,
        RowKind::Text => FONT_SIZE + after(PAGE_SPACING),
        RowKind::Note | RowKind::Footnote | RowKind::Mvp => FONT_SMALL + after(PAGE_SPACING),
    }
}

/// How many rows from `top` fit in `height` px; at least 1 while any remain (a row taller than the pane still shows).
pub fn rows_fit(rows: &[ViewRow], top: usize, height: i32) -> usize {
    let (mut count, mut used) = (0, 0);
    for row in rows.iter().skip(top) {
        let h = row_height(row);
        if count > 0 && used + h > height {
            break;
        }
        used += h;
        count += 1;
    }
    count
}

/// The smallest `top` from which every remaining row fits: the scroll bar's end.
pub fn scroll_max(rows: &[ViewRow], height: i32) -> usize {
    let (mut count, mut used) = (0, 0);
    for row in rows.iter().rev() {
        let h = row_height(row);
        if count > 0 && used + h > height {
            break;
        }
        used += h;
        count += 1;
    }
    rows.len() - count
}

#[cfg(test)]
mod tests {
    use super::super::db_model::parse_page;
    use super::*;

    /// The right pane less its scroll bar, in the DLL's px.
    const W: i32 = 460;

    /// A fixed-pitch stand-in for the font: 8 px a character at 16 px, 7 at 14.
    fn measure(text: &str, size: i32) -> i32 {
        text.len() as i32 * if size == FONT_SMALL { 7 } else { 8 }
    }

    fn rows_of(lines: &[&str], description: &[&str], width: i32) -> Vec<ViewRow> {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        let description: Vec<String> = description.iter().map(|line| line.to_string()).collect();
        page_rows(&parse_page(&lines), &description, width, &measure)
    }

    fn find(rows: &[ViewRow], kind: RowKind, text: &str) -> Option<usize> {
        rows.iter().position(|row| row.kind == kind && row.text == text)
    }

    fn titles(rows: &[ViewRow]) -> Vec<&str> {
        rows.iter().filter(|row| row.kind == RowKind::Title).map(|row| row.text.as_str()).collect()
    }

    fn entry(sub: bool) -> ViewRow {
        ViewRow { kind: RowKind::Entry, text: "x".into(), sub: if sub { "y".into() } else { String::new() }, ..ViewRow::default() }
    }

    fn marker(kind: RowKind, last: bool) -> ViewRow {
        ViewRow { kind, last, ..ViewRow::default() }
    }

    const BAPHO: &str = "[vgauto] db mob 1039|Baphomet|81|668000|163566750|62644875|379|45|Demon|Shadow 3|Large|mvp";

    #[test]
    fn item_sections_in_order() {
        let rows = rows_of(
            &[
                "[vgauto] db item 501|Red Potion|Healing|0|7|0|0|0|0|2",
                "[vgauto] db drop 1002|Poring|50%|55%|0",
                "[vgauto] db mapdrop prontera|Prontera|1%",
                "[vgauto] db shop 4001|Tool Dealer|prontera|150|180|1|50z",
                "[vgauto] db shop 4002|Hidden Dealer|prontera|0|0|0|50z",
                "[vgauto] db box 12001|Potion Box",
                "[vgauto] db craft Pharmacy",
            ],
            &[],
            W,
        );
        assert_eq!(titles(&rows), ["Dropped by", "Map drops", "Sold by", "In boxes", "Made by"]);
        let sold = find(&rows, RowKind::Title, "Sold by").unwrap();
        // No gap before a section: the footnote's spacing is all.
        assert_eq!(rows[sold - 1].kind, RowKind::Footnote);
        assert_eq!(rows[sold - 1].text, FOOTNOTE);
        let a = &rows[sold + 1];
        assert_eq!(a.kind, RowKind::Entry);
        assert_eq!((a.link.kind.as_str(), a.link.id.as_str(), a.text.as_str()), ("npc", "4001", "Tool Dealer"));
        assert_eq!(a.right, "50z");
        assert_eq!((a.place.kind.as_str(), a.place.id.as_str(), a.place_info.as_str()), ("map", "prontera", "150,180"));
        assert_eq!(
            a.acts,
            [Act {
                kind: ActKind::WarpNpc,
                label: "Warp".into(),
                command: "warpnpc 4001".into(),
                tooltip: "Warp next to this NPC".into(),
                key: "npc:4001".into(),
                enabled: true
            }]
        );
        let b = &rows[sold + 2];
        assert_eq!(b.link.id, "4002");
        assert_eq!(b.sub, "Opened from another NPC");
        assert!(b.acts.is_empty() && b.place.kind.is_empty());
    }

    /// The stats are the description box's last line, inside the box even with no description.
    #[test]
    fn item_stats_in_the_box() {
        let rows = rows_of(&["[vgauto] db item 2301|Cotton Shirt|Armor|1|1.5|0|0|3|0|1"], &[], W);
        assert_eq!(rows[0].kind, RowKind::DescTop);
        assert_eq!(find(&rows, RowKind::DescStats, "DEF 3 · Slots 1 · Weight 1.5"), Some(1));
        assert_eq!(rows[2].kind, RowKind::DescEnd);
    }

    #[test]
    fn item_with_no_lines() {
        let rows = rows_of(&["[vgauto] db item 501|Red Potion|Healing|0|7|0|0|0|0|2"], &[], W);
        let n = rows.len();
        assert!(rows[n - 2].kind == RowKind::Title && rows[n - 2].text == "How to get it");
        assert!(rows[n - 1].kind == RowKind::Note && rows[n - 1].text == "No source listed.");
    }

    #[test]
    fn item_description_rows() {
        let rows = rows_of(&["[vgauto] db item 501|Red Potion|Healing|0|7|0|0|0|0|2"], &["Heals 45 HP.", "____", "", "Weight: 7"], W);
        let kinds: Vec<RowKind> = rows[..7].iter().map(|row| row.kind).collect();
        assert_eq!(kinds, [RowKind::DescTop, RowKind::Desc, RowKind::DescRule, RowKind::Gap, RowKind::Desc, RowKind::DescStats, RowKind::DescEnd]);
        assert_eq!((rows[1].text.as_str(), rows[4].text.as_str(), rows[5].text.as_str()), ("Heals 45 HP.", "Weight: 7", "Weight 7"));
    }

    /// Text is wrapped by the measure it's drawn with; only a paragraph's last line carries the spacing after it.
    #[test]
    fn wraps_by_the_measure() {
        let words = "word ".repeat(15);
        let rows = rows_of(&["[vgauto] db item 501|Red Potion|Healing|0||0|0|0|0|2"], &[&words], W);
        // No stats: Weight is empty.
        assert_eq!(rows[3].kind, RowKind::DescEnd);
        assert!(rows[1].kind == RowKind::Desc && rows[2].kind == RowKind::Desc);
        assert!(measure(&rows[1].text, FONT_SIZE) <= W - 2 * DESC_PAD_X);
        assert!(!rows[1].last && rows[2].last);
        assert_eq!((row_height(&rows[1]), row_height(&rows[2])), (16, 18));
        // The footnote, 59 characters (413 px small), in 200 px: three lines.
        let rows = rows_of(&["[vgauto] db map prontera", "[vgauto] db mapdrop 501|Red Potion|1%"], &[], 200);
        let first = find(&rows, RowKind::Footnote, "Base chance. VIP, Bubble Gum").unwrap();
        assert_eq!(first + 3, rows.len());
        assert!(!rows[first].last && !rows[first + 1].last && rows[first + 2].last);
        assert_eq!((row_height(&rows[first]), row_height(&rows[first + 2])), (14, 19));
        assert!(rows[first..].iter().all(|row| measure(&row.text, FONT_SMALL) <= 200));
    }

    #[test]
    fn mvp_drops_after_normal() {
        let rows = rows_of(
            &[BAPHO, "[vgauto] db loot 4147|Baphomet Card|0.01%||1", "[vgauto] db loot 984|Oridecon|100%|90%|0", "[vgauto] db loot 985|Elunium|5%||1"],
            &[],
            W,
        );
        let d = find(&rows, RowKind::Title, "Drops").unwrap();
        assert!(rows[d + 1].kind == RowKind::Entry && rows[d + 1].link.id == "984" && rows[d + 1].icon == 984);
        assert!(rows[d + 1].info == "100%" && rows[d + 1].sub == "For you: 90%");
        assert!(rows[d + 2].kind == RowKind::Mvp && rows[d + 2].text == MVP_LABEL);
        assert!(rows[d + 3].link.id == "4147" && rows[d + 3].sub.is_empty());
        assert_eq!(rows[d + 4].link.id, "985");
        assert_eq!(rows[d + 5].kind, RowKind::Footnote);
        // A server that tells the viewer's whole own chance.
        let rows = rows_of(&[BAPHO, "[vgauto] db loot 984|Oridecon|90%|81%|0|6%|85.5%"], &[], W);
        assert!(rows[d + 1].info == "85.5%" && rows[d + 1].sub == "Base 6%" && OWN_FOOTNOTE.starts_with(&rows[d + 2].text));
    }

    #[test]
    fn where_rows_have_acts() {
        let rows = rows_of(&[BAPHO, "[vgauto] db where prontera|3||2", "[vgauto] db vip 1"], &[], W);
        let e = &rows[find(&rows, RowKind::Entry, "prontera").unwrap()];
        assert!(e.link.kind == "map" && e.link.id == "prontera");
        assert_eq!(e.sub, "3 spawns · respawn set by the map's script");
        assert_eq!(e.acts.len(), 2);
        assert!(e.acts[0].kind == ActKind::Warp && e.acts[0].label == "Warp here");
        assert!(e.acts[0].command == "warp prontera" && e.acts[0].key == "map:prontera");
        assert_eq!(e.acts[0].tooltip, "Warp to a random spot on prontera");
        assert!(e.acts[1].kind == ActKind::Hunt && e.acts[1].label == "Hunt here");
        assert!(e.acts[1].command == "mvphunt tick 2 1" && e.acts[1].key == "hunt:2" && e.acts[1].enabled);
        let rows = rows_of(&[BAPHO, "[vgauto] db where prontera|3||2"], &[], W);
        let e = &rows[find(&rows, RowKind::Entry, "prontera").unwrap()];
        assert!(!e.acts[1].enabled && e.acts[1].tooltip == "VIP only");
        // A server that says who may warp there.
        for (can, on) in [("0", false), ("1", true)] {
            let rows = rows_of(&[BAPHO, &format!("[vgauto] db where prontera|3||2|{can}")], &[], W);
            let act = &rows[find(&rows, RowKind::Entry, "prontera").unwrap()].acts[0];
            assert_eq!((act.enabled, act.tooltip == NO_WARP), (on, !on));
        }
        let rows = rows_of(&[BAPHO, "[vgauto] db where gld_dun03|1|1h|-1"], &[], W);
        let e = &rows[find(&rows, RowKind::Entry, "gld_dun03").unwrap()];
        assert_eq!(e.acts.len(), 1);
        assert_eq!(e.sub, "1 spawn · respawn 1h");
    }

    #[test]
    fn mob_with_no_spawn_and_no_drops() {
        let rows = rows_of(&[BAPHO], &[], W);
        assert!(rows[0].kind == RowKind::Stats && rows[0].stats.len() == 6);
        assert_eq!(rows[0].stats[1], ("HP".to_owned(), "668,000".to_owned()));
        assert!(find(&rows, RowKind::Note, "No permanent spawn.").is_some());
        assert!(find(&rows, RowKind::Note, "No drops.").is_some());
    }

    #[test]
    fn npc_pages() {
        let rows = rows_of(&["[vgauto] db npc 5001|Guide|prontera|0|0|0|npc"], &[], W);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].kind == RowKind::Note && rows[0].text == "Opened from another NPC");
        let rows = rows_of(
            &[
                "[vgauto] db npc 4001|Tool Dealer|prontera|150|180|1|shop",
                "[vgauto] db sell 501|Red Potion|50z",
                "[vgauto] db sell 502|Orange Potion|200z",
                "[vgauto] db sellmore 2|5",
            ],
            &[],
            W,
        );
        assert!(find(&rows, RowKind::Title, "Sells (first 2 of 5)").is_some());
        assert_eq!(find(&rows, RowKind::Text, "Location:"), Some(0));
        assert_eq!(find(&rows, RowKind::Entry, "prontera"), Some(1));
        assert!(rows[1].info == "150,180" && rows[1].acts.len() == 1);
        assert!(rows[1].acts[0].label == "Warp to NPC" && rows[1].acts[0].command == "warpnpc 4001");
        let red = &rows[find(&rows, RowKind::Entry, "Red Potion").unwrap()];
        assert!(red.icon == 501 && red.right == "50z" && red.link.kind == "item");
    }

    #[test]
    fn an_empty_map() {
        let rows = rows_of(&["[vgauto] db map prontera"], &[], W);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].kind == RowKind::Note && rows[0].text == "Nothing listed on this map.");
    }

    #[test]
    fn row_heights() {
        assert_eq!(row_height(&entry(false)), 26);
        assert_eq!(row_height(&entry(true)), 40);
        let of = |kind, last| row_height(&marker(kind, last));
        assert_eq!(of(RowKind::Title, true), 30);
        assert_eq!(of(RowKind::Stats, true), 85);
        assert_eq!(of(RowKind::Text, true), 21);
        assert_eq!(of(RowKind::Text, false), 16);
        assert_eq!(of(RowKind::Note, true), 19);
        assert_eq!(of(RowKind::Footnote, false), 14);
        assert_eq!(of(RowKind::DescTop, true), 6);
        assert_eq!(of(RowKind::Desc, true), 18);
        assert_eq!(of(RowKind::DescStats, true), 16);
        assert_eq!(of(RowKind::DescRule, true), 8);
        assert_eq!(of(RowKind::Gap, true), 6);
        assert_eq!(of(RowKind::DescEnd, true), 9);
    }

    #[test]
    fn fits_and_scrolls() {
        let rows = vec![entry(false); 10];
        assert_eq!(rows_fit(&rows, 0, 100), 3);
        assert_eq!(rows_fit(&rows, 9, 100), 1);
        assert_eq!(scroll_max(&rows, 100), 7);
        assert_eq!(scroll_max(&rows[..2], 100), 0);
        let (title, gap) = (marker(RowKind::Title, true), marker(RowKind::Gap, true));
        // 30 40 6 30 26 26
        let rows = [title.clone(), entry(true), gap, title, entry(false), entry(false)];
        assert_eq!(rows_fit(&rows, 0, 80), 3);
        assert_eq!(rows_fit(&rows, 1, 80), 3);
        assert_eq!(scroll_max(&rows, 85), 3);
    }

    #[test]
    fn a_roomy_page_has_pictures_and_a_place() {
        let mob = [
            "[vgauto] db mob 1005|Familiar|24|330|1|1|26|5|Brute|Shadow 1|Small|normal",
            "[vgauto] db where a|20|5s|-1",
            "[vgauto] db where b|72|5s|-1",
            "[vgauto] db where c|31|5s|-1",
        ];
        let best: Vec<bool> = rows_of(&mob, &[], W).iter().filter(|row| row.kind == RowKind::Entry).map(|row| row.best).collect();
        assert_eq!(best, [false, true, false], "the map with the most");
        let even = [mob[0], mob[1], "[vgauto] db where b|20|5s|-1"];
        assert!(rows_of(&even, &[], W).iter().all(|row| !row.best), "none has more");
        assert!(rows_of(&mob[..2], &[], W).iter().all(|row| !row.best), "no choice, no mark");

        let npc = ["[vgauto] db npc 7|Crew|airplane|100|69|1|npc".to_owned()];
        let page = parse_page(&npc);
        let rows = roomy(page_rows(&page, &[], W, &measure), &page);
        assert_eq!(rows.iter().map(|row| row.kind).collect::<Vec<_>>(), [RowKind::Title, RowKind::Location]);
        assert_eq!((rows[1].info.as_str(), rows[1].link.id.as_str(), row_height(&rows[1])), ("100,69", "airplane", LOCATION));
        // One the server can't place keeps its note.
        let page = parse_page(&["[vgauto] db npc 7|Crew||0|0|0|npc".to_owned()]);
        let rows = roomy(page_rows(&page, &[], W, &measure), &page);
        assert_eq!(rows[0].kind, RowKind::Note);
    }
}
