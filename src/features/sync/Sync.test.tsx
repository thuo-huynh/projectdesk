// Excel sync screen and the import wizard (phase 4). The merge itself is tested in the core
// (crates/core/tests/excel_sync.rs); these check the PM sees and decides what SPEC 6 asks.
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { SyncPlan } from "../../lib/api";
import { callsTo, EMPTY_PLAN, fakeApi } from "../../test/fakeApi";
import { renderApp } from "../../test/renderApp";

const LINK = { filePath: "C:\\Users\\pm\\MobileBanking-ABC.xlsx", sheetName: "Work items", lastSyncAt: "2026-12-15T10:42:00+07:00", autoSync: false };

function linkedApi(plan: Partial<SyncPlan>, state: "fileChanged" | "synced" | "bothChanged" = "bothChanged") {
  const api = fakeApi();
  api.data.sync.p1 = { state, link: { ...LINK }, message: null };
  api.syncPreview = async () => ({ ...EMPTY_PLAN, ...plan });
  return api;
}

const PLAN: Partial<SyncPlan> = {
  toApp: [{ key: "MBK-1", title: "Transfer design", field: "title", from: "Transfer design", to: "Transfer design (v2)" }],
  toExcel: [{ key: "MBK-2", title: "Bug: OTP on first login", field: "plannedEnd", from: "2026-12-12", to: "2026-12-19" }],
  conflicts: [{ id: "MBK-3:plannedEnd", key: "MBK-3", title: "Internal transfer API", field: "plannedEnd", app: "2026-12-30", excel: "2027-01-02", base: "2026-12-24" }],
  errors: [{ row: 18, key: "MBK-9", message: "Unknown status \"Pending review\"" }],
  proposedDeletes: [{ key: "MBK-6", title: "Fund transfer screen" }],
};

test("the preview counts changes per direction, lists conflicts, skipped rows and an unticked delete", async () => {
  const user = userEvent.setup();
  renderApp({ api: linkedApi(PLAN), path: "/excel" });

  expect(await screen.findByText("2 changes will be applied. 1 fields were changed on both sides.")).toBeInTheDocument();
  expect(screen.getByText("MobileBanking-ABC.xlsx")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /View 2 changes · 1 from Excel, 1 from the app/ }));
  expect(screen.getByText("App → Excel").nextSibling).toHaveTextContent("MBK-2 Bug: OTP on first login · Planned end: Dec 12, 2026 → Dec 19, 2026");

  const conflict = screen.getByRole("radiogroup", { name: "Internal transfer API · Planned end" });
  expect(within(conflict).getByRole("radio", { name: "App: Dec 30, 2026" })).toBeInTheDocument();
  expect(within(conflict).getByRole("radio", { name: "Excel: Jan 2, 2027" })).toBeInTheDocument();
  expect(screen.getByText("Skipped row 18:")).toBeInTheDocument();
  expect(screen.getByRole("checkbox", { name: 'Delete "Fund transfer screen" (removed from the file)' })).not.toBeChecked();
  expect(within(conflict).getByRole("radio", { name: "Excel: Jan 2, 2027" })).toBeChecked();
  expect(screen.getByRole("button", { name: "Apply" })).toBeEnabled();
});

test("Excel wins a conflict unless the PM picks the app; a delete left unticked is not sent", async () => {
  const user = userEvent.setup();
  const api = linkedApi(PLAN);
  const applied: unknown[] = [];
  api.applySync = async (projectId, decisions) => {
    applied.push([projectId, decisions]);
    return { ...EMPTY_PLAN, toApp: PLAN.toApp!, toExcel: PLAN.toExcel!, backupPath: "C:\\Users\\pm\\MobileBanking-ABC.backup-20261215-104500.xlsx" };
  };
  renderApp({ api, path: "/excel" });

  await user.click(await screen.findByRole("button", { name: "Apply" }));
  await waitFor(() => expect(applied).toEqual([["p1", { conflicts: { "MBK-3:plannedEnd": "keepExcel" }, deleteKeys: [] }]]));
  expect(await screen.findByText("Synced. 2 changes applied.")).toBeInTheDocument();
  expect(screen.getByText("Backup: MobileBanking-ABC.backup-20261215-104500.xlsx")).toBeInTheDocument();
});

test("a locked file shows the error and offers to try again", async () => {
  const api = linkedApi({});
  api.syncPreview = async () => {
    throw new Error("The file is open in Excel. Close it in Excel and try again.");
  };
  renderApp({ api, path: "/excel" });
  expect(await screen.findByRole("alert")).toHaveTextContent("Close it in Excel and try again");
  expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
});

test("a renamed Title column is mapped again and sync carries on (SPEC 6.4)", async () => {
  const user = userEvent.setup();
  const api = linkedApi({});
  let remapped = false;
  api.syncPreview = async () => {
    if (!remapped) throw new Error("The Title column is missing. Reopen the column mapping.");
    return { ...EMPTY_PLAN, upToDate: true };
  };
  api.linkedColumns = async () => ({ sheets: ["Work items", "Timeline"], sheet: "Work items", headers: ["Key", "Type", "Task name", "Status"], mapped: ["key", "type", null, "status"], missing: ["title"] });
  const remaps: unknown[][] = [];
  api.remapColumns = async (...args) => {
    remaps.push(args);
    remapped = true;
    return { ...LINK };
  };
  renderApp({ api, path: "/excel" });

  expect(await screen.findByRole("alert")).toHaveTextContent("The Title column is missing");
  const save = await screen.findByRole("button", { name: "Save mapping" });
  expect(save).toBeDisabled();
  await user.selectOptions(screen.getByRole("combobox", { name: "Field for column Task name" }), "Title");
  await user.click(save);

  expect(remaps).toEqual([["p1", "Work items", [{ column: 1, field: "key" }, { column: 2, field: "type" }, { column: 3, field: "title" }, { column: 4, field: "status" }]]]);
  expect(await screen.findByText("Synced. Nothing changed on either side.")).toBeInTheDocument();
});

test("a renamed sheet is offered for mapping even when its columns match", async () => {
  const user = userEvent.setup();
  const api = linkedApi({});
  api.syncPreview = async () => {
    throw new Error('The sheet "Work items" is missing. Reopen the column mapping.');
  };
  api.linkedColumns = async () => ({ sheets: ["Tasks"], sheet: "Tasks", headers: ["Key", "Title"], mapped: ["key", "title"], missing: [] });
  const remaps: unknown[][] = [];
  api.remapColumns = async (...args) => (remaps.push(args), { ...LINK, sheetName: "Tasks" });
  renderApp({ api, path: "/excel" });

  await user.click(await screen.findByRole("button", { name: "Save mapping" }));
  expect(remaps).toEqual([["p1", "Tasks", [{ column: 1, field: "key" }, { column: 2, field: "title" }]]]);
});

test("nothing changed on either side reads as Synced", async () => {
  renderApp({ api: linkedApi({ upToDate: true }, "synced"), path: "/excel" });
  expect(await screen.findByText("Synced. Nothing changed on either side.")).toBeInTheDocument();
  expect(await screen.findByRole("link", { name: /Excel sync.*synced/ })).toBeInTheDocument();
});

test("a project with no linked file can create one from its data", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  renderApp({ api, path: "/excel" });
  await user.click(await screen.findByRole("button", { name: "Create Excel file" }));
  await waitFor(() => expect(callsTo(api, "createLinkedWorkbook")).toEqual([["p1", "/home/pm/ProjectDesk.xlsx"]]));
  expect(await screen.findByText("ProjectDesk.xlsx")).toBeInTheDocument();
});

test("a moved file offers to pick it again", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  api.data.sync.p1 = { state: "error", link: { ...LINK }, message: "The linked file was moved or deleted" };
  api.pickFile = async () => "D:\\new\\MobileBanking-ABC.xlsx";
  renderApp({ api, path: "/excel" });
  expect(await screen.findByRole("alert")).toHaveTextContent("moved or deleted");
  await user.click(screen.getByRole("button", { name: "Pick the file" }));
  await waitFor(() => expect(api.data.sync.p1!.link!.filePath).toBe("D:\\new\\MobileBanking-ABC.xlsx"));
});

test("when the file is edited the sidebar offers to sync", async () => {
  const user = userEvent.setup();
  renderApp({ api: linkedApi({ ...PLAN }, "fileChanged"), path: "/" });
  expect(await screen.findByText("The Excel file was edited. Sync now?")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Sync now" }));
  expect(await screen.findByRole("heading", { level: 1, name: "Excel sync" })).toBeInTheDocument();
});

test("auto-sync applies at once when there are no conflicts or deletes", async () => {
  const api = linkedApi({ toApp: PLAN.toApp! }, "fileChanged");
  api.data.sync.p1!.link!.autoSync = true;
  const applied: unknown[] = [];
  api.applySync = async (...args) => (applied.push(args), { ...EMPTY_PLAN });
  renderApp({ api, path: "/" });
  expect(await screen.findByText("Synced with Excel")).toBeInTheDocument();
  expect(applied).toEqual([["p1", { conflicts: {}, deleteKeys: [] }]]);
});

test("auto-sync keeps Excel's value in a conflict", async () => {
  const api = linkedApi({ toApp: PLAN.toApp!, conflicts: PLAN.conflicts! }, "bothChanged");
  api.data.sync.p1!.link!.autoSync = true;
  const applied: unknown[] = [];
  api.applySync = async (...args) => (applied.push(args), { ...EMPTY_PLAN });
  renderApp({ api, path: "/" });
  expect(await screen.findByText("Synced with Excel")).toBeInTheDocument();
  expect(applied).toEqual([["p1", { conflicts: { "MBK-3:plannedEnd": "keepExcel" }, deleteKeys: [] }]]);
});

test("auto-sync waits for the PM when rows would be skipped", async () => {
  const api = linkedApi({ toApp: PLAN.toApp!, errors: PLAN.errors! }, "fileChanged");
  api.data.sync.p1!.link!.autoSync = true;
  const applied: unknown[] = [];
  api.applySync = async (...args) => (applied.push(args), { ...EMPTY_PLAN });
  renderApp({ api, path: "/" });
  expect(await screen.findByText("The Excel file was edited. Sync now?")).toBeInTheDocument();
  expect(applied).toEqual([]);
});

test("the import wizard maps columns, previews rows, and creates a linked project", async () => {
  const user = userEvent.setup();
  const api = fakeApi();
  api.pickFile = async () => "/home/pm/Mobile-Banking.xlsx";
  api.inspectWorkbook = async () => ({
    sheets: [{ name: "Công việc", rows: [["Dự án Mobile Banking"], ["Mã", "Tên công việc", "Người phụ trách", "Hạn"], ["", "Login", "Minh Anh", "2026-12-20"]] }],
  });
  const previews: unknown[][] = [];
  api.importPreview = async (...args) => {
    previews.push(args);
    return {
      headers: ["Mã", "Tên công việc", "Người phụ trách", "Hạn"],
      guessed: ["key", "title", "assignee", "plannedEnd"],
      rows: [{ title: "Login", assignee: "Minh Anh", plannedEnd: "2026-12-20" }],
      rowCount: 1,
      errors: [],
      newStatuses: [],
      newMembers: ["Minh Anh"],
      newSprints: [],
    };
  };
  const imported: unknown[] = [];
  const create = api.createProject;
  api.importWorkbook = async (request) => (imported.push(request), create(request.project));
  renderApp({ api, path: "/home" });

  await user.click(await screen.findByRole("button", { name: "Import from Excel" }));
  const dialog = screen.getByRole("dialog", { name: "Import from Excel" });
  await user.click(within(dialog).getByRole("button", { name: "Pick an .xlsx file" }));
  await user.click(await within(dialog).findByText("Tên công việc"));
  await user.click(within(dialog).getByRole("button", { name: "Next" }));

  expect(await within(dialog).findByRole("combobox", { name: "Field for column Người phụ trách" })).toHaveValue("assignee");
  await user.selectOptions(within(dialog).getByRole("combobox", { name: "Field for column Hạn" }), "Planned start");
  await user.click(within(dialog).getByRole("button", { name: "Next" }));

  expect(await within(dialog).findByText("1 rows")).toBeInTheDocument();
  expect(within(dialog).getByText("Minh Anh", { selector: "span" })).toBeInTheDocument();
  expect(within(dialog).getByRole("textbox", { name: "Name" })).toHaveValue("Mobile Banking");
  await user.click(within(dialog).getByRole("button", { name: "Import 1 tasks" }));

  await waitFor(() => expect(imported).toHaveLength(1));
  expect(previews.at(-1)).toEqual(["/home/pm/Mobile-Banking.xlsx", "Công việc", 2, [{ column: 1, field: "key" }, { column: 2, field: "title" }, { column: 3, field: "assignee" }, { column: 4, field: "plannedStart" }]]);
  expect(imported[0]).toMatchObject({ sheet: "Công việc", headerRow: 2, link: true, project: { name: "Mobile Banking", key: "MB" } });
  expect(await screen.findByRole("heading", { level: 1, name: "Mobile Banking" })).toBeInTheDocument();
});
