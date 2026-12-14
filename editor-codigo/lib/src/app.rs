//! Editor de Código Kairux — aplicación real de validación
//! de la Fase 06E (tipografía y edición de texto).
//!
//! Usa exclusivamente la API pública: `TextEditingController`
//! multillínea en el `StateStore` con bindings de texto,
//! puntero y botones (`BuildContext`), medición y layout por
//! línea con un `FontManager` propio (caché tipográfica:
//! las líneas sin cambios aciertan en caché), geometría
//! multilínea del framework para cursor/selección/hit-test,
//! y `PaintSink::draw_text` para pintar los spans con
//! resaltado básico de sintaxis Rust.

use kairux::editing::{
    EditCommand, EditEvent, MultilineTextGeometry, TextEditingController, geometry_from_layout,
};
use kairux::material::{MaterialApp, MaterialTheme, Scaffold};
use kairux::typography::{
    FontFamily, FontManager, LayoutConfig, LayoutResult, TextStyle, TextWrap,
};
use kairux::widgets::{
    BuildContext, Column, Custom, Row, TextField, TextFieldState, Widget, WidgetKey,
};
use kairux::{
    ButtonId, Color, CustomPaint, Paint, PaintSink, Point, Rect, View,
    app::{AppConfig, Application},
};

const CANVAS_ID: ButtonId = ButtonId(900);
const OPEN_ID: ButtonId = ButtonId(901);
const SAVE_ID: ButtonId = ButtonId(902);
const NEW_ID: ButtonId = ButtonId(903);
const FIND_PREV_ID: ButtonId = ButtonId(904);
const FIND_NEXT_ID: ButtonId = ButtonId(905);
const WRAP_ID: ButtonId = ButtonId(906);
const FONT_ID: ButtonId = ButtonId(907);
const SCROLL_UP_ID: ButtonId = ButtonId(908);
const SCROLL_DOWN_ID: ButtonId = ButtonId(909);
const THEME_ID: ButtonId = ButtonId(910);
const FILENAME_FIELD_ID: ButtonId = ButtonId(920);
const SEARCH_FIELD_ID: ButtonId = ButtonId(921);

const SAMPLE: &str = include_str!("../../assets/sample.rs");

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Plain,
    Keyword,
    Str,
    Number,
    Comment,
}

struct Palette {
    bg: Color,
    gutter_bg: Color,
    plain: Color,
    keyword: Color,
    string: Color,
    number: Color,
    comment: Color,
    selection: Color,
    caret: Color,
    current_line: Color,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color(24, 26, 30),
            gutter_bg: Color(32, 35, 42),
            plain: Color(220, 224, 230),
            keyword: Color(255, 130, 170),
            string: Color(170, 220, 140),
            number: Color(255, 200, 110),
            comment: Color(130, 140, 155),
            selection: Color(60, 90, 160),
            caret: Color(240, 240, 240),
            current_line: Color(38, 41, 48),
        }
    } else {
        Palette {
            bg: Color(252, 252, 250),
            gutter_bg: Color(240, 240, 238),
            plain: Color(35, 38, 45),
            keyword: Color(190, 40, 110),
            string: Color(30, 130, 60),
            number: Color(180, 110, 20),
            comment: Color(130, 135, 145),
            selection: Color(170, 200, 245),
            caret: Color(20, 20, 30),
            current_line: Color(244, 244, 238),
        }
    }
}

struct EditorState {
    controller: TextEditingController,
    fonts: FontManager,
    family: FontFamily,
    font_size: f32,
    wrap: bool,
    scroll_line: usize,
    scroll_x: f32,
    filename: String,
    search: String,
    status: String,
    dirty: bool,
    geometry: Option<MultilineTextGeometry>,
    line_starts: Vec<usize>,
    line_height: f32,
    visible_lines: usize,
    canvas_w: f32,
    canvas_h: f32,
    gutter_w: f32,
    drag_anchor: Option<usize>,
}

impl EditorState {
    fn new() -> Self {
        let fonts = FontManager::with_builtin_fonts().expect("fuentes integradas");
        let mut from_sample = true;
        let (initial, filename, status) = match std::env::var("EDITOR_OPEN") {
            Ok(path) if !path.is_empty() => match std::fs::read_to_string(&path) {
                Ok(text) => {
                    from_sample = false;
                    (text, path.clone(), format!("Abierto: {path}"))
                }
                Err(error) => (
                    SAMPLE.to_string(),
                    path,
                    format!("No pude abrir el archivo ({error}); cargué el ejemplo"),
                ),
            },
            _ => (
                SAMPLE.to_string(),
                "ejemplo.rs".to_string(),
                "Documento de ejemplo (sin guardar)".to_string(),
            ),
        };
        let mut controller = TextEditingController::with_text(initial);
        let _ = controller.set_cursor(0);
        Self {
            controller,
            fonts,
            family: FontFamily::default(),
            font_size: 16.0,
            wrap: false,
            scroll_line: 0,
            scroll_x: 0.0,
            filename,
            search: String::new(),
            status,
            dirty: from_sample,
            geometry: None,
            line_starts: Vec::new(),
            line_height: 20.0,
            visible_lines: 20,
            canvas_w: 760.0,
            canvas_h: 420.0,
            gutter_w: 48.0,
            drag_anchor: None,
        }
    }

    fn style(&self) -> TextStyle {
        TextStyle::new(self.font_size)
    }

    /// (start, end-excluding-newline) per logical line.
    fn scan_lines(&self) -> Vec<(usize, usize)> {
        scan_lines(self.controller.text())
    }

    fn ensure_cursor_visible(&mut self) {
        let starts: Vec<usize> = self.scan_lines().iter().map(|&(s, _)| s).collect();
        let cursor = self.controller.cursor();
        let mut line = 0usize;
        for (index, &start) in starts.iter().enumerate() {
            if start <= cursor {
                line = index;
            }
        }
        if line < self.scroll_line {
            self.scroll_line = line;
        } else if line >= self.scroll_line + self.visible_lines.max(1) {
            self.scroll_line = line - self.visible_lines.max(1) + 1;
        }
        self.line_starts = starts;
        // Horizontal: keep the cursor inside the viewport.
        if let Some(geometry) = &self.geometry {
            let (x, _) = geometry.cursor_position(cursor);
            let view_w = (self.canvas_w - self.gutter_w).max(1.0);
            if x < self.scroll_x {
                self.scroll_x = x;
            } else if x >= self.scroll_x + view_w {
                self.scroll_x = x - view_w + 1.0;
            }
        }
    }
}

/// (start, end-excluding-newline-and-CR) per logical line.
fn scan_lines(text: &str) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            let mut end = index;
            if end > start && text.as_bytes()[end - 1] == b'\r' {
                end -= 1;
            }
            lines.push((start, end));
            start = index + 1;
        }
    }
    lines.push((start, text.len()));
    lines
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "fn" | "let" | "mut" | "if" | "else" | "for" | "while" | "loop" | "return" | "pub"
            | "struct" | "enum" | "impl" | "trait" | "use" | "mod" | "const" | "static" | "type"
            | "where" | "match" | "break" | "continue" | "in" | "move" | "ref" | "unsafe"
            | "async" | "await" | "dyn" | "crate" | "self" | "Self" | "super" | "as"
    )
}

/// Splits one logical line into (byte range relative to the
/// line, role) syntax spans.
fn tokenize(line: &str) -> Vec<(usize, usize, Role)> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    let push = |spans: &mut Vec<(usize, usize, Role)>, from: usize, to: usize, role: Role| {
        if to > from {
            spans.push((from, to, role));
        }
    };
    while i < bytes.len() {
        let b = bytes[i];
        if line[i..].starts_with("//") {
            push(&mut spans, i, line.len(), Role::Comment);
            break;
        }
        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            push(&mut spans, start, i.min(line.len()), Role::Str);
            continue;
        }
        if b == b'/' && line[i..].starts_with("/*") {
            let start = i;
            i += 2;
            while i + 1 < bytes.len() && &line[i..i + 2] != "*/" {
                i += 1;
            }
            i = (i + 2).min(line.len());
            push(&mut spans, start, i, Role::Comment);
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.') {
                i += 1;
            }
            push(&mut spans, start, i, Role::Number);
            continue;
        }
        if b == b'_' || (b as char).is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len()
                && (bytes[i] == b'_' || (bytes[i] as char).is_ascii_alphanumeric())
            {
                i += 1;
            }
            let word = &line[start..i];
            push(
                &mut spans,
                start,
                i,
                if is_keyword(word) {
                    Role::Keyword
                } else {
                    Role::Plain
                },
            );
            continue;
        }
        // Single scalar (UTF-8 safe advance).
        let next = line[i..].char_indices().nth(1).map(|(j, _)| i + j).unwrap_or(line.len());
        push(&mut spans, i, next, Role::Plain);
        i = next;
    }
    spans
}

struct PaintLine {
    number: Option<usize>,
    /// Visual-line layout (density 1: physical == logical px).
    layout: LayoutResult,
    /// Byte range of this visual segment in the document.
    seg_start: usize,
    seg_end: usize,
    /// Syntax spans relative to the logical line, with the
    /// logical line's byte start.
    spans: Vec<(usize, usize, Role)>,
    logical_start: usize,
    /// Text of this visual segment and its byte offset
    /// within the logical line.
    seg_text: String,
    seg_rel_start: usize,
}

struct EditorPaint {
    lines: Vec<PaintLine>,
    width: usize,
    height: usize,
    gutter_w: f32,
    scroll_x: f32,
    palette: Palette,
    style: TextStyle,
    family: FontFamily,
    selection_rects: Vec<(f32, f32, f32, f32)>,
    caret: Option<(f32, f32)>,
    current_line_y: Option<f32>,
    number_widths: Vec<f32>,
}

impl CustomPaint for EditorPaint {
    fn measure(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn paint(&self, canvas: &mut dyn PaintSink) {
        let p = &self.palette;
        let w = self.width as f32;
        let h = self.height as f32;
        canvas.draw_rect(Rect::new(0.0, 0.0, w, h), &Paint::solid(p.bg));
        canvas.draw_rect(
            Rect::new(0.0, 0.0, self.gutter_w, h),
            &Paint::solid(p.gutter_bg),
        );
        if let Some(y) = self.current_line_y {
            canvas.draw_rect(
                Rect::new(
                    self.gutter_w,
                    y,
                    (w - self.gutter_w).max(0.0),
                    self.style.size * 1.3,
                ),
                &Paint::solid(p.current_line),
            );
        }
        for &(x, y, rw, rh) in &self.selection_rects {
            let mut paint = Paint::solid(p.selection);
            paint.opacity = 120;
            canvas.draw_rect(
                Rect::new(self.gutter_w + x - self.scroll_x, y, rw, rh),
                &paint,
            );
        }
        let line_height = self.style.size * 1.3;
        for (index, line) in self.lines.iter().enumerate() {
            let y = index as f32 * line_height;
            if let Some(number) = line.number {
                let label = number.to_string();
                let nw = self
                    .number_widths
                    .get(index)
                    .copied()
                    .unwrap_or(label.len() as f32 * 8.0);
                canvas.draw_text(
                    &label,
                    Point::new(self.gutter_w - nw - 8.0, y),
                    &self.style,
                    &self.family,
                    p.comment,
                );
            }
            for &(from, to, role) in &line.spans {
                let abs_from = line.logical_start + from;
                let abs_to = line.logical_start + to;
                let seg_from = abs_from.max(line.seg_start);
                let seg_to = abs_to.min(line.seg_end);
                if seg_to <= seg_from {
                    continue;
                }
                let glyph_x = |byte: usize| -> f32 {
                    let rel = byte - line.logical_start;
                    line.layout
                        .lines
                        .first()
                        .and_then(|l| {
                            l.glyphs
                                .iter()
                                .find(|g| g.byte_index == rel)
                                .map(|g| g.x)
                        })
                        .unwrap_or_else(|| {
                            if rel >= line.layout.width as usize {
                                line.layout.width
                            } else {
                                0.0
                            }
                        })
                };
                let rel_from = (seg_from - line.logical_start).saturating_sub(line.seg_rel_start);
                let rel_to = (seg_to - line.logical_start).saturating_sub(line.seg_rel_start);
                let text = line
                    .seg_text
                    .get(rel_from..rel_to.min(line.seg_text.len()))
                    .unwrap_or_default()
                    .to_string();
                if text.is_empty() {
                    continue;
                }
                let color = match role {
                    Role::Plain => p.plain,
                    Role::Keyword => p.keyword,
                    Role::Str => p.string,
                    Role::Number => p.number,
                    Role::Comment => p.comment,
                };
                canvas.draw_text(
                    &text,
                    Point::new(self.gutter_w + glyph_x(seg_from) - self.scroll_x, y),
                    &self.style,
                    &self.family,
                    color,
                );
            }
        }
        if let Some((x, y)) = self.caret {
            canvas.draw_rect(
                Rect::new(self.gutter_w + x - self.scroll_x, y, 2.0, line_height),
                &Paint::solid(p.caret),
            );
        }
    }
}

fn apply_edit(state: &mut EditorState, event: &EditEvent) -> bool {
    let changed = match event {
        EditEvent::Text(text) => {
            let cleaned: String = text.chars().filter(|c| *c != '\0').collect();
            state.controller.insert_text(&cleaned)
        }
        EditEvent::Command(command) => match command {
            EditCommand::Backspace => state.controller.delete_backward(),
            EditCommand::Delete => state.controller.delete_forward(),
            EditCommand::InsertNewline => state.controller.insert_newline(),
            EditCommand::MoveLeft => state.controller.move_left(),
            EditCommand::MoveRight => state.controller.move_right(),
            EditCommand::MoveStart => state.controller.move_start(),
            EditCommand::MoveEnd => state.controller.move_end(),
            EditCommand::MoveUp => state.controller.move_up(),
            EditCommand::MoveDown => state.controller.move_down(),
            EditCommand::SelectAll => state.controller.select_all(),
            EditCommand::ExtendSelectionLeft => state.controller.extend_selection_left(),
            EditCommand::ExtendSelectionRight => state.controller.extend_selection_right(),
            EditCommand::ExtendSelectionStart => state.controller.extend_selection_start(),
            EditCommand::ExtendSelectionEnd => state.controller.extend_selection_end(),
            EditCommand::ExtendSelectionUp => state.controller.extend_selection_up(),
            EditCommand::ExtendSelectionDown => state.controller.extend_selection_down(),
        },
        EditEvent::ImeCommit {
            text,
            new_cursor_position,
        } => state.controller.commit_text(text, *new_cursor_position),
        EditEvent::ImeSetComposing {
            text,
            new_cursor_position,
        } => state.controller.set_composing_text(text, *new_cursor_position),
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
    if changed {
        state.dirty = true;
        state.ensure_cursor_visible();
    }
    changed
}

fn find_next(state: &mut EditorState, backwards: bool) {
    let text = state.controller.text().to_string();
    let query = state.search.clone();
    if query.is_empty() {
        state.status = "Escribe algo en Buscar".to_string();
        return;
    }
    let cursor = state.controller.cursor();
    let anchor = state.controller.selection().anchor();
    let from = if backwards {
        anchor.min(cursor)
    } else {
        state.controller.selection().end()
    };
    let found = if backwards {
        if from == 0 {
            text.rfind(&query)
        } else {
            text[..from].rfind(&query)
        }
        .or_else(|| text.rfind(&query))
    } else {
        text[from..]
            .find(&query)
            .map(|i| from + i)
            .or_else(|| text.find(&query))
    };
    match found {
        Some(start) => {
            let end = start + query.len();
            let _ = state.controller.set_selection(start, end);
            state.ensure_cursor_visible();
            let before = text[..start].matches(&query).count();
            state.status = format!("Coincidencia {} para «{query}»", before + 1);
        }
        None => {
            state.status = format!("Sin coincidencias para «{query}»");
        }
    }
}

pub(crate) struct App {
    dark: bool,
    mode_note: u32,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            dark: false,
            mode_note: 0,
        }
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!(
            "title = Editor de Código Kairux\ntheme = light\nfont = roboto\n",
            include_str!("../../desktop/window.rc"),
        )
        .parse()
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let mut store = kairux::widgets::StateStore::default();
        let mut ctx = BuildContext::new(&mut store);
        self.build_with_context(theme, &mut ctx)
    }

    fn build_with_context(
        &self,
        theme: &MaterialTheme,
        ctx: &mut BuildContext,
    ) -> View {
        let _ = self.mode_note;
        let chosen = if self.dark {
            MaterialTheme::dark()
        } else {
            theme.clone()
        };
        let dims = ctx.diagnostics();
        let canvas_w = (dims.logical_width as f32 - 24.0).max(200.0);
        let canvas_h = (dims.logical_height as f32 - 300.0).max(180.0);
        let editor_key = WidgetKey::new("editor-codigo", "editor");
        let filename_key = WidgetKey::new("editor-codigo", "archivo");
        let search_key = WidgetKey::new("editor-codigo", "buscar");

        // Sync filename/search shadows, then build the
        // paint snapshot in a scope that ends the mutable
        // state borrow before widget construction resumes.
        let (paint, status_line, wrap_label, font_label, filename_init, search_init) = {
            let filename_now = ctx
                .peek_state::<TextFieldState>(&filename_key)
                .map(|s| s.controller().text().to_string());
            let search_now = ctx
                .peek_state::<TextFieldState>(&search_key)
                .map(|s| s.controller().text().to_string());
            let state = ctx.state::<EditorState>(&editor_key, EditorState::new);
            if let Some(name) = filename_now {
                state.filename = name;
            }
            if let Some(query) = search_now {
                state.search = query;
            }
            state.canvas_w = canvas_w;
            state.canvas_h = canvas_h;
            let (paint, status) = build_paint(state, self.dark);
            let wrap_label = if state.wrap { "Wrap: Sí" } else { "Wrap: No" }.to_string();
            let font_label = format!("Fuente: {} pt", state.font_size as i32);
            (
                paint,
                status,
                wrap_label,
                font_label,
                state.filename.clone(),
                state.search.clone(),
            )
        };
        ctx.register_focus(&editor_key, true, Some(CANVAS_ID));
        let text_key = editor_key.clone();
        ctx.bind_text(text_key, |state: &mut EditorState, event: &EditEvent| {
            apply_edit(state, event)
        });
        ctx.bind_text_snapshot(editor_key.clone(), |state: &EditorState| {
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
                multiline: true,
            })
        });
        let pointer_key = editor_key.clone();
        ctx.bind_pointer(
            CANVAS_ID,
            pointer_key,
            move |state: &mut EditorState, sample| {
                use kairux::widgets::PointerPhase;
                let Some(geometry) = state.geometry.clone() else {
                    return false;
                };
                let local_x = sample.x as f32 - sample.rect.0 as f32 - state.gutter_w
                    + state.scroll_x;
                let local_y = sample.y as f32 - sample.rect.1 as f32;
                let offset = geometry.offset_at(local_x, local_y);
                let mut changed = false;
                match sample.phase {
                    PointerPhase::Down => {
                        state.drag_anchor = Some(offset);
                        changed = state.controller.set_cursor(offset).unwrap_or(false);
                    }
                    PointerPhase::Move => {
                        if let Some(anchor) = state.drag_anchor {
                            changed = state
                                .controller
                                .set_selection(anchor, offset)
                                .unwrap_or(false);
                        } else {
                            changed = state.controller.set_cursor(offset).unwrap_or(false);
                        }
                    }
                    PointerPhase::Up => {
                        state.drag_anchor = None;
                    }
                    PointerPhase::Cancel => {
                        state.drag_anchor = None;
                    }
                    // Hover enter/leave carry no canvas action.
                    PointerPhase::Enter | PointerPhase::Leave => {}
                }
                if changed {
                    state.ensure_cursor_visible();
                }
                changed
            },
        );
        for (id, action) in [
            (OPEN_ID, 0u8),
            (SAVE_ID, 1u8),
            (NEW_ID, 2u8),
            (FIND_PREV_ID, 3u8),
            (FIND_NEXT_ID, 4u8),
            (WRAP_ID, 5u8),
            (FONT_ID, 6u8),
            (SCROLL_UP_ID, 7u8),
            (SCROLL_DOWN_ID, 8u8),
        ] {
            let key = editor_key.clone();
            ctx.bind_button(id, key, move |state: &mut EditorState| {
                match action {
                    0 => match std::fs::read_to_string(&state.filename) {
                        Ok(text) => {
                            state.controller.set_text(text);
                            state.controller.set_cursor(0).ok();
                            state.scroll_line = 0;
                            state.scroll_x = 0.0;
                            state.dirty = false;
                            state.status = format!("Abierto: {}", state.filename);
                            true
                        }
                        Err(error) => {
                            state.status = format!("No pude abrir: {error}");
                            true
                        }
                    },
                    1 => match std::fs::write(&state.filename, state.controller.text()) {
                        Ok(()) => {
                            state.dirty = false;
                            state.status = format!("Guardado: {}", state.filename);
                            true
                        }
                        Err(error) => {
                            state.status = format!("No pude guardar: {error}");
                            true
                        }
                    },
                    2 => {
                        state.controller.clear();
                        state.scroll_line = 0;
                        state.scroll_x = 0.0;
                        state.dirty = false;
                        state.status = "Documento nuevo".to_string();
                        true
                    }
                    3 => {
                        find_next(state, true);
                        true
                    }
                    4 => {
                        find_next(state, false);
                        true
                    }
                    5 => {
                        state.wrap = !state.wrap;
                        state.status = format!(
                            "Word wrap: {}",
                            if state.wrap { "activado" } else { "desactivado" }
                        );
                        true
                    }
                    6 => {
                        state.font_size = match state.font_size as i32 {
                            13 => 16.0,
                            16 => 19.0,
                            19 => 22.0,
                            _ => 13.0,
                        };
                        state.status = format!("Fuente: {} pt", state.font_size as i32);
                        true
                    }
                    7 => {
                        state.scroll_line = state.scroll_line.saturating_sub(3);
                        true
                    }
                    _ => {
                        state.scroll_line += 3;
                        true
                    }
                }
            });
        }

        let filename_field = TextField::new(filename_key.clone(), FILENAME_FIELD_ID)
            .initial(filename_init)
            .placeholder("ruta/archivo.rs")
            .build(ctx);
        let search_field = TextField::new(search_key.clone(), SEARCH_FIELD_ID)
            .initial(search_init)
            .placeholder("Buscar…")
            .build(ctx);

        let body = Column::new()
            .spacing(6)
            .padding(12)
            .child(
                Row::new()
                    .spacing(6)
                    .child(filename_field)
                    .child(theme.filled_tonal_button(OPEN_ID, "Abrir"))
                    .child(theme.filled_tonal_button(SAVE_ID, "Guardar"))
                    .child(theme.filled_tonal_button(NEW_ID, "Nuevo"))
                    .build(),
            )
            .child(
                Row::new()
                    .spacing(6)
                    .child(search_field)
                    .child(theme.filled_tonal_button(FIND_PREV_ID, "<<"))
                    .child(theme.filled_tonal_button(FIND_NEXT_ID, ">>"))
                    .child(theme.filled_tonal_button(WRAP_ID, wrap_label))
                    .child(theme.filled_tonal_button(FONT_ID, font_label))
                    .build(),
            )
            .child(
                Row::new()
                    .spacing(6)
                    .child(theme.filled_tonal_button(SCROLL_UP_ID, "Subir"))
                    .child(theme.filled_tonal_button(SCROLL_DOWN_ID, "Bajar"))
                    .child(theme.filled_tonal_button(THEME_ID, "Tema"))
                    .build(),
            )
            .child(kairux::button(
                CANVAS_ID,
                Custom::from_paint(paint).build(),
            ))
            .child(chosen.text(status_line))
            .build();

        MaterialApp::new(&chosen).build(|theme| {
            Scaffold::new(body).app_bar(theme.styled_text(
                "Editor de Código",
                theme.typography.title,
                theme.colors.on_surface,
            ))
        })
    }

    fn on_click(&mut self, id: ButtonId) {
        if id == THEME_ID {
            self.dark = !self.dark;
        }
    }
}

fn build_paint(state: &mut EditorState, dark: bool) -> (EditorPaint, String) {
    let text = state.controller.text().to_string();
    let lines = scan_lines(&text);
    state.line_starts = lines.iter().map(|&(s, _)| s).collect();
    let style = state.style();
    // Line height from a probe layout (density 1).
    let probe_config = LayoutConfig::new().wrap(TextWrap::None).density(1.0);
    let line_height = state
        .fonts
        .layout(&state.family, "Ag", &style, &probe_config)
        .map(|m| m.layout.line_height)
        .unwrap_or(style.size * 1.3)
        .max(1.0);
    state.line_height = line_height;
    let digits = lines.len().to_string().len().max(1);
    let number_w = state
        .fonts
        .layout(
            &state.family,
            &"8".repeat(digits),
            &style,
            &probe_config,
        )
        .map(|m| m.layout.width)
        .unwrap_or(digits as f32 * 9.0);
    state.gutter_w = number_w + 16.0;
    let visible = ((state.canvas_h / line_height).ceil() as usize).max(1);
    state.visible_lines = visible;
    state.ensure_cursor_visible();

    let text_w = (state.canvas_w - state.gutter_w).max(40.0);
    let mut paint_lines: Vec<PaintLine> = Vec::new();
    let mut geometries: Vec<kairux::editing::TextGeometry> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut number_widths: Vec<f32> = Vec::new();
    let first = state.scroll_line.min(lines.len().saturating_sub(1));
    let last = (first + visible).min(lines.len());
    for (logical_index, &(ls, le)) in lines.iter().enumerate().skip(first).take(last - first) {
        let line_text = &text[ls..le];
        let config = if state.wrap {
            LayoutConfig::new()
                .wrap(TextWrap::Word)
                .density(1.0)
                .max_width(text_w + state.scroll_x)
        } else {
            probe_config
        };
        let layout = match state.fonts.layout(&state.family, line_text, &style, &config) {
            Ok(m) => m.layout,
            Err(_) => std::sync::Arc::new(LayoutResult {
                lines: Vec::new(),
                width: 0.0,
                height: line_height,
                ascender: 0.0,
                descender: 0.0,
                line_height,
                font_size: style.size,
                density: 1.0,
            }),
        };
        let spans = tokenize(line_text);
        let visual_count = layout.lines.len().max(1);
        for (v, visual) in layout.lines.iter().enumerate() {
            let seg_start = visual
                .glyphs
                .first()
                .map(|g| ls + g.byte_index)
                .unwrap_or(ls);
            let seg_end = visual
                .glyphs
                .last()
                .map(|g| ls + g.byte_index + g.character.len_utf8())
                .unwrap_or(ls);
            let single = LayoutResult {
                lines: vec![visual.clone()],
                ..(*layout).clone()
            };
            geometries.push(geometry_from_layout(&single));
            starts.push(seg_start);
            number_widths.push(number_w);
            let seg_rel_start = seg_start - ls;
            let seg_end_rel = seg_end - ls;
            paint_lines.push(PaintLine {
                number: if v == 0 {
                    Some(logical_index + 1)
                } else {
                    None
                },
                layout: single,
                seg_start,
                seg_end,
                spans: spans.clone(),
                logical_start: ls,
                seg_text: line_text[seg_rel_start..seg_end_rel.min(line_text.len())].to_string(),
                seg_rel_start,
            });
        }
        if visual_count == 0 {
            geometries.push(kairux::editing::TextGeometry::empty());
            starts.push(ls);
            number_widths.push(number_w);
            paint_lines.push(PaintLine {
                number: Some(logical_index + 1),
                layout: LayoutResult {
                    lines: Vec::new(),
                    width: 0.0,
                    height: line_height,
                    ascender: 0.0,
                    descender: 0.0,
                    line_height,
                    font_size: style.size,
                    density: 1.0,
                },
                seg_start: ls,
                seg_end: le,
                spans: Vec::new(),
                logical_start: ls,
                seg_text: String::new(),
                seg_rel_start: 0,
            });
        }
    }
    let geometry = MultilineTextGeometry::new(
        geometries,
        starts.clone(),
        line_height,
        text_w + state.scroll_x,
    );
    let sel = state.controller.selection();
    let selection_rects = geometry.selection_rects(sel.start(), sel.end());
    let cursor_byte = state.controller.cursor();
    let (cx, cy) = geometry.cursor_position(cursor_byte);
    let caret_visible = cy >= 0.0 && cy < state.canvas_h;
    state.geometry = Some(geometry);
    let paint = EditorPaint {
        lines: paint_lines,
        width: state.canvas_w as usize,
        height: state.canvas_h as usize,
        gutter_w: state.gutter_w,
        scroll_x: state.scroll_x,
        palette: palette(dark),
        style,
        family: state.family.clone(),
        selection_rects,
        caret: if caret_visible { Some((cx, cy)) } else { None },
        current_line_y: if caret_visible { Some(cy) } else { None },
        number_widths,
    };
    let total_lines = lines.len();
    let cursor_line = state
        .line_starts
        .iter()
        .rposition(|&s| s <= cursor_byte)
        .unwrap_or(0)
        + 1;
    let status = format!(
        "{} · línea {cursor_line}/{total_lines} · {}",
        if state.dirty { "sin guardar *" } else { "guardado" },
        state.status
    );
    (paint, status)
}
