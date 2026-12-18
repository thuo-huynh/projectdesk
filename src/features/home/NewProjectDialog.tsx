import { useState } from "react";
import { useNavigate } from "react-router";

import { useAction, useWorkspace } from "../../app/workspace";
import { Button, Dialog, Field, inputClass } from "../../components/ui";
import { t } from "../../i18n";

export function NewProjectDialog({ onClose }: { onClose: () => void }) {
  const act = useAction();
  const navigate = useNavigate();
  const { setProjectId } = useWorkspace();
  const [form, setForm] = useState({ name: "", key: "", client: "", startDate: "", endDate: "" });
  const set = (k: keyof typeof form) => (e: React.ChangeEvent<HTMLInputElement>) => setForm({ ...form, [k]: e.target.value });
  const create = async () => {
    const project = await act((a) =>
      a.createProject({ ...form, client: form.client || null, startDate: form.startDate || null, endDate: form.endDate || null }),
    );
    if (project) {
      setProjectId(project.id);
      onClose();
      navigate("/");
    }
  };
  return (
    <Dialog title={t("newProject.title")} onClose={onClose}>
      <form onSubmit={(e) => (e.preventDefault(), void create())}>
        <Field label={t("newProject.name")}>
          <input autoFocus className={inputClass} value={form.name} onChange={set("name")} />
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label={t("newProject.key")}>
            <input className={inputClass} value={form.key} maxLength={6} onChange={(e) => setForm({ ...form, key: e.target.value.toUpperCase() })} />
          </Field>
          <Field label={t("newProject.client")}>
            <input className={inputClass} value={form.client} onChange={set("client")} />
          </Field>
          <Field label={t("newProject.start")}>
            <input type="date" className={inputClass} value={form.startDate} onChange={set("startDate")} />
          </Field>
          <Field label={t("newProject.end")}>
            <input type="date" className={inputClass} value={form.endDate} onChange={set("endDate")} />
          </Field>
        </div>
        <div className="mt-4 flex justify-end gap-2">
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" disabled={!form.name.trim() || form.key.length < 2}>
            {t("newProject.create")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
