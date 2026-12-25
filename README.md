# kairux-ejemplos

Examples and test bench for Kairux, in its own repository.

> To **see** the examples you do not need to download them: they are
> shown on the [official page](https://kairux.dev) exactly as Kairux
> renders them (and the counter works there as an interactive demo).
> This repo is for anyone who wants to **modify** them or run their
> code locally; to use Kairux in your own apps, just install the CLI
> (`cargo install --git https://github.com/kairuxdev/kairux-cli.git`)
> and scaffold a project with `kairux new`.

Most examples are independent Cargo crates that depend on the
`kairux` library by path (`../../kairux`): the repos live as siblings
(`../kairux`, `../kairux-cli`, this `../kairux-ejemplos`).

| Example | What it shows |
|---|---|
| `nivora/` | A complete app with the declarative API: mission control with `app!` routes, services and page bindings, forms, dialogs, search, saved state, a 3D system map and retained animations. See [Nivora](nivora/README.md). |
| `ajolote/` | A 3D axolotl modeled, painted and animated by code alone: procedural meshes and textures, joints and poses, lights, a camera to drag and a model to tap. Needs Vulkan. See [Ajolote](ajolote/README.md). |
| `proyecto-ejemplo/` | Minimal counter in the Flutter-style format: one `app!` block sets the title, light theme, `initial_route` and `pages` (`routes.rs` route table with `GetPage` entries, a page binding in `bindings.rs` and `Get` navigation); each page is a plain `Scaffold` with `title:` (its built-in `AppBar`), a centered `Card` body and responsive Sumar/Restar/Reiniciar buttons that keep the default cursor. The historical project (no `kairux.toml`), so the CLI does not restrict it by platforms. |
| `widget-gallery/` | The **Widget Gallery**: interactive widget lab. The app (`GalleryApp`) lives in the `kairux` library (`lib/src/gallery/`); this crate is only the desktop launcher. It is also the app the Android host packages by default. |
| `brasa-cine/` | Fictional movie catalog: scrolling list, `AppBar`, its own RGB images (`RgbImage`/`Image` cover), list ↔ detail navigation and tick animations. A project generated with `kairux new` (`android` + `linux` in its `kairux.toml`). |
| `panel-escolar/` | Attendance panel: expandable cards with `Transition`+`reveal` per row. Also generated with `kairux new` (`android` + `linux`). |
| `pruebas/` | Minimal counter generated with `kairux new`, used as the local CLI test bench; not part of the maintained examples. |

```bash
# From this repo's root, each example runs with its manifest
cargo run --manifest-path proyecto-ejemplo/Cargo.toml
cargo run --manifest-path brasa-cine/Cargo.toml
cargo run --release --manifest-path widget-gallery/Cargo.toml
cargo run --release --manifest-path widget-gallery/Cargo.toml -- --ppm gallery-overview.ppm
```

Without a window (export the first frame to PPM):

```bash
cargo run --manifest-path proyecto-ejemplo/Cargo.toml -- --ppm ejemplo.ppm
```

The library documentation, the CLI (`../kairux-cli`) and the
platforms live in the `kairux` repo (`../kairux/README.md`).
