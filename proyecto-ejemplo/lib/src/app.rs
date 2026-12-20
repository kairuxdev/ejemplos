//! Example application: declarative counter in the Flutter-style format.
//!
//! `main` only starts `app()`. Startup settings, counter state and
//! the `home` screen live in one `app!` block below.

use kairux::prelude::*;
use kairux::{row_or_column, widgets::ComponentVariant};

pub fn app() -> impl Application {
    app! {
        title: "Contador Kairux",
        theme: light,
        let count = ctx.signal(&ctx.local_key("count"), || 0u32);
        let value = ctx.observe(&count);
        home: Scaffold {
            title: "Contador"
            Center {
                counter_card(ctx, value, &count) {}
            }
        }
    }
}

/// Centered card shell bounded to 420 logical px: the declarative
/// card content lives in `ui!(ctx; ...)` and only the
/// `ConstrainedBox` max-width wrapper stays as a builder.
fn counter_card(ctx: &mut BuildContext, value: u32, count: &Signal<u32>) -> View {
    let card = ui!(ctx;
        Container {
            background: ctx.theme().colors.elevated
            padding: 24
            rounded: 20
            elevation: 4
            Column {
                spacing: 16
                stretch: true
                Center {
                    Text("Valor actual") {
                        size: 14
                        color: ctx.theme().colors.on_surface
                    }
                }
                Center {
                    Text(value.to_string()) {
                        size: 56
                        color: ctx.theme().colors.primary
                    }
                }
                controls(ctx, count) {}
            }
        }
    );
    ConstrainedBox::new(BoxConstraints {
        max_width: Some(420),
        ..BoxConstraints::default()
    })
    .child(card)
    .build()
}

/// Responsive action row shared by the home screen: buttons sit
/// side by side when there is room and stack on narrow windows.
fn controls(ctx: &mut BuildContext, count: &Signal<u32>) -> View {
    let add = count.clone();
    let subtract = count.clone();
    let reset = count.clone();
    let sumar = ui!(ctx; Button("Sumar") {
        on_click: move || add.update(|value| *value = value.saturating_add(1))
        variant: ComponentVariant::Primary
        flex: 1
    });
    let restar = ui!(ctx; Button("Restar") {
        on_click: move || subtract.update(|value| *value = value.saturating_sub(1))
        variant: ComponentVariant::Secondary
        flex: 1
    });
    let reiniciar = ui!(ctx; Button("Reiniciar") {
        on_click: move || reset.update(|value| *value = 0)
        variant: ComponentVariant::Ghost
        flex: 1
    });
    row_or_column([sumar, restar, reiniciar]).gap(8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairux::runtime::Runtime;

    fn labels(runtime: &Runtime<impl Application>) -> Vec<String> {
        runtime
            .semantics_tree()
            .iter()
            .filter_map(|node| node.label.clone())
            .collect()
    }

    fn count_label(runtime: &Runtime<impl Application>) -> String {
        labels(runtime)
            .into_iter()
            .find(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_digit()))
            .expect("counter value label")
    }

    fn tap(runtime: &mut Runtime<impl Application>, label: &str) {
        runtime.render().unwrap();
        let node = runtime
            .semantics_tree()
            .iter()
            .find(|node| node.button_id.is_some() && node.label.as_deref() == Some(label))
            .cloned()
            .unwrap_or_else(|| panic!("button {label} outside the visible area"));
        let (x, y) = (
            (node.bounds.0 + node.bounds.2 / 2.0) as usize,
            (node.bounds.1 + node.bounds.3 / 2.0) as usize,
        );
        runtime.pointer_down(x, y);
        assert!(runtime.pointer_up(x, y));
        runtime.render().unwrap();
    }

    #[test]
    fn counter_controls_update_state_in_a_narrow_window() {
        let mut runtime = Runtime::from_application(app()).unwrap();
        runtime.resize(250, 500).unwrap();
        runtime.rebuild().unwrap();
        assert_eq!(count_label(&runtime), "0");
        for (button, expected) in [
            ("Restar", "0"),
            ("Sumar", "1"),
            ("Sumar", "2"),
            ("Restar", "1"),
            ("Restar", "0"),
            ("Reiniciar", "0"),
            ("Sumar", "1"),
        ] {
            tap(&mut runtime, button);
            assert_eq!(count_label(&runtime), expected, "after {button}");
        }
    }
}
