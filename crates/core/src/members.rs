//! The global member list and project assignment.

use rusqlite::{params, OptionalExtension, Row};

use crate::domain::{Member, MemberChange, MemberRemoval, NewMember, DEFAULT_CAPACITY_HOURS_PER_WEEK};
use crate::store::{clean_text, invalid, new_id, now, Error, Result, Store};

const MEMBER_COLUMNS: &str = "m.id, m.name, m.email, m.role, m.color, m.capacity_hours_per_week, m.active";

/// Avatars share one gray background (SPEC 7.2); the stored color is kept for exports.
const AVATAR_COLORS: [&str; 6] = ["#8250DF", "#BC4C00", "#1A7F37", "#0969DA", "#BF3989", "#9A6700"];

fn member_from_row(r: &Row) -> rusqlite::Result<Member> {
    Ok(Member {
        id: r.get(0)?,
        name: r.get(1)?,
        email: r.get(2)?,
        role: r.get(3)?,
        color: r.get(4)?,
        capacity_hours_per_week: r.get::<_, Option<f64>>(5)?.unwrap_or(DEFAULT_CAPACITY_HOURS_PER_WEEK),
        active: r.get(6)?,
    })
}

fn check_capacity(hours: f64) -> Result<()> {
    if (0.0..=168.0).contains(&hours) {
        Ok(())
    } else {
        invalid("Weekly capacity is between 0 and 168 hours")
    }
}

impl Store {
    /// The active members assigned to a project, in the order they were added.
    pub fn members(&self, project_id: &str) -> Result<Vec<Member>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {MEMBER_COLUMNS} FROM members m JOIN project_members pm ON pm.member_id = m.id
             WHERE pm.project_id = ?1 AND m.active = 1 ORDER BY m.created_at, m.rowid"
        ))?;
        let rows = stmt.query_map([project_id], member_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every member, active or not, by name.
    pub fn all_members(&self) -> Result<Vec<Member>> {
        let mut stmt = self.conn.prepare(&format!("SELECT {MEMBER_COLUMNS} FROM members m ORDER BY m.name"))?;
        let rows = stmt.query_map([], member_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn member(&self, member_id: &str) -> Result<Member> {
        self.conn
            .query_row(&format!("SELECT {MEMBER_COLUMNS} FROM members m WHERE m.id = ?1"), [member_id], member_from_row)
            .optional()?
            .ok_or(Error::NotFound("member"))
    }

    /// Adds a new member to the global list and assigns them to `project_id`.
    pub fn create_member(&mut self, project_id: &str, new: NewMember) -> Result<Member> {
        self.project(project_id)?;
        let name = new.name.trim().to_string();
        if name.is_empty() {
            return invalid("A member needs a name");
        }
        let capacity = new.capacity_hours_per_week.unwrap_or(DEFAULT_CAPACITY_HOURS_PER_WEEK);
        check_capacity(capacity)?;
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))?;
        let color = AVATAR_COLORS[count as usize % AVATAR_COLORS.len()];
        let id = new_id();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO members (id, name, email, role, color, capacity_hours_per_week, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id, name, clean_text(new.email), clean_text(new.role), color, capacity, now()],
        )?;
        tx.execute("INSERT INTO project_members (project_id, member_id) VALUES (?1, ?2)", params![project_id, id])?;
        tx.commit()?;
        self.member(&id)
    }

    /// Assigns an existing member to a project.
    pub fn add_member_to_project(&mut self, project_id: &str, member_id: &str) -> Result<()> {
        self.project(project_id)?;
        self.member(member_id)?;
        self.conn.execute(
            "INSERT OR IGNORE INTO project_members (project_id, member_id) VALUES (?1, ?2)",
            params![project_id, member_id],
        )?;
        Ok(())
    }

    /// Takes a member off a project. Their open work in it becomes unassigned.
    pub fn remove_member_from_project(&mut self, project_id: &str, member_id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE work_items SET assignee_id = NULL WHERE project_id = ?1 AND assignee_id = ?2",
            params![project_id, member_id],
        )?;
        tx.execute("DELETE FROM project_members WHERE project_id = ?1 AND member_id = ?2", params![project_id, member_id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn update_member(&mut self, member_id: &str, change: MemberChange) -> Result<Member> {
        self.member(member_id)?;
        let (column, value): (&str, rusqlite::types::Value) = match change {
            MemberChange::Name(name) => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return invalid("A member needs a name");
                }
                ("name", name.into())
            }
            MemberChange::Email(v) => ("email", clean_text(v).into()),
            MemberChange::Role(v) => ("role", clean_text(v).into()),
            MemberChange::CapacityHoursPerWeek(h) => {
                check_capacity(h)?;
                ("capacity_hours_per_week", h.into())
            }
            MemberChange::Active(a) => ("active", (a as i64).into()),
        };
        let tx = self.conn.transaction()?;
        tx.execute(&format!("UPDATE members SET {column} = ?1, updated_at = ?2 WHERE id = ?3"), params![value, now(), member_id])?;
        if column == "name" {
            // Their work items' Assignee now reads differently in the linked workbook.
            tx.execute("UPDATE work_items SET updated_at = ?1 WHERE assignee_id = ?2", params![now(), member_id])?;
        }
        tx.commit()?;
        self.member(member_id)
    }

    /// Deletes a member, or deactivates them when they still have assigned work (SPEC 4.2).
    pub fn remove_member(&mut self, member_id: &str) -> Result<MemberRemoval> {
        self.member(member_id)?;
        let assigned: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM work_items WHERE assignee_id = ?1 AND deleted_at IS NULL",
            [member_id],
            |r| r.get(0),
        )?;
        if assigned > 0 {
            self.update_member(member_id, MemberChange::Active(false))?;
            Ok(MemberRemoval::Deactivated)
        } else {
            self.conn.execute("DELETE FROM members WHERE id = ?1", [member_id])?;
            Ok(MemberRemoval::Deleted)
        }
    }
}
