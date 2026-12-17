import { useSearchParams } from "react-router-dom";

import type { ProjectList } from "@/lib/types";

/** What a page is about: one project, a group, or everything. */
export interface Scope {
  project: string;
  group: string;
}

/** Reads the scope from the page's address, and changes it there so that it can be bookmarked. */
export function useScope(): [Scope, (scope: Scope) => void] {
  const [params, setParams] = useSearchParams();
  const scope = {
    project: params.get("project") ?? "",
    group: params.get("group") ?? "",
  };
  const setScope = ({ project, group }: Scope) =>
    setParams((old) => {
      const next = new URLSearchParams(old);
      for (const [name, value] of Object.entries({ project, group })) {
        if (value) next.set(name, value);
        else next.delete(name);
      }
      return next;
    });
  return [scope, setScope];
}

/** Returns the projects that can be picked, with the groups in their own order. */
export function activeProjects(list: ProjectList | undefined) {
  return (list?.projects ?? []).filter((project) => !project.archived);
}
