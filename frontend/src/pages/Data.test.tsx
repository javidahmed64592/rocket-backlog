import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import Data from "@/pages/Data";
import { answer, show } from "@/test/server";

const result = { groups: 1, projects: 2, releases: 0, issues: 3, skipped: [] };
const file = new File(["issues: []"], "work.yaml");

test("shows what an import would add before adding it", async () => {
  const user = userEvent.setup();
  const { sent } = show(<Data />, {
    answers: {
      backups: [],
      import: ({ dry_run }: { dry_run: boolean }) => ({ ...result, dry_run }),
    },
  });
  await user.upload(screen.getByLabelText("File to import"), file);
  expect(await screen.findByText(/would add 3 issues/)).toBeVisible();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(await screen.findByText(/Added 3 issues/)).toBeVisible();
  expect(sent.map(([, body]) => body)).toEqual([
    { yaml: "issues: []", dry_run: true },
    { yaml: "issues: []", dry_run: false },
  ]);
});

test("doesn't offer to import a file with a mistake", async () => {
  const user = userEvent.setup();
  show(<Data />, {
    answers: {
      backups: [],
      import: () => answer({ error: "Issue 'A': no" }, 400),
    },
  });
  await user.upload(screen.getByLabelText("File to import"), file);
  expect(await screen.findByText("Issue 'A': no")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Import" })).toBeNull();
});

test("asks before going back to a backup", async () => {
  const user = userEvent.setup();
  const name = "backlog-2026-12-17T093000Z.sqlite";
  const { sent } = show(<Data />, {
    answers: { backups: [{ name, size: 2048 }], "backups/restore": [] },
  });
  await user.click(
    await screen.findByRole("button", { name: "Go back to this" })
  );
  expect(sent).toEqual([]);
  await user.click(
    screen.getByRole("button", { name: "Go back to this", hidden: false })
  );
  expect(sent).toEqual([["backups/restore", { name }]]);
});
