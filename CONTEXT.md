# ProjectDesk

A single project manager's desktop tool for planning and tracking the work of IT outsourcing projects delivered to a client, kept in sync with an Excel workbook.

## Language

### Projects and people

**Project**:
One engagement delivered to one client, with its own work items, members, sprints and linked workbook.
_Avoid_: Engagement, account

**Client**:
The company the project is delivered to; it signs off milestones and requests change requests.
_Avoid_: Customer, KH

**Project key**:
The 2–6 uppercase letters that prefix every work item key in a project, e.g. `MBK`.
_Avoid_: Identifier, prefix

**Member**:
A person who can be assigned work. Members never sign in; the PM is the only user.
_Avoid_: User, resource, assignee (as a noun for the person)

**Capacity**:
The hours per week a member can work.

**Load**:
A member's estimated hours in a period as a share of their capacity.
_Avoid_: Utilisation, workload

### Work

**Work item**:
Any unit of tracked work in a project: a task, bug, feature, change request, epic or milestone.
_Avoid_: Ticket, issue, work package

**Key**:
A work item's permanent readable id, project key plus sequence number, e.g. `MBK-12`. Never reused or changed.
_Avoid_: ID, code, Mã

**Change request**:
A work item for work the client asked for outside the contracted scope; usually needs a quote before it is scheduled. Shortened to CR.
_Avoid_: Scope change, extra

**Milestone**:
A work item with a single due date marking a delivery or client sign-off; it has no estimate and no children.

**Epic**:
A work item that groups other work items; its dates and progress come from its children.

**State**:
Where a work item is in the project's workflow, e.g. Todo or In progress. Each project defines its own states.
_Avoid_: Status (for work items)

**State group**:
The fixed category every state belongs to: backlog, unstarted, started, completed or cancelled. Behaviour (actual start, actual end, burndown) keys off the group, never the state's name.

**Sprint**:
A time-boxed period of work in a project, with a goal. At most one sprint is active per project.
_Avoid_: Cycle, iteration

### Plan vs actual

**Planned start** / **Planned end**:
The dates a work item is scheduled to start and finish.
_Avoid_: Start date, due date (in conversation)

**Actual start**:
The date work on a work item really began; first entry into a started state.

**Actual end**:
The date a work item was really finished; entry into a completed state.
_Avoid_: Completion date

**Estimate**:
The hours a work item is expected to take.
_Avoid_: Budget

**Spent hours**:
The hours already worked on a work item.
_Avoid_: Actual hours, logged time, effort (for this single number)

**Effort**:
Estimate and spent hours seen together, usually as "spent / estimate".

**Health**:
The single verdict on a work item's timing and effort today: Overdue, Late start, Over estimate, Done late, Done on time, Unscheduled or On track.
_Avoid_: Status, Tình trạng

**Late**:
A work item whose health is Overdue or Late start.
_Avoid_: Delayed, behind

**Variance**:
How many days a work item is or finished past its planned end.

### Excel

**Linked workbook**:
The one .xlsx file a project syncs with both ways.
_Avoid_: Excel file, spreadsheet (when the linked one is meant)

**Sync**:
Reconciling the project and its linked workbook so both hold the same values.
_Avoid_: Import, export (those are one-way)

**Baseline**:
Each work item's synced values as they stood after the last sync; the common ancestor for the next sync.

**Conflict**:
A field changed both in the app and in the linked workbook since the baseline; the PM picks which value to keep.
