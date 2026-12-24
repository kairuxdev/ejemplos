//! Shared state of the app: signals that the pages observe, the
//! actions that change them and the simulation clock.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kairux::ScrollId;
use kairux::widgets::{ScrollController, Signal};

use super::model::*;
use super::storage::{self, Snapshot};

/// Rate of the animations.
const FRAME: f64 = 1.0 / 30.0;
/// Turn of the planet per frame at 1x: ten seconds per lap.
const SPIN: f32 = 1.0 / 300.0;

pub struct Store {
    pub paused: Signal<bool>,
    pub speed: Signal<u32>,
    /// Mission clock in whole hours. One second is one hour at 1x.
    pub hour: Signal<u64>,
    /// The same clock with its fraction, for smooth motion.
    pub time: Signal<f64>,
    /// Turn of the planet and phase of the instruments, 0 to 1.
    pub phase: Signal<f32>,
    pub world: Signal<usize>,
    pub monitored: Signal<Vec<usize>>,
    pub decoded: Signal<Vec<usize>>,
    pub missions: Signal<Vec<Mission>>,
    pub filter: Signal<MissionFilter>,
    /// Mission shown by the detail page.
    pub open_mission: Signal<Option<u32>>,
    /// Mission waiting for the user to confirm its abort.
    pub aborting: Signal<Option<u32>>,
    pub journal: Signal<Vec<JournalEntry>>,
    pub scroll: ScrollController,
    reduced_motion: AtomicBool,
    clock: Mutex<Clock>,
    path: Mutex<Option<PathBuf>>,
}

#[derive(Default)]
struct Clock {
    time: f64,
    frame: f64,
}

impl Store {
    /// Opens the saved state, or the sample on a first run.
    pub fn open(path: Option<PathBuf>) -> Self {
        let loaded = path.as_deref().map(storage::load).transpose();
        let (snapshot, path) = match loaded {
            Ok(snapshot) => (snapshot.flatten(), path),
            Err(error) => {
                // Keep a file we cannot read instead of replacing it.
                eprintln!(
                    "nivora: the saved state was not loaded, changes stay in memory: {error}"
                );
                (None, None)
            }
        };
        Self::new(snapshot.unwrap_or_else(Snapshot::sample), path)
    }

    pub fn in_memory() -> Self {
        Self::new(Snapshot::sample(), None)
    }

    fn new(snapshot: Snapshot, path: Option<PathBuf>) -> Self {
        Self {
            paused: Signal::new(false),
            speed: Signal::new(1),
            hour: Signal::new(snapshot.hour),
            time: Signal::new(snapshot.hour as f64),
            phase: Signal::new(0.0),
            world: Signal::new(snapshot.world),
            monitored: Signal::new(snapshot.monitored),
            decoded: Signal::new(snapshot.decoded),
            missions: Signal::new(snapshot.missions),
            filter: Signal::new(MissionFilter::All),
            open_mission: Signal::new(None),
            aborting: Signal::new(None),
            journal: Signal::new(snapshot.journal),
            scroll: ScrollController::new(ScrollId(1)),
            reduced_motion: AtomicBool::new(false),
            clock: Mutex::new(Clock {
                time: snapshot.hour as f64,
                frame: 0.0,
            }),
            path: Mutex::new(path),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            hour: self.hour.get(),
            world: self.world.get(),
            monitored: self.monitored.get(),
            decoded: self.decoded.get(),
            missions: self.missions.get(),
            journal: self.journal.get(),
        }
    }

    pub fn restore(&self, snapshot: Snapshot) {
        self.clock.lock().unwrap().time = snapshot.hour as f64;
        self.hour.set(snapshot.hour);
        self.time.set(snapshot.hour as f64);
        self.world.set(snapshot.world);
        self.monitored.set(snapshot.monitored);
        self.decoded.set(snapshot.decoded);
        self.missions.set(snapshot.missions);
        self.journal.set(snapshot.journal);
    }

    pub fn save(&self) {
        let mut path = self.path.lock().unwrap();
        let Some(file) = path.as_deref() else {
            return;
        };
        if let Err(error) = storage::save(file, &self.snapshot()) {
            // Say it once, not after every change.
            eprintln!("nivora: the state cannot be saved: {error}");
            *path = None;
        }
    }

    // ---------- simulation ----------

    pub fn set_reduced_motion(&self, reduced: bool) {
        self.reduced_motion.store(reduced, Ordering::Relaxed);
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion.load(Ordering::Relaxed)
    }

    /// Moves the clock. Signals change only when what they show
    /// does, so an idle tick rebuilds nothing.
    pub fn advance(&self, elapsed: Duration) {
        if self.paused.get() {
            return;
        }
        // A long gap is a suspended window, not time to catch up.
        let elapsed = elapsed.as_secs_f64().min(1.0);
        let speed = self.speed.get();
        let (time, frame) = {
            let mut clock = self.clock.lock().unwrap();
            clock.time += elapsed * f64::from(speed);
            clock.frame += elapsed;
            let frame = clock.frame >= FRAME;
            if frame {
                clock.frame = 0.0;
            }
            (clock.time, frame)
        };
        if frame && !self.reduced_motion() {
            self.time.set(time);
            self.phase
                .update(|phase| *phase = (*phase + SPIN * speed as f32).fract());
        }
        let now = time as u64;
        let before = self.hour.get();
        if now > before {
            self.hour.set(now);
            self.fly(now - before, now);
            if now / 24 > before / 24 {
                self.save();
            }
        }
    }

    fn fly(&self, hours: u64, now: u64) {
        let flying =
            |missions: &Vec<Mission>| missions.iter().any(|m| m.status == MissionStatus::EnRoute);
        if !self.missions.with(flying) {
            return;
        }
        let mut arrived = Vec::new();
        self.missions.update(|missions| {
            for mission in missions {
                if mission.fly(hours, now) {
                    arrived.push((mission.world, mission.name.clone()));
                }
            }
        });
        for (world, name) in arrived {
            self.write_entry(world, format!("{name} arrived"), WORLDS[world].notes);
        }
    }

    // ---------- missions ----------

    pub fn mission(&self, id: u32) -> Option<Mission> {
        self.missions
            .with(|missions| missions.iter().find(|m| m.id == id).cloned())
    }

    pub fn plan_mission(&self, name: &str, world: usize, days: u32, crew: u32) -> u32 {
        let hour = self.hour.get();
        let mut id = 0;
        self.missions.update(|missions| {
            id = missions.iter().map(|m| m.id).max().unwrap_or(0) + 1;
            let mut mission = Mission {
                id,
                name: name.trim().into(),
                world,
                days,
                crew,
                status: MissionStatus::Planned,
                flown: 0,
                log: Vec::new(),
            };
            mission.note(hour, "Flight plan approved");
            missions.insert(0, mission);
        });
        self.save();
        id
    }

    pub fn order(&self, id: u32, order: Order) {
        let hour = self.hour.get();
        self.missions.update(|missions| {
            if let Some(mission) = missions.iter_mut().find(|m| m.id == id) {
                mission.order(order, hour);
            }
        });
        self.save();
    }

    /// Removes a mission that is not flying.
    pub fn remove_mission(&self, id: u32) {
        self.missions
            .update(|missions| missions.retain(|m| m.id != id || m.status.is_active()));
        self.save();
    }

    // ---------- worlds and signals ----------

    pub fn select_world(&self, world: usize) {
        if self.world.set(world) {
            self.save();
        }
    }

    pub fn toggle_monitored(&self, world: usize) {
        toggle(&self.monitored, world);
        self.save();
    }

    /// Decodes the signal of a world, if it is heard well enough.
    pub fn decode(&self, world: usize, frequency: f32) -> bool {
        if signal_strength(world, frequency) < DECODE_STRENGTH
            || self.decoded.with(|decoded| decoded.contains(&world))
        {
            return false;
        }
        toggle(&self.decoded, world);
        self.write_entry(
            world,
            format!("Signal from {} decoded", WORLDS[world].name),
            WORLDS[world].message,
        );
        true
    }

    // ---------- journal ----------

    pub fn write_entry(&self, world: usize, title: impl Into<String>, body: impl Into<String>) {
        let hour = self.hour.get();
        self.journal.update(|entries| {
            let id = entries.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
            entries.insert(
                0,
                JournalEntry {
                    id,
                    hour,
                    world,
                    title: title.into(),
                    body: body.into(),
                },
            );
        });
        self.save();
    }

    pub fn remove_entry(&self, id: u32) {
        self.journal
            .update(|entries| entries.retain(|entry| entry.id != id));
        self.save();
    }
}

fn toggle(list: &Signal<Vec<usize>>, value: usize) {
    list.update(|values| match values.iter().position(|v| *v == value) {
        Some(at) => {
            values.remove(at);
        }
        None => {
            values.push(value);
            values.sort_unstable();
        }
    });
}
