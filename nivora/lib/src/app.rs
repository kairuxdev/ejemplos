//! Nivora: mission control for an interplanetary fleet.
//!
//! `app!` declares the title, the theme, the shared services and
//! the route table. Each page is a function in `pages/` written
//! with `ui!`; the state and its actions live in `store.rs`.

#[path = "art.rs"]
mod art;
#[path = "bindings.rs"]
mod bindings;
#[path = "components.rs"]
mod components;
#[path = "pages/journal.rs"]
mod journal;
#[path = "pages/mission.rs"]
mod mission;
#[path = "pages/missions.rs"]
mod missions;
#[path = "model.rs"]
mod model;
#[path = "pages/plan.rs"]
mod plan;
#[path = "pages/research.rs"]
mod research;
#[path = "routes.rs"]
mod routes;
#[path = "storage.rs"]
mod storage;
#[path = "store.rs"]
mod store;
#[path = "system_map.rs"]
mod system_map;
#[path = "pages/worlds.rs"]
mod worlds;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use kairux::prelude::*;
use kairux::runtime::TickOutcome;
use store::Store;

pub fn app() -> impl Application {
    simulation(Arc::new(Store::open(storage::default_path())))
}

fn simulation(store: Arc<Store>) -> Simulation<impl Application> {
    let services = bindings::AppBindings(store.clone());
    let app = app! {
        title: "Nivora",
        theme: components::theme(),
        initial_binding: services,
        initial_route: routes::MISSIONS,
        pages: routes::pages(),
        unknown_route: routes::not_found,
    };
    Simulation { app, store }
}

/// Runs the clock of the store over the declared app. `app!` has no
/// property for periodic work, so this adds the lifecycle hooks and
/// leaves the rest to the app it wraps.
struct Simulation<A> {
    app: A,
    store: Arc<Store>,
}

impl<A: Application> Application for Simulation<A> {
    fn config(&self) -> std::io::Result<AppConfig> {
        self.app.config()
    }

    fn services(&self, registry: &mut ServiceRegistry) {
        self.app.services(registry);
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        self.app.build(theme)
    }

    fn build_with_context(&self, theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        self.store.set_reduced_motion(ctx.reduced_motion());
        self.app.build_with_context(theme, ctx)
    }

    fn wants_periodic_ticks(&self) -> bool {
        !self.store.paused.get()
    }

    fn tick(&mut self, elapsed: Duration) -> TickOutcome {
        self.store.advance(elapsed);
        // The signals already rebuild the regions that observe them.
        TickOutcome::new(false, self.wants_periodic_ticks())
    }

    fn on_pause(&mut self) {
        self.store.save();
    }

    fn on_terminate(&mut self) {
        self.store.save();
    }

    fn save_reload_state(&self) -> Option<Vec<u8>> {
        Some(self.store.snapshot().encode().into_bytes())
    }

    fn restore_reload_state(&mut self, bytes: &[u8]) {
        let snapshot = std::str::from_utf8(bytes)
            .ok()
            .and_then(storage::Snapshot::decode);
        if let Some(snapshot) = snapshot {
            self.store.restore(snapshot);
        }
    }
}
