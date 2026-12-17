import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import IssuePage from "@/pages/IssuePage";
import { answer, makeDetail, show } from "@/test/server";

const options = { path: "/issues/1", route: "/issues/:id" };
const author = { author: "alice", by_assistant: false };
const event = {
  at: "2026-12-01T10:00:00Z",
  text: null,
  field: null,
  old: null,
  new: null,
};

const detail = makeDetail({
  revision: 4,
  decisions: [
    { id: 5, date: "2026-12-02", decision: "Blue", reason: "Nice", ...author },
  ],
  history: [
    { ...event, ...author, id: 1, field: "status", old: "idea", new: "done" },
    {
      ...event,
      id: 2,
      author: "claude",
      by_assistant: true,
      text: "Like #9, see https://github.com/me/boat/pull/3",
    },
  ],
});
const answers = {
  issue: detail,
  issues: { total: 0, issues: [] },
  "issues/update": detail,
  "issues/comment": detail,
  "issues/delete-entry": detail,
};

test("shows who wrote what, with links", async () => {
  show(<IssuePage />, { answers, ...options });
  const history = await screen.findByRole("region", { name: "History" });
  expect(history).toHaveTextContent('changed status from "idea" to "done"');
  expect(within(history).getAllByText("assistant")).toHaveLength(1);
  expect(within(history).getByRole("link", { name: "#9" })).toHaveAttribute(
    "href",
    "/issues/9"
  );
  expect(within(history).getByRole("link", { name: "boat#3" })).toHaveAttribute(
    "href",
    "https://github.com/me/boat/pull/3"
  );
});

test("sends a comment and empties the field", async () => {
  const user = userEvent.setup();
  const { sent } = show(<IssuePage />, { answers, ...options });
  const field = await screen.findByRole("textbox", { name: "Comment" });
  await user.type(field, "Good");
  await user.click(screen.getByRole("button", { name: "Send" }));
  await waitFor(() => expect(field).toHaveValue(""));
  expect(sent).toEqual([["issues/comment", { id: 1, text: "Good" }]]);
});

test("asks before deleting", async () => {
  const user = userEvent.setup();
  const { sent } = show(<IssuePage />, { answers, ...options });
  await user.click(
    await screen.findByRole("button", { name: "Delete comment" })
  );
  expect(sent).toEqual([]);
  await user.click(
    within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" })
  );
  expect(sent).toEqual([
    ["issues/delete-entry", { id: 1, kind: "comment", entry: 2 }],
  ]);
});

test("has no delete buttons for anyone else", async () => {
  show(<IssuePage />, { answers, ...options, owner: false });
  await screen.findByRole("region", { name: "History" });
  expect(screen.queryByRole("button", { name: /delete/i })).toBeNull();
});

test("keeps an edit when someone else was faster", async () => {
  const user = userEvent.setup();
  const { sent } = show(<IssuePage />, {
    ...options,
    answers: {
      ...answers,
      "issues/update": () => answer({ error: "Someone changed #1" }, 409),
    },
  });
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  const field = screen.getByRole("textbox", { name: "Description" });
  await user.type(field, " and old");
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Someone changed #1")).toBeVisible();
  expect(field).toHaveValue("It's grey and old");
  expect(sent[0]![1]).toMatchObject({
    revision: 4,
    description: "It's grey and old",
    projects: ["Boat"],
    part_of: 0,
  });
  // The server would refuse this from an assistant, even if it's the same
  expect(sent[0]![1]).not.toHaveProperty("asked_by");
});
