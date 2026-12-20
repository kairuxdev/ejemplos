//! Route table (the GetX `AppRoutes`/`getPages` role):
//! stable route names, the initial route, and one
//! `GetPage` per page with its page binding.
//!
//! Pages receive a `Get` handle and navigate with
//! `get.to_named(...)` / `get.back()` — no logic of
//! navigation lives in `app.rs` or `main.rs`.

use std::sync::Arc;

use kairux::prelude::*;

use super::{bindings, counter_card};

/// Route names and page table of the app.
pub struct AppRoutes;

impl AppRoutes {
    pub const COUNTER: &'static str = "/counter";
    pub const ABOUT: &'static str = "/about";

    /// Initial route (the `getInitialRoute()` role).
    pub fn initial() -> &'static str {
        Self::COUNTER
    }

    /// Page table (the `getPages()` role).
    pub fn pages() -> Vec<GetPage> {
        vec![
            GetPage::new(Self::COUNTER, counter_page).binding(bindings::CounterBinding),
            GetPage::new(Self::ABOUT, about_page),
        ]
    }
}

fn counter_page(ctx: &mut BuildContext, get: &Get) -> View {
    // Page-scoped services from `CounterBinding`; the
    // fallbacks only serve context-free previews, where no
    // binding ran.
    let controller = ctx
        .service::<bindings::CounterController>()
        .unwrap_or_else(|| Arc::new(bindings::CounterController::new()));
    let heading = ctx
        .service::<bindings::CounterMeta>()
        .map(|meta| meta.heading)
        .unwrap_or("Valor actual");
    let heading = if ctx.locale().starts_with("en") {
        "Current value"
    } else {
        heading
    };
    let value = ctx.observe(&controller.value());
    let go_about = get.clone();
    ui!(ctx;
        Scaffold {
            title: "Contador"
            Center {
                Column {
                    spacing: 12
                    counter_card(ctx, value, &controller, heading) {}
                    Button("Acerca de") {
                        on_click: move || go_about.to_named(AppRoutes::ABOUT)
                        variant: kairux::widgets::ComponentVariant::Ghost
                        cursor: CursorKind::Default
                    }
                }
            }
        }
    )
}

/// Fallback page for unknown route names (`unknown_route`).
pub fn not_found_page(ctx: &mut BuildContext, get: &Get) -> View {
    let route = get.current_route();
    let back = get.clone();
    ui!(ctx;
        Scaffold {
            title: "No encontrada"
            Center {
                Card {
                    background: ctx.theme().colors.elevated
                    padding: 24
                    rounded: 20
                    elevation: 4
                    Column {
                        spacing: 16
                        stretch: true
                        Center {
                            Text(format!("Ruta no encontrada: {route}")) {
                                size: 20
                                color: ctx.theme().colors.primary
                            }
                        }
                        Button("Volver") {
                            on_click: move || back.back()
                            variant: kairux::widgets::ComponentVariant::Ghost
                            cursor: CursorKind::Default
                        }
                    }
                }
            }
        }
    )
}

fn about_page(ctx: &mut BuildContext, get: &Get) -> View {
    let back = get.clone();
    ui!(ctx;
        Scaffold {
            title: "Acerca de"
            Center {
                Card {
                    background: ctx.theme().colors.elevated
                    padding: 24
                    rounded: 20
                    elevation: 4
                    Column {
                        spacing: 16
                        stretch: true
                        Center {
                            Text("Acerca de") {
                                size: 20
                                color: ctx.theme().colors.primary
                            }
                        }
                        Center {
                            Text("Ejemplo declarativo con rutas tipadas y bindings de servicios.") {
                                size: 14
                                color: ctx.theme().colors.on_surface
                            }
                        }
                        Button("Volver") {
                            on_click: move || back.back()
                            variant: kairux::widgets::ComponentVariant::Ghost
                            cursor: CursorKind::Default
                        }
                    }
                }
            }
        }
    )
}
