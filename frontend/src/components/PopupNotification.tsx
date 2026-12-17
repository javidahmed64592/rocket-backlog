import { Alert, Snackbar } from "@mui/material";
import { type ReactNode, useMemo, useState } from "react";

import { type Notification, type Notify, NotifyContext } from "@/lib/notify";

/** Lets everything inside it show messages at the bottom of the page. */
export default function NotificationProvider({
  children,
}: {
  children: ReactNode;
}) {
  const [notification, setNotification] = useState<Notification>({
    message: "",
    severity: "success",
  });
  const [open, setOpen] = useState(false);

  const notify = useMemo<Notify>(() => {
    const show: Notify["show"] = (message, severity = "success") => {
      setNotification({ message, severity });
      setOpen(true);
    };
    return {
      show,
      attempt: async (task, success) => {
        try {
          await task();
          if (success) show(success);
          return true;
        } catch (e) {
          show((e as Error).message, "error");
          return false;
        }
      },
    };
  }, []);

  return (
    <NotifyContext value={notify}>
      {children}
      <Snackbar
        open={open}
        autoHideDuration={notification.severity === "error" ? 10_000 : 4000}
        onClose={(_, reason) => reason !== "clickaway" && setOpen(false)}
        anchorOrigin={{ vertical: "bottom", horizontal: "center" }}
      >
        <Alert
          onClose={() => setOpen(false)}
          severity={notification.severity}
          variant="filled"
          sx={{ width: "100%" }}
        >
          {notification.message}
        </Alert>
      </Snackbar>
    </NotifyContext>
  );
}
