//! Projects and their states.

use rusqlite::{params, OptionalExtension, Row, Transaction};

use crate::domain::{NewProject, Project, ProjectChange, ProjectStatus, State, StateChange, StateGroup, DEFAULT_STATES};
use crate::store::{clean_date, clean_text, enum_column, invalid, new_id, now, Error, Result, Store};

const PROJECT_COLUMNS: &str =
    "id, identifier, name, client, description, status, status_note, start_date, end_date, color, hours_per_point";

fn project_from_row(r: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        key: r.get(1)?,
        name: r.get(2)?,
        client: r.get(3)?,
        description: r.get(4)?,
        status: enum_column!(r, 5, ProjectStatus, "project status"),
        status_note: r.get(6)?,
        start_date: r.get(7)?,
        end_date: r.get(8)?,
        color: r.get(9)?,
        hours_per_point: r.get(10)?,
    })
}

/// Project keys are 2-6 uppercase letters (MBK).
fn check_key(key: &str) -> Result<()> {
    if (2..=6).contains(&key.len()) && key.chars().all(|c| c.is_ascii_uppercase()) {
        Ok(())
    } else {
        invalid("A project key is 2 to 6 capital letters, like MBK")
    }
}

fn check_dates(start: &Option<String>, end: &Option<String>) -> Result<()> {
    match (start, end) {
        (Some(s), Some(e)) if e < s => invalid("The end date is before the start date"),
        _ => Ok(()),
    }
}

impl Store {
    /// Live (not archived) projects, by name.
    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {PROJECT_COLUMNS} FROM projects WHERE archived_at IS NULL ORDER BY name"))?;
        let rows = stmt.query_map([], project_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn project(&self, project_id: &str) -> Result<Project> {
        self.conn
            .query_row(&format!("SELECT {PROJECT_COLUMNS} FROM projects WHERE id = ?1"), [project_id], project_from_row)
            .optional()?
            .ok_or(Error::NotFound("project"))
    }

    /// Creates a project with the five default states.
    pub fn create_project(&mut self, new: NewProject) -> Result<Project> {
        let name = new.name.trim().to_string();
        if name.is_empty() {
            return invalid("A project needs a name");
        }
        let key = new.key.trim().to_uppercase();
        check_key(&key)?;
        let (start, end) = (clean_date(new.start_date)?, clean_date(new.end_date)?);
        check_dates(&start, &end)?;
        let taken: bool =
            self.conn.query_row("SELECT EXISTS (SELECT 1 FROM projects WHERE identifier = ?1)", [&key], |r| r.get(0))?;
        if taken {
            return invalid(format!("The key {key} is already used by another project"));
        }
        let id = new_id();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO projects (id, identifier, name, client, start_date, end_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id, key, name, clean_text(new.client), start, end, now()],
        )?;
        insert_default_states(&tx, &id)?;
        tx.commit()?;
        self.project(&id)
    }

    pub fn update_project(&mut self, project_id: &str, change: ProjectChange) -> Result<Project> {
        let current = self.project(project_id)?;
        let (column, value): (&str, rusqlite::types::Value) = match change {
            ProjectChange::Name(name) => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return invalid("A project needs a name");
                }
                ("name", name.into())
            }
            ProjectChange::Client(v) => ("client", clean_text(v).into()),
            ProjectChange::Description(v) => ("description", clean_text(v).into()),
            ProjectChange::Status(s) => ("status", s.as_str().to_string().into()),
            ProjectChange::StatusNote(v) => ("status_note", clean_text(v).into()),
            ProjectChange::StartDate(v) => {
                let v = clean_date(v)?;
                check_dates(&v, &current.end_date)?;
                ("start_date", v.into())
            }
            ProjectChange::EndDate(v) => {
                let v = clean_date(v)?;
                check_dates(&current.start_date, &v)?;
                ("end_date", v.into())
            }
            ProjectChange::Color(v) => ("color", clean_text(v).into()),
            ProjectChange::HoursPerPoint(h) => {
                if h <= 0.0 || h.is_nan() {
                    return invalid("Hours per point must be more than 0");
                }
                ("hours_per_point", h.into())
            }
        };
        self.conn.execute(
            &format!("UPDATE projects SET {column} = ?1, updated_at = ?2 WHERE id = ?3"),
            params![value, now(), project_id],
        )?;
        self.project(project_id)
    }

    /// Hides a project from the switcher and Home. Its data stays.
    pub fn archive_project(&mut self, project_id: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE projects SET archived_at = ?1, updated_at = ?1 WHERE id = ?2 AND archived_at IS NULL",
            params![now(), project_id],
        )?;
        if changed == 0 {
            return Err(Error::NotFound("project"));
        }
        Ok(())
    }

    /// A project's states in workflow order.
    pub fn states(&self, project_id: &str) -> Result<Vec<State>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, grp, color, is_default FROM states WHERE project_id = ?1 ORDER BY sort_order",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok(State {
                id: r.get(0)?,
                name: r.get(1)?,
                group: enum_column!(r, 2, StateGroup, "state group"),
                color: r.get(3)?,
                is_default: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_state(&mut self, project_id: &str, name: &str, group: StateGroup) -> Result<State> {
        self.project(project_id)?;
        let name = self.check_state_name(project_id, name, None)?;
        let id = new_id();
        let order: f64 = self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM states WHERE project_id = ?1",
            [project_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO states (id, project_id, name, grp, color, sort_order) VALUES (?1, ?2, ?3, ?4, '#A1A1AA', ?5)",
            params![id, project_id, name, group.as_str(), order],
        )?;
        self.state(&id)
    }

    pub fn update_state(&mut self, state_id: &str, change: StateChange) -> Result<State> {
        let project_id = self.state_project(state_id)?;
        match change {
            StateChange::Name(name) => {
                let name = self.check_state_name(&project_id, &name, Some(state_id))?;
                let tx = self.conn.transaction()?;
                tx.execute("UPDATE states SET name = ?1 WHERE id = ?2", params![name, state_id])?;
                // Every row in that state now reads differently in the linked workbook.
                tx.execute("UPDATE work_items SET updated_at = ?1 WHERE state_id = ?2", params![now(), state_id])?;
                tx.commit()?;
            }
            StateChange::Group(group) => {
                self.conn.execute("UPDATE states SET grp = ?1 WHERE id = ?2", params![group.as_str(), state_id])?;
            }
            StateChange::Color(color) => {
                self.conn.execute("UPDATE states SET color = ?1 WHERE id = ?2", params![color, state_id])?;
            }
            StateChange::IsDefault(true) => {
                let tx = self.conn.transaction()?;
                tx.execute("UPDATE states SET is_default = (id = ?1) WHERE project_id = ?2", params![state_id, project_id])?;
                tx.commit()?;
            }
            StateChange::IsDefault(false) => return invalid("Choose another state as the default instead"),
        }
        self.state(state_id)
    }

    /// Moves a state to `index` in the workflow order.
    pub fn move_state(&mut self, state_id: &str, index: usize) -> Result<Vec<State>> {
        let project_id = self.state_project(state_id)?;
        let mut ids: Vec<String> = self.states(&project_id)?.into_iter().map(|s| s.id).collect();
        ids.retain(|id| id != state_id);
        ids.insert(index.min(ids.len()), state_id.to_string());
        let tx = self.conn.transaction()?;
        for (order, id) in ids.iter().enumerate() {
            tx.execute("UPDATE states SET sort_order = ?1 WHERE id = ?2", params![order as f64, id])?;
        }
        tx.commit()?;
        self.states(&project_id)
    }

    /// Deletes a state no work item uses. The default state cannot be deleted.
    pub fn delete_state(&mut self, state_id: &str) -> Result<()> {
        let state = self.state(state_id)?;
        if state.is_default {
            return invalid("The default state cannot be deleted");
        }
        let used: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM work_items WHERE state_id = ?1 AND deleted_at IS NULL",
            [state_id],
            |r| r.get(0),
        )?;
        if used > 0 {
            return invalid(format!("{} work items are in \"{}\". Move them first.", used, state.name));
        }
        self.conn.execute("UPDATE work_items SET state_id = (SELECT id FROM states s WHERE s.project_id = work_items.project_id AND s.is_default = 1) WHERE state_id = ?1", [state_id])?;
        self.conn.execute("DELETE FROM states WHERE id = ?1", [state_id])?;
        Ok(())
    }

    pub(crate) fn state(&self, state_id: &str) -> Result<State> {
        let project_id = self.state_project(state_id)?;
        self.states(&project_id)?.into_iter().find(|s| s.id == state_id).ok_or(Error::NotFound("state"))
    }

    fn state_project(&self, state_id: &str) -> Result<String> {
        self.conn
            .query_row("SELECT project_id FROM states WHERE id = ?1", [state_id], |r| r.get(0))
            .optional()?
            .ok_or(Error::NotFound("state"))
    }

    fn check_state_name(&self, project_id: &str, name: &str, except: Option<&str>) -> Result<String> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return invalid("A state needs a name");
        }
        let taken = self
            .states(project_id)?
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(&name) && Some(s.id.as_str()) != except);
        if taken {
            return invalid(format!("There is already a state called \"{name}\""));
        }
        Ok(name)
    }
}

/// Gives a project the five default states, in workflow order.
pub(crate) fn insert_default_states(tx: &Transaction, project_id: &str) -> rusqlite::Result<()> {
    for (order, state) in DEFAULT_STATES.iter().enumerate() {
        tx.execute(
            "INSERT INTO states (id, project_id, name, grp, color, sort_order, is_default) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![new_id(), project_id, state.name, state.group.as_str(), state.color, order as f64, state.is_default],
        )?;
    }
    Ok(())
}
