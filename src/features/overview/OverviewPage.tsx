import { useQuery } from "@tanstack/react-query";

import { useApi } from "../../app/Providers";
import { PageTitle } from "../../components/PageTitle";
import { t } from "../../i18n";
import type { ProjectStatus } from "../../lib/api";
import { formatDateRange } from "../../lib/dates";

const statusDot: Record<ProjectStatus, string> = {
  on_track: "bg-success",
  at_risk: "bg-warning",
  off_track: "bg-danger",
  done: "bg-accent",
};

export function OverviewPage() {
  const api = useApi();
  const projects = useQuery({ queryKey: ["projects"], queryFn: () => api.listProjects() });

  if (projects.isPending) return <p className="text-sm text-text-muted">{t("overview.loading")}</p>;

  const project = projects.data?.[0];
  if (!project) {
    return (
      <>
        <PageTitle>{t("overview.title")}</PageTitle>
        <p className="mt-2 text-sm text-text-muted">{t("overview.noProject")}</p>
      </>
    );
  }

  return (
    <div className="max-w-[880px]">
      <PageTitle>{project.name}</PageTitle>
      <div className="mt-2 flex flex-wrap items-center gap-2 text-[13px] text-text-muted">
        {project.client && <span>{t("overview.client", { client: project.client })}</span>}
        <span aria-hidden>·</span>
        <span aria-hidden className={`size-2 rounded-full ${statusDot[project.status]}`} />
        <span className="text-text">{t(`status.${project.status}`)}</span>
        {project.startDate && project.endDate && (
          <>
            <span aria-hidden>·</span>
            <span>{formatDateRange(project.startDate, project.endDate)}</span>
          </>
        )}
      </div>
    </div>
  );
}
