// An in-memory `Api` for UI tests. It keeps enough behaviour (keys that never repeat, state groups
// setting actual dates, successor push, activity) for screens to be exercised like a user would.
// Health is not recomputed: fixtures set it. Override any method by spreading: `{ ...fake, x }`.
import type {
  Activity,
  Api,
  BurndownDay,
  DateShift,
  Dependency,
  Member,
  MemberLoad,
  Project,
  ProjectSummary,
  SavedView,
  Sprint,
  State,
  SyncPlan,
  SyncStatus,
  WorkItem,
  WorkItemChange,
} from "../lib/api";
import { addDays } from "../lib/dates";

export const TODAY = "2026-12-15";

export const EMPTY_PLAN: SyncPlan = {
  upToDate: false,
  toExcel: [],
  toApp: [],
  createdInApp: [],
  addedToExcel: [],
  proposedDeletes: [],
  removedFromExcel: [],
  conflicts: [],
  errors: [],
  backupPath: null,
};

interface Data {
  projects: Project[];
  archived: Set<string>;
  states: Record<string, State[]>;
  members: Member[];
  projectMembers: Record<string, string[]>;
  items: (WorkItem & { projectId: string; deleted?: boolean; description?: string | null })[];
  nextSeq: Record<string, number>;
  activity: Record<string, Activity[]>;
  dependencies: (Dependency & { projectId: string })[];
  sprints: (Sprint & { projectId: string })[];
  burndown: Record<string, BurndownDay[]>;
  loads: Record<string, MemberLoad[]>;
  views: (SavedView & { projectId: string })[];
  sync: Record<string, SyncStatus>;
}

const clone = <T,>(v: T): T => structuredClone(v);

function defaultStates(projectId: string): State[] {
  return [
    { id: `${projectId}-backlog`, name: "Backlog", group: "backlog", color: "#a1a1aa", isDefault: false },
    { id: `${projectId}-todo`, name: "Todo", group: "unstarted", color: "#71717a", isDefault: true },
    { id: `${projectId}-progress`, name: "In progress", group: "started", color: "#b45309", isDefault: false },
    { id: `${projectId}-done`, name: "Done", group: "completed", color: "#4f46e5", isDefault: false },
    { id: `${projectId}-cancelled`, name: "Cancelled", group: "cancelled", color: "#a1a1aa", isDefault: false },
  ];
}

export function item(partial: Partial<WorkItem> & { seq: number; title: string }): WorkItem {
  return {
    id: `i${partial.seq}`,
    key: `MBK-${partial.seq}`,
    kind: "task",
    stateId: "p1-todo",
    state: "Todo",
    stateGroup: "unstarted",
    priority: "none",
    assigneeId: null,
    assignee: null,
    parentId: null,
    sprintId: null,
    sprint: null,
    plannedStart: null,
    plannedEnd: null,
    actualStart: null,
    actualEnd: null,
    estimateHours: null,
    spentHours: null,
    estimatePoints: null,
    progress: null,
    derivedProgress: 0,
    sortOrder: partial.seq,
    health: "unscheduled",
    varianceDays: 0,
    updatedAt: "2026-12-10T09:00:00+07:00",
    ...partial,
  };
}

/** The sample project: Mobile Banking for ABC Bank, a small team and a running sprint. */
export function sampleData(): Data {
  const project: Project = {
    id: "p1",
    key: "MBK",
    name: "Mobile Banking · ABC Bank",
    client: "ABC Bank",
    description: null,
    status: "on_track",
    statusNote: null,
    startDate: "2026-12-01",
    endDate: "2027-01-08",
    color: null,
    hoursPerPoint: 4,
  };
  const members: Member[] = [
    { id: "m1", name: "Minh Anh", email: null, role: "BA · PM", color: "#eee", capacityHoursPerWeek: 40, active: true },
    { id: "m2", name: "Tuấn Lê", email: null, role: "Backend", color: "#eee", capacityHoursPerWeek: 40, active: true },
    { id: "m3", name: "Hà Phương", email: null, role: "Mobile", color: "#eee", capacityHoursPerWeek: 40, active: true },
  ];
  const sprint = { id: "s4", projectId: "p1", name: "Sprint 4", goal: "Client signs off the transfer design", startDate: "2026-12-07", endDate: "2026-12-20", status: "active" as const };
  const sprint5 = { id: "s5", projectId: "p1", name: "Sprint 5", goal: null, startDate: "2026-12-21", endDate: "2027-01-03", status: "upcoming" as const };
  const inP1 = (w: WorkItem) => ({ ...w, projectId: "p1" });
  const items = [
    item({ seq: 1, title: "Transfer design", kind: "feature", assigneeId: "m1", assignee: "Minh Anh", plannedStart: "2026-12-14", plannedEnd: "2026-12-15", estimateHours: 8, spentHours: 6, health: "on_track", stateId: "p1-progress", state: "In progress", stateGroup: "started", actualStart: "2026-12-14", sprintId: "s4", sprint: "Sprint 4", estimatePoints: 5 }),
    item({ seq: 2, title: "Bug: OTP on first login", kind: "bug", assigneeId: "m2", assignee: "Tuấn Lê", plannedStart: "2026-12-08", plannedEnd: "2026-12-12", estimateHours: 8, spentHours: 11, health: "overdue", varianceDays: 3, sprintId: "s4", sprint: "Sprint 4", estimatePoints: 3 }),
    item({ seq: 3, title: "Internal transfer API", assigneeId: "m2", assignee: "Tuấn Lê", plannedStart: "2026-12-10", plannedEnd: "2026-12-24", estimateHours: 60, health: "late_start", sprintId: "s4", sprint: "Sprint 4", estimatePoints: 8 }),
    item({ seq: 4, title: "Client sign-off", kind: "milestone", plannedEnd: "2026-12-18", health: "on_track" }),
    item({ seq: 5, title: "User guide for client", stateId: "p1-done", state: "Done", stateGroup: "completed", assigneeId: "m1", assignee: "Minh Anh", plannedStart: "2026-12-01", plannedEnd: "2026-12-04", actualStart: "2026-12-01", actualEnd: "2026-12-04", estimateHours: 10, spentHours: 9, health: "done_on_time", sprintId: "s4", sprint: "Sprint 4", estimatePoints: 2 }),
    item({ seq: 6, title: "Fund transfer screen", estimateHours: 16 }),
  ].map(inP1);
  return {
    projects: [project],
    archived: new Set(),
    states: { p1: defaultStates("p1") },
    members,
    projectMembers: { p1: ["m1", "m2", "m3"] },
    items,
    nextSeq: { p1: 7 },
    activity: { i1: [{ field: "created", oldValue: null, newValue: "Transfer design", source: "app", at: "2026-12-01T09:00:00+07:00" }] },
    dependencies: [{ id: "d1", projectId: "p1", predecessorId: "i1", successorId: "i3", lagDays: 0 }],
    sprints: [sprint, sprint5],
    burndown: {
      "s4:points": Array.from({ length: 14 }, (_, n) => ({
        day: addDays("2026-12-07", n),
        ideal: 15 - (15 * n) / 13,
        remaining: n <= 8 ? (n < 4 ? 15 - n : 18 - n) : null,
        total: n < 4 ? 15 : 18,
      })),
      "s4:items": Array.from({ length: 14 }, (_, n) => ({ day: addDays("2026-12-07", n), ideal: 4 - (4 * n) / 13, remaining: n <= 8 ? 4 - Math.floor(n / 4) : null, total: 4 })),
    },
    loads: { "p1:2026-12-14": [{ memberId: "m1", hours: 30, capacity: 40, percent: 75 }, { memberId: "m2", hours: 46, capacity: 40, percent: 115 }, { memberId: "m3", hours: 34, capacity: 40, percent: 85 }] },
    views: [],
    sync: { p1: { state: "notLinked", link: null, message: null } },
  };
}

export type FakeApi = Api & { data: Data; calls: { name: string; args: unknown[] }[] };

export function fakeApi(data: Data = sampleData()): FakeApi {
  const calls: { name: string; args: unknown[] }[] = [];
  const project = (id: string) => {
    const p = data.projects.find((x) => x.id === id);
    if (!p) throw new Error(`no project ${id}`);
    return p;
  };
  const find = (id: string) => {
    const i = data.items.find((x) => x.id === id && !x.deleted);
    if (!i) throw new Error(`no work item ${id}`);
    return i;
  };
  const visible = (projectId: string) => data.items.filter((i) => i.projectId === projectId && !i.deleted);
  const log = (i: { id: string }, field: string, oldValue: unknown, newValue: unknown) =>
    (data.activity[i.id] ??= []).push({ field, oldValue: oldValue === null ? null : String(oldValue), newValue: newValue === null ? null : String(newValue), source: "app", at: "2026-12-15T10:00:00+07:00" });

  const apply = (i: Data["items"][number], change: WorkItemChange) => {
    switch (change.field) {
      case "state": {
        const s = data.states[i.projectId]!.find((x) => x.id === change.value)!;
        log(i, "state", i.state, s.name);
        if (s.group === "started" && !i.actualStart) i.actualStart = TODAY;
        if (s.group === "completed" && i.stateGroup !== "completed") i.actualEnd = TODAY;
        if (s.group !== "completed") i.actualEnd = null;
        Object.assign(i, { stateId: s.id, state: s.name, stateGroup: s.group });
        break;
      }
      case "assignee": {
        const m = data.members.find((x) => x.id === change.value) ?? null;
        log(i, "assignee", i.assignee, m?.name ?? null);
        Object.assign(i, { assigneeId: m?.id ?? null, assignee: m?.name ?? null });
        break;
      }
      case "sprint": {
        const s = data.sprints.find((x) => x.id === change.value) ?? null;
        Object.assign(i, { sprintId: s?.id ?? null, sprint: s?.name ?? null });
        break;
      }
      case "parent":
        i.parentId = change.value;
        break;
      case "description":
        i.description = change.value;
        break;
      default: {
        const field = change.field;
        log(i, field, (i as unknown as Record<string, unknown>)[field] ?? null, change.value);
        (i as unknown as Record<string, unknown>)[field] = change.value;
      }
    }
    i.updatedAt = "2026-12-15T10:00:00+07:00";
    return clone(i);
  };

  const summary = (p: Project): ProjectSummary => {
    const items = visible(p.id);
    const done = items.filter((i) => i.stateGroup === "completed").length;
    const next = items.filter((i) => i.kind === "milestone" && i.stateGroup !== "completed").sort((a, b) => (a.plannedEnd ?? "").localeCompare(b.plannedEnd ?? ""))[0];
    return {
      id: p.id,
      key: p.key,
      name: p.name,
      client: p.client,
      status: p.status,
      startDate: p.startDate,
      endDate: p.endDate,
      percentComplete: items.length ? Math.round((done / items.length) * 100) : 0,
      lateCount: items.filter((i) => i.health === "overdue" || i.health === "late_start").length,
      nextMilestone: next?.title ?? null,
      nextMilestoneDate: next?.plannedEnd ?? null,
    };
  };

  const api: Api = {
    listProjects: async () => data.projects.filter((p) => !data.archived.has(p.id)).map(summary),
    getProject: async (id) => clone(project(id)),
    createProject: async (n) => {
      if (data.projects.some((p) => p.key === n.key)) throw new Error(`The project key ${n.key} is taken`);
      const id = `p${data.projects.length + 1}`;
      const p: Project = { id, key: n.key, name: n.name, client: n.client ?? null, description: null, status: "on_track", statusNote: null, startDate: n.startDate ?? null, endDate: n.endDate ?? null, color: null, hoursPerPoint: 4 };
      data.projects.push(p);
      data.states[id] = defaultStates(id);
      data.projectMembers[id] = [];
      data.nextSeq[id] = 1;
      data.sync[id] = { state: "notLinked", link: null, message: null };
      return clone(p);
    },
    updateProject: async (id, change) => {
      Object.assign(project(id), { [change.field]: change.value });
      return clone(project(id));
    },
    archiveProject: async (id) => void data.archived.add(id),

    listStates: async (id) => clone(data.states[id] ?? []),
    createState: async (projectId, name, group) => {
      const s: State = { id: `${projectId}-${name.toLowerCase()}`, name, group, color: "#999", isDefault: false };
      data.states[projectId]!.push(s);
      return clone(s);
    },
    updateState: async (stateId, change) => {
      const s = Object.values(data.states).flat().find((x) => x.id === stateId)!;
      Object.assign(s, { [change.field]: change.value });
      return clone(s);
    },
    moveState: async (stateId, index) => {
      const list = Object.values(data.states).find((l) => l.some((s) => s.id === stateId))!;
      const [s] = list.splice(list.findIndex((x) => x.id === stateId), 1);
      list.splice(index, 0, s!);
      return clone(list);
    },
    deleteState: async (stateId) => {
      for (const [k, list] of Object.entries(data.states)) data.states[k] = list.filter((s) => s.id !== stateId);
    },

    listMembers: async (projectId) => clone(data.members.filter((m) => data.projectMembers[projectId]?.includes(m.id))),
    listAllMembers: async () => clone(data.members),
    createMember: async (projectId, n) => {
      const m: Member = { id: `m${data.members.length + 1}`, name: n.name, email: n.email ?? null, role: n.role ?? null, color: "#eee", capacityHoursPerWeek: n.capacityHoursPerWeek ?? 40, active: true };
      data.members.push(m);
      data.projectMembers[projectId]!.push(m.id);
      return clone(m);
    },
    updateMember: async (id, change) => {
      const m = data.members.find((x) => x.id === id)!;
      Object.assign(m, { [change.field]: change.value });
      return clone(m);
    },
    removeMember: async (id) => {
      const m = data.members.find((x) => x.id === id)!;
      if (data.items.some((i) => i.assigneeId === id && !i.deleted)) {
        m.active = false;
        return "deactivated";
      }
      data.members = data.members.filter((x) => x.id !== id);
      return "deleted";
    },
    addMemberToProject: async (projectId, memberId) => void data.projectMembers[projectId]!.push(memberId),
    removeMemberFromProject: async (projectId, memberId) => {
      data.projectMembers[projectId] = data.projectMembers[projectId]!.filter((x) => x !== memberId);
    },

    listWorkItems: async (projectId) => clone(visible(projectId)),
    getWorkItemDetail: async (id) => {
      const i = find(id);
      const link = (d: Dependency, other: string) => {
        const o = find(other);
        return { dependencyId: d.id, workItemId: o.id, key: o.key, title: o.title, lagDays: d.lagDays };
      };
      return clone({
        item: i,
        description: i.description ?? null,
        children: visible(i.projectId).filter((c) => c.parentId === id),
        predecessors: data.dependencies.filter((d) => d.successorId === id).map((d) => link(d, d.predecessorId)),
        successors: data.dependencies.filter((d) => d.predecessorId === id).map((d) => link(d, d.successorId)),
      });
    },
    listActivity: async (id) => clone(data.activity[id] ?? []),
    createWorkItem: async (projectId, n) => {
      const seq = data.nextSeq[projectId]!++;
      const p = project(projectId);
      const state = data.states[projectId]!.find((s) => s.isDefault)!;
      const w = { ...item({ seq, title: n.title.trim(), kind: n.kind ?? "task" }), id: `${projectId}-i${seq}`, key: `${p.key}-${seq}`, stateId: state.id, state: state.name, stateGroup: state.group, projectId };
      data.items.push(w);
      log(w, "created", null, w.title);
      return clone(w);
    },
    updateWorkItem: async (id, change) => apply(find(id), change),
    updateWorkItems: async (ids, change) => ids.map((id) => apply(find(id), change)),
    deleteWorkItems: async (ids) => ids.forEach((id) => (find(id).deleted = true)),
    restoreWorkItem: async (id) => {
      const i = data.items.find((x) => x.id === id)!;
      i.deleted = false;
      return clone(i);
    },

    listDependencies: async (projectId) => clone(data.dependencies.filter((d) => d.projectId === projectId)),
    addDependency: async (predecessorId, successorId, lagDays) => {
      if (data.dependencies.some((d) => d.predecessorId === successorId && d.successorId === predecessorId)) throw new Error("That dependency would make a cycle");
      const d = { id: `d${data.dependencies.length + 1}`, projectId: find(predecessorId).projectId, predecessorId, successorId, lagDays };
      data.dependencies.push(d);
      return clone(d);
    },
    removeDependency: async (id) => {
      data.dependencies = data.dependencies.filter((d) => d.id !== id);
    },
    moveWorkItem: async (id, start, end) => {
      const shifts: DateShift[] = [];
      const move = (i: Data["items"][number], s: string | null, e: string | null) => {
        shifts.push({ workItemId: i.id, key: i.key, oldStart: i.plannedStart, oldEnd: i.plannedEnd, newStart: s, newEnd: e });
        Object.assign(i, { plannedStart: s, plannedEnd: e });
        for (const d of data.dependencies.filter((x) => x.predecessorId === i.id)) {
          const next = find(d.successorId);
          const earliest = e && addDays(e, 1 + d.lagDays);
          if (earliest && next.plannedStart && next.plannedStart < earliest && next.plannedEnd) {
            const days = Math.round((Date.parse(earliest) - Date.parse(next.plannedStart)) / 86_400_000);
            move(next, earliest, addDays(next.plannedEnd, days));
          }
        }
      };
      move(find(id), start, end);
      return clone(shifts);
    },
    undoShifts: async (shifts) => {
      for (const s of shifts) Object.assign(find(s.workItemId), { plannedStart: s.oldStart, plannedEnd: s.oldEnd });
    },

    listSprints: async (projectId) => clone(data.sprints.filter((s) => s.projectId === projectId)),
    createSprint: async (projectId, n) => {
      const s = { id: `s${data.sprints.length + 10}`, projectId, name: n.name, goal: n.goal ?? null, startDate: n.startDate, endDate: n.endDate, status: "upcoming" as const };
      data.sprints.push(s);
      return clone(s);
    },
    updateSprint: async (id, change) => {
      const s = data.sprints.find((x) => x.id === id)!;
      Object.assign(s, { [change.field]: change.value });
      return clone(s);
    },
    startSprint: async (id) => {
      const s = data.sprints.find((x) => x.id === id)!;
      s.status = "active";
      return clone(s);
    },
    completeSprint: async (id, unfinished) => {
      const s = data.sprints.find((x) => x.id === id)!;
      s.status = "completed";
      const next = data.sprints.find((x) => x.status === "upcoming" && x.projectId === s.projectId);
      const open = data.items.filter((i) => i.sprintId === id && i.stateGroup !== "completed" && !i.deleted);
      for (const i of open) Object.assign(i, unfinished === "nextSprint" && next ? { sprintId: next.id, sprint: next.name } : { sprintId: null, sprint: null });
      return open.length;
    },
    deleteSprint: async (id) => {
      data.sprints = data.sprints.filter((s) => s.id !== id);
    },
    getBurndown: async (id, unit) => clone(data.burndown[`${id}:${unit}`] ?? []),
    getSprintSummary: async (id) => {
      const items = data.items.filter((i) => i.sprintId === id && !i.deleted);
      const done = items.filter((i) => i.stateGroup === "completed");
      const pts = (l: WorkItem[]) => l.reduce((n, i) => n + (i.estimatePoints ?? 0), 0);
      const byMember = new Map<string | null, WorkItem[]>();
      for (const i of items) byMember.set(i.assigneeId, [...(byMember.get(i.assigneeId) ?? []), i]);
      return {
        sprint: clone(data.sprints.find((s) => s.id === id)!),
        totalPoints: pts(items),
        donePoints: pts(done),
        totalItems: items.length,
        doneItems: done.length,
        perMember: [...byMember.entries()].map(([memberId, l]) => ({ memberId, name: l[0]!.assignee ?? "", totalPoints: pts(l), donePoints: pts(l.filter((i) => i.stateGroup === "completed")) })),
      };
    },

    getMemberLoad: async (projectId, weekStart) => clone(data.loads[`${projectId}:${weekStart}`] ?? []),
    getOverview: async (projectId) => {
      const p = project(projectId);
      const items = visible(projectId);
      const done = items.filter((i) => i.stateGroup === "completed");
      return clone({
        project: p,
        percentComplete: summary(p).percentComplete,
        daysToDelivery: p.endDate ? Math.round((Date.parse(p.endDate) - Date.parse(TODAY)) / 86_400_000) : null,
        lateItems: items.filter((i) => i.health === "overdue" || i.health === "late_start").sort((a, b) => b.varianceDays - a.varianceDays),
        doneEstimateHours: done.reduce((n, i) => n + (i.estimateHours ?? 0), 0),
        doneSpentHours: done.reduce((n, i) => n + (i.spentHours ?? 0), 0),
        nextMilestone: items.find((i) => i.kind === "milestone" && i.stateGroup !== "completed") ?? null,
        activeSprint: data.sprints.find((s) => s.projectId === projectId && s.status === "active") ?? null,
      });
    },
    getToday: async () => TODAY,

    listSavedViews: async (projectId) => clone(data.views.filter((v) => v.projectId === projectId)),
    saveView: async (projectId, name, config) => {
      const v = { id: `v${data.views.length + 1}`, projectId, name, config: clone(config) };
      data.views.push(v);
      return clone(v);
    },
    deleteView: async (id) => {
      data.views = data.views.filter((v) => v.id !== id);
    },

    getSyncStatus: async (projectId) => clone(data.sync[projectId] ?? { state: "notLinked", link: null, message: null }),
    createLinkedWorkbook: async (projectId, path) => {
      const link = { filePath: path, sheetName: "Work items", lastSyncAt: "2026-12-15T10:42:00+07:00", autoSync: false };
      data.sync[projectId] = { state: "synced", link, message: null };
      return clone(link);
    },
    relinkWorkbook: async (projectId, path) => {
      const s = data.sync[projectId]!;
      s.link = { ...s.link!, filePath: path };
      s.state = "synced";
      s.message = null;
      return clone(s.link);
    },
    unlinkWorkbook: async (projectId) => {
      data.sync[projectId] = { state: "notLinked", link: null, message: null };
    },
    setAutoSync: async (projectId, on) => {
      data.sync[projectId]!.link!.autoSync = on;
    },
    syncPreview: async () => ({ ...EMPTY_PLAN, upToDate: true }),
    applySync: async () => ({ ...EMPTY_PLAN, upToDate: true }),
    linkedColumns: async () => ({ sheets: ["Work items"], sheet: "Work items", headers: [], mapped: [], missing: [] }),
    remapColumns: async (projectId) => clone(data.sync[projectId]!.link!),
    exportReport: async () => undefined,
    inspectWorkbook: async () => ({ sheets: [] }),
    importPreview: async () => ({ headers: [], guessed: [], rows: [], rowCount: 0, errors: [], newStatuses: [], newMembers: [], newSprints: [] }),
    importWorkbook: async (r) => api.createProject(r.project),

    writeFile: async () => undefined,
    pickFile: async () => null,
    pickSavePath: async (name) => `/home/pm/${name}`,
  };

  // Record every call so tests can check what the screen asked the backend to do.
  const recorded = Object.fromEntries(
    Object.entries(api).map(([name, fn]) => [
      name,
      (...args: unknown[]) => {
        calls.push({ name, args });
        return (fn as (...a: unknown[]) => unknown)(...args);
      },
    ]),
  ) as unknown as Api;
  return Object.assign(recorded, { data, calls });
}

/** The arguments of every call to `name`, in order. */
export function callsTo(api: FakeApi, name: keyof Api): unknown[][] {
  return api.calls.filter((c) => c.name === name).map((c) => c.args);
}
