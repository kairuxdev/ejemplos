//! Dashboard pilot library target: re-exports the
//! application implemented in `app.rs` (also compiled
//! into the binary via `main.rs`) for integration tests.

#[path = "app.rs"]
pub mod app;

pub use app::App;
