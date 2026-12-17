import { type SubmitEvent, useState } from "react";
import { useNavigate } from "react-router-dom";

import CentredPage from "@/components/CentredPage";
import LoginForm from "@/components/LoginForm";
import PopupNotification from "@/components/PopupNotification";
import { login } from "@/lib/api";
import type { NotificationType } from "@/types/types";

export default function Login() {
  const navigate = useNavigate();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [notification, setNotification] = useState<NotificationType>({
    open: false,
    message: "",
    severity: "success",
  });

  function showError(message: string) {
    setNotification({ open: true, message, severity: "error" });
  }

  function closeNotification() {
    setNotification((n) => ({ ...n, open: false }));
  }

  async function handleSubmit(e: SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    setSubmitting(true);
    try {
      if (await login(username, password)) {
        navigate("/home");
      } else {
        showError("Invalid username or password!");
      }
    } catch {
      showError("Couldn't reach the server!");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <CentredPage>
      <LoginForm
        username={username}
        setUsername={setUsername}
        password={password}
        setPassword={setPassword}
        submitting={submitting}
        handleSubmit={handleSubmit}
      />
      <PopupNotification
        notification={notification}
        onClose={closeNotification}
      />
    </CentredPage>
  );
}
