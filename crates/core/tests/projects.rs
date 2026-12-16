mod common;

use common::{empty_project, sample};
use projectdesk_core::{
    MemberChange, MemberRemoval, NewMember, NewProject, NewWorkItem, ProjectChange, ProjectStatus, StateChange,
    StateGroup, Store, WorkItemChange,
};

#[test]
fn a_new_project_gets_the_five_default_states_with_todo_as_default() {
    let (store, project_id) = empty_project();
    let states = store.states(&project_id).unwrap();
    let names: Vec<&str> = states.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Backlog", "Todo", "In progress", "Done", "Cancelled"]);
    let default: Vec<&str> = states.iter().filter(|s| s.is_default).map(|s| s.name.as_str()).collect();
    assert_eq!(default, ["Todo"]);
}

#[test]
fn a_project_key_is_two_to_six_capital_letters_and_unique() {
    let (mut store, _) = empty_project();
    let new = |key: &str| NewProject { name: "Other".into(), key: key.into(), ..Default::default() };
    assert!(store.create_project(new("W")).is_err());
    assert!(store.create_project(new("TOOLONGX")).is_err());
    assert!(store.create_project(new("AB1")).is_err());
    let err = store.create_project(new("WEB")).unwrap_err();
    assert_eq!(err.to_string(), "The key WEB is already used by another project");
    assert_eq!(store.create_project(new("crm")).unwrap().key, "CRM");
}

#[test]
fn project_details_can_be_edited_and_archived_projects_leave_the_list() {
    let (mut store, project_id) = empty_project();
    store.update_project(&project_id, ProjectChange::Client(Some("ACME Corp".into()))).unwrap();
    let project = store.update_project(&project_id, ProjectChange::Status(ProjectStatus::AtRisk)).unwrap();
    assert_eq!(project.client.as_deref(), Some("ACME Corp"));
    assert_eq!(project.status, ProjectStatus::AtRisk);

    store.archive_project(&project_id).unwrap();
    assert!(store.projects().unwrap().is_empty());
}

#[test]
fn a_project_end_date_cannot_come_before_its_start() {
    let (mut store, project_id) = empty_project();
    store.update_project(&project_id, ProjectChange::StartDate(Some("2027-02-01".into()))).unwrap();
    let err = store.update_project(&project_id, ProjectChange::EndDate(Some("2027-01-01".into()))).unwrap_err();
    assert_eq!(err.to_string(), "The end date is before the start date");
}

#[test]
fn states_can_be_added_renamed_and_reordered() {
    let (mut store, project_id) = empty_project();
    let review = store.create_state(&project_id, "In review", StateGroup::Started).unwrap();
    store.move_state(&review.id, 3).unwrap();
    store.update_state(&review.id, StateChange::Name("Code review".into())).unwrap();
    let names: Vec<String> = store.states(&project_id).unwrap().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["Backlog", "Todo", "In progress", "Code review", "Done", "Cancelled"]);
    assert!(store.update_state(&review.id, StateChange::Name("done".into())).is_err());
}

#[test]
fn a_state_in_use_cannot_be_deleted() {
    let (mut store, project_id) = sample();
    let in_progress = store.states(&project_id).unwrap().into_iter().find(|s| s.name == "In progress").unwrap();
    let err = store.delete_state(&in_progress.id).unwrap_err();
    assert_eq!(err.to_string(), "5 work items are in \"In progress\". Move them first.");

    let cancelled = store.states(&project_id).unwrap().into_iter().find(|s| s.name == "Cancelled").unwrap();
    store.delete_state(&cancelled.id).unwrap();
    assert_eq!(store.states(&project_id).unwrap().len(), 4);
}

#[test]
fn a_new_member_joins_the_project_with_forty_hours_capacity_by_default() {
    let (mut store, project_id) = empty_project();
    let member = store
        .create_member(&project_id, NewMember { name: "Lan Ngô".into(), role: Some("Frontend".into()), ..Default::default() })
        .unwrap();
    assert_eq!(member.capacity_hours_per_week, 40.0);
    let names: Vec<String> = store.members(&project_id).unwrap().into_iter().map(|m| m.name).collect();
    assert_eq!(names, ["Lan Ngô"]);

    let member = store.update_member(&member.id, MemberChange::CapacityHoursPerWeek(32.0)).unwrap();
    assert_eq!(member.capacity_hours_per_week, 32.0);
}

#[test]
fn removing_a_member_with_assigned_work_deactivates_them_instead() {
    let (mut store, project_id) = empty_project();
    let busy = store.create_member(&project_id, NewMember { name: "Busy".into(), ..Default::default() }).unwrap();
    let idle = store.create_member(&project_id, NewMember { name: "Idle".into(), ..Default::default() }).unwrap();
    let task = store.create_work_item(&project_id, NewWorkItem { title: "Login page".into(), ..Default::default() }).unwrap();
    store.update_work_item(&task.id, WorkItemChange::Assignee(Some(busy.id.clone()))).unwrap();

    assert_eq!(store.remove_member(&busy.id).unwrap(), MemberRemoval::Deactivated);
    assert_eq!(store.remove_member(&idle.id).unwrap(), MemberRemoval::Deleted);
    assert!(store.members(&project_id).unwrap().is_empty());
    let all: Vec<(String, bool)> = store.all_members().unwrap().into_iter().map(|m| (m.name, m.active)).collect();
    assert_eq!(all, [("Busy".to_string(), false)]);
}

#[test]
fn work_can_only_be_assigned_to_members_of_the_project() {
    let (mut store, project_id) = empty_project();
    let other = store
        .create_project(NewProject { name: "Other".into(), key: "OTH".into(), ..Default::default() })
        .unwrap();
    let outsider = store.create_member(&other.id, NewMember { name: "Outsider".into(), ..Default::default() }).unwrap();
    let task = store.create_work_item(&project_id, NewWorkItem { title: "Task".into(), ..Default::default() }).unwrap();
    let err = store.update_work_item(&task.id, WorkItemChange::Assignee(Some(outsider.id))).unwrap_err();
    assert_eq!(err.to_string(), "That member is not in this project");
}

#[test]
fn a_daily_backup_is_written_once_per_day_and_old_ones_are_pruned() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("projectdesk.db")).unwrap();
    store.seed_sample_if_empty().unwrap();
    let backups = dir.path().join("backups");
    for day in 1..=16 {
        store.set_today(&format!("2026-12-{day:02}")).unwrap();
        assert!(store.backup_daily(&backups, 14).unwrap());
    }
    assert!(!store.backup_daily(&backups, 14).unwrap());
    let mut names: Vec<String> =
        std::fs::read_dir(&backups).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names.len(), 14);
    assert_eq!(names[0], "projectdesk-2026-12-03.db");
    let copy = Store::open(backups.join("projectdesk-2026-12-16.db")).unwrap();
    assert_eq!(copy.projects().unwrap()[0].key, "MBK");
}
