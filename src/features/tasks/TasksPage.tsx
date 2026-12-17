// Tasks: one section, three views (List, Board, Timeline) sharing one filter (SPEC 7.1).
import { useState } from "react";

import { useMembers, useSprints, useStates, useWorkItems } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useWorkspace } from "../../app/workspace";
import { PageTitle } from "../../components/PageTitle";
import { Button, Segmented, inputClass } from "../../components/ui";
import { t } from "../../i18n";
import { WORK_ITEM_TYPES, type WorkItemType } from "../../lib/api";
import { toCsv } from "../../lib/csv";
import { applyFilter, EMPTY_FILTER, filterIsActive, type TaskFilter } from "../../lib/filters";
import { BoardView } from "./BoardView";
import { ListView } from "./ListView";
import { TimelineView } from "./TimelineView";

type View = "list" | "board" | "timeline";
const VIEW_KEY = "projectdesk.tasksView";

function readView(): View {
  try {
    const v = localStorage.getItem(VIEW_KEY);
    return v === "board" || v === "timeline" ? v : "list";
  } catch {
    return "list";
  }
}

/** A small multi-select dropdown for one filter dimension. */
function Pick({
  label,
  options,
  selected,
  onChange,
}: {
  label: string;
  options: { value: string; label: string }[];
  selected: string[];
  onChange: (values: string[]) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <Button aria-expanded={open} onClick={() => setOpen(!open)} className={selected.length ? "border-accent" : ""}>
        {label}
        {selected.length > 0 && <span className="text-accent">{selected.length}</span>}
      </Button>
      {open && (
        <div role="group" aria-label={label} className="absolute top-9 left-0 z-40 max-h-72 w-56 overflow-auto rounded-md border border-border bg-bg p-1 shadow-lg" onMouseLeave={() => setOpen(false)}>
          {options.map((o) => (
            <label key={o.value} className="flex cursor-pointer items-center gap-2 rounded px-2 py-1 text-[13px] hover:bg-hover">
              <input
                type="checkbox"
                checked={selected.includes(o.value)}
                onChange={(e) => onChange(e.target.checked ? [...selected, o.value] : selected.filter((v) => v !== o.value))}
              />
              {o.label}
            </label>
          ))}
        </div>
      )}
    </div>
  );
}

export function FilterBar() {
  const { filter, setFilter } = useWorkspace();
  const states = useStates().data ?? [];
  const members = useMembers().data ?? [];
  const sprints = useSprints().data ?? [];
  const set = (patch: Partial<TaskFilter>) => setFilter({ ...filter, ...patch });
  return (
    <div className="mt-6 flex flex-wrap items-center gap-2">
      <input
        aria-label={t("filter.search")}
        placeholder={t("filter.search")}
        value={filter.text}
        onChange={(e) => set({ text: e.target.value })}
        className={`${inputClass} w-56`}
      />
      <Button aria-pressed={filter.late} onClick={() => set({ late: !filter.late })} className={filter.late ? "border-danger text-danger" : ""}>
        {t("filter.late")}
      </Button>
      <Pick label={t("field.status")} options={states.map((s) => ({ value: s.id, label: s.name }))} selected={filter.stateIds} onChange={(v) => set({ stateIds: v })} />
      <Pick
        label={t("field.assignee")}
        options={[...members.map((m) => ({ value: m.id, label: m.name })), { value: "none", label: t("common.unassigned") }]}
        selected={filter.assigneeIds}
        onChange={(v) => set({ assigneeIds: v })}
      />
      <Pick label={t("field.type")} options={WORK_ITEM_TYPES.map((k) => ({ value: k, label: t(`type.${k}`) }))} selected={filter.kinds} onChange={(v) => set({ kinds: v as WorkItemType[] })} />
      <Pick
        label={t("field.sprint")}
        options={[...sprints.map((s) => ({ value: s.id, label: s.name })), { value: "none", label: t("common.noSprint") }]}
        selected={filter.sprintIds}
        onChange={(v) => set({ sprintIds: v })}
      />
      {filterIsActive(filter) && (
        <Button variant="ghost" onClick={() => setFilter(EMPTY_FILTER)}>
          {t("filter.clear")}
        </Button>
      )}
    </div>
  );
}

export function TasksPage() {
  const api = useApi();
  const act = useAction();
  const [view, setViewState] = useState<View>(readView);
  const { filter, setQuickCreate, notify } = useWorkspace();
  const items = useWorkItems();
  const setView = (v: View) => {
    setViewState(v);
    try {
      localStorage.setItem(VIEW_KEY, v);
    } catch {
      // not remembered
    }
  };
  const visible = applyFilter(items.data ?? [], filter);
  const exportCsv = async () => {
    const path = await api.pickSavePath("tasks.csv", ["csv"]);
    if (!path) return;
    // A byte-order mark so Excel opens the UTF-8 file with Vietnamese names intact.
    const bytes = new TextEncoder().encode(`\uFEFF${toCsv(visible)}`);
    if (await act(async (a) => (await a.writeFile(path, bytes), true))) notify(t("tasks.exported", { path }));
  };

  return (
    <div className="flex h-full min-w-0 flex-col">
      <div className="flex items-center gap-4">
        <PageTitle>{t("tasks.title")}</PageTitle>
        <Segmented
          label={t("tasks.view")}
          value={view}
          onChange={setView}
          options={[
            { value: "list", label: t("tasks.list") },
            { value: "board", label: t("tasks.board") },
            { value: "timeline", label: t("tasks.timeline") },
          ]}
        />
        <span className="flex-1" />
        {view !== "timeline" && <Button onClick={exportCsv}>{t("tasks.exportCsv")}</Button>}
        <Button variant="primary" onClick={() => setQuickCreate(true)}>
          {t("tasks.new")}
        </Button>
      </div>
      <FilterBar />
      <div className="mt-4 min-h-0 flex-1">
        {view === "list" && <ListView items={visible} all={items.data ?? []} />}
        {view === "board" && <BoardView items={visible} />}
        {view === "timeline" && <TimelineView items={visible} />}
      </div>
    </div>
  );
}
