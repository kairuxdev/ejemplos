use std::time::Instant;

use super::*;
use kairux::runtime::{Event, PointerButton};

fn open() -> Option<Runtime<App>> {
    open_at(1100, 760)
}

fn open_at(width: usize, height: usize) -> Option<Runtime<App>> {
    let app = App::new();
    let config = app.config().unwrap();
    // Strict, so that an error of the scene does not pass as a
    // computer without Vulkan.
    let config = config.with_backend_preference(BackendPreference::Gpu);
    let metrics = SurfaceMetrics::new(width, height, 1.0).unwrap();
    let mut runtime = match Runtime::new_with_surface_metrics(config, app, metrics) {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("SKIP: {error}");
            return None;
        }
    };
    runtime.render().unwrap();
    Some(runtime)
}

fn press(runtime: &mut Runtime<App>, (x, y): (f32, f32)) {
    let (x, y) = (x as usize, y as usize);
    for event in [
        Event::pointer_down(PointerButton::Primary, x, y),
        Event::pointer_up(PointerButton::Primary, x, y),
    ] {
        runtime.dispatch(event).unwrap();
    }
    runtime.flush().unwrap();
    runtime.render().unwrap();
}

fn find(runtime: &Runtime<App>, label: &str) -> (f32, f32, f32, f32) {
    let nodes = runtime.semantics_tree();
    let node = nodes
        .iter()
        .find(|node| node.label.as_deref() == Some(label));
    node.unwrap_or_else(|| panic!("no {label}")).bounds
}

fn button(runtime: &mut Runtime<App>, label: &str) {
    let (x, y, width, height) = find(runtime, label);
    press(runtime, (x + width / 2.0, y + height / 2.0));
}

#[test]
fn it_moves_jumps_and_changes_its_skin() {
    let Some(mut runtime) = open() else { return };
    let mut now = Instant::now();
    let mut wait = |runtime: &mut Runtime<App>| {
        runtime.tick(now).unwrap();
        now += Duration::from_millis(90);
        runtime.tick(now).unwrap();
        runtime.render().unwrap();
        runtime.pixels().to_vec()
    };
    let first = wait(&mut runtime);
    assert!(first != wait(&mut runtime), "it breathes");

    // A tap on it, not on the sky.
    press(&mut runtime, (1050.0, 60.0));
    assert!(runtime.application().moment.get().jump.is_none());
    press(&mut runtime, (560.0, 330.0));
    assert!(runtime.application().moment.get().jump.is_some());

    button(&mut runtime, "Pausa");
    while runtime.application().moment.get().jump.is_some() {
        wait(&mut runtime);
    }
    let still = wait(&mut runtime);
    assert!(still == wait(&mut runtime));
    for skin in &SKINS[1..] {
        button(&mut runtime, skin.name);
        assert!(still != runtime.pixels());
    }
}

fn save(runtime: &Runtime<App>, name: &str) {
    let file = std::fs::File::create(format!("target/{name}.ppm")).unwrap();
    let output = std::io::BufWriter::new(file);
    runtime.frame().write_ppm(output).unwrap();
}

/// Pictures to look at: `cargo test -- --ignored`, in `target/`.
#[test]
#[ignore = "writes files"]
fn pictures() {
    let Some(mut runtime) = open() else { return };
    let app = runtime.application().clone();
    app.paused.set(true);
    let poses = [
        ("front", 0, YAW, PITCH, 0.9, None, None),
        ("close", 0, -0.2, 0.0, 0.4, None, None),
        ("face", 0, 0.0, 0.1, 1.9, None, None),
        ("side", 0, 1.5, 0.15, 2.9, None, None),
        ("rear", 0, 2.6, 0.5, 1.2, None, None),
        ("back", 2, std::f32::consts::PI, 0.6, 0.2, None, None),
        ("jump", 3, -0.7, 0.1, 1.2, Some(0.6), None),
        ("wave", 1, -0.4, 0.1, 1.2, None, Some(1.2)),
    ];
    if let Some(narrow) = open_at(400, 800) {
        save(&narrow, "narrow");
    }
    for (name, skin, yaw, pitch, time, jump, wave) in poses {
        app.skin.set(skin);
        app.distance
            .set(if name == "close" { 4.6 } else { DISTANCE });
        app.yaw.set(yaw);
        app.pitch.set(pitch);
        app.moment.set(Moment { time, jump, wave });
        runtime.flush().unwrap();
        runtime.render().unwrap();
        save(&runtime, name);
    }
}

/// Time of each part: `cargo test --release -- --ignored times`.
#[test]
#[ignore = "only measures"]
fn times() {
    let start = Instant::now();
    let model = Model::new().unwrap();
    println!("model: {:?}", start.elapsed());
    let scene = model.scene(0, Moment::default()).unwrap();
    println!("instances: {}", scene.instance_count());
    let Some(mut runtime) = open() else { return };
    let mut now = Instant::now();
    let mut frames: Vec<Duration> = (0..240)
        .map(|_| {
            now += Duration::from_millis(16);
            let start = Instant::now();
            runtime.tick(now).unwrap();
            runtime.render().unwrap();
            start.elapsed()
        })
        .collect();
    frames.sort();
    let stats = runtime.frame().frame_stats();
    println!("frame: median {:?}, p95 {:?}", frames[120], frames[228]);
    println!("gpu: {:?}", stats.gpu_execution_duration);
}

/// A phone held upright: all the controls and the axolotl fit.
#[test]
fn it_fits_a_narrow_window() {
    let Some(runtime) = open_at(400, 800) else {
        return;
    };
    for label in ["Kairux", "Dorado", "Centrar"] {
        let (x, y, width, height) = find(&runtime, label);
        assert!(x >= 0.0 && x + width <= 400.0, "{label}");
        assert!(y >= 0.0 && y + height <= 800.0, "{label} {y} {height}");
    }
}

#[test]
fn a_jump_and_a_wave_end_during_a_pause() {
    let mut app = App::new();
    app.paused.set(true);
    assert!(!app.wants_periodic_ticks());
    app.jump();
    app.wave();
    let mut ticks = 0;
    while app.tick(Duration::from_millis(50)).needs_next_frame {
        ticks += 1;
        assert!(ticks < 100);
    }
    assert!(ticks > 20);
    assert_eq!(app.moment.get(), Moment::default());
}

#[test]
fn without_a_gpu_it_says_so() {
    let app = App::new();
    let config = app.config().unwrap();
    let config = config.with_backend_preference(BackendPreference::Cpu);
    let metrics = SurfaceMetrics::new(1100, 760, 1.0).unwrap();
    let mut runtime = Runtime::new_with_surface_metrics(config, app, metrics).unwrap();
    runtime.render().unwrap();
    find(&runtime, NO_GPU);
}
