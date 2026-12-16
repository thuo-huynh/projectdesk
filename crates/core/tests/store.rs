use projectdesk_core::{StateGroup, Store, WorkItemType};

#[test]
fn a_new_store_has_no_projects() {
    let store = Store::open_in_memory().unwrap();
    assert!(store.projects().unwrap().is_empty());
}

#[test]
fn seeding_an_empty_store_adds_the_sample_project() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(store.seed_sample_if_empty().unwrap());

    let projects = store.projects().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].key, "MBK");
    assert_eq!(projects[0].id, "0193f2a1-7c4e-7b10-9d2f-5a6e1c0b8f31", "same project id as the sample workbook's _meta sheet");
    assert_eq!(projects[0].name, "Mobile Banking · ABC Bank");
    assert_eq!(projects[0].client.as_deref(), Some("ABC Bank"));
    assert_eq!(projects[0].start_date.as_deref(), Some("2026-12-01"));
    assert_eq!(projects[0].end_date.as_deref(), Some("2027-01-08"));
}

#[test]
fn seeding_again_does_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    store.seed_sample_if_empty().unwrap();
    assert!(!store.seed_sample_if_empty().unwrap());
    assert_eq!(store.projects().unwrap().len(), 1);
}

#[test]
fn the_sample_project_has_the_five_default_states_in_order() {
    let mut store = Store::open_in_memory().unwrap();
    store.seed_sample_if_empty().unwrap();
    let project = &store.projects().unwrap()[0];

    let states: Vec<(String, StateGroup)> = store
        .states(&project.id)
        .unwrap()
        .into_iter()
        .map(|s| (s.name, s.group))
        .collect();
    assert_eq!(
        states,
        vec![
            ("Backlog".to_string(), StateGroup::Backlog),
            ("Todo".to_string(), StateGroup::Unstarted),
            ("In progress".to_string(), StateGroup::Started),
            ("Done".to_string(), StateGroup::Completed),
            ("Cancelled".to_string(), StateGroup::Cancelled),
        ]
    );
}

#[test]
fn the_sample_project_has_its_four_members_with_roles() {
    let mut store = Store::open_in_memory().unwrap();
    store.seed_sample_if_empty().unwrap();
    let project = &store.projects().unwrap()[0];

    let members: Vec<(String, Option<String>)> = store
        .members(&project.id)
        .unwrap()
        .into_iter()
        .map(|m| (m.name, m.role))
        .collect();
    assert_eq!(
        members,
        vec![
            ("Minh Anh".to_string(), Some("BA · PM".to_string())),
            ("Tuấn Lê".to_string(), Some("Backend".to_string())),
            ("Hà Phương".to_string(), Some("Mobile".to_string())),
            ("Quốc Bảo".to_string(), Some("QA".to_string())),
        ]
    );
}

#[test]
fn the_sample_work_items_match_the_sample_workbook() {
    let mut store = Store::open_in_memory().unwrap();
    store.seed_sample_if_empty().unwrap();
    let project = &store.projects().unwrap()[0];
    let items = store.work_items(&project.id).unwrap();

    let keys: Vec<&str> = items.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "MBK-1", "MBK-2", "MBK-3", "MBK-4", "MBK-5", "MBK-6", "MBK-7", "MBK-8", "MBK-9", "MBK-10",
            "MBK-11", "MBK-12", "MBK-13", "MBK-14", "MBK-15", "MBK-16", "MBK-17", "MBK-19", "MBK-20",
        ]
    );

    let bug = items.iter().find(|w| w.key == "MBK-7").unwrap();
    assert_eq!(bug.kind, WorkItemType::Bug);
    assert_eq!(bug.title, "OTP not sent on first login");
    assert_eq!(bug.state, "In progress");
    assert_eq!(bug.state_group, StateGroup::Started);
    assert_eq!(bug.assignee.as_deref(), Some("Tuấn Lê"));
    assert_eq!(bug.planned_start.as_deref(), Some("2026-12-14"));
    assert_eq!(bug.planned_end.as_deref(), Some("2026-12-17"));
    assert_eq!(bug.actual_start.as_deref(), Some("2026-12-14"));
    assert_eq!(bug.actual_end, None);
    assert_eq!(bug.estimate_hours, Some(8.0));
    assert_eq!(bug.spent_hours, Some(11.0));
    assert_eq!(bug.sprint.as_deref(), Some("Sprint 4"));

    let cr = items.iter().find(|w| w.key == "MBK-13").unwrap();
    assert_eq!(cr.kind, WorkItemType::ChangeRequest);
    assert_eq!(cr.state_group, StateGroup::Backlog);
    assert_eq!(cr.assignee, None);
}

#[test]
fn data_survives_closing_and_reopening_the_database_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("projectdesk.db");
    {
        let mut store = Store::open(&path).unwrap();
        store.seed_sample_if_empty().unwrap();
    }

    let mut reopened = Store::open(&path).unwrap();
    assert!(!reopened.seed_sample_if_empty().unwrap());
    let project = &reopened.projects().unwrap()[0];
    assert_eq!(project.key, "MBK");
    assert_eq!(reopened.work_items(&project.id).unwrap().len(), 19);
    assert_eq!(reopened.schema_version().unwrap(), Store::latest_schema_version());
}

#[test]
fn the_sample_epic_has_no_stored_progress_so_it_is_derived_from_its_children() {
    let mut store = Store::open_in_memory().unwrap();
    store.seed_sample_if_empty().unwrap();
    let project = &store.projects().unwrap()[0];
    let items = store.work_items(&project.id).unwrap();
    let epic = items.iter().find(|i| i.key == "MBK-1").unwrap();
    assert_eq!(epic.kind, WorkItemType::Epic);
    assert_eq!(epic.progress, None);
}
