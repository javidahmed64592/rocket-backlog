import { expect, test, vi } from "vitest";

import { CHANGED, get, post, withQuery } from "@/lib/api";
import { answer } from "@/test/server";

test("leaves empty values out of an address", () => {
  expect(withQuery("issues", { q: "a b", project: "", id: 0, x: null })).toBe(
    "issues?q=a+b&id=0"
  );
  expect(withQuery("issues", { q: "" })).toBe("issues");
});

test("says what the server says is wrong", async () => {
  vi.stubGlobal("fetch", async () => answer({ error: "Too late" }, 409));
  await expect(get("issues")).rejects.toThrow("Too late");
});

test.each([
  ["a page instead of JSON", async () => new Response("<html>"), "HTTP 200"],
  ["no answer", () => Promise.reject(new TypeError()), "Couldn't reach"],
])("explains %s", async (_, fetch, expected) => {
  vi.stubGlobal("fetch", fetch);
  await expect(get("issues")).rejects.toThrow(expected);
});

test("tells the page about a change, also when it was refused", async () => {
  const changed = vi.fn();
  window.addEventListener(CHANGED, changed);
  vi.stubGlobal("fetch", async () => answer({ error: "No" }, 400));
  await expect(post("issues/create")).rejects.toThrow("No");
  expect(changed).toHaveBeenCalledTimes(1);

  vi.stubGlobal("fetch", async () => answer({}));
  await post("issues/create");
  expect(changed).toHaveBeenCalledTimes(2);
  window.removeEventListener(CHANGED, changed);
});
