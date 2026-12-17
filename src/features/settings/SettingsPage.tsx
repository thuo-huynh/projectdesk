// Settings: the current project (details, status, hours per point, archive), its states and its
// members (SPEC 4.1, 4.2), and the theme.
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";

import { useMembers, useProject, useStates } from "../../app/data";
import { useApi, useTheme } from "../../app/Providers";
import { useAction, useProjectId, useWorkspace } from "../../app/workspace";
import { PageTitle } from "../../components/PageTitle";
import { Avatar, Button, InlineEdit, InlineSelect, StatusIcon } from "../../components/ui";
import { t } from "../../i18n";
import { STATE_GROUPS, type Project, type ProjectChange, type ProjectStatus, type StateGroup } from "../../lib/api";
import { formatLongDate } from "../../lib/dates";
import type { Theme } from "../../lib/theme";

const themes: Theme[] = ["light", "dark"];
const STATUSES: ProjectStatus[] = ["on_track", "at_risk", "off_track", "done"];

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex min-h-9 items-center gap-3 border-b border-border text-[13px]">
      <span className="w-40 shrink-0 text-text-muted">{label}</span>
      <div className="flex min-w-0 flex-1 items-center">{children}</div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="mt-10">
      <h2 className="m-0 mb-2 text-sm font-semibold">{title}</h2>
      {children}
    </section>
  );
}

function ProjectSection({ project }: { project: Project }) {
  const act = useAction();
  const navigate = useNavigate();
  const { notify } = useWorkspace();
  const [confirm, setConfirm] = useState(false);
  const save = (change: ProjectChange) => act((a) => a.updateProject(project.id, change));
  const text = (field: "client" | "description" | "statusNote") => (v: string) => save({ field, value: v || null });
  const date = (field: "startDate" | "endDate") => (v: string) => save({ field, value: v || null });
  const archive = async () => {
    if (await act(async (a) => (await a.archiveProject(project.id), true))) {
      notify(t("settings.archived", { name: project.name }));
      navigate("/home");
    }
  };
  return (
    <Section title={t("settings.project")}>
      <Row label={t("newProject.name")}>
        <InlineEdit label={t("newProject.name")} value={project.name} onSave={(v) => v && save({ field: "name", value: v })} />
      </Row>
      <Row label={t("newProject.key")}>
        <span className="px-1 text-text-muted">{project.key}</span>
      </Row>
      <Row label={t("newProject.client")}>
        <InlineEdit label={t("newProject.client")} value={project.client ?? ""} onSave={text("client")} />
      </Row>
      <Row label={t("settings.status")}>
        <InlineSelect label={t("settings.status")} value={project.status} options={STATUSES.map((s) => ({ value: s, label: t(`status.${s}`) }))} onSave={(v) => v && save({ field: "status", value: v as ProjectStatus })} />
      </Row>
      <Row label={t("settings.statusNote")}>
        <InlineEdit label={t("settings.statusNote")} value={project.statusNote ?? ""} onSave={text("statusNote")} />
      </Row>
      <Row label={t("newProject.start")}>
        <InlineEdit type="date" label={t("newProject.start")} value={project.startDate ?? ""} display={project.startDate ? formatLongDate(project.startDate) : undefined} onSave={date("startDate")} />
      </Row>
      <Row label={t("newProject.end")}>
        <InlineEdit type="date" label={t("newProject.end")} value={project.endDate ?? ""} display={project.endDate ? formatLongDate(project.endDate) : undefined} onSave={date("endDate")} />
      </Row>
      <Row label={t("settings.hoursPerPoint")}>
        <InlineEdit type="number" label={t("settings.hoursPerPoint")} value={String(project.hoursPerPoint)} onSave={(v) => Number(v) > 0 && save({ field: "hoursPerPoint", value: Number(v) })} />
      </Row>
      <div className="mt-3 flex items-center gap-2">
        {confirm ? (
          <>
            <span className="text-[13px] text-text-secondary">{t("settings.archiveConfirm", { name: project.name })}</span>
            <Button onClick={archive}>{t("settings.archive")}</Button>
            <Button variant="ghost" onClick={() => setConfirm(false)}>
              {t("common.cancel")}
            </Button>
          </>
        ) : (
          <Button variant="ghost" onClick={() => setConfirm(true)}>
            {t("settings.archiveProject")}
          </Button>
        )}
      </div>
    </Section>
  );
}

function StatesSection({ projectId }: { projectId: string }) {
  const act = useAction();
  const states = useStates().data ?? [];
  const [name, setName] = useState("");
  const [group, setGroup] = useState<StateGroup>("started");
  const add = async () => {
    if (!name.trim()) return;
    if (await act((a) => a.createState(projectId, name.trim(), group))) setName("");
  };
  return (
    <Section title={t("settings.states")}>
      <ul aria-label={t("settings.states")} className="m-0 list-none p-0">
        {states.map((s, n) => (
          <li key={s.id} aria-label={s.name} className="group flex h-9 items-center gap-2 border-b border-border text-[13px]">
            <StatusIcon group={s.group} label={t(`stateGroup.${s.group}`)} />
            <InlineEdit label={t("settings.stateName", { name: s.name })} value={s.name} onSave={(v) => v && act((a) => a.updateState(s.id, { field: "name", value: v }))} className="w-48" />
            <InlineSelect label={t("settings.stateGroup", { name: s.name })} value={s.group} options={STATE_GROUPS.map((g) => ({ value: g, label: t(`stateGroup.${g}`) }))} onSave={(v) => v && act((a) => a.updateState(s.id, { field: "group", value: v as StateGroup }))} className="text-text-muted" />
            {s.isDefault ? (
              <span className="text-xs text-text-muted">{t("settings.default")}</span>
            ) : (
              <button type="button" className="text-xs text-text-muted opacity-0 group-hover:opacity-100 hover:text-text" onClick={() => act((a) => a.updateState(s.id, { field: "isDefault", value: true }))}>
                {t("settings.makeDefault")}
              </button>
            )}
            <span className="flex-1" />
            <button type="button" aria-label={t("settings.moveUp", { name: s.name })} disabled={n === 0} onClick={() => act((a) => a.moveState(s.id, n - 1))} className="px-1 text-text-muted disabled:opacity-30">
              ↑
            </button>
            <button type="button" aria-label={t("settings.moveDown", { name: s.name })} disabled={n === states.length - 1} onClick={() => act((a) => a.moveState(s.id, n + 1))} className="px-1 text-text-muted disabled:opacity-30">
              ↓
            </button>
            <button type="button" aria-label={t("settings.deleteState", { name: s.name })} onClick={() => act((a) => a.deleteState(s.id))} className="px-1 text-text-muted opacity-0 group-hover:opacity-100 hover:text-danger">
              ✕
            </button>
          </li>
        ))}
      </ul>
      <form onSubmit={(e) => (e.preventDefault(), void add())} className="mt-2 flex items-center gap-2">
        <input aria-label={t("settings.newState")} placeholder={t("settings.newState")} value={name} onChange={(e) => setName(e.target.value)} className="h-8 w-48 rounded-md border border-border-strong bg-bg px-2 text-[13px]" />
        <select aria-label={t("settings.newStateGroup")} value={group} onChange={(e) => setGroup(e.target.value as StateGroup)} className="h-8 rounded-md border border-border-strong bg-bg px-1 text-[13px]">
          {STATE_GROUPS.map((g) => (
            <option key={g} value={g}>
              {t(`stateGroup.${g}`)}
            </option>
          ))}
        </select>
        <Button type="submit" disabled={!name.trim()}>
          {t("settings.addState")}
        </Button>
      </form>
    </Section>
  );
}

function MembersSection({ projectId }: { projectId: string }) {
  const api = useApi();
  const act = useAction();
  const { notify } = useWorkspace();
  const members = useMembers().data ?? [];
  const everyone = useQuery({ queryKey: ["allMembers"], queryFn: () => api.listAllMembers() });
  const others = (everyone.data ?? []).filter((m) => m.active && !members.some((x) => x.id === m.id));
  const [form, setForm] = useState({ name: "", role: "" });
  const add = async () => {
    if (!form.name.trim()) return;
    if (await act((a) => a.createMember(projectId, { name: form.name.trim(), role: form.role || null }))) setForm({ name: "", role: "" });
  };
  const remove = async (id: string, name: string) => {
    const result = await act((a) => a.removeMember(id));
    if (result === "deactivated") notify(t("settings.deactivated", { name }));
  };
  return (
    <Section title={t("settings.members")}>
      <div className="flex h-8 items-center gap-2 border-b border-border text-xs text-text-muted">
        <span className="w-6" />
        <span className="w-44">{t("settings.memberName")}</span>
        <span className="w-32">{t("settings.role")}</span>
        <span className="w-44">{t("settings.email")}</span>
        <span className="w-24">{t("settings.capacity")}</span>
      </div>
      <ul aria-label={t("settings.members")} className="m-0 list-none p-0">
        {members.map((m) => (
          <li key={m.id} aria-label={m.name} className={`group flex h-9 items-center gap-2 border-b border-border text-[13px] ${m.active ? "" : "text-text-muted"}`}>
            <span className="w-6">
              <Avatar name={m.name} />
            </span>
            <InlineEdit label={t("settings.memberNameOf", { name: m.name })} value={m.name} onSave={(v) => v && act((a) => a.updateMember(m.id, { field: "name", value: v }))} className="w-44" />
            <InlineEdit label={t("settings.roleOf", { name: m.name })} value={m.role ?? ""} onSave={(v) => act((a) => a.updateMember(m.id, { field: "role", value: v || null }))} className="w-32" />
            <InlineEdit label={t("settings.emailOf", { name: m.name })} value={m.email ?? ""} onSave={(v) => act((a) => a.updateMember(m.id, { field: "email", value: v || null }))} className="w-44" />
            <InlineEdit type="number" label={t("settings.capacityOf", { name: m.name })} value={String(m.capacityHoursPerWeek)} display={t("settings.hoursPerWeek", { hours: m.capacityHoursPerWeek })} onSave={(v) => Number(v) >= 0 && act((a) => a.updateMember(m.id, { field: "capacityHoursPerWeek", value: Number(v) }))} className="w-24" />
            <span className="flex-1" />
            {!m.active ? (
              <button type="button" className="text-xs hover:text-text" onClick={() => act((a) => a.updateMember(m.id, { field: "active", value: true }))}>
                {t("settings.reactivate")}
              </button>
            ) : (
              <>
                <button type="button" className="text-xs text-text-muted opacity-0 group-hover:opacity-100 hover:text-text" onClick={() => act((a) => a.removeMemberFromProject(projectId, m.id))}>
                  {t("settings.removeFromProject")}
                </button>
                <button type="button" aria-label={t("settings.removeMember", { name: m.name })} className="px-1 text-text-muted opacity-0 group-hover:opacity-100 hover:text-danger" onClick={() => remove(m.id, m.name)}>
                  ✕
                </button>
              </>
            )}
          </li>
        ))}
      </ul>
      <form onSubmit={(e) => (e.preventDefault(), void add())} className="mt-2 flex items-center gap-2">
        <input aria-label={t("settings.newMember")} placeholder={t("settings.newMember")} value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} className="h-8 w-48 rounded-md border border-border-strong bg-bg px-2 text-[13px]" />
        <input aria-label={t("settings.newMemberRole")} placeholder={t("settings.role")} value={form.role} onChange={(e) => setForm({ ...form, role: e.target.value })} className="h-8 w-32 rounded-md border border-border-strong bg-bg px-2 text-[13px]" />
        <Button type="submit" disabled={!form.name.trim()}>
          {t("settings.addMember")}
        </Button>
        {others.length > 0 && (
          <select aria-label={t("settings.addExisting")} value="" onChange={(e) => e.target.value && act((a) => a.addMemberToProject(projectId, e.target.value))} className="h-8 rounded-md border border-border-strong bg-bg px-1 text-[13px]">
            <option value="">{t("settings.addExisting")}</option>
            {others.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </select>
        )}
      </form>
    </Section>
  );
}

export function SettingsPage() {
  const { theme, setTheme } = useTheme();
  const projectId = useProjectId();
  const project = useProject().data;

  return (
    <div className="max-w-[760px] pb-10">
      <PageTitle>{t("settings.title")}</PageTitle>
      {project && projectId && (
        <>
          <ProjectSection project={project} />
          <StatesSection projectId={projectId} />
          <MembersSection projectId={projectId} />
        </>
      )}
      <fieldset className="mt-10 border-0 p-0">
        <legend className="mb-2 text-sm font-semibold">{t("settings.theme")}</legend>
        <div className="inline-flex gap-0.5 rounded-lg bg-hover p-0.5">
          {themes.map((value) => (
            <label
              key={value}
              className={`cursor-pointer rounded-md px-3 py-1 text-[13px] font-medium ${
                theme === value ? "bg-bg text-text shadow-sm" : "text-text-muted"
              }`}
            >
              <input
                type="radio"
                name="theme"
                value={value}
                checked={theme === value}
                onChange={() => setTheme(value)}
                className="sr-only"
              />
              {t(`settings.theme.${value}`)}
            </label>
          ))}
        </div>
      </fieldset>
    </div>
  );
}
