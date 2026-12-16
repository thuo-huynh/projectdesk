mod common;

use common::{empty_project, item, sample};
use projectdesk_core::{ChangeSource, Health, NewWorkItem, WorkItemChange, WorkItemType};

fn titled(title: &str) -> NewWorkItem {
    NewWorkItem { title: title.into(), ..Default::default() }
}

#[test]
fn keys_increase_and_are_never_reused_even_after_deletes() {
    let (mut store, project_id) = empty_project();
    let a = store.create_work_item(&project_id, titled("A")).unwrap();
    let b = store.create_work_item(&project_id, titled("B")).unwrap();
    store.delete_work_items(std::slice::from_ref(&b.id)).unwrap();
    let c = store.create_work_item(&project_id, titled("C")).unwrap();
    assert_eq!([a.key, b.key, c.key], ["WEB-1", "WEB-2", "WEB-3"]);

    let keys: Vec<String> = store.work_items(&project_id).unwrap().into_iter().map(|i| i.key).collect();
    assert_eq!(keys, ["WEB-1", "WEB-3"]);
}

#[test]
fn the_sample_project_continues_at_mbk_21() {
    let (mut store, project_id) = sample();
    assert_eq!(store.create_work_item(&project_id, titled("New")).unwrap().key, "MBK-21");
}

#[test]
fn a_new_work_item_is_a_task_in_the_default_state() {
    let (mut store, project_id) = empty_project();
    let task = store.create_work_item(&project_id, titled("  Login page  ")).unwrap();
    assert_eq!(task.title, "Login page");
    assert_eq!(task.kind, WorkItemType::Task);
    assert_eq!(task.state, "Todo");
    assert!(store.create_work_item(&project_id, titled("   ")).is_err());
}

#[test]
fn an_edit_shows_immediately_in_the_project_list() {
    let (mut store, project_id) = sample();
    let bug = item(&store, &project_id, "MBK-7");
    store.update_work_item(&bug.id, WorkItemChange::Title("OTP not sent on first login (Android)".into())).unwrap();
    store.update_work_item(&bug.id, WorkItemChange::SpentHours(Some(12.5))).unwrap();
    let listed = item(&store, &project_id, "MBK-7");
    assert_eq!(listed.title, "OTP not sent on first login (Android)");
    assert_eq!(listed.spent_hours, Some(12.5));
}

#[test]
fn activity_records_old_and_new_values_with_names_not_ids() {
    let (mut store, project_id) = sample();
    let api = item(&store, &project_id, "MBK-5");
    let ha = store.members(&project_id).unwrap().into_iter().find(|m| m.name == "Hà Phương").unwrap();
    store.update_work_item(&api.id, WorkItemChange::Assignee(Some(ha.id))).unwrap();
    store.update_work_item(&api.id, WorkItemChange::EstimateHours(Some(72.0))).unwrap();

    let log: Vec<(String, Option<String>, Option<String>, ChangeSource)> = store
        .activity(&api.id)
        .unwrap()
        .into_iter()
        .map(|a| (a.field, a.old_value, a.new_value, a.source))
        .collect();
    assert_eq!(
        log,
        [
            ("estimateHours".into(), Some("64".into()), Some("72".into()), ChangeSource::App),
            ("assignee".into(), Some("Tuấn Lê".into()), Some("Hà Phương".into()), ChangeSource::App),
        ]
    );
}

#[test]
fn an_edit_that_changes_nothing_is_not_logged() {
    let (mut store, project_id) = sample();
    let api = item(&store, &project_id, "MBK-5");
    store.update_work_item(&api.id, WorkItemChange::Title("Internal transfer API".into())).unwrap();
    assert!(store.activity(&api.id).unwrap().is_empty());
}

#[test]
fn starting_and_finishing_work_sets_the_actual_dates() {
    let (mut store, project_id) = sample();
    let states = store.states(&project_id).unwrap();
    let state = |name: &str| states.iter().find(|s| s.name == name).unwrap().id.clone();
    let api = item(&store, &project_id, "MBK-5");

    let started = store.update_work_item(&api.id, WorkItemChange::State(state("In progress"))).unwrap();
    assert_eq!(started.actual_start.as_deref(), Some("2026-12-16"));
    assert_eq!(started.actual_end, None);

    store.set_today("2026-12-29").unwrap();
    let done = store.update_work_item(&api.id, WorkItemChange::State(state("Done"))).unwrap();
    assert_eq!(done.actual_start.as_deref(), Some("2026-12-16"), "the first start is kept");
    assert_eq!(done.actual_end.as_deref(), Some("2026-12-29"));
    assert_eq!(done.health, Health::DoneOnTime);

    let reopened = store.update_work_item(&api.id, WorkItemChange::State(state("In progress"))).unwrap();
    assert_eq!(reopened.actual_end, None);
}

#[test]
fn planned_dates_must_be_real_dates_in_order() {
    let (mut store, project_id) = sample();
    let api = item(&store, &project_id, "MBK-5");
    let err = store.update_work_item(&api.id, WorkItemChange::PlannedEnd(Some("2026-12-10".into()))).unwrap_err();
    assert_eq!(err.to_string(), "The planned end is before the planned start");
    let err = store.update_work_item(&api.id, WorkItemChange::PlannedEnd(Some("31/12/2026".into()))).unwrap_err();
    assert_eq!(err.to_string(), "\"31/12/2026\" is not a date (yyyy-mm-dd)");
}

#[test]
fn a_milestone_has_only_a_due_date_and_no_estimate_or_children() {
    let (mut store, project_id) = sample();
    let signoff = item(&store, &project_id, "MBK-4");
    assert!(store.update_work_item(&signoff.id, WorkItemChange::EstimateHours(Some(2.0))).is_err());
    assert!(store.update_work_item(&signoff.id, WorkItemChange::PlannedStart(Some("2026-12-15".into()))).is_err());
    let child = store.create_work_item(&project_id, titled("Prepare slides")).unwrap();
    let err = store.update_work_item(&child.id, WorkItemChange::Parent(Some(signoff.id))).unwrap_err();
    assert_eq!(err.to_string(), "A milestone cannot have sub-items");
}

#[test]
fn sub_items_go_three_levels_deep_and_never_under_themselves() {
    let (mut store, project_id) = empty_project();
    let ids: Vec<String> = ["L1", "L2", "L3", "L4"]
        .iter()
        .map(|t| store.create_work_item(&project_id, titled(t)).unwrap().id)
        .collect();
    store.update_work_item(&ids[1], WorkItemChange::Parent(Some(ids[0].clone()))).unwrap();
    store.update_work_item(&ids[2], WorkItemChange::Parent(Some(ids[1].clone()))).unwrap();
    let err = store.update_work_item(&ids[3], WorkItemChange::Parent(Some(ids[2].clone()))).unwrap_err();
    assert_eq!(err.to_string(), "Sub-items go at most three levels deep");
    let err = store.update_work_item(&ids[0], WorkItemChange::Parent(Some(ids[2].clone()))).unwrap_err();
    assert_eq!(err.to_string(), "A work item cannot be moved under its own sub-item");
}

#[test]
fn deleting_a_parent_moves_its_children_up() {
    let (mut store, project_id) = empty_project();
    let parent = store.create_work_item(&project_id, titled("Parent")).unwrap();
    let child = store
        .create_work_item(&project_id, NewWorkItem { parent_id: Some(parent.id.clone()), ..titled("Child") })
        .unwrap();
    store.delete_work_items(std::slice::from_ref(&parent.id)).unwrap();
    assert_eq!(store.work_item(&child.id).unwrap().parent_id, None);
    store.restore_work_item(&parent.id).unwrap();
    assert_eq!(store.work_items(&project_id).unwrap().len(), 2);
}

#[test]
fn bulk_edits_change_every_selected_item() {
    let (mut store, project_id) = sample();
    let sprint5 = item(&store, &project_id, "MBK-6").sprint_id.unwrap();
    let ids = vec![item(&store, &project_id, "MBK-12").id, item(&store, &project_id, "MBK-13").id];
    store.update_work_items(&ids, WorkItemChange::Sprint(Some(sprint5))).unwrap();
    assert_eq!(item(&store, &project_id, "MBK-12").sprint.as_deref(), Some("Sprint 5"));
    assert_eq!(item(&store, &project_id, "MBK-13").sprint.as_deref(), Some("Sprint 5"));
}

#[test]
fn the_detail_shows_children_and_both_sides_of_dependencies() {
    let (store, project_id) = sample();
    let design = item(&store, &project_id, "MBK-3");
    let detail = store.work_item_detail(&design.id).unwrap();
    let before: Vec<&str> = detail.predecessors.iter().map(|d| d.key.as_str()).collect();
    let after: Vec<&str> = detail.successors.iter().map(|d| d.key.as_str()).collect();
    assert_eq!(before, ["MBK-2"]);
    assert_eq!(after, ["MBK-4", "MBK-10"]);

    let epic = store.work_item_detail(&item(&store, &project_id, "MBK-1").id).unwrap();
    assert_eq!(epic.children.len(), 16);
}

#[test]
fn health_follows_the_rules_in_order_on_the_sample_project() {
    let (store, project_id) = sample();
    let health = |key: &str| {
        let i = item(&store, &project_id, key);
        (i.health, i.variance_days)
    };
    assert_eq!(health("MBK-2"), (Health::DoneLate, 1), "done Dec 5, due Dec 4");
    assert_eq!(health("MBK-17"), (Health::DoneOnTime, 0));
    assert_eq!(health("MBK-16"), (Health::Overdue, 4), "due Dec 12, still in progress");
    assert_eq!(health("MBK-3"), (Health::Overdue, 1));
    assert_eq!(health("MBK-19"), (Health::LateStart, 0), "planned to start Dec 14, not started");
    assert_eq!(health("MBK-7"), (Health::OverEstimate, 0), "11 h spent of 8 h");
    assert_eq!(health("MBK-12"), (Health::Unscheduled, 0));
    assert_eq!(health("MBK-5"), (Health::OnTrack, 0));
}

#[test]
fn a_parent_without_stored_progress_averages_its_children_by_points() {
    let (mut store, project_id) = empty_project();
    let states = store.states(&project_id).unwrap();
    let done = states.iter().find(|s| s.name == "Done").unwrap().id.clone();
    let parent = store.create_work_item(&project_id, titled("Epic")).unwrap();
    let child = |store: &mut projectdesk_core::Store, points: f64| {
        store
            .create_work_item(
                &project_id,
                NewWorkItem { parent_id: Some(parent.id.clone()), estimate_points: Some(points), ..titled("Child") },
            )
            .unwrap()
    };
    let small = child(&mut store, 1.0);
    let big = child(&mut store, 3.0);
    store.update_work_item(&small.id, WorkItemChange::State(done)).unwrap();
    store.update_work_item(&big.id, WorkItemChange::Progress(Some(50))).unwrap();
    // (1 × 100 + 3 × 50) / 4 = 62.5
    assert_eq!(store.work_item(&parent.id).unwrap().derived_progress, 63);
}
