//! The Database window's pure model: request builders, reply parsers, history, and the item description made plain.
//! Caravan's `core/db_model` and `core/db_text`; protocol: rathena-vigrid `doc/vigrid/database.md` (bridge verb `db`).

const PREFIX: &str = "[vgauto] db ";
const TEXT_MAX: usize = 64;
const HISTORY_MAX: usize = 32;

/// CR / LF removed, then at most 64 bytes, never inside a character.
fn clean_text(text: &str) -> String {
    let mut clean: String = text.chars().filter(|&character| character != '\r' && character != '\n').collect();
    if clean.len() > TEXT_MAX {
        let mut cut = TEXT_MAX;
        while !clean.is_char_boundary(cut) {
            cut -= 1;
        }
        clean.truncate(cut);
    }
    clean
}

/// `db search <tab> <filter> <page> <text>`: tab item|equip|mob|npc|map, page 0-based. The text slot is always
/// there, so an empty search ends in a space.
pub fn req_search(tab: &str, filter: &str, page: i32, text: &str) -> String {
    format!("db search {tab} {filter} {} {}", page.max(0), clean_text(text))
}

pub fn req_item(id: i32) -> String {
    format!("db item {id}")
}

pub fn req_mob(id: i32) -> String {
    format!("db mob {id}")
}

pub fn req_npc(id: i32) -> String {
    format!("db npc {id}")
}

/// `db map <mapname>`, cleaned as the search text.
pub fn req_map(map: &str) -> String {
    format!("db map {}", clean_text(map))
}

/// C's `atoi`: an optional sign and the digits that lead `text` (after spaces); 0 when there are none.
pub fn atoi(text: &str) -> i32 {
    let text = text.trim_start();
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1i64, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let mut value = 0i64;
    for byte in digits.bytes().take_while(u8::is_ascii_digit) {
        value = (value * 10 + i64::from(byte - b'0')).min(i64::from(i32::MAX) + 1);
    }
    (sign * value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// One search hit: the item / mob / NPC id as text, or the map name; `sub` is "" when the server sent none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub sub: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Search {
    pub rows: Vec<Row>,
    /// Another page exists.
    pub more: bool,
}

/// A page reply. kind = item|mob|npc|map from the head line, "none" for `db none`, "" when the reply is no page.
/// `head` is the head line's fields; `lines` every other `db` line's tag and fields, in order (empty fields kept).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub kind: String,
    pub head: Vec<String>,
    pub lines: Vec<(String, Vec<String>)>,
}

/// A `[vgauto] db <tag>[ <fields>]` line: the tag and its `|` fields (empty ones kept).
fn split_db_line(line: &str) -> Option<(&str, Vec<String>)> {
    let rest = line.strip_prefix(PREFIX)?;
    let (tag, fields) = match rest.split_once(' ') {
        Some((tag, fields)) => (tag, fields.split('|').map(str::to_owned).collect()),
        None => (rest, Vec::new()),
    };
    (!tag.is_empty()).then_some((tag, fields))
}

/// Lines are the reply's, without its end line. Anything but a well-formed `[vgauto] db ...` line is skipped (a
/// `row` needs an id and a name).
pub fn parse_search(lines: &[String]) -> Search {
    let mut search = Search::default();
    for (tag, fields) in lines.iter().filter_map(|line| split_db_line(line)) {
        match tag {
            "row" if fields.len() >= 2 && !fields[0].is_empty() && !fields[1].is_empty() => {
                search.rows.push(Row { id: fields[0].clone(), name: fields[1].clone(), sub: fields.get(2).cloned().unwrap_or_default() })
            }
            "more" => search.more = fields.first().is_some_and(|more| more == "1"),
            _ => {}
        }
    }
    search
}

pub fn parse_page(lines: &[String]) -> Page {
    let mut page = Page::default();
    for (tag, fields) in lines.iter().filter_map(|line| split_db_line(line)) {
        if page.kind.is_empty() && tag == "none" {
            page.kind = "none".into();
            return page;
        }
        if page.kind.is_empty() && matches!(tag, "item" | "mob" | "npc" | "map") {
            page.kind = tag.to_owned();
            page.head = fields;
        } else if tag != "none" {
            page.lines.push((tag.to_owned(), fields));
        }
    }
    // No head: a cut reply is not a page.
    if page.kind.is_empty() {
        page.lines.clear();
    }
    page
}

/// `fields[i]`, or "" when the server sent fewer.
pub fn field(fields: &[String], i: usize) -> &str {
    fields.get(i).map_or("", String::as_str)
}

/// The NPC page's "Sells" title: "Sells (12)", or "Sells (first 1,000 of 2,222)" when a `sellmore <shown>|<total>`
/// line says the server listed only the first ones.
pub fn sells_title(page: &Page) -> String {
    let sells = page.lines.iter().filter(|(tag, _)| tag == "sell").count();
    if let Some((_, more)) = page.lines.iter().find(|(tag, _)| tag == "sellmore") {
        let (shown, total) = (field(more, 0), field(more, 1));
        if !shown.is_empty() && !total.is_empty() && shown != total {
            return format!("Sells (first {} of {})", thousands(shown), thousands(total));
        }
    }
    format!("Sells ({sells})")
}

/// `[vgauto] unknown db`: the server has no Database.
pub fn reply_unsupported(lines: &[String]) -> bool {
    lines.iter().any(|line| line == "[vgauto] unknown db")
}

/// `[vgauto] usage db ...`: the server refused a malformed request. An error, not a page.
pub fn reply_error(lines: &[String]) -> bool {
    lines.iter().any(|line| line.starts_with("[vgauto] usage db"))
}

/// "668000" -> "668,000" (a leading '-' kept); anything but a plain integer comes back as sent.
pub fn thousands(digits: &str) -> String {
    let (sign, number) = digits.strip_prefix('-').map_or(("", digits), |number| ("-", number));
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return digits.to_owned();
    }
    let mut out = sign.to_owned();
    for (i, digit) in number.chars().enumerate() {
        if i != 0 && (number.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Length of a markup tag at `text[i]` (`<NAVI>`, `</INFO>`: '<', optional '/', A-Z 0-9 _, '>'), 0 when none.
fn tag_len(text: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    if text.get(j) == Some(&b'/') {
        j += 1;
    }
    let name = j;
    while text.get(j).is_some_and(|&byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_') {
        j += 1;
    }
    if j == name || text.get(j) != Some(&b'>') { 0 } else { j + 1 - i }
}

/// An itemInfo description made readable: `<INFO>...</INFO>` (link targets) dropped, other markup tags removed,
/// blank lines and spaces at both ends trimmed. Text such as "ATK < 5" stays.
pub fn clean_description(text: &str) -> String {
    const OPEN: &[u8] = b"<INFO>";
    const CLOSE: &str = "</INFO>";
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            out.push(bytes[i]);
            i += 1;
        } else if bytes[i..].starts_with(OPEN) {
            // A link target: never shown; one never closed cuts the text there.
            let Some(close) = text[i..].find(CLOSE) else { break };
            i += close + CLOSE.len();
        } else {
            match tag_len(bytes, i) {
                0 => {
                    out.push(b'<');
                    i += 1;
                }
                n => i += n,
            }
        }
    }
    // Only ASCII tags came out, so the rest is whole characters.
    String::from_utf8_lossy(&out).trim_matches([' ', '\r', '\n']).to_owned()
}

/// A description line of 4+ underscores only (itemInfo's section rule): drawn as a separator.
pub fn is_separator_line(line: &str) -> bool {
    line.len() >= 4 && line.bytes().all(|byte| byte == b'_')
}

/// Removes every `^` followed by exactly six hex digits (itemInfo's colours). Any other `^` stays.
pub fn strip_colours(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('^') {
        out.push_str(&rest[..at]);
        let code = &rest.as_bytes()[at + 1..];
        if code.len() >= 6 && code[..6].iter().all(u8::is_ascii_hexdigit) {
            rest = &rest[at + 7..];
        } else {
            out.push('^');
            rest = &rest[at + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// The client's description lines as the page shows them: colours stripped, tabs made spaces (the font has no tab
/// glyph), markup cleaned once over the whole text (an `<INFO>` block may span lines), split back into lines. Empty
/// input, or a description that cleans to nothing, gives no lines.
pub fn description_lines<'a>(client_lines: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let joined = client_lines.into_iter().map(strip_colours).collect::<Vec<_>>().join("\n").replace('\t', " ");
    let clean = clean_description(&joined);
    if clean.is_empty() {
        return Vec::new();
    }
    clean.split('\n').map(str::to_owned).collect()
}

/// A page in the history: (kind, id).
pub type Entry = (String, String);

/// The window's page history, oldest first, at most 32; the oldest falls off. Opening the current page again
/// changes nothing.
#[derive(Debug, Default)]
pub struct Nav {
    history: Vec<Entry>,
}

impl Nav {
    pub fn open(&mut self, kind: &str, id: &str) {
        if self.history.last().is_some_and(|(k, i)| k == kind && i == id) {
            return;
        }
        self.history.push((kind.to_owned(), id.to_owned()));
        if self.history.len() > HISTORY_MAX {
            self.history.remove(0);
        }
    }

    /// One step back; false (and nothing changes) at the first entry.
    pub fn back(&mut self) -> bool {
        if self.history.len() < 2 {
            return false;
        }
        self.history.pop();
        true
    }

    pub fn clear(&mut self) {
        self.history.clear();
    }

    /// The page shown; ("", "") when none.
    pub fn current(&self) -> Entry {
        self.history.last().cloned().unwrap_or_default()
    }

    /// The whole history, oldest first, current last.
    pub fn crumbs(&self) -> &[Entry] {
        &self.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    #[test]
    fn parses_rows() {
        let search = parse_search(&lines(&[
            "[vgauto] db row 1467|Crescent Scythe [2]|Two-Handed Spear",
            "[vgauto] db row 501|Red Potion",
            "[vgauto] db row 1039|Baphomet|Lv 81 MVP, Hell",
            "[vgauto] db more 0",
        ]));
        assert_eq!(search.rows.len(), 3);
        assert_eq!(search.rows[0], Row { id: "1467".into(), name: "Crescent Scythe [2]".into(), sub: "Two-Handed Spear".into() });
        assert_eq!((search.rows[1].id.as_str(), search.rows[1].name.as_str(), search.rows[1].sub.as_str()), ("501", "Red Potion", ""));
        assert_eq!(search.rows[2].sub, "Lv 81 MVP, Hell");
        assert!(!search.more);
        let search = parse_search(&lines(&[
            "[vgauto] db row",
            "[vgauto] db row 77",
            "[vgauto] db row |Nameless|x",
            "[vgauto] db row 5|Ok|y",
            "[vgauto] ok escape_hp=30",
            "garbage",
            "",
        ]));
        assert_eq!(search.rows.len(), 1);
        assert_eq!(search.rows[0].id, "5");
        let sub = "s".repeat(400);
        let search = parse_search(&["[vgauto] db row prt_maze03|prt_maze03|22 monsters, 0 NPCs".to_owned(), format!("[vgauto] db row 9|Thing|{sub}")]);
        assert_eq!(search.rows[0].id, "prt_maze03");
        assert_eq!(search.rows[1].sub, sub);
    }

    #[test]
    fn parses_more() {
        assert!(parse_search(&lines(&["[vgauto] db row 1|a|b", "[vgauto] db more 1"])).more);
        assert!(!parse_search(&lines(&["[vgauto] db row 1|a|b", "[vgauto] db more 0"])).more);
        assert!(!parse_search(&lines(&["[vgauto] db row 1|a|b"])).more);
        assert!(!parse_search(&[]).more);
        assert!(parse_search(&lines(&["[vgauto] usage db search <item|equip|mob|npc|map> <filter> <page> <text...>"])).rows.is_empty());
    }

    #[test]
    fn parses_a_mob_page() {
        let page = parse_page(&lines(&[
            "[vgauto] db mob 1039|Baphomet|81|668000|163566750|62644875|379|45|Demon|Shadow 3|Large|mvp",
            "[vgauto] db where gld_dun03|1|30m|2",
            "[vgauto] db where prt_maze03|1||-1",
            "[vgauto] db hell 1|2000000000|1000|1000|30m",
            "[vgauto] db vip 0",
            "[vgauto] db loot 984|Oridecon|100%|90%|0",
            "[vgauto] db loot 4147|Baphomet Card|2.5%||1",
        ]));
        assert_eq!(page.kind, "mob");
        assert_eq!(page.head.len(), 12);
        assert_eq!((page.head[0].as_str(), page.head[1].as_str(), page.head[9].as_str(), page.head[11].as_str()), ("1039", "Baphomet", "Shadow 3", "mvp"));
        assert_eq!(page.lines.len(), 6);
        assert!(page.lines[0].0 == "where" && page.lines[0].1.len() == 4);
        assert!(page.lines[1].1[2].is_empty() && page.lines[1].1[3] == "-1");
        assert_eq!(page.lines[2].0, "hell");
        assert_eq!(page.lines[3], ("vip".to_owned(), vec!["0".to_owned()]));
        assert_eq!(page.lines[4].1.len(), 5);
        assert_eq!(page.lines[4].1[3], "90%");
        // An empty you_text keeps its slot.
        assert_eq!(page.lines[5].1.len(), 5);
        assert!(page.lines[5].1[3].is_empty() && page.lines[5].1[4] == "1");
    }

    #[test]
    fn parses_item_npc_and_map_pages() {
        let item = parse_page(&lines(&[
            "[vgauto] db item 607|Yggdrasil Berry|Healing|0|1.5|0|0|0|0|2",
            "[vgauto] db shop 30120|Tool Dealer|amatsu|225|236|1|12,000z",
            "[vgauto] db shop 110025932|barter_t_garden_4|-|0|0|0|5,000,000z, 3 Mane Hair, 25 Fruit",
            "[vgauto] db craft Pharmacy",
        ]));
        assert_eq!(item.kind, "item");
        assert_eq!(item.head.len(), 10);
        assert_eq!(item.head[4], "1.5");
        assert_eq!(item.lines.len(), 3);
        assert_eq!(item.lines[0].1.len(), 7);
        assert_eq!(item.lines[1].1[6], "5,000,000z, 3 Mane Hair, 25 Fruit");
        assert!(item.lines[2].0 == "craft" && item.lines[2].1[0] == "Pharmacy");
        let npc = parse_page(&lines(&["[vgauto] db npc 110024929|Swordman Dealer|amatsu|243|279|1|shop", "[vgauto] db sell 1202|Knife|50z"]));
        assert_eq!(npc.kind, "npc");
        assert_eq!(npc.head.len(), 7);
        assert!(npc.lines.len() == 1 && npc.lines[0].0 == "sell");
        let map = parse_page(&lines(&["[vgauto] db map prt_maze03", "[vgauto] db mobhere 1039|Baphomet|1|", "[vgauto] db npchere 12|Kafra|10|20"]));
        assert_eq!(map.kind, "map");
        assert_eq!(map.head, ["prt_maze03"]);
        assert_eq!(map.lines.len(), 2);
        assert!(map.lines[0].1.len() == 4 && map.lines[0].1[3].is_empty());
    }

    #[test]
    fn a_page_needs_a_head() {
        let none = parse_page(&lines(&["[vgauto] db none"]));
        assert!(none.kind == "none" && none.head.is_empty() && none.lines.is_empty());
        assert!(parse_page(&[]).kind.is_empty());
        let usage = parse_page(&lines(&["[vgauto] usage db item <item_id>"]));
        assert!(usage.kind.is_empty() && usage.lines.is_empty());
        assert!(parse_page(&lines(&["[vgauto] unknown db"])).kind.is_empty());
        // A page with no head line (a cut reply) is not one.
        assert!(parse_page(&lines(&["[vgauto] db loot 1|a|b|c|0"])).kind.is_empty());
        // The first head wins; a second head-looking line is an ordinary line.
        let twice = parse_page(&lines(&["[vgauto] db map a", "[vgauto] db map b"]));
        assert!(twice.kind == "map" && twice.head[0] == "a");
    }

    #[test]
    fn tells_unsupported_and_usage_replies() {
        assert!(reply_unsupported(&lines(&["[vgauto] unknown db"])));
        assert!(!reply_unsupported(&lines(&["[vgauto] db none"])));
        assert!(!reply_unsupported(&[]));
        assert!(!reply_unsupported(&lines(&["[vgauto] unknown dbx"])));
        assert!(reply_error(&lines(&["[vgauto] usage db item <item_id>"])));
        assert!(reply_error(&lines(&["[vgauto] usage db <search|item|mob|npc|map>"])));
        assert!(!reply_error(&lines(&["[vgauto] db none"])));
        assert!(!reply_error(&lines(&["[vgauto] db row 1|a|b"])));
        assert!(!reply_error(&[]));
        let fields = lines(&["a", "b"]);
        assert_eq!([field(&fields, 0), field(&fields, 1), field(&fields, 2), field(&fields, 99)], ["a", "b", "", ""]);
    }

    #[test]
    fn keeps_a_history() {
        let mut nav = Nav::default();
        assert!(nav.current().0.is_empty() && nav.crumbs().is_empty() && !nav.back());
        nav.open("item", "1");
        nav.open("mob", "2");
        nav.open("npc", "3");
        assert_eq!(nav.crumbs().len(), 3);
        assert_eq!(nav.current(), ("npc".into(), "3".into()));
        assert!(nav.back());
        assert_eq!(nav.current().0, "mob");
        assert!(nav.back());
        assert_eq!(nav.current(), ("item".into(), "1".into()));
        // The first stays.
        assert!(!nav.back());
        for i in 0..40 {
            nav.open("item", &(100 + i).to_string());
        }
        assert_eq!(nav.crumbs().len(), 32);
        assert_eq!(nav.current().1, "139");
        assert_eq!(nav.crumbs()[0].1, "108");
        let mut nav = Nav::default();
        nav.open("item", "1");
        nav.open("item", "1");
        assert_eq!(nav.crumbs().len(), 1);
        nav.open("item", "2");
        // Same id, other kind: a new step.
        nav.open("mob", "2");
        assert_eq!(nav.crumbs().len(), 3);
        nav.clear();
        assert!(nav.crumbs().is_empty());
    }

    #[test]
    fn builds_requests() {
        assert_eq!(req_search("item", "all", 0, "a\r\nb"), "db search item all 0 ab");
        assert_eq!(req_search("equip", "myjob", 3, ""), "db search equip myjob 3 ");
        assert_eq!(req_search("mob", "hell", 1, &"z".repeat(100)), format!("db search mob hell 1 {}", "z".repeat(64)));
        assert_eq!(req_search("item", "all", -5, "x"), "db search item all 0 x");
        // Newlines go before the cut.
        assert_eq!(req_search("npc", "all", 0, &format!("{}{}", "\n".repeat(10), "q".repeat(60))), format!("db search npc all 0 {}", "q".repeat(60)));
        // A character straddling byte 64 goes whole.
        assert_eq!(req_search("item", "all", 0, &format!("{}é", "a".repeat(63))), format!("db search item all 0 {}", "a".repeat(63)));
        assert_eq!(req_item(607), "db item 607");
        assert_eq!(req_mob(1039), "db mob 1039");
        assert_eq!(req_npc(110024929), "db npc 110024929");
        assert_eq!(req_map("prt_maze03"), "db map prt_maze03");
        assert_eq!(req_map("a\r\nb"), "db map ab");
        assert_eq!(req_map(&"m".repeat(100)), format!("db map {}", "m".repeat(64)));
        assert_eq!([atoi("607"), atoi("12abc"), atoi("x"), atoi(" -4"), atoi("")], [607, 12, 0, -4, 0]);
    }

    #[test]
    fn writes_thousands() {
        assert_eq!(thousands("668000"), "668,000");
        assert_eq!(thousands("2000000000"), "2,000,000,000");
        assert_eq!(thousands("999"), "999");
        assert_eq!(thousands("1000"), "1,000");
        assert_eq!(thousands("0"), "0");
        assert_eq!(thousands("-12345"), "-12,345");
        assert_eq!(thousands(""), "");
        assert_eq!(thousands("1.5"), "1.5");
        assert_eq!(thousands("12,000z"), "12,000z");
    }

    #[test]
    fn cleans_descriptions() {
        assert_eq!(
            clean_description("Can be enchanted by:\n<NAVI>[Mayomayo]<INFO>malangdo,213,167,0,100,0,0</INFO></NAVI>"),
            "Can be enchanted by:\n[Mayomayo]"
        );
        assert_eq!(clean_description("<ITEM>[Red Potion]<INFO>501</INFO></ITEM> heals"), "[Red Potion] heals");
        assert_eq!(clean_description("<URL>Wiki<INFO>http://x/y</INFO></URL>"), "Wiki");
        assert_eq!(clean_description("ATK < 5 and DEF > 3"), "ATK < 5 and DEF > 3");
        assert_eq!(clean_description("a <INFO>never closed"), "a");
        assert_eq!(clean_description("plain"), "plain");
        assert_eq!(clean_description("\n\nline\n\n"), "line");
        assert_eq!(clean_description(""), "");
        assert!(is_separator_line("_______________________") && is_separator_line("____"));
        assert!(!is_separator_line("__") && !is_separator_line("___ x") && !is_separator_line(""));
    }

    #[test]
    fn titles_the_sells() {
        let page = parse_page(&lines(&[
            "[vgauto] db npc 110025123|Vigrid Premium Costume|amatsu|251|269|1|shop",
            "[vgauto] db sell 20597|Costume: Evil Scythe|10 VP",
            "[vgauto] db sell 20598|Costume: Other|10 VP",
            "[vgauto] db sellmore 1000|2222",
        ]));
        assert_eq!(page.lines[2], ("sellmore".to_owned(), lines(&["1000", "2222"])));
        assert_eq!(sells_title(&page), "Sells (first 1,000 of 2,222)");
        let page = parse_page(&lines(&[
            "[vgauto] db npc 5|Tool Dealer|amatsu|1|2|1|shop",
            "[vgauto] db sell 501|Red Potion|50z",
            "[vgauto] db sell 502|Orange Potion|200z",
        ]));
        assert_eq!(sells_title(&page), "Sells (2)");
        assert_eq!(sells_title(&Page::default()), "Sells (0)");
        let page = parse_page(&lines(&["[vgauto] db npc 5|X|-|0|0|0|shop", "[vgauto] db sell 501|Red Potion|50z", "[vgauto] db sellmore 1000"]));
        assert_eq!(sells_title(&page), "Sells (1)");
    }

    #[test]
    fn makes_descriptions_plain() {
        assert_eq!(strip_colours("^FF0000Red^000000 text"), "Red text");
        assert_eq!(strip_colours("50^ off"), "50^ off");
        assert_eq!(strip_colours("^12345x"), "^12345x");
        assert_eq!(description_lines(["^0000FFHeals^000000 HP.", "<NAVI>Prontera</NAVI>", "", "Weight: 7"]), ["Heals HP.", "Prontera", "", "Weight: 7"]);
        assert!(description_lines([]).is_empty());
        assert_eq!(description_lines(["Bow.", "\t\t\t", "MATK\t+ 350."]), ["Bow.", "   ", "MATK + 350."]);
    }
}
