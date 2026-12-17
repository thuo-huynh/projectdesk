// The Timeline (SPEC 4.6): task list on the left, day grid on the right. Drag a bar to move it,
// drag an edge to resize, drag the dot at a bar's end onto another bar to add a dependency.
// Moving pushes successors (in the core) and offers Undo.
import { useEffect, useMemo, useRef, useState } from "react";

import { useDependencies } from "../../app/data";
import { useApi } from "../../app/Providers";
import { useAction, useToday, useWorkspace } from "../../app/workspace";
import { Button, Diamond, Segmented } from "../../components/ui";
import { t } from "../../i18n";
import type { WorkItem } from "../../lib/api";
import { addDays, dayOfMonth, daysBetween, formatDate, formatMonth, isWeekend, mondayOf } from "../../lib/dates";

type Zoom = "day" | "week" | "month" | "quarter";
const DAY_WIDTH: Record<Zoom, number> = { day: 28, week: 14, month: 5, quarter: 2 };
const ZOOMS: Zoom[] = ["day", "week", "month", "quarter"];
const ROW = 32;
const LEFT = 300;

interface Drag {
  item: WorkItem;
  mode: "move" | "start" | "end" | "link";
  x0: number;
  y0: number;
  dx: number;
  dy: number;
}

/** The period a work item's bar covers: actual when started, planned otherwise. */
function span(item: WorkItem, today: string): { start: string; end: string } | null {
  if (item.actualStart && item.kind !== "milestone") return { start: item.actualStart, end: item.actualEnd ?? (today > item.actualStart ? today : item.actualStart) };
  const start = item.plannedStart ?? item.plannedEnd;
  const end = item.plannedEnd ?? item.plannedStart;
  return start && end ? { start, end } : null;
}

export function TimelineView({ items }: { items: WorkItem[] }) {
  const api = useApi();
  const act = useAction();
  const today = useToday() ?? new Date().toISOString().slice(0, 10);
  const { openItem, pushUndo, notify } = useWorkspace();
  const deps = useDependencies().data ?? [];
  const [zoom, setZoom] = useState<Zoom>("day");
  const [drag, setDrag] = useState<Drag | null>(null);
  const chart = useRef<HTMLDivElement>(null);
  const dw = DAY_WIDTH[zoom];
  // Ctrl + mouse wheel (or a trackpad pinch) zooms the chart instead of the whole page.
  useEffect(() => {
    const node = chart.current;
    if (!node) return;
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      setZoom((z) => ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, ZOOMS.indexOf(z) + (e.deltaY > 0 ? 1 : -1)))]!);
    };
    node.addEventListener("wheel", onWheel, { passive: false });
    return () => node.removeEventListener("wheel", onWheel);
  }, []);

  const { rows, unscheduled, parents } = useMemo(() => {
    const byId = new Map(items.map((i) => [i.id, i]));
    const childrenOf = new Map<string, WorkItem[]>();
    for (const i of items) if (i.parentId && byId.has(i.parentId)) childrenOf.set(i.parentId, [...(childrenOf.get(i.parentId) ?? []), i]);
    const ordered: { item: WorkItem; depth: number }[] = [];
    const walk = (i: WorkItem, depth: number) => {
      ordered.push({ item: i, depth });
      (childrenOf.get(i.id) ?? []).sort((a, b) => (a.plannedStart ?? a.plannedEnd ?? "9").localeCompare(b.plannedStart ?? b.plannedEnd ?? "9")).forEach((c) => walk(c, depth + 1));
    };
    items
      .filter((i) => !i.parentId || !byId.has(i.parentId))
      .sort((a, b) => (a.plannedStart ?? a.plannedEnd ?? "9").localeCompare(b.plannedStart ?? b.plannedEnd ?? "9") || a.seq - b.seq)
      .forEach((i) => walk(i, 0));
    const isScheduled = (i: WorkItem) => !!(i.plannedStart || i.plannedEnd || i.actualStart) || childrenOf.has(i.id);
    return { rows: ordered.filter((r) => isScheduled(r.item)), unscheduled: ordered.filter((r) => !isScheduled(r.item)).map((r) => r.item), parents: childrenOf };
  }, [items]);

  /** A parent's bar spans its children (computed, not draggable). */
  const parentSpan = (item: WorkItem): { start: string; end: string } | null => {
    const kids = parents.get(item.id) ?? [];
    const spans = kids.map((k) => (parents.has(k.id) ? parentSpan(k) : span(k, today))).filter(Boolean) as { start: string; end: string }[];
    const own = span(item, today);
    if (own) spans.push(own);
    if (!spans.length) return null;
    return { start: spans.map((s) => s.start).sort()[0]!, end: spans.map((s) => s.end).sort().at(-1)! };
  };

  const dates = rows.flatMap((r) => [r.item.plannedStart, r.item.plannedEnd, r.item.actualStart, r.item.actualEnd]).filter(Boolean) as string[];
  const first = mondayOf(addDays([...dates, today].sort()[0]!, -3));
  const last = addDays([...dates, today].sort().at(-1)!, 14);
  const days = daysBetween(first, last) + 1;
  const x = (iso: string) => daysBetween(first, iso) * dw;
  const dayAt = (px: number) => addDays(first, Math.floor(px / dw));
  const rowIndex = new Map(rows.map((r, n) => [r.item.id, n]));

  const startDrag = (e: React.PointerEvent, item: WorkItem, mode: Drag["mode"]) => {
    e.stopPropagation();
    (e.target as Element).setPointerCapture?.(e.pointerId);
    setDrag({ item, mode, x0: e.clientX, y0: e.clientY, dx: 0, dy: 0 });
  };

  const finish = async (e: React.PointerEvent) => {
    if (!drag) return;
    const d = drag;
    setDrag(null);
    const days = Math.round(d.dx / dw);
    if (d.mode === "link") {
      const rect = chart.current?.getBoundingClientRect();
      const row = rect ? Math.floor((e.clientY - rect.top - ROW) / ROW) : -1;
      const target = rows[row]?.item;
      if (target && target.id !== d.item.id) await act((a) => a.addDependency(d.item.id, target.id, 0));
      return;
    }
    if (days === 0) {
      if (Math.abs(d.dx) < 3 && Math.abs(d.dy) < 3) openItem(d.item.id);
      return;
    }
    const i = d.item;
    const start = d.mode === "end" ? i.plannedStart : i.plannedStart && addDays(i.plannedStart, days);
    const end = d.mode === "start" ? i.plannedEnd : i.plannedEnd && addDays(i.plannedEnd, days);
    if (start && end && end < start) return notify(t("timeline.endBeforeStart"), true);
    const shifts = await act((a) => a.moveWorkItem(i.id, start ?? null, end ?? null));
    if (shifts?.length) {
      const pushed = shifts.length - 1;
      const started = !!i.actualStart && i.kind !== "milestone";
      const message = started
        ? pushed > 0 ? t("timeline.movedPlanWithSuccessors", { key: i.key, count: pushed }) : t("timeline.movedPlan", { key: i.key })
        : pushed > 0 ? t("timeline.movedWithSuccessors", { key: i.key, count: pushed }) : t("timeline.moved", { key: i.key });
      pushUndo(message, () => api.undoShifts(shifts));
    }
  };

  const dropUnscheduled = async (e: React.DragEvent) => {
    e.preventDefault();
    const id = e.dataTransfer.getData("text/plain");
    const item = unscheduled.find((i) => i.id === id);
    const rect = chart.current?.getBoundingClientRect();
    if (!item || !rect) return;
    const start = dayAt(e.clientX - rect.left - LEFT + (chart.current?.scrollLeft ?? 0));
    const length = Math.max(1, Math.ceil((item.estimateHours ?? 8) / 8));
    const shifts = await act((a) => (item.kind === "milestone" ? a.moveWorkItem(item.id, null, start) : a.moveWorkItem(item.id, start, addDays(start, length - 1))));
    if (shifts) pushUndo(t("timeline.scheduled", { key: item.key }), () => api.undoShifts(shifts));
  };

  const exportImage = async (format: "png" | "pdf") => {
    if (!chart.current) return;
    const path = await api.pickSavePath(`timeline.${format}`, [format]);
    if (!path) return;
    const { toPng } = await import("html-to-image");
    const node = chart.current;
    const dataUrl = await toPng(node, { width: node.scrollWidth, height: node.scrollHeight, backgroundColor: getComputedStyle(document.body).backgroundColor, style: { overflow: "visible" } });
    let bytes: Uint8Array;
    if (format === "png") {
      bytes = Uint8Array.from(atob(dataUrl.split(",")[1]!), (c) => c.charCodeAt(0));
    } else {
      const { jsPDF } = await import("jspdf");
      const pdf = new jsPDF({ orientation: "landscape", unit: "mm", format: "a3" });
      const w = pdf.internal.pageSize.getWidth() - 20;
      const h = Math.min(pdf.internal.pageSize.getHeight() - 20, (w * node.scrollHeight) / node.scrollWidth);
      pdf.addImage(dataUrl, "PNG", 10, 10, w, h);
      bytes = new Uint8Array(pdf.output("arraybuffer"));
    }
    if (await act(async (a) => (await a.writeFile(path, bytes), true))) notify(t("timeline.exported"));
  };

  const offset = (item: WorkItem) => (drag && drag.item.id === item.id && drag.mode !== "link" ? Math.round(drag.dx / dw) * dw : 0);

  const header = [];
  for (let n = 0; n < days; n++) {
    const day = addDays(first, n);
    const showLabel = zoom === "day" || (zoom === "week" && n % 7 === 0) || ((zoom === "month" || zoom === "quarter") && dayOfMonth(day) === 1);
    if (showLabel)
      header.push(
        <span key={day} className="absolute top-0 text-[11px] whitespace-nowrap text-text-muted" style={{ left: n * dw + 2 }}>
          {zoom === "day" ? dayOfMonth(day) : zoom === "week" ? formatDate(day) : formatMonth(day)}
        </span>,
      );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="mb-2 flex items-center gap-2">
        <Segmented
          label={t("timeline.zoom")}
          value={zoom}
          onChange={setZoom}
          options={(["day", "week", "month", "quarter"] as Zoom[]).map((z) => ({ value: z, label: t(`timeline.${z}`) }))}
        />
        <span className="flex-1" />
        <Button onClick={() => exportImage("png")}>{t("timeline.exportPng")}</Button>
        <Button onClick={() => exportImage("pdf")}>{t("timeline.exportPdf")}</Button>
      </div>
      <div
        ref={chart}
        role="grid"
        aria-label={t("timeline.label")}
        className="relative min-h-0 flex-1 overflow-auto bg-bg"
        onPointerMove={(e) => drag && setDrag({ ...drag, dx: e.clientX - drag.x0, dy: e.clientY - drag.y0 })}
        onPointerUp={finish}
        onDragOver={(e) => e.preventDefault()}
        onDrop={dropUnscheduled}
      >
        <div className="relative" style={{ width: LEFT + days * dw, height: ROW * (rows.length + 1) }}>
          {/* weekends and today */}
          <div className="absolute top-0 bottom-0" style={{ left: LEFT }}>
            {zoom !== "quarter" &&
              Array.from({ length: days }, (_, n) => addDays(first, n))
                .filter(isWeekend)
                .map((d) => <div key={d} className="absolute top-0 bottom-0 bg-bg-subtle" style={{ left: x(d), width: dw }} />)}
            <div aria-label={t("timeline.today")} className="absolute top-0 bottom-0 w-px bg-accent" style={{ left: x(today) + dw / 2 }} />
          </div>
          <div className="sticky top-0 z-20 flex h-8 border-b border-border bg-bg">
            <div className="sticky left-0 z-10 flex shrink-0 items-center bg-bg px-2 text-xs text-text-muted" style={{ width: LEFT }}>
              {t("column.title")}
            </div>
            <div className="relative flex-1">{header}</div>
          </div>
          {rows.map(({ item, depth }, n) => {
            const top = ROW * (n + 1);
            const isParent = parents.has(item.id);
            const s = isParent ? parentSpan(item) : span(item, today);
            const dx = offset(item);
            const started = !!item.actualStart && item.kind !== "milestone";
            const dragging = !!drag && drag.item.id === item.id && drag.mode !== "link";
            const late = started && item.plannedEnd && s && s.end > item.plannedEnd ? item.plannedEnd : null;
            return (
              <div key={item.id} role="row" aria-label={`${item.key} ${item.title}`} className="absolute right-0 left-0 border-b border-border/60" style={{ top, height: ROW }}>
                <button
                  type="button"
                  onClick={() => openItem(item.id)}
                  className="sticky left-0 z-10 flex h-full items-center gap-2 bg-bg text-left text-[13px] hover:bg-hover"
                  style={{ width: LEFT, paddingLeft: 8 + depth * 16 }}
                >
                  <span className="w-14 shrink-0 text-xs text-text-muted">{item.key}</span>
                  <span className={`truncate ${isParent ? "font-semibold" : ""}`}>{item.title}</span>
                </button>
                {s && (
                  <div className="absolute top-0 bottom-0" style={{ left: LEFT }}>
                    {item.kind === "milestone" ? (
                      <span
                        role="img"
                        aria-label={t("timeline.milestoneOn", { key: item.key, date: formatDate(s.end) })}
                        onPointerDown={(e) => startDrag(e, item, "move")}
                        title={t("timeline.milestoneHint", { title: item.title, date: formatDate(s.end) })}
                        className="absolute top-[11px] cursor-grab active:cursor-grabbing"
                        style={{ left: x(s.end) + dw / 2 - 5 + dx }}
                      >
                        <Diamond />
                      </span>
                    ) : isParent ? (
                      <div aria-label={t("timeline.spans", { key: item.key })} className="absolute top-[14px] h-1 rounded bg-text-secondary" style={{ left: x(s.start), width: (daysBetween(s.start, s.end) + 1) * dw }} />
                    ) : (
                      <>
                        {started && item.plannedStart && item.plannedEnd && (item.plannedStart !== s.start || item.plannedEnd !== s.end) && (
                          <div className="absolute top-[25px] h-0.5 rounded bg-border-strong" style={{ left: x(item.plannedStart), width: (daysBetween(item.plannedStart, item.plannedEnd) + 1) * dw }} />
                        )}
                        {/* A started task's bar is its actual period, which a drag never changes: an outline shows where the plan goes. */}
                        {started && dragging && item.plannedStart && item.plannedEnd && (
                          <div
                            aria-label={t("timeline.newPlan", { key: item.key })}
                            className="pointer-events-none absolute top-[6px] h-5 rounded border border-dashed border-accent"
                            style={{
                              left: x(item.plannedStart) + (drag.mode === "end" ? 0 : dx),
                              width: Math.max(dw, (daysBetween(item.plannedStart, item.plannedEnd) + 1) * dw + (drag.mode === "end" ? dx : drag.mode === "start" ? -dx : 0)),
                            }}
                          />
                        )}
                        <div
                          aria-label={t("timeline.bar", { key: item.key, start: formatDate(s.start), end: formatDate(s.end) })}
                          onPointerDown={(e) => startDrag(e, item, "move")}
                          title={started ? t("timeline.startedHint", { title: item.title }) : t("timeline.barHint", { title: item.title })}
                          className={`group absolute top-[8px] h-4 cursor-grab rounded active:cursor-grabbing ${started ? "bg-accent" : "bg-accent-soft"}`}
                          style={
                            started
                              ? { left: x(s.start), width: Math.max(dw, (daysBetween(s.start, s.end) + 1) * dw) }
                              : {
                                  left: x(s.start) + (dragging && drag.mode === "end" ? 0 : dx),
                                  width: Math.max(dw, (daysBetween(s.start, s.end) + 1) * dw + (dragging ? (drag.mode === "end" ? dx : drag.mode === "start" ? -dx : 0) : 0)),
                                }
                          }
                        >
                          {late && <div className="absolute top-0 right-0 bottom-0 rounded-r bg-danger/70" style={{ width: daysBetween(late, s.end) * dw }} />}
                          <span aria-hidden title={t("timeline.edgeHint")} onPointerDown={(e) => startDrag(e, item, "start")} className="absolute top-0.5 bottom-0.5 left-0 w-1.5 cursor-ew-resize rounded-sm bg-text-secondary opacity-0 group-hover:opacity-60" />
                          <span aria-hidden title={t("timeline.edgeHint")} onPointerDown={(e) => startDrag(e, item, "end")} className="absolute top-0.5 bottom-0.5 right-0 w-1.5 cursor-ew-resize rounded-sm bg-text-secondary opacity-0 group-hover:opacity-60" />
                          <span
                            role="button"
                            aria-label={t("timeline.link", { key: item.key })}
                            onPointerDown={(e) => startDrag(e, item, "link")}
                            title={t("timeline.linkHint")}
                            className="absolute top-1 -right-3 size-2 cursor-crosshair rounded-full border border-accent bg-bg"
                          />
                        </div>
                      </>
                    )}
                  </div>
                )}
              </div>
            );
          })}
          {/* elbow connectors: predecessor's end → successor's start */}
          <svg className="pointer-events-none absolute top-0" style={{ left: LEFT }} width={days * dw} height={ROW * (rows.length + 1)} aria-hidden>
            {deps.map((d) => {
              const a = rowIndex.get(d.predecessorId);
              const b = rowIndex.get(d.successorId);
              if (a === undefined || b === undefined) return null;
              const pa = span(rows[a]!.item, today);
              const pb = span(rows[b]!.item, today);
              if (!pa || !pb) return null;
              const x1 = x(pa.end) + dw;
              const y1 = ROW * (a + 1) + ROW / 2;
              const x2 = x(pb.start);
              const y2 = ROW * (b + 1) + ROW / 2;
              const mid = Math.max(x1 + 6, Math.min(x2 - 6, x1 + 6));
              return <path key={d.id} d={`M${x1},${y1} H${mid} V${y2} H${x2}`} fill="none" stroke="var(--text-muted)" strokeWidth="1" markerEnd="url(#arrow)" />;
            })}
            {drag?.mode === "link" && (() => {
              const n = rowIndex.get(drag.item.id);
              const s = span(drag.item, today);
              if (n === undefined || !s) return null;
              const x1 = x(s.end) + dw;
              const y1 = ROW * (n + 1) + ROW / 2;
              return <line x1={x1} y1={y1} x2={x1 + drag.dx} y2={y1 + drag.dy} stroke="var(--accent)" strokeDasharray="3 2" />;
            })()}
            <defs>
              <marker id="arrow" viewBox="0 0 6 6" refX="6" refY="3" markerWidth="6" markerHeight="6" orient="auto">
                <path d="M0,0 L6,3 L0,6 Z" fill="var(--text-muted)" />
              </marker>
            </defs>
          </svg>
        </div>
      </div>
      {unscheduled.length > 0 && (
        <section aria-label={t("timeline.unscheduled")} className="mt-3 max-h-40 overflow-auto">
          <h3 className="m-0 mb-1 text-xs font-semibold text-text-muted">{t("timeline.unscheduledHint", { count: unscheduled.length })}</h3>
          <div className="flex flex-wrap gap-2">
            {unscheduled.map((i) => (
              <span
                key={i.id}
                draggable
                onDragStart={(e) => e.dataTransfer.setData("text/plain", i.id)}
                onClick={() => openItem(i.id)}
                className="cursor-grab rounded-md border border-border px-2 py-1 text-[13px] hover:bg-hover"
              >
                <span className="mr-1 text-xs text-text-muted">{i.key}</span>
                {i.title}
              </span>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
