import { ComingSoon, PageTitle } from "../../components/PageTitle";
import { t } from "../../i18n";

export function TasksPage() {
  return (
    <>
      <PageTitle>{t("tasks.title")}</PageTitle>
      <ComingSoon phase={3} />
    </>
  );
}
