import { Alert, Box, Button, Typography } from "@mui/material";
import { type ChangeEvent, useState } from "react";

import ConfirmButton from "@/components/ConfirmButton";
import Loading from "@/components/Loading";
import Section from "@/components/Section";
import { post, upload, withQuery } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import { backupTime, formatSize } from "@/lib/text";
import type { Backup, ImportResult } from "@/lib/types";
import { useData } from "@/lib/useData";
import { useUser } from "@/lib/user";

/** Says what an import added, or would add. */
function describe(result: ImportResult): string {
  const { groups, projects, releases, issues, skipped } = result;
  const counts = `${issues} issues, ${projects} projects, ${groups} groups and ${releases} releases`;
  const existing =
    skipped.length > 0
      ? ` ${skipped.length} issues exist already and stay as they are.`
      : "";
  return `${result.dry_run ? "This file would add" : "Added"} ${counts}.${existing}`;
}

/** Adds what's in a file, after showing what that would be. */
function Import() {
  const { attempt } = useNotify();
  const [file, setFile] = useState<{ name: string; yaml: string } | null>(null);
  const [result, setResult] = useState<ImportResult | null>(null);

  const run = (yaml: string, dry_run: boolean) =>
    attempt(async () => {
      setResult(await post<ImportResult>("import", { yaml, dry_run }));
    });

  async function pick(e: ChangeEvent<HTMLInputElement>) {
    const picked = e.target.files?.[0];
    // Otherwise picking the same file again, after correcting it, does nothing
    e.target.value = "";
    if (!picked) return;
    const yaml = await picked.text();
    setResult(null);
    setFile((await run(yaml, true)) ? { name: picked.name, yaml } : null);
  }

  return (
    <>
      <Button component="label" variant="outlined">
        Choose a file
        <input
          type="file"
          accept=".yaml,.yml"
          aria-label="File to import"
          onChange={pick}
          hidden
        />
      </Button>
      {file && result && (
        <Alert
          severity={result.dry_run ? "info" : "success"}
          variant="outlined"
          sx={{ mt: 2 }}
          action={
            result.dry_run && (
              <Button onClick={() => run(file.yaml, false)}>Import</Button>
            )
          }
        >
          <strong>{file.name}</strong>
          <br />
          {describe(result)}
        </Alert>
      )}
    </>
  );
}

/** Going back to an earlier state. */
function Backups() {
  const { attempt } = useNotify();
  const { is_owner } = useUser();
  const { data, error } = useData<Backup[]>("backups");
  if (!data) return <Loading error={error} />;

  function add(e: ChangeEvent<HTMLInputElement>) {
    const picked = e.target.files?.[0];
    e.target.value = "";
    if (picked) {
      attempt(
        () => upload("backups/upload", picked),
        "Added the backup at the top of the list. Go back to it to use it."
      );
    }
  }

  return (
    <Section
      title="Backups"
      count={data.length}
      hint="The server makes one every day. It keeps all of them for 30 days, and then one for each month. To move everything to another server, download a backup here and add it there."
      actions={
        is_owner && (
          <>
            <Button size="small" component="label">
              Add from a file
              <input
                type="file"
                accept=".sqlite"
                aria-label="Backup to add"
                onChange={add}
                hidden
              />
            </Button>
            <Button
              size="small"
              onClick={() =>
                attempt(() => post("backups/create"), "Made a backup")
              }
            >
              Make one now
            </Button>
          </>
        )
      }
    >
      {data.map(({ name, size }) => (
        <Box
          key={name}
          sx={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            gap: 1,
          }}
        >
          <Typography sx={{ flexGrow: 1 }}>
            {backupTime(name)}{" "}
            <Box component="span" sx={{ color: "text.secondary" }}>
              {formatSize(size)}
            </Box>
          </Typography>
          {is_owner && (
            <Button
              component="a"
              href={`/api/${withQuery("backups/download", { name })}`}
              download
              aria-label={`Download the backup from ${backupTime(name)}`}
            >
              Download
            </Button>
          )}
          {is_owner && (
            <ConfirmButton
              label="Go back to this"
              question={`Go back to ${backupTime(name)}?`}
              explanation="Everything will be as it was then. A backup of how it is now is made first, so you can undo this."
              onConfirm={() =>
                attempt(
                  () => post("backups/restore", { name }),
                  `Everything is as it was at ${backupTime(name)}`
                )
              }
            />
          )}
        </Box>
      ))}
    </Section>
  );
}

/** Getting everything in and out. */
export default function Data() {
  return (
    <Box
      sx={{ display: "grid", gap: 2, gridTemplateColumns: "minmax(0, 1fr)" }}
    >
      <Section
        title="Export"
        hint="A YAML file with everything: projects, issues, decisions, comments and history."
      >
        <Button component="a" href="/api/export" download variant="outlined">
          Download
        </Button>
      </Section>
      <Section
        title="Import"
        hint="Adds the issues in a YAML file in the same format as the export. You see what it adds first."
      >
        <Import />
      </Section>
      <Backups />
    </Box>
  );
}
