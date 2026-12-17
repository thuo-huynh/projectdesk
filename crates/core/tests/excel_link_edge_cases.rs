//! Linking imported workbooks and keeping the sync status honest: cases found in review.

mod common;

use std::path::Path;

use common::{item, sample};
use projectdesk_core::{
    ColumnMapping, ImportRequest, NewProject, Project, StateChange, Store, SyncDecisions, SyncState,
    WorkItemType,
};
use umya_spreadsheet::{reader, writer, Workbook};

fn open(path: &Path) -> Workbook {
    reader::xlsx::read(path).unwrap()
}

fn save(book: &Workbook, path: &Path) {
    writer::xlsx::write(book, path).unwrap();
}

/// Writes `rows` (row 1 is the header) to the first sheet, renamed `sheet`, plus any extra sheets.
fn workbook(path: &Path, sheet: &str, rows: &[&[&str]], extra: &[(&str, &str)]) {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0).unwrap().set_name(sheet);
    let ws = book.sheet_by_name_mut(sheet).unwrap();
    for (r, row) in rows.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            if !value.is_empty() {
                ws.cell_mut((c as u32 + 1, r as u32 + 1)).set_value_string(*value);
            }
        }
    }
    for (name, a1) in extra {
        book.new_sheet(*name).unwrap();
        book.sheet_by_name_mut(name).unwrap().cell_mut((1, 1)).set_value_string(*a1);
    }
    save(&book, path);
}

/// Imports every column of `sheet` with the guessed mapping and links the file.
fn import(store: &mut Store, path: &Path, sheet: &str, key: &str) -> Project {
    let preview = store.import_preview(path, sheet, 1, &[]).unwrap();
    let mapping = preview.guessed.iter().enumerate().filter_map(|(i, f)| f.map(|field| ColumnMapping { column: i as u32 + 1, field })).collect();
    store
        .import_workbook(ImportRequest {
            path: path.to_string_lossy().into_owned(),
            sheet: sheet.into(),
            header_row: 1,
            mapping,
            project: NewProject { name: "Imported".into(), key: key.into(), ..Default::default() },
            link: true,
        })
        .unwrap()
}

fn text(book: &Workbook, sheet: &str, col: u32, row: u32) -> String {
    book.sheet_by_name(sheet).unwrap().cell((col, row)).map(|c| c.value().to_string()).unwrap_or_default()
}

#[test]
fn a_users_own_sheet_named_like_a_generated_one_is_left_alone() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("client.xlsx");
    workbook(&path, "Tasks", &[&["Title", "Due"], &["Login", "2027-01-10"]], &[("Summary", "Client's own summary")]);
    let project = import(&mut store, &path, "Tasks", "CLI");
    // Adding the Key column to the synced sheet must not shift the user's other sheets.
    assert_eq!(text(&open(&path), "Summary", 1, 1), "Client's own summary", "after linking");

    let mut book = open(&path);
    book.sheet_by_name_mut("Tasks").unwrap().cell_mut((2, 2)).set_value_string("Login and sign-up");
    save(&book, &path);
    store.apply_sync(&project.id, SyncDecisions::default()).unwrap();

    let book = open(&path);
    assert_eq!(text(&book, "Summary", 1, 1), "Client's own summary");
    assert!(book.sheet_by_name("Timeline").is_ok(), "sheets the app owns are still written");
    // A second sync leaves the user's sheet alone too, now that _meta exists.
    store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert_eq!(text(&open(&path), "Summary", 1, 1), "Client's own summary");
}

#[test]
fn a_synced_sheet_named_timeline_is_not_wiped() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("client.xlsx");
    workbook(&path, "Timeline", &[&["Title", "Due"], &["Login", "2027-01-10"], &["Payments", "2027-01-20"]], &[]);
    let project = import(&mut store, &path, "Timeline", "CLI");

    store.update_work_item(&item(&store, &project.id, "CLI-1").id, projectdesk_core::WorkItemChange::Title("Login v2".into())).unwrap();
    let plan = store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert!(plan.proposed_deletes.is_empty());
    let book = open(&path);
    assert_eq!(text(&book, "Timeline", 2, 2), "Login v2");
    assert_eq!(text(&book, "Timeline", 2, 3), "Payments");
}

#[test]
fn empty_type_and_status_cells_do_not_fail_the_first_sync_after_import() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.xlsx");
    workbook(&path, "Plan", &[&["Type", "Title", "Status"], &["", "Login", ""], &["Bug", "Crash", "Done"]], &[]);
    let project = import(&mut store, &path, "Plan", "PLN");

    let plan = store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert!(plan.errors.is_empty(), "{:?}", plan.errors);
    assert_eq!(item(&store, &project.id, "PLN-1").kind, WorkItemType::Task);
    // The app's defaults are written into the empty cells.
    let book = open(&path);
    let (type_col, status_col) = (2, 4); // Key was inserted as column A
    assert_eq!(text(&book, "Plan", type_col, 2), "Task");
    assert_eq!(text(&book, "Plan", status_col, 2), "Todo");
}

#[test]
fn rows_with_the_same_title_keep_their_own_keys() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.xlsx");
    workbook(
        &path,
        "Plan",
        &[&["Key", "Title", "Due"], &["ABC-5", "Testing", "2027-01-05"], &["ABC-2", "Testing", "2027-01-02"]],
        &[],
    );
    let project = import(&mut store, &path, "Plan", "ABC");

    let book = open(&path);
    assert_eq!(text(&book, "Plan", 1, 2), "ABC-5");
    assert_eq!(text(&book, "Plan", 1, 3), "ABC-2");
    assert_eq!(item(&store, &project.id, "ABC-5").planned_end.as_deref(), Some("2027-01-05"));
    let plan = store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert!(plan.to_app.is_empty() && plan.to_excel.is_empty() && plan.errors.is_empty(), "{plan:?}");
    assert_eq!(item(&store, &project.id, "ABC-5").planned_end.as_deref(), Some("2027-01-05"));
}

#[test]
fn depends_on_is_rewritten_with_the_new_keys_when_linking() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.xlsx");
    workbook(
        &path,
        "Plan",
        &[&["Key", "Title", "Depends on"], &["TASK-1", "Design", ""], &["TASK-2", "Build", "TASK-1"]],
        &[],
    );
    let project = import(&mut store, &path, "Plan", "MBX");

    let book = open(&path);
    assert_eq!(text(&book, "Plan", 1, 3), "MBX-2");
    assert_eq!(text(&book, "Plan", 3, 3), "MBX-1");
    let plan = store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert!(plan.errors.is_empty(), "{:?}", plan.errors);
    assert_eq!(store.dependencies(&project.id).unwrap().len(), 1);
}

#[test]
fn a_new_linked_file_after_an_import_link_syncs_its_own_sheet() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.xlsx");
    workbook(&path, "Tasks", &[&["Công việc", "Hạn"], &["Login", "2027-01-10"]], &[]);
    let project = import(&mut store, &path, "Tasks", "NEW");

    let fresh = dir.path().join("fresh.xlsx");
    let link = store.create_linked_workbook(&project.id, &fresh).unwrap();
    assert_eq!(link.sheet_name, "Work items");
    let plan = store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert!(plan.up_to_date, "{plan:?}");
}

#[test]
fn the_status_sees_app_changes_that_do_not_touch_a_work_item_row() {
    let (mut store, project_id) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("MobileBanking-ABC.xlsx");
    store.create_linked_workbook(&project_id, &path).unwrap();
    assert_eq!(store.sync_status(&project_id).unwrap().state, SyncState::Synced);

    let (a, b) = (item(&store, &project_id, "MBK-14"), item(&store, &project_id, "MBK-15"));
    let dep = store.add_dependency(&a.id, &b.id, 0).unwrap();
    assert_eq!(store.sync_status(&project_id).unwrap().state, SyncState::AppChanged, "a new dependency");
    store.apply_sync(&project_id, SyncDecisions::default()).unwrap();
    store.remove_dependency(&dep.id).unwrap();
    assert_eq!(store.sync_status(&project_id).unwrap().state, SyncState::AppChanged, "a removed dependency");
    store.apply_sync(&project_id, SyncDecisions::default()).unwrap();

    let todo = store.states(&project_id).unwrap().into_iter().find(|s| s.name == "Todo").unwrap();
    store.update_state(&todo.id, StateChange::Name("Ready".into())).unwrap();
    assert_eq!(store.sync_status(&project_id).unwrap().state, SyncState::AppChanged, "a renamed state");
}

#[test]
fn editing_depends_on_in_excel_keeps_the_lag_of_dependencies_it_keeps() {
    let (mut store, project_id) = sample();
    let (a, b, c) = (item(&store, &project_id, "MBK-14"), item(&store, &project_id, "MBK-15"), item(&store, &project_id, "MBK-1"));
    store.add_dependency(&a.id, &b.id, 3).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("MobileBanking-ABC.xlsx");
    store.create_linked_workbook(&project_id, &path).unwrap();

    let mut book = open(&path);
    let ws = book.sheet_by_name_mut("Work items").unwrap();
    let col = (1..=40).find(|c| ws.cell((*c, 1)).is_some_and(|x| x.value() == "Depends on")).unwrap();
    let (_, max) = ws.highest_column_and_row();
    let row = (2..=max).find(|r| ws.cell((1, *r)).is_some_and(|x| x.value() == b.key)).unwrap();
    let before = ws.cell((col, row)).map(|x| x.value().to_string()).unwrap_or_default();
    ws.cell_mut((col, row)).set_value_string(format!("{before}, {}", c.key).trim_start_matches(", "));
    save(&book, &path);

    let plan = store.apply_sync(&project_id, SyncDecisions::default()).unwrap();
    assert!(plan.errors.is_empty(), "{:?}", plan.errors);
    let deps = store.dependencies(&project_id).unwrap();
    let kept = deps.iter().find(|d| d.predecessor_id == a.id && d.successor_id == b.id).expect("kept");
    assert_eq!(kept.lag_days, 3);
    assert!(deps.iter().any(|d| d.predecessor_id == c.id && d.successor_id == b.id));
}

#[test]
fn a_sync_that_skipped_rows_does_not_report_synced() {
    let (mut store, project_id) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("MobileBanking-ABC.xlsx");
    store.create_linked_workbook(&project_id, &path).unwrap();
    let mut book = open(&path);
    let ws = book.sheet_by_name_mut("Work items").unwrap();
    let col = (1..=40).find(|c| ws.cell((*c, 1)).is_some_and(|x| x.value() == "Status")).unwrap();
    ws.cell_mut((col, 2)).set_value_string("Waiting for client");
    save(&book, &path);

    let plan = store.apply_sync(&project_id, SyncDecisions::default()).unwrap();
    assert_eq!(plan.errors.len(), 1);
    assert_ne!(store.sync_status(&project_id).unwrap().state, SyncState::Synced);
    let again = store.apply_sync(&project_id, SyncDecisions::default()).unwrap();
    assert_eq!(again.errors.len(), 1, "the row is still listed");
    assert_ne!(store.sync_status(&project_id).unwrap().state, SyncState::Synced);
}
