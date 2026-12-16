import { ComingSoon, PageTitle } from "../../components/PageTitle";
import { t } from "../../i18n";

export function TeamPage() {
  return (
    <>
      <PageTitle>{t("team.title")}</PageTitle>
      <ComingSoon phase={7} />
    </>
  );
}
