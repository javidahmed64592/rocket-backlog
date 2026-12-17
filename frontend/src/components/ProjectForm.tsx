import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Checkbox,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  FormControlLabel,
  TextField,
} from "@mui/material";
import { type SubmitEvent, useState } from "react";

import { post } from "@/lib/api";
import type { Group, Project } from "@/lib/types";

/** Adds a project, or changes one. A group that doesn't exist yet is added too. */
export default function ProjectForm({
  project,
  groups,
  onClose,
}: {
  project?: Project;
  groups: Group[];
  onClose: () => void;
}) {
  const [name, setName] = useState(project?.name ?? "");
  const [group, setGroup] = useState(project?.group ?? "");
  const [description, setDescription] = useState(project?.description ?? "");
  const [version, setVersion] = useState(project?.version ?? "");
  const [published, setPublished] = useState(project?.published ?? false);
  const [next, setNext] = useState(project?.next ?? "");
  const [archived, setArchived] = useState(project?.archived ?? false);
  const [error, setError] = useState("");

  async function save(e: SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    const fields = { name, group, description, version, published, next };
    try {
      const wanted = group.trim().toLowerCase();
      if (wanted && !groups.some((g) => g.name.toLowerCase() === wanted)) {
        await post("groups/create", { name: group });
      }
      await (project
        ? post("projects/update", {
            project: project.name,
            ...fields,
            archived,
          })
        : post("projects/create", fields));
      onClose();
    } catch (e) {
      setError((e as Error).message);
    }
  }

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <Box component="form" onSubmit={save} sx={{ display: "contents" }}>
        <DialogTitle>
          {project ? `Edit ${project.name}` : "New project"}
        </DialogTitle>
        <DialogContent>
          <Box sx={{ display: "flex", flexDirection: "column", gap: 2, pt: 1 }}>
            <TextField
              label="Name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              required
              autoFocus
            />
            <Autocomplete
              freeSolo
              options={groups.map((g) => g.name)}
              inputValue={group}
              onInputChange={(_, value) => setGroup(value)}
              renderInput={(params) => <TextField {...params} label="Group" />}
            />
            <TextField
              label="Description"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              multiline
              minRows={2}
            />
            <TextField
              label="What's next"
              value={next}
              onChange={(e) => setNext(e.target.value)}
            />
            <Box
              sx={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                gap: 2,
              }}
            >
              <TextField
                size="small"
                label="Version"
                helperText="Empty if it has none"
                value={version}
                onChange={(e) => setVersion(e.target.value)}
              />
              <FormControlLabel
                control={
                  <Checkbox
                    checked={published}
                    onChange={(e) => setPublished(e.target.checked)}
                  />
                }
                label="Published"
              />
              {project && (
                <FormControlLabel
                  control={
                    <Checkbox
                      checked={archived}
                      onChange={(e) => setArchived(e.target.checked)}
                    />
                  }
                  label="Archived"
                />
              )}
            </Box>
            {error && <Alert severity="error">{error}</Alert>}
          </Box>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" variant="contained">
            Save
          </Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}
