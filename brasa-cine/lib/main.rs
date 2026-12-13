#[path = "src/app.rs"]
mod app;

fn main() -> Result<(), kairux::AppError> {
    // New launch API (M01): framework `App` builder wrapping
    // the application; it resolves `App::config()` and enters
    // the same launch path (including `--ppm`).
    kairux::App::new(app::App::new()).run()
}
