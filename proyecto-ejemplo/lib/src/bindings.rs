//! App-scoped bindings (the `initialBinding` role): shared
//! services registered once before the first build through
//! the `services:` entry of `app!`.
//!
//! Pages resolve services with `ctx.service::<T>()`;
//! `BuildContext::with_service` shadows one for a subtree
//! (page-scoped bindings live in the page builders under
//! `routes.rs`).

use std::sync::Arc;

use kairux::prelude::*;

/// Shared app metadata. Resolved by pages instead of
/// hardcoding literals, with a literal fallback when the
/// service is absent (context-free previews).
pub struct AppMeta {
    pub bar_title: &'static str,
}

impl AppMeta {
    pub fn bar_title(&self) -> &'static str {
        self.bar_title
    }
}

/// Registration entry point named by `services:` in `app!`.
pub fn register(registry: &mut ServiceRegistry) {
    registry.provide(Arc::new(AppMeta {
        bar_title: "Contador",
    }));
}
