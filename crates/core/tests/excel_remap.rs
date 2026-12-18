//! SPEC 6.4: when the synced sheet or its Key/Title column is renamed or removed, the PM maps the
//! columns again and sync carries on with the same baseline.

mod common;

use std::path::{Path, PathBuf};

use common::{item, sample};
use projectdesk_core::{ColumnMapping, Field, Store, SyncDecisions};
use umya_spreadsheet::{reader, writer};

fn linked() -> (Store, String, PathBuf, tempfile::TempDir) {
    let (mut store, project_id) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("MobileBanking-ABC.xlsx");
    store.create_linked_workbook(&project_id, &path).unwrap();
    (store, project_id, path, dir)
}

fn rename_header(path: &Path, from: &str, to: &str) {
    let mut book = reader::xlsx::read(path).unwrap();
    let ws = book.sheet_by_name_mut("Work items").unwrap();
    let col = (1..=40).find(|c| ws.cell((*c, 1)).is_some_and(|x| x.value() == from)).unwrap();
    ws.cell_mut((col, 1)).set_value_string(to);
    writer::xlsx::write(&book, path).unwrap();
}

#[test]
fn a_complete_mapping_needs_nothing() {
    let (store, project_id, _path, _dir) = linked();
    let cols = store.linked_columns(&project_id, None).unwrap();
    assert_eq!(cols.sheet, "Work items");
    assert!(cols.missing.is_empty());
    assert_eq!(cols.mapped[2], Some(Field::Title));
}

#[test]
fn a_renamed_title_column_is_mapped_again_and_sync_carries_on() {
    let (mut store, project_id, path, _dir) = linked();
    rename_header(&path, "Title", "Task name");
    assert!(store.sync_preview(&project_id).unwrap_err().to_string().contains("Title column is missing"));

    let cols = store.linked_columns(&project_id, None).unwrap();
    assert_eq!(cols.missing, [Field::Title]);
    let title = cols.headers.iter().position(|h| h == "Task name").unwrap() as u32 + 1;
    let mapping: Vec<ColumnMapping> = cols
        .mapped
        .iter()
        .enumerate()
        .filter_map(|(i, f)| f.map(|field| ColumnMapping { column: i as u32 + 1, field }))
        .chain([ColumnMapping { column: title, field: Field::Title }])
        .collect();
    store.remap_columns(&project_id, "Work items", &mapping).unwrap();

    let plan = store.sync_preview(&project_id).unwrap();
    assert!(plan.up_to_date, "same baseline, nothing changed: {plan:?}");
    // Edits in the renamed column still sync.
    let mut book = reader::xlsx::read(&path).unwrap();
    let ws = book.sheet_by_name_mut("Work items").unwrap();
    let row = (2..=40).find(|r| ws.cell((1, *r)).is_some_and(|x| x.value() == "MBK-5")).unwrap();
    ws.cell_mut((title, row)).set_value_string("Internal transfer API (v2)");
    writer::xlsx::write(&book, &path).unwrap();
    store.apply_sync(&project_id, SyncDecisions::default()).unwrap();
    assert_eq!(item(&store, &project_id, "MBK-5").title, "Internal transfer API (v2)");
}

#[test]
fn a_renamed_sheet_is_picked_again() {
    let (mut store, project_id, path, _dir) = linked();
    let mut book = reader::xlsx::read(&path).unwrap();
    book.sheet_by_name_mut("Work items").unwrap().set_name("Tasks");
    writer::xlsx::write(&book, &path).unwrap();

    let cols = store.linked_columns(&project_id, None).unwrap();
    assert_eq!(cols.sheet, "Tasks", "falls back to the first sheet of the user's");
    assert!(cols.sheets.contains(&"Tasks".to_string()));
    let mapping: Vec<ColumnMapping> =
        cols.mapped.iter().enumerate().filter_map(|(i, f)| f.map(|field| ColumnMapping { column: i as u32 + 1, field })).collect();
    let link = store.remap_columns(&project_id, "Tasks", &mapping).unwrap();
    assert_eq!(link.sheet_name, "Tasks");
    assert!(store.sync_preview(&project_id).unwrap().up_to_date);
}

#[test]
fn a_mapping_without_key_or_title_is_refused() {
    let (mut store, project_id, _path, _dir) = linked();
    let err = store.remap_columns(&project_id, "Work items", &[ColumnMapping { column: 3, field: Field::Title }]).unwrap_err();
    assert!(err.to_string().contains("Key"), "{err}");
}

#[test]
fn another_sheet_lists_its_own_headers() {
    let (store, project_id, path, _dir) = linked();
    let mut book = reader::xlsx::read(&path).unwrap();
    let ws = book.new_sheet("Copy").unwrap();
    ws.cell_mut((1, 1)).set_value_string("ID");
    ws.cell_mut((2, 1)).set_value_string("Name");
    writer::xlsx::write(&book, &path).unwrap();

    let cols = store.linked_columns(&project_id, Some("Copy".into())).unwrap();
    assert_eq!(cols.sheet, "Copy");
    assert_eq!(cols.headers, ["ID", "Name"]);
}

#[test]
fn a_column_set_to_ignore_stays_ignored() {
    let (mut store, project_id, _path, _dir) = linked();
    let cols = store.linked_columns(&project_id, None).unwrap();
    let mapping: Vec<ColumnMapping> = cols
        .mapped
        .iter()
        .enumerate()
        .filter_map(|(i, f)| f.filter(|f| *f != Field::Status).map(|field| ColumnMapping { column: i as u32 + 1, field }))
        .collect();
    store.remap_columns(&project_id, "Work items", &mapping).unwrap();
    let cols = store.linked_columns(&project_id, None).unwrap();
    assert!(!cols.mapped.contains(&Some(Field::Status)), "{:?}", cols.mapped);
}
