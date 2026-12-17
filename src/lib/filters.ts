// The task filter shared by List, Board and Timeline, plus grouping and sorting for the List.
import type { Priority, WorkItem, WorkItemType } from "./api";

export interface TaskFilter {
  text: string;
  /** Quick filter: Overdue + Late start. */
  late: boolean;
  stateIds: string[];
  assigneeIds: string[];
  kinds: WorkItemType[];
  sprintIds: string[];
}

export const EMPTY_FILTER: TaskFilter = { text: "", late: false, stateIds: [], assigneeIds: [], kinds: [], sprintIds: [] };

/** "none" in a list of ids matches an empty value. */
const matches = (ids: string[], id: string | null) => ids.length === 0 || ids.includes(id ?? "none");

export function applyFilter(items: WorkItem[], filter: TaskFilter): WorkItem[] {
  const text = filter.text.trim().toLowerCase();
  return items.filter(
    (i) =>
      (!text || i.title.toLowerCase().includes(text) || i.key.toLowerCase().includes(text)) &&
      (!filter.late || i.health === "overdue" || i.health === "late_start") &&
      matches(filter.stateIds, i.stateId) &&
      matches(filter.assigneeIds, i.assigneeId) &&
      (filter.kinds.length === 0 || filter.kinds.includes(i.kind)) &&
      matches(filter.sprintIds, i.sprintId),
  );
}

export function filterIsActive(filter: TaskFilter): boolean {
  return JSON.stringify(filter) !== JSON.stringify(EMPTY_FILTER);
}

export type GroupBy = "none" | "state" | "assignee" | "type" | "sprint" | "priority";
export type SortBy = "key" | "title" | "plannedEnd" | "assignee" | "estimate" | "health";

const PRIORITY_ORDER: Priority[] = ["urgent", "high", "medium", "low", "none"];
const HEALTH_ORDER = ["overdue", "late_start", "over_estimate", "on_track", "unscheduled", "done_late", "done_on_time"];

export function sortItems(items: WorkItem[], by: SortBy, desc = false): WorkItem[] {
  const value = (i: WorkItem): string | number => {
    switch (by) {
      case "key":
        return i.seq;
      case "title":
        return i.title.toLowerCase();
      case "plannedEnd":
        return i.plannedEnd ?? "9999";
      case "assignee":
        return i.assignee ?? "~";
      case "estimate":
        return i.estimateHours ?? -1;
      case "health":
        return HEALTH_ORDER.indexOf(i.health);
    }
  };
  const sorted = [...items].sort((a, b) => {
    const [x, y] = [value(a), value(b)];
    return x < y ? -1 : x > y ? 1 : a.seq - b.seq;
  });
  return desc ? sorted.reverse() : sorted;
}

/** The group a work item falls in: [sort key, label key or name]. */
export function groupOf(item: WorkItem, by: GroupBy, stateOrder: string[]): { id: string; order: number; label: string } {
  switch (by) {
    case "state":
      return { id: item.stateId, order: stateOrder.indexOf(item.stateId), label: item.state };
    case "assignee":
      return { id: item.assigneeId ?? "none", order: item.assignee ? 0 : 1, label: item.assignee ?? "" };
    case "type":
      return { id: item.kind, order: ["epic", "feature", "task", "bug", "cr", "milestone"].indexOf(item.kind), label: item.kind };
    case "sprint":
      return { id: item.sprintId ?? "none", order: item.sprint ? 0 : 1, label: item.sprint ?? "" };
    case "priority":
      return { id: item.priority, order: PRIORITY_ORDER.indexOf(item.priority), label: item.priority };
    case "none":
      return { id: "all", order: 0, label: "" };
  }
}
