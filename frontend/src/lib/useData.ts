import { useCallback, useEffect, useRef, useState } from "react";

import { CHANGED, get } from "@/lib/api";

/** How often to look for changes that someone else made. */
const REFRESH_MS = 60_000;

interface Loaded<T> {
  path: string;
  data?: T;
  error?: string;
}

/**
 * Loads something from the API, and again after a change, when the window gets the focus, and every minute.
 *
 * What was loaded stays while it loads again, but not when the path changes.
 */
export function useData<T>(path: string): {
  data?: T;
  error?: string;
  reload: () => void;
} {
  const [loaded, setLoaded] = useState<Loaded<T>>({ path });
  const latest = useRef(0);

  const reload = useCallback(() => {
    // Answers can arrive in another order than the requests were sent in
    const request = ++latest.current;
    get<T>(path)
      .then((data) => ({ path, data }))
      .catch((e: Error) => ({ path, error: e.message }))
      .then((result) => {
        if (request === latest.current) setLoaded(result);
      });
  }, [path]);

  useEffect(() => {
    reload();
    const refresh = () => {
      if (!document.hidden) reload();
    };
    const timer = setInterval(refresh, REFRESH_MS);
    window.addEventListener("focus", refresh);
    window.addEventListener(CHANGED, reload);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", refresh);
      window.removeEventListener(CHANGED, reload);
    };
  }, [reload]);

  const current = loaded.path === path ? loaded : undefined;
  return { data: current?.data, error: current?.error, reload };
}
