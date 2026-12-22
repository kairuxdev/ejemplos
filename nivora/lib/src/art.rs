use super::{BG, CYAN, INK, WORLDS, World};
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
    ArrowRight,
    Radio,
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
            IconKind::ArrowRight => {
                canvas.draw_line(
                    Point::new(s * 0.12, s * 0.5),
                    Point::new(s * 0.84, s * 0.5),
                    &paint_stroke(self.color, 1.8),
                );
                canvas.draw_line(
                    Point::new(s * 0.62, s * 0.28),
                    Point::new(s * 0.85, s * 0.5),
                    &paint_stroke(self.color, 1.8),
                );
                canvas.draw_line(
                    Point::new(s * 0.62, s * 0.72),
                    Point::new(s * 0.85, s * 0.5),
                    &paint_stroke(self.color, 1.8),
                );
            }
            IconKind::Radio => {
                canvas.draw_circle(c, s * 0.09, &paint_fill(self.color));
                for r in [0.22f32, 0.36] {
                    let mut arc = Path::new();
                    for i in 0..=12 {
                        let a = -0.9 + i as f32 / 12.0 * 1.8;
                        let (x, y) = (c.x + s * r * a.sin(), c.y - s * r * a.cos());
                        if i == 0 {
                            arc.move_to(Point::new(x, y));
                        } else {
                            arc.line_to(Point::new(x, y));
                        }
                    }
                    canvas.draw_path(&arc, &paint_stroke(self.color, 1.5));
                }
            }
        }
    }
}

pub(super) fn icon(kind: IconKind, size: f32, color: Color) -> View {
    Custom::from_paint(Icon::new(kind, size, color)).build()
}

// ---------- planet canvas ----------
pub(super) fn backdrop(world: World, unit: f32, density: f32) -> View {
    // Size-keyed raster cache: the planet is rasterized
    // once at the exact physical pixel size it will be
    // displayed at (logical size x density), so the blit
    // is 1:1 and sharp at any window size or density.
    // The single-entry cache regenerates only when the
    // world or the physical size changes; oversized
    // targets fall back to live vector paint.
    let art = PlanetArt {
        unit,
        tint: world.tint,
    };
    let (logical_w, logical_h) = art.measure();
    let density = if density.is_finite() && density > 0.0 {
        density
    } else {
        1.0
    };
    let scaled = PlanetArt {
        unit: unit * density,
        tint: world.tint,
    };
    let (px_w, px_h) = scaled.measure();
    if px_w == 0 || px_h == 0 || px_w > 2048 || px_h > 2048 {
        return Custom::from_paint(art).build();
    }
    let index = WORLDS
        .iter()
        .position(|w| w.name == world.name)
        .unwrap_or(0);
    struct CacheEntry {
        world: usize,
        px_w: usize,
        px_h: usize,
        bytes: std::sync::Arc<[u8]>,
    }
    static CACHE: std::sync::Mutex<Option<CacheEntry>> = std::sync::Mutex::new(None);
    let bytes = {
        let mut guard = CACHE.lock().unwrap();
        let hit = guard
            .as_ref()
            .filter(|entry| entry.world == index && entry.px_w == px_w && entry.px_h == px_h)
            .map(|entry| entry.bytes.clone());
        match hit {
            Some(bytes) => bytes,
            None => {
                let rendered = (|| {
                    let mut frame = kairux::Frame::new(px_w, px_h, BG).ok()?;
                    frame.render(&Custom::from_paint(scaled).build()).ok()?;
                    Some(
                        frame
                            .pixels()
                            .iter()
                            .flat_map(|c| [c.0, c.1, c.2])
                            .collect::<Vec<u8>>(),
                    )
                })();
                match rendered {
                    Some(vec) => {
                        let arc: std::sync::Arc<[u8]> =
                            std::sync::Arc::from(vec.into_boxed_slice());
                        *guard = Some(CacheEntry {
                            world: index,
                            px_w,
                            px_h,
                            bytes: arc.clone(),
                        });
                        arc
                    }
                    None => return Custom::from_paint(art).build(),
                }
            }
        }
    };
    match kairux::widgets::RgbImage::new_shared(bytes, px_w, px_h) {
        Some(image) => image.cover(logical_w, logical_h).build(),
        None => Custom::from_paint(art).build(),
    }
}
// Authored in a 700x640 unit space; `unit` scales every
// coordinate so the same drawing fits any viewport width
// (see Metrics::planet_unit).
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

struct PlanetArt {
    tint: Color,
    unit: f32,
}

impl CustomPaint for PlanetArt {
    fn measure(&self) -> (usize, usize) {
        (
            ((700.0 * self.unit) as usize).max(1),
            ((640.0 * self.unit) as usize).max(1),
        )
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let u = self.unit;
        let (w, h) = (700.0 * u, 640.0 * u);
        // Stars (deterministic LCG field).
        let mut state: u32 = 0x1234_5678;
        let mut next = move || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            ((state >> 8) & 0xff) as f32 / 255.0
        };
        for _ in 0..90 {
            let (x, y) = (next() * w, next() * h);
            let a = 40 + (next() * 160.0) as u8;
            canvas.draw_circle(
                Point::new(x, y),
                1.35,
                &paint_fill(rgba(Color(255, 255, 255), a)),
            );
        }
        let center = Point::new(350.0 * u, 320.0 * u);
        let r = 248.0 * u;
        // Fade to the exact surface colour before the canvas boundary.
        let halo = Brush::RadialGradient {
            center,
            radius: 318.0 * u,
            stops: vec![
                GradientStop {
                    position: 0.77,
                    color: self.tint,
                    alpha: 94,
                },
                GradientStop {
                    position: 0.84,
                    color: self.tint,
                    alpha: 31,
                },
                GradientStop {
                    position: 1.0,
                    color: self.tint,
                    alpha: 0,
                },
            ],
        };
        canvas.draw_circle(
            center,
            318.0 * u,
            &Paint {
                brush: halo,
                ..Paint::default()
            },
        );
        // Orbit ellipse (behind planet on the far side is fine
        // to draw first: single stroke loop).
        let mut orbit_path = Path::new();
        for i in 0..=72 {
            let p = orbit(u, i as f32 / 72.0);
            if i == 0 {
                orbit_path.move_to(p);
            } else {
                orbit_path.line_to(p);
            }
        }
        canvas.draw_path(
            &orbit_path,
            &paint_stroke(rgba(Color(188, 220, 255), 106), 1.6),
        );
        canvas.draw_circle(center, r + 5.0 * u, &paint_fill(rgba(CYAN, 48)));
        canvas.draw_circle(center, r + 1.5 * u, &paint_fill(rgba(CYAN, 126)));
        // Planet sphere: radial gradient, light from upper-left.
        let sphere_brush = Brush::RadialGradient {
            center: Point::new(center.x - 72.0 * u, center.y - 88.0 * u),
            radius: 450.0 * u,
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: Color(234, 246, 255),
                    alpha: 255,
                },
                GradientStop {
                    position: 0.38,
                    color: self.tint,
                    alpha: 255,
                },
                GradientStop {
                    position: 0.68,
                    color: Color(34, 73, 127),
                    alpha: 255,
                },
                GradientStop {
                    position: 1.0,
                    color: Color(9, 16, 47),
                    alpha: 255,
                },
            ],
        };
        canvas.draw_circle(
            center,
            r,
            &Paint {
                brush: sphere_brush,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
        // Project thin cloud bands onto the visible hemisphere.
        let (sin, cos) = (-0.28_f32).sin_cos();
        for (latitude, depth, opacity) in [
            (-0.71_f32, 0.055, 30),
            (-0.59, 0.014, 46),
            (-0.32, 0.11, 32),
            (-0.17, 0.026, 42),
            (0.06, 0.012, 38),
            (0.18, 0.07, 29),
            (0.44, 0.12, 25),
            (0.63, 0.03, 44),
            (0.71, 0.05, 24),
        ] {
            let mut band = Path::new();
            for i in 0..=96 {
                let t = i as f32 * std::f32::consts::PI / 48.0;
                let y =
                    latitude + depth * t.sin() + 0.014 * (t.cos() * 9.0 + latitude * 12.0).sin();
                let x = t.cos() * (1.0 - y * y).sqrt();
                let z = t.sin().abs() * (1.0 - y * y).sqrt();
                let projected = 0.98 * y + 0.18 * z;
                let p = Point::new(
                    center.x + r * (x * cos - projected * sin),
                    center.y + r * (x * sin + projected * cos),
                );
                if i == 0 {
                    band.move_to(p);
                } else {
                    band.line_to(p);
                }
            }
            band.close();
            canvas.draw_path(&band, &paint_fill(rgba(INK, opacity)));
        }
        // Terminator shadow: right-limb arc + inner return
        // arc bulging right (light from upper-left).
        let mut shadow = Path::new();
        for i in 0..=24 {
            let a = (i as f32 / 24.0 - 0.5) * std::f32::consts::PI;
            let p = Point::new(center.x + r * a.cos(), center.y + r * a.sin());
            if i == 0 {
                shadow.move_to(p);
            } else {
                shadow.line_to(p);
            }
        }
        for i in (0..=24).rev() {
            let a = (i as f32 / 24.0 - 0.5) * std::f32::consts::PI;
            let p = Point::new(center.x + r * 0.45 * a.cos(), center.y + r * a.sin());
            shadow.line_to(p);
        }
        shadow.close();
        canvas.draw_path(&shadow, &paint_fill(rgba(Color(3, 6, 14), 112)));
        // Moon on the orbit (outside the disc, lower right).
        let moon = orbit(u, 0.16);
        let moon_brush = Brush::RadialGradient {
            center: Point::new(moon.x - 5.0 * u, moon.y - 6.0 * u),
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
            moon,
            15.0 * u,
            &Paint {
                brush: moon_brush,
                style: PaintStyle::Fill,
                ..Paint::default()
            },
        );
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

pub(super) struct WaveArt {
    pub(super) phase: f32,
}
impl CustomPaint for WaveArt {
    fn measure(&self) -> (usize, usize) {
        (220, 96)
    }
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let corner = paint_stroke(rgba(Color(255, 255, 255), 120), 1.5);
        let (x0, y0, x1, y1) = (14.0f32, 14.0f32, 206.0f32, 82.0f32);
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
        let mid = 48.0f32;
        for i in 0..41 {
            let fx = i as f32;
            let env = (-((fx - 20.0) / 13.0).powi(2)).exp();
            let v = (fx * 0.55 + self.phase * 2.0 * std::f32::consts::TAU).sin() * 0.6
                + (fx * 0.13 - self.phase * std::f32::consts::TAU).sin() * 0.4;
            let h = (6.0 + env * (10.0 + v.abs() * 22.0)).min(34.0);
            let x = 24.0 + fx * 4.3;
            canvas.draw_line(
                Point::new(x, mid - h / 2.0),
                Point::new(x, mid + h / 2.0),
                &paint_stroke(rgba(CYAN, 210), 2.0),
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
