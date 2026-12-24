//! Map of the system: a 3D scene with the worlds on their orbits
//! and the ships on their way.
//!
//! `SpatialView` draws it with Vulkan. The CPU renderer has no 3D,
//! so there the same scene is projected and painted as discs.

use std::sync::{Arc, OnceLock};

use kairux::prelude::*;
use kairux::{
    Affine3D, Brush, Camera, CameraProjection, CustomPaint, MeshData, MeshId, Paint, PaintSink,
    Point, Rect, SpatialLight, SpatialMaterial, SpatialPlacement, SpatialResources, SpatialScene,
    SpatialView, Vec3,
};

use super::components::*;
use super::model::*;
use super::store::Store;

const FIELD_OF_VIEW: f32 = 0.8;
/// Turn and height of the camera at first.
const YAW: f32 = 0.5;
const PITCH: f32 = 0.62;
/// Pixels around a world where a tap still selects it.
const TOUCH: f32 = 26.0;
/// Where missions leave from, next to the star.
const BASE: Vec3 = Vec3::new(0.0, 0.0, 0.8);

#[derive(Clone, Copy)]
struct Body {
    at: Vec3,
    radius: f32,
    color: Color,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    World,
    /// Shines by itself: the star, the ships and the orbits.
    Light,
    Dot,
}

struct Meshes {
    store: Arc<SpatialResources>,
    ball: MeshId,
    dot: MeshId,
}

/// Sent to the GPU once, so they live as long as the app.
fn meshes() -> Option<&'static Meshes> {
    static MESHES: OnceLock<Option<Meshes>> = OnceLock::new();
    MESHES
        .get_or_init(|| {
            let mut store = SpatialResources::new();
            let ball = store.insert(sphere(24, 40)).ok()?;
            let dot = store.insert(sphere(3, 5)).ok()?;
            Some(Meshes {
                store: Arc::new(store),
                ball,
                dot,
            })
        })
        .as_ref()
}

/// Sphere of radius 1, of `rings` bands from pole to pole.
fn sphere(rings: u32, segments: u32) -> MeshData {
    use std::f32::consts::{PI, TAU};
    let mut positions = Vec::new();
    for ring in 0..=rings {
        let (radius, y) = (PI * ring as f32 / rings as f32).sin_cos();
        for segment in 0..=segments {
            let (x, z) = (TAU * segment as f32 / segments as f32).sin_cos();
            positions.push(Vec3::new(radius * x, y, radius * z));
        }
    }
    let row = segments + 1;
    let mut indices = Vec::new();
    for ring in 0..rings {
        for a in (0..segments).map(|segment| ring * row + segment) {
            // The poles have one triangle, not two.
            if ring > 0 {
                indices.extend([a, a + row, a + 1]);
            }
            if ring + 1 < rings {
                indices.extend([a + 1, a + row, a + row + 1]);
            }
        }
    }
    MeshData {
        // On a unit sphere the normal of a point is the point.
        normals: Some(positions.clone()),
        positions,
        indices,
        ..MeshData::default()
    }
}

fn orbit_radius(world: usize) -> f32 {
    1.5 + world as f32 * 0.72
}

/// Position of a world at a mission time in hours.
fn world_position(world: usize, time: f64) -> Vec3 {
    let period = 96.0 + 48.0 * world as f64;
    let turn = (time / period + world as f64 * 0.37).fract() as f32;
    on_orbit(world, turn)
}

fn on_orbit(world: usize, turn: f32) -> Vec3 {
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let radius = orbit_radius(world);
    Vec3::new(radius * cos, 0.0, radius * sin)
}

fn bodies(missions: &[Mission], selected: usize, time: f64) -> Vec<Body> {
    let mut bodies = vec![Body {
        at: Vec3::ZERO,
        radius: 0.5,
        color: Color(255, 226, 160),
        kind: Kind::Light,
    }];
    for (index, world) in WORLDS.iter().enumerate() {
        let dots = 48 + index * 16;
        bodies.extend((0..dots).map(|dot| Body {
            at: on_orbit(index, dot as f32 / dots as f32),
            radius: if index == selected { 0.022 } else { 0.014 },
            color: if index == selected { CYAN } else { LINE },
            kind: Kind::Dot,
        }));
        bodies.push(Body {
            at: world_position(index, time),
            radius: if index == selected { 0.34 } else { 0.25 },
            color: world.tint,
            kind: Kind::World,
        });
    }
    for mission in missions.iter().filter(|m| m.status.is_active()) {
        let way = match mission.status {
            // Smooth between two hours of the clock.
            MissionStatus::EnRoute => {
                (mission.flown as f64 + time.fract()) / mission.total_hours().max(1) as f64
            }
            _ => f64::from(mission.progress()),
        };
        let way = way.min(1.0) as f32;
        let to = world_position(mission.world, time);
        let mix = |a: f32, b: f32| a + (b - a) * way;
        bodies.push(Body {
            // Ships fly above the plane of the orbits.
            at: Vec3::new(
                mix(BASE.x, to.x),
                0.5 * (way * std::f32::consts::PI).sin(),
                mix(BASE.z, to.z),
            ),
            radius: 0.09,
            color: status_color(mission.status),
            kind: Kind::Light,
        });
    }
    bodies
}

fn camera(yaw: f32, pitch: f32) -> Option<Camera> {
    let distance = 12.5;
    let eye = Vec3::new(
        distance * yaw.sin() * pitch.cos(),
        distance * pitch.sin(),
        distance * yaw.cos() * pitch.cos(),
    );
    let projection = CameraProjection::Perspective {
        fov_y_radians: FIELD_OF_VIEW,
    };
    Camera::look_at(eye, Vec3::ZERO, projection, 0.1, 60.0)
}

fn scene(meshes: &Meshes, bodies: &[Body]) -> Option<SpatialScene> {
    let mut scene = SpatialScene::new();
    scene.set_ambient(Color(150, 170, 210), 0.25).ok()?;
    scene
        .add_light(
            SpatialLight::point(Vec3::ZERO, 30.0)
                .color(Color(255, 236, 200))
                .intensity(9.0),
        )
        .ok()?;
    for body in bodies {
        let mesh = if body.kind == Kind::Dot {
            meshes.dot
        } else {
            meshes.ball
        };
        let place = Affine3D::from_translation(body.at).compose(Affine3D::from_scale(Vec3::new(
            body.radius,
            body.radius,
            body.radius,
        )));
        let id = scene.add_instance(&meshes.store, mesh, place, true).ok()?;
        let material = match body.kind {
            Kind::World => SpatialMaterial::new(body.color).roughness(0.7),
            Kind::Light | Kind::Dot => SpatialMaterial::unlit(body.color),
        };
        scene.set_material(id, material);
    }
    Some(scene)
}

/// Where a point of the scene is seen in a view of this size, and
/// the pixels that one unit takes there.
fn project(camera: &Camera, (width, height): (f32, f32), at: Vec3) -> Option<(Point, f32)> {
    let to = at - camera.position();
    let depth = to.dot(camera.forward());
    if depth < camera.near() {
        return None;
    }
    let scale = height / (2.0 * (FIELD_OF_VIEW / 2.0).tan()) / depth;
    let seen = Point::new(
        width / 2.0 + to.dot(camera.right()) * scale,
        height / 2.0 - to.dot(camera.up()) * scale,
    );
    Some((seen, scale))
}

/// World whose drawing is nearest to a point of the view.
fn world_at(size: (f32, f32), camera: &Camera, point: Point, time: f64) -> Option<usize> {
    (0..WORLDS.len())
        .filter_map(|world| {
            let (at, _) = project(camera, size, world_position(world, time))?;
            let distance = (at.x - point.x).hypot(at.y - point.y);
            (distance <= TOUCH).then_some((world, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(world, _)| world)
}

pub fn system_map(ctx: &mut BuildContext, store: &Arc<Store>) -> View {
    let store = store.clone();
    let yaw = ctx.signal(&WidgetKey::new("nivora-map", "yaw"), || YAW);
    let pitch = ctx.signal(&WidgetKey::new("nivora-map", "pitch"), || PITCH);
    let placement = ctx
        .state(
            &WidgetKey::new("nivora-map", "placement"),
            SpatialPlacement::new,
        )
        .clone();
    ctx.retained("system-map", move |ctx| {
        let metrics = Metrics::of(ctx);
        let width = if metrics.compact {
            metrics.width
        } else {
            metrics.width * 62 / 100
        };
        let height = (width * 3 / 5).clamp(220, 460);
        // Without motion the map steps with the hours.
        let time = if store.reduced_motion() {
            ctx.observe(&store.hour) as f64
        } else {
            ctx.observe(&store.time)
        };
        let selected = ctx.observe(&store.world);
        let bodies = bodies(&ctx.observe(&store.missions), selected, time);
        let camera = camera(ctx.observe(&yaw), ctx.observe(&pitch));
        let (Some(camera), Some(meshes)) = (camera, meshes()) else {
            return paragraph("The map is not available.");
        };
        // The view also tells where a tap lands, with any renderer.
        let (scene, flat) = if ctx.diagnostics().backend.starts_with("gpu") {
            (scene(meshes, &bodies).unwrap_or_default(), None)
        } else {
            let painter = FlatMap {
                bodies,
                camera: camera.clone(),
                width,
                height,
            };
            (SpatialScene::new(), Some(paint(painter)))
        };
        let space = SpatialView::new(meshes.store.clone(), scene, camera.clone())
            .size(width, height)
            .placement(&placement)
            .semantics_label("Map of the system")
            .build();
        let map = ui! {
            Stack {
                background: PANEL
                rounded: 16
                for painting in flat.into_iter() { view(painting) {} }
                view(space) {}
            }
        };
        let (yaw, pitch) = (yaw.clone(), pitch.clone());
        let (store, placement) = (store.clone(), placement.clone());
        let map = ui!(ctx; GestureDetector {
            key: WidgetKey::new("nivora-map", "gesture")
            on_tap: move |event| {
                let world = placement
                    .viewport()
                    .zip(placement.local_point(event.position))
                    .and_then(|(viewport, point)| {
                        let size = (viewport.rect.width, viewport.rect.height);
                        world_at(size, &camera, point, time)
                    });
                if let Some(world) = world {
                    store.select_world(world);
                }
            }
            on_pan_update: move |event| {
                yaw.set((yaw.get() - event.delta.0 * 0.008).rem_euclid(std::f32::consts::TAU));
                pitch.set((pitch.get() + event.delta.1 * 0.008).clamp(0.12, 1.45));
            }
            view(map) {}
        });
        ui! {
            Column {
                spacing: 10
                view(map) {}
                small("Tap a world to select it. Drag to turn the map.") {}
            }
        }
    })
}

/// The scene as discs, from the farthest to the nearest.
struct FlatMap {
    bodies: Vec<Body>,
    camera: Camera,
    width: usize,
    height: usize,
}

impl CustomPaint for FlatMap {
    fn measure(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let size = (self.width as f32, self.height as f32);
        let mut discs: Vec<(Point, f32, &Body)> = self
            .bodies
            .iter()
            .filter_map(|body| {
                let (at, scale) = project(&self.camera, size, body.at)?;
                Some((at, scale, body))
            })
            .collect();
        // The orbits go below. Of the rest, the farther ones do, and
        // those have the smaller scale.
        discs.sort_by(|(_, a, body), (_, b, other)| {
            let over = |body: &Body| body.kind != Kind::Dot;
            over(body).cmp(&over(other)).then(a.total_cmp(b))
        });
        canvas.save();
        canvas.clip_rect(Rect::new(0.0, 0.0, size.0, size.1));
        for (at, scale, body) in discs {
            let paint = Paint {
                brush: Brush::Solid(body.color),
                ..Paint::default()
            };
            canvas.draw_circle(at, (body.radius * scale).max(0.6), &paint);
        }
        canvas.restore();
    }
}

/// Where the map draws a world before anybody turns it.
#[cfg(test)]
pub fn seen_at(size: (f32, f32), world: usize, time: f64) -> Option<Point> {
    let camera = camera(YAW, PITCH)?;
    project(&camera, size, world_position(world, time)).map(|(at, _)| at)
}
