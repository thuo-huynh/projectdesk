// Sprints (SPEC 4.7): a switcher by status, three numbers, the burndown (points or task count) and
// progress per person. Completing a sprint asks where unfinished work goes.
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";

import { useSprints } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useProjectId, useToday, useWorkspace } from "../../app/workspace";
import { Burndown } from "../../components/Burndown";
import { PageTitle } from "../../components/PageTitle";
import { Avatar, Button, Dialog, Field, InlineEdit, Segmented, inputClass } from "../../components/ui";
import { t } from "../../i18n";
import type { BurndownUnit, NewSprint, Sprint, SprintStatus, UnfinishedWork } from "../../lib/api";
import { addDays, daysBetween, formatDateRange } from "../../lib/dates";
import { EMPTY_FILTER } from "../../lib/filters";

const STATUS_ORDER: SprintStatus[] = ["active", "upcoming", "completed"];

/** The sprint shown first: the active one, else the next upcoming, else the last completed. */
function defaultSprint(sprints: Sprint[]): Sprint | undefined {
  return (
    sprints.find((s) => s.status === "active") ??
    sprints.filter((s) => s.status === "upcoming").sort((a, b) => a.startDate.localeCompare(b.startDate))[0] ??
    sprints.filter((s) => s.status === "completed").sort((a, b) => b.endDate.localeCompare(a.endDate))[0]
  );
}

function Num({ value, label }: { value: number; label: string }) {
  return (
    <div>
      <div className="text-[28px] font-semibold tracking-tight">{Number.isInteger(value) ? value : value.toFixed(1)}</div>
      <div className="text-[13px] text-text-muted">{label}</div>
    </div>
  );
}

function SprintSwitcher({ sprints, current, onPick, onNew }: { sprints: Sprint[]; current: Sprint; onPick: (id: string) => void; onNew: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <button type="button" aria-label={t("sprints.switch")} aria-expanded={open} onClick={() => setOpen(!open)} className="flex items-center gap-2 rounded px-1 hover:bg-hover">
        <PageTitle>{current.name}</PageTitle>
        <span aria-hidden className="text-xs text-text-muted">▾</span>
      </button>
      {open && (
        <div role="menu" aria-label={t("sprints.switch")} className="absolute top-10 left-0 z-40 w-64 rounded-md border border-border bg-bg p-1 shadow-lg" onMouseLeave={() => setOpen(false)}>
          {STATUS_ORDER.map((status) => {
            const group = sprints.filter((s) => s.status === status);
            if (!group.length) return null;
            return (
              <div key={status}>
                <div className="px-2 pt-2 pb-1 text-xs text-text-muted">{t(`sprintStatus.${status}`)}</div>
                {group.map((s) => (
                  <button
                    key={s.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={s.id === current.id}
                    onClick={() => (setOpen(false), onPick(s.id))}
                    className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[13px] hover:bg-hover"
                  >
                    <span className="truncate">{s.name}</span>
                    <span className="ml-auto text-xs text-text-muted">{formatDateRange(s.startDate, s.endDate)}</span>
                  </button>
                ))}
              </div>
            );
          })}
          <div className="my-1 border-t border-border" />
          <button type="button" role="menuitem" onClick={() => (setOpen(false), onNew())} className="block w-full rounded px-2 py-1.5 text-left text-[13px] hover:bg-hover">
            {t("sprints.new")}
          </button>
        </div>
      )}
    </div>
  );
}

function NewSprintDialog({ sprints, onClose, onCreated }: { sprints: Sprint[]; onClose: () => void; onCreated: (s: Sprint) => void }) {
  const act = useAction();
  const projectId = useProjectId();
  const today = useToday();
  const lastEnd = [...sprints].sort((a, b) => b.endDate.localeCompare(a.endDate))[0]?.endDate;
  const start = lastEnd ? addDays(lastEnd, 1) : (today ?? "");
  const [form, setForm] = useState<NewSprint>({ name: t("sprints.defaultName", { n: sprints.length + 1 }), goal: "", startDate: start, endDate: start ? addDays(start, 13) : "" });
  const create = async () => {
    if (!projectId) return;
    const sprint = await act((a) => a.createSprint(projectId, { ...form, goal: form.goal || null }));
    if (sprint) {
      onCreated(sprint);
      onClose();
    }
  };
  return (
    <Dialog title={t("sprints.new")} onClose={onClose}>
      <form onSubmit={(e) => (e.preventDefault(), void create())}>
        <Field label={t("sprints.name")}>
          <input autoFocus className={inputClass} value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
        </Field>
        <Field label={t("sprints.goal")}>
          <input className={inputClass} value={form.goal ?? ""} onChange={(e) => setForm({ ...form, goal: e.target.value })} />
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label={t("sprints.startDate")}>
            <input type="date" className={inputClass} value={form.startDate} onChange={(e) => setForm({ ...form, startDate: e.target.value })} />
          </Field>
          <Field label={t("sprints.end")}>
            <input type="date" className={inputClass} value={form.endDate} onChange={(e) => setForm({ ...form, endDate: e.target.value })} />
          </Field>
        </div>
        <div className="mt-4 flex justify-end gap-2">
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" disabled={!form.name.trim() || !form.startDate || !form.endDate}>
            {t("sprints.create")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

function CompleteDialog({ sprint, unfinished, hasNext, onClose }: { sprint: Sprint; unfinished: number; hasNext: boolean; onClose: () => void }) {
  const act = useAction();
  const { notify } = useWorkspace();
  const [choice, setChoice] = useState<UnfinishedWork>(hasNext ? "nextSprint" : "backlog");
  const complete = async () => {
    const moved = await act((a) => a.completeSprint(sprint.id, choice));
    if (moved !== undefined) {
      notify(t("sprints.completed", { name: sprint.name, count: moved }));
      onClose();
    }
  };
  return (
    <Dialog title={t("sprints.completeTitle", { name: sprint.name })} onClose={onClose}>
      <fieldset className="m-0 mb-2 border-0 p-0">
        <legend className="mb-3 text-[13px] text-text-secondary">{t("sprints.unfinishedQuestion", { count: unfinished })}</legend>
        {(["nextSprint", "backlog"] as UnfinishedWork[]).map((value) => (
          <label key={value} className={`flex items-center gap-2 py-1 text-[13px] ${value === "nextSprint" && !hasNext ? "opacity-50" : ""}`}>
            <input type="radio" name="unfinished" value={value} checked={choice === value} disabled={value === "nextSprint" && !hasNext} onChange={() => setChoice(value)} />
            {t(`sprints.moveTo.${value}`)}
          </label>
        ))}
      </fieldset>
      <div className="mt-4 flex justify-end gap-2">
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" onClick={complete}>
          {t("sprints.complete")}
        </Button>
      </div>
    </Dialog>
  );
}

export function SprintsPage() {
  const api = useApi();
  const act = useAction();
  const navigate = useNavigate();
  const today = useToday();
  const { setFilter } = useWorkspace();
  const sprints = useSprints();
  const [chosen, setChosen] = useState<string | null>(null);
  const [unit, setUnit] = useState<BurndownUnit>("points");
  const [creating, setCreating] = useState(false);
  const [completing, setCompleting] = useState(false);
  const list = sprints.data ?? [];
  const sprint = list.find((s) => s.id === chosen) ?? defaultSprint(list);
  const summary = useQuery({ queryKey: ["sprintSummary", sprint?.id], queryFn: () => api.getSprintSummary(sprint!.id), enabled: !!sprint });
  const burndown = useQuery({ queryKey: ["burndown", sprint?.id, unit], queryFn: () => api.getBurndown(sprint!.id, unit), enabled: !!sprint });

  if (sprints.isPending) return <p className="text-sm text-text-muted">{t("overview.loading")}</p>;
  if (!sprint) {
    return (
      <div className="max-w-[880px]">
        <div className="flex items-center">
          <PageTitle>{t("sprints.title")}</PageTitle>
          <span className="flex-1" />
          <Button variant="primary" onClick={() => setCreating(true)}>
            {t("sprints.new")}
          </Button>
        </div>
        <p className="mt-6 text-sm text-text-muted">{t("sprints.none")}</p>
        {creating && <NewSprintDialog sprints={list} onClose={() => setCreating(false)} onCreated={(s) => setChosen(s.id)} />}
      </div>
    );
  }

  const s = summary.data;
  const days = burndown.data ?? [];
  const totals = days.map((d) => d.total).filter((v): v is number => v !== null);
  const added = totals.length > 1 ? Math.max(0, totals.at(-1)! - totals[0]!) : 0;
  const total = unit === "points" ? (s?.totalPoints ?? 0) : (s?.totalItems ?? 0);
  const done = unit === "points" ? (s?.donePoints ?? 0) : (s?.doneItems ?? 0);
  const daysLeft = today && sprint.status === "active" ? Math.max(0, daysBetween(today, sprint.endDate)) : null;
  const next = list.filter((x) => x.status === "upcoming" && x.id !== sprint.id);
  const showTasks = () => {
    setFilter({ ...EMPTY_FILTER, sprintIds: [sprint.id] });
    navigate("/tasks");
  };

  return (
    <div className="max-w-[880px]">
      <div className="flex items-center gap-3">
        <SprintSwitcher sprints={list} current={sprint} onPick={setChosen} onNew={() => setCreating(true)} />
        <span className="text-[13px] text-text-muted">
          {formatDateRange(sprint.startDate, sprint.endDate)}
          {daysLeft !== null && ` · ${t("sprints.daysLeft", { days: daysLeft })}`}
          {sprint.status !== "active" && ` · ${t(`sprintStatus.${sprint.status}`)}`}
        </span>
        <span className="flex-1" />
        {sprint.status === "active" && (
          <Button variant="primary" onClick={() => setCompleting(true)}>
            {t("sprints.complete")}
          </Button>
        )}
        {sprint.status === "upcoming" && (
          <>
            <Button variant="ghost" onClick={() => act((a) => a.deleteSprint(sprint.id)).then(() => setChosen(null))}>
              {t("common.delete")}
            </Button>
            <Button variant="primary" disabled={list.some((x) => x.status === "active")} title={list.some((x) => x.status === "active") ? t("sprints.oneActive") : undefined} onClick={() => act((a) => a.startSprint(sprint.id))}>
              {t("sprints.start")}
            </Button>
          </>
        )}
      </div>
      <div className="mt-2 text-[13px] text-text-secondary">
        <InlineEdit label={t("sprints.goal")} value={sprint.goal ?? ""} placeholder={t("sprints.addGoal")} onSave={(v) => act((a) => a.updateSprint(sprint.id, { field: "goal", value: v || null }))} />
      </div>

      <div className="mt-9 grid grid-cols-3 gap-8">
        <Num value={total - done} label={t(`sprints.left.${unit}`)} />
        <Num value={done} label={t(`sprints.done.${unit}`)} />
        <div>
          <Num value={total} label={t("sprints.scope")} />
          {added > 0 && <div className="text-[13px] text-text-muted">{t("sprints.addedMidSprint", { count: added })}</div>}
        </div>
      </div>

      <div className="mt-8 flex justify-end">
        <Segmented
          label={t("sprints.unit")}
          value={unit}
          onChange={setUnit}
          options={[
            { value: "points", label: t("sprints.unit.points") },
            { value: "items", label: t("sprints.unit.items") },
          ]}
        />
      </div>
      <div className="mt-2">
        <Burndown days={days} height={260} today={today} />
      </div>

      {s && s.perMember.length > 0 && (
        <section className="mt-8">
          <h2 className="m-0 mb-3 text-sm font-semibold">{t("sprints.byPerson")}</h2>
          <ul className="m-0 list-none p-0">
            {s.perMember.map((m) => (
              <li key={m.memberId ?? "none"} aria-label={m.name || t("common.unassigned")} className="flex items-center gap-3 py-2 text-[13px]">
                <Avatar name={m.name || null} />
                <span className="w-32 truncate">{m.name || t("common.unassigned")}</span>
                <span className="relative h-0.5 flex-1 rounded bg-hover" aria-hidden>
                  <span className="absolute top-0 left-0 h-0.5 rounded bg-accent" style={{ width: `${m.totalPoints ? (m.donePoints / m.totalPoints) * 100 : 0}%` }} />
                </span>
                <span className="w-14 text-right text-text-muted tabular-nums">
                  {m.donePoints}/{m.totalPoints}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      <button type="button" onClick={showTasks} className="mt-4 text-[13px] text-text-muted hover:text-text">
        {t("sprints.viewTasks", { count: s?.totalItems ?? 0 })}
      </button>

      {creating && <NewSprintDialog sprints={list} onClose={() => setCreating(false)} onCreated={(x) => setChosen(x.id)} />}
      {completing && <CompleteDialog sprint={sprint} unfinished={(s?.totalItems ?? 0) - (s?.doneItems ?? 0)} hasNext={next.length > 0} onClose={() => setCompleting(false)} />}
    </div>
  );
}
