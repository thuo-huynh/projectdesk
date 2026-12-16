//! Work items: create, edit field by field with an activity log, delete, and the detail panel.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::domain::{
    Activity, ChangeSource, Health, NewWorkItem, Priority, StateGroup, WorkItem, WorkItemChange, WorkItemDetail,
    WorkItemType,
};
use crate::health;
use crate::store::{clean_date, clean_text, enum_column, invalid, new_id, now, Error, Result, Store};

/// Sub-items go at most three levels deep (SPEC 4.3).
const MAX_LEVELS: usize = 3;

pub(crate) const ITEM_SELECT: &str = "SELECT w.id, p.identifier || '-' || w.seq, w.seq, w.type, w.title, w.state_id, s.name, s.grp,
        w.priority, w.assignee_id, m.name, w.parent_id, w.cycle_id, c.name, w.start_date, w.due_date,
        w.actual_start, w.completed_at, w.estimate_hours, w.spent_hours, w.estimate_points, w.progress,
        w.sort_order, w.updated_at
     FROM work_items w
     JOIN projects p ON p.id = w.project_id
     JOIN states s ON s.id = w.state_id
     LEFT JOIN members m ON m.id = w.assignee_id
     LEFT JOIN cycles c ON c.id = w.cycle_id";

pub(crate) fn item_from_row(r: &Row) -> rusqlite::Result<WorkItem> {
    Ok(WorkItem {
        id: r.get(0)?,
        key: r.get(1)?,
        seq: r.get(2)?,
        kind: enum_column!(r, 3, WorkItemType, "work item type"),
        title: r.get(4)?,
        state_id: r.get(5)?,
        state: r.get(6)?,
        state_group: enum_column!(r, 7, StateGroup, "state group"),
        priority: enum_column!(r, 8, Priority, "priority"),
        assignee_id: r.get(9)?,
        assignee: r.get(10)?,
        parent_id: r.get(11)?,
        sprint_id: r.get(12)?,
        sprint: r.get(13)?,
        planned_start: r.get(14)?,
        planned_end: r.get(15)?,
        actual_start: r.get(16)?,
        actual_end: r.get(17)?,
        estimate_hours: r.get(18)?,
        spent_hours: r.get(19)?,
        estimate_points: r.get(20)?,
        progress: r.get(21)?,
        derived_progress: 0,
        sort_order: r.get(22)?,
        health: Health::OnTrack,
        variance_days: 0,
        updated_at: r.get(23)?,
    })
}

/// A work item's raw row, before names and health are filled in.
struct Raw {
    project_id: String,
    item: WorkItem,
}

fn raw(conn: &Connection, item_id: &str) -> Result<Raw> {
    conn.query_row(
        &format!("{ITEM_SELECT} WHERE w.id = ?1 AND w.deleted_at IS NULL"),
        [item_id],
        item_from_row,
    )
    .optional()?
    .map(|item| -> Result<Raw> {
        let project_id = conn.query_row("SELECT project_id FROM work_items WHERE id = ?1", [item_id], |r| r.get(0))?;
        Ok(Raw { project_id, item })
    })
    .transpose()?
    .ok_or(Error::NotFound("work item"))
}

/// One column update: (column, field name for the log, old display value, new display value, stored value).
type Write = (&'static str, &'static str, Option<String>, Option<String>, rusqlite::types::Value);

fn check_non_negative(value: Option<f64>, what: &str) -> Result<()> {
    if value.is_some_and(|v| v < 0.0 || v.is_nan()) {
        return invalid(format!("{what} cannot be negative"));
    }
    Ok(())
}

fn fmt_number(value: Option<f64>) -> Option<String> {
    value.map(|v| if v.fract() == 0.0 { format!("{v:.0}") } else { v.to_string() })
}

impl Store {
    /// A project's live work items, in key order, with Health and derived progress.
    pub fn work_items(&self, project_id: &str) -> Result<Vec<WorkItem>> {
        let mut stmt = self
            .conn
            .prepare(&format!("{ITEM_SELECT} WHERE w.project_id = ?1 AND w.deleted_at IS NULL ORDER BY w.seq"))?;
        let mut items: Vec<WorkItem> = stmt.query_map([project_id], item_from_row)?.collect::<rusqlite::Result<_>>()?;
        health::finish(&mut items, self.today());
        Ok(items)
    }

    pub fn work_item(&self, item_id: &str) -> Result<WorkItem> {
        let raw = raw(&self.conn, item_id)?;
        self.work_items(&raw.project_id)?
            .into_iter()
            .find(|i| i.id == item_id)
            .ok_or(Error::NotFound("work item"))
    }

    /// Finds a live work item by its key (MBK-12).
    pub fn work_item_by_key(&self, project_id: &str, key: &str) -> Result<Option<WorkItem>> {
        Ok(self.work_items(project_id)?.into_iter().find(|i| i.key.eq_ignore_ascii_case(key.trim())))
    }

    pub fn work_item_detail(&self, item_id: &str) -> Result<WorkItemDetail> {
        let raw = raw(&self.conn, item_id)?;
        let items = self.work_items(&raw.project_id)?;
        let item = items.iter().find(|i| i.id == item_id).cloned().ok_or(Error::NotFound("work item"))?;
        let children = items.iter().filter(|i| i.parent_id.as_deref() == Some(item_id)).cloned().collect();
        let description = self.conn.query_row("SELECT description FROM work_items WHERE id = ?1", [item_id], |r| r.get(0))?;
        let (predecessors, successors) = self.dependency_links(item_id)?;
        Ok(WorkItemDetail { item, description, children, predecessors, successors })
    }

    /// Creates a work item with the next key. Keys are never reused, even after deletes.
    pub fn create_work_item(&mut self, project_id: &str, new: NewWorkItem) -> Result<WorkItem> {
        let title = new.title.trim().to_string();
        if title.is_empty() {
            return invalid("A work item needs a title");
        }
        self.project(project_id)?;
        let state_id = match new.state_id {
            Some(id) => id,
            None => self.conn.query_row(
                "SELECT id FROM states WHERE project_id = ?1 ORDER BY is_default DESC, sort_order LIMIT 1",
                [project_id],
                |r| r.get(0),
            )?,
        };
        let today = self.today_iso();
        let tx = self.conn.transaction()?;
        let kind = new.kind.unwrap_or(WorkItemType::Task);
        let id = insert_item(&tx, project_id, &title, kind, &state_id, None)?;
        let changes = [
            WorkItemChange::State(state_id),
            WorkItemChange::Assignee(new.assignee_id),
            WorkItemChange::Parent(new.parent_id),
            WorkItemChange::Sprint(new.sprint_id),
            WorkItemChange::PlannedStart(new.planned_start),
            WorkItemChange::PlannedEnd(new.planned_end),
            WorkItemChange::EstimateHours(new.estimate_hours),
            WorkItemChange::EstimatePoints(new.estimate_points),
        ];
        for change in changes {
            apply_change(&tx, &id, change, ChangeSource::App, &today, false)?;
        }
        record(&tx, &id, project_id, "created", None, Some(&title), ChangeSource::App)?;
        tx.commit()?;
        self.record_snapshots(project_id)?;
        self.work_item(&id)
    }

    /// Changes one field, records old and new values in the activity log, and returns the item.
    pub fn update_work_item(&mut self, item_id: &str, change: WorkItemChange) -> Result<WorkItem> {
        let today = self.today_iso();
        let tx = self.conn.transaction()?;
        let project_id = raw(&tx, item_id)?.project_id;
        apply_change(&tx, item_id, change, ChangeSource::App, &today, true)?;
        tx.commit()?;
        self.record_snapshots(&project_id)?;
        self.work_item(item_id)
    }

    /// Applies the same change to several work items at once (bulk actions).
    pub fn update_work_items(&mut self, item_ids: &[String], change: WorkItemChange) -> Result<Vec<WorkItem>> {
        let today = self.today_iso();
        let tx = self.conn.transaction()?;
        let mut projects = Vec::new();
        for id in item_ids {
            projects.push(raw(&tx, id)?.project_id);
            apply_change(&tx, id, change.clone(), ChangeSource::App, &today, true)?;
        }
        tx.commit()?;
        projects.dedup();
        for project_id in projects {
            self.record_snapshots(&project_id)?;
        }
        item_ids.iter().map(|id| self.work_item(id)).collect()
    }

    /// Soft-deletes work items (sync needs the tombstone). Their children move up to the parent.
    pub fn delete_work_items(&mut self, item_ids: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        let mut projects = Vec::new();
        for id in item_ids {
            projects.push(raw(&tx, id)?.project_id);
            soft_delete(&tx, id, ChangeSource::App)?;
        }
        tx.commit()?;
        projects.dedup();
        for project_id in projects {
            self.record_snapshots(&project_id)?;
        }
        Ok(())
    }

    /// Brings back a soft-deleted work item, used by Undo.
    pub fn restore_work_item(&mut self, item_id: &str) -> Result<WorkItem> {
        let changed = self.conn.execute(
            "UPDATE work_items SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NOT NULL",
            params![now(), item_id],
        )?;
        if changed == 0 {
            return Err(Error::NotFound("deleted work item"));
        }
        let project_id = raw(&self.conn, item_id)?.project_id;
        self.record_snapshots(&project_id)?;
        self.work_item(item_id)
    }

    /// A work item's change history, newest first.
    pub fn activity(&self, item_id: &str) -> Result<Vec<Activity>> {
        let mut stmt = self.conn.prepare(
            "SELECT field, old_value, new_value, source, at FROM activity WHERE work_item_id = ?1 ORDER BY at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([item_id], |r| {
            Ok(Activity {
                field: r.get(0)?,
                old_value: r.get(1)?,
                new_value: r.get(2)?,
                source: enum_column!(r, 3, ChangeSource, "change source"),
                at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Inserts a bare work item with the project's next key. `seq` reuses a key number (import only).
pub(crate) fn insert_item(
    conn: &Connection,
    project_id: &str,
    title: &str,
    kind: WorkItemType,
    state_id: &str,
    seq: Option<i64>,
) -> Result<String> {
    let id = new_id();
    let seq: i64 = match seq {
        Some(seq) => {
            conn.execute("UPDATE projects SET next_seq = MAX(next_seq, ?1 + 1) WHERE id = ?2", params![seq, project_id])?;
            seq
        }
        None => conn.query_row(
            "UPDATE projects SET next_seq = next_seq + 1 WHERE id = ?1 RETURNING next_seq - 1",
            [project_id],
            |r| r.get(0),
        )?,
    };
    let order: f64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM work_items WHERE project_id = ?1",
        [project_id],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO work_items (id, project_id, seq, type, title, state_id, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![id, project_id, seq, kind.as_str(), title, state_id, order, now()],
    )?;
    Ok(id)
}

/// Soft-deletes one work item: children move up to its parent and its dependencies go.
pub(crate) fn soft_delete(conn: &Connection, item_id: &str, source: ChangeSource) -> Result<()> {
    let raw = raw(conn, item_id)?;
    conn.execute("UPDATE work_items SET parent_id = ?1 WHERE parent_id = ?2", params![raw.item.parent_id, item_id])?;
    conn.execute("DELETE FROM dependencies WHERE predecessor_id = ?1 OR successor_id = ?1", [item_id])?;
    conn.execute("UPDATE work_items SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![now(), item_id])?;
    record(conn, item_id, &raw.project_id, "deleted", Some(&raw.item.title), None, source)
}

pub(crate) fn record(
    conn: &Connection,
    item_id: &str,
    project_id: &str,
    field: &str,
    old: Option<&str>,
    new: Option<&str>,
    source: ChangeSource,
) -> Result<()> {
    conn.execute(
        "INSERT INTO activity (id, work_item_id, project_id, field, old_value, new_value, source, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![new_id(), item_id, project_id, field, old, new, source.as_str(), now()],
    )?;
    Ok(())
}

fn name_of(conn: &Connection, sql: &str, id: &Option<String>) -> Result<Option<String>> {
    match id {
        Some(id) => Ok(conn.query_row(sql, [id], |r| r.get(0)).optional()?),
        None => Ok(None),
    }
}

/// Validates and applies one change inside a transaction, recording activity when `log` is set
/// and the value actually changed. Moving into a started state sets the actual start; into a
/// completed state sets the actual end; out of it clears the actual end.
pub(crate) fn apply_change(
    conn: &Connection,
    item_id: &str,
    change: WorkItemChange,
    source: ChangeSource,
    today: &str,
    log: bool,
) -> Result<()> {
    let Raw { project_id, item } = raw(conn, item_id)?;
    let is_milestone = |kind: WorkItemType| kind == WorkItemType::Milestone;
    // (column, field name for the log, old display, new display, new stored value)
    let mut writes: Vec<Write> = Vec::new();

    match change {
        WorkItemChange::Title(title) => {
            let title = title.trim().to_string();
            if title.is_empty() {
                return invalid("A work item needs a title");
            }
            writes.push(("title", "title", Some(item.title), Some(title.clone()), title.into()));
        }
        WorkItemChange::Description(text) => {
            let old: Option<String> = conn.query_row("SELECT description FROM work_items WHERE id = ?1", [item_id], |r| r.get(0))?;
            let text = clean_text(text);
            writes.push(("description", "description", old, text.clone(), text.into()));
        }
        WorkItemChange::Kind(kind) => {
            if is_milestone(kind) {
                let has_children: bool = conn.query_row(
                    "SELECT EXISTS (SELECT 1 FROM work_items WHERE parent_id = ?1 AND deleted_at IS NULL)",
                    [item_id],
                    |r| r.get(0),
                )?;
                if has_children {
                    return invalid("A milestone cannot have sub-items");
                }
                if item.estimate_hours.is_some() || item.estimate_points.is_some() {
                    return invalid("A milestone has no estimate. Clear the estimate first.");
                }
                if item.planned_start.is_some() {
                    writes.push(("start_date", "plannedStart", item.planned_start.clone(), None, rusqlite::types::Value::Null));
                }
            }
            writes.push(("type", "type", Some(item.kind.as_str().into()), Some(kind.as_str().into()), kind.as_str().to_string().into()));
        }
        WorkItemChange::State(state_id) => {
            let target: Option<(String, String)> = conn
                .query_row(
                    "SELECT name, grp FROM states WHERE id = ?1 AND project_id = ?2",
                    params![state_id, project_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((name, grp)) = target else { return invalid("That state is not in this project") };
            let group = StateGroup::parse(&grp).ok_or_else(|| Error::Invalid(format!("unknown state group {grp}")))?;
            if state_id != item.state_id {
                writes.push(("state_id", "state", Some(item.state.clone()), Some(name), state_id.into()));
                let started = matches!(group, StateGroup::Started | StateGroup::Completed);
                if started && item.actual_start.is_none() {
                    writes.push(("actual_start", "actualStart", None, Some(today.into()), today.to_string().into()));
                }
                if group == StateGroup::Completed && item.state_group != StateGroup::Completed {
                    writes.push(("completed_at", "actualEnd", item.actual_end.clone(), Some(today.into()), today.to_string().into()));
                }
                if group != StateGroup::Completed && item.actual_end.is_some() {
                    writes.push(("completed_at", "actualEnd", item.actual_end.clone(), None, rusqlite::types::Value::Null));
                }
            }
        }
        WorkItemChange::Priority(p) => {
            writes.push(("priority", "priority", Some(item.priority.as_str().into()), Some(p.as_str().into()), p.as_str().to_string().into()));
        }
        WorkItemChange::Assignee(member_id) => {
            if let Some(member_id) = &member_id {
                let in_project: bool = conn.query_row(
                    "SELECT EXISTS (SELECT 1 FROM project_members WHERE project_id = ?1 AND member_id = ?2)",
                    params![project_id, member_id],
                    |r| r.get(0),
                )?;
                if !in_project {
                    return invalid("That member is not in this project");
                }
            }
            let new_name = name_of(conn, "SELECT name FROM members WHERE id = ?1", &member_id)?;
            writes.push(("assignee_id", "assignee", item.assignee.clone(), new_name, member_id.into()));
        }
        WorkItemChange::Parent(parent_id) => {
            if let Some(parent_id) = &parent_id {
                check_parent(conn, &project_id, item_id, parent_id)?;
            }
            let old_key = name_of(conn, "SELECT p.identifier || '-' || w.seq FROM work_items w JOIN projects p ON p.id = w.project_id WHERE w.id = ?1", &item.parent_id)?;
            let new_key = name_of(conn, "SELECT p.identifier || '-' || w.seq FROM work_items w JOIN projects p ON p.id = w.project_id WHERE w.id = ?1", &parent_id)?;
            writes.push(("parent_id", "parent", old_key, new_key, parent_id.into()));
        }
        WorkItemChange::Sprint(sprint_id) => {
            let new_name = match &sprint_id {
                Some(id) => {
                    let name: Option<String> = conn
                        .query_row("SELECT name FROM cycles WHERE id = ?1 AND project_id = ?2", params![id, project_id], |r| r.get(0))
                        .optional()?;
                    Some(name.ok_or_else(|| Error::Invalid("That sprint is not in this project".into()))?)
                }
                None => None,
            };
            writes.push(("cycle_id", "sprint", item.sprint.clone(), new_name, sprint_id.into()));
        }
        WorkItemChange::PlannedStart(date) => {
            let date = clean_date(date)?;
            if date.is_some() && is_milestone(item.kind) {
                return invalid("A milestone has only a planned end date");
            }
            if let (Some(s), Some(e)) = (&date, &item.planned_end) {
                if e < s {
                    return invalid("The planned end is before the planned start");
                }
            }
            writes.push(("start_date", "plannedStart", item.planned_start.clone(), date.clone(), date.into()));
        }
        WorkItemChange::PlannedEnd(date) => {
            let date = clean_date(date)?;
            if let (Some(s), Some(e)) = (&item.planned_start, &date) {
                if e < s {
                    return invalid("The planned end is before the planned start");
                }
            }
            writes.push(("due_date", "plannedEnd", item.planned_end.clone(), date.clone(), date.into()));
        }
        WorkItemChange::ActualStart(date) => {
            let date = clean_date(date)?;
            if let (Some(s), Some(e)) = (&date, &item.actual_end) {
                if e < s {
                    return invalid("The actual end is before the actual start");
                }
            }
            writes.push(("actual_start", "actualStart", item.actual_start.clone(), date.clone(), date.into()));
        }
        WorkItemChange::ActualEnd(date) => {
            let date = clean_date(date)?;
            if let (Some(s), Some(e)) = (&item.actual_start, &date) {
                if e < s {
                    return invalid("The actual end is before the actual start");
                }
            }
            writes.push(("completed_at", "actualEnd", item.actual_end.clone(), date.clone(), date.into()));
        }
        WorkItemChange::EstimateHours(hours) => {
            check_non_negative(hours, "The estimate")?;
            if hours.is_some() && is_milestone(item.kind) {
                return invalid("A milestone has no estimate");
            }
            writes.push(("estimate_hours", "estimateHours", fmt_number(item.estimate_hours), fmt_number(hours), hours.into()));
        }
        WorkItemChange::SpentHours(hours) => {
            check_non_negative(hours, "Spent hours")?;
            writes.push(("spent_hours", "spentHours", fmt_number(item.spent_hours), fmt_number(hours), hours.into()));
        }
        WorkItemChange::EstimatePoints(points) => {
            check_non_negative(points, "Points")?;
            if points.is_some() && is_milestone(item.kind) {
                return invalid("A milestone has no estimate");
            }
            writes.push(("estimate_points", "estimatePoints", fmt_number(item.estimate_points), fmt_number(points), points.into()));
        }
        WorkItemChange::Progress(progress) => {
            if progress.is_some_and(|p| !(0..=100).contains(&p)) {
                return invalid("Progress is between 0 and 100");
            }
            writes.push(("progress", "progress", item.progress.map(|p| p.to_string()), progress.map(|p| p.to_string()), progress.into()));
        }
        WorkItemChange::SortOrder(order) => {
            conn.execute("UPDATE work_items SET sort_order = ?1 WHERE id = ?2", params![order, item_id])?;
            return Ok(());
        }
    }

    let stamp = now();
    for (column, field, old, new, value) in writes {
        if old == new {
            continue;
        }
        conn.execute(
            &format!("UPDATE work_items SET {column} = ?1, updated_at = ?2 WHERE id = ?3"),
            params![value, stamp, item_id],
        )?;
        if log {
            record(conn, item_id, &project_id, field, old.as_deref(), new.as_deref(), source)?;
        }
    }
    Ok(())
}

/// A parent must be in the same project, must not be a milestone, must not be the item or one of
/// its descendants, and the result must stay within three levels.
fn check_parent(conn: &Connection, project_id: &str, item_id: &str, parent_id: &str) -> Result<()> {
    if parent_id == item_id {
        return invalid("A work item cannot be its own parent");
    }
    let parent: Option<(String, String)> = conn
        .query_row(
            "SELECT project_id, type FROM work_items WHERE id = ?1 AND deleted_at IS NULL",
            [parent_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((parent_project, parent_type)) = parent else { return invalid("That parent does not exist") };
    if parent_project != project_id {
        return invalid("The parent is in another project");
    }
    if parent_type == WorkItemType::Milestone.as_str() {
        return invalid("A milestone cannot have sub-items");
    }
    // Levels above the new parent, counting the parent itself.
    let mut ancestors = Vec::new();
    let mut cursor = Some(parent_id.to_string());
    while let Some(id) = cursor {
        if id == item_id {
            return invalid("A work item cannot be moved under its own sub-item");
        }
        ancestors.push(id.clone());
        cursor = conn.query_row("SELECT parent_id FROM work_items WHERE id = ?1", [&id], |r| r.get(0))?;
        if ancestors.len() > MAX_LEVELS + 1 {
            break;
        }
    }
    let below = subtree_height(conn, item_id, 0)?;
    if ancestors.len() + below > MAX_LEVELS {
        return invalid("Sub-items go at most three levels deep");
    }
    Ok(())
}

/// 1 for a leaf, 2 with children, and so on.
fn subtree_height(conn: &Connection, item_id: &str, depth: usize) -> Result<usize> {
    if depth > MAX_LEVELS + 1 {
        return Ok(depth);
    }
    let mut stmt = conn.prepare("SELECT id FROM work_items WHERE parent_id = ?1 AND deleted_at IS NULL")?;
    let children: Vec<String> = stmt.query_map([item_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut height = 1;
    for child in children {
        height = height.max(1 + subtree_height(conn, &child, depth + 1)?);
    }
    Ok(height)
}
