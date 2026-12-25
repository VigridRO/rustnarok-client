//! The Rune Tablet (the Rune Stones open it): rune sets to activate from their runes, upgrade and put on, the runes
//! themselves, and items decomposed into the materials. The server opens it, and lets the player do nothing else until
//! it hears of the close (`Game::close_rune_tablet`). It has the Glass look whatever the skin.
//!
//! rathena `rune_tablet.cpp`.

mod draw;

pub use draw::Look;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::lua::rune::{Category, Cost, MOST_LEVEL, Recipe, Set, Tables};
use rustnarok_client::net::{InventoryItem, RuneRequest};
use rustnarok_client::text::Font;

use crate::glass;
use crate::item_card::{GOOD, RED};
use crate::render::{Gpu, Texture};
use crate::window::{Frame, ScrollBar, Thumb, TitleHit, wrap};
use crate::{UI, contains, inventory};

pub const SIZE: [f32; 2] = [760.0, 546.0];
const HOME: [f32; 2] = [132.0, 96.0];
const PAGE: [f32; 4] = [16.0, 46.0, 112.0, 26.0];
const PAGE_PITCH: f32 = 116.0;
const CATEGORY: [f32; 2] = [50.0, 26.0];
const CATEGORY_PITCH: f32 = 54.0;
const RIGHT: f32 = 744.0;
/// The list down the left, and its rows.
const LIST: [f32; 2] = [16.0, 84.0];
const LIST_WIDTH: f32 = 230.0;
const ROW: f32 = 44.0;
const ROW_PITCH: f32 = 48.0;
const ROWS: usize = 8;
/// The cards on the right.
const CARD_X: f32 = 262.0;
const CARD_W: f32 = RIGHT - CARD_X;
const SET_CARD: [f32; 4] = [CARD_X, 84.0, CARD_W, 172.0];
const EFFECTS: [f32; 4] = [CARD_X, 262.0, 238.0, 160.0];
const COSTS: [f32; 4] = [506.0, 262.0, 238.0, 160.0];
const REWARDS: [f32; 4] = [CARD_X, 428.0, CARD_W, 74.0];
const RUNE_CARD: [f32; 4] = [CARD_X, 84.0, CARD_W, 258.0];
const RUNE_COSTS: [f32; 4] = [CARD_X, 348.0, CARD_W, 154.0];
const ITEM_CARD: [f32; 4] = [CARD_X, 84.0, CARD_W, 112.0];
const GIVES: [f32; 4] = [CARD_X, 202.0, CARD_W, 190.0];
const GAVE: [f32; 4] = [CARD_X, 398.0, CARD_W, 104.0];
/// Where a card's rows start, under its title.
const CARD_TOP: f32 = 28.0;
const LINE: f32 = 16.0;
const EFFECT_LINES: usize = 8;
/// A set's emblem and a rune's picture.
const EMBLEM: [f32; 4] = [272.0, 90.0, 142.0, 160.0];
const PICTURE: [f32; 4] = [272.0, 93.0, 180.0, 240.0];
const SMALL_EMBLEM: [f32; 2] = [36.0, 40.0];
/// The right of the emblem: the runes, then the buttons.
const SET_TEXT: f32 = 430.0;
const SLOT_Y: f32 = 138.0;
const SLOT: f32 = 39.0;
const SLOT_PITCH: f32 = 46.0;
const MAIN: [f32; 4] = [SET_TEXT, 216.0, 150.0, 28.0];
const WEAR: [f32; 4] = [588.0, 216.0, 144.0, 28.0];
const RUNE_TEXT: f32 = 468.0;
const RUNE_MAIN: [f32; 4] = [RUNE_TEXT, 302.0, 160.0, 28.0];
const RUNE_SETS: f32 = 176.0;
const BREAK: [f32; 4] = [572.0, 354.0, 160.0, 28.0];
const MODE: [f32; 4] = [326.0, 154.0, 126.0, 26.0];
const REWARD: [f32; 3] = [274.0, 456.0, 38.0];
const REWARD_PITCH: f32 = 46.0;
/// A material with its count under it.
const CELL: [f32; 2] = [56.0, 60.0];
const CELL_SLOT: f32 = 36.0;
const FOOT: f32 = 510.0;
const ASK: [f32; 4] = [210.0, 190.0, 340.0, 150.0];
const YES: [f32; 4] = [250.0, 296.0, 120.0, 28.0];
const NO: [f32; 4] = [390.0, 296.0, 120.0, 28.0];
/// The server takes one upgrade a second, and shuts the window on one sent sooner.
const UPGRADE_WAIT: Duration = Duration::from_millis(1100);
/// An answer that never came is waited for no longer.
const GIVE_UP: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub enum Page {
    #[default]
    Sets,
    Runes,
    Decompose,
}

impl Page {
    const ALL: [(Self, &str); 3] = [(Self::Sets, "RUNE SETS"), (Self::Runes, "RUNES"), (Self::Decompose, "DECOMPOSE")];
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    Page(Page),
    Category(u16),
    /// A row of the list: a set, a rune, or an item by its place in the inventory.
    Row(u32),
    /// A rune on the set's page, and a set on the rune's.
    Rune(u32),
    Set(u32),
    Main,
    Wear,
    Mode(u8),
    Reward(u8),
    Yes,
    No,
    Window,
}

/// What a click asks the game to do.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Click {
    Send(RuneRequest),
    Close,
}

/// What the player has of a category.
#[derive(Debug, Default, Clone)]
struct Owned {
    runes: HashSet<u32>,
    /// The level and the failures of each active set.
    sets: HashMap<u32, (u16, u16)>,
    /// The last reward claimed of each set that has any; None until the server listed them.
    claimed: Option<HashMap<u32, u8>>,
}

pub struct Window {
    pub frame: Frame,
    tables: Option<Rc<Tables>>,
    owned: HashMap<u16, Owned>,
    /// The worn set and its category.
    worn: Option<(u16, u32)>,
    page: Page,
    category: u16,
    set: u32,
    rune: u32,
    /// The item to decompose, by its place in the inventory, and how: 1 for one, 2 for thirty.
    item: u16,
    mode: u8,
    first: usize,
    first_line: usize,
    thumbs: [Thumb; 2],
    /// The question that's up, and the last one answered with yes: the same thing again isn't asked.
    asked: Option<RuneRequest>,
    agreed: Option<RuneRequest>,
    /// When a request went out whose answer hasn't come, and when the last upgrade was answered.
    waiting: Option<Instant>,
    upgraded: Option<Instant>,
    /// How the last request went, and what the last item gave.
    note: Option<(String, [u8; 3])>,
    gave: Vec<(u32, u16)>,
    /// Kept up to date while it's open: the materials carried, the items that can be decomposed, and the set's effects.
    carried: HashMap<u32, u32>,
    stacks: Vec<InventoryItem>,
    lines: Vec<(String, Line)>,
}

/// A line of a set's effects: how many runes it needs, or what it does; whether that many are active.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Line {
    Needs(bool),
    Does(bool),
}

/// Whether the server takes `item` as a material: a plain one, not put on, not a favourite and not rented.
fn is_plain(item: &InventoryItem) -> bool {
    item.amount > 0
        && item.worn == 0
        && item.switch == 0
        && !item.favorite
        && item.expires == 0
        && item.refine == 0
        && item.grade == 0
        && !item.broken
        && item.cards == [0; 4]
        && item.options.is_empty()
}

/// The next reward to claim after slot `claimed`: 0 when none is left.
fn next_reward(rewards: &[u32], claimed: u8) -> u8 {
    (usize::from(claimed)..rewards.len()).find(|&slot| rewards[slot] != 0).map_or(0, |slot| slot as u8 + 1)
}

/// How many active runes reward `slot` takes; the first takes the set, and the last the ones before it.
fn reward_runes(slot: u8) -> usize {
    if (2..=6).contains(&slot) { usize::from(slot) } else { 0 }
}

impl Default for Window {
    fn default() -> Self {
        Self {
            frame: Frame::new(HOME, SIZE[0]),
            tables: None,
            owned: HashMap::new(),
            worn: None,
            page: Page::Sets,
            category: 0,
            set: 0,
            rune: 0,
            item: 0,
            mode: 1,
            first: 0,
            first_line: 0,
            thumbs: [Thumb::default(); 2],
            asked: None,
            agreed: None,
            waiting: None,
            upgraded: None,
            note: None,
            gave: Vec::new(),
            carried: HashMap::new(),
            stacks: Vec::new(),
            lines: Vec::new(),
        }
    }
}

impl Window {
    /// The server opened it. Gives what to ask: every category's lists.
    pub fn open(&mut self, tables: Rc<Tables>) -> Vec<RuneRequest> {
        self.frame.open = true;
        self.frame.minimized = false;
        let known = |category: u16| tables.categories.iter().any(|row| row.id == category);
        if !known(self.category) {
            self.category =
                self.worn.map(|(category, _)| category).filter(|&category| known(category)).or(tables.categories.first().map(|row| row.id)).unwrap_or(0);
        }
        (self.asked, self.agreed, self.waiting, self.note) = (None, None, None, None);
        self.gave.clear();
        let asks = tables.categories.iter().map(|category| RuneRequest::Lists(category.id)).collect();
        self.tables = Some(tables);
        asks
    }

    /// Whether it was open.
    pub fn close(&mut self) -> bool {
        (self.asked, self.waiting) = (None, None);
        self.drop_thumb();
        std::mem::take(&mut self.frame.open)
    }

    /// Esc on the question takes only that away.
    pub fn drop_question(&mut self) -> bool {
        self.asked.take().is_some()
    }

    fn table(&self) -> Option<&Category> {
        self.tables.as_ref()?.categories.iter().find(|category| category.id == self.category)
    }

    /// The categories the server has. It lists every set with rewards, so none where the client's data has them means
    /// that it doesn't take that category.
    fn categories(&self) -> impl Iterator<Item = &Category> {
        let tables = self.tables.as_deref();
        tables.into_iter().flat_map(move |tables| {
            tables.categories.iter().filter(|category| {
                let listed = self.owned.get(&category.id).and_then(|owned| owned.claimed.as_ref());
                let rewarded = || category.sets.iter().any(|set| tables.sets.get(set).is_some_and(|set| next_reward(&set.rewards, 0) != 0));
                let refused = listed.is_some_and(HashMap::is_empty) && rewarded();
                !category.sets.is_empty() && !refused
            })
        })
    }

    fn set(&self) -> Option<&Set> {
        self.tables.as_ref()?.sets.get(&self.set)
    }

    /// A set's level and failures; None while it isn't active.
    fn level(&self, set: u32) -> Option<(u16, u16)> {
        self.owned.get(&self.category)?.sets.get(&set).copied()
    }

    fn has_rune(&self, rune: u32) -> bool {
        self.owned.get(&self.category).is_some_and(|owned| owned.runes.contains(&rune))
    }

    /// How many of a set's runes are active, and how many it has.
    fn active(&self, set: &Set) -> [usize; 2] {
        [set.runes().filter(|&rune| self.has_rune(rune)).count(), set.runes().count()]
    }

    fn has_all(&self, cost: &Cost) -> bool {
        !cost.is_empty() && cost.iter().all(|&(item, amount)| self.carried.get(&item).copied().unwrap_or(0) >= amount)
    }

    fn stack(&self) -> Option<&InventoryItem> {
        self.stacks.iter().find(|item| item.index == self.item)
    }

    fn recipe(&self) -> Option<&Recipe> {
        self.tables.as_ref()?.recipes.get(&self.stack()?.id)?.get(usize::from(self.mode) - 1)
    }

    /// What the page's cost card lists.
    fn cost(&self) -> &[(u32, u32)] {
        let cost = match self.page {
            Page::Sets => self.set().and_then(|set| match self.level(self.set) {
                None => Some(&set.cost),
                Some((level, _)) => set.upgrades.get(usize::from(level)).map(|upgrade| &upgrade.cost),
            }),
            Page::Runes => self.tables.as_ref().and_then(|tables| tables.runes.get(&self.rune)).filter(|_| !self.has_rune(self.rune)).map(|rune| &rune.cost),
            Page::Decompose => None,
        };
        cost.map_or(&[], Vec::as_slice)
    }

    /// The page's main button: its words, what it sends, and whether it can.
    fn main(&self) -> Option<(String, RuneRequest, bool)> {
        let category = self.category;
        match self.page {
            Page::Sets => {
                let set = self.set()?;
                Some(match self.level(self.set) {
                    None => ("ACTIVATE".into(), RuneRequest::ActivateSet { category, set: self.set }, self.has_all(&set.cost)),
                    Some((level, _)) => {
                        let upgrade = set.upgrades.get(usize::from(level));
                        let words = if level >= MOST_LEVEL { "MAX LEVEL".into() } else { format!("UPGRADE TO +{}", level + 1) };
                        (words, RuneRequest::Upgrade { category, set: self.set }, upgrade.is_some_and(|upgrade| self.has_all(&upgrade.cost)))
                    }
                })
            }
            Page::Runes => {
                let rune = self.tables.as_ref()?.runes.get(&self.rune)?;
                let active = self.has_rune(self.rune);
                let words = if active { "ACTIVE" } else { "ACTIVATE" };
                Some((words.into(), RuneRequest::Activate { category, rune: self.rune }, !active && self.has_all(&rune.cost)))
            }
            Page::Decompose => {
                let stack = self.stack()?;
                let enough = self.recipe().is_some_and(|recipe| u32::from(stack.amount) >= recipe.takes);
                Some(("DECOMPOSE".into(), RuneRequest::Decompose { item: stack.id, index: stack.index, mode: self.mode }, enough))
            }
        }
    }

    /// Whether the picked set is the worn one.
    fn wears(&self) -> bool {
        self.worn == Some((self.category, self.set))
    }

    /// The reward the picked set gives next, and whether it can be claimed now; 0 when none is left.
    fn next_reward(&self) -> (u8, bool) {
        let Some(set) = self.set() else { return (0, false) };
        let next = next_reward(&set.rewards, self.claimed());
        (next, next != 0 && self.level(self.set).is_some() && self.active(set)[0] >= reward_runes(next))
    }

    fn claimed(&self) -> u8 {
        self.owned.get(&self.category).and_then(|owned| owned.claimed.as_ref()?.get(&self.set).copied()).unwrap_or(0)
    }

    /// Whether another request can go out now.
    fn ready(&self, now: Instant) -> bool {
        let after = |since: Option<Instant>, wait: Duration| since.is_none_or(|since| now.saturating_duration_since(since) >= wait);
        after(self.waiting, GIVE_UP) && after(self.upgraded, UPGRADE_WAIT)
    }

    /// Before each frame it shows on: the materials carried, what can be decomposed, and something picked in each list.
    pub fn refresh(&mut self, items: &[InventoryItem], font: &Font) {
        let Some(tables) = self.tables.clone() else { return };
        self.carried.clear();
        for item in items.iter().filter(|item| is_plain(item)) {
            *self.carried.entry(item.id).or_default() += u32::from(item.amount);
        }
        self.stacks = items.iter().filter(|item| is_plain(item) && item.bind == 0 && tables.recipes.contains_key(&item.id)).cloned().collect();
        // A stack that is used up leaves nothing picked: the next one shouldn't go by a click too many.
        if self.stack().is_none() {
            self.item = 0;
        }
        let shown = self.categories().any(|category| category.id == self.category);
        let first = self.categories().next().map(|category| category.id);
        if !shown {
            self.category = first.unwrap_or(self.category);
        }
        if let Some(category) = self.table().cloned() {
            if !category.sets.contains(&self.set) {
                let worn = self.worn.filter(|&(of, _)| of == category.id).map(|(_, set)| set);
                self.set = worn.or(category.sets.first().copied()).unwrap_or(0);
            }
            if !category.runes.contains(&self.rune) {
                self.rune = category.runes.first().copied().unwrap_or(0);
            }
        }
        self.lines.clear();
        if let Some(set) = tables.sets.get(&self.set) {
            let active = self.active(set)[0];
            for (runes, words) in &set.effects {
                let on = self.level(self.set).is_some() && active >= usize::from(*runes);
                self.lines.push((format!("{runes} runes active"), Line::Needs(on)));
                let wrapped = words.iter().flat_map(|line| wrap(font, line, EFFECTS[2] - 44.0, usize::MAX));
                self.lines.extend(wrapped.map(|line| (line, Line::Does(on))));
            }
        }
        self.first = self.first.min(self.bar().range());
        self.first_line = self.first_line.min(self.line_bar().range());
    }

    /// The list's rows: sets, runes or items' places.
    fn rows(&self) -> Vec<u32> {
        match self.page {
            Page::Sets => self.table().map(|category| category.sets.clone()).unwrap_or_default(),
            Page::Runes => self.table().map(|category| category.runes.clone()).unwrap_or_default(),
            Page::Decompose => self.stacks.iter().map(|item| u32::from(item.index)).collect(),
        }
    }

    fn picked(&self) -> u32 {
        match self.page {
            Page::Sets => self.set,
            Page::Runes => self.rune,
            Page::Decompose => u32::from(self.item),
        }
    }

    fn shown(&self) -> impl Iterator<Item = (u32, [f32; 4])> {
        let rows = self.rows().into_iter().skip(self.first).take(ROWS).enumerate();
        rows.map(|(n, id)| (id, [LIST[0], LIST[1] + n as f32 * ROW_PITCH, LIST_WIDTH - 8.0, ROW]))
    }

    fn bar(&self) -> ScrollBar {
        let height = ROW_PITCH * ROWS as f32 - (ROW_PITCH - ROW);
        ScrollBar {
            at: self.frame.at([LIST[0] + LIST_WIDTH - 5.0, LIST[1]]),
            height,
            shown: ROWS,
            rows: self.rows().len(),
            first: self.first,
            size: ScrollBar::WIDTH,
        }
    }

    fn line_bar(&self) -> ScrollBar {
        let at = self.frame.at([EFFECTS[0] + EFFECTS[2] - 16.0, EFFECTS[1] + CARD_TOP]);
        let rows = if self.page == Page::Sets { self.lines.len() } else { 0 };
        ScrollBar { at, height: EFFECT_LINES as f32 * LINE, shown: EFFECT_LINES, rows, first: self.first_line, size: ScrollBar::WIDTH }
    }

    fn category_boxes(&self) -> Vec<(u16, &str, [f32; 4])> {
        if self.page == Page::Decompose {
            return Vec::new();
        }
        let shown: Vec<_> = self.categories().map(|category| (category.id, category.name.as_str())).collect();
        let left = RIGHT - shown.len() as f32 * CATEGORY_PITCH + (CATEGORY_PITCH - CATEGORY[0]);
        shown.into_iter().enumerate().map(|(n, (id, name))| (id, name, [left + n as f32 * CATEGORY_PITCH, PAGE[1], CATEGORY[0], CATEGORY[1]])).collect()
    }

    /// The picked set's runes with their places beside its emblem.
    fn rune_boxes(&self) -> Vec<(u32, [f32; 4])> {
        let runes = self.set().filter(|_| self.page == Page::Sets).into_iter().flat_map(Set::runes);
        runes.enumerate().map(|(n, rune)| (rune, [SET_TEXT + n as f32 * SLOT_PITCH, SLOT_Y, SLOT, SLOT])).collect()
    }

    /// The sets the picked rune is for.
    fn set_boxes(&self) -> Vec<(u32, [f32; 4])> {
        let Some(tables) = self.tables.as_ref().filter(|_| self.page == Page::Runes) else { return Vec::new() };
        let sets = self.table().into_iter().flat_map(|category| &category.sets);
        let of = sets.copied().filter(|set| tables.sets.get(set).is_some_and(|set| set.runes().any(|rune| rune == self.rune)));
        of.take(4).enumerate().map(|(n, set)| (set, [RUNE_TEXT, RUNE_SETS + n as f32 * 26.0, RIGHT - RUNE_TEXT - 12.0, 22.0])).collect()
    }

    fn reward_boxes(&self) -> Vec<(u8, u32, [f32; 4])> {
        let rewards = self.set().filter(|_| self.page == Page::Sets).map_or(&[][..], |set| &set.rewards);
        let full = rewards.iter().enumerate().filter(|&(_, &item)| item != 0);
        full.enumerate().map(|(n, (slot, &item))| (slot as u8 + 1, item, [REWARD[0] + n as f32 * REWARD_PITCH, REWARD[1], REWARD[2], REWARD[2]])).collect()
    }

    /// The materials of the page's cost card, with their slots.
    fn cost_boxes(&self) -> Vec<((u32, u32), [f32; 4])> {
        let [x, y, w, _] = if self.page == Page::Runes { RUNE_COSTS } else { COSTS };
        let across = ((w - 14.0) / CELL[0]) as usize;
        let place = |n: usize| [x + 10.0 + (n % across) as f32 * CELL[0], y + CARD_TOP + (n / across) as f32 * CELL[1]];
        let side = (CELL[0] - CELL_SLOT) * 0.5;
        self.cost().iter().enumerate().map(|(n, &cost)| (cost, [place(n)[0] + side, place(n)[1], CELL_SLOT, CELL_SLOT])).collect()
    }

    /// What the picked item may give, with the rows' icons.
    fn give_boxes(&self) -> Vec<(rustnarok_client::lua::rune::Output, [f32; 4])> {
        let recipe = self.recipe().filter(|_| self.page == Page::Decompose);
        let gives = recipe.into_iter().flat_map(|recipe| &recipe.gives).take(3);
        gives.enumerate().map(|(n, &output)| (output, [GIVES[0] + 12.0, GIVES[1] + CARD_TOP + n as f32 * 42.0, CELL_SLOT, CELL_SLOT])).collect()
    }

    fn gave_boxes(&self) -> Vec<((u32, u16), [f32; 4])> {
        let gave = self.gave.iter().filter(|_| self.page == Page::Decompose);
        gave.enumerate().map(|(n, &gave)| (gave, [GAVE[0] + 20.0 + n as f32 * CELL[0], GAVE[1] + CARD_TOP, CELL_SLOT, CELL_SLOT])).collect()
    }

    fn mode_boxes(&self) -> Vec<(u8, u32, [f32; 4])> {
        let recipes = self.tables.as_ref().zip(self.stack().filter(|_| self.page == Page::Decompose)).and_then(|(tables, item)| tables.recipes.get(&item.id));
        let recipes = recipes.into_iter().flatten().enumerate();
        recipes.map(|(n, recipe)| (n as u8 + 1, recipe.takes, [MODE[0] + n as f32 * (MODE[2] + 8.0), MODE[1], MODE[2], MODE[3]])).collect()
    }

    fn main_box(&self) -> [f32; 4] {
        match self.page {
            Page::Sets => MAIN,
            Page::Runes => RUNE_MAIN,
            Page::Decompose => BREAK,
        }
    }

    /// Everything that can be clicked, with its place in the window.
    fn controls(&self) -> Vec<(Hit, [f32; 4])> {
        if self.asked.is_some() {
            return vec![(Hit::Yes, YES), (Hit::No, NO)];
        }
        let mut controls: Vec<_> =
            Page::ALL.iter().enumerate().map(|(n, &(page, _))| (Hit::Page(page), [PAGE[0] + n as f32 * PAGE_PITCH, PAGE[1], PAGE[2], PAGE[3]])).collect();
        controls.extend(self.category_boxes().into_iter().map(|(category, _, area)| (Hit::Category(category), area)));
        controls.extend(self.shown().map(|(row, area)| (Hit::Row(row), area)));
        controls.extend(self.rune_boxes().into_iter().map(|(rune, area)| (Hit::Rune(rune), area)));
        controls.extend(self.set_boxes().into_iter().map(|(set, area)| (Hit::Set(set), area)));
        controls.extend(self.reward_boxes().into_iter().map(|(slot, _, area)| (Hit::Reward(slot), area)));
        controls.extend(self.mode_boxes().into_iter().map(|(mode, _, area)| (Hit::Mode(mode), area)));
        if self.main().is_some() {
            controls.push((Hit::Main, self.main_box()));
        }
        if self.page == Page::Sets && self.set().is_some() {
            controls.push((Hit::Wear, WEAR));
        }
        controls
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        match glass::tech_title_hit(SIZE[0], local) {
            // It can't be made small: the player can do nothing else while it's open.
            Some(TitleHit::Minimize) => return Some(Hit::Title(TitleHit::Title)),
            Some(hit) => return Some(Hit::Title(hit)),
            None => {}
        }
        let on = |[x, y, w, h]: [f32; 4]| contains([x, y], [w, h], local);
        Some(self.controls().into_iter().find(|&(_, area)| on(area)).map_or(Hit::Window, |(hit, _)| hit))
    }

    /// The item under the pointer: a material, a reward, what comes out, or the list's.
    pub fn item_at(&self, cursor: [f32; 2]) -> Option<(u32, u32)> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if self.asked.is_some() {
            return None;
        }
        let stacks = self.shown().filter(|_| self.page == Page::Decompose);
        let stacks = stacks
            .filter_map(|(index, area)| self.stacks.iter().find(|item| u32::from(item.index) == index).map(|item| ((item.id, u32::from(item.amount)), area)));
        let rewards = self.reward_boxes().into_iter().map(|(_, item, area)| ((item, 1), area));
        let gives = self.give_boxes().into_iter().map(|(output, area)| ((output.item, output.amount[1]), area));
        let gave = self.gave_boxes().into_iter().map(|((item, amount), area)| ((item, u32::from(amount)), area));
        let mut all = self.cost_boxes().into_iter().chain(rewards).chain(gives).chain(gave).chain(stacks);
        all.find(|&(_, [x, y, w, h])| contains([x, y], [w, h], local)).map(|(item, _)| item)
    }

    /// A click inside: what the game has to do about it.
    pub fn click(&mut self, hit: Hit, now: Instant) -> Option<Click> {
        match hit {
            Hit::Title(TitleHit::Close) => return Some(Click::Close),
            Hit::Page(page) if page != self.page => (self.page, self.first, self.first_line, self.note) = (page, 0, 0, None),
            Hit::Category(category) if category != self.category => (self.category, self.first, self.first_line, self.note) = (category, 0, 0, None),
            Hit::Row(row) if row != self.picked() => {
                (self.first_line, self.note) = (0, None);
                match self.page {
                    Page::Sets => self.set = row,
                    Page::Runes => self.rune = row,
                    Page::Decompose => self.item = row as u16,
                }
            }
            Hit::Rune(rune) => {
                (self.page, self.rune, self.note) = (Page::Runes, rune, None);
                self.show_picked();
            }
            Hit::Set(set) => {
                (self.page, self.set, self.first_line, self.note) = (Page::Sets, set, 0, None);
                self.show_picked();
            }
            Hit::Mode(mode) => self.mode = mode,
            Hit::Main => {
                let (_, request, can) = self.main()?;
                if can && self.ready(now) {
                    if self.agreed == Some(request) {
                        return Some(self.send(request, now));
                    }
                    self.asked = Some(request);
                }
            }
            Hit::Yes => {
                let request = self.asked.take()?;
                // The materials may have gone while it asked.
                if self.main().is_some_and(|(_, now_asked, can)| can && now_asked == request) && self.ready(now) {
                    self.agreed = Some(request);
                    return Some(self.send(request, now));
                }
            }
            Hit::No => self.asked = None,
            Hit::Wear => {
                if self.level(self.set).is_some() && self.ready(now) {
                    let set = if self.wears() { 0 } else { self.set };
                    return Some(self.send(RuneRequest::Wear { category: self.category, set }, now));
                }
            }
            Hit::Reward(slot) => {
                if self.next_reward() == (slot, true) && self.ready(now) {
                    return Some(self.send(RuneRequest::Reward { category: self.category, set: self.set, slot }, now));
                }
            }
            _ => {}
        }
        None
    }

    fn send(&mut self, request: RuneRequest, now: Instant) -> Click {
        (self.waiting, self.note) = (Some(now), None);
        Click::Send(request)
    }

    /// Scrolls the list to the picked row.
    fn show_picked(&mut self) {
        let picked = self.picked();
        let at = self.rows().iter().position(|&row| row == picked).unwrap_or(0);
        self.first = at.saturating_sub(ROWS / 2).min(self.bar().range());
    }

    pub fn wheel(&mut self, cursor: [f32; 2], notches: i32) {
        let on_effects = self.page == Page::Sets && {
            let [x, y] = self.frame.at([EFFECTS[0], EFFECTS[1]]);
            contains([x, y], [EFFECTS[2], EFFECTS[3]], cursor)
        };
        let range = if on_effects { self.line_bar().range() } else { self.bar().range() };
        let first = if on_effects { &mut self.first_line } else { &mut self.first };
        *first = (*first as i64 + i64::from(notches)).clamp(0, range as i64) as usize;
    }

    /// A press on a scroll bar; whether it was on one.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        if self.asked.is_some() {
            return false;
        }
        let first = self.bar().press(cursor, &mut self.thumbs[0]);
        let line = self.line_bar().press(cursor, &mut self.thumbs[1]);
        self.first = first.unwrap_or(self.first);
        self.first_line = line.unwrap_or(self.first_line);
        first.or(line).is_some()
    }

    pub fn drag_thumb(&mut self, y: f32) {
        self.first = self.thumbs[0].first(y).unwrap_or(self.first);
        self.first_line = self.thumbs[1].first(y).unwrap_or(self.first_line);
    }

    pub fn drop_thumb(&mut self) -> bool {
        self.thumbs[0].stop() | self.thumbs[1].stop()
    }

    // What the server tells.

    pub fn runes(&mut self, category: u16, runes: Vec<u32>) {
        self.owned.entry(category).or_default().runes = runes.into_iter().collect();
    }

    pub fn sets(&mut self, category: u16, sets: Vec<(u32, u16, u16)>) {
        self.owned.entry(category).or_default().sets = sets.into_iter().map(|(set, level, failures)| (set, (level, failures))).collect();
    }

    pub fn rewards(&mut self, category: u16, claimed: Vec<(u32, u8)>) {
        self.owned.entry(category).or_default().claimed = Some(claimed.into_iter().collect());
    }

    pub fn now_worn(&mut self, category: u16, set: u32) {
        self.worn = (set != 0).then_some((category, set));
    }

    pub fn activated(&mut self, is_set: bool, result: u8, category: u16, id: u32) {
        self.waiting = None;
        // 1: it was active already.
        if result <= 1 {
            let owned = self.owned.entry(category).or_default();
            if is_set {
                owned.sets.entry(id).or_default();
            } else {
                owned.runes.insert(id);
            }
        }
        self.note = Some(match result {
            0 => ((if is_set { "The rune set is active." } else { "The rune is active." }).to_owned(), GOOD),
            _ => (refusal(result), RED),
        });
    }

    pub fn upgraded(&mut self, result: u8, category: u16, set: u32, level: u16, failures: u16, now: Instant) {
        // The server counts its second from when it took the request, which was before now.
        (self.waiting, self.upgraded) = (None, Some(now));
        if result != 0 {
            self.note = Some((refusal(result), RED));
            return;
        }
        let before = self.owned.entry(category).or_default().sets.insert(set, (level, failures)).unwrap_or_default();
        self.note = Some(if level > before.0 {
            (format!("Upgraded to +{level}!"), GOOD)
        } else {
            ("The upgrade failed. The next one has a better chance.".to_owned(), RED)
        });
    }

    pub fn wore(&mut self, result: u8, category: u16, set: u32) {
        self.waiting = None;
        if result == 0 {
            self.now_worn(category, set);
        }
        self.note = Some(match (result, set) {
            (0, 0) => ("The rune set is off.".to_owned(), GOOD),
            (0, _) => ("The rune set is on.".to_owned(), GOOD),
            _ => (refusal(result), RED),
        });
    }

    pub fn rewarded(&mut self, result: u8, category: u16, set: u32, claimed: u8) {
        self.waiting = None;
        if result == 0 {
            self.owned.entry(category).or_default().claimed.get_or_insert_default().insert(set, claimed);
        }
        let words = match result {
            0 => "The reward is in your inventory.",
            1 => "More runes of this set have to be active first.",
            3 => "There is no room in your inventory.",
            4 => "It's too heavy for you to carry.",
            5 => "You can't carry more of that item.",
            _ => "This reward can't be claimed.",
        };
        self.note = Some((words.to_owned(), if result == 0 { GOOD } else { RED }));
    }

    pub fn decomposed(&mut self, result: u8, items: Vec<(u32, u16)>) {
        self.waiting = None;
        self.note = Some(match (result, items.is_empty()) {
            (0, false) => ("Decomposed.".to_owned(), GOOD),
            (0, true) => ("It gave nothing this time.".to_owned(), RED),
            _ => (refusal(result), RED),
        });
        self.gave = items;
    }

    // Its pictures.

    /// The item icons it shows.
    pub fn icons(&self, items: &HashMap<u32, ItemInfo>) -> Vec<String> {
        let ids = self.cost_boxes().into_iter().map(|((item, _), _)| item);
        let ids = ids.chain(self.reward_boxes().into_iter().map(|(_, item, _)| item)).chain(self.give_boxes().into_iter().map(|(output, _)| output.item));
        let ids = ids.chain(self.gave_boxes().into_iter().map(|((item, _), _)| item)).chain(self.stacks.iter().map(|item| item.id));
        ids.filter_map(|id| items.get(&id)).map(|info| inventory::icon_path(info, true)).collect()
    }

    /// The runes' and sets' pictures it shows.
    pub fn pictures(&self) -> Vec<Picture> {
        let Some(tables) = &self.tables else { return Vec::new() };
        let small = |rune: u32| tables.runes.get(&rune).map(|row| Picture::new("rune_icon", &row.picture, self.has_rune(rune), None));
        match self.page {
            Page::Sets => {
                let emblem = |set: u32, size| tables.sets.get(&set).map(|row| Picture::new("runeset", &row.picture, self.level(set).is_some(), size));
                let list = self.shown().filter_map(|(set, _)| emblem(set, Some(SMALL_EMBLEM)));
                list.chain(emblem(self.set, None)).chain(self.rune_boxes().into_iter().filter_map(|(rune, _)| small(rune))).collect()
            }
            Page::Runes => {
                let large = tables.runes.get(&self.rune).map(|row| Picture::new("rune", &row.picture, self.has_rune(self.rune), None));
                self.shown().filter_map(|(rune, _)| small(rune)).chain(large).collect()
            }
            Page::Decompose => Vec::new(),
        }
    }

    /// For the test driver.
    pub fn state(&self) -> serde_json::Value {
        serde_json::json!({
            "page": format!("{:?}", self.page),
            "category": self.category,
            "categories": self.categories().map(|category| category.id).collect::<Vec<_>>(),
            "set": self.set,
            "level": self.level(self.set).map(|(level, failures)| [level, failures]),
            "rune": self.rune,
            "active_runes": self.owned.get(&self.category).map_or(0, |owned| owned.runes.len()),
            "worn": self.worn.map(|(_, set)| set),
            "claimed": self.claimed(),
            "can": self.main().is_some_and(|(_, _, can)| can),
            "asked": self.asked.is_some(),
            "note": self.note.as_ref().map(|(words, _)| words),
            "gave": self.gave,
            "position": self.frame.position,
        })
    }

    /// For the test driver: every control by name, on screen.
    pub fn button_boxes(&self) -> Vec<(String, [f32; 4])> {
        if !self.frame.open {
            return Vec::new();
        }
        let name = |hit: Hit| match hit {
            Hit::Page(page) => format!("rune_page:{}", format!("{page:?}").to_lowercase()),
            Hit::Category(category) => format!("rune_category:{category}"),
            Hit::Row(row) => format!("rune_row:{row}"),
            Hit::Rune(rune) => format!("rune_slot:{rune}"),
            Hit::Set(set) => format!("rune_set:{set}"),
            Hit::Main => "rune_main".into(),
            Hit::Wear => "rune_wear".into(),
            Hit::Mode(mode) => format!("rune_mode:{mode}"),
            Hit::Reward(slot) => format!("rune_reward:{slot}"),
            Hit::Yes => "rune_yes".into(),
            Hit::No => "rune_no".into(),
            Hit::Title(_) | Hit::Window => "rune_close".into(),
        };
        let close = glass::tech_title_buttons(SIZE[0])[1];
        let controls = self.controls().into_iter().chain([(Hit::Title(TitleHit::Close), close)]);
        controls
            .map(|(hit, [x, y, w, h])| {
                let [x, y] = self.frame.at([x, y]);
                (name(hit), [x, y, w, h])
            })
            .collect()
    }
}

/// The server's word for a request it didn't take (its MSI_RUNESYSTEM_ results).
fn refusal(result: u8) -> String {
    match result {
        1 => "It's active already.".to_owned(),
        3 => "You don't have all the materials.".to_owned(),
        7 => "This set is at its highest level.".to_owned(),
        _ => format!("The server didn't take that ({result})."),
    }
}

/// A picture out of the game's data: in grey for what isn't active, and at a size of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    path: String,
    lit: bool,
    size: Option<[f32; 2]>,
}

impl Picture {
    fn new(folder: &str, name: &str, lit: bool, size: Option<[f32; 2]>) -> Self {
        Self { path: format!("{UI}runesystem\\{folder}\\{name}.bmp"), lit, size }
    }

    /// What it's kept under among the icons.
    pub fn key(&self) -> String {
        let kind = [["grey", "small grey"], ["lit", "small lit"]][usize::from(self.lit)][usize::from(self.size.is_some())];
        format!("rune {kind} {}", self.path)
    }

    pub fn load(&self, gpu: &Gpu, grf: &Grf) -> Option<Texture> {
        let mut image = crate::render::load_image(grf, &self.path).ok()?;
        if !self.lit {
            for pixel in image.pixels_mut() {
                let [r, g, b, a] = pixel.0;
                let grey = (u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b)) / 10;
                let dim = |own: u8| ((grey * 3 + u32::from(own)) * 11 / 80) as u8;
                pixel.0 = [dim(r), dim(g), dim(b), a];
            }
        }
        let Some([w, h]) = self.size else { return Some(gpu.texture(&image, true)) };
        let small = image::imageops::resize(&image, w as u32 * 2, h as u32 * 2, image::imageops::FilterType::Triangle);
        Some(gpu.texture_hd(&small, 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustnarok_client::lua::rune::{Output, Rune, Upgrade};

    fn tables() -> Rc<Tables> {
        let set = Set {
            name: "A pair".into(),
            slots: vec![10, 0, 11],
            cost: vec![(503, 1)],
            upgrades: vec![Upgrade { cost: vec![(501, 5)], chance: 10_000, per_failure: 4000 }; 15],
            effects: vec![(2, vec!["ATK +2.".into()])],
            rewards: vec![701, 702, 0, 0, 0, 0, 703],
            ..Default::default()
        };
        let rune = Rune { cost: vec![(501, 5)], ..Default::default() };
        let category = |id: u16, set: u32| Category { id, name: format!("EP{id}"), sets: vec![set], runes: vec![10, 11] };
        Rc::new(Tables {
            categories: vec![category(17, 20), category(21, 30)],
            runes: [(10, rune.clone()), (11, rune)].into(),
            sets: [(20, set.clone()), (30, set)].into(),
            recipes: [(4001, [1, 30].map(|takes| Recipe { takes, gives: vec![Output { item: 601, amount: [1, 3], chance: 100_000 }] }).to_vec())].into(),
        })
    }

    fn carried(id: u32, amount: u16) -> InventoryItem {
        InventoryItem { index: id as u16 % 100, id, amount, ..Default::default() }
    }

    fn opened(items: &[InventoryItem]) -> (Window, Font) {
        let font = Font::load();
        let mut window = Window::default();
        assert_eq!(window.open(tables()), [RuneRequest::Lists(17), RuneRequest::Lists(21)]);
        window.rewards(17, vec![(20, 0)]);
        window.rewards(21, vec![]);
        window.refresh(items, &font);
        (window, font)
    }

    #[test]
    fn shows_only_the_servers_categories() {
        let (mut window, _) = opened(&[]);
        // The server lists no reward of category 21 though the data has them.
        assert_eq!(window.categories().map(|category| category.id).collect::<Vec<_>>(), [17]);
        assert_eq!((window.category, window.set, window.rune), (17, 20, 10));
        assert!(window.close() && !window.close());
    }

    #[test]
    fn asks_once_then_upgrades_a_second_apart() {
        let now = Instant::now();
        let (mut window, font) = opened(&[carried(503, 1), carried(501, 20)]);
        assert_eq!(window.click(Hit::Main, now), None);
        assert!(window.asked.is_some() && window.hit(window.frame.at([20.0, 50.0])) == Some(Hit::Window));
        let sent = RuneRequest::ActivateSet { category: 17, set: 20 };
        assert_eq!(window.click(Hit::Yes, now), Some(Click::Send(sent)));
        // Nothing else goes out until the answer.
        assert_eq!(window.click(Hit::Wear, now), None);
        window.activated(true, 0, 17, 20);
        window.refresh(&[carried(501, 20)], &font);
        let upgrade = RuneRequest::Upgrade { category: 17, set: 20 };
        window.click(Hit::Main, now);
        assert_eq!(window.click(Hit::Yes, now), Some(Click::Send(upgrade)));
        window.upgraded(0, 17, 20, 0, 1, now);
        assert_eq!((window.level(20), window.note.as_ref().map(|note| note.1)), (Some((0, 1)), Some(RED)));
        assert_eq!(window.click(Hit::Main, now), None);
        assert_eq!(window.click(Hit::Main, now + UPGRADE_WAIT), Some(Click::Send(upgrade)));
        window.upgraded(0, 17, 20, 1, 0, now);
        assert_eq!((window.level(20), window.note.as_ref().map(|note| note.1)), (Some((1, 0)), Some(GOOD)));
    }

    #[test]
    fn counts_only_plain_items() {
        let favorite = InventoryItem { favorite: true, ..carried(501, 9) };
        let (window, _) = opened(&[carried(501, 4), favorite.clone()]);
        assert_eq!(window.carried[&501], 4);
        assert!(!is_plain(&InventoryItem { cards: [0, 0, 0, 1], ..carried(501, 1) }));
        // A bound item is a material, but can't be decomposed.
        let bound = InventoryItem { bind: 2, ..carried(4001, 1) };
        assert!(is_plain(&bound));
        assert!(opened(&[bound]).0.stacks.is_empty());
    }

    #[test]
    fn claims_rewards_in_order() {
        let now = Instant::now();
        let (mut window, _) = opened(&[]);
        assert_eq!(window.next_reward(), (1, false));
        window.sets(17, vec![(20, 0, 0)]);
        assert_eq!(window.click(Hit::Reward(2), now), None);
        assert_eq!(window.click(Hit::Reward(1), now), Some(Click::Send(RuneRequest::Reward { category: 17, set: 20, slot: 1 })));
        window.rewarded(0, 17, 20, 1);
        // The second takes two active runes; the empty slots after it are passed over.
        assert_eq!(window.next_reward(), (2, false));
        window.runes(17, vec![10, 11]);
        assert_eq!(window.next_reward(), (2, true));
        window.rewarded(0, 17, 20, 2);
        assert_eq!(window.next_reward(), (7, true));
        window.rewarded(0, 17, 20, 7);
        assert_eq!(window.next_reward(), (0, false));
    }

    #[test]
    fn decomposes_one_or_thirty() {
        let now = Instant::now();
        let (mut window, _) = opened(&[carried(4001, 5)]);
        window.click(Hit::Page(Page::Decompose), now);
        assert!(window.main().is_none());
        window.click(Hit::Row(1), now);
        window.click(Hit::Mode(2), now);
        assert!(!window.main().unwrap().2);
        window.click(Hit::Mode(1), now);
        window.click(Hit::Main, now);
        assert_eq!(window.click(Hit::Yes, now), Some(Click::Send(RuneRequest::Decompose { item: 4001, index: 1, mode: 1 })));
        window.decomposed(0, vec![(601, 2)]);
        assert_eq!((window.gave_boxes().len(), window.waiting), (1, None));
    }

    #[test]
    fn wears_and_takes_off() {
        let now = Instant::now();
        let (mut window, _) = opened(&[]);
        assert_eq!(window.click(Hit::Wear, now), None);
        window.sets(17, vec![(20, 3, 0)]);
        assert_eq!(window.click(Hit::Wear, now), Some(Click::Send(RuneRequest::Wear { category: 17, set: 20 })));
        window.wore(0, 17, 20);
        assert_eq!(window.click(Hit::Wear, now), Some(Click::Send(RuneRequest::Wear { category: 17, set: 0 })));
        window.wore(0, 17, 0);
        assert!(!window.wears());
    }

    /// The controls of a page don't lie over each other.
    #[test]
    fn controls_keep_apart() {
        let (mut window, _) = opened(&[carried(4001, 40)]);
        for (page, _) in Page::ALL {
            window.click(Hit::Page(page), Instant::now());
            let controls = window.controls();
            for (n, (one, a)) in controls.iter().enumerate() {
                assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[0] + a[2] <= SIZE[0] && a[1] + a[3] <= SIZE[1], "{one:?}");
                for (other, b) in &controls[n + 1..] {
                    let apart = a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
                    assert!(apart, "{one:?} over {other:?}");
                }
            }
        }
    }
}
