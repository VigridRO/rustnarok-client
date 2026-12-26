//! A map's page as an atlas: its monsters by number, the places its spawns name, its portals, and the floors beside it.

use std::collections::HashMap;

use super::db_model::{Page, atoi, field};

/// From here on a respawn is slow enough for a monster to be rare, on a map where most are back sooner.
const RARE: u32 = 60;
/// How many places are marked at most.
const PLACES: usize = 60;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mob {
    pub id: String,
    pub name: String,
    pub count: i64,
    /// As the server says it: "5s", "2h 30m"; "" when a script decides.
    pub respawn: String,
    pub seconds: u32,
    pub rare: bool,
}

impl Mob {
    pub fn wait(&self) -> &str {
        if self.respawn.is_empty() { "special" } else { &self.respawn }
    }
}

/// Where spawns that say so are: several close together are one place.
#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    pub cell: [f32; 2],
    /// In cells.
    pub reach: f32,
    pub count: i64,
    /// The one there are most of, and how many of that.
    pub mob: String,
    pub name: String,
    pub most: i64,
    /// How long that takes to come back when it's a rare one.
    pub rare: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Portal {
    pub cell: [f32; 2],
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Atlas {
    pub map: String,
    /// The most common first.
    pub mobs: Vec<Mob>,
    pub total: i64,
    /// Id, name, cell.
    pub npcs: Vec<(String, String, String)>,
    /// Item, name, rate.
    pub drops: Vec<(String, String, String)>,
    pub clusters: Vec<Cluster>,
    /// How many of the monsters have no place of their own.
    pub anywhere: i64,
    pub portals: Vec<Portal>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Order {
    #[default]
    Count,
    Respawn,
    Name,
}

/// "2h 30m", "3m", "5s" in seconds.
pub fn seconds(text: &str) -> u32 {
    let part = |word: &str| {
        let (number, unit) = word.split_at_checked(word.len().checked_sub(1)?)?;
        let unit = match unit {
            "h" => 3600,
            "m" => 60,
            "s" => 1,
            _ => return None,
        };
        number.parse::<u32>().ok()?.checked_mul(unit)
    };
    text.split_whitespace().filter_map(part).sum()
}

impl Atlas {
    pub fn of(page: &Page) -> Self {
        let lines = |tag: &'static str| page.lines.iter().filter(move |(own, _)| own == tag).map(|(_, fields)| fields);
        let text = |fields: &[String], at: usize| field(fields, at).to_owned();
        let mut mobs: Vec<Mob> = lines("mobhere")
            .map(|line| Mob {
                id: text(line, 0),
                name: text(line, 1),
                count: atoi(field(line, 2)).max(0).into(),
                respawn: text(line, 3),
                seconds: seconds(field(line, 3)),
                rare: false,
            })
            .collect();
        mobs.sort_by_key(|mob| std::cmp::Reverse(mob.count));
        // A line for each time to come back: one monster all the same, with the time most of them have.
        let mut one: Vec<Mob> = Vec::new();
        for mob in mobs {
            match one.iter_mut().find(|own| own.id == mob.id) {
                Some(own) => own.count += mob.count,
                None => one.push(mob),
            }
        }
        let mut mobs = one;
        mobs.sort_by_key(|mob| std::cmp::Reverse(mob.count));
        let usual = usual(&mobs);
        let slow = |seconds: u32| seconds >= RARE && seconds > usual;
        for mob in &mut mobs {
            mob.rare = mob.respawn.is_empty() || slow(mob.seconds);
        }
        let total = mobs.iter().map(|mob| mob.count).sum();
        let cell = |line: &[String], at: usize| [atoi(field(line, at)) as f32, atoi(field(line, at + 1)) as f32];
        let spots: Vec<(Cluster, i64)> = lines("mapspawn")
            .filter_map(|line| {
                let mob = mobs.iter().find(|mob| mob.id == field(line, 0))?;
                let count = i64::from(atoi(field(line, 1)).max(1));
                let [x, y] = cell(line, 4);
                let rare = slow(seconds(field(line, 6))).then(|| text(line, 6));
                Some((Cluster { cell: cell(line, 2), reach: x.max(y).max(1.0), count, mob: mob.id.clone(), name: mob.name.clone(), most: count, rare }, count))
            })
            .collect();
        let placed: i64 = spots.iter().map(|(_, count)| count).sum();
        Self {
            map: field(&page.head, 0).to_owned(),
            total,
            npcs: lines("npchere").map(|line| (text(line, 0), text(line, 1), format!("{}, {}", field(line, 2), field(line, 3)))).collect(),
            drops: lines("mapdrop").map(|line| (text(line, 0), text(line, 1), text(line, 2))).collect(),
            clusters: clusters(spots.into_iter().map(|(spot, _)| spot).collect()),
            anywhere: (total - placed).max(0),
            portals: lines("mapwarp").map(|line| Portal { cell: cell(line, 0), to: text(line, 2) }).collect(),
            mobs,
        }
    }

    /// The monsters but for the most common one, in this order.
    pub fn rest(&self, order: Order) -> Vec<&Mob> {
        let mut rest: Vec<&Mob> = self.mobs.iter().skip(1).collect();
        match order {
            Order::Count => {}
            // The slowest first: those a player looks for. A script's own is slower than any.
            Order::Respawn => rest.sort_by_key(|mob| std::cmp::Reverse(if mob.respawn.is_empty() { u32::MAX } else { mob.seconds })),
            Order::Name => rest.sort_by(|a, b| a.name.cmp(&b.name)),
        }
        rest
    }

    pub fn percent(&self, count: i64) -> u8 {
        if self.total <= 0 { 0 } else { ((count * 100 + self.total / 2) / self.total).clamp(0, 100) as u8 }
    }
}

/// How long most of a map's monsters take to come back.
fn usual(mobs: &[Mob]) -> u32 {
    let mut times: HashMap<u32, i64> = HashMap::new();
    for mob in mobs {
        *times.entry(mob.seconds).or_default() += mob.count;
    }
    times.into_iter().max_by_key(|&(seconds, count)| (count, std::cmp::Reverse(seconds))).map_or(0, |(seconds, _)| seconds)
}

/// The places, the fullest first: spots nearer than their reach are one. Rare ones stay on their own.
fn clusters(mut spots: Vec<Cluster>) -> Vec<Cluster> {
    spots.sort_by_key(|spot| std::cmp::Reverse(spot.count));
    let mut out: Vec<Cluster> = Vec::new();
    for spot in spots {
        let near = |own: &&mut Cluster| {
            let apart = (own.cell[0] - spot.cell[0]).hypot(own.cell[1] - spot.cell[1]);
            // The same rare monster close by is one mark too.
            let alike = own.rare.is_none() && spot.rare.is_none() || own.rare.is_some() && own.mob == spot.mob;
            alike && apart < own.reach.max(spot.reach).clamp(12.0, 40.0)
        };
        let Some(own) = out.iter_mut().find(near) else {
            out.push(spot);
            continue;
        };
        let share = spot.count as f32 / (own.count + spot.count) as f32;
        let apart = (own.cell[0] - spot.cell[0]).hypot(own.cell[1] - spot.cell[1]);
        own.reach = own.reach.max(apart * (1.0 - share) + spot.reach * share);
        own.cell = [0, 1].map(|axis| own.cell[axis] + (spot.cell[axis] - own.cell[axis]) * share);
        own.count += spot.count;
        if own.mob == spot.mob {
            own.most += spot.count;
        }
    }
    // Rare ones are what a player looks for: they go first when there's no room for all.
    out.sort_by_key(|own| (own.rare.is_none(), std::cmp::Reverse(own.count)));
    out.truncate(PLACES);
    out
}

/// The end of a floor's name: "Cursed Abbey Dungeon F1" is ("Cursed Abbey Dungeon", "F1").
fn floor(name: &str) -> Option<(&str, &str)> {
    let (stem, last) = name.trim().rsplit_once(' ')?;
    let digits = |text: &str| !text.is_empty() && text.len() <= 2 && text.bytes().all(|byte| byte.is_ascii_digit());
    let is_floor = ["F", "B"].iter().any(|mark| last.strip_prefix(mark).is_some_and(digits) || last.strip_suffix(mark).is_some_and(digits));
    is_floor.then_some((stem, last))
}

fn level(label: &str) -> i32 {
    let number: i32 = label.trim_matches(['F', 'B']).parse().unwrap_or(0);
    if label.contains('B') { -number } else { number }
}

/// The map's own floor and those beside it, the highest first: (map, "F2"). Empty for a map that is no floor.
pub fn floors(map: &str, names: &HashMap<String, String>) -> Vec<(String, String)> {
    let stem_of = |map: &str| map.trim_end_matches(|character: char| character.is_ascii_digit()).to_owned();
    let Some((stem, _)) = names.get(map).and_then(|name| floor(name)) else { return Vec::new() };
    let own = stem_of(map);
    let mut out: Vec<(String, String)> = names
        .iter()
        .filter(|(map, _)| stem_of(map) == own)
        .filter_map(|(map, name)| floor(name).filter(|(other, _)| *other == stem).map(|(_, label)| (map.clone(), label.to_owned())))
        .collect();
    out.sort_by(|a, b| level(&b.1).cmp(&level(&a.1)).then_with(|| a.0.cmp(&b.0)));
    // Two maps with one floor's name: the one that's open, else the first.
    let mut kept: Vec<(String, String)> = Vec::new();
    for floor in out {
        match kept.last_mut().filter(|last| last.1 == floor.1) {
            Some(last) if floor.0 == map => *last = floor,
            Some(_) => {}
            None => kept.push(floor),
        }
    }
    if kept.len() > 1 { kept } else { Vec::new() }
}

/// What kind of map its file's name says it is.
pub fn kind(map: &str, floor: bool) -> Option<&'static str> {
    if map.contains("fild") {
        Some("FIELD")
    } else if floor || map.contains("dun") {
        Some("DUNGEON")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::db_model::parse_page;
    use super::*;

    fn atlas(lines: &[&str]) -> Atlas {
        let lines: Vec<String> = std::iter::once("map abbey01").chain(lines.iter().copied()).map(|line| format!("[vgauto] db {line}")).collect();
        Atlas::of(&parse_page(&lines))
    }

    #[test]
    fn reads_a_map() {
        let own =
            atlas(&["mobhere 2|Swift Banshee|3|3m", "mobhere 1|Banshee|96|5s", "mobhere 1|Banshee|1|1h", "npchere 9|Guide|10|20", "mapwarp 321|102|abbey02"]);
        assert_eq!((own.map.as_str(), own.total, own.anywhere, own.percent(97)), ("abbey01", 100, 100, 97));
        assert_eq!((own.mobs[0].name.as_str(), own.mobs[0].rare, own.mobs[1].rare), ("Banshee", false, true));
        assert_eq!(own.portals, [Portal { cell: [321.0, 102.0], to: "abbey02".into() }]);
        assert_eq!((own.npcs[0].2.as_str(), own.clusters.len(), own.rest(Order::Name)[0].name.as_str()), ("10, 20", 0, "Swift Banshee"));
        assert_eq!((seconds("2h 30m"), seconds("5s"), seconds(""), seconds("later")), (9000, 5, 0, 0));
        assert_eq!(Atlas::default().percent(3), 0);
        // Where everything takes two minutes, only what takes longer is rare.
        let slow = atlas(&["mobhere 1|Savage|8|2m", "mobhere 2|Poring|5|2m", "mobhere 3|Baphomet|1|2h", "mobhere 4|Ghost|1|"]);
        assert_eq!(slow.mobs.iter().map(|mob| mob.rare).collect::<Vec<_>>(), [false, false, true, true]);
    }

    #[test]
    fn spawns_close_together_are_one_place() {
        let own = atlas(&[
            "mobhere 1|Orc|30|5s",
            "mobhere 2|Hero|1|1h",
            "mapspawn 1|10|100|100|10|10",
            "mapspawn 1|5|106|100|10|10",
            "mapspawn 1|2|300|300|5|5",
            "mapspawn 2|1|101|101|5|5|1h",
            "mapspawn 7|1|1|1|5|5",
        ]);
        let seen: Vec<_> = own.clusters.iter().map(|place| (place.name.as_str(), place.count, place.rare.as_deref())).collect();
        assert_eq!(seen, [("Hero", 1, Some("1h")), ("Orc", 15, None), ("Orc", 2, None)]);
        assert_eq!((own.clusters[1].cell, own.anywhere), ([102.0, 100.0], 13));
    }

    #[test]
    fn finds_the_floors_beside_a_map() {
        let names = [
            ("abbey01", "Cursed Abbey Dungeon F1"),
            ("abbey02", "Cursed Abbey Dungeon F2"),
            ("abbey03", "Cursed Abbey Dungeon F3"),
            ("abbey09", "Cursed Abbey Dungeon F3"),
            ("gef_dun00", "Geffen Dungeon B1"),
            ("gef_dun01", "Geffen Dungeon B2"),
            ("prt_fild01", "Prontera Field 1"),
            ("prontera", "Prontera"),
        ];
        let names: HashMap<String, String> = names.into_iter().map(|(map, name)| (map.into(), name.into())).collect();
        let labels = |map: &str| floors(map, &names).into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        assert_eq!((labels("abbey01"), labels("gef_dun01")), (vec!["F3".into(), "F2".into(), "F1".into()], vec!["B1".into(), "B2".into()]));
        assert!(labels("prt_fild01").is_empty() && labels("prontera").is_empty() && labels("nowhere").is_empty());
        assert_eq!(floors("abbey09", &names)[0].0, "abbey09");
        assert_eq!((kind("abbey01", true), kind("prt_fild01", false), kind("prontera", false)), (Some("DUNGEON"), Some("FIELD"), None));
    }
}
