//! Domain types. Names follow CONTEXT.md.

use serde::Serialize;

/// The fixed category every state belongs to. Behaviour keys off the group, never the state's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StateGroup {
    Backlog,
    Unstarted,
    Started,
    Completed,
    Cancelled,
}

impl StateGroup {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Unstarted => "unstarted",
            Self::Started => "started",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "backlog" => Self::Backlog,
            "unstarted" => Self::Unstarted,
            "started" => Self::Started,
            "completed" => Self::Completed,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub id: String,
    pub name: String,
    pub group: StateGroup,
    pub color: String,
    pub is_default: bool,
}

/// The states every new project starts with: (name, group, color, is_default).
pub(crate) const DEFAULT_STATES: [(&str, StateGroup, &str, bool); 5] = [
    ("Backlog", StateGroup::Backlog, "#A1A1AA", false),
    ("Todo", StateGroup::Unstarted, "#A1A1AA", true),
    ("In progress", StateGroup::Started, "#D97706", false),
    ("Done", StateGroup::Completed, "#4F46E5", false),
    ("Cancelled", StateGroup::Cancelled, "#A1A1AA", false),
];

/// A person who can be assigned work. Members never sign in.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    pub color: String,
    pub capacity_hours_per_week: f64,
}

/// What kind of work a work item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkItemType {
    Task,
    Bug,
    Feature,
    ChangeRequest,
    Epic,
    Milestone,
}

impl WorkItemType {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Bug => "bug",
            Self::Feature => "feature",
            Self::ChangeRequest => "cr",
            Self::Epic => "epic",
            Self::Milestone => "milestone",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "task" => Self::Task,
            "bug" => Self::Bug,
            "feature" => Self::Feature,
            "cr" => Self::ChangeRequest,
            "epic" => Self::Epic,
            "milestone" => Self::Milestone,
            _ => return None,
        })
    }
}

/// A work item as shown in lists, with its state, assignee and sprint resolved to names.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkItem {
    pub id: String,
    pub key: String,
    pub kind: WorkItemType,
    pub title: String,
    pub state: String,
    pub state_group: StateGroup,
    pub assignee: Option<String>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub actual_start: Option<String>,
    pub actual_end: Option<String>,
    pub estimate_hours: Option<f64>,
    pub spent_hours: Option<f64>,
    pub estimate_points: Option<f64>,
    pub progress: Option<i64>,
    pub sprint: Option<String>,
}
