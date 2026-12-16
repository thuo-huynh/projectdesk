// The only module that talks to the Rust backend. Everything else depends on the `Api`
// interface, so tests pass a fake and the app passes `tauriApi`.
import { invoke } from "@tauri-apps/api/core";

export type ProjectStatus = "on_track" | "at_risk" | "off_track" | "done";

/** Mirrors `projectdesk_core::ProjectSummary`. */
export interface ProjectSummary {
  id: string;
  key: string;
  name: string;
  client: string | null;
  status: ProjectStatus;
  startDate: string | null;
  endDate: string | null;
}

export interface Api {
  listProjects(): Promise<ProjectSummary[]>;
}

export const tauriApi: Api = {
  listProjects: () => invoke<ProjectSummary[]>("list_projects"),
};
