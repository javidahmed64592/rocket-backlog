import { expect, test } from "vitest";

import { backupTime, formatSize, shortUrl, splitText } from "@/lib/text";

test("finds addresses and issue numbers", () => {
  expect(splitText("See #12, (https://example.com/a?b=1#c). And #3!")).toEqual([
    { kind: "text", text: "See " },
    { kind: "issue", text: "#12", id: 12 },
    { kind: "text", text: ", (" },
    { kind: "url", text: "https://example.com/a?b=1#c" },
    { kind: "text", text: "). And " },
    { kind: "issue", text: "#3", id: 3 },
    { kind: "text", text: "!" },
  ]);
});

test.each([
  "pull request #61",
  "Pull requests #61",
  "PR #61",
  "pi-dashboard#61",
  "the colour #00ff41",
  "javascript:alert(1)",
  "",
])("finds no links in '%s'", (text) => {
  expect(splitText(text).every((part) => part.kind === "text")).toBe(true);
});

test.each([
  ["https://github.com/me/pi-dashboard/pull/61", "pi-dashboard#61"],
  ["https://github.com/me/mod/issues/23/", "mod#23"],
  ["https://www.example.com/", "example.com"],
  [
    "https://github.com/me/mod/blob/main/a.md",
    "github.com/me/mod/blob/main/a.md",
  ],
])("shortens %s", (url, expected) => {
  expect(shortUrl(url)).toBe(expected);
});

test("reads the time in a backup's name", () => {
  expect(backupTime("backlog-2026-12-17T093000Z.sqlite")).toMatch(/2026/);
  expect(backupTime("something else")).toBe("something else");
});

test("writes sizes for people", () => {
  expect(formatSize(100)).toBe("1 KB");
  expect(formatSize(114_688)).toBe("112 KB");
  expect(formatSize(3_500_000)).toBe("3.3 MB");
});
