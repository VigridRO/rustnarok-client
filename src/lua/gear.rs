//! What the worn gear gives in all, for the Equipment Attributes window. The client's EquipmentProperties tables hold a
//! small function for each item, card and set, which calls helpers such as `AddExtParam` and `AddDamage_Size` by its
//! refine, its grade and who wears it. Here every helper only notes its call; EquipmentPropertiesOrder then says which
//! calls make up each line, and under which heading and name it shows.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io;
use std::rc::Rc;

use mlua::{Function, Lua, MultiValue, Table, Value};

use super::{ENUM_VAR, decode, exec_bytes, lua_error, run_loader};

const TABLES: &str = "data\\luafiles514\\lua files\\equipmentproperties\\equipmentproperties.lub";
const ORDER: &str = "data\\luafiles514\\lua files\\equipmentproperties\\equipmentpropertiesorder.lub";

/// The traits in the order a piece's `Stat` has them.
const TRAITS: [&str; 6] = ["VAR_POWAMOUNT", "VAR_SPLAMOUNT", "VAR_STAAMOUNT", "VAR_WISAMOUNT", "VAR_CONAMOUNT", "VAR_CRTAMOUNT"];
/// The numbers `get` takes: the job, and the player's own six stats and six traits by the server's status IDs.
const JOB: i64 = 19;
const STATS: [(std::ops::RangeInclusive<i64>, i64); 2] = [(32..=37, 13), (255..=260, 219)];
/// The numbers the tables give the places gear is worn, by its location bit. The helms' lower places, the accessories
/// and the costumes are never named in them, so theirs only have to differ.
const PLACES: [(u32, i64); 20] = [
    (2, 4),
    (16, 2),
    (32, 3),
    (4, 5),
    (64, 6),
    (256, 10),
    (512, 111),
    (1, 112),
    (8, 113),
    (128, 114),
    (0x1_0000, 30),
    (0x2_0000, 31),
    (0x4_0000, 32),
    (0x8_0000, 33),
    (0x10_0000, 34),
    (0x20_0000, 35),
    (0x400, 120),
    (0x800, 121),
    (0x1000, 122),
    (0x2000, 123),
];
const BOW: i64 = 11;

/// A worn piece: its cards and enchants (real items only), and its random options (`EnumVAR` number and value).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Piece {
    pub id: u32,
    pub worn: u32,
    pub refine: u8,
    pub grade: u8,
    pub cards: Vec<u32>,
    pub options: Vec<(u16, i16)>,
}

/// What is worn, and what of its wearer the effects ask about: the status numbers by ID, the job and the skills learned.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Worn {
    pub pieces: Vec<Piece>,
    pub status: HashMap<i64, i64>,
    pub job: u16,
    pub skills: HashMap<u16, u16>,
}

/// The headings the lines go under. The table has seven; the battle lines about sizes and classes, and the skills gear
/// lets one use, have their own here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Stats,
    Ability,
    Battle,
    Size,
    Class,
    Element,
    Race,
    Skill,
    Granted,
    Special,
}

/// One line: "+10%" and "Phys. Dmg vs Boss class". The value is empty for what gear either gives or doesn't.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub section: Section,
    pub label: String,
    pub value: String,
    /// Better for the wearer, by the table's own order of a line's two signs.
    pub good: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Totals {
    pub lines: Vec<Line>,
    /// Calls no line shows, for the dev tool.
    pub strays: Vec<String>,
}

/// How a line's calls add up.
#[derive(Clone, Copy, PartialEq)]
enum Sum {
    Add,
    One,
    Max,
}

/// What splits a line: each skill, group of skills or number gets its own.
#[derive(Clone, Copy, PartialEq)]
enum Split {
    Skill,
    /// A skill whose damage is raised, which may go by another's name or not show (`ADSkill`).
    Damage,
    Group,
    Number,
}

/// A line of EquipmentPropertiesOrder.
struct Row {
    section: Section,
    name: String,
    /// The helpers that raise it and lower it.
    calls: [Option<String>; 2],
    /// The argument that holds the amount (1 is the first; 0: the call itself counts).
    amount: usize,
    sum: Sum,
    /// Arguments that have to be these numbers.
    needs: Vec<(usize, i64)>,
    split: Option<(usize, Split)>,
    signs: [String; 2],
    option: Option<i64>,
    range: [Option<f64>; 2],
    divide: f64,
    decimals: usize,
    /// Of the lines that share this, only the first with something to show does.
    only: Option<String>,
}

/// A helper's call: its name and numbers.
#[derive(Clone, Debug)]
struct Call(String, Vec<Option<f64>>);

pub struct Tables {
    lua: Lua,
    rows: Vec<Row>,
    calls: Rc<RefCell<Vec<Call>>>,
    /// The base game's numbers for what the pieces themselves have (`AddExtParam`'s second argument).
    own: HashMap<&'static str, i64>,
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(number) => Some(*number as f64),
        Value::Number(number) => Some(*number),
        _ => None,
    }
}

impl Tables {
    /// Reads the tables with `read` (a data path to its bytes).
    pub fn load(read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Self> {
        let lua = run_loader(read, TABLES)?;
        exec_bytes(&lua, ENUM_VAR, read(ENUM_VAR)?)?;
        // A name this data's EnumVAR lacks: no option and no number is -1, so its line never shows.
        lua.load("setmetatable(EnumVAR, { __index = function() return { -1, -1 } end })").exec().map_err(lua_error)?;
        exec_bytes(&lua, ORDER, read(ORDER)?)?;
        Self::new(lua).map_err(lua_error)
    }

    fn new(lua: Lua) -> mlua::Result<Self> {
        let globals = lua.globals();
        let mut rows = Vec::new();
        for (group, table) in globals.get::<Table>("EquipmentPropertiesOrder")?.sequence_values::<Table>().enumerate() {
            for row in table?.get::<Table>("order")?.sequence_values::<Table>() {
                rows.extend(Row::read(group, &row?)?);
            }
        }
        let vars: Table = globals.get("EnumVAR")?;
        let mut own = HashMap::new();
        for name in [
            "VAR_STRAMOUNT",
            "VAR_INTAMOUNT",
            "VAR_VITAMOUNT",
            "VAR_DEXAMOUNT",
            "VAR_AGIAMOUNT",
            "VAR_LUKAMOUNT",
            "VAR_ITEMDEFPOWER",
            "VAR_MDEFPOWER",
            "VAR_ATTPOWER",
            "VAR_ATTMPOWER",
            "VAR_PATKAMOUNT",
            "VAR_SMATKAMOUNT",
            "VAR_RESAMOUNT",
            "VAR_MRESAMOUNT",
        ] {
            own.insert(name, vars.get::<Table>(name)?.get(2)?);
        }
        // Data from before the fourth classes has no traits.
        for name in TRAITS {
            if let Ok(var) = vars.get::<Table>(name) {
                own.insert(name, var.get(2)?);
            }
        }
        // Every helper the tables call and Lua doesn't have only notes its call.
        let calls = Rc::new(RefCell::new(Vec::new()));
        let noted = calls.clone();
        let helper = lua.create_function(move |lua, (_, name): (Value, String)| {
            let calls = noted.clone();
            lua.create_function(move |_, args: MultiValue| {
                calls.borrow_mut().push(Call(name.clone(), args.iter().map(number).collect()));
                Ok(0)
            })
        })?;
        let meta = lua.create_table()?;
        meta.set("__index", helper)?;
        globals.set_metatable(Some(meta))?;
        Ok(Self { lua, rows, calls, own })
    }

    /// Every item (and card) and every set in the tables, for the dev tool.
    pub fn ids(&self) -> [Vec<u32>; 2] {
        ["Item", "Combiitem"].map(|name| {
            let table = self.lua.globals().get::<Table>(name).ok();
            let mut ids: Vec<u32> = table.iter().flat_map(|table| table.pairs::<u32, Table>().flatten().map(|(id, _)| id)).collect();
            ids.sort_unstable();
            ids
        })
    }

    /// A set's items, for the dev tool.
    pub fn set_items(&self, set: u32) -> Vec<u32> {
        self.entry("Combiitem", set).and_then(|set| set.get::<Vec<u32>>("Item").ok()).unwrap_or_default()
    }

    fn entry(&self, table: &str, id: u32) -> Option<Table> {
        self.lua.globals().raw_get::<Table>(table).ok()?.raw_get::<Option<Table>>(id).ok()?
    }

    /// The lines for what is worn, in the table's order. `skill` names a skill.
    pub fn totals(&self, worn: &Worn, skill: &dyn Fn(u32) -> String) -> Totals {
        self.calls.borrow_mut().clear();
        if let Err(error) = self.set_getters(worn) {
            eprintln!("equipment attributes: {error}");
            return Totals::default();
        }
        for piece in &worn.pieces {
            self.add_own(piece);
            let place = places(piece.worn).next().unwrap_or(0);
            for id in std::iter::once(piece.id).chain(piece.cards.iter().copied()) {
                self.start(self.entry("Item", id), place);
            }
        }
        // A set counts once, with all its items worn (cards too).
        let mut have: HashMap<u32, usize> = HashMap::new();
        for id in worn.pieces.iter().flat_map(|piece| std::iter::once(piece.id).chain(piece.cards.iter().copied())) {
            *have.entry(id).or_default() += 1;
        }
        let sets: BTreeSet<u32> = have.keys().filter_map(|&id| self.entry("Item", id)?.get::<Option<Vec<u32>>>("Combiitem").ok()?).flatten().collect();
        for set in sets {
            let mut left = have.clone();
            let items = self.set_items(set);
            let whole = !items.is_empty() && items.iter().all(|id| left.get_mut(id).is_some_and(|count| std::mem::replace(count, count.saturating_sub(1)) > 0));
            if whole {
                self.start(self.entry("Combiitem", set), 0);
            }
        }
        self.read_calls(worn, skill)
    }

    /// Runs an entry's effect. One that fails keeps what it gave before that, as in the game.
    fn start(&self, entry: Option<Table>, place: i64) {
        let Some(effect) = entry.and_then(|entry| entry.get::<Function>("OnStartEquip").ok()) else { return };
        let _ = self.lua.globals().raw_set("VigridPlace", place);
        if let Err(error) = effect.call::<()>(()) {
            self.calls.borrow_mut().push(Call(format!("error: {error}"), Vec::new()));
        }
    }

    /// The helpers that answer a question, for this wearer. Any other gives 0: no buff on, no premium service.
    fn set_getters(&self, worn: &Worn) -> mlua::Result<()> {
        let lua = &self.lua;
        let set = |name: &str, function: Function| lua.globals().raw_set(name, function);
        let mut at: HashMap<i64, [i64; 6]> = HashMap::new();
        for piece in &worn.pieces {
            let entry = self.entry("Item", piece.id);
            let kind = entry.as_ref().and_then(|entry| entry.get::<String>("Type").ok()).unwrap_or_default();
            let stat = |field: usize| entry.as_ref().and_then(|entry| entry.get::<Table>("Stat").ok()?.get::<Option<i64>>(field).ok()?).unwrap_or(0);
            let (class, weapon, armor) = match kind.as_str() {
                "Mweapon" => (stat(2), stat(11), 0),
                "Rweapon" => (stat(1), stat(9), 0),
                "armor" => (0, 0, stat(11)),
                _ => (0, 0, 0),
            };
            for place in places(piece.worn) {
                at.insert(place, [piece.refine.into(), piece.grade.into(), piece.id.into(), class, weapon, armor]);
            }
        }
        let at = Rc::new(at);
        let getters = ["GetRefineLevel", "GetEquipGradeLevel", "GetItemIDLocation", "GetWeaponClass", "GetEquipWeaponLv", "GetEquipArmorLv"];
        for (field, name) in getters.into_iter().enumerate() {
            let at = at.clone();
            set(name, lua.create_function(move |_, place: Option<i64>| Ok(place.and_then(|place| at.get(&place)).map_or(0, |piece| piece[field])))?)?;
        }
        set("GetLocation", lua.create_function(|lua, _: MultiValue| lua.globals().raw_get::<i64>("VigridPlace"))?)?;
        let (status, job) = (worn.status.clone(), i64::from(worn.job));
        set(
            "get",
            lua.create_function(move |_, id: i64| {
                let id = STATS.iter().find(|(range, _)| range.contains(&id)).map_or(id, |(range, first)| id - range.start() + first);
                Ok(if id == JOB { job } else { status.get(&id).copied().unwrap_or(0) })
            })?,
        )?;
        let pure = pure_job(worn.job);
        set("GetPureJob", lua.create_function(move |_, _: MultiValue| Ok(pure))?)?;
        let skills = worn.skills.clone();
        set("GetSkillLevel", lua.create_function(move |_, id: u16| Ok(skills.get(&id).copied().unwrap_or(0)))?)?;
        // What an effect keeps for its set to ask.
        let kept = Rc::new(RefCell::new(HashMap::<i64, f64>::new()));
        let keep = kept.clone();
        set(
            "SetEquipTempValue",
            lua.create_function(move |_, (slot, value): (i64, f64)| {
                keep.borrow_mut().insert(slot, value);
                Ok(())
            })?,
        )?;
        set("GetEquipTempValue", lua.create_function(move |_, slot: i64| Ok(kept.borrow().get(&slot).copied().unwrap_or(0.0)))?)
    }

    /// What a piece has by itself (`Stat`: its attack, defense and stats) and what its refine adds.
    fn add_own(&self, piece: &Piece) {
        let Some(entry) = self.entry("Item", piece.id) else { return };
        let Ok(stat) = entry.get::<Table>("Stat") else { return };
        let kind = entry.get::<String>("Type").unwrap_or_default();
        let field = |field: usize| stat.get::<Option<i64>>(field).ok().flatten().unwrap_or(0);
        let refined = |table: &str, level: i64| -> i64 {
            let bonus =
                self.lua.globals().raw_get::<Table>("RefiningBonus").and_then(|bonus| bonus.get::<Table>(table)?.get::<Table>(level)?.get(piece.refine));
            bonus.unwrap_or(0)
        };
        let add = |name: &str, value: i64| {
            if let Some(&own) = self.own.get(name).filter(|_| value != 0) {
                self.calls.borrow_mut().push(Call("AddExtParam".into(), vec![Some(0.0), Some(own as f64), Some(value as f64)]));
            }
        };
        let stats = |first: usize, level: usize| {
            let names = ["VAR_STRAMOUNT", "VAR_INTAMOUNT", "VAR_VITAMOUNT", "VAR_DEXAMOUNT", "VAR_AGIAMOUNT", "VAR_LUKAMOUNT"];
            for (n, name) in names.into_iter().enumerate() {
                add(name, field(first + n));
            }
            // After the six comes the piece's level, then the traits. (An armor's magic defense is before its level.)
            for (n, name) in TRAITS.into_iter().enumerate() {
                add(name, field(level + 1 + n));
            }
        };
        let weapon = |class: i64, level: i64, attack: i64, magic: i64| {
            let bonus = refined("WEAPON_ATK", level);
            // The grade's share of the refine bonus, in tenths.
            let grade = ["GRADE_MAGIC", "GRADE_RARE", "GRADE_EPIC", "GRADE_UNIQUE"].get(usize::from(piece.grade).wrapping_sub(1));
            let share = |name: &str| -> i64 {
                let grades = self.lua.globals().raw_get::<Table>("GradeBonus").and_then(|bonus| bonus.get::<Table>("NORMAL_WEAPON"));
                grade.and_then(|grade| grades.ok()?.get::<Table>(*grade).ok()?.get(name).ok()).unwrap_or(0)
            };
            add("VAR_ATTPOWER", attack + bonus + bonus * share("REFINING_WEAPON_ATK_MULTIPLE") / 10);
            // The server adds no magic attack for a refined bow.
            let refined_magic = if class == BOW { 0 } else { bonus + bonus * share("REFINING_WEAPON_MATK_MULTIPLE") / 10 };
            add("VAR_ATTMPOWER", magic + refined_magic);
            for name in ["VAR_PATKAMOUNT", "VAR_SMATKAMOUNT"] {
                add(name, refined("WEAPON_ADV_ATK", level));
            }
        };
        match kind.as_str() {
            "Mweapon" => {
                weapon(field(2), field(11), field(3), field(4));
                stats(5, 11);
            }
            "Rweapon" => {
                weapon(field(1), field(9), field(2), 0);
                stats(3, 9);
            }
            "armor" => {
                add("VAR_ITEMDEFPOWER", field(1) + refined("ARMOR_DEF", field(11)));
                add("VAR_MDEFPOWER", field(10));
                stats(2, 11);
                for name in ["VAR_RESAMOUNT", "VAR_MRESAMOUNT"] {
                    add(name, refined("ARMOR_RES", field(11)));
                }
            }
            _ => {}
        }
    }

    /// The noted calls and the random options, added up into lines.
    fn read_calls(&self, worn: &Worn, skill: &dyn Fn(u32) -> String) -> Totals {
        let calls = self.calls.borrow();
        let mut used = vec![false; calls.len()];
        let mut lines = Vec::new();
        let mut shown: HashSet<&str> = HashSet::new();
        for row in &self.rows {
            // Each part of a split line, in the order first met.
            let mut parts: Vec<(i64, f64)> = Vec::new();
            for (call, used) in calls.iter().zip(&mut used) {
                let Some((part, amount)) = row.takes(call) else { continue };
                *used = true;
                let at = parts.iter().position(|&(key, _)| key == part).unwrap_or_else(|| {
                    parts.push((part, 0.0));
                    parts.len() - 1
                });
                let total = &mut parts[at].1;
                *total = match row.sum {
                    Sum::Add => *total + amount,
                    Sum::One => 1.0,
                    Sum::Max if amount.abs() > total.abs() => amount,
                    Sum::Max => *total,
                };
            }
            // An option's value is the number shown, so it takes the line's scale.
            let options = worn.pieces.iter().flat_map(|piece| &piece.options).filter(|(id, _)| Some(i64::from(*id)) == row.option);
            let given: f64 = options.map(|&(_, value)| f64::from(value) * row.divide).sum();
            if given != 0.0 {
                match parts.iter_mut().find(|(key, _)| *key == 0) {
                    Some((_, total)) => *total += given,
                    None => parts.push((0, given)),
                }
            }
            for (part, total) in parts {
                let Some(mut line) = self.line(row, part, total, skill) else { continue };
                if row.only.as_deref().is_some_and(|only| !shown.insert(only)) {
                    continue;
                }
                line.label = line.label.split_whitespace().collect::<Vec<_>>().join(" ");
                lines.push(line);
            }
        }
        let mut strays: Vec<String> = calls.iter().zip(used).filter(|(_, used)| !used).map(|(Call(name, args), _)| format!("{name}{args:?}")).collect();
        strays.sort();
        strays.dedup();
        Totals { lines, strays }
    }

    fn line(&self, row: &Row, part: i64, total: f64, skill: &dyn Fn(u32) -> String) -> Option<Line> {
        let mut total = total / row.divide;
        if let Some(least) = row.range[0] {
            total = total.max(least);
        }
        if let Some(most) = row.range[1] {
            total = total.min(most);
        }
        let value = format!("{:.*}", row.decimals, total.abs());
        if value.parse::<f64>().is_ok_and(|value| value == 0.0) {
            return None;
        }
        let part = match row.split {
            None => String::new(),
            Some((_, Split::Number)) => part.to_string(),
            Some((_, Split::Skill)) => skill(part as u32),
            Some((_, Split::Damage)) => match self.lua.globals().raw_get::<Table>("ADSkill").and_then(|table| table.get::<Option<u32>>(part)) {
                Ok(Some(0)) => return None,
                Ok(Some(other)) => skill(other),
                _ => skill(part as u32),
            },
            Some((_, Split::Group)) => {
                let group = self.entry("SkillGroup", part as u32).map(|group| group.sequence_values::<u32>().flatten().map(skill).collect::<Vec<_>>());
                group.map(|skills| skills.join(", ") + " ").unwrap_or_default()
            }
        };
        let good = total > 0.0;
        let text = row.name.replace("{sym}", &row.signs[usize::from(!good)]).replace("{val}", &thousands(&value)).replace("{sep}", &part);
        let (value, label) = text.split_once('#').unwrap_or(("", &text));
        Some(Line { section: row.section, label: label.to_owned(), value: value.trim().to_owned(), good })
    }
}

/// "23300" as "23,300".
fn thousands(number: &str) -> String {
    let (whole, rest) = number.split_at(number.find('.').unwrap_or(number.len()));
    let mut text = String::new();
    for (n, digit) in whole.chars().enumerate() {
        if n > 0 && (whole.len() - n).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text + rest
}

/// The tables' numbers for where a piece is worn, its main place first.
fn places(worn: u32) -> impl Iterator<Item = i64> {
    // A two-handed weapon is only in the weapon's hand.
    let worn = if worn & 34 == 34 { worn & !32 } else { worn };
    PLACES.into_iter().filter(move |(bit, _)| worn & bit != 0).map(|(_, place)| place)
}

/// The first class a job comes from (1 Swordman, 2 Mage, 3 Archer, 4 Acolyte, 5 Merchant, 6 Thief), 0 for any other.
fn pure_job(job: u16) -> i64 {
    // Novice to Dancer and the mounted Crusader; high and baby jobs follow the same order.
    const FIRST: [i64; 22] = [0, 1, 2, 3, 4, 5, 6, 1, 4, 2, 5, 3, 6, 1, 1, 4, 2, 6, 5, 3, 3, 1];
    const THIRD: [i64; 13] = [1, 2, 3, 4, 5, 6, 1, 2, 3, 3, 4, 5, 6];
    const FOURTH: [i64; 13] = [1, 5, 6, 2, 4, 3, 1, 5, 6, 2, 4, 3, 3];
    let of = |list: &[i64], first: u16| list.get(usize::from(job - first)).copied().unwrap_or(0);
    match job {
        0..=21 => of(&FIRST, 0),
        4001..=4022 => of(&FIRST, 4001),
        4023..=4044 => of(&FIRST, 4023),
        4054..=4059 => of(&THIRD[..6], 4054),
        4060..=4065 => of(&THIRD[..6], 4060),
        4066..=4072 => of(&THIRD[6..], 4066),
        4073..=4079 => of(&THIRD[6..], 4073),
        4080..=4087 => of(&[1, 1, 1, 1, 3, 3, 5, 5], 4080),
        4096..=4108 => of(&THIRD, 4096),
        4252..=4264 => of(&FOURTH, 4252),
        4278..=4281 => of(&[3, 5, 1, 1], 4278),
        _ => 0,
    }
}

impl Row {
    /// A line of the table; none for one that names no helper.
    fn read(group: usize, row: &Table) -> mlua::Result<Option<Self>> {
        let text = |value: Option<mlua::LuaString>| value.map(|text| decode(&text));
        let (Some(name), Some(calls)) = (text(row.get("name")?), row.get::<Option<Table>>("func")?) else { return Ok(None) };
        let calls = [text(calls.get(1)?), text(calls.get(2)?)];
        let (amount, sum) = match row.get::<Option<Table>>("val")?.and_then(|table| table.pairs::<usize, i64>().flatten().next()) {
            Some((amount, 1)) => (amount, Sum::One),
            Some((amount, 2)) => (amount, Sum::Max),
            Some((amount, _)) => (amount, Sum::Add),
            None => return Ok(None),
        };
        let mut needs = Vec::new();
        if let Some(table) = row.get::<Option<Table>>("cond")? {
            needs.extend(table.pairs::<usize, i64>().flatten());
        }
        let split = row.get::<Option<Table>>("sep")?.and_then(|table| table.pairs::<usize, String>().flatten().next()).map(|(at, kind)| {
            let kind = match kind.as_str() {
                "GetSkillName" => Split::Skill,
                "GetAddDamageSkillName" => Split::Damage,
                "GetSkillGroup" => Split::Group,
                _ => Split::Number,
            };
            (at, kind)
        });
        let signs = row.get::<Option<Table>>("sym")?;
        let sign = |n: usize| -> mlua::Result<String> { Ok(signs.as_ref().map(|signs| signs.get(n)).transpose()?.and_then(text).unwrap_or_default()) };
        let how = row.get::<Option<Table>>("valOpt")?;
        let how = |n: i64| -> mlua::Result<Option<f64>> { how.as_ref().map_or(Ok(None), |how| how.get(n)) };
        let helper = calls[0].as_deref().unwrap_or_default();
        let section = match group {
            0 => Section::Stats,
            1 => Section::Ability,
            2 if helper.to_lowercase().contains("class") => Section::Class,
            2 if helper.contains("_Size") => Section::Size,
            2 => Section::Battle,
            3 => Section::Element,
            4 => Section::Race,
            5 if helper == "EnableSkill" => Section::Granted,
            5 => Section::Skill,
            _ => Section::Special,
        };
        Ok(Some(Self {
            section,
            name,
            amount,
            sum,
            needs,
            split,
            signs: [sign(1)?, sign(2)?],
            option: row.get("rndOpt")?,
            range: [how(0)?, how(1)?],
            divide: how(2)?.filter(|divide| *divide > 0.0).unwrap_or(1.0),
            decimals: how(3)?.unwrap_or(0.0) as usize,
            only: text(row.get("uniq1")?),
            calls,
        }))
    }

    /// The part of the line a call goes to and what it adds, if it is one of this line's.
    fn takes(&self, Call(name, args): &Call) -> Option<(i64, f64)> {
        let side = self.calls.iter().position(|call| call.as_ref() == Some(name))?;
        // These name the item that gives it first, which the table doesn't count.
        let args = if name.starts_with("SubSFCTEquip") || name.starts_with("AddSFCTEquip") { args.get(1..)? } else { args };
        let arg = |at: usize| at.checked_sub(1).and_then(|at| args.get(at).copied().flatten());
        if !self.needs.iter().all(|&(at, number)| arg(at) == Some(number as f64)) {
            return None;
        }
        let part = self.split.map_or(0, |(at, _)| arg(at).unwrap_or(0.0) as i64);
        let amount = if self.amount == 0 { 1.0 } else { arg(self.amount)? };
        Some((part, if side == 0 { amount } else { -amount }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two small tables of our own in the shape of the game's.
    fn tables() -> Tables {
        let items = r#"
            Item = {
                [1] = { Type = "Mweapon", Stat = { 0, 2, 100, 20, 1, 0, 0, 0, 0, 0, 5 }, OnStartEquip = function()
                    local refine = GetRefineLevel(GetLocation())
                    AddExtParam(0, 41, refine)
                    SubSpellDelay(5)
                    if refine >= 10 then ClassAddDamage(1, 1, 20) end
                    if get(11) >= 200 and get(32) >= 90 and get(19) == 7 then EnableSkill(5, 3) end
                end },
                [2] = { Type = "armor", Combiitem = { 90, 91 }, Stat = { 10, 0, 0, 0, 0, 3, 0, 0, 0, 0, 2, 0, 9, 0, 0, 0, 0 }, OnStartEquip = function()
                    if GetPureJob() == 1 then AddSpellDelay(20) end
                    AddDamage_SKID(1, 8, 10)
                    AddDamage_SKID(1, 9, 10)
                    SubSFCTEquipAmount(2, 500, 0)
                    Unheard(1)
                end },
                [3] = { Type = "card", Combiitem = { 90 }, OnStartEquip = function()
                    ClassAddDamage(1, 1, GetRefineLevel(GetLocation()))
                    EnableSkill(5, 1)
                    broken = nil + 1
                end },
            }
            Combiitem = {
                [90] = { Item = { 2, 3 }, OnStartEquip = function() IgnoreAll(1) AddIgnore(1, GetSkillLevel(5)) end },
                [91] = { Item = { 2, 4 }, OnStartEquip = function() AddExtParam(0, 41, 9000) end },
            }
            RefiningBonus = {
                WEAPON_ATK = { [5] = { [10] = 80 } }, WEAPON_ADV_ATK = { [5] = { [10] = 20 } },
                ARMOR_DEF = { [2] = { [4] = 5 } }, ARMOR_RES = { [2] = { [4] = 8 } },
            }
            GradeBonus = { NORMAL_WEAPON = { GRADE_UNIQUE = { REFINING_WEAPON_ATK_MULTIPLE = 10, REFINING_WEAPON_MATK_MULTIPLE = 10 } } }
        "#;
        let vars = r#"
            EnumVAR = {
                VAR_STRAMOUNT = { 3, 103 }, VAR_INTAMOUNT = { 4, 104 }, VAR_VITAMOUNT = { 5, 105 }, VAR_DEXAMOUNT = { 6, 106 },
                VAR_AGIAMOUNT = { 7, 107 }, VAR_LUKAMOUNT = { 8, 108 }, VAR_ITEMDEFPOWER = { 9, 45 }, VAR_MDEFPOWER = { 10, 47 },
                VAR_ATTPOWER = { 17, 41 }, VAR_ATTMPOWER = { 18, 200 }, VAR_PATKAMOUNT = { 19, 242 }, VAR_SMATKAMOUNT = { 20, 243 },
                VAR_SPLAMOUNT = { 23, 251 }, VAR_RESAMOUNT = { 21, 244 }, VAR_MRESAMOUNT = { 22, 245 }, CRIT = { 30, 52 },
            }
        "#;
        let order = r##"
            local function stat(name, var, how)
                return { name = name, func = { "AddExtParam", "SubExtParam" }, val = { [3] = 0 }, cond = { 0, var[2] }, sym = { "+", "-" }, rndOpt = var[1], valOpt = how }
            end
            EquipmentPropertiesOrder = {
                { order = { stat("{sym}{val}#STR", EnumVAR.VAR_STRAMOUNT), stat("{sym}{val}#AGI", EnumVAR.VAR_AGIAMOUNT), stat("{sym}{val}#RES", EnumVAR.VAR_RESAMOUNT), stat("{sym}{val}#SPL", EnumVAR.VAR_SPLAMOUNT),
                    stat("{sym}{val}#Unknown", EnumVAR.NOT_IN_THIS_DATA) } },
                { order = {
                    stat("{sym}{val}#ATK", EnumVAR.VAR_ATTPOWER), stat("{sym}{val}#MATK", EnumVAR.VAR_ATTMPOWER), stat("{sym}{val}#DEF", EnumVAR.VAR_ITEMDEFPOWER),
                    stat("{sym}{val}#CRI", EnumVAR.CRIT, { [2] = 10, [3] = 0 }),
                    { name = "{val}%#{sym} After Skill Delay", func = { "SubSpellDelay", "AddSpellDelay" }, val = { 0 }, sym = { "Decreased", "Increased" } },
                    { name = "{val}s#{sym} {sep}Fixed Casting Time", func = { "SubSFCTEquipAmount" }, val = { 0 }, sym = { "Decreased", "Increased" }, sep = { [2] = "GetSkillGroup" }, valOpt = { [2] = 1000, [3] = 1 } },
                } },
                { order = {
                    { name = "{sym}{val}%#Phys. Dmg vs Boss class", func = { "ClassAddDamage", "ClassSubDamage" }, val = { [3] = 0 }, cond = { 1, 1 }, sym = { "+", "-" } },
                    { name = "{sym}100%#Ignore DEF", func = { "IgnoreAll" }, val = { [0] = 1 }, cond = { 1 }, sym = { "", "-" }, uniq1 = "def" },
                    { name = "{sym}{val}%#Ignore DEF", func = { "AddIgnore" }, val = { [2] = 0 }, cond = { 1 }, sym = { "", "-" }, uniq1 = "def" },
                } },
                { order = {} }, { order = {} },
                { order = {
                    { name = "{val}%#{sym} Damage of {sep}", func = { "AddDamage_SKID" }, val = { [3] = 0 }, cond = { 1 }, sym = { "Increased", "Decreased" }, sep = { [2] = "GetAddDamageSkillName" } },
                    { name = "Lvl {val}#{sym} the use of {sep}", func = { "EnableSkill" }, val = { [2] = 2 }, sym = { "Enables", "Clear" }, sep = { "GetSkillName" } },
                } },
            }
            ADSkill = { [8] = 7, [9] = 0 }
        "##;
        let read = |file: &str| -> io::Result<Vec<u8>> {
            Ok(match file {
                // The game's file may only load others, as Vigrid's does.
                TABLES => b"dofile('data/luafiles514/lua files/EquipmentProperties/Base.lub')".to_vec(),
                ENUM_VAR => vars.into(),
                ORDER => order.into(),
                "data\\luafiles514\\lua files\\equipmentproperties\\base.lub" => items.into(),
                _ => return Err(io::ErrorKind::NotFound.into()),
            })
        };
        Tables::load(&read).unwrap()
    }

    fn lines(tables: &Tables, worn: &Worn) -> Vec<String> {
        tables.totals(worn, &|skill| format!("Skill{skill}")).lines.into_iter().map(|line| format!("{}|{}", line.value, line.label)).collect()
    }

    #[test]
    fn a_weapon_gives_its_own_attack_its_refine_and_its_grade() {
        let tables = tables();
        let mut worn = Worn { pieces: vec![Piece { id: 1, worn: 2, refine: 10, grade: 4, ..Default::default() }], ..Default::default() };
        // 100 of its own, 80 for +10, as much again for grade A, and 10 from its effect.
        assert_eq!(lines(&tables, &worn), ["+1|STR", "+270|ATK", "+180|MATK", "5%|Decreased After Skill Delay", "+20%|Phys. Dmg vs Boss class"]);
        worn.pieces[0].grade = 0;
        worn.pieces[0].refine = 0;
        assert_eq!(lines(&tables, &worn), ["+1|STR", "+100|ATK", "+20|MATK", "5%|Decreased After Skill Delay"]);
        // The skill comes only to the right wearer.
        worn.status = HashMap::from([(11, 200), (13, 90)]);
        worn.job = 7;
        assert_eq!(lines(&tables, &worn).last().unwrap(), "Lvl 3|Enables the use of Skill5");
    }

    #[test]
    fn cards_sets_and_options_add_to_the_same_lines() {
        let tables = tables();
        let armor = Piece { id: 2, worn: 16, refine: 4, cards: vec![3], options: vec![(30, 7), (7, -5), (3, 2)], ..Default::default() };
        let mut worn = Worn { pieces: vec![armor], job: 7, skills: HashMap::from([(5, 30)]), ..Default::default() };
        let totals = tables.totals(&worn, &|skill| format!("Skill{skill}"));
        let lines: Vec<String> = totals.lines.iter().map(|line| format!("{}|{}", line.value, line.label)).collect();
        assert_eq!(
            lines,
            [
                "+2|STR",
                // 3 of the armor's own and an option's -5.
                "-2|AGI",
                "+8|RES",
                // The second of the six traits after its level.
                "+9|SPL",
                "+15|DEF",
                // An option's number is the one shown, though a call gives tenths.
                "+7|CRI",
                "20%|Increased After Skill Delay",
                "0.5s|Decreased Fixed Casting Time",
                // The card asks for its armor's refine.
                "+4%|Phys. Dmg vs Boss class",
                // The set's 100% hides its 30%.
                "100%|Ignore DEF",
                // A damage bonus goes by the shown skill's name, or not at all.
                "10%|Increased Damage of Skill7",
                "Lvl 1|Enables the use of Skill5",
            ]
        );
        assert!(!totals.lines[1].good && totals.lines[0].good);
        assert!(!totals.lines[6].good && totals.lines[7].good);
        // What no line takes is told: a helper and a number (MRES) the table doesn't list, and the card's own mistake.
        assert_eq!(totals.strays.len(), 3);
        assert!(totals.strays.iter().any(|stray| stray.starts_with("Unheard")));
        // Without the card there's no set; nothing worn gives nothing.
        worn.pieces[0].cards.clear();
        assert!(!lines_have(&tables, &worn, "Ignore DEF"));
        assert_eq!(tables.totals(&Worn::default(), &|_| String::new()), Totals::default());
    }

    fn lines_have(tables: &Tables, worn: &Worn, label: &str) -> bool {
        lines(tables, worn).iter().any(|line| line.ends_with(label))
    }

    #[test]
    fn a_two_handed_weapon_is_in_one_hand() {
        assert_eq!(places(34).collect::<Vec<_>>(), [4]);
        assert_eq!(places(32).collect::<Vec<_>>(), [3]);
        // A helm over the top and the middle asks by its top place.
        assert_eq!(places(256 | 512).next(), Some(10));
    }

    #[test]
    fn jobs_come_from_their_first_class() {
        for (job, first) in
            [(0, 0), (1, 1), (9, 2), (12, 6), (18, 5), (4008, 1), (4030, 1), (4060, 1), (4069, 3), (4100, 5), (4252, 1), (4257, 3), (4260, 6), (4300, 0)]
        {
            assert_eq!(pure_job(job), first, "job {job}");
        }
    }

    #[test]
    fn long_numbers_get_commas() {
        assert_eq!(["7", "999", "23300", "1234567", "1500.5"].map(thousands), ["7", "999", "23,300", "1,234,567", "1,500.5"]);
    }
}
