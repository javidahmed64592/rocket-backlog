import { Box } from "@mui/material";
import type { ReactNode } from "react";

export default function CentredPage({ children }: { children: ReactNode }) {
  return (
    <Box
      sx={{
        minHeight: "100vh",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        bgcolor: "background.default",
      }}
    >
      {children}
    </Box>
  );
}
