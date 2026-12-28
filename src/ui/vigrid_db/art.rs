//! The Database's pictures: a monster's or an NPC's sprite, a map's overview, an item's illustration. Each is made
//! once, the first time a row that shows it is on screen, and a few a frame, so scrolling stays smooth.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use image::{Rgba, RgbaImage};
use rustnarok_client::grf::Grf;
use rustnarok_client::lua::{ItemInfo, NaviTables};
use rustnarok_client::map::Gat;
use rustnarok_client::text::Font;

use crate::actor::{Look, SpriteSet, Still, Timing};
use crate::render::{self, Gpu, Texture};
use crate::vigrid::db_atlas::Portal;
use crate::{UI, glass, navigation};

/// How many pictures a frame makes at most.
const A_FRAME: usize = 3;
/// How many times its size a small sprite is drawn at most.
const MOST: f32 = 2.0;
/// The same for a monster of a `Pose`, whose edges are smoothed.
const MOST_POSED: f32 = 2.25;
/// The most pixels a sprite has whose edges are drawn as curves: that takes a third of a second for these.
const SMALL: u32 = 80 * 80;
/// How many frames are made at once.
const WORKERS: usize = 4;
/// How many frames of a monster's are shown at most, and of how many monsters they're kept.
const POSE_FRAMES: usize = 32;
const POSES: usize = 6;
/// Where the feet of a `Figure` are, as shares of its box.
pub const FEET: [f32; 2] = [0.5, 0.86];
/// What the keys of these begin with: they change with the player, so only the last ones are kept.
const FIGURES: &str = "vigrid_db/figure/";
const RADARS: &str = "vigrid_db/radar/";
/// A map's sea of nothing.
const DEEP: Rgba<u8> = Rgba([0x08, 0x10, 0x1E, 0xFF]);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Picture {
    Mob(u16),
    Npc(u16),
    Map(String),
    /// An item's picture on a card of its own white paper.
    Papered(u32),
    /// The player as they look now, by a number that goes up with every change.
    Me(u32),
    /// The same on their feet at `FEET` of its box: the way they face, and the frame of their stance.
    Figure(u32, u8, usize),
    /// Six numbers in a web, each in 200ths of the most.
    Radar([u8; 6]),
    /// The skin's picture for one of the player's numbers (`home::ART_NAMES`), in its own light.
    Stat(u8),
    /// A map's overview in the dark, round.
    Globe(String),
    /// A monster on the ground at the bottom of its box, as large as its sprite bears: the frame of its `Moves`.
    Pose(u16, usize),
    /// A map's floor alone, over `PLAN`, which its side is the width of.
    Plan(String),
    /// A ring filled to so many percent.
    Ring(u8),
    /// A map's overview as a banner's right end, coming out of the dark.
    Banner(String),
    /// Words in large letters, as many px as its side: the font, the words and their colour.
    Title(String, String, u32),
}

impl Picture {
    /// Its key among the game's loaded images, at `side` px.
    pub fn key(&self, side: i32) -> String {
        match self {
            Self::Mob(id) => format!("vigrid_db/mob/{id}/{side}"),
            Self::Npc(job) => format!("vigrid_db/npc/{job}/{side}"),
            Self::Map(map) => format!("vigrid_db/map/{map}/{side}"),
            Self::Papered(id) => format!("vigrid_db/papered/{id}/{side}"),
            Self::Pose(id, frame) => format!("{}{frame}", pose_key(*id, side)),
            Self::Plan(map) => format!("vigrid_db/plan/{map}/{side}"),
            Self::Ring(percent) => format!("vigrid_db/ring/{percent}/{side}"),
            Self::Me(look) => format!("vigrid_db/me/{look}/{side}"),
            Self::Figure(look, facing, frame) => format!("{FIGURES}{look}/{facing}/{frame}/{side}"),
            Self::Stat(n) => format!("vigrid_db/stat/{n}/{side}"),
            Self::Radar(shares) => format!("{RADARS}{shares:?}/{side}"),
            Self::Globe(map) => format!("vigrid_db/globe/{map}/{side}"),
            Self::Banner(map) => format!("vigrid_db/banner/{map}"),
            Self::Title(font, words, rgb) => format!("vigrid_db/title/{font}/{side}/{rgb:06X}/{words}"),
        }
    }
}

/// What the keys of a monster's frames begin with.
fn pose_key(id: u16, side: i32) -> String {
    format!("vigrid_db/pose/{id}/{side}/")
}

/// What an NPC looks like, as far as the client can tell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Figure {
    Npc(u16),
    Mob(u16),
    Warp,
    Unknown,
}

/// Where a map is in the navigation tables.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    /// Its name for players, when the data has one.
    pub name: String,
    /// Its width and height in cells.
    pub size: Option<[u32; 2]>,
    /// The game can lead the player there.
    pub known: bool,
    /// The cells its floor reaches over: from and to, in x and in y.
    pub bounds: Option<Bounds>,
    /// The ways out the navigation knows.
    pub portals: Vec<Portal>,
}

pub type Bounds = [[f32; 2]; 2];

/// A floor plan's size on screen.
pub const PLAN: [i32; 2] = [606, 462];
/// How large a cell is drawn at most: a small room isn't blown up over the whole page.
const CELL: f32 = 7.0;

/// How many px a cell is on the plan of a floor with these bounds.
pub fn plan_scale([[left, bottom], [right, top]]: Bounds) -> f32 {
    (PLAN[0] as f32 / (right - left).max(1.0)).min(PLAN[1] as f32 / (top - bottom).max(1.0)).min(CELL)
}

/// Where a cell is on that plan. Cells count up from the bottom.
pub fn plan_at(bounds: Bounds, cell: [f32; 2]) -> [f32; 2] {
    let scale = plan_scale(bounds);
    let middle = [0, 1].map(|axis| (bounds[0][axis] + bounds[1][axis]) * 0.5);
    [PLAN[0] as f32 * 0.5 + (cell[0] - middle[0]) * scale, PLAN[1] as f32 * 0.5 - (cell[1] - middle[1]) * scale]
}

/// A map's floor, cell by cell: what can be walked on, but for the thin lines some maps have along their edge.
struct Floor {
    size: [i32; 2],
    cells: Vec<bool>,
}

impl Floor {
    fn of(gat: &Gat) -> Self {
        let [across, up] = [gat.width as i32, gat.height as i32];
        let mut cells: Vec<bool> = (0..up).flat_map(|y| (0..across).map(move |x| gat.walkable([x, y]))).collect();
        let mut seen = vec![false; cells.len()];
        for start in 0..cells.len() {
            if !cells[start] || seen[start] {
                continue;
            }
            seen[start] = true;
            let mut piece = vec![start];
            let mut next = 0;
            let [mut low, mut high] = [[i32::MAX; 2], [0; 2]];
            while let Some(&at) = piece.get(next) {
                next += 1;
                let own = [at as i32 % across, at as i32 / across];
                low = [0, 1].map(|axis| low[axis].min(own[axis]));
                high = [0, 1].map(|axis| high[axis].max(own[axis]));
                for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                    let [x, y] = [own[0] + dx, own[1] + dy];
                    let beside = (y * across + x) as usize;
                    if x >= 0 && y >= 0 && x < across && y < up && cells[beside] && !seen[beside] {
                        seen[beside] = true;
                        piece.push(beside);
                    }
                }
            }
            let [wide, tall] = [0, 1].map(|axis| high[axis] - low[axis] + 1);
            // Long, and three cells across at most.
            if wide.max(tall) > 60 && piece.len() as i32 <= (wide + tall) * 3 {
                for at in piece {
                    cells[at] = false;
                }
            }
        }
        Self { size: [across, up], cells }
    }

    fn has(&self, [x, y]: [i32; 2]) -> bool {
        x >= 0 && y >= 0 && x < self.size[0] && y < self.size[1] && self.cells[(y * self.size[0] + x) as usize]
    }
}

fn bounds(floor: &Floor) -> Option<Bounds> {
    let cells = || (0..floor.size[1]).flat_map(|y| (0..floor.size[0]).map(move |x| [x, y])).filter(|&cell| floor.has(cell));
    let edge = |axis: usize| Some((cells().map(|cell| cell[axis]).min()?, cells().map(|cell| cell[axis]).max()?));
    let ((left, right), (bottom, top)) = (edge(0)?, edge(1)?);
    // Room for the light round it.
    const MARGIN: f32 = 5.0;
    Some([[left as f32 - MARGIN, bottom as f32 - MARGIN], [right as f32 + 1.0 + MARGIN, top as f32 + 1.0 + MARGIN]])
}

/// What the pictures are made from.
pub struct Source<'a> {
    pub gpu: &'a Gpu,
    pub grf: &'a Grf,
    pub items: &'a HashMap<u32, ItemInfo>,
    pub job_names: &'a HashMap<u16, String>,
    pub font: &'a Font,
    pub look_tables: &'a crate::LookTables,
}

#[derive(Default)]
pub struct Gallery {
    /// Whether each picture asked for could be made.
    made: HashMap<String, bool>,
    /// Those on screen that aren't made yet.
    wanted: RefCell<Vec<(Picture, i32)>>,
    /// The NPCs met in the world: how each looks, by its id.
    met: HashMap<u32, Figure>,
    /// The player's look, and how many it has had.
    own_look: Option<Look>,
    pub look: u32,
    /// How they stand, by the look it was read for; None in it when the data can't show them.
    stance: Option<(u32, Option<Stance>)>,
    /// The monsters shown last on their feet, the newest last.
    poses: Vec<Pose>,
    /// The navigation tables' NPCs, by map and cell; None until the window first opens.
    listed: Option<HashMap<(String, [u16; 2]), Figure>>,
}

impl Gallery {
    /// Whether the picture is ready: None while it isn't made yet (it will be), Some(false) when there's none.
    pub fn ready(&self, picture: &Picture, side: i32) -> Option<bool> {
        let made = self.made.get(&picture.key(side)).copied();
        if made.is_none() {
            let mut wanted = self.wanted.borrow_mut();
            if !wanted.iter().any(|(own, own_side)| own == picture && *own_side == side) {
                wanted.push((picture.clone(), side));
            }
        }
        made
    }

    /// Makes a few of the pictures the last frame lacked.
    pub fn make(&mut self, source: &Source, icons: &mut HashMap<String, Option<Texture>>) {
        // Words are quick to make and look wrong while they're missing; the rest wait their turn.
        let (words, rest): (Vec<_>, Vec<_>) = self.wanted.take().into_iter().partition(|(picture, _)| matches!(picture, Picture::Title(..)));
        let old: Vec<&str> = rest
            .iter()
            .filter_map(|(picture, _)| match picture {
                Picture::Radar(_) => Some(RADARS),
                Picture::Figure(look, facing, _) if !self.has_figure(*look, *facing) => Some(FIGURES),
                _ => None,
            })
            .collect();
        self.take_poses(source, icons);
        self.made.retain(|key, _| !old.iter().any(|start| key.starts_with(start)));
        icons.retain(|key, _| !old.iter().any(|start| key.starts_with(start)));
        let (posed, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(picture, _)| matches!(picture, Picture::Pose(..)));
        for (picture, side) in posed {
            if let Picture::Pose(id, _) = picture {
                self.pose(id, side, source, icons);
            }
        }
        for (picture, side) in words.into_iter().chain(rest.into_iter().take(A_FRAME)) {
            let image = match picture {
                Picture::Figure(look, facing, frame) => self.stance(look, source).and_then(|stance| stance.paint(facing, frame, side as u32)),
                _ => paint(&picture, side, source, self.own_look.as_ref()),
            };
            let texture = image.map(|image| {
                // Words are made at twice their size, whatever their side.
                let hd = if matches!(picture, Picture::Title(..)) { 2.0 } else { image.width() as f32 / side as f32 };
                source.gpu.texture_hd(&image, hd)
            });
            self.made.insert(picture.key(side), texture.is_some());
            icons.insert(picture.key(side), texture);
        }
    }

    /// Starts on a monster's frames, unless they're on their way. The oldest monster's go.
    fn pose(&mut self, id: u16, side: i32, source: &Source, icons: &mut HashMap<String, Option<Texture>>) {
        if self.poses.iter().any(|pose| (pose.id, pose.side) == (id, side)) {
            return;
        }
        if self.poses.len() >= POSES {
            let old = self.poses.remove(0);
            let start = pose_key(old.id, old.side);
            self.made.retain(|key, _| !key.starts_with(&start));
            icons.retain(|key, _| !key.starts_with(&start));
        }
        let moves = match model(source, id).and_then(|image| cropped((image, [0.0; 2]))) {
            Some(still) => Moves::of(vec![still], 1000),
            None => crate::job_sprites(source.grf, source.job_names, crate::MONSTER, id).and_then(|sprites| Moves::read(&sprites)),
        };
        let Some(moves) = moves else {
            self.made.insert(Picture::Pose(id, 0).key(side), false);
            return;
        };
        let (frames, pace) = (moves.stills.len(), moves.pace);
        // Smoothing a large monster takes longer than a frame of the game.
        let (send, coming) = channel();
        let moves = std::sync::Arc::new(moves);
        for worker in 0..WORKERS.min(frames) {
            let (moves, send) = (moves.clone(), send.clone());
            std::thread::spawn(move || {
                for frame in (worker..frames).step_by(WORKERS) {
                    if send.send((frame, moves.paint(frame, side as u32))).is_err() {
                        return;
                    }
                }
            });
        }
        self.poses.push(Pose { id, side, frames, pace, done: 0, coming });
    }

    /// The frames that are ready by now.
    fn take_poses(&mut self, source: &Source, icons: &mut HashMap<String, Option<Texture>>) {
        for pose in &mut self.poses {
            while pose.done < pose.frames {
                let (frame, image) = match pose.coming.try_recv() {
                    Ok(made) => made,
                    Err(TryRecvError::Empty) => break,
                    // A frame that never comes: the first one stays.
                    Err(TryRecvError::Disconnected) => {
                        (pose.frames, pose.done) = (1, 1);
                        break;
                    }
                };
                let texture = image.map(|image| source.gpu.texture_hd(&image, image.width() as f32 / pose.side as f32));
                let key = Picture::Pose(pose.id, frame).key(pose.side);
                self.made.insert(key.clone(), texture.is_some());
                icons.insert(key, texture);
                pose.done += 1;
            }
        }
    }

    /// The frame of a monster to show at `now`, in milliseconds: the first until all of them are there.
    pub fn step(&self, id: u16, side: i32, now: u64) -> usize {
        let pose = self.poses.iter().find(|pose| (pose.id, pose.side) == (id, side) && pose.done == pose.frames);
        pose.map_or(0, |pose| (now / pose.pace % pose.frames as u64) as usize)
    }

    /// Whether a figure of this look, facing this way, is there already.
    fn has_figure(&self, look: u32, facing: u8) -> bool {
        let own = format!("{FIGURES}{look}/{facing}/");
        self.made.keys().any(|key| key.starts_with(&own))
    }

    /// The player's stance in this look, read from the data once.
    fn stance(&mut self, look: u32, source: &Source) -> Option<&Stance> {
        if self.stance.as_ref().is_none_or(|(had, _)| *had != look) {
            self.stance = Some((look, self.own_look.as_ref().and_then(|own| Stance::read(source, own))));
        }
        self.stance.as_ref()?.1.as_ref()
    }

    /// The frame of the player's stance to show at `now`, in milliseconds.
    pub fn beat(&self, now: u64) -> usize {
        let stance = self.stance.as_ref().filter(|(look, _)| *look == self.look).and_then(|(_, stance)| stance.as_ref());
        stance.map_or(0, |stance| (now / stance.pace % stance.frames as u64) as usize)
    }

    /// The player's look now: another one is another picture.
    pub fn dress(&mut self, look: Option<&Look>) {
        if look != self.own_look.as_ref() {
            self.own_look = look.cloned();
            self.look += 1;
        }
    }

    pub fn meet(&mut self, id: u32, figure: Figure) {
        self.met.insert(id, figure);
    }

    /// Another session: the server may have given its NPCs other ids.
    pub fn forget(&mut self) {
        self.met.clear();
    }

    pub fn list(&mut self, tables: &NaviTables) {
        self.listed.get_or_insert_with(|| listed(tables));
    }

    /// How the NPC `id` looks: as it was met, else as the tables have one on that very cell, else by a warp's name.
    pub fn figure(&self, id: &str, name: &str, map: &str, cell: Option<[u16; 2]>) -> Figure {
        let met = id.parse().ok().and_then(|id: u32| self.met.get(&id)).copied();
        let listed = || self.listed.as_ref()?.get(&(navigation::map_key(map), cell?)).copied();
        met.filter(|figure| *figure != Figure::Unknown).or_else(listed).unwrap_or(if is_warp(name) { Figure::Warp } else { Figure::Unknown })
    }

    /// Whether the client knows how the NPC looks, for the test driver.
    pub fn counts(&self) -> [usize; 3] {
        [self.made.values().filter(|made| **made).count(), self.made.len(), self.met.len()]
    }
}

/// The names the maps' scripts give a way out.
fn is_warp(name: &str) -> bool {
    let first = name.split(|character: char| !character.is_alphanumeric()).next().unwrap_or_default().to_lowercase();
    matches!(first.as_str(), "exit" | "entrance" | "warp" | "portal")
}

/// How an NPC with sprite `job` looks (`kind` as the map server sends it).
pub fn figure_of(kind: u8, job: u16) -> Figure {
    if job == crate::WARP_JOB || job == 139 {
        Figure::Warp
    } else if crate::hidden_job(job) || crate::drawn_as_player(kind, job) {
        Figure::Unknown
    } else if kind == crate::NPC_MOB_SPRITE {
        Figure::Mob(job)
    } else {
        Figure::Npc(job)
    }
}

fn listed(tables: &NaviTables) -> HashMap<(String, [u16; 2]), Figure> {
    let warps = tables.links.iter().filter(|link| link.kind == 200).map(|link| ((link.map.clone(), link.cell), Figure::Warp));
    let npcs = tables.npcs.iter().map(|npc| ((npc.map.clone(), npc.cell), figure_of(crate::NPC, npc.job)));
    warps.chain(npcs).filter(|(_, figure)| *figure != Figure::Unknown).collect()
}

/// A map's name for players: the game's own, else the navigation's.
pub fn map_title(tables: &NaviTables, map_names: &HashMap<String, String>, map: &str) -> Option<String> {
    map_names.get(&navigation::map_key(map)).or_else(|| tables.maps.get(&navigation::navi_map(tables, map))).cloned()
}

pub fn place(tables: &NaviTables, map_names: &HashMap<String, String>, grf: &Grf, map: &str) -> Place {
    let own = navigation::navi_map(tables, map);
    let known = tables.maps.contains_key(&own);
    let name = map_title(tables, map_names, map).unwrap_or_default();
    // The ground file's own size, which the overview is drawn by; the tables' when there's none.
    let ground = grf.read(&format!("data\\{}.gat", navigation::map_key(map))).ok();
    let bounds = ground.as_ref().and_then(|bytes| bounds(&Floor::of(&Gat::parse(bytes).ok()?)));
    let portals = tables.links.iter().filter(|link| link.kind == 200 && link.map == own);
    let portals = portals.map(|link| Portal { cell: link.cell.map(f32::from), to: navigation::map_key(&link.to) }).collect();
    let size = ground.and_then(|bytes| gat_size(&bytes)).or_else(|| tables.sizes.get(&own).map(|size| size.map(u32::from)));
    Place { name: if name == map { String::new() } else { name }, size, known, bounds, portals }
}

/// A GAT's width and height: after its four letters and its version.
fn gat_size(bytes: &[u8]) -> Option<[u32; 2]> {
    let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let size = [number(6)?, number(10)?];
    (bytes.starts_with(b"GRAT") && size.iter().all(|side| (1..=4096).contains(side))).then_some(size)
}

/// Some maps' pictures are nothing but black.
fn is_blank(image: &RgbaImage) -> bool {
    image.pixels().all(|pixel| pixel[3] == 0 || pixel.0[..3].iter().all(|&channel| channel < 24))
}

/// A map's overview from its ground, for one the data has no picture of: where there's ground to stand on, laid out as
/// the pictures are (the longer side fills it, the other in the middle, cells counting up from the bottom).
fn ground(gat: &Gat) -> Option<RgbaImage> {
    let longest = gat.width.max(gat.height) as i32;
    let start = [gat.width, gat.height].map(|side| (longest - side as i32) / 2);
    let mut whole = RgbaImage::from_pixel(longest as u32, longest as u32, DEEP);
    let mut any = false;
    for y in 0..gat.height as i32 {
        for x in (0..gat.width as i32).filter(|&x| gat.walkable([x, y])) {
            // Lighter at the edges, so rooms show.
            let edge = [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().any(|[dx, dy]| !gat.walkable([x + dx, y + dy]));
            let color = if edge { Rgba([0x8C, 0xB4, 0xDC, 0xFF]) } else { Rgba([0x34, 0x50, 0x74, 0xFF]) };
            whole.put_pixel((start[0] + x) as u32, (longest - 1 - start[1] - y) as u32, color);
            any = true;
        }
    }
    any.then_some(whole)
}

/// A monster the data has as a model, not a sprite (a treasure chest, a guardian): a still of it.
fn model(source: &Source, id: u16) -> Option<RgbaImage> {
    const SIDE: u32 = 480;
    let name = source.job_names.get(&id).filter(|name| crate::props::is_model(name))?;
    crate::props::portrait(source.grf, name, SIDE)
}

fn paint(picture: &Picture, side: i32, source: &Source, me: Option<&Look>) -> Option<RgbaImage> {
    let sprite = |kind: u8, job: u16| crate::job_sprites(source.grf, source.job_names, kind, job)?.still();
    let side = side as u32;
    let image = match picture {
        Picture::Me(_) => SpriteSet::player(source.grf, me?, source.look_tables)?.still()?,
        Picture::Mob(id) => model(source, *id).or_else(|| sprite(crate::MONSTER, *id))?,
        Picture::Npc(job) => sprite(crate::NPC, *job)?,
        Picture::Papered(id) => {
            let path = crate::iteminfo::picture_path(source.items.get(id)?, true);
            return glass::on_paper(&glass::painted_item(source.grf, *id, &path)?, [side, side]);
        }
        Picture::Plan(map) => return plan(&Gat::parse(&source.grf.read(&format!("data\\{map}.gat")).ok()?).ok()?, minimap(source.grf, map).as_ref()),
        // Its own `Stance` or `Moves` paints it.
        Picture::Figure(..) | Picture::Pose(..) => return None,
        Picture::Stat(n) => return stat(side, usize::from(*n)),
        Picture::Radar(shares) => return Some(glass::radar(side, shares.map(|share| f32::from(share) / 200.0))),
        Picture::Globe(map) => return globe(source.grf, map, side),
        Picture::Ring(percent) => return Some(ring(side, *percent)),
        Picture::Title(_, words, rgb) => return Some(title(source.font, words, side as i32, *rgb)),
        Picture::Banner(map) => return Some(banner(&overview(source.grf, map)?)),
        Picture::Map(map) => {
            let whole = overview(source.grf, map)?;
            return glass::fit_picture(&whole, side, side, f32::MAX);
        }
    };
    glass::fit_picture(&image, side, side, MOST)
}

/// The skin's picture `n` of `ART_NAMES` over a light of its colour, which fades out by the edge.
fn stat(side: u32, n: usize) -> Option<RgbaImage> {
    const LIGHTS: [u32; 15] =
        [0xFF6A32, 0x5CC8FF, 0x4CE07C, 0x8C78FF, 0xFFBE48, 0xF086DC, 0xFF6A32, 0xB45CFF, 0x9CC0E8, 0x8478FF, 0xFFBE48, 0x7CDCF4, 0xFF4848, 0x3CA8FF, 0xF0C860];
    let [_, r, g, b] = LIGHTS.get(n)?.to_be_bytes();
    let art = glass::fit_picture(&glass::stat_art(super::home::ART_NAMES.get(n)?)?, side * 9 / 10, side * 9 / 10, f32::MAX)?;
    Some(lit(&art, [r, g, b]))
}

/// `art` over a light a little larger, which fades out by the edge.
fn lit(art: &RgbaImage, [r, g, b]: [u8; 3]) -> RgbaImage {
    let whole = art.width() * 10 / 9;
    let half = whole as f32 * 0.5;
    let mut paper = RgbaImage::from_fn(whole, whole, |x, y| {
        let far = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half) / half;
        image::Rgba([r, g, b, (165.0 * (1.0 - far).max(0.0).powf(1.25)) as u8])
    });
    let edge = i64::from((whole - art.width()) / 2);
    image::imageops::overlay(&mut paper, art, edge, edge);
    paper
}

/// A unit's picture cut to what's seen of it: some headgear bring a lot of empty paper.
fn cropped((image, [x, y]): Still) -> Option<Still> {
    let seen = || image.enumerate_pixels().filter(|(.., pixel)| pixel[3] > 8);
    let (left, right) = (seen().map(|(x, ..)| x).min()?, seen().map(|(x, ..)| x).max()? + 1);
    let (top, bottom) = (seen().map(|(_, y, _)| y).min()?, seen().map(|(_, y, _)| y).max()? + 1);
    let cut = image::imageops::crop_imm(&image, left, top, right - left, bottom - top).to_image();
    Some((cut, [x - left as f32, y - top as f32]))
}

/// A monster whose frames are being made at `side` px, or are.
struct Pose {
    id: u16,
    side: i32,
    frames: usize,
    pace: u64,
    done: usize,
    coming: Receiver<(usize, Option<RgbaImage>)>,
}

/// A monster standing; one that stands without a move walks on the spot.
struct Moves {
    /// Each on paper of one size, so it neither jumps nor changes its size from one to the next.
    stills: Vec<RgbaImage>,
    /// Milliseconds to a frame.
    pace: u64,
}

impl Moves {
    fn read(sprites: &SpriteSet) -> Option<Self> {
        let action = |action: usize| {
            let frames = sprites.frames(action * 8);
            let pace = sprites.action_ms(action, 0).filter(|_| frames > 0)? / frames as f32;
            let still = |frame: usize| sprites.still_at(action * 8, Timing::Loop((frame as f32 + 0.5) * pace)).and_then(cropped);
            Self::of((0..frames.min(POSE_FRAMES)).filter_map(still).collect(), (pace as u64).max(40))
        };
        let standing = action(crate::actor::IDLE);
        if standing.as_ref().is_some_and(Self::moves) {
            return standing;
        }
        action(crate::actor::WALK).filter(Self::moves).or(standing)
    }

    fn of(stills: Vec<Still>, pace: u64) -> Option<Self> {
        let edge = |far: bool, axis: usize| {
            let sides = stills.iter().map(|(image, at)| if far { [image.width(), image.height()][axis] as f32 - at[axis] } else { at[axis] });
            sides.reduce(f32::max)
        };
        let [left, top] = [edge(false, 0)?, edge(false, 1)?];
        let size = [left + edge(true, 0)?, top + edge(true, 1)?].map(|side| (side.ceil() as u32).clamp(1, 2048));
        let stills = stills.iter().map(|(image, [x, y])| {
            let mut paper = RgbaImage::new(size[0], size[1]);
            image::imageops::overlay(&mut paper, image, (left - x).round() as i64, (top - y).round() as i64);
            paper
        });
        Some(Self { stills: stills.collect(), pace })
    }

    fn moves(&self) -> bool {
        self.stills.iter().any(|still| *still != self.stills[0])
    }

    /// A frame at twice `side` px, its edges smooth, at the middle of the bottom.
    fn paint(&self, frame: usize, side: u32) -> Option<RgbaImage> {
        let still = self.stills.get(frame)?;
        let whole = side * 2;
        let [w, h] = [still.width(), still.height()].map(|side| side as f32);
        let scale = (whole as f32 / w).min(whole as f32 / h).min(MOST_POSED * 2.0);
        // One that's shown no larger than it was drawn has no stairs to smooth, and is the slowest to.
        let larger = scale > 2.0;
        let mut own = match larger {
            true if still.width() * still.height() <= SMALL => render::sharpen_4x(still),
            true => render::upscale_pixel_art_4x(still),
            false => still.clone(),
        };
        // By its cover, or the nothing round it would darken its edges.
        for pixel in own.pixels_mut() {
            let cover = u16::from(pixel[3]);
            for channel in &mut pixel.0[..3] {
                *channel = (u16::from(*channel) * cover / 255) as u8;
            }
        }
        let [w, h] = [w, h].map(|side| ((side * scale).round() as u32).clamp(1, whole));
        if larger {
            // What stairs are left, less than a pixel of the sprite deep.
            own = image::imageops::blur(&own, 0.75);
        }
        let mut own = image::imageops::resize(&own, w, h, image::imageops::FilterType::CatmullRom);
        for pixel in own.pixels_mut() {
            let cover = u16::from(pixel[3]).max(1);
            for channel in &mut pixel.0[..3] {
                *channel = (u16::from(*channel) * 255 / cover).min(255) as u8;
            }
        }
        let mut paper = RgbaImage::new(whole, whole);
        image::imageops::replace(&mut paper, &own, i64::from((whole - w) / 2), i64::from(whole - h));
        Some(paper)
    }
}

/// A player on their guard, as the game has them between two blows: the one pose of theirs that breathes.
struct Stance {
    sprites: SpriteSet,
    action: usize,
    frames: usize,
    /// Milliseconds to a frame.
    pace: u64,
    /// How far the player goes from where they stand: to a side, up and down, whichever way they face.
    reach: [f32; 3],
}

impl Stance {
    /// As the Equipment window dresses them: no weapon or shield, which would make the player small beside them.
    fn read(source: &Source, look: &Look) -> Option<Self> {
        let sprites = SpriteSet::player(source.grf, &Look { weapon: 0, shield: 0, ..look.clone() }, source.look_tables)?;
        let length = |action: usize| (sprites.frames(action * 8), sprites.action_ms(action, 0).unwrap_or(0.0));
        let (action, frames, pace) = match length(crate::actor::READY) {
            (frames, ms) if frames > 0 && ms >= frames as f32 => (crate::actor::READY, frames, (ms / frames as f32) as u64),
            _ => (crate::actor::IDLE, 1, 1000),
        };
        let mut own = Self { sprites, action, frames, pace, reach: [1.0; 3] };
        for (way, frame) in (0..8).flat_map(|way| (0..frames).map(move |frame| (way, frame))) {
            let Some((image, [x, y])) = own.still(way, frame) else { continue };
            let [side, up, down] = own.reach;
            own.reach = [side.max(x).max(image.width() as f32 - x), up.max(y), if way == 0 { down.max(image.height() as f32 - y) } else { down }];
        }
        // Some headgear hide a piece far under the feet in a few of the ways: the front tells how far the player goes.
        own.reach[2] = own.reach[2].min(34.0);
        Some(own)
    }

    fn still(&self, facing: u8, frame: usize) -> Option<Still> {
        let moment = Timing::Loop((frame as f32 + 0.5) * self.pace as f32);
        self.sprites.still_at(self.action * 8 + usize::from(facing % 8), moment).and_then(cropped)
    }

    /// The scale is one for every way and frame, so turning and breathing neither move nor resize the player.
    fn paint(&self, facing: u8, frame: usize, side: u32) -> Option<RgbaImage> {
        let box_side = side as f32;
        let [across, up, down] = self.reach;
        let scale = MOST.min(box_side * FEET[0] / across).min(box_side * FEET[1] / up).min(box_side * (1.0 - FEET[1]) / down);
        let (image, stands) = self.still(facing, frame)?;
        let size = [image.width(), image.height()].map(|side| (side as f32 * scale).ceil().max(1.0) as u32);
        let fitted = glass::fit_picture(&image, size[0], size[1], scale)?;
        let hd = fitted.width() as f32 / size[0] as f32;
        let at = |feet: f32, stands: f32| ((box_side * feet - stands * scale) * hd).round() as i64;
        let whole_side = (box_side * hd) as u32;
        let mut whole = RgbaImage::new(whole_side, whole_side);
        image::imageops::overlay(&mut whole, &fitted, at(FEET[0], stands[0]), at(FEET[1], stands[1]));
        Some(whole)
    }
}

/// A map's overview in a gold ring, blue in the dark: what can't be walked on goes under, pale paper too.
fn globe(grf: &Grf, map: &str, side: u32) -> Option<RgbaImage> {
    let mut image = glass::fit_picture(&overview(grf, map)?, side, side, f32::MAX)?;
    let gat = grf.read(&format!("data\\{map}.gat")).ok().and_then(|bytes| Gat::parse(&bytes).ok());
    let whole = image.width() as f32;
    for (px, py, pixel) in image.enumerate_pixels_mut() {
        let [x, y] = [px, py].map(|at| (at as f32 + 0.5) / whole);
        // Laid out as `ground` does.
        let floor = gat.as_ref().is_none_or(|gat| {
            let longest = gat.width.max(gat.height) as f32;
            let start = [gat.width, gat.height].map(|side| (longest - side as f32) / 2.0);
            gat.walkable([(x * longest - start[0]).floor() as i32, ((1.0 - y) * longest - start[1]).floor() as i32])
        });
        let light = pixel.0[..3].iter().map(|&channel| f32::from(channel)).sum::<f32>() / 765.0;
        let (from, to, light) = if floor { ([34.0, 74.0, 116.0], [176.0, 226.0, 250.0], light) } else { ([8.0, 16.0, 30.0], [30.0, 48.0, 74.0], light * 0.5) };
        let mut ink = [0, 1, 2].map(|n| from[n] + (to[n] - from[n]) * light);
        let far = (x - 0.5).hypot(y - 0.5) * whole;
        let rim = (far - (whole * 0.5 - 4.0) + 0.5).clamp(0.0, 1.0);
        for (ink, gold) in ink.iter_mut().zip([221.0, 180.0, 104.0]) {
            *ink += (gold - *ink) * rim;
        }
        let cover = (whole * 0.5 - far).clamp(0.0, 1.0);
        *pixel = Rgba([ink[0] as u8, ink[1] as u8, ink[2] as u8, (cover * 255.0) as u8]);
    }
    Some(image)
}

/// The data's own overview, unless it's nothing but black.
fn minimap(grf: &Grf, map: &str) -> Option<RgbaImage> {
    render::load_image(grf, &format!("{UI}map\\{map}.bmp")).ok().filter(|image| !is_blank(image))
}

/// A map's floor in ice blue on nothing: lit by its overview, bright along its walls, with light around it.
fn plan(gat: &Gat, minimap: Option<&RgbaImage>) -> Option<RgbaImage> {
    let ground = Floor::of(gat);
    let bounds = bounds(&ground)?;
    let [across, up] = ground.size;
    // How much floor there is in the square of each cell and those before it, to tell quickly how near the floor is.
    let mut sums = vec![0u32; ((across + 1) * (up + 1)) as usize];
    let at = |x: i32, y: i32| (y * (across + 1) + x) as usize;
    for y in 0..up {
        for x in 0..across {
            sums[at(x + 1, y + 1)] = sums[at(x, y + 1)] + sums[at(x + 1, y)] - sums[at(x, y)] + u32::from(ground.has([x, y]));
        }
    }
    let near = |x: i32, y: i32, reach: i32| {
        let [x0, x1] = [x - reach, x + reach + 1].map(|x| x.clamp(0, across));
        let [y0, y1] = [y - reach, y + reach + 1].map(|y| y.clamp(0, up));
        (sums[at(x1, y1)] + sums[at(x0, y0)] - sums[at(x0, y1)] - sums[at(x1, y0)]) as f32 / ((2 * reach + 1).pow(2)) as f32
    };
    let floor = |x: i32, y: i32| f32::from(u8::from(ground.has([x, y])));
    let step = 0.5 / plan_scale(bounds);
    let middle = [0, 1].map(|axis| (bounds[0][axis] + bounds[1][axis]) * 0.5);
    Some(RgbaImage::from_fn(PLAN[0] as u32 * 2, PLAN[1] as u32 * 2, |px, py| {
        // The cell under the pixel, and how much of the floor is there, softly between cells.
        let x = middle[0] + (px as f32 + 0.5 - PLAN[0] as f32) * step;
        let y = middle[1] - (py as f32 + 0.5 - PLAN[1] as f32) * step;
        let (x0, y0) = ((x - 0.5).floor(), (y - 0.5).floor());
        let (fx, fy) = (x - 0.5 - x0, y - 0.5 - y0);
        let (cx, cy) = (x0 as i32, y0 as i32);
        let row = |y: i32| floor(cx, y) * (1.0 - fx) + floor(cx + 1, y) * fx;
        let inside = row(cy) * (1.0 - fy) + row(cy + 1) * fy;
        let (own_x, own_y) = (x.floor() as i32, y.floor() as i32);
        // A pixel's share of a cell decides how sharp the edge is.
        let solid = ((inside - 0.5) / step.clamp(0.25, 1.0) + 0.5).clamp(0.0, 1.0);
        let light = minimap.map_or(0.4, |image| {
            let share = crate::minimap::share([own_x, own_y], [gat.width as u32, gat.height as u32]);
            let [px, py] = [share[0] * image.width() as f32, share[1] * image.height() as f32].map(|at| at.max(0.0) as u32);
            let Rgba([r, g, b, _]) = *image.get_pixel(px.min(image.width() - 1), py.min(image.height() - 1));
            (f32::from(r) * 0.3 + f32::from(g) * 0.55 + f32::from(b) * 0.15) / 255.0
        });
        let wall = 1.0 - ((near(own_x, own_y, 1) - 0.55) * 2.2).clamp(0.0, 1.0);
        let mix = |from: [f32; 3], to: [f32; 3], share: f32| [0, 1, 2].map(|n| from[n] + (to[n] - from[n]) * share);
        let lit = mix([26.0, 62.0, 104.0], [132.0, 206.0, 246.0], light.powf(1.2));
        let ink = mix(lit, [186.0, 236.0, 255.0], wall * 0.8);
        let glow = (near(own_x, own_y, 3) * 0.55).min(0.4);
        let alpha = solid * 0.92 + (1.0 - solid) * glow;
        let ink = mix([64.0, 156.0, 232.0], ink, solid / alpha.max(0.01) * 0.92);
        Rgba([ink[0] as u8, ink[1] as u8, ink[2] as u8, (alpha * 255.0) as u8])
    }))
}

/// A dark ring, its first `percent` from the top in gold.
fn ring(side: u32, percent: u8) -> RgbaImage {
    let middle = side as f32;
    let filled = f32::from(percent) / 100.0;
    RgbaImage::from_fn(side * 2, side * 2, |px, py| {
        let (x, y) = (px as f32 + 0.5 - middle, py as f32 + 0.5 - middle);
        let cover = (5.5 - (x.hypot(y) - middle + 7.0).abs()).clamp(0.0, 1.0);
        let along = (x.atan2(-y) / std::f32::consts::TAU).rem_euclid(1.0);
        let [r, g, b] = if along < filled { [0xF4, 0xC8, 0x6C] } else { [0x34, 0x4C, 0x70] };
        Rgba([r, g, b, (cover * 255.0) as u8])
    })
}

/// A map's overview on a solid ground, so its empty edges stay and a cell keeps its place.
pub fn overview(grf: &Grf, map: &str) -> Option<RgbaImage> {
    let image = minimap(grf, map).or_else(|| ground(&Gat::parse(&grf.read(&format!("data\\{map}.gat")).ok()?).ok()?))?;
    let mut whole = RgbaImage::from_pixel(image.width(), image.height(), DEEP);
    image::imageops::overlay(&mut whole, &image, 0, 0);
    Some(whole)
}

/// The banner's size on screen.
pub const BANNER: [i32; 2] = [260, 72];

/// The middle of a map's overview across the banner, dimmed, gone at its left.
fn banner(map: &RgbaImage) -> RgbaImage {
    let [w, h] = BANNER.map(|side| side as u32 * 2);
    let step = map.width() as f32 / w as f32;
    let top = (map.height() as f32 - h as f32 * step).max(0.0) * 0.5;
    RgbaImage::from_fn(w, h, |x, y| {
        let at = [(x as f32 * step) as u32, (top + y as f32 * step) as u32];
        let Rgba([r, g, b, _]) = *map.get_pixel(at[0].min(map.width() - 1), at[1].min(map.height() - 1));
        let along = x as f32 / w as f32;
        let edge = (y.min(h - 1 - y) as f32 / 12.0).min((w - 1 - x) as f32 / 12.0).min(1.0);
        Rgba([r, g, b, (150.0 * along.powf(1.3) * edge) as u8])
    })
}

/// How tall the box of words `size` px is.
pub fn title_height(size: i32) -> i32 {
    size * 13 / 9
}

pub fn title_width(font: &Font, words: &str, size: i32) -> i32 {
    (font.ui_bold_width(words) * size as f32 / rustnarok_client::text::SIZE).ceil() as i32 + 1
}

pub fn title(font: &Font, words: &str, size: i32, rgb: u32) -> RgbaImage {
    let mut whole = RgbaImage::new(title_width(font, words, size) as u32 * 2, title_height(size) as u32 * 2);
    let [_, r, g, b] = rgb.to_be_bytes();
    for (color, down) in [(glass::SHADOW, 2), ([r, g, b], 0)] {
        let line = font.render_ui_bold(words, color, size as f32 * 2.0);
        let top = (i64::from(whole.height()) - i64::from(line.height())) / 2;
        image::imageops::overlay(&mut whole, &line, down, top + down);
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    use rustnarok_client::lua::{NaviLink, NaviNpc};

    #[test]
    fn an_npc_looks_as_met_or_as_listed_on_its_cell() {
        let npc = |cell, job| NaviNpc { map: "prontera".into(), name: "Kafra".into(), cell, job };
        let link = NaviLink { id: 1, map: "prontera".into(), kind: 200, name: "out".into(), cell: [22, 203], to: "x".into(), to_cell: [1, 1] };
        let tables = NaviTables { npcs: vec![npc([10, 20], 117), npc([11, 20], 111)], links: vec![link], ..NaviTables::default() };
        let mut gallery = Gallery::default();
        gallery.list(&tables);
        assert_eq!(gallery.figure("5", "Kafra", "prontera", Some([10, 20])), Figure::Npc(117));
        // Never by the name alone: another cell, or one nobody can see.
        assert_eq!(gallery.figure("5", "Kafra", "prontera", Some([12, 20])), Figure::Unknown);
        assert_eq!(gallery.figure("5", "Kafra", "prontera", Some([11, 20])), Figure::Unknown);
        assert_eq!(gallery.figure("5", "Guard", "prontera", Some([22, 203])), Figure::Warp);
        assert_eq!(gallery.figure("5", "Exit", "airplane", None), Figure::Warp);
        assert_eq!(gallery.figure("5", "Exiled One", "airplane", None), Figure::Unknown);
        gallery.meet(5, figure_of(crate::NPC_MOB_SPRITE, 1002));
        assert_eq!(gallery.figure("5", "Kafra", "prontera", Some([10, 20])), Figure::Mob(1002));
        gallery.forget();
        assert_eq!(gallery.figure("5", "Kafra", "prontera", Some([10, 20])), Figure::Npc(117));
    }

    #[test]
    fn a_monsters_frames_share_one_paper() {
        let still = |w, h, at| (RgbaImage::from_pixel(w, h, Rgba([200, 40, 40, 255])), at);
        // The second one leans to the right and stretches up, on the same feet.
        let moves = Moves::of(vec![still(10, 10, [5.0, 10.0]), still(14, 16, [5.0, 16.0])], 100).unwrap();
        assert_eq!(moves.stills.iter().map(RgbaImage::dimensions).collect::<Vec<_>>(), [(14, 16); 2]);
        assert!(moves.moves() && !Moves::of(vec![still(4, 4, [2.0, 4.0]), still(4, 4, [2.0, 4.0])], 100).unwrap().moves());
        let [first, second] = [0, 1].map(|frame| moves.paint(frame, 50).unwrap());
        assert_eq!((first.dimensions(), second.dimensions()), ((100, 100), (100, 100)));
        // Both stand on the bottom, and only the second one reaches the top of what they share.
        let covers = |image: &RgbaImage, y| image.rows().nth(y).unwrap().any(|pixel| pixel[3] > 200);
        assert!(covers(&first, 98) && covers(&second, 98) && !covers(&first, 40) && covers(&second, 40));
        // No dark rim where it ends.
        assert!(first.pixels().filter(|pixel| pixel[3] > 60).all(|pixel| pixel[0] > 180));
    }

    #[test]
    fn a_picture_is_asked_for_once() {
        let gallery = Gallery::default();
        let poring = Picture::Mob(1002);
        assert_eq!((gallery.ready(&poring, 28), gallery.ready(&poring, 28), gallery.ready(&poring, 72)), (None, None, None));
        assert_eq!(gallery.wanted.borrow().len(), 2);
    }

    #[test]
    fn a_map_without_a_picture_is_drawn_from_its_ground() {
        // Three cells wide and one tall, the last one blocked.
        let cells = [0, 0, 1].map(|kind| ([0.0; 4], kind)).to_vec();
        let image = ground(&Gat { width: 3, height: 1, cells }).unwrap();
        let lit: Vec<[u32; 2]> = image.enumerate_pixels().filter(|(.., pixel)| **pixel != DEEP).map(|(x, y, _)| [x, y]).collect();
        assert_eq!((image.dimensions(), lit), ((3, 3), vec![[0, 1], [1, 1]]));
        assert!(ground(&Gat { width: 1, height: 1, cells: vec![([0.0; 4], 1)] }).is_none());
    }

    #[test]
    fn a_floor_fills_its_plan() {
        // A floor of 100 by 20 cells in the corner of a larger map.
        let cells = (0..200 * 200).map(|n| ([0.0; 4], u8::from((n % 200 >= 100 || n / 200 >= 20) && n % 200 != 199))).collect();
        let gat = Gat { width: 200, height: 200, cells };
        // The line along its right edge is no floor.
        let own = bounds(&Floor::of(&gat)).unwrap();
        assert_eq!(own, [[-5.0, -5.0], [105.0, 25.0]]);
        assert_eq!((plan_at(own, [50.0, 10.0]), plan_at(own, [-5.0, 10.0])[0]), ([303.0, 231.0], 0.0));
        let image = plan(&gat, None).unwrap();
        let alpha = |cell| {
            let [x, y] = plan_at(own, cell);
            image.get_pixel(x as u32 * 2, y as u32 * 2)[3]
        };
        assert!(alpha([50.0, 10.0]) > 220 && alpha([50.0, 24.5]) < 60 && alpha([99.0, 1.0]) > 200);
        assert!(bounds(&Floor::of(&Gat { width: 1, height: 1, cells: vec![([0.0; 4], 1)] })).is_none());
        assert_eq!((ring(54, 50).get_pixel(107 - 6, 54)[0], ring(54, 50).get_pixel(6, 54)[0]), (0xF4, 0x34));
    }

    #[test]
    fn reads_a_ground_files_size() {
        let mut bytes = b"GRAT\x01\x02".to_vec();
        bytes.extend([200u32, 120].iter().flat_map(|side| side.to_le_bytes()));
        assert_eq!(gat_size(&bytes), Some([200, 120]));
        assert_eq!((gat_size(&bytes[..12]), gat_size(b"nothing at all here")), (None, None));
    }
}
