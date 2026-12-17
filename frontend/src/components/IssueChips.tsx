import { Box, Chip, type ChipProps } from "@mui/material";

import type { Issue, Status } from "@/lib/types";

const STATUS_COLOURS: Record<Status, ChipProps["color"]> = {
  idea: "default",
  "ready to start": "info",
  "in progress": "primary",
  "waiting for my review": "warning",
  "waiting for me to test": "warning",
  done: "success",
  released: "success",
  dropped: "default",
};

/** An issue's status. The ones that wait for the owner stand out. */
export function StatusChip({ status }: { status: Status }) {
  return (
    <Chip
      size="small"
      label={status}
      color={STATUS_COLOURS[status]}
      variant={status.startsWith("waiting") ? "filled" : "outlined"}
    />
  );
}

/** What's worth knowing about an issue in a list: only what isn't ordinary. */
export default function IssueChips({
  issue,
  showStatus = false,
  showProjects = true,
}: {
  issue: Issue;
  showStatus?: boolean;
  showProjects?: boolean;
}) {
  const closed = ["done", "released", "dropped"].includes(issue.status);
  return (
    <Box sx={{ display: "flex", flexWrap: "wrap", gap: 0.5 }}>
      {showStatus && <StatusChip status={issue.status} />}
      {issue.priority === "high" && (
        <Chip size="small" label="high" color="error" variant="outlined" />
      )}
      {issue.priority === "low" && (
        <Chip size="small" label="low" variant="outlined" />
      )}
      <Chip size="small" label={issue.type} variant="outlined" />
      {!issue.approved && !closed && (
        <Chip size="small" label="not approved" color="warning" />
      )}
      {!closed && issue.waits_for && (
        <Chip
          size="small"
          color="warning"
          variant="outlined"
          label={`waits for ${issue.waits_for}`}
          title={issue.waits_for}
          sx={{ maxWidth: "min(320px, 100%)" }}
        />
      )}
      {!closed && issue.blocked_by.length > 0 && (
        <Chip
          size="small"
          color="warning"
          variant="outlined"
          label={`needs ${issue.blocked_by.map((id) => `#${id}`).join(", ")}`}
        />
      )}
      {issue.parts.total > 0 && (
        <Chip
          size="small"
          variant="outlined"
          label={`${issue.parts.closed}/${issue.parts.total} parts`}
        />
      )}
      {showProjects &&
        issue.projects
          .slice(0, 3)
          .map(({ name }) => <Chip key={name} size="small" label={name} />)}
      {showProjects && issue.projects.length > 3 && (
        <Chip
          size="small"
          label={`+${issue.projects.length - 3}`}
          title={issue.projects
            .slice(3)
            .map(({ name }) => name)
            .join(", ")}
        />
      )}
      {issue.labels.map((label) => (
        <Chip
          key={label}
          size="small"
          label={label}
          color="info"
          variant="outlined"
        />
      ))}
    </Box>
  );
}
