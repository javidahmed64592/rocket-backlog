import { Box, Paper, Typography } from "@mui/material";
import { useState } from "react";

import IssueChips from "@/components/IssueChips";
import IssueLink from "@/components/IssueLink";
import { post } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import type { Issue, Status } from "@/lib/types";

/** The columns. Released and dropped issues would only fill the screen, and are in the list. */
const COLUMNS: Status[] = [
  "idea",
  "ready to start",
  "in progress",
  "waiting for my review",
  "waiting for me to test",
  "done",
];

/** A column for each status. Dragging a card to another column changes its status. */
export default function Board({
  issues,
  showProjects,
}: {
  issues: Issue[];
  showProjects: boolean;
}) {
  const { attempt } = useNotify();
  const [dragged, setDragged] = useState<Issue | null>(null);
  const [target, setTarget] = useState<Status | null>(null);

  function drop(status: Status) {
    if (dragged && dragged.status !== status) {
      attempt(() => post("issues/update", { id: dragged.id, status }));
    }
    setDragged(null);
    setTarget(null);
  }

  return (
    <Box
      sx={{
        display: "grid",
        gridTemplateColumns: `repeat(${COLUMNS.length}, minmax(200px, 1fr))`,
        gap: 1.5,
        overflowX: "auto",
        pb: 1,
      }}
    >
      {COLUMNS.map((status) => {
        const column = issues.filter((issue) => issue.status === status);
        return (
          <Box
            key={status}
            component="section"
            aria-label={status}
            onDragOver={(e) => {
              e.preventDefault();
              setTarget(status);
            }}
            onDrop={(e) => {
              e.preventDefault();
              drop(status);
            }}
            sx={{
              p: 1,
              minHeight: 200,
              borderRadius: 1,
              border: 1,
              borderColor:
                dragged && target === status ? "primary.main" : "divider",
            }}
          >
            <Typography
              component="h2"
              variant="body2"
              sx={{ fontWeight: 700, mb: 1 }}
            >
              {status}{" "}
              <Box component="span" sx={{ color: "text.secondary" }}>
                {column.length}
              </Box>
            </Typography>
            <Box sx={{ display: "flex", flexDirection: "column", gap: 1 }}>
              {column.map((issue) => (
                <Paper
                  key={issue.id}
                  draggable
                  onDragStart={(e) => {
                    e.dataTransfer.effectAllowed = "move";
                    setDragged(issue);
                  }}
                  onDragEnd={() => {
                    setDragged(null);
                    setTarget(null);
                  }}
                  sx={{
                    p: 1,
                    cursor: "grab",
                    fontSize: "0.85rem",
                    opacity: dragged?.id === issue.id ? 0.4 : 1,
                  }}
                >
                  <IssueLink issue={issue} />
                  <Box sx={{ mt: 1 }}>
                    <IssueChips issue={issue} showProjects={showProjects} />
                  </Box>
                </Paper>
              ))}
            </Box>
          </Box>
        );
      })}
    </Box>
  );
}
