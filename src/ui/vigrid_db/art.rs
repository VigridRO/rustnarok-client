//! The Database's pictures: a monster's or an NPC's sprite, a map's overview, an item's illustration. Each is made
//! once, the first time a row that shows it is on screen, and a few a frame, so scrolling stays smooth.

use std::cell::RefCell;
use std::collections::HashMap;

use image::{Rgba, RgbaImage};
use rustnarok_client::grf::Grf;
use rustnarok_client::lua::{ItemInfo, NaviTables};
use rustnarok_client::map::Gat;
use rustnarok_client::text::Font;

use crate::render::{self, Gpu, Texture};
use crate::{UI, glass, navigation};

/// How many pictures a frame makes at most.
const A_FRAME: usize = 3;
/// How many times its size a small sprite is drawn at most.
const MOST: f32 = 2.0;
/// A map's sea of nothing.
const DEEP: Rgba<u8> = Rgba([0x08, 0x10, 0x1E, 0xFF]);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Picture {
    Mob(u16),
    Npc(u16),
    Map(String),
    Item(u32),
    /// An entry's name in large letters: the font and the words.
    Title(String, String),
}

impl Picture {
    /// Its key among the game's loaded images, at `side` px.
    pub fn key(&self, side: i32) -> String {
        match self {
            Self::Mob(id) => format!("vigrid_db/mob/{id}/{side}"),
            Self::Npc(job) => format!("vigrid_db/npc/{job}/{side}"),
            Self::Map(map) => format!("vigrid_db/map/{map}/{side}"),
            Self::Item(id) => format!("vigrid_db/item/{id}/{side}"),
            Self::Title(font, words) => format!("vigrid_db/title/{font}/{side}/{words}"),
        }
    }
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
}

/// What the pictures are made from.
pub struct Source<'a> {
    pub gpu: &'a Gpu,
    pub grf: &'a Grf,
    pub items: &'a HashMap<u32, ItemInfo>,
    pub job_names: &'a HashMap<u16, String>,
    pub font: &'a Font,
}

#[derive(Default)]
pub struct Gallery {
    /// Whether each picture asked for could be made.
    made: HashMap<String, bool>,
    /// Those on screen that aren't made yet.
    wanted: RefCell<Vec<(Picture, i32)>>,
    /// The NPCs met in the world: how each looks, by its id.
    met: HashMap<u32, Figure>,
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
        for (picture, side) in self.wanted.take().into_iter().take(A_FRAME) {
            let texture = paint(&picture, side, source).map(|image| source.gpu.texture_hd(&image, image.width() as f32 / side as f32));
            self.made.insert(picture.key(side), texture.is_some());
            icons.insert(picture.key(side), texture);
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

pub fn place(tables: &NaviTables, map_names: &HashMap<String, String>, grf: &Grf, map: &str) -> Place {
    let own = navigation::navi_map(tables, map);
    let known = tables.maps.contains_key(&own);
    let name = map_names.get(&navigation::map_key(map)).or_else(|| tables.maps.get(&own)).cloned().unwrap_or_default();
    // The ground file's own size, which the overview is drawn by; the tables' when there's none.
    let ground = grf.read(&format!("data\\{}.gat", navigation::map_key(map))).ok().and_then(|bytes| gat_size(&bytes));
    let size = ground.or_else(|| tables.sizes.get(&own).map(|size| size.map(u32::from)));
    Place { name: if name == map { String::new() } else { name }, size, known }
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

fn paint(picture: &Picture, side: i32, source: &Source) -> Option<RgbaImage> {
    let sprite = |kind: u8, job: u16| crate::job_sprites(source.grf, source.job_names, kind, job)?.still();
    let side = side as u32;
    let image = match picture {
        Picture::Mob(id) => sprite(crate::MONSTER, *id)?,
        Picture::Npc(job) => sprite(crate::NPC, *job)?,
        Picture::Item(id) => {
            let drawn = || {
                let path = crate::iteminfo::picture_path(source.items.get(id)?, true);
                render::load_image(source.grf, &path).ok().map(crate::item_card::picture_on_dark)
            };
            glass::item_art(*id).or_else(drawn)?
        }
        Picture::Title(_, words) => return Some(title(source.font, words)),
        Picture::Map(map) => {
            let drawn = render::load_image(source.grf, &format!("{UI}map\\{map}.bmp")).ok().filter(|image| !is_blank(image));
            let image = drawn.or_else(|| ground(&Gat::parse(&source.grf.read(&format!("data\\{map}.gat")).ok()?).ok()?))?;
            // On a solid ground, so its empty edges stay and a cell keeps its place.
            let mut whole = RgbaImage::from_pixel(image.width(), image.height(), DEEP);
            image::imageops::overlay(&mut whole, &image, 0, 0);
            return glass::fit_picture(&whole, side, side, f32::MAX);
        }
    };
    glass::fit_picture(&image, side, side, MOST)
}

/// A title's box: `TITLE_H` tall, its letters `TITLE` px. Made at twice that.
pub const TITLE: i32 = 18;
pub const TITLE_H: i32 = 26;

pub fn title_width(font: &Font, words: &str) -> i32 {
    (font.ui_bold_width(words) * TITLE as f32 / rustnarok_client::text::SIZE).ceil() as i32 + 1
}

fn title(font: &Font, words: &str) -> RgbaImage {
    let mut whole = RgbaImage::new(title_width(font, words) as u32 * 2, TITLE_H as u32 * 2);
    for (color, down) in [(glass::SHADOW, 2), (glass::TEXT, 0)] {
        let line = font.render_ui_bold(words, color, TITLE as f32 * 2.0);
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
    fn reads_a_ground_files_size() {
        let mut bytes = b"GRAT\x01\x02".to_vec();
        bytes.extend([200u32, 120].iter().flat_map(|side| side.to_le_bytes()));
        assert_eq!(gat_size(&bytes), Some([200, 120]));
        assert_eq!((gat_size(&bytes[..12]), gat_size(b"nothing at all here")), (None, None));
    }
}
