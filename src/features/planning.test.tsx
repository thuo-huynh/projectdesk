// Timeline (phase 5), Sprints (phase 6), Team planner and Overview (phase 7).
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { callsTo, fakeApi } from "../test/fakeApi";
import { renderApp } from "../test/renderApp";

describe("Timeline (phase 5)", () => {
  test("dragging a bar moves the task, pushes its successor, and Undo restores every date", async () => {
    const user = userEvent.setup();
    localStorage.setItem("projectdesk.tasksView", "timeline");
    const api = fakeApi();
    renderApp({ api, path: "/tasks" });
    const grid = await screen.findByRole("grid", { name: "Timeline" });
    // MBK-1 has started, so its bar shows the actual period; drag it by its planned dates.
    const bar = await within(grid).findByLabelText(/^MBK-1 from/);

    fireEvent.pointerDown(bar, { clientX: 100, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(grid, { clientX: 100 + 28 * 10, clientY: 10, pointerId: 1 });
    // The actual bar stays put; an outline shows where the plan goes.
    expect(within(grid).getByLabelText(/^MBK-1 from/)).toBe(bar);
    expect(within(grid).getByLabelText("New plan for MBK-1")).toBeInTheDocument();
    fireEvent.pointerUp(grid, { clientX: 100 + 28 * 10, clientY: 10, pointerId: 1 });

    await waitFor(() => expect(callsTo(api, "moveWorkItem")).toEqual([["i1", "2026-12-24", "2026-12-25"]]));
    const i3 = () => api.data.items.find((i) => i.id === "i3")!;
    expect(i3().plannedStart).toBe("2026-12-26");
    expect(await screen.findByText("Moved the plan of MBK-1 and pushed 1 tasks after it")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(i3().plannedStart).toBe("2026-12-10"));
    expect(api.data.items.find((i) => i.id === "i1")!.plannedStart).toBe("2026-12-14");
  });

  test("Ctrl + mouse wheel zooms the timeline out and back in", async () => {
    localStorage.setItem("projectdesk.tasksView", "timeline");
    renderApp({ api: fakeApi(), path: "/tasks" });
    const grid = await screen.findByRole("grid", { name: "Timeline" });
    const zoom = screen.getByRole("radiogroup", { name: "Zoom" });
    fireEvent.wheel(grid, { deltaY: 100, ctrlKey: true });
    expect(within(zoom).getByRole("radio", { name: "Week" })).toBeChecked();
    fireEvent.wheel(grid, { deltaY: -100, ctrlKey: true });
    expect(within(zoom).getByRole("radio", { name: "Day" })).toBeChecked();
  });

  test("a dependency that would make a cycle is refused with a message", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/tasks" });
    await user.click(await screen.findByText("MBK-3"));
    const panel = await screen.findByRole("complementary", { name: "Details of MBK-3" });
    expect(within(panel).getByRole("button", { name: /MBK-1 Transfer design/ })).toBeInTheDocument();

    // MBK-1 → MBK-3 exists; making MBK-3 come before MBK-1 would close a loop.
    await user.click(screen.getAllByText("MBK-1")[0]!);
    const first = await screen.findByRole("complementary", { name: "Details of MBK-1" });
    await user.click(within(first).getByRole("button", { name: "+ Add dependency" }));
    await user.selectOptions(within(first).getByRole("combobox", { name: "+ Add dependency" }), "MBK-3 Internal transfer API");
    expect(await screen.findByRole("alert")).toHaveTextContent("That dependency would make a cycle");
  });
});

describe("Sprints (phase 6)", () => {
  test("shows points left, done and scope, with the mid-sprint step, and switches the burndown to task count", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/sprints" });

    expect(await screen.findByRole("heading", { level: 1, name: "Sprint 4" })).toBeInTheDocument();
    expect(screen.getByText("Client signs off the transfer design")).toBeInTheDocument();
    expect(await screen.findByText("points left")).toBeInTheDocument();
    // 5 + 3 + 8 + 2 points in the sprint, 2 of them done.
    expect(screen.getByText("16")).toBeInTheDocument();
    expect(screen.getByText("+3 mid-sprint")).toBeInTheDocument();
    expect(screen.getByText("5 days left", { exact: false })).toBeInTheDocument();
    expect(screen.getByRole("listitem", { name: "Tuấn Lê" })).toHaveTextContent("0/11");

    await user.click(screen.getByRole("radio", { name: "Tasks" }));
    expect(await screen.findByText("tasks left")).toBeInTheDocument();
    expect(callsTo(api, "getBurndown")).toContainEqual(["s4", "items"]);
  });

  test("completing a sprint asks where unfinished tasks go", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/sprints" });
    await user.click(await screen.findByRole("button", { name: "Complete sprint" }));

    const dialog = screen.getByRole("dialog", { name: "Complete Sprint 4" });
    expect(within(dialog).getByText("3 tasks are not done. Where should they go?")).toBeInTheDocument();
    expect(within(dialog).getByRole("radio", { name: "Move them to the next sprint" })).toBeChecked();
    await user.click(within(dialog).getByRole("radio", { name: "Move them back to the backlog" }));
    await user.click(within(dialog).getByRole("button", { name: "Complete sprint" }));

    await waitFor(() => expect(callsTo(api, "completeSprint")).toEqual([["s4", "backlog"]]));
    expect(await screen.findByText("Completed Sprint 4; moved 3 unfinished tasks")).toBeInTheDocument();
  });

  test("a new sprint starts the day after the last one", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/sprints" });
    await user.click(await screen.findByRole("button", { name: "Switch sprint" }));
    await user.click(screen.getByRole("menuitem", { name: "New sprint" }));
    const dialog = screen.getByRole("dialog", { name: "New sprint" });
    expect(within(dialog).getByLabelText("Start")).toHaveValue("2027-01-04");
    await user.click(within(dialog).getByRole("button", { name: "Create sprint" }));
    await waitFor(() => expect(callsTo(api, "createSprint")).toEqual([["p1", { name: "Sprint 3", goal: null, startDate: "2027-01-04", endDate: "2027-01-17" }]]));
  });
});

describe("Team planner (phase 7)", () => {
  test("load over capacity shows red, above 80% amber, otherwise muted", async () => {
    renderApp({ path: "/team" });
    const row = async (name: string) => within(await screen.findByRole("row", { name })).findByText(/%$/);
    expect(await row("Tuấn Lê")).toHaveClass("text-danger");
    expect(await row("Hà Phương")).toHaveClass("text-warning");
    expect(await row("Minh Anh")).toHaveClass("text-text-muted");
  });

  test("dragging a card onto another row gives the task to that member, with Undo", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/team" });
    const card = await screen.findByRole("button", { name: "MBK-3 Internal transfer API" });
    const target = screen.getByRole("row", { name: "Hà Phương" });

    fireEvent.pointerDown(card, { clientX: 300, clientY: 10 });
    fireEvent.pointerMove(target, { clientX: 300, clientY: 80 });
    fireEvent.pointerUp(target, { clientX: 300, clientY: 80 });

    await waitFor(() => expect(callsTo(api, "updateWorkItem")).toEqual([["i3", { field: "assignee", value: "m3" }]]));
    expect(await within(screen.getByRole("row", { name: "Hà Phương" })).findByRole("button", { name: "MBK-3 Internal transfer API" })).toBeInTheDocument();
    expect(callsTo(api, "moveWorkItem")).toEqual([]);

    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(api.data.items.find((i) => i.id === "i3")!.assigneeId).toBe("m2"));
  });

  test("the Unassigned list holds open work with nobody on it", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/team" });
    await user.click(await screen.findByRole("button", { name: /Unassigned/ }));
    const list = screen.getByRole("list", { name: "Unassigned" });
    expect(within(list).getAllByRole("listitem").map((li) => li.textContent)).toEqual(["MBK-4Client sign-off", "MBK-6Fund transfer screen"]);
  });
});

describe("Overview and Home (phase 7)", () => {
  test("the four numbers match the List with the same filter", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/" });
    expect(await screen.findByText("17%")).toBeInTheDocument();
    expect(screen.getByText("Late tasks").nextSibling).toHaveTextContent("2");
    expect(screen.getByText("9h")).toBeInTheDocument();
    expect(screen.getByText("of 10h estimate")).toBeInTheDocument();
    expect(screen.getByText("Client sign-off")).toBeInTheDocument();
    const attention = screen.getByRole("heading", { name: "Needs attention" }).parentElement!;
    expect(within(attention).getAllByRole("button").map((b) => b.textContent)).toEqual([
      expect.stringContaining("Bug: OTP on first login"),
      expect.stringContaining("Internal transfer API"),
    ]);

    await user.click(screen.getByRole("link", { name: "Tasks" }));
    await user.click(await screen.findByRole("button", { name: "Late" }));
    expect(screen.getByText("2 of 6")).toBeInTheDocument();
  });

  test("Home lists every project and opens one", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/home" });
    const row = await screen.findByRole("row", { name: /Mobile Banking/ });
    expect(row).toHaveTextContent("17%");
    expect(row).toHaveTextContent("Client sign-off");
    await user.click(row);
    expect(await screen.findByRole("heading", { level: 1, name: "Mobile Banking · ABC Bank" })).toBeInTheDocument();
  });
});
