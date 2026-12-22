use super::*;
use kairux::runtime::{CursorKind, Event, PointerButton, PointerDevice, Runtime, SurfaceMetrics};
use std::time::Instant;

fn tap(rt: &mut Runtime<App>, x: usize, y: usize) {
    rt.dispatch(Event::pointer_down(PointerButton::Primary, x, y))
        .unwrap();
    rt.dispatch(Event::pointer_up(PointerButton::Primary, x, y))
        .unwrap();
    rt.flush().unwrap();
}

/// Taps the topmost button carrying `label` (header nav
/// wins over hero pills with the same text).
fn tap_label(rt: &mut Runtime<App>, label: &str) {
    tap_at(rt, label, false);
}

/// Taps the lowest button carrying `label` (hero pills sit
/// below the header nav with identical labels).
fn tap_label_lowest(rt: &mut Runtime<App>, label: &str) {
    tap_at(rt, label, true);
}

fn planet_signature(rt: &Runtime<App>, label: &str) -> u64 {
    let node = rt
        .semantics_tree()
        .iter()
        .find(|node| node.label.as_deref() == Some(label))
        .expect("planet image semantics");
    let (x, y, width, height) = node.bounds;
    let (surface_width, _) = rt.frame().pixel_dimensions();
    let center_x = (x + width * 0.5) as usize;
    let center_y = (y + height * 0.5) as usize;
    let mut signature = 0xcbf2_9ce4_8422_2325u64;
    for py in center_y.saturating_sub(8)..center_y + 8 {
        for px in center_x.saturating_sub(8)..center_x + 8 {
            let color = rt.frame().pixels()[py * surface_width + px];
            for byte in [color.0, color.1, color.2] {
                signature ^= u64::from(byte);
                signature = signature.wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    signature
}

fn tap_at(rt: &mut Runtime<App>, label: &str, lowest: bool) {
    rt.render().unwrap();
    let mut nodes: Vec<_> = rt
        .semantics_tree()
        .iter()
        .filter(|node| node.button_id.is_some() && node.label.as_deref() == Some(label))
        .collect();
    assert!(!nodes.is_empty(), "button {label} missing from semantics");
    nodes.sort_by(|a, b| a.bounds.1.partial_cmp(&b.bounds.1).unwrap());
    let node = if lowest {
        nodes.last().unwrap()
    } else {
        nodes.first().unwrap()
    };
    let (x, y) = (
        (node.bounds.0 + node.bounds.2 / 2.0) as usize,
        (node.bounds.1 + node.bounds.3 / 2.0) as usize,
    );
    tap(rt, x, y);
}

#[test]
fn every_button_responds_and_cursor_is_pointer_over_buttons() {
    let mut rt = fixture();
    rt.render().unwrap();
    let live = rt.application().live.lock().unwrap().clone().unwrap();

    // Hover over Pause: pointer cursor (hand), never a cross.
    let pause = rt
        .semantics_tree()
        .iter()
        .find(|node| node.button_id.is_some() && node.label.as_deref() == Some("Pause"))
        .map(|node| node.bounds)
        .expect("pause button");
    rt.dispatch(Event::Hover {
        x: (pause.0 + pause.2 / 2.0) as usize,
        y: (pause.1 + pause.3 / 2.0) as usize,
        device: PointerDevice::Mouse,
        pointer: kairux::runtime::PointerId::PRIMARY,
        time_us: 0,
    })
    .unwrap();
    assert_eq!(rt.current_cursor(), CursorKind::Pointer);

    tap_label(&mut rt, "Pause");
    assert!(live.paused.get(), "pause did not toggle");
    tap_label(&mut rt, "Play");
    assert!(!live.paused.get(), "play did not resume");

    tap_label(&mut rt, "1x");
    assert_eq!(live.speed.get(), 2, "speed did not cycle");

    for tab in [Tab::Worlds, Tab::Research, Tab::Journal, Tab::Missions] {
        tap_label(&mut rt, tab.label());
        assert_eq!(live.navigation.active.get(), tab, "nav {tab:?}");
    }

    // Hero pill (lowest "Research" match is below the header).
    tap_label_lowest(&mut rt, "Research");
    assert_eq!(live.navigation.active.get(), Tab::Research, "hero pill");

    // Worlds tab: NEXT WORLD cycles, select chips jump.
    tap_label(&mut rt, "Worlds");
    assert_eq!(live.navigation.active.get(), Tab::Worlds);
    tap_label(&mut rt, "NEXT WORLD");
    assert_eq!(live.world.get(), 1, "next world did not cycle");
    tap_label(&mut rt, "Kepler");
    assert_eq!(live.world.get(), 0, "world chip did not select");
}

#[test]
fn playback_and_planets() {
    let mut rt = fixture();
    rt.render().unwrap();
    let live = rt.application().live.lock().unwrap().clone().unwrap();
    tap(&mut rt, 1274, 41);
    assert!(live.paused.get());
    rt.application_mut().tick(Duration::from_secs(1));
    assert_eq!(live.phase.get(), 0.0);
    tap(&mut rt, 1274, 41);
    tap(&mut rt, 1320, 41);
    assert_eq!(live.speed.get(), 2);
    rt.application_mut().tick(Duration::from_millis(50));
    assert!((live.phase.get() - 2.0 / 300.0).abs() < 0.00001);
    rt.flush().unwrap();
    tap(&mut rt, 652, 41);
    tap(&mut rt, 70, 443);
    assert_eq!(live.world.get(), 1);
}

#[test]
fn phase_updates_at_most_thirty_times_per_second() {
    let mut rt = fixture();
    rt.render().unwrap();
    let live = rt.application().live.lock().unwrap().clone().unwrap();
    rt.application_mut().tick(Duration::from_millis(18));
    assert_eq!(live.phase.get(), 0.0);
    rt.application_mut().tick(Duration::from_millis(17));
    assert!(live.phase.get() > 0.0);
    let first = live.phase.get();
    rt.application_mut().tick(Duration::from_millis(16));
    assert_eq!(live.phase.get(), first);
    rt.application_mut().tick(Duration::from_millis(18));
    assert!(live.phase.get() > first);
}

#[test]
fn delayed_animation_tick_does_not_accumulate_a_burst() {
    let mut rt = fixture();
    rt.render().unwrap();
    let live = rt.application().live.lock().unwrap().clone().unwrap();
    rt.application_mut().tick(Duration::from_millis(500));
    let first = live.phase.get();
    rt.application_mut().tick(Duration::from_millis(16));
    assert_eq!(live.phase.get(), first);
    rt.application_mut().tick(Duration::from_millis(18));
    assert!(live.phase.get() > first);
}

#[test]
fn changing_world_updates_the_textured_planet_without_resizing() {
    let mut rt = fixture();
    rt.render().unwrap();
    let kepler = planet_signature(&rt, "Kepler surface");
    tap_label(&mut rt, "Worlds");
    tap_label(&mut rt, "NEXT WORLD");
    rt.render().unwrap();
    let helios = planet_signature(&rt, "Helios surface");
    assert_ne!(kepler, helios, "the rendered surface kept the old texture");
    assert!(
        rt.semantics_tree()
            .iter()
            .all(|node| node.label.as_deref() != Some("Kepler surface"))
    );
}

#[test]
fn motion_preference_and_resize() {
    let mut rt = fixture();
    rt.set_reduced_motion(true);
    rt.flush().unwrap();
    rt.render().unwrap();
    let live = rt.application().live.lock().unwrap().clone().unwrap();
    rt.application_mut().tick(Duration::from_secs(1));
    assert_eq!(live.phase.get(), 0.0);
    assert_eq!(live.seconds_left.get(), 26759);
    for width in [320, 390, 640, 810, 1024, 1280, 1360] {
        rt.resize(width, 480).unwrap();
        rt.flush().unwrap();
        rt.render().unwrap();
        assert!(rt.scroll_vertical(100, 300, 80), "width {width}");
        rt.scroll_vertical(100, 300, -80);
    }
}

#[test]
#[ignore = "run in release mode with --ignored --nocapture"]
fn animation_cost() {
    let mut runtime = fixture();
    runtime.render().unwrap();
    let start = Instant::now();
    let mut times = Vec::new();
    let (mut layouts, mut composes, mut rasters) = (Vec::new(), Vec::new(), Vec::new());
    let mut rebuilt = 0;
    for i in 1..=330 {
        let stamp = Instant::now();
        let out = runtime
            .tick(start + Duration::from_nanos(i * 16_666_667))
            .unwrap();
        if i > 30 && out.rendered {
            times.push(stamp.elapsed().as_micros());
            let stats = runtime.frame().frame_stats();
            layouts.push(stats.layout_duration.as_micros());
            composes.push(stats.composition_duration.as_micros());
            rasters.push(stats.raster_duration.as_micros());
            rebuilt += out.rebuilt as usize;
        }
    }
    assert!(
        times.len() >= 145,
        "expected at least 30 Hz across 300 simulated 60 Hz ticks, got {} frames",
        times.len()
    );
    times.sort();
    layouts.sort();
    composes.sort();
    rasters.sort();
    let n = times.len();
    println!(
        "300 steps | drawn {n} rebuilt {rebuilt} median {} us p95 {} us total {} us | layout {} us compose {} us raster {} us",
        times[n / 2],
        times[n * 95 / 100],
        times.iter().sum::<u128>(),
        layouts[layouts.len() / 2],
        composes[composes.len() / 2],
        rasters[rasters.len() / 2],
    );
}

fn fixture() -> Runtime<App> {
    let app = App::new();
    let config = app.config().unwrap();
    assert!(!config.scale_explicit());
    Runtime::new_with_surface_metrics(config, app, SurfaceMetrics::new(1360, 840, 1.0).unwrap())
        .unwrap()
}

#[test]
fn density_changes_reflow_without_resetting_playback() {
    let mut rt = fixture();
    rt.render().unwrap();
    assert_eq!(rt.intrinsic_size().unwrap(), (320, 180));
    tap(&mut rt, 1274, 41);
    for (w, h, density) in [
        (1431, 1608, 1.5),
        (954, 1072, 1.0),
        (780, 1688, 2.0),
        (1101, 741, 1.25),
        (1360, 840, 1.0),
    ] {
        let surface = SurfaceMetrics::new(w, h, density).unwrap();
        rt.resize_surface(surface).unwrap();
        rt.render().unwrap();
        assert_eq!(rt.pixel_dimensions(), (w, h));
        // The theme must not bleed through the compact minimum after a resize.
        let pixels = rt.frame().pixels();
        for index in [0, w - 1, w * (h - 1), w * h - 1, w * (h / 2) + 2] {
            assert_eq!(
                pixels[index], BG,
                "unexpected background at {index} in {w}x{h}"
            );
        }
        assert_eq!(rt.dimensions(), surface.logical_dimensions());
        let expected = Metrics::new(rt.dimensions().0, rt.dimensions().1);
        let actual = Metrics::from_viewport(rt.viewport());
        assert_eq!(
            (actual.columns, actual.compact),
            (expected.columns, expected.compact)
        );
        assert!(!rt.application().wants_periodic_ticks());
    }
}

#[test]
#[ignore = "export the web preview with a deterministic offscreen surface"]
fn export_preview() {
    let mut runtime = fixture();
    runtime.render().unwrap();
    runtime
        .frame()
        .write_ppm(std::fs::File::create("nivora.ppm").unwrap())
        .unwrap();
}

#[test]
fn navigation_after_scrolling_and_during_animation() {
    let mut rt = fixture();
    rt.render().unwrap();
    rt.resize_surface(SurfaceMetrics::new(390, 480, 1.0).unwrap())
        .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    let mut now = Instant::now();
    for (x, expected) in [
        (230, Tab::Journal),
        (230, Tab::Journal),
        (105, Tab::Worlds),
        (165, Tab::Research),
        (40, Tab::Missions),
    ] {
        assert!(rt.scroll_vertical(150, 350, 360));
        rt.render().unwrap();
        rt.flush().unwrap();
        rt.dispatch(Event::pointer_down(PointerButton::Primary, x, 71))
            .unwrap();
        rt.flush().unwrap();
        now += Duration::from_millis(100);
        rt.tick(now).unwrap();
        rt.dispatch(Event::pointer_up(PointerButton::Primary, x, 71))
            .unwrap();
        now += Duration::from_millis(16);
        rt.tick(now).unwrap();
        rt.flush().unwrap();
        assert_eq!(
            rt.application()
                .live
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .navigation
                .active
                .get(),
            expected
        );
        assert!(
            !rt.scroll_vertical(150, 350, -30),
            "still scrolled after tapping {x}"
        );
    }
}

#[test]
fn sections_preserve_shared_state_across_repeated_navigation() {
    let mut rt = fixture();
    rt.render().unwrap();
    let live = rt.application().live.lock().unwrap().clone().unwrap();
    live.world.set(2);
    live.paused.set(true);
    live.speed.set(4);
    rt.flush().unwrap();
    for tab in Tab::ALL.into_iter().cycle().take(12) {
        live.navigation.open(tab);
        rt.flush().unwrap();
        rt.render().unwrap();
        assert_eq!(live.navigation.active.get(), tab);
        assert_eq!(live.world.get(), 2);
        assert!(live.paused.get());
        assert_eq!(live.speed.get(), 4);
    }
    rt.resize(390, 480).unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    for tab in Tab::ALL.into_iter().rev() {
        live.navigation.open(tab);
        rt.flush().unwrap();
        rt.render().unwrap();
        assert_eq!(live.navigation.active.get(), tab);
    }
}
