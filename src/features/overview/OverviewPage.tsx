// Project header, four numbers, "Needs attention" and the active sprint's mini burndown (SPEC 4.9).
import { useQuery } from "@tanstack/react-query";

import { useApi } from "../../app/Providers";
import { useProjectId, useWorkspace } from "../../app/workspace";
import { Burndown } from "../../components/Burndown";
import { PageTitle } from "../../components/PageTitle";
import { Avatar, Diamond } from "../../components/ui";
import { t } from "../../i18n";
import type { ProjectStatus } from "../../lib/api";
import { formatDate, formatDateRange } from "../../lib/dates";

const statusDot: Record<ProjectStatus, string> = {
  on_track: "bg-success",
  at_risk: "bg-warning",
  off_track: "bg-danger",
  done: "bg-accent",
};

export function StatusDot({ status }: { status: ProjectStatus }) {
  return (
    <span className="inline-flex items-center gap-1.5">
      <span aria-hidden className={`size-2 rounded-full ${statusDot[status]}`} />
      {t(`status.${status}`)}
    </span>
  );
}

function Stat({ label, value, sub }: { label: string; value: React.ReactNode; sub?: React.ReactNode }) {
  return (
    <div>
      <div className="text-xs text-text-muted">{label}</div>
      <div className="mt-1 text-[28px] font-semibold tracking-tight">{value}</div>
      {sub && <div className="text-xs text-text-muted">{sub}</div>}
    </div>
  );
}

export function OverviewPage() {
  const api = useApi();
  const projectId = useProjectId();
  const { openItem } = useWorkspace();
  const projects = useQuery({ queryKey: ["projects"], queryFn: () => api.listProjects() });
  const overview = useQuery({ queryKey: ["overview", projectId], queryFn: () => api.getOverview(projectId!), enabled: !!projectId });
  const sprintId = overview.data?.activeSprint?.id;
  const burndown = useQuery({
    queryKey: ["burndown", sprintId, "points"],
    queryFn: () => api.getBurndown(sprintId!, "points"),
    enabled: !!sprintId,
  });

  if (projects.isPending || (projectId && overview.isPending)) return <p className="text-sm text-text-muted">{t("overview.loading")}</p>;
  if (!projectId || !overview.data) return <p className="text-sm text-text-muted">{t("overview.noProject")}</p>;
  const o = overview.data;
  const p = o.project;

  return (
    <div className="max-w-[960px]">
      <PageTitle>{p.name}</PageTitle>
      <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-[13px] text-text-muted">
        {p.client && <span>{t("overview.client", { client: p.client })}</span>}
        <StatusDot status={p.status} />
        {p.startDate && p.endDate && <span>{formatDateRange(p.startDate, p.endDate)}</span>}
        {o.daysToDelivery !== null && <span>{t("overview.daysToDelivery", { days: o.daysToDelivery })}</span>}
      </div>
      {p.statusNote && <p className="mt-2 text-[13px] text-text-secondary">{p.statusNote}</p>}

      <div className="mt-9 grid grid-cols-4 gap-8">
        <Stat label={t("overview.complete")} value={`${o.percentComplete}%`} />
        <Stat label={t("overview.late")} value={<span className={o.lateItems.length ? "text-danger" : ""}>{o.lateItems.length}</span>} />
        <Stat
          label={t("overview.effortDone")}
          value={`${o.doneSpentHours}h`}
          sub={t("overview.ofEstimate", { hours: o.doneEstimateHours })}
        />
        <Stat
          label={t("overview.nextMilestone")}
          value={o.nextMilestone ? formatDate(o.nextMilestone.plannedEnd) : "—"}
          sub={o.nextMilestone?.title}
        />
      </div>

      <div className="mt-10 grid grid-cols-[3fr_2fr] gap-10">
        <section>
          <h2 className="m-0 mb-2 text-sm font-semibold">{t("overview.needsAttention")}</h2>
          {o.lateItems.length === 0 && <p className="text-[13px] text-text-muted">{t("overview.nothingLate")}</p>}
          <ul className="m-0 list-none p-0">
            {o.lateItems.map((i) => (
              <li key={i.id}>
                <button type="button" onClick={() => openItem(i.id)} className="flex w-full items-center gap-3 border-t border-border py-2 text-left text-[13px] hover:bg-hover">
                  <span className="w-14 shrink-0 text-xs text-text-muted">{i.key}</span>
                  {i.kind === "milestone" && <Diamond />}
                  <span className="min-w-0 flex-1 truncate">{i.title}</span>
                  <Avatar name={i.assignee} />
                  <span className={`w-24 shrink-0 text-right ${i.health === "overdue" ? "text-danger" : "text-warning"}`}>
                    {i.health === "overdue" ? t("overview.daysLate", { days: i.varianceDays }) : t("health.late_start")}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
        {o.activeSprint && (
          <section>
            <h2 className="m-0 mb-2 text-sm font-semibold">{o.activeSprint.name}</h2>
            <Burndown days={burndown.data ?? []} height={120} compact />
            <p className="mt-1 text-xs text-text-muted">{formatDateRange(o.activeSprint.startDate, o.activeSprint.endDate)}</p>
          </section>
        )}
      </div>
    </div>
  );
}
