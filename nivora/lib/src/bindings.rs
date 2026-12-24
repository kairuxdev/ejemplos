//! Services of the app and of single pages.

use std::sync::Arc;

use kairux::prelude::*;

use super::store::Store;

/// App services: the store, shared by every page.
pub struct AppBindings(pub Arc<Store>);

impl Bindings for AppBindings {
    fn dependencies(&self, registry: &mut ServiceRegistry) {
        registry.provide(self.0.clone());
    }
}

/// The store of the running app. Previews without services get a
/// store of their own.
pub fn store(ctx: &BuildContext) -> Arc<Store> {
    ctx.service::<Store>()
        .unwrap_or_else(|| Arc::new(Store::in_memory()))
}

/// Mission being planned. It lives as long as the plan page is open.
pub struct PlanDraft {
    /// `None` follows the world selected in the app.
    pub world: Signal<Option<usize>>,
    /// The user tried to approve it: show what is missing.
    pub checked: Signal<bool>,
}

impl Default for PlanDraft {
    fn default() -> Self {
        Self {
            world: Signal::new(None),
            checked: Signal::new(false),
        }
    }
}

pub struct PlanBinding;

impl Bindings for PlanBinding {
    fn dependencies(&self, registry: &mut ServiceRegistry) {
        registry.put(PlanDraft::default());
    }
}

/// State of the journal page.
pub struct JournalView {
    pub writing: Signal<bool>,
    pub checked: Signal<bool>,
    /// `None` shows the entries of every world.
    pub world: Signal<Option<usize>>,
}

impl Default for JournalView {
    fn default() -> Self {
        Self {
            writing: Signal::new(false),
            checked: Signal::new(false),
            world: Signal::new(None),
        }
    }
}

pub struct JournalBinding;

impl Bindings for JournalBinding {
    fn dependencies(&self, registry: &mut ServiceRegistry) {
        registry.put(JournalView::default());
    }
}
