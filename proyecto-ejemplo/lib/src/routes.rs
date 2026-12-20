//! Route table (the `getPages` + `initialRoute` roles): every
//! page of the app is declared here as a typed route value
//! and dispatched by `page`.
//!
//! Navigation state is a `Router<AppRoute>` held in a
//! signal by the `app!` declaration; pages navigate by
//! updating that signal (`push`/`pop`), and the build
//! observes it so the active page rebuilds. Arguments
//! travel as enum payloads — there are no string routes.

use kairux::prelude::*;

use super::counter_card;

/// Typed application routes. Add a variant (with payload)
/// per page; `page` below is the only dispatch site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppRoute {
    Counter,
    About,
}

impl AppRoute {
    /// Initial route (the `initialRoute` role).
    pub fn initial() -> Self {
        Self::Counter
    }
}

/// The app's router type: a typed stack over `AppRoute`.
pub type AppRouter = Router<AppRoute>;

/// Page dispatch: builds the active route's page.
pub fn page(ctx: &mut BuildContext, router: &Signal<AppRouter>, count: &Signal<u32>) -> View {
    let current = ctx.observe(router);
    current.view(ctx, |ctx, route| match route {
        AppRoute::Counter => counter_page(ctx, router, count),
        AppRoute::About => about_page(ctx, router),
    })
}

fn counter_page(ctx: &mut BuildContext, router: &Signal<AppRouter>, count: &Signal<u32>) -> View {
    let value = ctx.observe(count);
    let nav = router.clone();
    let card = counter_card(ctx, value, count);
    let about = ui!(ctx; Button("Acerca de") {
        on_click: move || nav.update(|router| router.push(AppRoute::About))
        variant: kairux::widgets::ComponentVariant::Ghost
        cursor: CursorKind::Default
    });
    kairux::widgets::Center::new(kairux::column([card, about]).gap(12)).build()
}

fn about_page(ctx: &mut BuildContext, router: &Signal<AppRouter>) -> View {
    let nav = router.clone();
    ui!(ctx;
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
                        on_click: move || {
                            nav.update(|router| {
                                router.pop();
                            })
                        }
                        variant: kairux::widgets::ComponentVariant::Ghost
                        cursor: CursorKind::Default
                    }
                }
            }
        }
    )
}
