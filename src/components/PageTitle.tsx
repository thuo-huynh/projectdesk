import type { ReactNode } from "react";

export function PageTitle({ children }: { children: ReactNode }) {
  return <h1 className="m-0 text-[22px] font-semibold tracking-tight">{children}</h1>;
}
