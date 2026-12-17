// The only module that talks to the Rust backend. Everything else depends on the `Api`
// interface, so tests pass a fake and the app passes `tauriApi`. Types mirror `projectdesk_core`.
import { invoke } from "@tauri-apps/api/core";

export type ProjectStatus = "on_track" | "at_risk" | "off_track" | "done";
export type StateGroup = "backlog" | "unstarted" | "started" | "completed" | "cancelled";
export type WorkItemType = "task" | "bug" | "feature" | "cr" | "epic" | "milestone";
export type Priority = "urgent" | "high" | "medium" | "low" | "none";
export type SprintStatus = "upcoming" | "active" | "completed";
export type Health =
  | "done_late"
  | "done_on_time"
  | "overdue"
  | "late_start"
  | "over_estimate"
  | "unscheduled"
  | "on_track";

export const WORK_ITEM_TYPES: WorkItemType[] = ["task", "bug", "feature", "cr", "epic", "milestone"];
export const PRIORITIES: Priority[] = ["urgent", "high", "medium", "low", "none"];
export const STATE_GROUPS: StateGroup[] = ["backlog", "unstarted", "started", "completed", "cancelled"];

export interface Project {
  id: string;
  key: string;
  name: string;
  client: string | null;
  description: string | null;
  status: ProjectStatus;
  statusNote: string | null;
  startDate: string | null;
  endDate: string | null;
  color: string | null;
  hoursPerPoint: number;
}

/** A row of the Home page. */
export interface ProjectSummary {
  id: string;
  key: string;
  name: string;
  client: string | null;
  status: ProjectStatus;
  startDate: string | null;
  endDate: string | null;
  percentComplete: number;
  lateCount: number;
  nextMilestone: string | null;
  nextMilestoneDate: string | null;
}

export interface NewProject {
  name: string;
  key: string;
  client?: string | null;
  startDate?: string | null;
  endDate?: string | null;
}

export type ProjectChange =
  | { field: "name"; value: string }
  | { field: "client" | "description" | "statusNote" | "startDate" | "endDate" | "color"; value: string | null }
  | { field: "status"; value: ProjectStatus }
  | { field: "hoursPerPoint"; value: number };

export interface State {
  id: string;
  name: string;
  group: StateGroup;
  color: string;
  isDefault: boolean;
}

export type StateChange =
  | { field: "name" | "color"; value: string }
  | { field: "group"; value: StateGroup }
  | { field: "isDefault"; value: boolean };

export interface Member {
  id: string;
  name: string;
  email: string | null;
  role: string | null;
  color: string;
  capacityHoursPerWeek: number;
  active: boolean;
}

export interface NewMember {
  name: string;
  email?: string | null;
  role?: string | null;
  capacityHoursPerWeek?: number | null;
}

export type MemberChange =
  | { field: "name"; value: string }
  | { field: "email" | "role"; value: string | null }
  | { field: "capacityHoursPerWeek"; value: number }
  | { field: "active"; value: boolean };

export type MemberRemoval = "deleted" | "deactivated";

export interface WorkItem {
  id: string;
  key: string;
  seq: number;
  kind: WorkItemType;
  title: string;
  stateId: string;
  state: string;
  stateGroup: StateGroup;
  priority: Priority;
  assigneeId: string | null;
  assignee: string | null;
  parentId: string | null;
  sprintId: string | null;
  sprint: string | null;
  plannedStart: string | null;
  plannedEnd: string | null;
  actualStart: string | null;
  actualEnd: string | null;
  estimateHours: number | null;
  spentHours: number | null;
  estimatePoints: number | null;
  progress: number | null;
  derivedProgress: number;
  sortOrder: number;
  health: Health;
  varianceDays: number;
  updatedAt: string;
}

export interface NewWorkItem {
  title: string;
  kind?: WorkItemType;
  stateId?: string | null;
  assigneeId?: string | null;
  parentId?: string | null;
  sprintId?: string | null;
  plannedStart?: string | null;
  plannedEnd?: string | null;
  estimateHours?: number | null;
  estimatePoints?: number | null;
}

type TextField = "description" | "assignee" | "parent" | "sprint" | "plannedStart" | "plannedEnd" | "actualStart" | "actualEnd";
type NumberField = "estimateHours" | "spentHours" | "estimatePoints" | "progress";

export type WorkItemChange =
  | { field: "title" | "state"; value: string }
  | { field: TextField; value: string | null }
  | { field: NumberField; value: number | null }
  | { field: "kind"; value: WorkItemType }
  | { field: "priority"; value: Priority }
  | { field: "sortOrder"; value: number };

export interface DependencyLink {
  dependencyId: string;
  workItemId: string;
  key: string;
  title: string;
  lagDays: number;
}

export interface WorkItemDetail {
  item: WorkItem;
  description: string | null;
  children: WorkItem[];
  predecessors: DependencyLink[];
  successors: DependencyLink[];
}

export interface Dependency {
  id: string;
  predecessorId: string;
  successorId: string;
  lagDays: number;
}

export interface Activity {
  field: string;
  oldValue: string | null;
  newValue: string | null;
  source: "app" | "excel_sync";
  at: string;
}

export interface DateShift {
  workItemId: string;
  key: string;
  oldStart: string | null;
  oldEnd: string | null;
  newStart: string | null;
  newEnd: string | null;
}

export interface Sprint {
  id: string;
  name: string;
  goal: string | null;
  startDate: string;
  endDate: string;
  status: SprintStatus;
}

export interface NewSprint {
  name: string;
  goal?: string | null;
  startDate: string;
  endDate: string;
}

export type SprintChange =
  | { field: "name" | "startDate" | "endDate"; value: string }
  | { field: "goal"; value: string | null };

export type UnfinishedWork = "nextSprint" | "backlog";
export type BurndownUnit = "points" | "items";

export interface BurndownDay {
  day: string;
  remaining: number | null;
  ideal: number;
  total: number | null;
}

export interface MemberProgress {
  memberId: string | null;
  name: string;
  donePoints: number;
  totalPoints: number;
}

export interface SprintSummary {
  sprint: Sprint;
  totalPoints: number;
  donePoints: number;
  totalItems: number;
  doneItems: number;
  perMember: MemberProgress[];
}

export interface MemberLoad {
  memberId: string;
  hours: number;
  capacity: number;
  percent: number;
}

export interface ProjectOverview {
  project: Project;
  percentComplete: number;
  daysToDelivery: number | null;
  lateItems: WorkItem[];
  doneEstimateHours: number;
  doneSpentHours: number;
  nextMilestone: WorkItem | null;
  activeSprint: Sprint | null;
}

export interface SavedView {
  id: string;
  name: string;
  config: unknown;
}

export type SyncField =
  | "key"
  | "type"
  | "title"
  | "status"
  | "assignee"
  | "plannedStart"
  | "plannedEnd"
  | "actualStart"
  | "actualEnd"
  | "estimateHours"
  | "spentHours"
  | "points"
  | "progress"
  | "dependsOn"
  | "sprint";

export interface SyncLink {
  filePath: string;
  sheetName: string;
  lastSyncAt: string | null;
  autoSync: boolean;
}

export type SyncState = "notLinked" | "synced" | "appChanged" | "fileChanged" | "bothChanged" | "error";

export interface SyncStatus {
  state: SyncState;
  link: SyncLink | null;
  message: string | null;
}

export interface FieldChange {
  key: string;
  title: string;
  field: SyncField;
  from: string | null;
  to: string | null;
}

export interface Conflict {
  id: string;
  key: string;
  title: string;
  field: SyncField;
  app: string | null;
  excel: string | null;
  base: string | null;
}

export interface RowError {
  row: number;
  key: string | null;
  message: string;
}

export interface KeyTitle {
  key: string;
  title: string;
}

export interface SyncPlan {
  upToDate: boolean;
  toExcel: FieldChange[];
  toApp: FieldChange[];
  createdInApp: KeyTitle[];
  addedToExcel: KeyTitle[];
  proposedDeletes: KeyTitle[];
  removedFromExcel: KeyTitle[];
  conflicts: Conflict[];
  errors: RowError[];
  backupPath: string | null;
}

export type Resolution = "keepApp" | "keepExcel";

export interface SyncDecisions {
  conflicts: Record<string, Resolution>;
  deleteKeys: string[];
}

export interface SheetPreview {
  name: string;
  rows: string[][];
}

export interface ColumnMapping {
  column: number;
  field: SyncField;
}

/** The linked sheet's headers and what each maps to, to map Key and Title again (SPEC 6.4). */
export interface LinkedColumns {
  sheets: string[];
  sheet: string;
  headers: string[];
  mapped: (SyncField | null)[];
  missing: SyncField[];
}

export interface ImportPreview {
  headers: string[];
  guessed: (SyncField | null)[];
  rows: Partial<Record<SyncField, string>>[];
  rowCount: number;
  errors: RowError[];
  newStatuses: string[];
  newMembers: string[];
  newSprints: string[];
}

export interface ImportRequest {
  path: string;
  sheet: string;
  headerRow: number;
  mapping: ColumnMapping[];
  project: NewProject;
  link: boolean;
}

export interface Api {
  listProjects(): Promise<ProjectSummary[]>;
  getProject(projectId: string): Promise<Project>;
  createProject(project: NewProject): Promise<Project>;
  updateProject(projectId: string, change: ProjectChange): Promise<Project>;
  archiveProject(projectId: string): Promise<void>;

  listStates(projectId: string): Promise<State[]>;
  createState(projectId: string, name: string, group: StateGroup): Promise<State>;
  updateState(stateId: string, change: StateChange): Promise<State>;
  moveState(stateId: string, index: number): Promise<State[]>;
  deleteState(stateId: string): Promise<void>;

  listMembers(projectId: string): Promise<Member[]>;
  listAllMembers(): Promise<Member[]>;
  createMember(projectId: string, member: NewMember): Promise<Member>;
  updateMember(memberId: string, change: MemberChange): Promise<Member>;
  removeMember(memberId: string): Promise<MemberRemoval>;
  addMemberToProject(projectId: string, memberId: string): Promise<void>;
  removeMemberFromProject(projectId: string, memberId: string): Promise<void>;

  listWorkItems(projectId: string): Promise<WorkItem[]>;
  getWorkItemDetail(itemId: string): Promise<WorkItemDetail>;
  listActivity(itemId: string): Promise<Activity[]>;
  createWorkItem(projectId: string, item: NewWorkItem): Promise<WorkItem>;
  updateWorkItem(itemId: string, change: WorkItemChange): Promise<WorkItem>;
  updateWorkItems(itemIds: string[], change: WorkItemChange): Promise<WorkItem[]>;
  deleteWorkItems(itemIds: string[]): Promise<void>;
  restoreWorkItem(itemId: string): Promise<WorkItem>;

  listDependencies(projectId: string): Promise<Dependency[]>;
  addDependency(predecessorId: string, successorId: string, lagDays: number): Promise<Dependency>;
  removeDependency(dependencyId: string): Promise<void>;
  moveWorkItem(itemId: string, start: string | null, end: string | null): Promise<DateShift[]>;
  undoShifts(shifts: DateShift[]): Promise<void>;

  listSprints(projectId: string): Promise<Sprint[]>;
  createSprint(projectId: string, sprint: NewSprint): Promise<Sprint>;
  updateSprint(sprintId: string, change: SprintChange): Promise<Sprint>;
  startSprint(sprintId: string): Promise<Sprint>;
  completeSprint(sprintId: string, unfinished: UnfinishedWork): Promise<number>;
  deleteSprint(sprintId: string): Promise<void>;
  getBurndown(sprintId: string, unit: BurndownUnit): Promise<BurndownDay[]>;
  getSprintSummary(sprintId: string): Promise<SprintSummary>;

  getMemberLoad(projectId: string, weekStart: string): Promise<MemberLoad[]>;
  getOverview(projectId: string): Promise<ProjectOverview>;
  getToday(): Promise<string>;

  listSavedViews(projectId: string): Promise<SavedView[]>;
  saveView(projectId: string, name: string, config: unknown): Promise<SavedView>;
  deleteView(viewId: string): Promise<void>;

  getSyncStatus(projectId: string): Promise<SyncStatus>;
  createLinkedWorkbook(projectId: string, path: string): Promise<SyncLink>;
  relinkWorkbook(projectId: string, path: string): Promise<SyncLink>;
  unlinkWorkbook(projectId: string): Promise<void>;
  setAutoSync(projectId: string, on: boolean): Promise<void>;
  syncPreview(projectId: string): Promise<SyncPlan>;
  applySync(projectId: string, decisions: SyncDecisions): Promise<SyncPlan>;
  linkedColumns(projectId: string, sheet: string | null): Promise<LinkedColumns>;
  remapColumns(projectId: string, sheet: string, mapping: ColumnMapping[]): Promise<SyncLink>;
  exportReport(projectId: string, path: string): Promise<void>;
  inspectWorkbook(path: string): Promise<{ sheets: SheetPreview[] }>;
  importPreview(path: string, sheet: string, headerRow: number, mapping: ColumnMapping[]): Promise<ImportPreview>;
  importWorkbook(request: ImportRequest): Promise<Project>;

  writeFile(path: string, bytes: Uint8Array): Promise<void>;
  /** Native file dialogs. Return null when the user cancels. */
  pickFile(extensions: string[]): Promise<string | null>;
  pickSavePath(defaultName: string, extensions: string[]): Promise<string | null>;
}

const call =
  <T>(command: string, ...names: string[]) =>
  (...args: unknown[]): Promise<T> =>
    invoke<T>(command, Object.fromEntries(names.map((n, i) => [n, args[i]])));

export const tauriApi: Api = {
  listProjects: call("list_projects"),
  getProject: call("get_project", "projectId"),
  createProject: call("create_project", "new"),
  updateProject: call("update_project", "projectId", "change"),
  archiveProject: call("archive_project", "projectId"),

  listStates: call("list_states", "projectId"),
  createState: call("create_state", "projectId", "name", "group"),
  updateState: call("update_state", "stateId", "change"),
  moveState: call("move_state", "stateId", "index"),
  deleteState: call("delete_state", "stateId"),

  listMembers: call("list_members", "projectId"),
  listAllMembers: call("list_all_members"),
  createMember: call("create_member", "projectId", "new"),
  updateMember: call("update_member", "memberId", "change"),
  removeMember: call("remove_member", "memberId"),
  addMemberToProject: call("add_member_to_project", "projectId", "memberId"),
  removeMemberFromProject: call("remove_member_from_project", "projectId", "memberId"),

  listWorkItems: call("list_work_items", "projectId"),
  getWorkItemDetail: call("get_work_item_detail", "itemId"),
  listActivity: call("list_activity", "itemId"),
  createWorkItem: call("create_work_item", "projectId", "new"),
  updateWorkItem: call("update_work_item", "itemId", "change"),
  updateWorkItems: call("update_work_items", "itemIds", "change"),
  deleteWorkItems: call("delete_work_items", "itemIds"),
  restoreWorkItem: call("restore_work_item", "itemId"),

  listDependencies: call("list_dependencies", "projectId"),
  addDependency: call("add_dependency", "predecessorId", "successorId", "lagDays"),
  removeDependency: call("remove_dependency", "dependencyId"),
  moveWorkItem: call("move_work_item", "itemId", "start", "end"),
  undoShifts: call("undo_shifts", "shifts"),

  listSprints: call("list_sprints", "projectId"),
  createSprint: call("create_sprint", "projectId", "new"),
  updateSprint: call("update_sprint", "sprintId", "change"),
  startSprint: call("start_sprint", "sprintId"),
  completeSprint: call("complete_sprint", "sprintId", "unfinished"),
  deleteSprint: call("delete_sprint", "sprintId"),
  getBurndown: call("get_burndown", "sprintId", "unit"),
  getSprintSummary: call("get_sprint_summary", "sprintId"),

  getMemberLoad: call("get_member_load", "projectId", "weekStart"),
  getOverview: call("get_overview", "projectId"),
  getToday: call("get_today"),

  listSavedViews: call("list_saved_views", "projectId"),
  saveView: call("save_view", "projectId", "name", "config"),
  deleteView: call("delete_view", "viewId"),

  getSyncStatus: call("get_sync_status", "projectId"),
  createLinkedWorkbook: call("create_linked_workbook", "projectId", "path"),
  relinkWorkbook: call("relink_workbook", "projectId", "path"),
  unlinkWorkbook: call("unlink_workbook", "projectId"),
  setAutoSync: call("set_auto_sync", "projectId", "on"),
  syncPreview: call("sync_preview", "projectId"),
  applySync: call("apply_sync", "projectId", "decisions"),
  linkedColumns: call("linked_columns", "projectId", "sheet"),
  remapColumns: call("remap_columns", "projectId", "sheet", "mapping"),
  exportReport: call("export_report", "projectId", "path"),
  inspectWorkbook: call("inspect_workbook", "path"),
  importPreview: call("import_preview", "path", "sheet", "headerRow", "mapping"),
  importWorkbook: call("import_workbook", "request"),

  writeFile: (path, bytes) => invoke("write_file", { path, bytes: Array.from(bytes) }),
  pickFile: async (extensions) => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ multiple: false, filters: [{ name: "Excel", extensions }] });
    return typeof picked === "string" ? picked : null;
  },
  pickSavePath: async (defaultName, extensions) => {
    const { save } = await import("@tauri-apps/plugin-dialog");
    return (await save({ defaultPath: defaultName, filters: [{ name: extensions[0]!.toUpperCase(), extensions }] })) ?? null;
  },
};
