import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { fakeApi, sampleData } from "../test/fakeApi";
import { renderApp } from "../test/renderApp";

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
  renderApp({ api: fakeApi({ ...sampleData(), projects: [] }) });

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
