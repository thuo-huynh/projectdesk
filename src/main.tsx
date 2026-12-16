import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { HashRouter } from "react-router";

import { AppRoutes } from "./app/AppRoutes";
import { Providers } from "./app/Providers";
import { tauriApi } from "./lib/api";
import "./styles/index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Providers api={tauriApi}>
      <HashRouter>
        <AppRoutes />
      </HashRouter>
    </Providers>
  </StrictMode>,
);
