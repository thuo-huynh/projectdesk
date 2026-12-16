//! Thin Tauri shell. Commands only translate between the webview and `projectdesk_core`;
//! no domain logic lives here (docs/adr/0002).

use std::sync::Mutex;

use projectdesk_core::{ProjectSummary, Store};
use tauri::{Manager, State};

struct AppState {
    store: Mutex<Store>,
}

type CommandResult<T> = Result<T, String>;

#[tauri::command]
fn list_projects(state: State<'_, AppState>) -> CommandResult<Vec<ProjectSummary>> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.projects().map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let mut store = Store::open(dir.join("projectdesk.db"))?;
            store.seed_sample_if_empty()?;
            app.manage(AppState { store: Mutex::new(store) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![list_projects])
        .run(tauri::generate_context!())
        .expect("error while running ProjectDesk");
}
