import { Button, CircularProgress, Paper, Typography } from "@mui/material";
import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";

import CentredPage from "@/components/CentredPage";
import { fetchProtected, logout } from "@/lib/api";

export default function Home() {
  const [message, setMessage] = useState<string | null>(null);
  const navigate = useNavigate();

  useEffect(() => {
    fetchProtected()
      .then((data) => setMessage(data.message))
      .catch(() => navigate("/login"));
  }, [navigate]);

  async function handleLogout() {
    await logout();
    navigate("/login");
  }

  return (
    <CentredPage>
      {message === null ? (
        <CircularProgress />
      ) : (
        <Paper
          elevation={3}
          sx={{ display: "flex", flexDirection: "column", gap: 2, p: 3 }}
        >
          <Typography>{message}</Typography>
          <Button variant="contained" onClick={handleLogout}>
            Log out
          </Button>
        </Paper>
      )}
    </CentredPage>
  );
}
