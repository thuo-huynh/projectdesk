// Query hooks for the current project's data. Every mutation refreshes all of them (useAction).
import { useQuery } from "@tanstack/react-query";

import { useApi } from "./Providers";
import { useProjectId } from "./workspace";

function useProjectQuery<T>(name: string, fetch: (projectId: string) => Promise<T>) {
  const projectId = useProjectId();
  return useQuery({ queryKey: [name, projectId], queryFn: () => fetch(projectId!), enabled: !!projectId });
}

export function useProject() {
  const api = useApi();
  return useProjectQuery("project", (id) => api.getProject(id));
}

export function useWorkItems() {
  const api = useApi();
  return useProjectQuery("items", (id) => api.listWorkItems(id));
}

export function useStates() {
  const api = useApi();
  return useProjectQuery("states", (id) => api.listStates(id));
}

export function useMembers() {
  const api = useApi();
  return useProjectQuery("members", (id) => api.listMembers(id));
}

export function useSprints() {
  const api = useApi();
  return useProjectQuery("sprints", (id) => api.listSprints(id));
}

export function useDependencies() {
  const api = useApi();
  return useProjectQuery("dependencies", (id) => api.listDependencies(id));
}
