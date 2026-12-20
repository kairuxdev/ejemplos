#[path = "src/app.rs"]
mod app;

fn main() -> std::io::Result<()> {
    let app = kairux::App::new(app::App::new());
    #[cfg(target_os = "linux")]
    let app = match std::env::var("NIVORA_BACKEND").as_deref() {
        Ok("cpu") => app.backend(kairux::BackendPreference::Cpu),
        Ok("gpu") => app.backend(kairux::BackendPreference::Gpu),
        Err(std::env::VarError::NotPresent) => app,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "NIVORA_BACKEND must be cpu or gpu",
            ));
        }
    };
    app.run()
}
