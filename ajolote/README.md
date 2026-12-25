# Ajolote

A 3D axolotl, the mascot of Kairux, to turn, touch and dress in other
colors. It is a trial of the 3D engine: the shapes, the pictures on
them and the movement are code of this project, drawn by Kairux. There
are no model files, image files or other libraries.

```sh
cargo run --release
cargo run --release -- --ppm ajolote.ppm   # the first frame, without a window
```

It needs the `kairux` repository next to this one (`../../kairux`),
Rust 1.88 or later and a graphics card with Vulkan. Without one, it
shows a notice: the CPU renderer does not draw 3D. It uses features
that are not in a published version of Kairux yet: `SpatialView` with
textures, poses and shadows.

Drag to turn it and tap it to make it jump. The buttons change its
colors, make it jump or wave a hand, pause it and move the camera.
With reduced motion it starts paused.

## Code

| File in `lib/src` | Role |
|---|---|
| `sculpt.rs` | Tools to model: distance functions turned into triangles, tubes, sheets and balls |
| `skin.rs` | The four sets of colors and the crab, painted as textures |
| `rig.rs` | The joints, which ones each vertex follows, and the pose of each moment |
| `axolotl.rs` | The parts, their materials, the lights and the scene |
| `app.rs` | The window: camera, gestures, buttons and clock |

The body, the legs and the tail are one mesh with 31 joints; the fin
follows the same pose. The six gills are one mesh of 6 joints drawn
with six poses. The GPU gets the meshes once and only the poses change.

## How it gets around the limits of the engine

| Kairux does not have | Here |
|---|---|
| Transparency | The fin is opaque, with pale edges |
| Colors by vertex | Each vertex points to its place in a chart of skin colors |

## Tests

```sh
cargo test
cargo test -- --ignored pictures                      # writes target/*.ppm
cargo test --release -- --ignored --nocapture times   # time of a frame
```
