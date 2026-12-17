//! Thin Tauri shell. Each command locks the store, calls one `projectdesk_core` function and maps
//! the error to a string; no domain logic lives here (docs/adr/0002).

use std::sync::Mutex;

use projectdesk_core::*;
use tauri::{Manager, State};

struct AppState {
    store: Mutex<Store>,
}

type CommandResult<T> = std::result::Result<T, String>;

/// Hands a command argument to a `Store` method: text and lists by reference, everything else by value.
trait Pass<'a> {
    type Out;
    fn pass(&'a self) -> Self::Out;
}

impl<'a> Pass<'a> for String {
    type Out = &'a str;
    fn pass(&'a self) -> &'a str {
        self
    }
}

impl<'a, T: 'a> Pass<'a> for Vec<T> {
    type Out = &'a [T];
    fn pass(&'a self) -> &'a [T] {
        self
    }
}

macro_rules! by_value {
    ($($ty:ty),*) => {$(
        impl<'a> Pass<'a> for $ty {
            type Out = $ty;
            fn pass(&'a self) -> $ty {
                self.clone()
            }
        }
    )*};
}

by_value!(
    NewProject, ProjectChange, StateGroup, StateChange, NewMember, MemberChange, NewWorkItem, WorkItemChange,
    NewSprint, SprintChange, UnfinishedWork, BurndownUnit, SyncDecisions, ImportRequest, Option<String>,
    serde_json::Value, i64, u32, usize, bool
);

/// Declares commands that forward to one `Store` method. `ref` methods take `&Store`, `mut` take `&mut Store`.
macro_rules! commands {
    ($( $kind:ident $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $method:ident ;)*) => {
        $(
            #[tauri::command(rename_all = "camelCase")]
            fn $name(state: State<'_, AppState>, $($arg: $ty),*) -> CommandResult<$ret> {
                commands!(@call $kind state $method $($arg),*)
            }
        )*
        fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool {
            tauri::generate_handler![$($name,)* write_file]
        }
    };
    (@call ref $state:ident $method:ident $($arg:ident),*) => {{
        let store = $state.store.lock().map_err(|e| e.to_string())?;
        store.$method($(Pass::pass(&$arg)),*).map_err(|e| e.to_string())
    }};
    (@call mut $state:ident $method:ident $($arg:ident),*) => {{
        let mut store = $state.store.lock().map_err(|e| e.to_string())?;
        store.$method($(Pass::pass(&$arg)),*).map_err(|e| e.to_string())
    }};
}

commands! {
    ref list_projects() -> Vec<ProjectSummary> => project_summaries;
    ref get_project(project_id: String) -> Project => project;
    mut create_project(new: NewProject) -> Project => create_project;
    mut update_project(project_id: String, change: ProjectChange) -> Project => update_project;
    mut archive_project(project_id: String) -> () => archive_project;

    ref list_states(project_id: String) -> Vec<projectdesk_core::State> => states;
    mut create_state(project_id: String, name: String, group: StateGroup) -> projectdesk_core::State => create_state;
    mut update_state(state_id: String, change: StateChange) -> projectdesk_core::State => update_state;
    mut move_state(state_id: String, index: usize) -> Vec<projectdesk_core::State> => move_state;
    mut delete_state(state_id: String) -> () => delete_state;

    ref list_members(project_id: String) -> Vec<Member> => members;
    ref list_all_members() -> Vec<Member> => all_members;
    mut create_member(project_id: String, new: NewMember) -> Member => create_member;
    mut update_member(member_id: String, change: MemberChange) -> Member => update_member;
    mut remove_member(member_id: String) -> MemberRemoval => remove_member;
    mut add_member_to_project(project_id: String, member_id: String) -> () => add_member_to_project;
    mut remove_member_from_project(project_id: String, member_id: String) -> () => remove_member_from_project;

    ref list_work_items(project_id: String) -> Vec<WorkItem> => work_items;
    ref get_work_item_detail(item_id: String) -> WorkItemDetail => work_item_detail;
    ref list_activity(item_id: String) -> Vec<Activity> => activity;
    mut create_work_item(project_id: String, new: NewWorkItem) -> WorkItem => create_work_item;
    mut update_work_item(item_id: String, change: WorkItemChange) -> WorkItem => update_work_item;
    mut update_work_items(item_ids: Vec<String>, change: WorkItemChange) -> Vec<WorkItem> => update_work_items;
    mut delete_work_items(item_ids: Vec<String>) -> () => delete_work_items;
    mut restore_work_item(item_id: String) -> WorkItem => restore_work_item;

    ref list_dependencies(project_id: String) -> Vec<Dependency> => dependencies;
    mut add_dependency(predecessor_id: String, successor_id: String, lag_days: i64) -> Dependency => add_dependency;
    mut remove_dependency(dependency_id: String) -> () => remove_dependency;
    mut move_work_item(item_id: String, start: Option<String>, end: Option<String>) -> Vec<DateShift> => move_work_item;
    mut undo_shifts(shifts: Vec<DateShift>) -> () => undo_shifts;

    ref list_sprints(project_id: String) -> Vec<Sprint> => sprints;
    mut create_sprint(project_id: String, new: NewSprint) -> Sprint => create_sprint;
    mut update_sprint(sprint_id: String, change: SprintChange) -> Sprint => update_sprint;
    mut start_sprint(sprint_id: String) -> Sprint => start_sprint;
    mut complete_sprint(sprint_id: String, unfinished: UnfinishedWork) -> usize => complete_sprint;
    mut delete_sprint(sprint_id: String) -> () => delete_sprint;
    ref get_burndown(sprint_id: String, unit: BurndownUnit) -> Vec<BurndownDay> => burndown;
    ref get_sprint_summary(sprint_id: String) -> SprintSummary => sprint_summary;

    ref get_member_load(project_id: String, week_start: String) -> Vec<MemberLoad> => member_load;
    ref get_overview(project_id: String) -> ProjectOverview => project_overview;
    ref get_today() -> String => today_string;

    ref list_saved_views(project_id: String) -> Vec<SavedView> => saved_views;
    mut save_view(project_id: String, name: String, config: serde_json::Value) -> SavedView => save_view;
    mut delete_view(view_id: String) -> () => delete_view;

    ref get_sync_status(project_id: String) -> SyncStatus => sync_status;
    mut create_linked_workbook(project_id: String, path: String) -> SyncLink => create_linked_workbook;
    mut relink_workbook(project_id: String, path: String) -> SyncLink => relink_workbook;
    mut unlink_workbook(project_id: String) -> () => unlink_workbook;
    mut set_auto_sync(project_id: String, on: bool) -> () => set_auto_sync;
    mut sync_preview(project_id: String) -> SyncPlan => sync_preview;
    mut apply_sync(project_id: String, decisions: SyncDecisions) -> SyncPlan => apply_sync;
    ref linked_columns(project_id: String, sheet: Option<String>) -> LinkedColumns => linked_columns;
    mut remap_columns(project_id: String, sheet: String, mapping: Vec<ColumnMapping>) -> SyncLink => remap_columns;
    ref export_report(project_id: String, path: String) -> () => export_report;
    ref inspect_workbook(path: String) -> WorkbookPreview => inspect_workbook;
    ref import_preview(path: String, sheet: String, header_row: u32, mapping: Vec<ColumnMapping>) -> ImportPreview => import_preview;
    mut import_workbook(request: ImportRequest) -> Project => import_workbook;
}

/// Saves bytes the webview produced (CSV, PNG, PDF) to a path the user picked in a save dialog.
#[tauri::command]
fn write_file(path: String, bytes: Vec<u8>) -> CommandResult<()> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let mut store = Store::open(dir.join("projectdesk.db"))?;
            store.seed_sample_if_empty()?;
            store.backup_daily(dir.join("backups"), 14)?;
            store.record_all_snapshots()?;
            app.manage(AppState { store: Mutex::new(store) });
            Ok(())
        })
        .invoke_handler(handler())
        .run(tauri::generate_context!())
        .expect("error while running ProjectDesk");
}
