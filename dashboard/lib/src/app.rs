//! Dashboard Kairux — professional project-management
//! pilot (M07.5).
//!
//! Evolved from the former 06F system-monitor dashboard
//! into a functional workspace built only on the public,
//! professional Kairux component set: adaptive navigation
//! (sidebar / rail / bottom bar by available width),
//! Overview metrics, project CRUD through validated
//! Dialog forms (nested Select, segmented status,
//! slider progress, multiline description), a virtualized
//! DataTable on wide layouts and a virtualized card list
//! on narrow ones (same snapshot, stable row identity),
//! clients, per-project tasks, and settings (theme mode,
//! accent color, density tokens).
//!
//! State ownership: the application model (clients,
//! projects, tasks) lives in `Arc<Mutex<Model>>` owned by
//! `App`; ephemeral UI state (open dialog, toasts,
//! pending submits) lives in a ctx-claimed `UiState`.
//! Form values live in their `TextField` states and are
//! applied at build time when a submit is pending
//! (the gallery forms pattern). Persistence is a bounded
//! line-based text file (`KAIRUX_PILOT_DATA` or
//! `./dashboard-data.txt` on desktop; in-memory on
//! Android unless the env path is set), written atomically
//! (temp file + rename) after mutations.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use kairux::app::{AppConfig, Application};
use kairux::material::{MaterialApp, MaterialTheme, Scaffold, ThemeMode};
use kairux::widgets::{
    Alert, AlertSeverity, BuildContext, Button, Card, Checkbox, CircularProgress, Column,
    Divider,
    ComponentVariant, DataColumn, DataTable,
    DataTableState, Dialog,
    DialogAction, EmptyState, Expanded, Icon, IconButton, IconGlyph, LinearProgressIndicator,
    Row, SearchField, SegmentedControl, SegmentedState, Select, SelectOption, SelectState,
    SizedBox, Slider, SliderState, SortDirection, Surface, SurfaceTone, Text, TextField,
    TextFieldState,
    Toast, VerticalScroll, VirtualList, WidgetKey, Wrap, overlay_host,
};
use kairux::{ButtonId, Color, ScrollId, View};

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Active,
    OnHold,
    Done,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Active => "Active",
            Status::OnHold => "On hold",
            Status::Done => "Done",
        }
    }

    fn parse(text: &str) -> Option<Status> {
        match text {
            "Active" => Some(Status::Active),
            // Accept both the display label written by
            // `model_to_text` and the compact token.
            "On hold" | "OnHold" => Some(Status::OnHold),
            "Done" => Some(Status::Done),
            _ => None,
        }
    }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Priority {
    Low,
    Normal,
    High,
    Urgent,
}

impl Priority {
    fn label(self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Normal => "Normal",
            Priority::High => "High",
            Priority::Urgent => "Urgent",
        }
    }

    fn parse(text: &str) -> Option<Priority> {
        match text {
            "Low" => Some(Priority::Low),
            "Normal" => Some(Priority::Normal),
            "High" => Some(Priority::High),
            "Urgent" => Some(Priority::Urgent),
            _ => None,
        }
    }

    const ALL: [Priority; 4] = [
        Priority::Low,
        Priority::Normal,
        Priority::High,
        Priority::Urgent,
    ];
}

#[derive(Debug, Clone)]
struct Client {
    id: String,
    name: String,
    contact: String,
}

#[derive(Debug, Clone)]
struct TaskItem {
    id: String,
    project_id: String,
    title: String,
    done: bool,
}

#[derive(Debug, Clone)]
struct Project {
    id: String,
    client_id: String,
    name: String,
    description: String,
    status: Status,
    priority: Priority,
    progress: u8,
}

#[derive(Debug, Clone, Default)]
struct Model {
    clients: Vec<Client>,
    projects: Vec<Project>,
    tasks: Vec<TaskItem>,
}

impl Model {
    fn client_name(&self, id: &str) -> String {
        self.clients
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    fn next_id(&self, prefix: &str) -> String {
        let existing = self
            .clients
            .iter()
            .map(|c| &c.id)
            .chain(self.projects.iter().map(|p| &p.id))
            .chain(self.tasks.iter().map(|t| &t.id))
            .filter_map(|id| id.strip_prefix(prefix))
            .filter_map(|suffix| suffix.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("{prefix}{}", existing + 1)
    }

    fn upsert_project(&mut self, project: Project) {
        if let Some(existing) = self.projects.iter_mut().find(|p| p.id == project.id) {
            *existing = project;
        } else {
            self.projects.push(project);
        }
    }
}

fn seed_small() -> Model {
    let clients = vec![
        Client {
            id: "c1".into(),
            name: "Acme Corp".into(),
            contact: "ops@acme.example".into(),
        },
        Client {
            id: "c2".into(),
            name: "Globex".into(),
            contact: "hello@globex.example".into(),
        },
        Client {
            id: "c3".into(),
            name: "Initech".into(),
            contact: "team@initech.example".into(),
        },
    ];
    let projects = vec![
        Project {
            id: "p1".into(),
            client_id: "c1".into(),
            name: "Apollo migration".into(),
            description: "Move the Apollo platform to the new runtime.\nIncludes data migration and rollback plan.".into(),
            status: Status::Active,
            priority: Priority::High,
            progress: 65,
        },
        Project {
            id: "p2".into(),
            client_id: "c2".into(),
            name: "Billing portal".into(),
            description: "Customer billing portal with invoicing.".into(),
            status: Status::Active,
            priority: Priority::Urgent,
            progress: 30,
        },
        Project {
            id: "p3".into(),
            client_id: "c1".into(),
            name: "Mobile SDK".into(),
            description: "Embeddable SDK for partners.".into(),
            status: Status::OnHold,
            priority: Priority::Normal,
            progress: 10,
        },
        Project {
            id: "p4".into(),
            client_id: "c3".into(),
            name: "Design system audit".into(),
            description: "Audit tokens and component states.".into(),
            status: Status::Done,
            priority: Priority::Low,
            progress: 100,
        },
        Project {
            id: "p5".into(),
            client_id: "c2".into(),
            name: "Data pipeline v2".into(),
            description: "Rewrite ingestion pipeline.".into(),
            status: Status::Active,
            priority: Priority::Normal,
            progress: 45,
        },
        Project {
            id: "p6".into(),
            client_id: "c3".into(),
            name: "Support portal".into(),
            description: String::new(),
            status: Status::OnHold,
            priority: Priority::Low,
            progress: 0,
        },
    ];
    let mut tasks = Vec::new();
    let mut serial = 0;
    for project in &projects {
        for title in ["Kickoff", "Specification", "Implementation", "Review"] {
            serial += 1;
            tasks.push(TaskItem {
                id: format!("t{serial}"),
                project_id: project.id.clone(),
                title: format!("{title}: {}", project.name),
                done: serial % 3 == 0,
            });
        }
    }
    Model {
        clients,
        projects,
        tasks,
    }
}

/// Deterministic large workload (M07.5 §14): `count`
/// projects over ten clients, no tasks.
fn workload_model(count: usize) -> Model {
    let clients: Vec<Client> = (0..10)
        .map(|i| Client {
            id: format!("c{}", i + 1),
            name: format!("Client {}", i + 1),
            contact: format!("team{}@example.test", i + 1),
        })
        .collect();
    let statuses = [Status::Active, Status::OnHold, Status::Done];
    let priorities = Priority::ALL;
    let projects: Vec<Project> = (0..count)
        .map(|i| Project {
            id: format!("p{}", i + 1),
            client_id: format!("c{}", i % 10 + 1),
            name: format!("Project {:04}", i + 1),
            description: format!("Workload project {} for acceptance measurements.", i + 1),
            status: statuses[i % 3],
            priority: priorities[i % 4],
            progress: ((i * 37) % 101) as u8,
        })
        .collect();
    Model {
        clients,
        projects,
        tasks: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Persistence (bounded line format, atomic writes)
// ---------------------------------------------------------------------------

const MAX_DATA_BYTES: usize = 1024 * 1024;
const MAX_DATA_LINES: usize = 20_000;
const MAX_FIELD_CHARS: usize = 500;

fn escape_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out.chars().take(MAX_FIELD_CHARS).collect()
}

fn model_to_text(model: &Model) -> String {
    let mut out = String::new();
    for client in &model.clients {
        out.push_str(&format!(
            "C|{}|{}|{}\n",
            escape_field(&client.id),
            escape_field(&client.name),
            escape_field(&client.contact)
        ));
    }
    for project in &model.projects {
        out.push_str(&format!(
            "P|{}|{}|{}|{}|{}|{}|{}\n",
            escape_field(&project.id),
            escape_field(&project.client_id),
            project.status.label(),
            project.priority.label(),
            project.progress,
            escape_field(&project.name),
            escape_field(&project.description)
        ));
    }
    for task in &model.tasks {
        out.push_str(&format!(
            "T|{}|{}|{}|{}\n",
            escape_field(&task.id),
            escape_field(&task.project_id),
            if task.done { 1 } else { 0 },
            escape_field(&task.title)
        ));
    }
    out
}

fn model_from_text(text: &str) -> Result<Model, String> {
    let mut model = Model::default();
    for (index, line) in text.lines().enumerate() {
        if index >= MAX_DATA_LINES {
            return Err(format!("data file exceeds {MAX_DATA_LINES} lines"));
        }
        if line.is_empty() {
            continue;
        }
        let fields: Vec<String> = split_escaped(line)
            .into_iter()
            .map(|field| unescape_field(&field))
            .collect();
        match fields.first().map(String::as_str) {
            Some("C") if fields.len() == 4 => {
                model.clients.push(Client {
                    id: fields[1].clone(),
                    name: fields[2].clone(),
                    contact: fields[3].clone(),
                });
            }
            Some("P") if fields.len() == 8 => {
                let (Some(status), Some(priority), Ok(progress)) = (
                    Status::parse(&fields[3]),
                    Priority::parse(&fields[4]),
                    fields[5].parse::<u8>(),
                ) else {
                    continue;
                };
                model.projects.push(Project {
                    id: fields[1].clone(),
                    client_id: fields[2].clone(),
                    status,
                    priority,
                    progress: progress.min(100),
                    name: fields[6].clone(),
                    description: fields[7].clone(),
                });
            }
            Some("T") if fields.len() == 5 => {
                model.tasks.push(TaskItem {
                    id: fields[1].clone(),
                    project_id: fields[2].clone(),
                    done: fields[3] == "1",
                    title: fields[4].clone(),
                });
            }
            _ => continue,
        }
    }
    Ok(model)
}

fn split_escaped(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            current.push(ch);
            if let Some(next) = chars.next() {
                current.push(next);
            }
        } else if ch == '|' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

fn save_model(model: &Model, path: &std::path::Path) -> Result<(), String> {
    let text = model_to_text(model);
    if text.len() > MAX_DATA_BYTES {
        return Err(format!("data exceeds {MAX_DATA_BYTES} bytes; not saved"));
    }
    let tmp_path = path.with_extension("tmp");
    std::fs::write(&tmp_path, &text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, path).map_err(|e| e.to_string())
}

fn load_model(path: &std::path::Path) -> Result<Option<Model>, String> {
    use std::io::Read as _;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let mut text = String::new();
    file.take(MAX_DATA_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > MAX_DATA_BYTES {
        return Err(format!("data file exceeds {MAX_DATA_BYTES} bytes"));
    }
    model_from_text(&text).map(Some)
}

// ---------------------------------------------------------------------------
// UI state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Overview,
    Projects,
    Clients,
    Tasks,
    Settings,
}

impl Section {
    const ALL: [Section; 5] = [
        Section::Overview,
        Section::Projects,
        Section::Clients,
        Section::Tasks,
        Section::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Projects => "Projects",
            Section::Clients => "Clients",
            Section::Tasks => "Tasks",
            Section::Settings => "Settings",
        }
    }

    fn icon(self) -> IconGlyph {
        match self {
            Section::Overview => IconGlyph::Visibility,
            Section::Projects => IconGlyph::Menu,
            Section::Clients => IconGlyph::Info,
            Section::Tasks => IconGlyph::Check,
            Section::Settings => IconGlyph::Settings,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum DialogKind {
    ProjectForm,
    DeleteProject(String),
    NewClient,
}

#[derive(Debug, Clone, Default)]
struct UiState {
    dialog: Option<DialogKind>,
    editing_project: Option<String>,
    selected_project: Option<String>,
    selected_client: Option<String>,
    sort_column: Option<usize>,
    sort_descending: bool,
    submit_pending: bool,
    client_submit_pending: bool,
    form_errors_shown: bool,
    client_errors_shown: bool,
    add_task_pending: bool,
    workload_pending: bool,
    task_field_nonce: u64,
    last_table_peek: Option<String>,
    last_task_peek: Option<String>,
    client_blocked: bool,
    toasts: Vec<(u64, String)>,
    next_toast: u64,
}


// --- Stable widget identities -------------------------------------------
const NAV_BASE: u64 = 10;
const STATUS_FILTER_BASE: ButtonId = ButtonId(20);
const HEADER_BASE: ButtonId = ButtonId(30);
const NEW_PROJECT_ID: ButtonId = ButtonId(62);
const EDIT_PROJECT_ID: ButtonId = ButtonId(63);
const DELETE_PROJECT_ID: ButtonId = ButtonId(64);
const FORM_NAME_FIELD: ButtonId = ButtonId(70);
const FORM_CLIENT_FIELD: ButtonId = ButtonId(71);
const FORM_CLIENT_FIRST_OPTION: ButtonId = ButtonId(72);
const FORM_CLIENT_BARRIER: ButtonId = ButtonId(76);
const FORM_STATUS_BASE: ButtonId = ButtonId(80);
const FORM_PRIORITY_FIELD: ButtonId = ButtonId(84);
const FORM_PRIORITY_FIRST_OPTION: ButtonId = ButtonId(85);
const FORM_PRIORITY_BARRIER: ButtonId = ButtonId(89);
const FORM_PROGRESS_SLIDER: ButtonId = ButtonId(90);
const FORM_DESC_FIELD: ButtonId = ButtonId(91);
const FORM_SAVE_ID: ButtonId = ButtonId(92);
const FORM_CANCEL_ID: ButtonId = ButtonId(93);
const DELETE_CONFIRM_ID: ButtonId = ButtonId(94);
const DELETE_CANCEL_ID: ButtonId = ButtonId(95);
const CLIENT_NAME_FIELD: ButtonId = ButtonId(100);
const CLIENT_SAVE_ID: ButtonId = ButtonId(101);
const CLIENT_CANCEL_ID: ButtonId = ButtonId(102);
const CLIENTS_FIRST_ROW: ButtonId = ButtonId(400);
const TASK_FIELD_ID: ButtonId = ButtonId(110);
const TASK_ADD_ID: ButtonId = ButtonId(111);
const TASK_CHECKBOX_BASE: ButtonId = ButtonId(300);
const SETTINGS_THEME_BASE: ButtonId = ButtonId(420);
const SETTINGS_ACCENT_FIELD: ButtonId = ButtonId(430);
const SETTINGS_ACCENT_FIRST_OPTION: ButtonId = ButtonId(431);
const SETTINGS_ACCENT_BARRIER: ButtonId = ButtonId(436);
const SETTINGS_DENSITY_BASE: ButtonId = ButtonId(440);
const WORKLOAD_ID: ButtonId = ButtonId(450);
const TOAST_ACTION_ID: ButtonId = ButtonId(460);
const DIALOG_BARRIER_ID: ButtonId = ButtonId(500);
const ROW_BASE: ButtonId = ButtonId(1000);
const PROGRESS_STEP_BASE: ButtonId = ButtonId(20_000);

fn ui_key() -> WidgetKey {
    WidgetKey::new("dashboard", "ui")
}

fn search_key() -> WidgetKey {
    WidgetKey::new("dashboard", "search")
}

fn table_key() -> WidgetKey {
    WidgetKey::new("dashboard", "projects-table")
}

fn form_name_key() -> WidgetKey {
    WidgetKey::new("dashboard", "form-name")
}

fn form_desc_key() -> WidgetKey {
    WidgetKey::new("dashboard", "form-desc")
}

fn form_client_key() -> WidgetKey {
    WidgetKey::new("dashboard", "form-client")
}

fn form_priority_key() -> WidgetKey {
    WidgetKey::new("dashboard", "form-priority")
}

fn form_progress_key() -> WidgetKey {
    WidgetKey::new("dashboard", "form-progress")
}

fn client_name_key() -> WidgetKey {
    WidgetKey::new("dashboard", "client-name")
}

fn toast_key(serial: u64) -> WidgetKey {
    WidgetKey::new("dashboard", format!("toast-{serial}"))
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

pub struct App {
    model: Arc<Mutex<Model>>,
    prefs: Arc<Mutex<ThemePrefs>>,
    data_path: Option<PathBuf>,
    load_error: Option<String>,
    save_disabled: Arc<std::sync::atomic::AtomicBool>,
    section: Section,
}

/// Theme preferences (settings screen). Synced at build
/// from the settings controls' own states (peeked), then
/// applied to the root theme derivation.
#[derive(Debug, Clone)]
struct ThemePrefs {
    mode: ThemeMode,
    accent_key: String,
    density_key: String,
}

impl Default for ThemePrefs {
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            accent_key: "default".to_string(),
            density_key: "default".to_string(),
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self::with_data_path_option(default_data_path())
    }

    /// App backed by an explicit data file (integration
    /// tests; avoids environment-variable races between
    /// parallel tests).
    #[allow(dead_code)] // used by the lib target's integration tests
    pub fn with_data_path(path: PathBuf) -> Self {
        Self::with_data_path_option(Some(path))
    }

    fn with_data_path_option(path: Option<PathBuf>) -> Self {
        let (model, load_error) = match &path {
            Some(path) => match load_model(path) {
                Ok(Some(model)) => (model, None),
                Ok(None) => (seed_small(), None),
                Err(error) => (seed_small(), Some(error)),
            },
            None => (seed_small(), None),
        };
        Self::from_model(model, path, load_error)
    }

    /// In-memory app with a deterministic generated workload
    /// (acceptance tests; no persistence).
    #[allow(dead_code)] // used by the lib target's integration tests
    pub fn with_workload(count: usize) -> Self {
        Self::from_model(workload_model(count), None, None)
    }

    fn from_model(model: Model, data_path: Option<PathBuf>, load_error: Option<String>) -> Self {
        Self {
            model: Arc::new(Mutex::new(model)),
            prefs: Arc::new(Mutex::new(ThemePrefs::default())),
            data_path,
            load_error,
            save_disabled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            section: Section::Overview,
        }
    }

    fn chosen_theme(&self, root: &MaterialTheme) -> MaterialTheme {
        let prefs = self.prefs.lock().expect("prefs lock").clone();
        let mut chosen = match prefs.mode {
            ThemeMode::Light => MaterialTheme::light(),
            ThemeMode::Dark => MaterialTheme::dark(),
            ThemeMode::System => root.clone(),
        };
        let accent = ACCENTS
            .iter()
            .find(|(key, _, _)| *key == prefs.accent_key)
            .and_then(|(_, _, color)| *color);
        let density = match prefs.density_key.as_str() {
            "compact" => 0.85,
            "comfortable" => 1.2,
            _ => 1.0,
        };
        chosen = chosen.derived(|theme| {
            theme.tokens.spacing.xs *= density;
            theme.tokens.spacing.sm *= density;
            theme.tokens.spacing.md *= density;
            theme.tokens.spacing.lg *= density;
            theme.tokens.spacing.xl *= density;
            if let Some(accent) = accent {
                theme.colors.primary = accent;
                theme.colors.on_primary = Color(255, 255, 255);
                theme.colors.primary_container = mix(accent, theme.colors.surface, 0.82);
                theme.colors.on_primary_container = theme.colors.on_surface;
            }
        });
        chosen
    }
}

impl UiState {
    fn push_toast(&mut self, message: String) {
        let serial = self.next_toast;
        self.next_toast += 1;
        self.toasts.push((serial, message));
        while self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let lerp = |x: u8, y: u8| -> u8 { ((x as f32) * (1.0 - t) + (y as f32) * t).round() as u8 };
    Color(lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2))
}

fn default_data_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KAIRUX_PILOT_DATA")
        && !path.is_empty()
    {
        return Some(PathBuf::from(path));
    }
    if cfg!(target_os = "android") {
        // No storage API is wired in the host yet; the pilot
        // runs in-memory on Android unless explicitly pointed
        // at a writable path via the environment.
        return None;
    }
    Some(PathBuf::from("dashboard-data.txt"))
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn chosen_theme_applies_mode_accent_and_density() {
        let app = App::from_model(seed_small(), None, None);
        let light = MaterialTheme::light();

        // Mode: Dark swaps the surface palette.
        {
            let mut prefs = app.prefs.lock().expect("prefs lock");
            prefs.mode = ThemeMode::Dark;
        }
        let dark = app.chosen_theme(&light);
        assert_eq!(dark.colors.surface, MaterialTheme::dark().colors.surface);
        assert_ne!(dark.colors.surface, light.colors.surface);

        // Accent: teal overrides the primary color.
        {
            let mut prefs = app.prefs.lock().expect("prefs lock");
            prefs.accent_key = "teal".to_string();
        }
        let teal = app.chosen_theme(&light);
        assert_eq!(teal.colors.primary, Color(0, 128, 128));

        // Density: compact scales spacing tokens down.
        {
            let mut prefs = app.prefs.lock().expect("prefs lock");
            prefs.density_key = "compact".to_string();
        }
        let compact = app.chosen_theme(&light);
        assert!(compact.tokens.spacing.sm < light.tokens.spacing.sm);
    }
}

#[cfg(test)]
mod persistence_tests {
    use super::*;

    #[test]
    fn roundtrip_preserves_model_and_escapes() {
        let mut model = seed_small();
        model.projects[0].name = "Apollo | migration \\ test".into();
        model.projects[0].description = "line1\nline2".into();
        let text = model_to_text(&model);
        let restored = model_from_text(&text).expect("parse");
        assert_eq!(restored.projects.len(), model.projects.len());
        assert_eq!(restored.projects[0].name, model.projects[0].name);
        assert_eq!(
            restored.projects[0].description,
            model.projects[0].description
        );
        assert_eq!(restored.clients.len(), model.clients.len());
        assert_eq!(restored.tasks.len(), model.tasks.len());
    }

    #[test]
    fn malformed_lines_are_skipped_not_fatal() {
        let restored = model_from_text("P|bad\nX|?\nC|c9|Ok|ok@x\n").expect("parse");
        assert_eq!(restored.clients.len(), 1);
        assert!(restored.projects.is_empty());
    }
}

// ---------------------------------------------------------------------------
// Application
// ---------------------------------------------------------------------------

fn persist(
    model: &Model,
    path: &Option<PathBuf>,
    save_disabled: &std::sync::atomic::AtomicBool,
    ui: &mut UiState,
) {
    let Some(path) = path else { return };
    if save_disabled.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Err(error) = save_model(model, path)
        && !save_disabled.swap(true, std::sync::atomic::Ordering::Relaxed)
    {
        ui.push_toast(format!("Changes kept in memory (save failed: {error})"));
    }
}

/// Thousands-separated formatting for summary counts
/// (10,000-record workloads stay readable).
fn fmt_count(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn peek_text(ctx: &BuildContext, key: &WidgetKey) -> Option<String> {
    ctx.peek_state::<TextFieldState>(key)
        .map(|state| state.controller().text().to_string())
}

const ACCENTS: [(&str, &str, Option<Color>); 5] = [
    ("default", "Default", None),
    ("teal", "Teal", Some(Color(0, 128, 128))),
    ("amber", "Amber", Some(Color(217, 119, 6))),
    ("violet", "Violet", Some(Color(124, 58, 237))),
    ("rose", "Rose", Some(Color(225, 29, 72))),
];

const CLIENTS_TABLE: &str = "clients-table";
const PROJECTS_CARDS: &str = "projects-cards";

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!(
            "title = Dashboard Kairux\ntheme = system\nfont = roboto\n",
            include_str!("../../desktop/window.rc"),
        )
        .parse()
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let mut store = kairux::widgets::StateStore::default();
        let mut ctx = BuildContext::new(&mut store);
        self.build_with_context(theme, &mut ctx)
    }

    fn build_with_context(&self, theme: &MaterialTheme, ctx: &mut BuildContext) -> View {
        // --- Phase 1: immutable peeks of previous-pass state ---
        let ui_peek = ctx.peek_state::<UiState>(&ui_key()).cloned().unwrap_or_default();
        let search_text = peek_text(ctx, &search_key()).unwrap_or_default();
        let form_name_peek = peek_text(ctx, &form_name_key());
        let form_desc_peek = peek_text(ctx, &form_desc_key());
        let client_name_peek = peek_text(ctx, &client_name_key());
        let client_contact_peek = peek_text(
            ctx,
            &WidgetKey::new("dashboard", "client-contact"),
        );
        let slider_peek = ctx
            .peek_state::<SliderState>(&form_progress_key())
            .map(|state| state.value());
        let form_client_peek = ctx
            .peek_state::<SelectState<String>>(&form_client_key())
            .and_then(|state| state.selected().cloned());
        let form_priority_peek = ctx
            .peek_state::<SelectState<String>>(&form_priority_key())
            .and_then(|state| state.selected().cloned());
        let form_status_peek = ctx
            .peek_state::<SegmentedState<&str>>(&WidgetKey::new(
                "dashboard",
                "form-status",
            ))
            .and_then(|state| state.selected().copied())
            .map(str::to_string);
        let table_peek = ctx
            .peek_state::<DataTableState>(&table_key())
            .and_then(|state| state.selected().map(str::to_string));
        let task_select_peek = ctx
            .peek_state::<SelectState<String>>(&WidgetKey::new("dashboard", "task-project"))
            .and_then(|state| state.selected().cloned());
        let clients_peek = ctx
            .peek_state::<DataTableState>(&WidgetKey::new("dashboard", CLIENTS_TABLE))
            .and_then(|state| state.selected().map(str::to_string));
        let status_filter_peek = ctx
            .peek_state::<SegmentedState<&str>>(&WidgetKey::new(
                "dashboard",
                "status-filter",
            ))
            .and_then(|state| state.selected().copied())
            .map(str::to_string);
        let theme_peek = ctx
            .peek_state::<SegmentedState<&str>>(&WidgetKey::new("dashboard", "theme-mode"))
            .and_then(|state| state.selected().copied())
            .map(str::to_string);
        let density_peek = ctx
            .peek_state::<SegmentedState<&str>>(&WidgetKey::new("dashboard", "density"))
            .and_then(|state| state.selected().copied())
            .map(str::to_string);
        let accent_peek = ctx
            .peek_state::<SelectState<String>>(&WidgetKey::new("dashboard", "accent"))
            .and_then(|state| state.selected().cloned());
        let task_peek = peek_text(
            ctx,
            &WidgetKey::new("dashboard", format!("task-field-{}", ui_peek.task_field_nonce)),
        );

        // Settings widgets are the source for prefs after
        // their first mount; sync them into the prefs store.
        {
            let mut prefs = self.prefs.lock().expect("prefs lock");
            if let Some(mode) = &theme_peek {
                prefs.mode = match mode.as_str() {
                    "light" => ThemeMode::Light,
                    "dark" => ThemeMode::Dark,
                    _ => ThemeMode::System,
                };
            }
            if let Some(density) = &density_peek {
                prefs.density_key = density.clone();
            }
            if let Some(accent) = &accent_peek {
                prefs.accent_key = accent.clone();
            }
        }

        // Toast expiry claims (before the UiState claim so
        // expired entries can be pruned inside it).
        let mut expired_toasts: Vec<u64> = Vec::new();
        for (serial, _) in &ui_peek.toasts {
            let anim_key = WidgetKey::new(
                "dashboard",
                format!("toast-{serial}#toast-expiry"),
            );
            let spec = kairux::widgets::AnimationSpec::new(
                std::time::Duration::from_secs(4),
                kairux::widgets::Curve::Linear,
            );
            let controller = ctx.animation(&anim_key, spec);
            if controller.is_completed() {
                expired_toasts.push(*serial);
            }
        }

        let snapshot_before = self.model.lock().expect("model lock").clone();
        let mut checkbox_diffs: Vec<(String, bool)> = Vec::new();
        if let Some(project_id) = &ui_peek.selected_project {
            for task in snapshot_before
                .tasks
                .iter()
                .filter(|t| &t.project_id == project_id)
            {
                let key = WidgetKey::new("dashboard", format!("task-{}", task.id));
                if let Some(checked) = ctx.peek_state::<bool>(&key)
                    && *checked != task.done
                {
                    checkbox_diffs.push((task.id.clone(), *checked));
                }
            }
        }

        // --- Phase 2: claim UI state; apply pending work ---
        let mut form_name_error: Option<String> = None;
        let mut form_client_error: Option<String> = None;
        let mut client_name_error: Option<String> = None;
        let (dialog_kind, editing_snapshot, selected_project, client_blocked) = {
            let ui = ctx.state::<UiState>(&ui_key(), UiState::default);
            if !expired_toasts.is_empty() {
                ui.toasts.retain(|(serial, _)| !expired_toasts.contains(serial));
            }
            // Selection sync (see module design): external
            // peeks adopt only when they changed since the
            // last build; UiState writes (cards, tasks
            // select) win otherwise.
            // A missing peek means the table is not mounted
            // (narrow card layout or another section), not
            // a deselection: only adopt concrete values.
            if let Some(peek) = &table_peek
                && Some(peek) != ui.last_table_peek.as_ref()
            {
                ui.selected_project = Some(peek.clone());
                ui.last_table_peek = Some(peek.clone());
            }
            if task_select_peek.is_some() && task_select_peek != ui.last_task_peek {
                ui.selected_project = task_select_peek.clone();
                ui.last_task_peek = task_select_peek.clone();
            }
            if ui.selected_project != ui.last_table_peek
                && ui.selected_project != ui.last_task_peek
            {
                // UiState was written directly (card tap):
                // align both sentinels so stale peeks do
                // not overwrite it next build.
                ui.last_table_peek = ui.selected_project.clone();
                ui.last_task_peek = ui.selected_project.clone();
            }
            ui.selected_client = clients_peek.clone();

            {
                let mut model = self.model.lock().expect("model lock");
                for (task_id, done) in &checkbox_diffs {
                    if let Some(task) = model.tasks.iter_mut().find(|t| &t.id == task_id) {
                        task.done = *done;
                    }
                }
                if !checkbox_diffs.is_empty() && !ui.workload_pending {
                    persist(&model, &self.data_path, &self.save_disabled, ui);
                }
                if ui.workload_pending {
                    ui.workload_pending = false;
                    *model = workload_model(10_000);
                    drop(model);
                    let model = self.model.lock().expect("model lock");
                    persist(&model, &self.data_path, &self.save_disabled, ui);
                    drop(model);
                    ui.push_toast("Loaded 10,000-record workload".to_string());
                    ui.selected_project = None;
                    ui.last_table_peek = None;
                    ui.last_task_peek = None;
                } else {
                    if ui.submit_pending && matches!(ui.dialog, Some(DialogKind::ProjectForm)) {
                        ui.submit_pending = false;
                        let name = form_name_peek.clone().unwrap_or_default();
                        let name = name.trim().to_string();
                        let client_ok = form_client_peek.as_ref().is_some_and(|id| {
                            model.clients.iter().any(|c| &c.id == id)
                        });
                        if name.is_empty() {
                            form_name_error = Some("Name is required".to_string());
                            ui.form_errors_shown = true;
                        }
                        if !client_ok {
                            form_client_error = Some("Choose a client".to_string());
                            ui.form_errors_shown = true;
                        }
                        if form_name_error.is_none() && form_client_error.is_none() {
                            let id = match &ui.editing_project {
                                Some(id) => id.clone(),
                                None => model.next_id("p"),
                            };
                            let status = form_status_peek
                                .as_deref()
                                .map(|v| match v {
                                    "hold" => Status::OnHold,
                                    "active" => Status::Active,
                                    _ => Status::Done,
                                })
                                .unwrap_or(Status::Active);
                            let priority = form_priority_peek
                                .as_deref()
                                .and_then(Priority::parse)
                                .unwrap_or(Priority::Normal);
                            let progress = slider_peek
                                .map(|v| {
                                    if v.is_finite() {
                                        v.clamp(0.0, 100.0).round() as u8
                                    } else {
                                        0
                                    }
                                })
                                .unwrap_or(0);
                            model.upsert_project(Project {
                                id: id.clone(),
                                client_id: form_client_peek.clone().expect("validated"),
                                name: name.clone(),
                                description: form_desc_peek.clone().unwrap_or_default(),
                                status,
                                priority,
                                progress,
                            });
                            persist(&model, &self.data_path, &self.save_disabled, ui);
                            ui.push_toast(format!("Project saved: {name}"));
                            ui.selected_project = Some(id);
                            ui.dialog = None;
                            ui.editing_project = None;
                            ui.form_errors_shown = false;
                        }
                    }
                    if ui.client_submit_pending
                        && matches!(ui.dialog, Some(DialogKind::NewClient))
                    {
                        ui.client_submit_pending = false;
                        let name = client_name_peek.clone().unwrap_or_default();
                        let name = name.trim().to_string();
                        if name.is_empty() {
                            client_name_error = Some("Name is required".to_string());
                            ui.client_errors_shown = true;
                        } else {
                            let id = model.next_id("c");
                            model.clients.push(Client {
                                id,
                                name: name.clone(),
                                contact: client_contact_peek.clone().unwrap_or_default(),
                            });
                            persist(&model, &self.data_path, &self.save_disabled, ui);
                            ui.push_toast(format!("Client added: {name}"));
                            ui.dialog = None;
                            ui.client_errors_shown = false;
                        }
                    }
                    if ui.add_task_pending {
                        ui.add_task_pending = false;
                        let title = task_peek.clone().unwrap_or_default();
                        let title = title.trim().to_string();
                        if !title.is_empty()
                            && let Some(project_id) = ui.selected_project.clone()
                            && model.projects.iter().any(|p| p.id == project_id)
                        {
                            let id = model.next_id("t");
                            model.tasks.push(TaskItem {
                                id,
                                project_id,
                                title: title.clone(),
                                done: false,
                            });
                            persist(&model, &self.data_path, &self.save_disabled, ui);
                            ui.push_toast(format!("Task added: {title}"));
                            ui.task_field_nonce += 1;
                        }
                    }
                }
            }

            let editing_snapshot = ui.editing_project.as_ref().and_then(|id| {
                self.model
                    .lock()
                    .expect("model lock")
                    .projects
                    .iter()
                    .find(|p| &p.id == id)
                    .cloned()
            });
            (
                ui.dialog.clone(),
                editing_snapshot,
                ui.selected_project.clone(),
                ui.client_blocked,
            )
        };

        self.register_bindings(ctx);

        // --- Phase 3: assemble views from a fresh snapshot ---
        let model = self.model.lock().expect("model lock").clone();
        let chosen = self.chosen_theme(theme);
        let viewport_w = ctx.viewport().available_width();
        let wide = viewport_w >= 1100.0;
        let medium = viewport_w >= 700.0 && !wide;

        let status_filter = match status_filter_peek.as_deref() {
            Some("active") => Some(Status::Active),
            Some("hold") => Some(Status::OnHold),
            Some("done") => Some(Status::Done),
            _ => None,
        };
        let sort_state = ctx
            .peek_state::<UiState>(&ui_key())
            .and_then(|ui| ui.sort_column.map(|col| (col, ui.sort_descending)));
        let filtered_sorted = self.filtered_projects(&model, &search_text, status_filter, sort_state);

        let mut column = Column::new().spacing(16).stretch().padding(16);
        match self.section {
            Section::Overview => {
                column = column.child(self.overview_section(ctx, &chosen, &model));
            }
            Section::Projects => {
                column = column.child(self.projects_section(
                    ctx,
                    &chosen,
                    &model,
                    &filtered_sorted,
                    medium || wide,
                    selected_project.as_deref(),
                ));
            }
            Section::Clients => {
                column = column.child(self.clients_section(ctx, &chosen, &model, client_blocked));
            }
            Section::Tasks => {
                column = column.child(self.tasks_section(
                    ctx,
                    &chosen,
                    &model,
                    selected_project.as_deref(),
                ));
            }
            Section::Settings => {
                column = column.child(self.settings_section(ctx, &chosen));
            }
        }
        // The page scrolls as a whole (short viewports,
        // long sections such as Settings); inner lists
        // keep their own scroll regions nested inside.
        let content = VerticalScroll::new(ScrollId(4242))
            .flex(1)
            .child(column.build())
            .build();

        let shell = if wide {
            Row::new()
                .spacing(0)
                .stretch()
                .child(self.sidebar(ctx, &chosen, true))
                .child(content)
                .build()
        } else if medium {
            Row::new()
                .spacing(0)
                .stretch()
                .child(self.sidebar(ctx, &chosen, false))
                .child(content)
                .build()
        } else {
            Column::new()
                .spacing(0)
                .stretch()
                .child(content)
                .child(self.bottom_nav(ctx, &chosen))
                .build()
        };

        let app_bar_title = self.section.label().to_string();
        let root = MaterialApp::new(&chosen).build(|theme| {
            Scaffold::new(shell).app_bar(theme.styled_text(
                app_bar_title,
                theme.typography.title,
                theme.colors.on_surface,
            ))
        });

        // Live error display after a failed submit: the
        // submission itself was already consumed above.
        {
            let (form_shown, client_shown) = ctx
                .peek_state::<UiState>(&ui_key())
                .map(|ui| (ui.form_errors_shown, ui.client_errors_shown))
                .unwrap_or((false, false));
            if form_shown {
                if form_name_error.is_none()
                    && form_name_peek.as_deref().unwrap_or("").trim().is_empty()
                {
                    form_name_error = Some("Name is required".to_string());
                }
                let client_ok = form_client_peek.as_ref().is_some_and(|id| {
                    model.clients.iter().any(|c| &c.id == id)
                });
                if form_client_error.is_none() && !client_ok {
                    form_client_error = Some("Choose a client".to_string());
                }
            }
            if client_shown
                && client_name_error.is_none()
                && client_name_peek.as_deref().unwrap_or("").trim().is_empty()
            {
                client_name_error = Some("Name is required".to_string());
            }
        }

        // --- Phase 4: overlays (dialogs + toasts) ---
        let viewport = ctx.viewport();
        let mut views = Vec::new();
        match &dialog_kind {
            Some(DialogKind::ProjectForm) => {
                views.push(self.project_form_dialog(
                    ctx,
                    &chosen,
                    editing_snapshot.as_ref(),
                    form_name_error,
                    form_client_error,
                ));
            }
            Some(DialogKind::DeleteProject(id)) => {
                let name = model
                    .projects
                    .iter()
                    .find(|p| &p.id == id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                views.push(
                    Dialog::new()
                        .title("Delete project?")
                        .icon(IconGlyph::Warning)
                        .content(
                            Text::new(format!(
                                "\"{name}\" and its tasks will be permanently deleted."
                            ))
                            .style(chosen.typography.body)
                            .color(chosen.colors.on_surface)
                            .build(),
                        )
                        .actions(vec![
                            DialogAction::new("Cancel", DELETE_CANCEL_ID),
                            DialogAction::new("Delete", DELETE_CONFIRM_ID)
                                .variant(ComponentVariant::Danger),
                        ])
                        .kind(kairux::widgets::OverlayKind::AlertDialog)
                        .themed_with(&chosen)
                        .overlay(ctx),
                );
            }
            Some(DialogKind::NewClient) => {
                let client_content = ctx.with_overlay_scope(|ctx| {
                    Column::new()
                        .spacing(10)
                        .stretch()
                        .child(
                            TextField::new(client_name_key(), CLIENT_NAME_FIELD)
                                .label_text("Name")
                                .required(true)
                                .error(client_name_error)
                                .themed_with(&chosen)
                                .build(ctx),
                        )
                        .child(
                            TextField::new(
                                WidgetKey::new("dashboard", "client-contact"),
                                ButtonId(103),
                            )
                            .label_text("Contact")
                            .placeholder("name@example.com")
                            .themed_with(&chosen)
                            .build(ctx),
                        )
                        .build()
                });
                views.push(
                    Dialog::new()
                        .title("New client")
                        .content_ctx(ctx, client_content)
                        .actions(vec![
                            DialogAction::new("Cancel", CLIENT_CANCEL_ID),
                            DialogAction::new("Add client", CLIENT_SAVE_ID)
                                .variant(ComponentVariant::Primary),
                        ])
                        .themed_with(&chosen)
                        .overlay(ctx),
                );
            }
            None => {}
        }
        if let Some(ui) = ctx.peek_state::<UiState>(&ui_key()) {
            for (serial, message) in ui.toasts.clone() {
                if let Some(view) = Toast::new(message)
                    .icon(IconGlyph::Check)
                    .action("Undo", TOAST_ACTION_ID)
                    .expires_after(toast_key(serial), std::time::Duration::from_secs(4))
                    .themed_with(&chosen)
                    .overlay(ctx)
                {
                    views.push(view);
                }
            }
        }
        overlay_host(root, &viewport, views, DIALOG_BARRIER_ID)
    }

    fn on_click(&mut self, id: ButtonId) {
        let nav_index = (id.0).checked_sub(NAV_BASE);
        if let Some(index) = nav_index
            && let Some(section) = Section::ALL.get(index as usize)
        {
            self.section = *section;
            return;
        }
        if let Some(col) = id.0.checked_sub(HEADER_BASE.0)
            && col < 5
        {
            // Sort state lives in UiState (header handlers
            // are bound there); nothing to do at app level.
            let _ = col;
        }
    }
}


impl App {
    /// Registers every UiState-bound handler for this build
    /// (dialog lifecycle, deletes, task/client submits,
    /// workload, toasts, barrier/back). Plain-id controls
    /// without bindings here route to `on_click`.
    fn register_bindings(&self, ctx: &mut BuildContext) {
        let key = ui_key();
        ctx.bind_button(NEW_PROJECT_ID, key.clone(), |ui: &mut UiState| {
            ui.dialog = Some(DialogKind::ProjectForm);
            ui.editing_project = None;
            ui.submit_pending = false;
            ui.form_errors_shown = false;
            true
        });
        ctx.bind_button(EDIT_PROJECT_ID, key.clone(), |ui: &mut UiState| {
            if ui.selected_project.is_some() {
                ui.editing_project = ui.selected_project.clone();
                ui.dialog = Some(DialogKind::ProjectForm);
                ui.submit_pending = false;
                ui.form_errors_shown = false;
                true
            } else {
                false
            }
        });
        ctx.bind_button(DELETE_PROJECT_ID, key.clone(), |ui: &mut UiState| {
            if let Some(id) = ui.selected_project.clone() {
                ui.dialog = Some(DialogKind::DeleteProject(id));
                true
            } else {
                false
            }
        });
        ctx.bind_button(FORM_CANCEL_ID, key.clone(), |ui: &mut UiState| {
            ui.dialog = None;
            ui.submit_pending = false;
            ui.form_errors_shown = false;
            true
        });
        ctx.bind_button(FORM_SAVE_ID, key.clone(), |ui: &mut UiState| {
            ui.submit_pending = true;
            true
        });
        ctx.bind_button(DELETE_CANCEL_ID, key.clone(), |ui: &mut UiState| {
            ui.dialog = None;
            true
        });
        {
            let model = self.model.clone();
            let path = self.data_path.clone();
            let disabled = self.save_disabled.clone();
            ctx.bind_button(
                DELETE_CONFIRM_ID,
                key.clone(),
                move |ui: &mut UiState| {
                    let Some(DialogKind::DeleteProject(id)) = &ui.dialog else {
                        return false;
                    };
                    let id = id.clone();
                    {
                        let mut model = model.lock().expect("model lock");
                        model.projects.retain(|p| p.id != id);
                        model.tasks.retain(|t| t.project_id != id);
                        persist(&model, &path, &disabled, ui);
                    }
                    ui.push_toast("Project deleted".to_string());
                    if ui.selected_project.as_deref() == Some(id.as_str()) {
                        ui.selected_project = None;
                        ui.last_table_peek = None;
                        ui.last_task_peek = None;
                    }
                    ui.dialog = None;
                    true
                },
            );
        }
        ctx.bind_button(CLIENT_SAVE_ID, key.clone(), |ui: &mut UiState| {
            ui.client_submit_pending = true;
            true
        });
        ctx.bind_button(CLIENT_CANCEL_ID, key.clone(), |ui: &mut UiState| {
            ui.dialog = None;
            ui.client_submit_pending = false;
            ui.client_errors_shown = false;
            true
        });
        ctx.bind_button(ButtonId(502), key.clone(), |ui: &mut UiState| {
            ui.dialog = Some(DialogKind::NewClient);
            ui.client_submit_pending = false;
            ui.client_errors_shown = false;
            true
        });
        {
            let model = self.model.clone();
            let path = self.data_path.clone();
            let disabled = self.save_disabled.clone();
            ctx.bind_button(
                ButtonId(503),
                key.clone(),
                move |ui: &mut UiState| {
                    let Some(client_id) = ui.selected_client.clone() else {
                        return false;
                    };
                    let mut model = model.lock().expect("model lock");
                    if model.projects.iter().any(|p| p.client_id == client_id) {
                        ui.client_blocked = true;
                        return true;
                    }
                    model.clients.retain(|c| c.id != client_id);
                    persist(&model, &path, &disabled, ui);
                    ui.push_toast("Client deleted".to_string());
                    ui.selected_client = None;
                    true
                },
            );
        }
        ctx.bind_button(ButtonId(501), key.clone(), |ui: &mut UiState| {
            ui.client_blocked = false;
            true
        });
        ctx.bind_button(TASK_ADD_ID, key.clone(), |ui: &mut UiState| {
            ui.add_task_pending = true;
            true
        });
        ctx.bind_button(WORKLOAD_ID, key.clone(), |ui: &mut UiState| {
            ui.workload_pending = true;
            true
        });
        ctx.bind_button(TOAST_ACTION_ID, key.clone(), |ui: &mut UiState| {
            ui.toasts.pop().is_some()
        });
        ctx.bind_button(DIALOG_BARRIER_ID, key.clone(), |ui: &mut UiState| {
            if ui.dialog.is_some() {
                ui.dialog = None;
                ui.submit_pending = false;
                ui.client_submit_pending = false;
                ui.form_errors_shown = false;
                ui.client_errors_shown = false;
                true
            } else {
                false
            }
        });
        ctx.bind_back(key.clone(), |ui: &mut UiState| {
            if ui.dialog.is_some() {
                ui.dialog = None;
                ui.submit_pending = false;
                ui.client_submit_pending = false;
                ui.form_errors_shown = false;
                ui.client_errors_shown = false;
                true
            } else {
                false
            }
        });
        for col in 0..5usize {
            let header_id = ButtonId(HEADER_BASE.0 + col as u64);
            ctx.bind_button(
                header_id,
                key.clone(),
                move |ui: &mut UiState| {
                    if ui.sort_column == Some(col) {
                        ui.sort_descending = !ui.sort_descending;
                    } else {
                        ui.sort_column = Some(col);
                        ui.sort_descending = false;
                    }
                    true
                },
            );
        }
    }

    fn filtered_projects(
        &self,
        model: &Model,
        search: &str,
        filter: Option<Status>,
        sort_state: Option<(usize, bool)>,
    ) -> Vec<Project> {
        let needle = search.trim().to_lowercase();
        let mut projects: Vec<Project> = model
            .projects
            .iter()
            .filter(|project| filter.is_none_or(|status| project.status == status))
            .filter(|project| {
                needle.is_empty()
                    || project.name.to_lowercase().contains(&needle)
                    || project.description.to_lowercase().contains(&needle)
                    || model
                        .client_name(&project.client_id)
                        .to_lowercase()
                        .contains(&needle)
            })
            .cloned()
            .collect();
        match sort_state {
            Some((0, descending)) => {
                if descending {
                    projects.sort_by(|a, b| b.name.cmp(&a.name));
                } else {
                    projects.sort_by(|a, b| a.name.cmp(&b.name));
                }
            }
            Some((1, descending)) => {
                if descending {
                    projects.sort_by(|a, b| {
                        model
                            .client_name(&b.client_id)
                            .cmp(&model.client_name(&a.client_id))
                    });
                } else {
                    projects.sort_by(|a, b| {
                        model
                            .client_name(&a.client_id)
                            .cmp(&model.client_name(&b.client_id))
                    });
                }
            }
            Some((2, descending)) => {
                if descending {
                    projects.sort_by(|a, b| b.status.label().cmp(a.status.label()));
                } else {
                    projects.sort_by(|a, b| a.status.label().cmp(b.status.label()));
                }
            }
            Some((3, descending)) => {
                let rank = |p: &Priority| match p {
                    Priority::Low => 0,
                    Priority::Normal => 1,
                    Priority::High => 2,
                    Priority::Urgent => 3,
                };
                if descending {
                    projects.sort_by_key(|p| std::cmp::Reverse(rank(&p.priority)));
                } else {
                    projects.sort_by_key(|p| rank(&p.priority));
                }
            }
            Some((4, descending)) => {
                if descending {
                    projects.sort_by_key(|p| std::cmp::Reverse(p.progress));
                } else {
                    projects.sort_by_key(|p| p.progress);
                }
            }
            _ => {}
        }
        projects
    }

    fn sidebar(&self, ctx: &mut BuildContext, theme: &MaterialTheme, expanded: bool) -> View {
        let mut column = Column::new().spacing(6).padding(12);
        if expanded {
            column = column
                .child(
                    Text::new("Dashboard")
                        .style(theme.typography.headline)
                        .color(theme.colors.on_surface)
                        .build(),
                )
                .child(
                    Divider::new()
                        .color(theme.colors.primary_container)
                        .build(),
                );
        }
        for (index, section) in Section::ALL.iter().enumerate() {
            let selected = self.section == *section;
            let id = ButtonId(NAV_BASE + index as u64);
            let button = if expanded {
                Button::new(section.label())
                    .id(id)
                    .leading(
                        // Selected entries sit on the filled
                        // Secondary container: the icon must
                        // take its content color, not a forced
                        // on-surface tone (invisible on dark).
                        Icon::new(section.icon())
                            .size(20.0)
                            .color(if selected {
                                theme.colors.on_secondary_container
                            } else {
                                theme.colors.on_surface
                            })
                            .build(),
                    )
                    .variant_with_theme(
                        theme,
                        if selected {
                            ComponentVariant::Secondary
                        } else {
                            ComponentVariant::Ghost
                        },
                    )
                    .build()
            } else {
                // No forced icon color: the selected variant
                // resolves its own contrasting foreground.
                IconButton::new(id, section.icon(), section.label())
                    .variant(if selected {
                        ComponentVariant::Secondary
                    } else {
                        ComponentVariant::Ghost
                    })
                    .themed_with(theme)
                    .selected(selected)
                    .build(ctx)
            };
            column = column.child(button);
        }
        SizedBox::new()
            .width(if expanded { 240 } else { 72 })
            .child(
                Surface::new()
                    .tone(SurfaceTone::Elevated)
                    .child(column.build())
                    .build(),
            )
            .build()
    }

    fn bottom_nav(&self, ctx: &mut BuildContext, theme: &MaterialTheme) -> View {
        let mut row = Row::new().spacing(4).padding(8);
        for (index, section) in Section::ALL.iter().enumerate() {
            let selected = self.section == *section;
            row = row.child(Expanded::new(
                IconButton::new(
                    ButtonId(NAV_BASE + index as u64),
                    section.icon(),
                    section.label(),
                )
                .variant(if selected {
                    ComponentVariant::Secondary
                } else {
                    ComponentVariant::Ghost
                })
                .themed_with(theme)
                .selected(selected)
                .build(ctx),
            ));
        }
        Surface::new()
            .tone(SurfaceTone::Elevated)
            .child(row.build())
            .build()
    }

    fn metric_card(&self, theme: &MaterialTheme, label: &str, value: String) -> View {
        // Fixed grid width inside the Wrap: cards keep a
        // consistent measure at every viewport width and
        // wrap whole instead of compressing.
        SizedBox::new()
            .width(176)
            .child(
                Card::new()
                    .themed(theme)
                    .child(
                        Column::new()
                            .spacing(4)
                            .child(
                                Text::new(label.to_string())
                                    .style(theme.typography.supporting)
                                    .color(theme.colors.on_surface_variant)
                                    .build(),
                            )
                            .child(
                                Text::new(value)
                                    .style(theme.typography.headline)
                                    .color(theme.colors.on_surface)
                                    .build(),
                            )
                            .build(),
                    )
                    .build(),
            )
            .build()
    }

    fn overview_section(
        &self,
        ctx: &mut BuildContext,
        theme: &MaterialTheme,
        model: &Model,
    ) -> View {
        let total = model.projects.len();
        let active = model
            .projects
            .iter()
            .filter(|p| p.status == Status::Active)
            .count();
        let done = model
            .projects
            .iter()
            .filter(|p| p.status == Status::Done)
            .count();
        let avg_progress = if total == 0 {
            0.0
        } else {
            model.projects.iter().map(|p| p.progress as f32).sum::<f32>() / total as f32 / 100.0
        };
        let mut recent: Vec<&Project> = model.projects.iter().collect();
        recent.sort_by_key(|p| std::cmp::Reverse(p.progress));
        recent.truncate(5);

        let mut column = Column::new().spacing(12).stretch();
        if let Some(error) = &self.load_error {
            column = column.child(
                Alert::new(format!(
                    "Saved data could not be loaded ({error}); starting fresh."
                ))
                .severity(AlertSeverity::Warning)
                .title("Persistence")
                .themed_with(theme)
                .build(ctx),
            );
        }
        column = column.child(
            Wrap::new()
                .spacing(12)
                .child(self.metric_card(theme, "Projects", fmt_count(total)))
                .child(self.metric_card(theme, "Active", fmt_count(active)))
                .child(self.metric_card(theme, "Done", fmt_count(done)))
                .child(self.metric_card(
                    theme,
                    "Clients",
                    fmt_count(model.clients.len()),
                ))
                .child(
                    SizedBox::new()
                        .width(220)
                        .child(
                            Card::new()
                                .themed(theme)
                                .child(
                                    Row::new()
                                        .spacing(12)
                                        .cross_alignment(
                                            kairux::CrossAxisAlignment::Center,
                                        )
                                        .child(
                                            CircularProgress::determinate(avg_progress)
                                                .progress_color(theme.colors.primary)
                                                .track_color(
                                                    theme.colors.primary_container,
                                                )
                                                .build(),
                                        )
                                        .child(
                                            Text::new(format!(
                                                "Avg progress {}%",
                                                (avg_progress * 100.0).round() as u32
                                            ))
                                            .style(theme.typography.body)
                                            .color(theme.colors.on_surface)
                                            .build(),
                                        )
                                        .build(),
                                )
                                .build(),
                        )
                        .build(),
                )
                .build(),
        );
        column = column.child(
            Divider::new()
                .color(theme.colors.primary_container)
                .build(),
        );
        column = column.child(
            Text::new("Most progressed")
                .style(theme.typography.title)
                .color(theme.colors.on_surface)
                .build(),
        );
        if recent.is_empty() {
            column = column.child(
                EmptyState::new("No projects yet")
                    .icon(IconGlyph::Menu)
                    .message("Create your first project from the Projects section.")
                    .themed_with(theme)
                    .build(ctx),
            );
        }
        for project in recent {
            column = column.child(
                Card::new()
                    .themed(theme)
                    .child(
                        Column::new()
                            .spacing(6)
                            .stretch()
                            .child(
                                Row::new()
                                    .spacing(8)
                                    .child(
                                        Expanded::new(
                                            Text::new(project.name.clone())
                                                .style(theme.typography.label)
                                                .color(theme.colors.on_surface)
                                                .build(),
                                        ),
                                    )
                                    .child(
                                        Text::new(format!(
                                            "{} · {}",
                                            model.client_name(&project.client_id),
                                            project.status.label()
                                        ))
                                        .style(theme.typography.supporting)
                                        .color(theme.colors.on_surface_variant)
                                        .build(),
                                    )
                                    .build(),
                            )
                            .child(
                                Row::new()
                                    .spacing(8)
                                    .cross_alignment(kairux::CrossAxisAlignment::Center)
                                    .child(Expanded::new(
                                        LinearProgressIndicator::new(
                                            project.progress as f32 / 100.0,
                                        )
                                        .progress_color(theme.colors.primary)
                                        .track_color(theme.colors.primary_container)
                                        .build(),
                                    ))
                                    .child(
                                        Text::new(format!("{}%", project.progress))
                                            .style(theme.typography.supporting)
                                            .color(theme.colors.on_surface_variant)
                                            .build(),
                                    )
                                    .build(),
                            )
                            .build(),
                    )
                    .build(),
            );
        }
        column.build()
    }

    fn projects_section(
        &self,
        ctx: &mut BuildContext,
        theme: &MaterialTheme,
        model: &Model,
        filtered: &[Project],
        wide_layout: bool,
        selected_project: Option<&str>,
    ) -> View {
        let has_selection = selected_project.is_some();
        // Bounded list height derived from the viewport:
        // under a Scaffold body the flex allotment probe
        // measures ~0 (the body is wrapped for bar-first
        // measurement), so lists take an explicit height —
        // the same pattern the Widget Gallery uses.
        // Recomputed every build, so resizes adapt it.
        let list_height =
            ((ctx.viewport().available_height() - 300.0).clamp(160.0, 2400.0)) as usize;
        let search = Expanded::new(
            SearchField::new(search_key(), ButtonId(600), ButtonId(601))
                .placeholder("Search projects")
                .semantics_label("Search projects")
                .themed_with(theme)
                .build(ctx),
        );
        let status_filter = SegmentedControl::new(
            WidgetKey::new("dashboard", "status-filter"),
            STATUS_FILTER_BASE,
        )
        .option("all", "All")
        .option("active", "Active")
        .option("hold", "On hold")
        .option("done", "Done")
        .initial("all")
        .themed_with(theme)
        .build(ctx);
        let edit_button = Button::new("Edit")
            .id(EDIT_PROJECT_ID)
            .variant_with_theme(theme, ComponentVariant::Secondary)
            .enabled(has_selection)
            .build_with_context(ctx);
        let delete_button = Button::new("Delete")
            .id(DELETE_PROJECT_ID)
            .variant_with_theme(theme, ComponentVariant::Danger)
            .enabled(has_selection)
            .build_with_context(ctx);
        let new_button = Button::new("New project")
            .id(NEW_PROJECT_ID)
            .variant_with_theme(theme, ComponentVariant::Primary)
            .build_with_context(ctx);
        let toolbar = if ctx.viewport().available_width() < 700.0 {
            Column::new()
                .spacing(8)
                .child(
                    Row::new()
                        .spacing(8)
                        .cross_alignment(kairux::CrossAxisAlignment::Center)
                        .child(search)
                        .child(new_button)
                        .build(),
                )
                .child(
                    Row::new()
                        .spacing(8)
                        .cross_alignment(kairux::CrossAxisAlignment::Center)
                        .child(status_filter)
                        .child(edit_button)
                        .child(delete_button)
                        .build(),
                )
                .build()
        } else {
            Row::new()
                .spacing(8)
                .cross_alignment(kairux::CrossAxisAlignment::Center)
                .child(search)
                .child(status_filter)
                .child(edit_button)
                .child(delete_button)
                .child(new_button)
                .build()
        };

        let body: View = if filtered.is_empty() {
            EmptyState::new("No projects match")
                .icon(IconGlyph::Search)
                .message("Try a different search or filter.")
                .themed_with(theme)
                .build(ctx)
        } else if wide_layout {
            let rows: Vec<Vec<String>> = filtered
                .iter()
                .map(|p| {
                    vec![
                        p.name.clone(),
                        model.client_name(&p.client_id),
                        p.status.label().to_string(),
                        p.priority.label().to_string(),
                        format!("{}%", p.progress),
                    ]
                })
                .collect();
            let ids: Vec<String> = filtered.iter().map(|p| p.id.clone()).collect();
            DataTable::new(table_key(), ScrollId(1))
                .columns(vec![
                    DataColumn::new("Name").width(220),
                    DataColumn::new("Client").width(130),
                    DataColumn::new("Status").width(100),
                    DataColumn::new("Priority").width(90),
                    DataColumn::new("Progress")
                        .width(80)
                        .align(kairux::TextAlign::End),
                ])
                .rows(rows)
                .row_ids(ids)
                .value(selected_project.map(str::to_string))
                .sort_state(
                    ctx.peek_state::<UiState>(&ui_key())
                        .and_then(|ui| ui.sort_column.map(|col| (col, ui.sort_descending)))
                        .map(|(col, desc)| {
                            (
                                col,
                                if desc {
                                    SortDirection::Descending
                                } else {
                                    SortDirection::Ascending
                                },
                            )
                        }),
                )
                .first_header_button_id(HEADER_BASE)
                .selectable(ROW_BASE)
                .horizontal_scroll(ScrollId(2))
                .themed_with(theme)
                .height(list_height)
                .build(ctx)
        } else {
            let snapshot: std::sync::Arc<Vec<Project>> =
                std::sync::Arc::new(filtered.to_vec());
            let client_names: std::sync::Arc<std::collections::HashMap<String, String>> =
                std::sync::Arc::new(
                    model
                        .clients
                        .iter()
                        .map(|c| (c.id.clone(), c.name.clone()))
                        .collect(),
                );
            let model_arc = self.model.clone();
            let data_path = self.data_path.clone();
            let save_disabled = self.save_disabled.clone();
            let ui_key_for_cards = ui_key();
            VirtualList::new(
                WidgetKey::new("dashboard", PROJECTS_CARDS),
                ScrollId(3),
            )
            .item_count(snapshot.len())
            .item_height(104)
            .height(list_height)
            .item_builder(move |index, ctx| {
                let project = &snapshot[index];
                let card_id = ButtonId(ROW_BASE.0 + index as u64);
                let step_base = PROGRESS_STEP_BASE.0 + (index as u64) * 2;
                let minus_id = ButtonId(step_base);
                let plus_id = ButtonId(step_base + 1);
                let project_id = project.id.clone();
                let model_minus = model_arc.clone();
                let model_plus = model_arc.clone();
                let path_minus = data_path.clone();
                let path_plus = data_path.clone();
                let disabled_minus = save_disabled.clone();
                let disabled_plus = save_disabled.clone();
                {
                    let pid = project_id.clone();
                    ctx.bind_button(
                        minus_id,
                        ui_key_for_cards.clone(),
                        move |state: &mut UiState| {
                            let mut model = model_minus.lock().expect("model lock");
                            if let Some(p) = model.projects.iter_mut().find(|p| p.id == pid) {
                                p.progress = p.progress.saturating_sub(10);
                            }
                            persist(&model, &path_minus, &disabled_minus, state);
                            true
                        },
                    );
                }
                {
                    let pid = project_id.clone();
                    ctx.bind_button(
                        plus_id,
                        ui_key_for_cards.clone(),
                        move |state: &mut UiState| {
                            let mut model = model_plus.lock().expect("model lock");
                            if let Some(p) = model.projects.iter_mut().find(|p| p.id == pid) {
                                p.progress = (p.progress + 10).min(100);
                            }
                            persist(&model, &path_plus, &disabled_plus, state);
                            true
                        },
                    );
                }
                {
                    let selected_value = project.id.clone();
                    ctx.bind_button(
                        card_id,
                        ui_key_for_cards.clone(),
                        move |state: &mut UiState| {
                            state.selected_project = Some(selected_value.clone());
                            state.last_table_peek = Some(selected_value.clone());
                            state.last_task_peek = Some(selected_value.clone());
                            true
                        },
                    );
                }
                let theme = ctx.theme().clone();
                let client_name = client_names
                    .get(&project.client_id)
                    .map(String::as_str)
                    .unwrap_or("");
                let card = Surface::new()
                    .tone(SurfaceTone::Elevated)
                    .elevation(1)
                    .padding(12)
                    .radius(theme.tokens.shape.small.round() as usize)
                    .child(
                        Column::new()
                            .spacing(6)
                            .stretch()
                            .child(
                                Row::new()
                                    .spacing(8)
                                    .child(
                                        Expanded::new(
                                            Text::new(project.name.clone())
                                                .style(theme.typography.label)
                                                .color(theme.colors.on_surface)
                                                .build(),
                                        ),
                                    )
                                    .child(
                                        Text::new(format!(
                                            "{} · {} · {}",
                                            client_name,
                                            project.status.label(),
                                            project.priority.label()
                                        ))
                                        .style(theme.typography.supporting)
                                        .color(theme.colors.on_surface_variant)
                                        .build(),
                                    )
                                    .build(),
                            )
                            .child(
                                LinearProgressIndicator::new(project.progress as f32 / 100.0)
                                    .progress_color(theme.colors.primary)
                                    .track_color(theme.colors.primary_container)
                                    .build(),
                            )
                            .child(
                                Row::new()
                                    .spacing(8)
                                    .child(
                                        Button::new("-10%")
                                            .id(minus_id)
                                            .variant_with_theme(
                                                &theme,
                                                ComponentVariant::Ghost,
                                            )
                                            .build_with_context(ctx),
                                    )
                                    .child(
                                        Button::new("+10%")
                                            .id(plus_id)
                                            .variant_with_theme(
                                                &theme,
                                                ComponentVariant::Ghost,
                                            )
                                            .build_with_context(ctx),
                                    )
                                    .child(
                                        Text::new(format!("{}%", project.progress))
                                            .style(theme.typography.supporting)
                                            .color(theme.colors.on_surface_variant)
                                            .build(),
                                    )
                                    .build(),
                            )
                            .build(),
                    )
                    .build();
                Button::new("")
                    .id(card_id)
                    .child(card)
                    .variant_with_theme(&theme, ComponentVariant::Ghost)
                    .padding(0)
                    .build_with_context(ctx)
            })
            .build(ctx)
        };

        Column::new()
            .spacing(12)
            .stretch()
            .child(toolbar)
            .child(body)
            .build()
    }

    fn clients_section(
        &self,
        ctx: &mut BuildContext,
        theme: &MaterialTheme,
        model: &Model,
        blocked: bool,
    ) -> View {
        let rows: Vec<Vec<String>> = model
            .clients
            .iter()
            .map(|c| {
                let count = model
                    .projects
                    .iter()
                    .filter(|p| p.client_id == c.id)
                    .count();
                vec![
                    c.name.clone(),
                    c.contact.clone(),
                    count.to_string(),
                ]
            })
            .collect();
        let ids: Vec<String> = model.clients.iter().map(|c| c.id.clone()).collect();
        let mut column = Column::new().spacing(12).stretch();
        if blocked {
            column = column.child(
                Alert::new("This client still has projects. Delete or reassign them first.")
                    .severity(AlertSeverity::Warning)
                    .title("Client in use")
                    .dismiss(ButtonId(501))
                    .themed_with(theme)
                    .build(ctx),
            );
        }
        column = column
            .child(
                Row::new()
                    .spacing(8)
                    .child(
                        Button::new("New client")
                            .id(ButtonId(502))
                            .variant_with_theme(theme, ComponentVariant::Primary)
                            .build_with_context(ctx),
                    )
                    .child(
                        Button::new("Delete selected")
                            .id(ButtonId(503))
                            .variant_with_theme(theme, ComponentVariant::Danger)
                            .build_with_context(ctx),
                    )
                    .build(),
            )
            .child(
                DataTable::new(
                    WidgetKey::new("dashboard", CLIENTS_TABLE),
                    ScrollId(4),
                )
                .columns(vec![
                    DataColumn::new("Name"),
                    DataColumn::new("Contact"),
                    DataColumn::new("Projects").width(100),
                ])
                .rows(rows)
                .row_ids(ids)
                .selectable(CLIENTS_FIRST_ROW)
                .themed_with(theme)
                .height(280)
                .build(ctx),
            );
        column.build()
    }

    fn tasks_section(
        &self,
        ctx: &mut BuildContext,
        theme: &MaterialTheme,
        model: &Model,
        selected_project: Option<&str>,
    ) -> View {
        let options: Vec<SelectOption<String>> = model
            .projects
            .iter()
            .map(|p| SelectOption::new(p.id.clone(), p.name.clone()))
            .collect();
        let tasks: Vec<&TaskItem> = model
            .tasks
            .iter()
            .filter(|t| selected_project == Some(t.project_id.as_str()))
            .collect();
        let nonce = ctx
            .peek_state::<UiState>(&ui_key())
            .map(|ui| ui.task_field_nonce)
            .unwrap_or(0);

        let mut column = Column::new().spacing(12).stretch();
        let mut project_select = Select::new(
            WidgetKey::new("dashboard", "task-project"),
            ButtonId(700),
            ButtonId(701),
            ButtonId(720),
            ScrollId(721),
        )
        .label_text("Project")
        .placeholder("Choose a project")
        .options(options)
        .themed_with(theme);
        project_select = match selected_project {
            Some(id) => project_select.value(id.to_string()),
            None => project_select.clear_value(),
        };
        column = column.child(project_select.build(ctx));
        match selected_project {
            None => {
                column = column.child(
                    EmptyState::new("No project selected")
                        .icon(IconGlyph::Check)
                        .message("Tasks live inside a project. Choose one above.")
                        .themed_with(theme)
                        .build(ctx),
                );
            }
            Some(_) => {
                column = column.child(
                    Row::new()
                        .spacing(8)
                        .child(
                            Expanded::new(
                                TextField::new(
                                    WidgetKey::new(
                                        "dashboard",
                                        format!("task-field-{nonce}"),
                                    ),
                                    TASK_FIELD_ID,
                                )
                                .placeholder("New task title")
                                .themed_with(theme)
                                .build(ctx),
                            ),
                        )
                        .child(
                            Button::new("Add task")
                                .id(TASK_ADD_ID)
                                .variant_with_theme(theme, ComponentVariant::Primary)
                                .build_with_context(ctx),
                        )
                        .build(),
                );
                if tasks.is_empty() {
                    column = column.child(
                        EmptyState::new("No tasks yet")
                            .icon(IconGlyph::Check)
                            .message("Add the first task above.")
                            .themed_with(theme)
                            .build(ctx),
                    );
                }
                for (index, task) in tasks.iter().enumerate() {
                    let key = WidgetKey::new("dashboard", format!("task-{}", task.id));
                    column = column.child(
                        Row::new()
                            .spacing(8)
                            .cross_alignment(kairux::CrossAxisAlignment::Center)
                            .child(
                                Checkbox::new(
                                    key,
                                    ButtonId(TASK_CHECKBOX_BASE.0 + index as u64),
                                )
                                .initial(task.done)
                                .themed()
                                .build(ctx),
                            )
                            .child(
                                Expanded::new(
                                    Text::new(task.title.clone())
                                        .style(theme.typography.body)
                                        .color(theme.colors.on_surface)
                                        .build(),
                                ),
                            )
                            .build(),
                    );
                }
            }
        }
        column.build()
    }

    fn settings_section(&self, ctx: &mut BuildContext, theme: &MaterialTheme) -> View {
        let prefs = self.prefs.lock().expect("prefs lock").clone();
        let mode_value = match prefs.mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        };
        Column::new()
            .spacing(16)
            .stretch()
            .child(
                Column::new()
                    .spacing(6)
                    .child(
                        Text::new("Theme")
                            .style(theme.typography.title)
                            .color(theme.colors.on_surface)
                            .build(),
                    )
                    .child(
                        SegmentedControl::new(
                            WidgetKey::new("dashboard", "theme-mode"),
                            SETTINGS_THEME_BASE,
                        )
                        .option("light", "Light")
                        .option("dark", "Dark")
                        .option("system", "System")
                        .initial(mode_value)
                        .themed_with(theme)
                        .build(ctx),
                    )
                    .child(
                        Text::new(
                            "System follows the host appearance (Android night mode; on Linux set KAIRUX_SYSTEM_THEME=dark).",
                        )
                        .style(theme.typography.supporting)
                        .color(theme.colors.on_surface_variant)
                        .build(),
                    )
                    .build(),
            )
            .child(
                Column::new()
                    .spacing(6)
                    .child(
                        Text::new("Accent color")
                            .style(theme.typography.title)
                            .color(theme.colors.on_surface)
                            .build(),
                    )
                    .child(
                        Select::new(
                            WidgetKey::new("dashboard", "accent"),
                            SETTINGS_ACCENT_FIELD,
                            SETTINGS_ACCENT_FIRST_OPTION,
                            SETTINGS_ACCENT_BARRIER,
                            ScrollId(437),
                        )
                        .label_text("Accent")
                        .initial(prefs.accent_key.clone())
                        .options(
                            ACCENTS
                                .iter()
                                .map(|(key, label, _)| {
                                    SelectOption::new(key.to_string(), *label)
                                })
                                .collect(),
                        )
                        .themed_with(theme)
                        .build(ctx),
                    )
                    .build(),
            )
            .child(
                Column::new()
                    .spacing(6)
                    .child(
                        Text::new("Density")
                            .style(theme.typography.title)
                            .color(theme.colors.on_surface)
                            .build(),
                    )
                    .child(
                        SegmentedControl::new(
                            WidgetKey::new("dashboard", "density"),
                            SETTINGS_DENSITY_BASE,
                        )
                        .option("compact", "Compact")
                        .option("default", "Default")
                        .option("comfortable", "Comfortable")
                        .initial(match prefs.density_key.as_str() {
                            "compact" => "compact",
                            "comfortable" => "comfortable",
                            _ => "default",
                        })
                        .themed_with(theme)
                        .build(ctx),
                    )
                    .build(),
            )
            .child(
                Column::new()
                    .spacing(6)
                    .child(
                        Text::new("Data")
                            .style(theme.typography.title)
                            .color(theme.colors.on_surface)
                            .build(),
                    )
                    .child(
                        Text::new(match &self.data_path {
                            Some(path) => format!("Persisted to {}", path.display()),
                            None => "In-memory only on this host (set KAIRUX_PILOT_DATA to a writable path to persist).".to_string(),
                        })
                        .style(theme.typography.supporting)
                        .color(theme.colors.on_surface_variant)
                        .build(),
                    )
                    .child(
                        Button::new("Load 10,000-record workload")
                            .id(WORKLOAD_ID)
                            .variant_with_theme(theme, ComponentVariant::Secondary)
                            .build_with_context(ctx),
                    )
                    .build(),
            )
            .build()
    }

    fn project_form_dialog(
        &self,
        ctx: &mut BuildContext,
        theme: &MaterialTheme,
        editing: Option<&Project>,
        name_error: Option<String>,
        client_error: Option<String>,
    ) -> kairux::widgets::OverlayView {
        let model = self.model.lock().expect("model lock").clone();
        let client_options: Vec<SelectOption<String>> = model
            .clients
            .iter()
            .map(|c| SelectOption::new(c.id.clone(), c.name.clone()))
            .collect();
        let title = if editing.is_some() {
            "Edit project"
        } else {
            "New project"
        };
        let content = ctx.with_overlay_scope(|ctx| {
            Column::new()
                .spacing(12)
                .stretch()
                .child(
                    TextField::new(form_name_key(), FORM_NAME_FIELD)
                        .initial(editing.map(|p| p.name.clone()).unwrap_or_default())
                        .label_text("Name")
                        .required(true)
                        .error(name_error)
                        .themed_with(theme)
                        .build(ctx),
                )
                .child(
                    Select::new(
                        form_client_key(),
                        FORM_CLIENT_FIELD,
                        FORM_CLIENT_FIRST_OPTION,
                        FORM_CLIENT_BARRIER,
                        ScrollId(77),
                    )
                    .label_text("Client")
                    .placeholder("Choose a client")
                    .initial(
                        editing
                            .map(|p| p.client_id.clone())
                            .unwrap_or_default(),
                    )
                    .error(client_error)
                    .options(client_options)
                    .themed_with(theme)
                    .build(ctx),
                )
                .child(
                    Column::new()
                        .spacing(4)
                        .child(
                            Text::new("Status")
                                .style(theme.typography.body)
                                .color(theme.colors.on_surface)
                                .build(),
                        )
                        .child(
                            SegmentedControl::new(
                                WidgetKey::new("dashboard", "form-status"),
                                FORM_STATUS_BASE,
                            )
                            .option("active", "Active")
                            .option("hold", "On hold")
                            .option("done", "Done")
                            .initial(match editing.map(|p| p.status) {
                                Some(Status::OnHold) => "hold",
                                Some(Status::Done) => "done",
                                _ => "active",
                            })
                            .themed_with(theme)
                            .build(ctx),
                        )
                        .build(),
                )
                .child(
                    Select::new(
                        form_priority_key(),
                        FORM_PRIORITY_FIELD,
                        FORM_PRIORITY_FIRST_OPTION,
                        FORM_PRIORITY_BARRIER,
                        ScrollId(89),
                    )
                    .label_text("Priority")
                    .initial(
                        editing
                            .map(|p| p.priority.label().to_string())
                            .unwrap_or_else(|| "Normal".to_string()),
                    )
                    .options(
                        Priority::ALL
                            .iter()
                            .map(|p| SelectOption::new(p.label().to_string(), p.label()))
                            .collect(),
                    )
                    .themed_with(theme)
                    .build(ctx),
                )
                .child(
                    Column::new()
                        .spacing(4)
                        .child(
                            Text::new("Progress")
                                .style(theme.typography.body)
                                .color(theme.colors.on_surface)
                                .build(),
                        )
                        .child(
                            Slider::new(form_progress_key(), FORM_PROGRESS_SLIDER)
                                .range(0.0, 100.0)
                                .step(10.0)
                                .initial(editing.map(|p| p.progress as f32).unwrap_or(0.0))
                                .build(ctx),
                        )
                        .build(),
                )
                .child(
                    TextField::new(form_desc_key(), FORM_DESC_FIELD)
                        .initial(
                            editing
                                .map(|p| p.description.clone())
                                .unwrap_or_default(),
                        )
                        .label_text("Description")
                        .min_lines(2)
                        .max_lines(5)
                        .themed_with(theme)
                        .build(ctx),
                )
                .build()
        });
        // Scrollable field area with a viewport-derived
        // bounded height (the Gallery composition): the
        // panel sizes to title + area + actions, so the
        // actions stay reachable on short viewports
        // (e.g. 840x360 landscape). A Dialog scroll_id
        // cannot do this: its Expanded wrapper measures
        // 0 inside the intrinsically sized panel.
        let scroll_height =
            ((ctx.viewport().available_height() * 0.55).clamp(140.0, 520.0)) as usize;
        let content = SizedBox::new()
            .height(scroll_height)
            .child(VerticalScroll::new(ScrollId(95)).child(content))
            .build();
        Dialog::new()
            .title(title)
            .content_ctx(ctx, content)
            .actions(vec![
                DialogAction::new("Cancel", FORM_CANCEL_ID),
                DialogAction::new("Save project", FORM_SAVE_ID)
                    .variant(ComponentVariant::Primary),
            ])
            .themed_with(theme)
            .overlay(ctx)
    }
}
