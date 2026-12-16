import { useQuery } from "@tanstack/react-query";
import { NavLink, Outlet } from "react-router";

import { t, type MessageKey } from "../i18n";
import { useApi } from "./Providers";

const sections: { to: string; label: MessageKey }[] = [
  { to: "/", label: "nav.overview" },
  { to: "/tasks", label: "nav.tasks" },
  { to: "/sprints", label: "nav.sprints" },
  { to: "/team", label: "nav.team" },
];

const navClass = ({ isActive }: { isActive: boolean }) =>
  `block rounded-md px-3 py-2 text-sm ${isActive ? "bg-hover font-medium text-text" : "text-text-secondary hover:text-text"}`;

/** Shows the current project. Choosing another one arrives with multi-project support. */
function ProjectSwitcher() {
  const api = useApi();
  const projects = useQuery({ queryKey: ["projects"], queryFn: () => api.listProjects() });
  if (projects.isPending) return <div className="mb-2 h-9" />;
  const current = projects.data?.[0];

  return (
    <button
      type="button"
      aria-label={t("nav.switchProject")}
      className="mb-2 flex items-center gap-2 rounded-md px-3 py-2 text-left text-sm font-semibold hover:bg-hover"
    >
      <span className="truncate">{current?.name ?? t("nav.noProject")}</span>
    </button>
  );
}

export function Layout() {
  return (
    <div className="flex min-h-screen bg-bg text-text">
      <nav aria-label={t("nav.label")} className="flex w-[220px] shrink-0 flex-col gap-px border-r border-border bg-bg-subtle px-2 py-4">
        <ProjectSwitcher />
        <button
          type="button"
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
        <NavLink to="/excel" className={navClass}>
          {t("nav.excel")}
        </NavLink>
        <NavLink to="/settings" className={navClass}>
          {t("nav.settings")}
        </NavLink>
      </nav>
      <main className="min-w-0 flex-1 px-10 py-10">
        <Outlet />
      </main>
    </div>
  );
}
