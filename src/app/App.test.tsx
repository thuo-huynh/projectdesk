import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";

import type { Api, ProjectSummary } from "../lib/api";
import { AppRoutes } from "./AppRoutes";
import { Providers } from "./Providers";

const sampleProject: ProjectSummary = {
  id: "p1",
  key: "MBK",
  name: "Mobile Banking · ABC Bank",
  client: "ABC Bank",
  status: "on_track",
  startDate: "2026-12-01",
  endDate: "2027-01-08",
};

function fakeApi(projects: ProjectSummary[] = [sampleProject]): Api {
  return { listProjects: async () => projects };
}

function renderApp({ api = fakeApi(), path = "/" }: { api?: Api; path?: string } = {}) {
  return render(
    <Providers api={api}>
      <MemoryRouter initialEntries={[path]}>
        <AppRoutes />
      </MemoryRouter>
    </Providers>,
  );
}

test("the sidebar moves between the main sections", async () => {
  const user = userEvent.setup();
  renderApp();

  await user.click(screen.getByRole("link", { name: "Tasks" }));
  expect(screen.getByRole("heading", { level: 1, name: "Tasks" })).toBeInTheDocument();

  await user.click(screen.getByRole("link", { name: "Team" }));
  expect(screen.getByRole("heading", { level: 1, name: "Team" })).toBeInTheDocument();
});

test("the overview shows the project from the backend", async () => {
  renderApp();

  expect(await screen.findByRole("heading", { level: 1, name: "Mobile Banking · ABC Bank" })).toBeInTheDocument();
  expect(screen.getByText("Client: ABC Bank")).toBeInTheDocument();
  expect(screen.getByText("On track")).toBeInTheDocument();
});

test("the overview says so when there is no project yet", async () => {
  renderApp({ api: fakeApi([]) });

  expect(await screen.findByText("No project yet.")).toBeInTheDocument();
});

test("the chosen theme applies at once and is remembered next time the app opens", async () => {
  const user = userEvent.setup();
  const first = renderApp({ path: "/settings" });

  await user.click(screen.getByRole("radio", { name: "Dark" }));
  expect(document.documentElement).toHaveAttribute("data-theme", "dark");

  first.unmount();
  document.documentElement.removeAttribute("data-theme");
  renderApp({ path: "/settings" });

  expect(document.documentElement).toHaveAttribute("data-theme", "dark");
  expect(screen.getByRole("radio", { name: "Dark" })).toBeChecked();
});

test("the sidebar shows the current project in the project switcher", async () => {
  renderApp({ path: "/tasks" });
  const nav = screen.getByRole("navigation");
  expect(await within(nav).findByRole("button", { name: /switch project/i })).toHaveTextContent("Mobile Banking · ABC Bank");
});
