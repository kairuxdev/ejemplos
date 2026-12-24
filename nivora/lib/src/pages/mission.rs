//! One mission: progress, orders and flight log.

use std::sync::Arc;

use kairux::ComponentVariant;
use kairux::prelude::*;

use super::art::TrajectoryArt;
use super::bindings::store;
use super::components::*;
use super::missions::{eta, next_order};
use super::model::*;
use super::routes;
use super::store::Store;

/// Keeps the three boxes of a row at the same height.
const PANEL_HEIGHT: usize = 256;

pub fn page(ctx: &mut BuildContext, get: &Get) -> View {
    let store = store(ctx);
    let (back_store, back_get) = (store.clone(), get.clone());
    let back = small_action(ctx, "back", "Back to missions", false, move || {
        routes::back(&back_store, &back_get)
    });
    let get_detail = get.clone();
    let detail = ctx.retained("mission", move |ctx| {
        let missions = ctx.observe(&store.missions);
        let id = ctx.observe(&store.open_mission);
        match missions.into_iter().find(|m| Some(m.id) == id) {
            Some(mission) => detail(ctx, &store, &get_detail, &mission),
            None => paragraph("This mission is no longer on file."),
        }
    });
    let content = ui! {
        Column {
            stretch: true
            spacing: 18
            Row { view(back) {} Spacer {} }
            view(detail) {}
        }
    };
    super::components::page(ctx, get, content)
}

fn detail(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get, mission: &Mission) -> View {
    let metrics = Metrics::of(ctx);
    let world = &WORLDS[mission.world];
    let orders = orders(ctx, store, get, mission);
    let hour = ctx.observe(&store.hour);
    let arrival = match mission.status {
        MissionStatus::EnRoute => format_hour(hour + mission.remaining_hours()),
        _ => "—".into(),
    };
    let flight = panel(
        PANEL_HEIGHT,
        ui! {
            Column {
                stretch: true
                spacing: 14
                caption("FLIGHT") {}
                paint(TrajectoryArt { phase: mission.progress() }) {}
                Text(format!("{:.0}%", mission.progress() * 100.0)) {
                    size: 34
                    weight: FontWeight::Bold
                    color: INK
                }
                progress(&mission.name, mission.progress(), status_color(mission.status)) {}
                small(eta(mission)) {}
            }
        },
    );
    let facts = panel(
        PANEL_HEIGHT,
        ui! {
            Column {
                stretch: true
                spacing: 12
                caption("PLAN") {}
                fact("Destination", world.name) {}
                fact("Distance", format!("{:.1} ly", world.distance)) {}
                fact("Flight time", format_duration(mission.total_hours())) {}
                fact("Flown", format_duration(mission.flown)) {}
                fact("Crew", mission.crew.to_string()) {}
                fact("Arrival", arrival) {}
            }
        },
    );
    let empty = mission.log.is_empty();
    let log = panel(
        PANEL_HEIGHT,
        ui! {
            Column {
                stretch: true
                spacing: 12
                caption("FLIGHT LOG") {}
                if empty {
                    small("Nothing yet. The log starts at launch.") {}
                }
                for line in mission.log.iter().rev() {
                    fact(&format_hour(line.hour), line.text.clone()) {}
                }
            }
        },
    );
    ui! {
        Column {
            stretch: true
            spacing: 18
            Column {
                spacing: 8
                status_mark(mission.status) {}
                Text(mission.name.clone()) {
                    size: if metrics.compact { 30 } else { 42 }
                    weight: FontWeight::Bold
                    color: INK
                    wrap: TextWrap::Word
                    heading: true
                }
                paragraph(world.notes) {}
            }
            wrap(orders) {}
            grid(metrics, metrics.columns(300, 3), vec![flight, facts, log]) {}
        }
    }
}

fn orders(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get, mission: &Mission) -> Vec<View> {
    let id = mission.id;
    let mut buttons = Vec::new();
    if let Some((label, order)) = next_order(mission.status) {
        let store = store.clone();
        buttons.push(action(
            ctx,
            "order",
            label,
            ComponentVariant::Primary,
            true,
            move || store.order(id, order),
        ));
    }
    if mission.status.is_active() {
        let aborting = store.aborting.clone();
        buttons.push(action(
            ctx,
            "abort",
            "Abort",
            ComponentVariant::Danger,
            true,
            move || {
                aborting.set(Some(id));
            },
        ));
    } else {
        let (store, get) = (store.clone(), get.clone());
        buttons.push(action(
            ctx,
            "remove",
            "Remove from file",
            ComponentVariant::Secondary,
            true,
            move || {
                store.remove_mission(id);
                routes::back(&store, &get);
            },
        ));
    }
    buttons
}
