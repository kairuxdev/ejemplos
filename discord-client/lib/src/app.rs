//! Discord Kairux — native reference client (Phases 07A–07C).
//!
//! A Discord-style functional layout built only with the
//! public Kairux API: design tokens (07A) plus declarative
//! styles, variants and control templates (07B). The same
//! widgets switch between Discord dark/light, the Kairux
//! theme and a minimal theme, with accent, font scale,
//! spacing and radius configurable without rebuilding the
//! structure. Layout adapts through breakpoints/viewport
//! metrics (07C): compact shows channel chips, medium adds
//! the sidebar, expanded adds members — one build, with
//! channel, draft and scroll state preserved across
//! distributions and keyboard changes. Reusable app
//! components (ServerItem,
//! ChannelItem, MessageItem, MemberItem, MessageComposer,
//! settings buttons) live below; framework-level controls
//! stay in Kairux. Icons are drawn with the Canvas engine
//! (`CustomPaint`), never emoji glyphs. Messages are local
//! demo data sent through `DiscordGateway` (see
//! `gateway.rs`); the official OAuth2/REST/Gateway
//! integration is prepared behind that trait, with no
//! network calls in this phase.

#[path = "gateway.rs"]
mod gateway;

use gateway::{DiscordGateway, LocalGateway};
use kairux::editing::{
    EditCommand, EditEvent, TextEditingController, TextGeometry, layout_geometry,
};
use kairux::material::{MaterialApp, MaterialTheme, Scaffold};
use kairux::typography::{FontFamily, FontManager, TextStyle};
use kairux::widgets::{
    Avatar, Badge, Breakpoints, BuildContext, Button, Column, ComponentVariant, ControlState,
    Custom, ListTile, Navigator, OverlayEntry, OverlayId, OverlayKind, OverlayStack, OverlayView,
    PointerPhase, Positioned, Row, SizeClass, Stack, Text, TextField, TextFieldState,
    VerticalScroll, Widget, WidgetKey, overlay_host,
};
use kairux::{
    ButtonId, Color, CustomPaint, Paint, PaintSink, Path, Point, Rect, ScrollId, View,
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
const BACK_ID: ButtonId = ButtonId(507);
const OVERLAY_BARRIER_ID: ButtonId = ButtonId(910);
const MENU_EDIT_ID: ButtonId = ButtonId(920);
const MENU_DELETE_ID: ButtonId = ButtonId(921);
const MENU_CLOSE_ID: ButtonId = ButtonId(922);
const EDIT_SAVE_ID: ButtonId = ButtonId(930);
const EDIT_CANCEL_ID: ButtonId = ButtonId(931);
const EDIT_FIELD_ID: ButtonId = ButtonId(932);
const CHANNEL_MENU_ID: ButtonId = ButtonId(940);
const CONFIRM_DELETE_ID: ButtonId = ButtonId(950);
const CONFIRM_CANCEL_ID: ButtonId = ButtonId(951);
const PROFILE_CLOSE_ID: ButtonId = ButtonId(960);
const SNACK_CLOSE_ID: ButtonId = ButtonId(970);
const MSG_MENU_BASE: u64 = 600;
const MEMBER_BASE: u64 = 700;

const ACCENTS: [Color; 4] = [
    Color(88, 101, 242), // blurple
    Color(46, 164, 79),  // verde
    Color(235, 69, 158), // fuchsia
    Color(240, 120, 40), // naranja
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
                msg(
                    "Ana",
                    Color(235, 69, 158),
                    "hoy 10:02",
                    "Hola a todos, ¿qué tal va el motor gráfico?",
                ),
                msg(
                    "Luis",
                    Color(46, 164, 79),
                    "hoy 10:05",
                    "Muy bien, acabo de probar la cobertura GPU nativa.",
                ),
                msg(
                    "Marta",
                    Color(240, 120, 40),
                    "hoy 10:11",
                    "Los tokens de diseño nuevos se notan un montón en el cliente.",
                ),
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

/// Top-level screens of the 07D navigation stack. Servers
/// and channels remain section state inside `Conversation`
/// (independent nested selection, preserved across pushes).
#[derive(Clone, Debug, PartialEq)]
enum DiscordScreen {
    Conversation,
    Appearance,
}

/// Typed overlay payloads (Phase 07D). Message operations
/// capture (server, channel, index) at open time.
#[derive(Clone, Debug)]
enum DiscordOverlay {
    MessageMenu {
        server: usize,
        channel: usize,
        index: usize,
        anchor: (f32, f32, f32, f32),
    },
    EditMessage {
        server: usize,
        channel: usize,
        index: usize,
    },
    ConfirmDelete {
        server: usize,
        channel: usize,
        index: usize,
    },
    MemberProfile {
        name: String,
    },
    ChannelMenu,
    Snackbar(String),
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
    nav: Navigator<DiscordScreen>,
    overlays: OverlayStack<DiscordOverlay>,
    /// Mirror of the edit dialog's TextField content,
    /// synced from its state each build (see build).
    edit_draft: String,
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
            nav: Navigator::new(DiscordScreen::Conversation),
            overlays: OverlayStack::new(),
            edit_draft: String::new(),
        }
    }

    /// Replaces any current snackbar with a new one.
    fn push_snackbar(&mut self, text: String) {
        self.overlays
            .retain(|entry| !matches!(entry.data, DiscordOverlay::Snackbar(_)));
        self.overlays.push(OverlayEntry::new(
            OverlayId(90),
            OverlayKind::Snackbar,
            DiscordOverlay::Snackbar(text),
        ));
    }

    fn style(&self) -> TextStyle {
        TextStyle::new(16.0)
    }

    /// Shared close handler for overlay buttons that only pop.
    fn pop_top_overlay(state: &mut ChatState) -> bool {
        state.overlays.pop().is_some()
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
    match event {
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
        EditEvent::ImeDeleteSurroundingCodePoints { before, after } => state
            .controller
            .delete_surrounding_text_in_code_points(*before, *after),
    }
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
        // Horizontal scroll following the cursor: once it
        // passes the visible width, text and caret shift
        // left inside the field clip (Phase 07C composer
        // scroll). Placeholder text never scrolls.
        let visible = (self.width as f32 - 24.0).max(0.0);
        let scroll = match self.cursor_x {
            Some(x) if x > visible => x - visible,
            _ => 0.0,
        };
        canvas.save();
        canvas.clip_rect(Rect::new(0.0, 0.0, self.width as f32, self.height as f32));
        if self.text.is_empty() {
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
                Point::new(12.0 - scroll, 10.0),
                &self.style,
                &self.family,
                self.fg,
            );
        }
        if let Some(x) = self.cursor_x {
            canvas.draw_rect(
                Rect::new(12.0 + x - scroll, 8.0, 2.0, self.height as f32 - 16.0),
                &Paint::solid(self.caret),
            );
        }
        canvas.restore();
    }
}

/// Speaker icon drawn with the Canvas engine (no emoji
/// glyphs): body, cone and two sound arcs in a 20x20 box.
struct SpeakerIconPaint {
    color: Color,
}

impl SpeakerIconPaint {
    fn view(color: Color) -> View {
        Custom::from_paint(Self { color }).build()
    }
}

impl CustomPaint for SpeakerIconPaint {
    fn measure(&self) -> (usize, usize) {
        (20, 20)
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let fill = Paint::solid(self.color);
        canvas.draw_rect(Rect::new(2.0, 7.0, 5.0, 6.0), &fill);
        let mut cone = Path::new();
        cone.move_to(Point::new(7.0, 7.0));
        cone.line_to(Point::new(13.0, 3.0));
        cone.line_to(Point::new(13.0, 17.0));
        cone.line_to(Point::new(7.0, 13.0));
        cone.close();
        canvas.draw_path(&cone, &fill);
        let arc = Paint::stroke(self.color, 1.6);
        canvas.draw_ellipse(Point::new(14.0, 10.0), 3.0, 4.0, &arc);
        canvas.draw_ellipse(Point::new(14.5, 10.0), 5.5, 7.0, &arc);
    }
}

/// Gear icon drawn with the Canvas engine: six teeth around
/// a ring with a punched center, in a 20x20 box.
struct GearIconPaint {
    color: Color,
    hole: Color,
}

impl GearIconPaint {
    fn view(color: Color, hole: Color) -> View {
        Custom::from_paint(Self { color, hole }).build()
    }
}

impl CustomPaint for GearIconPaint {
    fn paint(&self, canvas: &mut dyn PaintSink) {
        let fill = Paint::solid(self.color);
        for index in 0..6 {
            canvas.save();
            canvas.translate(kairux::Vector::new(10.0, 10.0));
            canvas.rotate(index as f32 * std::f32::consts::PI / 3.0);
            canvas.draw_rounded_rect(Rect::new(-1.8, -9.5, 3.6, 5.0), 1.2, &fill);
            canvas.restore();
        }
        canvas.draw_circle(Point::new(10.0, 10.0), 5.6, &fill);
        canvas.draw_circle(Point::new(10.0, 10.0), 2.2, &Paint::solid(self.hole));
    }

    fn measure(&self) -> (usize, usize) {
        (20, 20)
    }
}

fn discord_avatar(initials: impl Into<String>, color: Color, size: usize) -> View {
    Avatar::new(initials)
        .size(size)
        .background(color)
        .text_color(Color(255, 255, 255))
        .build()
}

/// Server rail entry: circular avatar with the modern pill
/// indicator on its left (tall when selected, a stub
/// otherwise); the avatar itself stays unstyled Ghost.
fn server_item(theme: &MaterialTheme, server: &Server, index: usize, selected: bool) -> View {
    let size = (theme.tokens.component.avatar_size + 4.0).round() as usize;
    let pill = kairux::widgets::Container::new()
        .width(4usize)
        .height(if selected { 40usize } else { 12usize })
        .background(if selected {
            theme.colors.on_surface
        } else {
            theme.colors.on_surface_variant
        })
        .rounded(4)
        .build();
    Row::new()
        .spacing(8)
        .cross_alignment(kairux::CrossAxisAlignment::Center)
        .child(pill)
        .child(
            Button::new(server.initials.clone())
                .id(ButtonId(SERVER_BASE + index as u64))
                .variant_with_theme(theme, ComponentVariant::Ghost)
                .state(ControlState::new().selected(selected))
                .child(discord_avatar(server.initials.clone(), server.color, size))
                .rounded(theme.tokens.shape.full.round() as usize)
                .padding(2)
                .build(),
        )
        .build()
}

/// Avatar with a presence dot anchored bottom-right (green
/// when online, gray when offline).
fn presence_avatar(initials: impl Into<String>, color: Color, size: usize, online: bool) -> View {
    let dot = kairux::widgets::SizedBox::new()
        .size(12, 12)
        .background(if online {
            Color(35, 165, 90)
        } else {
            Color(128, 132, 142)
        })
        .rounded(6)
        .build();
    Stack::new()
        .child(discord_avatar(initials, color, size))
        .child(Positioned::new(dot).right(0).bottom(0))
        .build()
}

/// Channel sidebar entry. Text channels get a "#" leading
/// slot; voice channels get the Canvas speaker icon. The
/// selected channel resolves Secondary + selected state.
fn channel_item(theme: &MaterialTheme, channel: &Channel, index: usize, selected: bool) -> View {
    let spacing_sm = theme.tokens.spacing.sm.round() as usize;
    let icon_color = if selected {
        theme.colors.on_primary_container
    } else {
        theme.colors.on_surface_variant
    };
    let leading = if channel.voice {
        SpeakerIconPaint::view(icon_color)
    } else {
        theme
            .styled_text("#", theme.typography.body, icon_color)
            .build()
    };
    let mut button = Button::new(channel.name.clone())
        .id(ButtonId(CHANNEL_BASE + index as u64))
        .leading(leading)
        .padding(spacing_sm)
        .rounded(theme.tokens.shape.small.round() as usize)
        .stretch();
    button = if selected {
        button
            .variant_with_theme(theme, ComponentVariant::Secondary)
            .state(ControlState::new().selected(true))
    } else {
        button
            .themed(theme)
            .text_color(theme.colors.on_surface_variant)
    };
    if channel.name == "general" && !channel.voice {
        button = button.trailing(Badge::count(3));
    }
    button.build()
}

/// Compact channel chip for the narrow (phone) layout.
fn channel_chip(theme: &MaterialTheme, channel: &Channel, index: usize, selected: bool) -> View {
    let variant = if selected {
        ComponentVariant::Secondary
    } else {
        ComponentVariant::Ghost
    };
    Button::new(format!("# {}", channel.name))
        .id(ButtonId(CHANNEL_BASE + index as u64))
        .variant_with_theme(theme, variant)
        .state(ControlState::new().selected(selected))
        .padding(theme.tokens.spacing.sm.round() as usize)
        .build()
}

/// Message history entry built on `ListTile`. Grouped
/// messages (same author as the previous one) drop the
/// avatar/author header and keep only a gutter timestamp,
/// matching the modern Discord rhythm.
fn message_item(theme: &MaterialTheme, message: &Message, index: usize, grouped: bool) -> View {
    let initials: String = message.author.chars().take(2).collect();
    let avatar_size = theme.tokens.component.avatar_size.round() as usize;
    let (leading, title): (View, View) = if grouped {
        (
            kairux::widgets::SizedBox::new()
                .size(avatar_size, avatar_size)
                .build(),
            theme.styled_text(
                message.time.clone(),
                theme.typography.supporting,
                theme.colors.on_surface_variant,
            ),
        )
    } else {
        (
            discord_avatar(initials, message.color, avatar_size),
            Row::new()
                .spacing(theme.tokens.spacing.sm.round() as usize)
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
    };
    ListTile::new()
        .trailing(
            Button::new("...")
                .id(ButtonId(MSG_MENU_BASE + index as u64))
                .variant_with_theme(theme, ComponentVariant::Ghost)
                .padding(theme.tokens.spacing.xs.round() as usize),
        )
        .leading(leading)
        .title(title)
        .subtitle(
            Text::new(message.content.clone())
                .style(theme.typography.body)
                .color(theme.colors.on_surface)
                .font_family(theme.typography.family.clone())
                .wrap(kairux::typography::TextWrap::Word),
        )
        .themed(theme)
        .build()
}

/// Member list entry; offline members render inert through
/// the disabled state of the tile.
fn member_item(theme: &MaterialTheme, member: &Member, index: usize) -> View {
    let initials: String = member.name.chars().take(2).collect();
    let bg = if member.online {
        member.role_color
    } else {
        Color(110, 112, 120)
    };
    let mut tile = ListTile::new()
        .trailing(
            Button::new("Ver")
                .id(ButtonId(MEMBER_BASE + index as u64))
                .variant_with_theme(theme, ComponentVariant::Ghost)
                .padding(theme.tokens.spacing.xs.round() as usize),
        )
        .leading(presence_avatar(initials, bg, 32, member.online))
        .title(theme.styled_text(
            member.name.clone(),
            theme.typography.body,
            member.role_color,
        ))
        .enabled(member.online)
        .themed(theme);
    if !member.activity.is_empty() {
        tile = tile.subtitle(
            Text::new(member.activity.clone())
                .style(theme.typography.supporting)
                .color(theme.colors.on_surface_variant)
                .font_family(theme.typography.family.clone())
                .wrap(kairux::typography::TextWrap::Word),
        );
    }
    tile.build()
}

/// Current-user row at the foot of the channel sidebar.
fn user_panel(theme: &MaterialTheme) -> View {
    Row::new()
        .spacing(theme.tokens.spacing.sm.round() as usize)
        .child(presence_avatar(
            "Tú",
            theme.colors.primary,
            theme.tokens.component.avatar_size.round() as usize,
            true,
        ))
        .child(
            Column::new()
                .child(theme.styled_text("Tú", theme.typography.body, theme.colors.on_surface))
                .child(theme.styled_text(
                    "en línea",
                    theme.typography.supporting,
                    theme.colors.on_surface_variant,
                ))
                .build(),
        )
        .build()
}

/// Inputs for the custom Canvas composer field.
struct ComposerArgs<'a> {
    theme: &'a MaterialTheme,
    channel_name: &'a str,
    text: String,
    cursor_x: f32,
    style: TextStyle,
    family: FontFamily,
    width: usize,
    height: usize,
}

/// Message composer: the custom Canvas field inside the
/// framework Button (identity and padding explicit). Focus,
/// pointer and IME bindings stay in `build_with_context`.
fn message_composer(args: ComposerArgs<'_>) -> View {
    let ComposerArgs {
        theme,
        channel_name,
        text,
        cursor_x,
        style,
        family,
        width,
        height,
    } = args;
    Button::new("")
        .id(COMPOSER_ID)
        .child(
            Custom::from_paint(ComposerPaint {
                width,
                height,
                text,
                placeholder: if width < 170 {
                    format!("#{channel_name}")
                } else {
                    format!("Mensaje a #{channel_name}")
                },
                cursor_x: Some(cursor_x),
                style,
                family,
                bg: theme.colors.elevated,
                fg: theme.colors.on_surface,
                caret: theme.colors.primary,
                placeholder_color: theme.colors.on_surface_variant,
                radius: height / 2,
            })
            .build(),
        )
        .background(theme.colors.elevated)
        .rounded(theme.tokens.shape.full.round() as usize)
        .padding(0)
        .build()
}

/// Settings/appearance button in a given variant.
fn settings_button(
    theme: &MaterialTheme,
    id: ButtonId,
    label: String,
    variant: ComponentVariant,
) -> View {
    Button::new(label)
        .id(id)
        .variant_with_theme(theme, variant)
        .padding(theme.tokens.spacing.sm.round() as usize)
        .build()
}

fn discord_dark() -> MaterialTheme {
    // Modern layered neutrals: near-black rail, dark sidebar,
    // lighter main surface; selection reads as raised gray.
    MaterialTheme::dark().derived(|theme| {
        theme.colors.surface = Color(49, 51, 56);
        theme.colors.elevated = Color(43, 45, 49);
        theme.colors.tertiary_container = Color(30, 31, 34);
        theme.colors.on_tertiary_container = Color(242, 243, 245);
        theme.colors.on_surface = Color(242, 243, 245);
        theme.colors.on_surface_variant = Color(181, 186, 193);
        theme.colors.primary = Color(88, 101, 242);
        theme.colors.on_primary = Color(255, 255, 255);
        theme.colors.primary_container = Color(71, 82, 196);
        theme.colors.on_primary_container = Color(230, 232, 255);
        theme.colors.secondary_container = Color(64, 66, 73);
        theme.colors.on_secondary_container = Color(242, 243, 245);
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
        theme.colors.secondary_container = Color(227, 231, 238);
        theme.colors.on_secondary_container = Color(43, 45, 49);
        theme.colors.tertiary_container = Color(227, 229, 232);
        theme.colors.on_tertiary_container = Color(49, 51, 56);
    })
}

/// Minimalist preset: monochrome surfaces, square corners,
/// no elevation, compact spacing.
fn minimal_theme() -> MaterialTheme {
    MaterialTheme::light().derived(|theme| {
        theme.colors.surface = Color(250, 250, 250);
        theme.colors.elevated = Color(255, 255, 255);
        theme.colors.on_surface = Color(24, 24, 24);
        theme.colors.on_surface_variant = Color(110, 110, 110);
        theme.colors.primary = Color(24, 24, 24);
        theme.colors.on_primary = Color(255, 255, 255);
        theme.colors.primary_container = Color(235, 235, 235);
        theme.colors.on_primary_container = Color(24, 24, 24);
        theme.colors.secondary_container = Color(232, 232, 232);
        theme.colors.on_secondary_container = Color(24, 24, 24);
        theme.colors.tertiary_container = Color(237, 238, 240);
        theme.colors.on_tertiary_container = Color(24, 24, 24);
        theme.tokens.shape.small = 2.0;
        theme.tokens.shape.medium = 4.0;
        theme.tokens.shape.large = 6.0;
        theme.tokens.elevation.card = 0;
        theme.tokens.elevation.raised = 0;
        theme.tokens.spacing.md = 12.0;
    })
}

/// Appearance settings panel. Built inside a derived
/// subtree theme of the build context (the panel surface
/// follows the surface role), with one settings button per
/// variant. All controls keep the same behavior across
/// presets; only tokens/roles change.
fn appearance_panel(
    ctx: &mut BuildContext,
    preset_label: &str,
    accent_label: &str,
    font_scale: f32,
    spacing_scale: f32,
    radius_scale: f32,
) -> View {
    ctx.with_derived_theme(
        |theme| {
            theme.colors.elevated = theme.colors.surface;
        },
        |ctx| {
            let theme = ctx.theme().clone();
            let pad = |value: f32| value.round() as usize;
            Column::new()
                .spacing(pad(theme.tokens.spacing.sm))
                .padding(pad(theme.tokens.spacing.md))
                .child(theme.styled_text(
                    "Apariencia",
                    theme.typography.title,
                    theme.colors.on_surface,
                ))
                .child(settings_button(
                    &theme,
                    PRESET_ID,
                    format!("Tema: {preset_label}"),
                    ComponentVariant::Primary,
                ))
                .child(settings_button(
                    &theme,
                    ACCENT_ID,
                    format!("Acento: {accent_label}"),
                    ComponentVariant::Secondary,
                ))
                .child(settings_button(
                    &theme,
                    FONT_ID,
                    format!("Fuente: ×{font_scale}"),
                    ComponentVariant::Ghost,
                ))
                .child(settings_button(
                    &theme,
                    SPACING_ID,
                    format!("Espaciado: ×{spacing_scale}"),
                    ComponentVariant::Secondary,
                ))
                .child(settings_button(
                    &theme,
                    RADIUS_ID,
                    format!("Radio: ×{radius_scale}"),
                    ComponentVariant::Danger,
                ))
                .child(
                    Text::new(
                        "Los mismos componentes y templates, otra identidad: variantes y tokens.",
                    )
                    .style(theme.typography.supporting)
                    .color(theme.colors.on_surface_variant)
                    .font_family(theme.typography.family.clone())
                    .wrap(kairux::typography::TextWrap::Word),
                )
                .build()
        },
    )
}

pub(crate) struct App {
    preset: usize,
    accent_idx: usize,
    font_idx: usize,
    spacing_idx: usize,
    radius_idx: usize,
    show_members: bool,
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
        }
    }

    fn build_theme(&self) -> MaterialTheme {
        let mut theme = match self.preset {
            1 => discord_light(),
            2 => MaterialTheme::light(),
            3 => minimal_theme(),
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
                (theme.tokens.component.button_padding * spacing).round();
            theme.tokens.component.card_padding =
                (theme.tokens.component.card_padding * spacing).round();
            let radius = RADIUS_SCALES[self.radius_idx];
            theme.tokens.shape.small = (theme.tokens.shape.small * radius).round();
            theme.tokens.shape.medium = (theme.tokens.shape.medium * radius).round();
            theme.tokens.shape.large = (theme.tokens.shape.large * radius).round();
        });
        theme
    }

    fn preset_label(&self) -> &'static str {
        match self.preset {
            1 => "Discord claro",
            2 => "Kairux",
            3 => "Minimalista",
            _ => "Discord oscuro",
        }
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!("title = Discord Kairux\ntheme = dark\nfont = roboto\n", "",).parse()
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let mut store = kairux::widgets::StateStore::default();
        let mut ctx = BuildContext::new(&mut store);
        self.build_with_context(theme, &mut ctx)
    }

    fn build_with_context(&self, _theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        let theme = self.build_theme();
        // Root theme for ctx-based components and subtree
        // derivations (appearance panel).
        ctx.set_theme(theme.clone());
        // Phase 07C: one adaptive build driven by the
        // viewport snapshot and configurable breakpoints.
        // The same state key, scroll id and bindings are
        // used in every distribution, so channel, draft
        // and scroll position survive resizes/rotation.
        let viewport = ctx.viewport();
        let breakpoints = Breakpoints::new(600.0, 840.0);
        let size_class = viewport.size_class(&breakpoints);
        let expanded = size_class == SizeClass::Expanded;
        let logical_w = viewport.available_width();
        let logical_h = viewport.available_height();
        let chat_key = WidgetKey::new("discord-client", "chat");

        // The edit dialog's TextField state lives under its
        // own key; peek it before claiming chat state so the
        // draft mirror is current for this build.
        let edit_key = WidgetKey::new("discord-client", "edit");
        let peeked_edit = ctx
            .peek_state::<TextFieldState>(&edit_key)
            .map(|tf| tf.controller().text().to_string());

        // --- Claim state, compute composer geometry, snapshot. ---
        let (
            servers,
            messages,
            server_idx,
            channel_idx,
            composer_text,
            cursor_x,
            style,
            family,
            appearance_open,
            overlay_payloads,
            edit_draft,
        ) = {
            let state = ctx.state::<ChatState>(&chat_key, ChatState::new);
            let (server, channel) = state.current_channel();
            state.server = server;
            state.channel = channel;
            if state
                .overlays
                .iter()
                .any(|entry| matches!(entry.data, DiscordOverlay::EditMessage { .. }))
                && let Some(text) = &peeked_edit
            {
                state.edit_draft = text.clone();
            }
            let sanitized = sanitize_single_line(state.controller.text());
            let geometry = layout_geometry(&state.fonts, &state.family, &sanitized, &state.style());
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
                state.nav.current() == &DiscordScreen::Appearance,
                state
                    .overlays
                    .iter()
                    .map(|entry| entry.data.clone())
                    .collect::<Vec<_>>(),
                state.edit_draft.clone(),
            )
        };

        // --- Navigation & overlay bindings (Phase 07D). ---
        // Back priority: IME (Runtime) -> overlays -> nav.
        ctx.bind_back(chat_key.clone(), |state: &mut ChatState| {
            if state.overlays.pop().is_some() {
                return true;
            }
            state.nav.pop().is_some()
        });
        ctx.bind_button(
            OVERLAY_BARRIER_ID,
            chat_key.clone(),
            |state: &mut ChatState| {
                if state
                    .overlays
                    .top()
                    .is_some_and(|entry| entry.dismiss_on_barrier)
                {
                    let _ = state.overlays.pop();
                    true
                } else {
                    false
                }
            },
        );
        ctx.bind_button(BACK_ID, chat_key.clone(), |state: &mut ChatState| {
            state.nav.pop().is_some()
        });
        ctx.bind_button(SETTINGS_ID, chat_key.clone(), |state: &mut ChatState| {
            state
                .overlays
                .retain(|entry| !matches!(entry.data, DiscordOverlay::ChannelMenu));
            state.nav.push(DiscordScreen::Appearance);
            true
        });
        ctx.bind_button(
            CHANNEL_MENU_ID,
            chat_key.clone(),
            |state: &mut ChatState| {
                state.overlays.push(OverlayEntry::new(
                    OverlayId(40),
                    OverlayKind::PopupMenu,
                    DiscordOverlay::ChannelMenu,
                ));
                true
            },
        );
        ctx.bind_button(MENU_CLOSE_ID, chat_key.clone(), ChatState::pop_top_overlay);
        ctx.bind_button(EDIT_CANCEL_ID, chat_key.clone(), ChatState::pop_top_overlay);
        ctx.bind_button(
            CONFIRM_CANCEL_ID,
            chat_key.clone(),
            ChatState::pop_top_overlay,
        );
        ctx.bind_button(
            PROFILE_CLOSE_ID,
            chat_key.clone(),
            ChatState::pop_top_overlay,
        );
        ctx.bind_button(SNACK_CLOSE_ID, chat_key.clone(), ChatState::pop_top_overlay);
        ctx.bind_button(MENU_EDIT_ID, chat_key.clone(), |state: &mut ChatState| {
            let Some(entry) = state.overlays.pop() else {
                return false;
            };
            let DiscordOverlay::MessageMenu {
                server,
                channel,
                index,
                ..
            } = entry.data
            else {
                return false;
            };
            let Some(content) = state
                .messages
                .get(server)
                .and_then(|by_channel| by_channel.get(channel))
                .and_then(|list| list.get(index))
                .map(|message| message.content.clone())
            else {
                return false;
            };
            state.edit_draft = content;
            state.overlays.push(OverlayEntry::new(
                OverlayId(41),
                OverlayKind::Dialog,
                DiscordOverlay::EditMessage {
                    server,
                    channel,
                    index,
                },
            ));
            true
        });
        ctx.bind_button(MENU_DELETE_ID, chat_key.clone(), |state: &mut ChatState| {
            let Some(entry) = state.overlays.pop() else {
                return false;
            };
            let DiscordOverlay::MessageMenu {
                server,
                channel,
                index,
                ..
            } = entry.data
            else {
                return false;
            };
            state.overlays.push(OverlayEntry::new(
                OverlayId(42),
                OverlayKind::AlertDialog,
                DiscordOverlay::ConfirmDelete {
                    server,
                    channel,
                    index,
                },
            ));
            true
        });
        ctx.bind_button(EDIT_SAVE_ID, chat_key.clone(), |state: &mut ChatState| {
            let content = state.edit_draft.trim().to_string();
            if content.is_empty() {
                return false;
            }
            let Some(entry) = state.overlays.top() else {
                return false;
            };
            let DiscordOverlay::EditMessage {
                server,
                channel,
                index,
            } = entry.data
            else {
                return false;
            };
            let (server, channel, index) = (server, channel, index);
            let applied = state
                .messages
                .get_mut(server)
                .and_then(|by_channel| by_channel.get_mut(channel))
                .and_then(|list| list.get_mut(index))
                .map(|message| {
                    message.content = content;
                    message.time = "editado".to_string();
                })
                .is_some();
            if !applied {
                return false;
            }
            let _ = state.overlays.pop();
            state.push_snackbar("Mensaje editado".to_string());
            true
        });
        ctx.bind_button(
            CONFIRM_DELETE_ID,
            chat_key.clone(),
            |state: &mut ChatState| {
                let Some(entry) = state.overlays.top() else {
                    return false;
                };
                let DiscordOverlay::ConfirmDelete {
                    server,
                    channel,
                    index,
                } = entry.data
                else {
                    return false;
                };
                let removed = state
                    .messages
                    .get_mut(server)
                    .and_then(|by_channel| by_channel.get_mut(channel))
                    .map(|list| {
                        if index < list.len() {
                            list.remove(index);
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if !removed {
                    return false;
                }
                let _ = state.overlays.pop();
                state.push_snackbar("Mensaje eliminado".to_string());
                true
            },
        );
        for (index, member) in demo_members().iter().enumerate() {
            let key = chat_key.clone();
            let name = member.name.clone();
            ctx.bind_button(
                ButtonId(MEMBER_BASE + index as u64),
                key,
                move |state: &mut ChatState| {
                    state.overlays.push(OverlayEntry::new(
                        OverlayId(43),
                        OverlayKind::Dialog,
                        DiscordOverlay::MemberProfile { name: name.clone() },
                    ));
                    true
                },
            );
        }
        if !appearance_open {
            for index in 0..messages.len() {
                let key = chat_key.clone();
                ctx.bind_pointer(
                    ButtonId(MSG_MENU_BASE + index as u64),
                    key,
                    move |state: &mut ChatState, sample| {
                        if sample.phase != PointerPhase::Down {
                            return false;
                        }
                        let (server, channel) = state.current_channel();
                        let (x, y, w, h) = sample.rect;
                        state.overlays.push(OverlayEntry::new(
                            OverlayId(44),
                            OverlayKind::ContextMenu,
                            DiscordOverlay::MessageMenu {
                                server,
                                channel,
                                index,
                                anchor: (x as f32, y as f32, w as f32, h as f32),
                            },
                        ));
                        true
                    },
                );
            }
        }

        if !appearance_open {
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
                    multiline: false,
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
                        state
                            .overlays
                            .retain(|entry| !matches!(entry.data, DiscordOverlay::Snackbar(_)));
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
                    state.push_snackbar(format!("Mensaje local enviado ({id})"));
                    true
                }
                Err(error) => {
                    state.push_snackbar(format!("No pude enviar: {error}"));
                    true
                }
            }
        });

        let spacing = theme.tokens.spacing;
        let pad = |value: f32| value.round() as usize;

        // --- Server rail (fixed narrow column, settings
        // pinned to the bottom as an icon button) ---
        let mut rail_children = Vec::new();
        for (index, server) in servers.iter().enumerate() {
            rail_children.push(server_item(&theme, server, index, index == server_idx));
        }
        rail_children.push(kairux::widgets::expanded(
            kairux::widgets::SizedBox::new().build(),
        ));
        rail_children.push(
            Button::new("")
                .id(SETTINGS_ID)
                .variant_with_theme(&theme, ComponentVariant::Secondary)
                .child(GearIconPaint::view(
                    theme.colors.on_secondary_container,
                    theme.colors.secondary_container,
                ))
                .semantics_label("Ajustes")
                .rounded(theme.tokens.shape.full.round() as usize)
                .padding(pad(spacing.sm))
                .build(),
        );
        let rail = Column::new()
            .spacing(pad(spacing.md))
            .padding(pad(spacing.md))
            .cross_alignment(kairux::CrossAxisAlignment::Center)
            .children(rail_children)
            .build();
        // Body height below the 56px app bar: side panels
        // take it explicitly so their bottom-pinned content
        // (user panel, settings) sits at the window bottom
        // at every height, not at their natural content end.
        let body_h = (logical_h - 56.0).max(160.0) as usize;
        let rail = kairux::widgets::SizedBox::new()
            .width(84)
            .height(body_h)
            .child(rail)
            .background(theme.colors.tertiary_container)
            .build();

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
            sidebar_children.push(channel_item(&theme, channel, index, selected));
        }
        // User panel pinned to the sidebar bottom.
        sidebar_children.push(kairux::widgets::expanded(
            kairux::widgets::SizedBox::new().build(),
        ));
        sidebar_children.push(user_panel(&theme));
        // Compact (phone) layout: the channel sidebar is
        // replaced by a chip row over the messages so the
        // main column keeps a usable width. Medium shows
        // the sidebar without members; expanded adds the
        // members panel. One build, three distributions.
        let narrow = size_class == SizeClass::Compact;
        let sidebar_width = if narrow { 0usize } else { 232usize };
        let members_shown = self.show_members && expanded;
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
                .height(body_h)
                .child(sidebar)
                .background(theme.colors.elevated)
                .build()
        };

        // --- Main column ---
        let channel = &server.channels[channel_idx];
        let members_w = if members_shown { 216usize } else { 0 };
        let composer_w = (logical_w - 84.0 - sidebar_width as f32 - members_w as f32 - 210.0)
            .max(120.0) as usize;
        // Available height already shrinks when the virtual
        // keyboard opens (adjustResize host), which keeps
        // the composer pinned above the keyboard; the lower
        // floor keeps short landscape windows usable.
        let messages_h = (logical_h - 280.0).max(96.0) as usize;
        let composer_h = (theme.tokens.component.touch_target + 8.0).round() as usize;
        let _ = logical_h;
        let mut message_views: Vec<View> = Vec::new();
        if channel.voice {
            message_views.push(theme.text("Canal de voz (demo sin audio)"));
        } else {
            for (index, message) in messages.iter().enumerate() {
                let grouped = index > 0 && messages[index - 1].author == message.author;
                message_views.push(message_item(&theme, message, index, grouped));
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
                    .child(if narrow {
                        theme.text("").build()
                    } else {
                        kairux::widgets::Expanded::new(
                            Text::new(channel.topic.clone())
                                .style(theme.typography.supporting)
                                .color(theme.colors.on_surface_variant)
                                .font_family(theme.typography.family.clone())
                                .wrap(kairux::typography::TextWrap::None),
                        )
                        .build()
                    })
                    .child(if expanded {
                        Button::new("Miembros")
                            .id(MEMBERS_ID)
                            .variant_with_theme(&theme, ComponentVariant::Ghost)
                            .build()
                    } else {
                        theme.text("").build()
                    })
                    .child(
                        Button::new("...")
                            .id(CHANNEL_MENU_ID)
                            .variant_with_theme(&theme, ComponentVariant::Ghost)
                            .build(),
                    )
                    .build(),
            )
            .child(if narrow {
                let mut chips: Vec<View> = Vec::new();
                for (index, channel) in server.channels.iter().enumerate() {
                    if channel.voice {
                        continue;
                    }
                    chips.push(channel_chip(&theme, channel, index, index == channel_idx));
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
                                Column::new()
                                    .spacing(pad(spacing.md))
                                    .children(message_views)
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
                    .child(message_composer(ComposerArgs {
                        theme: &theme,
                        channel_name: &channel.name,
                        text: composer_text.clone(),
                        cursor_x,
                        style,
                        family: family.clone(),
                        width: composer_w,
                        height: composer_h,
                    }))
                    .child(
                        Button::new("Enviar")
                            .id(SEND_ID)
                            .variant_with_theme(&theme, ComponentVariant::Primary)
                            .rounded(theme.tokens.shape.full.round() as usize)
                            .build(),
                    )
                    .build(),
            )
            .child(
                Text::new("Datos locales de demostración · sin conexión a Discord")
                    .style(theme.typography.supporting)
                    .color(theme.colors.on_surface_variant)
                    .font_family(theme.typography.family.clone())
                    .wrap(kairux::typography::TextWrap::Word),
            )
            .build();
        let main_column = main_column.flex(1);

        // --- Right panel: members (expanded only). ---
        let right_panel = if members_shown {
            let mut rows = vec![theme.styled_text(
                "EN LÍNEA",
                theme.typography.label,
                theme.colors.on_surface_variant,
            )];
            for (index, member) in demo_members().iter().enumerate().filter(|(_, m)| m.online) {
                rows.push(member_item(&theme, member, index));
            }
            rows.push(theme.styled_text(
                "DESCONECTADOS",
                theme.typography.label,
                theme.colors.on_surface_variant,
            ));
            for (index, member) in demo_members().iter().enumerate().filter(|(_, m)| !m.online) {
                rows.push(member_item(&theme, member, index));
            }
            Some(
                kairux::widgets::SizedBox::new()
                    .width(216)
                    .height(body_h)
                    .child(
                        Column::new()
                            .spacing(pad(spacing.sm))
                            .padding(pad(spacing.md))
                            .children(rows)
                            .build(),
                    )
                    .background(theme.colors.elevated)
                    .build(),
            )
        } else {
            None
        };

        // --- Body by navigation state (Phase 07D). ---
        // Appearance is a pushed screen; the conversation
        // tree (and its state) is preserved underneath.
        let body = if appearance_open {
            let accent_label = if self.accent_idx == 0 {
                "del tema".to_string()
            } else {
                ["Blurple", "Verde", "Fuchsia", "Naranja"][self.accent_idx - 1].to_string()
            };
            let panel = appearance_panel(
                ctx,
                self.preset_label(),
                &accent_label,
                FONT_SCALES[self.font_idx],
                SPACING_SCALES[self.spacing_idx],
                RADIUS_SCALES[self.radius_idx],
            );
            Column::new()
                .spacing(pad(spacing.md))
                .padding(pad(spacing.md))
                .stretch()
                .child(
                    Row::new()
                        .spacing(pad(spacing.sm))
                        .child(
                            Button::new("Volver")
                                .id(BACK_ID)
                                .variant_with_theme(&theme, ComponentVariant::Ghost)
                                .build(),
                        )
                        .child(theme.styled_text(
                            "Apariencia",
                            theme.typography.title,
                            theme.colors.on_surface,
                        ))
                        .build(),
                )
                .child(
                    kairux::widgets::SizedBox::new()
                        .width(360)
                        .child(panel)
                        .build(),
                )
                .build()
        } else {
            let mut root_children = vec![rail, sidebar, main_column];
            if let Some(panel) = right_panel {
                root_children.push(panel);
            }
            Row::new().spacing(0).children(root_children).build()
        };

        // --- Overlays over whichever screen is active. ---
        let mut overlay_views: Vec<OverlayView> = Vec::new();
        for payload in &overlay_payloads {
            let view = match payload {
                DiscordOverlay::MessageMenu { index, .. } => {
                    let _ = index;
                    let content = Column::new()
                        .spacing(4)
                        .padding(8)
                        .child(
                            Button::new("Editar")
                                .id(MENU_EDIT_ID)
                                .variant_with_theme(&theme, ComponentVariant::Ghost)
                                .stretch()
                                .build(),
                        )
                        .child(
                            Button::new("Eliminar")
                                .id(MENU_DELETE_ID)
                                .variant_with_theme(&theme, ComponentVariant::Danger)
                                .stretch()
                                .build(),
                        )
                        .child(
                            Button::new("Cancelar")
                                .id(MENU_CLOSE_ID)
                                .variant_with_theme(&theme, ComponentVariant::Ghost)
                                .stretch()
                                .build(),
                        )
                        .build();
                    let panel = kairux::widgets::Container::new()
                        .child(content)
                        .background(theme.colors.elevated)
                        .rounded(theme.tokens.shape.small.round() as usize)
                        .padding(4)
                        .build();
                    let (x, y, w, h) = match payload {
                        DiscordOverlay::MessageMenu { anchor, .. } => *anchor,
                        _ => (0.0, 0.0, 0.0, 0.0),
                    };
                    OverlayView::new(OverlayKind::ContextMenu, panel).anchor(x, y, w, h)
                }
                DiscordOverlay::EditMessage { .. } => {
                    let content = ctx.with_overlay_scope(|ctx| {
                        Column::new()
                            .spacing(pad(spacing.sm))
                            .padding(pad(spacing.md))
                            .child(theme.styled_text(
                                "Editar mensaje",
                                theme.typography.title,
                                theme.colors.on_surface,
                            ))
                            .child(
                                TextField::new(edit_key.clone(), EDIT_FIELD_ID)
                                    .initial(edit_draft.clone())
                                    .themed()
                                    .build(ctx),
                            )
                            .child(
                                Row::new()
                                    .spacing(pad(spacing.sm))
                                    .child(
                                        Button::new("Guardar")
                                            .id(EDIT_SAVE_ID)
                                            .variant_with_theme(&theme, ComponentVariant::Primary)
                                            .build(),
                                    )
                                    .child(
                                        Button::new("Cancelar")
                                            .id(EDIT_CANCEL_ID)
                                            .variant_with_theme(&theme, ComponentVariant::Ghost)
                                            .build(),
                                    )
                                    .build(),
                            )
                            .build()
                    });
                    let content = kairux::widgets::Container::new()
                        .child(content)
                        .background(theme.colors.elevated)
                        .rounded(theme.tokens.shape.medium.round() as usize)
                        .build();
                    OverlayView::new(OverlayKind::Dialog, content)
                }
                DiscordOverlay::ConfirmDelete {
                    server,
                    channel,
                    index,
                } => {
                    let preview = messages
                        .get(*index)
                        .map(|message| message.content.clone())
                        .unwrap_or_default();
                    let _ = (server, channel);
                    let content = Column::new()
                        .spacing(pad(spacing.sm))
                        .padding(pad(spacing.md))
                        .child(theme.styled_text(
                            "Eliminar mensaje",
                            theme.typography.title,
                            theme.colors.on_surface,
                        ))
                        .child(
                            Text::new(format!("¿Eliminar «{preview}»?"))
                                .style(theme.typography.body)
                                .color(theme.colors.on_surface)
                                .font_family(theme.typography.family.clone())
                                .wrap(kairux::typography::TextWrap::Word),
                        )
                        .child(
                            Row::new()
                                .spacing(pad(spacing.sm))
                                .child(
                                    Button::new("Cancelar")
                                        .id(CONFIRM_CANCEL_ID)
                                        .variant_with_theme(&theme, ComponentVariant::Ghost)
                                        .build(),
                                )
                                .child(
                                    Button::new("Eliminar")
                                        .id(CONFIRM_DELETE_ID)
                                        .variant_with_theme(&theme, ComponentVariant::Danger)
                                        .build(),
                                )
                                .build(),
                        )
                        .build();
                    let content = kairux::widgets::Container::new()
                        .child(content)
                        .background(theme.colors.elevated)
                        .rounded(theme.tokens.shape.medium.round() as usize)
                        .build();
                    OverlayView::new(OverlayKind::AlertDialog, content)
                }
                DiscordOverlay::MemberProfile { name } => {
                    let members = demo_members();
                    let member = members.iter().find(|m| &m.name == name);
                    let (activity, color) = match member {
                        Some(member) => (
                            if member.activity.is_empty() {
                                "Sin actividad".to_string()
                            } else {
                                member.activity.clone()
                            },
                            member.role_color,
                        ),
                        None => ("—".to_string(), theme.colors.on_surface_variant),
                    };
                    let content = Column::new()
                        .spacing(pad(spacing.sm))
                        .padding(pad(spacing.md))
                        .child(theme.styled_text(name.clone(), theme.typography.title, color))
                        .child(theme.text(activity))
                        .child(
                            Button::new("Cerrar")
                                .id(PROFILE_CLOSE_ID)
                                .variant_with_theme(&theme, ComponentVariant::Primary)
                                .build(),
                        )
                        .build();
                    let content = kairux::widgets::Container::new()
                        .child(content)
                        .background(theme.colors.elevated)
                        .rounded(theme.tokens.shape.medium.round() as usize)
                        .build();
                    OverlayView::new(OverlayKind::Dialog, content)
                }
                DiscordOverlay::ChannelMenu => {
                    let mut menu_column = Column::new().spacing(4).child(
                        Button::new("Miembros")
                            .id(MEMBERS_ID)
                            .variant_with_theme(&theme, ComponentVariant::Ghost)
                            .stretch()
                            .build(),
                    );
                    for (index, member) in demo_members().iter().enumerate() {
                        menu_column = menu_column.child(
                            Button::new(format!("Ver a {}", member.name))
                                .id(ButtonId(MEMBER_BASE + index as u64))
                                .variant_with_theme(&theme, ComponentVariant::Ghost)
                                .stretch()
                                .build(),
                        );
                    }
                    let content = menu_column
                        .child(
                            Button::new("Ajustes")
                                .id(SETTINGS_ID)
                                .variant_with_theme(&theme, ComponentVariant::Secondary)
                                .stretch()
                                .build(),
                        )
                        .child(
                            Button::new("Cerrar")
                                .id(MENU_CLOSE_ID)
                                .variant_with_theme(&theme, ComponentVariant::Ghost)
                                .stretch()
                                .build(),
                        )
                        .build();
                    let panel = kairux::widgets::Container::new()
                        .child(content)
                        .background(theme.colors.elevated)
                        .rounded(theme.tokens.shape.small.round() as usize)
                        .padding(4)
                        .build();
                    // Same content, adaptive presentation:
                    // bottom sheet on compact, anchored
                    // popup on medium/expanded (07C + 07D).
                    if narrow {
                        OverlayView::new(OverlayKind::BottomSheet, panel)
                    } else {
                        OverlayView::new(OverlayKind::PopupMenu, panel).anchor(
                            (logical_w - 280.0).max(8.0),
                            96.0,
                            0.0,
                            0.0,
                        )
                    }
                }
                DiscordOverlay::Snackbar(text) => {
                    let content = kairux::widgets::Container::new()
                        .child(
                            Row::new()
                                .spacing(pad(spacing.sm))
                                .cross_alignment(kairux::CrossAxisAlignment::Center)
                                .child(
                                    Text::new(text.clone())
                                        .style(theme.typography.body)
                                        .color(theme.colors.on_primary)
                                        .font_family(theme.typography.family.clone()),
                                )
                                .child(
                                    Button::new("Cerrar")
                                        .id(SNACK_CLOSE_ID)
                                        .variant_with_theme(&theme, ComponentVariant::Ghost)
                                        .text_color(theme.colors.on_primary)
                                        .build(),
                                )
                                .build(),
                        )
                        .background(theme.colors.primary)
                        .rounded(theme.tokens.shape.medium.round() as usize)
                        .padding(12)
                        .build();
                    OverlayView::new(OverlayKind::Snackbar, content).modal(false)
                }
            };
            overlay_views.push(view);
        }
        let body = overlay_host(body, &viewport, overlay_views, OVERLAY_BARRIER_ID);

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
            MEMBERS_ID => {
                self.show_members = !self.show_members;
            }
            PRESET_ID => {
                self.preset = (self.preset + 1) % 4;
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

#[cfg(test)]
mod tests {
    use super::*;
    use kairux::runtime::Runtime;

    fn runtime_at(width: usize, height: usize) -> Runtime<App> {
        let config = Application::config(&App::new())
            .unwrap()
            .with_dimensions(width, height)
            .with_backend_preference(kairux::BackendPreference::Cpu);
        let mut runtime = Runtime::new(config, App::new()).unwrap();
        runtime.render().unwrap();
        if let Ok(dir) = std::env::var("DISCORD_DUMP_DIR") {
            let path = format!("{dir}/discord-{width}x{height}.ppm");
            let mut file = std::fs::File::create(&path).unwrap();
            runtime.frame().write_ppm(&mut file).unwrap();
        }
        runtime
    }

    fn label_list(runtime: &Runtime<App>) -> Vec<String> {
        runtime
            .semantics_tree()
            .iter()
            .filter_map(|node| node.label.clone())
            .collect()
    }

    fn button_bounds(runtime: &Runtime<App>, label: &str) -> (f32, f32, f32, f32) {
        runtime
            .semantics_tree()
            .iter()
            .find(|node| node.button_id.is_some() && node.label.as_deref() == Some(label))
            .map(|node| node.bounds)
            .unwrap_or_else(|| panic!("button {label} missing"))
    }

    /// One build, three distributions (07C): compact shows
    /// channel chips over the messages, medium adds the
    /// sidebar without members, expanded adds the members
    /// panel — plus a short landscape window where the
    /// composer must stay inside the frame.
    #[test]
    fn responsive_distributions_render_their_panels() {
        let compact = runtime_at(480, 800);
        let labels = label_list(&compact);
        assert!(labels.iter().any(|l| l == "# general"), "{labels:?}");
        assert!(!labels.iter().any(|l| l == "EN LÍNEA"), "{labels:?}");
        assert!(!labels.iter().any(|l| l == "Sala de voz"), "{labels:?}");

        let medium = runtime_at(700, 500);
        let labels = label_list(&medium);
        assert!(labels.iter().any(|l| l == "Sala de voz"), "{labels:?}");
        assert!(!labels.iter().any(|l| l == "EN LÍNEA"), "{labels:?}");
        assert!(!labels.iter().any(|l| l == "Miembros"), "{labels:?}");

        let expanded = runtime_at(1280, 800);
        let labels = label_list(&expanded);
        assert!(labels.iter().any(|l| l == "EN LÍNEA"), "{labels:?}");
        assert!(labels.iter().any(|l| l == "Miembros"), "{labels:?}");

        let short = runtime_at(1000, 360);
        let (_, y, _, h) = button_bounds(&short, "Enviar");
        assert!(y + h <= 360.0, "composer send button outside: y={y} h={h}");
    }
}
