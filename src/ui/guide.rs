//! The Adventure Guide (its button in the menu): the data's quests, monsters, dungeons and gear by the level they're
//! for. A row opens its page in the Tip Box or its item, and GO takes the player there. It has the Glass look whatever
//! the skin.

use std::collections::HashMap;
use std::rc::Rc;

use crate::render::Texture;
use rustnarok_client::lua::guide::{Entry, Section, Subject, Tip};
use rustnarok_client::lua::{ItemInfo, NaviTables};
use rustnarok_client::text::Font;

use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, shadowed};
use crate::links::{self, Target};
use crate::tipbox::{self, Flow};
use crate::window::{Chrome, Frame, ScrollBar, Thumb, TitleHit};
use crate::{Layer, contains, npc_say, offset};

pub const SIZE: [f32; 2] = [780.0, 500.0];
pub const HOME: [f32; 2] = [122.0, 100.0];
const TITLE: &str = "ADVENTURE GUIDE";
const TAB: [f32; 4] = [14.0, 46.0, 120.0, 24.0];
const TAB_PITCH: f32 = 126.4;
/// What the open part is for, under the tabs.
const ABOUT: [f32; 2] = [16.0, 78.0];
/// A part's lists, down the left; without more than one the rows take their place too.
const LIST: [f32; 4] = [14.0, 100.0, 160.0, 386.0];
const LIST_ROW: f32 = 17.0;
const TOP: f32 = 100.0;
const RIGHT: f32 = 766.0;
const ROW: f32 = 48.0;
const SHOWN: usize = 8;
const GO: [f32; 2] = [46.0, 24.0];
/// Enough for anyone: the data's word for no upper level.
const NO_MOST: u16 = 999;
/// Rows for the player's level.
const FITS: [u8; 3] = [0x7C, 0xE8, 0x9A];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    List(i64),
    Window,
}

/// A row as shown: its name, the levels it's for, what its name opens, the place GO leads to, and its second line.
struct Row {
    name: String,
    levels: [u16; 2],
    opens: Option<Target>,
    icon: Option<String>,
    place: Option<Target>,
    second: Vec<([u8; 3], String, Option<Target>)>,
}

/// What names the guide's rows.
pub struct Names<'a> {
    pub tips: &'a HashMap<u32, Tip>,
    pub items: &'a HashMap<u32, ItemInfo>,
    pub navi: &'a NaviTables,
}

pub struct Window {
    pub frame: Frame,
    /// None until the first frame it shows on.
    guide: Option<Rc<Vec<Section>>>,
    tab: usize,
    list: i64,
    /// The part and the list the rows were made for.
    made: Option<(usize, i64)>,
    rows: Vec<Row>,
    first: usize,
    thumb: Thumb,
}

impl Window {
    pub fn new(place: [f32; 2]) -> Self {
        let mut frame = Frame::new(place, SIZE[0]);
        frame.open = true;
        Self { frame, guide: None, tab: 0, list: 0, made: None, rows: Vec::new(), first: 0, thumb: Thumb::default() }
    }

    /// Before each frame: takes the lists the first time, and makes the rows when another list is picked.
    pub fn refresh(&mut self, guide: &Rc<Vec<Section>>, names: &Names) {
        let guide = self.guide.get_or_insert_with(|| guide.clone());
        if self.made == Some((self.tab, self.list)) {
            return;
        }
        (self.made, self.first) = (Some((self.tab, self.list)), 0);
        let Some(section) = guide.get(self.tab) else { return };
        // Each monster's place is the map with the most of it.
        let mut homes: HashMap<String, &rustnarok_client::lua::NaviMonster> = HashMap::new();
        if section.entries.iter().any(|entry| matches!(entry.subject, Subject::Monster(_))) {
            for monster in &names.navi.monsters {
                let home = homes.entry(monster.sprite.to_lowercase()).or_insert(monster);
                if monster.spawns > home.spawns {
                    *home = monster;
                }
            }
        }
        let shown = section.entries.iter().filter(|entry| section.lists.len() < 2 || entry.list == self.list);
        self.rows = shown.map(|entry| row(entry, names, &homes)).collect();
    }

    fn section(&self) -> Option<&Section> {
        self.guide.as_ref()?.get(self.tab)
    }

    fn lists(&self) -> &[(i64, String)] {
        self.section().map_or(&[], |section| if section.lists.len() < 2 { &[] } else { &section.lists })
    }

    fn left(&self) -> f32 {
        if self.lists().is_empty() { LIST[0] } else { LIST[0] + LIST[2] + 10.0 }
    }

    fn bar(&self) -> ScrollBar {
        let at = self.frame.at([RIGHT - ScrollBar::WIDTH + 3.0, TOP]);
        ScrollBar { at, height: ROW * SHOWN as f32, shown: SHOWN, rows: self.rows.len(), first: self.first, size: ScrollBar::WIDTH }
    }

    fn list_corner(n: usize) -> [f32; 2] {
        [LIST[0], LIST[1] + 5.0 + n as f32 * LIST_ROW]
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(hit) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(hit));
        }
        let tabs = self.guide.as_ref().map_or(0, |guide| guide.len());
        if let Some(tab) = (0..tabs).find(|&tab| contains(tab_corner(tab), [TAB[2], TAB[3]], local)) {
            return Some(Hit::Tab(tab));
        }
        let list = self.lists().iter().enumerate().find(|&(n, _)| contains(Self::list_corner(n), [LIST[2], LIST_ROW], local));
        Some(list.map_or(Hit::Window, |(_, &(list, _))| Hit::List(list)))
    }

    /// A click inside; its close button is the game's to answer, and its links the link code's.
    pub fn click(&mut self, hit: Hit) {
        match hit {
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Tab(tab) => {
                self.tab = tab;
                self.list = self.section().and_then(|section| section.lists.first()).map_or(0, |&(list, _)| list);
            }
            Hit::List(list) => self.list = list,
            Hit::Window => {}
        }
    }

    pub fn wheel(&mut self, notches: i32) {
        self.first = (self.first as i64 + i64::from(notches)).clamp(0, self.bar().range() as i64) as usize;
    }

    /// A press on the scroll bar; whether it was on it.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        if self.frame.minimized {
            return false;
        }
        let first = self.bar().press(cursor, &mut self.thumb);
        self.first = first.unwrap_or(self.first);
        first.is_some()
    }

    pub fn drag_thumb(&mut self, y: f32) {
        self.first = self.thumb.first(y).unwrap_or(self.first);
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumb.stop()
    }

    fn shown(&self) -> impl Iterator<Item = (&Row, [f32; 2])> {
        let left = self.left();
        self.rows.iter().skip(self.first).take(SHOWN).enumerate().map(move |(n, row)| (row, [left, TOP + n as f32 * ROW]))
    }

    /// The pictures the rows that show need.
    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let shown = self.shown().flat_map(|(row, _)| row.icon.clone().into_iter().chain(tipbox::pictures(row.second.iter(), items)));
        shown.collect()
    }

    /// For the test driver: the part and list open, and the names of the rows that show.
    pub fn state(&self) -> (usize, i64, usize, Vec<&str>) {
        (self.tab, self.list, self.rows.len(), self.shown().map(|(row, _)| row.name.as_str()).collect())
    }

    /// For the test driver: `guide_tab:<n>`, `guide_list:<n>` and the scroll bar's thumb.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if self.frame.minimized {
            return Vec::new();
        }
        let placed = |corner: [f32; 2], [w, h]: [f32; 2]| {
            let [x, y] = self.frame.at(corner);
            [x, y, w, h]
        };
        let tabs = self.guide.as_ref().map_or(0, |guide| guide.len());
        let mut boxes: Vec<_> = (0..tabs).map(|tab| (format!("guide_tab:{tab}"), placed(tab_corner(tab), [TAB[2], TAB[3]]))).collect();
        let lists = self.lists().iter().enumerate();
        boxes.extend(lists.map(|(n, (list, _))| (format!("guide_list:{list}"), placed(Self::list_corner(n), [LIST[2], LIST_ROW]))));
        boxes.extend(self.bar().boxes().map(|[_, _, thumb]| ("guide_thumb".to_owned(), thumb)));
        boxes
    }

    /// Draws it and gives what its rows open, with their boxes. `level` is the player's.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        tooltip: &mut Layer<'a>,
        chrome: &'a Chrome,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        level: i64,
        pointer: [f32; 2],
    ) -> Vec<([f32; 4], Target)> {
        let at = |local: [f32; 2]| self.frame.at(local);
        glass.tech.draw_frame(layer, glass, at([0.0; 2]), SIZE, TITLE, font.ui_bold_width(TITLE), self.frame.minimized, pointer);
        if self.frame.minimized {
            return Vec::new();
        }
        let hit = self.hit(pointer);
        for (tab, section) in self.guide.iter().flat_map(|guide| guide.iter()).enumerate() {
            let label = section.title.to_uppercase();
            glass::draw_tab(layer, glass, font, at(tab_corner(tab)), [TAB[2], TAB[3]], &label, tab == self.tab, hit == Some(Hit::Tab(tab)));
        }
        shadowed(layer, self.section().map_or(String::new(), |section| section.about.clone()), at(ABOUT), MUTED, false);
        if !self.lists().is_empty() {
            glass.tech.row_bar.draw(layer, at([LIST[0], LIST[1]]), [LIST[2], LIST[3]]);
        }
        for (n, (list, name)) in self.lists().iter().enumerate() {
            let (open, hovered) = (*list == self.list, hit == Some(Hit::List(*list)));
            let corner = at(Self::list_corner(n));
            if open || hovered {
                (if open { &glass.slot_cyan } else { &glass.slot }).draw(layer, offset(corner, [4.0, 0.0]), [LIST[2] - 8.0, LIST_ROW]);
            }
            let place = offset(corner, [12.0, ((LIST_ROW - font.line_height()) * 0.5).floor()]);
            shadowed(layer, name.clone(), place, if open || hovered { GOLD_TEXT } else { TEXT }, false);
        }
        if self.rows.is_empty() {
            let words = if self.section().is_none() { "This client's data has no adventure guide." } else { "Nothing in this list." };
            let (left, size) = (self.left(), [RIGHT - self.left(), LIST[3]]);
            shadowed(layer, words.to_owned(), glass::centred_text(font, at([left, TOP]), size, words, false), MUTED, false);
        }
        let mut links = Vec::new();
        for (row, corner) in self.shown() {
            let [x, y] = at(corner);
            let size = [RIGHT - ScrollBar::WIDTH - corner[0], ROW - 4.0];
            glass.tech.row_bar.draw(layer, [x, y], size);
            let end = x + size[0] - if row.place.is_some() { GO[0] + 14.0 } else { 6.0 };
            let mut left = x + 10.0;
            // Its name opens it, all along the row; the links under it lie over that.
            let hovered = row.opens.is_some() && contains([x, y], [end - x, size[1]], pointer);
            if let Some(opens) = &row.opens {
                links.push(([x, y, end - x, size[1]], opens.clone()));
            }
            if let Some(path) = &row.icon {
                glass.slot.draw(layer, [left - 4.0, y + 7.0], [30.0, 30.0]);
                if let Some(icon) = icons.get(path).and_then(Option::as_ref) {
                    layer.sprites.push((icon, [left - 1.0, y + 10.0], icon.size));
                }
                left += 34.0;
            }
            let fits = (row.levels[0].into()..=row.levels[1].into()).contains(&level) || (row.levels[1] == NO_MOST && level >= row.levels[0].into());
            shadowed(layer, glass::fit_bold(font, &row.name, end - left - 90.0), [left, y + 5.0], if hovered { GOLD_TEXT } else { TEXT }, true);
            let levels = levels(row.levels);
            shadowed(layer, levels.clone(), [end - 8.0 - font.width(&levels).ceil(), y + 5.0], if fits { FITS } else { MUTED }, false);
            let panel = [left, y, end - left - 4.0, size[1]];
            layer.clipped(Some(panel));
            let mut flow = Flow { font, glass, chrome, icons, items, panel, pointer, links: Vec::new() };
            // Pictures are taller than the line and end lower.
            let height = npc_say::line_height(font.line_height(), &row.second);
            let bottom = if height > font.line_height() { size[1] } else { size[1] - 5.0 };
            flow.line(layer, tooltip, &row.second, [left, y + bottom - height], height);
            links.append(&mut flow.links);
            layer.clipped(None);
            if let Some(place) = &row.place {
                let go = [x + size[0] - GO[0] - 8.0, y + ((size[1] - GO[1]) * 0.5).floor()];
                glass::draw_label_button(layer, glass, font, go, GO, "GO", true, true, contains(go, GO, pointer));
                links.push(([go[0], go[1], GO[0], GO[1]], place.clone()));
            }
        }
        glass::draw_scroll_bar(layer, glass, &self.bar());
        links
    }
}

fn tab_corner(tab: usize) -> [f32; 2] {
    [(TAB[0] + tab as f32 * TAB_PITCH).floor(), TAB[1]]
}

fn levels([least, most]: [u16; 2]) -> String {
    if most == NO_MOST { format!("Lv. {least}+") } else { format!("Lv. {least} - {most}") }
}

/// A link's `map,x,y,…` as a place to go to; none for a map the tables don't have. Cell 0,0 stands for the map itself.
fn place(text: &str, navi: &NaviTables) -> Option<Target> {
    let mut fields = text.split(',').map(str::trim);
    let map = crate::navigation::navi_map(navi, fields.next()?);
    let mut number = || fields.next().and_then(|field| field.parse().ok()).unwrap_or(0);
    let cell = [number(), number()];
    navi.maps.contains_key(&map).then_some(Target::Place { map, cell: (cell != [0, 0]).then_some(cell) })
}

fn row(entry: &Entry, names: &Names, homes: &HashMap<String, &rustnarok_client::lua::NaviMonster>) -> Row {
    let (mut icon, mut goes, mut second) = (None, place(&entry.place, names.navi), Vec::new());
    let mut say = |words: &str, target: Option<Target>| {
        if !second.is_empty() {
            second.push(([0x66; 3], "   ".to_owned(), None));
        }
        second.push(([0x66; 3], words.to_owned(), target));
    };
    let (name, opens) = match &entry.subject {
        Subject::Tip(id) => (names.tips.get(id).map_or_else(|| format!("#{id}"), |tip| tip.title.clone()), names.tips.get(id).map(|_| Target::Tip(Some(*id)))),
        Subject::Item(id) => {
            let info = names.items.get(id);
            icon = info.map(|info| crate::inventory::icon_path(info, true));
            let name = crate::inventory::item_name(names.items, *id, true, 0);
            (name, info.map(|_| Target::Item(links::ItemLink { id: *id, ..Default::default() })))
        }
        Subject::Monster(sprite) => match homes.get(&sprite.to_lowercase()) {
            Some(home) => {
                goes = place(&home.map, names.navi);
                (home.name.clone(), None)
            }
            None => (sprite.replace('_', " "), None),
        },
    };
    if let Some(Target::Place { map, .. }) = &goes
        && let Some(shown) = names.navi.maps.get(map).filter(|shown| !shown.is_empty())
    {
        say(shown, None);
    }
    for (upgrade, word) in entry.upgrades.into_iter().zip(["Refine", "Enchant", "Grade"]) {
        if upgrade {
            say(word, None);
        }
    }
    // The row opens its own page already; its needs and the other notes go after one another.
    let own = format!("<INFO>{}</INFO>", if let Subject::Tip(id) = entry.subject { id } else { 0 });
    for note in std::iter::once(&entry.needs).chain(&entry.notes).filter(|note| !note.is_empty() && !note.contains(&own)) {
        if !second.is_empty() {
            second.push(([0x66; 3], "   ".to_owned(), None));
        }
        second.extend(colored(&tipbox::marked(note.trim_start_matches(['»', '¤', '•', ' ']))));
    }
    Row { name, levels: entry.levels, opens, icon, place: goes, second }
}

/// Marked text on one line, its colour codes taken out into its pieces.
fn colored(text: &str) -> Vec<([u8; 3], String, Option<Target>)> {
    let mut color = [0x66; 3];
    let mut out = Vec::new();
    for (piece, target) in links::pieces(text) {
        if target.is_some() {
            out.push((color, piece, target));
            continue;
        }
        for (n, part) in piece.split('^').enumerate() {
            let code = (n > 0).then(|| part.get(..6)).flatten().and_then(|code| u32::from_str_radix(code, 16).ok());
            let words = if let Some(code) = code {
                let [_, red, green, blue] = code.to_be_bytes();
                color = [red, green, blue];
                &part[6..]
            } else {
                part
            };
            if !words.is_empty() {
                out.push((color, words.to_owned(), None));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustnarok_client::lua::NaviMonster;

    fn entry(subject: Subject, list: i64, place: &str, notes: &[&str]) -> Entry {
        let notes = notes.iter().map(|&note| note.to_owned()).collect();
        Entry { subject, list, levels: [1, 10], place: place.into(), needs: String::new(), upgrades: [false; 3], notes }
    }

    #[test]
    fn makes_the_rows_of_the_list_picked() {
        let tips = HashMap::from([(7, Tip { title: "Spraki's Call".into(), ..Tip::default() })]);
        let monster = |map: &str, spawns| NaviMonster { map: map.into(), name: "Poring".into(), sprite: "poring".into(), spawns, ..Default::default() };
        let maps = [("izlude", "Izlude"), ("prt_fild08", "Prontera Field"), ("prt_fild01", "Field 1")].map(|(map, name)| (map.to_owned(), name.to_owned()));
        let navi = NaviTables { maps: maps.into(), monsters: vec![monster("prt_fild01", 5), monster("prt_fild08", 70)], ..Default::default() };
        let items = HashMap::new();
        let names = Names { tips: &tips, items: &items, navi: &navi };
        let own = "» <TIPBOX>Tipbox<INFO>7</INFO></TIPBOX>";
        let quests = Section {
            lists: vec![(0, "Level".into()), (1, "Region".into())],
            entries: vec![
                entry(Subject::Tip(7), 0, "izlude.gat,10,20,0,101,0", &[own]),
                entry(Subject::Tip(8), 1, "gone,1,2", &["» <TIPBOX>More<INFO>9</INFO></TIPBOX>"]),
            ],
            ..Section::default()
        };
        let monsters = Section { entries: vec![entry(Subject::Monster("PORING".into()), 0, "", &["^i[909] ^i[512]"])], ..Section::default() };
        let guide = Rc::new(vec![quests, monsters]);
        let mut window = Window::new(HOME);
        window.refresh(&guide, &names);
        let row = &window.rows[0];
        assert_eq!((window.rows.len(), row.name.as_str(), &row.opens), (1, "Spraki's Call", &Some(Target::Tip(Some(7)))));
        assert_eq!(row.place, Some(Target::Place { map: "izlude".into(), cell: Some([10, 20]) }));
        // The link to its own page is left out: only the place's name is on its second line.
        assert_eq!(row.second.iter().map(|(_, words, _)| words.as_str()).collect::<String>(), "Izlude");
        window.click(Hit::List(1));
        window.refresh(&guide, &names);
        let row = &window.rows[0];
        assert_eq!((row.name.as_str(), &row.opens, &row.place), ("#8", &None, &None));
        assert_eq!(row.second.last().unwrap().2, Some(Target::Tip(Some(9))));
        // A monster's place is where the most of it lives.
        window.click(Hit::Tab(1));
        window.refresh(&guide, &names);
        let row = &window.rows[0];
        assert_eq!((row.name.as_str(), &row.place), ("Poring", &Some(Target::Place { map: "prt_fild08".into(), cell: None })));
        assert_eq!(row.second.iter().filter(|(_, _, target)| matches!(target, Some(Target::Picture(_)))).count(), 2);
        assert!(window.lists().is_empty());
    }

    #[test]
    fn colour_codes_leave_the_line() {
        let shown = colored("^ff0000Always^000000 shown ^zz");
        assert_eq!(shown[0], ([0xFF, 0, 0], "Always".to_owned(), None));
        assert_eq!(shown[1], ([0, 0, 0], " shown ".to_owned(), None));
        assert_eq!([levels([1, 10]), levels([90, 999])], ["Lv. 1 - 10", "Lv. 90+"]);
    }
}
