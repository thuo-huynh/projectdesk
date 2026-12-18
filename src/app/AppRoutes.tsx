import { Navigate, Route, Routes } from "react-router";

import { HomePage } from "../features/home/HomePage";
import { OverviewPage } from "../features/overview/OverviewPage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { SprintsPage } from "../features/sprints/SprintsPage";
import { SyncPage } from "../features/sync/SyncPage";
import { TasksPage } from "../features/tasks/TasksPage";
import { TeamPage } from "../features/team/TeamPage";
import { Layout } from "./Layout";
import { WorkspaceProvider } from "./workspace";

export function AppRoutes() {
  return (
    <WorkspaceProvider>
      <Routes>
        <Route element={<Layout />}>
        <Route index element={<OverviewPage />} />
        <Route path="home" element={<HomePage />} />
        <Route path="tasks" element={<TasksPage />} />
        <Route path="sprints" element={<SprintsPage />} />
        <Route path="team" element={<TeamPage />} />
        <Route path="excel" element={<SyncPage />} />
        <Route path="settings" element={<SettingsPage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
        </Route>
      </Routes>
    </WorkspaceProvider>
  );
}
