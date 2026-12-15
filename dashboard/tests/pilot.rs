//! M07.5 pilot acceptance (Linux, Runtime-level): real
//! project-management workflows over the public API —
//! creation through the validated dialog form (nested
//! Select included), search, selection, localized progress
//! updates, deletion with confirmation, persistence
//! round-trip through the on-disk format, adaptive
//! layouts, and a 10,000-row workload over DataTable /
//! VirtualList with materialization metrics.

use std::time::Instant;

use dashboard::App;
use kairux::app::{AppConfig, Application};
use kairux::runtime::{Event, Runtime};
use kairux::widgets::WidgetKey;
use kairux::SemanticsAction;

fn config(width: usize, height: usize) -> AppConfig {
    format!("width = {width}\nheight = {height}\ntheme = light\nfont = roboto\nbackend = cpu")
        .parse()
        .unwrap()
}

fn activate<A: Application>(rt: &mut Runtime<A>, label: &str) -> bool {
    // Several nodes can share a label (toolbar button and
    // dialog action, duplicated button surfaces). Try
    // activatable candidates in order until one consumes
    // the action (a modal-blocked underlying button
    // returns false without side effects).
    let mut candidates: Vec<_> = rt
        .semantics_tree()
        .iter()
        .filter(|node| node.label.as_deref() == Some(label) && node.button_id.is_some())
        .map(|node| node.id)
        .collect();
    if candidates.is_empty() {
        candidates = rt
            .semantics_tree()
            .iter()
            .filter(|node| node.label.as_deref() == Some(label))
            .map(|node| node.id)
            .collect();
    }
    assert!(!candidates.is_empty(), "missing node {label}");
    for id in candidates {
        let result = rt.perform_semantics_action(id, SemanticsAction::Activate);
        rt.flush().unwrap();
        rt.render().unwrap();
        if result {
            return true;
        }
    }
    false
}

fn has_label<A: Application>(rt: &Runtime<A>, label: &str) -> bool {
    rt.semantics_tree()
        .iter()
        .any(|node| node.label.as_deref() == Some(label))
}

fn tap_label<A: Application>(rt: &mut Runtime<A>, label: &str) {
    let node = rt
        .semantics_tree()
        .iter()
        .find(|node| node.label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing node {label}"))
        .clone();
    let (x, y, w, h) = node.bounds;
    let (cx, cy) = ((x + w / 2.0) as usize, (y + h / 2.0) as usize);
    assert!(rt.pointer_down(cx, cy), "press hits {label}");
    rt.pointer_up(cx, cy);
    rt.flush().unwrap();
    rt.render().unwrap();
}

fn runtime(app: App, width: usize, height: usize) -> Runtime<App> {
    Runtime::new(config(width, height), app).unwrap()
}

fn goto_projects<A: Application>(rt: &mut Runtime<A>) {
    assert!(activate(rt, "Projects"));
}

/// Isolated in-memory-seeded app persisted to a unique
/// temp file (no environment mutation, parallel-safe).
fn test_app(tag: &str) -> (App, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("kairux-pilot-test-{tag}.txt"));
    let _ = std::fs::remove_file(&path);
    (App::with_data_path(path.clone()), path)
}

#[test]
fn create_project_through_validated_dialog() {
    let (app, path) = test_app("create");
    let mut rt = runtime(app, 480, 800);
    goto_projects(&mut rt);

    // The seed project is listed; create a new one.
    assert!(has_label(&rt, "Apollo migration"));
    assert!(activate(&mut rt, "New project"));
    assert!(
        rt.semantics_tree()
            .iter()
            .any(|node| node.role == kairux::widgets::AccessibilityRole::Dialog),
        "project form dialog open"
    );

    // Save with empty name + no client: both errors show
    // and the dialog stays open.
    assert!(activate(&mut rt, "Save project"));
    assert!(
        rt.semantics_tree()
            .iter()
            .any(|node| node.description.as_deref() == Some("Name is required")),
        "required-name error description present"
    );

    // Fill the name.
    rt.request_focus(&WidgetKey::new("dashboard", "form-name"))
        .unwrap();
    rt.flush().unwrap();
    rt.dispatch(Event::TextInput("Zeta rollout".to_string()))
        .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();

    // Pick the client through the nested Select.
    assert!(activate(&mut rt, "Client"));
    assert!(activate(&mut rt, "Globex"));

    // Save for real: dialog closes, toast confirms, and
    // the row is searchable in the table.
    assert!(activate(&mut rt, "Save project"));
    assert!(
        !rt.semantics_tree()
            .iter()
            .any(|node| node.role == kairux::widgets::AccessibilityRole::Dialog),
        "dialog closed after save"
    );
    // The new row is below the virtual window fold;
    // find it through search (the real user flow).
    rt.request_focus(&WidgetKey::new("dashboard", "search"))
        .unwrap();
    rt.flush().unwrap();
    rt.dispatch(Event::TextInput("Zeta".to_string())).unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    assert!(has_label(&rt, "Zeta rollout"), "new project listed");
    assert!(!has_label(&rt, "Apollo migration"), "search filters");

    // Persistence: the on-disk format gained the record.
    let saved = std::fs::read_to_string(&path).expect("data file written");
    assert!(saved.contains("Zeta rollout"), "saved file: {saved}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn delete_project_with_confirmation() {
    let (app, path) = test_app("delete");
    let mut rt = runtime(app, 480, 800);
    goto_projects(&mut rt);
    tap_label(&mut rt, "Apollo migration");
    assert!(activate(&mut rt, "Delete"));
    assert!(
        rt.semantics_tree()
            .iter()
            .any(|node| node.role == kairux::widgets::AccessibilityRole::Dialog),
        "confirmation dialog open"
    );
    assert!(activate(&mut rt, "Delete"));
    assert!(!has_label(&rt, "Apollo migration"), "project deleted");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn workload_10k_materializes_window_only() {
    let started = Instant::now();
    let mut rt = Runtime::new(config(480, 800), App::with_workload(10_000)).unwrap();
    rt.render().unwrap();
    let elapsed = started.elapsed();
    goto_projects(&mut rt);

    let materialized = rt
        .semantics_tree()
        .iter()
        .filter(|node| {
            node.label
                .as_deref()
                .is_some_and(|label| label.starts_with("Project "))
        })
        .count();
    eprintln!(
        "workload: logical=10000 materialized={materialized} initial_build={elapsed:?}"
    );
    assert!(materialized < 100, "window-only materialization: {materialized}");
    assert!(has_label(&rt, "Project 0001"));

    // Localized update on the narrow card layout: +10%
    // on the first card moves only that record.
    assert!(activate(&mut rt, "+10%"));
    assert!(has_label(&rt, "10%"), "localized progress update applied");
}

#[test]
fn responsive_layouts_keep_state() {
    let (app, path) = test_app("responsive");
    let mut rt = runtime(app, 1280, 800);
    // Wide: expanded sidebar labels are visible.
    assert!(has_label(&rt, "Overview"));
    goto_projects(&mut rt);
    tap_label(&mut rt, "Apollo migration");

    // Narrow to mobile portrait: bottom nav, card list,
    // selection identity preserved (Edit stays enabled
    // through the mirrored selection state).
    rt.dispatch(Event::Resize {
        width: 393,
        height: 792,
        density: 2.75,
    })
    .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    assert!(has_label(&rt, "Apollo migration"), "card list shows the row");
    let edit = rt
        .semantics_tree()
        .iter()
        .find(|node| node.label.as_deref() == Some("Edit"))
        .expect("edit button");
    assert!(edit.enabled, "selection survived the layout switch");

    // Landscape: rail navigation, table layout again.
    rt.dispatch(Event::Resize {
        width: 840,
        height: 360,
        density: 2.75,
    })
    .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    assert!(has_label(&rt, "Apollo migration"), "table shows the row");
    let edit = rt
        .semantics_tree()
        .iter()
        .find(|node| node.label.as_deref() == Some("Edit"))
        .expect("edit button");
    assert!(edit.enabled, "selection survived return to wide layout");
    let _ = std::fs::remove_file(&path);
}




fn tap_key<A: Application>(rt: &mut Runtime<A>, key: &WidgetKey) {
    let node = rt
        .semantics_tree()
        .iter()
        .find(|node| node.widget_key.as_ref() == Some(key))
        .unwrap_or_else(|| panic!("missing node for {key:?}"))
        .clone();
    let (x, y, w, h) = node.bounds;
    let (cx, cy) = ((x + w / 2.0) as usize, (y + h / 2.0) as usize);
    assert!(rt.pointer_down(cx, cy), "press hits {key:?}");
    rt.pointer_up(cx, cy);
    rt.flush().unwrap();
    rt.render().unwrap();
}

#[test]
fn client_delete_blocked_by_references() {
    let (app, path) = test_app("clients");
    let mut rt = runtime(app, 1280, 800);
    assert!(activate(&mut rt, "Clients"));
    // Acme Corp owns seed projects: deletion must be
    // refused with the blocking Alert, not performed.
    tap_label(&mut rt, "Acme Corp");
    assert!(activate(&mut rt, "Delete selected"));
    assert!(has_label(&rt, "Client in use"), "blocking alert shown");
    assert!(has_label(&rt, "Acme Corp"), "client kept");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn tasks_add_and_checkbox_toggle_persists() {
    let (app, path) = test_app("tasks");
    let mut rt = runtime(app, 480, 800);
    goto_projects(&mut rt);
    tap_label(&mut rt, "Apollo migration");
    assert!(activate(&mut rt, "Tasks"));
    assert!(has_label(&rt, "Kickoff: Apollo migration"));

    rt.request_focus(&WidgetKey::new("dashboard", "task-field-0"))
        .unwrap();
    rt.flush().unwrap();
    rt.dispatch(Event::TextInput("Ship it".to_string()))
        .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    assert!(activate(&mut rt, "Add task"));
    assert!(has_label(&rt, "Ship it"), "task listed");

    // Toggles sync back to the model and persist: the
    // on-disk record flips to done=1.
    tap_key(&mut rt, &WidgetKey::new("dashboard", "task-t25"));
    let saved = std::fs::read_to_string(&path).expect("data file written");
    assert!(
        saved.lines().any(|line| line.contains("|1|Ship it")),
        "done task persisted: {saved}"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn settings_controls_switch_state() {
    use kairux::widgets::{SegmentedState, SelectState};
    let (app, path) = test_app("settings");
    let mut rt = runtime(app, 480, 800);
    assert!(activate(&mut rt, "Settings"));

    assert!(activate(&mut rt, "Dark"));
    assert!(activate(&mut rt, "Compact"));
    // The accent field's button label is "Accent" (its
    // value text is a separate node), so open it by key.
    tap_key(&mut rt, &WidgetKey::new("dashboard", "accent"));
    assert!(activate(&mut rt, "Teal"));

    let theme = rt
        .widget_state::<SegmentedState<&str>>(&WidgetKey::new("dashboard", "theme-mode"))
        .expect("theme segmented state");
    assert_eq!(theme.selected().copied(), Some("dark"));
    let density = rt
        .widget_state::<SegmentedState<&str>>(&WidgetKey::new("dashboard", "density"))
        .expect("density segmented state");
    assert_eq!(density.selected().copied(), Some("compact"));
    let accent = rt
        .widget_state::<SelectState<String>>(&WidgetKey::new("dashboard", "accent"))
        .expect("accent select state");
    assert_eq!(accent.selected().map(String::as_str), Some("teal"));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn wide_table_sorts_by_progress() {
    let (app, path) = test_app("sort");
    let mut rt = runtime(app, 1280, 800);
    goto_projects(&mut rt);

    let names = [
        "Apollo migration",
        "Billing portal",
        "Mobile SDK",
        "Design system audit",
        "Data pipeline v2",
        "Support portal",
    ];
    let order = |rt: &Runtime<App>| -> Vec<String> {
        rt.semantics_tree()
            .iter()
            .filter_map(|node| node.label.as_deref())
            .filter(|label| names.contains(label))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(order(&rt).first().map(String::as_str), Some("Apollo migration"));

    // Ascending by progress: Support portal (0%) first.
    assert!(activate(&mut rt, "Progress"));
    assert_eq!(order(&rt).first().map(String::as_str), Some("Support portal"));
    // Descending: Design system audit (100%) first.
    assert!(activate(&mut rt, "Progress"));
    assert_eq!(
        order(&rt).first().map(String::as_str),
        Some("Design system audit")
    );
    let _ = std::fs::remove_file(&path);
}




fn button_node<A: Application>(rt: &Runtime<A>, label: &str) -> kairux::SemanticsNode {
    rt.semantics_tree()
        .iter()
        .filter(|node| node.label.as_deref() == Some(label))
        .find(|node| node.button_id.is_some())
        .or_else(|| {
            rt.semantics_tree()
                .iter()
                .find(|node| node.label.as_deref() == Some(label))
        })
        .unwrap_or_else(|| panic!("missing node {label}"))
        .clone()
}

/// Synthetic responsive fixtures (§3 of the M07.5
/// refinement encargo): logical viewport sizes only, no
/// physical-device claim. Navigation mode, control
/// containment, selection preservation, dialog
/// reachability and page scrolling are asserted at each.
#[test]
fn responsive_fixtures() {
    // (width, height, nav expectation)
    // 0 = expanded sidebar, 1 = rail, 2 = bottom nav
    let fixtures = [
        (1440usize, 900usize, 0u8),
        (960, 1080, 1),
        (800, 600, 1),
        (840, 360, 1),
        (393, 840, 2),
    ];
    for (width, height, nav) in fixtures {
        let (app, path) = test_app(&format!("fixture-{width}x{height}"));
        let mut rt = runtime(app, width, height);

        match nav {
            0 => assert!(has_label(&rt, "Dashboard"), "{width}x{height} expanded sidebar"),
            1 => assert!(
                !has_label(&rt, "Dashboard"),
                "{width}x{height} rail has no sidebar header"
            ),
            _ => {
                let settings = button_node(&rt, "Settings");
                let (x, y, w, h) = settings.bounds;
                assert!(
                    y > 0.0 && y + h <= height as f32 + 1.0 && x + w <= width as f32 + 1.0,
                    "{width}x{height} bottom nav contained: {settings:?}"
                );
            }
        }

        goto_projects(&mut rt);
        assert!(
            has_label(&rt, "Apollo migration"),
            "{width}x{height} first project visible"
        );
        tap_label(&mut rt, "Apollo migration");
        let edit = button_node(&rt, "Edit");
        assert!(edit.enabled, "{width}x{height} selection enables Edit");

        // The form dialog (with nested Select) must keep
        // its actions inside the viewport at every size,
        // including the short 840x360 landscape fixture.
        assert!(activate(&mut rt, "New project"));
        let save = button_node(&rt, "Save project");
        let (x, y, w, h) = save.bounds;
        assert!(
            x >= 0.0 && y >= 0.0 && x + w <= width as f32 + 1.0 && y + h <= height as f32 + 1.0,
            "{width}x{height} dialog save contained: {save:?}"
        );
        assert!(activate(&mut rt, "Cancel"));

        let _ = std::fs::remove_file(&path);
    }
}

#[test]
fn short_viewport_page_scrolls() {
    // Settings is taller than a 360-high landscape
    // viewport: its last control becomes reachable (and
    // contained) after scrolling the page.
    let (app, path) = test_app("shortscroll");
    let mut rt = runtime(app, 840, 360);
    assert!(activate(&mut rt, "Settings"));
    rt.dispatch(Event::Scroll {
        x: 420,
        y: 180,
        delta: 900,
        horizontal_delta: 0,
    })
    .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    let workload = button_node(&rt, "Load 10,000-record workload");
    let (x, y, w, h) = workload.bounds;
    assert!(
        x >= 0.0 && y >= 0.0 && x + w <= 841.0 && y + h <= 361.0,
        "workload button reachable after scroll: {workload:?}"
    );
    let _ = std::fs::remove_file(&path);
}

/// Integrated dashboard measurement (M07.5 refinement §5):
/// 10,000 logical projects through the real pilot app in
/// release mode. Ignored by default; run with:
///   cargo test --release --test pilot integrated_metrics_10k -- --ignored --nocapture
/// Backend is the CPU Runtime (headless): GPU resource
/// usage is therefore not applicable and reported as such.
#[test]
#[ignore = "measurement harness: run --release --ignored --nocapture"]
fn integrated_metrics_10k() {
    use std::time::Instant;

    fn rss_kb() -> Option<u64> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        status.lines().find_map(|line| {
            line.strip_prefix("VmRSS:")
                .and_then(|rest| rest.trim().trim_end_matches(" kB").parse().ok())
        })
    }
    fn percentile(sorted: &[std::time::Duration], pct: f64) -> std::time::Duration {
        if sorted.is_empty() {
            return std::time::Duration::ZERO;
        }
        let index = ((pct / 100.0) * sorted.len() as f64).ceil() as usize;
        sorted[index.saturating_sub(1).min(sorted.len() - 1)]
    }

    // Narrow card layout, 480x800 logical, CPU backend.
    let started = Instant::now();
    let mut rt = Runtime::new(config(480, 800), App::with_workload(10_000)).unwrap();
    rt.render().unwrap();
    let construct_first = started.elapsed();
    goto_projects(&mut rt);

    // Warm renders (no changes between frames).
    let mut warm = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        rt.render().unwrap();
        warm.push(t.elapsed());
    }
    let warm_avg = warm.iter().sum::<std::time::Duration>() / warm.len() as u32;

    let materialized_before = rt
        .semantics_tree()
        .iter()
        .filter(|node| {
            node.label
                .as_deref()
                .is_some_and(|label| label.starts_with("Project "))
        })
        .count();

    // Scroll frames: alternate direction to keep hitting
    // new windows inside the 10k card list.
    let mut scroll_times = Vec::new();
    for i in 0..60 {
        let delta = if i % 2 == 0 { 1040 } else { -1040 };
        let t = Instant::now();
        rt.dispatch(Event::Scroll {
            x: 240,
            y: 400,
            delta,
            horizontal_delta: 0,
        })
        .unwrap();
        rt.render().unwrap();
        scroll_times.push(t.elapsed());
    }
    scroll_times.sort();

    // Localized update: +10% on the first visible card.
    let t = Instant::now();
    assert!(activate(&mut rt, "+10%"));
    let localized = t.elapsed();

    // Search + filter over the full logical set.
    rt.request_focus(&WidgetKey::new("dashboard", "search"))
        .unwrap();
    rt.flush().unwrap();
    let t = Instant::now();
    rt.dispatch(Event::TextInput("Project 0099".to_string()))
        .unwrap();
    rt.flush().unwrap();
    rt.render().unwrap();
    let search_time = t.elapsed();
    let materialized_search = rt
        .semantics_tree()
        .iter()
        .filter(|node| {
            node.label
                .as_deref()
                .is_some_and(|label| label.starts_with("Project "))
        })
        .count();

    // Idle render: nothing dirty between frames.
    let t = Instant::now();
    rt.render().unwrap();
    let idle_render = t.elapsed();

    // Wide DataTable layout: sorting time over 10k rows.
    let mut wide = Runtime::new(config(1280, 800), App::with_workload(10_000)).unwrap();
    wide.render().unwrap();
    goto_projects(&mut wide);
    let t = Instant::now();
    assert!(activate(&mut wide, "Progress"));
    let sort_time = t.elapsed();

    eprintln!("METRICS backend=cpu-headless logical=480x800(density=1) workload=10000");
    eprintln!("METRICS construct_first_render={construct_first:?}");
    eprintln!("METRICS warm_render_avg={warm_avg:?}");
    eprintln!(
        "METRICS scroll_p50={:?} scroll_p95={:?}",
        percentile(&scroll_times, 50.0),
        percentile(&scroll_times, 95.0)
    );
    eprintln!("METRICS localized_update={localized:?}");
    eprintln!("METRICS search_filter_0099={search_time:?}");
    eprintln!("METRICS sort_progress_wide={sort_time:?}");
    eprintln!("METRICS idle_render={idle_render:?}");
    eprintln!(
        "METRICS materialized_before={materialized_before} materialized_search={materialized_search}"
    );
    eprintln!("METRICS rss_kb={:?}", rss_kb());
    eprintln!("METRICS gpu_resources=n/a (cpu backend, headless Runtime)");

    assert!(materialized_before < 100, "window-only materialization");
    assert!(materialized_search < 100, "window-only after search");
}
