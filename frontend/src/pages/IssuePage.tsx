import {
  Box,
  Button,
  Checkbox,
  Chip,
  FormControlLabel,
  Link,
  TextField,
  Typography,
} from "@mui/material";
import { type ReactNode, type SubmitEvent, useState } from "react";
import { Link as RouterLink, useNavigate, useParams } from "react-router-dom";

import Choice from "@/components/Choice";
import ConfirmButton from "@/components/ConfirmButton";
import { StatusChip } from "@/components/IssueChips";
import IssueForm from "@/components/IssueForm";
import IssueLink from "@/components/IssueLink";
import Loading from "@/components/Loading";
import RichText from "@/components/RichText";
import Section from "@/components/Section";
import { post, withQuery } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import { formatTime, shortUrl } from "@/lib/text";
import {
  type HistoryEvent,
  type IssueDetail,
  type IssueRef,
  PRIORITIES,
  STATUSES,
} from "@/lib/types";
import { useData } from "@/lib/useData";
import { useUser } from "@/lib/user";

/** A name, marked if it's an assistant's. */
function Author({ name, assistant }: { name: string; assistant: boolean }) {
  return (
    <Box component="span" sx={{ fontWeight: 700 }}>
      {name}
      {assistant && (
        <Chip
          size="small"
          label="assistant"
          color="info"
          variant="outlined"
          sx={{ ml: 0.5, height: 18 }}
        />
      )}
    </Box>
  );
}

/** A label with something next to it. */
function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <Box sx={{ mb: 1 }}>
      <Typography variant="body2" color="textSecondary">
        {name}
      </Typography>
      <Box sx={{ overflowWrap: "anywhere" }}>{children}</Box>
    </Box>
  );
}

/** A list of other issues. */
function Related({ name, issues }: { name: string; issues: IssueRef[] }) {
  if (issues.length === 0) return null;
  return (
    <Fact name={name}>
      {issues.map((issue) => (
        <Box
          key={issue.id}
          sx={{ display: "flex", flexWrap: "wrap", gap: 1, mb: 0.5 }}
        >
          <IssueLink issue={issue} />
          <StatusChip status={issue.status} />
        </Box>
      ))}
    </Fact>
  );
}

/** What a change was, in a sentence. */
function Change({ event }: { event: HistoryEvent }) {
  if (event.field === "created") return <>added this issue</>;
  if (event.field === "imported") return <>imported this issue</>;
  if (event.field === "approved") return <>approved this idea</>;
  if (event.field === "link") {
    return <>added the link {shortUrl(event.new ?? "")}</>;
  }
  const field = event.field?.replace("_", " ");
  if (!event.old) {
    return (
      <>
        set {field} to "{event.new}"
      </>
    );
  }
  const long = [event.old, event.new].some((text) => (text ?? "").length > 80);
  return (
    <>
      changed {field}
      {long ? (
        <details>
          <summary>Show the old text</summary>
          <RichText text={event.old || "(empty)"} />
        </details>
      ) : (
        ` from "${event.old}" to "${event.new}"`
      )}
    </>
  );
}

/** A text field that sends what's in it, and then empties itself. */
function EntryForm({
  label,
  second,
  button,
  onSend,
}: {
  label: string;
  second?: string;
  button: string;
  onSend: (text: string, more: string) => Promise<boolean>;
}) {
  const [text, setText] = useState("");
  const [more, setMore] = useState("");
  const [busy, setBusy] = useState(false);

  async function send(e: SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    setBusy(true);
    if (await onSend(text, more)) {
      setText("");
      setMore("");
    }
    setBusy(false);
  }

  return (
    <Box
      component="form"
      onSubmit={send}
      sx={{ display: "flex", flexWrap: "wrap", gap: 1, mt: 1.5 }}
    >
      <TextField
        size="small"
        label={label}
        value={text}
        onChange={(e) => setText(e.target.value)}
        multiline
        sx={{ flex: "2 1 220px" }}
      />
      {second && (
        <TextField
          size="small"
          label={second}
          value={more}
          onChange={(e) => setMore(e.target.value)}
          multiline
          sx={{ flex: "1 1 160px" }}
        />
      )}
      <Button type="submit" disabled={!text.trim() || busy}>
        {button}
      </Button>
    </Box>
  );
}

/** Everything about one issue. */
export default function IssuePage() {
  const { id } = useParams();
  const navigate = useNavigate();
  const { attempt } = useNotify();
  const { is_owner } = useUser();
  const { data: issue, error } = useData<IssueDetail>(
    withQuery("issue", { id })
  );
  const [editing, setEditing] = useState(false);

  if (!issue) return <Loading error={error} />;

  const change = (fields: object) =>
    attempt(() => post("issues/update", { id: issue.id, ...fields }));
  const remove = (kind: string, entry: number) =>
    attempt(() => post("issues/delete-entry", { id: issue.id, kind, entry }));
  const deleteButton = (kind: string, entry: number) =>
    is_owner && (
      <ConfirmButton
        label="Delete"
        aria-label={`Delete ${kind}`}
        question={`Delete this ${kind}?`}
        explanation="It can't be undone, except by going back to a backup."
        onConfirm={() => remove(kind, entry)}
        sx={{ minWidth: 0, py: 0 }}
      />
    );

  return (
    <>
      <Box
        sx={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "start",
          gap: 1.5,
          mb: 2,
        }}
      >
        <Typography
          variant="h5"
          component="h1"
          sx={{ flex: "1 1 400px", overflowWrap: "anywhere" }}
        >
          <Box component="span" sx={{ color: "text.secondary" }}>
            #{issue.id}
          </Box>{" "}
          {issue.title}
        </Typography>
        <Choice
          label="Status"
          value={issue.status}
          options={STATUSES}
          onChange={(status) => change({ status })}
          width={240}
        />
        <Choice
          label="Priority"
          value={issue.priority}
          options={PRIORITIES}
          onChange={(priority) => change({ priority })}
          width={120}
        />
        <Button variant="outlined" onClick={() => setEditing(true)}>
          Edit
        </Button>
        {is_owner && !issue.approved && (
          <Button
            variant="contained"
            onClick={() =>
              attempt(() => post("issues/approve", { id: issue.id }))
            }
          >
            Approve
          </Button>
        )}
      </Box>

      <Box
        sx={{
          display: "grid",
          gridTemplateColumns: {
            xs: "minmax(0, 1fr)",
            md: "minmax(0, 2fr) minmax(0, 1fr)",
          },
          gap: 2,
          alignItems: "start",
        }}
      >
        <Box sx={{ display: "grid", gap: 2, minWidth: 0 }}>
          <Section title="Description">
            {issue.description ? (
              <RichText text={issue.description} />
            ) : (
              <Typography color="textSecondary">No description.</Typography>
            )}
          </Section>

          <Section title="Decisions" count={issue.decisions.length}>
            {issue.decisions.map((decision) => (
              <Box key={decision.id} sx={{ mb: 1.5 }}>
                <RichText text={decision.decision} />
                {decision.reason && (
                  <Box sx={{ color: "text.secondary" }}>
                    <RichText text={`Because: ${decision.reason}`} />
                  </Box>
                )}
                <Typography
                  variant="body2"
                  component="div"
                  color="textSecondary"
                >
                  {decision.date}, written by{" "}
                  <Author
                    name={decision.author}
                    assistant={decision.by_assistant}
                  />{" "}
                  {deleteButton("decision", decision.id)}
                </Typography>
              </Box>
            ))}
            <EntryForm
              label="What was decided"
              second="Why"
              button="Add"
              onSend={(decision, reason) =>
                attempt(() =>
                  post("issues/decide", { id: issue.id, decision, reason })
                )
              }
            />
          </Section>

          <Section title="History">
            {issue.history.map((event) => (
              <Box key={event.id} sx={{ mb: 1.5 }}>
                <Typography
                  variant="body2"
                  component="div"
                  color="textSecondary"
                >
                  <Author name={event.author} assistant={event.by_assistant} />{" "}
                  {event.text === null && <Change event={event} />}{" "}
                  <time dateTime={event.at}>{formatTime(event.at)}</time>{" "}
                  {event.text !== null && deleteButton("comment", event.id)}
                </Typography>
                {event.text !== null && <RichText text={event.text} />}
              </Box>
            ))}
            <EntryForm
              label="Comment"
              button="Send"
              onSend={(text) =>
                attempt(() => post("issues/comment", { id: issue.id, text }))
              }
            />
          </Section>
        </Box>

        <Box sx={{ display: "grid", gap: 2, minWidth: 0 }}>
          <Section title="Details">
            <Fact name="Type">{issue.type}</Fact>
            <Fact name={issue.projects.length > 1 ? "Done in" : "Project"}>
              {issue.projects.map((project) => (
                <Box
                  key={project.name}
                  sx={{ display: "flex", alignItems: "center", gap: 1 }}
                >
                  {issue.projects.length > 1 && (
                    <FormControlLabel
                      sx={{ mr: 0 }}
                      control={
                        <Checkbox
                          size="small"
                          sx={{ p: 0.5 }}
                          checked={project.done}
                          disabled={project.release !== null || !issue.approved}
                          slotProps={{
                            input: { "aria-label": `Done in ${project.name}` },
                          }}
                          onChange={(_, done) =>
                            attempt(() =>
                              post("issues/project-done", {
                                id: issue.id,
                                project: project.name,
                                done,
                              })
                            )
                          }
                        />
                      }
                      label=""
                    />
                  )}
                  <Link
                    component={RouterLink}
                    to={withQuery("/", { project: project.name })}
                  >
                    {project.name}
                  </Link>
                  {project.release && `in ${project.release}`}
                </Box>
              ))}
            </Fact>
            <Fact name="Asked by">
              {issue.asked_by}
              {issue.asked_on && `, ${issue.asked_on}`}
              {!issue.approved && ", not approved yet"}
            </Fact>
            {issue.waits_for && (
              <Fact name={`Waits for (${issue.waits_on})`}>
                {issue.waits_for}{" "}
                <Button size="small" onClick={() => change({ waits_for: "" })}>
                  It happened
                </Button>
              </Fact>
            )}
            {issue.parent && <Related name="Part of" issues={[issue.parent]} />}
            <Related
              name={`Parts, ${issue.parts.closed} of ${issue.parts.total} closed`}
              issues={issue.children}
            />
            <Related name="Needs first" issues={issue.dependencies} />
            <Related name="Needed by" issues={issue.dependents} />
            {issue.labels.length > 0 && (
              <Fact name="Labels">
                {issue.labels.map((label) => (
                  <Chip
                    key={label}
                    size="small"
                    label={label}
                    clickable
                    component={RouterLink}
                    to={withQuery("/issues", { view: "list", label })}
                    sx={{ mr: 0.5 }}
                  />
                ))}
              </Fact>
            )}
          </Section>

          <Section title="Links" count={issue.links.length}>
            {issue.links.map((link) => (
              <Box key={link.id} sx={{ overflowWrap: "anywhere" }}>
                <Link href={link.url} target="_blank" rel="noreferrer">
                  {link.title || shortUrl(link.url)}
                </Link>{" "}
                {deleteButton("link", link.id)}
              </Box>
            ))}
            <EntryForm
              label="Address"
              second="Name (optional)"
              button="Add"
              onSend={(url, title) =>
                attempt(() => post("issues/link", { id: issue.id, url, title }))
              }
            />
          </Section>

          {is_owner && (
            <ConfirmButton
              label="Delete this issue"
              question={`Delete #${issue.id}?`}
              explanation="Its comments and decisions go too. To keep them, change the status to dropped instead."
              onConfirm={async () => {
                const worked = await attempt(
                  () => post("issues/delete", { id: issue.id }),
                  `Deleted #${issue.id}`
                );
                if (worked) navigate("/issues");
              }}
            />
          )}
        </Box>
      </Box>
      {editing && <IssueForm issue={issue} onClose={() => setEditing(false)} />}
    </>
  );
}
