import { Autocomplete, Box, Button, TextField } from "@mui/material";
import { type SubmitEvent, useEffect, useRef, useState } from "react";

import { post } from "@/lib/api";
import { useNotify } from "@/lib/notify";
import { activeProjects, useScope } from "@/lib/scope";
import type { Issue, ProjectList } from "@/lib/types";

/** Where the last project is remembered. */
const STORAGE_KEY = "quick-add-project";

/** Adds an idea with nothing but a title and a project. The N key jumps to it from anywhere. */
export default function QuickAdd({ list }: { list: ProjectList | undefined }) {
  const { attempt, show } = useNotify();
  const [scope] = useScope();
  const [title, setTitle] = useState("");
  const [picked, setPicked] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const names = activeProjects(list).map((project) => project.name);
  const remembered = localStorage.getItem(STORAGE_KEY) ?? "";
  const project =
    [scope.project, picked, remembered].find(
      (name) => name && names.includes(name)
    ) ?? null;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest?.(
        "input, textarea, select, [contenteditable], [role=dialog], [role=combobox]"
      );
      if (e.key === "n" && !e.ctrlKey && !e.metaKey && !e.altKey && !typing) {
        e.preventDefault();
        input.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  async function add(e: SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!title.trim() || !project || busy) return;
    setBusy(true);
    await attempt(async () => {
      const issue = await post<Issue>("issues/create", {
        title,
        projects: [project],
      });
      localStorage.setItem(STORAGE_KEY, project);
      setTitle("");
      show(`Added #${issue.id} to ${project}`);
    });
    setBusy(false);
  }

  return (
    <Box
      component="form"
      onSubmit={add}
      sx={{ display: "flex", flexWrap: "wrap", gap: 1, flexGrow: 1 }}
    >
      <TextField
        size="small"
        label="New idea"
        placeholder="Press N to write one"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        inputRef={input}
        sx={{ flex: "1 1 220px" }}
      />
      <Autocomplete
        size="small"
        options={names}
        value={project}
        // The page's own project wins, as that is what the idea is most likely about
        disabled={Boolean(scope.project) && names.includes(scope.project)}
        onChange={(_, name) => setPicked(name)}
        sx={{ flex: "0 1 220px", minWidth: 160 }}
        renderInput={(params) => <TextField {...params} label="Project" />}
      />
      <Button
        type="submit"
        variant="contained"
        disabled={!title.trim() || !project || busy}
      >
        Add
      </Button>
    </Box>
  );
}
