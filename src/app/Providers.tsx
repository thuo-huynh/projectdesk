import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createContext, useCallback, useContext, useLayoutEffect, useMemo, useState, type ReactNode } from "react";

import type { Api } from "../lib/api";
import { applyTheme, readTheme, type Theme } from "../lib/theme";

const ApiContext = createContext<Api | null>(null);
const ThemeContext = createContext<{ theme: Theme; setTheme: (theme: Theme) => void } | null>(null);

export function Providers({ api, children }: { api: Api; children: ReactNode }) {
  const [queryClient] = useState(() => new QueryClient({ defaultOptions: { queries: { retry: false } } }));
  const [theme, setThemeState] = useState<Theme>(readTheme);

  useLayoutEffect(() => applyTheme(theme, { remember: false }), [theme]);

  const setTheme = useCallback((next: Theme) => {
    applyTheme(next);
    setThemeState(next);
  }, []);
  const themeValue = useMemo(() => ({ theme, setTheme }), [theme, setTheme]);

  return (
    <ApiContext.Provider value={api}>
      <ThemeContext.Provider value={themeValue}>
        <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
      </ThemeContext.Provider>
    </ApiContext.Provider>
  );
}

export function useApi(): Api {
  const api = useContext(ApiContext);
  if (!api) throw new Error("useApi must be used inside <Providers>");
  return api;
}

export function useTheme() {
  const value = useContext(ThemeContext);
  if (!value) throw new Error("useTheme must be used inside <Providers>");
  return value;
}
