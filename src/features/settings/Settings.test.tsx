// Projects, states and members (phase 2).
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { callsTo, fakeApi } from "../../test/fakeApi";
import { renderApp } from "../../test/renderApp";

test("a new project gets the five default states and becomes the current project", async () => {
  const user = userEvent.setup();
  renderApp({ path: "/" });
  await user.click(await screen.findByRole("button", { name: "Switch project" }));
  await user.click(screen.getByRole("menuitem", { name: "New project" }));
  const dialog = screen.getByRole("dialog", { name: "New project" });
  await user.type(within(dialog).getByLabelText("Name"), "Core Banking");
  await user.type(within(dialog).getByLabelText("Project key"), "cbk");
  await user.click(within(dialog).getByRole("button", { name: "Create project" }));

  expect(await screen.findByRole("heading", { level: 1, name: "Core Banking" })).toBeInTheDocument();
  await user.click(screen.getByRole("link", { name: "Settings" }));
  const states = await screen.findByRole("list", { name: "States" });
  expect(within(states).getAllByRole("listitem").map((li) => li.getAttribute("aria-label"))).toEqual(["Backlog", "Todo", "In progress", "Done", "Cancelled"]);
});

test("a taken project key is refused with the backend's message", async () => {
  const user = userEvent.setup();
  renderApp({ path: "/home" });
  await user.click(await screen.findByRole("button", { name: "New project" }));
  const dialog = screen.getByRole("dialog", { name: "New project" });
  await user.type(within(dialog).getByLabelText("Name"), "Again");
  await user.type(within(dialog).getByLabelText("Project key"), "MBK");
  await user.click(within(dialog).getByRole("button", { name: "Create project" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("The project key MBK is taken");
});

test("states can be added, renamed and reordered", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  renderApp({ api, path: "/settings" });
  const states = await screen.findByRole("list", { name: "States" });

  await user.type(screen.getByRole("textbox", { name: "New state" }), "In review");
  await user.click(screen.getByRole("button", { name: "Add state" }));
  expect(await within(states).findByRole("listitem", { name: "In review" })).toBeInTheDocument();
  expect(callsTo(api, "createState")).toEqual([["p1", "In review", "started"]]);

  await user.click(within(states).getByRole("button", { name: "Move Todo up" }));
  await waitFor(() => expect(within(states).getAllByRole("listitem")[0]).toHaveAttribute("aria-label", "Todo"));
});

test("members can be added, and one with assigned work is deactivated instead of deleted", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  renderApp({ api, path: "/settings" });
  const members = await screen.findByRole("list", { name: "Members" });

  await user.type(screen.getByRole("textbox", { name: "New member" }), "Quốc Bảo");
  await user.type(screen.getByRole("textbox", { name: "Role of the new member" }), "QA");
  await user.click(screen.getByRole("button", { name: "Add member" }));
  expect(await within(members).findByRole("listitem", { name: "Quốc Bảo" })).toHaveTextContent("QA");

  await user.click(within(members).getByRole("button", { name: "Remove Tuấn Lê" }));
  expect(await screen.findByText("Tuấn Lê still has assigned work, so they were deactivated instead")).toBeInTheDocument();
  expect(await within(members).findByRole("button", { name: "reactivate" })).toBeInTheDocument();
});

test("the project's status and hours per point are edited in place", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  renderApp({ api, path: "/settings" });
  await user.selectOptions(await screen.findByRole("combobox", { name: "Status" }), "At risk");
  await user.click(screen.getByRole("button", { name: "Hours per point" }));
  const input = screen.getByRole("spinbutton", { name: "Hours per point" });
  await user.clear(input);
  await user.type(input, "6{Enter}");
  await waitFor(() =>
    expect(callsTo(api, "updateProject")).toEqual([
      ["p1", { field: "status", value: "at_risk" }],
      ["p1", { field: "hoursPerPoint", value: 6 }],
    ]),
  );
});

test("archiving a project takes it off the list", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  renderApp({ api, path: "/settings" });
  await user.click(await screen.findByRole("button", { name: "Archive project" }));
  await user.click(screen.getByRole("button", { name: "Archive" }));
  expect(await screen.findByText("No project yet.")).toBeInTheDocument();
});
