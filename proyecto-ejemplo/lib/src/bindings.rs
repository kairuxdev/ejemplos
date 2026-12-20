//! Bindings (the GetX `Bindings` role): each binding puts
//! the shared services of its scope with
//! `registry.put(...)` — app-scoped in `AppBindings`,
//! page-scoped in `CounterBinding` (visible only while the
//! counter page is the active entry).

use kairux::prelude::*;

/// Shared app metadata, resolved by pages through
/// `ctx.service::<AppMeta>()` (with a literal fallback in
/// `app_bar` for context-free previews).
pub struct AppMeta {
    pub bar_title: &'static str,
}

/// App-scoped binding (the `initialBinding` role).
pub struct AppBindings;

impl Bindings for AppBindings {
    fn dependencies(&self, registry: &mut ServiceRegistry) {
        registry.put(AppMeta {
            bar_title: "Contador",
        });
    }
}

/// Counter page state (the GetX controller role): a plain
/// struct holding the counter signal, created by
/// `CounterBinding` and resolved by the page.
pub struct CounterController {
    value: Signal<u32>,
}

impl CounterController {
    pub fn new() -> Self {
        Self {
            value: Signal::new(0),
        }
    }

    /// Handle to the count signal (observe in builds,
    /// update from click callbacks).
    pub fn value(&self) -> Signal<u32> {
        self.value.clone()
    }
}

impl Default for CounterController {
    fn default() -> Self {
        Self::new()
    }
}

/// Counter page copy.
pub struct CounterMeta {
    pub heading: &'static str,
}

/// Page-scoped binding for the counter page.
pub struct CounterBinding;

impl Bindings for CounterBinding {
    fn dependencies(&self, registry: &mut ServiceRegistry) {
        registry.put(CounterMeta {
            heading: "Valor actual",
        });
        registry.put(CounterController::new());
    }
}
