mod common;

use common::{item, sample};

fn dates(store: &projectdesk_core::Store, project_id: &str, key: &str) -> (Option<String>, Option<String>) {
    let i = item(store, project_id, key);
    (i.planned_start, i.planned_end)
}

fn d(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn a_dependency_cycle_is_rejected() {
    let (mut store, project_id) = sample();
    // MBK-2 → MBK-3 → MBK-4 → MBK-5 already; MBK-5 → MBK-2 would close the loop.
    let api = item(&store, &project_id, "MBK-5").id;
    let srs = item(&store, &project_id, "MBK-2").id;
    let err = store.add_dependency(&api, &srs, 0).unwrap_err();
    assert_eq!(err.to_string(), "That dependency would create a cycle");
    assert!(store.add_dependency(&srs, &srs, 0).is_err());
}

#[test]
fn moving_a_task_pushes_its_successor_chain_only_where_needed() {
    let (mut store, project_id) = sample();
    let design = item(&store, &project_id, "MBK-3").id;
    // Design slips three days: Dec 15 → Dec 18.
    let shifts = store.move_work_item(&design, d("2026-12-07"), d("2026-12-18")).unwrap();

    let keys: Vec<&str> = shifts.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["MBK-3", "MBK-4", "MBK-5"]);
    assert_eq!(dates(&store, &project_id, "MBK-4"), (None, d("2026-12-18")), "milestone on the design's last day");
    assert_eq!(dates(&store, &project_id, "MBK-5"), (d("2026-12-19"), d("2027-01-01")), "API keeps its 14 days");
    assert_eq!(dates(&store, &project_id, "MBK-6"), (d("2026-12-21"), d("2027-01-01")), "already late enough");
    assert_eq!(dates(&store, &project_id, "MBK-8"), (d("2027-01-04"), d("2027-01-07")));
}

#[test]
fn lag_days_add_to_the_push() {
    let (mut store, project_id) = sample();
    let design = item(&store, &project_id, "MBK-3").id;
    let guide = item(&store, &project_id, "MBK-10").id;
    store.add_dependency(&design, &guide, 5).unwrap();
    store.move_work_item(&design, d("2026-12-07"), d("2026-12-18")).unwrap();
    // Guide may start Dec 18 + 1 + 5 = Dec 24 and keeps its 4 days.
    assert_eq!(dates(&store, &project_id, "MBK-10"), (d("2026-12-24"), d("2026-12-27")));
}

#[test]
fn undo_restores_every_pushed_date() {
    let (mut store, project_id) = sample();
    let before: Vec<_> = store.work_items(&project_id).unwrap().into_iter().map(|i| (i.key, i.planned_start, i.planned_end)).collect();
    let srs = item(&store, &project_id, "MBK-2").id;
    let shifts = store.move_work_item(&srs, d("2026-12-10"), d("2026-12-20")).unwrap();
    assert!(shifts.len() > 3);
    store.undo_shifts(&shifts).unwrap();
    let after: Vec<_> = store.work_items(&project_id).unwrap().into_iter().map(|i| (i.key, i.planned_start, i.planned_end)).collect();
    assert_eq!(before, after);
}
