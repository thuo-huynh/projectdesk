// App-wide state below Providers: the current project, the open detail panel, the shared task
// filter, quick create, the command palette and Undo with its toast.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { t } from "../i18n";
import type { Api } from "../lib/api";
import { EMPTY_FILTER, type TaskFilter } from "../lib/filters";
import { useApi } from "./Providers";

const PROJECT_KEY = "projectdesk.project";
const UNDO_TOAST_MS = 6000;

function readStored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function store(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Storage can be unavailable; the choice simply is not remembered.
  }
}

interface UndoEntry {
  label: string;
  undo: () => Promise<unknown>;
}

interface ToastAction {
  label: string;
  run: () => void;
}

interface Toast {
  id: number;
  message: string;
  undo?: UndoEntry;
  action?: ToastAction;
  error?: boolean;
}

interface Workspace {
  projectId: string | null;
  setProjectId: (id: string) => void;
  openItemId: string | null;
  openItem: (id: string | null) => void;
  filter: TaskFilter;
  setFilter: (filter: TaskFilter) => void;
  quickCreate: boolean;
  setQuickCreate: (open: boolean) => void;
  palette: boolean;
  setPalette: (open: boolean) => void;
  /** Remembers how to undo the last action and shows the 6-second Undo toast. */
  pushUndo: (label: string, undo: () => Promise<unknown>) => void;
  undoLast: () => void;
  notify: (message: string, error?: boolean) => void;
  /** A toast with one button, e.g. "The Excel file was edited. Sync now?". */
  offer: (message: string, action: ToastAction) => void;
  toasts: Toast[];
  dismiss: (id: number) => void;
}

const WorkspaceContext = createContext<Workspace | null>(null);

export function WorkspaceProvider({ children }: { children: ReactNode }) {
  const api = useApi();
  const queryClient = useQueryClient();
  const projects = useQuery({ queryKey: ["projects"], queryFn: () => api.listProjects() });
  const [chosen, setChosen] = useState<string | null>(() => readStored(PROJECT_KEY));
  const [openItemId, openItem] = useState<string | null>(null);
  const [filters, setFilters] = useState<Record<string, TaskFilter>>({});
  const [quickCreate, setQuickCreate] = useState(false);
  const [palette, setPalette] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const undoStack = useRef<UndoEntry[]>([]);
  const nextId = useRef(1);

  const list = projects.data ?? [];
  const projectId = list.find((p) => p.id === chosen)?.id ?? list[0]?.id ?? null;

  const setProjectId = useCallback((id: string) => {
    store(PROJECT_KEY, id);
    setChosen(id);
    openItem(null);
  }, []);

  const dismiss = useCallback((id: number) => setToasts((all) => all.filter((x) => x.id !== id)), []);

  const show = useCallback(
    (toast: Omit<Toast, "id">) => {
      const id = nextId.current++;
      setToasts((all) => [...all.slice(-2), { ...toast, id }]);
      setTimeout(() => dismiss(id), UNDO_TOAST_MS);
    },
    [dismiss],
  );

  const pushUndo = useCallback(
    (label: string, undo: () => Promise<unknown>) => {
      const entry = { label, undo };
      undoStack.current = [...undoStack.current.slice(-49), entry];
      show({ message: label, undo: entry });
    },
    [show],
  );

  const notify = useCallback((message: string, error = false) => show({ message, error }), [show]);
  const offer = useCallback((message: string, action: ToastAction) => show({ message, action }), [show]);

  const runUndo = useCallback(
    async (entry: UndoEntry) => {
      undoStack.current = undoStack.current.filter((e) => e !== entry);
      try {
        await entry.undo();
        notify(t("undo.done"));
      } catch (e) {
        notify(String(e), true);
      }
      await queryClient.invalidateQueries();
    },
    [notify, queryClient],
  );

  const undoLast = useCallback(() => {
    const last = undoStack.current.at(-1);
    if (last) void runUndo(last);
  }, [runUndo]);

  const value = useMemo<Workspace>(
    () => ({
      projectId,
      setProjectId,
      openItemId,
      openItem,
      filter: (projectId && filters[projectId]) || EMPTY_FILTER,
      setFilter: (f) => projectId && setFilters((all) => ({ ...all, [projectId]: f })),
      quickCreate,
      setQuickCreate,
      palette,
      setPalette,
      pushUndo,
      undoLast,
      notify,
      offer,
      toasts: toasts.map((x) => (x.undo ? { ...x, undo: { ...x.undo, undo: () => runUndo(x.undo!) } } : x)),
      dismiss,
    }),
    [projectId, setProjectId, openItemId, filters, quickCreate, palette, pushUndo, undoLast, notify, offer, toasts, dismiss, runUndo],
  );

  return <WorkspaceContext.Provider value={value}>{children}</WorkspaceContext.Provider>;
}

export function useWorkspace(): Workspace {
  const value = useContext(WorkspaceContext);
  if (!value) throw new Error("useWorkspace must be used inside <WorkspaceProvider>");
  return value;
}

/** The current project's id; pages render nothing useful without one. */
export function useProjectId(): string | null {
  return useWorkspace().projectId;
}

/**
 * Runs a backend call, refreshes every query afterwards and shows backend errors as a toast.
 * Errors are messages written for the user (core `Error::Invalid`). Resolves to undefined on an
 * error, so a call that returns nothing should map success to a value: `(await a.x(), true)`.
 */
export function useAction() {
  const api = useApi();
  const queryClient = useQueryClient();
  const { notify } = useWorkspace();
  const mutation = useMutation({
    mutationFn: (run: (api: Api) => Promise<unknown>) => run(api),
    onError: (e) => notify(String(e).replace(/^Error: /, ""), true),
    onSettled: () => queryClient.invalidateQueries(),
  });
  return useCallback(
    <T,>(run: (api: Api) => Promise<T>): Promise<T | undefined> =>
      mutation.mutateAsync(run).then(
        (v) => v as T,
        () => undefined,
      ),
    [mutation],
  );
}

/** Today as the backend sees it, so Health and the "today" lines agree. */
export function useToday(): string | null {
  const api = useApi();
  return useQuery({ queryKey: ["today"], queryFn: () => api.getToday(), staleTime: 60_000 }).data ?? null;
}

/** Global keyboard shortcuts (SPEC 4.10): C, /, Ctrl/Cmd+K, 1–4, Ctrl/Cmd+Z. */
export function useShortcuts(navigate: (to: string) => void) {
  const { setQuickCreate, setPalette, undoLast } = useWorkspace();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable);
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette(true);
        return;
      }
      if (typing || document.querySelector("[role=dialog]")) return;
      if (mod && e.key.toLowerCase() === "z") {
        e.preventDefault();
        undoLast();
      } else if (!mod && !e.altKey && e.key.toLowerCase() === "c") {
        e.preventDefault();
        setQuickCreate(true);
      } else if (!mod && e.key === "/") {
        e.preventDefault();
        setPalette(true);
      } else if (!mod && ["1", "2", "3", "4"].includes(e.key)) {
        navigate(["/", "/tasks", "/sprints", "/team"][Number(e.key) - 1]!);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate, setPalette, setQuickCreate, undoLast]);
}
