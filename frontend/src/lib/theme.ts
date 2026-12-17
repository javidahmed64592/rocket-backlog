import { createTheme } from "@mui/material/styles";

// No web fonts, because the Content Security Policy can block font hosts
export const MONOSPACE = '"JetBrains Mono", "Fira Code", Consolas, monospace';

const GREEN = "#00ff41";
const BACKGROUND = "#0a0a0a";
const BORDER = "#333333";

// The neon terminal theme. This file is the same in every MUI site, and the Tailwind sites have the same colours in
// src/app/globals.css.
const theme = createTheme({
  palette: {
    mode: "dark",
    background: {
      default: BACKGROUND,
      paper: "#111111",
    },
    primary: {
      main: GREEN,
      contrastText: BACKGROUND,
    },
    success: {
      main: GREEN,
    },
    warning: {
      main: "#ffaa00",
    },
    error: {
      main: "#ff0040",
    },
    info: {
      main: "#00bfff",
    },
    text: {
      primary: "#ffffff",
      secondary: "#888888",
    },
    divider: BORDER,
  },
  shape: {
    borderRadius: 8,
  },
  typography: {
    fontFamily: MONOSPACE,
    h4: { color: GREEN, fontWeight: 700 },
    h5: { color: GREEN, fontWeight: 700 },
    h6: { color: GREEN, fontWeight: 700 },
    button: {
      textTransform: "none",
      fontWeight: 600,
    },
  },
  components: {
    MuiButton: {
      styleOverrides: {
        root: {
          borderRadius: 4,
        },
      },
    },
    MuiOutlinedInput: {
      styleOverrides: {
        root: {
          backgroundColor: BACKGROUND,
        },
      },
    },
    MuiPaper: {
      styleOverrides: {
        root: {
          backgroundImage: "none",
          border: `1px solid ${BORDER}`,
        },
      },
    },
  },
});

export default theme;
