//! Discord Kairux — cliente nativo de referencia (Fase 07A).
//!
//! Interfaz inspirada en la distribución funcional de
//! Discord construida solo con la API pública de Kairux y
//! el sistema de Design Tokens (07A): los mismos widgets
//! conmutan entre Discord oscuro/claro y el tema Kairux,
//! con acento, escala tipográfica, espaciado y radios
//! configurables sin reconstruir la estructura. Los mensajes
//! son datos locales de demostración enviados a través de
//! `DiscordGateway` (ver `gateway.rs`); la integración
//! oficial OAuth2/REST/Gateway queda preparada detrás de
//! ese trait, sin llamadas de red en esta fase.

#[path = "gateway.rs"]
mod gateway;

use gateway::{DiscordGateway, LocalGateway};
use kairux::editing::{
    EditCommand, EditEvent, TextEditingController, TextGeometry, layout_geometry,
};
use kairux::material::{MaterialApp, MaterialTheme, Scaffold};
use kairux::typography::{FontFamily, FontManager, TextStyle};
use kairux::widgets::{
    Avatar, BuildContext, Column, Custom, PointerPhase, Row, Text, VerticalScroll, Widget,
    WidgetKey,
};
use kairux::{
    ButtonId, Color, CustomPaint, Paint, PaintSink, Point, Rect, ScrollId, View,
    app::{AppConfig, Application},
};

const COMPOSER_ID: ButtonId = ButtonId(400);
const SEND_ID: ButtonId = ButtonId(401);
const SERVER_BASE: u64 = 100;
const CHANNEL_BASE: u64 = 200;
const SETTINGS_ID: ButtonId = ButtonId(500);
const MEMBERS_ID: ButtonId = ButtonId(501);
const PRESET_ID: ButtonId = ButtonId(502);
const ACCENT_ID: ButtonId = ButtonId(503);
const FONT_ID: ButtonId = ButtonId(504);
const SPACING_ID: ButtonId = ButtonId(505);
const RADIUS_ID: ButtonId = ButtonId(506);

const ACCENTS: [Color; 4] = [
    Color(88, 101, 242),  // blurple
    Color(46, 164, 79),   // verde
    Color(235, 69, 158),  // fuchsia
    Color(240, 120, 40),  // naranja
];
const FONT_SCALES: [f32; 3] = [1.0, 0.9, 1.15];
const SPACING_SCALES: [f32; 3] = [1.0, 0.75, 1.3];
const RADIUS_SCALES: [f32; 3] = [1.0, 0.4, 1.8];

#[derive(Clone)]
struct Message {
    author: String,
    color: Color,
    time: String,
    content: String,
}

#[derive(Clone)]
struct Channel {
    name: String,
    topic: String,
    voice: bool,
}

#[derive(Clone)]
struct Server {
    name: String,
    initials: String,
    color: Color,
    channels: Vec<Channel>,
}

fn demo_servers() -> Vec<Server> {
    let text = |name: &str, topic: &str| Channel {
        name: name.to_string(),
        topic: topic.to_string(),
        voice: false,
    };
    let voice = |name: &str| Channel {
        name: name.to_string(),
        topic: String::new(),
        voice: true,
    };
    vec![
        Server {
            name: "Kairux Dev".to_string(),
            initials: "KD".to_string(),
            color: Color(88, 101, 242),
            channels: vec![
                text("anuncios", "Novedades del motor"),
                text("general", "Charla general del proyecto"),
                text("ayuda", "Preguntas y respuestas"),
                voice("Sala de voz"),
            ],
        },
        Server {
            name: "Rust ES".to_string(),
            initials: "R".to_string(),
            color: Color(190, 60, 40),
            channels: vec![
                text("general", "Comunidad Rust en español"),
                text("proyectos", "Muestra lo que construyes"),
                voice("Estudio"),
            ],
        },
        Server {
            name: "Diseño".to_string(),
            initials: "Di".to_string(),
            color: Color(40, 150, 120),
            channels: vec![
                text("criticas", "Feedback visual"),
                text("recursos", "Fuentes y referencias"),
            ],
        },
    ]
}

fn demo_messages() -> Vec<Vec<Vec<Message>>> {
    let msg = |author: &str, color: Color, time: &str, content: &str| Message {
        author: author.to_string(),
        color,
        time: time.to_string(),
        content: content.to_string(),
    };
    vec![
        vec![
            vec![msg(
                "Sistema",
                Color(88, 101, 242),
                "hoy 09:00",
                "Bienvenido al servidor de demostración. Los mensajes son locales.",
            )],
            vec![
                msg("Ana", Color(235, 69, 158), "hoy 10:02", "Hola a todos, ¿qué tal va el motor gráfico?"),
                msg("Luis", Color(46, 164, 79), "hoy 10:05", "Muy bien, acabo de probar la cobertura GPU nativa."),
                msg("Marta", Color(240, 120, 40), "hoy 10:11", "Los tokens de diseño nuevos se notan un montón en el cliente."),
            ],
            vec![msg(
                "Ana",
                Color(235, 69, 158),
                "hoy 11:20",
                "¿Alguien puede revisar el PR de tipografía?",
            )],
            vec![],
        ],
        vec![
            vec![msg(
                "Rust ES",
                Color(190, 60, 40),
                "ayer",
                "Hilo semanal de proyectos: compartan capturas.",
            )],
            vec![msg(
                "Pedro",
                Color(60, 130, 240),
                "ayer",
                "Publiqué mi editor de código hecho con Kairux.",
            )],
            vec![],
        ],
        vec![
            vec![msg(
                "Sofía",
                Color(40, 150, 120),
                "hoy 08:30",
                "Nueva paleta: probad el tema Kairux en ajustes.",
            )],
            vec![],
        ],
    ]
}

struct Member {
    name: String,
    role_color: Color,
    online: bool,
    activity: String,
}

fn demo_members() -> Vec<Member> {
    let m = |name: &str, color: Color, online: bool, activity: &str| Member {
        name: name.to_string(),
        role_color: color,
        online,
        activity: activity.to_string(),
    };
    vec![
        m("Ana", Color(235, 69, 158), true, "Jugando a Rust"),
        m("Luis", Color(46, 164, 79), true, "Escuchando música"),
        m("Marta", Color(240, 120, 40), true, ""),
        m("Pedro", Color(60, 130, 240), true, "Programando"),
        m("Sofía", Color(40, 150, 120), false, ""),
        m("Diego", Color(150, 150, 160), false, ""),
    ]
}

struct ChatState {
    controller: TextEditingController,
    fonts: FontManager,
    family: FontFamily,
    servers: Vec<Server>,
    messages: Vec<Vec<Vec<Message>>>,
    server: usize,
    channel: usize,
    gateway: LocalGateway,
    geometry: Option<TextGeometry>,
    drag_anchor: Option<usize>,
    notice: Option<String>,
}

impl ChatState {
    fn new() -> Self {
        Self {
            controller: TextEditingController::new(),
            fonts: FontManager::with_builtin_fonts().expect("fuentes integradas"),
            family: FontFamily::default(),
            servers: demo_servers(),
            messages: demo_messages(),
            server: 0,
            channel: 1,
            gateway: LocalGateway::new(),
            geometry: None,
            drag_anchor: None,
            notice: None,
        }
    }

    fn style(&self) -> TextStyle {
        TextStyle::new(16.0)
    }

    fn current_channel(&self) -> (usize, usize) {
        let server = self.server.min(self.servers.len().saturating_sub(1));
        let channel = self.channel.min(
            self.servers
                .get(server)
                .map(|s| s.channels.len().saturating_sub(1))
                .unwrap_or(0),
        );
        (server, channel)
    }
}

fn sanitize_single_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn apply_composer_edit(state: &mut ChatState, event: &EditEvent) -> bool {
    let changed = match event {
        EditEvent::Text(text) => {
            let cleaned = sanitize_single_line(text);
            state.controller.insert_text(&cleaned)
        }
        EditEvent::Command(command) => match command {
            EditCommand::Backspace => state.controller.delete_backward(),
            EditCommand::Delete => state.controller.delete_forward(),
            EditCommand::InsertNewline => false,
            EditCommand::MoveLeft => state.controller.move_left(),
            EditCommand::MoveRight => state.controller.move_right(),
            EditCommand::MoveStart => state.controller.move_start(),
            EditCommand::MoveEnd => state.controller.move_end(),
            EditCommand::MoveUp => state.controller.move_start(),
            EditCommand::MoveDown => state.controller.move_end(),
            EditCommand::SelectAll => state.controller.select_all(),
            EditCommand::ExtendSelectionLeft => state.controller.extend_selection_left(),
            EditCommand::ExtendSelectionRight => state.controller.extend_selection_right(),
            EditCommand::ExtendSelectionStart => state.controller.extend_selection_start(),
            EditCommand::ExtendSelectionEnd => state.controller.extend_selection_end(),
            EditCommand::ExtendSelectionUp => state.controller.extend_selection_start(),
            EditCommand::ExtendSelectionDown => state.controller.extend_selection_end(),
        },
        EditEvent::ImeCommit {
            text,
            new_cursor_position,
        } => state
            .controller
            .commit_text(&sanitize_single_line(text), *new_cursor_position),
        EditEvent::ImeSetComposing {
            text,
            new_cursor_position,
        } => state
            .controller
            .set_composing_text(&sanitize_single_line(text), *new_cursor_position),
        EditEvent::ImeSetComposingRegion {
            start_utf16,
            end_utf16,
        } => state
            .controller
            .set_composing_region_utf16(*start_utf16, *end_utf16)
            .unwrap_or(false),
        EditEvent::ImeFinishComposing => state.controller.finish_composing_text(),
        EditEvent::ImeCancelComposing => state.controller.cancel_composing_text(),
        EditEvent::ImeSetSelection {
            start_utf16,
            end_utf16,
        } => state
            .controller
            .set_selection_utf16(*start_utf16, *end_utf16)
            .unwrap_or(false),
        EditEvent::ImeDeleteSurrounding {
            before_utf16,
            after_utf16,
        } => state
            .controller
            .delete_surrounding_text_utf16(*before_utf16, *after_utf16),
        EditEvent::ImeDeleteSurroundingCodePoints { before, after } => {
            state
                .controller
                .delete_surrounding_text_in_code_points(*before, *after)
        }
    };
    changed
}

struct ComposerPaint {
    width: usize,
    height: usize,
    text: String,
    placeholder: String,
    cursor_x: Option<f32>,
    style: TextStyle,
    family: FontFamily,
    bg: Color,
    fg: Color,
    caret: Color,
    placeholder_color: Color,
    radius: usize,
}

impl CustomPaint for ComposerPaint {
    fn measure(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        canvas.draw_rounded_rect(
            Rect::new(0.0, 0.0, self.width as f32, self.height as f32),
            self.radius as f32,
            &Paint::solid(self.bg),
        );
        let shown = if self.text.is_empty() {
            canvas.draw_text(
                &self.placeholder,
                Point::new(12.0, 10.0),
                &self.style,
                &self.family,
                self.placeholder_color,
            );
        } else {
            canvas.draw_text(
                &self.text,
                Point::new(12.0, 10.0),
                &self.style,
                &self.family,
                self.fg,
            );
        };
        let _ = shown;
        if let Some(x) = self.cursor_x {
            canvas.draw_rect(
                Rect::new(12.0 + x, 8.0, 2.0, self.height as f32 - 16.0),
                &Paint::solid(self.caret),
            );
        }
    }
}

fn discord_dark() -> MaterialTheme {
    MaterialTheme::dark().derived(|theme| {
        theme.colors.surface = Color(30, 31, 34);
        theme.colors.elevated = Color(43, 45, 49);
        theme.colors.on_surface = Color(219, 222, 230);
        theme.colors.on_surface_variant = Color(149, 153, 168);
        theme.colors.primary = Color(88, 101, 242);
        theme.colors.on_primary = Color(255, 255, 255);
        theme.colors.primary_container = Color(58, 63, 110);
        theme.colors.on_primary_container = Color(230, 232, 255);
        theme.colors.secondary_container = Color(43, 45, 49);
        theme.colors.on_secondary_container = Color(219, 222, 230);
    })
}

fn discord_light() -> MaterialTheme {
    MaterialTheme::light().derived(|theme| {
        theme.colors.surface = Color(255, 255, 255);
        theme.colors.elevated = Color(242, 243, 245);
        theme.colors.on_surface = Color(43, 45, 49);
        theme.colors.on_surface_variant = Color(110, 115, 124);
        theme.colors.primary = Color(88, 101, 242);
        theme.colors.on_primary = Color(255, 255, 255);
        theme.colors.primary_container = Color(224, 227, 255);
        theme.colors.on_primary_container = Color(50, 54, 120);
        theme.colors.secondary_container = Color(242, 243, 245);
        theme.colors.on_secondary_container = Color(43, 45, 49);
    })
}

pub(crate) struct App {
    preset: usize,
    accent_idx: usize,
    font_idx: usize,
    spacing_idx: usize,
    radius_idx: usize,
    show_members: bool,
    show_settings: bool,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            preset: 0,
            accent_idx: 0,
            font_idx: 0,
            spacing_idx: 0,
            radius_idx: 0,
            show_members: true,
            show_settings: false,
        }
    }

    fn build_theme(&self) -> MaterialTheme {
        let mut theme = match self.preset {
            1 => discord_light(),
            2 => MaterialTheme::light(),
            _ => discord_dark(),
        };
        if self.accent_idx > 0 {
            theme = theme.with_accent(ACCENTS[self.accent_idx - 1]);
        }
        theme = theme.with_font_scale(FONT_SCALES[self.font_idx]);
        let spacing = SPACING_SCALES[self.spacing_idx];
        theme = theme.derived(|theme| {
            theme.tokens.spacing.xs *= spacing;
            theme.tokens.spacing.sm *= spacing;
            theme.tokens.spacing.md *= spacing;
            theme.tokens.spacing.lg *= spacing;
            theme.tokens.spacing.xl *= spacing;
            theme.tokens.component.button_padding =
                (theme.tokens.component.button_padding as f32 * spacing).round() as usize;
            theme.tokens.component.card_padding =
                (theme.tokens.component.card_padding as f32 * spacing).round() as usize;
            let radius = RADIUS_SCALES[self.radius_idx];
            theme.tokens.shape.small =
                (theme.tokens.shape.small as f32 * radius).round() as usize;
            theme.tokens.shape.medium =
                (theme.tokens.shape.medium as f32 * radius).round() as usize;
            theme.tokens.shape.large =
                (theme.tokens.shape.large as f32 * radius).round() as usize;
        });
        theme
    }

    fn preset_label(&self) -> &'static str {
        match self.preset {
            1 => "Discord claro",
            2 => "Kairux",
            _ => "Discord oscuro",
        }
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!(
            "title = Discord Kairux\ntheme = dark\nfont = roboto\n",
            include_str!("../../desktop/window.rc"),
        )
        .parse()
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let mut store = kairux::widgets::StateStore::default();
        let mut ctx = BuildContext::new(&mut store);
        self.build_with_context(theme, &mut ctx)
    }

    fn build_with_context(&self, _theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        let theme = self.build_theme();
        let dims = ctx.diagnostics();
        let logical_w = dims.logical_width as f32;
        let logical_h = dims.logical_height as f32;
        let chat_key = WidgetKey::new("discord-client", "chat");

        // --- Claim state, compute composer geometry, snapshot. ---
        let (servers, messages, server_idx, channel_idx, composer_text, cursor_x, style, family, notice) = {
            let state = ctx.state::<ChatState>(&chat_key, ChatState::new);
            let (server, channel) = state.current_channel();
            state.server = server;
            state.channel = channel;
            let sanitized = sanitize_single_line(state.controller.text());
            let geometry =
                layout_geometry(&state.fonts, &state.family, &sanitized, &state.style());
            state.geometry = geometry.as_ref().ok().cloned();
            let cursor_x = geometry
                .as_ref()
                .map(|g| g.cursor_x(state.controller.cursor()))
                .unwrap_or(0.0);
            (
                state.servers.clone(),
                state
                    .messages
                    .get(server)
                    .and_then(|by_channel| by_channel.get(channel))
                    .cloned()
                    .unwrap_or_default(),
                server,
                channel,
                sanitized,
                cursor_x,
                state.style(),
                state.family.clone(),
                state.notice.clone(),
            )
        };

        ctx.register_focus(&chat_key, true, Some(COMPOSER_ID));
        let text_key = chat_key.clone();
        ctx.bind_text(text_key, |state: &mut ChatState, event: &EditEvent| {
            apply_composer_edit(state, event)
        });
        ctx.bind_text_snapshot(chat_key.clone(), |state: &ChatState| {
            let c = &state.controller;
            let (a, f) = c.selection_utf16();
            let (s0, e0) = if a <= f { (a, f) } else { (f, a) };
            let comp = c.composing_range().and_then(|r| {
                let s = kairux::editing::utf8_offset_to_utf16(c.text(), r.start).ok()?;
                let e = kairux::editing::utf8_offset_to_utf16(c.text(), r.end).ok()?;
                Some((s, e))
            });
            Some(kairux::widgets::TextSnapshot {
                text: c.text().to_string(),
                selection_utf16: (s0, e0),
                composing_utf16: comp,
            })
        });
        let pointer_key = chat_key.clone();
        ctx.bind_pointer(
            COMPOSER_ID,
            pointer_key,
            move |state: &mut ChatState, sample| {
                if sample.phase != PointerPhase::Up
                    && let Some(geometry) = &state.geometry
                {
                    let local_x = sample.x as f32 - sample.rect.0 as f32 - 12.0;
                    let local_y = sample.y as f32 - sample.rect.1 as f32;
                    let _ = local_y;
                    let offset = geometry.hit_test(local_x.max(0.0));
                    return state.controller.set_cursor(offset).unwrap_or(false);
                }
                false
            },
        );
        for (index, _) in servers.iter().enumerate() {
            let key = chat_key.clone();
            ctx.bind_button(
                ButtonId(SERVER_BASE + index as u64),
                key,
                move |state: &mut ChatState| {
                    state.server = index;
                    state.channel = 0;
                    state.notice = None;
                    true
                },
            );
        }
        if let Some(server) = servers.get(server_idx) {
            for (index, _) in server.channels.iter().enumerate() {
                let key = chat_key.clone();
                ctx.bind_button(
                    ButtonId(CHANNEL_BASE + index as u64),
                    key,
                    move |state: &mut ChatState| {
                        state.channel = index;
                        true
                    },
                );
            }
        }
        ctx.bind_button(SEND_ID, chat_key.clone(), |state: &mut ChatState| {
            let content = state.controller.text().trim().to_string();
            if content.is_empty() {
                return false;
            }
            let (server, channel) = state.current_channel();
            let channel_name = state
                .servers
                .get(server)
                .and_then(|s| s.channels.get(channel))
                .map(|c| c.name.clone())
                .unwrap_or_default();
            match state.gateway.send_message(&channel_name, &content) {
                Ok(id) => {
                    if let Some(by_channel) = state.messages.get_mut(server)
                        && let Some(list) = by_channel.get_mut(channel)
                    {
                        list.push(Message {
                            author: "Tú".to_string(),
                            color: Color(88, 101, 242),
                            time: "ahora".to_string(),
                            content,
                        });
                    }
                    state.controller.clear();
                    state.notice = Some(format!("Mensaje local enviado ({id})"));
                    true
                }
                Err(error) => {
                    state.notice = Some(format!("No pude enviar: {error}"));
                    true
                }
            }
        });

        let spacing = theme.tokens.spacing;
        let pad = |value: f32| value.round() as usize;

        // --- Server rail ---
        let mut rail_children = vec![theme.text("Kairux")];
        for (index, server) in servers.iter().enumerate() {
            let selected = index == server_idx;
            let avatar = Avatar::new(server.initials.clone())
                .size((theme.tokens.component.avatar_size + 4) as usize)
                .background(server.color)
                .text_color(Color(255, 255, 255))
                .build();
            rail_children.push(
                kairux::button(ButtonId(SERVER_BASE + index as u64), avatar)
                    .background(if selected {
                        theme.colors.primary
                    } else {
                        theme.colors.elevated
                    })
                    .rounded(theme.tokens.shape.full)
                    .padding(2),
            );
        }
        rail_children.push(
            theme
                .filled_tonal_button(SETTINGS_ID, "Ajustes")
                .padding(pad(spacing.sm)),
        );
        let rail = Column::new()
            .spacing(pad(spacing.md))
            .padding(pad(spacing.md))
            .children(rail_children)
            .build();
        let rail = rail.background(theme.colors.elevated);

        // --- Channel sidebar ---
        let server = &servers[server_idx];
        let mut sidebar_children = vec![theme.styled_text(
            server.name.clone(),
            theme.typography.title,
            theme.colors.on_surface,
        )];
        let mut current_voice = false;
        for (index, channel) in server.channels.iter().enumerate() {
            if channel.voice != current_voice {
                current_voice = channel.voice;
                sidebar_children.push(theme.styled_text(
                    if channel.voice { "VOZ" } else { "TEXTO" },
                    theme.typography.label,
                    theme.colors.on_surface_variant,
                ));
            }
            let selected = index == channel_idx && !channel.voice;
            let label = if channel.voice {
                channel.name.clone()
            } else {
                format!("# {}", channel.name)
            };
            sidebar_children.push(
                kairux::button(
                    ButtonId(CHANNEL_BASE + index as u64),
                    Row::new()
                        .spacing(pad(spacing.sm))
                        .child(theme.styled_text(
                            label,
                            theme.typography.body,
                            if selected {
                                theme.colors.on_primary_container
                            } else {
                                theme.colors.on_surface
                            },
                        ))
                        .build(),
                )
                .background(if selected {
                    theme.colors.primary_container
                } else {
                    theme.colors.surface
                })
                .rounded(theme.tokens.shape.small)
                .padding(pad(spacing.sm))
                .stretch(),
            );
        }
        sidebar_children.push(
            Row::new()
                .spacing(pad(spacing.sm))
                .child(
                    Avatar::new("Tú")
                        .size(theme.tokens.component.avatar_size)
                        .background(theme.colors.primary)
                        .text_color(theme.colors.on_primary)
                        .build(),
                )
                .child(
                    Column::new()
                        .child(theme.styled_text(
                            "Tú",
                            theme.typography.body,
                            theme.colors.on_surface,
                        ))
                        .child(theme.styled_text(
                            "en línea",
                            theme.typography.supporting,
                            theme.colors.on_surface_variant,
                        ))
                        .build(),
                )
                .build(),
        );
        // Narrow (phone) layout: the channel sidebar is
        // replaced by a chip row over the messages so the
        // main column keeps a usable width at 393px.
        let narrow = logical_w < 560.0;
        let sidebar_width = if narrow { 0usize } else { 232usize };
        let members_shown = self.show_members && logical_w >= 700.0;
        let sidebar = if narrow {
            theme.text("").build()
        } else {
            let sidebar = Column::new()
                .spacing(pad(spacing.sm))
                .padding(pad(spacing.md))
                .children(sidebar_children)
                .build();
            kairux::widgets::SizedBox::new()
                .width(sidebar_width)
                .child(sidebar)
                .background(theme.colors.surface)
                .build()
        };

        // --- Main column ---
        let channel = &server.channels[channel_idx];
        let members_w = if members_shown && !self.show_settings {
            200usize
        } else {
            0
        };
        let settings_w = if self.show_settings { 252usize } else { 0 };
        let composer_w = (logical_w - 76.0 - sidebar_width as f32 - members_w as f32
            - settings_w as f32 - 210.0)
            .max(120.0) as usize;
        let messages_h = (logical_h - 330.0).max(120.0) as usize;
        let composer_h = (theme.tokens.component.touch_target + 8) as usize;
        let _ = logical_h;
        let mut message_views: Vec<View> = Vec::new();
        if channel.voice {
            message_views.push(theme.text("Canal de voz (demo sin audio)"));
        } else {
            for message in &messages {
                message_views.push(
                    Row::new()
                        .spacing(pad(spacing.md))
                        .child(
                            Avatar::new(
                                message
                                    .author
                                    .chars()
                                    .take(2)
                                    .collect::<String>(),
                            )
                            .size(theme.tokens.component.avatar_size)
                            .background(message.color)
                            .text_color(Color(255, 255, 255))
                            .build(),
                        )
                        .child(
                            Column::new()
                                .flex(1)
                                .spacing(2)
                                .child(
                                    Row::new()
                                        .spacing(pad(spacing.sm))
                                        .child(theme.styled_text(
                                            message.author.clone(),
                                            theme.typography.label,
                                            message.color,
                                        ))
                                        .child(theme.styled_text(
                                            message.time.clone(),
                                            theme.typography.supporting,
                                            theme.colors.on_surface_variant,
                                        ))
                                        .build(),
                                )
                                .child(
                                    Text::new(message.content.clone())
                                        .style(theme.typography.body)
                                        .color(theme.colors.on_surface)
                                        .font_family(theme.typography.family.clone())
                                        .wrap(kairux::typography::TextWrap::Word)
                                        .build(),
                                )
                                .build(),
                        )
                        .build(),
                );
            }
            if messages.is_empty() {
                message_views.push(theme.text("Sin mensajes todavía. ¡Escribe el primero!"));
            }
        }
        let main_column = Column::new()
            .spacing(pad(spacing.md))
            .padding(pad(spacing.md))
            .child(
                Row::new()
                    .spacing(pad(spacing.sm))
                    .child(theme.styled_text(
                        format!("# {}", channel.name),
                        theme.typography.title,
                        theme.colors.on_surface,
                    ))
                    .child(theme.styled_text(
                        channel.topic.clone(),
                        theme.typography.supporting,
                        theme.colors.on_surface_variant,
                    ))
                    .child(if narrow {
                        theme.text("").build()
                    } else {
                        theme.filled_tonal_button(MEMBERS_ID, "Miembros")
                    })
                    .build(),
            )
            .child(if narrow {
                let mut chips: Vec<View> = Vec::new();
                for (index, channel) in server.channels.iter().enumerate() {
                    if channel.voice {
                        continue;
                    }
                    let selected = index == channel_idx;
                    chips.push(
                        kairux::button(
                            ButtonId(CHANNEL_BASE + index as u64),
                            theme.styled_text(
                                format!("# {}", channel.name),
                                theme.typography.label,
                                if selected {
                                    theme.colors.on_primary_container
                                } else {
                                    theme.colors.on_surface
                                },
                            ),
                        )
                        .background(if selected {
                            theme.colors.primary_container
                        } else {
                            theme.colors.elevated
                        })
                        .rounded(theme.tokens.shape.small)
                        .padding(pad(spacing.sm)),
                    );
                }
                Row::new().spacing(pad(spacing.sm)).children(chips).build()
            } else {
                theme.text("").build()
            })
            .child(
                kairux::widgets::SizedBox::new()
                    .height(messages_h)
                    .child(
                        VerticalScroll::new(ScrollId(88))
                            .child(
                                kairux::widgets::SizedBox::new()
                                    .width((logical_w
                                        - 76.0
                                        - sidebar_width as f32
                                        - members_w as f32
                                        - settings_w as f32
                                        - 96.0)
                                        .max(140.0) as usize)
                                    .child(
                                        Column::new()
                                            .spacing(pad(spacing.md))
                                            .children(message_views)
                                            .build(),
                                    )
                                    .build(),
                            )
                            .build(),
                    )
                    .build(),
            )
            .child(kairux::widgets::expanded(
                kairux::widgets::SizedBox::new().build(),
            ))
            .child(
                Row::new()
                    .spacing(pad(spacing.sm))
                    .child(
                        kairux::button(
                            COMPOSER_ID,
                            Custom::from_paint(ComposerPaint {
                                width: composer_w,
                                height: composer_h,
                                text: composer_text.clone(),
                                placeholder: format!("Enviar mensaje a #{}", channel.name),
                                cursor_x: Some(cursor_x),
                                style,
                                family: family.clone(),
                                bg: theme.colors.elevated,
                                fg: theme.colors.on_surface,
                                caret: theme.colors.primary,
                                placeholder_color: theme.colors.on_surface_variant,
                                radius: theme.tokens.shape.medium,
                            })
                            .build(),
                        )
                        .padding(0),
                    )
                    .child(theme.filled_tonal_button(SEND_ID, "Enviar"))
                    .build(),
            )
            .child(theme.text(notice.unwrap_or_else(|| {
                "Datos locales de demostración · sin conexión a Discord".to_string()
            })))
            .build();
        let main_column = main_column.flex(1);

        // --- Right panel: settings or members ---
        let right_panel = if self.show_settings {
            let settings = Column::new()
                .spacing(pad(spacing.sm))
                .padding(pad(spacing.md))
                .child(theme.styled_text(
                    "Apariencia",
                    theme.typography.title,
                    theme.colors.on_surface,
                ))
                .child(theme.filled_tonal_button(
                    PRESET_ID,
                    format!("Tema: {}", self.preset_label()),
                ))
                .child(theme.filled_tonal_button(
                    ACCENT_ID,
                    format!(
                        "Acento: {}",
                        if self.accent_idx == 0 {
                            "del tema".to_string()
                        } else {
                            ["Blurple", "Verde", "Fuchsia", "Naranja"][self.accent_idx - 1]
                                .to_string()
                        }
                    ),
                ))
                .child(theme.filled_tonal_button(
                    FONT_ID,
                    format!(
                        "Fuente: ×{}",
                        FONT_SCALES[self.font_idx]
                    ),
                ))
                .child(theme.filled_tonal_button(
                    SPACING_ID,
                    format!("Espaciado: ×{}", SPACING_SCALES[self.spacing_idx]),
                ))
                .child(theme.filled_tonal_button(
                    RADIUS_ID,
                    format!("Radio: ×{}", RADIUS_SCALES[self.radius_idx]),
                ))
                .child(theme.text(
                    "Los mismos widgets, otra identidad: todo sale de los tokens del tema.",
                ))
                .build();
            Some(
                kairux::widgets::SizedBox::new()
                    .width(252)
                    .child(settings)
                    .background(theme.colors.elevated)
                    .build(),
            )
        } else if members_shown {
            let mut rows = vec![theme.styled_text(
                "EN LÍNEA",
                theme.typography.label,
                theme.colors.on_surface_variant,
            )];
            for member in demo_members().iter().filter(|m| m.online) {
                rows.push(
                    Row::new()
                        .spacing(pad(spacing.sm))
                        .child(
                            Avatar::new(
                                member.name.chars().take(2).collect::<String>(),
                            )
                            .size(32)
                            .background(member.role_color)
                            .text_color(Color(255, 255, 255))
                            .build(),
                        )
                        .child(
                            Column::new()
                                .child(theme.styled_text(
                                    member.name.clone(),
                                    theme.typography.body,
                                    member.role_color,
                                ))
                                .child(theme.styled_text(
                                    member.activity.clone(),
                                    theme.typography.supporting,
                                    theme.colors.on_surface_variant,
                                ))
                                .build(),
                        )
                        .build(),
                );
            }
            rows.push(theme.styled_text(
                "DESCONECTADOS",
                theme.typography.label,
                theme.colors.on_surface_variant,
            ));
            for member in demo_members().iter().filter(|m| !m.online) {
                rows.push(
                    Row::new()
                        .spacing(pad(spacing.sm))
                        .child(
                            Avatar::new(
                                member.name.chars().take(2).collect::<String>(),
                            )
                            .size(32)
                            .background(Color(110, 112, 120))
                            .text_color(Color(255, 255, 255))
                            .build(),
                        )
                        .child(theme.styled_text(
                            member.name.clone(),
                            theme.typography.body,
                            theme.colors.on_surface_variant,
                        ))
                        .build(),
                );
            }
            Some(
                kairux::widgets::SizedBox::new()
                    .width(200)
                    .child(
                        Column::new()
                            .spacing(pad(spacing.sm))
                            .padding(pad(spacing.md))
                            .children(rows)
                            .build(),
                    )
                    .background(theme.colors.surface)
                    .build(),
            )
        } else {
            None
        };

        let mut root_children = vec![rail, sidebar, main_column];
        if let Some(panel) = right_panel {
            root_children.push(panel);
        }
        let body = Row::new()
            .spacing(0)
            .children(root_children)
            .build();

        MaterialApp::new(&theme).build(|theme| {
            Scaffold::new(body).app_bar(theme.styled_text(
                "Discord Kairux",
                theme.typography.title,
                theme.colors.on_surface,
            ))
        })
    }

    fn on_click(&mut self, id: ButtonId) {
        match id {
            SETTINGS_ID => {
                self.show_settings = !self.show_settings;
            }
            MEMBERS_ID => {
                self.show_members = !self.show_members;
            }
            PRESET_ID => {
                self.preset = (self.preset + 1) % 3;
            }
            ACCENT_ID => {
                self.accent_idx = (self.accent_idx + 1) % 5;
            }
            FONT_ID => {
                self.font_idx = (self.font_idx + 1) % FONT_SCALES.len();
            }
            SPACING_ID => {
                self.spacing_idx = (self.spacing_idx + 1) % SPACING_SCALES.len();
            }
            RADIUS_ID => {
                self.radius_idx = (self.radius_idx + 1) % RADIUS_SCALES.len();
            }
            _ => {}
        }
    }
}
