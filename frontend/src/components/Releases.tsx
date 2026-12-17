import {
  Box,
  Button,
  Checkbox,
  FormControlLabel,
  TextField,
  Typography,
} from "@mui/material";
import { type SubmitEvent, useState } from "react";

import ConfirmButton from "@/components/ConfirmButton";
import IssueLink from "@/components/IssueLink";
import Loading from "@/components/Loading";
import Section from "@/components/Section";
import { post, withQuery } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import type { Release, ReleasedIssue, ReleaseList } from "@/lib/types";
import { useData } from "@/lib/useData";
import { useUser } from "@/lib/user";

function Issues({ issues }: { issues: ReleasedIssue[] }) {
  return (
    <Box component="ul" sx={{ my: 0.5, pl: 3 }}>
      {issues.map((issue) => (
        <li key={issue.id}>
          <IssueLink issue={issue} />
        </li>
      ))}
    </Box>
  );
}

/** Says that people can get a release now. */
export function PublishButton({ release }: { release: Release }) {
  const { attempt } = useNotify();
  const { project, version } = release;
  return (
    <Button
      size="small"
      onClick={() =>
        attempt(
          () => post("releases/publish", { project, version }),
          `${project} ${version} is published`
        )
      }
    >
      It's published
    </Button>
  );
}

/** What the project's next version will have, and what is in the earlier ones. */
export default function Releases({ project }: { project: string }) {
  const { attempt } = useNotify();
  const { is_owner } = useUser();
  const { data, error } = useData<ReleaseList>(
    withQuery("releases", { project })
  );
  const [version, setVersion] = useState("");
  const [published, setPublished] = useState(false);

  async function release(e: SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    const worked = await attempt(
      () => post("releases/create", { project, version, published }),
      `Released ${project} ${version}`
    );
    if (worked) {
      setVersion("");
      setPublished(false);
    }
  }

  if (!data) return <Loading error={error} />;
  const waiting = data.unreleased.flatMap(({ issues }) => issues);
  return (
    <Section
      title="Releases"
      hint="Finished issues wait here until you release a new version."
    >
      {waiting.length > 0 ? (
        <Issues issues={waiting} />
      ) : (
        <Typography color="textSecondary">
          Nothing is finished and unreleased.
        </Typography>
      )}
      <Box
        component="form"
        onSubmit={release}
        sx={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 1,
          my: 1.5,
        }}
      >
        <TextField
          size="small"
          label="New version"
          value={version}
          onChange={(e) => setVersion(e.target.value)}
          sx={{ width: 150 }}
        />
        <FormControlLabel
          control={
            <Checkbox
              size="small"
              checked={published}
              onChange={(e) => setPublished(e.target.checked)}
            />
          }
          label="Published"
        />
        <Button type="submit" variant="outlined" disabled={!version.trim()}>
          Release
        </Button>
      </Box>
      {data.releases.map((item) => (
        <Box
          key={item.version}
          sx={{ borderTop: 1, borderColor: "divider", py: 1 }}
        >
          <Box
            sx={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              gap: 1,
            }}
          >
            <Typography component="h3" sx={{ fontWeight: 700, flexGrow: 1 }}>
              {item.version}{" "}
              <Box component="span" sx={{ color: "text.secondary" }}>
                {item.date}
                {!item.published && ", not published"}
              </Box>
            </Typography>
            {!item.published && <PublishButton release={item} />}
            {is_owner && (
              <ConfirmButton
                label="Delete"
                question={`Delete the release ${item.version}?`}
                explanation="Its issues will be finished but unreleased again. The project's version stays as it is."
                onConfirm={() =>
                  attempt(() =>
                    post("releases/delete", { project, version: item.version })
                  )
                }
              />
            )}
          </Box>
          <Issues issues={item.issues} />
        </Box>
      ))}
    </Section>
  );
}
