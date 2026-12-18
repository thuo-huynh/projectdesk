// Ctrl/Cmd+K and "/": jump to a work item, a section or an action.
import { useMemo, useState } from "react";
import { useNavigate } from "react-router";

import { useWorkItems } from "../../app/data";
import { useWorkspace } from "../../app/workspace";
import { Dialog, inputClass } from "../../components/ui";
import { t } from "../../i18n";

interface Command {
  id: string;
  label: string;
  hint?: string;
  run: () => void;
}

export function CommandPalette() {
  const navigate = useNavigate();
  const { setPalette, openItem, setQuickCreate } = useWorkspace();
  const items = useWorkItems().data ?? [];
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const close = () => setPalette(false);

  const commands = useMemo<Command[]>(() => {
    const go = (to: string) => () => (close(), navigate(to));
    const fixed: Command[] = [
      { id: "new", label: t("palette.newTask"), hint: "C", run: () => (close(), setQuickCreate(true)) },
      { id: "overview", label: t("nav.overview"), hint: "1", run: go("/") },
      { id: "tasks", label: t("nav.tasks"), hint: "2", run: go("/tasks") },
      { id: "sprints", label: t("nav.sprints"), hint: "3", run: go("/sprints") },
      { id: "team", label: t("nav.team"), hint: "4", run: go("/team") },
      { id: "excel", label: t("nav.excel"), run: go("/excel") },
      { id: "home", label: t("nav.allProjects"), run: go("/home") },
      { id: "settings", label: t("nav.settings"), run: go("/settings") },
    ];
    const q = query.trim().toLowerCase();
    const found = items
      .filter((i) => q && (i.title.toLowerCase().includes(q) || i.key.toLowerCase().includes(q)))
      .slice(0, 8)
      .map((i) => ({ id: i.id, label: i.title, hint: i.key, run: () => (close(), openItem(i.id)) }));
    return [...found, ...fixed.filter((c) => !q || c.label.toLowerCase().includes(q))];
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [items, query]);

  return (
    <Dialog title={t("palette.title")} onClose={close} width={560}>
      <input
        autoFocus
        aria-label={t("palette.search")}
        placeholder={t("palette.placeholder")}
        className={inputClass}
        value={query}
        onChange={(e) => (setQuery(e.target.value), setActive(0))}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") setActive((a) => Math.min(a + 1, commands.length - 1));
          if (e.key === "ArrowUp") setActive((a) => Math.max(a - 1, 0));
          if (e.key === "Enter") commands[active]?.run();
        }}
      />
      <ul role="listbox" aria-label={t("palette.results")} className="m-0 mt-2 list-none p-0">
        {commands.map((c, n) => (
          <li key={c.id} role="option" aria-selected={n === active}>
            <button
              type="button"
              onClick={c.run}
              onMouseEnter={() => setActive(n)}
              className={`flex w-full items-center gap-3 rounded px-2 py-1.5 text-left text-[13px] ${n === active ? "bg-hover" : ""}`}
            >
              <span className="truncate">{c.label}</span>
              {c.hint && <span className="ml-auto text-xs text-text-muted">{c.hint}</span>}
            </button>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
