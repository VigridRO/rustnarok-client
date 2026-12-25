//! The Rune Tablet's tables (`System\Rune\`): its runes and rune sets by category, what they cost, what they do, a
//! set's collection rewards, and what items decompose into.

use std::collections::{BTreeMap, HashMap};
use std::io;

use mlua::{Lua, Table, Value};

use super::{decode, exec_bytes, lua_error, new_lua};

/// The files, in the order they build on each other. The last two are a translation's names, over the original's.
const FILES: [&str; 8] = ["runesystemid", "runeSystem_table", "itemDecom", "rune_info", "rune_desc", "runeset_info", "runeset_desc", "runeset_reward"];
const NAMES: [&str; 2] = ["desc", "set_desc"];
/// How far a set can be upgraded.
pub const MOST_LEVEL: u16 = 15;
/// A chance that never fails.
pub const CERTAIN: u32 = 100_000;

/// Items and how many of each.
pub type Cost = Vec<(u32, u32)>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Category {
    pub id: u16,
    /// Its short name ("EP17").
    pub name: String,
    pub sets: Vec<u32>,
    pub runes: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rune {
    pub name: String,
    /// Its pictures' file name.
    pub picture: String,
    pub cost: Cost,
}

/// One upgrade: its cost, its chance, and what each failure adds to that (of `CERTAIN`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Upgrade {
    pub cost: Cost,
    pub chance: u32,
    pub per_failure: u32,
}

impl Upgrade {
    pub fn chance_after(&self, failures: u16) -> u32 {
        self.per_failure.saturating_mul(u32::from(failures)).saturating_add(self.chance).min(CERTAIN)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Set {
    pub name: String,
    pub picture: String,
    /// Its runes by their place on its emblem; 0 where there is none.
    pub slots: Vec<u32>,
    pub cost: Cost,
    /// To +1, to +2, and so on.
    pub upgrades: Vec<Upgrade>,
    /// What it does with so many of its runes active.
    pub effects: Vec<(u8, Vec<String>)>,
    /// The collection rewards, claimed in order; 0 for an empty slot.
    pub rewards: Vec<u32>,
}

impl Set {
    pub fn runes(&self) -> impl Iterator<Item = u32> {
        self.slots.iter().copied().filter(|&rune| rune != 0)
    }
}

/// What a decomposed item may give: the item, how many at least and at most, and the chance (of `CERTAIN`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Output {
    pub item: u32,
    pub amount: [u32; 2],
    pub chance: u32,
}

/// One way to decompose an item: how many it takes, and what comes out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recipe {
    pub takes: u32,
    pub gives: Vec<Output>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tables {
    pub categories: Vec<Category>,
    pub runes: HashMap<u32, Rune>,
    pub sets: HashMap<u32, Set>,
    /// By item: the request's modes 1 and 2.
    pub recipes: HashMap<u32, Vec<Recipe>>,
}

pub fn tables(read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Tables> {
    let lua = new_lua()?;
    for file in FILES {
        let path = format!("system\\Rune\\{file}.lub");
        exec_bytes(&lua, &path, read(&path)?)?;
    }
    for file in NAMES {
        let path = format!("system\\Rune\\{file}.lub");
        if let Ok(source) = read(&path) {
            exec_bytes(&lua, &path, source)?;
        }
    }
    from_lua(&lua)
}

fn text(table: &Table, key: &str) -> String {
    table.get::<Option<mlua::LuaString>>(key).ok().flatten().map(|text| decode(&text)).unwrap_or_default()
}

fn number(table: &Table, key: impl mlua::IntoLua) -> u32 {
    table.get::<Option<u32>>(key).ok().flatten().unwrap_or(0)
}

fn inner(table: &Table, key: impl mlua::IntoLua) -> Option<Table> {
    table.get::<Option<Table>>(key).ok().flatten()
}

/// A line of a set's effects, without the characters that the translation lost.
fn effect_line(line: &mlua::LuaString) -> String {
    decode(line).replace('\u{FFFD}', "").replace(" .", ".")
}

/// The numbers of a list.
fn numbers(list: Option<Table>) -> Vec<u32> {
    list.map(|list| (1..=list.raw_len()).map(|index| number(&list, index)).collect()).unwrap_or_default()
}

/// The rows of a table by their number, in order.
fn rows(table: &Table) -> BTreeMap<u32, Table> {
    table.pairs::<Value, Table>().flatten().filter_map(|(key, row)| Some((key.as_u32()?, row))).collect()
}

fn from_lua(lua: &Lua) -> io::Result<Tables> {
    let globals = lua.globals();
    let global = |name: &str| globals.get::<Table>(name).map_err(lua_error);
    let (rune_info, rune_names) = (global("Runetbl_info")?, global("Runetbl_desc")?);
    let (set_info, set_names, set_rewards) = (global("RuneSettbl_info")?, global("RuneSettbl_desc")?, global("RuneSettbl_Reward")?);
    let (costs, chances, failures) = (global("RuneTable_itemList")?, global("GradeTable")?, global("GradeTable_Fail")?);
    let cost = |list: u32| -> Cost {
        let list = inner(&costs, list).map(|list| rows(&list)).unwrap_or_default();
        list.values().map(|row| (number(row, 1), number(row, 2))).filter(|&(item, amount)| item != 0 && amount != 0).collect()
    };
    let of = |table: &Table, category: u16, id: u32| inner(table, category).and_then(|table| inner(&table, id));

    let mut tables = Tables::default();
    let mut names: Vec<(u16, String)> =
        global("Runesystemtbl_tag")?.pairs::<u16, mlua::LuaString>().flatten().map(|(category, name)| (category, decode(&name))).collect();
    names.sort_unstable();
    for (id, name) in names {
        let mut category = Category { id, name, ..Default::default() };
        for (rune, info) in inner(&rune_info, id).map(|table| rows(&table)).unwrap_or_default() {
            let name = of(&rune_names, id, rune).map(|row| text(&row, "Rune_DisplayName")).unwrap_or_default();
            category.runes.push(rune);
            tables.runes.insert(rune, Rune { name, picture: text(&info, "Rune_Res"), cost: cost(number(&info, "Rune_ActiveList")) });
        }
        for (set, info) in inner(&set_info, id).map(|table| rows(&table)).unwrap_or_default() {
            let words = of(&set_names, id, set);
            let effects = words.as_ref().and_then(|row| inner(row, "RuneSetDescription")).map(|effects| rows(&effects)).unwrap_or_default();
            let chance = inner(&chances, number(&info, "RuneSet_UpGrade_Percentage_table"));
            let failure = inner(&failures, number(&info, "RuneSet_UpGrade_Percentage_table_Fail"));
            let lists = numbers(inner(&info, "RuneSet_UpGradeList"));
            let upgrades = lists.into_iter().take(usize::from(MOST_LEVEL)).enumerate().map(|(level, list)| {
                let of = |table: &Option<Table>| table.as_ref().map_or(0, |table| number(table, level + 1));
                Upgrade { cost: cost(list), chance: of(&chance), per_failure: of(&failure) }
            });
            category.sets.push(set);
            let set_row = Set {
                name: words.as_ref().map(|row| text(row, "RuneSetDisplayName")).unwrap_or_default(),
                picture: text(&info, "RuneSetRes"),
                slots: numbers(inner(&info, "RuneSet_SlotList")),
                cost: cost(number(&info, "RuneSetActiveList")),
                upgrades: upgrades.collect(),
                effects: effects
                    .into_iter()
                    .map(|(runes, lines)| (runes as u8, lines.sequence_values::<mlua::LuaString>().flatten().map(|line| effect_line(&line)).collect()))
                    .collect(),
                rewards: numbers(of(&set_rewards, id, set)),
            };
            tables.sets.insert(set, set_row);
        }
        tables.categories.push(category);
    }

    let outputs = global("itemDecomType_tbl")?;
    let takes = numbers(Some(global("itemDecomItemNum_tbl")?));
    for (item, kinds) in rows(&global("itemDecom_tbl")?) {
        let recipes = numbers(Some(kinds)).into_iter().zip(&takes).map(|(kind, &takes)| {
            let rows = inner(&outputs, kind).map(|table| rows(&table)).unwrap_or_default();
            let gives = rows.values().map(|row| Output { item: number(row, 1), amount: [number(row, 2), number(row, 3)], chance: number(row, 4) });
            Recipe { takes, gives: gives.collect() }
        });
        tables.recipes.insert(item, recipes.collect());
    }
    Ok(tables)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_runes_sets_and_recipes() {
        let read = |path: &str| -> io::Result<Vec<u8>> {
            let source = match path.trim_start_matches("system\\Rune\\").trim_end_matches(".lub") {
                "runesystemid" => "TAG = { NEW = 17, EVENT = 500 }",
                "runeSystem_table" => {
                    "GradeTable = { [1] = { 10000, 9000 } } GradeTable_Fail = { [2] = { 4000, 3600 } }
                     RuneTable_itemList = { [1] = { { 501, 5 }, { 502, 2 } }, [2] = { { 503, 1 } }, [3] = { { 504, 9 } } }"
                }
                "itemDecom" => {
                    "itemDecomItemNum_tbl = { 1, 30 } itemDecom_tbl = { [4001] = { 7, 8 } }
                     itemDecomType_tbl = { [7] = { { 601, 1, 3, 100000 }, { 602, 1, 1, 500 } }, [8] = { { 601, 30, 90, 100000 } } }"
                }
                "rune_info" => {
                    "Runetbl_info = { [TAG.NEW] = { [11] = { Rune_Res = 'Red', Rune_ActiveList = 1 }, [10] = { Rune_Res = 'Blue', Rune_ActiveList = 2 } } }"
                }
                "rune_desc" => "Runetbl_desc = { [17] = { [10] = { Rune_DisplayName = 'old' }, [11] = { Rune_DisplayName = 'Red rune' } } }",
                "runeset_info" => {
                    "RuneSettbl_info = { [17] = { [20] = { RuneSetRes = 'Pair', RuneSet_SlotList = { 10, 0, 11 }, RuneSetActiveList = 2,
                     RuneSet_UpGradeList = { 3, 1 }, RuneSet_UpGrade_Percentage_table = 1, RuneSet_UpGrade_Percentage_table_Fail = 2 } } }"
                }
                "runeset_desc" => {
                    "Runesystemtbl_tag = { [500] = 'EVT', [17] = 'EP17' }
                     RuneSettbl_desc = { [17] = { [20] = { RuneSetDisplayName = 'A pair', RuneSetDescription = { [2] = { 'ATK +2,', 'MATK +2 \\239\\191\\189\\239\\191\\189.' } } } } }"
                }
                "runeset_reward" => "RuneSettbl_Reward = { [17] = { [20] = { 701, 702, 0, 0, 0, 0, 703 } } }",
                "desc" => "Runetbl_desc[17][10] = { Rune_DisplayName = 'Blue rune' }",
                _ => return Err(io::ErrorKind::NotFound.into()),
            };
            Ok(source.as_bytes().to_vec())
        };
        let tables = tables(&read).unwrap();
        let names: Vec<_> = tables.categories.iter().map(|category| (category.id, category.name.as_str(), category.runes.len(), category.sets.len())).collect();
        assert_eq!(names, [(17, "EP17", 2, 1), (500, "EVT", 0, 0)]);
        // The translation's name wins, and a file that isn't there is left out.
        assert_eq!(tables.runes[&10], Rune { name: "Blue rune".into(), picture: "Blue".into(), cost: vec![(503, 1)] });
        let set = &tables.sets[&20];
        assert_eq!((set.runes().collect::<Vec<_>>(), &set.cost), (vec![10, 11], &vec![(503, 1)]));
        assert_eq!(set.upgrades[1], Upgrade { cost: vec![(501, 5), (502, 2)], chance: 9000, per_failure: 3600 });
        assert_eq!([0, 2, 99].map(|failures| set.upgrades[1].chance_after(failures)), [9000, 16200, CERTAIN]);
        assert_eq!(set.effects, [(2, vec!["ATK +2,".to_owned(), "MATK +2.".to_owned()])]);
        assert_eq!(set.rewards, [701, 702, 0, 0, 0, 0, 703]);
        let recipes = &tables.recipes[&4001];
        assert_eq!((recipes[0].takes, recipes[0].gives[1]), (1, Output { item: 602, amount: [1, 1], chance: 500 }));
        assert_eq!((recipes[1].takes, recipes[1].gives[0].amount), (30, [30, 90]));
    }
}
