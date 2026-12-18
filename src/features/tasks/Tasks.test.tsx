import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { callsTo, fakeApi } from "../../test/fakeApi";
import { renderApp } from "../../test/renderApp";

const row = (name: RegExp) => screen.findByRole("row", { name });

describe("work items (phase 2)", () => {
  test("quick create with C gives the next key, and keys never repeat after a delete", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/tasks" });
    await row(/MBK-1 Transfer design/);

    await user.keyboard("c");
    const dialog = await screen.findByRole("dialog", { name: "New task" });
    await user.type(within(dialog).getByLabelText("Title"), "Login screen{Enter}");
    expect(await row(/MBK-7 Login screen/)).toBeInTheDocument();

    // The detail panel of the new task opens; delete it, then create another.
    const panel = await screen.findByRole("complementary", { name: "Details of MBK-7" });
    await user.click(within(panel).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.queryByRole("row", { name: /MBK-7/ })).not.toBeInTheDocument());

    await user.type(screen.getByLabelText("+ Add task"), "Logout{Enter}");
    expect(await row(/MBK-8 Logout/)).toBeInTheDocument();
  });

  test("an edit in the detail panel shows at once in the list, and the change history records it", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/tasks" });
    await user.click(await screen.findByText("MBK-1"));

    const panel = await screen.findByRole("complementary", { name: "Details of MBK-1" });
    await user.click(within(panel).getByRole("button", { name: "Title" }));
    const input = within(panel).getByRole("textbox", { name: "Title" });
    await user.clear(input);
    await user.type(input, "Transfer design v2{Enter}");

    expect(await row(/MBK-1 Transfer design v2/)).toBeInTheDocument();
    await user.click(await within(panel).findByRole("button", { name: /View 2 changes/ }));
    expect(within(panel).getByText(/Transfer design → Transfer design v2/)).toBeInTheDocument();
  });

  test("the detail panel keeps secondary fields behind + More fields", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/tasks" });
    await user.click(await screen.findByText("MBK-1"));
    const panel = await screen.findByRole("complementary", { name: "Details of MBK-1" });

    expect(within(panel).getByText("6h / 8h estimate")).toBeInTheDocument();
    expect(within(panel).queryByRole("combobox", { name: "Priority" })).not.toBeInTheDocument();
    await user.click(within(panel).getByRole("button", { name: "+ More fields" }));
    expect(within(panel).getByRole("combobox", { name: "Priority" })).toBeInTheDocument();
  });

  test("Ctrl+K finds a task by key and opens it", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/" });
    await screen.findByRole("heading", { level: 1, name: "Mobile Banking · ABC Bank" });

    await user.keyboard("{Control>}k{/Control}");
    await user.type(await screen.findByRole("textbox", { name: "Search commands and tasks" }), "mbk-3{Enter}");
    expect(await screen.findByRole("complementary", { name: "Details of MBK-3" })).toBeInTheDocument();
  });

  test("number keys switch section", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/" });
    await screen.findByRole("heading", { level: 1, name: "Mobile Banking · ABC Bank" });
    await user.keyboard("2");
    expect(await screen.findByRole("heading", { level: 1, name: "Tasks" })).toBeInTheDocument();
    await user.keyboard("4");
    expect(await screen.findByRole("heading", { level: 1, name: "Team" })).toBeInTheDocument();
  });
});

describe("List and Board (phase 3)", () => {
  test("the Late quick filter keeps Overdue and Late start, and the filter carries over to the Board", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/tasks" });
    await row(/MBK-1 /);

    await user.click(screen.getByRole("button", { name: "Late" }));
    const table = screen.getByRole("table", { name: "Tasks" });
    expect(within(table).getAllByRole("row").filter((r) => /MBK-\d/.test(r.getAttribute("aria-label") ?? "")).map((r) => r.getAttribute("aria-label"))).toEqual([
      "MBK-2 Bug: OTP on first login",
      "MBK-3 Internal transfer API",
    ]);

    await user.click(screen.getByRole("radio", { name: "Board" }));
    expect(screen.getAllByRole("article").map((a) => a.getAttribute("aria-label"))).toEqual(["MBK-2 Bug: OTP on first login", "MBK-3 Internal transfer API"]);
  });

  test("grouping by assignee shows one group per person", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/tasks" });
    await row(/MBK-1 /);
    await user.selectOptions(screen.getByRole("combobox", { name: "Group by" }), "assignee");
    expect(screen.getByRole("button", { name: "Collapse or expand Tuấn Lê" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Collapse or expand Unassigned" })).toBeInTheDocument();
  });

  test("editing a cell in place saves it", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/tasks" });
    await row(/MBK-1 /);
    await user.click(screen.getByRole("button", { name: "Spent hours of MBK-1" }));
    const input = screen.getByRole("spinbutton", { name: "Spent hours of MBK-1" });
    await user.clear(input);
    await user.type(input, "7{Enter}");
    await waitFor(() => expect(callsTo(api, "updateWorkItem")).toContainEqual(["i1", { field: "spentHours", value: 7 }]));
  });

  test("bulk actions change the state of every selected row", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/tasks" });
    await row(/MBK-1 /);
    await user.click(screen.getByRole("checkbox", { name: "Select MBK-2" }));
    await user.click(screen.getByRole("checkbox", { name: "Select MBK-3" }));
    const bar = screen.getByRole("toolbar", { name: "Bulk actions" });
    expect(within(bar).getByText("2 selected")).toBeInTheDocument();
    await user.selectOptions(within(bar).getByRole("combobox", { name: "Set status" }), "In progress");
    await waitFor(() => expect(callsTo(api, "updateWorkItems")).toEqual([[["i2", "i3"], { field: "state", value: "p1-progress" }]]));
  });

  test("a saved view brings back its grouping and filter", async () => {
    const user = userEvent.setup();
    renderApp({ path: "/tasks" });
    await row(/MBK-1 /);
    await user.click(screen.getByRole("button", { name: "Late" }));
    await user.selectOptions(screen.getByRole("combobox", { name: "Group by" }), "state");
    await user.click(screen.getByRole("button", { name: "Save view" }));
    await user.type(screen.getByRole("textbox", { name: "View name" }), "Late by state{Enter}");

    await user.click(screen.getByRole("button", { name: "Clear filter" }));
    await user.selectOptions(screen.getByRole("combobox", { name: "Group by" }), "none");
    await user.selectOptions(await screen.findByRole("combobox", { name: "Saved views" }), await screen.findByRole("option", { name: "Late by state" }));

    expect(screen.getByRole("button", { name: "Late" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("combobox", { name: "Group by" })).toHaveValue("state");
  });

  test("dropping a card in Done moves it there, and Undo moves it back", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/tasks" });
    await user.click(await screen.findByRole("radio", { name: "Board" }));
    const card = await screen.findByRole("article", { name: "MBK-3 Internal transfer API" });
    const done = screen.getByRole("region", { name: "Done" });

    const data = new Map<string, string>();
    const dataTransfer = { setData: (k: string, v: string) => data.set(k, v), getData: (k: string) => data.get(k) ?? "", effectAllowed: "" };
    fireEvent.dragStart(card, { dataTransfer });
    fireEvent.dragOver(done, { dataTransfer });
    fireEvent.drop(done, { dataTransfer });

    expect(await within(done).findByRole("article", { name: "MBK-3 Internal transfer API" })).toBeInTheDocument();
    expect(api.data.items.find((i) => i.id === "i3")!.actualEnd).toBe("2026-12-15");

    await user.click(await screen.findByRole("button", { name: "Undo" }));
    expect(await within(screen.getByRole("region", { name: "Todo" })).findByRole("article", { name: "MBK-3 Internal transfer API" })).toBeInTheDocument();
    expect(api.data.items.find((i) => i.id === "i3")!.actualEnd).toBeNull();
  });

  test("2,000 work items render only the rows in view", async () => {
    const api = fakeApi();
    const base = api.data.items[0]!;
    for (let n = 0; n < 2000; n++) api.data.items.push({ ...base, id: `x${n}`, seq: 100 + n, key: `MBK-${100 + n}`, title: `Row ${n}`, parentId: null });
    renderApp({ api, path: "/tasks" });
    await row(/MBK-1 /);
    const rows = within(screen.getByRole("table", { name: "Tasks" })).getAllByRole("row");
    expect(rows.length).toBeLessThan(100);
    expect(screen.getByText("2006 of 2006")).toBeInTheDocument();
  });
});

describe("CSV export", () => {
  test("exports the current view to the chosen file", async () => {
    const user = userEvent.setup();
    const api = fakeApi();
    renderApp({ api, path: "/tasks" });
    await row(/MBK-1 /);
    await user.click(screen.getByRole("button", { name: "Late" }));
    await act(() => user.click(screen.getByRole("button", { name: "Export CSV" })));

    await waitFor(() => expect(callsTo(api, "writeFile")).toHaveLength(1));
    const [path, bytes] = callsTo(api, "writeFile")[0] as [string, Uint8Array];
    const text = new TextDecoder().decode(bytes);
    expect(path).toBe("/home/pm/tasks.csv");
    expect(text.split("\r\n").filter(Boolean)).toHaveLength(3);
    expect(text).toContain("MBK-2,Bug,Bug: OTP on first login,Todo,Tuấn Lê");
  });
});
