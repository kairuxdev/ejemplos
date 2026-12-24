//! Saved state: one record per line, fields separated by tabs.

use std::io;
use std::path::{Path, PathBuf};

use super::model::{JournalEntry, LogLine, Mission, MissionStatus, WORLDS};

const HEADER: &str = "nivora 1";

/// Everything that survives a restart.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub hour: u64,
    pub world: usize,
    pub monitored: Vec<usize>,
    pub decoded: Vec<usize>,
    pub missions: Vec<Mission>,
    pub journal: Vec<JournalEntry>,
}

impl Snapshot {
    /// State of a first run.
    pub fn sample() -> Self {
        let mission = |id, name: &str, world, days, crew, status, flown, log: &[(u64, &str)]| {
            let log = log.iter().map(|(hour, text)| LogLine {
                hour: *hour,
                text: (*text).into(),
            });
            Mission {
                id,
                name: name.into(),
                world,
                days,
                crew,
                status,
                flown,
                log: log.collect(),
            }
        };
        use MissionStatus::*;
        Self {
            hour: 200,
            world: 0,
            monitored: vec![0, 1, 2],
            decoded: Vec::new(),
            missions: vec![
                mission(
                    1,
                    "Deep Current",
                    0,
                    12,
                    4,
                    EnRoute,
                    104,
                    &[(96, "Launched from base"), (168, "A quarter of the way")],
                ),
                mission(
                    2,
                    "Amber Survey",
                    1,
                    18,
                    3,
                    EnRoute,
                    60,
                    &[(140, "Launched from base")],
                ),
                mission(3, "Quiet Plateau", 5, 26, 2, Planned, 0, &[]),
                mission(
                    4,
                    "First Light",
                    2,
                    5,
                    2,
                    Arrived,
                    120,
                    &[(20, "Launched from base"), (140, "Orbit reached at Lyra")],
                ),
            ],
            journal: vec![
                JournalEntry {
                    id: 2,
                    hour: 197,
                    world: 0,
                    title: "Expedition update".into(),
                    body: WORLDS[0].notes.into(),
                },
                JournalEntry {
                    id: 1,
                    hour: 140,
                    world: 2,
                    title: "First Light arrived".into(),
                    body: WORLDS[2].notes.into(),
                },
            ],
        }
    }

    pub fn encode(&self) -> String {
        let mut out = format!("{HEADER}\nhour\t{}\nworld\t{}\n", self.hour, self.world);
        for world in &self.monitored {
            out += &format!("monitored\t{world}\n");
        }
        for world in &self.decoded {
            out += &format!("decoded\t{world}\n");
        }
        for m in &self.missions {
            out += &format!(
                "mission\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                m.id,
                escape(&m.name),
                m.world,
                m.days,
                m.crew,
                m.status.label(),
                m.flown
            );
            // Log lines belong to the mission above them.
            for line in &m.log {
                out += &format!("log\t{}\t{}\n", line.hour, escape(&line.text));
            }
        }
        for e in &self.journal {
            out += &format!(
                "entry\t{}\t{}\t{}\t{}\t{}\n",
                e.id,
                e.hour,
                e.world,
                escape(&e.title),
                escape(&e.body)
            );
        }
        out
    }

    /// `None` when the text is not a complete state of this version.
    pub fn decode(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut state = Self {
            hour: 0,
            world: 0,
            monitored: Vec::new(),
            decoded: Vec::new(),
            missions: Vec::new(),
            journal: Vec::new(),
        };
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                ["hour", hour] => state.hour = hour.parse().ok()?,
                ["world", index] => state.world = world(index)?,
                ["monitored", index] => state.monitored.push(world(index)?),
                ["decoded", index] => state.decoded.push(world(index)?),
                ["mission", id, name, index, days, crew, status, flown] => {
                    state.missions.push(Mission {
                        id: id.parse().ok()?,
                        name: unescape(name),
                        world: world(index)?,
                        days: days.parse().ok()?,
                        crew: crew.parse().ok()?,
                        status: MissionStatus::ALL
                            .into_iter()
                            .find(|candidate| candidate.label() == *status)?,
                        flown: flown.parse().ok()?,
                        log: Vec::new(),
                    });
                }
                ["log", hour, text] => state.missions.last_mut()?.log.push(LogLine {
                    hour: hour.parse().ok()?,
                    text: unescape(text),
                }),
                ["entry", id, hour, index, title, body] => state.journal.push(JournalEntry {
                    id: id.parse().ok()?,
                    hour: hour.parse().ok()?,
                    world: world(index)?,
                    title: unescape(title),
                    body: unescape(body),
                }),
                _ => return None,
            }
        }
        Some(state)
    }
}

fn world(index: &str) -> Option<usize> {
    index.parse().ok().filter(|index| *index < WORLDS.len())
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// `NIVORA_DATA` when set, else the data folder of the user.
/// `None` keeps the state in memory only.
pub fn default_path() -> Option<PathBuf> {
    let folder = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if let Some(path) = std::env::var_os("NIVORA_DATA") {
        return Some(PathBuf::from(path)).filter(|path| !path.as_os_str().is_empty());
    }
    if cfg!(target_os = "android") {
        return android_folder().map(|data| data.join("state.tsv"));
    }
    folder("XDG_DATA_HOME")
        .or_else(|| folder("APPDATA"))
        .or_else(|| folder("HOME").map(|home| home.join(".local/share")))
        .map(|data| data.join("nivora/state.tsv"))
}

/// Private folder of the app. The process has the name of its package.
fn android_folder() -> Option<PathBuf> {
    let command = std::fs::read("/proc/self/cmdline").ok()?;
    let package = std::str::from_utf8(command.split(|byte| *byte == 0).next()?).ok()?;
    let valid = package.contains('.')
        && package
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_'));
    valid.then(|| PathBuf::from(format!("/data/data/{package}/files")))
}

/// Writes a new file and then swaps it in, so a crash halfway
/// leaves the previous state.
pub fn save(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("tmp");
    std::fs::write(&partial, snapshot.encode())?;
    std::fs::rename(&partial, path)
}

/// `Ok(None)` when nothing was saved yet.
pub fn load(path: &Path) -> io::Result<Option<Snapshot>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Snapshot::decode(&text)
            .map(Some)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not a Nivora state file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
