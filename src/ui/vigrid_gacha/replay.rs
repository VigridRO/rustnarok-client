//! The Gacha's replay mode, a dev switch (Caravan's `core/gacha_replay`): canned bridge replies from a fixture folder
//! answer the requests the state makes, instead of the server. It changes only what this client animates, never what
//! the server rolls or grants, and nothing it is given goes out: a run can show every reel and effect level without a
//! real pull.
//!
//! `RUSTNAROK_CLIENT_VIGRID_GACHA_REPLAY=<dir>`: the folder's `replay.txt` names a file per key (`info`, `pull1`,
//! `pull10`, `claim`; "<key> <file>" lines, '#' comments), and `RUSTNAROK_CLIENT_VIGRID_GACHA_REPLAY_<KEY>=<file>`
//! overrides one. Caravan's `Port/vigrid/fixtures/gacha` is such a folder.

use std::collections::HashMap;
use std::path::PathBuf;

use super::state::{Req, request_kind};

/// One canned reply, for the request `send` gave `id`.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub id: u16,
    pub kind: Req,
    pub lines: Vec<String>,
}

pub struct Replay {
    dir: PathBuf,
    /// Key -> file name.
    files: HashMap<String, String>,
    queue: Vec<Answer>,
    next: u16,
}

/// A text file's lines without line ends or blank lines; None when it can't be read.
fn read_lines(path: &std::path::Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.lines().map(|line| line.trim_end_matches('\r')).filter(|line| !line.is_empty()).map(str::to_owned).collect())
}

impl Replay {
    pub fn new(dir: impl Into<PathBuf>, overrides: &[(&str, &str)]) -> Self {
        let dir = dir.into();
        let mut files = HashMap::new();
        for line in read_lines(&dir.join("replay.txt")).unwrap_or_default() {
            let mut words = line.split_whitespace();
            if let (false, Some(key), Some(file)) = (line.starts_with('#'), words.next(), words.next()) {
                files.insert(key.to_owned(), file.to_owned());
            }
        }
        for (key, file) in overrides {
            files.insert((*key).to_owned(), (*file).to_owned());
        }
        Self { dir, files, queue: Vec::new(), next: 0 }
    }

    /// From the dev switches; None when the folder isn't set.
    pub fn from_env() -> Option<Self> {
        let dir = std::env::var("RUSTNAROK_CLIENT_VIGRID_GACHA_REPLAY").ok().filter(|dir| !dir.is_empty())?;
        let overrides: Vec<(&str, String)> = ["info", "pull1", "pull10", "claim"]
            .into_iter()
            .filter_map(|key| {
                let file = std::env::var(format!("RUSTNAROK_CLIENT_VIGRID_GACHA_REPLAY_{}", key.to_uppercase())).ok()?;
                (!file.is_empty()).then_some((key, file))
            })
            .collect();
        let overrides: Vec<(&str, &str)> = overrides.iter().map(|(key, file)| (*key, file.as_str())).collect();
        eprintln!("vigrid gacha: replaying from {dir}; nothing is sent to the server");
        Some(Self::new(dir, &overrides))
    }

    /// A request line's key: "info", "pull<n>", "claim"; "" for none.
    pub fn key(line: &str) -> String {
        let mut words = line.split_whitespace();
        if words.next() != Some("gacha") {
            return String::new();
        }
        let mut word = words.next().unwrap_or_default();
        if !["info", "claim", "pull"].contains(&word) {
            word = words.next().unwrap_or_default();
        }
        match word {
            "info" | "claim" => word.to_owned(),
            "pull" => match words.next() {
                Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("pull{n}"),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    /// The file that answers `line`, if one is named.
    pub fn file_for(&self, line: &str) -> Option<&str> {
        self.files.get(&Self::key(line)).map(String::as_str)
    }

    /// Takes a request in the bridge's place: its answer is queued and its id returned; None (as the bridge's) when no
    /// fixture answers it.
    pub fn send(&mut self, line: &str) -> Option<u16> {
        let lines = read_lines(&self.dir.join(self.file_for(line)?))?;
        self.next = self.next.wrapping_add(1).max(1);
        self.queue.push(Answer { id: self.next, kind: request_kind(line), lines });
        Some(self.next)
    }

    /// The answers queued since the last call, oldest first; handed over a tick later, as replies come after requests.
    pub fn take_answers(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.queue)
    }
}
