#[path = "src/app.rs"]
mod app;

#[tokio::main]
async fn main() -> Result<(), kairux::AppError> {
    kairux::run_async(app::app()).await
}
