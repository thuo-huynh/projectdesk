// "C" opens this: type a title, press Enter (SPEC 4.3).
import { useState } from "react";

import { useAction, useWorkspace } from "../../app/workspace";
import { Button, Dialog, Field, inputClass } from "../../components/ui";
import { t } from "../../i18n";
import { WORK_ITEM_TYPES, type WorkItemType } from "../../lib/api";

export function QuickCreate() {
  const act = useAction();
  const { projectId, setQuickCreate, openItem } = useWorkspace();
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState<WorkItemType>("task");
  const close = () => setQuickCreate(false);
  const create = async () => {
    if (!projectId || !title.trim()) return;
    const item = await act((a) => a.createWorkItem(projectId, { title, kind }));
    close();
    if (item) openItem(item.id);
  };
  return (
    <Dialog title={t("quickCreate.title")} onClose={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void create();
        }}
      >
        <Field label={t("field.title")}>
          <input autoFocus className={inputClass} value={title} onChange={(e) => setTitle(e.target.value)} />
        </Field>
        <Field label={t("field.type")}>
          <select className={inputClass} value={kind} onChange={(e) => setKind(e.target.value as WorkItemType)}>
            {WORK_ITEM_TYPES.map((k) => (
              <option key={k} value={k}>
                {t(`type.${k}`)}
              </option>
            ))}
          </select>
        </Field>
        <div className="mt-4 flex justify-end gap-2">
          <Button onClick={close}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" disabled={!title.trim()}>
            {t("quickCreate.create")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
