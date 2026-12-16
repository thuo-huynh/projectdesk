import type { ReactNode } from "react";

import { t } from "../i18n";

export function PageTitle({ children }: { children: ReactNode }) {
  return <h1 className="m-0 text-[22px] font-semibold tracking-tight">{children}</h1>;
}

export function ComingSoon({ phase }: { phase: number }) {
  return <p className="mt-2 text-sm text-text-muted">{t("comingSoon", { phase })}</p>;
}
