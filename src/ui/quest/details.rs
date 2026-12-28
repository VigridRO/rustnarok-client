//! The Glass look's quest details: at the left the quest's banner, what it says, what to do and what it gives; at the
//! right its NPC on a stage; under them the tracker's tick, AUTO WALK and CLOSE.

use rustnarok_client::lua::NaviTables;

use super::*;
use crate::glass::{self, GOLD_TEXT, HEAVY_TEXT, LogIcon, MUTED, QUEST_FEET, QUEST_STAGE, TEXT, centred_text, fit_bold, shadowed};
use crate::navigation;

pub const SIZE: [f32; 2] = [580.0, 434.0];
const LEFT: f32 = 16.0;
const WIDE: f32 = 356.0;
const HERO: [f32; 4] = [LEFT, 44.0, WIDE, 66.0];
/// The title's letters, a long title's, and its room.
const TITLE_SIZES: [f32; 2] = [17.0, 14.0];
const TITLE_ROOM: f32 = 280.0;
/// What scrolls under the banner.
const BODY: [f32; 4] = [LEFT, 118.0, WIDE, 270.0];
const HEAD: f32 = 21.0;
const LINE: f32 = 18.0;
const GAP: f32 = 9.0;
const STEP_ROW: f32 = 40.0;
const DO_ROW: f32 = 28.0;
const HUNT_ROW: f32 = 36.0;
const TILE: [f32; 2] = [114.0, 42.0];
const TILE_STEP: f32 = 121.0;
const GO: [f32; 2] = [58.0, 26.0];
const DIVIDER: f32 = 383.0;
const RIGHT: f32 = 392.0;
const STAGE: [f32; 2] = [RIGHT, 66.0];
const PLATE: [f32; 4] = [RIGHT, 344.0, QUEST_STAGE[0], 44.0];
const TRACK: [f32; 4] = [LEFT, 398.0, 224.0, 26.0];
const NAVIGATE: [f32; 4] = [358.0, 398.0, 118.0, 26.0];
pub const CLOSE: [f32; 4] = [484.0, 398.0, 80.0, 26.0];
/// The room a figure has on the stage, over its feet; one is drawn at most twice its size.
const FIGURE: [f32; 2] = [164.0, 196.0];
const SOLES: f32 = 7.0;

const GOLD: [u8; 3] = [0xF6, 0xCE, 0x72];
const BLUE: [u8; 3] = [0x82, 0xD4, 0xFA];
const GREEN: [u8; 3] = [0x88, 0xE6, 0x9C];
const GREY: [u8; 3] = [0xB8, 0xC8, 0xDC];

/// The towns by the names quests call them, where the navigation's tables have longer ones.
const TOWNS: &[&str] = &[
    "Prontera Castle",
    "Prontera",
    "Izlude",
    "Geffen",
    "Payon",
    "Alberta",
    "Aldebaran",
    "Al De Baran",
    "Morroc",
    "Comodo",
    "Umbala",
    "Lutie",
    "Yuno",
    "Einbroch",
    "Einbech",
    "Lighthalzen",
    "Hugel",
    "Rachel",
    "Veins",
    "Moscovia",
    "Amatsu",
    "Louyang",
    "Kunlun",
    "Ayothaya",
    "Brasilis",
    "Dewata",
    "Malangdo",
    "Port Malaya",
    "Eclage",
    "Mora",
    "Manuk",
    "Splendide",
    "El Dicastes",
    "Niflheim",
    "Glast Heim",
    "Rock Ridge",
    "Lasagna",
];

/// What a quest's words and the navigation's tables say of it, read when it's picked.
#[derive(Default)]
pub struct Read {
    id: u32,
    lines: links::LinkedLines,
    step: Step,
    rows: Vec<Row>,
    title: Option<Texture>,
}

/// Where the quest leads next.
#[derive(Debug, Default, PartialEq)]
struct Step {
    /// The one to see, or what the place is called.
    npc: String,
    /// Its map, by the tables' name, and cell; only on a map the tables have.
    place: Option<(String, [i32; 2])>,
    town: String,
    /// Its picture.
    figure: Option<Figure>,
}

/// A line of the objectives after the hunts.
#[derive(Debug, PartialEq)]
enum Row {
    /// The quest's own summary, where no hunt says it.
    Summary(String),
    Do(LogIcon, String),
    Item(u32, u32),
    /// Someone or somewhere to go to; `or` when the one before does as well.
    Go {
        words: String,
        town: String,
        place: Option<(String, [i32; 2])>,
        or: bool,
    },
    /// What comes after.
    Then {
        words: String,
        town: String,
    },
}

impl Row {
    fn tall(&self) -> f32 {
        match self {
            Row::Then { town, .. } if town.is_empty() => DO_ROW,
            Row::Go { .. } | Row::Then { .. } => STEP_ROW,
            _ => DO_ROW,
        }
    }
}

/// A line as it's drawn: a hunt of the log's, or a row.
enum Line<'a> {
    Hunt(&'a rustnarok_client::net::Hunt),
    Row(usize, &'a Row),
    /// A quest nothing is known of.
    Nothing,
}

/// An NPC's picture: one of the data's by its name, or a job's.
#[derive(Debug, Clone, PartialEq)]
pub enum Figure {
    Named(String),
    Job(u16),
}

/// A link's words without the brackets the data puts round them.
fn bare(words: &str) -> &str {
    words.trim().trim_start_matches('[').trim_end_matches(']').trim()
}

/// The places a description's links lead to: their words, map and cell.
fn places(text: &QuestText) -> Vec<(String, String, [i32; 2])> {
    let pieces = text.description.iter().flat_map(|line| links::pieces(&marked(line)));
    pieces
        .filter_map(|(words, target)| match target? {
            Target::Navi { map, cell, rest } => match navigation::linked(rest)? {
                navigation::Linked::Go { kind: 0 | 2, .. } => Some((bare(&words).to_owned(), map, cell.map(i32::from))),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The quest's own NPC, else the link its summary names, else its last link.
fn step(text: &QuestText, navi: &NaviTables) -> Step {
    let links = places(text);
    let near = |a: [i32; 2], b: [i32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
    let own = text.npc.filter(|cell| !text.npc_map.is_empty() && *cell != [0, 0]).map(|cell| (text.npc_map.clone(), cell));
    let named = || links.iter().rev().find(|(words, ..)| !words.is_empty() && text.summary.contains(words.as_str())).or(links.last());
    let Some((map, cell)) = own.or_else(|| named().map(|(_, map, cell)| (map.clone(), *cell))) else { return Step::default() };
    let map = navigation::navi_map(navi, &map.to_ascii_lowercase().replacen("morroc", "morocc", 1));
    let there = navi.npcs.iter().filter(|npc| npc.map == map).map(|npc| (near(npc.cell.map(i32::from), cell), npc));
    let there = there.filter(|(far, _)| *far <= 3).min_by_key(|(far, _)| *far).map(|(_, npc)| npc);
    let linked = links.iter().find(|(_, at, place)| navigation::navi_map(navi, at) == map && near(*place, cell) <= 3).map(|(words, ..)| words.clone());
    // The one name in the data's green, where it isn't a link.
    let green = || {
        let mut names = text.description.iter().flat_map(|line| line.split("^009900").skip(1)).filter_map(|rest| rest.split_once("^000000"));
        names.next().filter(|(name, _)| !name.contains('<') && names.next().is_none()).map(|(name, _)| bare(name).to_owned())
    };
    let known = || there.map(|npc| npc.name.split('#').next().unwrap_or_default().trim().to_owned());
    Step {
        npc: linked.or_else(green).or_else(known).unwrap_or_default(),
        town: navi.maps.get(&map).filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| map.clone()),
        figure: there.map(|npc| Figure::Job(npc.job)),
        place: navi.maps.contains_key(&map).then_some((map, cell)),
    }
}

/// Whether two places are the same, or near enough to be one NPC's.
fn same_place(navi: &NaviTables, (map, cell): (&str, [i32; 2]), (other, at): (&str, [i32; 2])) -> bool {
    navigation::navi_map(navi, map) == navigation::navi_map(navi, other) && (cell[0] - at[0]).abs().max((cell[1] - at[1]).abs()) <= 8
}

/// A script's NPC as a step's target.
fn step_of(spot: &steps::Spot, navi: &NaviTables) -> Step {
    let map = navigation::navi_map(navi, &spot.map);
    let figure = match spot.sprite.parse::<i32>() {
        Ok(job) => u16::try_from(job).ok().map(Figure::Job),
        Err(_) => (!spot.sprite.is_empty()).then(|| Figure::Named(spot.sprite.clone())),
    };
    Step {
        npc: spot.name.clone(),
        town: navi.maps.get(&map).filter(|name| !name.is_empty()).cloned().unwrap_or_default(),
        figure,
        place: navi.maps.contains_key(&map).then_some((map, spot.cell)),
    }
}

/// What a quest asks for, in order: the server's scripts say who takes it on and what for, the quest's words the rest.
/// Gives the one to see too.
fn plan(id: u32, text: &QuestText, steps: Option<&steps::Steps>, texts: &HashMap<u32, QuestText>, navi: &NaviTables) -> (Step, Vec<Row>) {
    let mut own = step(text, navi);
    let none = steps::Steps::default();
    let steps = steps.unwrap_or(&none);
    let mut spots: Vec<&steps::Spot> = if steps.at.is_empty() { steps.back.iter().collect() } else { steps.at.iter().collect() };
    let near = |spot: &steps::Spot, (map, cell): (&str, [i32; 2])| same_place(navi, (&spot.map, spot.cell), (map, cell));
    let known = own.place.as_ref().and_then(|(map, cell)| spots.iter().position(|spot| near(spot, (map, *cell))));
    if known.is_some() || spots.is_empty() {
        if !text.npc_sprite.is_empty() {
            own.figure = Some(Figure::Named(text.npc_sprite.clone()));
        }
        if let Some(at) = known {
            spots.swap(0, at);
            let there = step_of(spots[0], navi);
            own.figure = own.figure.or(there.figure);
            if own.npc.is_empty() {
                own.npc = there.npc;
            }
        }
    } else {
        own = step_of(spots[0], navi);
    }

    let mut rows: Vec<Row> = steps.first.iter().map(|words| Row::Do(LogIcon::Flag, words.clone())).collect();
    let summary = crate::memorial::plain(text.summary.trim());
    let told = own.npc.len() > 1 && summary.contains(&own.npc);
    if rows.is_empty() && steps.items.is_empty() && !summary.is_empty() && !told {
        rows.push(Row::Summary(summary));
    }
    rows.extend(steps.fights.iter().map(|name| Row::Do(LogIcon::Swords, format!("Defeat the {name}"))));
    // A wait costs nothing: what its script takes is for the next round.
    let items = if text.cooldown { &[][..] } else { &steps.items[..] };
    rows.extend(items.iter().map(|&(item, count)| Row::Item(item, count)));
    if steps.zeny > 0 && !text.cooldown {
        rows.push(Row::Do(LogIcon::Bag, format!("Have {} Zeny", crate::status::grouped(steps.zeny.into()))));
    }
    // The places its words link to on the way, but for the giver's.
    let mut seen: Vec<(String, [i32; 2])> = Vec::new();
    for (words, map, cell) in places(text) {
        let map = navigation::navi_map(navi, &map.to_ascii_lowercase().replacen("morroc", "morocc", 1));
        let old = seen.iter().map(|(map, cell)| (map.as_str(), *cell)).chain(own.place.iter().map(|(map, cell)| (map.as_str(), *cell)));
        let passed = steps.at.iter().chain(&steps.by).any(|spot| near(spot, (&map, cell)));
        if spots.is_empty()
            || !steps.via.is_empty()
            || passed
            || seen.len() == 3
            || !navi.maps.contains_key(&map)
            || old.into_iter().any(|at| same_place(navi, at, (&map, cell)))
        {
            continue;
        }
        let town = navi.maps[&map].clone();
        let words = if words.is_empty() { "Visit the marked spot".to_owned() } else { format!("Visit {words}") };
        rows.push(Row::Go { words, town, place: Some((map.clone(), cell)), or: false });
        seen.push((map, cell));
    }
    // The talks between that only the script knows of.
    let same = |spot: &steps::Spot, other: &steps::Spot| (&spot.map, spot.cell) == (&other.map, other.cell);
    let times = |talks: usize| if talks > 1 { format!(" ({talks} times)") } else { String::new() };
    let mut talks: Vec<&[steps::Spot]> = steps.via.chunk_by(|one, next| same(one, next)).collect();
    // The last ones may be with the one to see last.
    let more = talks.pop_if(|talk| spots.first().is_some_and(|last| same(&talk[0], last))).map_or(0, <[steps::Spot]>::len);
    for talk in talks {
        let one = step_of(&talk[0], navi);
        let words = if one.npc.is_empty() { "Go to the marked spot".to_owned() } else { format!("Talk to {}{}", one.npc, times(talk.len())) };
        rows.push(Row::Go { words, town: one.town, place: one.place, or: false });
    }
    // Who to see last; any of them will do.
    let to_see = |npc: &str, town: &str, or: bool| match (npc, text.cooldown) {
        ("", _) if town.is_empty() => "Go to the marked spot".to_owned(),
        ("", _) => format!("Go to {town}"),
        (npc, true) => format!("Back to {npc} when the wait is over"),
        (npc, false) if or => format!("or talk to {npc}"),
        (npc, false) if steps.at.is_empty() && steps.back.is_some() => format!("Return to {npc}"),
        (npc, false) => format!("Talk to {npc}{}", times(more + 1)),
    };
    let mut told: Vec<&str> = Vec::new();
    let others: Vec<Step> = spots.iter().skip(1).map(|spot| step_of(spot, navi)).collect();
    for (at, one) in std::iter::once(&own).chain(&others).enumerate() {
        if (one.npc.is_empty() && one.place.is_none()) || (!one.npc.is_empty() && told.contains(&one.npc.as_str())) {
            continue;
        }
        told.push(&one.npc);
        rows.push(Row::Go { words: to_see(&one.npc, &one.town, at > 0), town: one.town.clone(), place: one.place.clone(), or: at > 0 });
    }
    let then = |words: String, town: String| Row::Then { words, town };
    if let Some(words) = &steps.then {
        rows.push(then(format!("Then: {words}"), String::new()));
    } else if let Some((next, after)) = steps.next.filter(|next| *next != id).and_then(|next| Some((next, texts.get(&next)?))) {
        let to =
            steps::of(next).and_then(|steps| steps.at.first().or(steps.back.as_ref())).map(|spot| step_of(spot, navi)).unwrap_or_else(|| step(after, navi));
        let summary = crate::memorial::plain(after.summary.trim());
        if after.cooldown {
            rows.push(then("Then: done, until you can take it again".into(), String::new()));
        } else if !summary.is_empty() {
            rows.push(then(format!("Then: {summary}"), to.town));
        } else if !to.npc.is_empty() {
            // Another of the same name elsewhere isn't the same one.
            let here = own.place.iter().zip(&to.place).any(|(here, there)| same_place(navi, (&here.0, here.1), (&there.0, there.1)));
            let again = if to.npc == own.npc && here { " again" } else { "" };
            rows.push(then(format!("Then: talk to {}{again}", to.npc), to.town));
        }
    } else if steps.end && !text.cooldown {
        rows.push(then("Then: the quest is complete".into(), String::new()));
    }
    (own, rows)
}

/// How long the tag or colour that starts `text` is, with what the tag holds.
fn tag(text: &str) -> Option<usize> {
    ["NAVI", "ITEM", "TIPBOX", "URL", "QUEST"].iter().find_map(|name| {
        text.strip_prefix('<')?.strip_prefix(name)?;
        [format!("</{name}>"), format!("</ {name}>"), "</INFO>".to_owned()].iter().find_map(|end| text.find(end.as_str()).map(|at| at + end.len()))
    })
}

/// Gives the names in a line their colours, where it isn't in one already. The longest names come first.
fn highlight(line: &str, names: &[(&str, [u8; 3])]) -> String {
    let mut out = String::new();
    let (mut rest, mut black, mut before) = (line, true, ' ');
    while let Some(next) = rest.chars().next() {
        let code = rest.strip_prefix('^').and_then(|code| code.get(..6)).filter(|code| code.bytes().all(|digit| digit.is_ascii_hexdigit()));
        let found = || names.iter().find(|(name, _)| rest.strip_prefix(name).is_some_and(|after| !after.starts_with(char::is_alphanumeric)));
        let taken = if let Some(code) = code {
            black = code == "000000";
            7
        } else if let Some(length) = tag(rest) {
            before = '>';
            length
        } else if black
            && !before.is_alphanumeric()
            && let Some((name, [r, g, b])) = found()
        {
            out += &format!("^{r:02X}{g:02X}{b:02X}{name}^000000");
            before = 'x';
            rest = &rest[name.len()..];
            continue;
        } else {
            before = next;
            next.len_utf8()
        };
        out += &rest[..taken];
        rest = &rest[taken..];
    }
    out
}

/// What the quest gives, with its thousands apart; a dash for nothing.
fn amount(value: &str) -> String {
    match value.trim() {
        "" | "0" => "—".to_owned(),
        value => value.parse().map_or_else(|_| value.to_owned(), crate::status::grouped),
    }
}

/// Where the parts of the body stand, from its top.
struct Parts<'a> {
    objectives: f32,
    /// Each line of the objectives, with its top.
    lines: Vec<(f32, Line<'a>)>,
    card: f32,
    reward: f32,
    tall: f32,
}

/// GO's corner in a row.
fn go_at(top: f32) -> [f32; 2] {
    [WIDE - GO[0] - 10.0, top + ((STEP_ROW - GO[1]) * 0.5).floor()]
}

/// The quest's state, in its pill.
fn state(quest: Option<&Quest>, cooldown: bool) -> (&'static str, [u8; 3]) {
    let mut hunts = quest.iter().flat_map(|quest| &quest.hunts).filter(|hunt| hunt.needed > 0).peekable();
    if cooldown {
        ("COOLDOWN", GREY)
    } else if hunts.peek().is_some() && hunts.all(|hunt| hunt.count >= hunt.needed) {
        ("DONE", GREEN)
    } else if quest.is_some_and(|quest| !quest.active) {
        ("ON HOLD", GREY)
    } else {
        ("ACTIVE", BLUE)
    }
}

/// A figure's size on the stage, from its first frame's edges (left, top, right, bottom of the feet's place).
fn figure_scale([left, top, right, _]: [f32; 4]) -> f32 {
    let across = 2.0 * left.abs().max(right.abs());
    (FIGURE[0] / across.max(1.0)).min(FIGURE[1] / (-top).max(1.0)).min(2.0)
}

impl QuestWindow {
    /// Reads the picked quest, once.
    pub fn read(&mut self, texts: &HashMap<u32, QuestText>, navi: &NaviTables, font: &Font) {
        let Some(id) = self.picked.filter(|id| self.read.id != *id || self.read.lines.is_empty()) else { return };
        let Some(text) = texts.get(&id) else {
            self.read = Read { id, ..Read::default() };
            return;
        };
        let (step, rows) = plan(id, text, steps::of(id), texts, navi);
        // People are who its own series of quests links to by name.
        let series = texts.values().filter(|other| other.title == text.title).flat_map(places);
        let people: HashSet<String> = series.map(|(words, ..)| words).chain([step.npc.clone()]).collect();
        let maps: HashSet<&str> = navi.maps.values().map(String::as_str).chain(TOWNS.iter().copied()).collect();
        let people = people.iter().map(String::as_str).filter(|name| !maps.contains(name)).map(|name| (name, GOLD));
        let mut names: Vec<(&str, [u8; 3])> = people.chain(maps.iter().map(|name| (*name, BLUE))).collect();
        names.retain(|(name, _)| name.chars().count() > 2 && text.description.iter().any(|line| line.contains(name)));
        names.sort_by_key(|(name, _)| (std::cmp::Reverse(name.len()), *name));
        let lines = text.description.iter().flat_map(|line| line.split('\n'));
        let mut lines: links::LinkedLines = lines.flat_map(|line| crate::wrap_linked(font, &marked(&highlight(line, &names)), WIDE - 8.0)).collect();
        for (color, words, target) in lines.iter_mut().flatten() {
            *color = match (*color, target) {
                (_, Some(Target::Navi { .. })) if maps.contains(bare(words)) => BLUE,
                (_, Some(Target::Navi { .. })) => GOLD,
                (_, Some(_)) => crate::tipbox::LINK,
                ([0, 0, 0], None) => TEXT,
                (BLUE, None) => BLUE,
                _ => GOLD,
            };
        }
        self.read = Read { id, lines, step, rows, title: None };
    }

    /// The title in large letters, once a quest.
    pub fn write_title(&mut self, gpu: &crate::render::Gpu, texts: &HashMap<u32, QuestText>, font: &Font) {
        let Some(id) = self.picked.filter(|_| self.read.title.is_none()) else { return };
        let title = texts.get(&id).map(|text| text.title.trim()).filter(|title| !title.is_empty()).map_or_else(|| id.to_string(), str::to_owned);
        let room = |size: f32| TITLE_ROOM * rustnarok_client::text::SIZE / size;
        let [large, small] = TITLE_SIZES;
        let size = if font.ui_bold_width(&title) <= room(large) { large } else { small };
        self.read.title = Some(gpu.bold_sized(font, &fit_bold(font, &title, room(size)), TEXT, size));
    }

    /// Whose picture stands on the stage.
    pub fn figure(&self) -> Option<Figure> {
        self.picked.and(self.read.step.figure.clone())
    }

    /// A figure's first frame as it stands on the stage.
    pub fn on_stage(&self, frame: Vec<crate::actor::Placed>) -> Vec<crate::actor::Placed> {
        let sides = |side: usize| frame.iter().flat_map(move |(_, at, size, _)| [at[side], at[side] + size[side]]);
        let edge = |side: usize, most: bool| sides(side).reduce(if most { f32::max } else { f32::min }).unwrap_or(0.0);
        let scale = figure_scale([edge(0, false), edge(1, false), edge(0, true), edge(1, true)]);
        // Its lowest edge a little under the ring's middle.
        let up = (edge(1, true) * scale - SOLES).max(0.0);
        let feet = self.detail.at(offset(STAGE, [QUEST_STAGE[0] * 0.5, (QUEST_FEET - up).floor()]));
        frame.into_iter().map(|(key, at, size, turn)| (key, [feet[0] + at[0] * scale, feet[1] + at[1] * scale], size.map(|side| side * scale), turn)).collect()
    }

    pub(super) fn step_place(&self) -> Option<(String, [i32; 2])> {
        self.read.step.place.clone()
    }

    /// The place a row's GO leads to.
    pub fn go_place(&self, row: usize) -> Option<(String, [i32; 2])> {
        match self.read.rows.get(row)? {
            Row::Go { place, .. } => place.clone(),
            _ => None,
        }
    }

    fn parts<'a>(&'a self, quests: &'a [Quest]) -> Parts<'a> {
        let quest = self.picked.and_then(|id| quests.iter().find(|quest| quest.id == id));
        let hunts: Vec<Line> = quest.iter().flat_map(|quest| &quest.hunts).filter(|hunt| hunt.needed > 0).map(Line::Hunt).collect();
        let hunting = !hunts.is_empty();
        let rows = self.read.rows.iter().enumerate().filter(|(_, row)| !(hunting && matches!(row, Row::Summary(_))));
        let mut all: Vec<Line> = hunts.into_iter().chain(rows.map(|(n, row)| Line::Row(n, row))).collect();
        if all.is_empty() {
            all.push(Line::Nothing);
        }
        let objectives = HEAD + self.read.lines.len().max(1) as f32 * LINE + GAP;
        let mut top = objectives + HEAD + 3.0;
        let lines = all.into_iter().map(|line| {
            let at = top;
            top += match &line {
                Line::Row(_, row) => row.tall(),
                Line::Hunt(_) | Line::Nothing => HUNT_ROW,
            };
            (at, line)
        });
        let lines = lines.collect();
        let card = top + 3.0 - objectives - HEAD;
        let reward = top + 3.0 + GAP;
        Parts { objectives, lines, card, reward, tall: reward + HEAD + TILE[1] + 2.0 }
    }

    /// The rows with a GO: which, its corner in the body, and whether it's the one the stage shows.
    fn gos(&self, quests: &[Quest]) -> Vec<(usize, [f32; 2], bool)> {
        let lines = self.parts(quests).lines;
        let gos = lines.into_iter().filter_map(|(top, line)| match line {
            Line::Row(n, Row::Go { place: Some(place), .. }) => Some((n, go_at(top), Some(place) == self.read.step.place.as_ref())),
            _ => None,
        });
        gos.collect()
    }

    /// A place in the body on screen, as it's scrolled.
    fn in_body(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        self.detail.at([BODY[0] + x, BODY[1] + y - self.detail_scroll])
    }

    /// Whether the pointer is on a part of the body that shows.
    fn on_body(&self, at: [f32; 2], size: [f32; 2], cursor: [f32; 2]) -> bool {
        let [x, y, w, h] = BODY;
        contains(self.detail.at([x, y]), [w, h], cursor) && contains(self.in_body(at), size, cursor)
    }

    pub(super) fn lay_out_glass(&mut self, font: &Font) {
        self.links.clear();
        let [_, top, _, tall] = BODY;
        let [top, bottom] = [top, top + tall].map(|y| self.detail.at([0.0, y])[1]);
        for (row, pieces) in self.read.lines.iter().enumerate() {
            let [mut x, y] = self.in_body([2.0, HEAD + row as f32 * LINE]);
            for (_, words, target) in pieces {
                let width = font.width(words);
                if let Some(target) = target.clone().filter(|target| *target != Target::Tip(None) && y >= top && y + LINE <= bottom) {
                    self.links.push(([x, y, width, LINE], target));
                }
                x += width;
            }
        }
    }

    pub(super) fn scroll_glass(&mut self, rows: i32, cursor: [f32; 2], quests: &[Quest], texts: &HashMap<u32, QuestText>) {
        let parts = self.parts(quests);
        let items = self.picked.and_then(|id| texts.get(&id)).map_or(0, |text| text.reward_items.len());
        if items > 1 && self.on_body([2.0 * TILE_STEP, parts.reward + HEAD], TILE, cursor) {
            self.reward_scroll = (self.reward_scroll as i32 + rows).clamp(0, items as i32 - 1) as usize;
        } else {
            self.detail_scroll = (self.detail_scroll + rows as f32 * LINE).clamp(0.0, (parts.tall - BODY[3]).max(0.0));
        }
    }

    pub(super) fn hit_details_glass(&self, cursor: [f32; 2], quests: &[Quest], texts: &HashMap<u32, QuestText>) -> Hit {
        let on = |[x, y, w, h]: [f32; 4]| contains(self.detail.at([x, y]), [w, h], cursor);
        let [_, close] = glass::tech_title_buttons(SIZE[0]);
        let leads = self.read.step.place.is_some();
        if on(CLOSE) || on(close) {
            Hit::DetailClose
        } else if on(TRACK) && self.trackable(texts) {
            Hit::DetailTrack
        } else if leads && on(NAVIGATE) {
            Hit::DetailNavigate
        } else if leads && on([STAGE[0], STAGE[1], QUEST_STAGE[0], QUEST_STAGE[1]]) {
            Hit::DetailNpc
        } else if let Some((row, ..)) = self.gos(quests).into_iter().find(|(_, corner, _)| self.on_body(*corner, GO, cursor)) {
            Hit::DetailGo(row)
        } else {
            Hit::Detail
        }
    }

    /// The details' controls on screen: "quest_detail_close", "quest_detail_npc" (its picture), "quest_go" (the
    /// other rows' "quest_go:<row>"), "quest_navigate", "quest_track".
    pub(super) fn detail_boxes_glass(&self, quests: &[Quest], texts: &HashMap<u32, QuestText>) -> Vec<(String, [f32; 4])> {
        let place = |[x, y, w, h]: [f32; 4]| {
            let [x, y] = self.detail.at([x, y]);
            [x, y, w, h]
        };
        let mut boxes = vec![("quest_detail_close".to_owned(), place(CLOSE))];
        if self.trackable(texts) {
            boxes.push(("quest_track".into(), place(TRACK)));
        }
        if self.read.step.place.is_some() {
            boxes.push(("quest_navigate".into(), place(NAVIGATE)));
            boxes.push(("quest_detail_npc".into(), place([STAGE[0], STAGE[1], QUEST_STAGE[0], QUEST_STAGE[1]])));
        }
        for (row, corner, main) in self.gos(quests) {
            let [x, y] = self.in_body(corner);
            if self.on_body(corner, GO, [x + GO[0] * 0.5, y + GO[1] * 0.5]) {
                boxes.push((if main { "quest_go".into() } else { format!("quest_go:{row}") }, [x, y, GO[0], GO[1]]));
            }
        }
        boxes
    }

    /// A quest that waits is never on the tracker.
    fn trackable(&self, texts: &HashMap<u32, QuestText>) -> bool {
        self.picked.is_some_and(|id| !texts.get(&id).is_some_and(|text| text.cooldown))
    }

    fn tracked(&self) -> bool {
        self.tracker && self.picked.is_some_and(|id| !self.hidden.contains(&id))
    }

    /// The Track Quest tick: on it also turns the tracker itself on.
    pub(super) fn click_track(&mut self) {
        let Some(id) = self.picked else { return };
        if self.tracked() {
            self.toggle_shown(id);
        } else {
            self.tracker = true;
            if self.hidden.contains(&id) {
                self.toggle_shown(id);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_details_glass<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        messages: &[String],
        quests: &[Quest],
        texts: &HashMap<u32, QuestText>,
        figure: Vec<(&'a Texture, [f32; 2], [f32; 2])>,
        pointer: [f32; 2],
    ) {
        let Some(id) = self.picked else { return };
        let at = |local: [f32; 2]| self.detail.at(local);
        let hit = self.hit(pointer, quests, texts);
        let quest = quests.iter().find(|quest| quest.id == id);
        let text = texts.get(&id).cloned().unwrap_or_default();
        let step = &self.read.step;
        let caption = "QUEST DETAILS";
        glass.tech.draw_closing_frame(layer, glass, at([0.0; 2]), SIZE, caption, font.ui_bold_width(caption), pointer);

        // The banner: its castle, the scroll, the pills, the title and where to go.
        let [x, y, w, h] = HERO;
        glass.guide.banner.draw(layer, at([x, y]), [w, h]);
        if let Some(art) = icons.get(crate::tipbox::ART_KEY).and_then(Option::as_ref) {
            let across = (art.size[0] * (h - 4.0) / art.size[1]).floor();
            layer.sprites.push((art, at([x + w - across - 2.0, y + 2.0]), [across, h - 4.0]));
        }
        glass.slot_hover.draw(layer, at([x + 9.0, y + 9.0]), [48.0, 48.0]);
        let scroll = &glass.quest.scroll;
        layer.sprites.push((scroll, at([x + 17.0, y + 17.0]), scroll.size));
        let mut left = x + 67.0;
        let (status, color) = state(quest, text.cooldown);
        for (words, color) in [("QUEST", GOLD), (status, color)] {
            let across = font.label_width(words, true).ceil() + 16.0;
            glass.item_card.pill(color).draw(layer, at([left, y + 6.0]), [across, 17.0]);
            shadowed(layer, words.to_owned(), centred_text(font, at([left, y + 6.0]), [across, 17.0], words, true), color, true);
            left += across + 6.0;
        }
        if let Some(title) = &self.read.title {
            layer.sprites.push((title, at([x + 67.0, y + 35.0 - (title.size[1] * 0.5).floor()]), title.size));
        }
        let mut room = w - 67.0 - 22.0;
        let deadline = quest.map_or(0, |quest| quest.end);
        if let Some(line) = deadline_line(messages.get(DEADLINE_MESSAGE).map_or("", String::as_str), deadline, crate::char_select::local_offset()) {
            let across = font.width(&line).ceil();
            shadowed(layer, line, at([x + w - across - 10.0, y + 46.0]), HEAVY_TEXT, false);
            room -= across + 10.0;
        }
        if !step.town.is_empty() {
            let pin = &glass.guide.pin;
            layer.sprites.push((pin, at([x + 67.0, y + 47.0]), pin.size));
            shadowed(layer, window::fit(font, &step.town, room), at([x + 80.0, y + 46.0]), MUTED, false);
        }

        self.draw_body(layer, tooltip, chrome, glass, icons, items, font, messages, &text, &self.parts(quests), hit, pointer);

        // The stage with the one to see, and the nameplate under it.
        layer.sprites.push((&glass.guide.divider, at([DIVIDER, 46.0]), [1.0, 342.0]));
        head(layer, glass, font, at([RIGHT, 45.0]), "TARGET NPC", QUEST_STAGE[0]);
        layer.sprites.push((&glass.quest.stage, at(STAGE), QUEST_STAGE));
        if figure.is_empty() {
            let nobody = &glass.quest.nobody;
            layer.sprites.push((nobody, at(offset(STAGE, [(QUEST_STAGE[0] - nobody.size[0]) * 0.5, QUEST_FEET - nobody.size[1]])), nobody.size));
        }
        layer.sprites.extend(figure);
        let [x, y, w, h] = PLATE;
        (if hit == Some(Hit::DetailNpc) { &glass.slot_hover } else { &glass.slot }).draw(layer, at([x, y]), [w, h]);
        let name = if step.npc.is_empty() { if step.place.is_some() { "Quest NPC" } else { "No target" } } else { &step.npc };
        let name = fit_bold(font, name, w - 14.0);
        let line = font.line_height();
        let top = if step.town.is_empty() { ((h - line) * 0.5).floor() } else { 6.0 };
        shadowed(layer, name.clone(), at([x + ((w - font.ui_bold_width(&name)) * 0.5).floor(), y + top]), TEXT, true);
        if !step.town.is_empty() {
            let (pin, town) = (&glass.guide.pin, window::fit(font, &step.town, w - 32.0));
            let from = x + ((w - font.width(&town) - 13.0) * 0.5).floor();
            layer.sprites.push((pin, at([from, y + 25.0]), pin.size));
            shadowed(layer, town, at([from + 13.0, y + 24.0]), MUTED, false);
        }

        // The foot.
        layer.sprites.push((&glass.tech.rule_line, at([10.0, 392.0]), [SIZE[0] - 20.0, 1.0]));
        if self.trackable(texts) {
            let [x, y, _, h] = TRACK;
            let tick = &glass.tech.tick[usize::from(self.tracked())];
            layer.sprites.push((tick, at([x + 2.0, y + ((h - tick.size[1]) * 0.5).floor()]), tick.size));
            let (words, top) = ("Track Quest", y + ((h - line) * 0.5).floor());
            shadowed(layer, words.to_owned(), at([x + 23.0, top]), if hit == Some(Hit::DetailTrack) { GOLD_TEXT } else { TEXT }, true);
            shadowed(layer, "Pin to HUD tracker".to_owned(), at([x + 32.0 + font.ui_bold_width(words), top]), MUTED, false);
        }
        if step.place.is_some() {
            let [x, y, w, h] = NAVIGATE;
            icon_button(layer, glass, font, at([x, y]), [w, h], "AUTO WALK", &glass.quest.compass, true, hit == Some(Hit::DetailNavigate));
        }
        let [x, y, w, h] = CLOSE;
        glass::draw_label_button(layer, glass, font, at([x, y]), [w, h], "CLOSE", false, true, contains(at([x, y]), [w, h], pointer));
    }

    /// What the quest says, what to do and what it gives, cut to the room under the banner.
    #[allow(clippy::too_many_arguments)]
    fn draw_body<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        messages: &[String],
        text: &QuestText,
        parts: &Parts<'_>,
        hit: Option<Hit>,
        pointer: [f32; 2],
    ) {
        let at = |local: [f32; 2]| self.in_body(local);
        let line = font.line_height();
        let [x, y] = self.detail.at([BODY[0], BODY[1]]);
        layer.clipped(Some([x, y, BODY[2], BODY[3]]));
        head(layer, glass, font, at([0.0; 2]), "DESCRIPTION", WIDE);
        for (row, pieces) in self.read.lines.iter().enumerate() {
            let [mut x, y] = at([2.0, HEAD + row as f32 * LINE]);
            for (color, words, target) in pieces {
                let width = font.width(words);
                let link = target.as_ref().is_some_and(|target| *target != Target::Tip(None));
                let over = link && contains([x, y], [width, LINE], pointer);
                shadowed(layer, words.clone(), [x, y], if over { TEXT } else { *color }, false);
                if link {
                    layer.sprites.push((if *color == GOLD { &glass.tech.line_gold } else { &glass.tech.line_cyan }, [x, y + line - 1.0], [width, 1.0]));
                }
                x += width;
            }
        }

        head(layer, glass, font, at([0.0, parts.objectives]), "OBJECTIVES", WIDE);
        glass.slot.draw(layer, at([0.0, parts.objectives + HEAD]), [WIDE, parts.card]);
        let icon = |layer: &mut Layer<'a>, icon: LogIcon, top: f32, tall: f32| {
            layer.sprites.push((glass.log.icon(icon), at([10.0, top + ((tall - 18.0) * 0.5).floor()]), [18.0; 2]));
        };
        // Numbered when there's an order to them; one that will do for the one before takes no number.
        let counts = |line: &Line| !matches!(line, Line::Row(_, Row::Then { .. } | Row::Go { or: true, .. }));
        let many = parts.lines.iter().filter(|(_, line)| counts(line)).count() > 1;
        let mut number = 0;
        for (n, &(top, ref line_is)) in parts.lines.iter().enumerate() {
            if n > 0 {
                layer.sprites.push((&glass.divider, at([10.0, top]), [WIDE - 20.0, 1.0]));
            }
            let mut numbered = String::new();
            if counts(line_is) && many {
                number += 1;
                numbered = format!("{number}. ");
            }
            // One line in the middle of its row, with a count at the right in green once it's enough.
            let plain = |layer: &mut Layer<'a>, words: &str, count: Option<(String, bool)>, color: [u8; 3], tall: f32| {
                let across = count.as_ref().map_or(0.0, |(count, _)| font.width(count).ceil() + 10.0);
                let y = top + ((tall - line) * 0.5).floor();
                shadowed(layer, window::fit(font, words, WIDE - 48.0 - across), at([38.0, y]), color, false);
                if let Some((count, done)) = count {
                    shadowed(layer, count, at([WIDE - across, y]), if done { GREEN } else { MUTED }, false);
                }
            };
            match line_is {
                Line::Nothing => {
                    icon(layer, LogIcon::Swords, top, HUNT_ROW);
                    shadowed(layer, "Monster".to_owned(), at([38.0, top + 3.0]), TEXT, false);
                    shadowed(layer, "No hunting targets".to_owned(), at([38.0, top + 18.0]), glass::DISABLED, false);
                }
                Line::Hunt(hunt) => {
                    icon(layer, LogIcon::Swords, top, HUNT_ROW);
                    // The tracker's line without its count, and the count over a bar.
                    let shown = crate::quest_tracker::hunt_line(hunt, messages).unwrap_or_default();
                    let name = crate::memorial::plain(shown.rsplit_once(" ( ").map_or(shown.as_str(), |(name, _)| name));
                    let done = hunt.count >= hunt.needed;
                    let count = format!("{} / {}", hunt.count, hunt.needed);
                    let across = font.width(&count).ceil();
                    let words = window::fit(font, &format!("{numbered}Defeat {name}"), WIDE - 38.0 - across - 24.0);
                    shadowed(layer, words, at([38.0, top + 4.0]), TEXT, false);
                    shadowed(layer, count, at([WIDE - 10.0 - across, top + 4.0]), if done { GREEN } else { MUTED }, false);
                    let long = WIDE - 48.0;
                    layer.sprites.push((&glass.guide.track, at([38.0, top + 23.0]), [long, 6.0]));
                    let part = (f32::from(hunt.count) / f32::from(hunt.needed)).min(1.0);
                    if part > 0.0 {
                        layer.sprites.push((&glass.guide.fill, at([39.0, top + 23.0]), [((long - 2.0) * part).max(1.0), 6.0]));
                    }
                }
                Line::Row(_, Row::Summary(words)) => {
                    icon(layer, LogIcon::Scroll, top, DO_ROW);
                    plain(layer, &format!("{numbered}{words}"), None, TEXT, DO_ROW);
                }
                Line::Row(_, Row::Do(own, words)) => {
                    icon(layer, *own, top, DO_ROW);
                    plain(layer, &format!("{numbered}{words}"), None, TEXT, DO_ROW);
                }
                Line::Row(_, Row::Item(item, count)) => {
                    icon(layer, LogIcon::Bag, top, DO_ROW);
                    let have = self.have.get(item).copied().unwrap_or(0);
                    let words = format!("{numbered}Bring {count}x {}", crate::inventory::item_name(items, *item, true, 0));
                    plain(layer, &words, Some((format!("{have} / {count}"), have >= *count)), TEXT, DO_ROW);
                }
                Line::Row(n, Row::Go { words, town, place, .. }) => {
                    icon(layer, LogIcon::Bubble, top, STEP_ROW);
                    let room = WIDE - 38.0 - if place.is_some() { GO[0] + 20.0 } else { 10.0 };
                    let down = if town.is_empty() { ((STEP_ROW - line) * 0.5).floor() } else { 4.0 };
                    shadowed(layer, fit_bold(font, &format!("{numbered}{words}"), room), at([38.0, top + down]), TEXT, true);
                    if !town.is_empty() {
                        shadowed(layer, window::fit(font, town, room), at([38.0, top + 21.0]), MUTED, false);
                    }
                    if place.is_some() {
                        icon_button(layer, glass, font, at(go_at(top)), GO, "GO", &glass.tip.go, false, hit == Some(Hit::DetailGo(*n)));
                    }
                }
                Line::Row(_, Row::Then { words, town }) => {
                    let arrow = &glass.tip.go;
                    layer.sprites.push((
                        arrow,
                        at([19.0 - (arrow.size[0] * 0.5).floor(), top + ((if town.is_empty() { DO_ROW } else { STEP_ROW } - arrow.size[1]) * 0.5).floor()]),
                        arrow.size,
                    ));
                    if town.is_empty() {
                        plain(layer, words, None, GREY, DO_ROW);
                    } else {
                        shadowed(layer, window::fit(font, words, WIDE - 48.0), at([38.0, top + 4.0]), GREY, false);
                        shadowed(layer, window::fit(font, town, WIDE - 48.0), at([38.0, top + 21.0]), MUTED, false);
                    }
                }
            }
        }

        head(layer, glass, font, at([0.0, parts.reward]), "REWARD", WIDE);
        let item = text.reward_items.get(self.reward_scroll).or(text.reward_items.first());
        let item_name = item.map(|&(item, count)| (crate::inventory::item_name(items, item, true, 0), count));
        let which = if text.reward_items.len() > 1 { format!("Item {}/{}", self.reward_scroll + 1, text.reward_items.len()) } else { "Item".to_owned() };
        let given = item_name.as_ref().map_or_else(|| "—".to_owned(), |(name, count)| if *count > 1 { format!("{count}x {name}") } else { name.clone() });
        let tiles = [("Base Exp".to_owned(), amount(&text.reward_exp)), ("Job Exp".to_owned(), amount(&text.reward_job_exp)), (which, given.clone())];
        for (n, (label, value)) in tiles.into_iter().enumerate() {
            let corner = [n as f32 * TILE_STEP, parts.reward + HEAD];
            glass.slot.draw(layer, at(corner), TILE);
            let own = item.filter(|_| n == 2).and_then(|(item, _)| items.get(item)).and_then(|info| icons.get(&crate::inventory::icon_path(info, true)));
            let picture = own.and_then(Option::as_ref).unwrap_or(&glass.quest.rewards[n]);
            layer.sprites.push((picture, at(offset(corner, [19.0 - picture.size[0] * 0.5, 21.0 - picture.size[1] * 0.5].map(f32::floor))), picture.size));
            shadowed(layer, label, at(offset(corner, [38.0, 5.0])), MUTED, false);
            shadowed(layer, window::fit(font, &value, TILE[0] - 43.0), at(offset(corner, [38.0, 21.0])), TEXT, false);
            if n == 2 && item.is_some() && self.on_body(corner, TILE, pointer) {
                window::tooltip(tooltip, chrome, font, &given, at(offset(corner, [0.0, -24.0])), [255; 3]);
            }
        }
        layer.clipped(None);
        let bar = window::ScrollBar {
            at: self.detail.at([LEFT + WIDE + 2.0, BODY[1]]),
            height: BODY[3],
            shown: BODY[3] as usize,
            rows: parts.tall as usize,
            first: self.detail_scroll as usize,
            size: 7.0,
        };
        if parts.tall > BODY[3] {
            glass::draw_scroll_bar(layer, glass, &bar);
        }
    }
}

/// A part's name in gold, and a line from a diamond to its end.
fn head<'a>(layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, [x, y]: [f32; 2], words: &str, wide: f32) {
    shadowed(layer, words.to_owned(), [x, y], GOLD, true);
    let bullet = &glass.tech.bullet_diamond;
    let from = x + font.ui_bold_width(words).ceil() + 8.0;
    let middle = y + (font.line_height() * 0.5).floor();
    layer.sprites.push((bullet, [from, middle - (bullet.size[1] * 0.5).floor()], bullet.size));
    let from = from + bullet.size[0] + 1.0;
    layer.sprites.push((&glass.log.rule, [from, middle], [(x + wide - from).max(0.0), 1.0]));
}

/// A blue button with an icon before its word, or (`!first`) after it.
#[allow(clippy::too_many_arguments)]
fn icon_button<'a>(
    layer: &mut Layer<'a>,
    glass: &'a glass::Assets,
    font: &Font,
    corner: [f32; 2],
    size: [f32; 2],
    words: &str,
    icon: &'a Texture,
    first: bool,
    over: bool,
) {
    glass.tech.btn_primary[usize::from(over)].draw(layer, corner, size);
    let (word, gap) = (font.ui_bold_width(words), 5.0);
    let from = ((size[0] - word - gap - icon.size[0]) * 0.5).floor();
    let (icon_at, word_at) = if first { (from, from + icon.size[0] + gap) } else { (from + word + gap, from) };
    layer.sprites.push((icon, offset(corner, [icon_at.floor(), ((size[1] - icon.size[1]) * 0.5).floor()]), icon.size));
    let place = offset(corner, [word_at.floor(), ((size[1] - font.line_height()) * 0.5).floor()]);
    shadowed(layer, words.to_owned(), place, if over { GOLD_TEXT } else { TEXT }, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustnarok_client::lua::NaviNpc;

    fn navi() -> NaviTables {
        let maps = [("town", "Old Town"), ("castle", "Town Castle")].map(|(map, name)| (map.to_owned(), name.to_owned()));
        let guard = NaviNpc { map: "castle".into(), name: "Guard#1".into(), cell: [21, 30], job: 105 };
        NaviTables { maps: maps.into(), npcs: vec![guard], ..NaviTables::default() }
    }

    fn quest(line: &str, summary: &str) -> QuestText {
        QuestText { title: "Q".into(), description: vec![line.into()], summary: summary.into(), ..QuestText::default() }
    }

    fn link(words: &str, map: &str, x: i32) -> String {
        format!("<NAVI>[{words}]<INFO>{map},{x},30,0,101,0</INFO></NAVI>")
    }

    #[test]
    fn finds_where_a_quest_leads() {
        let navi = navi();
        // Its own NPC goes first, named by the one green name.
        let own = QuestText { npc_map: "Castle".into(), npc: Some([20, 30]), ..quest("See the ^009900Captain^000000.", "") };
        let place = Some(("castle".to_owned(), [20, 30]));
        assert_eq!(step(&own, &navi), Step { npc: "Captain".into(), place: place.clone(), town: "Town Castle".into(), figure: Some(Figure::Job(105)) });
        // With no name of its own, the tables'.
        assert_eq!(step(&QuestText { description: vec!["Go.".into()], ..own }, &navi).npc, "Guard");
        // Of two links the one its summary names, else the last.
        let line = format!("{} sent you to {}.", link("Ann", "town", 5), link("Bob", "castle", 20));
        assert_eq!(step(&quest(&line, "Back to Ann"), &navi).npc, "Ann");
        assert_eq!(step(&quest(&line, ""), &navi), Step { npc: "Bob".into(), place, town: "Town Castle".into(), figure: Some(Figure::Job(105)) });
        // A map the tables don't have leads nowhere, and so does a quest with no place.
        assert_eq!(step(&quest(&link("Cat", "sea", 1), ""), &navi).place, None);
        assert_eq!(step(&quest("Rest.", ""), &navi), Step::default());
    }

    #[test]
    fn colours_names_outside_links_and_colours() {
        let names = [("Town Castle", BLUE), ("Town", BLUE), ("Ann", GOLD)];
        let shown = |line: &str| highlight(line, &names);
        assert_eq!(shown("Ann is in Town Castle."), "^F6CE72Ann^000000 is in ^82D4FATown Castle^000000.");
        for same in ["Annie, Downtown", "^0000FFAnn^000000", "<NAVI>[Ann]<INFO>town,1,2</INFO></NAVI>", "è ^9"] {
            assert_eq!(shown(same), same);
        }
    }

    #[test]
    fn the_details_take_presses_where_they_draw() {
        window::TEST_GLASS.set(true);
        let texts = HashMap::from([(7, quest(&format!("See {}.", link("Bob", "castle", 20)), "Talk to Bob")), (8, quest("Rest.", ""))]);
        let quests = [7, 8].map(|id| Quest { id, active: true, ..Quest::default() });
        let (mut window, font) = (QuestWindow::default(), Font::load());
        window.open();
        window.pick(7, [1024.0, 768.0]);
        window.read(&texts, &navi(), &font);
        window.lay_out(&font, &quests, &texts);
        // Side by side on the smallest screen.
        assert_eq!((window.frame.position[0] + GLASS_SIZE[0], window.detail.position[0] + SIZE[0]), (window.detail.position[0], 1023.0));
        let boxes = window.button_boxes(&quests, &texts);
        for (name, hit) in [
            ("quest_detail_close", Hit::DetailClose),
            ("quest_detail_npc", Hit::DetailNpc),
            ("quest_go", Hit::DetailGo(0)),
            ("quest_navigate", Hit::DetailNavigate),
            ("quest_track", Hit::DetailTrack),
        ] {
            let [x, y, w, h] = boxes.iter().find(|(own, _)| own == name).unwrap().1;
            assert_eq!(window.hit([x + w * 0.5, y + h * 0.5], &quests, &texts), Some(hit), "{name}");
        }
        let [x, y, w, h] = window.links[0].0;
        assert!(links::at(&window.links, [x + w * 0.5, y + h * 0.5]).is_some());
        assert_eq!(window.npc_place(&texts), Some(("castle".into(), [20, 30])));
        // One that leads nowhere has no GO or NAVIGATE.
        window.pick(8, [1024.0, 768.0]);
        window.read(&texts, &navi(), &font);
        let boxes = window.button_boxes(&quests, &texts);
        assert!(["quest_go", "quest_navigate", "quest_detail_npc"].iter().all(|gone| boxes.iter().all(|(name, _)| name != gone)));
        assert_eq!(window.npc_place(&texts), None);
    }

    #[test]
    fn plans_a_quests_steps() {
        let navi = navi();
        let spot = |name: &str, map: &str, cell| steps::Spot { map: map.into(), cell, sprite: "4_M_A".into(), name: name.into() };
        let line = format!("{} sent you to {}.", link("Ann", "town", 5), link("the mill", "town", 60));
        let texts = HashMap::from([(8, QuestText { cooldown: true, ..quest("", "") })]);
        let steps = steps::Steps {
            at: vec![spot("Bob", "castle", [90, 90]), spot("Cat", "sea", [1, 1])],
            by: vec![spot("", "town", [5, 30])],
            items: vec![(512, 3)],
            next: Some(8),
            ..Default::default()
        };
        let (own, rows) = plan(7, &quest(&line, "3 apples"), Some(&steps), &texts, &navi);
        // The scripts' NPC, not the place the words name on the way; its giver is no step.
        assert_eq!((own.npc.as_str(), &own.place, &own.figure), ("Bob", &Some(("castle".into(), [90, 90])), &Some(Figure::Named("4_M_A".into()))));
        let go = |words: &str, town: &str, place: Option<(&str, [i32; 2])>, or| Row::Go {
            words: words.into(),
            town: town.into(),
            place: place.map(|(map, cell)| (map.into(), cell)),
            or,
        };
        let then = |words: &str| Row::Then { words: words.into(), town: String::new() };
        let wanted = [
            Row::Item(512, 3),
            go("Visit the mill", "Old Town", Some(("town", [60, 30])), false),
            go("Talk to Bob", "Town Castle", Some(("castle", [90, 90])), false),
            go("or talk to Cat", "", None, true),
            then("Then: done, until you can take it again"),
        ];
        assert_eq!(rows, wanted);
        // What follows is with him again only where he stands; another Bob elsewhere is another.
        let texts = HashMap::from([(8, quest(&link("Bob", "castle", 90), "")), (9, quest(&link("Bob", "town", 60), ""))]);
        for (next, words, town) in [(8, "Then: talk to Bob", "Town Castle"), (9, "Then: talk to Bob", "Old Town")] {
            let steps = steps::Steps { at: vec![spot("Bob", "castle", [90, 30])], next: Some(next), ..Default::default() };
            let words = if next == 8 { format!("{words} again") } else { words.to_owned() };
            // No quest 8 or 9 is in the scripts, so their own words say where.
            assert_eq!(plan(7, &quest("", ""), Some(&steps), &texts, &navi).1.last(), Some(&Row::Then { words, town: town.into() }));
        }
        // The talks on the way come in order, the same one twice too.
        let steps = steps::Steps {
            at: vec![spot("Bob", "castle", [90, 90])],
            via: [("Bob", "castle", [90, 90]), ("Ann", "town", [5, 30]), ("Ann", "town", [5, 30]), ("Bob", "castle", [90, 90])]
                .map(|(name, map, cell)| spot(name, map, cell))
                .into(),
            ..Default::default()
        };
        let rows = plan(7, &quest(&line, ""), Some(&steps), &texts, &navi).1;
        let talks: Vec<&str> = rows.iter().filter_map(|row| if let Row::Go { words, .. } = row { Some(words.as_str()) } else { None }).collect();
        assert_eq!(talks, ["Talk to Bob", "Talk to Ann (2 times)", "Talk to Bob (2 times)"]);
        // With no script, its own words.
        let (_, rows) = plan(7, &quest(&link("Bob", "castle", 20), "Rest"), None, &texts, &navi);
        assert_eq!(rows, [Row::Summary("Rest".into()), go("Talk to Bob", "Town Castle", Some(("castle", [20, 30])), false)]);
    }

    #[test]
    fn tells_a_quests_state_and_what_it_gives() {
        let hunt = |count: u16| rustnarok_client::net::Hunt { count, needed: 3, ..Default::default() };
        let quest = |active: bool, counts: &[u16]| Quest { active, hunts: counts.iter().map(|&count| hunt(count)).collect(), ..Quest::default() };
        let words = |quest: Quest, cooldown: bool| state(Some(&quest), cooldown).0;
        assert_eq!(words(quest(true, &[]), false), "ACTIVE");
        assert_eq!(words(quest(true, &[3, 1]), false), "ACTIVE");
        assert_eq!(words(quest(true, &[3, 3]), false), "DONE");
        assert_eq!(words(quest(false, &[]), false), "ON HOLD");
        assert_eq!(words(quest(true, &[3]), true), "COOLDOWN");
        assert_eq!(["", "0", "4300000", "a lot"].map(amount), ["—", "—", "4,300,000", "a lot"]);
    }
}
