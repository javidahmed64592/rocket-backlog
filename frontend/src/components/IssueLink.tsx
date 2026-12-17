import { Box, Link } from "@mui/material";
import { Link as RouterLink } from "react-router-dom";

/** An issue's number and title, which open its page. */
export default function IssueLink({
  issue,
}: {
  issue: { id: number; title: string };
}) {
  return (
    <Link
      component={RouterLink}
      to={`/issues/${issue.id}`}
      underline="hover"
      color="textPrimary"
      sx={{ overflowWrap: "anywhere" }}
      // Otherwise the address is dragged instead of the issue
      draggable={false}
    >
      <Box component="span" sx={{ color: "text.secondary" }}>
        #{issue.id}
      </Box>{" "}
      {issue.title}
    </Link>
  );
}
