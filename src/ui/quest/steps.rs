//! What a quest asks for next, as rathena's scripts have it (`steps.txt`, made by tools/quest-steps/build.py), with a
//! few lines by hand (`steps_extra.txt`).

use std::sync::LazyLock;

use super::HashMap;

/// An NPC of the scripts: where it stands, its sprite (a number or a name) and its name, empty for a bare spot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spot {
    pub map: String,
    pub cell: [i32; 2],
    pub sprite: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Steps {
    /// Who takes the quest on: any of them.
    pub at: Vec<Spot>,
    /// Who gives it, when nothing shows who takes it on.
    pub back: Option<Spot>,
    pub by: Vec<Spot>,
    /// Who to talk to before that, in order, while the log says nothing new: twice for two talks.
    pub via: Vec<Spot>,
    pub items: Vec<(u32, u32)>,
    pub zeny: u32,
    /// Monsters the script calls.
    pub fights: Vec<String>,
    /// By hand: things to do first, and what follows.
    pub first: Vec<String>,
    pub then: Option<String>,
    pub next: Option<u32>,
    pub end: bool,
}

fn spot(text: &str) -> Option<Spot> {
    let mut parts = text.splitn(5, ',');
    let map = parts.next()?.to_owned();
    let cell = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    let [sprite, name] = [(); 2].map(|()| parts.next().unwrap_or_default().to_owned());
    Some(Spot { map, cell, sprite, name })
}

fn read(files: &[&str]) -> HashMap<u32, Steps> {
    let mut all: HashMap<u32, Steps> = HashMap::new();
    for line in files.iter().flat_map(|file| file.lines()).filter(|line| !line.starts_with('#')) {
        let mut parts = line.split('\t');
        let Some(id) = parts.next().and_then(|id| id.parse().ok()) else { continue };
        let steps = all.entry(id).or_default();
        for (kind, value) in parts.map(|part| part.split_once(':').unwrap_or((part, ""))) {
            match kind {
                "at" => steps.at.extend(spot(value)),
                "back" => steps.back = spot(value),
                "via" => steps.via.extend(spot(value)),
                "by" => steps.by.extend(spot(value)),
                "item" => steps.items.extend(value.split_once(',').and_then(|(id, count)| Some((id.parse().ok()?, count.parse().ok()?)))),
                "zeny" => steps.zeny = value.parse().unwrap_or(0),
                "fight" => steps.fights.push(value.to_owned()),
                "do" => steps.first.push(value.to_owned()),
                "then" => steps.then = Some(value.to_owned()),
                "next" => steps.next = value.parse().ok(),
                "end" => steps.end = true,
                "hide" => steps.fights.clear(),
                _ => {}
            }
        }
    }
    all
}

pub fn of(id: u32) -> Option<&'static Steps> {
    static ALL: LazyLock<HashMap<u32, Steps>> = LazyLock::new(|| read(&[include_str!("steps.txt"), include_str!("steps_extra.txt")]));
    ALL.get(&id)
}

/// The step in a few words, for a quest whose own summary is empty.
pub fn short(id: u32) -> Option<String> {
    let steps = of(id)?;
    let spot = steps.at.first().or(steps.back.as_ref()).filter(|spot| !spot.name.is_empty())?;
    Some(format!("Talk to {}", spot.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_steps() {
        let all = read(&[
            "# words\n7\tat:town,1,2,4_M_A,Ann, the Cook\tat:town,3,4,-1,\titem:512,3\tfight:Rocker\tnext:8\n8\tby:town,1,2\tend\n",
            "7\thide:fight\tdo:Run\n",
        ]);
        let seven = &all[&7];
        assert_eq!(seven.at[0], Spot { map: "town".into(), cell: [1, 2], sprite: "4_M_A".into(), name: "Ann, the Cook".into() });
        assert_eq!((seven.at[1].name.as_str(), &seven.items[..], seven.next), ("", &[(512, 3)][..], Some(8)));
        assert_eq!((seven.fights.len(), &seven.first[..]), (0, &["Run".to_owned()][..]));
        assert!(all[&8].end && all[&8].by.len() == 1);
    }

    #[test]
    fn the_made_file_reads_whole() {
        // Munkenro's test: its soldiers by hand, its NPC by the scripts.
        let steps = of(10078).unwrap();
        assert_eq!((steps.at[0].name.as_str(), steps.at[0].cell, steps.fights.len(), steps.first.len()), ("Munkenro", [230, 197], 0, 2));
        assert_eq!(short(10078).as_deref(), Some("Talk to Munkenro"));
        // Between two friends who don't talk, three times over while the log shows one quest.
        let via: Vec<&str> = of(12002).unwrap().via.iter().map(|spot| spot.name.as_str()).collect();
        assert_eq!((via, of(12002).unwrap().at[0].name.as_str()), (vec!["Digotz", "Maku", "Maku"], "Digotz"));
        // Every quest of that chain has someone to see, those standing as copies in other files too.
        for id in 10057..=10078 {
            assert!(!of(id).unwrap().at.is_empty(), "{id}");
        }
    }
}
