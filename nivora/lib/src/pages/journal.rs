//! Expedition log: automatic entries and notes of the user.

use std::sync::Arc;

use kairux::ComponentVariant;
use kairux::prelude::*;
use kairux::widgets::{SearchField, TextField, TextFieldState};

use super::bindings::{JournalView, store};
use super::components::*;
use super::model::*;
use super::store::Store;

const SEARCH_FIELD: ButtonId = ButtonId(9401);
const SEARCH_CLEAR: ButtonId = ButtonId(9402);
const TITLE_FIELD: ButtonId = ButtonId(9403);
const BODY_FIELD: ButtonId = ButtonId(9404);

pub fn key(name: &str) -> WidgetKey {
    WidgetKey::new("nivora-journal", name)
}

fn text(ctx: &BuildContext, name: &str) -> String {
    ctx.peek_state::<TextFieldState>(&key(name))
        .map(|state| state.controller().text().trim().to_owned())
        .unwrap_or_default()
}

pub fn page(ctx: &mut BuildContext, get: &Get) -> View {
    let store = store(ctx);
    let state = ctx
        .service::<JournalView>()
        .unwrap_or_else(|| Arc::new(JournalView::default()));
    let writing = ctx.observe(&state.writing);
    let editor = if writing {
        editor(ctx, &store, &state)
    } else {
        let open = state.clone();
        let write = action(
            ctx,
            "write",
            "Write an entry",
            ComponentVariant::Primary,
            true,
            move || {
                open.checked.set(false);
                open.writing.set(true);
            },
        );
        ui! { Row { view(write) {} Spacer {} } }
    };
    let entries = entries(ctx, &store, &state);
    let content = ui! {
        Column {
            stretch: true
            spacing: 18
            heading("Expedition log") {}
            view(editor) {}
            view(entries) {}
        }
    };
    super::components::page(ctx, get, content)
}

fn editor(ctx: &mut BuildContext, store: &Arc<Store>, state: &Arc<JournalView>) -> View {
    let world = ctx.observe(&store.world);
    let checked = ctx.observe(&state.checked);
    let (title, body) = (text(ctx, "title"), text(ctx, "body"));
    let missing = title.is_empty();
    let title_field = TextField::new(key("title"), TITLE_FIELD)
        .themed()
        .label_text("Title")
        .control_style(field_style(Metrics::of(ctx)))
        .semantics_label("Title")
        .required(true)
        .error((checked && missing).then(|| "Give the entry a title".into()))
        .build(ctx);
    let body_field = TextField::new(key("body"), BODY_FIELD)
        .themed()
        .label_text("Note")
        .semantics_label("Note")
        .multiline(true)
        .min_lines(4)
        .build(ctx);
    let choose = store.clone();
    let worlds = world_picker(ctx, "about", world, move |world| choose.select_world(world));
    let (target, view_state) = (store.clone(), state.clone());
    let save = action(
        ctx,
        "save",
        "Save entry",
        ComponentVariant::Primary,
        true,
        move || {
            if missing {
                view_state.checked.set(true);
                return;
            }
            target.write_entry(world, title.clone(), body.clone());
            view_state.writing.set(false);
        },
    );
    let discard_state = state.clone();
    let discard = action(
        ctx,
        "discard",
        "Discard",
        ComponentVariant::Ghost,
        true,
        move || {
            discard_state.writing.set(false);
        },
    );
    panel(
        0,
        ui! {
            Column {
                stretch: true
                spacing: 14
                caption("NEW ENTRY") {}
                view(worlds) {}
                view(title_field) {}
                view(body_field) {}
                wrap([save, discard]) {}
            }
        },
    )
}

fn entries(ctx: &mut BuildContext, store: &Arc<Store>, state: &Arc<JournalView>) -> View {
    let filter = ctx.observe(&state.world);
    let query = text(ctx, "search");
    let search = SearchField::new(key("search"), SEARCH_FIELD, SEARCH_CLEAR)
        .themed_with(&theme())
        .control_style(field_style(Metrics::of(ctx)))
        .placeholder("Search the log")
        .semantics_label("Search the log")
        .build(ctx);
    let options = std::iter::once((None, "All worlds"))
        .chain(WORLDS.iter().enumerate().map(|(i, w)| (Some(i), w.name)));
    let filters: Vec<View> = options
        .map(|(option, label)| {
            let target = state.world.clone();
            let name = format!("filter-{label}");
            small_action(ctx, name, label, option == filter, move || {
                target.set(option);
            })
        })
        .collect();
    let cards: Vec<View> = ctx
        .observe(&store.journal)
        .into_iter()
        .filter(|entry| filter.is_none_or(|world| world == entry.world))
        .filter(|entry| entry.matches(&query))
        .map(|entry| card(ctx, store, entry))
        .collect();
    let empty = cards.is_empty();
    ui! {
        Column {
            stretch: true
            spacing: 14
            view(search) {}
            wrap(filters) {}
            if empty {
                paragraph("No entries to show.") {}
            } else {
                for card in cards { view(card) {} }
            }
        }
    }
}

fn card(ctx: &mut BuildContext, store: &Arc<Store>, entry: JournalEntry) -> View {
    let id = entry.id;
    let target = store.clone();
    let remove = small_action(ctx, format!("entry-{id}"), "Delete", false, move || {
        target.remove_entry(id)
    });
    let written = !entry.body.is_empty();
    panel(
        0,
        ui! {
            Column {
                stretch: true
                spacing: 8
                Row {
                    cross_alignment: CENTER
                    caption(format!("{} · {}", WORLDS[entry.world].name, format_hour(entry.hour))) {}
                    Spacer {}
                    view(remove) {}
                }
                strong(entry.title) {}
                if written {
                    paragraph(entry.body) {}
                }
            }
        },
    )
}
