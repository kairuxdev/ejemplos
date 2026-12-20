# Nivora

A Kairux 0.0.4 planetary dashboard with simulated telemetry. Run from this directory on Linux with Rust 1.88 or later and Git. The first build fetches the SDK revision pinned in Cargo.lock.

```sh
cargo run --release --locked
```

Missions shows the overview. Worlds offers direct selection of Kepler, Helios and Lyra, or Next world to cycle through them. Research shows the signal and trajectory instruments. Journal shows field notes for the selected world. Switching tabs returns the content to the top and preserves the selected world, playback and speed. Selecting the current tab also returns to the top. Pause freezes the orbit, telemetry and countdown. The speed control cycles through 1×, 2× and 4×. Scroll down on narrow or short windows to see more content.

## Implementation

- lib/main.rs starts the native app.
- lib/src/app.rs connects the simulation clock to signals, controls, layout and scrolling.
- lib/src/art.rs draws the planet, instruments and icons with Kairux. Each world keeps one 700 × 640 RGB background in memory. The satellite moves in a separate layer.
- lib/src/tests.rs exercises input, scrolling, reduced motion and frame timing.

## Reproduce

```sh
cargo test --release --locked
cargo test --release --locked animation_cost -- --ignored --nocapture
cargo test --release --locked export_preview -- --ignored
```

The benchmark injects 60 ticks per simulated second, warms up for 30 ticks and measures 300 more. It excludes native presentation. The PPM is a single frame. Android is listed in the project configuration but this example has been verified on Linux.

The desktop host supplies the surface and density before the first build. Nivora reads the logical space with `ctx.viewport()` and keeps the simulation state when the surface changes. No desktop configuration file is required. The offscreen fixtures use 1360 × 840 for repeatability. The base layer sets a compact minimum of 320 × 180 so the Linux window manager can resize below the initial layout width.

### Linux rendering backend

Run `NIVORA_BACKEND=gpu cargo run --release` for Vulkan or
`NIVORA_BACKEND=cpu cargo run --release` for the software renderer.
Both commands use the same dashboard and window configuration.
Leaving the variable unset uses the framework's automatic backend selection.
