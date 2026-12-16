import { ComingSoon, PageTitle } from "../../components/PageTitle";
import { t } from "../../i18n";

export function SprintsPage() {
  return (
    <>
      <PageTitle>{t("sprints.title")}</PageTitle>
      <ComingSoon phase={6} />
    </>
  );
}
