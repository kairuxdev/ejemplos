//! Colors of the axolotl, painted as pictures by code.
//!
//! The skin is a chart, not a photo: across, from the belly to
//! the back; down, from the middle of a pale spot, through plain
//! skin, to the middle of a bright spot. Each vertex says where
//! it is in the chart, so the spots have sharp edges on a mesh
//! that knows nothing about them.

use std::sync::Arc;

use kairux::widgets::RgbImage;
use kairux::{Color, SpatialTexture, TextureWrap};

pub struct Skin {
    pub name: &'static str,
    belly: Color,
    side: Color,
    back: Color,
    /// Pale and bright spots.
    spots: [Color; 2],
    /// Branches of the gills, from the head to the tips.
    gill: [Color; 3],
    iris: Color,
}

pub const SKINS: [Skin; 4] = [
    Skin {
        name: "Kairux",
        belly: Color(226, 206, 232),
        side: Color(146, 124, 186),
        back: Color(70, 56, 108),
        spots: [Color(240, 236, 255), Color(255, 112, 88)],
        gill: [
            Color(74, 30, 170),
            Color(236, 64, 110),
            Color(255, 128, 112),
        ],
        iris: Color(136, 60, 255),
    },
    Skin {
        name: "Rosado",
        belly: Color(255, 236, 232),
        side: Color(255, 205, 205),
        back: Color(250, 178, 186),
        spots: [Color(255, 240, 238), Color(240, 140, 156)],
        gill: [
            Color(214, 70, 104),
            Color(236, 74, 104),
            Color(255, 120, 130),
        ],
        iris: Color(70, 120, 210),
    },
    Skin {
        name: "Silvestre",
        belly: Color(176, 170, 128),
        side: Color(104, 104, 66),
        back: Color(46, 50, 36),
        spots: [Color(206, 196, 128), Color(22, 26, 20)],
        gill: [Color(60, 54, 40), Color(120, 60, 62), Color(168, 84, 84)],
        iris: Color(200, 160, 50),
    },
    Skin {
        name: "Dorado",
        belly: Color(255, 240, 196),
        side: Color(255, 208, 96),
        back: Color(236, 160, 40),
        spots: [Color(255, 252, 226), Color(255, 126, 50)],
        gill: [
            Color(214, 96, 40),
            Color(250, 120, 70),
            Color(255, 164, 110),
        ],
        iris: Color(210, 60, 60),
    },
];

/// Place in the chart: `tone` from 0 at the belly to 1 at the
/// back, `spot` from -1 in a pale spot to 1 in a bright one.
pub fn chart(tone: f32, spot: f32) -> [f32; 2] {
    let inside = |value: f32| value.clamp(0.02, 0.98);
    [inside(tone), inside(0.5 + 0.5 * spot)]
}

impl Skin {
    pub fn body(&self) -> SpatialTexture {
        picture(128, 128, |tone, spot| {
            let plain = ramp([self.belly, self.side, self.back], tone);
            let depth = (spot * 2.0 - 1.0).abs();
            let color = self.spots[usize::from(spot > 0.5)];
            // Spots fade out towards the belly.
            let edge = smooth(0.46, 0.54, depth) * smooth(0.12, 0.45, tone);
            mix(plain, color, edge)
        })
    }

    pub fn gills(&self) -> SpatialTexture {
        picture(4, 128, |_, along| ramp(self.gill, along))
    }

    /// Stem of the gills, with faint rings.
    pub fn stem(&self) -> SpatialTexture {
        picture(4, 256, |_, along| {
            let ring = (along * 26.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let color = mix(self.side, self.gill[0], 0.45 + 0.5 * along);
            mix(color, Color(255, 255, 255), ring * 0.04)
        })
    }

    /// Fin: rosy by the body, almost white at the edge, with rays.
    pub fn fin(&self) -> SpatialTexture {
        let white = Color(255, 255, 255);
        let rosy = mix(self.side, self.gill[2], 0.35);
        let pale = mix(self.belly, self.gill[2], 0.14);
        picture(512, 64, |along, out| {
            let ray = (along * 46.0 * std::f32::consts::TAU + out * 5.0).sin() * 0.5 + 0.5;
            let color = ramp([rosy, pale, mix(pale, white, 0.35)], out);
            let color = mix(color, white, ray.powi(6) * 0.35 * smooth(0.0, 0.5, out));
            mix(color, white, 0.7 * smooth(0.9, 0.97, out))
        })
    }

    /// Eye with its middle at the top of the picture.
    pub fn eye(&self) -> SpatialTexture {
        let night = Color(10, 6, 20);
        picture(128, 128, |around, out| {
            let ray = (around * 34.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            // Darker above, as if in the shade of the lid.
            let height = (around * std::f32::consts::TAU).sin();
            let lit = mix(self.iris, Color(255, 255, 255), 0.12 * ray);
            let iris = mix(night, lit, smooth(0.8, -0.8, height) * 0.75 + 0.25);
            let inner = mix(night, iris, smooth(0.13, 0.17, out));
            mix(inner, night, smooth(0.27, 0.32, out))
        })
    }
}

/// Bandana: black, with a bright line inside its two lower sides
/// and a crab.
pub fn bandana() -> SpatialTexture {
    picture(512, 512, |u, v| {
        let (black, bright) = (Color(24, 22, 30), Color(255, 96, 52));
        // `u` keeps its width towards the tip, `x` does not.
        let x = (u - 0.5) * (1.0 - v);
        let edge = (0.5 - (u - 0.5).abs()) * (1.0 - v);
        let line = band(edge, 0.055, 0.009);
        let (body, eyes) = crab(x.abs() / 0.2, (v - 0.43) / 0.29);
        mix(mix(black, bright, line.max(body)), black, eyes)
    })
}

/// A crab from -1 to 1 in both ways, seen from the front, and its
/// eyes. `x` is the distance to its middle.
fn crab(x: f32, y: f32) -> (f32, f32) {
    let ball = |cx: f32, cy: f32, rx: f32, ry: f32| {
        let far = ((x - cx) / rx).hypot((y - cy) / ry);
        smooth(1.06, 0.98, far)
    };
    let line = |ax: f32, ay: f32, bx: f32, by: f32, wide: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let far = (x - ax - dx * t).hypot(y - ay - dy * t);
        smooth(wide + 0.02, wide - 0.01, far)
    };
    // The claw opens upwards.
    let open = smooth(0.03, 0.08, (x - 0.76).abs() + 0.35 * (y + 0.62));
    let claw = ball(0.76, -0.5, 0.2, 0.24) * if y < -0.5 { open } else { 1.0 };
    let parts = [
        ball(0.0, 0.05, 0.52, 0.32),
        claw,
        line(0.45, -0.05, 0.72, -0.32, 0.06),
        line(0.42, 0.12, 0.86, 0.1, 0.045),
        line(0.4, 0.2, 0.8, 0.34, 0.045),
        line(0.32, 0.26, 0.62, 0.54, 0.045),
        line(0.17, -0.2, 0.2, -0.38, 0.04),
    ];
    let eyes = ball(0.17, -0.02, 0.07, 0.1);
    (parts.into_iter().fold(0.0, f32::max), eyes)
}

/// 1 within `half` of `middle`, with soft edges.
fn band(value: f32, middle: f32, half: f32) -> f32 {
    smooth(half + 0.006, half, (value - middle).abs())
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color(part(a.0, b.0), part(a.1, b.1), part(a.2, b.2))
}

fn ramp([a, b, c]: [Color; 3], t: f32) -> Color {
    if t < 0.5 {
        mix(a, b, t * 2.0)
    } else {
        mix(b, c, t * 2.0 - 1.0)
    }
}

/// From 0 at `from` to 1 at `to`, which may be the lower one.
pub fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn picture(width: usize, height: usize, color: impl Fn(f32, f32) -> Color) -> SpatialTexture {
    let pixels: Arc<[u8]> = (0..width * height)
        .flat_map(|i| {
            let u = ((i % width) as f32 + 0.5) / width as f32;
            let v = ((i / width) as f32 + 0.5) / height as f32;
            let Color(r, g, b) = color(u, v);
            [r, g, b]
        })
        .collect();
    let image = RgbImage::new_shared(pixels, width, height).expect("three bytes a pixel");
    SpatialTexture::new(image).wrap(TextureWrap::Clamp)
}
