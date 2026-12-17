-- The first version of the database. Don't change it: add a new migration in db.rs instead.

CREATE TABLE project_groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    group_id INTEGER REFERENCES project_groups (id) ON DELETE SET NULL,
    description TEXT NOT NULL DEFAULT '',
    version TEXT,
    published INTEGER NOT NULL DEFAULT 0,
    next TEXT NOT NULL DEFAULT '',
    archived INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE releases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    date TEXT NOT NULL,
    published INTEGER NOT NULL DEFAULT 0,
    UNIQUE (project_id, version)
);

-- `position` is the order that things should be done in, across all projects.
-- `revision` goes up with each change, so that nobody overwrites a change they haven't seen.
CREATE TABLE issues (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    type TEXT NOT NULL,
    status TEXT NOT NULL,
    priority TEXT NOT NULL,
    asked_by TEXT NOT NULL,
    asked_on TEXT,
    approved INTEGER NOT NULL,
    waits_for TEXT NOT NULL DEFAULT '',
    waits_on TEXT,
    part_of INTEGER REFERENCES issues (id) ON DELETE SET NULL,
    position INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    finished_at TEXT
);

CREATE INDEX issues_by_position ON issues (position);
CREATE INDEX issues_by_parent ON issues (part_of);

-- `done` says which of an issue's projects have the change already.
CREATE TABLE issue_projects (
    issue_id INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    done INTEGER NOT NULL DEFAULT 0,
    release_id INTEGER REFERENCES releases (id) ON DELETE SET NULL,
    PRIMARY KEY (issue_id, project_id)
);

CREATE INDEX issue_projects_by_project ON issue_projects (project_id);
CREATE INDEX issue_projects_by_release ON issue_projects (release_id);

CREATE TABLE issue_dependencies (
    issue_id INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    depends_on INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    PRIMARY KEY (issue_id, depends_on)
);

CREATE INDEX issue_dependencies_by_target ON issue_dependencies (depends_on);

CREATE TABLE issue_labels (
    issue_id INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    label TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (issue_id, label)
);

CREATE TABLE links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    issue_id INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    url TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT ''
);

CREATE INDEX links_by_issue ON links (issue_id);

CREATE TABLE decisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    issue_id INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    decision TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    author TEXT NOT NULL,
    by_assistant INTEGER NOT NULL
);

CREATE INDEX decisions_by_issue ON decisions (issue_id);

-- Comments have `text`, and changes have `field`, `old` and `new`.
CREATE TABLE history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    issue_id INTEGER NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    at TEXT NOT NULL,
    author TEXT NOT NULL,
    by_assistant INTEGER NOT NULL,
    text TEXT,
    field TEXT,
    old TEXT,
    new TEXT
);

CREATE INDEX history_by_issue ON history (issue_id);
