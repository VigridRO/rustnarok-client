//! The Player Handbook's own pages in the Database window: the server's guide replies (`db guide ...`; protocol:
//! vigrid-core `doc/vigrid/database.md`, "Guides"), which maps suit a player, and each page as a flat list of rows.
//! The window only places the rows.

use super::db_model::{atoi, field};
use super::db_page_view::{Act, ActKind, Link};
use super::text_wrap::wrap_px;

const DOT: &str = " · ";

/// How hard a map is for the player: by their damage and gear once the server has seen them fight, else by level.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum Badge {
    Easy,
    Good,
    Hard,
    Deadly,
}

impl Badge {
    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "EASY",
            Self::Good => "GOOD",
            Self::Hard => "HARD",
            Self::Deadly => "DEADLY",
        }
    }

    fn read(word: &str) -> Self {
        match word {
            "easy" => Self::Easy,
            "good" => Self::Good,
            "hard" => Self::Hard,
            _ => Self::Deadly,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineKind {
    Head,
    Text,
    Bullet,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuidePage {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub lines: Vec<(LineKind, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub first: i32,
    pub last: i32,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mob {
    pub id: String,
    pub name: String,
    pub level: i32,
    pub count: i32,
    /// "Fire 2".
    pub element: String,
    /// How many of them the player killed on this map.
    pub kills: i32,
}

/// What the player's fighting makes of a map; 0 where nobody can tell yet. `*_live`: from their own fights there, not an
/// estimate.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub kill_ms: i64,
    pub kill_live: bool,
    pub hits: i32,
    pub hits_live: bool,
    /// The element that hurts its monsters most, and how much of the damage it does; "" when none stands out.
    pub weak: String,
    pub weak_percent: i32,
    /// The element they attack with; "" for neutral.
    pub attacks: String,
}

/// What the player did on a map.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Record {
    pub kills: i32,
    pub deaths: i32,
    pub best_ms: i64,
    /// How many of its kinds of monsters they killed, of how many.
    pub seen: i32,
    pub total: i32,
}

/// A leveling map, read for this player.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub map: String,
    /// For players, where their data has none; "" when the server says none.
    pub name: String,
    /// The level range of its normal monsters.
    pub lo: i32,
    pub hi: i32,
    /// The bands it's in by its monsters' level, and those where only strong gear holds it.
    pub bands: Vec<usize>,
    pub strong_bands: Vec<usize>,
    /// The player level from which strong gear holds it; 0 when nobody says so.
    pub strong: i32,
    pub badge: Badge,
    /// What this player gets of its monsters' EXP and drops, in percent.
    pub exp: i32,
    pub drop: i32,
    pub note: String,
    pub can_warp: bool,
    /// The most common first.
    pub mobs: Vec<Mob>,
    pub reading: Reading,
    /// None when the server keeps none.
    pub record: Option<Record>,
}

/// The player against the world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Power {
    /// Damage a second, 0 before the server saw them fight; whether it's magic.
    pub rate: i64,
    pub magic: bool,
    /// How long a monster of their own level takes them; 0 when nobody can tell.
    pub peer_ms: i64,
    /// Percent of physical damage their DEF stops.
    pub blocked: i32,
    /// Kinds of monsters killed, of how many; None when the server keeps no records.
    pub seen: Option<[i32; 2]>,
    /// The latest they killed: id, name, kills.
    pub faces: Vec<(String, String, i32)>,
}

/// An item of the farming list: "Refine", "Ores", "Loot", "Supplies", "Gear" or "Cards".
#[derive(Debug, Clone, PartialEq)]
pub struct Good {
    pub kind: String,
    pub id: String,
    pub name: String,
}

/// Where a monster drops the item.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub map: String,
    pub map_name: String,
    pub mob: String,
    pub mob_name: String,
    pub level: i32,
    pub race: String,
    pub element: String,
    pub count: i32,
    /// The drop table's rate, and the player's own now: as text, and in hundredths of a percent.
    pub base: String,
    pub yours: String,
    pub rate: i32,
    pub weak: String,
    pub kills: Option<i32>,
    pub badge: Badge,
    pub can_warp: bool,
    pub note: String,
    /// "MVP", "BOSS" or "" for the rest.
    pub rank: &'static str,
    /// "5s"; "" when the server doesn't tell.
    pub respawn: String,
    /// What else it drops: id, name, the player's rate.
    pub also: Vec<(String, String, String)>,
}

impl Spot {
    /// Met now and then, not farmed: an MVP, or a boss without as many as a map of common monsters has.
    pub fn rare(&self) -> bool {
        self.rank == "MVP" || !self.rank.is_empty() && self.count < 5
    }

    /// How much of the item drops there while its monsters come back; a wait under 5 seconds counts as 5.
    fn gives(&self) -> i64 {
        i64::from(self.rate) * i64::from(self.count) * 1000 / seconds(&self.respawn).max(5)
    }
}

/// "1h 30m", "1m 5s" or "5s" in seconds; 0 for none.
fn seconds(text: &str) -> i64 {
    let part = |word: &str| {
        let unit = if word.ends_with('h') {
            3600
        } else if word.ends_with('m') {
            60
        } else {
            1
        };
        i64::from(atoi(word)) * unit
    };
    text.split(' ').map(part).sum()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Farm {
    pub id: String,
    pub name: String,
    /// The cheapest shop: its NPC and the price; "" when none sells it for Zeny.
    pub seller: String,
    pub npc: String,
    pub price: i64,
    /// What an NPC pays for it.
    pub sells: i64,
    pub spots: Vec<Spot>,
}

/// A monster by what an NPC pays this player for its loot, on the map with most of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rich {
    pub id: String,
    pub name: String,
    pub level: i32,
    pub race: String,
    pub element: String,
    /// Zeny a kill: with the player's own drop rates and prices, and with the drop table's and the plain prices.
    pub worth: i64,
    pub base: i64,
    pub map: String,
    pub map_name: String,
    pub count: i32,
    pub can_warp: bool,
    pub weak: String,
    pub badge: Badge,
    /// It's on Vigrid Auto's target list.
    pub pinned: bool,
    /// Of its worth, what it gives by itself; None from a server that only counts the loot.
    pub own: Option<i64>,
    pub respawn: String,
    pub hp: i64,
    pub loot: Vec<RichLoot>,
}

/// What it drops, the most worth first: the player's rate, and what an NPC pays them.
#[derive(Debug, Clone, PartialEq)]
pub struct RichLoot {
    pub id: String,
    pub name: String,
    pub rate: String,
    pub price: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rate {
    pub group: String,
    pub label: String,
    pub times: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// The text's version, its pages (without their lines), and the popular lookups: label, search text.
    Index {
        version: i32,
        pages: Vec<GuidePage>,
        lookups: Vec<(String, String)>,
    },
    Page(GuidePage),
    Leveling {
        bands: Vec<Band>,
        maps: Vec<Map>,
    },
    Power(Power),
    Goods(Vec<Good>),
    Farm(Farm),
    /// The player's Overcharge in percent, whether Vigrid Auto fights only its targets, whether the Zeny monsters give is
    /// counted (and the MVPs have a list), and the monsters.
    Zeny {
        overcharge: i32,
        selected: bool,
        whole: bool,
        mobs: Vec<Rich>,
    },
    Rates(Vec<Rate>),
}

fn long(text: &str) -> i64 {
    text.parse().unwrap_or(0)
}

/// The reply to `db guide <what>`; None when it isn't one.
pub fn parse(what: &str, lines: &[String]) -> Option<Reply> {
    let rows: Vec<(&str, Vec<String>)> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("[vgauto] db ")?.split_once(' '))
        .map(|(tag, fields)| (tag, fields.split('|').map(str::to_owned).collect()))
        .collect();
    let of = |tag: &'static str| rows.iter().filter(move |(own, _)| *own == tag).map(|(_, fields)| fields);
    let page = |f: &Vec<String>| GuidePage { id: field(f, 0).into(), title: field(f, 1).into(), summary: field(f, 2).into(), lines: Vec::new() };
    match what.split(' ').next().unwrap_or_default() {
        "index" => Some(Reply::Index {
            version: atoi(field(of("gver").next()?, 0)),
            pages: of("gpage").map(page).collect(),
            lookups: of("glookup").map(|f| (field(f, 0).into(), field(f, 1).into())).collect(),
        }),
        "page" => {
            let mut page = page(of("ghead").next()?);
            for f in of("gline") {
                let text = field(f, 1);
                match (field(f, 0), page.lines.last_mut()) {
                    ("more", Some((_, line))) => {
                        line.push(' ');
                        line.push_str(text);
                    }
                    ("head", _) => page.lines.push((LineKind::Head, text.into())),
                    ("bullet", _) => page.lines.push((LineKind::Bullet, text.into())),
                    _ => page.lines.push((LineKind::Text, text.into())),
                }
            }
            Some(Reply::Page(page))
        }
        "leveling" => {
            let bands: Vec<Band> = of("gband").map(|f| Band { first: atoi(field(f, 0)), last: atoi(field(f, 1)), note: field(f, 2).into() }).collect();
            let mut maps: Vec<Map> = Vec::new();
            for (tag, f) in &rows {
                let places = |i: usize| field(f, i).split(',').filter_map(|place| place.parse().ok()).collect();
                match (*tag, maps.last_mut()) {
                    ("gmap", _) => maps.push(Map {
                        map: field(f, 0).into(),
                        lo: atoi(field(f, 1)),
                        hi: atoi(field(f, 2)),
                        bands: places(3),
                        strong_bands: places(4),
                        strong: atoi(field(f, 5)),
                        badge: Badge::read(field(f, 6)),
                        exp: atoi(field(f, 7)),
                        drop: atoi(field(f, 8)),
                        note: field(f, 9).into(),
                        name: field(f, 10).into(),
                        can_warp: field(f, 11) != "0",
                        mobs: Vec::new(),
                        reading: Reading::default(),
                        record: None,
                    }),
                    ("gread", Some(map)) => {
                        map.reading = Reading {
                            kill_ms: long(field(f, 0)),
                            kill_live: field(f, 1) == "1",
                            hits: atoi(field(f, 2)),
                            hits_live: field(f, 3) == "1",
                            weak: field(f, 4).into(),
                            weak_percent: atoi(field(f, 5)),
                            attacks: field(f, 6).into(),
                        }
                    }
                    ("grec", Some(map)) => {
                        map.record = Some(Record {
                            kills: atoi(field(f, 0)),
                            deaths: atoi(field(f, 1)),
                            best_ms: long(field(f, 2)),
                            seen: atoi(field(f, 3)),
                            total: atoi(field(f, 4)),
                        })
                    }
                    ("gmob", Some(map)) => map.mobs.push(Mob {
                        id: field(f, 0).into(),
                        name: field(f, 1).into(),
                        level: atoi(field(f, 2)),
                        count: atoi(field(f, 3)),
                        element: field(f, 4).into(),
                        kills: atoi(field(f, 5)),
                    }),
                    _ => {}
                }
            }
            (!bands.is_empty()).then_some(Reply::Leveling { bands, maps })
        }
        "me" => {
            let own = of("gpower").next()?;
            Some(Reply::Power(Power {
                rate: long(field(own, 0)),
                magic: field(own, 1) == "1",
                peer_ms: long(field(own, 2)),
                blocked: atoi(field(own, 3)),
                seen: of("gseen").next().map(|f| [atoi(field(f, 0)), atoi(field(f, 1))]),
                faces: of("gface").map(|f| (field(f, 0).into(), field(f, 1).into(), atoi(field(f, 2)))).collect(),
            }))
        }
        "farming" => {
            let goods: Vec<Good> = of("ggood").map(|f| Good { kind: field(f, 0).into(), id: field(f, 1).into(), name: field(f, 2).into() }).collect();
            (!goods.is_empty()).then_some(Reply::Goods(goods))
        }
        "farm" => {
            let own = of("gitem").next()?;
            let mut spots: Vec<Spot> = Vec::new();
            for (tag, f) in &rows {
                match (*tag, spots.last_mut()) {
                    ("gspot", _) => spots.push(Spot {
                        map: field(f, 0).into(),
                        map_name: field(f, 1).into(),
                        mob: field(f, 2).into(),
                        mob_name: field(f, 3).into(),
                        level: atoi(field(f, 4)),
                        race: field(f, 5).into(),
                        element: field(f, 6).into(),
                        count: atoi(field(f, 7)),
                        base: field(f, 8).into(),
                        yours: field(f, 9).into(),
                        rate: atoi(field(f, 10)),
                        weak: field(f, 11).into(),
                        kills: field(f, 12).parse().ok(),
                        badge: Badge::read(field(f, 13)),
                        can_warp: field(f, 14) != "0",
                        note: field(f, 15).into(),
                        rank: match field(f, 16) {
                            "mvp" => "MVP",
                            "boss" => "BOSS",
                            _ => "",
                        },
                        respawn: field(f, 17).into(),
                        also: Vec::new(),
                    }),
                    ("galso", Some(spot)) => spot.also.push((field(f, 0).into(), field(f, 1).into(), field(f, 2).into())),
                    _ => {}
                }
            }
            Some(Reply::Farm(Farm {
                id: field(own, 0).into(),
                name: field(own, 1).into(),
                seller: field(own, 2).into(),
                npc: field(own, 3).into(),
                price: long(field(own, 4)),
                sells: long(field(own, 5)),
                spots,
            }))
        }
        "zeny" => {
            let own = of("gzeny").next()?;
            let mut mobs: Vec<Rich> = Vec::new();
            for (tag, f) in &rows {
                match (*tag, mobs.last_mut()) {
                    ("gzmob", _) => mobs.push(Rich {
                        id: field(f, 0).into(),
                        name: field(f, 1).into(),
                        level: atoi(field(f, 2)),
                        race: field(f, 3).into(),
                        element: field(f, 4).into(),
                        worth: long(field(f, 5)),
                        base: long(field(f, 6)),
                        map: field(f, 7).into(),
                        map_name: field(f, 8).into(),
                        count: atoi(field(f, 9)),
                        can_warp: field(f, 10) != "0",
                        weak: field(f, 11).into(),
                        badge: Badge::read(field(f, 12)),
                        pinned: field(f, 13) == "1",
                        own: field(f, 14).parse().ok(),
                        respawn: field(f, 15).into(),
                        hp: long(field(f, 16)),
                        loot: Vec::new(),
                    }),
                    ("gzloot", Some(mob)) => {
                        mob.loot.push(RichLoot { id: field(f, 0).into(), name: field(f, 1).into(), rate: field(f, 2).into(), price: long(field(f, 3)) })
                    }
                    _ => {}
                }
            }
            Some(Reply::Zeny { overcharge: atoi(field(own, 0)), selected: field(own, 1) == "1", whole: field(own, 2) == "1", mobs })
        }
        "rates" => {
            let rates: Vec<Rate> = of("grate").map(|f| Rate { group: field(f, 0).into(), label: field(f, 1).into(), times: field(f, 2).into() }).collect();
            (!rates.is_empty()).then_some(Reply::Rates(rates))
        }
        _ => None,
    }
}

/// "Lv 80", "lvl80", "Level 1-20", "lv 1 - 20": the levels asked for. A bare number is an id, not a level.
pub fn level_query(text: &str) -> Option<[i32; 2]> {
    let text = text.trim().to_lowercase();
    let rest = ["level", "lvl", "lv"].iter().find_map(|word| text.strip_prefix(word))?;
    let rest = rest.trim_start_matches('.').trim();
    let number = |text: &str| text.trim().parse::<i32>().ok().filter(|level| (1..=999).contains(level));
    let (first, last) = match rest.split_once(['-', '~']) {
        // "Lv 1-" while the rest is on its way.
        Some((first, last)) if last.trim().is_empty() => (number(first)?, number(first)?),
        Some((first, last)) => (number(first)?, number(last)?),
        None => (number(rest)?, number(rest)?),
    };
    Some([first.min(last), first.max(last)])
}

/// The band a player of `level` is in: the last one that starts at or below it.
pub fn band_of(bands: &[Band], level: i32) -> usize {
    bands.iter().rposition(|band| band.first <= level).unwrap_or(0)
}

fn reach(map: &&Map) -> bool {
    matches!(map.badge, Badge::Easy | Badge::Good)
}

/// The maps a player of `level` can hold, the closest to the level first, then the most EXP.
fn near(maps: &[Map], level: i32) -> Vec<&Map> {
    let gap = |map: &Map| (map.lo - level).max(level - map.hi).max(0);
    let mut near: Vec<&Map> = maps.iter().filter(reach).collect();
    near.sort_by_key(|map| (gap(map), -map.exp, -map.lo));
    near
}

/// The map that suits a player of `level` best: the first one if they can hold none.
pub fn best(maps: &[Map], level: i32) -> Option<&Map> {
    near(maps, level).first().copied().or(maps.first())
}

/// Every map, in the groups Leveling lists: those of the player's band, those strong gear holds from there, the rest.
pub fn groups<'a>(bands: &[Band], maps: &'a [Map], level: i32) -> Vec<(&'static str, Vec<&'a Map>)> {
    let band = band_of(bands, level);
    let mut own: Vec<&Map> = maps.iter().filter(|map| map.bands.contains(&band)).collect();
    if own.is_empty() {
        // A band no monster is level for: the closest maps below it.
        let first = bands.get(band).map_or(0, |band| band.first);
        let closest = maps.iter().filter(|map| map.hi <= first).map(|map| map.hi).max();
        own = maps.iter().filter(|map| closest.is_some_and(|hi| map.hi <= first && map.hi >= hi - 10)).collect();
    }
    let strong: Vec<&Map> = maps.iter().filter(|map| map.strong_bands.contains(&band) && !own.contains(map)).collect();
    let rest = maps.iter().filter(|map| !own.contains(map) && !strong.contains(map)).collect();
    let mut groups = vec![("FOR YOUR LEVEL", own), ("WITH STRONG GEAR", strong), ("OTHER LEVELS", rest)];
    groups.retain(|(_, maps)| !maps.is_empty());
    groups.iter_mut().for_each(|(_, maps)| maps.sort_by_key(|map| map.lo));
    groups
}

/// "0.4s", "9.2s", "14s", "2m 5s"; "?" for 0.
pub fn time_text(ms: i64) -> String {
    match ms {
        ..=0 => "?".into(),
        // Never "0.0s".
        1..10_000 => format!("{}.{}s", ms / 1000, (ms % 1000 / 100).max(i64::from(ms < 100))),
        10_000..60_000 => format!("{}s", ms / 1000),
        60_000..3_600_000 => format!("{}m {}s", ms / 60_000, ms % 60_000 / 1000),
        _ => "over 1h".into(),
    }
}

/// The spots in the order asked for: 0 the most drops of those the player can hold, then the harder ones, then bosses;
/// 1 the drop rate; 2 how many monsters.
pub fn sorted(spots: &[Spot], by: usize) -> Vec<&Spot> {
    let mut list: Vec<&Spot> = spots.iter().collect();
    match by {
        0 => list.sort_by_key(|spot| (spot.rare(), (spot.badge as i32).max(Badge::Good as i32), -spot.gives())),
        1 => list.sort_by_key(|spot| (-spot.rate, -spot.count)),
        _ => list.sort_by_key(|spot| (-spot.count, -spot.rate)),
    }
    list
}

/// The monster to show a player of `level` first: the closest one to it on the map that suits them best.
pub fn suited(maps: &[Map], level: i32) -> Option<&Mob> {
    best(maps, level)?.mobs.iter().min_by_key(|mob| ((mob.level - level).abs(), -mob.count))
}

/// Whether to farm the item or buy it, from its price and the spot that gives the player most of it.
pub fn quick_tip(farm: &Farm, zeny: i64) -> Option<String> {
    let best = sorted(&farm.spots, 0).into_iter().find(|spot| spot.rate > 0);
    let rate = best.map(|spot| i64::from(spot.rate));
    let mob = best.map_or("", |spot| &spot.mob_name);
    let each = |rate: i64| match rate {
        9_000.. => format!("nearly every {mob} drops one"),
        6_667..9_000 => format!("most kills of {mob} drop one"),
        _ => format!("{mob} drops one about every {} kills", thousands((10_000 + rate / 2) / rate)),
    };
    let price = format!("{} z", thousands(farm.price));
    Some(match (rate, farm.seller.is_empty()) {
        (None, true) => return None,
        (None, false) => format!("No monster out in the world drops it. {} sells it for {price}.", farm.seller),
        (Some(rate), true) if farm.sells > 0 => format!("No shop sells it: {}. An NPC pays {} z for it.", each(rate), thousands(farm.sells)),
        (Some(rate), true) => format!("No shop sells it: {}.", each(rate)),
        // Ten of them for a small part of what the player has: not worth the kills.
        (Some(rate), false) if rate < 9_000 && farm.price * 10 <= zeny / 10 => {
            format!("Buying is faster: {price} at {}. Farming it: {}.", farm.seller, each(rate))
        }
        (Some(rate), false) => format!("{} sells it for {price}. Farming it: {}.", farm.seller, each(rate)),
    })
}

fn thousands(value: i64) -> String {
    super::db_model::thousands(&value.to_string())
}

pub fn warp_to(map: &str) -> Act {
    Act {
        kind: ActKind::Warp,
        label: "Warp here".into(),
        command: format!("warp {map}"),
        tooltip: format!("Warp to a random spot on {map}"),
        key: format!("map:{map}"),
        enabled: true,
    }
}

/// Puts a monster on Vigrid Auto's target list, or takes it off: the server has the one command for both.
pub fn pin(mob: &Rich) -> Act {
    let tooltip = if mob.pinned { "Take it off Vigrid Auto's target list" } else { "Put it on Vigrid Auto's target list" };
    Act {
        kind: ActKind::Pin,
        label: if mob.pinned { "PINNED" } else { "AUTO PIN" }.into(),
        command: format!("set target_toggle {}", mob.id),
        tooltip: tooltip.into(),
        key: format!("pin:{}", mob.id),
        enabled: true,
    }
}

/// Title: a section. Head: a heading in a guide. Value: a label with its number at the right. Card: an entry with its
/// picture, up to three lines under its name, and a button.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum RowKind {
    Title,
    Head,
    #[default]
    Text,
    Bullet,
    /// A bullet's next line.
    Hanging,
    Note,
    Value,
    Card,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub kind: RowKind,
    pub text: String,
    /// Card: what its name opens. Besides the Database's kinds: "guide", a guide page's id, and "look", a text to search for.
    pub link: Link,
    pub badge: Option<Badge>,
    /// Card: the line under the name; Value: the number.
    pub sub: String,
    pub note: String,
    /// Card: its last line, more entries.
    pub links: Vec<Link>,
    pub act: Option<Act>,
    /// A wrapped text's last line: the space after the paragraph follows it.
    pub last: bool,
}

impl Row {
    fn title(text: &str) -> Self {
        Self { kind: RowKind::Title, text: text.into(), ..Self::default() }
    }

    pub fn card(link: Link, sub: String) -> Self {
        Self { kind: RowKind::Card, text: link.name.clone(), link, sub, ..Self::default() }
    }

    fn lines(&self) -> i32 {
        1 + [!self.sub.is_empty(), !self.note.is_empty(), !self.links.is_empty()].into_iter().map(i32::from).sum::<i32>()
    }

    pub fn height(&self) -> i32 {
        let after = |space: i32| if self.last { space } else { 0 };
        match self.kind {
            RowKind::Title => 30,
            RowKind::Head => 26,
            RowKind::Text | RowKind::Note => 16 + after(7),
            RowKind::Bullet | RowKind::Hanging => 16 + after(3),
            RowKind::Value => 24,
            RowKind::Card => (self.lines() * 17 + 14).max(44) + 6,
        }
    }
}

/// How many rows from `top` fit in `height` px; at least 1 while any remain.
pub fn rows_fit(rows: &[Row], top: usize, height: i32) -> usize {
    let mut used = 0;
    let fit = rows.iter().skip(top).take_while(|row| {
        used += row.height();
        used <= height
    });
    fit.count().max(usize::from(top < rows.len()))
}

/// The first top from which the last rows all fit.
pub fn scroll_max(rows: &[Row], height: i32) -> usize {
    (0..rows.len()).find(|&top| top + rows_fit(rows, top, height) >= rows.len()).unwrap_or(0)
}

pub fn link(kind: &str, id: &str, name: &str) -> Link {
    Link { kind: kind.into(), id: id.into(), name: name.into() }
}

/// What a page is laid out with: its width, the font's measure, and the maps' names for players.
pub struct Sheet<'a> {
    pub width: i32,
    pub measure: &'a dyn Fn(&str) -> i32,
    pub map_name: &'a dyn Fn(&str) -> String,
}

impl Sheet<'_> {
    fn wrapped(&self, rows: &mut Vec<Row>, kind: RowKind, text: &str) {
        let room = if kind == RowKind::Bullet { self.width - 14 } else { self.width };
        let lines = wrap_px(text, room, self.measure);
        let count = lines.len();
        for (i, line) in lines.into_iter().enumerate() {
            let kind = if kind == RowKind::Bullet && i > 0 { RowKind::Hanging } else { kind };
            rows.push(Row { kind, text: line, last: i + 1 == count, ..Row::default() });
        }
    }

    pub fn note(&self, text: &str) -> Vec<Row> {
        let mut rows = Vec::new();
        self.wrapped(&mut rows, RowKind::Note, text);
        rows
    }

    fn map_card(&self, map: &Map, strong: bool) -> Row {
        let from = if strong && map.strong > 0 { format!("{DOT}from Lv {}", map.strong) } else { String::new() };
        Row {
            badge: Some(map.badge),
            note: map.note.clone(),
            links: map.mobs.iter().take(3).map(|mob| link("mob", &mob.id, &mob.name)).collect(),
            act: Some(warp_to(&map.map).allowed(map.can_warp)),
            ..Row::card(
                link("map", &map.map, &(self.map_name)(&map.map)),
                format!("Lv {} - {}{DOT}EXP {}%{DOT}Drop {}%{from}", map.lo, map.hi, map.exp, map.drop),
            )
        }
    }

    fn maps(&self, rows: &mut Vec<Row>, own: Vec<&Map>, strong: Vec<&Map>) {
        for (title, mut maps, is_strong) in [("For your level", own, false), ("With strong gear", strong, true)] {
            if maps.is_empty() {
                continue;
            }
            maps.sort_by_key(|map| map.lo);
            rows.push(Row::title(title));
            rows.extend(maps.into_iter().map(|map| self.map_card(map, is_strong)));
        }
    }

    /// The maps for the levels asked for in the search.
    pub fn levels(&self, maps: &[Map], [first, last]: [i32; 2]) -> Vec<Row> {
        let own: Vec<&Map> = maps.iter().filter(|map| map.lo <= last && map.hi >= first).collect();
        let strong = maps.iter().filter(|map| map.strong > 0 && map.strong <= last && map.lo > last).collect();
        let mut rows = Vec::new();
        self.maps(&mut rows, own, strong);
        if rows.is_empty() { self.note("No leveling map for that level yet.") } else { rows }
    }

    pub fn guide(&self, page: &GuidePage) -> Vec<Row> {
        let mut rows = vec![Row::title(&page.title)];
        for (kind, text) in &page.lines {
            match kind {
                LineKind::Head => rows.push(Row { kind: RowKind::Head, text: text.clone(), ..Row::default() }),
                LineKind::Text => self.wrapped(&mut rows, RowKind::Text, text),
                LineKind::Bullet => self.wrapped(&mut rows, RowKind::Bullet, text),
            }
        }
        rows
    }

    pub fn rates(&self, rates: &[Rate]) -> Vec<Row> {
        let mut rows = Vec::new();
        for (i, rate) in rates.iter().enumerate() {
            if i == 0 || rates[i - 1].group != rate.group {
                rows.push(Row { kind: RowKind::Head, text: rate.group.clone(), ..Row::default() });
            }
            rows.push(Row { kind: RowKind::Value, text: rate.label.clone(), sub: rate.times.clone(), ..Row::default() });
        }
        rows
    }

    /// Search results in groups; a group with nothing is left out.
    pub fn results(&self, groups: Vec<(&str, Vec<Row>)>) -> Vec<Row> {
        let mut rows = Vec::new();
        for (title, found) in groups.into_iter().filter(|(_, found)| !found.is_empty()) {
            rows.push(Row::title(title));
            rows.extend(found);
        }
        rows
    }
}

/// The guide pages that have every word of `text`.
pub fn find_pages<'a>(pages: &'a [GuidePage], text: &str) -> Vec<&'a GuidePage> {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let has = |page: &&GuidePage| {
        let own = format!("{} {}", page.title, page.summary).to_lowercase();
        !words.is_empty() && words.iter().all(|word| own.contains(word))
    };
    pages.iter().filter(has).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(what: &str, lines: &[&str]) -> Option<Reply> {
        parse(what, &lines.iter().map(|line| format!("[vgauto] db {line}")).collect::<Vec<_>>())
    }

    fn map(name: &str, lo: i32, hi: i32, strong: i32, badge: Badge) -> Map {
        Map {
            map: name.into(),
            name: String::new(),
            lo,
            hi,
            bands: vec![],
            strong_bands: vec![],
            can_warp: true,
            strong,
            badge,
            exp: 100,
            drop: 100,
            note: String::new(),
            mobs: vec![],
            reading: Reading::default(),
            record: None,
        }
    }

    const SHEET: Sheet = Sheet { width: 200, measure: &|text| text.chars().count() as i32 * 10, map_name: &|map| map.to_uppercase() };

    #[test]
    fn reads_the_index() {
        let Some(Reply::Index { version, pages, lookups }) =
            read("index", &["gver 3", "gpage start|Getting Started|Your first hour", "glookup Lv 1-30|Lv 1-30", "gnew x"])
        else {
            panic!()
        };
        assert_eq!((version, pages.len(), pages[0].title.as_str()), (3, 1, "Getting Started"));
        assert_eq!(lookups, [("Lv 1-30".to_owned(), "Lv 1-30".to_owned())]);
        assert_eq!(read("index", &["gpage a|b|c"]), None);
    }

    #[test]
    fn joins_a_long_paragraph() {
        let Some(Reply::Page(page)) = read("page a", &["ghead a|A|", "gline head|One", "gline text|first", "gline more|second", "gline bullet|x"]) else {
            panic!()
        };
        let lines: Vec<(LineKind, &str)> = page.lines.iter().map(|(kind, text)| (*kind, text.as_str())).collect();
        assert_eq!(lines, [(LineKind::Head, "One"), (LineKind::Text, "first second"), (LineKind::Bullet, "x")]);
        assert_eq!(parse("page b", &["[vgauto] db none".to_owned()]), None);
    }

    #[test]
    fn reads_a_leveling_map_with_its_monsters() {
        let lines = [
            "gband 1|30|Start",
            "gmap prt_sewb1|15|25|0|1,2|80|good|85|90|Packed",
            "gread 1400|1|12|0|Fire|150|Water",
            "grec 132|4|900|1|2",
            "gmob 1051|Thief Bug|21|70|Neutral 3|132",
            "gmob 1052|Rocker|15|9|Earth 1|0",
        ];
        let Some(Reply::Leveling { bands, maps }) = read("leveling", &lines) else { panic!() };
        assert_eq!((bands[0].first, bands[0].last), (1, 30));
        let own = &maps[0];
        assert_eq!((own.lo, own.hi, own.exp, own.drop, own.badge, own.strong), (15, 25, 85, 90, Badge::Good, 80));
        assert_eq!((&own.bands[..], &own.strong_bands[..], own.mobs.len()), (&[0][..], &[1, 2][..], 2));
        assert_eq!((own.mobs[0].name.as_str(), own.mobs[0].element.as_str()), ("Thief Bug", "Neutral 3"));
        assert_eq!((own.mobs[0].kills, own.record), (132, Some(Record { kills: 132, deaths: 4, best_ms: 900, seen: 1, total: 2 })));
        assert_eq!((own.reading.kill_ms, own.reading.kill_live, own.reading.hits, own.reading.hits_live), (1400, true, 12, false));
        assert_eq!((own.reading.weak.as_str(), own.reading.weak_percent, own.reading.attacks.as_str()), ("Fire", 150, "Water"));
        // A server that keeps no records.
        let Some(Reply::Leveling { maps, .. }) = read("leveling", &["gband 1|30|", "gmap a|1|9|0||0|easy|1|1||"]) else { panic!() };
        assert_eq!((maps[0].record, maps[0].reading.kill_ms), (None, 0));
    }

    #[test]
    fn reads_levels_from_the_search() {
        assert_eq!(level_query("Lv 80"), Some([80, 80]));
        assert_eq!(level_query("lvl 80 "), Some([80, 80]));
        assert_eq!(level_query("LV.1-20"), Some([1, 20]));
        assert_eq!(level_query("Level 30 ~ 10"), Some([10, 30]));
        assert_eq!(level_query("Lv 1-"), Some([1, 1]));
        for text in ["80", "Lv", "Lv x", "Level Up Box", "Lava Golem", "", "Lv 0", "-20"] {
            assert_eq!(level_query(text), None, "{text}");
        }
    }

    #[test]
    fn recommends_near_maps_and_what_strong_gear_holds() {
        let maps = [
            map("low", 50, 60, 0, Badge::Easy),
            map("mansion", 175, 185, 150, Badge::Easy),
            map("plant", 190, 200, 160, Badge::Easy),
            map("rudus", 210, 220, 180, Badge::Good),
            map("amicitia", 230, 240, 200, Badge::Hard),
            map("life", 260, 270, 220, Badge::Hard),
            map("fire", 475, 485, 200, Badge::Deadly),
        ];
        assert_eq!(best(&maps, 200).unwrap().map, "plant");
        let easy = [map("a", 1, 10, 0, Badge::Easy), map("b", 5, 15, 0, Badge::Good), map("c", 60, 70, 0, Badge::Hard)];
        assert_eq!(best(&easy, 1).unwrap().map, "a");
        assert!(best(&[], 1).is_none());
    }

    #[test]
    fn every_map_is_in_one_group() {
        let bands = [Band { first: 200, last: 275, note: String::new() }, Band { first: 275, last: 400, note: "Gap".into() }];
        let mut far = map("abyss", 430, 440, 300, Badge::Deadly);
        far.strong_bands = vec![1];
        let mut rudus = map("rudus", 210, 220, 180, Badge::Easy);
        rudus.bands = vec![0];
        let maps = [rudus, map("life2", 265, 275, 0, Badge::Easy), map("life1", 260, 270, 0, Badge::Easy), far];
        let names = |level| {
            groups(&bands, &maps, level)
                .iter()
                .map(|(title, maps)| (*title, maps.iter().map(|map| map.map.as_str()).collect()))
                .collect::<Vec<(&str, Vec<&str>)>>()
        };
        // No monster is level for 300: the closest below.
        assert_eq!(names(300), [("FOR YOUR LEVEL", vec!["life1", "life2"]), ("WITH STRONG GEAR", vec!["abyss"]), ("OTHER LEVELS", vec!["rudus"])]);
        assert_eq!(names(210), [("FOR YOUR LEVEL", vec!["rudus"]), ("OTHER LEVELS", vec!["life1", "life2", "abyss"])]);
    }

    #[test]
    fn tells_a_time() {
        let texts = [0, 30, 400, 9_240, 14_900, 125_000, 4_000_000].map(time_text);
        assert_eq!(texts, ["?", "0.1s", "0.4s", "9.2s", "14s", "2m 5s", "over 1h"]);
    }

    #[test]
    fn reads_the_players_power() {
        let Some(Reply::Power(power)) = read("me", &["gpower 12000|1|1400|38", "gseen 128|640", "gface 1002|Poring|12"]) else { panic!() };
        assert_eq!((power.rate, power.magic, power.peer_ms, power.blocked, power.seen), (12000, true, 1400, 38, Some([128, 640])));
        assert_eq!(power.faces, [("1002".to_owned(), "Poring".to_owned(), 12)]);
        assert_eq!(read("me", &["gpower 0|0|0|0"]), Some(Reply::Power(Power::default())));
        assert_eq!(parse("me", &["[vgauto] usage db guide <index>".to_owned()]), None);
    }

    #[test]
    fn reads_the_zeny_list() {
        let lines = [
            "gzeny 24|0|1",
            "gzmob 1884|Mavka|84|Plant|Earth 3|13457|13281|mosk_dun03|Moscovia Dungeon F3|45|1|Fire|good|1|12550|5s|4990",
            "gzloot 7762|Crystal Mirror|7.5%|6975",
            "gzloot 748|Witherless Rose|1.5%|25575",
            "gzmob 1031|Poporing|30|Plant|Poison 1|12|9|xmas_dun01||7|0||easy|0",
        ];
        let Some(Reply::Zeny { overcharge: 24, selected: false, whole: true, mobs }) = read("zeny safe", &lines) else { panic!() };
        assert_eq!((mobs[0].worth, mobs[0].base, mobs[0].loot.len(), mobs[0].loot[1].price), (13457, 13281, 2, 25575));
        assert_eq!((mobs[0].own, mobs[0].respawn.as_str(), mobs[1].own), (Some(12550), "5s", None));
        assert_eq!(mobs[0].hp, 4990);
        assert_eq!((mobs[1].can_warp, mobs[1].loot.len(), mobs[1].weak.as_str()), (false, 0, ""));
        assert_eq!([pin(&mobs[0]).label, pin(&mobs[1]).label, pin(&mobs[1]).command], ["PINNED", "AUTO PIN", "set target_toggle 1031"]);
        assert_eq!(read("zeny", &["usage db"]), None);
    }

    #[test]
    fn sorts_farming_spots_and_says_when_to_buy() {
        let lines = [
            "gitem 1010|Phracon|Refining NPC|77|200|100",
            "gspot prt_sewb1|Culvert F1|1048|Thief Bug Egg|2|Insect|Neutral 1|10|20%|80%|8000||12|easy|1|",
            "galso 915|Chrysalis|40%",
            "gspot gef_dun01||1026|Munak|58|Undead|Undead 1|40|1%|2.5%|250|Fire||deadly|0|Dense",
        ];
        let Some(Reply::Farm(farm)) = read("farm 1010", &lines) else { panic!() };
        assert_eq!((farm.spots[0].kills, farm.spots[1].kills, farm.spots[1].can_warp), (Some(12), None, false));
        assert_eq!((farm.spots[0].also.len(), farm.spots[1].note.as_str()), (1, "Dense"));
        let first = |by| sorted(&farm.spots, by)[0].mob_name.as_str();
        assert_eq!((first(0), first(1), first(2)), ("Thief Bug Egg", "Thief Bug Egg", "Munak"));
        let mut boss = farm.clone();
        boss.spots[0].rank = "MVP";
        assert_eq!(sorted(&boss.spots, 0)[0].mob_name, "Munak");
        // Few that take long to come back are worse than many with a smaller chance.
        let mut slow = farm.clone();
        slow.spots[1].badge = Badge::Easy;
        assert_eq!(sorted(&slow.spots, 0)[0].mob_name, "Thief Bug Egg");
        slow.spots[0].respawn = "1h 30m".into();
        assert_eq!((sorted(&slow.spots, 0)[0].mob_name.as_str(), seconds("1h 30m"), seconds("1m 5s"), seconds("")), ("Munak", 5400, 65, 0));
        assert!(quick_tip(&farm, 1_000_000).unwrap().starts_with("Buying is faster: 200 z at Refining NPC."));
        assert!(quick_tip(&farm, 500).unwrap().starts_with("Refining NPC sells it for 200 z."));
        let own = Farm { seller: String::new(), ..farm.clone() };
        let tip = format!("No shop sells it: most kills of {} drop one. An NPC pays 100 z for it.", own.spots[0].mob_name);
        assert_eq!(quick_tip(&own, 0).unwrap(), tip);
        assert_eq!(quick_tip(&Farm::default(), 0), None);
        let Some(Reply::Goods(goods)) = read("farming", &["ggood Refine|985|Elunium"]) else { panic!() };
        assert_eq!((goods[0].kind.as_str(), goods[0].id.as_str()), ("Refine", "985"));
    }

    #[test]
    fn wraps_and_scrolls_a_guide() {
        let page = GuidePage { title: "T".into(), lines: vec![(LineKind::Bullet, "one two three four five".into())], ..GuidePage::default() };
        let rows = SHEET.guide(&page);
        assert_eq!(rows.iter().map(|row| row.kind).collect::<Vec<_>>(), [RowKind::Title, RowKind::Bullet, RowKind::Hanging]);
        assert_eq!((rows_fit(&rows, 0, 46), rows_fit(&rows, 0, 5), scroll_max(&rows, 46), scroll_max(&rows, 500)), (2, 1, 1, 0));
    }

    #[test]
    fn finds_guide_pages_by_their_words() {
        let page = |title: &str| GuidePage { title: title.into(), summary: "Hunt by itself".into(), ..GuidePage::default() };
        let pages = [page("Using Auto"), page("Refining")];
        assert_eq!(find_pages(&pages, "auto hunt").len(), 1);
        assert_eq!((find_pages(&pages, " ").len(), find_pages(&pages, "zzz").len()), (0, 0));
    }
}
