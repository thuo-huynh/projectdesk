#![allow(dead_code)]

use projectdesk_core::{NewProject, Store, WorkItem};

/// The sample project as seen on Wed 2026-12-16, the day after the sample workbook's last sync.
pub fn sample() -> (Store, String) {
    let mut store = Store::open_in_memory().unwrap();
    store.set_today("2026-12-16").unwrap();
    store.seed_sample_if_empty().unwrap();
    let id = store.projects().unwrap()[0].id.clone();
    (store, id)
}

/// An empty project called Web Portal (WEB).
pub fn empty_project() -> (Store, String) {
    let mut store = Store::open_in_memory().unwrap();
    store.set_today("2026-12-16").unwrap();
    let project = store
        .create_project(NewProject { name: "Web Portal".into(), key: "WEB".into(), ..Default::default() })
        .unwrap();
    (store, project.id)
}

pub fn item(store: &Store, project_id: &str, key: &str) -> WorkItem {
    store.work_item_by_key(project_id, key).unwrap().unwrap_or_else(|| panic!("no {key}"))
}
