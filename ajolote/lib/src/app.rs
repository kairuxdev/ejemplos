//! A 3D axolotl to turn, touch and dress in other colors. The
//! model, its pictures and its movement are code of this project
//! drawn by Kairux; there are no model files.

#[path = "axolotl.rs"]
mod axolotl;
#[path = "rig.rs"]
mod rig;
#[path = "sculpt.rs"]
mod sculpt;
#[path = "skin.rs"]
mod skin;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use kairux::prelude::*;
use kairux::runtime::TickOutcome;
use kairux::widgets::ComponentVariant;
use kairux::{Camera, CameraProjection, SceneError, SpatialPlacement, SpatialView, Vec3};

use axolotl::Model;
use rig::{JUMP_SECONDS, Moment, WAVE_SECONDS};
use skin::SKINS;

const TOP: Color = Color(38, 24, 74);
const BOTTOM: Color = Color(10, 8, 22);
const PANEL: Color = Color(30, 22, 54);
const INK: Color = Color(240, 234, 255);
const MUTED: Color = Color(178, 164, 214);
const CORAL: Color = Color(255, 112, 88);

const NO_GPU: &str = "El ajolote necesita una tarjeta gráfica con Vulkan.";

const FIELD_OF_VIEW: f32 = 0.62;
/// Turn, height and distance of the camera at first.
const YAW: f32 = -0.55;
const PITCH: f32 = 0.16;
const DISTANCE: f32 = 9.4;

#[derive(Clone)]
pub struct App {
    moment: Signal<Moment>,
    paused: Signal<bool>,
    skin: Signal<usize>,
    yaw: Signal<f32>,
    pitch: Signal<f32>,
    distance: Signal<f32>,
    placement: SpatialPlacement,
    /// Set by the first build, which knows the preferences.
    started: Arc<AtomicBool>,
}

/// Sculpted when it is first shown and kept, so that the GPU gets
/// it once.
fn model() -> Result<&'static Model, String> {
    static MODEL: OnceLock<Result<Model, SceneError>> = OnceLock::new();
    let made = MODEL.get_or_init(Model::new).as_ref();
    made.map_err(|error| format!("No se pudo crear el modelo: {error}"))
}

impl App {
    pub fn new() -> Self {
        Self {
            moment: Signal::new(Moment::default()),
            paused: Signal::new(false),
            skin: Signal::new(0),
            yaw: Signal::new(YAW),
            pitch: Signal::new(PITCH),
            distance: Signal::new(DISTANCE),
            placement: SpatialPlacement::new(),
            started: Arc::default(),
        }
    }

    fn jump(&self) {
        let moment = self.moment.get();
        if moment.jump.is_none() {
            self.moment.set(Moment {
                jump: Some(0.0),
                ..moment
            });
        }
    }

    fn wave(&self) {
        let moment = self.moment.get();
        if moment.wave.is_none() {
            self.moment.set(Moment {
                wave: Some(0.0),
                ..moment
            });
        }
    }

    /// The camera for a view of this shape. Tall windows see it
    /// from farther away, so that it fits.
    fn camera(&self, ctx: &mut BuildContext, aspect: f32) -> Option<Camera> {
        let (yaw, pitch) = (ctx.observe(&self.yaw), ctx.observe(&self.pitch));
        let distance = ctx.observe(&self.distance) / (aspect / 1.05).min(1.0);
        let target = Vec3::new(0.0, 0.92, -0.35);
        let away = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        let projection = CameraProjection::Perspective {
            fov_y_radians: FIELD_OF_VIEW,
        };
        Camera::look_at(target + away * distance, target, projection, 0.1, 80.0)
    }

    fn stage(&self, ctx: &mut BuildContext) -> View {
        let viewport = ctx.viewport();
        let (width, height) = (viewport.available_width(), viewport.available_height());
        if !ctx.diagnostics().backend.starts_with("gpu") {
            return notice(NO_GPU);
        }
        let moment = ctx.observe(&self.moment);
        let skin = ctx.observe(&self.skin);
        let camera = self.camera(ctx, width / height.max(1.0));
        let model = match model() {
            Ok(model) => model,
            Err(error) => return notice(error),
        };
        let (Some(camera), Ok(scene)) = (camera, model.scene(skin, moment)) else {
            return notice("No se pudo crear la escena.");
        };
        let scene = Arc::new(scene);
        let view = SpatialView::new(model.store.clone(), scene.clone(), camera.clone())
            .size(width as usize, height as usize)
            .placement(&self.placement)
            .semantics_label("Ajolote en 3D")
            .build();
        let (app, yaw, pitch) = (self.clone(), self.yaw.clone(), self.pitch.clone());
        GestureDetector::new()
            .key(WidgetKey::new("ajolote", "stage"))
            .on_tap(move |event| {
                let touched = app
                    .placement
                    .pick(&model.store, &scene, &camera, event.position)
                    .and_then(|report| report.hit);
                if touched.is_some() {
                    app.jump();
                }
            })
            .on_pan_update(move |event| {
                let turned = yaw.get() - event.delta.0 * 0.008;
                yaw.set(turned.rem_euclid(std::f32::consts::TAU));
                pitch.set((pitch.get() + event.delta.1 * 0.006).clamp(-0.08, 1.35));
            })
            .child(view)
            .build(ctx)
    }

    fn controls(&self, theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        let chosen = ctx.observe(&self.skin);
        let paused = ctx.observe(&self.paused);
        let button = |label: &str, main: bool| {
            let variant = if main {
                ComponentVariant::Primary
            } else {
                ComponentVariant::Secondary
            };
            Button::new(label).variant_with_theme(theme, variant)
        };
        let mut bar = Wrap::new().spacing(8);
        for (index, skin) in SKINS.iter().enumerate() {
            let signal = self.skin.clone();
            let choice = button(skin.name, index == chosen).selected(index == chosen);
            bar = bar.child(choice.callback(ctx, &format!("skin-{index}"), move || {
                signal.set(index);
            }));
        }
        let zoom = |factor: f32| {
            let distance = self.distance.clone();
            move || {
                distance.set((distance.get() * factor).clamp(4.5, 15.0));
            }
        };
        let (jumper, waver, back) = (self.clone(), self.clone(), self.clone());
        let pause = self.paused.clone();
        let pause_label = if paused { "Seguir" } else { "Pausa" };
        bar.child(button("Saltar", false).callback(ctx, "jump", move || jumper.jump()))
            .child(button("Saludar", false).callback(ctx, "wave", move || waver.wave()))
            .child(button(pause_label, false).callback(ctx, "pause", move || {
                pause.set(!pause.get());
            }))
            .child(button("Acercar", false).callback(ctx, "in", zoom(0.85)))
            .child(button("Alejar", false).callback(ctx, "out", zoom(1.18)))
            .child(button("Centrar", false).callback(ctx, "center", move || {
                back.yaw.set(YAW);
                back.pitch.set(PITCH);
                back.distance.set(DISTANCE);
            }))
            .build()
    }
}

fn notice(text: impl Into<String>) -> View {
    Center::new(Text::new(text).color(INK)).build()
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        let config: AppConfig = "title = Ajolote\nwidth = 1100\nheight = 760\n".parse()?;
        Ok(config.with_theme(theme()))
    }

    fn build(&self, _: &MaterialTheme) -> View {
        // The hosts always build with a context.
        Column::new().build()
    }

    fn build_with_context(&self, theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        // Whoever prefers less motion starts still and can resume.
        if !self.started.swap(true, Ordering::Relaxed) && ctx.reduced_motion() {
            self.paused.set(true);
        }
        let app = self.clone();
        // Only the scene is built again for each frame.
        let stage = ctx.retained("stage", move |ctx| app.stage(ctx));
        let width = ctx.viewport().available_width() as usize;
        let controls = self.controls(theme, ctx);
        // The box, unlike `View::width`, also decides where the
        // buttons go to the next row.
        let width = width.saturating_sub(48).min(900);
        let controls = controls.constrained(BoxConstraints::new(0, Some(width), 0, None));
        let title = Column::new()
            .spacing(2)
            .child(Text::new("Ajolote").size(30.0).color(INK))
            .child(
                Text::new("Arrastra para girarlo y tócalo para que salte.")
                    .size(14.0)
                    .color(MUTED),
            )
            .build();
        Stack::new()
            .child(stage)
            .child(Positioned::new(title).left(24).top(20))
            .child(Positioned::new(controls).left(24).bottom(20))
            .build()
            .gradient(TOP, BOTTOM)
    }

    fn wants_periodic_ticks(&self) -> bool {
        let moment = self.moment.get();
        !self.paused.get() || moment.jump.is_some() || moment.wave.is_some()
    }

    fn tick(&mut self, elapsed: Duration) -> TickOutcome {
        if self.wants_periodic_ticks() {
            // After a stall the movement goes on from where it was.
            let elapsed = elapsed.as_secs_f32().min(0.1);
            let Moment { time, jump, wave } = self.moment.get();
            let next =
                |from: Option<f32>, last: f32| from.map(|t| t + elapsed).filter(|t| *t < last);
            // A pause does not stop what it was told to do.
            let moving = if self.paused.get() { 0.0 } else { elapsed };
            self.moment.set(Moment {
                time: time + moving,
                jump: next(jump, JUMP_SECONDS),
                wave: next(wave, WAVE_SECONDS),
            });
        }
        // The signal already rebuilds the scene.
        TickOutcome::new(false, self.wants_periodic_ticks())
    }
}

fn theme() -> MaterialTheme {
    MaterialTheme::dark().derived(|theme| {
        let colors = &mut theme.colors;
        colors.surface = BOTTOM;
        colors.on_surface = INK;
        colors.on_surface_variant = MUTED;
        colors.elevated = PANEL;
        colors.primary = CORAL;
        colors.on_primary = Color(40, 10, 20);
        colors.primary_container = Color(116, 44, 60);
        colors.on_primary_container = INK;
        colors.secondary_container = Color(58, 44, 98);
        colors.on_secondary_container = INK;
    })
}
