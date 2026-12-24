//! Form that plans a mission.

use std::sync::Arc;

use kairux::ComponentVariant;
use kairux::prelude::*;
use kairux::widgets::{SliderState, TextField, TextFieldState};

use super::bindings::{PlanDraft, store};
use super::components::*;
use super::model::*;
use super::routes;

const NAME_FIELD: ButtonId = ButtonId(9101);
const DAYS_SLIDER: ButtonId = ButtonId(9102);
const CREW_SLIDER: ButtonId = ButtonId(9103);
const NAME_MAX: usize = 40;

pub fn name_key() -> WidgetKey {
    WidgetKey::new("nivora-plan", "name")
}

pub fn page(ctx: &mut BuildContext, get: &Get) -> View {
    let store = store(ctx);
    let draft = ctx
        .service::<PlanDraft>()
        .unwrap_or_else(|| Arc::new(PlanDraft::default()));
    let world = ctx
        .observe(&draft.world)
        .unwrap_or_else(|| store.world.get());
    let checked = ctx.observe(&draft.checked);
    let name = ctx
        .peek_state::<TextFieldState>(&name_key())
        .map(|state| state.controller().text().trim().to_owned())
        .unwrap_or_default();
    let days = slider_value(ctx, "days", 12);
    let crew = slider_value(ctx, "crew", 3);
    let problem = store.missions.with(|missions| check_name(&name, missions));

    let field = TextField::new(name_key(), NAME_FIELD)
        .themed()
        .control_style(field_style(Metrics::of(ctx)))
        .label_text("Mission name")
        .semantics_label("Mission name")
        .placeholder("Deep Current")
        .required(true)
        .error(problem.filter(|_| checked).map(str::to_owned))
        .build(ctx);
    let chosen = draft.world.clone();
    let worlds = world_picker(ctx, "destination", world, move |index| {
        chosen.set(Some(index));
    });
    let submit = |ctx: &mut BuildContext, label: &str, variant, launch: bool| {
        let (store, get, draft) = (store.clone(), get.clone(), draft.clone());
        let name = name.clone();
        action(ctx, label, label, variant, true, move || {
            if problem.is_some() {
                draft.checked.set(true);
                return;
            }
            let id = store.plan_mission(&name, world, days, crew);
            if launch {
                store.order(id, Order::Launch);
            }
            // The new mission takes the place of the form.
            store.open_mission.set(Some(id));
            store.scroll.scroll_to_start();
            get.off_named(routes::MISSION);
        })
    };
    let approve = submit(ctx, "Approve plan", ComponentVariant::Primary, false);
    let launch = submit(ctx, "Approve and launch", ComponentVariant::Secondary, true);
    let (cancel_store, cancel_get) = (store.clone(), get.clone());
    let cancel = action(
        ctx,
        "cancel",
        "Cancel",
        ComponentVariant::Ghost,
        true,
        move || routes::back(&cancel_store, &cancel_get),
    );

    let target = &WORLDS[world];
    let hour = ctx.observe(&store.hour);
    let arrival = format_hour(hour + u64::from(days) * 24);
    let days_slider = slider(
        ctx,
        "days",
        "Flight time in days",
        DAYS_SLIDER,
        (2.0, 30.0),
        days,
    );
    let crew_slider = slider(ctx, "crew", "Crew", CREW_SLIDER, (1.0, 8.0), crew);
    let form = panel(
        0,
        ui! {
            Column {
                stretch: true
                spacing: 16
                view(field) {}
                caption("DESTINATION") {}
                view(worlds) {}
                fact("Flight time", format_duration(u64::from(days) * 24)) {}
                view(days_slider) {}
                fact("Crew", crew.to_string()) {}
                view(crew_slider) {}
            }
        },
    );
    let summary = panel(
        0,
        ui! {
            Column {
                stretch: true
                spacing: 12
                caption("BRIEFING") {}
                strong(target.name) {}
                paragraph(target.notes) {}
                fact("Class", target.class) {}
                fact("Distance", format!("{:.1} ly", target.distance)) {}
                fact("Temperature", format!("{} °C", target.temperature)) {}
                fact("Arrival if launched now", arrival) {}
            }
        },
    );
    let metrics = Metrics::of(ctx);
    let columns = metrics.columns(360, 2);
    let content = ui! {
        Column {
            stretch: true
            spacing: 18
            heading("Plan a mission") {}
            grid(metrics, columns, vec![form, summary]) {}
            wrap([approve, launch, cancel]) {}
        }
    };
    super::components::page(ctx, get, content)
}

fn check_name(name: &str, missions: &[Mission]) -> Option<&'static str> {
    match name.chars().count() {
        0..3 => Some("Use at least three letters"),
        length if length > NAME_MAX => Some("Use 40 letters at most"),
        _ if missions.iter().any(|m| m.name.eq_ignore_ascii_case(name)) => {
            Some("Another mission has this name")
        }
        _ => None,
    }
}

fn slider_key(name: &str) -> WidgetKey {
    WidgetKey::new("nivora-plan", name)
}

fn slider_value(ctx: &BuildContext, name: &str, initial: u32) -> u32 {
    ctx.peek_state::<SliderState>(&slider_key(name))
        .map_or(initial, |state| state.value().round() as u32)
}

fn slider(
    ctx: &mut BuildContext,
    name: &str,
    label: &str,
    id: ButtonId,
    range: (f32, f32),
    value: u32,
) -> View {
    ui!(ctx; Slider(slider_key(name), id) {
        range: range.0, range.1
        step: 1.0
        initial: value as f32
        semantics_label: label
        themed: true
    })
}
