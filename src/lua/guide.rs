//! The Tip Box's pages (`System\tipbox.lub`) and the Adventure Guide's lists (`adventureguide\`). Both files hand their
//! rows over from their own `main()`, one call a row, so any translation's file reads the same way.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::rc::Rc;

use mlua::{Function, Lua, Value, Variadic};

use super::{decode, decode_name, exec_bytes, lua_error, new_lua};

const TIPS: &str = "system\\tipbox.lub";
const GUIDE: &str = "data\\luafiles514\\lua files\\adventureguide\\";

/// A page of the Tip Box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tip {
    pub title: String,
    /// What the search finds it by besides its title.
    pub words: String,
    /// The search lists it; the others open only from a link.
    pub listed: bool,
    /// Its picture's path in the archives, when it has one.
    pub image: Option<String>,
    /// Its text, with the client's colour codes and links.
    pub text: String,
}

/// A part of the Adventure Guide: its name, its lists, and what they hold by level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Section {
    pub title: String,
    /// What the guide's first page says of it.
    pub about: String,
    /// The lists by number, with their names; none in the monsters'.
    pub lists: Vec<(i64, String)>,
    pub entries: Vec<Entry>,
}

/// What a row of the guide is about.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// A page of the Tip Box.
    Tip(u32),
    Item(u32),
    /// A monster, by its sprite's name.
    Monster(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub subject: Subject,
    pub list: i64,
    /// The quest it ends with (the episodes'); 0 without one.
    pub quest: u32,
    /// The levels it's for, the least and the most.
    pub levels: [u16; 2],
    /// Where to go for it, as a navigation link writes a place ("map,x,y,…"); empty without one.
    pub place: String,
    pub needs: String,
    /// Weapons and armour: whether it can be refined, enchanted and graded.
    pub upgrades: [bool; 3],
    /// The rewards, the drops or where to get it, as text with links and pictures.
    pub notes: Vec<String>,
}

/// The guide's parts in its order, by the name in its calls (`InsertQuest`, `InsertQuestContents`, …).
const SECTIONS: [&str; 6] = ["Episode", "Monster", "Quest", "Dungeon", "Weapon", "Armor"];
const FILES: [&str; 7] = ["intro", "episode", "monster", "quest", "dungeon", "weapon", "armor"];

fn number(values: &[Value], at: usize) -> i64 {
    match values.get(at) {
        Some(Value::Integer(number)) => *number,
        Some(Value::Number(number)) => *number as i64,
        _ => 0,
    }
}

/// Text as the windows draw it. The bullets are single bytes that some code pages don't have.
fn text(values: &[Value], at: usize) -> String {
    match values.get(at) {
        Some(Value::String(text)) => decode(text).replace('\u{FFFD}', "»"),
        _ => String::new(),
    }
}

/// Gives the data a call that never stops its `main()`.
fn call(lua: &Lua, name: &str, take: impl Fn(&[Value]) + 'static) -> io::Result<()> {
    let function = lua.create_function(move |_, values: Variadic<Value>| {
        take(&values);
        Ok((true, "good"))
    });
    lua.globals().set(name, function.map_err(lua_error)?).map_err(lua_error)
}

fn run_main(lua: &Lua, file: &str) -> io::Result<()> {
    let main: Function = lua.globals().get("main").map_err(lua_error)?;
    let (done, message): (bool, Option<String>) = main.call(()).map_err(lua_error)?;
    if done { Ok(()) } else { Err(io::Error::other(format!("{file}: {}", message.unwrap_or_default()))) }
}

/// The Tip Box's pages by number.
pub fn tips(read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<HashMap<u32, Tip>> {
    tips_from(read(TIPS)?)
}

fn tips_from(source: Vec<u8>) -> io::Result<HashMap<u32, Tip>> {
    let lua = new_lua()?;
    let tips: Rc<RefCell<HashMap<u32, Tip>>> = Rc::default();
    let (added, paged) = (tips.clone(), tips.clone());
    call(&lua, "AddTip", move |row| {
        let title = text(row, 1);
        // The title goes up to its first '#'; words to search it by follow.
        let (title, words) = title.split_once('#').unwrap_or((&title, ""));
        let image = match row.get(3) {
            Some(Value::String(path)) if !path.as_bytes().is_empty() => {
                let path = decode_name(path);
                let path = path.strip_suffix(".bmp").unwrap_or(&path);
                Some(format!("data\\texture\\{path}.bmp"))
            }
            _ => None,
        };
        let tip = Tip { title: title.trim().to_owned(), words: words.replace('#', " "), listed: number(row, 2) != 0, image, text: String::new() };
        added.borrow_mut().insert(number(row, 0) as u32, tip);
    })?;
    call(&lua, "AddPage", move |row| {
        if let Some(tip) = paged.borrow_mut().get_mut(&(number(row, 0) as u32)) {
            if !tip.text.is_empty() {
                tip.text.push_str("\n\n");
            }
            tip.text.push_str(&text(row, 1));
        }
    })?;
    // Where the picture goes and what twinkles on it.
    for name in ["AddImgcoord", "AddPageEx", "AddIsTag"] {
        call(&lua, name, |_| {})?;
    }
    exec_bytes(&lua, TIPS, source)?;
    run_main(&lua, TIPS)?;
    Ok(tips.take())
}

/// The Adventure Guide's parts, each one's rows from the lowest level up.
pub fn adventure_guide(read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Vec<Section>> {
    let mut files = vec![read(&format!("{GUIDE}adventureguide_f.lub"))?];
    for name in FILES {
        files.push(read(&format!("{GUIDE}guide_{name}.lub"))?);
    }
    guide_from(files)
}

fn guide_from(files: Vec<Vec<u8>>) -> io::Result<Vec<Section>> {
    let lua = new_lua()?;
    let sections: Rc<RefCell<[Section; SECTIONS.len()]>> = Rc::default();
    let about: Rc<RefCell<BTreeMap<i64, String>>> = Rc::default();
    call(&lua, "InsertIntro", |_| {})?;
    let told = about.clone();
    call(&lua, "InsertIntroContents", move |row| {
        told.borrow_mut().insert(number(row, 0), text(row, 2));
    })?;
    call(&lua, "MessageBox", |row| eprintln!("adventure guide: {}", text(row, 0)))?;
    for (at, name) in SECTIONS.into_iter().enumerate() {
        let all = sections.clone();
        call(&lua, &format!("Insert{name}"), move |row| all.borrow_mut()[at].title = text(row, 1))?;
        // A list's name comes last: the episodes' have a quest before it.
        let all = sections.clone();
        call(&lua, &format!("Insert{name}SubMenu"), move |row| {
            all.borrow_mut()[at].lists.push((number(row, 0), text(row, row.len().saturating_sub(1))));
        })?;
        let all = sections.clone();
        call(&lua, &format!("Insert{name}Contents"), move |row| all.borrow_mut()[at].entries.push(entry(name, row)))?;
        // The notes of a row follow it; anything that isn't text is Lua's own count of them.
        for notes in ["Reward", "ObtainGuide"] {
            let all = sections.clone();
            call(&lua, &format!("Insert{name}{notes}"), move |row| {
                let note = text(row, 1);
                if let Some(entry) = all.borrow_mut()[at].entries.last_mut().filter(|_| !note.is_empty()) {
                    entry.notes.push(note);
                }
            })?;
        }
    }
    for file in files {
        exec_bytes(&lua, "adventureguide", file)?;
    }
    run_main(&lua, "adventureguide")?;
    let mut sections = sections.take().to_vec();
    let about = about.take();
    for (at, section) in sections.iter_mut().enumerate() {
        section.about = about.get(&(at as i64)).cloned().unwrap_or_default();
        section.lists.sort();
        // Lua hands the rows over in no order.
        section.entries.sort_by(|a, b| (a.levels, format!("{:?}", a.subject)).cmp(&(b.levels, format!("{:?}", b.subject))));
    }
    Ok(sections)
}

fn entry(section: &str, row: &[Value]) -> Entry {
    let level = |at: usize| number(row, at).clamp(0, 999) as u16;
    let id = number(row, 0) as u32;
    // Its subject, then where its place, its needs and its upgrades stand in the row.
    let (subject, place, needs, upgrades) = match section {
        "Monster" => {
            return Entry {
                subject: Subject::Monster(text(row, 0)),
                list: 0,
                quest: 0,
                levels: [level(1), level(2)],
                place: String::new(),
                needs: String::new(),
                upgrades: [false; 3],
                notes: Vec::new(),
            };
        }
        "Episode" => (Subject::Tip(id), 6, Some(7), None),
        "Weapon" | "Armor" => (Subject::Item(id), 7, None, Some(4)),
        _ => (Subject::Tip(id), 5, Some(6), None),
    };
    Entry {
        subject,
        list: number(row, 1),
        quest: if section == "Episode" { number(row, 4) as u32 } else { 0 },
        levels: [level(2), level(3)],
        place: text(row, place),
        needs: needs.map(|at| text(row, at)).unwrap_or_default(),
        upgrades: upgrades.map_or([false; 3], |first| std::array::from_fn(|n| number(row, first + n) != 0)),
        notes: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tip_boxs_pages() {
        let source = b"tbl = {\n\
            [1] = { Title = \"Stats: STR(Strength)#Stats#/h\", Search = 1, Image = \"dir\\\\tip1\", Page = { \"One\", \"\xBB Two\" } },\n\
            [7] = { Title = \"Diary\", Search = 0, Image = \"\", Page = { \"Three\" } } }\n\
            function main()\n\
              for id, tip in pairs(tbl) do\n\
                local result, msg = AddTip(id, tip.Title, tip.Search, tip.Image)\n\
                if not result then return false, msg end\n\
                result, msg = AddImgcoord(id, 5, 100)\n\
                if not result then return false, msg end\n\
                for _, page in ipairs(tip.Page) do\n\
                  result, msg = AddPage(id, page)\n\
                  if not result then return false, msg end\n\
                end\n\
              end\n\
              return true, 'good'\n\
            end";
        let tips = tips_from(source.to_vec()).unwrap();
        assert_eq!(tips.len(), 2);
        let first = &tips[&1];
        assert_eq!((first.title.as_str(), first.words.as_str(), first.listed), ("Stats: STR(Strength)", "Stats /h", true));
        assert_eq!(first.image.as_deref(), Some("data\\texture\\dir\\tip1.bmp"));
        assert_eq!(first.text, "One\n\n» Two");
        assert_eq!((tips[&7].listed, tips[&7].image.is_none()), (false, true));
    }

    #[test]
    fn reads_the_guides_lists_by_level() {
        // Rows come through functions that keep the last arguments in `arg`, count and all.
        let tables = "GuideQuest = { Contents = {} }\n\
            GuideQuest.AddContents = function(self, id, list, least, most, place, ...)\n\
              self.Contents[id] = { list = list, least = least, most = most, place = place, Reward = arg }\n\
            end\n\
            function main()\n\
              InsertIntroContents(0, 'Episode', 'a') InsertIntroContents(1, 'Monster', 'b') InsertIntroContents(2, 'Quest', 'Quests for you')\n\
              InsertEpisodeSubMenu(4, 180, 999, 7, '18')\n\
              InsertQuest(3, 'Quest', 'Recommended')\n\
              InsertQuestSubMenu(1, 1, 999, 'Region') InsertQuestSubMenu(0, 1, 999, 'Level')\n\
              for id, row in pairs(GuideQuest.Contents) do\n\
                if not InsertQuestContents(id, row.list, row.least, row.most, 0, row.place, 'Be brave') then return false end\n\
                for _, note in pairs(row.Reward) do\n\
                  if not InsertQuestReward(id, note) then return false end\n\
                end\n\
              end\n\
              InsertMonsterContents('PORING', 1, 21) InsertMonsterReward('PORING', '^i[4001] ^i[909]')\n\
              InsertWeaponContents(1201, 0, 1, 99, 1, 0, 1, '')\n\
              return true, 'good'\n\
            end";
        let rows = "GuideQuest:AddContents(4180, 0, 70, 999, 'ayothaya,1,2,0,101,0', 'First', 'Second')\n\
            GuideQuest:AddContents(4177, 1, 1, 10, '', 'Only')";
        let sections = guide_from(vec![tables.as_bytes().to_vec(), rows.as_bytes().to_vec()]).unwrap();
        let quests = &sections[2];
        assert_eq!((quests.title.as_str(), quests.about.as_str()), ("Quest", "Quests for you"));
        assert_eq!(quests.lists, [(0, "Level".to_owned()), (1, "Region".to_owned())]);
        assert_eq!(quests.entries.iter().map(|entry| &entry.subject).collect::<Vec<_>>(), [&Subject::Tip(4177), &Subject::Tip(4180)]);
        let mut notes = quests.entries[1].notes.clone();
        notes.sort();
        assert_eq!((notes, quests.entries[1].levels), (vec!["First".to_owned(), "Second".to_owned()], [70, 999]));
        assert_eq!((quests.entries[1].place.as_str(), quests.entries[1].needs.as_str()), ("ayothaya,1,2,0,101,0", "Be brave"));
        assert_eq!(sections[0].lists, [(4, "18".to_owned())]);
        assert_eq!((&sections[1].entries[0].subject, sections[1].entries[0].notes.len()), (&Subject::Monster("PORING".into()), 1));
        assert_eq!((&sections[4].entries[0].subject, sections[4].entries[0].upgrades), (&Subject::Item(1201), [true, false, true]));
    }
}
