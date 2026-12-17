import { createContext, useContext } from "react";

/** A message at the bottom of the page. */
export interface Notification {
  message: string;
  severity: "success" | "error";
}

/** Shows messages, and reports what went wrong in a task. */
export interface Notify {
  show: (message: string, severity?: Notification["severity"]) => void;
  /** Runs a task, and shows the message if it fails. Returns whether it worked. */
  attempt: (task: () => Promise<unknown>, success?: string) => Promise<boolean>;
}

export const NotifyContext = createContext<Notify>({
  show: () => {},
  attempt: async () => false,
});

export const useNotify = () => useContext(NotifyContext);
