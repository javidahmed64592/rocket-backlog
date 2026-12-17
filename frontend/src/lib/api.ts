/** Sent to the window after every change, refused or not, so that everything on the page loads again. */
export const CHANGED = "backlog-changed";

/** What a POST request sends. */
interface Content {
  body: BodyInit;
  type: string;
}

async function request<T>(path: string, content?: Content): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api/${path}`, {
      method: content === undefined ? "GET" : "POST",
      redirect: "manual",
      headers:
        content === undefined ? undefined : { "Content-Type": content.type },
      body: content?.body,
    });
  } catch {
    throw new Error("Couldn't reach the server");
  }

  if (response.type === "opaqueredirect") {
    // The login has expired, and nginx redirects to the login page, which only works for page loads.
    // This never settles, so that no error appears while the page reloads.
    window.location.reload();
    return new Promise<T>(() => {});
  }

  const data = await response.json().catch(() => null);
  if (!response.ok || data === null) {
    throw new Error(
      data?.error ?? `The server answered with HTTP ${response.status}`
    );
  }
  return data as T;
}

/** Gets something from the API. */
export const get = <T>(path: string) => request<T>(path);

/**
 * Changes something through the API. Throws an error with a message that can be shown as it is.
 *
 * A refused change loads the page again too, because that's often about something that changed in the meantime.
 */
export const post = <T>(path: string, body: object = {}) =>
  change<T>(path, { body: JSON.stringify(body), type: "application/json" });

/** Sends a file through the API, such as a backup. Throws like {@link post}. */
export const upload = <T>(path: string, file: Blob) =>
  change<T>(path, { body: file, type: "application/octet-stream" });

/** Sends a change, and then tells the page about it. */
async function change<T>(path: string, content: Content): Promise<T> {
  try {
    return await request<T>(path, content);
  } finally {
    window.dispatchEvent(new Event(CHANGED));
  }
}

/** Puts values in an address, leaving out the empty ones. */
export function withQuery(
  path: string,
  values: Record<string, string | number | null | undefined>
): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(values)) {
    if (value !== null && value !== undefined && value !== "") {
      query.set(name, String(value));
    }
  }
  return query.size ? `${path}?${query}` : path;
}
