// Excel sync (SPEC 6): the linked workbook, a preview of what sync will do in each direction,
// conflicts to resolve (Keep app / Keep Excel), skipped rows and proposed deletes, then Apply.
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

import { useApi } from "../../app/Providers";
import { useAction, useProjectId, useWorkspace } from "../../app/workspace";
import { PageTitle } from "../../components/PageTitle";
import { Button, inputClass } from "../../components/ui";
import { t } from "../../i18n";
import type { Conflict, FieldChange, Resolution, SyncField, SyncPlan } from "../../lib/api";
import { formatLongDate, formatTimestamp } from "../../lib/dates";
import { keepExcel } from "../../lib/sync";
import { FIELDS } from "./ImportWizard";

const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** A synced value as the PM reads it: dates formatted, empty as a dash. */
function show(value: string | null): string {
  if (value === null || value === "") return "—";
  return ISO_DATE.test(value) ? formatLongDate(value) : value;
}

function fieldLabel(field: SyncField): string {
  return t(`syncField.${field}`);
}

function ChangeList({ title, changes }: { title: string; changes: FieldChange[] }) {
  if (!changes.length) return null;
  return (
    <div className="mt-3">
      <h3 className="m-0 mb-1 text-xs font-semibold text-text-muted">{title}</h3>
      <ul className="m-0 list-none p-0">
        {changes.map((c) => (
          <li key={`${c.key}:${c.field}`} className="py-0.5 text-[13px]">
            <span className="text-xs text-text-muted">{c.key}</span> {c.title} · {fieldLabel(c.field)}: <span className="text-text-muted">{show(c.from)}</span> → {show(c.to)}
          </li>
        ))}
      </ul>
    </div>
  );
}

function Choice({ label, value, picked, onPick }: { label: string; value: string | null; picked: boolean; onPick: () => void }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={picked}
      aria-label={`${label}: ${show(value)}`}
      onClick={onPick}
      className={`w-[150px] rounded-lg border px-3 py-2 text-left ${picked ? "border-2 border-text" : "border-border-strong"}`}
    >
      <span className="block text-xs text-text-muted">{label}</span>
      <span className="block truncate text-[13px]">{show(value)}</span>
    </button>
  );
}

function ConflictRow({ conflict, choice, onChoose }: { conflict: Conflict; choice: Resolution | undefined; onChoose: (r: Resolution) => void }) {
  return (
    <div role="radiogroup" aria-label={`${conflict.title} · ${fieldLabel(conflict.field)}`} className="flex items-center gap-2 border-b border-border py-3">
      <div className="min-w-0 flex-1">
        <div className="truncate text-[13px]">{conflict.title}</div>
        <div className="text-xs text-text-muted">
          {conflict.key} · {fieldLabel(conflict.field)}
        </div>
      </div>
      <Choice label={t("sync.app")} value={conflict.app} picked={choice === "keepApp"} onPick={() => onChoose("keepApp")} />
      <Choice label={t("sync.excel")} value={conflict.excel} picked={choice === "keepExcel"} onPick={() => onChoose("keepExcel")} />
    </div>
  );
}

function Preview({ plan, onApplied }: { plan: SyncPlan; onApplied: (plan: SyncPlan) => void }) {
  const projectId = useProjectId();
  const act = useAction();
  const [details, setDetails] = useState(false);
  // Excel wins a conflict by default (members update the file); the PM can pick the app instead.
  const [choices, setChoices] = useState<Record<string, Resolution>>(() => keepExcel(plan));
  const [deletes, setDeletes] = useState<string[]>([]);
  const toApp = plan.toApp.length + plan.createdInApp.length;
  const toExcel = plan.toExcel.length + plan.addedToExcel.length + plan.removedFromExcel.length;
  const unresolved = plan.conflicts.filter((c) => !choices[c.id]).length;

  const apply = async () => {
    if (!projectId) return;
    const result = await act((a) => a.applySync(projectId, { conflicts: choices, deleteKeys: deletes }));
    if (result) onApplied(result);
  };
  const all = (r: Resolution) => setChoices(Object.fromEntries(plan.conflicts.map((c) => [c.id, r])));

  return (
    <div>
      <p className="m-0 text-[15px] leading-relaxed">
        {t("sync.summary", { changes: toApp + toExcel })}
        {plan.conflicts.length > 0 && ` ${t("sync.summaryConflicts", { count: plan.conflicts.length })}`}
      </p>
      {toApp + toExcel > 0 && (
        <button type="button" aria-expanded={details} onClick={() => setDetails(!details)} className="mt-2 text-[13px] text-text-muted hover:text-text">
          {details ? "▾" : "▸"} {t("sync.viewChanges", { count: toApp + toExcel, fromExcel: toApp, fromApp: toExcel })}
        </button>
      )}
      {details && (
        <div className="mt-1">
          <ChangeList title={t("sync.toApp")} changes={plan.toApp} />
          <ChangeList title={t("sync.toExcel")} changes={plan.toExcel} />
          {[
            { title: t("sync.createdInApp"), list: plan.createdInApp },
            { title: t("sync.addedToExcel"), list: plan.addedToExcel },
            { title: t("sync.removedFromExcel"), list: plan.removedFromExcel },
          ].map(
            (g) =>
              g.list.length > 0 && (
                <div key={g.title} className="mt-3">
                  <h3 className="m-0 mb-1 text-xs font-semibold text-text-muted">{g.title}</h3>
                  {g.list.map((k) => (
                    <div key={k.key || k.title} className="py-0.5 text-[13px]">
                      <span className="text-xs text-text-muted">{k.key}</span> {k.title}
                    </div>
                  ))}
                </div>
              ),
          )}
        </div>
      )}

      {plan.conflicts.length > 0 && (
        <section className="mt-8">
          <div className="mb-1 flex items-center gap-3">
            <h2 className="m-0 text-sm font-semibold">{t("sync.chooseValue")}</h2>
            <span className="flex-1" />
            {plan.conflicts.length > 1 && (
              <>
                <button type="button" className="text-xs text-text-muted hover:text-text" onClick={() => all("keepApp")}>
                  {t("sync.allApp")}
                </button>
                <button type="button" className="text-xs text-text-muted hover:text-text" onClick={() => all("keepExcel")}>
                  {t("sync.allExcel")}
                </button>
              </>
            )}
          </div>
          {plan.conflicts.map((c) => (
            <ConflictRow key={c.id} conflict={c} choice={choices[c.id]} onChoose={(r) => setChoices({ ...choices, [c.id]: r })} />
          ))}
        </section>
      )}

      {(plan.errors.length > 0 || plan.proposedDeletes.length > 0) && (
        <section className="mt-6">
          {plan.errors.map((e) => (
            <p key={`${e.row}:${e.message}`} className="m-0 py-1 text-[13px] text-text-secondary">
              <span className="text-danger">{t("sync.skippedRow", { row: e.row })}</span> {e.message}
            </p>
          ))}
          {plan.proposedDeletes.map((d) => (
            <label key={d.key} className="flex items-center gap-2 py-1 text-[13px]">
              <input type="checkbox" checked={deletes.includes(d.key)} onChange={(e) => setDeletes(e.target.checked ? [...deletes, d.key] : deletes.filter((k) => k !== d.key))} />
              {t("sync.deleteRemoved", { title: d.title })}
            </label>
          ))}
        </section>
      )}

      <div className="mt-8 flex items-center gap-2">
        <span className="text-xs text-text-muted">{t("sync.backupNote")}</span>
        <span className="flex-1" />
        <Button variant="primary" disabled={unresolved > 0} title={unresolved ? t("sync.resolveFirst", { count: unresolved }) : undefined} onClick={apply}>
          {t("sync.apply")}
        </Button>
      </div>
    </div>
  );
}

/** Maps the linked file's columns again when the sheet or its Key or Title column was renamed (SPEC 6.4). */
function ColumnRemap({ projectId, linkedSheet, onSaved }: { projectId: string; linkedSheet: string; onSaved: () => void }) {
  const api = useApi();
  const act = useAction();
  const [sheet, setSheet] = useState<string | null>(null);
  const columns = useQuery({ queryKey: ["linkedColumns", projectId, sheet], queryFn: () => api.linkedColumns(projectId, sheet), retry: false, placeholderData: (prev) => prev });
  const [mapping, setMapping] = useState<(SyncField | null)[] | null>(null);
  // Nothing to map again when the linked sheet is there with its Key and Title columns.
  if (!columns.data || (sheet === null && columns.data.sheet === linkedSheet && columns.data.missing.length === 0)) return null;
  const current = mapping ?? columns.data.mapped;
  const chosenSheet = sheet ?? columns.data.sheet;
  const ready = current.includes("key") && current.includes("title");
  const save = async () => {
    const list = current.flatMap((field, i) => (field ? [{ column: i + 1, field }] : []));
    if (await act((a) => a.remapColumns(projectId, chosenSheet, list))) onSaved();
  };

  return (
    <div className="mt-6">
      <p className="m-0 mb-3 text-[13px] text-text-secondary">{t("sync.remapHint")}</p>
      {columns.data.sheets.length > 1 && (
        <label className="mb-3 flex items-center gap-3 text-[13px]">
          <span className="flex-1">{t("sync.remapSheet")}</span>
          <select className={`${inputClass} w-48`} value={chosenSheet} onChange={(e) => (setSheet(e.target.value), setMapping(null))}>
            {columns.data.sheets.map((s) => (
              <option key={s}>{s}</option>
            ))}
          </select>
        </label>
      )}
      {columns.data.headers.map((header, i) =>
        header ? (
          <div key={i} className="flex items-center gap-3 border-b border-border py-1.5 text-[13px]">
            <span className="min-w-0 flex-1 truncate">{header}</span>
            <select
              aria-label={t("import.mapColumn", { header })}
              className={`${inputClass} w-48`}
              value={current[i] ?? ""}
              onChange={(e) => {
                const field = (e.target.value || null) as SyncField | null;
                setMapping(current.map((f, n) => (n === i ? field : f === field ? null : f)));
              }}
            >
              <option value="">{t("import.ignore")}</option>
              {FIELDS.map((f) => (
                <option key={f} value={f}>
                  {fieldLabel(f)}
                </option>
              ))}
            </select>
          </div>
        ) : null,
      )}
      <Button variant="primary" className="mt-4" disabled={!ready} onClick={save}>
        {t("sync.saveMapping")}
      </Button>
    </div>
  );
}

export function SyncPage() {
  const api = useApi();
  const act = useAction();
  const queryClient = useQueryClient();
  const projectId = useProjectId();
  const { notify } = useWorkspace();
  const status = useQuery({ queryKey: ["sync", projectId], queryFn: () => api.getSyncStatus(projectId!), enabled: !!projectId });
  const linked = !!status.data?.link && status.data.state !== "error";
  const preview = useQuery({
    queryKey: ["syncPreview", projectId, status.data?.link?.lastSyncAt],
    queryFn: () => api.syncPreview(projectId!),
    enabled: !!projectId && linked,
    retry: false,
    refetchOnWindowFocus: false,
  });
  const [applied, setApplied] = useState<SyncPlan | null>(null);

  if (!projectId) return <p className="text-sm text-text-muted">{t("overview.noProject")}</p>;
  const link = status.data?.link;

  const create = async () => {
    const path = await api.pickSavePath(t("sync.defaultFileName"), ["xlsx"]);
    if (path) await act((a) => a.createLinkedWorkbook(projectId, path));
  };
  const relink = async () => {
    const path = await api.pickFile(["xlsx"]);
    if (path) await act((a) => a.relinkWorkbook(projectId, path));
  };
  const exportReport = async () => {
    const path = await api.pickSavePath(t("sync.reportFileName"), ["xlsx"]);
    if (path && (await act(async (a) => (await a.exportReport(projectId, path), true)))) notify(t("sync.reportExported"));
  };
  const refresh = () => {
    setApplied(null);
    void queryClient.invalidateQueries({ queryKey: ["syncPreview", projectId] });
    void queryClient.invalidateQueries({ queryKey: ["sync", projectId] });
  };

  return (
    <div className="max-w-[680px]">
      <div className="flex items-center gap-2">
        <PageTitle>{t("sync.title")}</PageTitle>
        <span className="flex-1" />
        <Button onClick={exportReport}>{t("sync.exportReport")}</Button>
      </div>

      {status.isPending && <p className="mt-2 text-sm text-text-muted">{t("overview.loading")}</p>}

      {status.data && !link && (
        <div className="mt-6">
          <p className="m-0 text-[13px] text-text-secondary">{t("sync.notLinked")}</p>
          <Button variant="primary" className="mt-4" onClick={create}>
            {t("sync.createWorkbook")}
          </Button>
        </div>
      )}

      {link && (
        <>
          <p className="mt-2 text-[13px] text-text-muted">
            <span title={link.filePath}>{fileName(link.filePath)}</span>
            {link.lastSyncAt && ` · ${t("sync.lastSynced", { at: formatTimestamp(link.lastSyncAt) })}`} ·{" "}
            <button type="button" className="underline hover:text-text" onClick={relink}>
              {t("sync.changeFile")}
            </button>{" "}
            ·{" "}
            <button type="button" className="underline hover:text-text" onClick={() => act((a) => a.unlinkWorkbook(projectId))}>
              {t("sync.unlink")}
            </button>
          </p>
          <label className="mt-1 flex items-center gap-2 text-[13px] text-text-secondary">
            <input type="checkbox" checked={link.autoSync} onChange={(e) => act((a) => a.setAutoSync(projectId, e.target.checked))} />
            {t("sync.autoSync")}
          </label>
        </>
      )}

      {status.data?.state === "error" && (
        <div className="mt-8">
          <p role="alert" className="m-0 text-[13px] text-danger">
            {status.data.message}
          </p>
          <div className="mt-4 flex gap-2">
            <Button variant="primary" onClick={relink}>
              {t("sync.pickFile")}
            </Button>
            <Button onClick={create}>{t("sync.createFromApp")}</Button>
          </div>
        </div>
      )}

      {linked && (
        <div className="mt-8">
          {applied ? (
            <div>
              <p role="status" className="m-0 text-[15px]">
                {applied.upToDate ? t("sync.alreadySynced") : t("sync.applied", { changes: applied.toApp.length + applied.toExcel.length + applied.createdInApp.length + applied.addedToExcel.length + applied.removedFromExcel.length })}
              </p>
              {applied.backupPath && <p className="mt-1 text-xs text-text-muted">{t("sync.backedUp", { file: fileName(applied.backupPath) })}</p>}
              <Button className="mt-4" onClick={refresh}>
                {t("sync.checkAgain")}
              </Button>
            </div>
          ) : preview.isPending ? (
            <p className="text-sm text-text-muted">{t("sync.reading")}</p>
          ) : preview.isError ? (
            <div>
              <p role="alert" className="m-0 text-[13px] text-danger">
                {String(preview.error).replace(/^Error: /, "")}
              </p>
              <Button className="mt-4" onClick={refresh}>
                {t("sync.tryAgain")}
              </Button>
              {/Reopen the column mapping/.test(String(preview.error)) && <ColumnRemap key={preview.errorUpdatedAt} projectId={projectId} linkedSheet={link!.sheetName} onSaved={refresh} />}
            </div>
          ) : preview.data.upToDate ? (
            <p role="status" className="m-0 text-[15px]">
              {t("sync.upToDate")}
            </p>
          ) : (
            <Preview key={preview.dataUpdatedAt} plan={preview.data} onApplied={setApplied} />
          )}
        </div>
      )}
    </div>
  );
}
