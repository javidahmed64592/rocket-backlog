import { Autocomplete, TextField } from "@mui/material";

import { activeProjects, type Scope } from "@/lib/scope";
import type { ProjectList } from "@/lib/types";

interface Option extends Scope {
  label: string;
  section: string;
}

/** Picks one project, a group, or everything. */
export default function ScopeSelect({
  list,
  scope,
  onChange,
}: {
  list: ProjectList | undefined;
  scope: Scope;
  onChange: (scope: Scope) => void;
}) {
  const options: Option[] = [
    ...(list?.groups ?? []).map(({ name }) => ({
      label: name,
      section: "Groups",
      project: "",
      group: name,
    })),
    ...activeProjects(list).map(({ name, group }) => ({
      label: name,
      section: group ?? "No group",
      project: name,
      group: "",
    })),
  ];
  const name = scope.project || scope.group;
  // An archived project isn't in the list, but its page can still be open
  const value = name
    ? (options.find(
        (o) =>
          o.project === scope.project && (scope.project || o.label === name)
      ) ?? { ...scope, label: name, section: "" })
    : null;

  return (
    <Autocomplete
      size="small"
      options={options}
      groupBy={(option) => option.section}
      value={value}
      isOptionEqualToValue={(a, b) =>
        a.project === b.project && a.group === b.group
      }
      onChange={(_, option) =>
        onChange({
          project: option?.project ?? "",
          group: option?.group ?? "",
        })
      }
      sx={{ width: 280, maxWidth: "100%" }}
      renderInput={(params) => (
        <TextField
          {...params}
          label="Project or group"
          placeholder="Everything"
        />
      )}
    />
  );
}
