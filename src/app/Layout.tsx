import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { NavLink, Outlet, useNavigate } from "react-router";

import { CommandPalette } from "../features/palette/CommandPalette";
import { DetailPanel } from "../features/detail/DetailPanel";
import { NewProjectDialog } from "../features/home/NewProjectDialog";
import { QuickCreate } from "../features/tasks/QuickCreate";
import { t, type MessageKey } from "../i18n";
import type { SyncState } from "../lib/api";
import { keepExcel } from "../lib/sync";
import { useApi } from "./Providers";
import { useShortcuts, useWorkspace } from "./workspace";

const sections: { to: string; label: MessageKey }[] = [
  { to: "/", label: "nav.overview" },
  { to: "/tasks", label: "nav.tasks" },
  { to: "/sprints", label: "nav.sprints" },
  { to: "/team", label: "nav.team" },
];

const navClass = ({ isActive }: { isActive: boolean }) =>
  `block rounded-md px-3 py-2 text-sm ${isActive ? "bg-hover font-medium text-text" : "text-text-secondary hover:text-text"}`;

function ProjectSwitcher() {
  const api = useApi();
  const navigate = useNavigate();
  const { projectId, setProjectId } = useWorkspace();
  const projects = useQuery({ queryKey: ["projects"], queryFn: () => api.listProjects() });
  const [open, setOpen] = useState(false);
  const [creating, setCreating] = useState(false);
  if (projects.isPending) return <div className="mb-2 h-9" />;
  const current = projects.data?.find((p) => p.id === projectId);

  return (
    <div className="relative mb-2">
      <button
        type="button"
        aria-label={t("nav.switchProject")}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left text-sm font-semibold hover:bg-hover"
      >
        <span className="truncate">{current?.name ?? t("nav.noProject")}</span>
        <span aria-hidden className="ml-auto text-xs text-text-muted">▾</span>
      </button>
      {open && (
        <div role="menu" className="absolute top-10 right-0 left-0 z-40 rounded-md border border-border bg-bg p-1 shadow-lg">
          {projects.data?.map((p) => (
            <button
              key={p.id}
              role="menuitemradio"
              aria-checked={p.id === projectId}
              type="button"
              onClick={() => {
                setProjectId(p.id);
                setOpen(false);
                navigate("/");
              }}
              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[13px] hover:bg-hover"
            >
              <span className="w-8 shrink-0 text-xs text-text-muted">{p.key}</span>
              <span className="truncate">{p.name}</span>
            </button>
          ))}
          <div className="my-1 border-t border-border" />
          <button role="menuitem" type="button" onClick={() => (setOpen(false), navigate("/home"))} className="block w-full rounded px-2 py-1.5 text-left text-[13px] hover:bg-hover">
            {t("nav.allProjects")}
          </button>
          <button role="menuitem" type="button" onClick={() => (setOpen(false), setCreating(true))} className="block w-full rounded px-2 py-1.5 text-left text-[13px] hover:bg-hover">
            {t("nav.newProject")}
          </button>
        </div>
      )}
      {creating && <NewProjectDialog onClose={() => setCreating(false)} />}
    </div>
  );
}

const syncDot: Record<SyncState, string> = {
  notLinked: "bg-text-muted",
  synced: "bg-accent",
  appChanged: "bg-warning",
  fileChanged: "bg-warning",
  bothChanged: "bg-warning",
  error: "bg-danger",
};

/**
 * The Excel sync status line: dot + one line; it opens the Excel sync screen (SPEC 6.3). When the
 * linked file changes it offers to sync, or syncs at once when auto-sync is on and the preview has
 * no deletes and no skipped rows (conflicts keep Excel's value).
 */
function SyncLine() {
  const api = useApi();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { projectId, offer, notify } = useWorkspace();
  const status = useQuery({
    queryKey: ["sync", projectId],
    queryFn: () => api.getSyncStatus(projectId!),
    enabled: !!projectId,
    refetchInterval: 5000,
  });
  const state = status.data?.state ?? "notLinked";
  const autoSync = status.data?.link?.autoSync ?? false;
  const seen = useRef<string | null>(null);

  useEffect(() => {
    const fileEdited = state === "fileChanged" || state === "bothChanged";
    const marker = `${projectId}:${status.data?.link?.lastSyncAt}`;
    if (!fileEdited || !projectId || seen.current === marker) return;
    seen.current = marker;
    void (async () => {
      if (autoSync) {
        try {
          const plan = await api.syncPreview(projectId);
          // Conflicts go to Excel; deletes and skipped rows wait for the PM on the Excel sync screen.
          if (plan.proposedDeletes.length === 0 && plan.errors.length === 0) {
            await api.applySync(projectId, { conflicts: keepExcel(plan), deleteKeys: [] });
            notify(t("sync.autoSynced"));
            await queryClient.invalidateQueries();
            return;
          }
        } catch {
          // Fall through to the prompt; the Excel sync screen shows the error.
        }
      }
      offer(t("sync.fileEdited"), { label: t("sync.syncNow"), run: () => navigate("/excel") });
    })();
  }, [state, projectId, autoSync, status.data?.link?.lastSyncAt, api, offer, notify, navigate, queryClient]);

  return (
    <NavLink to="/excel" className={navClass}>
      <span className="flex items-center gap-2">
        <span aria-hidden className={`size-2 shrink-0 rounded-full ${syncDot[state]}`} />
        <span className="truncate">
          {t("nav.excel")}
          {state !== "notLinked" && <span className="text-text-muted"> · {t(`syncState.${state}`)}</span>}
        </span>
      </span>
    </NavLink>
  );
}

function Toasts() {
  const { toasts, dismiss } = useWorkspace();
  return (
    <div aria-live="polite" className="fixed bottom-5 left-1/2 z-50 flex -translate-x-1/2 flex-col gap-2">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          role={toast.error ? "alert" : "status"}
          className="flex items-center gap-4 rounded-md bg-text px-4 py-2 text-[13px] text-bg shadow-lg"
        >
          <span className={toast.error ? "font-medium" : ""}>{toast.message}</span>
          {toast.action && (
            <button type="button" className="font-semibold underline" onClick={() => (dismiss(toast.id), toast.action!.run())}>
              {toast.action.label}
            </button>
          )}
          {toast.undo && (
            <button type="button" className="font-semibold underline" onClick={() => (dismiss(toast.id), void toast.undo!.undo())}>
              {t("undo.button")}
            </button>
          )}
        </div>
      ))}
    </div>
  );
}

export function Layout() {
  const navigate = useNavigate();
  const { setPalette, openItemId, quickCreate, palette } = useWorkspace();
  useShortcuts(navigate);

  return (
    <div className="flex h-screen bg-bg text-text">
      <nav aria-label={t("nav.label")} className="flex w-[220px] shrink-0 flex-col gap-px border-r border-border bg-bg-subtle px-2 py-4">
        <ProjectSwitcher />
        <button
          type="button"
          onClick={() => setPalette(true)}
          className="mb-3 flex items-center gap-2 rounded-md border border-border-strong bg-bg px-3 py-2 text-left text-[13px] text-text-muted"
        >
          {t("nav.search")}
          <span className="ml-auto text-xs">{t("nav.searchShortcut")}</span>
        </button>
        {sections.map((s) => (
          <NavLink key={s.to} to={s.to} end={s.to === "/"} className={navClass}>
            {t(s.label)}
          </NavLink>
        ))}
        <div className="flex-1" />
        <SyncLine />
        <NavLink to="/settings" className={navClass}>
          {t("nav.settings")}
        </NavLink>
      </nav>
      <main className="min-w-0 flex-1 overflow-auto px-10 py-10">
        <Outlet />
      </main>
      {openItemId && <DetailPanel itemId={openItemId} />}
      {quickCreate && <QuickCreate />}
      {palette && <CommandPalette />}
      <Toasts />
    </div>
  );
}
