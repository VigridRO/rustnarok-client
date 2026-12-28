//! The World Atlas: the world map as a window of the Glass skin. The data's worlds as tabs, the open one's picture with
//! a round pin on every town, field and dungeon, and beside it the chosen map's region: its overview, its maps to pick
//! from, a warp there and its minimap. The other skins keep the full-screen world map (`worldmap`).
//!
//! Everything about the places is the data's own (`worldviewdata_*.lub`): the worlds, the boxes of their maps, the
//! dungeons' ways in, and the maps' names. The levels are those of the monsters the navigation tables list on a map.

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use image::RgbaImage;
use rustnarok_client::grf::Grf;
use rustnarok_client::lua::{NaviMonster, World};
use rustnarok_client::text::Font;

use crate::glass::{self, ATLAS_DOT, ATLAS_PIN, ATLAS_RING, BOOK_HEADER_H, DbIcon};
use crate::render::{Gpu, Texture, load_image};
use crate::vigrid_db::{overview, title, title_width};
use crate::vigrid_paint::{ACCENT, HINT, HeldBar, Part, Parts, SECTION_TITLE, SHARED, SMALL_H, TEXT, WHITE, colors, hit_at, paint_glass, thumbs, tip_at};
use crate::window::Frame;
use crate::{Layer, Top, UI, screen};

const TITLE: &str = "WORLD ATLAS";
const TITLE_SIZE: i32 = 17;
const NAME_SIZE: i32 = 17;
const HEADER: i32 = BOOK_HEADER_H as i32;
const FOOTER: i32 = 44;
/// The window's side margins, the space between the picture and the inspector, and between two cards.
const PAD: i32 = 12;
const GAP: i32 = 10;
const ROW: i32 = 24;
/// The inspector's two buttons, one over the other, with the space around them.
const ACTIONS: i32 = 84;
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
}

/// One world.
#[derive(Debug, Clone, PartialEq, Default)]
struct Page {
    name: String,
    image: String,
    places: Vec<Place>,
    pins: Vec<Pin>,
    boxes: Vec<[f32; 4]>,
    /// The spans of the picture its cards show, across and down, once it's loaded.
    spans: Option<[Vec<[u32; 2]>; 2]>,
}

fn middle([left, top, right, bottom]: [f32; 4]) -> [f32; 2] {
    [(left + right) / 2.0, (top + bottom) / 2.0]
}

/// How far `at` is from a box, 0 inside it.
fn apart([left, top, right, bottom]: [f32; 4], [x, y]: [f32; 2]) -> f32 {
    (x - x.clamp(left, right)).hypot(y - y.clamp(top, bottom))
}

/// What a map is. The tables only say whether it's a dungeon's floor (a region below 100) and what level it is, none
/// for a town; a few fields have none either, and are known by their file names.
fn kind_of(map: &str, floor: bool, level: &str, monsters: bool) -> Kind {
    if map.contains("dun") || map.contains("_scene") {
        Kind::Dungeon
    } else if map.contains("fild") {
        Kind::Field
    } else if level.is_empty() && !(floor && monsters) {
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
        });
        let place = &page.places[index];
        if !floor {
            page.boxes.push(field.rect);
            page.pins.push(Pin { places: vec![index], kind: place.kind, name: short(&place.name), at: middle(field.rect), area: Some(field.rect) });
        } else if let Some(&pin) = floors.get(&field.region) {
            page.pins[pin].places.push(index);
        } else {
            floors.insert(field.region, page.pins.len());
            let name = gate(field.region).map(|gate| gate.name.trim()).filter(|name| !name.is_empty()).unwrap_or(&place.name);
            page.pins.push(Pin { places: vec![index], kind: place.kind, name: short(name), at: entry(field.region, field.rect), area: None });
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
    page
}

/// A name as a pin has it: of "Amatsu, the Land of Destiny" or "Wootan Tribe's Village, Umbala", the place alone.
pub fn short(name: &str) -> String {
    name.split(',').map(str::trim).filter(|part| !part.is_empty()).min_by_key(|part| part.chars().count()).unwrap_or(name).to_owned()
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

    /// The cards of its picture: what each shows of it, and where on a stage `w` by `h`.
    fn cards(&self, [w, h]: [i32; 2]) -> Vec<([u32; 4], [i32; 4])> {
        let Some([across, down]) = &self.spans else { return Vec::new() };
        let cut = |n: usize, count: usize, side: i32| {
            let each = (side - GAP * (count as i32 - 1)) / count as i32;
            [(each + GAP) * n as i32, each]
        };
        let mut cards = Vec::new();
        for (row, &[top, bottom]) in down.iter().enumerate() {
            for (column, &[left, right]) in across.iter().enumerate() {
                let ([x, wide], [y, high]) = (cut(column, across.len(), w), cut(row, down.len(), h));
                cards.push(([left, top, right - left, bottom - top], [x, y, wide, high]));
            }
        }
        cards
    }
}

/// A point of the picture on the stage, by the card that shows it or is nearest, and that card.
fn on_stage(cards: &[([u32; 4], [i32; 4])], at: [f32; 2]) -> Option<([f32; 2], usize)> {
    let bounds = |[x, y, w, h]: [u32; 4]| [x, y, x + w, y + h].map(|side| side as f32);
    let (card, (from, to)) = cards.iter().enumerate().min_by(|a, b| apart(bounds(a.1.0), at).total_cmp(&apart(bounds(b.1.0), at)))?;
    let [from, to] = [from.map(|side| side as f32), to.map(|side| side as f32)];
    Some((std::array::from_fn(|n| to[n] + ((at[n] - from[n]) / from[n + 2]).clamp(0.0, 1.0) * to[n + 2]), card))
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

/// Where each pin's name goes (its top left), under it or else over it, those first in `marks` before the others; none
/// where it would cover another pin or name. A mark is its middle, how far it reaches (0 for a dot a town's name may cover) and
/// its name's width.
fn name_places(marks: &[([i32; 2], i32, i32)], [w, h]: [i32; 2]) -> Vec<Option<[i32; 2]>> {
    let meet = |a: [i32; 4], b: [i32; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
    let mut taken: Vec<[i32; 4]> = Vec::new();
    let mut places = Vec::new();
    for (n, &([x, y], reach, wide)) in marks.iter().enumerate() {
        let left = (x - wide / 2).clamp(4, (w - wide - 4).max(4));
        let spot = [y + reach, y - reach - SMALL_H].into_iter().map(|top| [left - 3, top - 1, wide + 6, SMALL_H + 2]).find(|&spot| {
            let pins = || {
                marks
                    .iter()
                    .enumerate()
                    .filter(|&(other, mark)| other != n && (mark.1 > 0 || reach < 12))
                    .map(|(_, &([x, y], r, _))| [x - r + 2, y - r + 2, 2 * r - 4, 2 * r - 4])
            };
            spot[1] >= 2 && spot[1] + spot[3] <= h - 2 && !taken.iter().copied().any(|other| meet(spot, other)) && !pins().any(|pin| meet(spot, pin))
        });
        taken.extend(spot);
        places.push(spot.map(|spot| [spot[0] + 3, spot[1] + 1]));
    }
    places
}

/// A tab's place and its world; none for the one with the rest behind it.
type Tab = ([i32; 4], Option<usize>);

/// The window's parts by the screen's size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layout {
    size: [i32; 2],
    stage: [i32; 4],
    side: [i32; 4],
}

/// As large as fits, the picture in its own shape (5 by 4) so no bars are left beside it.
fn layout([w, h]: [f32; 2]) -> Layout {
    let shares = |stage: f32| (stage * 0.455).clamp(190.0, 380.0);
    let mut wide = ((h * 0.95).floor() - (HEADER + FOOTER + GAP) as f32).max(200.0) * 1.25;
    wide = wide.min(900.0);
    let room = w - 16.0 - (2 * PAD + GAP) as f32;
    if wide + shares(wide) > room {
        wide = (room / 1.455).min(room - 190.0).max(200.0);
    }
    let (stage, side) = ([wide as i32, (wide * 0.8) as i32], shares(wide) as i32);
    let top = HEADER + 6;
    Layout {
        size: [PAD * 2 + stage[0] + GAP + side, top + stage[1] + FOOTER],
        stage: [PAD, top, stage[0], stage[1]],
        side: [PAD + stage[0] + GAP, top, side, stage[1]],
    }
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
    Card(usize),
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
    /// The map the inspector shows (`Page::places`).
    chosen: usize,
    scroll: usize,
    /// Which kinds of pins show.
    shown: [bool; 3],
    more: bool,
    held_bar: Option<HeldBar>,
    copied: Option<Instant>,
    started: Instant,
    /// The map the player is on, and a navigation's route.
    here: String,
    route: Vec<String>,
    colors: HashMap<u32, Texture>,
    /// Its pictures by name: the worlds' cards, the chosen map's name and overview, the player's head.
    images: HashMap<String, Option<Texture>>,
    /// The pins' names on the stage, and the world, the kinds and the stage they were placed for.
    tags: Vec<Option<[i32; 2]>>,
    tags_for: Option<(usize, usize, [bool; 3], [i32; 4])>,
}

impl Atlas {
    pub fn open(gpu: &Gpu, worlds: &[World], names: &HashMap<String, String>, monsters: &[NaviMonster], head: Option<&RgbaImage>, map: &str) -> Option<Self> {
        let levels = levels(monsters);
        let pages: Vec<Page> = worlds.iter().map(|world| page(world, names, &levels)).filter(|page| !page.places.is_empty()).collect();
        if pages.is_empty() {
            return None;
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
            scroll: 0,
            shown: [true; 3],
            more: false,
            held_bar: None,
            copied: None,
            started: crate::control::now(),
            here: map.to_owned(),
            route: Vec::new(),
            colors: colors(gpu, &SHARED),
            images: HashMap::from([("head".to_owned(), head.map(|head| gpu.texture(head, false)))]),
            tags: Vec::new(),
            tags_for: None,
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

    /// Opens a world, at the player's map when it's there, else at its first town.
    fn turn_to(&mut self, world: usize) {
        let page = &self.pages[world];
        let here = page.places.iter().position(|place| place.map == self.here);
        self.choose(world, here.or_else(|| page.first(0..page.places.len())).unwrap_or(0));
    }

    fn choose(&mut self, world: usize, place: usize) {
        (self.world, self.chosen, self.more) = (world, place, false);
        self.started = crate::control::now();
        // Its line in the list, in the middle where it can be.
        let at = lines(self.page(), place).iter().position(|line| *line == Line::Map(place)).unwrap_or(0);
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

    fn list(&self) -> [i32; 4] {
        let [x, y, w, h] = layout(screen()).side;
        let top = self.preview();
        let from = top[1] + top[3] + 28;
        [x + 8, from, w - 16, (y + h - ACTIONS - from).max(ROW)]
    }

    /// The chosen map's overview in the inspector.
    fn preview(&self) -> [i32; 4] {
        let [x, y, w, h] = layout(screen()).side;
        [x + 12, y + 80, w - 24, (h * 30 / 100).min(w - 24)]
    }

    fn rows(&self) -> usize {
        (self.list()[3] / ROW).max(1) as usize
    }

    fn scroll_by(&mut self, rows: i32) {
        let last = lines(self.page(), self.chosen).len().saturating_sub(self.rows());
        self.scroll = self.scroll.saturating_add_signed(rows as isize).min(last);
    }

    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32) {
        let local = self.local(cursor);
        if !self.frame.minimized && crate::vigrid_paint::inside(layout(screen()).side, local) {
            self.scroll_by(rows);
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
        self.load_world(gpu, grf, layout);
        self.images.entry("title".into()).or_insert_with(|| Some(gpu.texture_hd(&title(font, TITLE, TITLE_SIZE, 0xF6D690), 2.0)));
        // Only the chosen map's pictures are kept.
        let (name, map) = (format!("name:{}", self.place().map), format!("map:{}", self.place().map));
        if !self.images.contains_key(&name) {
            self.images.retain(|key, _| !key.starts_with("name:") && !key.starts_with("map:"));
            let words = fitting(font, &self.place().name, NAME_SIZE, layout.side[2] - 24);
            self.images.insert(name, Some(gpu.texture_hd(&title(font, &words, NAME_SIZE, 0xF4F8FF), 2.0)));
            self.images.insert(map, overview(grf, &self.place().map).map(|image| gpu.picture(&glass::night_map(&seen(&image)))));
        }
        let key = (self.world, self.chosen, self.shown, layout.stage);
        if self.tags_for != Some(key) {
            self.tags_for = Some(key);
            self.tags = self.tag_places(font);
        }
    }

    fn load_world(&mut self, gpu: &Gpu, grf: &Grf, layout: Layout) {
        let world = self.world;
        if self.pages[world].spans.is_some() {
            return;
        }
        let page = &mut self.pages[world];
        let Ok(mut image) = load_image(grf, &format!("{UI}{}", page.image)) else {
            page.spans = Some([Vec::new(), Vec::new()]);
            return;
        };
        glass::erase_boxes(&mut image, &page.boxes);
        page.spans = Some(glass::spans(&image));
        for (n, (from, to)) in page.cards([layout.stage[2], layout.stage[3]]).into_iter().enumerate() {
            let card = glass::atlas_card(&image, from, from[2] as f32 / to[2] as f32);
            self.images.insert(format!("card:{world}:{n}"), Some(gpu.picture(&card)));
        }
    }

    /// Whether the open world has so many fields that they are small dots without names.
    fn crowded(&self) -> bool {
        self.page().pins.iter().filter(|pin| pin.kind == Kind::Field).count() > 30
    }

    fn reach(&self, kind: Kind) -> i32 {
        if self.crowded() && kind != Kind::Town { 9 } else { 15 }
    }

    /// The pins' middles on the stage, for those that show: apart from each other, and whole inside their cards.
    fn pin_spots(&self) -> Vec<Option<[i32; 2]>> {
        let [_, _, w, h] = layout(screen()).stage;
        let page = self.page();
        let cards = page.cards([w, h]);
        let mut spots = vec![None; page.pins.len()];
        let mut on_card: Vec<Vec<(usize, [f32; 2])>> = vec![Vec::new(); cards.len()];
        // Where they'd lie on one another, the towns keep their places best.
        let mut order: Vec<usize> = (0..page.pins.len()).filter(|&n| self.shown[page.pins[n].kind as usize]).collect();
        order.sort_by_key(|&n| (page.pins[n].kind, n));
        for n in order {
            if let Some((at, card)) = on_stage(&cards, page.pins[n].at) {
                on_card[card].push((n, at));
            }
        }
        for (pins, (_, [left, top, wide, high])) in on_card.iter().zip(&cards) {
            let mut apart: Vec<_> = pins.iter().map(|&(n, at)| (at, self.reach(page.pins[n].kind) as f32)).collect();
            spread(&mut apart);
            for (&(n, _), ([x, y], reach)) in pins.iter().zip(apart) {
                let reach = reach as i32 + 2;
                spots[n] = Some([(x as i32).clamp(left + reach, left + wide - reach), (y as i32).clamp(top + reach, top + high - reach)]);
            }
        }
        spots
    }

    fn tag_places(&self, font: &Font) -> Vec<Option<[i32; 2]>> {
        let [_, _, w, h] = layout(screen()).stage;
        let spots = self.pin_spots();
        let pins = &self.page().pins;
        // Towns are named first, then the dungeons; the small dots are only in the way.
        let mut order: Vec<usize> = (0..pins.len()).filter(|&n| spots[n].is_some()).collect();
        order.sort_by_key(|&n| ([0, 2, 1][pins[n].kind as usize], n));
        let named = |n: usize| !self.crowded() || pins[n].kind != Kind::Field;
        let (first, last): (Vec<_>, Vec<_>) = order.into_iter().partition(|&n| named(n));
        let chosen = self.page().pin_of(self.chosen);
        let reach = |n: usize| match pins[n].kind {
            _ if chosen == Some(n) => 26,
            Kind::Field if self.crowded() => 0,
            kind => self.reach(kind),
        };
        let marks: Vec<_> = first.iter().chain(&last).map(|&n| (spots[n].unwrap(), reach(n), font.width(&pins[n].name).ceil() as i32)).collect();
        let mut tags = vec![None; pins.len()];
        for (&n, tag) in first.iter().zip(name_places(&marks, [w, h])) {
            tags[n] = tag;
        }
        tags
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
        self.inspector(&mut p, layout.side);
        self.footer(&mut p, layout);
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

    fn stage(&self, p: &mut Parts<Hit>, [x0, y0, w, h]: [i32; 4]) {
        let page = self.page();
        let cards = page.cards([w, h]);
        let spots = self.pin_spots();
        let chosen = page.pin_of(self.chosen);
        let chosen_card = chosen.and_then(|pin| on_stage(&cards, page.pins[pin].at)).map(|(_, card)| card).filter(|_| cards.len() > 1);
        if cards.is_empty() {
            p.plate([x0, y0, w, h], |glass| &glass.book.well);
            p.centred([x0, y0, w, h], "The game data has no picture of this world.", HINT, false);
        }
        for (n, &(_, [x, y, w, h])) in cards.iter().enumerate() {
            let rect = [x0 + x, y0 + y, w, h];
            p.image(rect, format!("card:{}:{n}", self.world));
            if chosen_card == Some(n) {
                p.plate([rect[0] - 2, rect[1] - 2, w + 4, h + 4], |glass| &glass.atlas.rims[1]);
            } else {
                p.plate(rect, |glass| &glass.atlas.rims[0]);
            }
            p.hit(rect, Hit::Card(n), None);
        }
        // Anywhere in a map's box is that map; a pin goes before the boxes around it.
        for (n, pin) in page.pins.iter().enumerate().filter(|&(n, _)| spots[n].is_some()) {
            let corner = |[x, y]: [f32; 2]| on_stage(&cards, [x, y]).map(|(at, _)| at.map(|side| side as i32));
            if let Some([left, top, right, bottom]) = pin.area
                && let (Some([left, top]), Some([right, bottom])) = (corner([left, top]), corner([right, bottom]))
            {
                p.hit([x0 + left, y0 + top, right - left, bottom - top], Hit::Pin(n), None);
            }
        }
        self.route_steps(p, [x0, y0], &cards);
        let mut order: Vec<usize> = (0..page.pins.len()).filter(|&n| spots[n].is_some()).collect();
        order.sort_by_key(|&n| [2, 0, 1][page.pins[n].kind as usize]);
        for &n in &order {
            let ([x, y], reach) = (spots[n].unwrap(), self.reach(page.pins[n].kind));
            p.hit([x0 + x - reach, y0 + y - reach, 2 * reach, 2 * reach], Hit::Pin(n), None);
        }
        let pointed = match hit_at(&p.parts, p.pointer) {
            Some(Hit::Pin(n)) => Some(n),
            _ => None,
        };
        // The pointed one and the chosen one over the others.
        order.sort_by_key(|&n| if Some(n) == chosen { 2 } else { i32::from(Some(n) == pointed) });
        for n in order {
            self.pin(p, n, spots[n].unwrap(), [x0, y0], [Some(n) == chosen, Some(n) == pointed]);
        }
        let here = page.places.iter().position(|place| place.map == self.here).and_then(|place| page.pin_of(place));
        if let Some(([x, y], pin)) = here.and_then(|pin| Some((spots[pin]?, pin))) {
            let reach = self.reach(page.pins[pin].kind);
            let at = [x0 + x + reach - 5, y0 + y - reach - 17];
            p.piece([at[0] - 2, at[1] - 2, 26, 26], |glass| &glass.tech.icon_crosshair);
            p.image([at[0], at[1], 22, 22], "head".into());
        }
        if let Some(n) = pointed.filter(|_| !self.more) {
            self.pin_card(p, &page.pins[n], spots[n].unwrap_or_default(), [x0, y0, w, h]);
        }
    }

    fn pin(&self, p: &mut Parts<Hit>, n: usize, [x, y]: [i32; 2], [x0, y0]: [i32; 2], [chosen, pointed]: [bool; 2]) {
        let pin = &self.page().pins[n];
        let small = self.reach(pin.kind) < 12 && !chosen;
        let around = |side: i32| [x0 + x - side / 2, y0 + y - side / 2, side, side];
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
        let badge: fn(&glass::Assets) -> &Texture = match (pin.kind, small) {
            (Kind::Town, false) => |glass| &glass.atlas.pins[0],
            (Kind::Field, false) => |glass| &glass.atlas.pins[1],
            (Kind::Dungeon, false) => |glass| &glass.atlas.pins[2],
            (Kind::Town, true) => |glass| &glass.atlas.dots[0],
            (Kind::Field, true) => |glass| &glass.atlas.dots[1],
            (Kind::Dungeon, true) => |glass| &glass.atlas.dots[2],
        };
        let side = if small { ATLAS_DOT } else { ATLAS_PIN } as i32;
        p.piece(around(side + if pointed || chosen { 4 } else { 0 }), badge);
        if let Some([left, top]) = self.tags.get(n).copied().flatten() {
            if chosen {
                p.bold(x0 + left, y0 + top, &pin.name, WHITE);
            } else {
                p.text(x0 + left, y0 + top, &pin.name, TEXT);
            }
        }
    }

    /// The pointed pin's name, code and levels in a box by it.
    fn pin_card(&self, p: &mut Parts<Hit>, pin: &Pin, [x, y]: [i32; 2], [x0, y0, w, h]: [i32; 4]) {
        let places = &self.page().places;
        let first = &places[pin.places[0]];
        let mut under = vec![pin.kind.name().to_owned()];
        if pin.places.len() > 1 {
            under.push(format!("{} maps", pin.places.len()));
        }
        if !first.level.is_empty() {
            under.push(format!("Lv {}", first.level));
        }
        let under = under.join(" · ");
        let code = format!("[{}]", first.map);
        let wide = (p.bold_width(&pin.name) + 8 + p.width(&code)).max(p.width(&under)) + 20;
        let left = (x - wide / 2).clamp(4, (w - wide - 4).max(4));
        let top = if y + 24 + 42 < h { y + 24 } else { y - 24 - 42 };
        p.above();
        p.plate([x0 + left, y0 + top, wide, 42], |glass| &glass.book.frost[2]);
        let name = p.bold(x0 + left + 10, y0 + top + 7, &pin.name, WHITE);
        p.text(x0 + left + 18 + name, y0 + top + 7, &code, ACCENT);
        p.text(x0 + left + 10, y0 + top + 23, &under, HINT);
    }

    /// Dots from one map of the navigation's route to the next.
    fn route_steps(&self, p: &mut Parts<Hit>, [x0, y0]: [i32; 2], cards: &[([u32; 4], [i32; 4])]) {
        let page = self.page();
        let spot = |map: &String| {
            let place = page.places.iter().position(|place| place.map == *map)?;
            on_stage(cards, page.pins[page.pin_of(place)?].at)
        };
        for pair in self.route.iter().map(spot).collect::<Vec<_>>().windows(2) {
            let [Some((from, card)), Some((to, other))] = pair else { continue };
            let steps = ((to[0] - from[0]).hypot(to[1] - from[1]) / 10.0) as i32;
            for step in 1..if card == other { steps } else { 0 } {
                let part = step as f32 / steps as f32;
                let [x, y] = [0, 1].map(|n| (from[n] + (to[n] - from[n]) * part) as i32);
                p.piece([x0 + x - 4, y0 + y - 4, 8, 8], |glass| &glass.atlas.step);
            }
        }
    }

    fn inspector(&self, p: &mut Parts<Hit>, [x, y, w, h]: [i32; 4]) {
        let place = self.place();
        p.plate([x, y, w, h], |glass| &glass.book.panel);
        p.piece([x + 12, y + 11, 13, 13], |glass| &glass.db.diamond);
        // The code to copy, at the right; the heading gives way to it.
        let copied = self.copied.is_some_and(|at| self.since(at) < COPIED_MS);
        let code = if copied { "Copied!".to_owned() } else { format!("[ {} ]", place.map) };
        let wide = p.width(&code) + 16;
        let chip = [x + w - 10 - wide, y + 8, wide, 20];
        let heading = ["REGION INSPECTOR", "REGION"].into_iter().find(|heading| x + 30 + p.bold_width(heading) + 6 < chip[0]);
        if let Some(heading) = heading {
            p.bold(x + 30, y + 11, heading, SECTION_TITLE);
        }
        p.plate(chip, if p.hovered(chip) { |glass| &glass.book.frost[1] } else { |glass| &glass.book.frost[0] });
        p.centred(chip, &code, if copied { WHITE } else { ACCENT }, false);
        p.hit(chip, Hit::Copy, Some(format!("Copy {}", place.map)));

        if let Some(Some(name)) = self.images.get(&format!("name:{}", place.map)) {
            p.image([x + 12, y + 34, name.size[0] as i32, name.size[1] as i32], format!("name:{}", place.map));
        }
        let under = [self.page().name.as_str(), place.kind.name()].join(" · ");
        p.text(x + 12, y + 60, &under, HINT);
        if !place.level.is_empty() {
            let level = format!("Lv {}", place.level);
            p.text(x + w - 12 - p.width(&level), y + 60, &level, SECTION_TITLE);
        }

        self.map_picture(p);
        let [lx, ly, lw, _] = self.list();
        p.bold(lx + 4, ly - 19, "MAPS & NODES", SECTION_TITLE);
        let ruled = lx + 14 + p.bold_width("MAPS & NODES");
        p.piece([ruled, ly - 12, (lx + lw - ruled).max(0), 1], |glass| &glass.book.rule);
        self.maps(p);

        let [bx, by, bw] = [x + 10, y + h - ACTIONS + 8, w - 20];
        let warp = [bx, by, bw, 34];
        p.glow([bx - 6, by - 6, bw + 12, 46]);
        p.glass_button(warp, true, false, p.hovered(warp), true);
        let label = p.bold_width("WARP HERE");
        p.db_icon([bx + (bw - label) / 2 - 24, by + 8, 18, 18], DbIcon::Wing);
        p.bold(bx + (bw - label) / 2, by + 11, "WARP HERE", WHITE);
        p.hit(warp, Hit::Warp, Some(format!("Warp to {}", place.name)));
        let small = [bx, by + 42, bw, 26];
        p.glass_button(small, false, false, p.hovered(small), true);
        let label = p.width("OPEN MINIMAP");
        p.text(bx + (bw - label) / 2 - 8, small[1] + 8, "OPEN MINIMAP", TEXT);
        p.db_icon([bx + (bw + label) / 2, small[1] + 7, 14, 14], DbIcon::Forward);
        p.hit(small, Hit::Minimap, None);
    }

    fn map_picture(&self, p: &mut Parts<Hit>) {
        let [x, y, w, h] = self.preview();
        p.plate([x, y, w, h], |glass| &glass.book.well);
        let key = format!("map:{}", self.place().map);
        if let Some(Some(map)) = self.images.get(&key) {
            // Whole, in its own shape.
            let scale = ((w - 8) as f32 / map.size[0]).min((h - 8) as f32 / map.size[1]);
            let [mw, mh] = map.size.map(|side| (side * scale) as i32);
            p.image([x + (w - mw) / 2, y + (h - mh) / 2, mw, mh], key);
        } else {
            p.centred([x, y, w, h], "No overview of this map", HINT, false);
        }
        p.plate([x, y, w, h], |glass| &glass.atlas.rims[0]);
    }

    fn maps(&self, p: &mut Parts<Hit>) {
        let [x, y, w, h] = self.list();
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
        let close = [w - PAD - 104, y, 104, 26];
        p.glass_button(close, false, false, p.hovered(close), true);
        p.centred(close, "CLOSE", TEXT, true);
        p.hit(close, Hit::Close, None);
        let words = "Click any island or pin to inspect & warp.";
        let wide = p.width(words) + 24;
        if x + wide + 12 < close[0] {
            let at = ((w - wide) / 2).clamp(x + 6, close[0] - wide - 6);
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
            Hit::Filter(kind) => self.shown[kind] = !self.shown[kind],
            Hit::Card(card) => {
                let page = self.page();
                let cards = page.cards([layout(screen()).stage[2], layout(screen()).stage[3]]);
                // A whole world's picture is no island: only its pins and boxes choose.
                let there =
                    page.pins.iter().filter(|pin| on_stage(&cards, pin.at).is_some_and(|(_, on)| on == card)).flat_map(|pin| pin.places.iter().copied());
                if let Some(place) = page.first(there).filter(|_| cards.len() > 1) {
                    self.choose(self.world, place);
                }
            }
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
                Hit::Filter(kind) => format!("atlas_filter_{}", Kind::ALL[kind].many().to_lowercase()),
                Hit::Card(n) => format!("atlas_card_{n}"),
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
        serde_json::json!({
            "world": self.page().name, "map": place.map, "name": place.name, "kind": place.kind.name(), "level": place.level,
            "minimized": self.frame.minimized, "query": self.query, "typing": self.typing, "shown": self.shown, "route": route,
            "found": self.found().iter().map(|&(world, place)| &self.pages[world].places[place].map).collect::<Vec<_>>(),
            "maps": lines(self.page(), self.chosen).iter().filter_map(|line| if let Line::Map(place) = line { Some(&self.page().places[*place].map) } else { None }).collect::<Vec<_>>(),
        })
    }
}

/// An overview without its empty sides: what's all one colour around it.
fn seen(image: &RgbaImage) -> RgbaImage {
    let ground = *image.get_pixel(0, 0);
    let own = || image.enumerate_pixels().filter(|(.., pixel)| pixel.0.iter().zip(ground.0).any(|(&a, b)| a.abs_diff(b) > 10));
    let (Some(left), Some(right)) = (own().map(|(x, ..)| x).min(), own().map(|(x, ..)| x).max()) else { return image.clone() };
    let (Some(top), Some(bottom)) = (own().map(|(_, y, _)| y).min(), own().map(|(_, y, _)| y).max()) else { return image.clone() };
    image::imageops::crop_imm(image, left, top, right - left + 1, bottom - top + 1).to_image()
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
    fn four_cards_fill_the_stage_and_keep_their_pins() {
        let mut page = islands();
        page.spans = Some([vec![[10, 200], [210, 400]], vec![[10, 200], [210, 400]]]);
        let cards = page.cards([410, 330]);
        assert_eq!(cards.iter().map(|card| card.1).collect::<Vec<_>>(), [[0, 0, 200, 160], [210, 0, 200, 160], [0, 170, 200, 160], [210, 170, 200, 160]]);
        assert_eq!(on_stage(&cards, [105.0, 105.0]), Some(([100.0, 80.0], 0)));
        assert_eq!(on_stage(&cards, [210.0, 400.0]), Some(([210.0, 330.0], 3)));
        // In the frame between two pictures: the nearest one's edge.
        assert_eq!(on_stage(&cards, [202.0, 105.0]).map(|(_, card)| card), Some(0));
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
    fn names_keep_off_pins_and_each_other() {
        // Under its pin; over it where another pin is under; nowhere with both taken.
        let marks = [([100, 100], 10, 40), ([100, 118], 10, 40), ([100, 82], 10, 40)];
        let places = name_places(&marks, [400, 400]);
        assert_eq!(places[0], None);
        assert_eq!(places[1], Some([80, 128]));
        assert_eq!(places[2], Some([80, 58]));
        // A dot (it reaches 0) may be covered.
        assert_eq!(name_places(&[([100, 100], 15, 40), ([100, 118], 0, 40)], [400, 400])[0], Some([80, 115]));
    }

    #[test]
    fn it_fits_the_screens_people_have() {
        for screen in [[800.0, 600.0], [1024.0, 768.0], [1280.0, 720.0], [1920.0, 1080.0]] {
            let layout = layout(screen);
            assert!(layout.size[0] as f32 <= screen[0] && layout.size[1] as f32 <= screen[1], "{screen:?}: {layout:?}");
            let share = layout.side[2] as f32 / (layout.side[2] + layout.stage[2]) as f32;
            assert!((0.28..0.34).contains(&share), "{screen:?}: {share}");
        }
    }
}
