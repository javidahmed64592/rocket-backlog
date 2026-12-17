import { Box, Button, Paper, Typography } from "@mui/material";
import { type ReactNode, useState } from "react";

/** A panel with a title. A long one can start closed, so that only its count shows. */
export default function Section({
  title,
  count,
  hint,
  startClosed = false,
  actions,
  children,
}: {
  title: string;
  count?: number;
  hint?: string;
  startClosed?: boolean;
  actions?: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(!startClosed);
  return (
    <Paper component="section" aria-label={title} sx={{ p: 2, minWidth: 0 }}>
      <Box
        sx={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 1 }}
      >
        <Typography variant="h6" component="h2" sx={{ flexGrow: 1 }}>
          {title}
          {count !== undefined && (
            <Box component="span" sx={{ color: "text.secondary", ml: 1 }}>
              {count}
            </Box>
          )}
        </Typography>
        {actions}
        {startClosed && (
          <Button
            size="small"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? "Hide" : "Show"}
          </Button>
        )}
      </Box>
      {hint && (
        <Typography variant="body2" color="textSecondary">
          {hint}
        </Typography>
      )}
      {open && <Box sx={{ mt: 1.5 }}>{children}</Box>}
    </Paper>
  );
}
