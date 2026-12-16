import { ComingSoon, PageTitle } from "../../components/PageTitle";
import { t } from "../../i18n";

export function SyncPage() {
  return (
    <>
      <PageTitle>{t("sync.title")}</PageTitle>
      <ComingSoon phase={4} />
    </>
  );
}
