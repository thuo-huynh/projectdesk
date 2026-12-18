//! Finish-to-start dependencies and moving work items with their successors (SPEC 4.6).

use std::collections::{HashMap, HashSet, VecDeque};

use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::{ChangeSource, DateShift, Dependency, DependencyLink, WorkItemChange};
use crate::items::apply_change;
use crate::store::{add_days, clean_date, days_between, invalid, new_id, Error, Result, Store};

fn project_of(conn: &Connection, item_id: &str) -> Result<String> {
    conn.query_row("SELECT project_id FROM work_items WHERE id = ?1 AND deleted_at IS NULL", [item_id], |r| r.get(0))
        .optional()?
        .ok_or(Error::NotFound("work item"))
}

/// Whether `to` can be reached from `from` by following successors.
fn reaches(conn: &Connection, from: &str, to: &str) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT successor_id FROM dependencies WHERE predecessor_id = ?1")?;
    let mut seen = HashSet::new();
    let mut stack = vec![from.to_string()];
    while let Some(id) = stack.pop() {
        if id == to {
            return Ok(true);
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let next: Vec<String> = stmt.query_map([&id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        stack.extend(next);
    }
    Ok(false)
}

/// Adds a finish-to-start dependency inside a transaction. Rejects cycles and cross-project links.
pub(crate) fn add_dependency_in(conn: &Connection, predecessor_id: &str, successor_id: &str, lag_days: i64) -> Result<String> {
    if predecessor_id == successor_id {
        return invalid("A work item cannot depend on itself");
    }
    if project_of(conn, predecessor_id)? != project_of(conn, successor_id)? {
        return invalid("Both work items must be in the same project");
    }
    if reaches(conn, successor_id, predecessor_id)? {
        return invalid("That dependency would create a cycle");
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO dependencies (id, predecessor_id, successor_id, lag_days) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (predecessor_id, successor_id) DO UPDATE SET lag_days = excluded.lag_days",
        params![id, predecessor_id, successor_id, lag_days],
    )?;
    Ok(conn.query_row(
        "SELECT id FROM dependencies WHERE predecessor_id = ?1 AND successor_id = ?2",
        params![predecessor_id, successor_id],
        |r| r.get(0),
    )?)
}

impl Store {
    pub fn dependencies(&self, project_id: &str) -> Result<Vec<Dependency>> {
        let mut stmt = self.conn.prepare(
            "SELECT d.id, d.predecessor_id, d.successor_id, d.lag_days FROM dependencies d
             JOIN work_items w ON w.id = d.successor_id WHERE w.project_id = ?1 AND w.deleted_at IS NULL",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok(Dependency { id: r.get(0)?, predecessor_id: r.get(1)?, successor_id: r.get(2)?, lag_days: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn dependency_links(&self, item_id: &str) -> Result<(Vec<DependencyLink>, Vec<DependencyLink>)> {
        let query = |sql: &str| -> Result<Vec<DependencyLink>> {
            let mut stmt = self.conn.prepare(sql)?;
            let rows = stmt.query_map([item_id], |r| {
                Ok(DependencyLink {
                    dependency_id: r.get(0)?,
                    work_item_id: r.get(1)?,
                    key: r.get(2)?,
                    title: r.get(3)?,
                    lag_days: r.get(4)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let before = query(
            "SELECT d.id, w.id, p.identifier || '-' || w.seq, w.title, d.lag_days FROM dependencies d
             JOIN work_items w ON w.id = d.predecessor_id JOIN projects p ON p.id = w.project_id
             WHERE d.successor_id = ?1 AND w.deleted_at IS NULL ORDER BY w.seq",
        )?;
        let after = query(
            "SELECT d.id, w.id, p.identifier || '-' || w.seq, w.title, d.lag_days FROM dependencies d
             JOIN work_items w ON w.id = d.successor_id JOIN projects p ON p.id = w.project_id
             WHERE d.predecessor_id = ?1 AND w.deleted_at IS NULL ORDER BY w.seq",
        )?;
        Ok((before, after))
    }

    /// `successor` cannot start until `predecessor` has finished (plus `lag_days`).
    pub fn add_dependency(&mut self, predecessor_id: &str, successor_id: &str, lag_days: i64) -> Result<Dependency> {
        let tx = self.conn.transaction()?;
        let id = add_dependency_in(&tx, predecessor_id, successor_id, lag_days)?;
        // The successor's Depends on changed, so the linked workbook is behind.
        touch(&tx, successor_id)?;
        tx.commit()?;
        Ok(Dependency { id, predecessor_id: predecessor_id.into(), successor_id: successor_id.into(), lag_days })
    }

    pub fn remove_dependency(&mut self, dependency_id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let successor: Option<String> =
            tx.query_row("SELECT successor_id FROM dependencies WHERE id = ?1", [dependency_id], |r| r.get(0)).optional()?;
        tx.execute("DELETE FROM dependencies WHERE id = ?1", [dependency_id])?;
        if let Some(successor) = successor {
            touch(&tx, &successor)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Gives a work item new planned dates and pushes its successors later where a dependency
    /// would otherwise be broken. Returns every date change, so the caller can undo them.
    pub fn move_work_item(&mut self, item_id: &str, start: Option<String>, end: Option<String>) -> Result<Vec<DateShift>> {
        let (start, end) = (clean_date(start)?, clean_date(end)?);
        if let (Some(s), Some(e)) = (&start, &end) {
            if e < s {
                return invalid("The planned end is before the planned start");
            }
        }
        let project_id = project_of(&self.conn, item_id)?;
        let items: HashMap<String, (String, Option<String>, Option<String>)> = self
            .work_items(&project_id)?
            .into_iter()
            .map(|i| (i.id, (i.key, i.planned_start, i.planned_end)))
            .collect();
        let deps = self.dependencies(&project_id)?;
        let mut dates: HashMap<String, (Option<String>, Option<String>)> =
            items.iter().map(|(id, (_, s, e))| (id.clone(), (s.clone(), e.clone()))).collect();
        dates.insert(item_id.to_string(), (start, end));

        let mut queue = VecDeque::from([item_id.to_string()]);
        let mut guard = 0;
        while let Some(pred) = queue.pop_front() {
            guard += 1;
            if guard > 10_000 {
                return invalid("The dependency chain is too long to move");
            }
            let (ps, pe) = dates[&pred].clone();
            let Some(pred_finish) = pe.or(ps) else { continue };
            for dep in deps.iter().filter(|d| d.predecessor_id == pred) {
                let Some((ss, se)) = dates.get(&dep.successor_id).cloned() else { continue };
                let Some(succ_begin) = ss.clone().or(se.clone()) else { continue };
                // A milestone (no start) may fall on the predecessor's last day; work starts the day after.
                let gap = if ss.is_some() { 1 } else { 0 };
                let earliest = add_days(&pred_finish, gap + dep.lag_days)?;
                let push = days_between(&succ_begin, &earliest)?;
                if push > 0 {
                    let shift = |d: Option<String>| d.map(|d| add_days(&d, push)).transpose();
                    dates.insert(dep.successor_id.clone(), (shift(ss)?, shift(se)?));
                    queue.push_back(dep.successor_id.clone());
                }
            }
        }

        let mut shifts = Vec::new();
        for (id, (key, old_start, old_end)) in &items {
            let (new_start, new_end) = &dates[id];
            if (old_start, old_end) != (new_start, new_end) {
                shifts.push(DateShift {
                    work_item_id: id.clone(),
                    key: key.clone(),
                    old_start: old_start.clone(),
                    old_end: old_end.clone(),
                    new_start: new_start.clone(),
                    new_end: new_end.clone(),
                });
            }
        }
        shifts.sort_by_key(|s| s.key.split('-').nth(1).and_then(|n| n.parse::<i64>().ok()));
        self.apply_shifts(&shifts, false)?;
        Ok(shifts)
    }

    /// Puts back the dates from `move_work_item` (Undo).
    pub fn undo_shifts(&mut self, shifts: &[DateShift]) -> Result<()> {
        self.apply_shifts(shifts, true)
    }

    fn apply_shifts(&mut self, shifts: &[DateShift], undo: bool) -> Result<()> {
        let today = self.today_iso();
        let tx = self.conn.transaction()?;
        for s in shifts {
            let (start, end) = if undo { (&s.old_start, &s.old_end) } else { (&s.new_start, &s.new_end) };
            // Clear first so the start/end order check never sees a half-moved item.
            tx.execute("UPDATE work_items SET start_date = NULL, due_date = NULL WHERE id = ?1", [&s.work_item_id])?;
            let (old_start, old_end) = if undo { (&s.new_start, &s.new_end) } else { (&s.old_start, &s.old_end) };
            apply_change(&tx, &s.work_item_id, WorkItemChange::PlannedEnd(end.clone()), ChangeSource::App, &today, false)?;
            apply_change(&tx, &s.work_item_id, WorkItemChange::PlannedStart(start.clone()), ChangeSource::App, &today, false)?;
            let project_id = project_of(&tx, &s.work_item_id)?;
            if old_start != start {
                crate::items::record(&tx, &s.work_item_id, &project_id, "plannedStart", old_start.as_deref(), start.as_deref(), ChangeSource::App)?;
            }
            if old_end != end {
                crate::items::record(&tx, &s.work_item_id, &project_id, "plannedEnd", old_end.as_deref(), end.as_deref(), ChangeSource::App)?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

/// Marks a work item as changed in the app without changing a field, e.g. when its Depends on did.
fn touch(conn: &Connection, item_id: &str) -> Result<()> {
    conn.execute("UPDATE work_items SET updated_at = ?1 WHERE id = ?2", rusqlite::params![crate::store::now(), item_id])?;
    Ok(())
}
