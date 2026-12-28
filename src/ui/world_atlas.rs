//! The World Atlas: the world map as a window of the Glass skin. The data's worlds as tabs, the open one's picture as a
//! sea chart (`glass::chart`) to zoom and drag, with a round pin on every town, field and dungeon, and by the chosen one
//! a card: a warp there, its minimap, and the maps of its region to pick from. The other skins keep the full-screen
//! world map (`worldmap`).
//!
//! Everything about the places is the data's own (`worldviewdata_*.lub`): the worlds, the boxes of their maps, the
//! dungeons' ways in, and the maps' names. The levels are those of the monsters the navigation tables list on a map.

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use image::RgbaImage;
use rustnarok_client::grf::Grf;
use rustnarok_client::lua::{NaviLink, NaviMonster, NaviTables, World};
use rustnarok_client::text::Font;

use crate::glass::{self, ATLAS_BEAD, ATLAS_DOT, ATLAS_PIN, ATLAS_RING, BOOK_HEADER_H, CHART, DbIcon, WAY_TURNS};
use crate::render::{Gpu, Texture, load_image};
use crate::vigrid_db::{title, title_width};
use crate::vigrid_paint::{
    ACCENT, HINT, HeldBar, Part, Parts, SECTION_TITLE, SHARED, SMALL_H, TEXT, WHITE, WINDOW_BG, colors, hit_at, inside, paint_glass, thumbs, tip_at,
};
use crate::window::Frame;
use crate::{Layer, Top, UI, screen};

const TITLE: &str = "WORLD ATLAS";
const TITLE_SIZE: i32 = 17;
/// The chosen map's name: the largest of these it fits in.
const NAME_SIZES: [i32; 3] = [17, 14, 12];
const HEADER: i32 = BOOK_HEADER_H as i32;
const FOOTER: i32 = 44;
/// The window's side margins.
const PAD: i32 = 10;
const ROW: i32 = 24;
/// The chosen map's card: its width, its height without the list of maps, and the most rows that list shows.
const CARD: [i32; 2] = [288, 120];
const LISTED: usize = 7;
const ZOOMS: [f32; 4] = [1.0, 1.4, 2.0, 2.8];
/// The world whose picture is graded for the night, and the lines that cross it: the airships' stops and the ships'.
// ponytail: neither is in the data in one place, so these are written here; another server's stops are one line away.
const GRADED: &str = "worldmap.jpg";
const LINES: [(&str, &[&str]); 2] =
    [("air", &["yuno", "einbroch", "lighthalzen", "hugel", "izlude", "rachel"]), ("sea", &["izlude", "alberta", "malangdo", "tur_dun01"])];
/// How near a town a part of it is (`Page::join_towns`), in the picture's pixels.
const PART_OF: f32 = 64.0;
/// How long the fields take to turn from dots to badges.
const SWAP_MS: f32 = 180.0;
/// The size of the islands' names.
const ISLE_SIZE: i32 = 19;
/// With more worlds than this, the smallest go behind the last tab.
const TABS: usize = 5;
const FOUND: usize = 8;
const FOUND_ROW: i32 = 34;
/// How long the chosen pin's ring takes to spread, and how long the copied code says so.
const PULSE_MS: u128 = 1500;
const COPIED_MS: u128 = 1400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Town,
    Field,
    Dungeon,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Town, Self::Field, Self::Dungeon];

    fn name(self) -> &'static str {
        ["Town", "Field", "Dungeon"][self as usize]
    }

    fn many(self) -> &'static str {
        ["Towns", "Fields", "Dungeons"][self as usize]
    }
}

/// One map of a world.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    map: String,
    name: String,
    kind: Kind,
    /// The region it's listed under: a dungeon's floors are under the region its way in is in.
    host: u32,
    /// The levels of its monsters, "" when the data has none.
    level: String,
    /// How many people the navigation tables know there: the larger a town, the more.
    busy: usize,
}

/// A mark on a world's picture: a town, a field, or a dungeon with all its floors.
#[derive(Debug, Clone, PartialEq)]
struct Pin {
    /// Its maps (`Page::places`), a dungeon's from the first floor down.
    places: Vec<usize>,
    kind: Kind,
    name: String,
    /// Its middle and its map's box on the picture.
    at: [f32; 2],
    area: Option<[f32; 4]>,
    /// The town this is a part of, whose pin stands for both from afar.
    hub: Option<usize>,
}

/// One world.
#[derive(Debug, Clone, PartialEq, Default)]
struct Page {
    name: String,
    image: String,
    places: Vec<Place>,
    pins: Vec<Pin>,
    boxes: Vec<[f32; 4]>,
    /// The pieces of its chart (`glass::Chart`), once it's loaded.
    pieces: Option<Vec<Shown>>,
    /// The map of another world the ships to at least three of its regions leave from, and the pins they go to.
    harbour: Option<(String, Vec<usize>)>,
    /// The pins with a way between them.
    ways: Vec<[usize; 2]>,
    /// The legs of `LINES`: which line, and the pins at its ends.
    legs: Vec<(usize, [usize; 2])>,
}

/// What a piece of a chart shows of the picture (left, top, right, bottom), and where, as shares of the chart.
type Shown = ([f32; 4], [f32; 4]);

fn middle([left, top, right, bottom]: [f32; 4]) -> [f32; 2] {
    [(left + right) / 2.0, (top + bottom) / 2.0]
}

/// How far `at` is from a box, 0 inside it.
fn apart([left, top, right, bottom]: [f32; 4], [x, y]: [f32; 2]) -> f32 {
    (x - x.clamp(left, right)).hypot(y - y.clamp(top, bottom))
}

/// Whether a map's file is called by a town's own name ("prontera", and "niflheim" whatever roams it), not as a part of
/// one ("prt_mk", "alb2trea").
fn own_name(map: &str) -> bool {
    map.chars().all(|letter| letter.is_ascii_alphabetic())
}

/// What a map is. The tables only say whether it's a dungeon's floor (a region below 100) and what level it is, none
/// for a town; a few fields have none either, and are known by their file names. Niflheim has a level and is a town.
fn kind_of(map: &str, floor: bool, level: &str, monsters: bool) -> Kind {
    if map == "niflheim" {
        Kind::Town
    } else if map.contains("dun") || map.contains("_scene") {
        Kind::Dungeon
    } else if map.contains("fild") {
        Kind::Field
    } else if level.is_empty() && (!(floor && monsters) || own_name(map)) {
        Kind::Town
    } else if floor {
        Kind::Dungeon
    } else {
        Kind::Field
    }
}

/// The levels of the monsters on each map: of the ordinary ones, where it has any.
fn levels(monsters: &[NaviMonster]) -> HashMap<&str, [u16; 2]> {
    let mut found: HashMap<(&str, bool), [u16; 2]> = HashMap::new();
    for monster in monsters.iter().filter(|monster| monster.level > 0) {
        let range = found.entry((&monster.map, monster.boss)).or_insert([monster.level; 2]);
        *range = [range[0].min(monster.level), range[1].max(monster.level)];
    }
    let mut all: HashMap<&str, [u16; 2]> = HashMap::new();
    for (&(map, boss), &range) in &found {
        if !boss || !found.contains_key(&(map, false)) {
            all.insert(map, range);
        }
    }
    all
}

fn page(world: &World, names: &HashMap<String, String>, levels: &HashMap<&str, [u16; 2]>) -> Page {
    let regions: Vec<_> = world.fields.iter().filter(|field| field.region >= 100).collect();
    // The region a dungeon's way in is in, or is nearest to.
    let gate = |region: u32| world.gates.iter().find(|gate| gate.region == region);
    let entry = |region: u32, rect: [f32; 4]| gate(region).map_or(middle(rect), |gate| middle(gate.rect));
    let host = |region: u32, rect: [f32; 4]| {
        let at = entry(region, rect);
        let near = regions.iter().min_by(|a, b| apart(a.rect, at).total_cmp(&apart(b.rect, at)));
        near.map_or(region, |field| field.region)
    };
    let mut page = Page { name: world.name.clone(), image: world.image.clone(), ..Page::default() };
    let mut floors: BTreeMap<u32, usize> = BTreeMap::new();
    for field in &world.fields {
        if page.places.iter().any(|place| place.map == field.map) {
            continue;
        }
        let floor = field.region < 100;
        let range = levels.get(field.map.as_str());
        let level = range.map_or(field.level.clone(), |[low, high]| if low == high { low.to_string() } else { format!("{low}-{high}") });
        // The map's own name numbers the fields; the world map's calls them all the same.
        let name = names.get(&field.map).or(Some(&field.name)).filter(|name| !name.trim().is_empty()).unwrap_or(&field.map);
        let index = page.places.len();
        page.places.push(Place {
            map: field.map.clone(),
            name: name.trim().to_owned(),
            kind: kind_of(&field.map, floor, &field.level, range.is_some()),
            host: if floor { host(field.region, field.rect) } else { field.region },
            level: level.replace('~', "-"),
            busy: 0,
        });
        let place = &page.places[index];
        if !floor {
            page.boxes.push(field.rect);
            page.pins.push(Pin { places: vec![index], kind: place.kind, name: short(&place.name), at: middle(field.rect), area: Some(field.rect), hub: None });
        } else if let Some(&pin) = floors.get(&field.region) {
            page.pins[pin].places.push(index);
        } else {
            floors.insert(field.region, page.pins.len());
            let name = gate(field.region).map(|gate| gate.name.trim()).filter(|name| !name.is_empty()).unwrap_or(&place.name);
            page.pins.push(Pin { places: vec![index], kind: place.kind, name: short(name), at: entry(field.region, field.rect), area: None, hub: None });
        }
    }
    // Fields of one name by their numbers.
    let mut times: HashMap<String, usize> = HashMap::new();
    page.places.iter().for_each(|place| *times.entry(place.name.clone()).or_default() += 1);
    for place in page.places.iter_mut().filter(|place| times[&place.name] > 1) {
        let number = place.map.trim_start_matches(|letter: char| !letter.is_ascii_digit());
        if let Ok(number) = number.parse::<u16>() {
            place.name = format!("{} {number}", place.name);
        }
    }
    for pin in page.pins.iter_mut().filter(|pin| pin.area.is_some()) {
        pin.name = short(&page.places[pin.places[0]].name);
    }
    for pin in page.pins.iter_mut().filter(|pin| pin.kind == Kind::Town) {
        pin.name = town_name(&page.places[pin.places[0]]);
    }
    // A dungeon's floor with a box of its own, at that dungeon's way in: the dungeon's, not a second pin.
    for n in (0..page.pins.len()).rev() {
        let pin = &page.pins[n];
        let Some(area) = pin.area.filter(|_| pin.kind == Kind::Dungeon) else { continue };
        let place = pin.places[0];
        let host = page.places[place].host;
        let same =
            |other: &Pin| other.area.is_none() && other.kind == Kind::Dungeon && page.places[other.places[0]].host == host && apart(area, other.at) < 30.0;
        if let Some(dungeon) = page.pins.iter().position(same) {
            page.pins[dungeon].places.push(place);
            let places = &page.places;
            page.pins[dungeon].places.sort_by(|&a, &b| places[a].map.cmp(&places[b].map));
            page.pins.remove(n);
        }
    }
    // A dungeon with two ways in (Gonryun's shrine): one pin, at the one more of its floors are by.
    for n in (0..page.pins.len()).rev() {
        let pin = &page.pins[n];
        let host = |pin: &Pin| page.places[pin.places[0]].host;
        let same = |other: &Pin| other.kind == Kind::Dungeon && other.name == pin.name && host(other) == host(pin);
        let Some(first) = page.pins[..n].iter().position(same).filter(|_| pin.kind == Kind::Dungeon) else { continue };
        let pin = page.pins.remove(n);
        let kept = &mut page.pins[first];
        if pin.places.len() > kept.places.len() {
            kept.at = pin.at;
        }
        kept.places.extend(pin.places);
        kept.places.sort_by(|&a, &b| page.places[a].map.cmp(&page.places[b].map));
    }
    page.join_towns();
    page
}

/// A name as a pin has it: of "Amatsu, the Land of Destiny" or "Wootan Tribe's Village, Umbala", the place alone.
pub fn short(name: &str) -> String {
    name.split(',').map(str::trim).filter(|part| !part.is_empty()).min_by_key(|part| part.chars().count()).unwrap_or(name).to_owned()
}

/// A town's name on its pin: the one word its file is called by where the name has it ("Border City Aldebaran").
fn town_name(place: &Place) -> String {
    let word = place.name.split([' ', ',']).find(|word| word.eq_ignore_ascii_case(&place.map));
    word.map_or_else(|| short(&place.name).trim_end_matches(" Town").to_owned(), str::to_owned)
}

/// `name` as large words within `room`: whole, else the place alone, else cut.
pub fn fitting(font: &Font, name: &str, size: i32, room: i32) -> String {
    let fits = |words: &str| title_width(font, words, size) <= room;
    if fits(name) {
        return name.to_owned();
    }
    let mut words = short(name);
    if !fits(&words) {
        while !words.is_empty() && !fits(&format!("{words}...")) {
            words.pop();
        }
        words.push_str("...");
    }
    words
}

/// Moves pins that lie on one another apart, each no more than it takes, the later in `spots` the more: a middle and
/// how far it reaches.
fn spread(spots: &mut [([f32; 2], f32)]) {
    for _ in 0..12 {
        let mut moved = false;
        for b in 1..spots.len() {
            for a in 0..b {
                let ([ax, ay], [bx, by]) = (spots[a].0, spots[b].0);
                let (far, least) = ((bx - ax).hypot(by - ay), (spots[a].1 + spots[b].1) * 0.92);
                if far >= least {
                    continue;
                }
                let way = if far < 0.5 { [0.7, -0.7] } else { [(bx - ax) / far, (by - ay) / far] };
                let push = least - far + 0.2;
                for (n, way) in way.into_iter().enumerate() {
                    spots[a].0[n] -= way * push * 0.2;
                    spots[b].0[n] += way * push * 0.8;
                }
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

impl Page {
    fn pin_of(&self, place: usize) -> Option<usize> {
        self.pins.iter().position(|pin| pin.places.contains(&place))
    }

    /// The first town of the maps in `these`, else the first map.
    fn first(&self, these: impl Iterator<Item = usize> + Clone) -> Option<usize> {
        these.clone().find(|&place| self.places[place].kind == Kind::Town).or_else(|| these.clone().next())
    }

    /// Whether it has so many fields that from afar they are only dots.
    fn large(&self) -> bool {
        self.pins.iter().filter(|pin| pin.kind == Kind::Field).count() > 30
    }

    fn map_of(&self, pin: usize) -> &str {
        &self.places[self.pins[pin].places[0]].map
    }

    /// Finds the towns' parts next to them (a market street, an archers' village): each is listed with its town.
    fn join_towns(&mut self) {
        let towns: Vec<usize> = (0..self.pins.len()).filter(|&n| self.pins[n].kind == Kind::Town).collect();
        let (own, parts): (Vec<usize>, Vec<usize>) = towns.into_iter().partition(|&n| own_name(self.map_of(n)));
        for part in parts {
            let [x, y] = self.pins[part].at;
            let far = |&town: &usize| (self.pins[town].at[0] - x).hypot(self.pins[town].at[1] - y);
            let Some(town) = own.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|town| far(town) < PART_OF) else { continue };
            self.pins[part].hub = Some(town);
            let host = self.places[self.pins[town].places[0]].host;
            for place in self.pins[part].places.clone() {
                self.places[place].host = host;
            }
        }
    }

    /// The legs of `LINES` whose two ends are here.
    fn find_legs(&mut self) {
        let pin = |map: &&str| self.places.iter().position(|place| place.map == **map).and_then(|place| self.pin_of(place));
        let legs = LINES.iter().enumerate().flat_map(|(line, (_, stops))| stops.windows(2).map(move |ends| (line, ends)));
        let legs = legs.filter_map(|(line, ends)| Some((line, [pin(&ends[0])?, pin(&ends[1])?]))).collect();
        self.legs = legs;
    }

    /// Where the ways of the navigation tables go: `elsewhere` says which maps are in another world.
    fn find_ways(&mut self, links: &[NaviLink], elsewhere: &dyn Fn(&str) -> bool) {
        let pins: HashMap<&str, usize> = self
            .pins
            .iter()
            .enumerate()
            .flat_map(|(n, pin)| pin.places.iter().map(move |&place| (place, n)))
            .map(|(place, n)| (self.places[place].map.as_str(), n))
            .collect();
        let mut ways: Vec<[usize; 2]> = Vec::new();
        let mut from: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for link in links {
            match (pins.get(link.map.as_str()), pins.get(link.to.as_str())) {
                (Some(&a), Some(&b)) if a != b => ways.push([a.min(b), a.max(b)]),
                // Someone who takes you there, not a warp.
                (None, Some(&pin)) if link.kind != 200 && elsewhere(&link.map) => from.entry(&link.map).or_default().push(pin),
                _ => {}
            }
        }
        ways.sort_unstable();
        ways.dedup();
        for pins in from.values_mut() {
            pins.sort_unstable();
            pins.dedup();
        }
        let region = |pin: usize| self.places[self.pins[pin].places[0]].host;
        let regions = |pins: &[usize]| pins.iter().map(|&pin| region(pin)).collect::<std::collections::BTreeSet<_>>().len();
        let harbour = from.into_iter().max_by_key(|(_, pins)| regions(pins)).filter(|(_, pins)| regions(pins) >= 3);
        let harbour = harbour.map(|(map, pins)| (map.to_owned(), pins));
        (self.harbour, self.ways) = (harbour, ways);
    }

    /// Whether its picture is a page of islands.
    fn isles(&self) -> bool {
        self.pieces.as_ref().is_some_and(|pieces| pieces.len() > 1)
    }

    /// A point of the picture as a share of the chart, by the piece that shows it or is nearest, and that piece.
    fn on_chart(&self, at: [f32; 2]) -> Option<([f32; 2], usize)> {
        let pieces = self.pieces.as_ref()?;
        let (piece, (from, to)) = pieces.iter().enumerate().min_by(|a, b| apart(a.1.0, at).total_cmp(&apart(b.1.0, at)))?;
        Some((std::array::from_fn(|n| to[n] + ((at[n] - from[n]) / (from[n + 2] - from[n])).clamp(0.0, 1.0) * (to[n + 2] - to[n])), piece))
    }
}

/// The share of the chart in the middle of the stage, moved so the chart fills it at this zoom.
fn held_in(middle: [f32; 2], zoom: f32) -> [f32; 2] {
    middle.map(|at| at.clamp(0.5 / zoom, 1.0 - 0.5 / zoom))
}

/// The worlds with a tab of their own, and those behind the last one: all have one when they fit, else the ones with
/// the most maps, in the data's order.
fn tab_order(sizes: &[usize], most: usize) -> (Vec<usize>, Vec<usize>) {
    if sizes.len() <= most {
        return ((0..sizes.len()).collect(), Vec::new());
    }
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&n| (std::cmp::Reverse(sizes[n]), n));
    let (mut shown, mut rest) = (order[..most.max(1) - 1].to_vec(), order[most.max(1) - 1..].to_vec());
    shown.sort_unstable();
    rest.sort_unstable();
    (shown, rest)
}

/// The maps of every world whose name or file name has `words` in it, the best first: world and place.
fn search(pages: &[Page], names: &HashMap<String, String>, words: &str) -> Vec<(usize, usize)> {
    let words = words.trim().to_lowercase();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (world, page) in pages.iter().enumerate() {
        for (index, place) in page.places.iter().enumerate() {
            let full = names.get(&place.map).map_or("", String::as_str);
            let dungeon = page.pin_of(index).map_or("", |pin| &page.pins[pin].name);
            let [map, name, full, dungeon] = [&place.map, &place.name, full, dungeon].map(|text| text.to_lowercase());
            let rank = if map == words || name == words {
                0
            } else if name.starts_with(&words) || map.starts_with(&words) {
                1
            } else if [&map, &name, &full, &dungeon].iter().any(|text| text.contains(&words)) {
                2
            } else {
                continue;
            };
            found.push((rank, place.kind, world, map, index));
        }
    }
    found.sort_unstable();
    found.into_iter().map(|(_, _, world, _, index)| (world, index)).collect()
}

/// A line of the inspector's list: a heading, or a map.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Head(String),
    Map(usize),
}

/// The maps listed beside `chosen`: its region's towns, then its fields, then each dungeon's floors.
fn lines(page: &Page, chosen: usize) -> Vec<Line> {
    let Some(host) = page.places.get(chosen).map(|place| place.host) else { return Vec::new() };
    let here = |place: usize| page.places[place].host == host;
    let mut all = Vec::new();
    for kind in [Kind::Town, Kind::Field] {
        let of: Vec<_> = page.pins.iter().filter(|pin| pin.kind == kind).flat_map(|pin| pin.places.iter().copied()).filter(|&place| here(place)).collect();
        if !of.is_empty() {
            all.push(Line::Head(if of.len() == 1 { kind.name() } else { kind.many() }.to_uppercase()));
            all.extend(of.into_iter().map(Line::Map));
        }
    }
    for pin in page.pins.iter().filter(|pin| pin.kind == Kind::Dungeon && here(pin.places[0])) {
        all.push(Line::Head(format!("DUNGEON · {}", pin.name)));
        all.extend(pin.places.iter().copied().map(Line::Map));
    }
    all
}

fn meet(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// A pin to be placed (`settle`).
#[derive(Clone, Copy)]
struct Mark {
    at: [f32; 2],
    kind: Kind,
    reach: i32,
    /// Its name's width; none when it isn't to have one.
    wide: Option<i32>,
    /// A town of its own: named whatever is there.
    must: bool,
}

impl Mark {
    /// A field's dot, which a name may cover when it has to.
    fn dot(&self) -> bool {
        self.kind == Kind::Field && self.reach < 8
    }

    fn boxed(&self, [x, y]: [i32; 2]) -> [i32; 4] {
        let r = self.reach - 2;
        [x - r, y - r, 2 * r, 2 * r]
    }
}

/// The box of `n`'s name: under its pin, over it, right or left of it, wherever it covers least. None where even that
/// is too much. With `firm` the dungeons are where they stay.
fn name_place(marks: &[Mark], spots: &[[i32; 2]], tags: &[Option<[i32; 4]>], n: usize, [w, h]: [i32; 2], firm: bool) -> Option<[i32; 4]> {
    let (mark, [x, y]) = (marks[n], spots[n]);
    let (r, wide, high) = (mark.reach, mark.wide? + 12, SMALL_H + 4);
    let left = (x - wide / 2).clamp(2, (w - wide - 2).max(2));
    let all = [[left, y + r], [left, y - r - high], [x + r + 2, y - high / 2], [x - r - 2 - wide, y - high / 2]];
    let cost = |rect: [i32; 4]| {
        let names = 100 * tags.iter().flatten().filter(|&&tag| meet(rect, tag)).count();
        let pins = marks.iter().zip(spots).enumerate().filter(|&(other, (mark, &spot))| other != n && meet(rect, mark.boxed(spot)));
        names
            + pins
                .map(|(_, (mark, _))| match mark.kind {
                    _ if mark.dot() => 4,
                    Kind::Dungeon if !firm => 10,
                    _ => 100,
                })
                .sum::<usize>()
    };
    let inside = all.into_iter().filter(|&[x, y]| x >= 2 && y >= 2 && x + wide <= w - 2 && y + high <= h - 2);
    let (rect, least) = inside.map(|[x, y]| [x, y, wide, high]).map(|rect| (rect, cost(rect))).min_by_key(|&(_, cost)| cost)?;
    let most = match mark.kind {
        _ if mark.must => usize::MAX,
        Kind::Town => 99,
        _ => 3,
    };
    (least <= most).then_some(rect)
}

/// Where the pins and their names go, the more important first in `marks`: the towns and fields apart from each other,
/// the towns' names, then each dungeon as near its place as it covers none of those, then the other names.
fn settle(marks: &[Mark], size: [i32; 2]) -> (Vec<[i32; 2]>, Vec<Option<[i32; 4]>>) {
    let kept = |[x, y]: [f32; 2], reach: i32| {
        let edge = reach as f32 + 2.0;
        [x.clamp(edge, size[0] as f32 - edge) as i32, y.clamp(edge, size[1] as f32 - edge) as i32]
    };
    let mut spots: Vec<[i32; 2]> = marks.iter().map(|mark| kept(mark.at, mark.reach)).collect();
    let mut tags = vec![None; marks.len()];
    let (dungeons, still): (Vec<usize>, Vec<usize>) = (0..marks.len()).partition(|&n| marks[n].kind == Kind::Dungeon);
    let mut apart: Vec<_> = still.iter().map(|&n| (marks[n].at, marks[n].reach as f32)).collect();
    spread(&mut apart);
    for (&n, (at, _)) in still.iter().zip(apart) {
        spots[n] = kept(at, marks[n].reach);
    }
    for &n in still.iter().filter(|&&n| marks[n].kind == Kind::Town) {
        tags[n] = name_place(marks, &spots, &tags, n, size, false);
    }
    for (order, &n) in dungeons.iter().enumerate() {
        let near = |a: [i32; 2], other: usize, room: i32| {
            let [dx, dy] = [a[0] - spots[other][0], a[1] - spots[other][1]];
            dx * dx + dy * dy < (marks[n].reach + marks[other].reach + room).pow(2)
        };
        let free = |&at: &[i32; 2]| {
            let pins = still.iter().filter(|&&other| !marks[other].dot()).chain(&dungeons[..order]);
            !pins.into_iter().any(|&other| near(at, other, 1)) && !tags.iter().flatten().any(|&tag| meet(marks[n].boxed(at), tag))
        };
        let dots = |at: &[i32; 2]| still.iter().filter(|&&other| marks[other].dot() && near(*at, other, 0)).count();
        let found = (0..20).find_map(|step| {
            let turns = (0..16).map(|turn| (turn as f32 * std::f32::consts::TAU / 16.0).sin_cos());
            let around = turns.map(|(sin, cos)| kept([marks[n].at[0] + cos * step as f32 * 3.0, marks[n].at[1] + sin * step as f32 * 3.0], marks[n].reach));
            around.filter(free).min_by_key(dots)
        });
        spots[n] = found.unwrap_or(spots[n]);
    }
    for n in (0..marks.len()).filter(|&n| marks[n].kind != Kind::Town) {
        tags[n] = name_place(marks, &spots, &tags, n, size, true);
    }
    (spots, tags)
}

/// Where each pin of a page is on the chart and its name's box, none for one that doesn't show.
type PinPlaces = (Vec<Option<[i32; 2]>>, Vec<Option<[i32; 4]>>);

/// A tab's place and its world; none for the one with the rest behind it.
type Tab = ([i32; 4], Option<usize>);

/// The window's parts by the screen's size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layout {
    size: [i32; 2],
    stage: [i32; 4],
}

/// As large as fits, the stage in the chart's shape.
fn layout([w, h]: [f32; 2]) -> Layout {
    let top = HEADER + 4;
    let shape = CHART[0] as f32 / CHART[1] as f32;
    let high = (h - 12.0 - (top + FOOTER) as f32).max(120.0);
    let wide = (w - 16.0 - (2 * PAD) as f32).min(high * shape).clamp(200.0, 1240.0);
    let stage = [wide as i32, (wide / shape) as i32];
    Layout { size: [PAD * 2 + stage[0], top + stage[1] + FOOTER], stage: [PAD, top, stage[0], stage[1]] }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Title,
    Minimize,
    Close,
    Inside,
    Tab(usize),
    More,
    Search,
    Clear,
    Found(usize),
    Filter(usize),
    /// The chart where no map is: an island (its piece), or the sea.
    Isle(usize),
    Sea,
    Harbour,
    Closer(bool),
    Whole,
    List,
    Pin(usize),
    Row(usize),
    Copy,
    Warp,
    Minimap,
}

/// What a click asks of the game.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Close,
    Copy(String),
    Warp(String),
    Minimap(String),
}

pub struct Atlas {
    pub frame: Frame,
    pub typing: bool,
    query: String,
    pages: Vec<Page>,
    names: HashMap<String, String>,
    world: usize,
    /// The chosen map (`Page::places`), whether its card is up, and the card's list of maps with its first row.
    chosen: usize,
    card: bool,
    listed: bool,
    scroll: usize,
    /// Which kinds of pins show, and whether the routes do.
    shown: [bool; 3],
    routes: bool,
    /// Which of `ZOOMS`, the share of the chart in the middle, and where the chart was taken hold of, its middle then.
    zoom: usize,
    middle: [f32; 2],
    pan: Option<([f32; 2], [f32; 2])>,
    /// When the fields last turned from dots to badges or back.
    swapped: Option<Instant>,
    more: bool,
    held_bar: Option<HeldBar>,
    copied: Option<Instant>,
    started: Instant,
    /// The map the player is on, and a navigation's route.
    here: String,
    route: Vec<String>,
    colors: HashMap<u32, Texture>,
    /// Its pictures by name: the worlds' charts, the chosen map's and the islands' names, the player's head.
    images: HashMap<String, Option<Texture>>,
    spots: Spots,
}

/// Where things are on the whole chart at its zoom, in the screen's pixels.
#[derive(Default)]
struct Spots {
    /// What they were placed for: the world and the zoom, the kinds shown, and the stage.
    of: Option<([usize; 2], [bool; 3], [i32; 4])>,
    /// The pins that show, their names' boxes, and the islands' names (`isle:` and the piece).
    pins: Vec<Option<[i32; 2]>>,
    tags: Vec<Option<[i32; 4]>>,
    isles: Vec<Option<[i32; 4]>>,
}

impl Atlas {
    pub fn open(gpu: &Gpu, worlds: &[World], names: &HashMap<String, String>, tables: &NaviTables, head: Option<&RgbaImage>, map: &str) -> Option<Self> {
        let levels = levels(&tables.monsters);
        let mut pages: Vec<Page> = worlds.iter().map(|world| page(world, names, &levels)).filter(|page| !page.places.is_empty()).collect();
        if pages.is_empty() {
            return None;
        }
        let worlds: HashMap<String, usize> =
            pages.iter().enumerate().flat_map(|(world, page)| page.places.iter().map(move |place| (place.map.clone(), world))).collect();
        let mut people: HashMap<&str, usize> = HashMap::new();
        tables.npcs.iter().for_each(|npc| *people.entry(&npc.map).or_default() += 1);
        for (n, page) in pages.iter_mut().enumerate() {
            page.places.iter_mut().for_each(|place| place.busy = people.get(place.map.as_str()).copied().unwrap_or(0));
            page.find_legs();
            page.find_ways(&tables.links, &|map| worlds.get(map).is_some_and(|&world| world != n));
        }
        let size = layout(screen()).size.map(|side| side as f32);
        let mut frame = Frame::new([0, 1].map(|n| ((screen()[n] - size[n]) / 2.0).floor().max(0.0)), size[0]);
        frame.open = true;
        let mut atlas = Self {
            frame,
            typing: false,
            query: String::new(),
            pages,
            names: names.clone(),
            world: 0,
            chosen: 0,
            card: false,
            listed: false,
            scroll: 0,
            shown: [true; 3],
            routes: true,
            zoom: 0,
            middle: [0.5; 2],
            pan: None,
            swapped: None,
            more: false,
            held_bar: None,
            copied: None,
            started: crate::control::now(),
            here: map.to_owned(),
            route: Vec::new(),
            colors: colors(gpu, &SHARED),
            images: way_marks(gpu).chain([("head".to_owned(), head.map(|head| gpu.texture(head, false)))]).collect(),
            spots: Spots::default(),
        };
        let there = atlas.find(map);
        match there {
            Some((world, place)) => atlas.choose(world, place),
            None => atlas.turn_to(0),
        }
        Some(atlas)
    }

    fn find(&self, map: &str) -> Option<(usize, usize)> {
        self.pages.iter().enumerate().find_map(|(world, page)| Some((world, page.places.iter().position(|place| place.map == map)?)))
    }

    fn page(&self) -> &Page {
        &self.pages[self.world]
    }

    fn place(&self) -> &Place {
        &self.page().places[self.chosen]
    }

    /// Opens a world, at the player's map when it's there, else at its first town, or a large one's busiest.
    fn turn_to(&mut self, world: usize) {
        (self.zoom, self.middle) = (0, [0.5; 2]);
        let page = &self.pages[world];
        let here = page.places.iter().position(|place| place.map == self.here);
        let towns = (0..page.places.len()).filter(|&place| page.large() && page.places[place].kind == Kind::Town);
        let busiest = towns.max_by_key(|&place| page.places[place].busy);
        self.choose(world, here.or(busiest).or_else(|| page.first(0..page.places.len())).unwrap_or(0));
    }

    fn choose(&mut self, world: usize, place: usize) {
        if self.world != world {
            (self.zoom, self.middle) = (0, [0.5; 2]);
        }
        (self.world, self.chosen, self.more, self.card) = (world, place, false, true);
        self.started = crate::control::now();
        // A dungeon's floors are there to pick from at once.
        let page = self.page();
        self.listed = page.pin_of(place).is_some_and(|pin| page.pins[pin].places.len() > 1);
        self.show_line();
        // The pin of a map found from afar comes into sight.
        if let Some((at, _)) = self.page().pin_of(place).and_then(|pin| self.page().on_chart(self.page().pins[pin].at)) {
            let [near, zoom] = [0.42 / ZOOMS[self.zoom], ZOOMS[self.zoom]];
            let middle = held_in(self.middle, zoom);
            self.middle = held_in(std::array::from_fn(|n| middle[n].clamp(at[n] - near, at[n] + near)), zoom);
        }
    }

    /// Scrolls the list to the chosen map, in the middle where it can be.
    fn show_line(&mut self) {
        let at = lines(self.page(), self.chosen).iter().position(|line| *line == Line::Map(self.chosen)).unwrap_or(0);
        self.scroll = at.saturating_sub(self.rows() / 2);
        self.scroll_by(0);
    }

    pub fn height(&self) -> f32 {
        if self.frame.minimized { BOOK_HEADER_H } else { layout(screen()).size[1] as f32 }
    }

    pub fn covers(&self, cursor: [f32; 2]) -> bool {
        let [w, _] = layout(screen()).size;
        crate::contains(self.frame.position, [w as f32, self.height()], cursor)
    }

    /// The rows of the card's list.
    fn rows(&self) -> usize {
        let room = (layout(screen()).stage[3] - CARD[1] - 30) / ROW;
        lines(self.page(), self.chosen).len().min(LISTED).min(room.max(1) as usize)
    }

    /// The chosen map's card, by its pin; none while that is out of sight.
    fn card(&self) -> Option<[i32; 4]> {
        let stage = layout(screen()).stage;
        let [x0, y0, w, h] = stage;
        let page = self.page();
        let pin = page.pin_of(self.chosen).map(|pin| self.lead(pin)).filter(|_| self.card)?;
        let [x, y] = match self.spots.pins.get(pin).copied().flatten() {
            Some(spot) => self.seen_at(spot),
            None => self.placed(page.on_chart(page.pins[pin].at)?.0),
        };
        if !inside(stage, [x as f32, y as f32]) {
            return None;
        }
        let [wide, high] = CARD;
        // Beside the pin or, on a large world, in a corner: where it covers least, and near the pin.
        let (right, low) = ((x0 + w - wide - 6).max(x0 + 6), (y0 + h - high - 6).max(y0 + 6));
        let others: Vec<([i32; 4], i32)> = (0..page.pins.len())
            .filter_map(|n| {
                let [x, y] = self.seen_at(self.spots.pins.get(n).copied().flatten()?);
                let weight = if n == pin { 50 } else { [6, 1, 3][page.pins[n].kind as usize] };
                let r = self.reach(page.pins[n].kind).max(4) + if n == pin { 8 } else { 0 };
                Some(([x - r, y - r, 2 * r, 2 * r], weight))
            })
            .chain(self.spots.tags.iter().flatten().map(|&[x, y, w, h]| {
                let [x, y] = self.seen_at([x, y]);
                ([x, y, w, h], 3)
            }))
            .collect();
        let beside = [x + 34, x - 34 - wide].into_iter().flat_map(|left| [y - 52, y - high + 20, y - 20].map(|top| [left, top.clamp(y0 + 6, low)]));
        let corners = [[x0 + 8, low - 2], [right - 2, low - 2], [right - 2, y0 + 8], [x0 + 8, y0 + 8]].into_iter().filter(|_| page.large());
        let fits = beside.chain(corners).filter(|&[left, _]| left >= x0 + 6 && left <= right);
        let cost = |&[left, top]: &[i32; 2]| {
            let covered: i32 = others.iter().filter(|(rect, _)| meet([left, top, wide, high], *rect)).map(|(_, weight)| weight).sum();
            let far = ((left + wide / 2 - x) as f32).hypot((top + high / 2 - y) as f32);
            covered * 100 + far as i32
        };
        let [left, top] = fits.min_by_key(cost).unwrap_or([(x + 34).clamp(x0 + 6, right), (y + 30).clamp(y0 + 6, low)]);
        // Its list opens downwards, as far as there is room.
        let high = if self.listed { high + self.rows() as i32 * ROW + 8 } else { high };
        Some([left, top.min(y0 + h - high - 6).max(y0 + 6), wide, high])
    }

    /// The chart's size on the screen at its zoom.
    fn chart_size(&self) -> [f32; 2] {
        let [_, _, w, h] = layout(screen()).stage;
        [w as f32 * ZOOMS[self.zoom], h as f32 * ZOOMS[self.zoom]]
    }

    /// Where the chart's corner is in the window.
    fn corner(&self) -> [f32; 2] {
        let [x, y, w, h] = layout(screen()).stage.map(|side| side as f32);
        let (middle, size) = (held_in(self.middle, ZOOMS[self.zoom]), self.chart_size());
        [(x + w / 2.0 - middle[0] * size[0]).round(), (y + h / 2.0 - middle[1] * size[1]).round()]
    }

    /// A place of the whole chart (`Spots`) in the window, and a share of it.
    fn seen_at(&self, [x, y]: [i32; 2]) -> [i32; 2] {
        let [left, top] = self.corner().map(|side| side as i32);
        [left + x, top + y]
    }

    fn placed(&self, share: [f32; 2]) -> [i32; 2] {
        let size = self.chart_size();
        self.seen_at([0, 1].map(|n| (share[n] * size[n]) as i32))
    }

    fn zoom_to(&mut self, zoom: usize) {
        let was = self.crowded();
        self.zoom = zoom;
        if self.crowded() != was {
            self.swapped = Some(crate::control::now());
        }
    }

    /// Closer or farther, the place under `local` staying there.
    fn zoom_at(&mut self, local: [f32; 2], closer: bool) {
        let (corner, size) = (self.corner(), self.chart_size());
        let share: [f32; 2] = std::array::from_fn(|n| (local[n] - corner[n]) / size[n]);
        self.zoom_to(if closer { (self.zoom + 1).min(ZOOMS.len() - 1) } else { self.zoom.saturating_sub(1) });
        let ([x, y, w, h], size) = (layout(screen()).stage.map(|side| side as f32), self.chart_size());
        let off = [local[0] - x - w / 2.0, local[1] - y - h / 2.0];
        self.middle = held_in(std::array::from_fn(|n| share[n] - off[n] / size[n]), ZOOMS[self.zoom]);
    }

    fn scroll_by(&mut self, rows: i32) {
        let last = lines(self.page(), self.chosen).len().saturating_sub(self.rows());
        self.scroll = self.scroll.saturating_add_signed(rows as isize).min(last);
    }

    /// The wheel: over the card's list its rows, elsewhere on the chart closer or farther.
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32) {
        let local = self.local(cursor);
        if self.frame.minimized || rows == 0 || !inside(layout(screen()).stage, local) {
            return;
        }
        if self.card().is_some_and(|card| inside(card, local)) {
            if self.listed {
                self.scroll_by(rows);
            }
        } else {
            self.zoom_at(local, rows < 0);
        }
    }

    fn local(&self, cursor: [f32; 2]) -> [f32; 2] {
        [cursor[0] - self.frame.position[0], cursor[1] - self.frame.position[1]]
    }

    fn since(&self, from: Instant) -> u128 {
        crate::control::now().saturating_duration_since(from).as_millis()
    }

    /// Before it's drawn: the pictures it needs now, its width on this screen, the player's map and the route.
    pub fn prepare(&mut self, gpu: &Gpu, grf: &Grf, font: &Font, map: &str, route: &[&str]) {
        let layout = layout(screen());
        self.frame.set_width(layout.size[0] as f32);
        if self.here != map {
            self.here = map.to_owned();
        }
        if self.route.iter().map(String::as_str).ne(route.iter().copied()) {
            self.route = route.iter().map(|&map| map.to_owned()).collect();
        }
        self.scroll_by(0);
        self.load_world(gpu, grf, font);
        self.images.entry("title".into()).or_insert_with(|| Some(gpu.texture_hd(&title(font, TITLE, TITLE_SIZE, 0xF6D690), 2.0)));
        // Only the chosen map's name is kept.
        let name = format!("name:{}", self.place().map);
        if !self.images.contains_key(&name) {
            self.images.retain(|key, _| !key.starts_with("name:"));
            let room = CARD[0] - 46 - font.width(&format!("[{}]", self.place().map)).ceil() as i32 - 48;
            let fits = |&size: &i32| title_width(font, &self.place().name, size) <= room;
            // A town goes by its own name before it goes smaller.
            let town = self.place().kind == Kind::Town && own_name(&self.place().map);
            let size = if town { NAME_SIZES[0] } else { NAME_SIZES.into_iter().find(fits).unwrap_or(NAME_SIZES[2]) };
            let words = fitting(font, &self.place().name, size, room);
            self.images.insert(name, Some(gpu.texture_hd(&title(font, &words, size, 0xF4F8FF), 2.0)));
        }
        let of = ([self.world, self.zoom], self.shown, layout.stage);
        if self.spots.of != Some(of) {
            self.spots.of = Some(of);
            (self.spots.pins, self.spots.tags) = self.pin_places(font);
            self.spots.isles = self.isle_places(font);
        }
    }

    fn load_world(&mut self, gpu: &Gpu, grf: &Grf, font: &Font) {
        let world = self.world;
        if self.pages[world].pieces.is_some() {
            return;
        }
        let page = &mut self.pages[world];
        let Ok(mut image) = load_image(grf, &format!("{UI}{}", page.image)) else {
            page.pieces = Some(Vec::new());
            return;
        };
        glass::erase_boxes(&mut image, &page.boxes);
        let graded = page.image.eq_ignore_ascii_case(GRADED);
        let chart = glass::chart(&image, graded);
        page.pieces = Some(chart.pieces);
        let picture = gpu.picture(&chart.image);
        self.images.insert(format!("chart:{world}"), Some(if graded { picture.graded() } else { picture }));
        for piece in 0..self.page().pieces.as_ref().map_or(0, Vec::len) {
            if let Some(name) = self.isle_name(piece) {
                self.images.insert(format!("isle:{world}:{piece}"), Some(gpu.texture_hd(&title(font, &name, ISLE_SIZE, 0xE6DEC4), 2.0)));
            }
        }
    }

    /// The first town on an island, whose name is the island's.
    fn isle_town(&self, piece: usize) -> Option<usize> {
        let page = self.page();
        let there = page.pins.iter().filter(|pin| page.on_chart(pin.at).is_some_and(|(_, on)| on == piece)).flat_map(|pin| pin.places.iter().copied());
        page.first(there).filter(|_| page.isles())
    }

    fn isle_name(&self, piece: usize) -> Option<String> {
        Some(short(&self.page().places[self.isle_town(piece)?].name))
    }

    /// Whether the open world's fields are dots now.
    fn crowded(&self) -> bool {
        self.zoom < 2 && self.page().large()
    }

    /// How far the fields are from dots (0) to badges (1).
    fn grown(&self) -> f32 {
        let part = self.swapped.map_or(1.0, |at| (self.since(at) as f32 / SWAP_MS).min(1.0));
        let part = part * (2.0 - part);
        if self.crowded() { 1.0 - part } else { part }
    }

    /// The pin that stands for `pin` at this zoom: on a whole large world a town stands for its parts.
    fn lead(&self, pin: usize) -> usize {
        self.page().pins[pin].hub.filter(|_| self.zoom == 0 && self.page().large()).unwrap_or(pin)
    }

    fn reach(&self, kind: Kind) -> i32 {
        match (kind, self.crowded()) {
            (Kind::Town, _) => 15,
            (Kind::Field, true) => 4,
            (Kind::Field, false) => 15,
            (Kind::Dungeon, true) => 9,
            (Kind::Dungeon, false) => 13,
        }
    }

    /// The pins' middles on the whole chart, for those that show, and their names' boxes (`settle`): the busiest towns
    /// first. A name that is there already (a town's and its dungeon's) isn't written twice.
    fn pin_places(&self, font: &Font) -> PinPlaces {
        let page = self.page();
        let size = self.chart_size();
        let mut order: Vec<usize> = (0..page.pins.len()).filter(|&n| self.shown[page.pins[n].kind as usize] && self.lead(n) == n).collect();
        order.sort_by_key(|&n| {
            let pin = &page.pins[n];
            ([0, 2, 1][pin.kind as usize], pin.hub.is_some(), std::cmp::Reverse(page.places[pin.places[0]].busy), n)
        });
        let mut written = std::collections::HashSet::new();
        let (order, marks): (Vec<usize>, Vec<Mark>) = order
            .into_iter()
            .filter_map(|n| {
                let pin = &page.pins[n];
                let ([x, y], _) = page.on_chart(pin.at)?;
                let letters = pin.name.to_lowercase().split_whitespace().collect::<String>();
                let named = (pin.kind != Kind::Field || !self.crowded()) && written.insert(letters);
                let wide = named.then(|| font.width(&pin.name).ceil() as i32);
                let must = pin.kind == Kind::Town && own_name(page.map_of(n));
                Some((n, Mark { at: [x * size[0], y * size[1]], kind: pin.kind, reach: self.reach(pin.kind), wide, must }))
            })
            .unzip();
        let (mut pins, mut names) = (vec![None; page.pins.len()], vec![None; page.pins.len()]);
        let (spots, tags) = settle(&marks, size.map(|side| side as i32));
        for ((n, spot), tag) in order.into_iter().zip(spots).zip(tags) {
            (pins[n], names[n]) = (Some(spot), tag);
        }
        (pins, names)
    }

    /// Each island's name on the chart: under its pins, or as near there as it covers none of them.
    fn isle_places(&self, font: &Font) -> Vec<Option<[i32; 4]>> {
        let page = self.page();
        let size = self.chart_size().map(|side| side as i32);
        let Some(pieces) = page.pieces.as_ref().filter(|_| page.isles()) else { return Vec::new() };
        let mut taken: Vec<[i32; 4]> = self.spots.pins.iter().flatten().map(|&[x, y]| [x - 18, y - 18, 36, 36]).collect();
        taken.extend(self.spots.tags.iter().flatten());
        // The compass and the harbour under it.
        taken.push([size[0] / 2 - 70, size[1] / 2 - 70, 140, 150]);
        let mut places = Vec::new();
        for (n, (_, to)) in pieces.iter().enumerate() {
            let spots: Vec<[i32; 2]> = page
                .pins
                .iter()
                .zip(&self.spots.pins)
                .filter(|(pin, _)| page.on_chart(pin.at).is_some_and(|(_, on)| on == n))
                .filter_map(|(_, spot)| *spot)
                .collect();
            let found = self.isle_name(n).filter(|_| !spots.is_empty()).and_then(|name| {
                let (wide, high) = (title_width(font, &name, ISLE_SIZE), crate::vigrid_db::title_height(ISLE_SIZE));
                let best = [spots.iter().map(|spot| spot[0]).sum::<i32>() / spots.len() as i32, spots.iter().map(|spot| spot[1]).max()? + 46];
                let [left, top, right, bottom] =
                    [to[0] * size[0] as f32, to[1] * size[1] as f32, to[2] * size[0] as f32, to[3] * size[1] as f32].map(|side| side as i32);
                let across = (left + 12..(right - wide - 12).max(left + 13)).step_by(8);
                let all = across.flat_map(|x| (top + 12..(bottom - high - 10).max(top + 13)).step_by(8).map(move |y| [x, y, wide, high]));
                all.filter(|&rect| !taken.iter().any(|&other| meet(rect, other)))
                    .min_by_key(|&[x, y, ..]| (x + wide / 2 - best[0]).pow(2) + (y + high / 2 - best[1]).pow(2))
            });
            taken.extend(found);
            places.push(found);
        }
        places
    }

    fn found(&self) -> Vec<(usize, usize)> {
        search(&self.pages, &self.names, &self.query)
    }

    fn parts<'f>(&self, font: &'f Font, pointer: [f32; 2]) -> Parts<'f, Hit> {
        let mut p = Parts::glass(font, pointer);
        let layout = layout(screen());
        let search = self.header(&mut p, layout);
        if self.frame.minimized {
            return p;
        }
        self.stage(&mut p, layout.stage);
        self.footer(&mut p, layout);
        if let Some(card) = self.card() {
            self.map_card(&mut p, card);
        }
        if self.more {
            self.more_list(&mut p);
        } else if self.typing && !self.query.trim().is_empty() {
            self.found_list(&mut p, search);
        }
        p
    }

    /// The title, the tabs and the search box; that box.
    fn header(&self, p: &mut Parts<Hit>, layout: Layout) -> [i32; 4] {
        let [w, _] = layout.size;
        let title_w = title_width(p.font, TITLE, TITLE_SIZE);
        p.image([56, 14, title_w, crate::vigrid_db::title_height(TITLE_SIZE)], "title".into());
        let wide = (w * 19 / 100).clamp(110, 200);
        let search = [w - 76 - wide, 13, wide, 26];
        if self.frame.minimized {
            return search;
        }
        self.search_box(p, search);
        let (tabs, _) = self.tabs(p.font, layout);
        if let (Some(&(first, _)), Some(&(last, _))) = (tabs.first(), tabs.last()) {
            p.plate([first[0] - 4, 11, last[0] + last[2] - first[0] + 8, 30], |glass| &glass.book.capsule);
        }
        for (rect, tab) in tabs {
            let [x, y, w, h] = rect;
            let on = tab.map_or_else(|| self.behind(p.font, layout).contains(&self.world), |world| world == self.world);
            if on {
                p.glow([x - 6, y - 5, w + 12, h + 10]);
                p.plate(rect, |glass| &glass.book.pills[1]);
            } else if p.hovered(rect) || (tab.is_none() && self.more) {
                p.plate(rect, |glass| &glass.book.pills[0]);
            }
            let label = tab.map_or(if on { self.page().name.as_str() } else { "Other" }, |world| &self.pages[world].name);
            if tab.is_some() {
                p.centred(rect, label, if on { WHITE } else { HINT }, on);
            } else {
                p.centred([x, y, w - 14, h], label, if on { WHITE } else { HINT }, on);
                p.piece([x + w - 18, y + h / 2 - 4, 10, 10], |glass| &glass.atlas.down);
            }
            p.hit(rect, tab.map_or(Hit::More, Hit::Tab), None);
        }
        search
    }

    /// The tabs that fit between the title and the search box: their places and worlds, the last (no world) for the
    /// rest, which come second.
    fn tabs(&self, font: &Font, layout: Layout) -> (Vec<Tab>, Vec<usize>) {
        let [w, _] = layout.size;
        let from = 56 + title_width(font, TITLE, TITLE_SIZE) + 10;
        let to = w - 76 - (w * 19 / 100).clamp(110, 200) - 10;
        let sizes: Vec<usize> = self.pages.iter().map(|page| page.places.len()).collect();
        let width = |name: &str| font.bold_width(name).ceil() as i32 + 14;
        let mut best = None;
        for most in (1..=TABS).rev() {
            let (shown, rest) = tab_order(&sizes, most);
            let mut all: Vec<_> = shown.iter().map(|&world| (width(&self.pages[world].name), Some(world))).collect();
            if !rest.is_empty() {
                let widest = rest.iter().map(|&world| width(&self.pages[world].name)).max().unwrap_or(0);
                all.push((widest.max(width("Other")) + 14, None));
            }
            let sum = all.iter().map(|(w, _)| w + 2).sum::<i32>();
            let fits = sum <= to - from;
            best = Some((all, rest, sum));
            if fits {
                break;
            }
        }
        let Some((all, rest, sum)) = best else { return (Vec::new(), Vec::new()) };
        // In the middle of the window where there's room, else between its neighbours.
        let mut x = ((w - sum) / 2).clamp(from, (to - sum).max(from));
        let placed = all.into_iter().map(|(w, world)| {
            x += w + 2;
            ([x - w - 2, 13, w, 26], world)
        });
        (placed.collect(), rest)
    }

    fn behind(&self, font: &Font, layout: Layout) -> Vec<usize> {
        self.tabs(font, layout).1
    }

    fn search_box(&self, p: &mut Parts<Hit>, rect: [i32; 4]) {
        let [x, y, w, h] = rect;
        p.plate(rect, if self.typing { |glass| &glass.book.pills[0] } else { |glass| &glass.book.capsule });
        p.glass_search_icon([x + 9, y + (h - 14) / 2, 14, 14]);
        let (at, top) = (x + 29, y + (h - SMALL_H) / 2 + 1);
        p.hit(rect, Hit::Search, None);
        if self.query.is_empty() && !self.typing {
            let hint = p.fit("Search map...", w - 36);
            p.text(at, top, &hint, HINT);
            return;
        }
        // The end of what's typed stays in sight.
        let mut shown = self.query.as_str();
        while p.width(shown) > w - 54 {
            shown = &shown[shown.char_indices().nth(1).map_or(shown.len(), |(at, _)| at)..];
        }
        let end = at + p.text(at, top, shown, TEXT);
        if self.typing && (self.since(self.started) / 500).is_multiple_of(2) {
            p.fill(end + 1, top - 1, 1, SMALL_H, TEXT);
        }
        if !self.query.is_empty() {
            let clear = [x + w - 24, y, 24, h];
            p.centred(clear, "x", if p.hovered(clear) { WHITE } else { HINT }, true);
            p.hit(clear, Hit::Clear, Some("Clear".into()));
        }
    }

    /// What lies on the chart, which is drawn under it (`draw`).
    fn stage(&self, p: &mut Parts<Hit>, stage: [i32; 4]) {
        let page = self.page();
        let pieces = page.pieces.as_deref().unwrap_or_default();
        p.hit(stage, Hit::Sea, None);
        if pieces.is_empty() {
            p.centred(stage, "The game data has no picture of this world.", HINT, false);
        }
        // A box of the chart (shares: left, top, right, bottom), as much of it as shows.
        let part = |[left, top, right, bottom]: [f32; 4]| {
            let ([l, t], [r, b]) = (self.placed([left, top]), self.placed([right, bottom]));
            let (l, t) = (l.max(stage[0]), t.max(stage[1]));
            let (w, h) = (r.min(stage[0] + stage[2]) - l, b.min(stage[1] + stage[3]) - t);
            (w > 0 && h > 0).then_some([l, t, w, h])
        };
        if page.isles() {
            for (n, (_, to)) in pieces.iter().enumerate() {
                if let Some(rect) = part(*to) {
                    p.hit(rect, Hit::Isle(n), None);
                }
            }
            self.harbour(p, stage);
        }
        for (n, rect) in self.spots.isles.iter().enumerate() {
            if let Some([x, y, w, h]) = *rect {
                let [x, y] = self.seen_at([x, y]);
                if within(stage, [x, y, w, h]) {
                    p.image([x, y, w, h], format!("isle:{}:{n}", self.world));
                }
            }
        }
        let spots: Vec<Option<[i32; 2]>> = (0..page.pins.len())
            .map(|n| {
                let reach = self.reach(page.pins[n].kind);
                let [x, y] = self.seen_at(self.spots.pins.get(n).copied().flatten()?);
                within(stage, [x - reach, y - reach, 2 * reach, 2 * reach]).then_some([x, y])
            })
            .collect();
        // Anywhere in a map's box is that map; a pin goes before the boxes around it.
        for (n, pin) in page.pins.iter().enumerate().filter(|&(n, _)| spots[self.lead(n)].is_some()) {
            if let Some([left, top, right, bottom]) = pin.area
                && let (Some((from, _)), Some((to, _))) = (page.on_chart([left, top]), page.on_chart([right, bottom]))
                && let Some(rect) = part([from[0], from[1], to[0], to[1]])
            {
                p.hit(rect, Hit::Pin(self.lead(n)), None);
            }
        }
        self.lines_between(p, stage);
        let mut order: Vec<usize> = (0..page.pins.len()).filter(|&n| spots[n].is_some()).collect();
        order.sort_by_key(|&n| [2, 0, 1][page.pins[n].kind as usize]);
        for &n in &order {
            let ([x, y], reach) = (spots[n].unwrap(), self.reach(page.pins[n].kind).max(8));
            p.hit([x - reach, y - reach, 2 * reach, 2 * reach], Hit::Pin(n), None);
        }
        // Under the card nothing is pointed at.
        let pointed = match hit_at(&p.parts, p.pointer) {
            Some(Hit::Pin(n)) if !self.card().is_some_and(|card| inside(card, p.pointer)) => Some(n),
            _ => None,
        };
        let chosen = page.pin_of(self.chosen).map(|pin| self.lead(pin)).filter(|_| self.card);
        // The pointed one and the chosen one over the others.
        order.sort_by_key(|&n| if Some(n) == chosen { 2 } else { i32::from(Some(n) == pointed) });
        for &n in &order {
            self.pin(p, page.pins[n].kind, spots[n].unwrap(), [Some(n) == chosen, Some(n) == pointed]);
        }
        for n in order {
            self.tag(p, n, stage, Some(n) == chosen);
        }
        let here = page.places.iter().position(|place| place.map == self.here).and_then(|place| page.pin_of(place)).map(|pin| self.lead(pin));
        if let Some(([x, y], pin)) = here.and_then(|pin| Some((spots[pin]?, pin))) {
            let reach = self.reach(page.pins[pin].kind);
            let at = [x + reach - 5, (y - reach - 17).max(stage[1] + 4)];
            p.piece([at[0] - 2, at[1] - 2, 26, 26], |glass| &glass.tech.icon_crosshair);
            p.image([at[0], at[1], 22, 22], "head".into());
        }
        if let Some(n) = pointed.filter(|&n| !self.more && chosen != Some(n)) {
            self.pin_card(p, n, spots[n].unwrap_or_default(), stage);
        }
    }

    /// The compass in the middle of the islands' sea, and under it the harbour their ships leave from.
    fn harbour(&self, p: &mut Parts<Hit>, stage: [i32; 4]) {
        let [x, y] = self.placed([0.5; 2]);
        let rose = [x - 62, y - 62, 124, 124];
        if within(stage, rose) {
            p.piece(rose, |glass| &glass.book.compass);
        }
        let Some((map, _)) = self.page().harbour.as_ref().filter(|_| self.routes) else { return };
        let name = self.names.get(map).map_or_else(|| map.clone(), |name| short(name));
        let rect = [x - (p.width(&name) + 24) / 2, y + 60, p.width(&name) + 24, 22];
        if within(stage, rect) {
            p.plate(rect, if p.hovered(rect) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[2] });
            p.centred(rect, &name, TEXT, false);
            p.hit(rect, Hit::Harbour, Some(format!("Ships to these islands leave from {name}")));
        }
    }

    /// The routes: the islands' ships, the lines that cross a world (`LINES`), or on one without any the ways from the
    /// chosen map to its neighbours; and over them the navigation's own.
    fn lines_between(&self, p: &mut Parts<Hit>, stage: [i32; 4]) {
        let page = self.page();
        let at = |pin: usize| -> Option<[f32; 2]> {
            let pin = self.lead(pin);
            let [x, y] = match self.spots.pins.get(pin).copied().flatten() {
                Some(spot) => self.seen_at(spot),
                None => self.placed(page.on_chart(page.pins[pin].at)?.0),
            };
            Some([x as f32, y as f32])
        };
        for &(line, [a, b]) in page.legs.iter().filter(|_| self.routes) {
            if let (Some(from), Some(to)) = (at(a), at(b)) {
                dashes(p, LINES[line].0, from, to, stage);
            }
        }
        // Dots along an arc: how far it bows, as a share of its length.
        let mut dots = |from: [f32; 2], to: [f32; 2], bow: f32, gap: f32, texture: fn(&glass::Assets) -> &Texture| {
            let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
            let top = [from[0] + dx / 2.0 - dy * bow, from[1] + dy / 2.0 + dx * bow];
            let steps = (dx.hypot(dy) * (1.0 + bow * bow) / gap) as i32;
            for step in 1..steps {
                let part = step as f32 / steps as f32;
                let [x, y] = [0, 1].map(|n| {
                    let (a, b) = (from[n] + (top[n] - from[n]) * part, top[n] + (to[n] - top[n]) * part);
                    (a + (b - a) * part) as i32
                });
                if within(stage, [x - 4, y - 4, 8, 8]) {
                    p.piece([x - 4, y - 4, 8, 8], texture);
                }
            }
        };
        if self.routes && page.isles() {
            let middle = self.placed([0.5; 2]).map(|side| side as f32);
            for &pin in page.harbour.iter().flat_map(|(_, pins)| pins) {
                if let Some(to) = at(pin) {
                    // From the rose's rim, each side bowing away from the middle's level.
                    let far = (to[0] - middle[0]).hypot(to[1] - middle[1]).max(1.0);
                    let from = std::array::from_fn(|n| middle[n] + (to[n] - middle[n]) / far * 58.0);
                    let bow = if (to[0] < middle[0]) == (to[1] < middle[1]) { 0.22 } else { -0.22 };
                    dots(from, to, bow, 8.0, |glass| &glass.atlas.ship);
                }
            }
        } else if self.routes && self.card && page.legs.is_empty() {
            let chosen = page.pin_of(self.chosen);
            for &[a, b] in page.ways.iter().filter(|way| chosen.is_some_and(|pin| way.contains(&pin))) {
                if let (Some(from), Some(to)) = (at(a), at(b)) {
                    dots(from, to, 0.0, 8.0, |glass| &glass.atlas.ship);
                }
            }
        }
        let steps: Vec<_> = self.route.iter().map(|map| page.pin_of(page.places.iter().position(|place| place.map == *map)?)).collect();
        for pair in steps.windows(2) {
            if let &[Some(from), Some(to)] = pair
                && let (Some(from), Some(to)) = (at(from), at(to))
            {
                dots(from, to, 0.0, 10.0, |glass| &glass.atlas.step);
            }
        }
    }

    fn pin(&self, p: &mut Parts<Hit>, kind: Kind, [x, y]: [i32; 2], [chosen, pointed]: [bool; 2]) {
        let small = self.crowded() && kind == Kind::Dungeon && !chosen;
        let grown = if kind == Kind::Field && !chosen && !pointed { self.grown() } else { 1.0 };
        let around = |side: i32| [x - side / 2, y - side / 2, side, side];
        if chosen {
            // A still ring, and one that spreads and fades.
            p.piece(around((ATLAS_RING * 0.76) as i32), |glass| &glass.atlas.rings[0]);
            let part = (self.since(self.started) % PULSE_MS) as f32 / PULSE_MS as f32;
            let ring: fn(&glass::Assets) -> &Texture = match (part * 6.0) as usize {
                0 => |glass| &glass.atlas.rings[0],
                1 => |glass| &glass.atlas.rings[1],
                2 => |glass| &glass.atlas.rings[2],
                3 => |glass| &glass.atlas.rings[3],
                4 => |glass| &glass.atlas.rings[4],
                _ => |glass| &glass.atlas.rings[5],
            };
            p.piece(around((ATLAS_RING * (0.76 + 0.5 * part)) as i32), ring);
        }
        if grown <= 0.0 {
            p.piece(around(ATLAS_BEAD as i32), |glass| &glass.atlas.bead);
            return;
        }
        let badge: fn(&glass::Assets) -> &Texture = match (kind, small) {
            (Kind::Town, _) => |glass| &glass.atlas.pins[0],
            (Kind::Field, _) => |glass| &glass.atlas.pins[1],
            (Kind::Dungeon, false) => |glass| &glass.atlas.pins[2],
            (Kind::Dungeon, true) => |glass| &glass.atlas.dots[2],
        };
        let side = match kind {
            _ if small => ATLAS_DOT,
            Kind::Town => ATLAS_PIN,
            Kind::Field => ATLAS_BEAD + (ATLAS_PIN - ATLAS_BEAD) * grown,
            Kind::Dungeon => ATLAS_PIN * 0.86,
        };
        p.piece(around(side as i32 + if pointed || chosen { 4 } else { 0 }), badge);
    }

    /// A pin's name on its dark ground, the chosen one's bold.
    fn tag(&self, p: &mut Parts<Hit>, n: usize, stage: [i32; 4], chosen: bool) {
        let pin = &self.page().pins[n];
        let (Some([x, y, w, h]), Some(spot)) = (self.spots.tags.get(n).copied().flatten(), self.spots.pins[n]) else { return };
        let [left, mut top] = self.seen_at([x, y]);
        let wide = if chosen { p.bold_width(&pin.name) + 12 } else { w };
        if chosen {
            // Off its ring.
            top += if y > spot[1] {
                5
            } else if y + h < spot[1] {
                -5
            } else {
                0
            };
        }
        let rect = [left - (wide - w) / 2, top, wide, h];
        // Not half under the card.
        if !within(stage, rect) || self.card().is_some_and(|card| meet(card, rect)) {
            return;
        }
        p.plate(rect, |glass| &glass.atlas.tag);
        if chosen {
            p.bold(rect[0] + 6, top + 2, &pin.name, WHITE);
        } else {
            p.text(rect[0] + 6, top + 2, &pin.name, [0xF4EEDC, 0xBCE8CC, 0xF2B4AC][pin.kind as usize]);
        }
    }

    /// The pointed pin's name, code and levels in a box by it.
    fn pin_card(&self, p: &mut Parts<Hit>, n: usize, [x, y]: [i32; 2], [x0, y0, w, h]: [i32; 4]) {
        let (places, pins) = (&self.page().places, &self.page().pins);
        let pin = &pins[n];
        let first = &places[pin.places[0]];
        let mut under = vec![pin.kind.name().to_owned()];
        if pin.places.len() > 1 {
            under.push(format!("{} maps", pin.places.len()));
        }
        under.extend((0..pins.len()).filter(|&part| part != n && self.lead(part) == n).map(|part| pins[part].name.clone()));
        if !first.level.is_empty() {
            under.push(format!("Lv {}", first.level));
        }
        let under = under.join(" · ");
        let code = format!("[{}]", first.map);
        let wide = (p.bold_width(&pin.name) + 8 + p.width(&code)).max(p.width(&under)) + 20;
        let left = (x - wide / 2).clamp(x0 + 4, (x0 + w - wide - 4).max(x0 + 4));
        let top = if y + 24 + 42 < y0 + h { y + 24 } else { y - 24 - 42 };
        p.above();
        p.plate([left, top, wide, 42], |glass| &glass.book.frost[2]);
        let name = p.bold(left + 10, top + 7, &pin.name, WHITE);
        p.text(left + 18 + name, top + 7, &code, ACCENT);
        p.text(left + 10, top + 23, &under, HINT);
    }

    /// The chosen map's card: its name and code, what its region has, a warp, its minimap, and the list of maps.
    fn map_card(&self, p: &mut Parts<Hit>, card: [i32; 4]) {
        let [x, y, w, _] = card;
        let (page, place) = (self.page(), self.place());
        p.above();
        p.plate(card, |glass| &glass.book.panel);
        p.hit(card, Hit::Inside, None);
        let copied = self.copied.is_some_and(|at| self.since(at) < COPIED_MS);
        let code = if copied { "Copied!".to_owned() } else { format!("[{}]", place.map) };
        let wide = p.width(&code) + 28;
        let chip = [x + w - 10 - wide, y + 10, wide, 20];
        p.plate(chip, if p.hovered(chip) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
        p.text(chip[0] + 7, chip[1] + 4, &code, if copied { WHITE } else { ACCENT });
        // Two sheets.
        let sheet = [chip[0] + wide - 16, chip[1] + 6];
        p.outline(sheet[0] + 2, sheet[1] - 1, 7, 8, HINT);
        p.framed([sheet[0], sheet[1] + 1, 7, 8], WINDOW_BG, ACCENT);
        let badge: fn(&glass::Assets) -> &Texture = match place.kind {
            Kind::Town => |glass| &glass.atlas.pins[0],
            Kind::Field => |glass| &glass.atlas.pins[1],
            Kind::Dungeon => |glass| &glass.atlas.pins[2],
        };
        p.piece([x + 6, y + 13, 36, 36], badge);
        p.hit(chip, Hit::Copy, Some(format!("Copy {}", place.map)));
        let name = format!("name:{}", place.map);
        if let Some(Some(image)) = self.images.get(&name) {
            let [wide, high] = image.size.map(|side| side as i32);
            p.image([x + 46, y + 10 + (crate::vigrid_db::title_height(NAME_SIZES[0]) - high) / 2, wide, high], name);
        }
        let mut under = match place.kind {
            Kind::Town if page.large() => town_words(page, self.chosen),
            Kind::Town => region_words(page, self.chosen),
            kind => kind.name().to_owned(),
        };
        if !place.level.is_empty() {
            under += &format!(" · Lv {}", place.level);
        }
        let under = p.fit(&under, w - 58);
        p.text(x + 46, y + 37, &under, HINT);

        let warp = [x + 10, y + 58, 104, 28];
        p.glow([warp[0] - 5, warp[1] - 5, warp[2] + 10, warp[3] + 10]);
        p.glass_button(warp, true, false, p.hovered(warp), true);
        let label = p.bold_width("Warp");
        p.db_icon([warp[0] + (warp[2] - label) / 2 - 12, warp[1] + 6, 16, 16], DbIcon::Wing);
        p.bold(warp[0] + (warp[2] - label) / 2 + 9, warp[1] + 8, "Warp", WHITE);
        p.hit(warp, Hit::Warp, Some(format!("Warp to {}", place.name)));
        let open = [x + 122, y + 58, w - 132, 28];
        p.glass_button(open, false, false, p.hovered(open), true);
        let label = p.width("Open Map");
        p.db_icon([open[0] + (open[2] - label) / 2 - 12, open[1] + 7, 14, 14], DbIcon::Compass);
        p.text(open[0] + (open[2] - label) / 2 + 8, open[1] + 8, "Open Map", TEXT);
        p.hit(open, Hit::Minimap, None);

        let count = lines(page, self.chosen).iter().filter(|line| matches!(line, Line::Map(_))).count();
        let bar = [x + 10, y + 92, w - 20, 22];
        p.bold(x + 14, y + 97, "Maps & Nodes", if p.hovered(bar) { WHITE } else { SECTION_TITLE });
        let count = count.to_string();
        p.text(x + w - 34 - p.width(&count), y + 97, &count, HINT);
        p.piece([x + w - 28, y + 98, 10, 10], if self.listed { |glass| &glass.atlas.up } else { |glass| &glass.atlas.down });
        p.hit(bar, Hit::List, Some(format!("{} the maps here", if self.listed { "Hide" } else { "Show" })));
        if self.listed {
            self.maps(p, [x + 10, y + CARD[1], w - 20, self.rows() as i32 * ROW]);
        }
    }

    fn maps(&self, p: &mut Parts<Hit>, [x, y, w, h]: [i32; 4]) {
        let page = self.page();
        let lines = lines(page, self.chosen);
        let rows = self.rows();
        let barred = lines.len() > rows;
        let w = if barred { w - 10 } else { w };
        for (n, line) in lines.iter().skip(self.scroll).take(rows).enumerate() {
            let top = y + n as i32 * ROW;
            let place = match line {
                Line::Head(words) => {
                    let words = p.fit(words, w - 8);
                    p.text(x + 4, top + 7, &words, HINT);
                    continue;
                }
                Line::Map(place) => *place,
            };
            let (of, rect) = (&page.places[place], [x, top + 1, w, ROW - 2]);
            if place == self.chosen {
                p.plate(rect, |glass| &glass.book.frost[2]);
            } else if p.hovered(rect) {
                p.plate(rect, |glass| &glass.book.frost[1]);
            } else {
                p.plate(rect, |glass| &glass.book.well);
            }
            let dot: fn(&glass::Assets) -> &Texture = match of.kind {
                Kind::Town => |glass| &glass.atlas.dots[0],
                Kind::Field => |glass| &glass.atlas.dots[1],
                Kind::Dungeon => |glass| &glass.atlas.dots[2],
            };
            p.piece([x + 4, top + 3, 18, 18], dot);
            let level = if of.level.is_empty() { String::new() } else { format!("Lv {}", of.level) };
            let right = x + w - 8 - p.width(&level);
            p.text(right, top + 6, &level, SECTION_TITLE);
            let name = p.fit(&of.name, right - x - 32);
            p.text(x + 26, top + 6, &name, if place == self.chosen { WHITE } else { TEXT });
            p.hit(rect, Hit::Row(place), Some(format!("{} [{}]", of.name, of.map)));
        }
        if barred {
            p.scroll_bar(x + w + 2, y, 8, h, self.scroll, rows, lines.len());
        }
    }

    fn footer(&self, p: &mut Parts<Hit>, layout: Layout) {
        let [w, h] = layout.size;
        let y = h - FOOTER + 9;
        let mut x = PAD;
        for kind in Kind::ALL {
            let on = self.shown[kind as usize];
            let rect = [x, y, p.width(kind.many()) + 40, 26];
            let plate: fn(&glass::Assets) -> &glass::NineSlice = match (on, p.hovered(rect)) {
                (_, true) => |glass| &glass.book.frost[1],
                (true, _) => |glass| &glass.book.frost[2],
                _ => |glass| &glass.book.well,
            };
            p.plate(rect, plate);
            let dot: fn(&glass::Assets) -> &Texture = match kind {
                Kind::Town => |glass| &glass.atlas.dots[0],
                Kind::Field => |glass| &glass.atlas.dots[1],
                Kind::Dungeon => |glass| &glass.atlas.dots[2],
            };
            if on {
                p.piece([x + 6, y + 3, 20, 20], dot);
            } else {
                p.ghost([x + 9, y + 6, 14, 14], DbIcon::Pin);
            }
            p.text(x + 30, y + 7, kind.many(), if on { TEXT } else { HINT });
            let tip = format!("{} the {}", if on { "Hide" } else { "Show" }, kind.many().to_lowercase());
            p.hit(rect, Hit::Filter(kind as usize), Some(tip));
            x += rect[2] + 6;
        }
        let rect = [x, y, p.width("Routes") + 40, 26];
        let plate: fn(&glass::Assets) -> &glass::NineSlice = match (self.routes, p.hovered(rect)) {
            (_, true) => |glass| &glass.book.frost[1],
            (true, _) => |glass| &glass.book.frost[2],
            _ => |glass| &glass.book.well,
        };
        p.plate(rect, plate);
        for n in 0..3 {
            p.piece([x + 7 + 6 * n, y + 13 - 2 * n, 7, 7], |glass| &glass.atlas.ship);
        }
        p.text(x + 30, y + 7, "Routes", if self.routes { TEXT } else { HINT });
        let tip = match self.page() {
            page if page.isles() => "The ships to the islands",
            page if !page.legs.is_empty() => "The airships (gold) and the ships (blue)",
            _ => "The ways from the chosen map",
        };
        p.hit(rect, Hit::Filter(Kind::ALL.len()), Some(tip.into()));
        x += rect[2] + 6;

        let close = [w - PAD - 96, y, 96, 26];
        p.glass_button(close, false, false, p.hovered(close), true);
        p.centred(close, "CLOSE", TEXT, true);
        p.hit(close, Hit::Close, None);
        let whole = [close[0] - 12 - 58, y, 58, 26];
        p.glass_button(whole, false, false, p.hovered(whole), self.zoom > 0);
        p.centred(whole, "Reset", if self.zoom > 0 { TEXT } else { HINT }, false);
        p.hit(whole, Hit::Whole, Some("The whole chart".into()));
        for (n, (sign, can)) in [("-", self.zoom > 0), ("+", self.zoom + 1 < ZOOMS.len())].into_iter().enumerate() {
            let rect = [whole[0] - 34 * (n as i32 + 1), y, 28, 26];
            p.glass_button(rect, false, false, p.hovered(rect), can);
            let ([cx, cy], rgb) = ([rect[0] + 14, y + 13], if can { TEXT } else { HINT });
            p.fill(cx - 5, cy - 1, 10, 2, rgb);
            if sign == "+" {
                p.fill(cx - 1, cy - 5, 2, 10, rgb);
            }
            p.hit(rect, Hit::Closer(sign == "+"), Some(if sign == "+" { "Closer" } else { "Farther" }.into()));
        }
        let end = whole[0] - 74;
        let words = "Click any island or pin to inspect & warp.";
        let wide = p.width(words) + 24;
        if x + wide + 12 < end {
            let at = x + (end - x - wide) / 2;
            p.piece([at, y + 4, 18, 18], |glass| &glass.atlas.poring);
            p.text(at + 24, y + 7, words, HINT);
        }
    }

    fn more_list(&self, p: &mut Parts<Hit>) {
        let layout = layout(screen());
        let (tabs, rest) = self.tabs(p.font, layout);
        let Some(&([x, _, w, _], None)) = tabs.last() else { return };
        let (w, h) = (w.max(120), rest.len() as i32 * 26 + 12);
        let y = HEADER - 2;
        p.above();
        p.plate([x, y, w, h], |glass| &glass.book.panel);
        p.hit([x, y, w, h], Hit::Inside, None);
        for (n, &world) in rest.iter().enumerate() {
            let rect = [x + 6, y + 6 + n as i32 * 26, w - 12, 25];
            if world == self.world {
                p.plate(rect, |glass| &glass.book.pills[1]);
            } else if p.hovered(rect) {
                p.plate(rect, |glass| &glass.book.pills[0]);
            }
            p.centred(rect, &self.pages[world].name, if world == self.world { WHITE } else { TEXT }, false);
            p.hit(rect, Hit::Tab(world), None);
        }
    }

    fn found_list(&self, p: &mut Parts<Hit>, [sx, sy, sw, sh]: [i32; 4]) {
        let found = self.found();
        let (w, y) = (sw.max(270), sy + sh + 6);
        let x = sx + sw - w;
        let h = found.len().clamp(1, FOUND) as i32 * FOUND_ROW + 12 + if found.len() > FOUND { 18 } else { 0 };
        p.above();
        p.plate([x, y, w, h], |glass| &glass.book.panel);
        p.hit([x, y, w, h], Hit::Inside, None);
        if found.is_empty() {
            p.centred([x, y, w, h], "No map by that name", HINT, false);
        }
        for (n, &(world, place)) in found.iter().take(FOUND).enumerate() {
            let rect = [x + 6, y + 6 + n as i32 * FOUND_ROW, w - 12, FOUND_ROW - 2];
            let place = &self.pages[world].places[place];
            // Enter takes the first.
            if p.hovered(rect) || n == 0 {
                p.plate(rect, if p.hovered(rect) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
            }
            let dot: fn(&glass::Assets) -> &Texture = match place.kind {
                Kind::Town => |glass| &glass.atlas.dots[0],
                Kind::Field => |glass| &glass.atlas.dots[1],
                Kind::Dungeon => |glass| &glass.atlas.dots[2],
            };
            p.piece([rect[0] + 5, rect[1] + 6, 20, 20], dot);
            let name = p.fit(&place.name, rect[2] - 40);
            p.text(rect[0] + 32, rect[1] + 3, &name, TEXT);
            let under = format!("{} · [{}]", self.pages[world].name, place.map);
            p.text(rect[0] + 32, rect[1] + 17, &under, HINT);
            p.hit(rect, Hit::Found(n), None);
        }
        if found.len() > FOUND {
            p.centred([x, y + h - 22, w, 18], &format!("{} more", found.len() - FOUND), HINT, false);
        }
    }

    pub fn hit(&self, cursor: [f32; 2], font: &Font) -> Option<Hit> {
        if !self.covers(cursor) {
            return None;
        }
        let local = self.local(cursor);
        let [minimize, close] = glass::book_buttons(layout(screen()).size[0] as f32);
        let on = |[x, y, w, h]: [f32; 4]| crate::contains([x, y], [w, h], local);
        if on(close) {
            return Some(Hit::Close);
        }
        if on(minimize) {
            return Some(Hit::Minimize);
        }
        let rest = if local[1] < BOOK_HEADER_H { Hit::Title } else { Hit::Inside };
        Some(hit_at(&self.parts(font, local).parts, local).unwrap_or(rest))
    }

    /// The hover text under the pointer. The pins have a card of their own.
    pub fn tip_at(&self, cursor: [f32; 2], font: &Font) -> Option<String> {
        let local = self.local(cursor);
        let parts = self.parts(font, local).parts;
        // What a list covers says nothing.
        if matches!(hit_at(&parts, local), Some(Hit::Inside | Hit::Found(_))) { None } else { tip_at(parts, local) }
    }

    pub fn click(&mut self, cursor: [f32; 2], font: &Font) -> Option<Act> {
        let hit = self.hit(cursor, font)?;
        let was_open = std::mem::take(&mut self.more);
        self.typing = matches!(hit, Hit::Search | Hit::Clear);
        match hit {
            Hit::Close => return Some(Act::Close),
            Hit::Minimize => self.frame.minimized = !self.frame.minimized,
            Hit::Tab(world) => self.turn_to(world),
            Hit::More => self.more = !was_open,
            Hit::Search => self.started = crate::control::now(),
            Hit::Clear => self.query.clear(),
            Hit::Found(n) => self.take_found(n),
            Hit::Filter(kind) if kind == Kind::ALL.len() => self.routes = !self.routes,
            Hit::Filter(kind) => self.shown[kind] = !self.shown[kind],
            Hit::Closer(closer) => {
                // Around the chosen pin while it's in sight, else the middle.
                let [x, y, w, h] = layout(screen()).stage;
                let page = self.page();
                let pin = page.pin_of(self.chosen).filter(|_| self.card).and_then(|pin| page.on_chart(page.pins[pin].at));
                let pin = pin.map(|(at, _)| self.placed(at)).filter(|&[px, py]| inside([x, y, w, h], [px as f32, py as f32]));
                self.zoom_at(pin.unwrap_or([x + w / 2, y + h / 2]).map(|side| side as f32), closer);
            }
            Hit::Whole => {
                self.zoom_to(0);
                self.middle = [0.5; 2];
            }
            Hit::List => {
                self.listed = !self.listed;
                self.show_line();
            }
            Hit::Sea => self.card = false,
            Hit::Harbour => {
                let there = self.page().harbour.as_ref().and_then(|(map, _)| self.find(map));
                if let Some((world, place)) = there {
                    self.choose(world, place);
                }
            }
            // The island's town, or its card away again.
            Hit::Isle(piece) => match self.isle_town(piece) {
                Some(place) if !self.card || self.chosen != place => self.choose(self.world, place),
                _ => self.card = false,
            },
            Hit::Pin(pin) => {
                if let Some(&place) = self.page().pins.get(pin).and_then(|pin| pin.places.first()) {
                    self.choose(self.world, place);
                }
            }
            // The list stays where it is.
            Hit::Row(place) => (self.chosen, self.started) = (place, crate::control::now()),
            Hit::Copy => {
                self.copied = Some(crate::control::now());
                return Some(Act::Copy(self.place().map.clone()));
            }
            Hit::Warp => return Some(Act::Warp(self.place().map.clone())),
            Hit::Minimap => return Some(Act::Minimap(self.place().map.clone())),
            Hit::Title | Hit::Inside => {}
        }
        None
    }

    fn take_found(&mut self, n: usize) {
        if let Some(&(world, place)) = self.found().get(n) {
            self.choose(world, place);
            (self.typing, self.query) = (false, String::new());
        }
    }

    pub fn type_text(&mut self, text: &str) {
        let room = 40usize.saturating_sub(self.query.chars().count());
        self.query.extend(text.chars().filter(|letter| !letter.is_control()).take(room));
    }

    pub fn backspace(&mut self) {
        self.query.pop();
    }

    /// Enter goes to the first map found.
    pub fn enter(&mut self) {
        self.take_found(0);
        self.typing = false;
    }

    /// Esc empties the box and leaves it.
    pub fn escape(&mut self) {
        (self.typing, self.query) = (false, String::new());
    }

    /// A press on the chart takes hold of it.
    pub fn press_chart(&mut self, cursor: [f32; 2], font: &Font) {
        if self.zoom > 0 && matches!(self.hit(cursor, font), Some(Hit::Sea | Hit::Isle(_) | Hit::Pin(_))) {
            self.pan = Some((cursor, held_in(self.middle, ZOOMS[self.zoom])));
        }
    }

    pub fn drag_chart(&mut self, cursor: [f32; 2]) {
        if let Some((from, middle)) = self.pan {
            let size = self.chart_size();
            self.middle = held_in(std::array::from_fn(|n| middle[n] - (cursor[n] - from[n]) / size[n]), ZOOMS[self.zoom]);
        }
    }

    /// Lets the chart go: whether it was moved, so the release is no click.
    pub fn drop_chart(&mut self) -> bool {
        self.pan.take().is_some_and(|(_, middle)| {
            let now = held_in(self.middle, ZOOMS[self.zoom]);
            (now[0] - middle[0]).hypot(now[1] - middle[1]) > 0.004
        })
    }

    pub fn press_bar(&mut self, cursor: [f32; 2], font: &Font) -> bool {
        let local = self.local(cursor);
        self.held_bar = HeldBar::press(&self.parts(font, local).parts, local);
        self.drag_bar(cursor, font);
        self.held_bar.is_some()
    }

    pub fn drag_bar(&mut self, cursor: [f32; 2], font: &Font) {
        let Some(held) = self.held_bar else { return };
        let rows = held.rows(&self.parts(font, held.at).parts, cursor[1] - self.frame.position[1]);
        self.scroll_by(rows);
    }

    pub fn drop_bar(&mut self) -> bool {
        self.held_bar.take().is_some()
    }

    pub fn draw<'a>(&'a self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, pointer: [f32; 2]) {
        layer.faded = self.frame.faded();
        let (at, size) = (self.frame.position, [layout(screen()).size[0] as f32, self.height()]);
        glass.book.draw_window(layer, glass, at, size, self.frame.minimized, pointer, false);
        if !self.frame.minimized {
            let [x, y, w, h] = layout(screen()).stage.map(|side| side as f32);
            let corner = [at[0] + x, at[1] + y];
            glass.book.well.draw(layer, corner, [w, h]);
            layer.clipped(Some([corner[0], corner[1], w, h]));
            if let Some(Some(chart)) = self.images.get(&format!("chart:{}", self.world)) {
                let [left, top] = self.corner();
                layer.sprites.push((chart, [at[0] + left, at[1] + top], self.chart_size()));
            }
            layer.clipped(None);
            glass.atlas.rims[0].draw(layer, corner, [w, h]);
        }
        let parts = self.parts(font, self.local(pointer)).parts;
        paint_glass(layer, parts, at, &self.colors, glass, &self.images, &HashMap::new(), |layer| {
            layer.window();
        });
    }

    /// What there is to press, for the test driver.
    pub fn targets(&self, font: &Font) -> Vec<(String, [f32; 4])> {
        let [x0, y0] = self.frame.position;
        let there = |[x, y, w, h]: [i32; 4]| [x0 + x as f32, y0 + y as f32, w as f32, h as f32];
        let parts = self.parts(font, [-1.0; 2]).parts;
        let page = self.page();
        let name = |hit: Hit| {
            Some(match hit {
                Hit::Tab(world) => format!("atlas_tab_{world}"),
                Hit::More => "atlas_more".into(),
                Hit::Search => "atlas_search".into(),
                Hit::Clear => "atlas_clear".into(),
                Hit::Found(n) => format!("atlas_found_{n}"),
                Hit::Filter(kind) => format!("atlas_filter_{}", Kind::ALL.get(kind).map_or("routes".into(), |kind| kind.many().to_lowercase())),
                Hit::Isle(n) => format!("atlas_isle_{n}"),
                Hit::Harbour => "atlas_harbour".into(),
                Hit::Closer(closer) => if closer { "atlas_closer" } else { "atlas_farther" }.into(),
                Hit::Whole => "atlas_whole".into(),
                Hit::List => "atlas_list".into(),
                Hit::Sea => "atlas_sea".into(),
                Hit::Pin(n) => format!("atlas_pin_{}", page.places[page.pins[n].places[0]].map),
                Hit::Row(place) => format!("atlas_row_{}", page.places[place].map),
                Hit::Copy => "atlas_copy".into(),
                Hit::Warp => "atlas_warp".into(),
                Hit::Minimap => "atlas_minimap".into(),
                Hit::Close => "atlas_close".into(),
                Hit::Title | Hit::Minimize | Hit::Inside => return None,
            })
        };
        let mut found: Vec<(String, [f32; 4])> = Vec::new();
        for Part { rect, hit, .. } in &parts {
            if let Some(name) = hit.and_then(name) {
                // A map's box is listed before its pin, which is the one to press.
                found.retain(|(other, _)| *other != name);
                found.push((name, there(*rect)));
            }
        }
        found.extend(thumbs(&parts).into_iter().map(|rect| ("atlas_bar".to_owned(), there(rect))));
        let [minimize, _] = glass::book_buttons(layout(screen()).size[0] as f32);
        found.push(("atlas_minimize".into(), [x0 + minimize[0], y0 + minimize[1], minimize[2], minimize[3]]));
        found
    }

    /// What the test driver's `state` says about it.
    pub fn state(&self) -> serde_json::Value {
        let place = self.place();
        let route: Vec<_> = self.route.iter().filter(|map| self.page().places.iter().any(|place| place.map == **map)).collect();
        // The names that show, and where on the chart.
        let tags = self.spots.tags.iter().zip(&self.page().pins).filter_map(|(tag, pin)| Some((pin.kind.name(), &pin.name, (*tag)?))).collect::<Vec<_>>();
        serde_json::json!({
            "world": self.page().name, "map": place.map, "name": place.name, "kind": place.kind.name(), "level": place.level,
            "minimized": self.frame.minimized, "query": self.query, "typing": self.typing, "shown": self.shown, "routes": self.routes, "route": route,
            "card": self.card, "tags": tags, "listed": self.listed, "zoom": ZOOMS[self.zoom], "middle": held_in(self.middle, ZOOMS[self.zoom]),
            "harbour": self.page().harbour.as_ref().map(|(map, _)| map),
            "found": self.found().iter().map(|&(world, place)| &self.pages[world].places[place].map).collect::<Vec<_>>(),
            "maps": lines(self.page(), self.chosen).iter().filter_map(|line| if let Line::Map(place) = line { Some(&self.page().places[*place].map) } else { None }).collect::<Vec<_>>(),
        })
    }
}

/// Whether a box is wholly on the stage.
fn within([x, y, w, h]: [i32; 4], [left, top, wide, high]: [i32; 4]) -> bool {
    left >= x && top >= y && left + wide <= x + w && top + high <= y + h
}

/// What a town's region has: "Town · Field · Dungeon (3F)".
fn region_words(page: &Page, chosen: usize) -> String {
    let maps = lines(page, chosen).into_iter().filter_map(|line| if let Line::Map(place) = line { Some(page.places[place].kind) } else { None });
    let maps: Vec<Kind> = maps.collect();
    let words = Kind::ALL.iter().filter_map(|&kind| match (kind, maps.iter().filter(|&&other| other == kind).count()) {
        (_, 0) => None,
        (Kind::Dungeon, count) => Some(format!("Dungeon ({count}F)")),
        (_, 1) => Some(kind.name().to_owned()),
        (_, count) => Some(format!("{count} {}", kind.many())),
    });
    words.collect::<Vec<_>>().join(" · ")
}

/// What a town has by it, for the card: "Capital · Market Street · Labyrinth", its parts and the dungeons nearest to it.
fn town_words(page: &Page, chosen: usize) -> String {
    let Some(pin) = page.pin_of(chosen) else { return String::new() };
    if let Some(hub) = page.pins[pin].hub {
        return format!("Part of {}", page.pins[hub].name);
    }
    let nearest = |[x, y]: [f32; 2]| {
        let far = |n: usize| (page.pins[n].at[0] - x).hypot(page.pins[n].at[1] - y);
        let towns = (0..page.pins.len()).filter(|&n| page.pins[n].kind == Kind::Town && page.pins[n].hub.is_none());
        towns.min_by(|&a, &b| far(a).total_cmp(&far(b)))
    };
    let mut words = vec![if page.places[chosen].name.contains("Capital") { "Capital" } else { Kind::Town.name() }];
    for other in &page.pins {
        let by = other.hub == Some(pin) || other.kind == Kind::Dungeon && nearest(other.at) == Some(pin);
        if by && !words.contains(&other.name.as_str()) {
            words.push(&other.name);
        }
    }
    words.join(" · ")
}

/// The dashes and arrows of `LINES` at every turn, by name.
fn way_marks(gpu: &Gpu) -> impl Iterator<Item = (String, Option<Texture>)> {
    LINES.iter().enumerate().flat_map(move |(line, (name, _))| {
        let marks = [("dash", false, WAY_TURNS / 2), ("head", true, WAY_TURNS)];
        marks.into_iter().flat_map(move |(mark, head, turns)| {
            (0..turns).map(move |turn| (format!("{mark}:{name}:{turn}"), Some(gpu.texture_hd(&glass::way_mark(turn, head, line == 1), 2.0))))
        })
    })
}

/// A line's leg between two pins: dashes along an arc that bows up or to the right, an arrow at each end.
fn dashes(p: &mut Parts<Hit>, line: &str, from: [f32; 2], to: [f32; 2], stage: [i32; 4]) {
    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    let far = dx.hypot(dy);
    if far < 48.0 {
        return;
    }
    let bow = if dx * 1.0 + dy * 0.4 > 0.0 { 0.22 } else { -0.22 };
    let top = [from[0] + dx / 2.0 + dy * bow, from[1] + dy / 2.0 - dx * bow];
    let at = |part: f32| -> [f32; 2] {
        std::array::from_fn(|n| {
            let (a, b) = (from[n] + (top[n] - from[n]) * part, top[n] + (to[n] - top[n]) * part);
            a + (b - a) * part
        })
    };
    // Clear of the pins at its ends.
    let edge = (21.0 / far).min(0.4);
    let steps = ((1.0 - 2.0 * edge) * far * 1.03 / 11.0) as i32;
    for step in 0..=steps {
        let part = edge + (1.0 - 2.0 * edge) * step as f32 / steps.max(1) as f32;
        let ([ax, ay], [bx, by]) = (at(part - 0.01), at(part + 0.01));
        let way = if step == 0 { [ax - bx, ay - by] } else { [bx - ax, by - ay] };
        let head = step == 0 || step == steps;
        let turns = if head { WAY_TURNS } else { WAY_TURNS / 2 };
        let turn = (way[1].atan2(way[0]) / std::f32::consts::TAU * WAY_TURNS as f32).round() as i32;
        let ([x, y], half) = (at(part).map(|side| side.round() as i32), glass::WAY_MARK as i32 / 2);
        let rect = [x - half, y - half, 2 * half, 2 * half];
        if within(stage, rect) {
            p.image(rect, format!("{}:{line}:{}", if head { "head" } else { "dash" }, turn.rem_euclid(turns as i32)));
        }
    }
}

/// The layer the window is drawn on.
pub fn layer<'a>() -> Layer<'a> {
    Layer::of(Top::Esc(crate::escape::WindowId::WorldMap))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustnarok_client::lua::{WorldArea, WorldGate};

    fn area(region: u32, map: &str, rect: [f32; 4], level: &str) -> WorldArea {
        WorldArea { map: map.into(), rect, region, name: map.to_uppercase(), level: level.into() }
    }

    fn world(name: &str, fields: Vec<WorldArea>, gates: Vec<WorldGate>) -> World {
        World { name: name.into(), image: String::new(), fields, gates }
    }

    fn islands() -> Page {
        let fields = vec![
            area(1, "isle_dun01", [300.0, 0.0, 380.0, 30.0], "90"),
            area(1, "isle_dun02", [300.0, 0.0, 380.0, 30.0], "95"),
            area(100, "isle_fild01", [60.0, 60.0, 100.0, 100.0], "72"),
            area(100, "isle", [20.0, 20.0, 60.0, 60.0], ""),
            area(101, "rock", [300.0, 300.0, 340.0, 340.0], ""),
        ];
        let gates = vec![WorldGate { region: 1, rect: [80.0, 90.0, 100.0, 110.0], name: "Isle Shrine".into() }];
        page(&world("Isles", fields, gates), &HashMap::new(), &HashMap::new())
    }

    #[test]
    fn a_dungeon_is_one_pin_at_its_way_in_and_is_listed_with_that_region() {
        let page = islands();
        let pin = &page.pins[0];
        assert_eq!((pin.kind, pin.name.as_str(), pin.at, pin.places.len()), (Kind::Dungeon, "Isle Shrine", [90.0, 100.0], 2));
        assert_eq!(page.pins.len(), 4);
        let town = page.places.iter().position(|place| place.map == "isle").unwrap();
        let listed = [
            Line::Head("TOWN".into()),
            Line::Map(town),
            Line::Head("FIELD".into()),
            Line::Map(2),
            Line::Head("DUNGEON · Isle Shrine".into()),
            Line::Map(0),
            Line::Map(1),
        ];
        assert_eq!(lines(&page, town), listed);
        // The same list from one of its floors; the other region has its own.
        assert_eq!(lines(&page, 0), listed);
        assert_eq!(lines(&page, 4), [Line::Head("TOWN".into()), Line::Map(4)]);
        assert_eq!(page.first(0..5), Some(town));
    }

    #[test]
    fn a_floor_with_a_box_at_the_way_in_is_the_dungeons() {
        let fields = vec![area(1, "gon_dun01", [0.0; 4], "80"), area(1, "gon_dun03", [0.0; 4], "80"), area(100, "gon_dun02", [40.0, 40.0, 60.0, 60.0], "80")];
        let gates = vec![WorldGate { region: 1, rect: [60.0, 60.0, 80.0, 80.0], name: "Shrine".into() }];
        let page = page(&world("A", fields, gates), &HashMap::new(), &HashMap::new());
        assert_eq!(page.pins.len(), 1);
        assert_eq!(page.pins[0].places.iter().map(|&place| page.places[place].map.as_str()).collect::<Vec<_>>(), ["gon_dun01", "gon_dun02", "gon_dun03"]);
        // Its box's lines are still taken out of the picture.
        assert_eq!(page.boxes.len(), 1);
    }

    #[test]
    fn a_dungeon_with_two_ways_in_has_one_pin() {
        let fields = vec![area(1, "gon_dun01", [0.0; 4], "80"), area(2, "gon_dun03", [0.0; 4], "80"), area(100, "gon_dun02", [200.0, 40.0, 220.0, 60.0], "80")];
        let gates = |second: &str| {
            let gate = |region, left: f32, name: &str| WorldGate { region, rect: [left, 40.0, left + 20.0, 60.0], name: name.into() };
            vec![gate(1, 60.0, "Shrine"), gate(2, 200.0, second)]
        };
        let one = page(&world("A", fields.clone(), gates("Shrine")), &HashMap::new(), &HashMap::new());
        assert_eq!(one.pins.iter().map(|pin| (pin.at, pin.places.len())).collect::<Vec<_>>(), [([210.0, 50.0], 3)]);
        // Of another name it's another dungeon.
        assert_eq!(page(&world("A", fields, gates("Cave")), &HashMap::new(), &HashMap::new()).pins.len(), 2);
    }

    #[test]
    fn pins_on_one_another_move_apart_and_have_short_names() {
        let mut spots = [([100.0, 100.0], 15.0), ([104.0, 100.0], 15.0), ([200.0, 100.0], 15.0)];
        spread(&mut spots);
        assert!(spots[1].0[0] - spots[0].0[0] >= 27.0 && spots[0].0[0] > 90.0);
        assert_eq!(spots[2].0, [200.0, 100.0]);
        assert_eq!(short("Amatsu, the Land of Destiny"), "Amatsu");
        assert_eq!(short("Wootan Tribe's Village, Umbala"), "Umbala");
        assert_eq!(short("Louyang"), "Louyang");
    }

    #[test]
    fn maps_are_towns_fields_and_dungeons() {
        assert_eq!(kind_of("prontera", false, "", false), Kind::Town);
        assert_eq!(kind_of("prt_fild08", false, "", false), Kind::Field);
        assert_eq!(kind_of("mjolnir_02", false, "30", true), Kind::Field);
        assert_eq!(kind_of("gon_dun02", false, "80", true), Kind::Dungeon);
        assert_eq!(kind_of("tha_t01", true, "80~90", true), Kind::Dungeon);
        assert_eq!(kind_of("brasilis", false, "", true), Kind::Town);
        assert_eq!(kind_of("mora", true, "", false), Kind::Town);
        assert_eq!(kind_of("niflheim", true, "80~90", true), Kind::Town);
        assert_eq!(kind_of("abbey01", true, "", true), Kind::Dungeon);
        let monster = |level, boss| NaviMonster {
            map: "a".into(),
            id: 1,
            name: String::new(),
            spawns: 1,
            sprite: String::new(),
            level,
            element: 0,
            size: 0,
            race: 0,
            boss,
        };
        assert_eq!(levels(&[monster(12, false), monster(30, false), monster(99, true)])["a"], [12, 30]);
        assert_eq!(levels(&[monster(99, true)])["a"], [99, 99]);
    }

    #[test]
    fn the_smallest_worlds_go_behind_the_last_tab() {
        assert_eq!(tab_order(&[9, 2, 3], 5), (vec![0, 1, 2], vec![]));
        assert_eq!(tab_order(&[275, 10, 6, 26, 2, 19, 18], 5), (vec![0, 3, 5, 6], vec![1, 2, 4]));
        assert_eq!(tab_order(&[5, 6, 7], 1), (vec![], vec![0, 1, 2]));
    }

    #[test]
    fn pins_go_where_their_island_is_on_the_chart() {
        let mut page = islands();
        page.pieces = Some(vec![([10.0, 10.0, 200.0, 200.0], [0.0, 0.0, 0.4, 0.5]), ([210.0, 210.0, 400.0, 400.0], [0.6, 0.5, 1.0, 1.0])]);
        assert!(page.isles());
        assert_eq!(page.on_chart([105.0, 105.0]), Some(([0.2, 0.25], 0)));
        assert_eq!(page.on_chart([400.0, 210.0]), Some(([1.0, 0.5], 1)));
        // In the frame between two pictures: the nearest one's edge.
        assert_eq!(page.on_chart([202.0, 105.0]), Some(([0.4, 0.25], 0)));
        // The chart always fills the stage.
        assert_eq!(held_in([0.1, 0.9], 1.0), [0.5, 0.5]);
        assert_eq!(held_in([0.0, 1.0], 2.0), [0.25, 0.75]);
    }

    #[test]
    fn the_ships_to_the_islands_leave_from_one_harbour() {
        let towns = ["amatsu", "gonryun", "louyang"];
        let fields = (0..3).map(|n| area(100 + n as u32, towns[n], [100.0 * n as f32, 0.0, 100.0 * n as f32 + 50.0, 50.0], "")).collect();
        let mut page = page(&world("Isles", fields, vec![]), &HashMap::new(), &HashMap::new());
        let link =
            |kind: u32, map: &str, to: &str| NaviLink { id: 0, map: map.into(), kind, name: String::new(), cell: [0; 2], to: to.into(), to_cell: [0; 2] };
        let mut links: Vec<_> = towns.iter().map(|to| link(204, "alberta", to)).collect();
        links.extend([link(204, "izlude", "amatsu"), link(204, "nowhere", "gonryun"), link(200, "amatsu", "gonryun"), link(200, "gonryun", "amatsu")]);
        page.find_ways(&links, &|map| map != "nowhere");
        assert_eq!(page.harbour, Some(("alberta".into(), vec![0, 1, 2])));
        assert_eq!(page.ways, [[0, 1]]);
        page.find_ways(&links[..2], &|_| true);
        assert_eq!(page.harbour, None);
    }

    #[test]
    fn a_towns_card_says_what_its_region_has() {
        let page = islands();
        assert_eq!(region_words(&page, 3), "Town · Field · Dungeon (2F)");
        assert_eq!(region_words(&page, 4), "Town");
    }

    #[test]
    fn the_search_goes_through_every_world() {
        let other =
            page(&world("Main", vec![area(100, "prontera", [0.0; 4], ""), area(100, "misled", [0.0; 4], "5")], vec![]), &HashMap::new(), &HashMap::new());
        let names = HashMap::from([("rock".to_owned(), "The Lonely Rock".to_owned())]);
        let pages = [islands(), other];
        let found = |words: &str| search(&pages, &names, words).into_iter().map(|(world, place)| pages[world].places[place].map.as_str()).collect::<Vec<_>>();
        // Any part of a code counts, last of all.
        assert_eq!(found("ISLE"), ["isle", "isle_fild01", "isle_dun01", "isle_dun02", "misled"]);
        assert_eq!(found("lonely"), ["rock"]);
        assert_eq!(found("shrine"), ["isle_dun01", "isle_dun02"]);
        assert_eq!(found("pront"), ["prontera"]);
        assert!(found("  ").is_empty());
    }

    #[test]
    fn the_towns_are_named_first_and_nothing_covers_them() {
        let mark = |x: f32, y: f32, kind, reach, must| Mark { at: [x, y], kind, reach, wide: Some(50), must };
        // Two towns side by side, a dungeon on the first, another in the open, and a field's dot below.
        let marks = [
            mark(100.0, 100.0, Kind::Town, 15, true),
            mark(134.0, 100.0, Kind::Town, 15, true),
            mark(102.0, 104.0, Kind::Dungeon, 9, false),
            mark(300.0, 100.0, Kind::Dungeon, 9, false),
            Mark { wide: None, ..mark(100.0, 122.0, Kind::Field, 4, false) },
        ];
        let (spots, tags) = settle(&marks, [400, 400]);
        let boxes: Vec<_> = marks.iter().zip(&spots).map(|(mark, &spot)| mark.boxed(spot)).collect();
        let [one, other] = [tags[0].unwrap(), tags[1].unwrap()];
        assert!(!meet(one, other), "{one:?} {other:?}");
        for tag in [one, other] {
            assert!(!boxes.iter().any(|&pin| meet(tag, pin)), "{tag:?} {boxes:?}");
        }
        let far = |a: usize, b: usize| (spots[a][0] - spots[b][0]) as f32;
        assert!(far(0, 2).hypot((spots[0][1] - spots[2][1]) as f32) >= 24.0, "{spots:?}");
        // The one in the open stays there, its name under it.
        assert_eq!((spots[3], tags[3].map(|tag| tag[1])), ([300, 100], Some(109)));
        // Between two towns there's no room for a dungeon's name.
        let marks = [mark(100.0, 100.0, Kind::Town, 60, true), Mark { wide: Some(380), ..mark(200.0, 100.0, Kind::Dungeon, 9, false) }];
        assert_eq!(settle(&marks, [400, 200]).1[1], None);
    }

    #[test]
    fn a_towns_parts_go_with_it_and_the_lines_join_the_towns() {
        let fields = vec![
            area(100, "yuno", [0.0, 0.0, 40.0, 40.0], ""),
            area(101, "prt_mk", [340.0, 300.0, 360.0, 320.0], ""),
            area(102, "prontera", [300.0, 300.0, 340.0, 340.0], ""),
            area(103, "einbroch", [345.0, 300.0, 385.0, 340.0], ""),
            area(104, "prt_monk", [600.0, 300.0, 640.0, 340.0], ""),
        ];
        let names = HashMap::from([("prontera".to_owned(), "Border City Prontera, Capital of Rune Midgard".to_owned())]);
        let mut page = page(&world("Main", fields, vec![]), &names, &HashMap::new());
        assert_eq!(page.pins.iter().map(|pin| pin.hub).collect::<Vec<_>>(), [None, Some(3), None, None, None]);
        assert_eq!(page.places[1].host, 103);
        assert_eq!(page.pins[2].name, "Prontera");
        assert_eq!(
            (town_words(&page, 2), town_words(&page, 3), town_words(&page, 1)),
            ("Capital".into(), "Town · PRT_MK".into(), "Part of einbroch".to_uppercase().replace("PART OF", "Part of"))
        );
        page.find_legs();
        assert_eq!(page.legs, [(0, [0, 3])]);
    }

    #[test]
    fn it_fits_the_screens_people_have() {
        for screen in [[800.0, 600.0], [1024.0, 768.0], [1280.0, 720.0], [1920.0, 1080.0]] {
            let layout = layout(screen);
            assert!(layout.size[0] as f32 <= screen[0] && layout.size[1] as f32 <= screen[1], "{screen:?}: {layout:?}");
            let shape = layout.stage[2] as f32 / layout.stage[3] as f32;
            assert!((shape - 1.6).abs() < 0.02, "{screen:?}: {shape}");
            assert!(layout.stage[2] >= 760, "{screen:?}: {layout:?}");
        }
    }
}
