import {
  Box,
  Button,
  Link,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  TextField,
} from "@mui/material";
import { useState } from "react";
import { Link as RouterLink } from "react-router-dom";

import ConfirmButton from "@/components/ConfirmButton";
import Loading from "@/components/Loading";
import ProjectForm from "@/components/ProjectForm";
import Section from "@/components/Section";
import { post, withQuery } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import type { Group, Project, ProjectList } from "@/lib/types";
import { useData } from "@/lib/useData";
import { useUser } from "@/lib/user";

/** The projects of one group. */
function ProjectTable({
  projects,
  onEdit,
}: {
  projects: Project[];
  onEdit: (project: Project) => void;
}) {
  const { attempt } = useNotify();
  const { is_owner } = useUser();
  return (
    <TableContainer>
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>Project</TableCell>
            <TableCell>Version</TableCell>
            <TableCell>Next</TableCell>
            <TableCell align="right">Open</TableCell>
            <TableCell align="right">Unreleased</TableCell>
            <TableCell />
          </TableRow>
        </TableHead>
        <TableBody>
          {projects.map((project) => (
            <TableRow key={project.id}>
              <TableCell>
                <Link
                  component={RouterLink}
                  to={withQuery("/", { project: project.name })}
                >
                  {project.name}
                </Link>
              </TableCell>
              <TableCell sx={{ whiteSpace: "nowrap" }}>
                {project.version ?? "none"}
                {project.version && !project.published && (
                  <Box sx={{ color: "text.secondary" }}>not published</Box>
                )}
              </TableCell>
              <TableCell sx={{ minWidth: 200 }}>{project.next}</TableCell>
              <TableCell align="right">{project.open}</TableCell>
              <TableCell align="right">
                {project.version ? project.unreleased : ""}
              </TableCell>
              <TableCell align="right" sx={{ whiteSpace: "nowrap" }}>
                <Button
                  size="small"
                  aria-label={`Edit ${project.name}`}
                  onClick={() => onEdit(project)}
                >
                  Edit
                </Button>
                {is_owner && project.archived && (
                  <ConfirmButton
                    label="Delete"
                    aria-label={`Delete ${project.name}`}
                    question={`Delete ${project.name}?`}
                    explanation="Only a project without issues can be deleted."
                    onConfirm={() =>
                      attempt(
                        () => post("projects/delete", { name: project.name }),
                        `Deleted ${project.name}`
                      )
                    }
                  />
                )}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </TableContainer>
  );
}

/** Buttons to rename or delete a group. */
function GroupActions({ group }: { group: Group }) {
  const { attempt } = useNotify();
  const { is_owner } = useUser();
  const [name, setName] = useState<string | null>(null);

  if (name === null) {
    return (
      <>
        <Button
          size="small"
          aria-label={`Rename ${group.name}`}
          onClick={() => setName(group.name)}
        >
          Rename
        </Button>
        {is_owner && (
          <ConfirmButton
            label="Delete"
            aria-label={`Delete the group ${group.name}`}
            question={`Delete the group ${group.name}?`}
            explanation="Its projects stay, without a group."
            onConfirm={() =>
              attempt(() => post("groups/delete", { name: group.name }))
            }
          />
        )}
      </>
    );
  }
  return (
    <Box
      component="form"
      onSubmit={async (e) => {
        e.preventDefault();
        const worked = await attempt(() =>
          post("groups/update", { group: group.name, name })
        );
        if (worked) setName(null);
      }}
      sx={{ display: "flex", gap: 1 }}
    >
      <TextField
        size="small"
        label="New name"
        value={name}
        autoFocus
        onChange={(e) => setName(e.target.value)}
      />
      <Button type="submit">Save</Button>
      <Button onClick={() => setName(null)}>Cancel</Button>
    </Box>
  );
}

/** Every project, by group. */
export default function Projects() {
  const { data, error } = useData<ProjectList>("projects");
  const [form, setForm] = useState<{ project?: Project } | null>(null);

  if (!data) return <Loading error={error} />;

  const active = data.projects.filter((project) => !project.archived);
  const archived = data.projects.filter((project) => project.archived);
  const ungrouped = active.filter((project) => project.group === null);
  const onEdit = (project: Project) => setForm({ project });

  return (
    <Box
      sx={{ display: "grid", gap: 2, gridTemplateColumns: "minmax(0, 1fr)" }}
    >
      <Box>
        <Button variant="contained" onClick={() => setForm({})}>
          New project
        </Button>
      </Box>
      {data.groups.map((group) => (
        <Section
          key={group.id}
          title={group.name}
          actions={<GroupActions group={group} />}
        >
          <ProjectTable
            projects={active.filter((project) => project.group === group.name)}
            onEdit={onEdit}
          />
        </Section>
      ))}
      {ungrouped.length > 0 && (
        <Section title="No group">
          <ProjectTable projects={ungrouped} onEdit={onEdit} />
        </Section>
      )}
      {archived.length > 0 && (
        <Section title="Archived" count={archived.length} startClosed>
          <ProjectTable projects={archived} onEdit={onEdit} />
        </Section>
      )}
      {form && (
        <ProjectForm
          project={form.project}
          groups={data.groups}
          onClose={() => setForm(null)}
        />
      )}
    </Box>
  );
}
