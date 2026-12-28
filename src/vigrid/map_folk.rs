//! The NPCs of the map on the big minimap: the server's own list of them (`db map`), and until it comes, or on a server
//! without one, those of the navigation tables.

use super::db_client::Io;
use super::db_model::{atoi, field, parse_page, req_map};

/// How long an answer may take, and how long to wait after a `busy` or none before asking again.
const PATIENCE_MS: u64 = 8000;
const AGAIN_MS: u64 = 1500;
const TRIES: u32 = 4;

pub type Person = (String, [i32; 2]);

#[derive(Debug, Default)]
pub struct Folk {
    /// The map they're on.
    map: String,
    pub people: Vec<Person>,
    /// The request under way: its id and when it was sent.
    asked: Option<(u16, u64)>,
    /// When to ask next, while there's something to ask for.
    next: Option<u64>,
    tries: u32,
}

impl Folk {
    /// Each frame, with the map that's shown (None: none is). `tables`: the people the navigation tables have on it.
    pub fn tick(&mut self, map: Option<&str>, tables: impl FnOnce() -> Vec<Person>, io: &mut dyn Io) {
        let Some(map) = map else { return };
        let now = io.now();
        if self.map != map {
            *self = Self { map: map.to_owned(), people: tables(), next: Some(now), ..Self::default() };
        }
        if self.asked.is_some_and(|(_, at)| now >= at + PATIENCE_MS) {
            self.later(now);
        }
        if self.asked.is_none() && self.next.is_some_and(|at| now >= at) {
            match io.send(&req_map(&self.map)) {
                Some(id) => (self.asked, self.tries) = (Some((id, now)), self.tries + 1),
                // Not connected (yet).
                None => self.next = Some(now + AGAIN_MS),
            }
        }
    }

    fn later(&mut self, now: u64) {
        self.asked = None;
        self.next = (self.tries < TRIES).then_some(now + AGAIN_MS);
    }

    /// An answer to it; false when it's somebody else's.
    pub fn heard(&mut self, id: u16, lines: &[String], now: u64) -> bool {
        if self.asked.is_none_or(|(own, _)| own != id) {
            return false;
        }
        let page = parse_page(lines);
        if page.kind == "map" && field(&page.head, 0) == self.map {
            let here = page.lines.iter().filter(|(tag, _)| tag == "npchere");
            self.people = here.map(|(_, line)| (field(line, 1).to_owned(), [2, 3].map(|at| atoi(field(line, at))))).collect();
            (self.asked, self.next) = (None, None);
        } else if page.kind == "none" {
            (self.asked, self.next) = (None, None);
        } else {
            self.later(now);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Line(Vec<String>, u64, bool);

    impl Io for Line {
        fn send(&mut self, text: &str) -> Option<u16> {
            self.2.then(|| {
                self.0.push(text.to_owned());
                self.0.len() as u16
            })
        }
        fn now(&self) -> u64 {
            self.1
        }
    }

    #[test]
    fn asks_the_server_and_keeps_the_tables_till_it_answers() {
        let (mut folk, mut io) = (Folk::default(), Line(vec![], 0, false));
        let tables = || vec![("Kafra".to_owned(), [1, 2])];
        folk.tick(None, tables, &mut io);
        assert!(folk.people.is_empty());
        // Not connected yet.
        folk.tick(Some("amatsu"), tables, &mut io);
        assert_eq!(folk.people, tables());
        (io.1, io.2) = (AGAIN_MS, true);
        folk.tick(Some("amatsu"), tables, &mut io);
        folk.tick(Some("amatsu"), tables, &mut io);
        assert_eq!(io.0, ["db map amatsu"]);
        // Busy: once more, a little later.
        assert!(folk.heard(1, &["[vgauto] busy".into()], io.1) && !folk.heard(1, &[], io.1));
        folk.tick(Some("amatsu"), tables, &mut io);
        assert_eq!(io.0.len(), 1);
        io.1 += AGAIN_MS;
        folk.tick(Some("amatsu"), tables, &mut io);
        assert!(!folk.heard(9, &[], io.1));
        let lines = ["[vgauto] db map amatsu", "[vgauto] db mobhere 1|A|1|", "[vgauto] db npchere 12|Healer|219|235"].map(str::to_owned);
        assert!(folk.heard(2, &lines, io.1));
        assert_eq!(folk.people, [("Healer".to_owned(), [219, 235])]);
        io.1 += 60_000;
        folk.tick(Some("amatsu"), tables, &mut io);
        assert_eq!(io.0.len(), 2);
        // Another map; no answer at all is given up on, with the tables' people.
        for _ in 0..40 {
            folk.tick(Some("izlude"), tables, &mut io);
            io.1 += AGAIN_MS;
        }
        assert_eq!((io.0.len(), folk.people.clone()), (2 + TRIES as usize, tables()));
    }
}
