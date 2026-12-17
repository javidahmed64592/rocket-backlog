/** Sent to the window after every change, refused or not, so that everything on the page loads again. */
export const CHANGED = "backlog-changed";

async function request<T>(path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api/${path}`, {
      method: body === undefined ? "GET" : "POST",
      redirect: "manual",
      headers:
        body === undefined ? undefined : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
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
export async function post<T>(path: string, body: object = {}): Promise<T> {
  try {
    return await request<T>(path, body);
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
