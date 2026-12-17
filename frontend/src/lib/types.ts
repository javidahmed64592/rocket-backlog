// What the API sends. These mirror the structs in src/ of the server.

export const STATUSES = [
  "idea",
  "ready to start",
  "in progress",
  "waiting for my review",
  "waiting for me to test",
  "done",
  "released",
  "dropped",
] as const;
export type Status = (typeof STATUSES)[number];

export const KINDS = [
  "idea",
  "feature",
  "bug",
  "chore",
  "investigation",
] as const;
export type Kind = (typeof KINDS)[number];

export const PRIORITIES = ["high", "normal", "low"] as const;
export type Priority = (typeof PRIORITIES)[number];

export const ASKERS = ["me", "player", "assistant"] as const;
export type AskedBy = (typeof ASKERS)[number];

export const WAITS_ON = ["me", "assistant", "player", "outside"] as const;
export type WaitsOn = (typeof WAITS_ON)[number];

export interface User {
  name: string;
  is_owner: boolean;
}

export interface Group {
  id: number;
  name: string;
  projects: number;
}

export interface Project {
  id: number;
  name: string;
  group: string | null;
  description: string;
  version: string | null;
  published: boolean;
  next: string;
  archived: boolean;
  open: number;
  unreleased: number;
}

export interface ProjectList {
  groups: Group[];
  projects: Project[];
}

export interface IssueProject {
  name: string;
  done: boolean;
  release: string | null;
}

export interface Issue {
  id: number;
  title: string;
  type: Kind;
  status: Status;
  priority: Priority;
  asked_by: AskedBy;
  asked_on: string | null;
  approved: boolean;
  projects: IssueProject[];
  labels: string[];
  waits_for: string;
  waits_on: WaitsOn | null;
  part_of: number | null;
  depends_on: number[];
  blocked_by: number[];
  parts: { total: number; closed: number };
  revision: number;
  created_at: string;
  updated_at: string;
  finished_at: string | null;
}

export interface IssueRef {
  id: number;
  title: string;
  status: Status;
}

export interface Link {
  id: number;
  url: string;
  title: string;
}

export interface Decision {
  id: number;
  date: string;
  decision: string;
  reason: string;
  author: string;
  by_assistant: boolean;
}

/** A comment has `text`, and a change has `field`, `old` and `new`. */
export interface HistoryEvent {
  id: number;
  at: string;
  author: string;
  by_assistant: boolean;
  text: string | null;
  field: string | null;
  old: string | null;
  new: string | null;
}

export interface IssueDetail extends Issue {
  description: string;
  links: Link[];
  decisions: Decision[];
  history: HistoryEvent[];
  parent: IssueRef | null;
  children: IssueRef[];
  dependencies: IssueRef[];
  dependents: IssueRef[];
}

export interface IssueList {
  total: number;
  issues: Issue[];
}

export interface ReleasedIssue {
  id: number;
  title: string;
  type: Kind;
}

export interface Unreleased {
  project: string;
  issues: ReleasedIssue[];
}

export interface Release extends Unreleased {
  version: string;
  date: string;
  published: boolean;
}

export interface ReleaseList {
  unreleased: Unreleased[];
  releases: Release[];
}

export interface Overview {
  waiting_for_me: Issue[];
  to_approve: Issue[];
  in_progress: Issue[];
  next: Issue[];
  later: Issue[];
  ideas: Issue[];
  finished: Issue[];
  unreleased: Unreleased[];
  unpublished: Release[];
}

export interface Backup {
  name: string;
  size: number;
}

export interface ImportResult {
  dry_run: boolean;
  groups: number;
  projects: number;
  releases: number;
  issues: number;
  skipped: string[];
}
