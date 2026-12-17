//! Importing and exporting everything as YAML that people can read and change.
//!
//! Both use the same format, so an export can be imported again.

use rocket::State;
use rocket::http::{ContentType, Header};
use rocket::serde::json::Json;
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::SqliteConnection;
use std::collections::HashMap;

use crate::body::{Body, Names};
use crate::clock::{check_date, now, today};
use crate::db::Store;
use crate::edit::{check_url, set_dependencies, set_labels, waiting_for};
use crate::error::{ApiError, ApiResult};
use crate::issues::{
    Filter, Issue, find_issues, load_decisions, load_history, load_issue, load_links,
};
use crate::projects::{check_name, load_projects};
use crate::releases::load_releases;
use crate::user::User;
use crate::values::{AskedBy, Kind, Priority, Status};

/// Reads a number as text, as YAML sees `id: 12` and `version: 1.0` as numbers.
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Text(String),
        Whole(i64),
        Number(f64),
    }
    Ok(
        Option::<Input>::deserialize(deserializer)?.map(|input| match input {
            Input::Text(text) => text,
            Input::Whole(number) => number.to_string(),
            Input::Number(number) => format!("{number:?}"),
        }),
    )
}

/// Reads a list whose items can be numbers.
fn texts<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    struct Item(#[serde(deserialize_with = "text")] Option<String>);
    Ok(Vec::<Item>::deserialize(deserializer)?
        .into_iter()
        .filter_map(|item| item.0)
        .collect())
}

/// Leaves `false` out of exports.
fn is_false(value: &bool) -> bool {
    !value
}

/// A whole backlog.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Backlog {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    groups: Vec<GroupEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    projects: Vec<ProjectEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    releases: Vec<ReleaseEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    issues: Vec<IssueEntry>,
}

/// A group in a file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupEntry {
    name: String,
}

/// A project in a file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectEntry {
    name: String,
    group: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default, deserialize_with = "text")]
    version: Option<String>,
    #[serde(default)]
    published: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    next: String,
    #[serde(default, skip_serializing_if = "is_false")]
    archived: bool,
}

/// A release in a file, with the IDs that its issues have in the file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseEntry {
    project: String,
    #[serde(deserialize_with = "text")]
    version: Option<String>,
    date: String,
    #[serde(default)]
    published: bool,
    #[serde(default, deserialize_with = "texts")]
    issues: Vec<String>,
}

/// A link in a file, which is only the address if it has no title.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum LinkEntry {
    Url(String),
    Titled { url: String, title: String },
}

/// A decision in a file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DecisionEntry {
    date: String,
    decision: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    by_assistant: bool,
}

/// A comment or a change in a file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EventEntry {
    at: String,
    author: String,
    #[serde(default, skip_serializing_if = "is_false")]
    by_assistant: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    old: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new: Option<String>,
}

/// An issue in a file. Only the title and the projects are needed.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct IssueEntry {
    /// Only for `part_of`, `depends_on` and releases in the same file.
    #[serde(
        default,
        deserialize_with = "text",
        skip_serializing_if = "Option::is_none"
    )]
    id: Option<String>,
    title: String,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<String>,
    projects: Vec<String>,
    /// The projects that have the change already, if it's only some of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    done_in: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    approved: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    waits_for: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    waits_on: Option<String>,
    #[serde(
        default,
        deserialize_with = "text",
        skip_serializing_if = "Option::is_none"
    )]
    part_of: Option<String>,
    #[serde(
        default,
        deserialize_with = "texts",
        skip_serializing_if = "Vec::is_empty"
    )]
    depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<LinkEntry>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    decisions: Vec<DecisionEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    history: Vec<EventEntry>,
}

/// Collects everything for an export.
async fn collect(db: &mut SqliteConnection) -> ApiResult<Backlog> {
    let groups: Vec<String> = sqlx::query_scalar("SELECT name FROM project_groups ORDER BY id")
        .fetch_all(&mut *db)
        .await?;
    let projects = load_projects(db).await?;
    let project_ids: Vec<_> = projects.iter().map(|project| project.id).collect();
    let releases = load_releases(db, Some(&project_ids)).await?.releases;

    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM issues ORDER BY position, id")
        .fetch_all(&mut *db)
        .await?;
    let mut issues = Vec::new();
    for id in ids {
        let issue = load_issue(db, id).await?;
        issues.push(issue_entry(db, issue).await?);
    }
    Ok(Backlog {
        groups: groups.into_iter().map(|name| GroupEntry { name }).collect(),
        projects: projects
            .into_iter()
            .map(|project| ProjectEntry {
                name: project.name,
                group: project.group,
                description: project.description,
                version: project.version,
                published: project.published,
                next: project.next,
                archived: project.archived,
            })
            .collect(),
        releases: releases
            .into_iter()
            .rev()
            .map(|release| ReleaseEntry {
                project: release.project,
                version: Some(release.version),
                date: release.date,
                published: release.published,
                issues: release.issues.iter().map(|i| i.id.to_string()).collect(),
            })
            .collect(),
        issues,
    })
}

/// Turns an issue into its form in a file.
async fn issue_entry(db: &mut SqliteConnection, issue: Issue) -> Result<IssueEntry, sqlx::Error> {
    let id = issue.id;
    let all_done = issue.status.is_finished();
    Ok(IssueEntry {
        id: Some(id.to_string()),
        title: issue.title,
        kind: Some(issue.kind.to_string()),
        status: Some(issue.status.to_string()),
        priority: Some(issue.priority.to_string()),
        done_in: issue
            .projects
            .iter()
            .filter(|project| project.done && !all_done)
            .map(|project| project.name.clone())
            .collect(),
        projects: issue.projects.into_iter().map(|p| p.name).collect(),
        asked_by: Some(issue.asked_by.to_string()),
        asked_on: issue.asked_on,
        approved: (issue.asked_by == AskedBy::Assistant).then_some(issue.approved),
        waits_on: issue.waits_on.map(|who| who.to_string()),
        waits_for: Some(issue.waits_for).filter(|text| !text.is_empty()),
        part_of: issue.part_of.map(|id| id.to_string()),
        depends_on: issue.depends_on.iter().map(i64::to_string).collect(),
        labels: issue.labels,
        links: load_links(db, id)
            .await?
            .into_iter()
            .map(|link| {
                if link.title.is_empty() {
                    LinkEntry::Url(link.url)
                } else {
                    LinkEntry::Titled {
                        url: link.url,
                        title: link.title,
                    }
                }
            })
            .collect(),
        description: sqlx::query_scalar("SELECT description FROM issues WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *db)
            .await?,
        decisions: load_decisions(db, id)
            .await?
            .into_iter()
            .map(|decision| DecisionEntry {
                date: decision.date,
                decision: decision.decision,
                reason: decision.reason,
                author: Some(decision.author),
                by_assistant: decision.by_assistant,
            })
            .collect(),
        created_at: Some(issue.created_at),
        updated_at: Some(issue.updated_at),
        finished_at: issue.finished_at,
        history: load_history(db, id)
            .await?
            .into_iter()
            .map(|event| EventEntry {
                at: event.at,
                author: event.author,
                by_assistant: event.by_assistant,
                text: event.text,
                field: event.field,
                old: event.old,
                new: event.new,
            })
            .collect(),
    })
}

/// A YAML file that the browser saves.
#[derive(Responder)]
pub struct Download {
    content: String,
    content_type: ContentType,
    disposition: Header<'static>,
}

/// Returns everything as YAML, with decisions, comments and history.
#[get("/export")]
pub async fn export(_user: User, store: &State<Store>) -> ApiResult<Download> {
    // One transaction, so that a change halfway through can't make the parts disagree
    let mut tx = store.pool.begin().await?;
    let backlog = collect(&mut tx).await?;
    let yaml = serde_saphyr::to_string(&backlog).map_err(|e| {
        error!("Failed to write YAML: {e}");
        ApiError::new(
            rocket::http::Status::InternalServerError,
            "The export couldn't be written",
        )
    })?;
    Ok(Download {
        content: yaml,
        content_type: ContentType::new("application", "yaml"),
        disposition: Header::new(
            "Content-Disposition",
            format!("attachment; filename=\"backlog-{}.yaml\"", today()),
        ),
    })
}

/// The body for an import.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// The content of the YAML file.
    yaml: String,
    /// Whether to only check the file and say what it would add.
    #[serde(default)]
    dry_run: bool,
}

/// What an import added.
#[derive(Debug, Default, Serialize)]
pub struct ImportResult {
    dry_run: bool,
    groups: usize,
    projects: usize,
    releases: usize,
    issues: usize,
    /// Titles of issues that weren't added, as there is one with the same title and projects.
    skipped: Vec<String>,
}

/// Reads a file. The library's limits would refuse an export with some thousands of issues, so this
/// raises them to more than fits in a request, which has a limit of its own.
fn read_yaml(yaml: &str) -> Result<Backlog, serde_saphyr::Error> {
    const LIMIT: usize = 50_000_000;
    serde_saphyr::from_str_with_options(
        yaml,
        serde_saphyr::options! {
            budget: serde_saphyr::budget! { max_events: LIMIT, max_nodes: LIMIT },
        },
    )
}

/// Adds everything in a file. What exists already stays as it is, so importing the same file
/// twice does no harm. If anything in the file is wrong, nothing is added.
#[post("/import", data = "<body>")]
pub async fn import(
    user: User,
    store: &State<Store>,
    body: Body<Import>,
) -> ApiResult<Json<ImportResult>> {
    let Import { yaml, dry_run } = body.0;
    let backlog: Backlog =
        read_yaml(&yaml).map_err(|e| ApiError::invalid(format!("The file can't be read: {e}")))?;
    let mut write = store.write().await?;
    let mut result = add_everything(&mut write.tx, &user, backlog).await?;
    result.dry_run = dry_run;
    if !dry_run {
        write.commit().await?;
    }
    Ok(Json(result))
}

/// Finds the ID for a name that the file uses, or explains where the problem is.
fn look_up<T: Copy>(map: &HashMap<String, T>, key: &str, what: &str, place: &str) -> ApiResult<T> {
    map.get(&key.trim().to_lowercase())
        .copied()
        .ok_or_else(|| ApiError::invalid(format!("{place}: there is no {what} '{key}'")))
}

/// Adds the parts of a file in the order that they refer to each other.
async fn add_everything(
    db: &mut SqliteConnection,
    user: &User,
    backlog: Backlog,
) -> ApiResult<ImportResult> {
    let mut result = ImportResult::default();

    for group in &backlog.groups {
        let added =
            sqlx::query("INSERT INTO project_groups (name) VALUES (?) ON CONFLICT DO NOTHING")
                .bind(check_name(&group.name)?)
                .execute(&mut *db)
                .await?;
        result.groups += usize::from(added.rows_affected() > 0);
    }
    let groups: HashMap<String, i64> = sqlx::query_as("SELECT lower(name), id FROM project_groups")
        .fetch_all(&mut *db)
        .await?
        .into_iter()
        .collect();

    for project in &backlog.projects {
        let group = match &project.group {
            Some(group) => Some(look_up(&groups, group, "group", &project.name)?),
            None => None,
        };
        let added = sqlx::query(
            "INSERT INTO projects (name, group_id, description, version, published, next, archived)
             VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(check_name(&project.name)?)
        .bind(group)
        .bind(project.description.trim())
        .bind(project.version.as_deref())
        .bind(project.published)
        .bind(project.next.trim())
        .bind(project.archived)
        .execute(&mut *db)
        .await?;
        result.projects += usize::from(added.rows_affected() > 0);
    }
    let projects: HashMap<String, i64> = sqlx::query_as("SELECT lower(name), id FROM projects")
        .fetch_all(&mut *db)
        .await?
        .into_iter()
        .collect();

    // Issues that exist already, by their title and projects
    let key = |title: &str, names: &mut Vec<String>| {
        names.sort();
        format!("{}\n{}", title.trim().to_lowercase(), names.join("\n"))
    };
    let mut known: HashMap<String, i64> = HashMap::new();
    for issue in find_issues(db, &Filter::default()).await? {
        let mut names = issue
            .projects
            .iter()
            .map(|p| p.name.to_lowercase())
            .collect();
        known.insert(key(&issue.title, &mut names), issue.id);
    }

    let mut ids: HashMap<String, i64> = HashMap::new();
    let mut added: Vec<(i64, &IssueEntry)> = Vec::new();
    for entry in &backlog.issues {
        let mut names = entry
            .projects
            .iter()
            .map(|n| n.trim().to_lowercase())
            .collect();
        let id = match known.get(&key(&entry.title, &mut names)) {
            Some(id) => {
                result.skipped.push(entry.title.clone());
                *id
            }
            None => {
                let id = add_issue(db, user, entry, &projects)
                    .await
                    .map_err(|mut e| {
                        e.message = format!("Issue '{}': {}", entry.title, e.message);
                        e
                    })?;
                added.push((id, entry));
                id
            }
        };
        if let Some(name) = &entry.id
            && ids.insert(name.trim().to_lowercase(), id).is_some()
        {
            return Err(ApiError::invalid(format!(
                "Two issues have the id '{name}'"
            )));
        }
    }
    result.issues = added.len();

    // These can refer to an issue further down in the file
    for (id, entry) in &added {
        if let Some(parent) = &entry.part_of {
            let parent = look_up(&ids, parent, "issue with the id", &entry.title)?;
            sqlx::query("UPDATE issues SET part_of = ? WHERE id = ?")
                .bind(parent)
                .bind(id)
                .execute(&mut *db)
                .await?;
        }
        let mut targets = Vec::new();
        for target in &entry.depends_on {
            targets.push(look_up(&ids, target, "issue with the id", &entry.title)?);
        }
        set_dependencies(db, *id, &targets).await?;
    }
    check_parents(db).await?;

    for release in &backlog.releases {
        let place = format!("Release of {}", release.project);
        let project = look_up(&projects, &release.project, "project", &place)?;
        let version = release
            .version
            .as_deref()
            .ok_or_else(|| ApiError::invalid(format!("{place}: the version is empty")))?;
        let new: Option<i64> = sqlx::query_scalar(
            "INSERT INTO releases (project_id, version, date, published) VALUES (?, ?, ?, ?)
             ON CONFLICT DO NOTHING RETURNING id",
        )
        .bind(project)
        .bind(version)
        .bind(check_date(&release.date)?)
        .bind(release.published)
        .fetch_optional(&mut *db)
        .await?;
        let Some(new) = new else { continue };
        result.releases += 1;
        for issue in &release.issues {
            sqlx::query(
                "UPDATE issue_projects SET release_id = ?, done = 1 WHERE issue_id = ? AND project_id = ?",
            )
            .bind(new)
            .bind(look_up(&ids, issue, "issue with the id", &place)?)
            .bind(project)
            .execute(&mut *db)
            .await?;
        }
    }
    Ok(result)
}

/// Checks that no issue is a part of itself, directly or through others.
async fn check_parents(db: &mut SqliteConnection) -> ApiResult<()> {
    let circle: Option<String> = sqlx::query_scalar(
        "WITH RECURSIVE above (start, id) AS (
            SELECT id, part_of FROM issues WHERE part_of IS NOT NULL
            UNION SELECT above.start, i.part_of FROM issues i JOIN above ON i.id = above.id
                WHERE i.part_of IS NOT NULL
         ) SELECT i.title FROM above JOIN issues i ON i.id = above.start WHERE above.start = above.id LIMIT 1",
    )
    .fetch_optional(db)
    .await?;
    match circle {
        Some(title) => Err(ApiError::invalid(format!("'{title}' is a part of itself"))),
        None => Ok(()),
    }
}

/// Adds one issue of a file, without its connections to others.
async fn add_issue(
    db: &mut SqliteConnection,
    user: &User,
    entry: &IssueEntry,
    projects: &HashMap<String, i64>,
) -> ApiResult<i64> {
    let title = entry.title.trim();
    if title.is_empty() {
        return Err(ApiError::invalid("the title is empty"));
    }
    if entry.projects.is_empty() {
        return Err(ApiError::invalid("it needs at least one project"));
    }
    let kind = entry.kind.as_deref().map_or(Ok(Kind::Idea), Kind::parse)?;
    let status = entry
        .status
        .as_deref()
        .map_or(Ok(Status::Idea), Status::parse)?;
    let priority = entry
        .priority
        .as_deref()
        .map_or(Ok(Priority::Normal), Priority::parse)?;
    let asked_by = entry
        .asked_by
        .as_deref()
        .map_or(Ok(AskedBy::Me), AskedBy::parse)?;
    // An assistant's idea that got further than that must have been approved
    let approved = asked_by != AskedBy::Assistant
        || entry
            .approved
            .unwrap_or(!matches!(status, Status::Idea | Status::Dropped));
    let by_others = entry.decisions.iter().any(|d| d.author.is_some());
    if !user.is_owner
        && ((asked_by == AskedBy::Assistant && (approved || status != Status::Idea))
            || by_others
            || !entry.history.is_empty())
    {
        return Err(ApiError::forbidden(
            "only the owner can import approved ideas of assistants, or what others wrote",
        ));
    }
    let (waits_for, waits_on) = waiting_for(
        entry.waits_for.as_deref().unwrap_or_default(),
        entry.waits_on.as_deref(),
    )?;
    let time = now();
    let created_at = entry.created_at.as_ref().unwrap_or(&time);
    let updated_at = entry.updated_at.as_ref().unwrap_or(&time);
    // Without a time, the issue was finished at some point before the import
    let finished_at = entry
        .finished_at
        .as_ref()
        .or(entry.asked_on.as_ref())
        .unwrap_or(&time);

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO issues (title, description, type, status, priority, asked_by, asked_on, approved, waits_for,
            waits_on, position, created_at, updated_at, finished_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, (SELECT coalesce(max(position), 0) + 1 FROM issues), ?, ?, ?)
         RETURNING id",
    )
    .bind(title)
    .bind(entry.description.trim())
    .bind(kind.as_str())
    .bind(status.as_str())
    .bind(priority.as_str())
    .bind(asked_by.as_str())
    .bind(entry.asked_on.as_deref().map(check_date).transpose()?)
    .bind(approved)
    .bind(waits_for)
    .bind(waits_on.map(|who| who.as_str()))
    .bind(created_at)
    .bind(updated_at)
    .bind(status.is_finished().then_some(finished_at))
    .fetch_one(&mut *db)
    .await?;

    let done_in: Vec<_> = entry
        .done_in
        .iter()
        .map(|n| n.trim().to_lowercase())
        .collect();
    for name in &entry.projects {
        let done = status.is_finished() || done_in.contains(&name.trim().to_lowercase());
        sqlx::query(
            "INSERT INTO issue_projects (issue_id, project_id, done) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(look_up(projects, name, "project", "projects")?)
        .bind(done)
        .execute(&mut *db)
        .await?;
    }
    set_labels(db, id, &Names(entry.labels.clone())).await?;
    for link in &entry.links {
        let (url, title) = match link {
            LinkEntry::Url(url) => (url.as_str(), ""),
            LinkEntry::Titled { url, title } => (url.as_str(), title.trim()),
        };
        sqlx::query("INSERT INTO links (issue_id, url, title) VALUES (?, ?, ?)")
            .bind(id)
            .bind(check_url(url)?)
            .bind(title)
            .execute(&mut *db)
            .await?;
    }
    for decision in &entry.decisions {
        let (author, by_assistant) = match &decision.author {
            Some(author) => (author, decision.by_assistant),
            None => (&user.name, !user.is_owner),
        };
        sqlx::query(
            "INSERT INTO decisions (issue_id, date, decision, reason, author, by_assistant) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(check_date(&decision.date)?)
        .bind(decision.decision.trim())
        .bind(decision.reason.trim())
        .bind(author)
        .bind(by_assistant)
        .execute(&mut *db)
        .await?;
    }
    for event in &entry.history {
        sqlx::query(
            "INSERT INTO history (issue_id, at, author, by_assistant, text, field, old, new)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(&event.at)
        .bind(&event.author)
        .bind(event.by_assistant)
        .bind(&event.text)
        .bind(&event.field)
        .bind(&event.old)
        .bind(&event.new)
        .execute(&mut *db)
        .await?;
    }
    if entry.history.is_empty() {
        sqlx::query(
            "INSERT INTO history (issue_id, at, author, by_assistant, field, old, new)
             VALUES (?, ?, ?, ?, 'imported', '', ?)",
        )
        .bind(id)
        .bind(&time)
        .bind(&user.name)
        .bind(!user.is_owner)
        .bind(title)
        .execute(&mut *db)
        .await?;
    }
    Ok(id)
}
