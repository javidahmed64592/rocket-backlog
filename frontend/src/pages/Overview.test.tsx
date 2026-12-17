import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import type { Overview as Data } from "@/lib/types";
import Overview from "@/pages/Overview";
import { makeIssue, show } from "@/test/server";

const overview: Data = {
  waiting_for_me: [
    makeIssue({ id: 1, title: "Look", status: "waiting for my review" }),
  ],
  to_approve: [makeIssue({ id: 2, title: "Sail", approved: false })],
  in_progress: [],
  next: [makeIssue({ id: 3, title: "Mast" })],
  later: [makeIssue({ id: 4, title: "Flag", waits_for: "spring" })],
  ideas: [],
  finished: [],
  unreleased: [],
  unpublished: [
    {
      project: "Boat",
      version: "1.1.0",
      date: "2026-12-01",
      published: false,
      issues: [],
    },
  ],
};
const answers = {
  overview,
  "issues/approve": {},
  "releases/publish": {},
  releases: { unreleased: [], releases: [] },
};

test("shows what waits for the owner, releases included", async () => {
  const user = userEvent.setup();
  const { sent } = show(<Overview />, { answers });
  const waiting = await screen.findByRole("region", {
    name: "Waiting for you",
  });
  expect(within(waiting).getByText("Look")).toBeVisible();
  expect(within(waiting).getByText("Publish Boat 1.1.0")).toBeVisible();
  await user.click(
    within(waiting).getByRole("button", { name: "It's published" })
  );
  await user.click(screen.getByRole("button", { name: "Approve #2" }));
  expect(sent).toEqual([
    ["releases/publish", { project: "Boat", version: "1.1.0" }],
    ["issues/approve", { id: 2 }],
  ]);
});

test("keeps issues that have to wait out of sight", async () => {
  const user = userEvent.setup();
  show(<Overview />, { answers });
  const later = await screen.findByRole("region", { name: "Later" });
  expect(within(later).queryByText("Flag")).toBeNull();
  await user.click(within(later).getByRole("button", { name: "Show" }));
  expect(within(later).getByText("Flag")).toBeVisible();
});

test("only lets the owner approve", async () => {
  show(<Overview />, { answers, owner: false });
  expect(await screen.findByText("Sail")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Approve #2" })).toBeNull();
});

test("shows one project with its version and releases", async () => {
  show(<Overview />, { answers, path: "/?project=Boat" });
  expect(await screen.findByText("1.0.0, published")).toBeVisible();
  expect(await screen.findByRole("region", { name: "Releases" })).toBeVisible();
});

test("says what went wrong", async () => {
  show(<Overview />);
  expect(await screen.findByRole("alert")).toHaveTextContent("No overview");
});
