mod common;

use common::{empty_project, item, sample};
use projectdesk_core::{BurndownUnit, NewSprint, NewWorkItem, SprintStatus, Store, UnfinishedWork, WorkItemChange};

fn sprint(name: &str, start: &str, end: &str) -> NewSprint {
    NewSprint { name: name.into(), start_date: start.into(), end_date: end.into(), goal: None }
}

/// A 10-day sprint, Jan 4–13 2027, with five tasks of 1, 2, 3, 5 and 8 points (19 in all).
fn ten_day_sprint() -> (Store, String, String, Vec<String>) {
    let (mut store, project_id) = empty_project();
    store.set_today("2027-01-04").unwrap();
    let s = store.create_sprint(&project_id, sprint("Sprint 1", "2027-01-04", "2027-01-13")).unwrap();
    let ids = [1.0, 2.0, 3.0, 5.0, 8.0]
        .iter()
        .enumerate()
        .map(|(n, points)| {
            store
                .create_work_item(
                    &project_id,
                    NewWorkItem {
                        title: format!("Task {n}"),
                        estimate_points: Some(*points),
                        sprint_id: Some(s.id.clone()),
                        ..Default::default()
                    },
                )
                .unwrap()
                .id
        })
        .collect();
    store.start_sprint(&s.id).unwrap();
    (store, project_id, s.id, ids)
}

fn done_state(store: &Store, project_id: &str) -> String {
    store.states(project_id).unwrap().into_iter().find(|s| s.name == "Done").unwrap().id
}

#[test]
fn the_burndown_matches_a_known_ten_day_data_set_day_by_day() {
    let (mut store, project_id, sprint_id, tasks) = ten_day_sprint();
    let done = done_state(&store, &project_id);
    // Day 2: 1 pt done. Day 4: 3 pt done. Day 5: scope +4 pt. Day 7: 5 pt done. Day 9: 2 pt done.
    let script: [(&str, Option<usize>); 5] = [
        ("2027-01-05", Some(0)),
        ("2027-01-07", Some(2)),
        ("2027-01-08", None),
        ("2027-01-10", Some(3)),
        ("2027-01-12", Some(1)),
    ];
    for (day, finish) in script {
        store.set_today(day).unwrap();
        match finish {
            Some(index) => {
                store.update_work_item(&tasks[index], WorkItemChange::State(done.clone())).unwrap();
            }
            None => {
                store
                    .create_work_item(
                        &project_id,
                        NewWorkItem {
                            title: "Added by the client".into(),
                            estimate_points: Some(4.0),
                            sprint_id: Some(sprint_id.clone()),
                            ..Default::default()
                        },
                    )
                    .unwrap();
            }
        }
    }
    store.set_today("2027-01-12").unwrap();

    let rows = store.burndown(&sprint_id, BurndownUnit::Points).unwrap();
    let remaining: Vec<Option<f64>> = rows.iter().map(|r| r.remaining).collect();
    assert_eq!(
        remaining,
        [
            Some(19.0), Some(18.0), Some(18.0), Some(15.0), Some(19.0),
            Some(19.0), Some(14.0), Some(14.0), Some(12.0), None,
        ]
    );
    let totals: Vec<Option<f64>> = rows.iter().map(|r| r.total).collect();
    assert_eq!(totals[3], Some(19.0));
    assert_eq!(totals[4], Some(23.0), "scope added on day 5 shows as a step up");
    let ideal: Vec<f64> = rows.iter().map(|r| r.ideal).collect();
    assert_eq!(ideal[0], 19.0);
    assert_eq!(ideal[9], 0.0);
    assert_eq!(ideal[3], 12.67);

    let items = store.burndown(&sprint_id, BurndownUnit::Items).unwrap();
    assert_eq!(items[8].remaining, Some(2.0), "6 tasks, 4 done");
}

#[test]
fn a_project_has_at_most_one_active_sprint() {
    let (mut store, project_id, _, _) = ten_day_sprint();
    let next = store.create_sprint(&project_id, sprint("Sprint 2", "2027-01-14", "2027-01-27")).unwrap();
    let err = store.start_sprint(&next.id).unwrap_err();
    assert_eq!(err.to_string(), "Sprint 1 is still active. Complete it first.");
}

#[test]
fn completing_a_sprint_moves_unfinished_work_to_the_next_sprint_or_the_backlog() {
    let (mut store, project_id, sprint_id, tasks) = ten_day_sprint();
    let done = done_state(&store, &project_id);
    store.update_work_item(&tasks[0], WorkItemChange::State(done)).unwrap();
    let next = store.create_sprint(&project_id, sprint("Sprint 2", "2027-01-14", "2027-01-27")).unwrap();

    assert_eq!(store.complete_sprint(&sprint_id, UnfinishedWork::NextSprint).unwrap(), 4);
    assert_eq!(store.sprint(&sprint_id).unwrap().status, SprintStatus::Completed);
    assert_eq!(store.work_item(&tasks[0]).unwrap().sprint.as_deref(), Some("Sprint 1"), "done work stays");
    assert_eq!(store.work_item(&tasks[1]).unwrap().sprint_id.as_deref(), Some(next.id.as_str()));

    store.start_sprint(&next.id).unwrap();
    assert_eq!(store.complete_sprint(&next.id, UnfinishedWork::Backlog).unwrap(), 4);
    assert_eq!(store.work_item(&tasks[1]).unwrap().sprint_id, None);
}

#[test]
fn the_sprint_summary_counts_points_and_progress_per_member() {
    let (store, project_id) = sample();
    let sprint4 = item(&store, &project_id, "MBK-7").sprint_id.unwrap();
    let summary = store.sprint_summary(&sprint4).unwrap();
    assert_eq!(summary.sprint.name, "Sprint 4");
    assert!(summary.done_points <= summary.total_points);
    let total: f64 = summary.per_member.iter().map(|m| m.total_points).sum();
    assert_eq!(total, summary.total_points);
}

#[test]
fn the_sample_sprint_has_its_history_from_the_first_day() {
    let (store, project_id) = sample();
    let sprint4 = item(&store, &project_id, "MBK-7").sprint_id.unwrap();
    let rows = store.burndown(&sprint4, BurndownUnit::Points).unwrap();
    assert_eq!(rows.len(), 14);
    assert!(rows[0].remaining.is_some());
    assert!(rows[13].remaining.is_none(), "Dec 20 is in the future");
}

#[test]
fn load_spreads_hours_over_the_planned_days() {
    let (store, project_id) = sample();
    let loads = store.member_load(&project_id, "2026-12-14").unwrap();
    let members = store.members(&project_id).unwrap();
    let tuan = members.iter().find(|m| m.name == "Tuấn Lê").unwrap();
    let load = loads.iter().find(|l| l.member_id == tuan.id).unwrap();
    // MBK-7: 8 h, all 4 days in the week. MBK-5: 64 h over Dec 17–30 (14 days), 4 of them this week.
    assert_eq!(load.hours, 26.3);
    assert_eq!(load.percent, 66);
}

#[test]
fn load_uses_points_times_hours_per_point_when_there_is_no_estimate() {
    let (mut store, project_id) = empty_project();
    let member = store
        .create_member(&project_id, projectdesk_core::NewMember { name: "Lan".into(), ..Default::default() })
        .unwrap();
    store
        .create_work_item(
            &project_id,
            NewWorkItem {
                title: "Points only".into(),
                assignee_id: Some(member.id.clone()),
                estimate_points: Some(13.0),
                planned_start: Some("2027-01-04".into()),
                planned_end: Some("2027-01-08".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let load = &store.member_load(&project_id, "2027-01-04").unwrap()[0];
    assert_eq!(load.hours, 52.0);
    assert_eq!(load.percent, 130);
}

#[test]
fn the_overview_numbers_match_the_sample_project() {
    let (store, project_id) = sample();
    let overview = store.project_overview(&project_id).unwrap();
    assert_eq!(overview.days_to_delivery, Some(23));
    assert_eq!(overview.next_milestone.as_ref().map(|m| m.key.as_str()), Some("MBK-4"));
    assert_eq!(overview.active_sprint.as_ref().map(|s| s.name.as_str()), Some("Sprint 4"));

    let late: Vec<&str> = overview.late_items.iter().map(|i| i.key.as_str()).collect();
    let listed: Vec<String> = store
        .work_items(&project_id)
        .unwrap()
        .into_iter()
        .filter(|i| i.health.is_late())
        .map(|i| i.key)
        .collect();
    assert_eq!(late.len(), listed.len(), "same as the List with the Late filter");
    assert_eq!(late.first(), Some(&"MBK-16"), "most days late first");
}

#[test]
fn the_home_page_lists_each_project_with_its_numbers() {
    let (store, _) = sample();
    let rows = store.project_summaries().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].next_milestone.as_deref(), Some("Client design sign-off"));
    assert!(rows[0].late_count > 0);
}
