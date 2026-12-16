//! The sample "Mobile Banking · ABC Bank" project, identical to docs/samples/MobileBanking-ABC.xlsx.

use rusqlite::{params, Transaction};

use crate::domain::WorkItemType;
use crate::projects::insert_default_states;
use crate::store::new_id;

const NOW: &str = "2026-12-15T10:42:00+07:00";

/// (name, role, avatar color)
const MEMBERS: [(&str, &str, &str); 4] = [
    ("Minh Anh", "BA · PM", "#8250DF"),
    ("Tuấn Lê", "Backend", "#BC4C00"),
    ("Hà Phương", "Mobile", "#1A7F37"),
    ("Quốc Bảo", "QA", "#0969DA"),
];

/// (name, goal, start, end, status)
const SPRINTS: [(&str, &str, &str, &str, &str); 3] = [
    ("Sprint 3", "Requirements and environments.", "2026-11-23", "2026-12-06", "completed"),
    ("Sprint 4", "Client signs off the fund transfer design; start the transfer API.", "2026-12-07", "2026-12-20", "active"),
    ("Sprint 5", "Transfer API and mobile screens ready for UAT.", "2026-12-21", "2027-01-03", "upcoming"),
];

struct Item {
    seq: i64,
    kind: WorkItemType,
    title: &'static str,
    state: &'static str,
    assignee: Option<&'static str>,
    planned_start: Option<&'static str>,
    planned_end: Option<&'static str>,
    actual_start: Option<&'static str>,
    actual_end: Option<&'static str>,
    estimate_hours: Option<f64>,
    spent_hours: Option<f64>,
    points: Option<f64>,
    /// None lets the app derive it (an epic from its children).
    progress: Option<i64>,
    sprint: Option<&'static str>,
    depends_on: &'static [i64],
}

macro_rules! item {
    ($seq:expr, $kind:ident, $title:expr, $state:expr, $who:expr, $ps:expr, $pe:expr, $as_:expr, $ae:expr,
     $est:expr, $spent:expr, $pts:expr, $prog:expr, $sprint:expr, $deps:expr) => {
        Item {
            seq: $seq, kind: WorkItemType::$kind, title: $title, state: $state, assignee: $who,
            planned_start: $ps, planned_end: $pe, actual_start: $as_, actual_end: $ae,
            estimate_hours: $est, spent_hours: $spent, points: $pts, progress: $prog, sprint: $sprint, depends_on: $deps,
        }
    };
}

const MA: Option<&str> = Some("Minh Anh");
const TL: Option<&str> = Some("Tuấn Lê");
const HP: Option<&str> = Some("Hà Phương");
const QB: Option<&str> = Some("Quốc Bảo");
const S3: Option<&str> = Some("Sprint 3");
const S4: Option<&str> = Some("Sprint 4");
const S5: Option<&str> = Some("Sprint 5");

/// The same rows as the Work items sheet of docs/samples/MobileBanking-ABC.xlsx.
/// MBK-18 was deleted, so its key is never reused; the next key is MBK-21.
const ITEMS: &[Item] = &[
    item!(1, Epic, "Release 1.0 · Login and Fund Transfer", "In progress", MA, Some("2026-12-01"), Some("2027-01-08"), Some("2026-12-01"), None, None, None, None, None, None, &[]),
    item!(2, Task, "Requirements analysis (SRS): Fund Transfer", "Done", MA, Some("2026-11-30"), Some("2026-12-04"), Some("2026-11-30"), Some("2026-12-05"), Some(16.0), Some(20.0), Some(5.0), Some(100), S3, &[]),
    item!(3, Feature, "Fund transfer screen design", "In progress", MA, Some("2026-12-07"), Some("2026-12-15"), Some("2026-12-08"), None, Some(40.0), Some(38.0), Some(5.0), Some(80), S4, &[2]),
    item!(4, Milestone, "Client design sign-off", "Todo", MA, None, Some("2026-12-16"), None, None, None, None, None, Some(0), S4, &[3]),
    item!(5, Feature, "Internal transfer API", "Todo", TL, Some("2026-12-17"), Some("2026-12-30"), None, None, Some(64.0), Some(0.0), Some(8.0), Some(0), S4, &[4]),
    item!(6, Feature, "Fund transfer screen (mobile)", "Todo", HP, Some("2026-12-21"), Some("2027-01-01"), None, None, Some(56.0), Some(0.0), Some(8.0), Some(0), S5, &[4]),
    item!(7, Bug, "OTP not sent on first login", "In progress", TL, Some("2026-12-14"), Some("2026-12-17"), Some("2026-12-14"), None, Some(8.0), Some(11.0), Some(2.0), Some(60), S4, &[]),
    item!(8, Task, "UAT support with client", "Todo", QB, Some("2027-01-04"), Some("2027-01-07"), None, None, Some(24.0), Some(0.0), Some(5.0), Some(0), S5, &[5, 6]),
    item!(9, Milestone, "Release 1.0 delivery", "Todo", MA, None, Some("2027-01-08"), None, None, None, None, None, Some(0), None, &[8]),
    item!(10, Task, "User guide for client", "Todo", MA, Some("2026-12-21"), Some("2026-12-24"), None, None, Some(24.0), Some(0.0), Some(3.0), Some(0), S5, &[3]),
    item!(11, Task, "Test cases: Fund Transfer module", "In progress", QB, Some("2026-12-15"), Some("2026-12-18"), Some("2026-12-15"), None, Some(16.0), Some(4.0), Some(3.0), Some(20), S4, &[]),
    item!(12, Task, "Improve app startup time", "Backlog", None, None, None, None, None, Some(12.0), None, Some(3.0), Some(0), None, &[]),
    item!(13, ChangeRequest, "CR-01 Fingerprint login", "Backlog", None, None, None, None, None, Some(32.0), None, Some(8.0), Some(0), None, &[]),
    item!(14, Task, "CI builds for iOS/Android", "Todo", HP, Some("2026-12-16"), Some("2026-12-18"), None, None, Some(12.0), Some(0.0), Some(2.0), Some(0), S4, &[]),
    item!(15, Task, "Set up dev and staging environments", "Done", HP, Some("2026-12-07"), Some("2026-12-09"), Some("2026-12-07"), Some("2026-12-09"), Some(4.0), Some(3.0), Some(1.0), Some(100), S4, &[]),
    item!(16, Task, "Finalize spec with client", "In progress", MA, Some("2026-12-10"), Some("2026-12-12"), Some("2026-12-11"), None, Some(6.0), Some(5.0), Some(1.0), Some(70), S4, &[]),
    item!(17, Task, "Database design", "Done", TL, Some("2026-12-08"), Some("2026-12-11"), Some("2026-12-08"), Some("2026-12-11"), Some(12.0), Some(14.0), Some(3.0), Some(100), S4, &[]),
    item!(19, Task, "Transaction history API", "Todo", None, Some("2026-12-14"), Some("2026-12-19"), None, None, Some(20.0), Some(0.0), Some(5.0), Some(0), S4, &[7]),
    item!(20, Task, "Prepare release notes", "Todo", MA, Some("2026-12-28"), Some("2026-12-31"), None, None, Some(8.0), Some(0.0), Some(2.0), Some(0), S5, &[]),
];

/// The project id stored in the sample workbook's `_meta` sheet, so the workbook links to this project.
const PROJECT_ID: &str = "0193f2a1-7c4e-7b10-9d2f-5a6e1c0b8f31";

pub(crate) fn insert_sample(tx: &Transaction) -> rusqlite::Result<()> {
    let project_id = PROJECT_ID;
    tx.execute(
        "INSERT INTO projects (id, identifier, name, client, status, status_note, start_date, end_date, next_seq, created_at, updated_at)
         VALUES (?1, 'MBK', 'Mobile Banking · ABC Bank', 'ABC Bank', 'on_track',
                 'Client design sign-off on Dec 16; Release 1.0 delivery on Jan 8.', '2026-12-01', '2027-01-08', 21, ?2, ?2)",
        params![project_id, NOW],
    )?;
    insert_default_states(tx, project_id)?;
    for (name, role, color) in MEMBERS {
        let member_id = new_id();
        tx.execute(
            "INSERT INTO members (id, name, role, color, capacity_hours_per_week, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 40, ?5, ?5)",
            params![member_id, name, role, color, NOW],
        )?;
        tx.execute(
            "INSERT INTO project_members (project_id, member_id) VALUES (?1, ?2)",
            params![project_id, member_id],
        )?;
    }
    for (name, goal, start, end, status) in SPRINTS {
        tx.execute(
            "INSERT INTO cycles (id, project_id, name, goal, start_date, end_date, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![new_id(), project_id, name, goal, start, end, status, NOW],
        )?;
    }
    for item in ITEMS {
        tx.execute(
            "INSERT INTO work_items (id, project_id, seq, type, title, state_id, assignee_id, cycle_id,
                                     start_date, due_date, actual_start, completed_at,
                                     estimate_hours, spent_hours, estimate_points, progress, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5,
                     (SELECT id FROM states WHERE project_id = ?2 AND name = ?6),
                     (SELECT m.id FROM members m JOIN project_members pm ON pm.member_id = m.id WHERE pm.project_id = ?2 AND m.name = ?7),
                     (SELECT id FROM cycles WHERE project_id = ?2 AND name = ?8),
                     ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?3, ?17, ?17)",
            params![
                new_id(), project_id, item.seq, item.kind.as_str(), item.title, item.state, item.assignee, item.sprint,
                item.planned_start, item.planned_end, item.actual_start, item.actual_end,
                item.estimate_hours, item.spent_hours, item.points, item.progress, NOW
            ],
        )?;
    }
    for item in ITEMS {
        for predecessor in item.depends_on {
            tx.execute(
                "INSERT INTO dependencies (id, predecessor_id, successor_id)
                 VALUES (?1, (SELECT id FROM work_items WHERE project_id = ?2 AND seq = ?3),
                             (SELECT id FROM work_items WHERE project_id = ?2 AND seq = ?4))",
                params![new_id(), project_id, predecessor, item.seq],
            )?;
        }
    }
    // Everything planned for Release 1.0 sits under the epic; the two backlog ideas do not.
    tx.execute(
        "UPDATE work_items SET parent_id = (SELECT id FROM work_items WHERE project_id = ?1 AND seq = 1)
         WHERE project_id = ?1 AND seq NOT IN (1, 12, 13)",
        [project_id],
    )?;
    // Sprint 4's burndown so far, rebuilt from when each of its work items was actually finished.
    for day in 7..=15 {
        tx.execute(
            "INSERT INTO cycle_snapshots (cycle_id, day, total_points, done_points, total_items, done_items)
             SELECT c.id, ?2, COALESCE(SUM(w.estimate_points), 0),
                    COALESCE(SUM(CASE WHEN w.completed_at <= ?2 THEN w.estimate_points END), 0),
                    COUNT(w.id), COUNT(CASE WHEN w.completed_at <= ?2 THEN 1 END)
             FROM cycles c JOIN work_items w ON w.cycle_id = c.id AND w.type NOT IN ('epic', 'milestone')
             WHERE c.project_id = ?1 AND c.name = 'Sprint 4'",
            params![project_id, format!("2026-12-{day:02}")],
        )?;
    }
    Ok(())
}
