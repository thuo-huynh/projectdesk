//! First import (SPEC 6.5): read any sheet, map its columns, create a project from it, and
//! optionally link the file for ongoing sync.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::columns::{normalise_header, Field};
use super::values::{cell_text, parse_type_label, row_values, Values};
use super::{backup, check_not_open_in_excel, file_hash, save_atomically};
use crate::domain::{NewProject, Project, StateGroup, WorkItemType};
use crate::items::{insert_item, record};
use crate::store::{invalid, now, Error, Result, Store};

const PREVIEW_ROWS: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetPreview {
    pub name: String,
    /// The first rows as text, to pick the header row.
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbookPreview {
    pub sheets: Vec<SheetPreview>,
}

/// One mapped column: its number (1 = A) and the field it holds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnMapping {
    pub column: u32,
    pub field: Field,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub headers: Vec<String>,
    /// The guessed field per header, in column order.
    pub guessed: Vec<Option<Field>>,
    pub rows: Vec<Values>,
    pub row_count: usize,
    pub errors: Vec<super::RowError>,
    pub new_statuses: Vec<String>,
    pub new_members: Vec<String>,
    pub new_sprints: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub path: String,
    pub sheet: String,
    pub header_row: u32,
    pub mapping: Vec<ColumnMapping>,
    pub project: NewProject,
    /// Link the file for two-way sync afterwards. A Key column is added if the sheet has none.
    #[serde(default)]
    pub link: bool,
}

fn read_book(path: &Path) -> Result<umya_spreadsheet::Workbook> {
    umya_spreadsheet::reader::xlsx::read(path).map_err(|e| Error::Excel(e.to_string()))
}

/// Guesses a state group from a status name in English or Vietnamese.
fn guess_group(status: &str) -> StateGroup {
    let s = status.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
    if has(&["done", "complete", "closed", "xong", "hoàn thành", "finished", "resolved"]) {
        StateGroup::Completed
    } else if has(&["cancel", "hủy", "huỷ", "drop", "won't"]) {
        StateGroup::Cancelled
    } else if has(&["progress", "doing", "đang", "review", "test", "started", "wip"]) {
        StateGroup::Started
    } else if has(&["backlog", "idea", "later"]) {
        StateGroup::Backlog
    } else {
        StateGroup::Unstarted
    }
}

struct Sheet {
    rows: Vec<(u32, Option<String>, std::result::Result<Values, String>)>,
}

fn read_rows(book: &umya_spreadsheet::Workbook, sheet: &str, header_row: u32, mapping: &[ColumnMapping]) -> Result<Sheet> {
    let ws = book.sheet_by_name(sheet).map_err(|_| Error::Invalid(format!("There is no sheet \"{sheet}\"")))?;
    let columns: BTreeMap<Field, u32> = mapping.iter().map(|m| (m.field, m.column)).collect();
    if !columns.contains_key(&Field::Title) {
        return invalid("Map a column to Title");
    }
    let (_, max_row) = ws.highest_column_and_row();
    let mut rows = Vec::new();
    for row in header_row + 1..=max_row {
        let key = columns.get(&Field::Key).map(|c| cell_text(ws, *c, row)).filter(|k| !k.is_empty());
        let values = row_values(ws, row, &columns);
        if key.is_none() && values.as_ref().is_ok_and(|v| v.is_empty()) {
            continue;
        }
        let values = values.and_then(|v| if v.contains_key(&Field::Title) { Ok(v) } else { Err("Title is empty".into()) });
        rows.push((row, key, values));
    }
    Ok(Sheet { rows })
}

impl Store {
    /// Lists the sheets of a workbook with their first rows.
    pub fn inspect_workbook(&self, path: impl AsRef<Path>) -> Result<WorkbookPreview> {
        let book = read_book(path.as_ref())?;
        let sheets = book
            .sheet_collection()
            .iter()
            .filter(|s| !s.name().starts_with('_'))
            .map(|ws| {
                let (max_col, max_row) = ws.highest_column_and_row();
                let rows = (1..=max_row.min(8)).map(|r| (1..=max_col.min(30)).map(|c| cell_text(ws, c, r)).collect()).collect();
                SheetPreview { name: ws.name().to_string(), rows }
            })
            .collect();
        Ok(WorkbookPreview { sheets })
    }

    /// The headers of `sheet`, a guessed mapping, and a preview of the first rows with the given mapping
    /// (or the guess when `mapping` is empty).
    pub fn import_preview(&self, path: impl AsRef<Path>, sheet: &str, header_row: u32, mapping: &[ColumnMapping]) -> Result<ImportPreview> {
        let book = read_book(path.as_ref())?;
        let ws = book.sheet_by_name(sheet).map_err(|_| Error::Invalid(format!("There is no sheet \"{sheet}\"")))?;
        let (max_col, _) = ws.highest_column_and_row();
        let headers: Vec<String> = (1..=max_col).map(|c| cell_text(ws, c, header_row)).collect();
        let mut used = BTreeSet::new();
        let guessed: Vec<Option<Field>> = headers
            .iter()
            .map(|h| Field::guess(h).filter(|f| used.insert(*f)))
            .collect();
        let mapping: Vec<ColumnMapping> = if mapping.is_empty() {
            guessed.iter().enumerate().filter_map(|(i, f)| f.map(|field| ColumnMapping { column: i as u32 + 1, field })).collect()
        } else {
            mapping.to_vec()
        };
        let parsed = read_rows(&book, sheet, header_row, &mapping)?;
        let states: BTreeSet<String> = ["backlog", "todo", "in progress", "done", "cancelled"].iter().map(|s| s.to_string()).collect();
        let (mut statuses, mut members, mut sprints) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut errors = Vec::new();
        let mut rows = Vec::new();
        for (row, key, values) in &parsed.rows {
            match values {
                Ok(v) => {
                    if let Some(s) = v.get(&Field::Status).filter(|s| !states.contains(&s.to_lowercase())) {
                        statuses.insert(s.clone());
                    }
                    if let Some(m) = v.get(&Field::Assignee) {
                        members.insert(m.clone());
                    }
                    if let Some(s) = v.get(&Field::Sprint) {
                        sprints.insert(s.clone());
                    }
                    if let Some(t) = v.get(&Field::Type).filter(|t| parse_type_label(t).is_none()) {
                        errors.push(super::RowError { row: *row, key: key.clone(), message: format!("Unknown type \"{t}\"") });
                    }
                    if rows.len() < PREVIEW_ROWS {
                        rows.push(v.clone());
                    }
                }
                Err(message) => errors.push(super::RowError { row: *row, key: key.clone(), message: message.clone() }),
            }
        }
        Ok(ImportPreview {
            headers,
            guessed,
            rows,
            row_count: parsed.rows.len(),
            errors,
            new_statuses: statuses.into_iter().collect(),
            new_members: members.into_iter().collect(),
            new_sprints: sprints.into_iter().collect(),
        })
    }

    /// Creates a project from a sheet. Unknown statuses, members and sprints are created. Rows with
    /// errors are skipped. Keys like `ABC-12` keep their number, so dependencies carry over.
    pub fn import_workbook(&mut self, request: ImportRequest) -> Result<Project> {
        let path = Path::new(&request.path).to_path_buf();
        let mut book = read_book(&path)?;
        let parsed = read_rows(&book, &request.sheet, request.header_row, &request.mapping)?;
        let project = self.create_project(request.project.clone())?;
        let project_id = project.id.clone();
        let result = (|| -> Result<()> {
            let ok: Vec<(u32, Option<String>, Values)> = parsed
                .rows
                .iter()
                .filter_map(|(r, k, v)| v.as_ref().ok().map(|v| (*r, k.clone(), v.clone())))
                .filter(|(_, _, v)| v.get(&Field::Type).is_none_or(|t| parse_type_label(t).is_some()))
                .collect();

            // States, members and sprints the file names.
            let mut states: HashMap<String, String> =
                self.states(&project_id)?.into_iter().map(|s| (s.name.to_lowercase(), s.id)).collect();
            for (_, _, v) in &ok {
                if let Some(s) = v.get(&Field::Status) {
                    if let std::collections::hash_map::Entry::Vacant(slot) = states.entry(s.to_lowercase()) {
                        slot.insert(self.create_state(&project_id, s, guess_group(s))?.id);
                    }
                }
                if let Some(m) = v.get(&Field::Assignee) {
                    if !self.members(&project_id)?.iter().any(|x| x.name.eq_ignore_ascii_case(m)) {
                        let existing = self.all_members()?.into_iter().find(|x| x.name.eq_ignore_ascii_case(m) && x.active);
                        match existing {
                            Some(x) => self.add_member_to_project(&project_id, &x.id)?,
                            None => {
                                self.create_member(&project_id, crate::domain::NewMember { name: m.clone(), ..Default::default() })?;
                            }
                        }
                    }
                }
            }
            let mut sprint_dates: BTreeMap<String, (String, String)> = BTreeMap::new();
            for (_, _, v) in &ok {
                if let Some(s) = v.get(&Field::Sprint) {
                    let start = v.get(&Field::PlannedStart).or(v.get(&Field::PlannedEnd)).cloned().unwrap_or_else(|| self.today_iso());
                    let end = v.get(&Field::PlannedEnd).cloned().unwrap_or_else(|| start.clone());
                    let entry = sprint_dates.entry(s.clone()).or_insert((start.clone(), end.clone()));
                    entry.0 = entry.0.clone().min(start);
                    entry.1 = entry.1.clone().max(end);
                }
            }
            for (name, (start, end)) in sprint_dates {
                let end = end.max(start.clone());
                self.create_sprint(&project_id, crate::domain::NewSprint { name, goal: None, start_date: start, end_date: end })?;
            }

            let today = self.today_iso();
            let tx = self.conn.unchecked_transaction()?;
            let names = super::sync::Names::load(self, &project_id)?;
            let mut ids_by_old_key: HashMap<String, String> = HashMap::new();
            let mut created: Vec<(u32, String, Values)> = Vec::new();
            for (row, key, values) in &ok {
                let seq = key.as_deref().and_then(|k| k.rsplit('-').next()).and_then(|n| n.parse::<i64>().ok());
                let title = values[&Field::Title].clone();
                let kind = values.get(&Field::Type).and_then(|t| parse_type_label(t)).unwrap_or(WorkItemType::Task);
                let state_id = values
                    .get(&Field::Status)
                    .and_then(|s| states.get(&s.to_lowercase()).cloned())
                    .unwrap_or_else(|| states["todo"].clone());
                let fields: Vec<Field> = Field::SYNCED
                    .iter()
                    .copied()
                    .filter(|f| !matches!(f, Field::Title | Field::Type | Field::Status | Field::DependsOn))
                    .filter(|f| request.mapping.iter().any(|m| m.field == *f))
                    .collect();
                let outcome = super::sync::savepoint(&tx, || {
                    let taken = match seq {
                        Some(s) => tx.query_row(
                            "SELECT EXISTS (SELECT 1 FROM work_items WHERE project_id = ?1 AND seq = ?2)",
                            params![project_id, s],
                            |r| r.get::<_, bool>(0),
                        )?,
                        None => false,
                    };
                    let id = insert_item(&tx, &project_id, &title, kind, &state_id, seq.filter(|_| !taken))?;
                    record(&tx, &id, &project_id, "created", None, Some(&title), crate::domain::ChangeSource::ExcelSync)?;
                    super::sync::apply_fields(&tx, &id, &project_id, values, &fields, &names, &today)?;
                    Ok(id)
                });
                if let Ok(id) = outcome {
                    if let Some(k) = key {
                        ids_by_old_key.insert(k.to_uppercase(), id.clone());
                    }
                    created.push((*row, id, values.clone()));
                }
            }
            for (_, id, values) in &created {
                if let Some(keys) = values.get(&Field::DependsOn) {
                    for k in keys.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()) {
                        if let Some(pred) = ids_by_old_key.get(&k) {
                            let _ = super::sync::savepoint(&tx, || crate::deps::add_dependency_in(&tx, pred, id, 0).map(|_| ()));
                        }
                    }
                }
            }
            tx.commit()?;

            if request.link {
                self.link_imported(&project_id, &path, &mut book, &request, &created, &ids_by_old_key)?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            // Leave nothing half-imported behind.
            self.conn.execute("DELETE FROM projects WHERE id = ?1", [&project_id])?;
            return Err(e);
        }
        self.project(&project_id)
    }

    /// Links an imported file: adds a Key column when missing (after a backup), writes each row's
    /// key and its Depends on with the app's keys, and sets the baseline to what the sheet now holds.
    fn link_imported(
        &mut self,
        project_id: &str,
        path: &Path,
        book: &mut umya_spreadsheet::Workbook,
        request: &ImportRequest,
        created: &[(u32, String, Values)],
        ids_by_old_key: &HashMap<String, String>,
    ) -> Result<()> {
        check_not_open_in_excel(path)?;
        if request.header_row != 1 {
            return invalid("To link the file for sync, its header must be in row 1");
        }
        let items = self.work_items(project_id)?;
        let key_of: HashMap<&str, &str> = items.iter().map(|i| (i.id.as_str(), i.key.as_str())).collect();
        let new_key_of_old: HashMap<&str, &str> =
            ids_by_old_key.iter().filter_map(|(old, id)| key_of.get(id.as_str()).map(|k| (old.as_str(), *k))).collect();
        let mut mapping = request.mapping.clone();
        let key_col = match mapping.iter().find(|m| m.field == Field::Key) {
            Some(m) => m.column,
            None => {
                // The sheet's own method: umya's workbook-level insert also shifts the cells of
                // every other sheet, which would move the user's own sheets one column right.
                book.sheet_by_name_mut(&request.sheet).expect("sheet read above").insert_new_column("A", 1);
                for m in mapping.iter_mut() {
                    m.column += 1;
                }
                mapping.push(ColumnMapping { column: 1, field: Field::Key });
                1
            }
        };
        let columns: BTreeMap<Field, u32> = mapping.iter().map(|m| (m.field, m.column)).collect();
        let ws = book.sheet_by_name_mut(&request.sheet).expect("sheet read above");
        ws.cell_mut((key_col, request.header_row)).set_value_string("Key");
        // Each row gets the key of the work item it created, so repeated titles cannot swap keys.
        let mut baseline: Vec<(&str, Values)> = Vec::new();
        for (row, id, _) in created {
            let Some(key) = key_of.get(id.as_str()) else { continue };
            ws.cell_mut((key_col, *row)).set_value_string(*key);
            if let Some(&col) = columns.get(&Field::DependsOn) {
                let old = cell_text(ws, col, *row);
                if !old.is_empty() {
                    let renamed: Vec<&str> = old
                        .split(',')
                        .map(str::trim)
                        .filter(|k| !k.is_empty())
                        .map(|k| new_key_of_old.get(k.to_uppercase().as_str()).copied().unwrap_or(k))
                        .collect();
                    ws.cell_mut((col, *row)).set_value_string(renamed.join(", "));
                }
            }
            // The common base for the next sync is the row as the file now holds it.
            if let Ok(values) = row_values(ws, *row, &columns) {
                baseline.push((key, values));
            }
        }
        backup(path)?;
        let bytes = save_atomically(book, path)?;
        let map: HashMap<String, Field> = {
            let ws = book.sheet_by_name(&request.sheet).expect("sheet");
            mapping.iter().map(|m| (normalise_header(&cell_text(ws, m.column, request.header_row)), m.field)).collect()
        };
        let tx = self.conn.transaction()?;
        for (key, values) in &baseline {
            tx.execute(
                "INSERT OR REPLACE INTO sync_baseline (project_id, item_key, values_json) VALUES (?1, ?2, ?3)",
                params![project_id, key, serde_json::to_string(values).expect("values serialise")],
            )?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO sync_links (project_id, file_path, sheet_name, column_map, last_sync_at, last_file_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                project_id,
                path.to_string_lossy(),
                request.sheet,
                serde_json::to_string(&map).expect("map serialises"),
                now(),
                file_hash(&bytes)
            ],
        )?;
        tx.commit()?;
        Ok(())
    }
}
