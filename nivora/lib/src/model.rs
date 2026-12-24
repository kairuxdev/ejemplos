//! Domain of the app: worlds, missions, journal and signals.
//! Nothing here knows about widgets.

use kairux::Color;

/// Surface family that the planet painter knows how to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Ocean,
    Desert,
    Rock,
}

#[derive(Clone, Copy, Debug)]
pub struct World {
    pub name: &'static str,
    pub class: &'static str,
    pub region: &'static str,
    pub notes: &'static str,
    pub terrain: Terrain,
    pub tint: Color,
    /// Distance in light years.
    pub distance: f32,
    /// Mean temperature in degrees Celsius.
    pub temperature: i32,
    /// Surface gravity, Earth = 1.
    pub gravity: f32,
    pub moons: u32,
    /// Band in GHz where the world can be heard.
    pub band: f32,
    /// What its signal says once decoded.
    pub message: &'static str,
}

pub const WORLDS: [World; 6] = [
    World {
        name: "Kepler",
        class: "Ocean world",
        region: "Northern basin",
        notes: "Ice clouds cover the basin. Scans show high mineral variance near the ridge.",
        terrain: Terrain::Ocean,
        tint: Color(126, 189, 232),
        distance: 41.2,
        temperature: 14,
        gravity: 1.1,
        moons: 1,
        band: 2.4,
        message: "Tides follow a 31 hour cycle, driven by the inner moon.",
    },
    World {
        name: "Helios",
        class: "Desert world",
        region: "Amber dunes",
        notes: "Dust storms are moving across the equator. The western rim is clear.",
        terrain: Terrain::Desert,
        tint: Color(252, 164, 96),
        distance: 53.9,
        temperature: 61,
        gravity: 0.8,
        moons: 2,
        band: 5.1,
        message: "Static bursts match the storm front: the dust is charged.",
    },
    World {
        name: "Lyra",
        class: "Rocky world",
        region: "Violet shelf",
        notes: "The night side is cooling. Auroras trace the edge of the southern shelf.",
        terrain: Terrain::Rock,
        tint: Color(190, 148, 240),
        distance: 76.5,
        temperature: -48,
        gravity: 0.6,
        moons: 0,
        band: 7.3,
        message: "The auroras repeat every nine hours, in step with its star.",
    },
    World {
        name: "Thalassa",
        class: "Ocean world",
        region: "Coral meridian",
        notes: "Shallow seas from pole to pole. The archipelago is a good landing site.",
        terrain: Terrain::Ocean,
        tint: Color(112, 224, 196),
        distance: 88.0,
        temperature: 22,
        gravity: 0.9,
        moons: 3,
        band: 3.6,
        message: "A slow pulse comes from the archipelago, below the sea floor.",
    },
    World {
        name: "Ember",
        class: "Volcanic world",
        region: "Cinder rift",
        notes: "Two vents are active along the rift. Keep the orbit above the ash layer.",
        terrain: Terrain::Desert,
        tint: Color(240, 104, 84),
        distance: 104.6,
        temperature: 212,
        gravity: 1.4,
        moons: 0,
        band: 8.5,
        message: "The rift hums before each eruption, about four hours ahead.",
    },
    World {
        name: "Boreas",
        class: "Ice world",
        region: "Silent plateau",
        notes: "The plateau is flat for a thousand kilometers. Winds are weak at dawn.",
        terrain: Terrain::Rock,
        tint: Color(176, 206, 232),
        distance: 131.4,
        temperature: -121,
        gravity: 0.7,
        moons: 4,
        band: 1.5,
        message: "Echoes under the plateau point to a buried lake.",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionStatus {
    Planned,
    EnRoute,
    OnHold,
    Arrived,
    Aborted,
}

impl MissionStatus {
    pub const ALL: [Self; 5] = [
        Self::Planned,
        Self::EnRoute,
        Self::OnHold,
        Self::Arrived,
        Self::Aborted,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Planned => "Planned",
            Self::EnRoute => "En route",
            Self::OnHold => "On hold",
            Self::Arrived => "Arrived",
            Self::Aborted => "Aborted",
        }
    }

    pub fn is_finished(self) -> bool {
        matches!(self, Self::Arrived | Self::Aborted)
    }

    /// Whether the crew is away from base.
    pub fn is_active(self) -> bool {
        matches!(self, Self::EnRoute | Self::OnHold)
    }
}

/// Something the user can order a mission to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Launch,
    Hold,
    Resume,
    Abort,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub hour: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub id: u32,
    pub name: String,
    pub world: usize,
    pub days: u32,
    pub crew: u32,
    pub status: MissionStatus,
    /// Mission hours already flown.
    pub flown: u64,
    pub log: Vec<LogLine>,
}

impl Mission {
    pub fn total_hours(&self) -> u64 {
        u64::from(self.days) * 24
    }

    pub fn remaining_hours(&self) -> u64 {
        self.total_hours().saturating_sub(self.flown)
    }

    pub fn progress(&self) -> f32 {
        (self.flown as f32 / self.total_hours().max(1) as f32).clamp(0.0, 1.0)
    }

    /// Applies an order. `false` when the status does not allow it.
    pub fn order(&mut self, order: Order, hour: u64) -> bool {
        use MissionStatus::*;
        let (status, text) = match (order, self.status) {
            (Order::Launch, Planned) => (EnRoute, "Launched from base"),
            (Order::Hold, EnRoute) => (OnHold, "Holding position"),
            (Order::Resume, OnHold) => (EnRoute, "Course resumed"),
            (Order::Abort, EnRoute | OnHold) => (Aborted, "Mission aborted"),
            _ => return false,
        };
        self.status = status;
        self.note(hour, text);
        true
    }

    /// Flies for `hours` that end at `now`. `true` on arrival.
    pub fn fly(&mut self, hours: u64, now: u64) -> bool {
        if self.status != MissionStatus::EnRoute {
            return false;
        }
        let total = self.total_hours();
        let before = self.flown;
        self.flown = (before + hours).min(total);
        for (percent, text) in [
            (25, "A quarter of the way"),
            (50, "Halfway: turning to brake"),
            (75, "Final approach"),
        ] {
            let mark = total * percent / 100;
            if before < mark && self.flown >= mark {
                self.note(now, text);
            }
        }
        if self.flown < total {
            return false;
        }
        self.status = MissionStatus::Arrived;
        self.note(now, format!("Orbit reached at {}", WORLDS[self.world].name));
        true
    }

    pub fn note(&mut self, hour: u64, text: impl Into<String>) {
        self.log.push(LogLine {
            hour,
            text: text.into(),
        });
    }
}

/// Which missions the list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionFilter {
    All,
    Active,
    Planned,
    Finished,
}

impl MissionFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Active, Self::Planned, Self::Finished];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Active => "Active",
            Self::Planned => "Planned",
            Self::Finished => "Finished",
        }
    }

    pub fn accepts(self, status: MissionStatus) -> bool {
        match self {
            Self::All => true,
            Self::Active => status.is_active(),
            Self::Planned => status == MissionStatus::Planned,
            Self::Finished => status.is_finished(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct JournalEntry {
    pub id: u32,
    pub hour: u64,
    pub world: usize,
    pub title: String,
    pub body: String,
}

impl JournalEntry {
    pub fn matches(&self, query: &str) -> bool {
        contains(&self.title, query)
            || contains(&self.body, query)
            || contains(WORLDS[self.world].name, query)
    }
}

impl World {
    pub fn matches(&self, query: &str) -> bool {
        [self.name, self.class, self.region]
            .iter()
            .any(|text| contains(text, query))
    }
}

fn contains(text: &str, query: &str) -> bool {
    text.to_lowercase().contains(&query.trim().to_lowercase())
}

pub const BAND_MIN: f32 = 1.0;
pub const BAND_MAX: f32 = 9.0;
/// Strength from which a signal can be decoded.
pub const DECODE_STRENGTH: f32 = 0.8;

/// How well `world` is heard at `frequency`, from 0 to 1.
pub fn signal_strength(world: usize, frequency: f32) -> f32 {
    let distance = (frequency - WORLDS[world].band) / 0.9;
    (-distance * distance).exp()
}

/// Mission time as people read it: `Day 3 · 07:00`.
pub fn format_hour(hour: u64) -> String {
    format!("Day {} · {:02}:00", hour / 24 + 1, hour % 24)
}

pub fn format_duration(hours: u64) -> String {
    match (hours / 24, hours % 24) {
        (0, hours) => format!("{hours} h"),
        (days, 0) => format!("{days} d"),
        (days, hours) => format!("{days} d {hours} h"),
    }
}
