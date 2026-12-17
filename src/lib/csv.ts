// CSV of the current Tasks view (SPEC 6.6). Same columns and English headers as the synced sheet.
import type { WorkItem } from "./api";

const HEADERS = ["Key", "Type", "Title", "Status", "Assignee", "Planned start", "Planned end", "Actual start", "Actual end", "Estimate (h)", "Actual (h)", "Points", "Progress", "Sprint", "Health"];

const TYPE_LABELS: Record<WorkItem["kind"], string> = {
  task: "Task",
  bug: "Bug",
  feature: "Feature",
  cr: "Change request",
  epic: "Epic",
  milestone: "Milestone",
};

const HEALTH_LABELS: Record<WorkItem["health"], string> = {
  done_late: "Done late",
  done_on_time: "Done on time",
  overdue: "Overdue",
  late_start: "Late start",
  over_estimate: "Over estimate",
  unscheduled: "Unscheduled",
  on_track: "On track",
};

function cell(value: string | number | null): string {
  const text = value === null ? "" : String(value);
  return /[",\n\r]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
}

export function toCsv(items: WorkItem[]): string {
  const rows = items.map((i) =>
    [
      i.key,
      TYPE_LABELS[i.kind],
      i.title,
      i.state,
      i.assignee,
      i.plannedStart,
      i.plannedEnd,
      i.actualStart,
      i.actualEnd,
      i.estimateHours,
      i.spentHours,
      i.estimatePoints,
      i.derivedProgress,
      i.sprint,
      HEALTH_LABELS[i.health],
    ].map(cell),
  );
  return [HEADERS, ...rows].map((r) => r.join(",")).join("\r\n") + "\r\n";
}
