-- 0002: project setting for load from points, saved List/Board views, activity lookup.

ALTER TABLE projects ADD COLUMN hours_per_point REAL NOT NULL DEFAULT 4;

CREATE TABLE saved_views (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  config_json TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX activity_by_item ON activity (work_item_id, at);
