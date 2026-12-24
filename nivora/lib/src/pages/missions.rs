//! Fleet overview: hero, missions and telemetry.

use std::sync::Arc;

use kairux::ComponentVariant;
use kairux::prelude::*;

use super::art::{IconKind, LandscapeArt, MoonArt, TrajectoryArt, WaveArt, icon};
use super::bindings::store;
use super::components::*;
use super::model::*;
use super::routes;
use super::store::Store;

pub fn page(ctx: &mut BuildContext, get: &Get) -> View {
    let store = store(ctx);
    let hero = hero(ctx, &store, get);
    let missions = fleet(ctx, &store, get);
    let telemetry = telemetry(ctx, &store);
    let content = ui! {
        Column {
            stretch: true
            spacing: 24
            view(hero) {}
            view(missions) {}
            view(telemetry) {}
        }
    };
    super::components::page(ctx, get, content)
}

fn hero(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get) -> View {
    let metrics = Metrics::of(ctx);
    let (plan_store, plan_get) = (store.clone(), get.clone());
    let plan = action(
        ctx,
        "plan",
        "Plan a mission",
        ComponentVariant::Primary,
        true,
        move || routes::push(&plan_store, &plan_get, routes::PLAN),
    );
    let (worlds_store, worlds_get) = (store.clone(), get.clone());
    let worlds = action(
        ctx,
        "explore",
        "Explore worlds",
        ComponentVariant::Secondary,
        true,
        move || routes::open_section(&worlds_store, &worlds_get, routes::WORLDS),
    );
    let intro = ui! {
        Column {
            spacing: 20
            Row {
                cross_alignment: CENTER
                spacing: 12
                Container { width: 26 height: 2 background: CYAN }
                Text("B E Y O N D   T H E   K N O W N") { size: 12 color: MUTED }
            }
            Column {
                spacing: 2
                Text("TRACE NEW") { size: metrics.title weight: FontWeight::Bold color: INK }
                Text("WORLDS.") { size: metrics.title weight: FontWeight::Bold color: TEAL }
            }
            Text("Planetary intelligence for the next era\nof exploration.") { size: 16 color: MUTED }
            Row { spacing: 14 view(plan) {} view(worlds) {} }
        }
    };
    let planet = planet(ctx, store, metrics.planet);
    let stats = stats(ctx, store, metrics.compact);
    if metrics.compact {
        ui! {
            Column {
                stretch: true
                spacing: 20
                view(intro) {}
                view(planet) {}
                view(stats) {}
            }
        }
    } else {
        ui! {
            Row {
                cross_alignment: CENTER
                min_height: metrics.hero_height
                view(intro) {}
                Spacer {}
                view(planet) {}
                Spacer {}
                view(stats) {}
            }
        }
    }
}

fn stats(ctx: &mut BuildContext, store: &Arc<Store>, compact: bool) -> View {
    let store = store.clone();
    ctx.retained("stats", move |ctx| {
        let missions = ctx.observe(&store.missions);
        let monitored = ctx.observe(&store.monitored);
        let active = missions.iter().filter(|m| m.status.is_active()).count();
        let farthest = monitored
            .iter()
            .map(|world| WORLDS[*world].distance)
            .fold(0.0, f32::max);
        let blocks = [
            stat(IconKind::Target, active.to_string(), "ACTIVE\nMISSIONS"),
            stat(
                IconKind::Layers,
                monitored.len().to_string(),
                "MONITORED\nWORLDS",
            ),
            stat(
                IconKind::SignalBars,
                format!("{farthest:.1} LY"),
                "FARTHEST\nTARGET",
            ),
        ];
        if compact {
            ui! {
                Row {
                    main_alignment: kairux::MainAxisAlignment::SpaceBetween
                    for block in blocks { view(block) {} }
                }
            }
        } else {
            ui! { Column { spacing: 26 for block in blocks { view(block) {} } } }
        }
    })
}

fn stat(kind: IconKind, value: String, label: &str) -> View {
    ui! {
        Column {
            spacing: 6
            icon(kind, 22.0, MUTED) {}
            Text(value) { size: 21 weight: FontWeight::Bold color: INK }
            Text(label) { size: 11 color: MUTED }
        }
    }
}

// ---------- missions ----------

fn fleet(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get) -> View {
    let (store, get) = (store.clone(), get.clone());
    ctx.retained("fleet", move |ctx| {
        let filter = ctx.observe(&store.filter);
        let missions = ctx.observe(&store.missions);
        let metrics = Metrics::of(ctx);
        let columns = metrics.columns(300, 3);
        let filters = MissionFilter::ALL.map(|option| {
            let count = missions.iter().filter(|m| option.accepts(m.status)).count();
            let target = store.filter.clone();
            small_action(
                ctx,
                format!("filter-{}", option.label()),
                &format!("{} ({count})", option.label()),
                option == filter,
                move || {
                    target.set(option);
                },
            )
        });
        let cards: Vec<View> = missions
            .iter()
            .filter(|m| filter.accepts(m.status))
            .map(|mission| card(ctx, &store, &get, mission))
            .collect();
        let empty = cards.is_empty();
        ui! {
            Column {
                stretch: true
                spacing: 14
                heading("Mission control") {}
                wrap(filters) {}
                if empty {
                    panel(0, paragraph("No missions here. Plan one to get started.")) {}
                } else {
                    grid(metrics, columns, cards) {}
                }
            }
        }
    })
}

fn card(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get, mission: &Mission) -> View {
    let id = mission.id;
    let buttons = ctx.with_component(format!("mission-{id}"), |ctx| {
        let mut buttons = Vec::new();
        if let Some((label, order)) = next_order(mission.status) {
            let store = store.clone();
            buttons.push(small_action(ctx, "order", label, true, move || {
                store.order(id, order)
            }));
        }
        let (store, get) = (store.clone(), get.clone());
        let details = format!("Open {}", mission.name);
        buttons.push(small_action(ctx, "open", &details, false, move || {
            routes::open_mission(&store, &get, id)
        }));
        buttons
    });
    let world = &WORLDS[mission.world];
    panel(
        172,
        ui! {
            Column {
                stretch: true
                spacing: 11
                Row {
                    cross_alignment: CENTER
                    caption(world.name.to_uppercase()) {}
                    Spacer {}
                    status_mark(mission.status) {}
                }
                strong(mission.name.clone()) {}
                small(format!("Crew of {} · {}", mission.crew, eta(mission))) {}
                progress(&mission.name, mission.progress(), status_color(mission.status)) {}
                wrap(buttons) {}
            }
        },
    )
}

/// The order that makes sense next, if any.
pub fn next_order(status: MissionStatus) -> Option<(&'static str, Order)> {
    match status {
        MissionStatus::Planned => Some(("Launch", Order::Launch)),
        MissionStatus::EnRoute => Some(("Hold", Order::Hold)),
        MissionStatus::OnHold => Some(("Resume", Order::Resume)),
        MissionStatus::Arrived | MissionStatus::Aborted => None,
    }
}

pub fn eta(mission: &Mission) -> String {
    match mission.status {
        MissionStatus::Planned => format!("{} flight", format_duration(mission.total_hours())),
        MissionStatus::EnRoute | MissionStatus::OnHold => {
            format!("{} to go", format_duration(mission.remaining_hours()))
        }
        MissionStatus::Arrived => "In orbit".into(),
        MissionStatus::Aborted => "Returned to base".into(),
    }
}

// ---------- telemetry ----------

/// Hours between two contact windows.
const CONTACT: u64 = 8;

fn telemetry(ctx: &mut BuildContext, store: &Arc<Store>) -> View {
    let store = store.clone();
    ctx.retained("telemetry", move |ctx| {
        let world = WORLDS[ctx.observe(&store.world)];
        let hour = ctx.observe(&store.hour);
        let latest = ctx.observe(&store.journal).into_iter().next();
        let next = ctx
            .observe(&store.missions)
            .into_iter()
            .filter(|m| m.status == MissionStatus::EnRoute)
            .min_by_key(Mission::remaining_hours);
        let metrics = Metrics::of(ctx);
        let columns = metrics.columns(248, 5);
        // Three and two read better than four and one.
        let columns = if columns == 4 { 3 } else { columns };
        let wave = instrument(ctx, "wave", &store, |phase| {
            paint(WaveArt {
                phase,
                strength: 1.0,
                width: 220,
                height: 96,
            })
        });
        let trajectory = instrument(ctx, "trajectory", &store, |phase| {
            paint(TrajectoryArt { phase })
        });
        let (route, arrival) = match &next {
            Some(mission) => (mission.name.clone(), eta(mission)),
            None => (
                "No mission en route".into(),
                "Launch one to track it".into(),
            ),
        };
        let (title, body) = match latest {
            Some(entry) => (entry.title, entry.body),
            None => ("The journal is empty".into(), String::new()),
        };
        let cells = vec![
            cell(
                world.name.to_uppercase(),
                paint(MoonArt),
                world.class,
                format!("{} °C · {} g", world.temperature, world.gravity),
            ),
            cell(
                format!("DISTANCE {:.1} LY", world.distance),
                paint(LandscapeArt),
                world.region,
                format!("Moons: {}", world.moons),
            ),
            cell(
                "SIGNAL WINDOW",
                wave,
                format!("Contact in {}", format_duration(CONTACT - hour % CONTACT)),
                format_hour(hour),
            ),
            cell("NEXT ARRIVAL", trajectory, route, arrival),
            panel(
                CELL_HEIGHT,
                ui! {
                    Column {
                        stretch: true
                        spacing: 12
                        caption("LATEST ENTRY") {}
                        strong(title) {}
                        small(body) {}
                    }
                },
            ),
        ];
        ui! {
            Column {
                stretch: true
                spacing: 14
                heading("Telemetry") {}
                grid(metrics, columns, cells) {}
            }
        }
    })
}

/// Drawing that follows the phase, in a region of its own.
fn instrument(
    ctx: &mut BuildContext,
    name: &str,
    store: &Arc<Store>,
    draw: impl Fn(f32) -> View + Send + Sync + 'static,
) -> View {
    let phase = store.phase.clone();
    ctx.retained(name, move |ctx| draw(ctx.observe(&phase)))
}

const CELL_HEIGHT: usize = 214;

fn cell(
    label: impl Into<String>,
    art: View,
    title: impl Into<String>,
    detail: impl Into<String>,
) -> View {
    panel(
        CELL_HEIGHT,
        ui! {
            Column {
                spacing: 12
                caption(label) {}
                view(art) {}
                Column {
                    spacing: 4
                    strong(title) {}
                    small(detail) {}
                }
            }
        },
    )
}
