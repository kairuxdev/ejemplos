//! Tools to model by code. Soft bodies are distance functions
//! turned into triangles; thin parts are tubes and sheets.

use std::collections::HashMap;

use kairux::{Affine3D, MeshData, Vec3, VertexJoints};

pub const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Same direction, length 1.
pub fn unit(a: Vec3) -> Vec3 {
    a.normalized().unwrap_or(Vec3::UNIT_Y)
}

/// Value between 0 and 1 that is always the same for `n`.
pub fn chance(n: u32) -> f32 {
    let mut n = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    ((n ^ (n >> 16)) >> 8) as f32 / (1 << 24) as f32
}

// ---------- distance functions: negative inside ----------

pub fn ellipsoid(p: Vec3, center: Vec3, radii: Vec3) -> f32 {
    let q = p - center;
    let near = v(q.x / radii.x, q.y / radii.y, q.z / radii.z);
    let slope = v(near.x / radii.x, near.y / radii.y, near.z / radii.z);
    let size = near.length();
    size * (size - 1.0) / slope.length().max(1e-4)
}

/// Limb from `a` to `b` whose radius changes from one end to the
/// other.
pub fn limb(p: Vec3, a: Vec3, b: Vec3, radius: (f32, f32)) -> f32 {
    let (along, to) = (b - a, p - a);
    let t = (to.dot(along) / along.length_squared()).clamp(0.0, 1.0);
    (to - along * t).length() - (radius.0 + (radius.1 - radius.0) * t)
}

/// Joins two shapes with a soft crease about `soft` wide.
pub fn join(a: f32, b: f32, soft: f32) -> f32 {
    let near = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - near * near * soft * 0.25
}

/// Direction in which a shape ends soonest.
fn outward(shape: &dyn Fn(Vec3) -> f32, p: Vec3) -> Vec3 {
    let step = 0.004;
    let slope = |d: Vec3| shape(p + d) - shape(p - d);
    unit(v(
        slope(v(step, 0.0, 0.0)),
        slope(v(0.0, step, 0.0)),
        slope(v(0.0, 0.0, step)),
    ))
}

/// First point of a shape seen from `from` towards `to`.
pub fn seen(shape: &dyn Fn(Vec3) -> f32, from: Vec3, to: Vec3) -> Vec3 {
    let direction = unit(to - from);
    let mut at = from;
    for _ in 0..200 {
        let distance = shape(at);
        if distance < 0.001 {
            break;
        }
        at = at + direction * (distance * 0.7);
    }
    at
}

// ---------- triangles ----------

/// A mesh being made. `uv` starts at the top left corner of the
/// picture that covers it.
#[derive(Clone, Default)]
pub struct Surface {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uv: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Of each vertex, or none when nothing bends.
    pub joints: Vec<VertexJoints>,
}

impl Surface {
    pub fn mesh(self) -> MeshData {
        MeshData {
            positions: self.points,
            normals: Some(self.normals),
            tex_coords: Some(self.uv),
            indices: self.indices,
            joints: (!self.joints.is_empty()).then_some(self.joints),
        }
    }

    pub fn add(&mut self, other: Surface) {
        let first = self.points.len() as u32;
        self.points.extend(other.points);
        self.normals.extend(other.normals);
        self.uv.extend(other.uv);
        self.joints.extend(other.joints);
        self.indices.extend(other.indices.iter().map(|i| i + first));
    }

    /// Says which joints each vertex follows, given its number.
    pub fn following(mut self, joints: impl Fn(usize) -> VertexJoints) -> Self {
        self.joints = (0..self.points.len()).map(joints).collect();
        self
    }

    /// Only for turns and moves, which keep the normals.
    pub fn moved(mut self, place: &Affine3D) -> Self {
        for point in &mut self.points {
            *point = place.apply_point(*point);
        }
        for normal in &mut self.normals {
            *normal = place.apply_point(*normal) - place.translation;
        }
        self
    }

    /// Triangles over the surface of a shape, found by looking for
    /// changes of side in a grid of cubes ("surface nets").
    pub fn of_shape(shape: &dyn Fn(Vec3) -> f32, low: Vec3, high: Vec3, cell: f32) -> Self {
        let size = [
            ((high.x - low.x) / cell).ceil() as usize + 1,
            ((high.y - low.y) / cell).ceil() as usize + 1,
            ((high.z - low.z) / cell).ceil() as usize + 1,
        ];
        let step = [1, size[0], size[0] * size[1]];
        let corner = |i: usize| {
            let (x, y, z) = (i % size[0], i / step[1] % size[1], i / step[2]);
            low + v(x as f32, y as f32, z as f32) * cell
        };
        let values: Vec<f32> = (0..size[0] * size[1] * size[2])
            .map(|i| shape(corner(i)))
            .collect();

        let mut made = Self::default();
        // One vertex in each cube that the surface crosses, in
        // the middle of the crossings.
        let mut vertex: HashMap<usize, u32> = HashMap::new();
        for z in 0..size[2] - 1 {
            for y in 0..size[1] - 1 {
                for x in 0..size[0] - 1 {
                    let cube = x + y * step[1] + z * step[2];
                    let (mut sum, mut crossings) = (Vec3::ZERO, 0.0);
                    for a in 0..8usize {
                        for axis in 0..3 {
                            if a >> axis & 1 == 1 {
                                continue;
                            }
                            let from =
                                cube + (0..3).map(|bit| (a >> bit & 1) * step[bit]).sum::<usize>();
                            let to = from + step[axis];
                            let (one, other) = (values[from], values[to]);
                            if (one < 0.0) != (other < 0.0) {
                                sum = sum + corner(from).lerp(corner(to), one / (one - other));
                                crossings += 1.0;
                            }
                        }
                    }
                    if crossings > 0.0 {
                        let mut point = sum * (1.0 / crossings);
                        let mut normal = outward(shape, point);
                        point = point - normal * shape(point).clamp(-cell, cell);
                        normal = outward(shape, point);
                        vertex.insert(cube, made.points.len() as u32);
                        made.points.push(point);
                        made.normals.push(normal);
                        made.uv.push([0.0; 2]);
                    }
                }
            }
        }
        // Two triangles for each side of the grid that changes.
        for (i, one) in values.iter().enumerate() {
            let place = [i % size[0], i / step[1] % size[1], i / step[2]];
            for axis in 0..3 {
                let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                if place[axis] + 1 >= size[axis] || place[b] == 0 || place[c] == 0 {
                    continue;
                }
                let other = values[i + step[axis]];
                if (*one < 0.0) == (other < 0.0) {
                    continue;
                }
                let around = [i, i - step[b], i - step[b] - step[c], i - step[c]];
                let found = around.map(|cube| vertex.get(&cube).copied());
                let [Some(p), Some(q), Some(r), Some(s)] = found else {
                    continue; // at the border of the grid
                };
                if *one < 0.0 {
                    made.indices.extend([p, q, r, p, r, s]);
                } else {
                    made.indices.extend([p, r, q, p, s, r]);
                }
            }
        }
        made
    }

    /// Round tube along a path. The picture goes around in `u`
    /// and from the start to the end in `v`.
    pub fn tube(path: &[Vec3], radius: impl Fn(f32) -> f32, sides: u32) -> Self {
        Self::shaped_tube(path, |t, _| radius(t), sides)
    }

    /// Tube whose radius also changes around: `radius(t, turn)`,
    /// with `turn` in radians.
    pub fn shaped_tube(path: &[Vec3], radius: impl Fn(f32, f32) -> f32, sides: u32) -> Self {
        let last = path.len() - 1;
        let mut made = Self::default();
        let mut side = Vec3::UNIT_X;
        for (i, point) in path.iter().enumerate() {
            let along = unit(path[(i + 1).min(last)] - path[i.saturating_sub(1)]);
            // The previous side, turned as little as possible.
            let kept = side - along * side.dot(along);
            side = kept
                .normalized()
                .unwrap_or_else(|| unit(along.cross(Vec3::UNIT_Z)));
            let up = along.cross(side);
            let t = i as f32 / last as f32;
            for s in 0..=sides {
                let u = s as f32 / sides as f32;
                let turn = u * std::f32::consts::TAU;
                let out = side * turn.cos() + up * turn.sin();
                made.points.push(*point + out * radius(t, turn));
                made.normals.push(out);
                made.uv.push([u, t]);
            }
        }
        let row = sides + 1;
        for ring in 0..last as u32 {
            for a in (0..sides).map(|s| ring * row + s) {
                made.indices
                    .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
        made
    }

    /// Cloth or leaf seen from both sides: `at(u, v)` places the
    /// picture.
    pub fn sheet(columns: u32, rows: u32, at: impl Fn(f32, f32) -> Vec3) -> Self {
        let mut made = Self::default();
        let step = 0.01;
        for face in [1.0, -1.0] {
            let first = made.points.len() as u32;
            for j in 0..=rows {
                for i in 0..=columns {
                    let (u, w) = (i as f32 / columns as f32, j as f32 / rows as f32);
                    let across = at((u + step).min(1.0), w) - at((u - step).max(0.0), w);
                    let down = at(u, (w + step).min(1.0)) - at(u, (w - step).max(0.0));
                    made.points.push(at(u, w));
                    made.normals.push(unit(across.cross(down)) * face);
                    made.uv.push([u, w]);
                }
            }
            let row = columns + 1;
            for j in 0..rows {
                for a in (0..columns).map(|i| first + j * row + i) {
                    let (b, c, d) = (a + 1, a + row + 1, a + row);
                    if face > 0.0 {
                        made.indices.extend([a, b, c, a, c, d]);
                    } else {
                        made.indices.extend([a, c, b, a, d, c]);
                    }
                }
            }
        }
        made
    }

    /// Ball of radius 1. The top of the picture is at +z.
    pub fn ball(rings: u32, sides: u32) -> Self {
        let path: Vec<Vec3> = (0..=rings)
            .map(|i| {
                let turn = std::f32::consts::PI * i as f32 / rings as f32;
                v(0.0, 0.0, turn.cos())
            })
            .collect();
        let mut made = Self::tube(&path, |t| (std::f32::consts::PI * t).sin().max(0.0), sides);
        made.normals = made.points.iter().map(|p| unit(*p)).collect();
        made
    }
}

/// Points of a curve that starts at `a`, bends towards `b` and
/// ends at `c`.
pub fn curve(a: Vec3, b: Vec3, c: Vec3, steps: usize) -> Vec<Vec3> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            a.lerp(b, t).lerp(b.lerp(c, t), t)
        })
        .collect()
}
