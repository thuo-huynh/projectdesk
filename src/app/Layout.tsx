import { NavLink, Outlet } from "react-router";

import { t, type MessageKey } from "../i18n";

const sections: { to: string; label: MessageKey }[] = [
  { to: "/", label: "nav.overview" },
  { to: "/tasks", label: "nav.tasks" },
  { to: "/sprints", label: "nav.sprints" },
  { to: "/team", label: "nav.team" },
];

const navClass = ({ isActive }: { isActive: boolean }) =>
  `block rounded-md px-2.5 py-1.5 text-sm ${isActive ? "bg-hover font-medium text-text" : "text-text-secondary hover:text-text"}`;

export function Layout() {
  return (
    <div className="flex min-h-screen bg-bg text-text">
      <nav aria-label={t("nav.label")} className="flex w-[220px] shrink-0 flex-col gap-px border-r border-border bg-bg-subtle px-2.5 py-3.5">
        <div className="mb-2 flex items-center gap-2 px-2.5 py-1.5 text-sm font-semibold">
          <span aria-hidden className="inline-flex size-5 items-center justify-center rounded-[5px] bg-text text-[11px] text-bg">
            P
          </span>
          ProjectDesk
        </div>
        <button
          type="button"
          className="mb-3 flex items-center gap-2 rounded-md border border-border-strong bg-bg px-2.5 py-1.5 text-left text-[13px] text-text-muted"
        >
          {t("nav.search")}
          <span className="ml-auto text-[11px]">Ctrl K</span>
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
      <main className="min-w-0 flex-1 px-12 py-10">
        <Outlet />
      </main>
    </div>
  );
}
