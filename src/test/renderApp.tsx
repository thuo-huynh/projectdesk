import { render } from "@testing-library/react";
import { MemoryRouter } from "react-router";

import { AppRoutes } from "../app/AppRoutes";
import { Providers } from "../app/Providers";
import type { Api } from "../lib/api";
import { fakeApi } from "./fakeApi";

/** Renders the whole app at `path` against a fake backend, as the user would see it. */
export function renderApp({ api = fakeApi(), path = "/" }: { api?: Api; path?: string } = {}) {
  return render(
    <Providers api={api}>
      <MemoryRouter initialEntries={[path]}>
        <AppRoutes />
      </MemoryRouter>
    </Providers>,
  );
}
