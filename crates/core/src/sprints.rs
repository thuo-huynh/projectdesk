//! Sprints, daily burndown snapshots and sprint completion (SPEC 4.7).

use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension, Row};

use crate::domain::{
    BurndownDay, BurndownUnit, MemberProgress, NewSprint, Sprint, SprintChange, SprintStatus, SprintSummary, StateGroup,
    UnfinishedWork, WorkItem, WorkItemType,
};
use crate::store::{add_days, days_between, enum_column, invalid, new_id, now, parse_date, Error, Result, Store};

fn sprint_from_row(r: &Row) -> rusqlite::Result<Sprint> {
    Ok(Sprint {
        id: r.get(0)?,
        name: r.get(1)?,
        goal: r.get(2)?,
        start_date: r.get(3)?,
        end_date: r.get(4)?,
        status: enum_column!(r, 5, SprintStatus, "sprint status"),
    })
}

/// Work that counts towards a sprint's scope: not cancelled, and not an epic or milestone.
fn in_scope(item: &WorkItem) -> bool {
    item.state_group != StateGroup::Cancelled && !matches!(item.kind, WorkItemType::Epic | WorkItemType::Milestone)
}

fn is_done(item: &WorkItem) -> bool {
    item.state_group == StateGroup::Completed
}

impl Store {
    /// A project's sprints by start date.
    pub fn sprints(&self, project_id: &str) -> Result<Vec<Sprint>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, goal, start_date, end_date, status FROM cycles WHERE project_id = ?1 ORDER BY start_date, name",
        )?;
        let rows = stmt.query_map([project_id], sprint_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn sprint(&self, sprint_id: &str) -> Result<Sprint> {
        self.conn
            .query_row(
                "SELECT id, name, goal, start_date, end_date, status FROM cycles WHERE id = ?1",
                [sprint_id],
                sprint_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound("sprint"))
    }

    fn sprint_project(&self, sprint_id: &str) -> Result<String> {
        self.conn
            .query_row("SELECT project_id FROM cycles WHERE id = ?1", [sprint_id], |r| r.get(0))
            .optional()?
            .ok_or(Error::NotFound("sprint"))
    }

    pub fn create_sprint(&mut self, project_id: &str, new: NewSprint) -> Result<Sprint> {
        self.project(project_id)?;
        let name = new.name.trim().to_string();
        if name.is_empty() {
            return invalid("A sprint needs a name");
        }
        check_range(&new.start_date, &new.end_date)?;
        self.check_sprint_name(project_id, &name, None)?;
        let id = new_id();
        self.conn.execute(
            "INSERT INTO cycles (id, project_id, name, goal, start_date, end_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id, project_id, name, new.goal, new.start_date, new.end_date, now()],
        )?;
        self.sprint(&id)
    }

    pub fn update_sprint(&mut self, sprint_id: &str, change: SprintChange) -> Result<Sprint> {
        let sprint = self.sprint(sprint_id)?;
        let project_id = self.sprint_project(sprint_id)?;
        let (column, value): (&str, Option<String>) = match change {
            SprintChange::Name(name) => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return invalid("A sprint needs a name");
                }
                self.check_sprint_name(&project_id, &name, Some(sprint_id))?;
                ("name", Some(name))
            }
            SprintChange::Goal(goal) => ("goal", goal.filter(|g| !g.trim().is_empty())),
            SprintChange::StartDate(d) => {
                check_range(&d, &sprint.end_date)?;
                ("start_date", Some(d))
            }
            SprintChange::EndDate(d) => {
                check_range(&sprint.start_date, &d)?;
                ("end_date", Some(d))
            }
        };
        let tx = self.conn.transaction()?;
        tx.execute(&format!("UPDATE cycles SET {column} = ?1, updated_at = ?2 WHERE id = ?3"), params![value, now(), sprint_id])?;
        if column == "name" {
            // The Sprint column of its work items now reads differently in the linked workbook.
            tx.execute("UPDATE work_items SET updated_at = ?1 WHERE cycle_id = ?2", params![now(), sprint_id])?;
        }
        tx.commit()?;
        self.sprint(sprint_id)
    }

    /// Makes a sprint the active one. A project has at most one active sprint.
    pub fn start_sprint(&mut self, sprint_id: &str) -> Result<Sprint> {
        let project_id = self.sprint_project(sprint_id)?;
        if let Some(active) = self.sprints(&project_id)?.into_iter().find(|s| s.status == SprintStatus::Active) {
            if active.id != sprint_id {
                return invalid(format!("{} is still active. Complete it first.", active.name));
            }
        }
        self.conn.execute("UPDATE cycles SET status = 'active', updated_at = ?1 WHERE id = ?2", params![now(), sprint_id])?;
        self.record_snapshots(&project_id)?;
        self.sprint(sprint_id)
    }

    /// Completes a sprint. Unfinished work moves to the next upcoming sprint or back to the backlog
    /// (no sprint). Returns how many work items moved.
    pub fn complete_sprint(&mut self, sprint_id: &str, unfinished: UnfinishedWork) -> Result<usize> {
        let project_id = self.sprint_project(sprint_id)?;
        let sprint = self.sprint(sprint_id)?;
        if sprint.status == SprintStatus::Completed {
            return invalid("This sprint is already completed");
        }
        self.record_snapshots(&project_id)?;
        let target = match unfinished {
            UnfinishedWork::Backlog => None,
            UnfinishedWork::NextSprint => {
                let next = self
                    .sprints(&project_id)?
                    .into_iter()
                    .find(|s| s.status == SprintStatus::Upcoming && s.id != sprint_id && s.start_date >= sprint.start_date)
                    .ok_or_else(|| Error::Invalid("There is no upcoming sprint to move the work to".into()))?;
                Some(next.id)
            }
        };
        let moving: Vec<String> = self
            .work_items(&project_id)?
            .into_iter()
            .filter(|i| i.sprint_id.as_deref() == Some(sprint_id))
            .filter(|i| !matches!(i.state_group, StateGroup::Completed | StateGroup::Cancelled))
            .map(|i| i.id)
            .collect();
        if !moving.is_empty() {
            self.update_work_items(&moving, crate::domain::WorkItemChange::Sprint(target))?;
        }
        self.conn.execute("UPDATE cycles SET status = 'completed', updated_at = ?1 WHERE id = ?2", params![now(), sprint_id])?;
        Ok(moving.len())
    }

    /// Deletes a sprint; its work items keep their state and lose the sprint.
    pub fn delete_sprint(&mut self, sprint_id: &str) -> Result<()> {
        self.sprint(sprint_id)?;
        self.conn.execute("DELETE FROM cycles WHERE id = ?1", [sprint_id])?;
        Ok(())
    }

    /// Writes today's burndown snapshot for every active sprint of the project whose dates include today.
    pub fn record_snapshots(&mut self, project_id: &str) -> Result<()> {
        let today = self.today_iso();
        let active: Vec<Sprint> = self
            .sprints(project_id)?
            .into_iter()
            .filter(|s| s.status == SprintStatus::Active && s.start_date <= today && today <= s.end_date)
            .collect();
        if active.is_empty() {
            return Ok(());
        }
        let items = self.work_items(project_id)?;
        for sprint in active {
            let scope: Vec<&WorkItem> =
                items.iter().filter(|i| i.sprint_id.as_deref() == Some(sprint.id.as_str()) && in_scope(i)).collect();
            let points = |list: &mut dyn Iterator<Item = &&WorkItem>| list.map(|i| i.estimate_points.unwrap_or(0.0)).sum::<f64>();
            let total_points = points(&mut scope.iter());
            let done_points = points(&mut scope.iter().filter(|i| is_done(i)));
            let done_items = scope.iter().filter(|i| is_done(i)).count() as i64;
            self.conn.execute(
                "INSERT INTO cycle_snapshots (cycle_id, day, total_points, done_points, total_items, done_items)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (cycle_id, day) DO UPDATE SET total_points = excluded.total_points,
                   done_points = excluded.done_points, total_items = excluded.total_items, done_items = excluded.done_items",
                params![sprint.id, today, total_points, done_points, scope.len() as i64, done_items],
            )?;
        }
        Ok(())
    }

    /// Writes today's snapshot for every project (on app start).
    pub fn record_all_snapshots(&mut self) -> Result<()> {
        for project in self.projects()? {
            self.record_snapshots(&project.id)?;
        }
        Ok(())
    }

    /// One row per sprint day. Remaining work comes from the day's snapshot (or the last one before it);
    /// days after today have none. The ideal line runs from the first day's scope down to zero.
    pub fn burndown(&self, sprint_id: &str, unit: BurndownUnit) -> Result<Vec<BurndownDay>> {
        let sprint = self.sprint(sprint_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT day, total_points, done_points, total_items, done_items FROM cycle_snapshots WHERE cycle_id = ?1 ORDER BY day",
        )?;
        let snapshots: BTreeMap<String, (f64, f64)> = stmt
            .query_map([sprint_id], |r| {
                let day: String = r.get(0)?;
                let pair = match unit {
                    BurndownUnit::Points => (r.get::<_, Option<f64>>(1)?.unwrap_or(0.0), r.get::<_, Option<f64>>(2)?.unwrap_or(0.0)),
                    BurndownUnit::Items => (r.get::<_, Option<i64>>(3)?.unwrap_or(0) as f64, r.get::<_, Option<i64>>(4)?.unwrap_or(0) as f64),
                };
                Ok((day, pair))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let days = days_between(&sprint.start_date, &sprint.end_date)? + 1;
        let today = self.today_iso();
        let last_day = if sprint.status == SprintStatus::Completed { sprint.end_date.clone() } else { today };
        let first_total = snapshots.values().next().map(|(t, _)| *t).unwrap_or(0.0);
        let mut known: Option<(f64, f64)> = None;
        let mut rows = Vec::new();
        for offset in 0..days {
            let day = add_days(&sprint.start_date, offset)?;
            if let Some(snapshot) = snapshots.get(&day) {
                known = Some(*snapshot);
            } else if known.is_none() {
                known = snapshots.range(..day.clone()).next_back().map(|(_, v)| *v);
            }
            let reached = day <= last_day;
            let ideal = if days > 1 { first_total * (1.0 - offset as f64 / (days - 1) as f64) } else { 0.0 };
            rows.push(BurndownDay {
                day,
                remaining: known.filter(|_| reached).map(|(total, done)| total - done),
                total: known.filter(|_| reached).map(|(total, _)| total),
                ideal: (ideal * 100.0).round() / 100.0,
            });
        }
        Ok(rows)
    }

    /// Points left and done, scope, and progress per member for the sprint page.
    pub fn sprint_summary(&self, sprint_id: &str) -> Result<SprintSummary> {
        let sprint = self.sprint(sprint_id)?;
        let project_id = self.sprint_project(sprint_id)?;
        let items: Vec<WorkItem> = self
            .work_items(&project_id)?
            .into_iter()
            .filter(|i| i.sprint_id.as_deref() == Some(sprint_id) && in_scope(i))
            .collect();
        let points = |i: &WorkItem| i.estimate_points.unwrap_or(0.0);
        let mut per_member: BTreeMap<(usize, Option<String>), MemberProgress> = BTreeMap::new();
        let members = self.members(&project_id)?;
        for item in &items {
            let order = item
                .assignee_id
                .as_ref()
                .and_then(|id| members.iter().position(|m| &m.id == id))
                .unwrap_or(usize::MAX);
            let entry = per_member.entry((order, item.assignee_id.clone())).or_insert_with(|| MemberProgress {
                member_id: item.assignee_id.clone(),
                name: item.assignee.clone().unwrap_or_else(|| "Unassigned".into()),
                done_points: 0.0,
                total_points: 0.0,
            });
            entry.total_points += points(item);
            if is_done(item) {
                entry.done_points += points(item);
            }
        }
        Ok(SprintSummary {
            total_points: items.iter().map(points).sum(),
            done_points: items.iter().filter(|i| is_done(i)).map(points).sum(),
            total_items: items.len() as i64,
            done_items: items.iter().filter(|i| is_done(i)).count() as i64,
            per_member: per_member.into_values().collect(),
            sprint,
        })
    }

    fn check_sprint_name(&self, project_id: &str, name: &str, except: Option<&str>) -> Result<()> {
        let taken = self
            .sprints(project_id)?
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(name) && Some(s.id.as_str()) != except);
        if taken {
            return invalid(format!("There is already a sprint called \"{name}\""));
        }
        Ok(())
    }
}

fn check_range(start: &str, end: &str) -> Result<()> {
    if parse_date(end)? < parse_date(start)? {
        return invalid("The sprint ends before it starts");
    }
    Ok(())
}
