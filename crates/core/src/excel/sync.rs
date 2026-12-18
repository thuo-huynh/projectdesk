//! The sync algorithm (SPEC 6.2). A preview runs the whole merge inside a transaction and rolls it
//! back; applying runs the same merge with the PM's decisions and commits.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use rusqlite::{params, Connection};

use super::columns::Field;
use super::values::{app_values, key_list, parse_type_label, row_values, Values};
use super::write::{header_columns, refresh_generated, write_row, write_updated, write_value, Context};
use super::{
    backup, check_not_open_in_excel, file_hash, save_atomically, Conflict, FieldChange, KeyTitle, Resolution, RowError,
    SyncDecisions, SyncPlan,
};
use crate::deps::add_dependency_in;
use crate::domain::{ChangeSource, Health, WorkItem, WorkItemChange};
use crate::items::{apply_change, insert_item, record, soft_delete};
use crate::store::{invalid, now, Error, Result, Store};

pub(crate) fn health_label(h: Health) -> &'static str {
    match h {
        Health::DoneLate => "Done late",
        Health::DoneOnTime => "Done on time",
        Health::Overdue => "Overdue",
        Health::LateStart => "Late start",
        Health::OverEstimate => "Over estimate",
        Health::Unscheduled => "Unscheduled",
        Health::OnTrack => "On track",
    }
}

fn field_name(f: Field) -> &'static str {
    match f {
        Field::Key => "key",
        Field::Type => "type",
        Field::Title => "title",
        Field::Status => "status",
        Field::Assignee => "assignee",
        Field::PlannedStart => "plannedStart",
        Field::PlannedEnd => "plannedEnd",
        Field::ActualStart => "actualStart",
        Field::ActualEnd => "actualEnd",
        Field::EstimateHours => "estimateHours",
        Field::SpentHours => "spentHours",
        Field::Points => "points",
        Field::Progress => "progress",
        Field::DependsOn => "dependsOn",
        Field::Sprint => "sprint",
    }
}

/// One data row of the Work items sheet.
struct ExcelRow {
    row: u32,
    key: Option<String>,
    values: std::result::Result<Values, String>,
}

/// Name lookups for one project, case-insensitive.
pub(crate) struct Names {
    states: HashMap<String, String>,
    members: HashMap<String, String>,
    sprints: HashMap<String, String>,
    keys: HashMap<String, String>,
}

impl Names {
    pub(crate) fn load(store: &Store, project_id: &str) -> Result<Self> {
        let lower = |pairs: Vec<(String, String)>| pairs.into_iter().map(|(n, id)| (n.to_lowercase(), id)).collect();
        Ok(Names {
            states: lower(store.states(project_id)?.into_iter().map(|s| (s.name, s.id)).collect()),
            members: lower(store.members(project_id)?.into_iter().map(|m| (m.name, m.id)).collect()),
            sprints: lower(store.sprints(project_id)?.into_iter().map(|s| (s.name, s.id)).collect()),
            keys: lower(store.work_items(project_id)?.into_iter().map(|i| (i.key, i.id)).collect()),
        })
    }
}

fn lookup(map: &HashMap<String, String>, value: &str, what: &str) -> Result<String> {
    map.get(&value.to_lowercase()).cloned().ok_or_else(|| Error::Invalid(format!("Unknown {what} \"{value}\"")))
}

fn number(value: Option<&String>) -> Option<f64> {
    value.and_then(|v| v.parse().ok())
}

/// Turns an Excel value into the app change for one field.
fn to_change(field: Field, value: Option<&String>, names: &Names) -> Result<Option<WorkItemChange>> {
    let text = value.cloned();
    Ok(Some(match field {
        Field::Key | Field::DependsOn => return Ok(None),
        Field::Type => {
            let v = text.unwrap_or_default();
            WorkItemChange::Kind(parse_type_label(&v).ok_or_else(|| Error::Invalid(format!("Unknown type \"{v}\"")))?)
        }
        Field::Title => match text {
            Some(t) => WorkItemChange::Title(t),
            None => return invalid("Title is required"),
        },
        Field::Status => match text {
            Some(t) => WorkItemChange::State(lookup(&names.states, &t, "status")?),
            None => return invalid("Status is required"),
        },
        Field::Assignee => WorkItemChange::Assignee(text.map(|t| lookup(&names.members, &t, "assignee")).transpose()?),
        Field::Sprint => WorkItemChange::Sprint(text.map(|t| lookup(&names.sprints, &t, "sprint")).transpose()?),
        Field::PlannedStart => WorkItemChange::PlannedStart(text),
        Field::PlannedEnd => WorkItemChange::PlannedEnd(text),
        Field::ActualStart => WorkItemChange::ActualStart(text),
        Field::ActualEnd => WorkItemChange::ActualEnd(text),
        Field::EstimateHours => WorkItemChange::EstimateHours(number(value)),
        Field::SpentHours => WorkItemChange::SpentHours(number(value)),
        Field::Points => WorkItemChange::EstimatePoints(number(value)),
        Field::Progress => WorkItemChange::Progress(value.and_then(|v| v.parse().ok())),
    }))
}

/// Replaces a work item's predecessors with the keys listed in Excel.
fn set_predecessors(conn: &Connection, item_id: &str, project_id: &str, keys: Option<&String>, names: &Names) -> Result<()> {
    let wanted: Vec<String> = keys
        .map(|k| k.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    let mut ids = Vec::new();
    for key in &wanted {
        ids.push(lookup(&names.keys, key, "key in Depends on")?);
    }
    let old: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT p.identifier || '-' || w.seq FROM dependencies d JOIN work_items w ON w.id = d.predecessor_id
             JOIN projects p ON p.id = w.project_id WHERE d.successor_id = ?1",
        )?;
        let rows = stmt.query_map([item_id], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    // Only what changed: dependencies that stay keep their lag.
    let current: Vec<String> = {
        let mut stmt = conn.prepare("SELECT predecessor_id FROM dependencies WHERE successor_id = ?1")?;
        let rows = stmt.query_map([item_id], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for gone in current.iter().filter(|p| !ids.contains(p)) {
        conn.execute("DELETE FROM dependencies WHERE predecessor_id = ?1 AND successor_id = ?2", params![gone, item_id])?;
    }
    for pred in ids.iter().filter(|p| !current.contains(p)) {
        add_dependency_in(conn, pred, item_id, 0)?;
    }
    conn.execute("UPDATE work_items SET updated_at = ?1 WHERE id = ?2", params![now(), item_id])?;
    let (old, new) = (key_list(old), key_list(wanted));
    if old != new {
        let none_if_empty = |s: &str| if s.is_empty() { None } else { Some(s.to_string()) };
        record(conn, item_id, project_id, "dependsOn", none_if_empty(&old).as_deref(), none_if_empty(&new).as_deref(), ChangeSource::ExcelSync)?;
    }
    Ok(())
}

/// Applies Excel's values for `fields` to one work item. Planned dates are tried in both orders so
/// moving a task later or earlier never trips the start/end check halfway.
pub(crate) fn apply_fields(
    conn: &Connection,
    item_id: &str,
    project_id: &str,
    excel: &Values,
    fields: &[Field],
    names: &Names,
    today: &str,
) -> Result<()> {
    let has = |f: Field| fields.contains(&f);
    for &field in fields {
        if matches!(field, Field::PlannedStart | Field::PlannedEnd | Field::ActualStart | Field::ActualEnd | Field::DependsOn) {
            continue;
        }
        if let Some(change) = to_change(field, excel.get(&field), names)? {
            apply_change(conn, item_id, change, ChangeSource::ExcelSync, today, true)?;
        }
    }
    for (start, end) in [(Field::PlannedStart, Field::PlannedEnd), (Field::ActualStart, Field::ActualEnd)] {
        let order: Vec<Field> = [start, end].into_iter().filter(|f| has(*f)).collect();
        if order.is_empty() {
            continue;
        }
        conn.execute_batch("SAVEPOINT dates")?;
        let attempt = |order: &[Field]| -> Result<()> {
            for f in order {
                if let Some(change) = to_change(*f, excel.get(f), names)? {
                    apply_change(conn, item_id, change, ChangeSource::ExcelSync, today, true)?;
                }
            }
            Ok(())
        };
        match attempt(&order) {
            Ok(()) => conn.execute_batch("RELEASE dates")?,
            Err(_) if order.len() == 2 => {
                conn.execute_batch("ROLLBACK TO dates")?;
                let reversed: Vec<Field> = order.iter().rev().copied().collect();
                attempt(&reversed)?;
                conn.execute_batch("RELEASE dates")?;
            }
            Err(e) => {
                conn.execute_batch("ROLLBACK TO dates; RELEASE dates")?;
                return Err(e);
            }
        }
    }
    if has(Field::DependsOn) {
        set_predecessors(conn, item_id, project_id, excel.get(&Field::DependsOn), names)?;
    }
    Ok(())
}

/// Runs `f` inside a savepoint, rolling it back if it fails.
pub(crate) fn savepoint<T>(conn: &Connection, f: impl FnOnce() -> Result<T>) -> Result<T> {
    conn.execute_batch("SAVEPOINT row")?;
    match f() {
        Ok(v) => {
            conn.execute_batch("RELEASE row")?;
            Ok(v)
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK TO row; RELEASE row")?;
            Err(e)
        }
    }
}

fn opt(values: &Values, f: Field) -> Option<String> {
    values.get(&f).cloned()
}

impl Store {
    /// What a sync would do now, without changing the app or the file.
    pub fn sync_preview(&mut self, project_id: &str) -> Result<SyncPlan> {
        self.run_sync(project_id, None)
    }

    /// Syncs with the PM's decisions: backs up the file, writes it, updates the app and the baseline.
    pub fn apply_sync(&mut self, project_id: &str, decisions: SyncDecisions) -> Result<SyncPlan> {
        self.run_sync(project_id, Some(decisions))
    }

    fn run_sync(&mut self, project_id: &str, decisions: Option<SyncDecisions>) -> Result<SyncPlan> {
        let link = self.sync_link(project_id)?.ok_or_else(|| Error::Invalid("This project is not linked to an Excel file".into()))?;
        let path = Path::new(&link.file_path).to_path_buf();
        if !path.exists() {
            return invalid("The linked file was moved or deleted. Pick its new location or create a new file.");
        }
        check_not_open_in_excel(&path)?;
        let bytes = std::fs::read(&path)?;
        let hash = file_hash(&bytes);

        let mut book = umya_spreadsheet::reader::xlsx::read(&path).map_err(|e| Error::Excel(e.to_string()))?;
        let sheet = book.sheet_by_name(&link.sheet_name).map_err(|_| {
            Error::Invalid(format!("The sheet \"{}\" is missing. Reopen the column mapping.", link.sheet_name))
        })?;
        let (columns, others) = header_columns(sheet, &self.column_map(project_id)?);
        for required in [Field::Key, Field::Title] {
            if !columns.contains_key(&required) {
                return invalid(format!("The {} column is missing. Reopen the column mapping.", required.header()));
            }
        }
        let synced: Vec<Field> = Field::SYNCED.iter().copied().filter(|f| columns.contains_key(f)).collect();
        let key_col = columns[&Field::Key];
        let (_, max_row) = sheet.highest_column_and_row();
        let mut rows = Vec::new();
        for row in 2..=max_row {
            let key = Some(super::values::cell_text(sheet, key_col, row)).filter(|k| !k.is_empty()).map(|k| k.to_uppercase());
            let values = row_values(sheet, row, &columns);
            let empty = key.is_none() && values.as_ref().is_ok_and(|v| v.is_empty());
            if !empty {
                rows.push(ExcelRow { row, key, values });
            }
        }

        let baseline: HashMap<String, Values> = {
            let mut stmt = self.conn.prepare("SELECT item_key, values_json FROM sync_baseline WHERE project_id = ?1")?;
            let pairs = stmt.query_map([project_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            pairs
                .filter_map(|p| p.ok())
                .map(|(k, json)| (k, serde_json::from_str(&json).unwrap_or_default()))
                .collect()
        };

        let today = self.today_iso();
        let apply = decisions.is_some();
        let decisions = decisions.unwrap_or_default();
        let tx = self.conn.unchecked_transaction()?;
        let names = Names::load(self, project_id)?;
        let before: HashMap<String, WorkItem> = self.work_items(project_id)?.into_iter().map(|i| (i.key.clone(), i)).collect();
        let predecessors = self.predecessor_keys(project_id)?;
        let deleted_keys: HashSet<String> = {
            let mut stmt = self.conn.prepare(
                "SELECT p.identifier || '-' || w.seq FROM work_items w JOIN projects p ON p.id = w.project_id
                 WHERE w.project_id = ?1 AND w.deleted_at IS NOT NULL",
            )?;
            let keys = stmt.query_map([project_id], |r| r.get(0))?;
            keys.collect::<rusqlite::Result<_>>()?
        };

        let mut plan = SyncPlan::default();
        let mut seen = HashSet::new();
        let mut bad_rows: HashSet<u32> = HashSet::new();
        // Fields left as they are this time: unresolved conflicts keep their old baseline.
        let mut held: HashMap<String, HashSet<Field>> = HashMap::new();
        let mut excel_by_key: HashMap<String, (u32, Values)> = HashMap::new();
        let mut created_rows: Vec<(u32, String)> = Vec::new();
        let mut remove_rows: Vec<u32> = Vec::new();

        for r in &rows {
            let values = match &r.values {
                Ok(v) => v.clone(),
                Err(message) => {
                    plan.errors.push(RowError { row: r.row, key: r.key.clone(), message: message.clone() });
                    bad_rows.insert(r.row);
                    if let Some(k) = &r.key {
                        seen.insert(k.clone());
                    }
                    continue;
                }
            };
            let Some(key) = r.key.clone() else {
                // A new row added in Excel.
                let Some(title) = values.get(&Field::Title).cloned() else {
                    plan.errors.push(RowError { row: r.row, key: None, message: "Title is required".into() });
                    bad_rows.insert(r.row);
                    continue;
                };
                let result = savepoint(&tx, || {
                    let kind = match values.get(&Field::Type) {
                        Some(t) => parse_type_label(t).ok_or_else(|| Error::Invalid(format!("Unknown type \"{t}\"")))?,
                        None => crate::domain::WorkItemType::Task,
                    };
                    let state_id = match values.get(&Field::Status) {
                        Some(s) => lookup(&names.states, s, "status")?,
                        None => tx.query_row(
                            "SELECT id FROM states WHERE project_id = ?1 ORDER BY is_default DESC, sort_order LIMIT 1",
                            [project_id],
                            |r| r.get(0),
                        )?,
                    };
                    let id = insert_item(&tx, project_id, &title, kind, &state_id, None)?;
                    record(&tx, &id, project_id, "created", None, Some(&title), ChangeSource::ExcelSync)?;
                    let rest: Vec<Field> = synced.iter().copied().filter(|f| !matches!(f, Field::Title | Field::Type | Field::Status)).collect();
                    apply_fields(&tx, &id, project_id, &values, &rest, &names, &today)?;
                    Ok(id)
                });
                match result {
                    Ok(id) => {
                        let key: String = tx.query_row(
                            "SELECT p.identifier || '-' || w.seq FROM work_items w JOIN projects p ON p.id = w.project_id WHERE w.id = ?1",
                            [&id],
                            |r| r.get(0),
                        )?;
                        plan.created_in_app.push(KeyTitle { key: key.clone(), title: title.clone() });
                        created_rows.push((r.row, key.clone()));
                        excel_by_key.insert(key.clone(), (r.row, values.clone()));
                        seen.insert(key);
                    }
                    Err(e) => {
                        plan.errors.push(RowError { row: r.row, key: None, message: e.to_string() });
                        bad_rows.insert(r.row);
                    }
                }
                continue;
            };

            if !seen.insert(key.clone()) {
                plan.errors.push(RowError { row: r.row, key: Some(key), message: "This Key appears twice".into() });
                bad_rows.insert(r.row);
                continue;
            }
            let Some(item) = before.get(&key) else {
                if deleted_keys.contains(&key) {
                    plan.removed_from_excel.push(KeyTitle { key, title: opt(&values, Field::Title).unwrap_or_default() });
                    remove_rows.push(r.row);
                } else {
                    plan.errors.push(RowError { row: r.row, key: Some(key), message: "No work item has this Key".into() });
                    bad_rows.insert(r.row);
                }
                continue;
            };
            let app = app_values(item, &predecessors);
            let base = baseline.get(&key);
            let mut to_app = Vec::new();
            let mut changes = Vec::new();
            for &f in &synced {
                let (a, e) = (opt(&app, f), opt(&values, f));
                if a == e {
                    continue;
                }
                let b = base.map(|b| opt(b, f));
                let excel_wins = match b {
                    Some(b) if b == e => false,
                    Some(b) if b == a => true,
                    _ => {
                        let id = format!("{key}:{}", field_name(f));
                        match decisions.conflicts.get(&id) {
                            Some(Resolution::KeepExcel) => true,
                            Some(Resolution::KeepApp) => false,
                            None => {
                                plan.conflicts.push(Conflict {
                                    id,
                                    key: key.clone(),
                                    title: item.title.clone(),
                                    field: f,
                                    app: a,
                                    excel: e,
                                    base: b.flatten(),
                                });
                                held.entry(key.clone()).or_default().insert(f);
                                continue;
                            }
                        }
                    }
                };
                if excel_wins {
                    to_app.push(f);
                    changes.push(FieldChange { key: key.clone(), title: item.title.clone(), field: f, from: a, to: e });
                }
            }
            if !to_app.is_empty() {
                match savepoint(&tx, || apply_fields(&tx, &item.id, project_id, &values, &to_app, &names, &today)) {
                    Ok(()) => plan.to_app.extend(changes),
                    Err(e) => {
                        plan.errors.push(RowError { row: r.row, key: Some(key.clone()), message: e.to_string() });
                        bad_rows.insert(r.row);
                        continue;
                    }
                }
            }
            excel_by_key.insert(key, (r.row, values));
        }

        // Rows the PM deleted in Excel, and work items new in the app.
        let mut append: Vec<String> = Vec::new();
        for (key, item) in &before {
            if seen.contains(key) {
                continue;
            }
            if baseline.contains_key(key) {
                if decisions.delete_keys.iter().any(|k| k.eq_ignore_ascii_case(key)) {
                    soft_delete(&tx, &item.id, ChangeSource::ExcelSync)?;
                } else {
                    plan.proposed_deletes.push(KeyTitle { key: key.clone(), title: item.title.clone() });
                    append.push(key.clone());
                }
            } else {
                plan.added_to_excel.push(KeyTitle { key: key.clone(), title: item.title.clone() });
                append.push(key.clone());
            }
        }
        plan.proposed_deletes.sort_by_key(|k| seq_of(&k.key));
        plan.added_to_excel.sort_by_key(|k| seq_of(&k.key));
        append.sort_by_key(|k| seq_of(k));

        // What Excel needs after the app took its changes.
        let after: Vec<WorkItem> = self.work_items(project_id)?;
        let predecessors_after = self.predecessor_keys(project_id)?;
        let final_values: HashMap<String, Values> = after.iter().map(|i| (i.id.clone(), app_values(i, &predecessors_after))).collect();
        let by_key: HashMap<&str, &WorkItem> = after.iter().map(|i| (i.key.as_str(), i)).collect();
        let mut writes: Vec<(u32, &WorkItem, Vec<Field>)> = Vec::new();
        for (key, (row, excel)) in &excel_by_key {
            if bad_rows.contains(row) {
                continue;
            }
            let Some(item) = by_key.get(key.as_str()) else { continue };
            let a = &final_values[&item.id];
            let held_fields = held.get(key);
            let fields: Vec<Field> = synced
                .iter()
                .copied()
                .filter(|f| opt(a, *f) != opt(excel, *f) && !held_fields.is_some_and(|h| h.contains(f)))
                .collect();
            let is_new = created_rows.iter().any(|(_, k)| k == key);
            for &f in &fields {
                if !is_new && !plan.to_app.iter().any(|c| &c.key == key && c.field == f) {
                    plan.to_excel.push(FieldChange { key: key.clone(), title: item.title.clone(), field: f, from: opt(excel, f), to: opt(a, f) });
                }
            }
            if !fields.is_empty() || is_new {
                writes.push((*row, item, fields));
            }
        }
        plan.to_excel.sort_by_key(|c| (seq_of(&c.key), c.field));
        plan.to_app.sort_by_key(|c| (seq_of(&c.key), c.field));
        plan.errors.sort_by_key(|e| e.row);

        let nothing_to_write = plan.change_count() == 0 && append.is_empty() && remove_rows.is_empty();
        let nothing_to_apply = plan.to_app.is_empty() && plan.created_in_app.is_empty() && decisions.delete_keys.is_empty();
        if nothing_to_write && nothing_to_apply {
            plan.up_to_date = plan.conflicts.is_empty() && plan.errors.is_empty();
            drop(tx); // nothing changed in the app; the file is not rewritten
            if apply {
                // Edits outside the synced columns (notes, formatting) need no write, only a new hash.
                self.conn.execute(
                    "UPDATE sync_links SET last_sync_at = ?1, last_file_hash = ?2 WHERE project_id = ?3",
                    params![now(), clean_hash(&plan, hash), project_id],
                )?;
            }
            return Ok(plan);
        }
        if !apply {
            drop(tx); // rolls back
            return Ok(plan);
        }

        // Write the workbook: changed cells, Keys of new rows, appended and removed rows.
        let sheet = book.sheet_by_name_mut(&link.sheet_name).expect("checked above");
        for (row, item, fields) in &writes {
            let values = &final_values[&item.id];
            for f in fields {
                write_value(sheet, columns[f], *row, *f, values.get(f));
            }
            write_updated(sheet, *row, item, &others);
        }
        for (row, key) in &created_rows {
            if !bad_rows.contains(row) {
                let mut only_key = BTreeMap::new();
                only_key.insert(Field::Key, key_col);
                write_row(sheet, *row, key, &Values::new(), &only_key);
            }
        }
        let first_free = rows.iter().map(|r| r.row).max().unwrap_or(1) + 1;
        for (next_row, key) in (first_free..).zip(append.iter()) {
            let item = by_key[key.as_str()];
            write_row(sheet, next_row, key, &final_values[&item.id], &columns);
            write_updated(sheet, next_row, item, &others);
        }
        remove_rows.sort_unstable();
        for row in remove_rows.iter().rev() {
            sheet.remove_row(*row, 1);
        }

        let (members, states, sprints) = (self.members(project_id)?, self.states(project_id)?, self.sprints(project_id)?);
        let project = self.project(project_id)?;
        let column_map = self.column_map(project_id)?;
        let ctx = Context {
            project: &project,
            items: &after,
            members: &members,
            states: &states,
            sprints: &sprints,
            values: &final_values,
            sheet: &link.sheet_name,
            column_map: &column_map,
        };
        refresh_generated(&mut book, &ctx);

        plan.backup_path = Some(backup(&path)?.to_string_lossy().into_owned());
        let new_bytes = save_atomically(&book, &path)?;

        // The new baseline: what both sides now hold, except fields and rows left alone.
        tx.execute("DELETE FROM sync_baseline WHERE project_id = ?1", [project_id])?;
        for item in &after {
            let mut values = final_values[&item.id].clone();
            let bad = excel_by_key.get(&item.key).is_some_and(|(row, _)| bad_rows.contains(row))
                || rows.iter().any(|r| r.key.as_deref() == Some(item.key.as_str()) && bad_rows.contains(&r.row));
            if bad {
                match baseline.get(&item.key) {
                    Some(old) => values = old.clone(),
                    None => continue,
                }
            } else if let Some(fields) = held.get(&item.key) {
                for f in fields {
                    match baseline.get(&item.key).and_then(|b| b.get(f)) {
                        Some(v) => values.insert(*f, v.clone()),
                        None => values.remove(f),
                    };
                }
            }
            tx.execute(
                "INSERT INTO sync_baseline (project_id, item_key, values_json) VALUES (?1, ?2, ?3)",
                params![project_id, item.key, serde_json::to_string(&values).expect("values serialise")],
            )?;
        }
        tx.execute(
            "UPDATE sync_links SET last_sync_at = ?1, last_file_hash = ?2 WHERE project_id = ?3",
            params![now(), clean_hash(&plan, file_hash(&new_bytes)), project_id],
        )?;
        tx.commit()?;
        self.record_snapshots(project_id)?;
        Ok(plan)
    }
}

/// The file hash to store after applying: none while conflicts or skipped rows remain, so the
/// status keeps saying the file needs a sync instead of Synced.
fn clean_hash(plan: &SyncPlan, hash: String) -> Option<String> {
    (plan.conflicts.is_empty() && plan.errors.is_empty()).then_some(hash)
}

fn seq_of(key: &str) -> i64 {
    key.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(i64::MAX)
}
