//! The axolotl: its parts, its colors and its surroundings.
//!
//! y is up, the head looks to +z and the ground is at y = 0. The
//! head and the gills have places of their own, which the scene
//! brings to the body.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use kairux::{
    Affine3D, Color, MeshData, MeshId, SceneError, SpatialLight, SpatialMaterial, SpatialResources,
    SpatialScene, TextureId, Vec3,
};

use super::rig::{self, FRONT, HIND, Leg, Moment, Rig, TAIL_END, turn};
use super::sculpt::*;
use super::skin::{self, SKINS};

/// Size of the cubes that find the shape of the body.
const CELL: f32 = 0.027;
const HEAD: Vec3 = v(0.0, 1.78, 1.1);
/// From the place of the head to the body.
const HEAD_MOVE: Vec3 = v(0.0, -0.24, -0.16);

// ---------- shapes ----------

fn torso(p: Vec3) -> f32 {
    let back = limb(p, v(0.0, 0.72, 0.3), v(0.0, 0.47, -0.85), (0.41, 0.4));
    let belly = ellipsoid(p, v(0.0, 0.42, -0.3), v(0.52, 0.36, 0.8));
    let neck = limb(p, v(0.0, 0.72, 0.3), v(0.0, 1.2, 0.58), (0.4, 0.34));
    // The tail is part of the same skin.
    let rump = limb(p, v(0.0, 0.45, -0.8), v(0.0, 0.42, -2.3), (0.38, 0.2));
    let tail = limb(p, v(0.0, 0.42, -2.3), v(0.0, 0.42, -3.95), (0.2, 0.035));
    let trunk = join(join(join(back, belly, 0.2), neck, 0.2), rump, 0.25);
    join(trunk, tail, 0.05)
}

fn body(p: Vec3) -> f32 {
    // Both sides are equal.
    let p = v(p.x.abs(), p.y, p.z);
    let leg = |leg: Leg| {
        let ([hip, knee, ankle], radius) = (leg.joints, leg.radius);
        let upper = limb(p, hip, knee, (radius[0], radius[1]));
        let lower = limb(p, knee, ankle, (radius[1], radius[2]));
        let (sin, cos) = leg.outside.sin_cos();
        let palm_at = v(ankle.x + 0.07 * sin, 0.075, ankle.z + 0.07 * cos);
        let palm = ellipsoid(p, palm_at, v(0.15, 0.07, 0.15));
        let mut foot = join(join(upper, lower, 0.08), palm, 0.12);
        for toe in 0..4 {
            let turn = leg.outside + (toe as f32 - 1.5) * 0.46;
            let tip = palm_at + v(turn.sin(), -0.1, turn.cos()) * 0.33;
            foot = join(foot, limb(p, palm_at, tip, (0.055, 0.042)), 0.05);
        }
        foot
    };
    join(join(torso(p), leg(FRONT), 0.14), leg(HIND), 0.14)
}

fn head(p: Vec3) -> f32 {
    let p = v(p.x.abs(), p.y, p.z);
    let skull = ellipsoid(p, HEAD, v(0.84, 0.58, 0.7));
    let snout = ellipsoid(p, v(0.0, 1.6, 1.42), v(0.72, 0.38, 0.56));
    let cheek = ellipsoid(p, v(0.42, 1.58, 1.2), v(0.4, 0.34, 0.45));
    let throat = limb(p, v(0.0, 1.5, 0.95), v(0.0, 1.2, 0.72), (0.4, 0.31));
    join(join(join(skull, snout, 0.25), cheek, 0.2), throat, 0.2)
}

/// The fin: along the back to the tip of the tail, and under it.
fn fins(rig: &Rig) -> Surface {
    let mut made = Surface::default();
    for (start, side, tall) in [(0.02, 1.0, 0.36), (-1.45, -1.0, 0.27)] {
        let sheet = Surface::sheet(110, 8, |t, out| {
            // Past the tip of the tail.
            let z = start + (TAIL_END - 0.12 - start) * t;
            let middle = v(0.0, 0.42, z);
            let skin = seen(&torso, middle + v(0.0, side * 1.5, 0.0), middle);
            let base = if torso(middle) < 0.0 {
                skin.y
            } else {
                middle.y
            };
            // Low over the back and high in the middle of the tail.
            let grow = skin::smooth(0.0, 0.62, t).max(0.35 * skin::smooth(0.0, 0.12, t));
            let end = (1.0 - ((t - 0.72) / 0.28).max(0.0).powi(2)).max(0.0).sqrt();
            let ripple = 1.0 + 0.1 * (z * 11.0).sin() + 0.05 * (z * 23.0).sin();
            let fold = 0.07 * out * out * grow * end * (z * 9.0 + side).sin();
            v(
                fold,
                base + side * (out * tall * grow * end * ripple - 0.03),
                z,
            )
        });
        made.add(sheet);
    }
    let points = made.points.clone();
    made.following(|i| rig.follow_spine(points[i]))
}

/// Middle line of a gill, which grows along +x and bends up.
fn gill_line(steps: usize) -> Vec<Vec3> {
    curve(
        v(-0.12, 0.0, 0.0),
        v(0.66, -0.12, 0.0),
        v(1.0, 0.52, -0.05),
        steps,
    )
}

/// A gill: stem and branches.
fn gill(rig: &Rig) -> (Surface, Surface) {
    let path = gill_line(28);
    let stem = Surface::tube(&path, |t| 0.15 * (1.0 - t).powf(0.75) + 0.012, 14);
    let along: Vec<f32> = stem.uv.iter().map(|uv| uv[1]).collect();
    let stem = stem.following(|i| rig.follow_gill(along[i]));
    let mut branches = Surface::default();
    let count = 44;
    for i in 0..count {
        for (side, layer) in [(1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (-1.0, 1.0)] {
            let seed = (i * 4) as u32 + (side > 0.0) as u32 * 2 + (layer > 0.0) as u32;
            let t = 0.16 + 0.84 * (i as f32 + 0.5 * chance(seed)) / count as f32;
            let place = t * (path.len() - 2) as f32;
            let from = path[place as usize].lerp(path[place as usize + 1], place.fract());
            let along = unit(path[place as usize + 1] - path[place as usize]);
            let across = v(-along.y, along.x, 0.0) * side;
            let long = 0.43 * (PI * (0.17 + 0.66 * t)).sin().powf(0.7);
            let long = long * (0.82 + 0.36 * chance(seed + 500));
            let depth = v(0.0, 0.0, layer * (0.05 + 0.12 * chance(seed + 900)));
            // They curl at the end, like feathers.
            let middle = from + (across * 0.75 + along * 0.1) * long + depth;
            let tip = from + (across * 0.62 + along * 0.98) * long + depth * 1.6;
            let line = curve(from, middle, tip, 7);
            let width = 0.03 + 0.01 * chance(seed + 1300);
            let branch = Surface::tube(
                &line,
                |t| width * (1.0 - t * t) * (0.7 + 0.9 * t) + 0.002,
                5,
            );
            branches.add(branch.following(|_| rig.follow_gill(t)));
        }
    }
    (stem, branches)
}

/// Bandana: roll around the neck and knot, and cloth over the
/// chest.
fn bandana() -> (Surface, Surface) {
    // Tilted like the neck.
    let ring = |turn: f32| {
        let (sin, cos) = turn.sin_cos();
        v(sin * 0.42, 1.0 - cos * 0.12, 0.47 + cos * 0.4)
    };
    // It starts and ends under the knot.
    let around: Vec<Vec3> = (0..=48).map(|i| ring(PI + TAU * i as f32 / 48.0)).collect();
    let mut plain = Surface::shaped_tube(
        &around,
        |t, turn| 0.105 + 0.014 * (turn * 3.0 + t * 25.0).sin(),
        14,
    );
    let knot = v(0.0, 1.14, 0.0);
    for side in [1.0f32, -1.0] {
        plain.add(Surface::sheet(8, 12, |u, w| {
            let wide = 0.045 + 0.13 * (PI * (0.08 + 0.8 * w)).sin();
            let across = (u - 0.5) * 2.0 * wide;
            knot + v(
                side * (0.04 + 0.42 * w) + across * 0.35,
                0.05 + 0.2 * (PI * w * 0.75).sin() - 0.16 * w * w + across,
                -0.06 - 0.12 * w + 0.035 * (u * 9.0 + w * 4.0).sin(),
            )
        }));
    }
    let mut ball = Surface::ball(10, 14);
    for point in &mut ball.points {
        *point = v(point.x * 0.1, point.y * 0.115, point.z * 0.09);
    }
    plain.add(ball.moved(&move_to(knot + v(0.0, 0.02, -0.04))));

    let cloth = Surface::sheet(24, 24, |u, w| {
        // The tip hangs; its sides close towards it.
        let turn = (u - 0.5) * 2.3 * (1.0 - w);
        let height = 0.97 - 0.66 * w - 0.04 * (1.0 - w) * (1.0 - turn.cos());
        let axis = v(0.0, height, 0.2);
        let far = axis + v(turn.sin(), 0.0, turn.cos()) * 1.6;
        let fold = 0.012 * (u * 22.0).sin() * (1.0 - w);
        // It falls straight where the chest goes in.
        let loose = |p: Vec3| {
            let chest = limb(p, v(0.0, 1.0, 0.47), v(0.0, 0.3, 0.44), (0.36, 0.3));
            join(torso(p), chest, 0.2) - 0.05 - fold
        };
        seen(&loose, far, axis)
    });
    (plain, cloth)
}

/// Dark line over an eye that looks to +z, with its lash.
fn eyelid() -> Surface {
    let line: Vec<Vec3> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            let turn = -0.25 + (PI + 0.32) * t;
            // Over the ball, a bit in front of its middle.
            let (up, aside) = (turn.sin(), turn.cos());
            let lash = 0.05 * skin::smooth(0.16, 0.0, t);
            v(
                aside * (0.182 + lash),
                up * 0.182 + lash * 0.5,
                0.112 - 0.05 * lash,
            )
        })
        .collect();
    Surface::tube(
        &line,
        |t| 0.021 * (PI * t.max(0.08)).sin().max(0.0).powf(0.6) + 0.003,
        8,
    )
}

fn mouth() -> Surface {
    let line: Vec<Vec3> = (0..=40)
        .map(|i| {
            let x = (i as f32 / 40.0 - 0.5) * 1.06;
            let part = x / 0.53;
            // A smile with a small bow in the middle.
            let y = 1.47 + 0.12 * part.powi(4) + 0.025 * (-part * part * 18.0).exp();
            seen(&head, v(x, y, 2.6), v(x * 0.8, y, 1.0))
        })
        .collect();
    Surface::tube(&line, |t| 0.017 * (PI * t).sin().max(0.0).sqrt() + 0.004, 8)
}

/// Rock with flat faces, and the cracks where lava shows.
fn rock() -> (MeshData, Surface) {
    let (rings, sides) = (15u32, 24u32);
    let mut points = Vec::new();
    for ring in 0..=rings {
        let (wide, y) = (PI * ring as f32 / rings as f32).sin_cos();
        for side in 0..sides {
            let turn = TAU * (side as f32 + 0.5 * (ring % 2) as f32) / sides as f32;
            // The first and the last ring are a single point.
            let seed = if wide < 1e-3 {
                ring
            } else {
                ring * sides + side
            };
            let size = 0.9 + 0.2 * chance(seed + 7000);
            let p = v(
                2.7 * wide * turn.sin() * size,
                1.75 * y * size - 1.4,
                2.6 * wide * turn.cos() * size + 0.2,
            );
            // Nearly flat where the feet are.
            let top = -0.012 - 0.03 * chance(seed);
            points.push(v(p.x, p.y.min(top), p.z));
        }
    }
    let mut indices = Vec::new();
    for ring in 0..rings {
        for side in 0..sides {
            let next = (side + 1) % sides;
            let (a, b) = (ring * sides + side, ring * sides + next);
            let (c, d) = (a + sides, b + sides);
            if ring % 2 == 0 {
                indices.extend([a, c, b, b, c, d]);
            } else {
                indices.extend([a, c, d, a, d, b]);
            }
        }
    }
    // Those that touch an end twice have no area.
    let indices: Vec<u32> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| points[i as usize]);
            (b - a).cross(c - a).length() > 1e-5
        })
        .flatten()
        .copied()
        .collect();
    // The point of the rock in a direction from its middle.
    let middle = v(0.0, -1.4, 0.2);
    let on_rock = |direction: Vec3| {
        indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| points[i as usize] - middle);
                let normal = (b - a).cross(c - a);
                let distance = normal.dot(a) / normal.dot(direction);
                let p = direction * distance;
                let inside = [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|(from, to)| (*to - *from).cross(p - *from).dot(normal) >= -1e-5);
                (distance > 0.0 && inside).then_some(distance)
            })
            .fold(0.0, f32::max)
    };
    let mut cracks = Surface::default();
    // Start, end (turn and height) and seed of each crack.
    let lines = [
        ((-0.55, 0.62), (0.25, 0.18), 1),
        ((-0.1, 0.37), (-0.45, 0.02), 2),
        ((0.5, 0.55), (1.25, 0.2), 3),
        ((0.85, 0.42), (0.7, -0.05), 4),
        ((-1.0, 0.5), (-1.7, 0.1), 5),
        ((2.3, 0.6), (3.2, 0.1), 6),
        ((-2.2, 0.55), (-2.9, 0.15), 7),
    ];
    for ((turn, height), (last_turn, last_height), seed) in lines {
        let line: Vec<Vec3> = (0..=60)
            .map(|i| {
                let t = i as f32 / 60.0;
                let zigzag = |n: u32| {
                    let place = t * 7.0;
                    let at = |k: u32| chance(seed * 100 + n * 10 + k) - 0.5;
                    let k = place as u32;
                    at(k) + (at(k + 1) - at(k)) * place.fract()
                };
                let turn = turn + (last_turn - turn) * t + 0.2 * zigzag(0);
                let height = height + (last_height - height) * t + 0.14 * zigzag(1);
                let wide = (1.0 - height * height).max(0.0).sqrt();
                let direction = v(turn.sin() * wide, height, turn.cos() * wide);
                middle + direction * on_rock(direction)
            })
            .collect();
        cracks.add(Surface::tube(
            &line,
            |t| 0.03 * (PI * t).sin().max(0.0).sqrt() + 0.002,
            6,
        ));
    }
    let mesh = MeshData {
        tex_coords: None,
        // Without normals each face is flat.
        positions: points,
        indices,
        ..MeshData::default()
    };
    (mesh, cracks)
}

/// Leaves around the origin.
fn plant() -> Surface {
    let mut made = Surface::default();
    for leaf in 0..7u32 {
        let turn = TAU * leaf as f32 / 7.0 + chance(leaf + 40);
        let tall = 0.65 + 0.45 * chance(leaf + 60);
        let away = 0.3 + 0.4 * chance(leaf + 80);
        let (sin, cos) = turn.sin_cos();
        made.add(Surface::sheet(6, 14, |u, w| {
            let wide = 0.15 * (PI * w.powf(0.75)).sin().max(0.0);
            let x = (u - 0.5) * 2.0;
            let out = away * w * w + 0.05;
            let up = tall * (w - 0.3 * w * w) + x.abs() * wide * 0.35;
            v(
                sin * out + cos * x * wide,
                up - 0.05,
                cos * out - sin * x * wide,
            )
        }));
    }
    made
}

// ---------- spots ----------

struct Spot {
    at: Vec3,
    radius: f32,
    /// -1 pale, 1 bright.
    kind: f32,
}

/// Chooses spots over the vertices of a surface, apart from each
/// other.
fn scatter(
    surface: &Surface,
    count: usize,
    seed: u32,
    allowed: impl Fn(Vec3, Vec3) -> bool,
) -> Vec<Spot> {
    let mut spots: Vec<Spot> = Vec::new();
    for i in 0..count as u32 * 12 {
        if spots.len() == count {
            break;
        }
        let pick = (chance(seed + i) * surface.points.len() as f32) as usize;
        let (at, normal) = (surface.points[pick], surface.normals[pick]);
        let radius = 0.02 + 0.032 * chance(seed + i + 50_000).powi(2);
        let free = spots
            .iter()
            .all(|spot| spot.at.distance_to(at) > spot.radius + radius + 0.075);
        if free && allowed(at, normal) {
            let kind = if chance(seed + i + 90_000) < 0.42 {
                -1.0
            } else {
                1.0
            };
            spots.push(Spot { at, radius, kind });
        }
    }
    spots
}

/// Places a surface in the chart of the skin.
fn paint(surface: &mut Surface, spots: &[Spot], tone: impl Fn(Vec3, Vec3) -> f32) {
    // As wide as the mesh needs to keep the spots round.
    let fade = 0.034;
    for (i, uv) in surface.uv.iter_mut().enumerate() {
        let (p, normal) = (surface.points[i], surface.normals[i]);
        let mut spot = 0.0f32;
        for s in spots {
            let part = 0.5 + (s.radius - s.at.distance_to(p)) / (2.0 * fade);
            if part.clamp(0.0, 1.0) > spot.abs() {
                spot = part.min(1.0) * s.kind;
            }
        }
        *uv = skin::chart(tone(p, normal), spot);
    }
}

// ---------- model ----------

struct Maps {
    body: TextureId,
    gills: TextureId,
    stem: TextureId,
    fin: TextureId,
    eye: TextureId,
}

/// Everything that is sent to the GPU, once. The poses are all
/// that changes with the movement.
pub struct Model {
    pub store: Arc<SpatialResources>,
    rig: Rig,
    body: MeshId,
    fins: MeshId,
    head: MeshId,
    gill: [MeshId; 2],
    scarf: [MeshId; 2],
    mouth: MeshId,
    ball: MeshId,
    eyelid: MeshId,
    rock: MeshId,
    cracks: MeshId,
    plant: MeshId,
    skins: Vec<Maps>,
    bandana: TextureId,
    /// Middle of the right eye and right nostril.
    eye: Vec3,
    nose: Vec3,
}

impl Model {
    pub fn new() -> Result<Self, SceneError> {
        let rig = Rig::new(&gill_line(5))?;
        let mut store = SpatialResources::new();

        // The slowest parts, at the same time.
        let (mut body_surface, mut head_surface) = std::thread::scope(|scope| {
            let body = scope.spawn(|| {
                Surface::of_shape(&body, v(-1.25, -0.06, -4.15), v(1.25, 1.7, 1.2), CELL)
            });
            let head = scope
                .spawn(|| Surface::of_shape(&head, v(-1.0, 0.8, 0.2), v(1.0, 2.5, 2.15), CELL));
            let made = "the shapes have no way to fail";
            (body.join().expect(made), head.join().expect(made))
        });
        let spots = scatter(&body_surface, 420, 1, |p, n| n.y > -0.2 && p.y > 0.2);
        paint(&mut body_surface, &spots, |p, n| {
            0.55 * skin::smooth(0.15, 0.95, p.y) + 0.45 * skin::smooth(-0.5, 0.9, n.y)
        });
        let points = body_surface.points.clone();
        let body_surface = body_surface.following(|i| rig.follow_body(points[i], torso(points[i])));
        // The face stays clear.
        let spots = scatter(&head_surface, 150, 7_000, |p, n| {
            n.y > -0.1 && (p.y > 1.95 || p.z < 1.25)
        });
        paint(&mut head_surface, &spots, |p, n| {
            let face = skin::smooth(1.15, 1.75, p.z);
            0.5 * skin::smooth(1.45, 2.25, p.y) + 0.5 * skin::smooth(-0.2, 1.0, n.y) - 0.3 * face
        });

        let (stem, branches) = gill(&rig);
        let (roll, cloth) = bandana();
        let (rock, cracks) = rock();
        let mut skins = Vec::with_capacity(SKINS.len());
        for skin in &SKINS {
            skins.push(Maps {
                body: store.insert_texture(skin.body())?,
                gills: store.insert_texture(skin.gills())?,
                stem: store.insert_texture(skin.stem())?,
                fin: store.insert_texture(skin.fin())?,
                eye: store.insert_texture(skin.eye())?,
            });
        }
        let look = HEAD + v(0.62, 0.02, 0.8) * 3.0;
        let eye = seen(&head, look, HEAD) - unit(look - HEAD) * 0.12;
        Ok(Self {
            body: store.insert(body_surface.mesh())?,
            fins: store.insert(fins(&rig).mesh())?,
            head: store.insert(head_surface.mesh())?,
            gill: [store.insert(stem.mesh())?, store.insert(branches.mesh())?],
            scarf: [store.insert(roll.mesh())?, store.insert(cloth.mesh())?],
            mouth: store.insert(mouth().mesh())?,
            ball: store.insert(Surface::ball(20, 32).mesh())?,
            eyelid: store.insert(eyelid().mesh())?,
            rock: store.insert(rock)?,
            cracks: store.insert(cracks.mesh())?,
            plant: store.insert(plant().mesh())?,
            skins,
            bandana: store.insert_texture(skin::bandana())?,
            eye,
            nose: seen(&head, v(0.13, 1.72, 3.0), v(0.1, 1.68, 1.0)),
            rig,
            store: Arc::new(store),
        })
    }

    /// The scene of a moment, with one of the `SKINS`.
    pub fn scene(&self, skin: usize, moment: Moment) -> Result<SpatialScene, SceneError> {
        let maps = &self.skins[skin % self.skins.len()];
        let time = moment.time;
        let mut scene = SpatialScene::new();
        lights(&mut scene, time)?;
        let mut put = |mesh, place: Affine3D, material, pose: Option<&Arc<[Affine3D]>>| {
            let id = scene.add_instance(&self.store, mesh, place, true)?;
            scene.set_material(id, material);
            match pose {
                Some(pose) => scene.set_pose(&self.store, id, pose.clone()),
                None => Ok(()),
            }
        };
        let white = SpatialMaterial::new(Color(255, 255, 255));
        let (lift, squash) = moment.jump.map_or((0.0, 0.0), rig::jump);

        // Ground.
        let stone = SpatialMaterial::new(Color(66, 59, 84)).roughness(0.75);
        put(self.rock, Affine3D::IDENTITY, stone, None)?;
        let heat = 0.5 + 0.5 * (time * 1.3).sin();
        let lava = skin::mix(Color(255, 70, 30), Color(255, 150, 70), heat);
        let lava = SpatialMaterial::unlit(lava);
        put(self.cracks, Affine3D::IDENTITY, lava, None)?;
        let leaf = SpatialMaterial::new(Color(112, 52, 190)).roughness(0.45);
        for (at, angle, size) in [
            (v(1.6, -0.12, 0.35), 0.0, 1.0),
            (v(-1.6, -0.15, 0.1), 2.0, 0.8),
        ] {
            let sway = turn(Vec3::UNIT_Y, angle + 0.04 * (time * 0.9 + angle).sin());
            put(
                self.plant,
                move_to(at).compose(sway).compose(scale(size)),
                leaf,
                None,
            )?;
        }

        // Body. A jump lifts it all; it squashes when it lands.
        let whole = move_to(v(0.0, lift, 0.0)).compose(Affine3D::from_scale(v(
            1.0 + squash * 0.5,
            1.0 - squash,
            1.0 + squash * 0.3,
        )));
        let pose: Arc<[Affine3D]> = self.rig.body(moment).into();
        let moist = white.roughness(0.38);
        put(self.body, whole, moist.color_map(maps.body), Some(&pose))?;
        let fin = white.roughness(0.5).color_map(maps.fin);
        put(self.fins, whole, fin, Some(&pose))?;
        let neck = whole.compose(pose[usize::from(rig::NECK)]);
        let black = SpatialMaterial::new(Color(24, 22, 30)).roughness(0.85);
        put(self.scarf[0], neck, black, None)?;
        let cloth = white.roughness(0.85).color_map(self.bandana);
        put(self.scarf[1], neck, cloth, None)?;

        // Head.
        let face = whole
            .compose(pose[usize::from(rig::HEAD)])
            .compose(move_to(HEAD_MOVE));
        put(self.head, face, moist.color_map(maps.body), None)?;
        let lips = SpatialMaterial::new(Color(150, 40, 66)).roughness(0.4);
        put(self.mouth, face, lips, None)?;
        let open = eyelids(time);
        for side in [1.0f32, -1.0] {
            let mirror = Affine3D::from_scale(v(side, 1.0, 1.0));
            let looking = turn(Vec3::UNIT_Y, 0.42).compose(turn(Vec3::UNIT_X, -0.04));
            // Mirrored but for the light it reflects.
            let eye = face
                .compose(mirror)
                .compose(move_to(self.eye))
                .compose(Affine3D::from_scale(v(1.0, open, 1.0)))
                .compose(looking);
            let glass = white.roughness(0.08).color_map(maps.eye);
            put(self.ball, eye.compose(scale(0.205)), glass, None)?;
            let dark = SpatialMaterial::new(Color(26, 16, 44)).roughness(0.5);
            put(self.eyelid, eye, dark, None)?;
            let shine = SpatialMaterial::unlit(Color(255, 255, 255));
            // Flat discs over the glass.
            for (up, aside, size) in [(-0.4, -0.34, 0.046), (0.36, 0.34, 0.022)] {
                let place = eye
                    .compose(turn(Vec3::UNIT_X, up))
                    .compose(turn(Vec3::UNIT_Y, aside * side))
                    .compose(move_to(v(0.0, 0.0, 0.201)))
                    .compose(Affine3D::from_scale(v(size, size, 0.009)));
                put(self.ball, place, shine, None)?;
            }
            let nose = face.compose(mirror).compose(move_to(self.nose));
            put(self.ball, nose.compose(scale(0.02)), lips, None)?;

            // Three gills a side: one mesh with six poses.
            for (i, (at, up, size)) in [
                (v(0.52, 2.12, 0.8), 1.0, 1.0),
                (v(0.7, 1.86, 0.72), 0.36, 1.06),
                (v(0.66, 1.58, 0.74), -0.28, 0.9),
            ]
            .into_iter()
            .enumerate()
            {
                let place = face
                    .compose(mirror)
                    .compose(move_to(at))
                    .compose(turn(Vec3::UNIT_Y, 0.28))
                    .compose(turn(Vec3::UNIT_Z, up))
                    .compose(scale(size));
                let late = i as f32 * 0.9 + side * 0.4;
                let pose = self.rig.gill(moment, late).into();
                let stem = white.roughness(0.4).color_map(maps.stem);
                put(self.gill[0], place, stem, Some(&pose))?;
                let branches = white.roughness(0.55).color_map(maps.gills);
                put(self.gill[1], place, branches, Some(&pose))?;
            }
        }
        Ok(scene)
    }
}

fn lights(scene: &mut SpatialScene, time: f32) -> Result<(), SceneError> {
    scene.set_ambient(Color(196, 178, 255), 0.34)?;
    let sun = SpatialLight::directional(v(0.62, -1.0, -0.5));
    scene.add_light(
        sun.color(Color(255, 244, 232))
            .intensity(0.85)
            .cast_shadows(),
    )?;
    // From behind, to draw the outline.
    let rim = SpatialLight::directional(v(-0.6, -0.35, 1.0));
    scene.add_light(rim.color(Color(186, 150, 255)).intensity(0.55))?;
    let glow = 1.1 + 0.25 * (time * 1.3).sin();
    let lava = SpatialLight::point(v(0.1, -0.35, 2.9), 5.0);
    scene.add_light(lava.color(Color(255, 110, 60)).intensity(glow))
}

/// Height of the eyes: 1 open. They blink now and then.
fn eyelids(time: f32) -> f32 {
    let since = time.rem_euclid(3.8) - 3.5;
    1.0 - 0.93 * (FRAC_PI_2 * 2.0 * (since / 0.22).clamp(0.0, 1.0)).sin()
}

fn move_to(at: Vec3) -> Affine3D {
    Affine3D::from_translation(at)
}

fn scale(size: f32) -> Affine3D {
    Affine3D::from_scale(v(size, size, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculpted_shapes_are_closed_and_face_out() {
        let made = Surface::of_shape(&body, v(-1.25, -0.06, -4.15), v(1.25, 1.7, 1.2), CELL);
        let mut edges = std::collections::HashMap::new();
        for t in made.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| made.points[i as usize]);
            let normal = (b - a).cross(c - a);
            let out = made.normals[t[0] as usize];
            // Slivers may turn a little.
            assert!(normal.length() < 1e-4 || unit(normal).dot(out) > -0.3);
            for (from, to) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((from, to)).or_insert(0) += 1;
            }
        }
        assert!(made.points.len() > 2_000);
        // Every side of a triangle is that of another one.
        assert!(
            edges
                .iter()
                .all(|((a, b), n)| edges.get(&(*b, *a)) == Some(n))
        );
    }
}
