import type { Resolution, SyncPlan } from "./api";

/** Every conflict resolved with Excel's value: the default in the preview and for auto-sync. */
export function keepExcel(plan: SyncPlan): Record<string, Resolution> {
  return Object.fromEntries(plan.conflicts.map((c) => [c.id, "keepExcel" as const]));
}
