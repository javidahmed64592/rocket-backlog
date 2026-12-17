import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  TextField,
} from "@mui/material";
import { type SubmitEvent, useState } from "react";

import Choice from "@/components/Choice";
import { post } from "@/lib/api";
import { activeProjects } from "@/lib/scope";
import {
  type AskedBy,
  ASKERS,
  type Issue,
  type IssueDetail,
  type IssueList,
  type Kind,
  KINDS,
  type ProjectList,
  WAITS_ON,
  type WaitsOn,
} from "@/lib/types";
import { useData } from "@/lib/useData";

/** The text for an issue in a list of choices. */
const nameOf = (issue: Pick<Issue, "id" | "title">) =>
  `#${issue.id} ${issue.title}`;

/** Changes everything about an issue that isn't on its page as a select. */
export default function IssueForm({
  issue,
  onClose,
}: {
  issue: IssueDetail;
  onClose: () => void;
}) {
  const { data: projectList } = useData<ProjectList>("projects");
  const { data: all } = useData<IssueList>("issues?limit=10000");
  // Kept from when the form opened, so that the server notices a change by someone else
  const [revision] = useState(issue.revision);
  const [title, setTitle] = useState(issue.title);
  const [description, setDescription] = useState(issue.description);
  const [kind, setKind] = useState<Kind>(issue.type);
  const [askedBy, setAskedBy] = useState<AskedBy>(issue.asked_by);
  const [askedOn, setAskedOn] = useState(issue.asked_on ?? "");
  const [projects, setProjects] = useState(
    issue.projects.map(({ name }) => name)
  );
  const [labels, setLabels] = useState(issue.labels);
  const [waitsFor, setWaitsFor] = useState(issue.waits_for);
  const [waitsOn, setWaitsOn] = useState<WaitsOn | "">(issue.waits_on ?? "");
  const [partOf, setPartOf] = useState(issue.part_of);
  const [dependsOn, setDependsOn] = useState(issue.depends_on);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const others = (all?.issues ?? []).filter(({ id }) => id !== issue.id);
  const names = new Map(
    [...others, ...issue.dependencies, issue.parent]
      .filter((other) => other !== null)
      .map((other) => [other.id, nameOf(other)])
  );
  const optionName = (id: number) => names.get(id) ?? `#${id}`;

  async function save(e: SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    setBusy(true);
    try {
      await post("issues/update", {
        id: issue.id,
        revision,
        title,
        description,
        type: kind,
        // Only the owner can send a different value, and an old issue may not have a date
        asked_by: askedBy === issue.asked_by ? undefined : askedBy,
        asked_on: askedOn || undefined,
        projects,
        labels,
        waits_for: waitsFor,
        waits_on: waitsOn || undefined,
        part_of: partOf ?? 0,
        depends_on: dependsOn,
      });
      onClose();
    } catch (e) {
      setError((e as Error).message);
      setBusy(false);
    }
  }

  return (
    <Dialog open onClose={busy ? undefined : onClose} fullWidth maxWidth="md">
      <Box component="form" onSubmit={save} sx={{ display: "contents" }}>
        <DialogTitle>Edit #{issue.id}</DialogTitle>
        <DialogContent>
          <Box sx={{ display: "flex", flexDirection: "column", gap: 2, pt: 1 }}>
            <TextField
              label="Title"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              required
              autoFocus
            />
            <TextField
              label="Description"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              multiline
              minRows={5}
              maxRows={16}
            />
            <Autocomplete
              multiple
              options={activeProjects(projectList).map(({ name }) => name)}
              value={projects}
              onChange={(_, value) => setProjects(value)}
              renderInput={(params) => (
                <TextField {...params} label="Projects" />
              )}
            />
            <Box sx={{ display: "flex", flexWrap: "wrap", gap: 2 }}>
              <Choice
                label="Type"
                value={kind}
                options={KINDS}
                onChange={setKind}
                width={170}
              />
              <Choice
                label="Asked by"
                value={askedBy}
                options={ASKERS}
                onChange={setAskedBy}
              />
              <TextField
                size="small"
                type="date"
                label="Asked on"
                value={askedOn}
                onChange={(e) => setAskedOn(e.target.value)}
                slotProps={{ inputLabel: { shrink: true } }}
              />
            </Box>
            <Box sx={{ display: "flex", flexWrap: "wrap", gap: 2 }}>
              <TextField
                size="small"
                label="Waits for"
                placeholder="Such as: after my holiday"
                value={waitsFor}
                onChange={(e) => {
                  setWaitsFor(e.target.value);
                  // The server guesses who a new text is about
                  setWaitsOn("");
                }}
                sx={{ flex: "1 1 260px" }}
              />
              <Choice
                label="Who that's up to"
                value={waitsOn}
                options={WAITS_ON}
                onChange={setWaitsOn}
                empty="guess"
                disabled={!waitsFor.trim()}
                width={180}
              />
            </Box>
            <Autocomplete
              options={others.map(({ id }) => id)}
              getOptionLabel={optionName}
              value={partOf}
              onChange={(_, value) => setPartOf(value)}
              renderInput={(params) => (
                <TextField {...params} label="Part of" />
              )}
            />
            <Autocomplete
              multiple
              options={others.map(({ id }) => id)}
              getOptionLabel={optionName}
              value={dependsOn}
              onChange={(_, value) => setDependsOn(value)}
              renderInput={(params) => (
                <TextField {...params} label="Needs first" />
              )}
            />
            <Autocomplete
              multiple
              freeSolo
              options={[
                ...new Set(others.flatMap((other) => other.labels)),
              ].sort()}
              value={labels}
              onChange={(_, value) => setLabels(value)}
              renderInput={(params) => (
                <TextField
                  {...params}
                  label="Labels"
                  placeholder="Press Enter after each one"
                />
              )}
            />
            {error && <Alert severity="error">{error}</Alert>}
          </Box>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button type="submit" variant="contained" disabled={busy}>
            Save
          </Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}
