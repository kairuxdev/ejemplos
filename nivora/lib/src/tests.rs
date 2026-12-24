use super::model::*;
use super::storage::{self, Snapshot};
use super::store::Store;
use super::*;

use kairux::runtime::{CursorKind, Event, PointerButton};
use kairux::widgets::{SemanticsAction, SemanticsValue};
use kairux::{AccessibilityRole, SemanticsNode};
use std::time::Instant;

/// The running app and what a person can do with it.
struct Screen<A: Application> {
    rt: Runtime<Simulation<A>>,
    store: Arc<Store>,
    now: Instant,
}

/// Tall enough to show every page without scrolling.
fn open() -> Screen<impl Application> {
    open_at(1360, 2600, Store::in_memory())
}

fn open_at(width: usize, height: usize, store: Store) -> Screen<impl Application> {
    let store = Arc::new(store);
    let app = simulation(store.clone());
    let mut config = app.config().unwrap();
    if std::env::var("NIVORA_BACKEND").as_deref() == Ok("cpu") {
        config = config.with_backend_preference(BackendPreference::Cpu);
    }
    let metrics = SurfaceMetrics::new(width, height, 1.0).unwrap();
    let mut rt = Runtime::new_with_surface_metrics(config, app, metrics).unwrap();
    rt.render().unwrap();
    Screen {
        rt,
        store,
        now: Instant::now(),
    }
}

impl<A: Application> Screen<A> {
    fn refresh(&mut self) {
        self.rt.flush().unwrap();
        self.rt.render().unwrap();
    }

    fn shows(&self, text: &str) -> bool {
        self.rt.semantics_tree().iter().any(|node| {
            [&node.label, &node.description]
                .into_iter()
                .flatten()
                .any(|label| label.contains(text))
        })
    }

    fn button(&self, label: &str) -> SemanticsNode {
        self.rt
            .semantics_tree()
            .iter()
            .find(|node| {
                node.role == AccessibilityRole::Button
                    && !node.blocked
                    && node.label.as_deref() == Some(label)
            })
            .cloned()
            .unwrap_or_else(|| panic!("no button {label}"))
    }

    fn press(&mut self, (x, y): (f32, f32)) {
        let (x, y) = (x as usize, y as usize);
        self.rt
            .dispatch(Event::pointer_down(PointerButton::Primary, x, y))
            .unwrap();
        self.rt
            .dispatch(Event::pointer_up(PointerButton::Primary, x, y))
            .unwrap();
        self.refresh();
    }

    fn tap(&mut self, label: &str) {
        let (x, y, width, height) = self.button(label).bounds;
        self.press((x + width / 2.0, y + height / 2.0));
    }

    /// Replaces the value of a field or a slider.
    fn enter(&mut self, label: &str, value: SemanticsValue) {
        let node = self
            .rt
            .semantics_tree()
            .iter()
            .find(|node| node.label.as_deref() == Some(label) && node.value.is_some())
            .unwrap_or_else(|| panic!("no field {label}"))
            .id;
        let action = SemanticsAction::SetValue(value);
        assert!(self.rt.perform_semantics_action(node, action), "{label}");
        self.refresh();
    }

    fn write(&mut self, label: &str, text: &str) {
        self.enter(label, SemanticsValue::Text(text.into()));
    }

    fn run(&mut self, hours: u64) {
        let speed = u64::from(self.store.speed.get());
        for _ in 0..hours / speed {
            self.store.advance(Duration::from_secs(1));
        }
        self.refresh();
    }

    fn mission(&self, name: &str) -> Mission {
        self.store
            .missions
            .get()
            .into_iter()
            .find(|m| m.name == name)
            .unwrap_or_else(|| panic!("no mission {name}"))
    }
}

// ---------- domain ----------

#[test]
fn state_survives_a_round_trip_and_rejects_damage() {
    let mut state = Snapshot::sample();
    state.decoded = vec![3];
    state.missions[0].name = "Tab\there \\ back\\nslash".into();
    state.journal[0].body = "Two\nlines\r\n and a \\t".into();
    let text = state.encode();
    assert_eq!(Snapshot::decode(&text), Some(state));

    assert_eq!(Snapshot::decode(""), None);
    assert_eq!(Snapshot::decode("nivora 2\n"), None);
    assert_eq!(Snapshot::decode("nivora 1\nworld\t99\n"), None);
    assert_eq!(Snapshot::decode("nivora 1\nlog\t1\torphan\n"), None);
    let cut = &text[..text.find("\tEn route").unwrap()];
    assert_eq!(Snapshot::decode(cut), None);
}

#[test]
fn orders_follow_the_status_of_the_mission() {
    let mut mission = Snapshot::sample().missions[2].clone();
    for (order, accepted, status) in [
        (Order::Hold, false, MissionStatus::Planned),
        (Order::Abort, false, MissionStatus::Planned),
        (Order::Launch, true, MissionStatus::EnRoute),
        (Order::Launch, false, MissionStatus::EnRoute),
        (Order::Hold, true, MissionStatus::OnHold),
        (Order::Resume, true, MissionStatus::EnRoute),
        (Order::Abort, true, MissionStatus::Aborted),
        (Order::Resume, false, MissionStatus::Aborted),
    ] {
        assert_eq!(mission.order(order, 0), accepted, "{order:?}");
        assert_eq!(mission.status, status, "after {order:?}");
    }
    assert_eq!(mission.log.len(), 4);
}

#[test]
fn a_long_step_logs_every_milestone_and_arrives_once() {
    let mut mission = Snapshot::sample().missions[2].clone();
    mission.order(Order::Launch, 0);
    assert!(mission.fly(10_000, 10_000));
    assert_eq!(mission.flown, mission.total_hours());
    assert_eq!(mission.log.len(), 5);
    assert!(!mission.fly(1, 10_001));
}

#[test]
fn every_world_can_be_decoded_on_its_band_only() {
    for (index, world) in WORLDS.iter().enumerate() {
        assert!((BAND_MIN..=BAND_MAX).contains(&world.band));
        assert_eq!(signal_strength(index, world.band), 1.0);
        assert!(signal_strength(index, world.band + 1.0) < DECODE_STRENGTH);
    }
}

#[test]
fn saved_state_is_loaded_again_and_a_damaged_file_is_kept() {
    let folder = std::env::temp_dir().join(format!("nivora-test-{}", std::process::id()));
    let file = folder.join("deep/state.tsv");
    let store = Store::open(Some(file.clone()));
    assert_eq!(store.snapshot(), Snapshot::sample(), "first run");
    let id = store.plan_mission("Night Watch", 4, 9, 2);
    store.order(id, Order::Launch);
    store.write_entry(4, "Vents", "Two\nlines");
    let again = Store::open(Some(file.clone()));
    assert_eq!(again.snapshot(), store.snapshot());
    assert_eq!(again.mission(id).unwrap().status, MissionStatus::EnRoute);

    std::fs::write(&file, "something else").unwrap();
    let fallback = Store::open(Some(file.clone()));
    fallback.write_entry(0, "Not saved", "");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "something else");
    assert!(storage::load(&file).is_err());
    std::fs::remove_dir_all(folder).unwrap();
}

// ---------- pages ----------

#[test]
fn a_mission_is_planned_launched_and_arrives() {
    let mut screen = open();
    screen.tap("Plan a mission");
    screen.tap("Approve and launch");
    assert!(screen.shows("Use at least three letters"));
    screen.write("Mission name", "deep current");
    assert!(screen.shows("Another mission has this name"));
    screen.write("Mission name", "Night Watch");
    screen.tap("Ember");
    screen.enter("Flight time in days", SemanticsValue::Number(4.0));
    screen.enter("Crew", SemanticsValue::Number(6.0));
    screen.tap("Approve and launch");

    let mission = screen.mission("Night Watch");
    assert_eq!((mission.world, mission.days, mission.crew), (4, 4, 6));
    assert_eq!(mission.status, MissionStatus::EnRoute);
    assert!(screen.shows("Launched from base"), "opens the new mission");

    screen.run(48);
    assert!(screen.shows("50%"));
    assert!(screen.shows("Halfway"));
    screen.run(48);
    assert_eq!(screen.mission("Night Watch").status, MissionStatus::Arrived);
    assert!(screen.shows("Orbit reached at Ember"));
    screen.tap("Journal");
    assert!(screen.shows("Night Watch arrived"));

    // The form starts empty the next time.
    screen.tap("Missions");
    screen.tap("Plan a mission");
    screen.tap("Approve plan");
    assert!(screen.shows("Use at least three letters"));
}

#[test]
fn aborting_asks_first() {
    let mut screen = open();
    screen.tap("Open Amber Survey");
    screen.tap("Hold");
    let flown = screen.mission("Amber Survey").flown;
    screen.run(5);
    assert_eq!(screen.mission("Amber Survey").flown, flown);
    screen.tap("Resume");
    screen.run(5);
    assert_eq!(screen.mission("Amber Survey").flown, flown + 5);

    screen.tap("Abort");
    assert!(screen.shows("Abort Amber Survey?"));
    screen.tap("Keep flying");
    assert!(!screen.shows("Abort Amber Survey?"));
    screen.tap("Abort");
    screen.rt.dispatch(Event::BackRequested).unwrap();
    screen.refresh();
    assert!(!screen.shows("Abort Amber Survey?"), "Back closes it");
    assert!(screen.shows("Amber Survey"), "and stays on the page");
    screen.tap("Abort");
    screen.tap("Abort mission");
    assert_eq!(
        screen.mission("Amber Survey").status,
        MissionStatus::Aborted
    );

    screen.tap("Remove from file");
    assert!(screen.shows("Mission control"));
    assert!(!screen.shows("Amber Survey"));
}

#[test]
fn filters_show_the_missions_they_count() {
    let mut screen = open();
    for (filter, shown, hidden) in [
        ("Planned (1)", "Open Quiet Plateau", "Open Deep Current"),
        ("Finished (1)", "Open First Light", "Open Quiet Plateau"),
        ("Active (2)", "Open Deep Current", "Open First Light"),
    ] {
        screen.tap(filter);
        assert!(screen.shows(shown), "{filter}");
        assert!(!screen.shows(hidden), "{filter}");
    }
    screen.tap("All (4)");
    screen.tap("Launch");
    assert!(screen.shows("Active (3)"));
}

#[test]
fn the_catalog_searches_selects_and_monitors() {
    let mut screen = open();
    screen.tap("Worlds");
    assert!(screen.shows("Kepler surface"));
    screen.write("Search worlds", "desert");
    assert!(screen.shows("Select Helios"));
    assert!(!screen.shows("Select Lyra"));
    screen.write("Search worlds", "nothing like this");
    assert!(screen.shows("No world matches"));
    screen.write("Search worlds", "");
    screen.tap("Select Boreas");
    assert_eq!(screen.store.world.get(), 5);
    assert!(screen.shows("Boreas surface"));
    screen.tap("Monitor");
    assert_eq!(screen.store.monitored.get(), [0, 1, 2, 5]);
    screen.tap("Missions");
    assert!(screen.shows("131.4 LY"), "farthest monitored world");
}

#[test]
fn a_tap_on_the_map_selects_the_world_under_it() {
    let mut screen = open();
    screen.tap("Worlds");
    screen.tap("System map");
    let map = screen
        .rt
        .semantics_tree()
        .iter()
        .find(|node| node.label.as_deref() == Some("Map of the system"))
        .unwrap()
        .bounds;
    let time = screen.store.time.get();
    for world in [3, 5] {
        let at = system_map::seen_at((map.2, map.3), world, time).unwrap();
        screen.press((map.0 + at.x, map.1 + at.y));
        assert_eq!(screen.store.world.get(), world);
    }
    // An empty corner keeps the selection.
    screen.press((map.0 + 6.0, map.1 + 6.0));
    assert_eq!(screen.store.world.get(), 5);
}

#[test]
fn a_signal_is_decoded_only_when_tuned() {
    let mut screen = open();
    screen.tap("Research");
    screen.tap("Lyra");
    assert!(!screen.button("Decode signal").enabled);
    screen.enter("Frequency", SemanticsValue::Number(7.3));
    assert!(screen.shows("Clear signal"));
    screen.tap("Decode signal");
    assert_eq!(screen.store.decoded.get(), [2]);
    assert!(!screen.button("Already decoded").enabled);
    screen.tap("Journal");
    assert!(screen.shows("Signal from Lyra decoded"));
}

#[test]
fn the_journal_writes_filters_and_deletes() {
    let mut screen = open();
    screen.tap("Journal");
    screen.tap("Write an entry");
    screen.tap("Save entry");
    assert!(screen.shows("Give the entry a title"));
    screen.write("Title", "Storm front");
    screen.write("Note", "Moving east.\nSlowly.");
    screen.tap("Save entry");
    assert_eq!(screen.store.journal.get()[0].body, "Moving east.\nSlowly.");
    assert!(screen.shows("Storm front"));
    screen.write("Search the log", "first light");
    assert!(!screen.shows("Storm front"));
    screen.write("Search the log", "");
    screen.tap("Lyra");
    assert!(!screen.shows("Storm front"));
    screen.tap("All worlds");
    // The newest entry comes first.
    screen.tap("Delete");
    assert!(!screen.shows("Storm front"));
    assert_eq!(screen.store.journal.get().len(), 2);
}

// ---------- frame ----------

#[test]
fn back_returns_to_the_page_below_and_sections_reset_the_stack() {
    let mut screen = open();
    screen.tap("Open Deep Current");
    screen.rt.dispatch(Event::BackRequested).unwrap();
    screen.refresh();
    assert!(screen.shows("Mission control"));
    screen.tap("Open Deep Current");
    screen.tap("Worlds");
    assert!(screen.shows("Catalog"));
    screen.rt.dispatch(Event::BackRequested).unwrap();
    screen.refresh();
    assert!(screen.shows("Catalog"), "a section has nothing below");
    screen.tap("Missions");
    assert!(screen.shows("Mission control"));
}

#[test]
fn playback_controls_the_clock() {
    let mut screen = open();
    let pause = screen.button("Pause").bounds;
    screen
        .rt
        .dispatch(Event::Hover {
            x: (pause.0 + pause.2 / 2.0) as usize,
            y: (pause.1 + pause.3 / 2.0) as usize,
            device: PointerDevice::Mouse,
            pointer: PointerId::PRIMARY,
            time_us: 0,
        })
        .unwrap();
    assert_eq!(screen.rt.current_cursor(), CursorKind::Pointer);
    let start = screen.store.hour.get();
    screen.tap("Pause");
    assert!(!screen.rt.application().wants_periodic_ticks());
    screen.run(3);
    assert_eq!(screen.store.hour.get(), start);
    screen.tap("Play");
    screen.tap("1x");
    screen.tap("2x");
    screen.store.advance(Duration::from_secs(1));
    assert_eq!(screen.store.hour.get(), start + 4);
    screen.refresh();
    screen.tap("4x");
    assert_eq!(screen.store.speed.get(), 1);
}

#[test]
fn animation_runs_at_thirty_frames_without_bursts() {
    let store = Store::in_memory();
    let phase_after = |milliseconds| {
        store.advance(Duration::from_millis(milliseconds));
        store.phase.get()
    };
    assert_eq!(phase_after(18), 0.0);
    let first = phase_after(17);
    assert!(first > 0.0);
    assert_eq!(phase_after(16), first);
    let late = phase_after(500);
    assert!((late - first * 2.0).abs() < 1e-6, "one step, not fifteen");
    assert_eq!(phase_after(16), late);
}

#[test]
fn reduced_motion_stops_the_drawings_but_not_the_missions() {
    let mut screen = open();
    screen.rt.set_reduced_motion(true);
    screen.refresh();
    let flown = screen.mission("Deep Current").flown;
    screen.run(3);
    assert_eq!(screen.store.phase.get(), 0.0);
    assert_eq!(screen.mission("Deep Current").flown, flown + 3);
}

#[test]
fn a_frame_rebuilds_regions_and_not_the_page() {
    let mut screen = open();
    for _ in 0..60 {
        screen.now += Duration::from_millis(17);
        screen.rt.tick(screen.now).unwrap();
    }
    assert_eq!(screen.rt.last_root_fallback_reason(), None);
    assert!(screen.store.phase.get() > 0.0);
}

#[test]
fn every_page_fits_every_width() {
    let pages = ["Missions", "Worlds", "Research", "Journal"];
    // Tall surfaces, to see the pages down to their end.
    let mut screen = open();
    for (width, height, density) in [
        (320, 2600, 1.0),
        (780, 5200, 2.0),
        (640, 2600, 1.0),
        (954, 2600, 1.0),
        (1431, 3900, 1.5),
        (1920, 2600, 1.0),
    ] {
        let surface = SurfaceMetrics::new(width, height, density).unwrap();
        screen.rt.resize_surface(surface).unwrap();
        screen.refresh();
        let logical = surface.logical_dimensions().0 as f32;
        for page in pages {
            screen.tap(page);
            assert!(screen.rt.semantics_tree().len() > 40, "{page} is empty");
            for node in screen.rt.semantics_tree() {
                let (x, _, node_width, _) = node.bounds;
                assert!(
                    x >= 0.0 && x + node_width <= logical + 1.0,
                    "{page} at {width}x{height}: {:?} spans {x}..{}",
                    node.label,
                    x + node_width
                );
            }
        }
    }
    assert_eq!(screen.rt.intrinsic_size().unwrap().0, 320);
}

#[test]
fn sections_open_at_the_top() {
    let mut screen = open_at(390, 480, Store::in_memory());
    for section in ["Journal", "Journal", "Worlds", "Research", "Missions"] {
        assert!(screen.rt.scroll_vertical(150, 350, 200));
        screen.refresh();
        screen.tap(section);
        screen.now += Duration::from_millis(16);
        screen.rt.tick(screen.now).unwrap();
        assert!(!screen.rt.scroll_vertical(150, 350, -30), "{section}");
    }
}

#[test]
#[ignore = "run in release mode with --ignored --nocapture"]
fn animation_cost() {
    let mut screen = open_at(1360, 840, Store::in_memory());
    for page in ["Missions", "Worlds", "Research", "Journal"] {
        screen.tap(page);
        let mut times = Vec::new();
        for step in 0..330 {
            screen.now += Duration::from_nanos(16_666_667);
            let started = Instant::now();
            let outcome = screen.rt.tick(screen.now).unwrap();
            // The first frames fill the caches.
            if step >= 30 && outcome.rendered {
                times.push(started.elapsed().as_micros());
            }
        }
        times.sort_unstable();
        let Some(last) = times.len().checked_sub(1) else {
            println!("{page}: nothing drawn");
            continue;
        };
        println!(
            "{page}: {} frames in 5 s, median {} us, p95 {} us",
            times.len(),
            times[last / 2],
            times[last * 95 / 100]
        );
    }
}

/// Writes one image per page to `NIVORA_SHOTS`.
#[test]
#[ignore = "exports the pages; set NIVORA_SHOTS to a folder"]
fn export_pages() {
    let folder = std::path::PathBuf::from(std::env::var("NIVORA_SHOTS").unwrap());
    let shot = |screen: &Screen<_>, name: &str| {
        let file = std::fs::File::create(folder.join(format!("{name}.ppm"))).unwrap();
        screen.rt.frame().write_ppm(file).unwrap();
    };
    for (size, width, height) in [
        ("wide", 1360, 840),
        ("full", 1360, 1900),
        ("phone", 390, 1900),
    ] {
        let mut screen = open_at(width, height, Store::in_memory());
        let _ = screen
            .rt
            .frame_mut()
            .typography_mut()
            .discover_system_fonts();
        shot(&screen, &format!("{size}-missions"));
        if size == "wide" {
            continue;
        }
        screen.tap("Open Deep Current");
        shot(&screen, &format!("{size}-mission"));
        screen.tap("Abort");
        shot(&screen, &format!("{size}-abort"));
        screen.tap("Keep flying");
        screen.tap("Missions");
        screen.tap("Plan a mission");
        screen.tap("Approve plan");
        shot(&screen, &format!("{size}-plan"));
        screen.tap("Worlds");
        screen.tap("Select Helios");
        shot(&screen, &format!("{size}-worlds"));
        screen.tap("System map");
        shot(&screen, &format!("{size}-map"));
        screen.tap("Research");
        screen.enter("Frequency", SemanticsValue::Number(5.3));
        shot(&screen, &format!("{size}-research"));
        screen.tap("Journal");
        screen.tap("Write an entry");
        shot(&screen, &format!("{size}-journal"));
    }
}
