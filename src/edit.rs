//! Adding and changing issues, and the rules for who can do what.
//!
//! Changes return the issue without its description and history, which would only fill up an
//! assistant's context.

use rocket::State;
use rocket::serde::json::{Json, Value, json};
use serde::Deserialize;
use sqlx::SqliteConnection;

use crate::body::{Body, Ids, Names};
use crate::clock::{check_date, now, today};
use crate::db::Store;
use crate::error::{ApiError, ApiResult};
use crate::issues::{Issue, load_issue};
use crate::projects::find_project;
use crate::user::User;
use crate::values::{AskedBy, Kind, Priority, Status, WaitsOn};

/// Checks that a text has something in it.
fn required<'a>(text: &'a str, what: &str) -> ApiResult<&'a str> {
    match text.trim() {
        "" => Err(ApiError::invalid(format!("The {what} is empty"))),
        text => Ok(text),
    }
}

/// Checks that an address is a web page. Anything else could run a script when it's clicked.
pub fn check_url(url: &str) -> ApiResult<&str> {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    if (lower.starts_with("https://") || lower.starts_with("http://"))
        && !url.contains(char::is_whitespace)
    {
        Ok(url)
    } else {
        Err(ApiError::invalid(format!("'{url}' isn't a web address")))
    }
}

/// Writes a change in an issue's history.
async fn record(
    db: &mut SqliteConnection,
    user: &User,
    issue: i64,
    field: &str,
    old: &str,
    new: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO history (issue_id, at, author, by_assistant, field, old, new) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(issue)
    .bind(now())
    .bind(&user.name)
    .bind(!user.is_owner)
    .bind(field)
    .bind(old)
    .bind(new)
    .execute(db)
    .await?;
    Ok(())
}

/// Adds a comment to an issue.
async fn add_comment(
    db: &mut SqliteConnection,
    user: &User,
    issue: i64,
    text: &str,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO history (issue_id, at, author, by_assistant, text) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(issue)
    .bind(now())
    .bind(&user.name)
    .bind(!user.is_owner)
    .bind(required(text, "comment")?)
    .execute(db)
    .await?;
    Ok(())
}

/// Marks an issue as changed just now.
pub async fn touch(db: &mut SqliteConnection, issue: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE issues SET updated_at = ?, revision = revision + 1 WHERE id = ?")
        .bind(now())
        .bind(issue)
        .execute(db)
        .await?;
    Ok(())
}

/// Finds projects by their names. An issue needs at least one.
async fn find_projects(db: &mut SqliteConnection, names: &Names) -> ApiResult<Vec<i64>> {
    let mut ids = Vec::new();
    for name in &names.0 {
        ids.push(find_project(db, name).await?);
    }
    if ids.is_empty() {
        return Err(ApiError::invalid("An issue needs at least one project"));
    }
    Ok(ids)
}

/// Checks that an issue can be put under another one, without going round in a circle.
async fn check_parent(db: &mut SqliteConnection, issue: i64, parent: i64) -> ApiResult<()> {
    load_issue(db, parent).await?;
    let circle: bool = sqlx::query_scalar(
        "WITH RECURSIVE above (id) AS (
            SELECT ? UNION SELECT i.part_of FROM issues i JOIN above ON i.id = above.id WHERE i.part_of IS NOT NULL
         ) SELECT EXISTS (SELECT 1 FROM above WHERE id = ?)",
    )
    .bind(parent)
    .bind(issue)
    .fetch_one(db)
    .await?;
    if circle {
        return Err(ApiError::invalid(format!(
            "#{issue} can't be part of #{parent}, which is the same issue or a part of it"
        )));
    }
    Ok(())
}

/// Replaces the issues that an issue needs first, without letting them wait for each other.
pub async fn set_dependencies(
    db: &mut SqliteConnection,
    issue: i64,
    targets: &[i64],
) -> ApiResult<()> {
    sqlx::query("DELETE FROM issue_dependencies WHERE issue_id = ?")
        .bind(issue)
        .execute(&mut *db)
        .await?;
    for target in targets {
        load_issue(db, *target).await?;
        let circle: bool = sqlx::query_scalar(
            "WITH RECURSIVE needed (id) AS (
                SELECT ? UNION SELECT d.depends_on FROM issue_dependencies d JOIN needed ON d.issue_id = needed.id
             ) SELECT EXISTS (SELECT 1 FROM needed WHERE id = ?)",
        )
        .bind(target)
        .bind(issue)
        .fetch_one(&mut *db)
        .await?;
        if circle {
            return Err(ApiError::invalid(format!(
                "#{issue} can't depend on #{target}, which is the same issue or waits for it"
            )));
        }
        sqlx::query("INSERT INTO issue_dependencies (issue_id, depends_on) VALUES (?, ?)")
            .bind(issue)
            .bind(target)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/// Replaces an issue's labels.
pub async fn set_labels(
    db: &mut SqliteConnection,
    issue: i64,
    labels: &Names,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM issue_labels WHERE issue_id = ?")
        .bind(issue)
        .execute(&mut *db)
        .await?;
    for label in &labels.0 {
        sqlx::query("INSERT INTO issue_labels (issue_id, label) VALUES (?, ?)")
            .bind(issue)
            .bind(label)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/// Replaces an issue's projects. The ones that stay keep their progress.
async fn set_projects(db: &mut SqliteConnection, issue: &Issue, projects: &[i64]) -> ApiResult<()> {
    let list = serde_json::to_string(projects).expect("numbers can be written");
    sqlx::query(
        "DELETE FROM issue_projects WHERE issue_id = ? AND project_id NOT IN (SELECT value FROM json_each(?))",
    )
    .bind(issue.id)
    .bind(list)
    .execute(&mut *db)
    .await?;
    for project in projects {
        sqlx::query(
            "INSERT INTO issue_projects (issue_id, project_id, done) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(issue.id)
        .bind(project)
        .bind(issue.status.is_finished())
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// Changes an issue's status and what follows from it, without checking who asked.
pub async fn set_status(
    db: &mut SqliteConnection,
    user: &User,
    issue: &Issue,
    status: Status,
) -> Result<(), sqlx::Error> {
    let finished_at = match (issue.status.is_finished(), status.is_finished()) {
        (true, true) => issue.finished_at.clone(),
        (false, true) => Some(now()),
        (_, false) => None,
    };
    sqlx::query("UPDATE issues SET status = ?, finished_at = ? WHERE id = ?")
        .bind(status.as_str())
        .bind(finished_at)
        .bind(issue.id)
        .execute(&mut *db)
        .await?;
    if issue.status.is_finished() != status.is_finished() {
        // Projects that have it in a release keep it, also when the issue is opened again
        sqlx::query("UPDATE issue_projects SET done = ? WHERE issue_id = ? AND release_id IS NULL")
            .bind(status.is_finished())
            .bind(issue.id)
            .execute(&mut *db)
            .await?;
    }
    record(
        db,
        user,
        issue.id,
        "status",
        issue.status.as_str(),
        status.as_str(),
    )
    .await
}

/// Writes down that the owner approves an issue.
async fn set_approved(
    db: &mut SqliteConnection,
    user: &User,
    issue: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE issues SET approved = 1 WHERE id = ?")
        .bind(issue)
        .execute(&mut *db)
        .await?;
    record(db, user, issue, "approved", "no", "yes").await
}

/// The body for a new issue. Only the title and a project are needed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateIssue {
    title: String,
    #[serde(alias = "project")]
    projects: Names,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    asked_by: Option<String>,
    asked_on: Option<String>,
    waits_for: Option<String>,
    waits_on: Option<String>,
    part_of: Option<i64>,
    depends_on: Option<Ids>,
    labels: Option<Names>,
}

/// Works out who an issue waits for, from what the request says and what is being waited for.
pub fn waiting_for(
    waits_for: &str,
    waits_on: Option<&str>,
) -> ApiResult<(String, Option<WaitsOn>)> {
    let waits_for = waits_for.trim();
    if waits_for.is_empty() {
        return Ok((String::new(), None));
    }
    let waits_on = match waits_on.map(str::trim).filter(|word| !word.is_empty()) {
        Some(word) => WaitsOn::parse(word)?,
        None => WaitsOn::guess(waits_for),
    };
    Ok((waits_for.to_string(), Some(waits_on)))
}

/// Adds an issue at the end of the order.
#[post("/issues/create", data = "<body>")]
pub async fn create(
    user: User,
    store: &State<Store>,
    body: Body<CreateIssue>,
) -> ApiResult<Json<Issue>> {
    let new = body.0;
    let title = required(&new.title, "title")?;
    let kind = new.kind.as_deref().map_or(Ok(Kind::Idea), Kind::parse)?;
    let status = new
        .status
        .as_deref()
        .map_or(Ok(Status::Idea), Status::parse)?;
    let priority = new
        .priority
        .as_deref()
        .map_or(Ok(Priority::Normal), Priority::parse)?;
    let asked_by = match new.asked_by.as_deref() {
        Some(word) => AskedBy::parse(word)?,
        None if user.is_owner => AskedBy::Me,
        None => AskedBy::Assistant,
    };
    let asked_on = new.asked_on.as_deref().map_or(Ok(today()), check_date)?;
    let (waits_for, waits_on) = waiting_for(
        new.waits_for.as_deref().unwrap_or_default(),
        new.waits_on.as_deref(),
    )?;
    let approved = user.is_owner || asked_by != AskedBy::Assistant;
    if !approved && status != Status::Idea {
        return Err(ApiError::forbidden(
            "An assistant's own issue starts with the status 'idea', until the owner approves it. \
             If someone asked for it, say who in asked_by.",
        ));
    }

    let mut write = store.write().await?;
    let projects = find_projects(&mut write.tx, &new.projects).await?;
    let time = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO issues (title, description, type, status, priority, asked_by, asked_on, approved, waits_for,
            waits_on, position, created_at, updated_at, finished_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, (SELECT coalesce(max(position), 0) + 1 FROM issues), ?, ?, ?)
         RETURNING id",
    )
    .bind(title)
    .bind(new.description.as_deref().unwrap_or_default().trim())
    .bind(kind.as_str())
    .bind(status.as_str())
    .bind(priority.as_str())
    .bind(asked_by.as_str())
    .bind(asked_on)
    .bind(approved)
    .bind(waits_for)
    .bind(waits_on.map(WaitsOn::as_str))
    .bind(&time)
    .bind(&time)
    .bind(status.is_finished().then_some(&time))
    .fetch_one(&mut *write.tx)
    .await?;
    record(&mut write.tx, &user, id, "created", "", title).await?;

    let issue = load_issue(&mut write.tx, id).await?;
    set_projects(&mut write.tx, &issue, &projects).await?;
    if let Some(parent) = new.part_of.filter(|id| *id != 0) {
        check_parent(&mut write.tx, id, parent).await?;
        sqlx::query("UPDATE issues SET part_of = ? WHERE id = ?")
            .bind(parent)
            .bind(id)
            .execute(&mut *write.tx)
            .await?;
    }
    if let Some(Ids(targets)) = &new.depends_on {
        set_dependencies(&mut write.tx, id, targets).await?;
    }
    if let Some(labels) = &new.labels {
        set_labels(&mut write.tx, id, labels).await?;
    }
    let issue = load_issue(&mut write.tx, id).await?;
    if let Some(obstacle) = issue
        .obstacle()
        .filter(|_| !user.is_owner && issue.status == Status::InProgress)
    {
        return Err(not_yet(&issue, &obstacle));
    }
    let changed = load_issue(&mut write.tx, id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// Explains why an assistant can't start on an issue.
fn not_yet(issue: &Issue, obstacle: &str) -> ApiError {
    ApiError::conflict(format!(
        "Nobody should start on #{} yet. {obstacle}. If that has happened, change the issue to say so first.",
        issue.id
    ))
}

/// The body for changing an issue. Fields that are left out stay as they are.
///
/// An empty `waits_for` means that it isn't waiting any more, and a `part_of` of 0 means that it
/// isn't part of another issue.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateIssue {
    id: i64,
    revision: Option<i64>,
    title: Option<String>,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    asked_by: Option<String>,
    asked_on: Option<String>,
    waits_for: Option<String>,
    waits_on: Option<String>,
    part_of: Option<i64>,
    #[serde(alias = "project")]
    projects: Option<Names>,
    depends_on: Option<Ids>,
    labels: Option<Names>,
    comment: Option<String>,
}

impl UpdateIssue {
    /// Checks that the request was made with the newest version of the issue in mind.
    ///
    /// It's optional for fields with one short value, where the history shows what was there.
    /// Replacing a whole text or list without having seen the newest one would lose work.
    fn check_revision(&self, issue: &Issue) -> ApiResult<()> {
        match self.revision {
            Some(revision) if revision != issue.revision => Err(ApiError::conflict(format!(
                "Someone changed #{} in the meantime. It's at revision {} now, not {revision}. \
                 Read it again, and then repeat your change.",
                issue.id, issue.revision
            ))),
            None if self.description.is_some()
                || self.projects.is_some()
                || self.depends_on.is_some()
                || self.labels.is_some() =>
            {
                Err(ApiError::invalid(
                    "Changing the description, projects, depends_on or labels replaces all of it. \
                     Read the issue first, and send its revision.",
                ))
            }
            _ => Ok(()),
        }
    }
}

/// Joins names or IDs for the history.
fn joined<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    items
        .into_iter()
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Changes any of an issue's fields, and adds a comment if there is one.
#[post("/issues/update", data = "<body>")]
pub async fn update(
    user: User,
    store: &State<Store>,
    body: Body<UpdateIssue>,
) -> ApiResult<Json<Issue>> {
    let change = body.0;
    let id = change.id;
    let mut write = store.write().await?;
    let db = &mut *write.tx;
    let issue = load_issue(db, id).await?;
    change.check_revision(&issue)?;

    if let Some(title) = &change.title {
        let title = required(title, "title")?;
        set_text(db, &user, id, "title", &issue.title, title).await?;
    }
    if let Some(description) = &change.description {
        let old: String = sqlx::query_scalar("SELECT description FROM issues WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *db)
            .await?;
        set_text(db, &user, id, "description", &old, description.trim()).await?;
    }
    if let Some(kind) = &change.kind {
        let kind = Kind::parse(kind)?;
        set_text(db, &user, id, "type", issue.kind.as_str(), kind.as_str()).await?;
    }
    if let Some(priority) = &change.priority {
        let new = Priority::parse(priority)?;
        set_text(
            db,
            &user,
            id,
            "priority",
            issue.priority.as_str(),
            new.as_str(),
        )
        .await?;
    }
    if let Some(asked_by) = &change.asked_by {
        let new = AskedBy::parse(asked_by)?;
        if new != issue.asked_by {
            user.require_owner("change who asked for an issue")?;
        }
        set_text(
            db,
            &user,
            id,
            "asked_by",
            issue.asked_by.as_str(),
            new.as_str(),
        )
        .await?;
    }
    if let Some(asked_on) = &change.asked_on {
        let old = issue.asked_on.as_deref().unwrap_or_default();
        set_text(db, &user, id, "asked_on", old, &check_date(asked_on)?).await?;
    }
    if change.waits_for.is_some() || change.waits_on.is_some() {
        let (text, who) = waiting_for(
            change.waits_for.as_deref().unwrap_or(&issue.waits_for),
            change.waits_on.as_deref(),
        )?;
        set_text(db, &user, id, "waits_for", &issue.waits_for, &text).await?;
        sqlx::query("UPDATE issues SET waits_on = ? WHERE id = ?")
            .bind(who.map(WaitsOn::as_str))
            .bind(id)
            .execute(&mut *db)
            .await?;
    }
    if let Some(parent) = change.part_of {
        let new = Some(parent).filter(|id| *id != 0);
        if let Some(parent) = new {
            check_parent(db, id, parent).await?;
        }
        if new != issue.part_of {
            sqlx::query("UPDATE issues SET part_of = ? WHERE id = ?")
                .bind(new)
                .bind(id)
                .execute(&mut *db)
                .await?;
            record(
                db,
                &user,
                id,
                "part_of",
                &joined(issue.part_of),
                &joined(new),
            )
            .await?;
        }
    }
    if let Some(names) = &change.projects {
        let projects = find_projects(db, names).await?;
        set_projects(db, &issue, &projects).await?;
    }
    if let Some(Ids(targets)) = &change.depends_on {
        set_dependencies(db, id, targets).await?;
    }
    if let Some(labels) = &change.labels {
        set_labels(db, id, labels).await?;
    }

    // The rules for the status look at everything that the request changed as well
    let changed = load_issue(db, id).await?;
    let names = |issue: &Issue| joined(issue.projects.iter().map(|project| project.name.clone()));
    for (field, old, new) in [
        ("projects", names(&issue), names(&changed)),
        (
            "depends_on",
            joined(&issue.depends_on),
            joined(&changed.depends_on),
        ),
        ("labels", joined(&issue.labels), joined(&changed.labels)),
    ] {
        if old != new {
            record(db, &user, id, field, &old, &new).await?;
        }
    }
    if let Some(status) = &change.status {
        let status = Status::parse(status)?;
        if status != changed.status {
            check_status(&user, &changed, status)?;
            if !changed.approved && !matches!(status, Status::Idea | Status::Dropped) {
                set_approved(db, &user, id).await?;
            }
            set_status(db, &user, &changed, status).await?;
        }
    }
    if let Some(comment) = change.comment.as_deref().filter(|c| !c.trim().is_empty()) {
        add_comment(db, &user, id, comment).await?;
    }
    touch(db, id).await?;

    let changed = load_issue(db, id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// Changes a text column if it's different, and writes it in the history.
async fn set_text(
    db: &mut SqliteConnection,
    user: &User,
    issue: i64,
    column: &'static str,
    old: &str,
    new: &str,
) -> Result<(), sqlx::Error> {
    if old == new {
        return Ok(());
    }
    sqlx::QueryBuilder::new("UPDATE issues SET ")
        .push(column)
        .push(" = ")
        .push_bind(new)
        .push(" WHERE id = ")
        .push_bind(issue)
        .build()
        .execute(&mut *db)
        .await?;
    record(db, user, issue, column, old, new).await
}

/// Stops assistants from working on ideas that the owner hasn't approved, and on issues that are
/// waiting for something. The owner can do both.
fn check_status(user: &User, issue: &Issue, status: Status) -> ApiResult<()> {
    if user.is_owner || matches!(status, Status::Idea | Status::Dropped) {
        return Ok(());
    }
    if !issue.approved {
        return Err(ApiError::forbidden(format!(
            "#{} is an assistant's idea, and only the owner can approve it",
            issue.id
        )));
    }
    match issue.obstacle() {
        Some(obstacle) if status == Status::InProgress => Err(not_yet(issue, &obstacle)),
        _ => Ok(()),
    }
}

/// The body for actions that only need to know which issue.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ById {
    id: i64,
}

/// Approves an assistant's idea, which makes it ready to start.
#[post("/issues/approve", data = "<body>")]
pub async fn approve(user: User, store: &State<Store>, body: Body<ById>) -> ApiResult<Json<Issue>> {
    user.require_owner("approve ideas")?;
    let id = body.0.id;
    let mut write = store.write().await?;
    let issue = load_issue(&mut write.tx, id).await?;
    if issue.approved {
        return Err(ApiError::conflict(format!("#{id} is approved already")));
    }
    set_approved(&mut write.tx, &user, id).await?;
    if issue.status == Status::Idea {
        set_status(&mut write.tx, &user, &issue, Status::Ready).await?;
    }
    touch(&mut write.tx, id).await?;
    let changed = load_issue(&mut write.tx, id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// Deletes an issue with everything in it. Dropping it keeps the history.
#[post("/issues/delete", data = "<body>")]
pub async fn delete(user: User, store: &State<Store>, body: Body<ById>) -> ApiResult<Json<Value>> {
    user.require_owner("delete issues")?;
    let id = body.0.id;
    let mut write = store.write().await?;
    load_issue(&mut write.tx, id).await?;
    sqlx::query("DELETE FROM issues WHERE id = ?")
        .bind(id)
        .execute(&mut *write.tx)
        .await?;
    write.commit().await?;
    Ok(Json(json!({ "deleted": id })))
}

/// The body for moving an issue in the order. Without `before` or `after` it goes to the top.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveIssue {
    id: i64,
    before: Option<i64>,
    after: Option<i64>,
}

/// Moves an issue in the order that things should be done in.
#[post("/issues/move", data = "<body>")]
pub async fn move_issue(
    _user: User,
    store: &State<Store>,
    body: Body<MoveIssue>,
) -> ApiResult<Json<Value>> {
    let MoveIssue { id, before, after } = body.0;
    let mut write = store.write().await?;
    load_issue(&mut write.tx, id).await?;
    let mut order: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM issues WHERE id <> ? ORDER BY position, id")
            .bind(id)
            .fetch_all(&mut *write.tx)
            .await?;
    let place = |target: i64| {
        order
            .iter()
            .position(|id| *id == target)
            .ok_or_else(|| ApiError::not_found(format!("There is no other issue #{target}")))
    };
    let index = match (before, after) {
        (None, None) => 0,
        (Some(target), None) => place(target)?,
        (None, Some(target)) => place(target)? + 1,
        (Some(_), Some(_)) => {
            return Err(ApiError::invalid("Send either before or after, not both"));
        }
    };
    order.insert(index, id);
    let list = serde_json::to_string(&order).expect("numbers can be written");
    sqlx::query(
        "UPDATE issues SET position = j.key + 1 FROM json_each(?) j WHERE j.value = issues.id",
    )
    .bind(list)
    .execute(&mut *write.tx)
    .await?;
    write.commit().await?;
    Ok(Json(json!({ "moved": id, "position": index + 1 })))
}

/// The body for marking an issue as done in one of its projects.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDone {
    id: i64,
    project: String,
    done: bool,
}

/// Says whether one of an issue's projects has the change already.
#[post("/issues/project-done", data = "<body>")]
pub async fn project_done(
    user: User,
    store: &State<Store>,
    body: Body<ProjectDone>,
) -> ApiResult<Json<Issue>> {
    let change = body.0;
    let mut write = store.write().await?;
    let issue = load_issue(&mut write.tx, change.id).await?;
    let project = find_project(&mut write.tx, &change.project).await?;
    if !issue.approved {
        return Err(ApiError::forbidden(format!(
            "#{} is an assistant's idea that hasn't been approved",
            issue.id
        )));
    }
    let Some(entry) = issue
        .projects
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(change.project.trim()))
    else {
        return Err(ApiError::not_found(format!(
            "#{} isn't about '{}'",
            issue.id, change.project
        )));
    };
    if let Some(version) = &entry.release {
        return Err(ApiError::conflict(format!(
            "#{} is part of {} {version}",
            issue.id, entry.name
        )));
    }
    if entry.done != change.done {
        sqlx::query("UPDATE issue_projects SET done = ? WHERE issue_id = ? AND project_id = ?")
            .bind(change.done)
            .bind(issue.id)
            .bind(project)
            .execute(&mut *write.tx)
            .await?;
        let word = |done| if done { "done" } else { "not done" };
        let field = format!("done in {}", entry.name);
        record(
            &mut write.tx,
            &user,
            issue.id,
            &field,
            word(entry.done),
            word(change.done),
        )
        .await?;
        touch(&mut write.tx, issue.id).await?;
    }
    let changed = load_issue(&mut write.tx, issue.id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// The body for a comment.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    id: i64,
    text: String,
}

/// Adds a comment to an issue.
#[post("/issues/comment", data = "<body>")]
pub async fn comment(
    user: User,
    store: &State<Store>,
    body: Body<Comment>,
) -> ApiResult<Json<Issue>> {
    let Comment { id, text } = body.0;
    let mut write = store.write().await?;
    load_issue(&mut write.tx, id).await?;
    add_comment(&mut write.tx, &user, id, &text).await?;
    let changed = load_issue(&mut write.tx, id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// The body for a decision.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decide {
    id: i64,
    decision: String,
    #[serde(default)]
    reason: String,
    date: Option<String>,
}

/// Writes down a decision about an issue.
#[post("/issues/decide", data = "<body>")]
pub async fn decide(
    user: User,
    store: &State<Store>,
    body: Body<Decide>,
) -> ApiResult<Json<Issue>> {
    let new = body.0;
    let mut write = store.write().await?;
    load_issue(&mut write.tx, new.id).await?;
    sqlx::query(
        "INSERT INTO decisions (issue_id, date, decision, reason, author, by_assistant) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(new.id)
    .bind(new.date.as_deref().map_or(Ok(today()), check_date)?)
    .bind(required(&new.decision, "decision")?)
    .bind(new.reason.trim())
    .bind(&user.name)
    .bind(!user.is_owner)
    .execute(&mut *write.tx)
    .await?;
    let changed = load_issue(&mut write.tx, new.id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// The body for a link.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddLink {
    id: i64,
    url: String,
    #[serde(default)]
    title: String,
}

/// Adds a link to an issue, such as to a pull request.
#[post("/issues/link", data = "<body>")]
pub async fn link(user: User, store: &State<Store>, body: Body<AddLink>) -> ApiResult<Json<Issue>> {
    let new = body.0;
    let url = check_url(&new.url)?;
    let mut write = store.write().await?;
    load_issue(&mut write.tx, new.id).await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM links WHERE issue_id = ? AND url = ?)")
            .bind(new.id)
            .bind(url)
            .fetch_one(&mut *write.tx)
            .await?;
    if !exists {
        sqlx::query("INSERT INTO links (issue_id, url, title) VALUES (?, ?, ?)")
            .bind(new.id)
            .bind(url)
            .bind(new.title.trim())
            .execute(&mut *write.tx)
            .await?;
        record(&mut write.tx, &user, new.id, "link", "", url).await?;
    }
    let changed = load_issue(&mut write.tx, new.id).await?;
    write.commit().await?;
    Ok(Json(changed))
}

/// The body for deleting something inside an issue.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteEntry {
    id: i64,
    /// `comment`, `decision` or `link`.
    kind: String,
    entry: i64,
}

/// Deletes a comment, a decision or a link. Changes always stay in the history.
#[post("/issues/delete-entry", data = "<body>")]
pub async fn delete_entry(
    user: User,
    store: &State<Store>,
    body: Body<DeleteEntry>,
) -> ApiResult<Json<Issue>> {
    let DeleteEntry { id, kind, entry } = body.0;
    user.require_owner("delete things")?;
    let query = match kind.as_str() {
        "comment" => "DELETE FROM history WHERE id = ? AND issue_id = ? AND text IS NOT NULL",
        "decision" => "DELETE FROM decisions WHERE id = ? AND issue_id = ?",
        "link" => "DELETE FROM links WHERE id = ? AND issue_id = ?",
        _ => {
            return Err(ApiError::invalid(
                "Only a comment, a decision or a link can be deleted",
            ));
        }
    };
    let mut write = store.write().await?;
    let deleted = sqlx::query(query)
        .bind(entry)
        .bind(id)
        .execute(&mut *write.tx)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found(format!(
            "#{id} doesn't have that {kind}"
        )));
    }
    let changed = load_issue(&mut write.tx, id).await?;
    write.commit().await?;
    Ok(Json(changed))
}
