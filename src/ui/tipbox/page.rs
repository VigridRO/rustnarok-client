//! What a page of the Tip Box is made of: its group in the list, its name without what the group already says, and its
//! text as blocks. A line that fits none of the blocks stays a line of text.

use rustnarok_client::lua::guide::Tip;

/// The page that lists the others: the window has a button for it.
pub const LIST_PAGE: u32 = 1000;

/// The list's parts, in its order.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Group {
    General,
    Character,
    Stats,
    Battle,
    Quests,
    Items,
    Controls,
    Traits,
    World,
    Dungeons,
    Jobs,
    Gear,
    Pets,
    Community,
    Settings,
    More,
}

impl Group {
    pub const ALL: [Self; 16] = [
        Self::General,
        Self::Character,
        Self::Stats,
        Self::Battle,
        Self::Quests,
        Self::Items,
        Self::Controls,
        Self::Traits,
        Self::World,
        Self::Dungeons,
        Self::Jobs,
        Self::Gear,
        Self::Pets,
        Self::Community,
        Self::Settings,
        Self::More,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Character => "Character",
            Self::Stats => "Stats",
            Self::Battle => "Battle",
            Self::Quests => "Quests",
            Self::Items => "Items",
            Self::Controls => "Controls",
            Self::Traits => "Traits",
            Self::World => "World",
            Self::Dungeons => "Dungeons",
            Self::Jobs => "Jobs",
            Self::Gear => "Gear",
            Self::Pets => "Pets",
            Self::Community => "Community",
            Self::Settings => "Settings",
            Self::More => "More",
        }
    }

    /// Whether its pages show from the start: the basics do; the rest are hundreds.
    pub fn starts_open(self) -> bool {
        matches!(self, Self::General | Self::Character | Self::Stats | Self::Battle | Self::Items | Self::Controls)
    }

    /// Where a page belongs: by the start of its title, or else by its number, which every translation keeps.
    pub fn of(id: u32, title: &str) -> Self {
        const BY_TITLE: [(&str, Group); 25] = [
            ("Q ", Group::Quests),
            ("MD ", Group::Dungeons),
            ("JQ ", Group::Jobs),
            ("Pet ", Group::Pets),
            ("Pet:", Group::Pets),
            ("Help:", Group::General),
            ("Character: Job", Group::Jobs),
            ("Character:", Group::Character),
            ("Stats:", Group::Stats),
            ("Trait Stat", Group::Traits),
            ("Battle:", Group::Battle),
            ("Item:", Group::Items),
            ("Inventory:", Group::Items),
            ("Control Settings", Group::Controls),
            ("Hotkey:", Group::Controls),
            ("Chat:", Group::Community),
            ("Guild", Group::Community),
            ("Siege", Group::Community),
            ("Region Quest", Group::Quests),
            ("Quest", Group::Quests),
            ("Region:", Group::World),
            ("Headgear Crafting", Group::Gear),
            ("Episode/Chapter MD", Group::Dungeons),
            ("Episode", Group::Quests),
            ("Chapter", Group::Quests),
        ];
        if let Some((_, group)) = BY_TITLE.iter().find(|(start, _)| title.starts_with(start)) {
            return *group;
        }
        match id {
            1 | LIST_PAGE..=1003 => Self::General,
            12 => Self::Character,
            17 | 18 | 128 => Self::Items,
            89 | 110 => Self::Traits,
            47 | 71 | 126 | 2000 | 2001 => Self::Pets,
            19..=29 | 70 | 122..=125 | 127 | 130 => Self::Community,
            46 | 52 | 53 | 75..=81 | 92..=95 | 111..=114 | 121 | 132 | 133 | 135 | 136 | 2003..=2005 => Self::Gear,
            4107..=4114 | 4218..=4220 | 4258 | 4259 | 4325 | 4326 | 4329..=4331 | 4365 | 4368 | 4369 | 4403..=4405 | 4417..=4419 => Self::Gear,
            4446 | 4453..=4455 | 6079 | 6080 | 6094 | 8105..=8108 | 9162..=9181 => Self::Gear,
            32 | 33 | 41 | 69 | 83 | 85 | 87 | 88 | 115 | 138..=192 => Self::Settings,
            73 | 74 | 90 | 129 | 900..=902 | 4000..=4053 => Self::World,
            4249..=4255 | 9000..=9084 | 9135..=9149 => Self::Jobs,
            4321 | 4322 | 4401 | 4402 | 5001..=5007 | 6150..=6506 | 7083..=7144 | 8366..=8369 | 9085..=9157 => Self::Dungeons,
            4100..=4499 | 6000..=6149 | 8118..=8164 => Self::Quests,
            _ => Self::More,
        }
    }
}

/// A title without the start its group says already and, on a quest, without the level at its end.
pub fn label(group: Group, title: &str) -> String {
    let starts: &[&str] = match group {
        Group::General => &["Help:"],
        Group::Character => &["Character:"],
        Group::Stats => &["Stats:"],
        Group::Battle => &["Battle:"],
        Group::Controls => &["Control Settings:"],
        Group::Items => &["Item:"],
        Group::Dungeons => &["MD "],
        Group::Jobs => &["JQ ", "Character:"],
        Group::Pets => &["Pet:", "Pet "],
        Group::Quests => &["Q "],
        _ => &[],
    };
    // "Pet System" is a name, "Pet Poring" a pet.
    let own = |rest: &&str| !rest.is_empty() && !["System", "List"].contains(rest);
    let name = starts.iter().find_map(|start| title.strip_prefix(start)).map(str::trim).filter(own).unwrap_or(title.trim());
    if group == Group::Stats { name.replacen('(', " (", 1) } else { level_at_end(name).map_or(name, |(name, _)| name).to_owned() }
}

/// "Banquet for Heroes (100)" as its name and its level.
fn level_at_end(title: &str) -> Option<(&str, &str)> {
    let (name, level) = title.trim().strip_suffix(')')?.rsplit_once('(')?;
    (!name.trim().is_empty() && !level.is_empty() && level.bytes().all(|byte| byte.is_ascii_digit())).then(|| (name.trim_end(), level))
}

/// A piece of the page under its banner. The texts keep their colour codes and links.
#[derive(Debug, PartialEq, Clone)]
pub enum Block {
    Text(String),
    /// A line that had a bullet.
    Bullet(String),
    /// A gold sub-heading.
    Head(String),
    /// An empty line.
    Gap,
    /// What the quest asks for first.
    Needs(Vec<Need>),
    /// The people to see: a heading, what the page said over them, and each one.
    People {
        title: String,
        note: Option<String>,
        people: Vec<Person>,
    },
}

#[derive(Debug, PartialEq, Clone)]
pub enum Need {
    /// The words of its pill, and the line itself.
    Level(String, String),
    Other(String),
}

/// Someone to see: their town as the page writes it, if it does, and the link to them.
#[derive(Debug, PartialEq, Clone)]
pub struct Person {
    pub town: Option<String>,
    pub link: String,
}

#[derive(Debug, PartialEq, Clone, Default)]
pub struct Page {
    /// The page it says it belongs to.
    pub parent: Option<u32>,
    /// The episode it's of ("16.1").
    pub episode: Option<String>,
    /// The level in its title ("100").
    pub level: Option<String>,
    /// What it opens with, for the banner.
    pub lore: Vec<String>,
    pub blocks: Vec<Block>,
}

const BULLETS: [char; 4] = ['»', '¤', '•', ' '];

fn unmarked(line: &str) -> &str {
    line.trim_start_matches(BULLETS)
}

/// The text without its colour codes.
fn plain(line: &str) -> String {
    let mut parts = line.split('^');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.get(..6).filter(|code| code.bytes().all(|byte| byte.is_ascii_hexdigit())) {
            Some(_) => out.push_str(&part[6..]),
            None => {
                out.push('^');
                out.push_str(part);
            }
        }
    }
    out
}

/// "Level 100 or higher" as a pill's words.
fn level_line(line: &str) -> Option<Need> {
    let words = plain(line);
    let words = unmarked(&words).trim();
    let rest = words.strip_prefix("Base ").unwrap_or(words).strip_prefix("Level ")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (level, rest) = rest.split_at(digits);
    let pill = match rest.trim() {
        _ if level.is_empty() => return None,
        "" => format!("Lv. {level}"),
        "or higher" => format!("Lv. {level}+"),
        _ => return None,
    };
    Some(Need::Level(pill, words.to_owned()))
}

/// The one page a line is a link to, with its words, when it has nothing else.
fn only_page(line: &str) -> Option<(&str, u32)> {
    let body = unmarked(line).trim_end().strip_prefix("<TIPBOX>")?.strip_suffix("</INFO></TIPBOX>")?;
    let (words, id) = body.split_once("<INFO>")?;
    Some((words, id.trim().parse().ok()?))
}

/// The one person a line leads to: what stands before the link, and the link.
fn only_person(line: &str) -> Option<(&str, &str)> {
    let line = unmarked(line).trim_end();
    let (before, link) = line.split_at(line.find("<NAVI>")?);
    let one = link.ends_with("</NAVI>") && link.matches("<NAVI>").count() == 1 && !before.contains(['<', '^']);
    let before = before.trim_end_matches(BULLETS).trim_end_matches(':').trim();
    (one && before.chars().count() <= 26).then_some((before, link))
}

/// A short line without a stop at its end, as names and headings are.
fn is_name(line: &str, most: usize) -> bool {
    let line = line.trim();
    !line.is_empty()
        && line.chars().count() <= most
        && !line.contains(['<', '^', '»'])
        && !line.ends_with(['.', '!', '?', ','])
        && !line.starts_with(['/', '['])
}

/// A name that heads what follows it; "Target: Poring" says it all itself.
fn is_heading(line: &str, most: usize) -> bool {
    is_name(line.trim_end_matches(':'), most) && !line.contains(": ") && line != "completed"
}

/// "Speak with one of the royal attendants below" names who they are.
fn called(note: &str) -> Option<String> {
    let who = note.trim().trim_end_matches('.').strip_suffix("below")?.trim();
    let who = who.rsplit_once(" one of the ").or_else(|| who.rsplit_once(" the "))?.1;
    is_name(who, 30).then(|| who.to_uppercase())
}

/// The episode's number after the word, where a digit follows it.
pub fn episode(text: &str) -> Option<String> {
    text.split("Episode ").skip(1).find_map(|rest| {
        let end = rest.find(|letter: char| !letter.is_ascii_digit() && letter != '.').unwrap_or(rest.len());
        let number = rest[..end].trim_end_matches('.');
        number.starts_with(|first: char| first.is_ascii_digit()).then(|| number.to_owned())
    })
}

impl Page {
    /// Reads a page. People become cards and needs a card of their own on quests and dungeons; elsewhere they are lines.
    pub fn read(tip: &Tip) -> Self {
        let quest = tip.title.starts_with("Q ") || tip.title.starts_with("MD ");
        // The data's own slips: a tag written twice, one that isn't closed, and a space between two that end a link.
        let text =
            tip.text.replace("<TIPBOX>TIPBOX>", "<TIPBOX>").replace("<TIPBOXControl", "<TIPBOX>Control").replace("</INFO> </TIPBOX>", "</INFO></TIPBOX>");
        // A quest's "Q" says nothing in a link.
        let text = text.replace("<TIPBOX>Q ", "<TIPBOX>");
        let mut page = Self {
            episode: episode(&tip.title).or_else(|| episode(&tip.words)),
            level: level_at_end(&tip.title).filter(|_| quest).map(|(_, level)| level.to_owned()),
            ..Self::default()
        };
        let mut lines: Vec<&str> = Vec::new();
        for line in text.lines().map(str::trim) {
            match only_page(line) {
                Some((_, LIST_PAGE)) => {}
                Some((words, id)) if words.starts_with("Back to previous") => page.parent = Some(id),
                _ => lines.push(line),
            }
        }
        while lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        let bullet = |line: &str| line.starts_with(['»', '¤', '•']);
        let heads = |at: usize| lines.get(at + 1).is_some_and(|next| bullet(next) || next.starts_with(['[', '/']));
        // The opening lines, up to the first that is anything else.
        let start = lines.iter().position(|line| !line.is_empty()).unwrap_or(0);
        let opens = |at: usize, line: &str| {
            let names = is_heading(line, 40) && heads(at) || quest && only_person(line).is_some();
            !(line.is_empty() || bullet(line) || line.contains('<') || line.starts_with(['/', '*', '[']) || names || level_line(line).is_some())
        };
        let mut at = start;
        while at < lines.len() && opens(at, lines[at]) && !(quest && called(lines[at]).is_some()) {
            page.lore.push(lines[at].to_owned());
            at += 1;
        }
        // The links at the end lead on to other pages, but those right under a heading are its own.
        let last = lines.iter().rposition(|line| only_page(line).is_none()).map_or(0, |line| line + 1);
        let headed = last > 0 && !lines[last - 1].is_empty() && !lines[last - 1].contains('<');
        let more = (!headed && last > start && last < lines.len() && lines.len() - last <= 6).then_some(last);
        let mut needs = Vec::new();
        let mut asked = false;
        while at < lines.len() {
            let line = lines[at];
            if more == Some(at) {
                page.blocks.push(Block::Head("See also".into()));
            }
            at += 1;
            if line.is_empty() {
                asked = false;
                if !matches!(page.blocks.last(), None | Some(Block::Gap | Block::Head(_))) {
                    page.blocks.push(Block::Gap);
                }
                continue;
            }
            let done = line.contains("<TIPBOX>") && line.ends_with("completed");
            if quest && line == "Quest Conditions" {
                asked = true;
                continue;
            }
            if let Some(level) = level_line(line).filter(|_| quest) {
                needs.push(level);
                continue;
            }
            if quest && (done || asked && bullet(line)) {
                let line = unmarked(line);
                // A heading over it goes along, unless it only says what the card's own does.
                if let Some(Block::Head(words)) = page.blocks.pop_if(|block| matches!(block, Block::Head(_)))
                    && words != "Prerequisites"
                {
                    needs.push(Need::Other(words));
                }
                needs.push(Need::Other(line.strip_prefix("Prerequisites:").unwrap_or(line).trim().to_owned()));
                continue;
            }
            // A person's town may stand on the line before theirs.
            let town = is_name(line, 24).then(|| lines.get(at)).flatten().and_then(|next| only_person(next)).filter(|(before, _)| before.is_empty());
            let person = if let Some((_, link)) = town {
                Some(Person { town: Some(line.trim_end_matches(':').to_owned()), link: link.to_owned() })
            } else {
                only_person(line).map(|(town, link)| Person { town: (!town.is_empty()).then(|| town.to_owned()), link: link.to_owned() })
            };
            if let Some(person) = person.filter(|_| quest) {
                at += usize::from(town.is_some());
                if matches!(page.blocks[..], [.., Block::People { .. }, Block::Gap]) {
                    page.blocks.pop();
                }
                if !matches!(page.blocks.last(), Some(Block::People { .. })) {
                    let note = page.blocks.pop_if(|block| matches!(block, Block::Text(text) if called(text).is_some()));
                    let note = note.and_then(|block| if let Block::Text(note) = block { Some(note) } else { None });
                    let head = page.blocks.pop_if(|block| matches!(block, Block::Head(_)));
                    let head = head.and_then(|block| if let Block::Head(words) = block { Some(words.to_uppercase()) } else { None });
                    let title = note.as_deref().and_then(called).or(head).unwrap_or_else(|| "WHERE TO GO".into());
                    page.blocks.push(Block::People { title, note, people: Vec::new() });
                }
                if let Some(Block::People { people, .. }) = page.blocks.last_mut() {
                    people.push(person);
                }
                continue;
            }
            let words = plain(line);
            let words = unmarked(&words).trim();
            // Its headings' bullets come as the others' do: one is a short line in the headings' purple, or one that
            // starts a paragraph over lines with links.
            let starts = at < 2 || lines[at - 2].is_empty();
            let over_links = || lines.get(at).is_some_and(|next| bullet(next) && next.contains('<'));
            let head = if bullet(line) {
                !line.contains('<') && is_heading(words, 60) && (line.contains("^663399") || starts && over_links())
            } else {
                is_heading(words, 40) && heads(at - 1)
            };
            page.blocks.push(if head {
                Block::Head(words.trim_end_matches(':').to_owned())
            } else if bullet(line) {
                Block::Bullet(unmarked(line).to_owned())
            } else {
                Block::Text(line.to_owned())
            });
        }
        if !needs.is_empty() {
            page.blocks.insert(0, Block::Needs(needs));
        }
        while page.blocks.last() == Some(&Block::Gap) {
            page.blocks.pop();
        }
        // A heading with nothing under it was a line.
        for at in 0..page.blocks.len() {
            let under = page.blocks[at + 1..].iter().find(|block| **block != Block::Gap);
            if matches!(under, None | Some(Block::Head(_)))
                && let Block::Head(words) = &page.blocks[at]
            {
                page.blocks[at] = Block::Bullet(words.clone());
            }
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(title: &str, text: &str) -> Page {
        Page::read(&Tip { title: title.into(), text: text.into(), ..Default::default() })
    }

    fn person(town: Option<&str>, name: &str) -> Person {
        Person { town: town.map(str::to_owned), link: npc(name) }
    }

    fn npc(name: &str) -> String {
        format!("<NAVI>[{name}]<INFO>town,1,2,0,101,0</INFO></NAVI>")
    }

    #[test]
    fn a_quest_has_its_lore_its_needs_and_its_people() {
        let text = format!(
            "Someone is looking for a hero.\n» <TIPBOX>First Quest<INFO>5</INFO></TIPBOX> completed\n¤ ^663399Level 90 or higher^000000\n\n\
             Speak with one of the old guards below\nNorth » {}\nSouth\n» {}\n\n» <TIPBOX>Back to previous Page<INFO>9</INFO></TIPBOX>\n\
             ¤ <TIPBOX>View Tip List<INFO>1000</INFO></TIPBOX>",
            npc("Guard"),
            npc("Guard")
        );
        let page = read("Q A Test (90)", &text);
        assert_eq!((page.parent, page.level.as_deref()), (Some(9), Some("90")));
        assert_eq!(page.lore, ["Someone is looking for a hero."]);
        let needs =
            vec![Need::Other("<TIPBOX>First Quest<INFO>5</INFO></TIPBOX> completed".into()), Need::Level("Lv. 90+".into(), "Level 90 or higher".into())];
        let people = vec![person(Some("North"), "Guard"), person(Some("South"), "Guard")];
        let note = Some("Speak with one of the old guards below".into());
        assert_eq!(page.blocks[..], [Block::Needs(needs), Block::People { title: "OLD GUARDS".into(), note, people }][..]);
    }

    #[test]
    fn conditions_after_the_person_are_needs_too() {
        let text = format!(
            "Hello?\n {}\n\nQuest Conditions\n¤ ^663399Level 95^000000\n» <TIPBOX>Q Other (95)<INFO>6</INFO></TIPBOX>\n\n» <TIPBOX>Region<INFO>7</INFO></TIPBOX>",
            format_args!("» {}", npc("A"))
        );
        let page = read("Q B (95)", &text);
        let needs = vec![Need::Level("Lv. 95".into(), "Level 95".into()), Need::Other("<TIPBOX>Other (95)<INFO>6</INFO></TIPBOX>".into())];
        assert_eq!(page.blocks[0], Block::Needs(needs));
        assert!(matches!(&page.blocks[1], Block::People { note: None, people, .. } if people[..] == [person(None, "A")]));
        assert_eq!(page.blocks[3..], [Block::Head("See also".into()), Block::Bullet("<TIPBOX>Region<INFO>7</INFO></TIPBOX>".into())]);
    }

    #[test]
    fn a_line_it_does_not_know_stays() {
        // Two people on one line, and a level line that lost its colour's start.
        let two = format!("{}'s {}", npc("Slum"), npc("Traces"));
        let page = read("Q C (1)", &format!("Words.\n\nBase Level 200 or higher^000000\n» {two}\nOdd <b> line"));
        assert_eq!(page.blocks[0], Block::Needs(vec![Need::Level("Lv. 200+".into(), "Base Level 200 or higher".into())]));
        assert_eq!(page.blocks[1..], [Block::Bullet(two), Block::Text("Odd <b> line".into())]);
    }

    #[test]
    fn other_pages_have_headings_and_lines() {
        let text = "One.\nTwo.\n\n¤ ^663399Some Heading^000000\n» a thing\nMaterials:\n» <ITEM>[X]<INFO>1</INFO></ITEM> x3\n/cmd: does it";
        let page = read("Refining", text);
        assert_eq!(page.lore.len(), 2);
        let bullet = |text: &str| Block::Bullet(text.into());
        let blocks = [
            Block::Head("Some Heading".into()),
            bullet("a thing"),
            Block::Head("Materials".into()),
            bullet("<ITEM>[X]<INFO>1</INFO></ITEM> x3"),
            Block::Text("/cmd: does it".into()),
        ];
        assert_eq!(page.blocks, blocks);
        let page = read("Series", "» First Kind\n» <ITEM>[X]<INFO>1</INFO></ITEM>\n» plain\n» <ITEM>[Y]<INFO>2</INFO></ITEM>\nAccessories\n[None]");
        assert_eq!(
            [&page.blocks[0], &page.blocks[2], &page.blocks[4]],
            [&Block::Head("First Kind".into()), &bullet("plain"), &Block::Head("Accessories".into())]
        );
        // What a quest asks for takes its heading along, and a heading over people is their cards'.
        let page = read(
            "Q D (1)",
            &format!("Hello.\n\n¤ ^663399Quests first^000000\n» <TIPBOX>A<INFO>2</INFO></TIPBOX> completed\n\n¤ ^663399Exchange^000000\n» {}", npc("A")),
        );
        assert!(matches!(&page.blocks[..], [Block::Needs(needs), Block::People { title, .. }] if title == "EXCHANGE" && needs.len() == 2), "{:?}", page.blocks);
        // A line that says it all is no heading, nor is one with nothing under it; a heading over the last links keeps them.
        let page = read(
            "Hunt",
            "Words.\nTarget: Poring\n» <ITEM>[X]<INFO>1</INFO></ITEM>\n\n¤ ^663399Alone^000000\n\n¤ ^663399Dungeons^000000\n» <TIPBOX>A<INFO>2</INFO> </TIPBOX>",
        );
        assert_eq!((page.lore.len(), &page.blocks[0]), (2, &bullet("<ITEM>[X]<INFO>1</INFO></ITEM>")));
        assert_eq!(page.blocks[2..], [bullet("Alone"), Block::Head("Dungeons".into()), bullet("<TIPBOX>A<INFO>2</INFO></TIPBOX>")]);
        // A list alone has no "See also" over it, and a person outside a quest is a line.
        assert_eq!(read("Lists", "» <TIPBOX>A<INFO>2</INFO></TIPBOX>").blocks.len(), 1);
        assert_eq!(read("Town", &format!("» {}", npc("Inn"))).blocks, [Block::Bullet(npc("Inn"))]);
    }

    #[test]
    fn groups_and_names() {
        for (id, title, group, name) in [
            (3, "Character: HP", Group::Character, "HP"),
            (6, "Stats: STR(Strength)", Group::Stats, "STR (Strength)"),
            (15, "Control Settings: Lock On", Group::Controls, "Lock On"),
            (18, "Item Appraisal", Group::Items, "Item Appraisal"),
            (47, "Pet System", Group::Pets, "Pet System"),
            (10091, "Pet Poring", Group::Pets, "Poring"),
            (8119, "Q Banquet (100)", Group::Quests, "Banquet"),
            (7085, "MD Shipwreck (10)", Group::Dungeons, "Shipwreck"),
            (99999, "Something new", Group::More, "Something new"),
        ] {
            assert_eq!((Group::of(id, title), label(group, title).as_str()), (group, name));
        }
        assert_eq!(episode("100 Episode 16.1 Quests").as_deref(), Some("16.1"));
        assert_eq!(episode("Quest,Episode,Chapter1"), None);
    }
}
