import { Box, Button, Paper, Typography } from "@mui/material";
import { Link } from "react-router-dom";

import IssueLink from "@/components/IssueLink";
import IssueList from "@/components/IssueList";
import Loading from "@/components/Loading";
import Releases, { PublishButton } from "@/components/Releases";
import RichText from "@/components/RichText";
import ScopeSelect from "@/components/ScopeSelect";
import Section from "@/components/Section";
import { post, withQuery } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import { useScope } from "@/lib/scope";
import type { Overview as Data, Project, ProjectList } from "@/lib/types";
import { useData } from "@/lib/useData";
import { useUser } from "@/lib/user";

/** The version of a project, and whether people can get it. */
function ProjectPanel({ project }: { project: Project }) {
  return (
    <Paper sx={{ p: 2, mb: 2 }}>
      <Typography variant="h5" component="h1">
        {project.name}
      </Typography>
      <Typography color="textSecondary">
        {project.version
          ? `${project.version}, ${project.published ? "published" : "not published"}`
          : "No versions"}
        {project.archived && ", archived"}
      </Typography>
      {project.next && <Typography>Next: {project.next}</Typography>}
      {project.description && <RichText text={project.description} />}
    </Paper>
  );
}

/** What's going on in one project, in a group, or in everything. */
export default function Overview() {
  const [scope, setScope] = useScope();
  const { attempt } = useNotify();
  const { is_owner } = useUser();
  const { data: list } = useData<ProjectList>("projects");
  const { data, error } = useData<Data>(
    withQuery("overview", { project: scope.project, group: scope.group })
  );
  const project = list?.projects.find(({ name }) => name === scope.project);
  const showProjects = !scope.project;

  return (
    <>
      <Box
        sx={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 2,
          mb: 2,
        }}
      >
        <ScopeSelect list={list} scope={scope} onChange={setScope} />
        <Button component={Link} to={withQuery("/issues", { ...scope })}>
          Board and list
        </Button>
      </Box>
      {project && <ProjectPanel project={project} />}
      {!data ? (
        <Loading error={error} />
      ) : (
        <Box
          sx={{
            display: "grid",
            gridTemplateColumns: {
              xs: "minmax(0, 1fr)",
              lg: "repeat(2, minmax(0, 1fr))",
            },
            gap: 2,
            alignItems: "start",
          }}
        >
          <Box sx={{ display: "grid", gap: 2, minWidth: 0 }}>
            <Section
              title="Waiting for you"
              count={data.waiting_for_me.length + data.unpublished.length}
            >
              <IssueList
                issues={data.waiting_for_me}
                showStatus
                showProjects={showProjects}
              />
              {data.unpublished.map((release) => (
                <Box
                  key={`${release.project} ${release.version}`}
                  sx={{ display: "flex", alignItems: "center", gap: 1, mt: 1 }}
                >
                  <Typography sx={{ flexGrow: 1 }}>
                    Publish {release.project} {release.version}
                  </Typography>
                  <PublishButton release={release} />
                </Box>
              ))}
            </Section>
            <Section
              title="Ideas to approve"
              count={data.to_approve.length}
              hint="Assistants came up with these. Nobody works on them until you approve them."
              startClosed={data.to_approve.length > 5}
            >
              {data.to_approve.map((issue) => (
                <Box
                  key={issue.id}
                  sx={{ display: "flex", alignItems: "center", gap: 1 }}
                >
                  <Box sx={{ flexGrow: 1, minWidth: 0 }}>
                    <IssueList issues={[issue]} showProjects={showProjects} />
                  </Box>
                  {is_owner && (
                    <Button
                      size="small"
                      aria-label={`Approve #${issue.id}`}
                      onClick={() =>
                        attempt(
                          () => post("issues/approve", { id: issue.id }),
                          `#${issue.id} is ready to start`
                        )
                      }
                    >
                      Approve
                    </Button>
                  )}
                </Box>
              ))}
            </Section>
          </Box>
          <Box sx={{ display: "grid", gap: 2, minWidth: 0 }}>
            <Section title="In progress" count={data.in_progress.length}>
              <IssueList
                issues={data.in_progress}
                showProjects={showProjects}
              />
            </Section>
            <Section
              title="Next"
              count={data.next.length}
              hint="Ready to start, in this order. Drag an issue to move it."
            >
              <IssueList
                issues={data.next}
                showProjects={showProjects}
                sortable
              />
            </Section>
            <Section
              title="Later"
              count={data.later.length}
              hint="These wait for something else first."
              startClosed
            >
              <IssueList
                issues={data.later}
                showStatus
                showProjects={showProjects}
              />
            </Section>
            <Section title="Ideas" count={data.ideas.length} startClosed>
              <IssueList
                issues={data.ideas}
                showProjects={showProjects}
                sortable
              />
            </Section>
          </Box>
          {scope.project ? (
            <Releases key={scope.project} project={scope.project} />
          ) : (
            <Section
              title="Finished but not released"
              count={data.unreleased.length}
              startClosed
            >
              {data.unreleased.map(({ project: name, issues }) => (
                <Box key={name} sx={{ mb: 1 }}>
                  <Button
                    size="small"
                    component={Link}
                    to={withQuery("/", { project: name })}
                  >
                    {name}
                  </Button>
                  <Box component="ul" sx={{ my: 0, pl: 3 }}>
                    {issues.map((issue) => (
                      <li key={issue.id}>
                        <IssueLink issue={issue} />
                      </li>
                    ))}
                  </Box>
                </Box>
              ))}
            </Section>
          )}
          <Section
            title="Finished lately"
            count={data.finished.length}
            startClosed
          >
            <IssueList
              issues={data.finished}
              showStatus
              showProjects={showProjects}
            />
          </Section>
        </Box>
      )}
    </>
  );
}
