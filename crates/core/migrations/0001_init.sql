-- 0001: initial schema (docs/SPEC.md section 3). Never edit once merged; add 0002_... instead.

CREATE TABLE projects (
  id TEXT PRIMARY KEY,
  identifier TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  client TEXT,
  description TEXT,
  status TEXT NOT NULL DEFAULT 'on_track' CHECK (status IN ('on_track','at_risk','off_track','done')),
  status_note TEXT,
  start_date TEXT,
  end_date TEXT,
  next_seq INTEGER NOT NULL DEFAULT 1,
  color TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  archived_at TEXT
);

CREATE TABLE members (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  email TEXT,
  role TEXT,
  color TEXT NOT NULL,
  capacity_hours_per_week REAL DEFAULT 40,
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE project_members (
  project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
  member_id TEXT REFERENCES members(id) ON DELETE CASCADE,
  PRIMARY KEY (project_id, member_id)
);

CREATE TABLE states (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  grp TEXT NOT NULL CHECK (grp IN ('backlog','unstarted','started','completed','cancelled')),
  color TEXT NOT NULL,
  sort_order REAL NOT NULL,
  is_default INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE cycles (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  goal TEXT,
  start_date TEXT NOT NULL,
  end_date TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'upcoming' CHECK (status IN ('upcoming','active','completed')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE modules (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  lead_id TEXT REFERENCES members(id),
  start_date TEXT,
  end_date TEXT
);

CREATE TABLE work_items (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  type TEXT NOT NULL DEFAULT 'task' CHECK (type IN ('task','bug','feature','cr','epic','milestone')),
  title TEXT NOT NULL,
  description TEXT,
  state_id TEXT NOT NULL REFERENCES states(id),
  priority TEXT NOT NULL DEFAULT 'none' CHECK (priority IN ('urgent','high','medium','low','none')),
  assignee_id TEXT REFERENCES members(id) ON DELETE SET NULL,
  parent_id TEXT REFERENCES work_items(id) ON DELETE SET NULL,
  cycle_id TEXT REFERENCES cycles(id) ON DELETE SET NULL,
  module_id TEXT REFERENCES modules(id) ON DELETE SET NULL,
  start_date TEXT,
  due_date TEXT,
  estimate_points REAL,
  estimate_hours REAL,
  spent_hours REAL,
  actual_start TEXT,
  progress INTEGER CHECK (progress IS NULL OR (progress BETWEEN 0 AND 100)),
  sort_order REAL NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  completed_at TEXT,
  deleted_at TEXT,
  UNIQUE (project_id, seq)
);

CREATE TABLE labels (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  color TEXT NOT NULL
);

CREATE TABLE work_item_labels (
  work_item_id TEXT REFERENCES work_items(id) ON DELETE CASCADE,
  label_id TEXT REFERENCES labels(id) ON DELETE CASCADE,
  PRIMARY KEY (work_item_id, label_id)
);

CREATE TABLE dependencies (
  id TEXT PRIMARY KEY,
  predecessor_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
  successor_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
  type TEXT NOT NULL DEFAULT 'FS',
  lag_days INTEGER NOT NULL DEFAULT 0,
  UNIQUE (predecessor_id, successor_id)
);

CREATE TABLE cycle_snapshots (
  cycle_id TEXT REFERENCES cycles(id) ON DELETE CASCADE,
  day TEXT NOT NULL,
  total_points REAL,
  done_points REAL,
  total_items INTEGER,
  done_items INTEGER,
  PRIMARY KEY (cycle_id, day)
);

CREATE TABLE activity (
  id TEXT PRIMARY KEY,
  work_item_id TEXT,
  project_id TEXT,
  field TEXT,
  old_value TEXT,
  new_value TEXT,
  source TEXT NOT NULL CHECK (source IN ('app','excel_sync')),
  at TEXT NOT NULL
);

CREATE TABLE sync_links (
  project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
  file_path TEXT NOT NULL,
  sheet_name TEXT NOT NULL DEFAULT 'Work items',
  column_map TEXT NOT NULL,
  last_sync_at TEXT,
  last_file_hash TEXT,
  auto_sync INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE sync_baseline (
  project_id TEXT NOT NULL,
  item_key TEXT NOT NULL,
  values_json TEXT NOT NULL,
  PRIMARY KEY (project_id, item_key)
);

CREATE INDEX idx_work_items_project ON work_items(project_id, sort_order);
CREATE INDEX idx_states_project ON states(project_id, sort_order);
