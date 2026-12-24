//! Theme, page frame and the pieces that pages share.

use std::sync::Arc;

use kairux::prelude::*;
use kairux::widgets::{Custom, Dialog, DialogAction, OverlayKind, RgbImage, overlay_host};
use kairux::{
    ComponentStyle, ComponentVariant, CrossAxisAlignment, CustomPaint, LinearProgressIndicator,
    MainAxisAlignment,
};

use super::art::{IconKind, MoonDisc, OrbitLine, Satellite, icon, orbit, planet_raster};
use super::bindings::store;
use super::model::{MissionStatus, Order, WORLDS};
use super::routes::{self, SECTIONS};
use super::store::Store;

pub const BG: Color = Color(6, 10, 21);
pub const PANEL: Color = Color(12, 20, 36);
pub const PANEL_TOP: Color = Color(23, 37, 61);
pub const LINE: Color = Color(43, 63, 91);
pub const INK: Color = Color(232, 238, 247);
pub const MUTED: Color = Color(157, 174, 199);
pub const CYAN: Color = Color(125, 211, 252);
pub const TEAL: Color = Color(127, 215, 224);
const AMBER: Color = Color(252, 196, 108);
const GREEN: Color = Color(134, 224, 164);
const RED: Color = Color(248, 138, 138);

pub const CENTER: CrossAxisAlignment = CrossAxisAlignment::Center;

const ABORT_CONFIRM: ButtonId = ButtonId(9001);
const ABORT_CANCEL: ButtonId = ButtonId(9002);

pub fn theme() -> MaterialTheme {
    MaterialTheme::dark().derived(|theme| {
        let colors = &mut theme.colors;
        colors.surface = BG;
        colors.on_surface = INK;
        colors.on_surface_variant = MUTED;
        colors.elevated = PANEL;
        colors.primary = CYAN;
        colors.on_primary = Color(8, 20, 34);
        colors.primary_container = Color(15, 47, 71);
        colors.on_primary_container = CYAN;
        colors.secondary_container = Color(24, 38, 60);
        colors.on_secondary_container = INK;
    })
}

// ---------- layout ----------

/// Sizes derived from the space the window really has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub width: usize,
    pub pad: usize,
    pub compact: bool,
    pub title: f32,
    pub hero_height: usize,
    /// Scale of the planet, which is drawn on 700 x 640.
    pub planet: f32,
}

impl Metrics {
    pub fn of(ctx: &BuildContext) -> Self {
        let viewport = ctx.viewport();
        Self::new(
            viewport.available_width() as usize,
            viewport.available_height() as usize,
        )
    }

    pub fn new(width: usize, height: usize) -> Self {
        let pad = if width < 640 { 14 } else { 24 };
        let inner = width.saturating_sub(2 * pad);
        let compact = inner < 760;
        let title = match inner {
            _ if compact => 44.0,
            ..1024 => 52.0,
            _ => 66.0,
        };
        let hero = (height as f32 - 346.0).clamp(362.0, 680.0);
        let planet = if compact {
            (inner as f32 / 700.0).min(0.72)
        } else {
            ((inner as f32 - 6.0 * title - 148.0) / 700.0).min(hero / 640.0)
        };
        Self {
            width: inner,
            pad,
            compact,
            title,
            hero_height: hero as usize,
            planet,
        }
    }

    /// Columns of at least `min_width` that fit, up to `max`.
    pub fn columns(&self, min_width: usize, max: usize) -> usize {
        ((self.width + 14) / (min_width + 14)).clamp(1, max)
    }
}

/// Columns of the same width across the page.
pub fn grid(metrics: Metrics, columns: usize, cells: Vec<View>) -> View {
    let width = (metrics.width - 14 * (columns - 1)) / columns;
    let mut rows = Vec::new();
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        rows.push(cells.by_ref().take(columns).collect::<Vec<View>>());
    }
    ui! {
        Column {
            stretch: true
            spacing: 14
            for row in rows {
                Row {
                    spacing: 14
                    for cell in row { SizedBox { width: width Row { Expanded(cell) {} } } }
                }
            }
        }
    }
}

/// Places a view that is already built inside `ui!`.
pub fn view(view: View) -> View {
    view
}

pub fn paint(painter: impl CustomPaint + 'static) -> View {
    Custom::from_paint(painter).build()
}

// ---------- page frame ----------

/// Frame of every page: top bar, scroll and the open dialog.
pub fn page(ctx: &mut BuildContext, get: &Get, content: View) -> View {
    let store = store(ctx);
    let metrics = Metrics::of(ctx);
    bind_back(ctx, &store, get);
    let bar = top_bar(ctx, &store, get);
    let screen = ui!(ctx;
        // The empty box is the smallest window the app accepts.
        Stack {
            Container { min_width: 320 min_height: 180 }
            Scaffold {
                background: BG
                body: Column {
                    stretch: true
                    padding: metrics.pad
                    spacing: 18
                    view(bar) {}
                    Expanded {
                        ScrollView(store.scroll.scroll_id()) {
                            controller: store.scroll.clone()
                            view(content) {}
                        }
                    }
                }
            }
        }
    );
    abort_dialog(ctx, &store, screen)
}

/// Back and Escape return to the page below.
fn bind_back(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get) {
    let key = WidgetKey::new("nivora", "back");
    ctx.state(&key, || ());
    let (store, get) = (store.clone(), get.clone());
    ctx.bind_back(key, move |_: &mut ()| {
        let opened = get.can_back();
        if opened {
            routes::back(&store, &get);
        }
        opened
    });
}

fn top_bar(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get) -> View {
    let (store, get) = (store.clone(), get.clone());
    ctx.retained("top-bar", move |ctx| {
        let compact = Metrics::of(ctx).compact;
        let sections = sections(ctx, &store, &get, compact);
        let playback = playback(ctx, &store);
        if compact {
            ui! {
                Column {
                    stretch: true
                    spacing: 10
                    Row { cross_alignment: CENTER view(brand()) {} Spacer {} view(playback) {} }
                    view(sections) {}
                }
            }
        } else {
            ui! {
                Row {
                    cross_alignment: CENTER
                    view(brand()) {}
                    Spacer {}
                    view(sections) {}
                    Spacer {}
                    view(playback) {}
                }
            }
        }
    })
}

fn brand() -> View {
    ui! {
        Row {
            spacing: 10
            cross_alignment: CENTER
            icon(IconKind::Logo, 30.0, CYAN) {}
            Text("N I V O R A") { size: 18 weight: FontWeight::Bold color: INK }
        }
    }
}

fn sections(ctx: &mut BuildContext, store: &Arc<Store>, get: &Get, compact: bool) -> View {
    let route = get.current_route();
    let links = SECTIONS.map(|(label, target)| {
        let (store, get) = (store.clone(), get.clone());
        // Pages opened over a section belong to it.
        let selected = route.starts_with(target);
        ctx.with_component(target, |ctx| {
            ui!(ctx; Button(label) {
                variant: ComponentVariant::Ghost
                selected: selected
                text_color: if selected { CYAN } else { MUTED }
                text_style: TextStyle::new(if compact { 12.0 } else { 14.0 }).weight(FontWeight::Bold)
                padding: if compact { 7 } else { 10 }
                rounded: 10
                min_height: 34
                on_click: move || routes::open_section(&store, &get, target)
            })
        })
    });
    ui! {
        Row {
            spacing: if compact { 4 } else { 16 }
            for link in links { view(link) {} }
        }
    }
}

fn playback(ctx: &mut BuildContext, store: &Arc<Store>) -> View {
    let (paused, speed) = (store.paused.clone(), store.speed.clone());
    let label = if ctx.observe(&paused) {
        "Play"
    } else {
        "Pause"
    };
    let rate = format!("{}x", ctx.observe(&speed));
    let toggle = small_action(ctx, "playback", label, false, move || {
        paused.update(|paused| *paused = !*paused)
    });
    let faster = small_action(ctx, "speed", &rate, false, move || {
        speed.update(|speed| *speed = if *speed == 4 { 1 } else { *speed * 2 })
    });
    ui! { Row { spacing: 6 view(toggle) {} view(faster) {} } }
}

/// Asks before losing a crew. Shown over any page.
fn abort_dialog(ctx: &mut BuildContext, store: &Arc<Store>, screen: View) -> View {
    let mission = ctx
        .observe(&store.aborting)
        .and_then(|id| store.mission(id));
    let Some(mission) = mission else {
        return screen;
    };
    let key = WidgetKey::new("nivora", "abort");
    ctx.state(&key, || ());
    let id = mission.id;
    let confirm = store.clone();
    ctx.bind_button(ABORT_CONFIRM, key.clone(), move |_: &mut ()| {
        confirm.aborting.set(None);
        confirm.order(id, Order::Abort);
        true
    });
    let cancel = store.aborting.clone();
    ctx.bind_button(ABORT_CANCEL, key.clone(), move |_: &mut ()| {
        cancel.set(None)
    });
    let escape = store.aborting.clone();
    ctx.bind_back(key, move |_: &mut ()| escape.set(None));
    let dialog = Dialog::new()
        .kind(OverlayKind::AlertDialog)
        // Lighter than the panels, to stand out over the dimmed page.
        .themed_with(&theme().derived(|theme| theme.colors.elevated = PANEL_TOP))
        .title(format!("Abort {}?", mission.name))
        .content(paragraph(
            "The crew returns to base and the mission cannot be resumed.",
        ))
        .action(DialogAction::new("Keep flying", ABORT_CANCEL).variant(ComponentVariant::Ghost))
        .action(DialogAction::new("Abort mission", ABORT_CONFIRM).variant(ComponentVariant::Danger))
        .overlay(ctx);
    let viewport = ctx.viewport();
    overlay_host(screen, &viewport, vec![dialog], ABORT_CANCEL)
}

// ---------- controls ----------

/// Button with a callback. `name` identifies it among its siblings.
pub fn action(
    ctx: &mut BuildContext,
    name: impl Into<String>,
    label: &str,
    variant: ComponentVariant,
    enabled: bool,
    run: impl FnMut() + Send + 'static,
) -> View {
    ctx.with_component(name, |ctx| {
        ui!(ctx; Button(label) {
            variant: variant
            enabled: enabled
            rounded: 999
            padding: 11
            min_height: 38
            callback: run
        })
    })
}

/// Compact button for bars, filters and lists.
pub fn small_action(
    ctx: &mut BuildContext,
    name: impl Into<String>,
    label: &str,
    selected: bool,
    run: impl FnMut() + Send + 'static,
) -> View {
    ctx.with_component(name, |ctx| {
        ui!(ctx; Button(label) {
            variant: ComponentVariant::Secondary
            selected: selected
            text_style: TextStyle::new(12.0).weight(FontWeight::Bold)
            text_color: if selected { CYAN } else { INK }
            rounded: 9
            padding: 9
            min_height: 32
            callback: run
        })
    })
}

/// One button per world.
pub fn world_picker(
    ctx: &mut BuildContext,
    name: &str,
    selected: usize,
    pick: impl Fn(usize) + Send + Sync + 'static,
) -> View {
    let pick = Arc::new(pick);
    let choices = ctx.with_component(name, |ctx| {
        std::array::from_fn::<_, { WORLDS.len() }, _>(|index| {
            let pick = pick.clone();
            let world = WORLDS[index].name;
            small_action(ctx, world, world, index == selected, move || pick(index))
        })
    });
    wrap(choices)
}

pub fn wrap(views: impl IntoIterator<Item = View>) -> View {
    ui! {
        Wrap {
            spacing: 8
            for item in views { view(item) {} }
        }
    }
}

// ---------- content ----------

pub fn heading(text: impl Into<String>) -> View {
    ui! { Text(text) { size: 22 weight: FontWeight::Bold color: INK heading: true } }
}

pub fn caption(text: impl Into<String>) -> View {
    ui! { Text(text) { size: 12 weight: FontWeight::Bold color: CYAN } }
}

pub fn paragraph(text: impl Into<String>) -> View {
    ui! { Text(text) { size: 14 color: MUTED wrap: TextWrap::Word } }
}

pub fn small(text: impl Into<String>) -> View {
    ui! { Text(text) { size: 12 color: MUTED wrap: TextWrap::Word } }
}

pub fn strong(text: impl Into<String>) -> View {
    ui! { Text(text) { size: 16 weight: FontWeight::Bold color: INK wrap: TextWrap::Word } }
}

/// Room for a sentence in one-line fields, if the window has it.
pub fn field_style(metrics: Metrics) -> ComponentStyle {
    // Beside the field go the margins of its panel or an icon.
    ComponentStyle::new().min_width(320.min(metrics.width.saturating_sub(80)))
}

/// Raised box that groups one subject.
pub fn panel(min_height: usize, child: View) -> View {
    ui! {
        Column {
            stretch: true
            min_height: min_height
            padding: 14
            gradient: (PANEL_TOP, PANEL)
            outline: LINE
            rounded: 16
            view(child) {}
        }
    }
}

/// Name and value on one line.
pub fn fact(name: &str, value: impl Into<String>) -> View {
    ui! {
        Row {
            main_alignment: MainAxisAlignment::SpaceBetween
            spacing: 12
            Text(name) { size: 13 color: MUTED }
            Text(value) { size: 13 weight: FontWeight::Bold color: INK }
        }
    }
}

pub fn status_color(status: MissionStatus) -> Color {
    match status {
        MissionStatus::Planned => MUTED,
        MissionStatus::EnRoute => CYAN,
        MissionStatus::OnHold => AMBER,
        MissionStatus::Arrived => GREEN,
        MissionStatus::Aborted => RED,
    }
}

pub fn status_mark(status: MissionStatus) -> View {
    let color = status_color(status);
    ui! {
        Row {
            spacing: 7
            cross_alignment: CENTER
            Container { width: 7 height: 7 background: color rounded: 4 }
            Text(status.label()) { size: 12 weight: FontWeight::Bold color: color }
        }
    }
}

pub fn progress(label: &str, value: f32, color: Color) -> View {
    LinearProgressIndicator::new(value)
        .thickness(5)
        .track_color(LINE)
        .progress_color(color)
        .semantics_label(label)
        .build()
}

/// The selected world, turning, with its moon and a satellite.
pub fn planet(ctx: &mut BuildContext, store: &Arc<Store>, unit: f32) -> View {
    let surface_store = store.clone();
    let surface = ctx.retained("planet", move |ctx| {
        let world = WORLDS[ctx.observe(&surface_store.world)];
        let turn = ctx.observe(&surface_store.phase) * std::f32::consts::TAU;
        let density = ctx.viewport().density;
        let (bytes, px_w, px_h, width, height) = planet_raster(world, unit, density, turn);
        match RgbImage::new_shared(bytes, px_w, px_h) {
            Some(image) => image
                .cover(width, height)
                .semantics_label(format!("{} surface", world.name))
                .build(),
            None => ui! { SizedBox { size: (width, height) } },
        }
    });
    let phase = store.phase.clone();
    let satellite = ctx.retained("satellite", move |ctx| {
        let at = orbit(unit, ctx.observe(&phase));
        ui! {
            Positioned(paint(Satellite)) {
                left: (at.x - 9.0).round()
                top: (at.y - 9.0).round()
            }
        }
    });
    let moon = orbit(unit, 0.16);
    ui! {
        Stack {
            view(surface) {}
            paint(OrbitLine { unit }) {}
            Positioned(paint(MoonDisc { unit })) {
                left: (moon.x - 15.0 * unit).max(0.0)
                top: (moon.y - 15.0 * unit).max(0.0)
            }
            view(satellite) {}
        }
    }
}
