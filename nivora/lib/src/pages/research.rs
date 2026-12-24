//! Signal lab: tune the receiver to a world and decode it.

use std::sync::Arc;

use kairux::ComponentVariant;
use kairux::prelude::*;
use kairux::widgets::SliderState;

use super::art::WaveArt;
use super::bindings::store;
use super::components::*;
use super::model::*;
use super::store::Store;

const TUNER: ButtonId = ButtonId(9301);

pub fn tuner_key() -> WidgetKey {
    WidgetKey::new("nivora-research", "tuner")
}

pub fn page(ctx: &mut BuildContext, get: &Get) -> View {
    let store = store(ctx);
    let receiver = receiver(ctx, &store);
    let findings = findings(ctx, &store);
    let content = ui! {
        Column {
            stretch: true
            spacing: 18
            heading("Signal lab") {}
            paragraph("Every world transmits on its own band. Move the tuner until the signal is strong enough to decode.") {}
            view(receiver) {}
            view(findings) {}
        }
    };
    super::components::page(ctx, get, content)
}

fn receiver(ctx: &mut BuildContext, store: &Arc<Store>) -> View {
    let metrics = Metrics::of(ctx);
    let index = ctx.observe(&store.world);
    let decoded = ctx.observe(&store.decoded).contains(&index);
    let frequency = ctx
        .peek_state::<SliderState>(&tuner_key())
        .map_or((BAND_MIN + BAND_MAX) / 2.0, |state| state.value());
    let strength = signal_strength(index, frequency);

    let choose = store.clone();
    let worlds = world_picker(ctx, "source", index, move |world| {
        choose.select_world(world)
    });
    let phase = store.phase.clone();
    let width = metrics.width.saturating_sub(28);
    let wave = ctx.retained("wave", move |ctx| {
        paint(WaveArt {
            phase: ctx.observe(&phase),
            strength,
            width,
            height: 180,
        })
    });
    let tuner = ui!(ctx; Slider(tuner_key(), TUNER) {
        range: BAND_MIN, BAND_MAX
        step: 0.1
        initial: frequency
        semantics_label: "Frequency"
        themed: true
    });
    let ready = strength >= DECODE_STRENGTH && !decoded;
    let target = store.clone();
    let decode = action(
        ctx,
        "decode",
        if decoded {
            "Already decoded"
        } else {
            "Decode signal"
        },
        ComponentVariant::Primary,
        ready,
        move || {
            target.decode(index, frequency);
        },
    );
    let hint = match strength {
        _ if decoded => "This signal is in the journal.",
        DECODE_STRENGTH.. => "Clear signal. It can be decoded now.",
        0.2.. => "Something is there. Keep tuning.",
        _ => "Only noise on this band.",
    };
    panel(
        0,
        ui! {
            Column {
                stretch: true
                spacing: 14
                caption("SOURCE") {}
                view(worlds) {}
                view(wave) {}
                fact("Frequency", format!("{frequency:.1} GHz")) {}
                view(tuner) {}
                fact("Strength", format!("{:.0}%", strength * 100.0)) {}
                progress("Signal strength", strength, CYAN) {}
                small(hint) {}
                Row { view(decode) {} Spacer {} }
            }
        },
    )
}

fn findings(ctx: &mut BuildContext, store: &Arc<Store>) -> View {
    let decoded = ctx.observe(&store.decoded);
    let metrics = Metrics::of(ctx);
    let columns = metrics.columns(300, 3);
    let title = format!("Decoded signals: {} of {}", decoded.len(), WORLDS.len());
    let empty = decoded.is_empty();
    let cards: Vec<View> = decoded
        .iter()
        .map(|index| {
            let world = &WORLDS[*index];
            panel(
                0,
                ui! {
                    Column {
                        stretch: true
                        spacing: 10
                        caption(world.name.to_uppercase()) {}
                        strong(format!("{:.1} GHz", world.band)) {}
                        paragraph(world.message) {}
                    }
                },
            )
        })
        .collect();
    ui! {
        Column {
            stretch: true
            spacing: 14
            heading(title) {}
            if empty {
                paragraph("Nothing decoded yet.") {}
            } else {
                grid(metrics, columns, cards) {}
            }
        }
    }
}
