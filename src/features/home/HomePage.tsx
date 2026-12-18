// Every project: name, status, % complete, next milestone, late tasks (SPEC 4.9).
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";

import { useApi } from "../../app/Providers";
import { useWorkspace } from "../../app/workspace";
import { PageTitle } from "../../components/PageTitle";
import { Button, Empty } from "../../components/ui";
import { t } from "../../i18n";
import { formatDate } from "../../lib/dates";
import { StatusDot } from "../overview/OverviewPage";
import { ImportWizard } from "../sync/ImportWizard";
import { NewProjectDialog } from "./NewProjectDialog";

export function HomePage() {
  const api = useApi();
  const navigate = useNavigate();
  const { setProjectId } = useWorkspace();
  const projects = useQuery({ queryKey: ["projects"], queryFn: () => api.listProjects() });
  const [creating, setCreating] = useState(false);
  const [importing, setImporting] = useState(false);
  return (
    <div className="max-w-[960px]">
      <div className="flex items-center gap-2">
        <PageTitle>{t("home.title")}</PageTitle>
        <span className="flex-1" />
        <Button onClick={() => setImporting(true)}>{t("home.import")}</Button>
        <Button variant="primary" onClick={() => setCreating(true)}>
          {t("nav.newProject")}
        </Button>
      </div>
      {projects.data?.length === 0 && <Empty message="overview.noProject" />}
      <table className="mt-8 w-full border-collapse text-[13px]">
        <thead>
          <tr className="text-left text-xs text-text-muted">
            <th className="py-2 font-normal">{t("home.project")}</th>
            <th className="font-normal">{t("home.status")}</th>
            <th className="font-normal">{t("home.complete")}</th>
            <th className="font-normal">{t("home.nextMilestone")}</th>
            <th className="font-normal">{t("home.late")}</th>
          </tr>
        </thead>
        <tbody>
          {projects.data?.map((p) => (
            <tr
              key={p.id}
              className="cursor-pointer border-t border-border hover:bg-hover"
              onClick={() => {
                setProjectId(p.id);
                navigate("/");
              }}
            >
              <td className="py-3">
                <div className="font-medium">{p.name}</div>
                <div className="text-xs text-text-muted">{p.client}</div>
              </td>
              <td>
                <StatusDot status={p.status} />
              </td>
              <td>{p.percentComplete}%</td>
              <td>
                {p.nextMilestone ? (
                  <>
                    {p.nextMilestone} <span className="text-text-muted">{formatDate(p.nextMilestoneDate)}</span>
                  </>
                ) : (
                  <span className="text-text-muted">—</span>
                )}
              </td>
              <td className={p.lateCount > 0 ? "font-medium text-danger" : "text-text-muted"}>{p.lateCount}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {creating && <NewProjectDialog onClose={() => setCreating(false)} />}
      {importing && <ImportWizard onClose={() => setImporting(false)} />}
    </div>
  );
}
