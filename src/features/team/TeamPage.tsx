// Team planner (SPEC 4.8): one row per member, two weeks of days across. Drag a card sideways to
// move its dates (successors are pushed), onto another row to reassign it. Load is this week's
// estimated hours against capacity: amber above 80%, red above 100%.
import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";

import { useMembers, useWorkItems } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useProjectId, useToday, useWorkspace } from "../../app/workspace";
import { PageTitle } from "../../components/PageTitle";
import { Avatar, Button, Diamond } from "../../components/ui";
import { t } from "../../i18n";
import type { WorkItem } from "../../lib/api";
import { addDays, daysBetween, formatDate, formatDateRange, isWeekend, mondayOf, weekdayShort } from "../../lib/dates";

const DAYS = 14;
const NAME = 200;
const LANE = 36;
const UNASSIGNED = "none";

export function loadClass(percent: number): string {
  if (percent > 100) return "text-danger";
  if (percent > 80) return "text-warning";
  return "text-text-muted";
}

interface Drag {
  item: WorkItem;
  x0: number;
  dx: number;
  memberId: string;
}

/** Puts overlapping cards in separate lanes so none hides another. */
function lanes(items: { item: WorkItem; start: string; end: string }[]) {
  const ends: string[] = [];
  return items.map((c) => {
    let lane = ends.findIndex((end) => end < c.start);
    if (lane < 0) lane = ends.length;
    ends[lane] = c.end;
    return { ...c, lane };
  });
}

export function TeamPage() {
  const api = useApi();
  const act = useAction();
  const projectId = useProjectId();
  const today = useToday();
  const { openItem, pushUndo } = useWorkspace();
  const members = (useMembers().data ?? []).filter((m) => m.active);
  const items = useWorkItems().data ?? [];
  const [offset, setOffset] = useState(0);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [showUnassigned, setShowUnassigned] = useState(false);
  const grid = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);

  const start = today ? addDays(mondayOf(today), offset * 7) : null;
  const load = useQuery({
    queryKey: ["load", projectId, start],
    queryFn: () => api.getMemberLoad(projectId!, start!),
    enabled: !!projectId && !!start,
  });
  const dw = Math.max(48, ((width || 1120) - NAME) / DAYS);

  const open = items.filter((i) => i.kind !== "epic" && i.stateGroup !== "cancelled");
  const unassigned = open.filter((i) => !i.assigneeId && i.stateGroup !== "completed");

  if (!start) return <p className="text-sm text-text-muted">{t("overview.loading")}</p>;
  const end = addDays(start, DAYS - 1);
  const days = Array.from({ length: DAYS }, (_, n) => addDays(start, n));
  const x = (iso: string) => Math.max(0, Math.min(DAYS, daysBetween(start, iso))) * dw;

  const cardsOf = (memberId: string) =>
    lanes(
      open
        .filter((i) => (i.assigneeId ?? UNASSIGNED) === memberId)
        .map((i) => ({ item: i, start: i.plannedStart ?? i.plannedEnd, end: i.plannedEnd ?? i.plannedStart }))
        .filter((c): c is { item: WorkItem; start: string; end: string } => !!c.start && !!c.end && c.start <= end && c.end >= start)
        .sort((a, b) => a.start.localeCompare(b.start) || a.item.seq - b.item.seq),
    );

  const finish = async () => {
    if (!drag) return;
    const d = drag;
    setDrag(null);
    const shift = Math.round(d.dx / dw);
    const i = d.item;
    const target = d.memberId === UNASSIGNED ? null : d.memberId;
    if (shift === 0 && target === i.assigneeId) {
      if (Math.abs(d.dx) < 3) openItem(i.id);
      return;
    }
    if (target !== i.assigneeId) {
      const done = await act((a) => a.updateWorkItem(i.id, { field: "assignee", value: target }));
      if (done) {
        const who = members.find((m) => m.id === target)?.name ?? t("common.unassigned");
        pushUndo(t("team.reassigned", { key: i.key, name: who }), () => api.updateWorkItem(i.id, { field: "assignee", value: i.assigneeId }));
      }
    }
    if (shift !== 0) {
      const shifts = await act((a) => a.moveWorkItem(i.id, i.plannedStart && addDays(i.plannedStart, shift), i.plannedEnd && addDays(i.plannedEnd, shift)));
      if (shifts?.length) pushUndo(t("timeline.moved", { key: i.key }), () => api.undoShifts(shifts));
    }
  };

  /** Dropping a card from the Unassigned list assigns it, and gives it dates if it has none. */
  const dropUnassigned = async (e: React.DragEvent, memberId: string) => {
    e.preventDefault();
    const item = unassigned.find((i) => i.id === e.dataTransfer.getData("text/plain"));
    if (!item || memberId === UNASSIGNED) return;
    const done = await act((a) => a.updateWorkItem(item.id, { field: "assignee", value: memberId }));
    if (!done) return;
    const who = members.find((m) => m.id === memberId)?.name ?? "";
    let shifts: Awaited<ReturnType<typeof api.moveWorkItem>> | undefined;
    if (!item.plannedEnd) {
      const rect = grid.current?.getBoundingClientRect();
      const day = rect ? addDays(start, Math.max(0, Math.floor((e.clientX - rect.left - NAME) / dw))) : start;
      const length = Math.max(1, Math.ceil((item.estimateHours ?? 8) / 8));
      shifts = await act((a) => a.moveWorkItem(item.id, item.kind === "milestone" ? null : day, item.kind === "milestone" ? day : addDays(day, length - 1)));
    }
    pushUndo(t("team.reassigned", { key: item.key, name: who }), async () => {
      await api.updateWorkItem(item.id, { field: "assignee", value: null });
      if (shifts?.length) await api.undoShifts(shifts);
    });
  };

  // Scheduled work with nobody on it gets its own row, so it can be dragged onto a member.
  const rows = [
    ...members.map((m) => ({ id: m.id, name: m.name, role: m.role })),
    ...(cardsOf(UNASSIGNED).length > 0 ? [{ id: UNASSIGNED, name: "", role: null }] : []),
  ];

  return (
    <div className="flex h-full min-w-0 flex-col">
      <div className="flex items-center gap-3">
        <PageTitle>{t("team.title")}</PageTitle>
        <span className="text-[13px] text-text-muted">{formatDateRange(start, end)}</span>
        <span className="flex-1" />
        <Button aria-label={t("team.previous")} onClick={() => setOffset(offset - 1)}>
          ‹
        </Button>
        <Button aria-label={t("team.next")} onClick={() => setOffset(offset + 1)}>
          ›
        </Button>
        <div className="relative">
          <Button aria-expanded={showUnassigned} onClick={() => setShowUnassigned(!showUnassigned)}>
            {t("team.unassigned")} <span className="text-text-muted">{unassigned.length}</span>
          </Button>
          {showUnassigned && (
            <div role="list" aria-label={t("team.unassigned")} className="absolute top-9 right-0 z-40 max-h-80 w-72 overflow-auto rounded-md border border-border bg-bg p-1 shadow-lg">
              {unassigned.length === 0 && <p className="m-0 px-2 py-1.5 text-[13px] text-text-muted">{t("team.noneUnassigned")}</p>}
              {unassigned.map((i) => (
                <div
                  key={i.id}
                  role="listitem"
                  draggable
                  onDragStart={(e) => e.dataTransfer.setData("text/plain", i.id)}
                  onClick={() => openItem(i.id)}
                  className="flex cursor-grab items-center gap-2 rounded px-2 py-1.5 text-[13px] hover:bg-hover"
                >
                  <span className="w-14 shrink-0 text-xs text-text-muted">{i.key}</span>
                  <span className="truncate">{i.title}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      <div
        ref={(el) => {
          grid.current = el;
          if (el && el.clientWidth && el.clientWidth !== width) setWidth(el.clientWidth);
        }}
        role="grid"
        aria-label={t("team.label")}
        className="relative mt-6 min-h-0 flex-1 overflow-auto select-none"
        onPointerMove={(e) => {
          if (!drag) return;
          const row = (e.target as HTMLElement).closest<HTMLElement>("[data-member]");
          setDrag({ ...drag, dx: e.clientX - drag.x0, memberId: row?.dataset.member ?? drag.memberId });
        }}
        onPointerUp={finish}
        onPointerLeave={() => drag && setDrag(null)}
      >
        <div role="row" className="flex h-8 border-b border-border text-xs text-text-muted">
          <span className="shrink-0" style={{ width: NAME }} />
          {days.map((d) => (
            <span key={d} role="columnheader" className={`shrink-0 px-1 ${d === today ? "font-semibold text-accent" : ""}`} style={{ width: dw }}>
              {weekdayShort(d)} {formatDate(d).split(" ")[1]}
            </span>
          ))}
        </div>
        {rows.map((row) => {
          const cards = cardsOf(row.id);
          const laneCount = Math.max(1, ...cards.map((c) => c.lane + 1));
          const memberLoad = load.data?.find((l) => l.memberId === row.id);
          const target = drag?.memberId === row.id && drag.item.assigneeId !== (row.id === UNASSIGNED ? null : row.id);
          return (
            <div
              key={row.id}
              role="row"
              data-member={row.id}
              aria-label={row.name || t("common.unassigned")}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => dropUnassigned(e, row.id)}
              className={`relative flex border-b border-border ${target ? "bg-hover" : ""}`}
              style={{ height: laneCount * LANE + 12 }}
            >
              <div role="rowheader" className="flex shrink-0 items-center gap-3 pr-3" style={{ width: NAME }}>
                {row.id !== UNASSIGNED && <Avatar name={row.name} size={24} />}
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px]">{row.name || t("common.unassigned")}</span>
                  {row.role && <span className="block truncate text-xs text-text-muted">{row.role}</span>}
                </span>
                {memberLoad && (
                  <span title={t("team.loadHint", { hours: memberLoad.hours, capacity: memberLoad.capacity })} className={`text-[13px] tabular-nums ${loadClass(memberLoad.percent)}`}>
                    {t("team.load", { percent: memberLoad.percent })}
                  </span>
                )}
              </div>
              <div className="relative flex-1">
                {days.map((d, n) => (isWeekend(d) ? <div key={d} aria-hidden className="absolute top-0 bottom-0 bg-bg-subtle" style={{ left: n * dw, width: dw }} /> : null))}
                {today && today >= start && today <= end && <div aria-hidden className="absolute top-0 bottom-0 w-px bg-accent" style={{ left: x(today) + 2 }} />}
                {cards.map(({ item, start: s, end: e, lane }) => {
                  const dx = drag?.item.id === item.id ? Math.round(drag.dx / dw) * dw : 0;
                  const top = 6 + lane * LANE;
                  const begin: React.PointerEventHandler = (ev) => {
                    ev.preventDefault();
                    setDrag({ item, x0: ev.clientX, dx: 0, memberId: row.id });
                  };
                  if (item.kind === "milestone")
                    return (
                      <span key={item.id} role="button" tabIndex={0} aria-label={t("timeline.milestoneOn", { key: item.key, date: formatDate(e) })} onPointerDown={begin} onKeyDown={(k) => k.key === "Enter" && openItem(item.id)} title={t("timeline.milestoneHint", { title: item.title, date: formatDate(e) })} className="absolute flex cursor-grab items-center gap-1.5 active:cursor-grabbing" style={{ left: x(e) + dw / 2 - 5 + dx, top: top + 6 }}>
                        <Diamond />
                        <span className="max-w-28 truncate text-xs text-text-secondary">{item.title}</span>
                      </span>
                    );
                  const left = x(s < start ? start : s);
                  const right = x(addDays(e > end ? end : e, 1));
                  return (
                    <div
                      key={item.id}
                      role="button"
                      tabIndex={0}
                      aria-label={t("team.card", { key: item.key, title: item.title })}
                      onPointerDown={begin}
                      onKeyDown={(k) => k.key === "Enter" && openItem(item.id)}
                      title={t("team.cardHint", { title: item.title })}
                      className={`absolute flex h-7 cursor-grab items-center active:cursor-grabbing truncate rounded-md px-2.5 text-[13px] ${item.stateGroup === "completed" ? "bg-hover text-text-muted" : "bg-accent-soft text-text"} ${item.health === "overdue" ? "text-danger" : ""}`}
                      style={{ left: left + 2 + dx, width: Math.max(dw - 4, right - left - 4), top }}
                    >
                      <span className="truncate">{item.title}</span>
                    </div>
                  );
                })}
              </div>
            </div>
          );
        })}
        {members.length === 0 && <p className="py-6 text-sm text-text-muted">{t("team.noMembers")}</p>}
      </div>
    </div>
  );
}
