// The work-item detail panel (SPEC 4.3, 7.1): main fields first, the rest behind "+ More fields".
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";

import { useMembers, useSprints, useStates, useWorkItems } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useWorkspace } from "../../app/workspace";
import { Avatar, Button, InlineEdit, InlineSelect, StatusIcon } from "../../components/ui";
import { t, tMaybe } from "../../i18n";
import { PRIORITIES, WORK_ITEM_TYPES, type WorkItem, type WorkItemChange } from "../../lib/api";
import { formatDate, formatLongDate } from "../../lib/dates";

const num = (text: string): number | null => (text === "" ? null : Number(text));

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex min-h-8 items-center gap-2 text-[13px]">
      <span className="w-28 shrink-0 text-text-muted">{label}</span>
      <div className="flex min-w-0 flex-1 items-center">{children}</div>
    </div>
  );
}

/** "Effort 11h / 8h estimate" with a thin bar marking the estimate (SPEC 5). */
function Effort({ item }: { item: WorkItem }) {
  const spent = item.spentHours ?? 0;
  const estimate = item.estimateHours ?? 0;
  const scale = Math.max(spent, estimate, 1);
  const over = estimate > 0 && spent > estimate;
  return (
    <div className="w-full">
      <div className="text-[13px]">
        <span className={over ? "font-medium text-warning" : ""}>{t("detail.effortValue", { spent, estimate })}</span>
      </div>
      <div className="relative mt-1 h-1 w-full rounded bg-hover" aria-hidden>
        <div className={`h-1 rounded ${over ? "bg-warning" : "bg-accent"}`} style={{ width: `${(spent / scale) * 100}%` }} />
        {estimate > 0 && <div className="absolute -top-0.5 h-2 w-px bg-text" style={{ left: `${(estimate / scale) * 100}%` }} />}
      </div>
    </div>
  );
}

export function DetailPanel({ itemId }: { itemId: string }) {
  const api = useApi();
  const act = useAction();
  const { openItem, pushUndo } = useWorkspace();
  const detail = useQuery({ queryKey: ["detail", itemId], queryFn: () => api.getWorkItemDetail(itemId) });
  const activity = useQuery({ queryKey: ["activity", itemId], queryFn: () => api.listActivity(itemId) });
  const states = useStates().data ?? [];
  const members = useMembers().data ?? [];
  const sprints = useSprints().data ?? [];
  const items = useWorkItems().data ?? [];
  const [more, setMore] = useState(false);
  const [history, setHistory] = useState(false);
  const [addingDep, setAddingDep] = useState(false);

  const d = detail.data;
  if (!d) return null;
  const item = d.item;
  const milestone = item.kind === "milestone";
  const save = (change: WorkItemChange) => act((a) => a.updateWorkItem(item.id, change));

  const remove = async () => {
    await act((a) => a.deleteWorkItems([item.id]));
    openItem(null);
    pushUndo(t("undo.deleted", { key: item.key }), () => api.restoreWorkItem(item.id));
  };

  return (
    <aside
      aria-label={t("detail.label", { key: item.key })}
      className="z-30 flex w-[360px] shrink-0 flex-col overflow-auto border-l border-border bg-bg px-5 py-5 max-[1280px]:fixed max-[1280px]:top-0 max-[1280px]:right-0 max-[1280px]:bottom-0 max-[1280px]:shadow-xl"
    >
      <div className="mb-2 flex items-center gap-2 text-xs text-text-muted">
        <span>{item.key}</span>
        <span className="flex-1" />
        <Button variant="ghost" className="h-6 px-2" onClick={remove}>
          {t("detail.delete")}
        </Button>
        <Button variant="ghost" className="h-6 px-2" aria-label={t("detail.close")} onClick={() => openItem(null)}>
          ✕
        </Button>
      </div>
      <InlineEdit
        label={t("field.title")}
        value={item.title}
        onSave={(v) => save({ field: "title", value: v })}
        className="mb-4 text-base font-semibold"
      />

      <Row label={t("field.status")}>
        <StatusIcon group={item.stateGroup} label={item.state} />
        <InlineSelect
          label={t("field.status")}
          value={item.stateId}
          options={states.map((s) => ({ value: s.id, label: s.name }))}
          onSave={(v) => v && save({ field: "state", value: v })}
        />
      </Row>
      <Row label={t("field.assignee")}>
        <Avatar name={item.assignee} />
        <InlineSelect
          label={t("field.assignee")}
          value={item.assigneeId}
          none={t("common.unassigned")}
          options={members.map((m) => ({ value: m.id, label: m.name }))}
          onSave={(v) => save({ field: "assignee", value: v })}
        />
      </Row>
      {!milestone && (
        <Row label={t("field.plannedStart")}>
          <InlineEdit
            type="date"
            label={t("field.plannedStart")}
            value={item.plannedStart ?? ""}
            display={item.plannedStart ? formatLongDate(item.plannedStart) : undefined}
            onSave={(v) => save({ field: "plannedStart", value: v || null })}
          />
        </Row>
      )}
      <Row label={milestone ? t("field.due") : t("field.plannedEnd")}>
        <InlineEdit
          type="date"
          label={t("field.plannedEnd")}
          value={item.plannedEnd ?? ""}
          display={item.plannedEnd ? formatLongDate(item.plannedEnd) : undefined}
          onSave={(v) => save({ field: "plannedEnd", value: v || null })}
        />
      </Row>
      {!milestone && (
        <>
          <Row label={t("field.actualStart")}>
            <InlineEdit
              type="date"
              label={t("field.actualStart")}
              value={item.actualStart ?? ""}
              display={item.actualStart ? formatLongDate(item.actualStart) : undefined}
              onSave={(v) => save({ field: "actualStart", value: v || null })}
            />
          </Row>
          <Row label={t("field.effort")}>
            <Effort item={item} />
          </Row>
        </>
      )}
      <Row label={t("field.sprint")}>
        <InlineSelect
          label={t("field.sprint")}
          value={item.sprintId}
          none={t("common.noSprint")}
          options={sprints.map((s) => ({ value: s.id, label: s.name }))}
          onSave={(v) => save({ field: "sprint", value: v })}
        />
      </Row>

      {!more ? (
        <button type="button" className="mt-2 self-start text-[13px] text-text-muted hover:text-text" onClick={() => setMore(true)}>
          {t("detail.moreFields")}
        </button>
      ) : (
        <div className="mt-2 border-t border-border pt-2">
          <Row label={t("field.type")}>
            <InlineSelect
              label={t("field.type")}
              value={item.kind}
              options={WORK_ITEM_TYPES.map((k) => ({ value: k, label: t(`type.${k}`) }))}
              onSave={(v) => v && save({ field: "kind", value: v as WorkItem["kind"] })}
            />
          </Row>
          <Row label={t("field.priority")}>
            <InlineSelect
              label={t("field.priority")}
              value={item.priority}
              options={PRIORITIES.map((p) => ({ value: p, label: t(`priority.${p}`) }))}
              onSave={(v) => v && save({ field: "priority", value: v as WorkItem["priority"] })}
            />
          </Row>
          {!milestone && (
            <>
              <Row label={t("field.estimateHours")}>
                <InlineEdit type="number" label={t("field.estimateHours")} value={item.estimateHours?.toString() ?? ""} onSave={(v) => save({ field: "estimateHours", value: num(v) })} />
              </Row>
              <Row label={t("field.spentHours")}>
                <InlineEdit type="number" label={t("field.spentHours")} value={item.spentHours?.toString() ?? ""} onSave={(v) => save({ field: "spentHours", value: num(v) })} />
              </Row>
              <Row label={t("field.points")}>
                <InlineEdit type="number" label={t("field.points")} value={item.estimatePoints?.toString() ?? ""} onSave={(v) => save({ field: "estimatePoints", value: num(v) })} />
              </Row>
              <Row label={t("field.actualEnd")}>
                <InlineEdit type="date" label={t("field.actualEnd")} value={item.actualEnd ?? ""} display={item.actualEnd ? formatLongDate(item.actualEnd) : undefined} onSave={(v) => save({ field: "actualEnd", value: v || null })} />
              </Row>
            </>
          )}
          <Row label={t("field.progress")}>
            <InlineEdit
              type="number"
              label={t("field.progress")}
              value={item.progress?.toString() ?? ""}
              display={`${item.derivedProgress}%${item.progress === null ? ` ${t("detail.derived")}` : ""}`}
              onSave={(v) => save({ field: "progress", value: num(v) })}
            />
          </Row>
          <Row label={t("field.parent")}>
            <InlineSelect
              label={t("field.parent")}
              value={item.parentId}
              none={t("common.none")}
              options={items.filter((i) => i.id !== item.id && i.kind !== "milestone").map((i) => ({ value: i.id, label: `${i.key} ${i.title}` }))}
              onSave={(v) => save({ field: "parent", value: v })}
            />
          </Row>
          <label className="mt-2 block text-[13px]">
            <span className="mb-1 block text-text-muted">{t("field.description")}</span>
            <textarea
              aria-label={t("field.description")}
              defaultValue={d.description ?? ""}
              onBlur={(e) => e.target.value !== (d.description ?? "") && save({ field: "description", value: e.target.value || null })}
              className="min-h-20 w-full rounded-md border border-border-strong bg-bg p-2 text-[13px] outline-none focus:border-accent"
            />
          </label>
        </div>
      )}

      {d.children.length > 0 && (
        <section className="mt-5">
          <h3 className="m-0 mb-1 text-xs font-semibold text-text-muted">{t("detail.children", { count: d.children.length })}</h3>
          {d.children.map((c) => (
            <button key={c.id} type="button" onClick={() => openItem(c.id)} className="flex w-full items-center gap-2 rounded px-1 py-1 text-left text-[13px] hover:bg-hover">
              <StatusIcon group={c.stateGroup} label={c.state} />
              <span className="w-14 shrink-0 text-xs text-text-muted">{c.key}</span>
              <span className="truncate">{c.title}</span>
            </button>
          ))}
        </section>
      )}

      <section className="mt-5">
        <h3 className="m-0 mb-1 text-xs font-semibold text-text-muted">{t("detail.dependencies")}</h3>
        {[...d.predecessors.map((l) => ({ ...l, side: "before" as const })), ...d.successors.map((l) => ({ ...l, side: "after" as const }))].map((l) => (
          <div key={l.dependencyId} className="group flex items-center gap-2 py-0.5 text-[13px]">
            <span className="w-12 shrink-0 text-xs text-text-muted">{t(`detail.${l.side}`)}</span>
            <button type="button" onClick={() => openItem(l.workItemId)} className="truncate text-left hover:underline">
              {l.key} {l.title}
            </button>
            <button type="button" aria-label={t("detail.removeDependency", { key: l.key })} onClick={() => act((a) => a.removeDependency(l.dependencyId))} className="ml-auto text-text-muted opacity-0 group-hover:opacity-100">
              ✕
            </button>
          </div>
        ))}
        {addingDep ? (
          <select
            aria-label={t("detail.addDependency")}
            autoFocus
            className="mt-1 h-7 w-full rounded border border-border-strong bg-bg text-[13px]"
            defaultValue=""
            onBlur={() => setAddingDep(false)}
            onChange={(e) => {
              setAddingDep(false);
              if (e.target.value) void act((a) => a.addDependency(e.target.value, item.id, 0));
            }}
          >
            <option value="">{t("detail.pickPredecessor")}</option>
            {items.filter((i) => i.id !== item.id).map((i) => (
              <option key={i.id} value={i.id}>
                {i.key} {i.title}
              </option>
            ))}
          </select>
        ) : (
          <button type="button" className="mt-1 text-[13px] text-text-muted hover:text-text" onClick={() => setAddingDep(true)}>
            {t("detail.addDependency")}
          </button>
        )}
      </section>

      <section className="mt-5 pb-4">
        {!history ? (
          <button type="button" className="text-[13px] text-text-muted hover:text-text" onClick={() => setHistory(true)}>
            {t("detail.viewChanges", { count: activity.data?.length ?? 0 })}
          </button>
        ) : (
          <ol className="m-0 list-none p-0">
            {activity.data?.map((a, n) => (
              <li key={n} className="py-1 text-xs text-text-secondary">
                <span className="text-text-muted">{formatDate(a.at.slice(0, 10))}</span> {tMaybe(`activity.${a.field}`) ?? a.field}
                {a.field !== "created" && a.field !== "deleted" && (
                  <>
                    : {a.oldValue ?? "—"} → {a.newValue ?? "—"}
                  </>
                )}
                {a.source === "excel_sync" && <span className="text-text-muted"> · {t("detail.fromExcel")}</span>}
              </li>
            ))}
          </ol>
        )}
      </section>
    </aside>
  );
}
