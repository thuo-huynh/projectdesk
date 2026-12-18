# ProjectDesk spec

Local-first desktop project management for IT outsourcing teams, with two-way Excel sync.

Status: MVP spec, December 2026. Mockups: `docs/design/`. Sample synced workbook: `docs/samples/MobileBanking-ABC.xlsx`.

## 1. Overview and scope

ProjectDesk is a desktop app (Tauri) for a single project manager (PM) working fully offline on their own machine. Data lives in one local SQLite file and syncs both ways with one Excel (.xlsx) file per project that the PM chooses.

**Usage context:** managing the tasks of IT outsourcing projects (a software company building software for a client). The app therefore prioritises:

- estimated vs actual effort, in hours;
- tasks that are late against the plan;
- change requests (CRs), kept separate from contracted scope;
- client delivery and sign-off milestones.

Sample data used in the mockups, the seed and the sample workbook: the Mobile Banking project for client ABC Bank, with a team of BA/PM, Backend, Mobile and QA.

The app borrows from two reference products:

| From | What ProjectDesk takes |
| --- | --- |
| [Plane](https://github.com/makeplane/plane) | Clean Linear-style UI, keyboard shortcuts, Cycles (sprints) with burndown, several layouts for the same view (List, Board, Gantt), Modules |
| [OpenProject](https://github.com/opf/openproject) | Gantt with dependencies and diamond milestones, Team Planner per member, Overview dashboard, Excel export |

**MVP goals**

- Manage several projects, each with work items, members, milestones and sprints.
- Six main screens: Overview, Tasks (List, Board, Timeline), Sprints (burndown), Team planner, plus Excel sync.
- Two-way sync with one .xlsx file per project, with conflict detection and resolution.
- One-way exports: a multi-sheet Excel report, Gantt as PDF/PNG, CSV.

**User:** one PM on one machine. Members are data used for assignment; they do not sign in.

**Out of MVP scope:** sign-in and permissions, real-time collaboration, cloud sync, time sheets and budgets, wiki/pages, email notifications, mobile app.

## 2. Architecture and tech stack

Tauri 2: the React UI runs in the webview; the Rust core owns SQLite and reads/writes Excel files. Every data operation goes through a Tauri command; the frontend never touches files or the database directly.

```
React UI (webview) --invoke--> Tauri commands (thin) --> projectdesk-core (Rust crate)
                                                            |-- store: SQLite, migrations, seed, queries
                                                            |-- excel: read, 3-way merge, write   (phase 4)
                                                            '-- watcher: linked .xlsx changes     (phase 4)
```

The domain and storage logic lives in a plain Rust library crate, `crates/core`, with no Tauri dependency, so it is tested with `cargo test` alone. `src-tauri` is a thin shell that exposes core functions as commands (see ADR 0002). Excel sync writes to the database in a single transaction; the file watcher only notifies the UI and never writes anything itself.

| Layer | Technology | Why |
| --- | --- | --- |
| Desktop shell | Tauri 2 (Rust) | Far smaller bundle than Electron; safe file-system access through capabilities |
| Database | SQLite via `rusqlite` (bundled), numbered SQL migrations | One `projectdesk.db` file in the app data folder, easy to back up |
| Excel | `calamine` (read), `rust_xlsxwriter` (report export), `umya-spreadsheet` (edit the linked file on sync) | No Excel install needed; keeps formatting, validation, freeze panes |
| File watching | `notify` crate | Detect edits to the linked .xlsx and prompt a sync |
| Frontend | React 18 + TypeScript (strict) + Vite | |
| UI kit | Tailwind CSS + shadcn/ui (Radix) + lucide-react | Close to Plane's look, easy dark mode |
| State / data | TanStack Query (calls Tauri commands), Zustand for UI state | Cache and invalidate after each mutation |
| Tables | TanStack Table + virtualizer | Thousands of rows stay smooth |
| Drag and drop | dnd-kit | Board, ordering, Team planner |
| Gantt | Custom SVG/div on a day grid | dhtmlxGantt free edition is GPL; avoid it |
| Charts | Recharts | Burndown |
| Dates | date-fns | |
| Tests | Vitest + Testing Library (frontend), `cargo test` (Rust), Playwright for e2e later | |

**Folder structure**

```
projectdesk/
  crates/core/          # projectdesk-core: domain types, store (SQLite), seed; later excel/
    migrations/         # 0001_init.sql, 0002_..., never edited once merged
    src/
    tests/              # integration tests at the public seam
  src-tauri/            # thin Tauri shell: commands call projectdesk-core
  src/                  # React app
    app/                # router, layout, providers
    features/           # overview, tasks, sprints, team, sync, settings
    components/         # ui primitives, work-item, charts
    lib/                # api.ts (the only place that calls invoke), dates.ts
    i18n/               # en.json (default), later vi.json
    styles/             # tokens.css, index.css
  docs/                 # SPEC.md, adr/, agents/, design/, samples/
```

## 3. Data model

Everything centres on `work_items`, like OpenProject's "work package" and Plane's "work item". A milestone is a work item with `type = 'milestone'` and a single date (`due_date`), so Gantt, List and Excel handle it in one place.

Each work item has a readable key `KEY-n` (for example `MBK-12`). The key never changes and is the key column for Excel sync.

```sql
CREATE TABLE projects (
  id TEXT PRIMARY KEY,             -- UUIDv7
  identifier TEXT NOT NULL UNIQUE, -- 2-6 uppercase letters, e.g. MBK
  name TEXT NOT NULL,
  client TEXT,                     -- client company, e.g. ABC Bank
  description TEXT,
  status TEXT NOT NULL DEFAULT 'on_track', -- on_track | at_risk | off_track | done
  status_note TEXT,
  start_date TEXT, end_date TEXT,  -- ISO yyyy-mm-dd
  next_seq INTEGER NOT NULL DEFAULT 1,
  color TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, archived_at TEXT
);

CREATE TABLE members (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  email TEXT,
  role TEXT,                       -- free text: BA, PM, Backend, Mobile, QA...
  color TEXT NOT NULL,             -- avatar color
  capacity_hours_per_week REAL DEFAULT 40,
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);

CREATE TABLE project_members (
  project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
  member_id TEXT REFERENCES members(id) ON DELETE CASCADE,
  PRIMARY KEY (project_id, member_id)
);

-- Per-project states, grouped like Plane
CREATE TABLE states (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  grp TEXT NOT NULL,               -- backlog | unstarted | started | completed | cancelled
  color TEXT NOT NULL,
  sort_order REAL NOT NULL,
  is_default INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE cycles (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  goal TEXT,
  start_date TEXT NOT NULL, end_date TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'upcoming', -- upcoming | active | completed
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);

CREATE TABLE modules (             -- feature groups, Plane-style
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL, lead_id TEXT REFERENCES members(id),
  start_date TEXT, end_date TEXT
);

CREATE TABLE work_items (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,            -- key = identifier || '-' || seq
  type TEXT NOT NULL DEFAULT 'task', -- task | bug | feature | cr | epic | milestone
  title TEXT NOT NULL,
  description TEXT,                -- markdown
  state_id TEXT NOT NULL REFERENCES states(id),
  priority TEXT NOT NULL DEFAULT 'none', -- urgent | high | medium | low | none
  assignee_id TEXT REFERENCES members(id) ON DELETE SET NULL,
  parent_id TEXT REFERENCES work_items(id) ON DELETE SET NULL,
  cycle_id TEXT REFERENCES cycles(id) ON DELETE SET NULL,
  module_id TEXT REFERENCES modules(id) ON DELETE SET NULL,
  start_date TEXT, due_date TEXT,  -- planned dates
  estimate_points REAL,            -- story points, for burndown
  estimate_hours REAL,             -- estimated effort, for load and estimate vs actual
  spent_hours REAL,                -- hours logged (entered in the app or from Excel)
  actual_start TEXT,               -- set on first move into a started state; editable
  progress INTEGER,                -- 0-100; null = derived from state/children
  sort_order REAL NOT NULL,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  completed_at TEXT,               -- set on move into a completed state (actual end)
  deleted_at TEXT,                 -- soft delete, needed for sync
  UNIQUE (project_id, seq)
);

CREATE TABLE labels (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, name TEXT NOT NULL, color TEXT NOT NULL);
CREATE TABLE work_item_labels (work_item_id TEXT, label_id TEXT, PRIMARY KEY (work_item_id, label_id));

-- OpenProject-style dependencies; the MVP needs finish-to-start only
CREATE TABLE dependencies (
  id TEXT PRIMARY KEY,
  predecessor_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
  successor_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
  type TEXT NOT NULL DEFAULT 'FS',
  lag_days INTEGER NOT NULL DEFAULT 0,
  UNIQUE (predecessor_id, successor_id)
);

-- Daily burndown snapshots, written on app start and after each change in a cycle
CREATE TABLE cycle_snapshots (
  cycle_id TEXT REFERENCES cycles(id) ON DELETE CASCADE,
  day TEXT NOT NULL,
  total_points REAL, done_points REAL,
  total_items INTEGER, done_items INTEGER,
  PRIMARY KEY (cycle_id, day)
);

CREATE TABLE activity (
  id TEXT PRIMARY KEY, work_item_id TEXT, project_id TEXT,
  field TEXT, old_value TEXT, new_value TEXT,
  source TEXT NOT NULL,            -- app | excel_sync
  at TEXT NOT NULL
);

-- Excel link, at most one file per project
CREATE TABLE sync_links (
  project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
  file_path TEXT NOT NULL,
  sheet_name TEXT NOT NULL DEFAULT 'Work items',
  column_map TEXT NOT NULL,        -- JSON: Excel column -> field
  last_sync_at TEXT,
  last_file_hash TEXT,             -- sha256 of the file after the last sync
  auto_sync INTEGER NOT NULL DEFAULT 0
);

-- Each row's values at the last sync, the common base for the 3-way merge
CREATE TABLE sync_baseline (
  project_id TEXT NOT NULL,
  item_key TEXT NOT NULL,          -- MBK-12
  values_json TEXT NOT NULL,       -- normalised values of the synced columns
  PRIMARY KEY (project_id, item_key)
);
```

**Data rules**

- Dates are ISO `yyyy-mm-dd` strings with no time. Display follows the machine locale.
- `sort_order` is a real number so a row can be inserted between two others without renumbering.
- An epic's or parent's `progress` defaults to the weighted mean of its children (by points; by count when there are none).
- Every change to an important field is written to `activity`, including changes from Excel (`source = excel_sync`).
- Dependencies may not form a cycle; check with DFS before insert.

## 4. MVP features

The MVP has nine modules. All views of a project share one filter bar and one work-item detail panel that slides in from the right, like Plane.

### 4.1 Projects

- Create, edit and archive projects: name, identifier (MBK), client, color, start/end dates, status (On track / At risk / Off track / Done) with a note.
- A new project gets five states: Backlog, Todo, In progress, Done, Cancelled.
- A project can be created by importing an .xlsx file (through the column-mapping wizard in section 6).

### 4.2 Members

- A global member list (name, email, role, avatar color, weekly capacity in hours), assigned to projects.
- Avatars are initials in a circle.
- Deactivate instead of delete when the member still has assigned work.

### 4.3 Work items and the detail panel

- Fields: type, title, description (markdown), state, priority, assignee, labels, planned start/due date, estimate points, estimate hours, spent hours, actual start, progress, parent, cycle, module.
- Quick create: `C` opens a modal; List and Board have a "+ Add task" row: type a title and press Enter.
- Right panel: inline editing of every field, children, dependencies (before/after), change history.
- Sub-items up to three levels. Milestones have no children and no estimate.
- Bulk actions: select several rows to change state, assignee, cycle, or delete.

### 4.4 Tasks: List

- Columns: key, title, hours (actual/estimate), due date, assignee. More columns can be shown, reordered and resized.
- Edit cells in place, spreadsheet-style. Tab/Enter to move.
- Group by state, assignee, type, cycle, module or priority; sort; multi-condition filter; quick filter "Late".
- Parent-child hierarchy with collapse/expand.
- Saved views (filter + columns + grouping) with a name.

### 4.5 Tasks: Board

- Columns by state (default) or by assignee/priority.
- Card: title, key, due date (red when overdue), hours actual/estimate, assignee avatar; small "Bug" / "CR" tag where relevant; milestones show a diamond.
- Drag to change column and order; dropping into a completed state sets `completed_at`.

### 4.6 Tasks: Timeline (Gantt)

- Task list on the left, day grid on the right. Zoom: day, week, month, quarter.
- Bars show the actual period; a thin gray line under a bar shows the planned period when it differs; the part past the planned end is red. Milestones are diamonds; an epic/parent is a thin bar spanning its children (computed, not draggable).
- Drag a bar to move it, drag an edge to resize, drag from an edge handle to another bar to create a dependency. Elbow connectors join dependent tasks.
- Moving a task pushes its successors (FS + lag) and shows a toast with Undo.
- A vertical "today" line; weekends shaded.
- Undated tasks sit in an "Unscheduled" group; drag onto the grid to give them dates.
- Export the Gantt to PNG and PDF (A3 landscape).

### 4.7 Sprints (Cycles) and burndown

- Sprint switcher (Upcoming / Active / Completed). One active sprint per project.
- Sprint page: points left, points done, total scope; burndown (actual vs ideal); progress per person.
- Burndown comes from `cycle_snapshots`; toggle between points and task count. Scope added mid-sprint shows as a step up.
- Completing a sprint asks whether unfinished tasks move to the next sprint or back to the backlog.

### 4.8 Team planner

- One row per member, days on the horizontal axis (like OpenProject's Team planner). Member role shown under the name.
- Task cards span their dates; drag horizontally to move dates, drag to another row to reassign.
- Load per member as a percentage of weekly capacity: amber above 80%, red above 100%. Load uses `estimate_hours`; when a task has only points, hours = points × hours-per-point (project setting, default 4).
- An "Unassigned" list to drag from.

### 4.9 Overview

- Project header: name, client, status, dates, days to delivery.
- Four numbers: % complete, late tasks, effort on done tasks (actual vs estimate), next milestone.
- "Needs attention": the late tasks, sorted by days late.
- Active sprint mini-burndown.
- A Home page listing all projects: name, status, % complete, next milestone, late tasks.

### 4.10 General

- Shortcuts: `C` create task, `/` search, `Ctrl/Cmd+K` command palette, `1`–`4` switch section, `Ctrl+Z` undo the last action.
- Light/Dark theme. The UI language is English; every UI string goes through i18n (JSON files) so Vietnamese can be added later. The synced Excel file also uses English headers and values.
- Daily automatic backup of the DB file, keeping 14 copies.

## 5. Tracking estimate vs actual and lateness

Each task has a planned pair of dates plus an estimate, and an actual pair of dates plus logged hours. The app compares them with today's date to give each task one **Health** value.

| Field | Planned | Actual | Who sets the actual value |
| --- | --- | --- | --- |
| Start | `start_date` | `actual_start` | The app, on the first move into a started state; the PM can edit it |
| End | `due_date` | `completed_at` | The app, on the move into a completed state |
| Hours | `estimate_hours` | `spent_hours` | The PM, in the detail panel or the Actual (h) column in Excel |

**Health** (evaluated in order; the first true condition wins):

1. Done late: completed, and `completed_at` is after `due_date`.
2. Done on time: completed, not late.
3. Overdue: today is after `due_date`, not completed.
4. Late start: today is after `start_date`, and there is no `actual_start`.
5. Over estimate: `spent_hours` > `estimate_hours`, not completed.
6. Unscheduled: no `due_date`.
7. On track: everything else.

**Variance (days)** = `completed_at − due_date` when done, `today − due_date` when overdue, otherwise 0. **Hours used / estimate** = `spent_hours / estimate_hours`. Days are calendar days; the MVP does not skip weekends.

**Display (kept minimal)**

- List and Board: the due date turns red for Overdue and amber for Late start or Over estimate. Quick filter "Late" = Overdue + Late start.
- Detail panel: "Effort 11h / 8h estimate" with a thin bar marking the estimate, plus planned dates and actual start.
- Timeline: planned period as a thin gray line, actual period as the bar, the part past the planned end in red.
- Overview: "Needs attention" is the Late list, sorted by days late.
- Team planner: load uses `estimate_hours`.

## 6. Two-way Excel sync

Each project links to at most one .xlsx file. Sync is a per-cell 3-way merge: compare the value in the app, the value in Excel, and the base value from the last sync. A cell changed on only one side is applied automatically; only a cell changed on both sides becomes a conflict for the PM to resolve.

### 6.1 File format

The `Work items` sheet syncs both ways; one row per work item, row 1 is the header. See `docs/samples/MobileBanking-ABC.xlsx`.

| Column | Field | Two-way | Notes |
| --- | --- | --- | --- |
| Key | key | Read-only | MBK-12. Blank = new task created in Excel; the app fills the Key on sync |
| Type | type | Yes | Dropdown: Task, Bug, Feature, Change request, Epic, Milestone |
| Title | title | Yes | Required |
| Status | state | Yes | Dropdown of the project's states |
| Assignee | assignee | Yes | Dropdown of member names |
| Planned start | start_date | Yes | Excel date |
| Planned end | due_date | Yes | Milestones use only this column |
| Actual start | actual_start | Yes | Filled by the app, editable |
| Actual end | completed_at | Yes | Filled by the app, editable |
| Estimate (h) | estimate_hours | Yes | Number |
| Actual (h) | spent_hours | Yes | Number |
| Points | estimate_points | Yes | Number |
| Progress | progress | Yes | 0–100% |
| Depends on | dependencies | Yes | Comma-separated keys, e.g. `MBK-5, MBK-6` |
| Sprint | cycle | Yes | Sprint name |
| Health | (computed) | Read-only | Excel formula using TODAY(), same rules as section 5 |
| Variance (days) | (computed) | Read-only | Excel formula |
| Hours used / estimate | (computed) | Read-only | Excel formula |
| Updated | updated_at | Read-only | |
| Client notes | (none) | Never synced | The user's own column; the app never reads or writes it |

Header colors tell the user what they may edit: black = editable and synced, gray = read-only, yellow = the user's own column.

The app also writes three sheets that are never synced back:

- **Timeline**: a Gantt. One row per task (Key, Type, Title, Assignee, Planned start/end, Health), one column per day from the Monday before the earliest planned start to the end of the project, grouped by week. Cells use formulas over Work items plus conditional formatting, in priority order: ◆ milestone on its due date → red `#FCA5A5` for days past Planned end (overdue or done late) → dark indigo `#4F46E5` for actual work days (Actual start to Actual end, or to today) → light indigo `#C7C6F7` for the planned period → today's column pale yellow → weekends gray.
- **Summary**: task counts per Health value, and per member: tasks, late tasks, estimate, logged hours, and for done tasks estimate vs actual. All formulas.
- **Guide**: what the header colors mean and how Health is calculated.

Sheet order: Work items, Timeline, Summary, Guide. Hidden sheets `_lists` (dropdown sources) and `_meta` (project id, schema version, sync time). The PM may add their own columns and sheets; the app keeps them and writes only to mapped columns. Because user formatting and sheets must survive, sync edits the file with `umya-spreadsheet` (read-modify-write); `rust_xlsxwriter` is only for brand-new report files.

### 6.2 Sync algorithm

1. **Read**: open the file and hash it (sha256). If the hash equals `last_file_hash` and the app has no changes since `last_sync_at`, report "Synced" and stop.
2. **Normalise**: Excel serial dates to ISO, trim whitespace, empty cells to null, look up state/assignee/sprint by name (case-insensitive). Values that don't resolve become row errors.
3. **Match by Key**; for each field let B = baseline, A = app, E = Excel:
   - A = E: nothing to do.
   - E = B, A differs: the app changed it; write to Excel.
   - A = B, E differs: Excel changed it; apply to the app.
   - All three differ: conflict.
4. **Adds and deletes**:
   - Excel row with no Key: create a task in the app and write the Key back into the cell.
   - App task with no baseline: append a row to the sheet.
   - Key in the baseline but missing from Excel: propose a soft delete in the app (unticked by default; the PM must tick it).
   - Task deleted in the app: remove its row from Excel.
5. **Preview**: a dialog with the number of changes per direction (App → Excel, Excel → App), row errors and conflicts. Each conflict offers "Keep app" or "Keep Excel", with an apply-to-all option; "Keep Excel" is picked by default, since members update the file.
6. **Apply**: write the DB in one transaction; write Excel to a temp file, then rename over the original. Before that, back up the original as `<name>.backup-<timestamp>.xlsx` (keep 5).
7. **Commit**: update `sync_baseline`, `last_file_hash`, `last_sync_at`; write `activity` with `source = excel_sync`.

### 6.3 Triggers

- A sync status in the sidebar: Synced / Changes in app / File changed / Error. Clicking it opens the Excel sync screen.
- When the file watcher sees the file change, show "The Excel file was edited. Sync now?".
- Optional auto-sync: runs only when there are no deletes and no skipped rows, and keeps Excel's value in a conflict; otherwise the preview still opens.

### 6.4 Errors to handle

- File open in Excel (Windows locks it): "Close the file in Excel and try again"; never overwrite.
- File moved or deleted: let the PM pick a new path or create a new file from the app's data.
- Required sheet or column (Key, Title) removed or renamed: reopen the column-mapping step.
- Invalid values (bad date, unknown state, due before start, dependency cycle): skip that row and list it in the preview; other rows still sync.

### 6.5 First import (wizard)

1. Pick the file and sheet; pick the header row.
2. Map columns: auto-guess from English and Vietnamese header names (e.g. "Người phụ trách" → Assignee, "Hạn" → Due), PM adjusts.
3. Map values: unknown Status/Assignee values map to an existing one or create a new one.
4. Preview the first 20 rows and the error count, then import.
5. Ask whether to link the file for ongoing sync; if yes, add a Key column to the file (after a backup).

### 6.6 One-way exports

- **Excel report**: a new file with Work items (current view and filter), Milestones, Members with load, Sprints with burndown data, Summary.
- **Gantt**: PNG and PDF.
- **CSV** of the current view.

## 7. UI/UX and design tokens

Minimal: black and gray text on white, a single accent color (indigo) used only for data, no unnecessary boxes, and each screen shows only what is needed to decide. Mockups of the seven screens are in `docs/design/`.

### 7.1 Frame

- **No top bar.** All navigation is in a 220 px left sidebar on `#FAFAFA`.
- **Sidebar**, top to bottom: project switcher, Search (Ctrl K opens the command palette), four sections: Overview, Tasks, Sprints, Team. At the bottom: Excel sync status (dot + one line, opens Excel sync) and Settings.
- **Tasks** is one section with three views switched by a segmented control: List, Board, Timeline. The filter is shared by all three.
- **Content area**: page title 20–22 px, at most 2–3 buttons on the right. No breadcrumbs, no rule under the title.
- **Detail panel** (360 px) slides in from the right and shows only the main fields (status, assignee, planned dates, actual start, effort, sprint); others sit behind "+ More fields".

### 7.2 Deliberately left out

- Colored type labels (EPIC, TASK…): only Bug and CR get a small gray tag; milestones get a diamond.
- Bordered status chips: replaced by a 12 px status icon (empty = Todo, half = In progress, filled = Done, dashed = Backlog).
- Legends, hint text, demo toasts, count badges on board columns.
- Colored avatars: all avatars share one light gray background; only the initials differ.
- Secondary charts (velocity, status distribution, recent activity) on main screens. The data is still in the Excel export.

### 7.3 Design tokens

| Token | Light | Use |
| --- | --- | --- |
| `--text` | #18181B | Body text, primary button (black background) |
| `--text-secondary` | #52525B | Inactive sidebar items, labels a step below body text |
| `--text-muted` | #71717A | Secondary text, task keys, dates |
| `--bg` | #FFFFFF | Content background |
| `--bg-subtle` | #FAFAFA | Sidebar, weekends on timelines |
| `--hover` | #F4F4F5 | Selected row, segmented-control track |
| `--border` | #EDEDEF | Row rules, card borders |
| `--border-strong` | #E4E4E7 | Inputs and the search box |
| `--accent` | #4F46E5 | Progress, burndown, today line, Done state |
| `--accent-soft` | #EEEDFD | Team planner cards, unfinished part of Gantt bars |
| `--warning` | #B45309 | "today", In progress, over estimate |
| `--danger` | #DC2626 | Overdue, overload, sync errors (text only) |
| `--success` | #16A34A | Only the "On track" project status dot |

Dark mode: background `#0E0E10`, text `#EDEDEF`, accent lightened to `#818CF8`.

**Type**: Inter; 14 px body, 13 px secondary, 12 px task keys; page titles 20–22 px weight 600; big numbers 28 px. Radius 6 px for buttons, 8 px for cards. Spacing in multiples of 4 px; content padding 28–40 px.

### 7.4 Interaction rules

- Edit in place wherever possible; never open a form just to change one value.
- Each screen has exactly one primary action (black button); the rest are outline buttons.
- Secondary information sits behind one click ("+ More fields", "View 7 changes").
- Drag and drop always has Undo (Ctrl+Z and a 6-second toast); everything is keyboard-reachable.
- Minimum window 1024 × 640; below 1280 px the detail panel overlays the list instead of pushing it.

## 8. Delivery plan

Seven sequential phases; each ends with a runnable build that meets all its acceptance criteria before the next starts. Excel sync is phase 4, right after the data core is stable, because it is the riskiest feature.

1. **Foundation**: Tauri 2 + React + Tailwind; Rust core crate with SQLite + migrations; command layer and `api.ts`; app shell (sidebar, router for Overview / Tasks / Sprints / Team / Excel sync / Settings); light/dark theme; seed the sample "Mobile Banking · ABC Bank" project (same data as the sample workbook).
   - Acceptance: `pnpm tauri dev` runs on Windows and macOS; navigation between sections works; data survives an app restart; `cargo test` and `pnpm test` pass.
2. **Projects, members, work items**: CRUD for projects, states, members; create/edit/delete work items; detail panel; command palette.
   - Acceptance: a new project gets its five states; keys increase and never repeat, even after deletes; panel edits show immediately in the list; activity records old/new values.
3. **List and Board**: in-cell editing, grouping, sorting, filtering, custom columns, saved views, hierarchy; Board drag and drop.
   - Acceptance: 2,000 work items scroll smoothly (≥ 50 fps); dropping a card in Done sets `completed_at`; the filter persists between List and Board.
4. **Excel**: import wizard, file link, 3-way sync with preview and conflicts, file watcher, backups, report export, Timeline/Summary/Guide sheets.
   - Acceptance: every test in 8.1 passes.
5. **Timeline and milestones**: multi-zoom grid, move/resize, dependencies, successor push, PNG/PDF export.
   - Acceptance: moving a task pushes its successor chain correctly; dependency cycles are rejected; Undo restores every pushed date.
6. **Sprints and burndown**: sprint CRUD, assignment, daily snapshots, burndown by points/count, sprint completion.
   - Acceptance: with a known 10-day data set the burndown matches day by day; scope added mid-sprint shows a step.
7. **Team planner and Overview**: per-member grid, drag to reassign/reschedule, load; project Overview and Home.
   - Acceptance: dragging a card to another row changes the assignee; load over capacity shows the right color; Overview numbers match the List with the equivalent filter.

### 8.1 Required Excel sync tests

- [ ] Edit Title in Excel, sync: the app updates; activity records `excel_sync`.
- [ ] Edit Planned end in the app, sync: the Excel cell changes; date formatting and the user's own columns/sheets stay intact.
- [ ] Edit the same cell on both sides: a conflict appears; "Keep Excel" gives the app the Excel value.
- [ ] Add a row with no Key in Excel: the app creates a task and writes the Key back.
- [ ] Delete a row in Excel: the preview proposes a delete, unticked; left unticked, the row is re-added to the file.
- [ ] Unknown status, bad date, dependency cycle: the row is skipped and listed; other rows still sync.
- [ ] File locked: an error is shown; neither file nor DB changes.
- [ ] Two syncs in a row with no changes: the second reports "Synced" and does not rewrite the file.
- [ ] Export then import the same file into a new project: identical data (round-trip).

## 9. Open questions

- Final app name and icon.
- Whether Linux is a supported target (affects file-lock checks in phase 4).
- Default hours per point for the Team planner (currently 4).
- Whether effort should also be reported in man-days (e.g. 1 MD = 8 h) in Summary and Overview.
