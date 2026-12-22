//! NIVORA — showcase app built with Kairux 0.0.5.
//! Dark space-dashboard UI: header nav, hero with a live
//! Canvas planet, stats rail, and five telemetry cards.
//! Data ticks in real time through the existing runtime
//! signals; edit this file while `kairux run linux` watches
//! and the layout reloads live.
//! The initial desktop size is only a preference. Layout follows the actual viewport.

#[path = "art.rs"]
mod art;
use art::{
    IconKind, LandscapeArt, MoonArt, MoonDisc, OrbitLine, Satellite, TrajectoryArt, WaveArt, icon,
    orbit, planet_raster,
};
use kairux::prelude::*;
use kairux::widgets::Custom;
use kairux::widgets::Signal;
use kairux::widgets::{ScrollController, ScrollView};
use std::sync::Mutex;
use std::time::Duration;

// ---------- palette ----------
const BG: Color = Color(6, 10, 21);
const PANEL: Color = Color(12, 20, 36);
const INK: Color = Color(232, 238, 247);
const MUTED: Color = Color(157, 174, 199);

const CYAN: Color = Color(125, 211, 252);

// ---------- live signals ----------
#[derive(Clone)]
struct Live {
    navigation: Navigation,
    paused: Signal<bool>,
    speed: Signal<u32>,
    world: Signal<usize>,
    phase: Signal<f32>,
    seconds_left: Signal<u32>,
    missions: Signal<u32>,
    distance: Signal<f32>,
}

pub(crate) struct App {
    live: Mutex<Option<Live>>,
    elapsed: f64,
    phase_elapsed: f64,
    reduced: std::sync::atomic::AtomicBool,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            live: Mutex::new(None),
            elapsed: 0.0,
            phase_elapsed: 0.0,
            reduced: false.into(),
        }
    }

    fn claim_live(&self, ctx: &mut BuildContext) -> Live {
        if let Some(live) = self.live.lock().unwrap().as_ref() {
            return live.clone();
        }
        let live = Live {
            navigation: Navigation {
                active: ctx.signal(&WidgetKey::new("nivora", "active-tab"), || Tab::Missions),
                scroll: ScrollController::new(kairux::ScrollId(1)),
            },
            paused: ctx.signal(&WidgetKey::new("nivora", "paused"), || false),
            speed: ctx.signal(&WidgetKey::new("nivora", "speed"), || 1),
            world: ctx.signal(&WidgetKey::new("nivora", "world"), || 0),
            phase: ctx.signal(&WidgetKey::new("nivora", "phase"), || 0.0f32),
            seconds_left: ctx.signal(&WidgetKey::new("nivora", "countdown"), || {
                7 * 3600 + 26 * 60
            }),
            missions: ctx.signal(&WidgetKey::new("nivora", "missions"), || 3u32),
            distance: ctx.signal(&WidgetKey::new("nivora", "distance"), || 41.2f32),
        };
        *self.live.lock().unwrap() = Some(live.clone());
        live
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        let config: AppConfig = "title = Nivora\ntheme = dark\nfont = roboto\n".parse()?;
        let mut theme = config.theme().clone();
        theme.colors.surface = BG;
        theme.colors.on_surface = INK;
        theme.colors.on_surface_variant = MUTED;
        theme.colors.elevated = PANEL;
        theme.colors.primary = CYAN;
        Ok(config.with_theme(theme))
    }

    fn wants_periodic_ticks(&self) -> bool {
        self.live
            .lock()
            .unwrap()
            .as_ref()
            .is_none_or(|live| !live.paused.get())
    }

    fn tick(&mut self, elapsed: Duration) -> kairux::runtime::TickOutcome {
        use kairux::runtime::TickOutcome;
        let Some(live) = self.live.get_mut().unwrap().as_ref() else {
            return TickOutcome::default();
        };
        if live.paused.get() {
            return TickOutcome::default();
        }
        self.elapsed += elapsed.as_secs_f64() * f64::from(live.speed.get());
        let t = self.elapsed;
        if !self.reduced.load(std::sync::atomic::Ordering::Relaxed) {
            // Keep visual work at a stable 30 Hz and discard excess lag
            // instead of replaying missed animation steps in a burst.
            self.phase_elapsed += elapsed.as_secs_f64();
            if self.phase_elapsed >= 1.0 / 30.0 {
                // Advance one raster frame per visual update. Wall-clock
                // catch-up would turn a delayed frame into a visible spin
                // jump, so discard the overrun and keep motion uniform.
                self.phase_elapsed = 0.0;
                let spin_step = f64::from(live.speed.get()) / 300.0;
                live.phase
                    .update(|phase| *phase = (*phase + spin_step as f32).fract());
            }
        } else {
            self.phase_elapsed = 0.0;
        }
        const CONTACT: u32 = 7 * 3600 + 26 * 60;
        // Only notify on real changes: setting an equal
        // value still invalidates observers, which would
        // rebuild their regions every tick for nothing.
        let secs = CONTACT - t as u32 % (CONTACT + 1);
        if live.seconds_left.get() != secs {
            live.seconds_left.set(secs);
        }
        let d = ((41.2 + 0.5 * (t * 0.1).sin()) * 10.0).round() / 10.0;
        if live.distance.get() != d as f32 {
            live.distance.set(d as f32);
        }
        let missions = 3 + (t as u32 / 24) % 2;
        if live.missions.get() != missions {
            live.missions.set(missions);
        }
        // Observed signals already invalidate their consumers. A global
        // invalidation here would defeat retained animation regions.
        TickOutcome::new(false, true)
    }

    fn build_with_context(&self, _theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        let live = self.claim_live(ctx);
        self.reduced
            .store(ctx.reduced_motion(), std::sync::atomic::Ordering::Relaxed);
        let m = Metrics::from_viewport(ctx.viewport());

        // Retained regions: telemetry signals (phase,
        // countdown, distance, missions) are observed only
        // inside the regions that render them, so a tick
        // rebuilds the small animated regions (satellite,
        // wave, trajectory) instead of the whole dashboard.
        // The header is retained too: tab/pause/speed
        // changes rebuild only the header region.
        let header_live = live.clone();
        let header_region = ctx.retained("header", move |ctx| {
            let m = Metrics::from_viewport(ctx.viewport());
            let tab = ctx.observe(&header_live.navigation.active);
            header(ctx, tab, m.compact, &header_live)
        });
        let hero_live = live.clone();
        let hero_region = ctx.retained("hero", move |ctx| {
            let m = Metrics::from_viewport(ctx.viewport());
            let world = WORLDS[ctx.observe(&hero_live.world)];
            let tab = ctx.observe(&hero_live.navigation.active);
            hero(ctx, &hero_live, tab, &m, world)
        });
        let section_live = live.clone();
        let section_region = ctx.retained("section", move |ctx| {
            let m = Metrics::from_viewport(ctx.viewport());
            let world = WORLDS[ctx.observe(&section_live.world)];
            let tab = ctx.observe(&section_live.navigation.active);
            let secs = ctx.observe(&section_live.seconds_left);
            let distance = ctx.observe(&section_live.distance) + world.offset;
            section(ctx, &section_live, secs, distance, &m, world, tab)
        });
        let content = Column::new()
            .stretch()
            .spacing(m.root_spacing)
            .child(hero_region)
            .child(section_region)
            .build();
        let dashboard = Column::new()
            .stretch()
            .spacing(m.root_spacing)
            .child(header_region)
            .child(
                ScrollView::new(live.navigation.scroll.scroll_id())
                    .controller(live.navigation.scroll.clone())
                    .child(content)
                    .build(ctx)
                    .flex(1),
            )
            .padding(m.pad)
            .background(BG)
            .build();
        // X11 derives the minimum from intrinsic_size(). The base layer
        // describes the compact minimum, while the dashboard takes the full surface.
        Stack::new()
            .child(Container::new().min_width(320).min_height(180))
            .child(dashboard)
            .build()
    }

    fn build(&self, _theme: &MaterialTheme) -> View {
        unreachable!("stateful build via build_with_context")
    }
}

// ---------- responsive metrics ----------
// Native hosts provide logical dimensions at startup and on every resize.
#[derive(Clone, Copy)]
struct Metrics {
    pad: usize,
    root_spacing: usize,
    compact: bool,
    columns: usize,
    title: f32,
    hero_h: f32,
    planet_unit: f32,
}

impl Metrics {
    fn from_viewport(vp: kairux::widgets::ViewportInfo) -> Self {
        Self::new(
            vp.available_width() as usize,
            vp.available_height() as usize,
        )
    }

    fn new(width: usize, height: usize) -> Self {
        let pad = if width < 640 { 14 } else { 24 };
        let inner = width.saturating_sub(2 * pad);
        let compact = inner < 760;
        let columns = ((inner + 14) / 262).clamp(1, 5);
        let title = if compact {
            44.0
        } else if inner < 1024 {
            52.0
        } else {
            66.0
        };
        let extra_rows = 5_usize.div_ceil(columns) - 1;
        let hero_h = (height as f32 - 346.0 - (extra_rows * 234) as f32).clamp(362.0, 680.0);
        let planet_unit = if compact {
            (inner as f32 / 700.0).min(0.72)
        } else {
            ((inner as f32 - 6.0 * title - 148.0) / 700.0).min(hero_h / 640.0)
        };
        Self {
            pad,
            root_spacing: 18,
            compact,
            columns,
            title,
            hero_h,
            planet_unit,
        }
    }
}

const CENTER: kairux::CrossAxisAlignment = kairux::CrossAxisAlignment::Center;

#[derive(Clone, Copy)]
struct World {
    name: &'static str,
    terrain: &'static str,
    notes: &'static str,
    tint: Color,
    offset: f32,
}

const WORLDS: [World; 3] = [
    World {
        name: "Kepler",
        terrain: "Northern basin",
        notes: "Ice clouds cover the basin.\nScans show high mineral\nvariance near the ridge.",
        tint: Color(126, 189, 232),
        offset: 0.0,
    },
    World {
        name: "Helios",
        terrain: "Amber dunes",
        notes: "Dust storms are moving\nacross the equator. The\nwestern rim is clear.",
        tint: Color(252, 164, 96),
        offset: 12.7,
    },
    World {
        name: "Lyra",
        terrain: "Violet shelf",
        notes: "The night side is cooling.\nAuroras trace the edge of\nthe southern shelf.",
        tint: Color(190, 148, 240),
        offset: 35.3,
    },
];

fn control(
    ctx: &mut BuildContext,
    key: &str,
    label: &str,
    action: impl Fn() + Send + Sync + 'static,
) -> View {
    // Real Button: semantics label, focus and pointer
    // cursor included; the callback registers at the
    // stable `key` site.
    Button::new(label)
        .callback(ctx, key, action)
        .child(
            Text::new(label)
                .size(12.0)
                .weight(FontWeight::Bold)
                .color(CYAN),
        )
        .background(Color(15, 37, 55))
        .rounded(9)
        .padding(9)
        .build()
}

fn header(ctx: &mut BuildContext, active_tab: Tab, compact: bool, live: &Live) -> View {
    let mut nav = Row::new().spacing(if compact { 4 } else { 16 });
    for tab in Tab::ALL {
        let label = tab.label();
        let selected = tab == active_tab;
        let nav_target = live.navigation.clone();
        nav = nav.child(
            Button::new(label)
                .callback(ctx, &format!("nav-{}", tab.label()), move || {
                    nav_target.open(tab);
                })
                .child(
                    Text::new(label)
                        .weight(FontWeight::Bold)
                        .size(if compact { 12.0 } else { 14.0 })
                        .color(if selected { CYAN } else { MUTED }),
                )
                .background(if selected { Color(15, 37, 55) } else { BG })
                .rounded(10)
                .padding(if compact { 7 } else { 10 })
                .build(),
        );
    }
    let brand = Row::new()
        .spacing(10)
        .cross_alignment(CENTER)
        .child(icon(IconKind::Logo, 30.0, CYAN))
        .child(
            Text::new("N I V O R A")
                .weight(FontWeight::Bold)
                .size(18.0)
                .color(INK),
        );
    let paused = live.paused.clone();
    let speed = live.speed.clone();
    let pause_label = if ctx.observe(&paused) {
        "Play"
    } else {
        "Pause"
    };
    let rate = format!("{}x", ctx.observe(&speed));
    let status = Row::new()
        .spacing(6)
        .child(control(ctx, "playback", pause_label, move || {
            paused.update(|p| *p = !*p)
        }))
        .child(control(ctx, "speed", &rate, move || {
            speed.update(|v| *v = if *v == 4 { 1 } else { *v * 2 })
        }));
    let row = Row::new()
        .cross_alignment(CENTER)
        .child(brand)
        .child(Spacer::new());
    if compact {
        Column::new()
            .stretch()
            .spacing(10)
            .child(row.child(status))
            .child(nav)
            .build()
    } else {
        row.child(nav).child(Spacer::new()).child(status).build()
    }
}

fn pill_button(
    ctx: &mut BuildContext,
    label: &str,
    primary: bool,
    navigation: Navigation,
    tab: Tab,
) -> View {
    Button::new(label)
        .callback(ctx, &format!("pill-{}", tab.label()), move || {
            navigation.open(tab);
        })
        .child(
            Row::new()
                .spacing(10)
                .child(
                    Text::new(label)
                        .size(12.0)
                        .weight(FontWeight::Bold)
                        .color(if primary { Color(8, 12, 20) } else { INK })
                        .build(),
                )
                .child(icon(
                    IconKind::ArrowRight,
                    14.0,
                    if primary { Color(8, 12, 20) } else { INK },
                ))
                .build(),
        )
        .background(if primary {
            Color(240, 244, 248)
        } else {
            Color(18, 19, 25)
        })
        .rounded(999)
        .padding(10)
        .build()
}

// ---------- hero ----------
fn hero(ctx: &mut BuildContext, live: &Live, tab: Tab, m: &Metrics, world: World) -> View {
    let world_name = world.name.to_uppercase();
    let (first, second, caption) = match tab {
        Tab::Worlds => (world_name.as_str(), "ORBIT.", world.terrain),
        Tab::Research => (
            "SIGNAL",
            "LAB.",
            "Spectral analysis · Band 04\nTracking the next contact window.",
        ),
        Tab::Journal => ("FIELD", "NOTES.", world.notes),
        Tab::Missions => (
            "TRACE NEW",
            "WORLDS.",
            "Planetary intelligence for the next era\nof exploration.",
        ),
    };
    let left = Column::new()
        .spacing(20)
        .child(
            Row::new()
                .cross_alignment(CENTER)
                .spacing(12)
                .child(
                    Container::new()
                        .width(26)
                        .height(2)
                        .build()
                        .background(CYAN),
                )
                .child(
                    Text::new("B E Y O N D   T H E   K N O W N")
                        .size(12.0)
                        .color(MUTED)
                        .build(),
                ),
        )
        .child(
            Column::new()
                .spacing(2)
                .child(
                    Text::new(first)
                        .size(m.title)
                        .weight(FontWeight::Bold)
                        .color(INK)
                        .build(),
                )
                .child(
                    Text::new(second)
                        .size(m.title)
                        .weight(FontWeight::Bold)
                        .color(Color(127, 215, 224))
                        .build(),
                ),
        )
        .child(Text::new(caption).size(16.0).color(MUTED).build())
        .child(
            Row::new()
                .spacing(14)
                .child(if tab == Tab::Worlds {
                    let planet = live.world.clone();
                    control(ctx, "next-world", "NEXT WORLD", move || {
                        planet.update(|i| *i = (*i + 1) % WORLDS.len())
                    })
                } else {
                    let target = match tab {
                        Tab::Missions => Tab::Worlds,
                        Tab::Research => Tab::Journal,
                        Tab::Journal => Tab::Missions,
                        Tab::Worlds => unreachable!(),
                    };
                    pill_button(ctx, target.label(), true, live.navigation.clone(), target)
                })
                .child({
                    let target = match tab {
                        Tab::Missions | Tab::Worlds => Tab::Research,
                        Tab::Research | Tab::Journal => Tab::Worlds,
                    };
                    pill_button(ctx, target.label(), false, live.navigation.clone(), target)
                }),
        );

    let unit = m.planet_unit;
    let phase = live.phase.clone();
    // Textured sphere: the equirect map is fixed to the
    // surface; the retained region re-renders only the
    // spin (normals rotated by the phase), at exact
    // physical pixel size.
    let planet_phase = live.phase.clone();
    let planet_world = live.world.clone();
    let moon_pos = orbit(unit, 0.16);
    let planet = Stack::new()
        .child(ctx.retained("planet", move |ctx| {
            let world = WORLDS[ctx.observe(&planet_world).min(WORLDS.len() - 1)];
            let rotation = ctx.observe(&planet_phase) * std::f32::consts::TAU;
            let (bytes, pw, ph, lw, lh) =
                planet_raster(world, unit, ctx.viewport().density, rotation);
            match kairux::widgets::RgbImage::new_shared(bytes, pw, ph) {
                Some(image) => image
                    .cover(lw, lh)
                    .semantics_label(format!("{} surface", world.name))
                    .build(),
                None => kairux::widgets::SizedBox::new().size(lw, lh).build(),
            }
        }))
        .child(Custom::from_paint(OrbitLine { unit }).build())
        .child(
            Positioned::new(Custom::from_paint(MoonDisc { unit }))
                .left((moon_pos.x - 15.0 * unit).max(0.0) as usize)
                .top((moon_pos.y - 15.0 * unit).max(0.0) as usize)
                .build(),
        )
        .child(ctx.retained("satellite", move |ctx| {
            let pos = orbit(unit, ctx.observe(&phase));
            Positioned::new(Custom::from_paint(Satellite))
                .left((pos.x - 9.0).round() as usize)
                .top((pos.y - 9.0).round() as usize)
                .build()
        }))
        .build();

    if m.compact {
        // Narrow widths: stack title, planet, then a
        // horizontal stats row instead of the side rail.
        // The stats are a retained region observing only
        // missions/distance, so telemetry ticks do not
        // rebuild the hero text or planet.
        let stats_live = live.clone();
        let stats_offset = world.offset;
        let stats_row = ctx.retained("hero-stats", move |ctx| {
            let missions = ctx.observe(&stats_live.missions);
            let distance = ctx.observe(&stats_live.distance) + stats_offset;
            Row::new()
                .main_alignment(kairux::MainAxisAlignment::SpaceBetween)
                .spacing(18)
                .child(stat_block(
                    IconKind::Target,
                    &format!("{missions}"),
                    "ACTIVE\nMISSIONS",
                ))
                .child(stat_block(IconKind::Layers, "18", "MONITORED\nWORLDS"))
                .child(stat_block(
                    IconKind::SignalBars,
                    &format!("{distance:.1} LY"),
                    "FARTHEST\nTARGET",
                ))
                .build()
        });
        let col = Column::new()
            .stretch()
            .spacing(20)
            .child(left)
            .child(planet)
            .child(stats_row);
        return kairux::CtxWidget::build_with_context(col, ctx);
    }

    let stats_live = live.clone();
    let stats_offset = world.offset;
    let stats = ctx.retained("hero-stats", move |ctx| {
        let missions = ctx.observe(&stats_live.missions);
        let distance = ctx.observe(&stats_live.distance) + stats_offset;
        Column::new()
            .spacing(26)
            .child(stat_block(
                IconKind::Target,
                &missions.to_string(),
                "ACTIVE\nMISSIONS",
            ))
            .child(stat_block(IconKind::Layers, "18", "MONITORED\nWORLDS"))
            .child(stat_block(
                IconKind::SignalBars,
                &format!("{distance:.1} LY"),
                "FARTHEST\nTARGET",
            ))
            .build()
    });
    Row::new()
        .cross_alignment(CENTER)
        .min_height(m.hero_h as usize)
        .child(left)
        .child(Spacer::new())
        .child(planet)
        .child(Spacer::new())
        .child(stats)
        .build()
}

fn stat_block(kind: IconKind, value: &str, label: &str) -> View {
    Column::new()
        .spacing(6)
        .child(icon(kind, 22.0, MUTED))
        .child(
            Text::new(value)
                .size(21.0)
                .weight(FontWeight::Bold)
                .color(INK)
                .build(),
        )
        .child(Text::new(label).size(11.0).color(MUTED).build())
        .build()
}

// ---------- cards ----------
fn card_shell(child: View, height: usize) -> View {
    Container::new()
        .height(height)
        .child(Padding::new(14).child(child).build())
        .build()
        .gradient(Color(23, 37, 61), PANEL)
        .outline(Color(43, 63, 91))
        .rounded(16)
}

fn card_header(label: &str) -> View {
    Text::new(label)
        .size(12.0)
        .weight(FontWeight::Bold)
        .color(CYAN)
        .build()
}

fn cards_row(
    ctx: &mut BuildContext,
    live: &Live,
    secs: u32,
    distance: f32,
    m: &Metrics,
    world: World,
    tab: Tab,
) -> View {
    let wave = live.phase.clone();
    let trajectory = live.phase.clone();
    let countdown = format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    );

    let moon_content = Column::new()
        .spacing(12)
        .child(card_header(&world.name.to_uppercase()))
        .child(Custom::from_paint(MoonArt).build())
        .child(
            Text::new("A quiet world,\nnewly observed.")
                .size(15.0)
                .color(INK)
                .build(),
        )
        .build();
    let distance_content = Column::new()
        .spacing(12)
        .child(card_header(&format!("DISTANCE {distance:.1} LY")))
        .child(Custom::from_paint(LandscapeArt).build())
        .child(Text::new(world.terrain).size(15.0).color(INK))
        .build();
    // Only register retained boundaries for cards mounted in this section.
    let show_instruments = matches!(tab, Tab::Missions | Tab::Research);
    let signal_content = show_instruments.then(|| {
        Column::new()
            .spacing(12)
            .child(card_header("SIGNAL WINDOW"))
            .child(ctx.retained("wave", move |ctx| {
                Custom::from_paint(WaveArt {
                    phase: ctx.observe(&wave),
                })
                .build()
            }))
            .child(
                Row::new()
                    .spacing(10)
                    .child(
                        Column::new()
                            .spacing(2)
                            .child(
                                Text::new(&countdown)
                                    .size(17.0)
                                    .weight(FontWeight::Bold)
                                    .color(INK)
                                    .build(),
                            )
                            .child(Text::new("NEXT CONTACT").size(11.0).color(MUTED).build()),
                    )
                    .child(Spacer::new())
                    .child(icon(IconKind::Radio, 26.0, CYAN)),
            )
            .build()
    });
    let traj_content = show_instruments.then(|| {
        Column::new()
            .spacing(12)
            .child(card_header("TRAJECTORY"))
            .child(ctx.retained("trajectory", move |ctx| {
                Custom::from_paint(TrajectoryArt {
                    phase: ctx.observe(&trajectory),
                })
                .build()
            }))
            .child(
                Row::new()
                    .spacing(8)
                    .child(
                        Container::new()
                            .width(7)
                            .height(7)
                            .build()
                            .background(CYAN)
                            .rounded(4),
                    )
                    .child(Text::new("EN ROUTE").size(11.0).color(MUTED).build())
                    .child(Spacer::new())
                    .child(Text::new("ETA 12 D 4 H").size(11.0).color(MUTED).build()),
            )
            .build()
    });
    let notes_content = Column::new()
        .spacing(12)
        .child(card_header("FIELD NOTES"))
        .child(
            Text::new("Expedition Update")
                .size(16.0)
                .weight(FontWeight::Bold)
                .color(INK)
                .build(),
        )
        .child(Text::new(world.notes).size(12.0).color(MUTED).build())
        .child(Spacer::new())
        .child(
            Row::new()
                .spacing(8)
                .child(icon(IconKind::Layers, 14.0, MUTED))
                .child(
                    Text::new("LATEST · 3 H AGO")
                        .size(11.0)
                        .color(MUTED)
                        .build(),
                ),
        )
        .build();

    let mut rows = Column::new().stretch().spacing(14);
    let cards = match tab {
        Tab::Missions => vec![
            moon_content,
            distance_content,
            signal_content.unwrap(),
            traj_content.unwrap(),
            notes_content,
        ],
        Tab::Worlds => vec![moon_content, distance_content, notes_content],
        Tab::Research => vec![signal_content.unwrap(), traj_content.unwrap()],
        Tab::Journal => vec![notes_content],
    };
    let mut cards = cards.into_iter();
    while cards.len() > 0 {
        let count = if m.columns == 4 {
            3.min(cards.len())
        } else {
            m.columns.min(cards.len())
        };
        let row = Row::new().spacing(14).children(
            cards
                .by_ref()
                .take(count)
                .map(|card| Expanded::new(card_shell(card, 220))),
        );
        rows = rows.child(row);
    }
    rows.build()
}

fn section(
    ctx: &mut BuildContext,
    live: &Live,
    secs: u32,
    distance: f32,
    m: &Metrics,
    world: World,
    tab: Tab,
) -> View {
    let title = match tab {
        Tab::Missions => "Mission overview",
        Tab::Worlds => "World details",
        Tab::Research => "Analysis instruments",
        Tab::Journal => "Expedition log",
    };
    let mut content = Column::new().stretch().spacing(14).child(
        Text::new(title)
            .size(22.0)
            .weight(FontWeight::Bold)
            .color(INK)
            .build(),
    );
    if tab == Tab::Worlds {
        let selected = live.world.get();
        let mut choices = Row::new().spacing(8);
        for (index, candidate) in WORLDS.iter().enumerate() {
            let planet = live.world.clone();
            let label = if index == selected {
                format!("• {}", candidate.name)
            } else {
                candidate.name.to_owned()
            };
            choices = choices.child(control(
                ctx,
                &format!("select-world-{index}"),
                &label,
                move || {
                    planet.set(index);
                },
            ));
        }
        content = content.child(choices);
    }
    content
        .child(cards_row(ctx, live, secs, distance, m, world, tab))
        .build()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Missions,
    Worlds,
    Research,
    Journal,
}

impl Tab {
    const ALL: [Self; 4] = [Self::Missions, Self::Worlds, Self::Research, Self::Journal];

    fn label(self) -> &'static str {
        match self {
            Self::Missions => "Missions",
            Self::Worlds => "Worlds",
            Self::Research => "Research",
            Self::Journal => "Journal",
        }
    }
}

#[derive(Clone)]
struct Navigation {
    active: Signal<Tab>,
    scroll: ScrollController,
}

impl Navigation {
    fn open(&self, tab: Tab) {
        // Reselecting the active tab returns to the top without rebuilding it.
        self.scroll.scroll_to_start();
        if self.active.get() != tab {
            self.active.set(tab);
        }
    }
}
