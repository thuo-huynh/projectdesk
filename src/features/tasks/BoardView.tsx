// The Board (SPEC 4.5): columns by state, assignee or priority; drag a card to change it.
// Dropping into a completed state sets the actual end (the core does that).
import { useState } from "react";

import { useMembers, useStates } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useWorkspace } from "../../app/workspace";
import { Avatar, Diamond, dueClass, StatusIcon } from "../../components/ui";
import { t } from "../../i18n";
import { PRIORITIES, type WorkItem, type WorkItemChange } from "../../lib/api";
import { formatDate } from "../../lib/dates";

type By = "state" | "assignee" | "priority";

interface BoardColumn {
  id: string;
  label: string;
  items: WorkItem[];
  change: (item: WorkItem) => WorkItemChange | null;
  undo: (item: WorkItem) => WorkItemChange;
}

function Card({ item, onOpen }: { item: WorkItem; onOpen: () => void }) {
  return (
    <div
      draggable
      role="article"
      aria-label={`${item.key} ${item.title}`}
      onDragStart={(e) => {
        e.dataTransfer.setData("text/plain", item.id);
        e.dataTransfer.effectAllowed = "move";
      }}
      onClick={onOpen}
      className="mb-2 cursor-grab rounded-lg border border-border bg-bg p-3 text-[13px] hover:border-border-strong"
    >
      <div className="flex items-start gap-2">
        {item.kind === "milestone" && <span className="mt-1"><Diamond /></span>}
        <span className="min-w-0 flex-1 leading-snug">{item.title}</span>
        {(item.kind === "bug" || item.kind === "cr") && <span className="rounded bg-hover px-1 text-[11px] text-text-muted">{t(`tag.${item.kind}`)}</span>}
      </div>
      <div className="mt-2 flex items-center gap-2 text-xs text-text-muted">
        <span>{item.key}</span>
        {item.plannedEnd && <span className={dueClass(item.health)}>{formatDate(item.plannedEnd)}</span>}
        {item.kind !== "milestone" && item.estimateHours !== null && (
          <span className={item.health === "over_estimate" ? "text-warning" : ""}>
            {item.spentHours ?? 0}/{item.estimateHours}h
          </span>
        )}
        <span className="flex-1" />
        <Avatar name={item.assignee} size={18} />
      </div>
    </div>
  );
}

export function BoardView({ items }: { items: WorkItem[] }) {
  const api = useApi();
  const act = useAction();
  const { openItem, pushUndo } = useWorkspace();
  const states = useStates().data ?? [];
  const members = useMembers().data ?? [];
  const [by, setBy] = useState<By>("state");
  const [over, setOver] = useState<string | null>(null);
  const sorted = [...items].sort((a, b) => a.sortOrder - b.sortOrder);

  const columns: BoardColumn[] =
    by === "state"
      ? states.map((s) => ({
          id: s.id,
          label: s.name,
          items: sorted.filter((i) => i.stateId === s.id),
          change: (i) => (i.stateId === s.id ? null : { field: "state", value: s.id }),
          undo: (i) => ({ field: "state", value: i.stateId }),
        }))
      : by === "assignee"
        ? [...members.map((m) => ({ id: m.id, label: m.name })), { id: "", label: t("common.unassigned") }].map((m) => ({
            id: m.id || "none",
            label: m.label,
            items: sorted.filter((i) => (i.assigneeId ?? "") === m.id),
            change: (i) => ((i.assigneeId ?? "") === m.id ? null : { field: "assignee", value: m.id || null }),
            undo: (i) => ({ field: "assignee", value: i.assigneeId }),
          }))
        : PRIORITIES.map((p) => ({
            id: p,
            label: t(`priority.${p}`),
            items: sorted.filter((i) => i.priority === p),
            change: (i) => (i.priority === p ? null : { field: "priority", value: p }),
            undo: (i) => ({ field: "priority", value: i.priority }),
          }));

  const drop = async (column: BoardColumn, itemId: string, beforeId: string | null) => {
    setOver(null);
    const item = items.find((i) => i.id === itemId);
    if (!item) return;
    const change = column.change(item);
    if (change) {
      const done = await act((a) => a.updateWorkItem(item.id, change));
      if (done) {
        const back = column.undo(item);
        pushUndo(t("undo.moved", { key: item.key, column: column.label }), async () => {
          await api.updateWorkItem(item.id, back);
          if (back.field === "state" && item.stateGroup !== "completed" && done.stateGroup === "completed") {
            await api.updateWorkItem(item.id, { field: "actualEnd", value: item.actualEnd });
          }
        });
      }
    }
    // Order within the column: drop before a card to land between it and the one above.
    const list = column.items.filter((i) => i.id !== item.id);
    const index = beforeId ? list.findIndex((i) => i.id === beforeId) : list.length;
    if (index >= 0) {
      const prev = list[index - 1]?.sortOrder;
      const next = list[index]?.sortOrder;
      const order = prev === undefined ? (next ?? 0) - 1 : next === undefined ? prev + 1 : (prev + next) / 2;
      if (order !== item.sortOrder) await act((a) => a.updateWorkItem(item.id, { field: "sortOrder", value: order }));
    }
  };

  return (
    <div className="flex h-full flex-col">
      <label className="mb-3 flex items-center gap-1 text-[13px] text-text-muted">
        {t("board.columnsBy")}
        <select aria-label={t("board.columnsBy")} value={by} onChange={(e) => setBy(e.target.value as By)} className="h-7 rounded border border-border-strong bg-bg px-1 text-text">
          <option value="state">{t("group.state")}</option>
          <option value="assignee">{t("group.assignee")}</option>
          <option value="priority">{t("group.priority")}</option>
        </select>
      </label>
      <div className="flex min-h-0 flex-1 gap-4 overflow-x-auto pb-4">
        {columns.map((column) => (
          <section
            key={column.id}
            aria-label={column.label}
            onDragOver={(e) => (e.preventDefault(), setOver(column.id))}
            onDragLeave={() => setOver(null)}
            onDrop={(e) => {
              e.preventDefault();
              const card = (e.target as HTMLElement).closest("[role=article]");
              const beforeId = card ? column.items.find((i) => card.getAttribute("aria-label")?.startsWith(`${i.key} `))?.id ?? null : null;
              void drop(column, e.dataTransfer.getData("text/plain"), beforeId);
            }}
            className={`flex w-[264px] shrink-0 flex-col rounded-lg p-2 ${over === column.id ? "bg-hover" : "bg-bg-subtle"}`}
          >
            <h2 className="m-0 mb-2 flex items-center gap-2 px-1 text-[13px] font-semibold">
              {by === "state" && <StatusIcon group={states.find((s) => s.id === column.id)?.group ?? "unstarted"} />}
              {column.label}
            </h2>
            <div className="min-h-12 flex-1 overflow-y-auto">
              {column.items.map((item) => (
                <Card key={item.id} item={item} onOpen={() => openItem(item.id)} />
              ))}
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
