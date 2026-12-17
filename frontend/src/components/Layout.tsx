import { Box, Button, Typography } from "@mui/material";
import { Link, NavLink, Outlet } from "react-router-dom";

import QuickAdd from "@/components/QuickAdd";
import type { ProjectList } from "@/lib/types";
import { useData } from "@/lib/useData";

const PAGES = [
  { to: "/", name: "Overview" },
  { to: "/issues", name: "Issues" },
  { to: "/projects", name: "Projects" },
  { to: "/data", name: "Data" },
];

/** The bar at the top of every page. */
export default function Layout() {
  const { data: list } = useData<ProjectList>("projects");
  return (
    <>
      <Box
        component="header"
        sx={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          columnGap: 3,
          rowGap: 1.5,
          px: { xs: 2, md: 3 },
          py: 1.5,
          borderBottom: 1,
          borderColor: "divider",
          bgcolor: "background.paper",
        }}
      >
        <Typography
          variant="h6"
          component={Link}
          to="/"
          sx={{ textDecoration: "none" }}
        >
          Rocket Backlog
        </Typography>
        <Box component="nav" sx={{ display: "flex", flexWrap: "wrap" }}>
          {PAGES.map(({ to, name }) => (
            <Button
              key={to}
              component={NavLink}
              to={to}
              end={to === "/"}
              size="small"
              sx={{
                color: "text.secondary",
                "&.active": { color: "primary.main" },
              }}
            >
              {name}
            </Button>
          ))}
        </Box>
        <QuickAdd list={list} />
      </Box>
      <Box
        component="main"
        sx={{
          width: "100%",
          maxWidth: 1600,
          mx: "auto",
          p: { xs: 2, md: 3 },
          boxSizing: "border-box",
        }}
      >
        <Outlet />
      </Box>
    </>
  );
}
