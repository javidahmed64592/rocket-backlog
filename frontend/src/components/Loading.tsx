import { Alert, Box, CircularProgress } from "@mui/material";

/** Shown until something has loaded, or instead of it when that failed. */
export default function Loading({ error }: { error?: string }) {
  return error ? (
    <Alert severity="error" variant="outlined">
      {error}
    </Alert>
  ) : (
    <Box sx={{ display: "flex", justifyContent: "center", p: 6 }}>
      <CircularProgress aria-label="Loading" />
    </Box>
  );
}
