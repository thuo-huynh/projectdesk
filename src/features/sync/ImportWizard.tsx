// First import (SPEC 6.5): pick the file, sheet and header row; map columns (guessed from English
// or Vietnamese headers); review the first rows, new values and errors; create the project and
// optionally link the file for two-way sync.
import { useState } from "react";
import { useNavigate } from "react-router";

import { useApi } from "../../app/Providers";
import { useAction, useWorkspace } from "../../app/workspace";
import { Button, Dialog, Field, inputClass } from "../../components/ui";
import { t } from "../../i18n";
import type { ColumnMapping, ImportPreview, SheetPreview, SyncField } from "../../lib/api";
import { fileName } from "./SyncPage";

export const FIELDS: SyncField[] = ["key", "type", "title", "status", "assignee", "plannedStart", "plannedEnd", "actualStart", "actualEnd", "estimateHours", "spentHours", "points", "progress", "dependsOn", "sprint"];
const PREVIEW_COLUMNS: SyncField[] = ["key", "title", "status", "assignee", "plannedEnd", "estimateHours"];

type Step = "file" | "columns" | "review";

/** "MobileBanking-ABC.xlsx" → "MobileBanking ABC"; "MBA" as a key guess. */
function guessProject(path: string) {
  const name = fileName(path).replace(/\.xlsx$/i, "").replace(/[-_]+/g, " ").trim();
  const key = name
    .split(/\s+/)
    .map((w) => w[0] ?? "")
    .join("")
    .replace(/[^a-z]/gi, "")
    .toUpperCase()
    .slice(0, 6);
  return { name, key: key.length >= 2 ? key : name.replace(/[^a-z]/gi, "").toUpperCase().slice(0, 3) };
}

export function ImportWizard({ onClose }: { onClose: () => void }) {
  const api = useApi();
  const act = useAction();
  const navigate = useNavigate();
  const { setProjectId } = useWorkspace();
  const [step, setStep] = useState<Step>("file");
  const [path, setPath] = useState<string | null>(null);
  const [sheets, setSheets] = useState<SheetPreview[]>([]);
  const [sheet, setSheet] = useState("");
  const [headerRow, setHeaderRow] = useState(1);
  const [columns, setColumns] = useState<{ headers: string[]; mapping: (SyncField | null)[] } | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [project, setProject] = useState({ name: "", key: "", client: "" });
  const [link, setLink] = useState(true);

  const mapping = (): ColumnMapping[] =>
    (columns?.mapping ?? []).flatMap((field, i) => (field ? [{ column: i + 1, field }] : []));

  const pick = async () => {
    const picked = await api.pickFile(["xlsx"]);
    if (!picked) return;
    const book = await act((a) => a.inspectWorkbook(picked));
    if (!book) return;
    setPath(picked);
    setSheets(book.sheets);
    setSheet(book.sheets[0]?.name ?? "");
    setHeaderRow(1);
    setProject({ ...guessProject(picked), client: "" });
  };

  const toColumns = async () => {
    if (!path) return;
    const p = await act((a) => a.importPreview(path, sheet, headerRow, []));
    if (!p) return;
    setColumns({ headers: p.headers, mapping: p.guessed });
    setStep("columns");
  };

  const toReview = async () => {
    if (!path) return;
    const p = await act((a) => a.importPreview(path, sheet, headerRow, mapping()));
    if (!p) return;
    setPreview(p);
    setStep("review");
  };

  const run = async () => {
    if (!path) return;
    const created = await act((a) =>
      a.importWorkbook({ path, sheet, headerRow, mapping: mapping(), link, project: { name: project.name, key: project.key, client: project.client || null } }),
    );
    if (created) {
      setProjectId(created.id);
      onClose();
      navigate("/");
    }
  };

  const current = sheets.find((s) => s.name === sheet);
  const hasTitle = columns?.mapping.includes("title") ?? false;

  return (
    <Dialog title={t("import.title")} onClose={onClose} width={760}>
      <ol aria-label={t("import.steps")} className="m-0 mb-5 flex list-none gap-4 p-0 text-xs">
        {(["file", "columns", "review"] as Step[]).map((s, n) => (
          <li key={s} aria-current={s === step ? "step" : undefined} className={s === step ? "font-semibold text-text" : "text-text-muted"}>
            {n + 1}. {t(`import.step.${s}`)}
          </li>
        ))}
      </ol>

      {step === "file" && (
        <div>
          <div className="flex items-center gap-3">
            <Button onClick={pick}>{path ? t("import.otherFile") : t("import.pickFile")}</Button>
            {path && <span className="truncate text-[13px] text-text-secondary">{fileName(path)}</span>}
          </div>
          {sheets.length > 0 && (
            <>
              <div className="mt-4 grid grid-cols-2 gap-3">
                <Field label={t("import.sheet")}>
                  <select className={inputClass} value={sheet} onChange={(e) => (setSheet(e.target.value), setHeaderRow(1))}>
                    {sheets.map((s) => (
                      <option key={s.name} value={s.name}>
                        {s.name}
                      </option>
                    ))}
                  </select>
                </Field>
                <Field label={t("import.headerRow")}>
                  <input type="number" min={1} className={inputClass} value={headerRow} onChange={(e) => setHeaderRow(Math.max(1, Number(e.target.value) || 1))} />
                </Field>
              </div>
              <p className="m-0 mb-1 text-xs text-text-muted">{t("import.pickHeaderHint")}</p>
              <div className="max-h-56 overflow-auto rounded-md border border-border">
                <table className="w-full border-collapse text-xs">
                  <tbody>
                    {current?.rows.map((row, n) => (
                      <tr
                        key={n}
                        aria-selected={n + 1 === headerRow}
                        onClick={() => setHeaderRow(n + 1)}
                        className={`cursor-pointer border-b border-border ${n + 1 === headerRow ? "bg-hover font-semibold" : n + 1 < headerRow ? "text-text-muted" : ""}`}
                      >
                        <td className="w-8 px-2 py-1 text-text-muted">{n + 1}</td>
                        {row.slice(0, 8).map((cell, c) => (
                          <td key={c} className="max-w-32 truncate px-2 py-1">
                            {cell}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
          <div className="mt-5 flex justify-end gap-2">
            <Button onClick={onClose}>{t("common.cancel")}</Button>
            <Button variant="primary" disabled={!path || !sheet} onClick={toColumns}>
              {t("common.next")}
            </Button>
          </div>
        </div>
      )}

      {step === "columns" && columns && (
        <div>
          <p className="m-0 mb-3 text-[13px] text-text-secondary">{t("import.mapHint")}</p>
          <div className="max-h-80 overflow-auto">
            {columns.headers.map((header, i) =>
              header ? (
                <div key={i} className="flex items-center gap-3 border-b border-border py-1.5 text-[13px]">
                  <span className="min-w-0 flex-1 truncate">{header}</span>
                  <select
                    aria-label={t("import.mapColumn", { header })}
                    className={`${inputClass} w-48`}
                    value={columns.mapping[i] ?? ""}
                    onChange={(e) => {
                      const field = (e.target.value || null) as SyncField | null;
                      // One column per field: picking a field elsewhere clears it here.
                      const next = columns.mapping.map((f, n) => (n === i ? field : f === field ? null : f));
                      setColumns({ ...columns, mapping: next });
                    }}
                  >
                    <option value="">{t("import.ignore")}</option>
                    {FIELDS.map((f) => (
                      <option key={f} value={f}>
                        {t(`syncField.${f}`)}
                      </option>
                    ))}
                  </select>
                </div>
              ) : null,
            )}
          </div>
          {!hasTitle && <p className="mt-2 text-[13px] text-danger">{t("import.needTitle")}</p>}
          <div className="mt-5 flex justify-end gap-2">
            <Button onClick={() => setStep("file")}>{t("common.back")}</Button>
            <Button variant="primary" disabled={!hasTitle} onClick={toReview}>
              {t("common.next")}
            </Button>
          </div>
        </div>
      )}

      {step === "review" && preview && (
        <div>
          <p className="m-0 text-[13px]">
            {t("import.rowCount", { count: preview.rowCount })}
            {preview.errors.length > 0 && <span className="text-danger"> · {t("import.errorCount", { count: preview.errors.length })}</span>}
          </p>
          {preview.errors.slice(0, 5).map((e) => (
            <p key={`${e.row}:${e.message}`} className="m-0 text-xs text-text-secondary">
              {t("sync.skippedRow", { row: e.row })} {e.message}
            </p>
          ))}
          {[
            { label: t("import.newStatuses"), list: preview.newStatuses },
            { label: t("import.newMembers"), list: preview.newMembers },
            { label: t("import.newSprints"), list: preview.newSprints },
          ].map((g) =>
            g.list.length ? (
              <p key={g.label} className="m-0 mt-1 text-xs text-text-muted">
                {g.label}: <span className="text-text-secondary">{g.list.join(", ")}</span>
              </p>
            ) : null,
          )}
          <div className="mt-3 max-h-48 overflow-auto rounded-md border border-border">
            <table aria-label={t("import.previewRows")} className="w-full border-collapse text-xs">
              <thead>
                <tr className="text-left text-text-muted">
                  {PREVIEW_COLUMNS.map((f) => (
                    <th key={f} className="px-2 py-1 font-normal">
                      {t(`syncField.${f}`)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {preview.rows.map((row, n) => (
                  <tr key={n} className="border-t border-border">
                    {PREVIEW_COLUMNS.map((f) => (
                      <td key={f} className="max-w-48 truncate px-2 py-1">
                        {row[f] ?? ""}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="mt-4 grid grid-cols-3 gap-3">
            <Field label={t("newProject.name")}>
              <input className={inputClass} value={project.name} onChange={(e) => setProject({ ...project, name: e.target.value })} />
            </Field>
            <Field label={t("newProject.key")}>
              <input className={inputClass} maxLength={6} value={project.key} onChange={(e) => setProject({ ...project, key: e.target.value.toUpperCase() })} />
            </Field>
            <Field label={t("newProject.client")}>
              <input className={inputClass} value={project.client} onChange={(e) => setProject({ ...project, client: e.target.value })} />
            </Field>
          </div>
          <label className="flex items-center gap-2 text-[13px]">
            <input type="checkbox" checked={link} onChange={(e) => setLink(e.target.checked)} />
            {t("import.link")}
          </label>
          <div className="mt-5 flex justify-end gap-2">
            <Button onClick={() => setStep("columns")}>{t("common.back")}</Button>
            <Button variant="primary" disabled={!project.name.trim() || project.key.length < 2} onClick={run}>
              {t("import.run", { count: preview.rowCount - preview.errors.length })}
            </Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
