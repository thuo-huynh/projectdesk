//! Two-way Excel sync (SPEC section 6, docs/adr/0003): a per-field three-way merge between the app,
//! the linked workbook and the values at the last sync.

mod columns;
mod import;
mod sync;
mod values;
mod write;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use columns::Field;
pub use import::{ColumnMapping, ImportPreview, ImportRequest, SheetPreview, WorkbookPreview};

use crate::store::{invalid, now, Error, Result, Store};
use values::{app_values, Values};
use write::{new_workbook, Context};

/// A workbook just written: its bytes, the values written per work item id, and the items.
type Written = (Vec<u8>, HashMap<String, Values>, Vec<crate::domain::WorkItem>);

/// How many backups of the linked file to keep next to it.
const KEEP_BACKUPS: usize = 5;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLink {
    pub file_path: String,
    pub sheet_name: String,
    pub last_sync_at: Option<String>,
    pub auto_sync: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncState {
    NotLinked,
    Synced,
    AppChanged,
    FileChanged,
    BothChanged,
    Error,
}

/// The one line the sidebar shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub state: SyncState,
    pub link: Option<SyncLink>,
    pub message: Option<String>,
}

/// The linked sheet's headers and what each maps to, to reopen the column mapping (SPEC 6.4).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedColumns {
    /// Every sheet of the user's, to pick another when the linked one was renamed.
    pub sheets: Vec<String>,
    /// The linked sheet, or the first sheet of the user's when it is gone.
    pub sheet: String,
    pub headers: Vec<String>,
    /// The field each header maps to now, in column order.
    pub mapped: Vec<Option<Field>>,
    /// Required fields (Key, Title) no column maps to.
    pub missing: Vec<Field>,
}

/// One field that sync will change on one side.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldChange {
    pub key: String,
    pub title: String,
    pub field: Field,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// A field changed on both sides since the last sync.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// `KEY:field`, used to resolve it.
    pub id: String,
    pub key: String,
    pub title: String,
    pub field: Field,
    pub app: Option<String>,
    pub excel: Option<String>,
    pub base: Option<String>,
}

/// An Excel row that was skipped. Other rows still sync.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowError {
    pub row: u32,
    pub key: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyTitle {
    pub key: String,
    pub title: String,
}

/// What a sync will do (preview) or did (after applying).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlan {
    /// Nothing changed on either side since the last sync.
    pub up_to_date: bool,
    pub to_excel: Vec<FieldChange>,
    pub to_app: Vec<FieldChange>,
    /// Rows added in Excel without a Key: created in the app.
    pub created_in_app: Vec<KeyTitle>,
    /// Work items new in the app: appended to the sheet.
    pub added_to_excel: Vec<KeyTitle>,
    /// Rows deleted in Excel: the PM decides whether to delete the work item.
    pub proposed_deletes: Vec<KeyTitle>,
    /// Work items deleted in the app: their rows are removed from the sheet.
    pub removed_from_excel: Vec<KeyTitle>,
    pub conflicts: Vec<Conflict>,
    pub errors: Vec<RowError>,
    pub backup_path: Option<String>,
}

impl SyncPlan {
    pub fn change_count(&self) -> usize {
        self.to_excel.len()
            + self.to_app.len()
            + self.created_in_app.len()
            + self.added_to_excel.len()
            + self.removed_from_excel.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Resolution {
    KeepApp,
    KeepExcel,
}

/// The PM's answers in the preview dialog.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDecisions {
    /// Conflict id → which side wins. Unresolved conflicts stay as they are.
    #[serde(default)]
    pub conflicts: HashMap<String, Resolution>,
    /// Keys of rows deleted in Excel whose work items should be deleted too.
    #[serde(default)]
    pub delete_keys: Vec<String>,
}

pub(crate) fn file_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Excel keeps an owner file `~$name.xlsx` next to a workbook it has open.
fn check_not_open_in_excel(path: &Path) -> Result<()> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let owner = path.with_file_name(format!("~${name}"));
    let locked = owner.exists() || std::fs::OpenOptions::new().append(true).open(path).is_err();
    if locked && path.exists() {
        return invalid("The file is open in Excel. Close the file in Excel and try again.");
    }
    Ok(())
}

/// Copies the file to `<name>.backup-<timestamp>.xlsx`, keeping the newest five.
fn backup(path: &Path) -> Result<PathBuf> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("workbook");
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f");
    let target = path.with_file_name(format!("{stem}.backup-{stamp}.xlsx"));
    std::fs::copy(path, &target)?;
    let prefix = format!("{stem}.backup-");
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut backups: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".xlsx")))
        .collect();
    backups.sort();
    while backups.len() > KEEP_BACKUPS {
        std::fs::remove_file(backups.remove(0))?;
    }
    Ok(target)
}

/// Writes the workbook to a temp file beside `path`, then renames it over `path`.
fn save_atomically(book: &umya_spreadsheet::Workbook, path: &Path) -> Result<Vec<u8>> {
    let tmp = path.with_extension("projectdesk-tmp.xlsx");
    umya_spreadsheet::writer::xlsx::write(book, &tmp).map_err(|e| Error::Excel(e.to_string()))?;
    let bytes = std::fs::read(&tmp)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(bytes)
}

impl Store {
    pub fn sync_link(&self, project_id: &str) -> Result<Option<SyncLink>> {
        Ok(self
            .conn
            .query_row(
                "SELECT file_path, sheet_name, last_sync_at, auto_sync FROM sync_links WHERE project_id = ?1",
                [project_id],
                |r| Ok(SyncLink { file_path: r.get(0)?, sheet_name: r.get(1)?, last_sync_at: r.get(2)?, auto_sync: r.get(3)? }),
            )
            .optional()?)
    }

    /// Custom header names from the import wizard: normalised header → field.
    pub(crate) fn column_map(&self, project_id: &str) -> Result<HashMap<String, Option<Field>>> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT column_map FROM sync_links WHERE project_id = ?1", [project_id], |r| r.get(0))
            .optional()?;
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
    }

    fn last_file_hash(&self, project_id: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT last_file_hash FROM sync_links WHERE project_id = ?1", [project_id], |r| r.get(0))
            .optional()?
            .flatten())
    }

    /// Whether any work item changed in the app since the last sync.
    fn app_changed_since(&self, project_id: &str, since: Option<&str>) -> Result<bool> {
        let Some(since) = since else { return Ok(true) };
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM work_items WHERE project_id = ?1 AND updated_at > ?2)",
            params![project_id, since],
            |r| r.get(0),
        )?)
    }

    /// The sidebar's sync line: Synced / Changes in app / File changed / Error.
    pub fn sync_status(&self, project_id: &str) -> Result<SyncStatus> {
        let Some(link) = self.sync_link(project_id)? else {
            return Ok(SyncStatus { state: SyncState::NotLinked, link: None, message: None });
        };
        let path = Path::new(&link.file_path);
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => {
                return Ok(SyncStatus {
                    state: SyncState::Error,
                    message: Some("The linked file was moved or deleted".into()),
                    link: Some(link),
                })
            }
        };
        let file_changed = self.last_file_hash(project_id)?.as_deref() != Some(file_hash(&bytes).as_str());
        let app_changed = self.app_changed_since(project_id, link.last_sync_at.as_deref())?;
        let state = match (app_changed, file_changed) {
            (false, false) => SyncState::Synced,
            (true, false) => SyncState::AppChanged,
            (false, true) => SyncState::FileChanged,
            (true, true) => SyncState::BothChanged,
        };
        Ok(SyncStatus { state, link: Some(link), message: None })
    }

    fn context_values(&self, project_id: &str) -> Result<(crate::domain::Project, Vec<crate::domain::WorkItem>, HashMap<String, Values>)> {
        let project = self.project(project_id)?;
        let items = self.work_items(project_id)?;
        let predecessors = self.predecessor_keys(project_id)?;
        let values = items.iter().map(|i| (i.id.clone(), app_values(i, &predecessors))).collect();
        Ok((project, items, values))
    }

    /// Work item id → keys of its predecessors.
    pub(crate) fn predecessor_keys(&self, project_id: &str) -> Result<HashMap<String, Vec<String>>> {
        let keys: HashMap<String, String> = self.work_items(project_id)?.into_iter().map(|i| (i.id, i.key)).collect();
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for d in self.dependencies(project_id)? {
            if let Some(k) = keys.get(&d.predecessor_id) {
                map.entry(d.successor_id).or_default().push(k.clone());
            }
        }
        Ok(map)
    }

    fn write_new_workbook(&self, project_id: &str, path: &Path) -> Result<Written> {
        let (project, items, values) = self.context_values(project_id)?;
        let (members, states, sprints) = (self.members(project_id)?, self.states(project_id)?, self.sprints(project_id)?);
        let empty = HashMap::new();
        let ctx = Context { project: &project, items: &items, members: &members, states: &states, sprints: &sprints, values: &values, sheet: write::WORK_ITEMS, column_map: &empty };
        let book = new_workbook(&ctx);
        check_not_open_in_excel(path)?;
        let bytes = save_atomically(&book, path)?;
        Ok((bytes, values, items))
    }

    /// Creates a new workbook from the project's data and links it for two-way sync.
    pub fn create_linked_workbook(&mut self, project_id: &str, path: impl AsRef<Path>) -> Result<SyncLink> {
        let path = path.as_ref();
        if path.exists() {
            backup(path)?;
        }
        let (bytes, values, items) = self.write_new_workbook(project_id, path)?;
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM sync_baseline WHERE project_id = ?1", [project_id])?;
        for item in &items {
            tx.execute(
                "INSERT INTO sync_baseline (project_id, item_key, values_json) VALUES (?1, ?2, ?3)",
                params![project_id, item.key, serde_json::to_string(&values[&item.id]).expect("values serialise")],
            )?;
        }
        tx.execute(
            "INSERT INTO sync_links (project_id, file_path, column_map, last_sync_at, last_file_hash)
             VALUES (?1, ?2, '{}', ?3, ?4)
             ON CONFLICT (project_id) DO UPDATE SET file_path = excluded.file_path, sheet_name = 'Work items',
               column_map = '{}', last_sync_at = excluded.last_sync_at, last_file_hash = excluded.last_file_hash",
            params![project_id, path.to_string_lossy(), now(), file_hash(&bytes)],
        )?;
        tx.commit()?;
        Ok(self.sync_link(project_id)?.expect("just linked"))
    }

    /// Points the link at a file that was moved. The baseline is kept, so the next sync merges as usual.
    pub fn relink_workbook(&mut self, project_id: &str, path: impl AsRef<Path>) -> Result<SyncLink> {
        let path = path.as_ref();
        if !path.exists() {
            return invalid("That file does not exist");
        }
        let changed = self.conn.execute(
            "UPDATE sync_links SET file_path = ?1 WHERE project_id = ?2",
            params![path.to_string_lossy(), project_id],
        )?;
        if changed == 0 {
            return invalid("This project is not linked to an Excel file");
        }
        Ok(self.sync_link(project_id)?.expect("linked"))
    }

    /// The linked sheet's headers and current mapping, so the PM can map Key and Title again when
    /// the sheet or those columns were renamed. `sheet` picks another sheet of the file.
    pub fn linked_columns(&self, project_id: &str, sheet: Option<String>) -> Result<LinkedColumns> {
        let link = self.sync_link(project_id)?.ok_or_else(|| Error::Invalid("This project is not linked to an Excel file".into()))?;
        let book = umya_spreadsheet::reader::xlsx::read(&link.file_path).map_err(|e| Error::Excel(e.to_string()))?;
        let generated = ["Timeline", "Summary", "Guide"];
        let sheets: Vec<String> =
            book.sheet_collection().iter().map(|s| s.name().to_string()).filter(|n| !n.starts_with('_')).collect();
        let sheet = if let Some(sheet) = sheet.filter(|s| sheets.contains(s)) {
            sheet
        } else if sheets.contains(&link.sheet_name) {
            link.sheet_name.clone()
        } else {
            sheets.iter().find(|n| !generated.contains(&n.as_str())).or(sheets.first()).cloned().ok_or_else(|| Error::Invalid("The file has no sheets".into()))?
        };
        let ws = book.sheet_by_name(&sheet).expect("listed above");
        let custom = if sheet == link.sheet_name { self.column_map(project_id)? } else { HashMap::new() };
        let (columns, _) = write::header_columns(ws, &custom);
        let (max_col, _) = ws.highest_column_and_row();
        let headers: Vec<String> = (1..=max_col).map(|c| values::cell_text(ws, c, 1)).collect();
        let mapped = (1..=max_col).map(|c| columns.iter().find(|(_, col)| **col == c).map(|(f, _)| *f)).collect();
        let missing = [Field::Key, Field::Title].into_iter().filter(|f| !columns.contains_key(f)).collect();
        Ok(LinkedColumns { sheets, sheet, headers, mapped, missing })
    }

    /// Maps the linked file's columns again (and its sheet, if renamed). The baseline is kept, so
    /// the next sync merges as usual.
    pub fn remap_columns(&mut self, project_id: &str, sheet: &str, mapping: &[ColumnMapping]) -> Result<SyncLink> {
        let link = self.sync_link(project_id)?.ok_or_else(|| Error::Invalid("This project is not linked to an Excel file".into()))?;
        for required in [Field::Key, Field::Title] {
            if !mapping.iter().any(|m| m.field == required) {
                return invalid(format!("Map a column to {}", required.header()));
            }
        }
        let book = umya_spreadsheet::reader::xlsx::read(&link.file_path).map_err(|e| Error::Excel(e.to_string()))?;
        let ws = book.sheet_by_name(sheet).map_err(|_| Error::Invalid(format!("There is no sheet \"{sheet}\"")))?;
        // Every header gets an entry, so a column set to Ignore stays ignored even if its name
        // matches a field.
        let (max_col, _) = ws.highest_column_and_row();
        let map: HashMap<String, Option<Field>> = (1..=max_col)
            .map(|c| {
                let field = mapping.iter().find(|m| m.column == c).map(|m| m.field);
                (columns::normalise_header(&values::cell_text(ws, c, 1)), field)
            })
            .filter(|(h, _)| !h.is_empty())
            .collect();
        self.conn.execute(
            "UPDATE sync_links SET sheet_name = ?1, column_map = ?2 WHERE project_id = ?3",
            params![sheet, serde_json::to_string(&map).expect("map serialises"), project_id],
        )?;
        Ok(self.sync_link(project_id)?.expect("linked"))
    }

    pub fn unlink_workbook(&mut self, project_id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM sync_links WHERE project_id = ?1", [project_id])?;
        self.conn.execute("DELETE FROM sync_baseline WHERE project_id = ?1", [project_id])?;
        Ok(())
    }

    pub fn set_auto_sync(&mut self, project_id: &str, on: bool) -> Result<()> {
        self.conn.execute("UPDATE sync_links SET auto_sync = ?1 WHERE project_id = ?2", params![on, project_id])?;
        Ok(())
    }

    /// Writes a one-way report: the project's workbook plus Milestones, Members and Sprints sheets.
    pub fn export_report(&self, project_id: &str, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let (project, items, values) = self.context_values(project_id)?;
        let (members, states, sprints) = (self.members(project_id)?, self.states(project_id)?, self.sprints(project_id)?);
        let empty = HashMap::new();
        let ctx = Context { project: &project, items: &items, members: &members, states: &states, sprints: &sprints, values: &values, sheet: write::WORK_ITEMS, column_map: &empty };
        let mut book = new_workbook(&ctx);
        let monday = {
            let today = self.today();
            let back = chrono::Datelike::weekday(&today).num_days_from_monday() as i64;
            crate::store::add_days(&self.today_iso(), -back)?
        };
        let loads = self.member_load(project_id, &monday)?;
        let mut sprint_rows = Vec::new();
        for s in &sprints {
            let summary = self.sprint_summary(&s.id)?;
            sprint_rows.push(summary);
        }
        write::report_sheets(&mut book, &items, &members, &loads, &sprint_rows);
        check_not_open_in_excel(path)?;
        save_atomically(&book, path)?;
        Ok(())
    }
}
