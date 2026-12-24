//! Catalog of worlds with the planet and the system map.

use std::sync::Arc;

use kairux::ComponentVariant;
use kairux::prelude::*;
use kairux::widgets::{SearchField, TextFieldState};

use super::art::WorldDisc;
use super::bindings::store;
use super::components::*;
use super::model::*;
use super::routes;
use super::store::Store;
use super::system_map;

const SEARCH_FIELD: ButtonId = ButtonId(9201);
const SEARCH_CLEAR: ButtonId = ButtonId(9202);

pub fn search_key() -> WidgetKey {
    WidgetKey::new("nivora-worlds", "search")
}

pub fn page(ctx: &mut BuildContext, get: &Get) -> View {
    let store = store(ctx);
    let map = ctx.signal(&WidgetKey::new("nivora-worlds", "map"), || false);
    let show_map = ctx.observe(&map);
    let (to_planet, to_map) = (map.clone(), map);
    let planet_tab = small_action(ctx, "planet-view", "Planet", !show_map, move || {
        to_planet.set(false);
    });
    let map_tab = small_action(ctx, "map-view", "System map", show_map, move || {
        to_map.set(true);
    });
    let metrics = Metrics::of(ctx);
    let stage = if show_map {
        system_map::system_map(ctx, &store)
    } else {
        planet(ctx, &store, metrics.planet)
    };
    let facts = facts(ctx, &store, get);
    let catalog = catalog(ctx, &store);
    let content = ui! {
        Column {
            stretch: true
            spacing: 18
            wrap([planet_tab, map_tab]) {}
            if metrics.compact {
                view(stage) {}
                view(facts) {}
            } else {
                Row {
                    cross_alignment: CENTER
                    spacing: 18
                    view(stage) {}
                    Expanded(facts) {}
                }
            }
            view(catalog) {}
        }
    };
    super::components::page(ctx, get, content)
}

fn facts(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get) -> View {
    let index = ctx.observe(&store.world);
    let world = &WORLDS[index];
    let monitored = ctx.observe(&store.monitored).contains(&index);
    let decoded = ctx.observe(&store.decoded).contains(&index);
    let (plan_store, plan_get) = (store.clone(), get.clone());
    let plan = action(
        ctx,
        "plan",
        "Plan a mission",
        ComponentVariant::Primary,
        true,
        move || routes::push(&plan_store, &plan_get, routes::PLAN),
    );
    let monitor_store = store.clone();
    let monitor = action(
        ctx,
        "monitor",
        if monitored {
            "Stop monitoring"
        } else {
            "Monitor"
        },
        ComponentVariant::Secondary,
        true,
        move || monitor_store.toggle_monitored(index),
    );
    let signal = if decoded { "Decoded" } else { "Unknown" };
    panel(
        0,
        ui! {
            Column {
                stretch: true
                spacing: 12
                caption(world.class.to_uppercase()) {}
                Text(world.name) { size: 34 weight: FontWeight::Bold color: INK heading: true }
                paragraph(world.notes) {}
                fact("Region", world.region) {}
                fact("Distance", format!("{:.1} ly", world.distance)) {}
                fact("Temperature", format!("{} °C", world.temperature)) {}
                fact("Gravity", format!("{} g", world.gravity)) {}
                fact("Moons", world.moons.to_string()) {}
                fact("Signal", signal) {}
                wrap([plan, monitor]) {}
            }
        },
    )
}

fn catalog(ctx: &mut BuildContext, store: &Arc<Store>) -> View {
    let query = ctx
        .peek_state::<TextFieldState>(&search_key())
        .map(|state| state.controller().text().to_owned())
        .unwrap_or_default();
    let search = SearchField::new(search_key(), SEARCH_FIELD, SEARCH_CLEAR)
        .themed_with(&theme())
        .control_style(field_style(Metrics::of(ctx)))
        .placeholder("Name, class or region")
        .semantics_label("Search worlds")
        .build(ctx);
    let selected = ctx.observe(&store.world);
    let monitored = ctx.observe(&store.monitored);
    let cards: Vec<View> = WORLDS
        .iter()
        .enumerate()
        .filter(|(_, world)| world.matches(&query))
        .map(|(index, world)| {
            let target = store.clone();
            let select = small_action(
                ctx,
                format!("select-{}", world.name),
                &if index == selected {
                    format!("{} selected", world.name)
                } else {
                    format!("Select {}", world.name)
                },
                index == selected,
                move || target.select_world(index),
            );
            let watch = if monitored.contains(&index) {
                "Monitored"
            } else {
                "Not monitored"
            };
            panel(
                0,
                ui! {
                    Column {
                        spacing: 12
                        Row {
                            spacing: 14
                            cross_alignment: CENTER
                            paint(WorldDisc { tint: world.tint, size: 44 }) {}
                            Column {
                                spacing: 4
                                strong(world.name) {}
                                small(format!("{} · {:.1} ly", world.class, world.distance)) {}
                                small(watch) {}
                            }
                        }
                        view(select) {}
                    }
                },
            )
        })
        .collect();
    let metrics = Metrics::of(ctx);
    let columns = metrics.columns(260, 3);
    let empty = cards.is_empty();
    ui! {
        Column {
            stretch: true
            spacing: 14
            heading("Catalog") {}
            view(search) {}
            if empty {
                paragraph(format!("No world matches “{}”.", query.trim())) {}
            } else {
                grid(metrics, columns, cards) {}
            }
        }
    }
}
