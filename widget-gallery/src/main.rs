//! Kairux Widget Gallery — laboratorio de pruebas interactivo.
//!
//! Ejecutar en Linux (ventana propia), desde este crate o desde la
//! raíz de este repo de ejemplos:
//!   cargo run --release --manifest-path widget-gallery/Cargo.toml
//! Exportar la pantalla principal como PPM:
//!   cargo run --release --manifest-path widget-gallery/Cargo.toml -- --ppm gallery-overview.ppm
//!
//! La misma `GalleryApp` (en la librería `kairux`) corre en Android:
//! una sola implementación compartida.

fn main() -> std::io::Result<()> {
    kairux::run_app(kairux::gallery::GalleryApp::new())
}
