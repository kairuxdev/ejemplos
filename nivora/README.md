# Nivora

Mission control for an interplanetary fleet: an example of a complete
app written with the declarative API of Kairux. The data is invented
and the simulation runs on the device; there is no network.

```sh
kairux run linux     # development: rebuilds and reopens on save
kairux build linux   # release build
```

It needs the `kairux` repository next to this one (`../../kairux`) and
Rust 1.88 or later. It uses features that are not in a published
version of Kairux yet, such as `SpatialView`.

## What it does

| Section | Actions |
|---|---|
| Missions | Filter the fleet, launch, hold, resume and abort missions, read their flight log, and plan new ones with a validated form |
| Worlds | Search the catalog, select a world, monitor it, and turn a 3D map of the system where a tap selects a world |
| Research | Tune a receiver to the band of each world and decode its signal |
| Journal | Write, search, filter and delete entries. Arrivals and decoded signals add their own |

The mission clock runs at one hour per second. The top bar pauses it or
sets 1x, 2x or 4x. Escape or Back returns from a page opened over a
section and closes the dialog.

## Saved data

The state is saved after each change, once per mission day and on exit,
in `$XDG_DATA_HOME/nivora/state.tsv` (`~/.local/share` by default).
`NIVORA_DATA=/path/to/file` chooses another file, and an empty value
keeps everything in memory. A file that cannot be read is left as it is
and that run is not saved. Delete the file to start over.

## Code

| File in `lib/src` | Role |
|---|---|
| `app.rs` | The `app!` declaration and the clock hooks around it |
| `routes.rs`, `bindings.rs` | Route table, navigation, and services of the app and of single pages |
| `model.rs` | Worlds, missions, journal and signals, without widgets |
| `store.rs`, `storage.rs` | Signals, actions, simulation, and the saved file |
| `components.rs` | Theme, page frame and shared pieces |
| `pages/` | One file per page, written with `ui!` |
| `system_map.rs` | 3D scene, and its flat version for the CPU renderer |
| `art.rs` | Planets, icons and instruments painted by hand |

Three patterns worth copying:

- Pages observe signals of the store. What moves on every frame is
  observed inside `ctx.retained`, so a frame rebuilds a few small
  regions and never the page.
- `app!` has no property for periodic work, and Android needs an app
  type called `App`. `App` in `app.rs` holds what `app!` declares and
  adds `tick`, `on_pause` and `on_terminate`.
- Widgets that `ui!` does not know in full, such as `TextField` with a
  controlled error, are built with their builder and placed with
  `view(field) {}`.

## Renderer

`NIVORA_BACKEND=gpu` or `cpu` forces Vulkan or the software renderer.
Without it the framework chooses. The 3D map needs Vulkan; with the CPU
the same scene is drawn as flat discs.

## Tests

```sh
cargo test --release
NIVORA_BACKEND=cpu cargo test --release
cargo test --release animation_cost -- --ignored --nocapture
NIVORA_SHOTS=/some/folder cargo test --release export_pages -- --ignored
```

The tests use the app as a person would: they tap, type, wait for the
arrivals and check what the screen says. The last command writes one
image per page. This version has been run on Linux and on one Android 13 phone.
