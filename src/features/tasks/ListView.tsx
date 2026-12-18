// The List (SPEC 4.4): in-place editing, grouping, sorting, columns, saved views, hierarchy and
// bulk actions. Rows are virtualised so 2,000 work items scroll smoothly.
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useMemo, useRef, useState } from "react";

import { useMembers, useSprints, useStates } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useProjectId, useWorkspace } from "../../app/workspace";
import { Avatar, Button, Diamond, dueClass, InlineEdit, InlineSelect, StatusIcon } from "../../components/ui";
import { t } from "../../i18n";
import type { WorkItem, WorkItemChange } from "../../lib/api";
import { formatDate } from "../../lib/dates";
import { groupOf, sortItems, type GroupBy, type SortBy, type TaskFilter } from "../../lib/filters";

const ROW = 36;
const SETTINGS_KEY = "projectdesk.listSettings";

type Column = "key" | "title" | "status" | "type" | "hours" | "start" | "due" | "assignee" | "sprint" | "points" | "progress" | "health" | "priority";
const ALL_COLUMNS: Column[] = ["key", "title", "status", "type", "hours", "start", "due", "assignee", "sprint", "points", "progress", "health", "priority"];
const DEFAULT_COLUMNS: Column[] = ["key", "title", "hours", "due", "assignee"];
const DEFAULT_WIDTHS: Record<Column, number> = {
  key: 76, title: 360, status: 130, type: 110, hours: 96, start: 90, due: 90, assignee: 140, sprint: 110, points: 64, progress: 72, health: 120, priority: 90,
};
const SORTABLE: Partial<Record<Column, SortBy>> = { key: "key", title: "title", due: "plannedEnd", assignee: "assignee", hours: "estimate", health: "health" };

interface Settings {
  groupBy: GroupBy;
  sortBy: SortBy;
  desc: boolean;
  columns: Column[];
  widths: Partial<Record<Column, number>>;
}
const DEFAULTS: Settings = { groupBy: "none", sortBy: "key", desc: false, columns: DEFAULT_COLUMNS, widths: {} };

function readSettings(): Settings {
  try {
    return { ...DEFAULTS, ...(JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "{}") as Partial<Settings>) };
  } catch {
    return DEFAULTS;
  }
}

type Line = { type: "group"; id: string; label: string; count: number } | { type: "item"; item: WorkItem; depth: number; hasChildren: boolean };

function num(text: string): number | null {
  return text === "" ? null : Number(text);
}

export function ListView({ items, all }: { items: WorkItem[]; all: WorkItem[] }) {
  const api = useApi();
  const act = useAction();
  const projectId = useProjectId();
  const { openItem, openItemId, filter, setFilter, pushUndo } = useWorkspace();
  const stateData = useStates().data;
  const states = useMemo(() => stateData ?? [], [stateData]);
  const members = useMembers().data ?? [];
  const sprints = useSprints().data ?? [];
  const views = useQuery({ queryKey: ["views", projectId], queryFn: () => api.listSavedViews(projectId!), enabled: !!projectId });
  const [settings, setSettingsState] = useState<Settings>(readSettings);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [showColumns, setShowColumns] = useState(false);
  const [newTitle, setNewTitle] = useState("");
  const scroller = useRef<HTMLDivElement>(null);

  const setSettings = (s: Settings) => {
    setSettingsState(s);
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(s));
    } catch {
      // not remembered
    }
  };
  const width = (c: Column) => settings.widths[c] ?? DEFAULT_WIDTHS[c];

  const lines = useMemo<Line[]>(() => {
    const sorted = sortItems(items, settings.sortBy, settings.desc);
    if (settings.groupBy !== "none") {
      const order = states.map((s) => s.id);
      const groups = new Map<string, { label: string; order: number; items: WorkItem[] }>();
      for (const item of sorted) {
        const g = groupOf(item, settings.groupBy, order);
        const entry = groups.get(g.id) ?? { label: g.label, order: g.order, items: [] };
        entry.items.push(item);
        groups.set(g.id, entry);
      }
      const out: Line[] = [];
      [...groups.entries()]
        .sort((a, b) => a[1].order - b[1].order || a[1].label.localeCompare(b[1].label))
        .forEach(([id, g]) => {
          const label =
            settings.groupBy === "type" ? t(`type.${g.label}` as never) :
            settings.groupBy === "priority" ? t(`priority.${g.label}` as never) :
            g.label || (settings.groupBy === "sprint" ? t("common.noSprint") : t("common.unassigned"));
          out.push({ type: "group", id, label, count: g.items.length });
          if (!collapsed.has(`g:${id}`)) g.items.forEach((item) => out.push({ type: "item", item, depth: 0, hasChildren: false }));
        });
      return out;
    }
    // Hierarchy: children under their parent when the parent is also shown.
    const shown = new Set(sorted.map((i) => i.id));
    const children = new Map<string, WorkItem[]>();
    for (const i of sorted) if (i.parentId && shown.has(i.parentId)) children.set(i.parentId, [...(children.get(i.parentId) ?? []), i]);
    const out: Line[] = [];
    const walk = (item: WorkItem, depth: number) => {
      const kids = children.get(item.id) ?? [];
      out.push({ type: "item", item, depth, hasChildren: kids.length > 0 });
      if (!collapsed.has(item.id)) kids.forEach((k) => walk(k, depth + 1));
    };
    sorted.filter((i) => !i.parentId || !shown.has(i.parentId)).forEach((i) => walk(i, 0));
    return out;
  }, [items, settings, states, collapsed]);

  // The virtualizer is meant to re-render on scroll; the compiler simply skips this component.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtual = useVirtualizer({
    count: lines.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW,
    overscan: 12,
    initialRect: { width: 1200, height: 800 },
  });

  const save = (item: WorkItem, change: WorkItemChange) => act((a) => a.updateWorkItem(item.id, change));
  const toggle = (set: Set<string>, id: string) => {
    const next = new Set(set);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  };
  const bulk = (change: WorkItemChange) => act((a) => a.updateWorkItems([...selected], change));
  const bulkDelete = async () => {
    const ids = [...selected];
    await act((a) => a.deleteWorkItems(ids));
    setSelected(new Set());
    pushUndo(t("undo.deletedMany", { count: ids.length }), () => Promise.all(ids.map((id) => api.restoreWorkItem(id))));
  };
  const addTask = async () => {
    if (!projectId || !newTitle.trim()) return;
    await act((a) => a.createWorkItem(projectId, { title: newTitle }));
    setNewTitle("");
  };
  const [viewName, setViewName] = useState<string | null>(null);
  const saveView = async () => {
    if (viewName?.trim() && projectId) await act((a) => a.saveView(projectId, viewName, { ...settings, filter }));
    setViewName(null);
  };
  const loadView = (id: string) => {
    const view = views.data?.find((v) => v.id === id);
    if (!view) return;
    const config = view.config as Settings & { filter?: TaskFilter };
    setSettings({ ...DEFAULTS, ...config });
    if (config.filter) setFilter(config.filter);
  };

  const startResize = (c: Column, e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const start = width(c);
    const move = (ev: MouseEvent) => setSettings({ ...settings, widths: { ...settings.widths, [c]: Math.max(48, start + ev.clientX - startX) } });
    const up = () => (window.removeEventListener("mousemove", move), window.removeEventListener("mouseup", up));
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  const cell = (c: Column, item: WorkItem) => {
    switch (c) {
      case "key":
        return <span className="text-xs text-text-muted">{item.key}</span>;
      case "title":
        return (
          <span className="flex min-w-0 items-center gap-2">
            <StatusIcon group={item.stateGroup} label={item.state} />
            {item.kind === "milestone" && <Diamond />}
            <InlineEdit label={t("list.editTitle", { key: item.key })} value={item.title} onSave={(v) => save(item, { field: "title", value: v })} className={item.kind === "epic" ? "font-semibold" : ""} />
            {(item.kind === "bug" || item.kind === "cr") && <span className="rounded bg-hover px-1 text-[11px] text-text-muted">{t(`tag.${item.kind}`)}</span>}
          </span>
        );
      case "status":
        return <InlineSelect label={t("list.editStatus", { key: item.key })} value={item.stateId} options={states.map((s) => ({ value: s.id, label: s.name }))} onSave={(v) => v && save(item, { field: "state", value: v })} />;
      case "type":
        return <span className="text-text-secondary">{t(`type.${item.kind}`)}</span>;
      case "hours":
        return item.kind === "milestone" ? null : (
          <span className="flex items-center gap-0.5 tabular-nums">
            <InlineEdit type="number" label={t("list.editSpent", { key: item.key })} value={item.spentHours?.toString() ?? ""} placeholder="0" onSave={(v) => save(item, { field: "spentHours", value: num(v) })} className={item.health === "over_estimate" ? "text-warning" : ""} />
            <span className="text-text-muted">/</span>
            <InlineEdit type="number" label={t("list.editEstimate", { key: item.key })} value={item.estimateHours?.toString() ?? ""} onSave={(v) => save(item, { field: "estimateHours", value: num(v) })} className="text-text-muted" />
            <span className="text-text-muted">h</span>
          </span>
        );
      case "start":
        return <span className="text-text-muted">{formatDate(item.plannedStart)}</span>;
      case "due":
        return (
          <InlineEdit
            type="date"
            label={t("list.editDue", { key: item.key })}
            value={item.plannedEnd ?? ""}
            display={item.plannedEnd ? <span className={dueClass(item.health)}>{formatDate(item.plannedEnd)}</span> : undefined}
            onSave={(v) => save(item, { field: "plannedEnd", value: v || null })}
          />
        );
      case "assignee":
        return (
          <span className="flex min-w-0 items-center gap-1">
            <Avatar name={item.assignee} />
            <InlineSelect label={t("list.editAssignee", { key: item.key })} value={item.assigneeId} none={t("common.unassigned")} options={members.map((m) => ({ value: m.id, label: m.name }))} onSave={(v) => save(item, { field: "assignee", value: v })} />
          </span>
        );
      case "sprint":
        return <InlineSelect label={t("list.editSprint", { key: item.key })} value={item.sprintId} none="—" options={sprints.map((s) => ({ value: s.id, label: s.name }))} onSave={(v) => save(item, { field: "sprint", value: v })} />;
      case "points":
        return <span className="tabular-nums">{item.estimatePoints ?? ""}</span>;
      case "progress":
        return <span className="tabular-nums">{item.derivedProgress}%</span>;
      case "health":
        return <span className={item.health === "overdue" ? "text-danger" : item.health === "late_start" || item.health === "over_estimate" ? "text-warning" : "text-text-muted"}>{t(`health.${item.health}`)}</span>;
      case "priority":
        return <span className="text-text-secondary">{t(`priority.${item.priority}`)}</span>;
    }
  };

  const totalWidth = 32 + settings.columns.reduce((s, c) => s + width(c), 0);

  return (
    <div className="flex h-full min-h-[320px] flex-col">
      <div className="mb-2 flex flex-wrap items-center gap-2 text-[13px]">
        <label className="flex items-center gap-1 text-text-muted">
          {t("list.groupBy")}
          <select aria-label={t("list.groupBy")} value={settings.groupBy} onChange={(e) => setSettings({ ...settings, groupBy: e.target.value as GroupBy })} className="h-7 rounded border border-border-strong bg-bg px-1 text-text">
            {(["none", "state", "assignee", "type", "sprint", "priority"] as GroupBy[]).map((g) => (
              <option key={g} value={g}>
                {t(`group.${g}`)}
              </option>
            ))}
          </select>
        </label>
        <div className="relative">
          <Button variant="ghost" aria-expanded={showColumns} onClick={() => setShowColumns(!showColumns)}>
            {t("list.columns")}
          </Button>
          {showColumns && (
            <div role="group" aria-label={t("list.columns")} className="absolute top-9 left-0 z-40 w-56 rounded-md border border-border bg-bg p-1 shadow-lg" onMouseLeave={() => setShowColumns(false)}>
              {ALL_COLUMNS.map((c) => {
                const on = settings.columns.includes(c);
                const index = settings.columns.indexOf(c);
                const move = (delta: number) => {
                  const cols = [...settings.columns];
                  const [col] = cols.splice(index, 1);
                  cols.splice(Math.max(0, Math.min(cols.length, index + delta)), 0, col!);
                  setSettings({ ...settings, columns: cols });
                };
                return (
                  <div key={c} className="flex items-center gap-2 rounded px-2 py-1 hover:bg-hover">
                    <label className="flex flex-1 cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={on}
                        disabled={c === "title"}
                        onChange={() => setSettings({ ...settings, columns: on ? settings.columns.filter((x) => x !== c) : [...settings.columns, c] })}
                      />
                      {t(`column.${c}`)}
                    </label>
                    {on && (
                      <>
                        <button type="button" aria-label={t("list.moveLeft", { column: t(`column.${c}`) })} onClick={() => move(-1)} className="text-text-muted">‹</button>
                        <button type="button" aria-label={t("list.moveRight", { column: t(`column.${c}`) })} onClick={() => move(1)} className="text-text-muted">›</button>
                      </>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
        <select aria-label={t("views.saved")} value="" onChange={(e) => loadView(e.target.value)} className="h-7 rounded border border-border-strong bg-bg px-1">
          <option value="">{t("views.saved")}</option>
          {views.data?.map((v) => (
            <option key={v.id} value={v.id}>
              {v.name}
            </option>
          ))}
        </select>
        {viewName === null ? (
          <Button variant="ghost" onClick={() => setViewName("")}>
            {t("views.save")}
          </Button>
        ) : (
          <form onSubmit={(e) => (e.preventDefault(), void saveView())}>
            <input
              autoFocus
              aria-label={t("views.namePrompt")}
              placeholder={t("views.namePrompt")}
              value={viewName}
              onChange={(e) => setViewName(e.target.value)}
              onBlur={() => setViewName(null)}
              className="h-7 w-40 rounded border border-border-strong bg-bg px-2"
            />
          </form>
        )}
        <span className="ml-auto text-text-muted">{t("list.count", { shown: items.length, total: all.length })}</span>
      </div>

      {selected.size > 0 && (
        <div role="toolbar" aria-label={t("bulk.label")} className="mb-2 flex items-center gap-2 rounded-md bg-hover px-3 py-1.5 text-[13px]">
          <span className="font-medium">{t("bulk.selected", { count: selected.size })}</span>
          <InlineSelect label={t("bulk.status")} value={null} none={t("bulk.status")} options={states.map((s) => ({ value: s.id, label: s.name }))} onSave={(v) => v && bulk({ field: "state", value: v })} />
          <InlineSelect label={t("bulk.assignee")} value={null} none={t("bulk.assignee")} options={members.map((m) => ({ value: m.id, label: m.name }))} onSave={(v) => v && bulk({ field: "assignee", value: v })} />
          <InlineSelect label={t("bulk.sprint")} value={null} none={t("bulk.sprint")} options={sprints.map((s) => ({ value: s.id, label: s.name }))} onSave={(v) => v && bulk({ field: "sprint", value: v })} />
          <Button variant="ghost" onClick={bulkDelete}>
            {t("bulk.delete")}
          </Button>
          <Button variant="ghost" className="ml-auto" onClick={() => setSelected(new Set())}>
            {t("bulk.clear")}
          </Button>
        </div>
      )}

      <div ref={scroller} role="table" aria-label={t("list.label")} aria-rowcount={lines.length} className="min-h-0 flex-1 overflow-auto">
        <div role="row" className="sticky top-0 z-10 flex border-b border-border bg-bg text-xs text-text-muted" style={{ width: totalWidth }}>
          <span className="w-8 shrink-0" />
          {settings.columns.map((c) => {
            const sortBy = SORTABLE[c];
            const active = sortBy === settings.sortBy;
            return (
              <span key={c} role="columnheader" aria-sort={active ? (settings.desc ? "descending" : "ascending") : "none"} className="relative flex h-8 shrink-0 items-center px-2" style={{ width: width(c) }}>
                {sortBy ? (
                  <button type="button" onClick={() => setSettings({ ...settings, sortBy, desc: active ? !settings.desc : false })} className="hover:text-text">
                    {t(`column.${c}`)} {active ? (settings.desc ? "↓" : "↑") : ""}
                  </button>
                ) : (
                  t(`column.${c}`)
                )}
                <span aria-hidden onMouseDown={(e) => startResize(c, e)} className="absolute top-1 right-0 bottom-1 w-1 cursor-col-resize hover:bg-border-strong" />
              </span>
            );
          })}
        </div>
        <div style={{ height: virtual.getTotalSize(), position: "relative", width: totalWidth }}>
          {virtual.getVirtualItems().map((v) => {
            const line = lines[v.index]!;
            const style = { position: "absolute" as const, top: 0, left: 0, width: "100%", height: ROW, transform: `translateY(${v.start}px)` };
            if (line.type === "group") {
              const key = `g:${line.id}`;
              return (
                <div key={key} role="row" style={style} className="flex items-center gap-2 border-b border-border bg-bg-subtle px-2 text-[13px] font-semibold">
                  <button type="button" aria-expanded={!collapsed.has(key)} aria-label={t("list.toggleGroup", { group: line.label })} onClick={() => setCollapsed(toggle(collapsed, key))} className="w-4 text-text-muted">
                    {collapsed.has(key) ? "▸" : "▾"}
                  </button>
                  {line.label} <span className="font-normal text-text-muted">{line.count}</span>
                </div>
              );
            }
            const { item, depth, hasChildren } = line;
            return (
              <div
                key={item.id}
                role="row"
                aria-label={`${item.key} ${item.title}`}
                aria-selected={openItemId === item.id}
                style={style}
                onClick={(e) => (e.target as HTMLElement).closest("button,input,select") || openItem(item.id)}
                className={`group flex cursor-default items-center border-b border-border text-[13px] hover:bg-bg-subtle ${openItemId === item.id ? "bg-hover" : ""}`}
              >
                <span className="flex w-8 shrink-0 justify-center">
                  <input type="checkbox" aria-label={t("list.select", { key: item.key })} checked={selected.has(item.id)} onChange={() => setSelected(toggle(selected, item.id))} className={selected.size ? "" : "opacity-0 group-hover:opacity-100"} />
                </span>
                {settings.columns.map((c) => (
                  <span key={c} role="cell" className="flex min-w-0 shrink-0 items-center px-2" style={{ width: width(c), paddingLeft: c === "title" ? 8 + depth * 18 : undefined }}>
                    {c === "title" && hasChildren && (
                      <button type="button" aria-expanded={!collapsed.has(item.id)} aria-label={t("list.toggleChildren", { key: item.key })} onClick={() => setCollapsed(toggle(collapsed, item.id))} className="-ml-4 w-4 text-text-muted">
                        {collapsed.has(item.id) ? "▸" : "▾"}
                      </button>
                    )}
                    {cell(c, item)}
                  </span>
                ))}
              </div>
            );
          })}
        </div>
        <form onSubmit={(e) => (e.preventDefault(), void addTask())} className="flex h-9 items-center border-b border-border pl-10 text-[13px]">
          <input aria-label={t("list.addTask")} placeholder={t("list.addTask")} value={newTitle} onChange={(e) => setNewTitle(e.target.value)} className="w-full bg-transparent outline-none placeholder:text-text-muted" />
        </form>
      </div>
    </div>
  );
}
