import { fireEvent, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import Board from "@/components/Board";
import IssueList from "@/components/IssueList";
import { makeIssue, show } from "@/test/server";

const issues = [1, 2, 3].map((id) => makeIssue({ id, title: `Issue ${id}` }));
const answers = { "issues/move": {}, "issues/update": {} };
const dataTransfer = { effectAllowed: "" };

test("moves an issue with the buttons", async () => {
  const user = userEvent.setup();
  const { sent } = show(<IssueList issues={issues} sortable />, { answers });
  expect(screen.getByRole("button", { name: "Move #1 up" })).toBeDisabled();
  await user.click(screen.getByRole("button", { name: "Move #1 down" }));
  await user.click(screen.getByRole("button", { name: "Move #3 up" }));
  expect(sent).toEqual([
    ["issues/move", { id: 1, after: 2 }],
    ["issues/move", { id: 3, before: 2 }],
  ]);
});

test("moves an issue by dragging it", () => {
  const { sent } = show(<IssueList issues={issues} sortable />, { answers });
  const [first, , last] = screen.getAllByRole("listitem");
  fireEvent.dragStart(first!, { dataTransfer });
  fireEvent.dragOver(last!, { dataTransfer });
  fireEvent.drop(last!, { dataTransfer });
  expect(sent).toEqual([["issues/move", { id: 1, after: 3 }]]);
});

test("changes the status by dragging to another column", () => {
  const { sent } = show(<Board issues={issues} showProjects />, { answers });
  const card = screen.getByText("Issue 2").closest("[draggable=true]")!;
  for (const name of ["ready to start", "in progress"]) {
    const column = screen.getByRole("region", { name });
    fireEvent.dragStart(card, { dataTransfer });
    fireEvent.dragOver(column, { dataTransfer });
    fireEvent.drop(column, { dataTransfer });
  }
  expect(sent).toEqual([["issues/update", { id: 2, status: "in progress" }]]);
});
