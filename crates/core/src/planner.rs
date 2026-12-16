//! Team planner load, the Overview numbers and the Home list (SPEC 4.8 and 4.9).

use crate::domain::{
    Health, MemberLoad, ProjectOverview, ProjectSummary, SprintStatus, StateGroup, WorkItem, WorkItemType,
};
use crate::health::percent_complete;
use crate::store::{add_days, days_between, Result, Store};

/// Hours a work item plans: its estimate, or points × the project's hours per point.
fn planned_hours(item: &WorkItem, hours_per_point: f64) -> f64 {
    item.estimate_hours.or(item.estimate_points.map(|p| p * hours_per_point)).unwrap_or(0.0)
}

/// How many days late an item is: past its due date when overdue, past its start when not started.
fn days_late(item: &WorkItem, today: &str) -> i64 {
    match item.health {
        Health::Overdue => item.variance_days,
        Health::LateStart => item.planned_start.as_deref().and_then(|s| days_between(s, today).ok()).unwrap_or(0),
        _ => 0,
    }
}

fn next_milestone(items: &[WorkItem], today: &str) -> Option<WorkItem> {
    items
        .iter()
        .filter(|i| i.kind == WorkItemType::Milestone && i.state_group != StateGroup::Completed)
        .filter(|i| i.state_group != StateGroup::Cancelled)
        .filter_map(|i| i.planned_end.clone().map(|d| (d, i)))
        .filter(|(d, _)| d.as_str() >= today)
        .min_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, i)| i.clone())
}

/// Late items (Overdue and Late start), most days late first.
fn late_items(items: &[WorkItem], today: &str) -> Vec<WorkItem> {
    let mut late: Vec<WorkItem> = items.iter().filter(|i| i.health.is_late()).cloned().collect();
    late.sort_by_key(|i| (-days_late(i, today), i.seq));
    late
}

impl Store {
    /// Each active member's planned hours in the 7 days from `week_start`, against their capacity.
    /// A work item's hours spread evenly over its planned days; done and cancelled work is left out.
    pub fn member_load(&self, project_id: &str, week_start: &str) -> Result<Vec<MemberLoad>> {
        let hours_per_point = self.project(project_id)?.hours_per_point;
        let week_end = add_days(week_start, 6)?;
        let items = self.work_items(project_id)?;
        let mut loads = Vec::new();
        for member in self.members(project_id)? {
            let mut hours = 0.0;
            for item in items.iter().filter(|i| i.assignee_id.as_deref() == Some(member.id.as_str())) {
                if matches!(item.state_group, StateGroup::Completed | StateGroup::Cancelled)
                    || matches!(item.kind, WorkItemType::Epic | WorkItemType::Milestone)
                {
                    continue;
                }
                let (Some(start), Some(end)) = (item.planned_start.as_deref().or(item.planned_end.as_deref()), item.planned_end.as_deref()) else {
                    continue;
                };
                let first = start.max(week_start);
                let last = end.min(week_end.as_str());
                if first > last {
                    continue;
                }
                let span = (days_between(start, end)? + 1) as f64;
                let overlap = (days_between(first, last)? + 1) as f64;
                hours += planned_hours(item, hours_per_point) * overlap / span;
            }
            let capacity = member.capacity_hours_per_week;
            let percent = if capacity > 0.0 { (hours / capacity * 100.0).round() as i64 } else { 0 };
            loads.push(MemberLoad { member_id: member.id, hours: (hours * 10.0).round() / 10.0, capacity, percent });
        }
        Ok(loads)
    }

    pub fn project_overview(&self, project_id: &str) -> Result<ProjectOverview> {
        let project = self.project(project_id)?;
        let today = self.today_iso();
        let items = self.work_items(project_id)?;
        let done: Vec<&WorkItem> = items
            .iter()
            .filter(|i| i.state_group == StateGroup::Completed && i.estimate_hours.is_some())
            .collect();
        Ok(ProjectOverview {
            percent_complete: percent_complete(&items),
            days_to_delivery: project.end_date.as_deref().and_then(|end| days_between(&today, end).ok()),
            late_items: late_items(&items, &today),
            done_estimate_hours: done.iter().filter_map(|i| i.estimate_hours).sum(),
            done_spent_hours: done.iter().filter_map(|i| i.spent_hours).sum(),
            next_milestone: next_milestone(&items, &today),
            active_sprint: self.sprints(project_id)?.into_iter().find(|s| s.status == SprintStatus::Active),
            project,
        })
    }

    /// One row per live project for the Home page.
    pub fn project_summaries(&self) -> Result<Vec<ProjectSummary>> {
        let today = self.today_iso();
        self.projects()?
            .into_iter()
            .map(|project| {
                let items = self.work_items(&project.id)?;
                let milestone = next_milestone(&items, &today);
                Ok(ProjectSummary {
                    percent_complete: percent_complete(&items),
                    late_count: items.iter().filter(|i| i.health.is_late()).count() as i64,
                    next_milestone: milestone.as_ref().map(|m| m.title.clone()),
                    next_milestone_date: milestone.and_then(|m| m.planned_end),
                    id: project.id,
                    key: project.key,
                    name: project.name,
                    client: project.client,
                    status: project.status,
                    start_date: project.start_date,
                    end_date: project.end_date,
                })
            })
            .collect()
    }
}
