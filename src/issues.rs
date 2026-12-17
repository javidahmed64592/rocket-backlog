//! Looking up issues.

use rocket::State;
use rocket::serde::json::Json;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection};

use crate::db::Store;
use crate::error::{ApiError, ApiResult};
use crate::projects::{find_group, find_project};
use crate::user::User;
use crate::values::{AskedBy, Kind, Priority, Status, WaitsOn};

/// How many issues a list has, unless the request asks for another number.
const DEFAULT_LIMIT: i64 = 50;

/// One of an issue's projects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueProject {
    /// The project's name.
    pub name: String,
    /// Whether this project has the change already.
    pub done: bool,
    /// The version that the change was released in.
    pub release: Option<String>,
}

/// How far the issues are that are part of another one.
#[derive(Debug, Clone, Serialize)]
pub struct Parts {
    /// How many there are.
    pub total: i64,
    /// How many of them are done, released or dropped.
    pub closed: i64,
}

/// An issue as it appears in lists.
#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    /// Identifies the issue, and never changes.
    pub id: i64,
    /// What it's about, in one line.
    pub title: String,
    /// What kind of work it is.
    #[serde(rename = "type")]
    pub kind: Kind,
    /// How far it is.
    pub status: Status,
    /// How important it is.
    pub priority: Priority,
    /// Who asked for it.
    pub asked_by: AskedBy,
    /// When they asked.
    pub asked_on: Option<String>,
    /// Whether the owner agrees that it should be done. Only an assistant's ideas start without.
    pub approved: bool,
    /// The projects that need the change.
    pub projects: Vec<IssueProject>,
    /// Labels, in alphabetical order.
    pub labels: Vec<String>,
    /// What has to happen first, if anything.
    pub waits_for: String,
    /// Who that depends on.
    pub waits_on: Option<WaitsOn>,
    /// The bigger issue that this is a part of.
    pub part_of: Option<i64>,
    /// The issues that this one needs first, finished or not.
    pub depends_on: Vec<i64>,
    /// The ones among them that aren't finished.
    pub blocked_by: Vec<i64>,
    /// The issues that are part of this one.
    pub parts: Parts,
    /// Goes up with each change. Send it when changing the issue.
    pub revision: i64,
    /// When it was added.
    pub created_at: String,
    /// When it last changed.
    pub updated_at: String,
    /// When it was done, if it is.
    pub finished_at: Option<String>,
}

impl Issue {
    /// Why nobody should start on the issue yet, if there is a reason.
    pub fn obstacle(&self) -> Option<String> {
        if !self.waits_for.is_empty() {
            Some(format!("It waits for: {}", self.waits_for))
        } else if !self.blocked_by.is_empty() {
            let ids: Vec<_> = self.blocked_by.iter().map(|id| format!("#{id}")).collect();
            Some(format!("It needs {} first", ids.join(", ")))
        } else {
            None
        }
    }
}

/// Another issue, as a link.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct IssueRef {
    id: i64,
    title: String,
    status: String,
}

/// A web address that belongs to an issue.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Link {
    /// Identifies the link when it's removed.
    pub id: i64,
    /// The address.
    pub url: String,
    /// What it is, if the address doesn't say enough.
    pub title: String,
}

/// Something that was decided, so that nobody has to ask again.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Decision {
    /// Identifies the decision when it's deleted.
    pub id: i64,
    /// When it was decided.
    pub date: String,
    /// What was decided.
    pub decision: String,
    /// Why.
    pub reason: String,
    /// Who wrote it down.
    pub author: String,
    /// Whether that was an assistant.
    pub by_assistant: bool,
}

/// A comment or a change.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Event {
    /// Identifies a comment when it's deleted.
    pub id: i64,
    /// When it happened.
    pub at: String,
    /// Who did it.
    pub author: String,
    /// Whether that was an assistant.
    pub by_assistant: bool,
    /// The text of a comment.
    pub text: Option<String>,
    /// What changed, for a change.
    pub field: Option<String>,
    /// What it was before.
    pub old: Option<String>,
    /// What it is now.
    pub new: Option<String>,
}

/// Everything about one issue.
#[derive(Debug, Serialize)]
pub struct IssueDetail {
    #[serde(flatten)]
    issue: Issue,
    description: String,
    links: Vec<Link>,
    decisions: Vec<Decision>,
    history: Vec<Event>,
    parent: Option<IssueRef>,
    children: Vec<IssueRef>,
    dependencies: Vec<IssueRef>,
    dependents: Vec<IssueRef>,
}

/// What to look for. Everything that's given has to match.
#[derive(Debug, Default, FromForm)]
pub struct Filter {
    /// Words to find in any text: the title, description, comments, decisions and so on.
    pub q: Option<String>,
    /// A project's name.
    pub project: Option<String>,
    /// A group's name.
    pub group: Option<String>,
    /// One or more statuses, with commas between them.
    pub status: Option<String>,
    /// One or more types, with commas between them.
    #[field(name = "type")]
    pub kind: Option<String>,
    /// One or more priorities, with commas between them.
    pub priority: Option<String>,
    /// A label.
    pub label: Option<String>,
    /// Who asked for it.
    pub asked_by: Option<String>,
    /// Whether to leave out issues that are done, released or dropped, or everything else.
    pub open: Option<bool>,
    /// The most issues to return.
    pub limit: Option<i64>,
}

/// The issues that match a filter.
#[derive(Serialize)]
pub struct IssueList {
    /// How many match, also if there are more than the limit.
    total: usize,
    issues: Vec<Issue>,
}

/// Selects everything in an [`Issue`]. The lists are JSON, so that one query is enough.
const SELECT_ISSUES: &str = "SELECT i.*,
    (SELECT json_group_array(json_object('name', name, 'done', json(iif(done, 'true', 'false')), 'release', version))
     FROM (SELECT p.name, ip.done, r.version FROM issue_projects ip
           JOIN projects p ON p.id = ip.project_id LEFT JOIN releases r ON r.id = ip.release_id
           WHERE ip.issue_id = i.id ORDER BY p.name COLLATE NOCASE)) AS projects,
    (SELECT json_group_array(label) FROM (SELECT label FROM issue_labels WHERE issue_id = i.id ORDER BY label)) AS labels,
    (SELECT json_group_array(depends_on) FROM
        (SELECT depends_on FROM issue_dependencies WHERE issue_id = i.id ORDER BY depends_on)) AS depends_on,
    (SELECT json_group_array(id) FROM
        (SELECT d.id FROM issue_dependencies x JOIN issues d ON d.id = x.depends_on
         WHERE x.issue_id = i.id AND d.status NOT IN ('done', 'released', 'dropped') ORDER BY d.id)) AS blocked_by,
    (SELECT count(*) FROM issues c WHERE c.part_of = i.id) AS parts_total,
    (SELECT count(*) FROM issues c WHERE c.part_of = i.id
        AND c.status IN ('done', 'released', 'dropped')) AS parts_closed
    FROM issues i WHERE 1 = 1";

/// Reads a value that this app wrote, so anything unexpected is a damaged database.
fn stored<T>(result: ApiResult<T>) -> Result<T, sqlx::Error> {
    result.map_err(|e| sqlx::Error::Decode(e.message.into()))
}

/// Reads a column that holds a JSON list.
fn json_list<T: serde::de::DeserializeOwned>(
    row: &SqliteRow,
    column: &str,
) -> Result<Vec<T>, sqlx::Error> {
    serde_json::from_str(row.try_get(column)?).map_err(|e| sqlx::Error::Decode(e.into()))
}

impl<'r> sqlx::FromRow<'r, SqliteRow> for Issue {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        let waits_on: Option<&str> = row.try_get("waits_on")?;
        Ok(Self {
            id: row.try_get("id")?,
            title: row.try_get("title")?,
            kind: stored(Kind::parse(row.try_get("type")?))?,
            status: stored(Status::parse(row.try_get("status")?))?,
            priority: stored(Priority::parse(row.try_get("priority")?))?,
            asked_by: stored(AskedBy::parse(row.try_get("asked_by")?))?,
            asked_on: row.try_get("asked_on")?,
            approved: row.try_get("approved")?,
            projects: json_list(row, "projects")?,
            labels: json_list(row, "labels")?,
            waits_for: row.try_get("waits_for")?,
            waits_on: stored(waits_on.map(WaitsOn::parse).transpose())?,
            part_of: row.try_get("part_of")?,
            depends_on: json_list(row, "depends_on")?,
            blocked_by: json_list(row, "blocked_by")?,
            parts: Parts {
                total: row.try_get("parts_total")?,
                closed: row.try_get("parts_closed")?,
            },
            revision: row.try_get("revision")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            finished_at: row.try_get("finished_at")?,
        })
    }
}

/// Returns one issue, or explains that it doesn't exist.
pub async fn load_issue(db: &mut SqliteConnection, id: i64) -> ApiResult<Issue> {
    let mut query = QueryBuilder::<Sqlite>::new(SELECT_ISSUES);
    query.push(" AND i.id = ").push_bind(id);
    query
        .build_query_as()
        .fetch_optional(db)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("There is no issue #{id}")))
}

/// Adds a condition for a column that can have one of several words.
fn push_words<T>(
    query: &mut QueryBuilder<Sqlite>,
    column: &'static str,
    words: &str,
    parse: fn(&str) -> ApiResult<T>,
    as_str: fn(T) -> &'static str,
) -> ApiResult<()> {
    query.push(" AND ").push(column).push(" IN (");
    let mut separated = query.separated(", ");
    for word in words.split(',') {
        separated.push_bind(as_str(parse(word)?));
    }
    query.push(")");
    Ok(())
}

/// Returns the issues that match, in the order that they should be done in.
///
/// Ignores the limit. Issues whose projects are all archived only appear when the filter names
/// the project.
pub async fn find_issues(db: &mut SqliteConnection, filter: &Filter) -> ApiResult<Vec<Issue>> {
    /// Treats an empty value like a missing one, as an empty choice on the page sends that.
    fn given(value: &Option<String>) -> Option<&str> {
        value.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }

    let mut query = QueryBuilder::<Sqlite>::new(SELECT_ISSUES);
    if let Some(project) = given(&filter.project) {
        let id = find_project(db, project).await?;
        query
            .push(
                " AND EXISTS (SELECT 1 FROM issue_projects WHERE issue_id = i.id AND project_id = ",
            )
            .push_bind(id)
            .push(")");
    } else {
        query.push(
            " AND EXISTS (SELECT 1 FROM issue_projects ip JOIN projects p ON p.id = ip.project_id
                WHERE ip.issue_id = i.id AND NOT p.archived",
        );
        if let Some(group) = given(&filter.group) {
            let id = find_group(db, group).await?;
            query.push(" AND p.group_id = ").push_bind(id);
        }
        query.push(")");
    }
    if let Some(words) = given(&filter.status) {
        push_words(&mut query, "i.status", words, Status::parse, Status::as_str)?;
    }
    if let Some(words) = given(&filter.kind) {
        push_words(&mut query, "i.type", words, Kind::parse, Kind::as_str)?;
    }
    if let Some(words) = given(&filter.priority) {
        push_words(
            &mut query,
            "i.priority",
            words,
            Priority::parse,
            Priority::as_str,
        )?;
    }
    if let Some(words) = given(&filter.asked_by) {
        push_words(
            &mut query,
            "i.asked_by",
            words,
            AskedBy::parse,
            AskedBy::as_str,
        )?;
    }
    if let Some(label) = given(&filter.label) {
        query
            .push(" AND EXISTS (SELECT 1 FROM issue_labels WHERE issue_id = i.id AND label = ")
            .push_bind(label.to_string())
            .push(")");
    }
    if let Some(open) = filter.open {
        query.push(if open {
            " AND i.status NOT IN ('done', 'released', 'dropped')"
        } else {
            " AND i.status IN ('done', 'released', 'dropped')"
        });
    }
    for word in given(&filter.q).unwrap_or_default().split_whitespace() {
        if let Some(id) = word.strip_prefix('#').and_then(|id| id.parse::<i64>().ok()) {
            query.push(" AND i.id = ").push_bind(id);
            continue;
        }
        let escaped = word
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        query
            .push(
                " AND EXISTS (SELECT 1 FROM (
                    SELECT i.title AS text UNION ALL SELECT i.description UNION ALL SELECT i.waits_for
                    UNION ALL SELECT label FROM issue_labels WHERE issue_id = i.id
                    UNION ALL SELECT url || ' ' || title FROM links WHERE issue_id = i.id
                    UNION ALL SELECT decision || ' ' || reason FROM decisions WHERE issue_id = i.id
                    UNION ALL SELECT text FROM history WHERE issue_id = i.id AND text IS NOT NULL
                ) WHERE text LIKE ",
            )
            .push_bind(format!("%{escaped}%"))
            .push(" ESCAPE '\\')");
    }
    query.push(" ORDER BY i.position, i.id");
    Ok(query.build_query_as().fetch_all(db).await?)
}

/// Lists the issues that match a filter.
#[get("/issues?<filter..>")]
pub async fn list(_user: User, store: &State<Store>, filter: Filter) -> ApiResult<Json<IssueList>> {
    let mut db = store.pool.acquire().await?;
    let mut issues = find_issues(&mut db, &filter).await?;
    let total = issues.len();
    let limit = filter.limit.unwrap_or(DEFAULT_LIMIT);
    issues.truncate(usize::try_from(limit).unwrap_or_default());
    Ok(Json(IssueList { total, issues }))
}

/// Returns an issue's decisions, oldest first.
pub async fn load_decisions(
    db: &mut SqliteConnection,
    id: i64,
) -> Result<Vec<Decision>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM decisions WHERE issue_id = ? ORDER BY date, id")
        .bind(id)
        .fetch_all(db)
        .await
}

/// Returns an issue's comments and changes, oldest first.
pub async fn load_history(db: &mut SqliteConnection, id: i64) -> Result<Vec<Event>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM history WHERE issue_id = ? ORDER BY at, id")
        .bind(id)
        .fetch_all(db)
        .await
}

/// Returns an issue's links, in the order that they were added.
pub async fn load_links(db: &mut SqliteConnection, id: i64) -> Result<Vec<Link>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM links WHERE issue_id = ? ORDER BY id")
        .bind(id)
        .fetch_all(db)
        .await
}

/// Returns everything about an issue.
pub async fn load_detail(db: &mut SqliteConnection, id: i64) -> ApiResult<IssueDetail> {
    let issue = load_issue(db, id).await?;
    Ok(IssueDetail {
        description: sqlx::query_scalar("SELECT description FROM issues WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *db)
            .await?,
        links: load_links(db, id).await?,
        decisions: load_decisions(db, id).await?,
        history: load_history(db, id).await?,
        parent: sqlx::query_as("SELECT id, title, status FROM issues WHERE id = ?")
            .bind(issue.part_of)
            .fetch_optional(&mut *db)
            .await?,
        children: sqlx::query_as(
            "SELECT id, title, status FROM issues WHERE part_of = ? ORDER BY position, id",
        )
        .bind(id)
        .fetch_all(&mut *db)
        .await?,
        dependencies: sqlx::query_as(
            "SELECT i.id, i.title, i.status FROM issue_dependencies d JOIN issues i ON i.id = d.depends_on
             WHERE d.issue_id = ? ORDER BY i.position, i.id",
        )
        .bind(id)
        .fetch_all(&mut *db)
        .await?,
        dependents: sqlx::query_as(
            "SELECT i.id, i.title, i.status FROM issue_dependencies d JOIN issues i ON i.id = d.issue_id
             WHERE d.depends_on = ? ORDER BY i.position, i.id",
        )
        .bind(id)
        .fetch_all(&mut *db)
        .await?,
        issue,
    })
}

/// Returns everything about one issue.
#[get("/issue?<id>")]
pub async fn get(_user: User, store: &State<Store>, id: i64) -> ApiResult<Json<IssueDetail>> {
    let mut db = store.pool.acquire().await?;
    Ok(Json(load_detail(&mut db, id).await?))
}
