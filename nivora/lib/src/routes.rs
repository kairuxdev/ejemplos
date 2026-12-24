//! Route names, page table and the navigation between sections.

use kairux::ComponentVariant;
use kairux::prelude::*;

use super::bindings::{JournalBinding, PlanBinding};
use super::components::{action, page, paragraph};
use super::store::Store;
use super::{journal, mission, missions, plan, research, worlds};

pub const MISSIONS: &str = "/missions";
pub const MISSION: &str = "/missions/detail";
pub const PLAN: &str = "/missions/plan";
pub const WORLDS: &str = "/worlds";
pub const RESEARCH: &str = "/research";
pub const JOURNAL: &str = "/journal";

/// Sections of the top bar.
pub const SECTIONS: [(&str, &str); 4] = [
    ("Missions", MISSIONS),
    ("Worlds", WORLDS),
    ("Research", RESEARCH),
    ("Journal", JOURNAL),
];

pub fn pages() -> Vec<GetPage> {
    vec![
        GetPage::new(MISSIONS, missions::page),
        GetPage::new(MISSION, mission::page),
        GetPage::new(PLAN, plan::page).binding(PlanBinding),
        GetPage::new(WORLDS, worlds::page),
        GetPage::new(RESEARCH, research::page),
        GetPage::new(JOURNAL, journal::page).binding(JournalBinding),
    ]
}

pub fn not_found(ctx: &mut BuildContext, get: &Get) -> View {
    let home = get.clone();
    let content = ui!(ctx; Column {
        spacing: 14
        paragraph(format!("There is no page at {}.", get.current_route())) {}
        action(ctx, "home", "Back to missions", ComponentVariant::Primary, true, move || {
            home.off_named(MISSIONS)
        }) {}
    });
    page(ctx, get, content)
}

/// Goes to a section and leaves the pages opened over the last one.
/// The current section only returns to the top.
pub fn open_section(store: &Store, get: &Get, route: &str) {
    store.scroll.scroll_to_start();
    while get.can_back() {
        get.back();
    }
    if get.current_route() != route {
        get.off_named(route);
    }
}

/// Opens a page over the current one.
pub fn push(store: &Store, get: &Get, route: &str) {
    store.scroll.scroll_to_start();
    get.to_named(route);
}

pub fn open_mission(store: &Store, get: &Get, id: u32) {
    store.open_mission.set(Some(id));
    push(store, get, MISSION);
}

pub fn back(store: &Store, get: &Get) {
    store.scroll.scroll_to_start();
    get.back();
}
