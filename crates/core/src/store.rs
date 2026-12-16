use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::domain::{Member, State, StateGroup, WorkItem, WorkItemType};
use crate::{migrations, seed};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// A project as listed on the Home page and in the project switcher.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub key: String,
    pub name: String,
    pub client: Option<String>,
    pub status: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// The single entry point to a ProjectDesk database file.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens (creating if needed) the database at `path` and brings its schema up to date.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        migrations::run(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn projects(&self) -> Result<Vec<ProjectSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, identifier, name, client, status, start_date, end_date
             FROM projects WHERE archived_at IS NULL ORDER BY name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ProjectSummary {
                id: r.get(0)?,
                key: r.get(1)?,
                name: r.get(2)?,
                client: r.get(3)?,
                status: r.get(4)?,
                start_date: r.get(5)?,
                end_date: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A project's states in workflow order.
    pub fn states(&self, project_id: &str) -> Result<Vec<State>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, grp, color, is_default FROM states WHERE project_id = ?1 ORDER BY sort_order",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            let grp: String = r.get(2)?;
            Ok(State {
                id: r.get(0)?,
                name: r.get(1)?,
                group: StateGroup::parse(&grp).ok_or_else(|| bad_value(2, &grp))?,
                color: r.get(3)?,
                is_default: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The members assigned to a project, in the order they were added.
    pub fn members(&self, project_id: &str) -> Result<Vec<Member>> {
        let mut stmt = self.conn.prepare(
            "SELECT m.id, m.name, m.role, m.color, m.capacity_hours_per_week
             FROM members m JOIN project_members pm ON pm.member_id = m.id
             WHERE pm.project_id = ?1 AND m.active = 1 ORDER BY m.created_at, m.rowid",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok(Member {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                color: r.get(3)?,
                capacity_hours_per_week: r.get::<_, Option<f64>>(4)?.unwrap_or(40.0),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A project's live work items, in key order.
    pub fn work_items(&self, project_id: &str) -> Result<Vec<WorkItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT w.id, p.identifier || '-' || w.seq, w.type, w.title, s.name, s.grp, m.name,
                    w.start_date, w.due_date, w.actual_start, w.completed_at,
                    w.estimate_hours, w.spent_hours, w.estimate_points, w.progress, c.name
             FROM work_items w
             JOIN projects p ON p.id = w.project_id
             JOIN states s ON s.id = w.state_id
             LEFT JOIN members m ON m.id = w.assignee_id
             LEFT JOIN cycles c ON c.id = w.cycle_id
             WHERE w.project_id = ?1 AND w.deleted_at IS NULL
             ORDER BY w.seq",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            let kind: String = r.get(2)?;
            let grp: String = r.get(5)?;
            Ok(WorkItem {
                id: r.get(0)?,
                key: r.get(1)?,
                kind: WorkItemType::parse(&kind).ok_or_else(|| bad_value(2, &kind))?,
                title: r.get(3)?,
                state: r.get(4)?,
                state_group: StateGroup::parse(&grp).ok_or_else(|| bad_value(5, &grp))?,
                assignee: r.get(6)?,
                planned_start: r.get(7)?,
                planned_end: r.get(8)?,
                actual_start: r.get(9)?,
                actual_end: r.get(10)?,
                estimate_hours: r.get(11)?,
                spent_hours: r.get(12)?,
                estimate_points: r.get(13)?,
                progress: r.get(14)?,
                sprint: r.get(15)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds the sample project when the store has no projects yet. Returns whether it seeded.
    pub fn seed_sample_if_empty(&mut self) -> Result<bool> {
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(false);
        }
        let tx = self.conn.transaction()?;
        seed::insert_sample(&tx)?;
        tx.commit()?;
        Ok(true)
    }

    #[doc(hidden)]
    pub fn schema_version(&self) -> Result<usize> {
        let v: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        Ok(v as usize)
    }

    #[doc(hidden)]
    pub fn latest_schema_version() -> usize {
        migrations::latest_version()
    }
}

pub(crate) fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn bad_value(column: usize, value: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, format!("unexpected value {value:?}").into())
}
