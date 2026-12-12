# kairux-ejemplos

Ejemplos y banco de pruebas de Kairux, en su propio repositorio.

> Para **ver** los ejemplos no hace falta descargarlos: se muestran en
> la [página oficial](https://kairux.dev) tal como los renderiza el
> propio Kairux (y el contador funciona ahí como demo interactiva).
> Este repo es para quien quiera **modificarlos** o ejecutar su código
> en local; para usar Kairux en tus propias apps basta instalar el CLI
> (`cargo install --git https://github.com/kairuxdev/kairux-cli.git`)
> y crear un proyecto con `kairux new`.
Cada subdirectorio es un crate Cargo independiente que depende de la
librería `kairux` por path (`../../kairux`): los repos viven como
hermanos (`../kairux`, `../kairux-cli`, este `../kairux-ejemplos`).

| Ejemplo | Qué muestra |
|---|---|
| `proyecto-ejemplo/` | Contador mínimo: `MaterialApp`, `Scaffold`, `AppBar`, `Center`, tarjeta con estado `State<u32>`, botones sumar/restar/reiniciar. Es el proyecto histórico (sin `kairux.toml`), así que el CLI no lo restringe por plataformas. |
| `widget-gallery/` | La **Widget Gallery**: laboratorio interactivo de widgets. La app (`GalleryApp`) vive en la librería `kairux` (`lib/src/gallery/`); este crate es solo el lanzador de escritorio. Es también la app que empaqueta el host Android por defecto. |
| `brasa-cine/` | Catálogo ficticio de cine: lista con scroll, `AppBar`, imágenes RGB propias (`RgbImage`/`Image` en cubrimiento), navegación lista↔ficha y animaciones por ticks. Proyecto generado con `kairux new` (`android` + `linux` en su `kairux.toml`). |
| `panel-escolar/` | Panel de asistencia: tarjetas expandibles con `Transition`+`reveal` por fila. También generado con `kairux new` (`android` + `linux`). |
| `pruebas/` | Contador mínimo generado con `kairux new`, usado como banco de pruebas local del CLI; no forma parte de los ejemplos mantenidos. |

```bash
# Desde la raíz de este repo, cada ejemplo se ejecuta con su manifest
cargo run --manifest-path proyecto-ejemplo/Cargo.toml
cargo run --manifest-path brasa-cine/Cargo.toml
cargo run --release --manifest-path widget-gallery/Cargo.toml
cargo run --release --manifest-path widget-gallery/Cargo.toml -- --ppm gallery-overview.ppm
```

Sin ventana (exportar la primera vista a PPM):

```bash
cargo run --manifest-path proyecto-ejemplo/Cargo.toml -- --ppm ejemplo.ppm
```

La documentación de la librería, el CLI (`../kairux-cli`) y las
plataformas está en el repo `kairux` (`../kairux/README.md`).
