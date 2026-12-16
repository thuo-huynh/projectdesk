//! Health, variance and derived progress (SPEC section 5 and the data rules in section 3).

use std::collections::HashMap;

use chrono::NaiveDate;

use crate::domain::{Health, StateGroup, WorkItem, WorkItemType};
use crate::store::parse_date;

fn date(value: &Option<String>) -> Option<NaiveDate> {
    value.as_deref().and_then(|v| parse_date(v).ok())
}

/// The first rule that holds wins: Done late, Done on time, Overdue, Late start, Over estimate,
/// Unscheduled, On track. Cancelled work is never late.
pub(crate) fn health(item: &WorkItem, today: NaiveDate) -> Health {
    let (due, start) = (date(&item.planned_end), date(&item.planned_start));
    match item.state_group {
        StateGroup::Completed => {
            return match (date(&item.actual_end), due) {
                (Some(end), Some(due)) if end > due => Health::DoneLate,
                _ => Health::DoneOnTime,
            }
        }
        StateGroup::Cancelled => return Health::OnTrack,
        _ => {}
    }
    if due.is_some_and(|d| today > d) {
        return Health::Overdue;
    }
    if start.is_some_and(|s| today > s) && item.actual_start.is_none() {
        return Health::LateStart;
    }
    if let (Some(estimate), Some(spent)) = (item.estimate_hours, item.spent_hours) {
        if estimate > 0.0 && spent > estimate {
            return Health::OverEstimate;
        }
    }
    if due.is_none() {
        return Health::Unscheduled;
    }
    Health::OnTrack
}

/// Days past the planned end: actual end − planned end when done, today − planned end when overdue, else 0.
pub(crate) fn variance_days(item: &WorkItem, health: Health, today: NaiveDate) -> i64 {
    let Some(due) = date(&item.planned_end) else { return 0 };
    match health {
        Health::DoneLate | Health::DoneOnTime => date(&item.actual_end).map_or(0, |end| (end - due).num_days()),
        Health::Overdue => (today - due).num_days(),
        _ => 0,
    }
}

/// Fills `health`, `variance_days` and `derived_progress` for every item of one project.
/// A parent's progress is the mean of its children weighted by points, or by count when no child has points.
pub(crate) fn finish(items: &mut [WorkItem], today: NaiveDate) {
    let mut children: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(parent) = &item.parent_id {
            children.entry(parent.clone()).or_default().push(index);
        }
    }
    let mut memo: HashMap<usize, f64> = HashMap::new();
    for index in 0..items.len() {
        let value = progress_of(index, items, &children, &mut memo, 0);
        items[index].derived_progress = value.round() as i64;
    }
    for item in items.iter_mut() {
        item.health = health(item, today);
        item.variance_days = variance_days(item, item.health, today);
    }
}

fn progress_of(
    index: usize,
    items: &[WorkItem],
    children: &HashMap<String, Vec<usize>>,
    memo: &mut HashMap<usize, f64>,
    depth: usize,
) -> f64 {
    if let Some(v) = memo.get(&index) {
        return *v;
    }
    let item = &items[index];
    let value = if item.state_group == StateGroup::Completed {
        100.0
    } else if let Some(p) = item.progress {
        p as f64
    } else if let Some(kids) = children.get(&item.id).filter(|k| !k.is_empty() && depth < 8) {
        let kids: Vec<usize> =
            kids.iter().copied().filter(|&k| items[k].state_group != StateGroup::Cancelled).collect();
        let weighted = kids.iter().any(|&k| items[k].estimate_points.unwrap_or(0.0) > 0.0);
        let (mut sum, mut weight) = (0.0, 0.0);
        for k in kids {
            let w = if weighted { items[k].estimate_points.unwrap_or(0.0) } else { 1.0 };
            sum += w * progress_of(k, items, children, memo, depth + 1);
            weight += w;
        }
        if weight > 0.0 { sum / weight } else { 0.0 }
    } else {
        0.0
    };
    memo.insert(index, value);
    value
}

/// Percent complete of a set of work items, ignoring cancelled work, epics and milestones:
/// done points over total points, or done count over count when nothing has points.
pub(crate) fn percent_complete(items: &[WorkItem]) -> i64 {
    let counted: Vec<&WorkItem> = items
        .iter()
        .filter(|i| i.state_group != StateGroup::Cancelled && !matches!(i.kind, WorkItemType::Epic | WorkItemType::Milestone))
        .collect();
    let points: f64 = counted.iter().map(|i| i.estimate_points.unwrap_or(0.0)).sum();
    let done = |i: &&&WorkItem| i.state_group == StateGroup::Completed;
    let ratio = if points > 0.0 {
        counted.iter().filter(done).map(|i| i.estimate_points.unwrap_or(0.0)).sum::<f64>() / points
    } else if !counted.is_empty() {
        counted.iter().filter(done).count() as f64 / counted.len() as f64
    } else {
        0.0
    };
    (ratio * 100.0).round() as i64
}
