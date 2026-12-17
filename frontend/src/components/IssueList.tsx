import { Box, IconButton, Typography } from "@mui/material";
import { useState } from "react";

import IssueChips from "@/components/IssueChips";
import IssueLink from "@/components/IssueLink";
import { post } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import type { Issue } from "@/lib/types";

/** Issues in the order that they should be done in. With `sortable`, that order can be changed. */
export default function IssueList({
  issues,
  sortable = false,
  showStatus = false,
  showProjects = true,
}: {
  issues: Issue[];
  sortable?: boolean;
  showStatus?: boolean;
  showProjects?: boolean;
}) {
  const { attempt } = useNotify();
  const [dragged, setDragged] = useState<number | null>(null);
  const [target, setTarget] = useState<number | null>(null);

  if (issues.length === 0) {
    return <Typography color="textSecondary">Nothing here.</Typography>;
  }

  /** Puts an issue in the place of another one, which moves out of the way. */
  function move(from: number, to: number) {
    const issue = issues[from];
    const other = issues[to];
    if (!issue || !other || from === to) return;
    const place = from < to ? { after: other.id } : { before: other.id };
    attempt(() => post("issues/move", { id: issue.id, ...place }));
  }

  return (
    <Box component="ol" sx={{ listStyle: "none", m: 0, p: 0 }}>
      {issues.map((issue, index) => (
        <Box
          component="li"
          key={issue.id}
          draggable={sortable}
          onDragStart={(e) => {
            e.dataTransfer.effectAllowed = "move";
            setDragged(index);
          }}
          onDragOver={(e) => {
            if (dragged === null) return;
            e.preventDefault();
            setTarget(index);
          }}
          onDragEnd={() => {
            setDragged(null);
            setTarget(null);
          }}
          onDrop={(e) => {
            e.preventDefault();
            if (dragged !== null) move(dragged, index);
          }}
          sx={{
            display: "flex",
            alignItems: "center",
            gap: 1,
            py: 1,
            borderTop: index === 0 ? 0 : 1,
            borderColor: "divider",
            cursor: sortable ? "grab" : undefined,
            opacity: dragged === index ? 0.4 : 1,
            bgcolor:
              target === index && dragged !== index
                ? "action.hover"
                : undefined,
          }}
        >
          <Box sx={{ flexGrow: 1, minWidth: 0 }}>
            <IssueLink issue={issue} />
            <Box sx={{ mt: 0.5 }}>
              <IssueChips
                issue={issue}
                showStatus={showStatus}
                showProjects={showProjects}
              />
            </Box>
          </Box>
          {sortable && (
            <Box sx={{ display: "flex", flexShrink: 0 }}>
              <IconButton
                size="small"
                aria-label={`Move #${issue.id} up`}
                disabled={index === 0}
                onClick={() => move(index, index - 1)}
              >
                ↑
              </IconButton>
              <IconButton
                size="small"
                aria-label={`Move #${issue.id} down`}
                disabled={index === issues.length - 1}
                onClick={() => move(index, index + 1)}
              >
                ↓
              </IconButton>
            </Box>
          )}
        </Box>
      ))}
    </Box>
  );
}
