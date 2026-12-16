//! Domain types. Names follow CONTEXT.md. Types that cross to the frontend serialize as camelCase
//! and are mirrored in `src/lib/api.ts`.

use serde::{Deserialize, Serialize};

/// A closed set of values stored as text. One table gives the stored text, so the database,
/// the frontend and serde always agree.
macro_rules! str_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { $( #[serde(rename = $text)] $variant ),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

str_enum! {
    /// The fixed category every state belongs to. Behaviour keys off the group, never the state's name.
    StateGroup { Backlog = "backlog", Unstarted = "unstarted", Started = "started", Completed = "completed", Cancelled = "cancelled" }
}

str_enum! {
    /// What kind of work a work item is.
    WorkItemType { Task = "task", Bug = "bug", Feature = "feature", ChangeRequest = "cr", Epic = "epic", Milestone = "milestone" }
}

str_enum! {
    ProjectStatus { OnTrack = "on_track", AtRisk = "at_risk", OffTrack = "off_track", Done = "done" }
}

str_enum! {
    Priority { Urgent = "urgent", High = "high", Medium = "medium", Low = "low", None = "none" }
}

str_enum! {
    SprintStatus { Upcoming = "upcoming", Active = "active", Completed = "completed" }
}

str_enum! {
    /// Where a change came from, recorded in the activity log.
    ChangeSource { App = "app", ExcelSync = "excel_sync" }
}

str_enum! {
    /// One value per work item comparing planned against actual and today (SPEC section 5).
    Health {
        DoneLate = "done_late", DoneOnTime = "done_on_time", Overdue = "overdue", LateStart = "late_start",
        OverEstimate = "over_estimate", Unscheduled = "unscheduled", OnTrack = "on_track",
    }
}

impl Health {
    /// Overdue or Late start: what the "Late" quick filter and "Needs attention" show.
    pub fn is_late(self) -> bool {
        matches!(self, Self::Overdue | Self::LateStart)
    }
}

/// A project's name, client, status and dates.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub key: String,
    pub name: String,
    pub client: Option<String>,
    pub description: Option<String>,
    pub status: ProjectStatus,
    pub status_note: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub color: Option<String>,
    pub hours_per_point: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProject {
    pub name: String,
    pub key: String,
    #[serde(default)]
    pub client: Option<String>,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
}

/// One edit to a project, as made by an in-place edit in the UI.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "camelCase")]
pub enum ProjectChange {
    Name(String),
    Client(Option<String>),
    Description(Option<String>),
    Status(ProjectStatus),
    StatusNote(Option<String>),
    StartDate(Option<String>),
    EndDate(Option<String>),
    Color(Option<String>),
    HoursPerPoint(f64),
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

/// A state every new project starts with.
pub(crate) struct DefaultState {
    pub name: &'static str,
    pub group: StateGroup,
    pub color: &'static str,
    pub is_default: bool,
}

pub(crate) const DEFAULT_STATES: [DefaultState; 5] = [
    DefaultState { name: "Backlog", group: StateGroup::Backlog, color: "#A1A1AA", is_default: false },
    DefaultState { name: "Todo", group: StateGroup::Unstarted, color: "#A1A1AA", is_default: true },
    DefaultState { name: "In progress", group: StateGroup::Started, color: "#D97706", is_default: false },
    DefaultState { name: "Done", group: StateGroup::Completed, color: "#4F46E5", is_default: false },
    DefaultState { name: "Cancelled", group: StateGroup::Cancelled, color: "#A1A1AA", is_default: false },
];

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "camelCase")]
pub enum StateChange {
    Name(String),
    Group(StateGroup),
    Color(String),
    IsDefault(bool),
}

/// The capacity a member gets when none is entered.
pub const DEFAULT_CAPACITY_HOURS_PER_WEEK: f64 = 40.0;

/// A person who can be assigned work. Members never sign in.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub role: Option<String>,
    pub color: String,
    pub capacity_hours_per_week: f64,
    pub active: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewMember {
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub capacity_hours_per_week: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "camelCase")]
pub enum MemberChange {
    Name(String),
    Email(Option<String>),
    Role(Option<String>),
    CapacityHoursPerWeek(f64),
    Active(bool),
}

/// What removing a member did: members with assigned work are deactivated instead (SPEC 4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MemberRemoval {
    Deleted,
    Deactivated,
}

/// A work item as shown in lists, with the ids needed to edit it and its state, member and sprint
/// resolved to names.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkItem {
    pub id: String,
    pub key: String,
    pub seq: i64,
    pub kind: WorkItemType,
    pub title: String,
    pub state_id: String,
    pub state: String,
    pub state_group: StateGroup,
    pub priority: Priority,
    pub assignee_id: Option<String>,
    pub assignee: Option<String>,
    pub parent_id: Option<String>,
    pub sprint_id: Option<String>,
    pub sprint: Option<String>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub actual_start: Option<String>,
    pub actual_end: Option<String>,
    pub estimate_hours: Option<f64>,
    pub spent_hours: Option<f64>,
    pub estimate_points: Option<f64>,
    /// The stored progress; None means derived (see `derived_progress`).
    pub progress: Option<i64>,
    /// Progress shown to the user: stored, or derived from state and children.
    pub derived_progress: i64,
    pub sort_order: f64,
    pub health: Health,
    pub variance_days: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewWorkItem {
    pub title: String,
    #[serde(default)]
    pub kind: Option<WorkItemType>,
    #[serde(default)]
    pub state_id: Option<String>,
    #[serde(default)]
    pub assignee_id: Option<String>,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub sprint_id: Option<String>,
    #[serde(default)]
    pub planned_start: Option<String>,
    #[serde(default)]
    pub planned_end: Option<String>,
    #[serde(default)]
    pub estimate_hours: Option<f64>,
    #[serde(default)]
    pub estimate_points: Option<f64>,
}

/// One edit to a work item: one field and its new value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "camelCase")]
pub enum WorkItemChange {
    Title(String),
    Description(Option<String>),
    Kind(WorkItemType),
    State(String),
    Priority(Priority),
    Assignee(Option<String>),
    Parent(Option<String>),
    Sprint(Option<String>),
    PlannedStart(Option<String>),
    PlannedEnd(Option<String>),
    ActualStart(Option<String>),
    ActualEnd(Option<String>),
    EstimateHours(Option<f64>),
    SpentHours(Option<f64>),
    EstimatePoints(Option<f64>),
    Progress(Option<i64>),
    SortOrder(f64),
}

/// Everything the detail panel shows about one work item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkItemDetail {
    pub item: WorkItem,
    pub description: Option<String>,
    pub children: Vec<WorkItem>,
    pub predecessors: Vec<DependencyLink>,
    pub successors: Vec<DependencyLink>,
}

/// One side of a finish-to-start dependency, seen from the other work item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyLink {
    pub dependency_id: String,
    pub work_item_id: String,
    pub key: String,
    pub title: String,
    pub lag_days: i64,
}

/// A finish-to-start dependency between two work items of one project.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub id: String,
    pub predecessor_id: String,
    pub successor_id: String,
    pub lag_days: i64,
}

/// One recorded change to a work item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub field: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub source: ChangeSource,
    pub at: String,
}

/// A planned date change made by moving a work item, kept so it can be undone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DateShift {
    pub work_item_id: String,
    pub key: String,
    pub old_start: Option<String>,
    pub old_end: Option<String>,
    pub new_start: Option<String>,
    pub new_end: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sprint {
    pub id: String,
    pub name: String,
    pub goal: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub status: SprintStatus,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSprint {
    pub name: String,
    #[serde(default)]
    pub goal: Option<String>,
    pub start_date: String,
    pub end_date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "camelCase")]
pub enum SprintChange {
    Name(String),
    Goal(Option<String>),
    StartDate(String),
    EndDate(String),
}

/// Where unfinished work goes when a sprint is completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UnfinishedWork {
    NextSprint,
    Backlog,
}

/// One day of a sprint's burndown.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BurndownDay {
    pub day: String,
    /// Work left at the end of the day, or None for days not reached yet.
    pub remaining: Option<f64>,
    pub ideal: f64,
    pub total: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BurndownUnit {
    Points,
    Items,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SprintSummary {
    pub sprint: Sprint,
    pub total_points: f64,
    pub done_points: f64,
    pub total_items: i64,
    pub done_items: i64,
    pub per_member: Vec<MemberProgress>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberProgress {
    pub member_id: Option<String>,
    pub name: String,
    pub done_points: f64,
    pub total_points: f64,
}

/// A member's planned load for one week.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberLoad {
    pub member_id: String,
    pub hours: f64,
    pub capacity: f64,
    /// hours / capacity × 100, rounded.
    pub percent: i64,
}

/// The Overview page's numbers (SPEC 4.9).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOverview {
    pub project: Project,
    pub percent_complete: i64,
    pub days_to_delivery: Option<i64>,
    pub late_items: Vec<WorkItem>,
    pub done_estimate_hours: f64,
    pub done_spent_hours: f64,
    pub next_milestone: Option<WorkItem>,
    pub active_sprint: Option<Sprint>,
}

/// A row of the Home page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub key: String,
    pub name: String,
    pub client: Option<String>,
    pub status: ProjectStatus,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub percent_complete: i64,
    pub late_count: i64,
    pub next_milestone: Option<String>,
    pub next_milestone_date: Option<String>,
}

/// A named set of List/Board settings (filter, columns, grouping), stored as JSON the UI owns.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub id: String,
    pub name: String,
    pub config: serde_json::Value,
}
