//! Page bindings (the GetX `Bindings` role): each binding
//! puts the services of its page with `registry.put(...)`
//! (visible only while that page is the active entry).
//! App-scoped bindings use the same trait via the
//! `initial_binding:` entry of `app!` when an app needs them.

use kairux::prelude::*;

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
