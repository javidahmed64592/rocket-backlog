import {
  Box,
  Button,
  TextField,
  ToggleButton,
  ToggleButtonGroup,
  Typography,
} from "@mui/material";
import { useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";

import Board from "@/components/Board";
import Choice from "@/components/Choice";
import IssueList from "@/components/IssueList";
import Loading from "@/components/Loading";
import ScopeSelect from "@/components/ScopeSelect";
import { withQuery } from "@/lib/api";
import { useScope } from "@/lib/scope";
import {
  ASKERS,
  type IssueList as Data,
  KINDS,
  PRIORITIES,
  type ProjectList,
  STATUSES,
} from "@/lib/types";
import { useData } from "@/lib/useData";

/** The filters that have a select, apart from the project. */
const FILTERS = [
  { name: "type", label: "Type", options: KINDS },
  { name: "priority", label: "Priority", options: PRIORITIES },
  { name: "asked_by", label: "Asked by", options: ASKERS },
] as const;

/** How long to wait after a keystroke before searching. */
const SEARCH_DELAY_MS = 250;

/** Every issue, as a board or a list. The address has the filters, so that it can be bookmarked. */
export default function Issues() {
  const [params, setParams] = useSearchParams();
  const [scope, setScope] = useScope();
  const view = params.get("view") === "list" ? "list" : "board";
  const status = params.get("status") ?? "";
  const query = params.get("q") ?? "";
  const [search, setSearch] = useState(query);

  const set = (name: string, value: string) =>
    setParams(
      (old) => {
        const next = new URLSearchParams(old);
        if (value) next.set(name, value);
        else next.delete(name);
        return next;
      },
      { replace: true }
    );

  useEffect(() => {
    if (search === query) return;
    const timer = setTimeout(
      () =>
        setParams(
          (old) => {
            const next = new URLSearchParams(old);
            if (search) next.set("q", search);
            else next.delete("q");
            return next;
          },
          { replace: true }
        ),
      SEARCH_DELAY_MS
    );
    return () => clearTimeout(timer);
  }, [search, query, setParams]);

  const { data: list } = useData<ProjectList>("projects");
  const { data, error } = useData<Data>(
    withQuery("issues", {
      ...scope,
      ...Object.fromEntries(
        FILTERS.map(({ name }) => [name, params.get(name)])
      ),
      q: query,
      label: params.get("label"),
      status: view === "list" ? status : "",
      // The list has open issues unless the search or the status asks for others too
      open: view === "list" && !status && !query ? "true" : "",
      limit: 10000,
    })
  );

  return (
    <>
      <Box sx={{ display: "flex", flexWrap: "wrap", gap: 1.5, mb: 2 }}>
        <ToggleButtonGroup
          exclusive
          size="small"
          value={view}
          aria-label="View"
          onChange={(_, value) =>
            value && set("view", value === "list" ? value : "")
          }
        >
          <ToggleButton value="board">Board</ToggleButton>
          <ToggleButton value="list">List</ToggleButton>
        </ToggleButtonGroup>
        <TextField
          size="small"
          type="search"
          label="Search"
          placeholder="Any text, or #12"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        <ScopeSelect list={list} scope={scope} onChange={setScope} />
        {FILTERS.map(({ name, label, options }) => (
          <Choice
            key={name}
            label={label}
            value={(params.get(name) ?? "") as ""}
            options={options as readonly string[]}
            onChange={(value) => set(name, value)}
            empty="any"
            width={140}
          />
        ))}
        {view === "list" && (
          <Choice
            label="Status"
            value={status as ""}
            options={STATUSES as readonly string[]}
            onChange={(value) => set("status", value)}
            empty={query ? "any" : "open"}
            width={230}
          />
        )}
        {params.get("label") && (
          <Button onClick={() => set("label", "")}>
            Label: {params.get("label")} ✕
          </Button>
        )}
      </Box>
      {!data ? (
        <Loading error={error} />
      ) : view === "board" ? (
        <Board issues={data.issues} showProjects={!scope.project} />
      ) : (
        <>
          <Typography color="textSecondary" sx={{ mb: 1 }}>
            {data.total} {data.total === 1 ? "issue" : "issues"}, in the order
            to do them in
          </Typography>
          <IssueList
            issues={data.issues}
            sortable
            showStatus
            showProjects={!scope.project}
          />
        </>
      )}
    </>
  );
}
