import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import QuickAdd from "@/components/QuickAdd";
import { answer, makeDetail, PROJECTS, show } from "@/test/server";

const answers = { "issues/create": () => makeDetail({ id: 7 }) };

test("adds an idea with a title and a project, and remembers the project", async () => {
  const user = userEvent.setup();
  const { sent } = show(<QuickAdd list={PROJECTS} />, { answers });
  expect(screen.getByRole("button", { name: "Add" })).toBeDisabled();

  await user.keyboard("n");
  const title = screen.getByRole("textbox", { name: "New idea" });
  expect(title).toHaveFocus();
  await user.keyboard("A new sail");
  expect(title).toHaveValue("A new sail");

  await user.click(screen.getByRole("combobox", { name: "Project" }));
  expect(screen.queryByRole("option", { name: "Old" })).toBeNull();
  await user.click(screen.getByRole("option", { name: "Kite" }));
  await user.click(title);
  await user.keyboard("{Enter}");

  expect(await screen.findByText("Added #7 to Kite")).toBeVisible();
  expect(sent).toEqual([
    ["issues/create", { title: "A new sail", projects: ["Kite"] }],
  ]);
  expect(title).toHaveValue("");
  expect(screen.getByRole("combobox", { name: "Project" })).toHaveValue("Kite");
});

test("uses the project that the page is about", async () => {
  localStorage.setItem("quick-add-project", "Kite");
  show(<QuickAdd list={PROJECTS} />, { path: "/?project=Boat" });
  expect(screen.getByRole("combobox", { name: "Project" })).toHaveValue("Boat");
});

test("keeps the title when it can't be added", async () => {
  localStorage.setItem("quick-add-project", "Kite");
  const user = userEvent.setup();
  show(<QuickAdd list={PROJECTS} />, {
    answers: { "issues/create": () => answer({ error: "Not now" }, 500) },
  });
  const title = screen.getByRole("textbox", { name: "New idea" });
  await user.type(title, "A new sail{Enter}");
  expect(await screen.findByText("Not now")).toBeVisible();
  expect(title).toHaveValue("A new sail");
});
