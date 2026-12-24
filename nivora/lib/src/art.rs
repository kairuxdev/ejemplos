//! Everything the app draws by hand: icons, planets and instruments.

use super::components::{BG, CYAN, INK};
use super::model::{Terrain, WORLDS, World};
use kairux::prelude::*;
use kairux::widgets::Custom;
use kairux::{Brush, CustomPaint, GradientStop, Paint, PaintSink, PaintStyle, Path, Point, Rect};
fn paint_stroke(c: impl Into<kairux::core::ColorA>, w: f32) -> Paint {
    let ca = c.into();
    Paint {
        brush: Brush::Solid(Color(ca.r, ca.g, ca.b)),
        style: PaintStyle::Stroke,
        stroke_width: w,
        opacity: ca.a,
        ..Paint::default()
    }
}
fn paint_fill(c: impl Into<kairux::core::ColorA>) -> Paint {
    let ca = c.into();
    Paint {
        brush: Brush::Solid(Color(ca.r, ca.g, ca.b)),
        opacity: ca.a,
        ..Paint::default()
    }
}
fn rgba(c: Color, a: u8) -> kairux::core::ColorA {
    kairux::core::ColorA {
        r: c.0,
        g: c.1,
        b: c.2,
        a,
    }
}

// ---------- small icon painter ----------
#[derive(Clone, Copy, PartialEq)]
pub(super) enum IconKind {
    Logo,
    Target,
    Layers,
    SignalBars,
}

struct Icon {
    kind: IconKind,
    size: f32,
    color: Color,
}

impl Icon {
    fn new(kind: IconKind, size: f32, color: Color) -> Self {
        Self { kind, size, color }
    }
}

impl CustomPaint for Icon {
    fn measure(&self) -> (usize, usize) {
        (self.size as usize, self.size as usize)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let s = self.size;
        let c = Point::new(s / 2.0, s / 2.0);
        match self.kind {
            IconKind::Logo => {
                canvas.draw_circle(c, s * 0.30, &paint_stroke(self.color, 1.6));
                canvas.draw_circle(
                    Point::new(s * 0.30, s * 0.38),
                    s * 0.07,
                    &paint_fill(self.color),
                );
                let mut orbit = Path::new();
                let (cx, cy) = (s / 2.0, s / 2.0);
                for i in 0..=36 {
                    let a = i as f32 / 36.0 * std::f32::consts::TAU - 0.32;
                    let (rx, ry) = (s * 0.46, s * 0.17);
                    let (x, y) = (cx + rx * a.cos(), cy + ry * a.sin());
                    if i == 0 {
                        orbit.move_to(Point::new(x, y));
                    } else {
                        orbit.line_to(Point::new(x, y));
                    }
                }
                canvas.draw_path(&orbit, &paint_stroke(self.color, 1.2));
            }
            IconKind::Target => {
                for r in [0.42f32, 0.28, 0.14] {
                    canvas.draw_circle(c, s * r, &paint_stroke(self.color, 1.4));
                }
                canvas.draw_circle(c, s * 0.05, &paint_fill(self.color));
            }
            IconKind::Layers => {
                for i in 0..3 {
                    let y = s * (0.30 + 0.20 * i as f32);
                    let mut diamond = Path::new();
                    diamond.move_to(Point::new(s * 0.5, y - s * 0.10));
                    diamond.line_to(Point::new(s * 0.88, y));
                    diamond.line_to(Point::new(s * 0.5, y + s * 0.10));
                    diamond.line_to(Point::new(s * 0.12, y));
                    diamond.line_to(Point::new(s * 0.5, y - s * 0.10));
                    canvas.draw_path(&diamond, &paint_stroke(self.color, 1.3));
                }
            }
            IconKind::SignalBars => {
                for i in 0..3 {
                    let h = s * (0.25 + 0.22 * i as f32);
                    let x = s * (0.18 + 0.26 * i as f32);
                    canvas.draw_line(
                        Point::new(x, s * 0.85),
                        Point::new(x, s * 0.85 - h),
                        &paint_stroke(self.color, (s * 0.11).max(1.6)),
                    );
                }
            }
        }
    }
}

pub(super) fn icon(kind: IconKind, size: f32, color: Color) -> View {
    Custom::from_paint(Icon::new(kind, size, color)).build()
}

// ---------- planet canvas ----------
// ---------- textured sphere (procedural equirect maps) ----------
// Each world owns a fixed equirectangular color map
// (generated once from seeded 3D value noise + craters,
// seamless in longitude by sampling noise on the sphere).
// The map is the texture; animation rotates the *sphere*
// (normals), never the texture: the planet rasterizer
// inverse-rotates each pixel normal by the spin angle,
// samples the map bilinearly, and shades it (wrap diffuse
// + fresnel rim) at the exact physical pixel size.

struct Rng(u32);

impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.0 >> 8) & 0xff) as f32 / 255.0
    }
}

fn world_seed(tint: Color) -> u32 {
    ((tint.0 as u32) << 16) | ((tint.1 as u32) << 8) | tint.2 as u32
}

fn hash3(ix: i32, iy: i32, iz: i32, seed: u32) -> f32 {
    let mut h = seed
        ^ (ix as u32).wrapping_mul(0x8da6_b343)
        ^ (iy as u32).wrapping_mul(0xd816_3841)
        ^ (iz as u32).wrapping_mul(0xcb1a_b31b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x21f0_aaad);
    h ^= h >> 15;
    ((h >> 8) & 0xff) as f32 / 255.0
}

fn value_noise(p: [f32; 3], seed: u32) -> f32 {
    let (ix, iy, iz) = (
        p[0].floor() as i32,
        p[1].floor() as i32,
        p[2].floor() as i32,
    );
    let (fx, fy, fz) = (p[0] - ix as f32, p[1] - iy as f32, p[2] - iz as f32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty, tz) = (smooth(fx), smooth(fy), smooth(fz));
    let corner = |dx: i32, dy: i32, dz: i32| hash3(ix + dx, iy + dy, iz + dz, seed);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(
            lerp(corner(0, 0, 0), corner(1, 0, 0), tx),
            lerp(corner(0, 1, 0), corner(1, 1, 0), tx),
            ty,
        ),
        lerp(
            lerp(corner(0, 0, 1), corner(1, 0, 1), tx),
            lerp(corner(0, 1, 1), corner(1, 1, 1), tx),
            ty,
        ),
        tz,
    )
}

fn fbm(p: [f32; 3], seed: u32, octaves: usize) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut freq = 1.0f32;
    let mut norm = 0.0f32;
    for _ in 0..octaves {
        sum += amp
            * value_noise(
                [p[0] * freq, p[1] * freq, p[2] * freq],
                seed.wrapping_add((freq * 100.0) as u32),
            );
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

/// Colored disc that stands for a world in lists.
pub(super) struct WorldDisc {
    pub(super) tint: Color,
    pub(super) size: usize,
}
impl CustomPaint for WorldDisc {
    fn measure(&self) -> (usize, usize) {
        (self.size, self.size)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let r = self.size as f32 / 2.0;
        let stop = |position, color| GradientStop {
            position,
            color,
            alpha: 255,
        };
        let brush = Brush::RadialGradient {
            center: Point::new(r * 0.65, r * 0.6),
            radius: r * 1.5,
            stops: vec![
                stop(0.0, self.tint),
                stop(1.0, mix_color(self.tint, BG, 0.85)),
            ],
        };
        let paint = Paint {
            brush,
            ..Paint::default()
        };
        canvas.draw_circle(Point::new(r, r), r, &paint);
    }
}

const TEX_W: usize = 768;
const TEX_H: usize = 384;
// One distinct raster frame per 30 Hz visual update for a 10 s revolution.
const SPIN_STEPS: i64 = 300;

/// Bilinear sampling with longitude wrapping and latitude clamping.
/// Texel centers are half a pixel from the normalized texture edges.
#[cfg(test)]
fn sample_texture(texture: &[u8], width: usize, height: usize, u: f32, v: f32) -> [f32; 3] {
    let x = u.rem_euclid(1.0) * width as f32 - 0.5;
    let y = (v.clamp(0.0, 1.0) * height as f32 - 0.5).clamp(0.0, (height - 1) as f32);
    let x_floor = x.floor();
    let x0 = (x_floor as i64).rem_euclid(width as i64) as usize;
    let x1 = (x0 + 1) % width;
    let y0 = y.floor() as usize;
    let y1 = (y0 + 1).min(height - 1);
    let fx = x - x_floor;
    let fy = y - y0 as f32;
    let mut color = [0.0; 3];
    for (channel, value) in color.iter_mut().enumerate() {
        let at = |xx: usize, yy: usize| texture[(yy * width + xx) * 3 + channel] as f32;
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        *value = top * (1.0 - fy) + bottom * fy;
    }
    color
}

fn sample_texture_row(
    texture: &[u8],
    width: usize,
    x: f32,
    y0: usize,
    y1: usize,
    fy: f32,
) -> [f32; 3] {
    // The azimuth and step offset constrain x to one texture-width
    // outside either side. Two branches avoid a general floating-point
    // remainder in the inner loop.
    let x = if x < 0.0 {
        x + width as f32
    } else if x >= width as f32 {
        x - width as f32
    } else {
        x
    };
    let x_floor = x.floor();
    let x0 = (x_floor as usize).min(width - 1);
    let x1 = (x0 + 1) % width;
    let fx = x - x_floor;
    let mut color = [0.0; 3];
    for (channel, value) in color.iter_mut().enumerate() {
        let at = |xx: usize, yy: usize| texture[(yy * width + xx) * 3 + channel] as f32;
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        *value = top * (1.0 - fy) + bottom * fy;
    }
    color
}

fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color(
        (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t).round() as u8,
        (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t).round() as u8,
        (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t).round() as u8,
    )
}

fn ramp(stops: &[(f32, Color)], t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            return mix_color(c0, c1, (t - t0) / (t1 - t0).max(1e-6));
        }
    }
    stops.last().unwrap().1
}

/// Surface palette by normalized elevation.
fn planet_color(terrain: Terrain, elevation: f32, moisture: f32, dir_y: f32) -> Color {
    let base = match terrain {
        Terrain::Ocean => ramp(
            &[
                (0.0, Color(18, 52, 96)),
                (0.42, Color(32, 92, 148)),
                (0.50, Color(96, 140, 170)),
                (0.54, Color(84, 128, 84)),
                (0.72, Color(140, 128, 92)),
                (1.0, Color(202, 196, 182)),
            ],
            elevation,
        ),
        Terrain::Desert => ramp(
            &[
                (0.0, Color(74, 36, 22)),
                (0.45, Color(148, 72, 40)),
                (0.70, Color(188, 110, 66)),
                (1.0, Color(216, 164, 116)),
            ],
            elevation,
        ),
        Terrain::Rock => ramp(
            &[
                (0.0, Color(58, 56, 68)),
                (0.50, Color(102, 100, 116)),
                (0.75, Color(150, 148, 164)),
                (1.0, Color(196, 194, 206)),
            ],
            elevation,
        ),
    };
    // Moisture darkens the lowlands of ocean worlds.
    let base = if terrain == Terrain::Ocean {
        mix_color(base, Color(24, 64, 40), moisture * 0.35 * (1.0 - elevation))
    } else {
        base
    };
    // Polar ice by latitude.
    let polar = ((dir_y.abs() - 0.80) / 0.16).clamp(0.0, 1.0);
    mix_color(base, Color(235, 242, 250), polar)
}

/// Generates (once per world) the equirectangular surface
/// map: fBm continents/terrain on the sphere plus seeded
/// craters with rim profiles, baked clouds, polar ice.
fn world_texture(index: usize, tint: Color) -> std::sync::Arc<[u8]> {
    let seed = world_seed(tint).wrapping_add((index as u32).wrapping_mul(0x9e37_79b9));
    let mut rng = Rng(seed ^ 0xC7A7_0001);
    let craters: Vec<([f32; 3], f32, f32)> = (0..30)
        .map(|_| {
            let y = rng.next_f32() * 2.0 - 1.0;
            let theta = rng.next_f32() * std::f32::consts::TAU;
            let flat = (1.0 - y * y).max(0.0).sqrt();
            (
                [flat * theta.cos(), y, flat * theta.sin()],
                0.05 + rng.next_f32() * 0.16,
                0.5 + rng.next_f32() * 0.5,
            )
        })
        .collect();
    let terrain = WORLDS[index].terrain;
    let crater_strength = match terrain {
        Terrain::Ocean => 0.35,
        Terrain::Desert => 1.0,
        Terrain::Rock => 1.3,
    };
    let mut texels = vec![0u8; TEX_W * TEX_H * 3];
    for py in 0..TEX_H {
        let v = (py as f32 + 0.5) / TEX_H as f32;
        let phi = v * core::f32::consts::PI;
        let (sin_phi, cos_phi) = phi.sin_cos();
        for px in 0..TEX_W {
            let u = (px as f32 + 0.5) / TEX_W as f32;
            let theta = (u - 0.5) * std::f32::consts::TAU;
            let dir = [sin_phi * theta.cos(), -cos_phi, sin_phi * theta.sin()];
            let mut elevation = fbm([dir[0] * 3.0, dir[1] * 3.0, dir[2] * 3.0], seed, 4);
            elevation = (elevation - 0.5) * 1.7 + 0.5;
            for (c_dir, c_rad, c_depth) in &craters {
                let dot = dir[0] * c_dir[0] + dir[1] * c_dir[1] + dir[2] * c_dir[2];
                if dot > (c_rad * 2.2).cos() {
                    let ang = dot.clamp(-1.0, 1.0).acos();
                    let rim = ((ang - c_rad) / (c_rad * 0.35)).powi(2);
                    let bowl = (1.0 - (ang / c_rad).powi(2)).max(0.0);
                    elevation += crater_strength * c_depth * (-0.22 * bowl + 0.13 * (-rim).exp());
                }
            }
            let moisture = fbm(
                [dir[0] * 4.5 + 31.0, dir[1] * 4.5, dir[2] * 4.5],
                seed ^ 0x51ab,
                3,
            );
            let mut color = planet_color(terrain, elevation, moisture, dir[1]);
            // Baked cloud band (rotates with the surface).
            let cloud_noise = fbm(
                [dir[0] * 6.0 + 71.0, dir[1] * 6.0, dir[2] * 6.0],
                seed ^ 0xC10D,
                4,
            );
            let cloud = ((cloud_noise - 0.56) / 0.22).clamp(0.0, 1.0);
            let cloud = cloud * cloud * (3.0 - 2.0 * cloud);
            color = mix_color(color, Color(255, 255, 255), cloud * 0.55);
            let at = (py * TEX_W + px) * 3;
            texels[at] = color.0;
            texels[at + 1] = color.1;
            texels[at + 2] = color.2;
        }
    }
    std::sync::Arc::from(texels.into_boxed_slice())
}

fn texture_for(index: usize, tint: Color) -> std::sync::Arc<[u8]> {
    static CACHE: [std::sync::OnceLock<std::sync::Arc<[u8]>>; WORLDS.len()] =
        [const { std::sync::OnceLock::new() }; WORLDS.len()];
    CACHE[index]
        .get_or_init(|| world_texture(index, tint))
        .clone()
}

struct SphereGrid {
    px_w: usize,
    px_h: usize,
    /// Azimuth per pixel (radians, atan2(z, x) of the
    /// view-space normal; -1 outside the disc).
    azimuth: Vec<f32>,
    /// Texture row interpolation, precomputed per output row.
    texture_y0: Vec<usize>,
    texture_y1: Vec<usize>,
    texture_fy: Vec<f32>,
}

fn sphere_grid(px_w: usize, px_h: usize) -> std::sync::Arc<SphereGrid> {
    static CACHE: std::sync::Mutex<Option<std::sync::Arc<SphereGrid>>> =
        std::sync::Mutex::new(None);
    let mut guard = CACHE.lock().unwrap();
    if let Some(grid) = guard.as_ref().filter(|g| g.px_w == px_w && g.px_h == px_h) {
        return grid.clone();
    }
    let cx = px_w as f32 * 0.5;
    let cy = px_h as f32 * 0.5;
    let r = px_w as f32 * (248.0 / 700.0);
    let mut azimuth = vec![-1.0f32; px_w * px_h];
    for py in 0..px_h {
        let dy = (py as f32 + 0.5 - cy) / r;
        for px in 0..px_w {
            let dx = (px as f32 + 0.5 - cx) / r;
            let d2 = dx * dx + dy * dy;
            // Include the one-pixel silhouette fringe for coverage blending.
            if d2 <= (1.0 + 0.5 / r).powi(2) {
                let nz = (1.0 - d2).max(0.0).sqrt();
                azimuth[py * px_w + px] = nz.atan2(dx);
            }
        }
    }
    let texture_rows: Vec<_> = (0..px_h)
        .map(|py| {
            let dy = (py as f32 + 0.5 - cy) / r;
            let v = (-dy).clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
            let y = (v * TEX_H as f32 - 0.5).clamp(0.0, (TEX_H - 1) as f32);
            let y0 = y.floor() as usize;
            (y0, (y0 + 1).min(TEX_H - 1), y - y0 as f32)
        })
        .collect();
    let grid = std::sync::Arc::new(SphereGrid {
        px_w,
        px_h,
        azimuth,
        texture_y0: texture_rows.iter().map(|row| row.0).collect(),
        texture_y1: texture_rows.iter().map(|row| row.1).collect(),
        texture_fy: texture_rows.iter().map(|row| row.2).collect(),
    });
    *guard = Some(grid.clone());
    grid
}

fn star_hash(x: usize, y: usize) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 16;
    h = h.wrapping_mul(0x21f0_aaad);
    h ^= h >> 15;
    h
}

fn space_color(
    px: usize,
    py: usize,
    width: usize,
    height: usize,
    dist: f32,
    tint: Color,
) -> [f32; 3] {
    // Fade the space field to the dashboard over a wide edge margin.
    // This keeps the image bounds invisible while leaving the local halo
    // around the planet intact.
    let edge = px.min(py).min(width - 1 - px).min(height - 1 - py) as f32;
    let edge_fade = (edge / 144.0).clamp(0.0, 1.0);
    let edge_fade = edge_fade * edge_fade * (3.0 - 2.0 * edge_fade);
    let distance = (dist - 1.0).max(0.0);
    let fade = (-distance * 1.8).exp() * edge_fade;
    let glow = (-distance * 3.0).exp() * edge_fade;
    let hash = star_hash(px, py);
    let star = if hash % 997 < 3 {
        (hash % 120) as f32 / 255.0 * fade
    } else {
        0.0
    };
    let base = [BG.0, BG.1, BG.2];
    let tint = [tint.0, tint.1, tint.2];
    std::array::from_fn(|c| {
        (base[c] as f32 + tint[c] as f32 * glow * 0.16 + star * 200.0).clamp(0.0, 255.0)
    })
}

fn space_raster(index: usize, width: usize, height: usize, tint: Color) -> std::sync::Arc<[u8]> {
    struct SpaceEntry {
        world: usize,
        width: usize,
        height: usize,
        bytes: std::sync::Arc<[u8]>,
    }
    static CACHE: std::sync::Mutex<Option<SpaceEntry>> = std::sync::Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    if let Some(entry) = cache.as_ref()
        && (entry.world, entry.width, entry.height) == (index, width, height)
    {
        return entry.bytes.clone();
    }
    let grid = sphere_grid(width, height);
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let radius = width as f32 * (248.0 / 700.0);
    let mut bytes = vec![0; width * height * 3];
    for py in 0..height {
        let dy = (py as f32 + 0.5 - cy) / radius;
        for px in 0..width {
            let at = (py * width + px) * 3;
            if grid.azimuth[py * width + px] >= 0.0 {
                bytes[at..at + 3].copy_from_slice(&[BG.0, BG.1, BG.2]);
                continue;
            }
            let dx = (px as f32 + 0.5 - cx) / radius;
            let color = space_color(px, py, width, height, (dx * dx + dy * dy).sqrt(), tint);
            for c in 0..3 {
                bytes[at + c] = color[c] as u8;
            }
        }
    }
    let bytes: std::sync::Arc<[u8]> = std::sync::Arc::from(bytes.into_boxed_slice());
    *cache = Some(SpaceEntry {
        world: index,
        width,
        height,
        bytes: bytes.clone(),
    });
    bytes
}

/// Renders one spin frame of the textured sphere at exact
/// physical pixel size: returns (bytes, px_w, px_h,
/// logical_w, logical_h). The texture is fixed to the
/// surface; `rotation` spins the sphere (normals), and
/// lighting stays fixed in view space.
pub(super) fn planet_raster(
    world: World,
    unit: f32,
    density: f32,
    rotation: f32,
) -> (std::sync::Arc<[u8]>, usize, usize, usize, usize) {
    let index = WORLDS
        .iter()
        .position(|w| w.name == world.name)
        .unwrap_or(0);
    let texture = texture_for(index, world.tint);
    let density = if density.is_finite() && density > 0.0 {
        density
    } else {
        1.0
    };
    let logical_w = ((700.0 * unit) as usize).max(1);
    let logical_h = ((640.0 * unit) as usize).max(1);
    let px_w = ((logical_w as f32 * density).round() as usize).clamp(1, 1400);
    let px_h = ((logical_h as f32 * density).round() as usize).clamp(1, 1280);
    // Use a fixed, evenly spaced set of spin frames. Keeping this lower
    // reduces full-resolution texture work while preserving smooth motion.
    let step = (rotation / std::f32::consts::TAU * SPIN_STEPS as f32).floor() as i64;
    let step = step.rem_euclid(SPIN_STEPS);
    struct RasterEntry {
        world: usize,
        px_w: usize,
        px_h: usize,
        step: i64,
        bytes: std::sync::Arc<[u8]>,
    }
    static RASTER_CACHE: std::sync::Mutex<Option<RasterEntry>> = std::sync::Mutex::new(None);
    if let Some(entry) = RASTER_CACHE.lock().unwrap().as_ref()
        && entry.world == index
        && entry.px_w == px_w
        && entry.px_h == px_h
        && entry.step == step
    {
        return (entry.bytes.clone(), px_w, px_h, logical_w, logical_h);
    }
    let grid = sphere_grid(px_w, px_h);
    let cx = px_w as f32 * 0.5;
    let cy = px_h as f32 * 0.5;
    let r = px_w as f32 * (248.0 / 700.0);
    let light = {
        let v = [-0.45f32, -0.55, 0.70];
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / len, v[1] / len, v[2] / len]
    };
    // Stars and the atmospheric halo are static. Reuse that background
    // and rasterize only the rotating sphere for each animation step.
    let mut out = space_raster(index, px_w, px_h, world.tint).to_vec();
    for py in 0..px_h {
        let dy = (py as f32 + 0.5 - cy) / r;
        for px in 0..px_w {
            let at = (py * px_w + px) * 3;
            let az = grid.azimuth[py * px_w + px];
            if az < 0.0 {
                continue;
            }
            let dx = (px as f32 + 0.5 - cx) / r;
            let nz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
            // Spin the sphere: sample the fixed texture at
            // the azimuth shifted by the rotation angle.
            let texture_x = az * (TEX_W as f32 / std::f32::consts::TAU) + TEX_W as f32 * 0.5
                - step as f32 * (TEX_W as f32 / SPIN_STEPS as f32);
            let texel = sample_texture_row(
                &texture,
                TEX_W,
                texture_x,
                grid.texture_y0[py],
                grid.texture_y1[py],
                grid.texture_fy[py],
            );
            // Wrap diffuse terminator (fixed view-space light).
            let diff = dx * light[0] + dy * light[1] + nz * light[2];
            let t = ((diff + 0.45) / 0.9).clamp(0.0, 1.0);
            let terminator = t * t * (3.0 - 2.0 * t);
            let lum = 0.16 + 0.86 * terminator;
            // Fresnel atmosphere rim.
            let fres = (1.0 - nz).powi(3) * 0.55;
            let rim = [
                world.tint.0 as f32 * 0.6 + 110.0,
                world.tint.1 as f32 * 0.6 + 130.0,
                world.tint.2 as f32 * 0.6 + 150.0,
            ];
            let d2 = dx * dx + dy * dy;
            let coverage = if d2 < (1.0 - 0.5 / r).max(0.0).powi(2) {
                1.0
            } else {
                (r * (1.0 - d2.sqrt()) + 0.5).clamp(0.0, 1.0)
            };
            for c in 0..3 {
                let surface = (texel[c] * lum + rim[c] * fres).clamp(0.0, 255.0);
                out[at + c] =
                    (surface * coverage + out[at + c] as f32 * (1.0 - coverage)).round() as u8;
            }
        }
    }
    let bytes: std::sync::Arc<[u8]> = std::sync::Arc::from(out.into_boxed_slice());
    *RASTER_CACHE.lock().unwrap() = Some(RasterEntry {
        world: index,
        px_w,
        px_h,
        step,
        bytes: bytes.clone(),
    });
    (bytes, px_w, px_h, logical_w, logical_h)
}

/// Orbit ellipse stroke over the planet (static layer).
pub(super) struct OrbitLine {
    pub(super) unit: f32,
}

fn orbit_visible(unit: f32, t: f32) -> bool {
    let angle = t * std::f32::consts::TAU - 0.28;
    let p = orbit(unit, t);
    let dx = p.x - 350.0 * unit;
    let dy = p.y - 320.0 * unit;
    angle.sin() >= 0.0 || dx * dx + dy * dy >= (248.0 * unit).powi(2)
}

impl CustomPaint for OrbitLine {
    fn measure(&self) -> (usize, usize) {
        (
            ((700.0 * self.unit) as usize).max(1),
            ((640.0 * self.unit) as usize).max(1),
        )
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let mut path = Path::new();
        let mut previous = orbit_visible(self.unit, 0.0);
        path.move_to(orbit(self.unit, 0.0));
        for i in 1..=360 {
            let t = i as f32 / 360.0;
            let current = orbit_visible(self.unit, t);
            if current != previous {
                // Locate the silhouette intersection so the far arc
                // meets the limb without a gap or a line over the surface.
                let (mut lo, mut hi) = ((i - 1) as f32 / 360.0, t);
                for _ in 0..10 {
                    let mid = (lo + hi) * 0.5;
                    if orbit_visible(self.unit, mid) == previous {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let edge = orbit(self.unit, (lo + hi) * 0.5);
                if previous {
                    path.line_to(edge);
                } else {
                    path.move_to(edge);
                }
            }
            if current {
                path.line_to(orbit(self.unit, t));
            }
            previous = current;
        }
        canvas.draw_path(&path, &paint_stroke(rgba(Color(188, 220, 255), 106), 1.6));
    }
}

/// The small moon disc on the orbit (static position,
/// gradient-shaded sphere glyph).
pub(super) struct MoonDisc {
    pub(super) unit: f32,
}

impl CustomPaint for MoonDisc {
    fn measure(&self) -> (usize, usize) {
        let d = (30.0 * self.unit) as usize;
        (d.max(1), d.max(1))
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let u = self.unit;
        let center = Point::new(15.0 * u, 15.0 * u);
        let brush = Brush::RadialGradient {
            center: Point::new(center.x - 5.0 * u, center.y - 6.0 * u),
            radius: 30.0 * u,
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: Color(196, 204, 214),
                    alpha: 255,
                },
                GradientStop {
                    position: 1.0,
                    color: Color(52, 62, 78),
                    alpha: 255,
                },
            ],
        };
        canvas.draw_circle(
            center,
            15.0 * u,
            &Paint {
                brush,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
    }
}

pub(super) fn orbit(u: f32, t: f32) -> Point {
    let a = t * std::f32::consts::TAU - 0.28;
    let (ex, ey) = (330.0 * u * a.cos(), 115.0 * u * a.sin());
    let (sin, cos) = (-0.28f32).sin_cos();
    Point::new(
        350.0 * u + ex * cos - ey * sin,
        320.0 * u + ex * sin + ey * cos,
    )
}

pub(super) struct Satellite;
impl CustomPaint for Satellite {
    fn measure(&self) -> (usize, usize) {
        (18, 18)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let p = Point::new(9., 9.);
        canvas.draw_circle(p, 7., &paint_fill(rgba(CYAN, 70)));
        canvas.draw_circle(p, 3., &paint_fill(INK));
    }
}

pub(super) struct MoonArt;
impl CustomPaint for MoonArt {
    fn measure(&self) -> (usize, usize) {
        (220, 96)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let center = Point::new(58.0, 118.0);
        let brush = Brush::RadialGradient {
            center: Point::new(30.0, 82.0),
            radius: 130.0,
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: Color(216, 222, 232),
                    alpha: 255,
                },
                GradientStop {
                    position: 0.55,
                    color: Color(120, 130, 145),
                    alpha: 255,
                },
                GradientStop {
                    position: 1.0,
                    color: Color(38, 46, 60),
                    alpha: 255,
                },
            ],
        };
        canvas.draw_circle(
            center,
            86.0,
            &Paint {
                brush,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
        let mut state: u32 = 0x9e37_79b9;
        let mut next = move || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            ((state >> 8) & 0xff) as f32 / 255.0
        };
        for _ in 0..14 {
            let (x, y) = (next() * 150.0, 42.0 + next() * 54.0);
            canvas.draw_circle(
                Point::new(x, y),
                1.5 + next() * 3.0,
                &paint_fill(rgba(Color(30, 38, 52), 55)),
            );
        }
    }
}

pub(super) struct LandscapeArt;
impl CustomPaint for LandscapeArt {
    fn measure(&self) -> (usize, usize) {
        (220, 96)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let sky = Brush::LinearGradient {
            from: Point::new(0.0, 0.0),
            to: Point::new(0.0, 96.0),
            top: Color(214, 228, 240),
            bottom: Color(110, 136, 160),
        };
        canvas.draw_rect(
            Rect::new(0.0, 0.0, 220.0, 96.0),
            &Paint {
                brush: sky,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
        let sun = Brush::RadialGradient {
            center: Point::new(164.0, 30.0),
            radius: 42.0,
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: Color(255, 244, 214),
                    alpha: 110,
                },
                GradientStop {
                    position: 1.0,
                    color: Color(255, 244, 214),
                    alpha: 0,
                },
            ],
        };
        canvas.draw_circle(
            Point::new(164.0, 30.0),
            42.0,
            &Paint {
                brush: sun,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
        fn ridge(
            canvas: &mut dyn PaintSink,
            base: f32,
            amp: f32,
            color: impl Into<kairux::core::ColorA>,
            seed: f32,
        ) {
            let mut path = Path::new();
            path.move_to(Point::new(0.0, 96.0));
            let mut s = seed;
            for i in 0..=10 {
                let x = i as f32 * 22.0;
                s = (s * 1.7 + 0.31) % 1.0;
                path.line_to(Point::new(x, base - s * amp));
            }
            path.line_to(Point::new(220.0, 96.0));
            path.close();
            canvas.draw_path(&path, &paint_fill(color));
        }
        ridge(canvas, 66.0, 26.0, rgba(Color(91, 116, 140), 210), 0.37);
        ridge(canvas, 80.0, 22.0, rgba(Color(61, 84, 104), 225), 0.71);
        ridge(canvas, 92.0, 16.0, rgba(Color(34, 56, 76), 255), 0.13);
    }
}

/// Signal on a scope. `strength` goes from noise (0) to a clean
/// carrier (1).
pub(super) struct WaveArt {
    pub(super) phase: f32,
    pub(super) strength: f32,
    pub(super) width: usize,
    pub(super) height: usize,
}
impl CustomPaint for WaveArt {
    fn measure(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let (width, height) = (self.width as f32, self.height as f32);
        let corner = paint_stroke(rgba(Color(255, 255, 255), 120), 1.5);
        let (x0, y0, x1, y1) = (14.0f32, 14.0f32, width - 14.0, height - 14.0);
        let l = 10.0f32;
        for &(cx, cy, dx, dy) in &[
            (x0, y0, 1.0, 1.0),
            (x1, y0, -1.0, 1.0),
            (x0, y1, 1.0, -1.0),
            (x1, y1, -1.0, -1.0),
        ] {
            canvas.draw_line(Point::new(cx, cy), Point::new(cx + dx * l, cy), &corner);
            canvas.draw_line(Point::new(cx, cy), Point::new(cx, cy + dy * l), &corner);
        }
        let (mid, limit) = (height / 2.0, height - 28.0);
        let bars = ((width - 48.0) / 4.3).max(1.0) as usize;
        let center = bars as f32 / 2.0;
        let bar = paint_stroke(rgba(CYAN, 110 + (self.strength * 100.0) as u8), 2.0);
        let step = (self.phase * 60.0) as i32;
        for i in 0..bars {
            let fx = i as f32;
            let envelope = (-((fx - center) / (bars as f32 * 0.32)).powi(2)).exp();
            let carrier = (fx * 0.55 + self.phase * 2.0 * std::f32::consts::TAU).sin() * 0.6
                + (fx * 0.13 - self.phase * std::f32::consts::TAU).sin() * 0.4;
            let noise = hash3(i as i32, step, 0, 7) * 0.3 * (1.0 - self.strength);
            let level = envelope * (0.3 + carrier.abs() * 0.7) * self.strength + noise;
            let h = (0.08 + level * 0.92).min(1.0) * limit;
            let x = 24.0 + fx * 4.3;
            canvas.draw_line(
                Point::new(x, mid - h / 2.0),
                Point::new(x, mid + h / 2.0),
                &bar,
            );
        }
    }
}

pub(super) struct TrajectoryArt {
    pub(super) phase: f32,
}
impl CustomPaint for TrajectoryArt {
    fn measure(&self) -> (usize, usize) {
        (220, 96)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let center = Point::new(112.0, 48.0);
        fn ellipse(
            canvas: &mut dyn PaintSink,
            center: Point,
            rx: f32,
            ry: f32,
            rot: f32,
            color: impl Into<kairux::core::ColorA>,
            width: f32,
        ) {
            let mut path = Path::new();
            for i in 0..=64 {
                let a = i as f32 / 64.0 * std::f32::consts::TAU;
                let (ex, ey) = (rx * a.cos(), ry * a.sin());
                let p = Point::new(
                    center.x + ex * rot.cos() - ey * rot.sin(),
                    center.y + ex * rot.sin() + ey * rot.cos(),
                );
                if i == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
            canvas.draw_path(&path, &paint_stroke(color, width));
        }
        ellipse(
            canvas,
            center,
            96.0,
            34.0,
            -0.42,
            rgba(Color(255, 255, 255), 70),
            1.0,
        );
        ellipse(
            canvas,
            center,
            64.0,
            22.0,
            -0.42,
            rgba(Color(255, 255, 255), 46),
            1.0,
        );
        // Core star glow.
        let glow = Brush::RadialGradient {
            center,
            radius: 22.0,
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: Color(255, 250, 230),
                    alpha: 255,
                },
                GradientStop {
                    position: 1.0,
                    color: Color(255, 240, 200),
                    alpha: 0,
                },
            ],
        };
        canvas.draw_circle(
            center,
            22.0,
            &Paint {
                brush: glow,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
        canvas.draw_circle(center, 2.5, &paint_fill(Color(255, 255, 255)));
        // Moving probe along the outer ellipse.
        let a = self.phase * std::f32::consts::TAU;
        let (ex, ey) = (96.0 * a.cos(), 34.0 * a.sin());
        let rot = -0.42f32;
        let pos = Point::new(
            center.x + ex * rot.cos() - ey * rot.sin(),
            center.y + ex * rot.sin() + ey * rot.cos(),
        );
        canvas.draw_circle(pos, 3.0, &paint_fill(CYAN));
        canvas.draw_circle(pos, 7.0, &paint_stroke(rgba(CYAN, 120), 1.0));
    }
}

#[cfg(test)]
mod texture_tests {
    use super::{
        SPIN_STEPS, WORLDS, orbit_visible, planet_raster, sample_texture, sample_texture_row,
    };

    #[test]
    fn longitude_wraps_across_the_seam_and_latitude_clamps() {
        let pixels = [0, 0, 0, 200, 100, 50, 20, 40, 60, 220, 140, 110];
        assert_eq!(
            sample_texture(&pixels, 2, 2, 0.0, 0.25),
            [100.0, 50.0, 25.0]
        );
        assert_eq!(
            sample_texture(&pixels, 2, 2, 1.0, 0.25),
            [100.0, 50.0, 25.0]
        );
        assert_eq!(
            sample_texture(&pixels, 2, 2, -0.25, -1.0),
            [200.0, 100.0, 50.0]
        );
        assert_eq!(sample_texture(&pixels, 2, 2, 0.25, 2.0), [20.0, 40.0, 60.0]);
        assert_eq!(
            sample_texture_row(&pixels, 2, -0.5, 0, 0, 0.0),
            [100.0, 50.0, 25.0]
        );
        assert_eq!(
            sample_texture_row(&pixels, 2, 1.5, 0, 0, 0.0),
            [100.0, 50.0, 25.0]
        );
    }

    #[test]
    fn orbit_occludes_far_arc_inside_sphere_and_keeps_front_arc() {
        assert!(orbit_visible(1.0, 0.25));
        assert!(!orbit_visible(1.0, 0.75));
        assert!(orbit_visible(1.0, 0.0));
    }

    #[test]
    #[ignore = "isolated raster benchmark; run in release mode with --ignored --nocapture"]
    fn raster_cost() {
        use std::time::Instant;
        let unit = 0.52;
        let _ = planet_raster(WORLDS[0], unit, 1.0, 0.0);
        let mut timings = Vec::new();
        for step in 0..=SPIN_STEPS {
            let rotation = step as f32 / SPIN_STEPS as f32 * std::f32::consts::TAU;
            let started = Instant::now();
            let _ = planet_raster(WORLDS[0], unit, 1.0, rotation);
            timings.push(started.elapsed().as_micros());
        }
        timings.sort_unstable();
        println!(
            "sphere raster 300 steps | median {} us p95 {} us",
            timings[timings.len() / 2],
            timings[timings.len() * 95 / 100]
        );
    }
}
