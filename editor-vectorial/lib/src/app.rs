//! Editor Vectorial Kairux — real-app validation vehicle for
//! Phase 06D native GPU vector coverage. Uses only the
//! public API: custom vector painting (fills with both fill
//! rules, strokes with caps/joins, multi-stop gradients,
//! canvas transforms) plus the `VectorRasterMode` selection
//! applied through the `Application::vector_raster_mode`
//! hook. On the CPU backend the mode is inert; on Vulkan it
//! routes coverage generation between the hybrid CPU-mask
//! path and the native compute-shader path.

use kairux::{
    Brush, ButtonId, Color, CustomPaint, FillRule, Paint, PaintSink, Path, Point, Rect, State,
    StrokeCap, StrokeJoin, VectorRasterMode, View,
    app::{AppConfig, Application},
    material::{MaterialApp, MaterialTheme, Scaffold},
    widgets::{Column, Custom, Row, Text, Widget},
};

const MODE_BUTTON: ButtonId = ButtonId(1);
const MOVE_BUTTON: ButtonId = ButtonId(2);
const DENSITY_BUTTON: ButtonId = ButtonId(3);
const THEME_BUTTON: ButtonId = ButtonId(4);

fn mode_of(index: u32) -> VectorRasterMode {
    match index % 3 {
        1 => VectorRasterMode::Gpu,
        2 => VectorRasterMode::Hybrid,
        _ => VectorRasterMode::Auto,
    }
}

fn mode_label(index: u32) -> &'static str {
    match index % 3 {
        1 => "GPU (compute)",
        2 => "Híbrido (CPU)",
        _ => "Auto",
    }
}

struct LogoPaint {
    offset: f32,
    motif_rows: u32,
}

impl CustomPaint for LogoPaint {
    fn measure(&self) -> (usize, usize) {
        (360, 300)
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let ox = self.offset;
        // Gradient badge.
        let mut badge = Path::new();
        badge.add_circle(Point::new(90.0 + ox, 80.0), 52.0);
        canvas.draw_path(
            &badge,
            &Paint {
                brush: Brush::linear_multi(
                    Point::new(40.0 + ox, 30.0),
                    Point::new(140.0 + ox, 130.0),
                    vec![
                        kairux::GradientStop::new(0.0, Color(255, 90, 70)),
                        kairux::GradientStop::new(0.55, Color(255, 170, 60)),
                        kairux::GradientStop::new(1.0, Color(230, 60, 160)),
                    ],
                ),
                ..Paint::default()
            },
        );
        // EvenOdd ring (hollow center).
        let mut ring = Path::new();
        ring.add_circle(Point::new(250.0 - ox * 0.5, 80.0), 44.0);
        ring.add_circle(Point::new(250.0 - ox * 0.5, 80.0), 20.0);
        let mut ring_paint = Paint::solid(Color(40, 170, 230));
        ring_paint.fill_rule = FillRule::EvenOdd;
        canvas.draw_path(&ring, &ring_paint);
        // Bezier swoosh strokes with round joins/caps.
        let mut swoosh = Path::new();
        swoosh.move_to(Point::new(30.0, 190.0));
        swoosh.cubic_to(
            Point::new(110.0, 120.0 + ox * 0.4),
            Point::new(210.0, 240.0 - ox * 0.3),
            Point::new(300.0, 160.0),
        );
        let mut stroke = Paint::stroke(Color(50, 200, 120), 10.0);
        stroke.join = StrokeJoin::Round;
        stroke.cap = StrokeCap::Round;
        canvas.draw_path(&swoosh, &stroke);
        let mut swoosh2 = Path::new();
        swoosh2.move_to(Point::new(30.0, 230.0));
        swoosh2.cubic_to(
            Point::new(120.0, 170.0),
            Point::new(220.0, 260.0),
            Point::new(310.0, 200.0 + ox * 0.3),
        );
        let mut stroke2 = Paint::stroke(Color(90, 120, 255), 5.0);
        stroke2.opacity = 190;
        canvas.draw_path(&swoosh2, &stroke2);
        // Rotated diamond through the canvas transform.
        canvas.save();
        canvas.translate(kairux::Vector::new(308.0, 246.0));
        canvas.rotate(0.6);
        let mut diamond = Path::new();
        diamond.add_rect(Rect::new(-26.0, -15.0, 52.0, 30.0));
        canvas.draw_path(&diamond, &Paint::solid(Color(250, 220, 80)));
        canvas.restore();
        // Repeated triangle motif (many small unique paths).
        for row in 0..self.motif_rows {
            for col in 0..12 {
                let x = 16.0 + col as f32 * 29.0;
                let y = 258.0 + row as f32 * 14.0;
                let mut tri = Path::new();
                tri.move_to(Point::new(x, y + 8.0));
                tri.line_to(Point::new(x + 9.0, y));
                tri.line_to(Point::new(x + 18.0, y + 8.0));
                tri.close();
                canvas.draw_path(&tri, &Paint::solid(Color(60, 210, 210)));
            }
        }
    }
}

pub(crate) struct App {
    mode: State<u32>,
    offset: State<u32>,
    motif_rows: State<u32>,
    dark: bool,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            mode: State::new(0),
            offset: State::new(0),
            motif_rows: State::new(2),
            dark: false,
        }
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!(
            "title = Editor Vectorial Kairux\ntheme = light\nfont = roboto\n",
            include_str!("../../desktop/window.rc"),
        )
        .parse()
    }

    fn vector_raster_mode(&self) -> Option<VectorRasterMode> {
        Some(mode_of(*self.mode.get()))
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let chosen = if self.dark {
            MaterialTheme::dark()
        } else {
            theme.clone()
        };
        let logo = LogoPaint {
            offset: *self.offset.get() as f32,
            motif_rows: *self.motif_rows.get(),
        };
        let body = Column::new()
            .spacing(8)
            .padding(12)
            .child(chosen.text(format!(
                "Cobertura vectorial: {}",
                mode_label(*self.mode.get())
            )))
            .child(Custom::from_paint(logo).build())
            .child(
                Row::new()
                    .spacing(6)
                    .child(theme.filled_tonal_button(
                        MODE_BUTTON,
                        format!("Modo: {}", mode_label(*self.mode.get())),
                    ))
                    .child(theme.filled_tonal_button(MOVE_BUTTON, "Mover"))
                    .child(theme.filled_tonal_button(DENSITY_BUTTON, "Densidad"))
                    .child(theme.filled_tonal_button(THEME_BUTTON, "Tema"))
                    .build(),
            )
            .child(chosen.text(
                "GPU/Auto: cobertura compute; Híbrido: CPU.",
            ))
            .build();
        MaterialApp::new(&chosen).build(|theme| {
            Scaffold::new(body).app_bar(theme.styled_text(
                "Editor Vectorial",
                theme.typography.title,
                theme.colors.on_surface,
            ))
        })
    }

    fn on_click(&mut self, id: ButtonId) {
        match id {
            MODE_BUTTON => {
                let next = (*self.mode.get() + 1) % 3;
                self.mode.set(next);
            }
            MOVE_BUTTON => {
                let next = (*self.offset.get() + 8) % 48;
                self.offset.set(next);
            }
            DENSITY_BUTTON => {
                let next = (*self.motif_rows.get() % 3) + 1;
                self.motif_rows.set(next);
            }
            THEME_BUTTON => {
                self.dark = !self.dark;
            }
            _ => {}
        }
    }
}
