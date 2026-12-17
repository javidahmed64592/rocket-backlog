import CssBaseline from "@mui/material/CssBaseline";
import { ThemeProvider } from "@mui/material/styles";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";

import Layout from "@/components/Layout";
import Loading from "@/components/Loading";
import NotificationProvider from "@/components/PopupNotification";
import theme from "@/lib/theme";
import type { User } from "@/lib/types";
import { useData } from "@/lib/useData";
import { UserContext } from "@/lib/user";
import Data from "@/pages/Data";
import IssuePage from "@/pages/IssuePage";
import Issues from "@/pages/Issues";
import Overview from "@/pages/Overview";
import Projects from "@/pages/Projects";

/** The pages, once it's clear who is looking at them. */
function Pages() {
  const { data: user, error } = useData<User>("me");
  if (!user) return <Loading error={error} />;
  return (
    <UserContext value={user}>
      <BrowserRouter>
        <Routes>
          <Route element={<Layout />}>
            <Route path="/" element={<Overview />} />
            <Route path="/issues" element={<Issues />} />
            <Route path="/issues/:id" element={<IssuePage />} />
            <Route path="/projects" element={<Projects />} />
            <Route path="/data" element={<Data />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
      </BrowserRouter>
    </UserContext>
  );
}

export default function App() {
  return (
    <ThemeProvider theme={theme}>
      <CssBaseline />
      <NotificationProvider>
        <Pages />
      </NotificationProvider>
    </ThemeProvider>
  );
}
