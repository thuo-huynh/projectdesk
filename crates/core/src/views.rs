//! Saved List/Board views. The UI owns the shape of `config`.

use rusqlite::params;

use crate::domain::SavedView;
use crate::store::{invalid, new_id, now, Result, Store};

impl Store {
    pub fn saved_views(&self, project_id: &str) -> Result<Vec<SavedView>> {
        let mut stmt =
            self.conn.prepare("SELECT id, name, config_json FROM saved_views WHERE project_id = ?1 ORDER BY name")?;
        let rows = stmt.query_map([project_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        rows.map(|row| {
            let (id, name, json) = row?;
            let config = serde_json::from_str(&json).unwrap_or(serde_json::Value::Null);
            Ok(SavedView { id, name, config })
        })
        .collect()
    }

    /// Saves a view under `name`, replacing a view with the same name.
    pub fn save_view(&mut self, project_id: &str, name: &str, config: serde_json::Value) -> Result<SavedView> {
        let name = name.trim();
        if name.is_empty() {
            return invalid("A view needs a name");
        }
        self.project(project_id)?;
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM saved_views WHERE project_id = ?1 AND name = ?2", params![project_id, name])?;
        let id = new_id();
        tx.execute(
            "INSERT INTO saved_views (id, project_id, name, config_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, project_id, name, config.to_string(), now()],
        )?;
        tx.commit()?;
        Ok(SavedView { id, name: name.to_string(), config })
    }

    pub fn delete_view(&mut self, view_id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM saved_views WHERE id = ?1", [view_id])?;
        Ok(())
    }
}
