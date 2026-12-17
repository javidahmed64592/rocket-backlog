import { render } from "@testing-library/react";
import type { ReactNode } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { vi } from "vitest";

import NotificationProvider from "@/components/PopupNotification";
import type { Issue, IssueDetail, ProjectList } from "@/lib/types";
import { UserContext } from "@/lib/user";

/** An answer from the API. */
export function answer(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), { status });
}

/** An issue with nothing special about it. */
export function makeIssue(fields: Partial<Issue> = {}): Issue {
  return {
    id: 1,
    title: "Paint the boat",
    type: "feature",
    status: "ready to start",
    priority: "normal",
    asked_by: "me",
    asked_on: "2026-12-01",
    approved: true,
    projects: [{ name: "Boat", done: false, release: null }],
    labels: [],
    waits_for: "",
    waits_on: null,
    part_of: null,
    depends_on: [],
    blocked_by: [],
    parts: { total: 0, closed: 0 },
    revision: 1,
    created_at: "2026-12-01T10:00:00Z",
    updated_at: "2026-12-01T10:00:00Z",
    finished_at: null,
    ...fields,
  };
}

/** Everything about an issue with nothing special about it. */
export function makeDetail(fields: Partial<IssueDetail> = {}): IssueDetail {
  return {
    ...makeIssue(),
    description: "It's grey",
    links: [],
    decisions: [],
    history: [],
    parent: null,
    children: [],
    dependencies: [],
    dependents: [],
    ...fields,
  };
}

const project = {
  id: 1,
  name: "Boat",
  group: "Toys",
  description: "",
  version: "1.0.0",
  published: true,
  next: "Paint",
  archived: false,
  open: 1,
  unreleased: 0,
};

/** Two projects in a group, and one that is archived. */
export const PROJECTS: ProjectList = {
  groups: [{ id: 1, name: "Toys", projects: 3 }],
  projects: [
    project,
    { ...project, id: 2, name: "Kite" },
    { ...project, id: 3, name: "Old", archived: true },
  ],
};

/**
 * Shows a page with a pretend API.
 *
 * `answers` has what each path returns, where a function gets the body. Returns the changes that were sent, where
 * a file is `{file, type}`.
 */
export function show(
  page: ReactNode,
  {
    answers = {},
    path = "/",
    route = "*",
    owner = true,
  }: {
    answers?: Record<string, unknown>;
    path?: string;
    route?: string;
    owner?: boolean;
  } = {}
): { sent: [string, Record<string, unknown>][] } {
  const sent: [string, Record<string, unknown>][] = [];
  const all: Record<string, unknown> = { projects: PROJECTS, ...answers };
  vi.stubGlobal("fetch", async (url: string, options: RequestInit) => {
    const name = url.replace("/api/", "");
    // A file is recorded as it is, with its type
    const body =
      typeof options.body === "string"
        ? JSON.parse(options.body)
        : options.body
          ? {
              file: options.body,
              type: (options.headers as Record<string, string>)["Content-Type"],
            }
          : null;
    if (body) sent.push([name, body]);
    const result = all[name] ?? all[name.split("?")[0]!];
    if (result === undefined) return answer({ error: `No ${name}` }, 404);
    const data = typeof result === "function" ? result(body) : result;
    return data instanceof Response ? data : answer(data);
  });
  render(
    <NotificationProvider>
      <UserContext value={{ name: "alice", is_owner: owner }}>
        <MemoryRouter initialEntries={[path]}>
          <Routes>
            <Route path={route} element={page} />
          </Routes>
        </MemoryRouter>
      </UserContext>
    </NotificationProvider>
  );
  return { sent };
}
