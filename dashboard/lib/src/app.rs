//! Dashboard Kairux — aplicación real de validación de la
//! Fase 06F (backend adaptativo y planificación de frames).
//!
//! Monitor del sistema con datos reales de `/proc` en
//! Linux/Android (CPU total y del proceso, memoria, RSS,
//! carga, uptime); lo que la plataforma no expone se muestra
//! como «no disponible», nunca simulado. La actualización es
//! periódica y configurable vía `Application::tick`: en
//! pausa no pide más frames y el host bloquea sin trabajo.
//! La app se construye solo con la API pública de Kairux.

use std::time::Duration;

use kairux::app::{AppConfig, Application};
use kairux::material::{MaterialApp, MaterialTheme, Scaffold};
use kairux::runtime::{TickOutcome};
use kairux::widgets::{BuildContext, Column, Custom, Row, Text, VerticalScroll, Widget};
use kairux::{
    ButtonId, Color, CustomPaint, Paint, PaintSink, Point, Rect, ScrollId, View,
};

const PAUSE_ID: ButtonId = ButtonId(1);
const THEME_ID: ButtonId = ButtonId(2);
const INTERVAL_IDS: [ButtonId; 4] = [
    ButtonId(11),
    ButtonId(12),
    ButtonId(13),
    ButtonId(14),
];
const INTERVALS: [f64; 4] = [0.5, 1.0, 2.0, 5.0];

#[derive(Clone, Copy, Default)]
struct Sample {
    cpu_total: Option<f64>,
    cpu_process: Option<f64>,
    mem_used_pct: Option<f64>,
    rss_mb: Option<f64>,
    load1: Option<f64>,
    uptime_s: Option<f64>,
}

struct Metrics {
    prev_total: Option<(u64, u64)>, // (idle+wait, total) jiffies
    prev_process: Option<u64>,      // utime+stime jiffies
    last: Sample,
    history: Vec<Sample>,
}

impl Metrics {
    fn new() -> Self {
        Self {
            prev_total: None,
            prev_process: None,
            last: Sample::default(),
            history: Vec::new(),
        }
    }

    fn sample(&mut self) -> Sample {
        let mut out = Sample::default();
        // System CPU from /proc/stat (first "cpu " line).
        if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
            if let Some(line) = stat.lines().find(|l| l.starts_with("cpu ")) {
                let nums: Vec<u64> = line
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() >= 5 {
                    let idle = nums[3] + nums[4];
                    let total: u64 = nums.iter().sum();
                    if let Some((prev_idle, prev_total)) = self.prev_total {
                        let dt = total.saturating_sub(prev_total);
                        let di = idle.saturating_sub(prev_idle);
                        if dt > 0 {
                            out.cpu_total = Some(100.0 * (dt - di) as f64 / dt as f64);
                        }
                    }
                    self.prev_total = Some((idle, total));
                }
            }
        }
        // Process CPU from /proc/self/stat (utime+stime fields
        // 14/15 after comm in parens).
        if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
            if let Some(close) = stat.rfind(')') {
                let fields: Vec<&str> = stat[close + 2..].split_whitespace().collect();
                // fields[0] = field 3 (state); utime is field 14 => idx 11.
                if fields.len() > 12 {
                    if let (Ok(utime), Ok(stime)) =
                        (fields[11].parse::<u64>(), fields[12].parse::<u64>())
                    {
                        let total_p = utime + stime;
                        // Raw jiffies here; App::take_sample converts
                        // to percent using the wall-clock delta.
                        out.cpu_process = Some(total_p as f64);
                        self.prev_process = Some(total_p);
                    }
                }
            }
        }
        // Memory from /proc/meminfo.
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            let get = |key: &str| -> Option<u64> {
                meminfo.lines().find_map(|l| {
                    let rest = l.strip_prefix(key)?;
                    rest.split_whitespace().next()?.parse().ok()
                })
            };
            if let (Some(total), Some(avail)) = (get("MemTotal:"), get("MemAvailable:")) {
                if total > 0 {
                    out.mem_used_pct = Some(100.0 * (total - avail) as f64 / total as f64);
                }
            }
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            if let Some(line) = status.lines().find(|l| l.starts_with("VmRSS:")) {
                if let Some(kb) = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    out.rss_mb = Some(kb / 1024.0);
                }
            }
        }
        if let Ok(load) = std::fs::read_to_string("/proc/loadavg") {
            out.load1 = load.split_whitespace().next().and_then(|s| s.parse().ok());
        }
        if let Ok(uptime) = std::fs::read_to_string("/proc/uptime") {
            out.uptime_s = uptime.split_whitespace().next().and_then(|s| s.parse().ok());
        }
        out
    }
}

struct SparklinePaint {
    history: Vec<Sample>,
    dark: bool,
}

impl CustomPaint for SparklinePaint {
    fn measure(&self) -> (usize, usize) {
        (640, 120)
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let (bg, cpu_color, mem_color) = if self.dark {
            (Color(28, 30, 36), Color(90, 200, 160), Color(90, 150, 255))
        } else {
            (Color(246, 246, 244), Color(20, 160, 110), Color(50, 110, 230))
        };
        canvas.draw_rect(Rect::new(0.0, 0.0, 640.0, 120.0), &Paint::solid(bg));
        // CPU% bars (0..100 over the last 60 samples).
        let n = self.history.len().min(60);
        for i in 0..n {
            let sample = &self.history[self.history.len() - n + i];
            let x = 8.0 + i as f32 * 10.0;
            if let Some(cpu) = sample.cpu_total {
                let h = (cpu.min(100.0) / 100.0 * 46.0).max(1.0) as f32;
                canvas.draw_rect(
                    Rect::new(x, 56.0 - h, 6.0, h),
                    &Paint::solid(cpu_color),
                );
            }
            if let Some(mem) = sample.mem_used_pct {
                let h = (mem.min(100.0) / 100.0 * 46.0).max(1.0) as f32;
                canvas.draw_rect(
                    Rect::new(x, 112.0 - h, 6.0, h),
                    &Paint::solid(mem_color),
                );
            }
        }
        canvas.draw_text(
            "CPU % (arriba) · Memoria % (abajo)",
            Point::new(8.0, 4.0),
            &kairux::TextStyle::new(11.0),
            &kairux::FontFamily::default(),
            if self.dark {
                Color(180, 185, 195)
            } else {
                Color(90, 95, 105)
            },
        );
    }
}

pub(crate) struct App {
    metrics: Metrics,
    accumulated: Duration,
    interval_idx: usize,
    paused: bool,
    dark: bool,
    last_process_jiffies: Option<u64>,
    last_sample_at: Option<std::time::Instant>,
}

impl App {
    pub(crate) fn new() -> Self {
        let mut metrics = Metrics::new();
        let first = metrics.sample();
        metrics.last = first;
        metrics.history.push(first);
        Self {
            metrics,
            accumulated: Duration::ZERO,
            interval_idx: 1,
            paused: false,
            dark: false,
            last_process_jiffies: None,
            last_sample_at: None,
        }
    }

    fn take_sample(&mut self) {
        let mut sample = self.metrics.sample();
        // Process CPU%: raw jiffies placeholder -> percent
        // using wall-clock delta between samples (100 Hz ticks).
        if let Some(raw) = sample.cpu_process {
            let now = std::time::Instant::now();
            if let (Some(prev_raw), Some(prev_at)) =
                (self.last_process_jiffies, self.last_sample_at)
            {
                let dt = now.duration_since(prev_at).as_secs_f64();
                if dt > 0.01 && raw >= prev_raw as f64 {
                    sample.cpu_process = Some((raw - prev_raw as f64) * 100.0 / 100.0 / dt);
                } else {
                    sample.cpu_process = None;
                }
            } else {
                sample.cpu_process = None;
            }
            self.last_process_jiffies = Some(raw as u64);
            self.last_sample_at = Some(now);
        }
        self.metrics.last = sample;
        self.metrics.history.push(sample);
        if self.metrics.history.len() > 120 {
            self.metrics.history.drain(0..self.metrics.history.len() - 120);
        }
    }
}

fn fmt_opt(value: Option<f64>, suffix: &str, digits: usize) -> String {
    match value {
        Some(v) => format!("{v:.digits$}{suffix}"),
        None => "no disponible".to_string(),
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!(
            "title = Dashboard Kairux\ntheme = light\nfont = roboto\n",
            include_str!("../../desktop/window.rc"),
        )
        .parse()
    }

    fn wants_periodic_ticks(&self) -> bool {
        !self.paused
    }

    fn tick(&mut self, elapsed: Duration) -> TickOutcome {
        if self.paused {
            return TickOutcome::new(false, false);
        }
        self.accumulated += elapsed;
        let interval = Duration::from_secs_f64(INTERVALS[self.interval_idx]);
        let mut changed = false;
        while self.accumulated >= interval {
            self.accumulated -= interval;
            self.take_sample();
            changed = true;
        }
        TickOutcome::new(changed, true)
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let mut store = kairux::widgets::StateStore::default();
        let mut ctx = BuildContext::new(&mut store);
        self.build_with_context(theme, &mut ctx)
    }

    fn build_with_context(&self, theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        let chosen = if self.dark {
            MaterialTheme::dark()
        } else {
            theme.clone()
        };
        let d = ctx.diagnostics();
        let s = self.metrics.last;
        let spark = SparklinePaint {
            history: self.metrics.history.clone(),
            dark: self.dark,
        };

        let card = |title: &str, value: String| {
            Column::new()
                .spacing(2)
                .padding(8)
                .child(chosen.text(title.to_string()))
                .child(chosen.text(value))
                .build()
        };

        let body = Column::new()
            .spacing(8)
            .padding(12)
            .child(chosen.text(format!(
                "Backend: {}{} · frames {}/{} (ejecutados/solicitados)",
                d.backend,
                if d.backend_reason.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", d.backend_reason)
                },
                d.frames_executed,
                d.frames_requested
            )))
            .child(Custom::from_paint(spark).build())
            .child(
                Row::new()
                    .spacing(6)
                    .child(theme.filled_tonal_button(
                        PAUSE_ID,
                        if self.paused {
                            "Reanudar"
                        } else {
                            "Pausar"
                        },
                    ))
                    .child(theme.filled_tonal_button(THEME_ID, "Tema"))
                    .child(theme.filled_tonal_button(
                        INTERVAL_IDS[0],
                        format!("0,5 s{}", if self.interval_idx == 0 { " ●" } else { "" }),
                    ))
                    .child(theme.filled_tonal_button(
                        INTERVAL_IDS[1],
                        format!("1 s{}", if self.interval_idx == 1 { " ●" } else { "" }),
                    ))
                    .child(theme.filled_tonal_button(
                        INTERVAL_IDS[2],
                        format!("2 s{}", if self.interval_idx == 2 { " ●" } else { "" }),
                    ))
                    .child(theme.filled_tonal_button(
                        INTERVAL_IDS[3],
                        format!("5 s{}", if self.interval_idx == 3 { " ●" } else { "" }),
                    ))
                    .build(),
            )
            .child(
                VerticalScroll::new(ScrollId(77))
                    .flex(1)
                    .child(
                        Column::new()
                            .spacing(6)
                            .child(card("CPU del sistema", fmt_opt(s.cpu_total, " %", 1)))
                            .child(card("CPU de este proceso", fmt_opt(s.cpu_process, " %", 1)))
                            .child(card("Memoria del sistema usada", fmt_opt(s.mem_used_pct, " %", 1)))
                            .child(card("RSS de este proceso", fmt_opt(s.rss_mb, " MiB", 1)))
                            .child(card("Carga media (1 min)", fmt_opt(s.load1, "", 2)))
                            .child(card(
                                "Tiempo activo del dispositivo",
                                fmt_opt(s.uptime_s, " s", 0),
                            ))
                            .child(card(
                                "Frame total (mediana / p95)",
                                format!("{:.3} / {:.3} ms", d.history_median_ms, d.history_p95_ms),
                            ))
                            .child(card(
                                "Frames solicitados/ejecutados/presentados",
                                format!(
                                    "{}/{}/{}",
                                    d.frames_requested, d.frames_executed, d.frames_presented
                                ),
                            ))
                            .child(card(
                                "Memoria GPU retenida",
                                format!("{} B", (d.gpu_mem_framebuffer_bytes + d.gpu_mem_pool_bytes)),
                            ))
                            .child(card(
                                "Estado",
                                if self.paused {
                                    "Pausado".to_string()
                                } else {
                                    format!("Muestreando cada {} s", INTERVALS[self.interval_idx])
                                },
                            ))
                            .build(),
                    )
                    .build(),
            )
            .build();

        MaterialApp::new(&chosen).build(|theme| {
            Scaffold::new(body).app_bar(theme.styled_text(
                "Dashboard",
                theme.typography.title,
                theme.colors.on_surface,
            ))
        })
    }

    fn on_click(&mut self, id: ButtonId) {
        match id {
            PAUSE_ID => {
                self.paused = !self.paused;
                if !self.paused {
                    self.accumulated = Duration::ZERO;
                    self.last_sample_at = None;
                }
            }
            THEME_ID => {
                self.dark = !self.dark;
            }
            _ => {
                if let Some(pos) = INTERVAL_IDS.iter().position(|&candidate| candidate == id) {
                    self.interval_idx = pos;
                    self.accumulated = Duration::ZERO;
                }
            }
        }
    }
}
