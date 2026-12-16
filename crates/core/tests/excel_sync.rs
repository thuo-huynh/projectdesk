//! The required Excel sync tests (SPEC 8.1). The tests edit the workbook directly, as the PM would in Excel.

mod common;

use std::path::{Path, PathBuf};

use common::{item, sample};
use projectdesk_core::{
    ChangeSource, ColumnMapping, Field, ImportRequest, NewProject, Resolution, Store, SyncDecisions, SyncState,
    WorkItemChange,
};
use umya_spreadsheet::{reader, writer, Workbook};

struct Linked {
    store: Store,
    project_id: String,
    path: PathBuf,
    _dir: tempfile::TempDir,
}

fn linked() -> Linked {
    let (mut store, project_id) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("MobileBanking-ABC.xlsx");
    store.create_linked_workbook(&project_id, &path).unwrap();
    Linked { store, project_id, path, _dir: dir }
}

fn open(path: &Path) -> Workbook {
    reader::xlsx::read(path).unwrap()
}

fn save(book: &Workbook, path: &Path) {
    writer::xlsx::write(book, path).unwrap();
}

fn column(book: &Workbook, header: &str) -> u32 {
    let sheet = book.sheet_by_name("Work items").unwrap();
    (1..=40).find(|c| sheet.cell((*c, 1)).is_some_and(|cell| cell.value() == header)).unwrap_or_else(|| panic!("no {header}"))
}

fn row_of(book: &Workbook, key: &str) -> Option<u32> {
    let sheet = book.sheet_by_name("Work items").unwrap();
    let (_, max) = sheet.highest_column_and_row();
    (2..=max).find(|r| sheet.cell((1, *r)).is_some_and(|c| c.value() == key))
}

fn cell(book: &Workbook, key: &str, header: &str) -> String {
    let row = row_of(book, key).unwrap();
    book.sheet_by_name("Work items").unwrap().cell((column(book, header), row)).map(|c| c.value().to_string()).unwrap_or_default()
}

/// Edits one cell of a work item's row, as the PM would in Excel.
fn edit(path: &Path, key: &str, header: &str, value: &str) {
    let mut book = open(path);
    let (col, row) = (column(&book, header), row_of(&book, key).unwrap());
    book.sheet_by_name_mut("Work items").unwrap().cell_mut((col, row)).set_value_string(value);
    save(&book, path);
}

fn no_decisions() -> SyncDecisions {
    SyncDecisions::default()
}

#[test]
fn a_new_linked_file_is_in_sync_and_has_every_sheet() {
    let l = linked();
    let book = open(&l.path);
    let names: Vec<String> = book.sheet_collection().iter().map(|s| s.name().to_string()).collect();
    assert_eq!(names, ["Work items", "Timeline", "Summary", "Guide", "_lists", "_meta"]);
    assert_eq!(cell(&book, "MBK-7", "Title"), "OTP not sent on first login");
    assert_eq!(cell(&book, "MBK-7", "Assignee"), "Tuấn Lê");
    assert_eq!(l.store.sync_status(&l.project_id).unwrap().state, SyncState::Synced);
}

#[test]
fn editing_a_title_in_excel_updates_the_app_and_logs_excel_sync() {
    let mut l = linked();
    edit(&l.path, "MBK-5", "Title", "Internal transfer API (v2)");
    assert_eq!(l.store.sync_status(&l.project_id).unwrap().state, SyncState::FileChanged);

    let preview = l.store.sync_preview(&l.project_id).unwrap();
    assert_eq!(preview.to_app.len(), 1);
    assert_eq!(preview.to_app[0].field, Field::Title);
    assert_eq!(item(&l.store, &l.project_id, "MBK-5").title, "Internal transfer API", "a preview changes nothing");

    l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    let api = item(&l.store, &l.project_id, "MBK-5");
    assert_eq!(api.title, "Internal transfer API (v2)");
    let log = &l.store.activity(&api.id).unwrap()[0];
    assert_eq!((log.field.as_str(), log.source), ("title", ChangeSource::ExcelSync));
    assert_eq!(l.store.sync_status(&l.project_id).unwrap().state, SyncState::Synced);
}

#[test]
fn editing_a_date_in_the_app_changes_the_cell_and_keeps_formatting_and_the_users_own_things() {
    let mut l = linked();
    // The PM's own note and own sheet.
    let mut book = open(&l.path);
    let (notes, row) = (column(&book, "Client notes"), row_of(&book, "MBK-5").unwrap());
    book.sheet_by_name_mut("Work items").unwrap().cell_mut((notes, row)).set_value_string("Call ABC on Friday");
    book.new_sheet("My notes").unwrap().cell_mut((1, 1)).set_value_string("Budget: 120 man-days");
    save(&book, &l.path);
    l.store.apply_sync(&l.project_id, no_decisions()).unwrap();

    let api = item(&l.store, &l.project_id, "MBK-5");
    l.store.update_work_item(&api.id, WorkItemChange::PlannedEnd(Some("2027-01-04".into()))).unwrap();
    assert_eq!(l.store.sync_status(&l.project_id).unwrap().state, SyncState::AppChanged);
    let plan = l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    let fields: Vec<Field> = plan.to_excel.iter().map(|c| c.field).collect();
    assert_eq!(fields, [Field::PlannedEnd]);

    let book = open(&l.path);
    let sheet = book.sheet_by_name("Work items").unwrap();
    let end = sheet.cell((column(&book, "Planned end"), row_of(&book, "MBK-5").unwrap())).unwrap();
    assert_eq!(end.value_number(), Some(46391.0), "Jan 4 2027 as an Excel date");
    assert_eq!(end.style().number_format().unwrap().format_code(), "dd-mmm-yyyy");
    assert_eq!(cell(&book, "MBK-5", "Client notes"), "Call ABC on Friday");
    assert_eq!(book.sheet_by_name("My notes").unwrap().cell((1, 1)).unwrap().value(), "Budget: 120 man-days");
}

#[test]
fn the_same_cell_edited_on_both_sides_is_a_conflict_and_keep_excel_gives_the_app_the_excel_value() {
    let mut l = linked();
    let api = item(&l.store, &l.project_id, "MBK-5");
    l.store.update_work_item(&api.id, WorkItemChange::EstimateHours(Some(70.0))).unwrap();
    edit(&l.path, "MBK-5", "Estimate (h)", "80");

    let preview = l.store.sync_preview(&l.project_id).unwrap();
    assert_eq!(preview.conflicts.len(), 1);
    let conflict = &preview.conflicts[0];
    assert_eq!((conflict.app.as_deref(), conflict.excel.as_deref(), conflict.base.as_deref()), (Some("70"), Some("80"), Some("64")));

    let mut decisions = no_decisions();
    decisions.conflicts.insert(conflict.id.clone(), Resolution::KeepExcel);
    l.store.apply_sync(&l.project_id, decisions).unwrap();
    assert_eq!(item(&l.store, &l.project_id, "MBK-5").estimate_hours, Some(80.0));
    assert_eq!(cell(&open(&l.path), "MBK-5", "Estimate (h)"), "80");
}

#[test]
fn an_unresolved_conflict_is_left_alone_until_the_pm_decides() {
    let mut l = linked();
    let api = item(&l.store, &l.project_id, "MBK-5");
    l.store.update_work_item(&api.id, WorkItemChange::EstimateHours(Some(70.0))).unwrap();
    edit(&l.path, "MBK-5", "Estimate (h)", "80");
    l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    assert_eq!(item(&l.store, &l.project_id, "MBK-5").estimate_hours, Some(70.0));
    assert_eq!(cell(&open(&l.path), "MBK-5", "Estimate (h)"), "80");
    assert_eq!(l.store.sync_preview(&l.project_id).unwrap().conflicts.len(), 1, "still a conflict");
}

#[test]
fn a_row_added_in_excel_without_a_key_becomes_a_task_and_gets_its_key_written_back() {
    let mut l = linked();
    let mut book = open(&l.path);
    let (_, max) = book.sheet_by_name("Work items").unwrap().highest_column_and_row();
    let row = max + 1;
    for (header, value) in [("Type", "Bug"), ("Title", "Crash on transfer confirm"), ("Status", "Todo"), ("Assignee", "Hà Phương"), ("Estimate (h)", "6")] {
        let col = column(&book, header);
        book.sheet_by_name_mut("Work items").unwrap().cell_mut((col, row)).set_value_string(value);
    }
    save(&book, &l.path);

    let plan = l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    assert_eq!(plan.created_in_app.len(), 1);
    assert_eq!(plan.created_in_app[0].key, "MBK-21");
    let bug = item(&l.store, &l.project_id, "MBK-21");
    assert_eq!((bug.title.as_str(), bug.assignee.as_deref(), bug.estimate_hours), ("Crash on transfer confirm", Some("Hà Phương"), Some(6.0)));
    let book = open(&l.path);
    assert_eq!(book.sheet_by_name("Work items").unwrap().cell((1, row)).unwrap().value(), "MBK-21");
}

#[test]
fn a_row_deleted_in_excel_is_proposed_unticked_and_comes_back_if_left_unticked() {
    let mut l = linked();
    let mut book = open(&l.path);
    let row = row_of(&book, "MBK-12").unwrap();
    book.sheet_by_name_mut("Work items").unwrap().remove_row(row, 1);
    save(&book, &l.path);

    let preview = l.store.sync_preview(&l.project_id).unwrap();
    let proposed: Vec<&str> = preview.proposed_deletes.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(proposed, ["MBK-12"]);

    l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    assert!(l.store.work_item_by_key(&l.project_id, "MBK-12").unwrap().is_some(), "not deleted");
    assert!(row_of(&open(&l.path), "MBK-12").is_some(), "the row is back");
}

#[test]
fn a_ticked_delete_removes_the_work_item() {
    let mut l = linked();
    let mut book = open(&l.path);
    let row = row_of(&book, "MBK-12").unwrap();
    book.sheet_by_name_mut("Work items").unwrap().remove_row(row, 1);
    save(&book, &l.path);
    let decisions = SyncDecisions { delete_keys: vec!["MBK-12".into()], ..Default::default() };
    l.store.apply_sync(&l.project_id, decisions).unwrap();
    assert!(l.store.work_item_by_key(&l.project_id, "MBK-12").unwrap().is_none());
    assert!(row_of(&open(&l.path), "MBK-12").is_none());
}

#[test]
fn a_work_item_deleted_in_the_app_loses_its_row() {
    let mut l = linked();
    let id = item(&l.store, &l.project_id, "MBK-20").id;
    l.store.delete_work_items(&[id]).unwrap();
    let plan = l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    assert_eq!(plan.removed_from_excel[0].key, "MBK-20");
    assert!(row_of(&open(&l.path), "MBK-20").is_none());
}

#[test]
fn bad_rows_are_skipped_and_listed_while_other_rows_still_sync() {
    let mut l = linked();
    edit(&l.path, "MBK-5", "Status", "Waiting for client");
    edit(&l.path, "MBK-6", "Planned start", "next week");
    edit(&l.path, "MBK-2", "Depends on", "MBK-10"); // MBK-2 → MBK-3 → MBK-10 → MBK-2
    edit(&l.path, "MBK-14", "Title", "CI builds for iOS and Android");

    let plan = l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    let mut errors: Vec<(Option<String>, String)> = plan.errors.iter().map(|e| (e.key.clone(), e.message.clone())).collect();
    errors.sort();
    assert_eq!(
        errors,
        [
            (Some("MBK-2".into()), "That dependency would create a cycle".into()),
            (Some("MBK-5".into()), "Unknown status \"Waiting for client\"".into()),
            (Some("MBK-6".into()), "Planned start \"next week\" is not a date".into()),
        ]
    );
    assert_eq!(item(&l.store, &l.project_id, "MBK-14").title, "CI builds for iOS and Android");
    assert_eq!(item(&l.store, &l.project_id, "MBK-5").state, "Todo");
    assert_eq!(cell(&open(&l.path), "MBK-5", "Status"), "Waiting for client", "a skipped row is not overwritten");
}

#[test]
fn a_file_open_in_excel_is_refused_and_neither_file_nor_app_changes() {
    let mut l = linked();
    edit(&l.path, "MBK-5", "Title", "Changed in Excel");
    let before = std::fs::read(&l.path).unwrap();
    let owner = l.path.with_file_name("~$MobileBanking-ABC.xlsx");
    std::fs::write(&owner, b"owner").unwrap();

    let err = l.store.apply_sync(&l.project_id, no_decisions()).unwrap_err();
    assert_eq!(err.to_string(), "The file is open in Excel. Close the file in Excel and try again.");
    assert_eq!(std::fs::read(&l.path).unwrap(), before);
    assert_eq!(item(&l.store, &l.project_id, "MBK-5").title, "Internal transfer API");
}

#[test]
fn a_second_sync_with_no_changes_reports_synced_and_does_not_rewrite_the_file() {
    let mut l = linked();
    edit(&l.path, "MBK-5", "Title", "Changed in Excel");
    l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    let bytes = std::fs::read(&l.path).unwrap();
    let modified = std::fs::metadata(&l.path).unwrap().modified().unwrap();

    let second = l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
    assert!(second.up_to_date);
    assert_eq!(std::fs::read(&l.path).unwrap(), bytes);
    assert_eq!(std::fs::metadata(&l.path).unwrap().modified().unwrap(), modified);
}

#[test]
fn sync_backs_up_the_file_and_keeps_five_backups() {
    let mut l = linked();
    for n in 0..7 {
        edit(&l.path, "MBK-5", "Title", &format!("Title {n}"));
        let plan = l.store.apply_sync(&l.project_id, no_decisions()).unwrap();
        assert!(plan.backup_path.is_some());
    }
    let backups = std::fs::read_dir(l.path.parent().unwrap())
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".backup-"))
        .count();
    assert_eq!(backups, 5);
}

#[test]
fn a_moved_file_is_reported_and_can_be_relinked() {
    let mut l = linked();
    let moved = l.path.with_file_name("moved.xlsx");
    std::fs::rename(&l.path, &moved).unwrap();
    let status = l.store.sync_status(&l.project_id).unwrap();
    assert_eq!(status.state, SyncState::Error);
    assert!(l.store.sync_preview(&l.project_id).is_err());
    l.store.relink_workbook(&l.project_id, &moved).unwrap();
    assert_eq!(l.store.sync_status(&l.project_id).unwrap().state, SyncState::Synced);
}

#[test]
fn exporting_then_importing_into_a_new_project_gives_identical_data() {
    let l = linked();
    let mut store = l.store;
    let preview = store.import_preview(&l.path, "Work items", 1, &[]).unwrap();
    let mapping: Vec<ColumnMapping> = preview
        .guessed
        .iter()
        .enumerate()
        .filter_map(|(i, f)| f.map(|field| ColumnMapping { column: i as u32 + 1, field }))
        .collect();
    assert_eq!(mapping.len(), 15, "Key and the 14 synced columns are recognised");
    let copy = store
        .import_workbook(ImportRequest {
            path: l.path.to_string_lossy().into_owned(),
            sheet: "Work items".into(),
            header_row: 1,
            mapping,
            project: NewProject { name: "Mobile Banking copy".into(), key: "MBC".into(), ..Default::default() },
            link: false,
        })
        .unwrap();

    let rows = |project_id: &str| -> Vec<String> {
        store
            .work_items(project_id)
            .unwrap()
            .into_iter()
            .map(|i| {
                format!(
                    "{:?}",
                    (
                        (i.seq, i.kind, i.title, i.state, i.assignee, i.sprint),
                        (i.planned_start, i.planned_end, i.actual_start, i.actual_end),
                        (i.estimate_hours, i.spent_hours, i.estimate_points, i.derived_progress),
                    )
                )
            })
            .collect()
    };
    assert_eq!(rows(&copy.id), rows(&l.project_id));
    let deps = |project_id: &str| {
        let seq: std::collections::HashMap<String, i64> =
            store.work_items(project_id).unwrap().into_iter().map(|i| (i.id, i.seq)).collect();
        let mut d: Vec<(i64, i64)> =
            store.dependencies(project_id).unwrap().iter().map(|d| (seq[&d.predecessor_id], seq[&d.successor_id])).collect();
        d.sort();
        d
    };
    assert_eq!(deps(&copy.id), deps(&l.project_id));
}

#[test]
fn the_wizard_guesses_vietnamese_headers() {
    assert_eq!(Field::guess("Người phụ trách"), Some(Field::Assignee));
    assert_eq!(Field::guess("Hạn"), Some(Field::PlannedEnd));
    assert_eq!(Field::guess("  Planned   start "), Some(Field::PlannedStart));
    assert_eq!(Field::guess("Client notes"), None);
}

#[test]
fn importing_a_plain_sheet_creates_missing_statuses_and_members_and_can_link_it() {
    let (mut store, _) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plan.xlsx");
    let mut book = umya_spreadsheet::new_file();
    let sheet = book.sheet_mut(0).unwrap();
    let rows = [
        ["Công việc", "Người phụ trách", "Trạng thái", "Hạn"],
        ["Login screen", "Lan", "Đang làm", "2027-01-10"],
        ["Payment API", "Nam", "Xong", "2027-01-05"],
        ["Bad date", "Nam", "Xong", "soon"],
    ];
    for (r, row) in rows.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            sheet.cell_mut((c as u32 + 1, r as u32 + 1)).set_value_string(*value);
        }
    }
    save(&book, &path);

    let preview = store.import_preview(&path, "Sheet1", 1, &[]).unwrap();
    assert_eq!(preview.guessed, [Some(Field::Title), Some(Field::Assignee), Some(Field::Status), Some(Field::PlannedEnd)]);
    assert_eq!(preview.new_statuses, ["Xong", "Đang làm"]);
    assert_eq!(preview.errors.len(), 1);

    let mapping = preview.guessed.iter().enumerate().filter_map(|(i, f)| f.map(|field| ColumnMapping { column: i as u32 + 1, field })).collect();
    let project = store
        .import_workbook(ImportRequest {
            path: path.to_string_lossy().into_owned(),
            sheet: "Sheet1".into(),
            header_row: 1,
            mapping,
            project: NewProject { name: "Web Portal".into(), key: "WEB".into(), ..Default::default() },
            link: true,
        })
        .unwrap();
    let items = store.work_items(&project.id).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].state_group, projectdesk_core::StateGroup::Started);
    assert_eq!(items[1].state_group, projectdesk_core::StateGroup::Completed);
    let book = open(&path);
    let sheet = book.sheet_by_name("Sheet1").unwrap();
    assert_eq!(sheet.cell((1, 1)).unwrap().value(), "Key");
    assert_eq!(sheet.cell((1, 2)).unwrap().value(), "WEB-1");
    assert_eq!(sheet.cell((2, 2)).unwrap().value(), "Login screen");
    assert_eq!(store.sync_status(&project.id).unwrap().state, SyncState::Synced);

    // The linked plain sheet syncs both ways through its own headers.
    let mut book = open(&path);
    book.sheet_by_name_mut("Sheet1").unwrap().cell_mut((2, 2)).set_value_string("Login and sign-up screens");
    save(&book, &path);
    store.apply_sync(&project.id, SyncDecisions::default()).unwrap();
    assert_eq!(store.work_items(&project.id).unwrap()[0].title, "Login and sign-up screens");
}

#[test]
fn the_report_export_has_milestones_members_and_sprints() {
    let (store, project_id) = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.xlsx");
    store.export_report(&project_id, &path).unwrap();
    let book = open(&path);
    for name in ["Work items", "Timeline", "Summary", "Milestones", "Members", "Sprints"] {
        assert!(book.sheet_by_name(name).is_ok(), "{name}");
    }
    assert_eq!(book.sheet_by_name("Milestones").unwrap().cell((2, 2)).unwrap().value(), "Client design sign-off");
}
