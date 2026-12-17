//! Projects, and the groups that they can be in.

use rocket::State;
use rocket::serde::json::Json;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

use crate::body::Body;
use crate::db::Store;
use crate::error::{ApiError, ApiResult};
use crate::user::User;

/// A group of projects.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Group {
    /// Identifies the group when it's renamed.
    pub id: i64,
    /// The group's name.
    pub name: String,
    /// How many projects it has, including archived ones.
    pub projects: i64,
}

/// A project.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Project {
    /// Identifies the project when it's renamed.
    pub id: i64,
    /// The project's name.
    pub name: String,
    /// The group it's in, if any.
    #[sqlx(rename = "group_name")]
    pub group: Option<String>,
    /// What the project is.
    pub description: String,
    /// The current version, if it has versions.
    pub version: Option<String>,
    /// Whether the current version is published.
    pub published: bool,
    /// What comes next, in a few words.
    pub next: String,
    /// Whether the project is out of use. Its issues are hidden.
    pub archived: bool,
    /// How many issues aren't finished or dropped.
    pub open: i64,
    /// How many issues are finished, but not in a release yet.
    pub unreleased: i64,
}

/// Everything that a list of projects needs.
#[derive(Serialize)]
pub struct ProjectList {
    groups: Vec<Group>,
    projects: Vec<Project>,
}

/// Returns every group.
async fn load_groups(db: &mut SqliteConnection) -> Result<Vec<Group>, sqlx::Error> {
    sqlx::query_as(
        "SELECT g.id, g.name, (SELECT count(*) FROM projects WHERE group_id = g.id) AS projects
         FROM project_groups g ORDER BY g.id",
    )
    .fetch_all(db)
    .await
}

/// Returns every project, including archived ones.
pub async fn load_projects(db: &mut SqliteConnection) -> Result<Vec<Project>, sqlx::Error> {
    sqlx::query_as(
        "SELECT p.id, p.name, g.name AS group_name, p.description, p.version, p.published, p.next, p.archived,
            (SELECT count(*) FROM issue_projects ip JOIN issues i ON i.id = ip.issue_id
             WHERE ip.project_id = p.id AND i.status NOT IN ('done', 'released', 'dropped')) AS open,
            (SELECT count(*) FROM issue_projects ip JOIN issues i ON i.id = ip.issue_id
             WHERE ip.project_id = p.id AND ip.done AND ip.release_id IS NULL
                AND i.status NOT IN ('released', 'dropped')) AS unreleased
         FROM projects p LEFT JOIN project_groups g ON g.id = p.group_id
         ORDER BY g.id IS NULL, g.id, p.name COLLATE NOCASE",
    )
    .fetch_all(db)
    .await
}

/// Finds a project by its name, or explains that it doesn't exist.
pub async fn find_project(db: &mut SqliteConnection, name: &str) -> ApiResult<i64> {
    sqlx::query_scalar("SELECT id FROM projects WHERE name = ?")
        .bind(name.trim())
        .fetch_optional(db)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("There is no project called '{name}'")))
}

/// Finds a group by its name, or explains that it doesn't exist.
pub async fn find_group(db: &mut SqliteConnection, name: &str) -> ApiResult<i64> {
    sqlx::query_scalar("SELECT id FROM project_groups WHERE name = ?")
        .bind(name.trim())
        .fetch_optional(db)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("There is no group called '{name}'")))
}

/// Checks a new name. Commas separate names in filters and tools, so a name can't have one.
pub fn check_name(name: &str) -> ApiResult<&str> {
    let name = name.trim();
    if name.is_empty() {
        Err(ApiError::invalid("The name is empty"))
    } else if name.contains(',') {
        Err(ApiError::invalid("A name can't have a comma"))
    } else {
        Ok(name)
    }
}

/// Explains that a name is taken, instead of reporting a database error.
fn name_taken(e: sqlx::Error, name: &str) -> ApiError {
    if e.as_database_error()
        .is_some_and(|e| e.is_unique_violation())
    {
        ApiError::conflict(format!("'{name}' already exists"))
    } else {
        e.into()
    }
}

/// Lists the groups and the projects.
#[get("/projects")]
pub async fn list(_user: User, store: &State<Store>) -> ApiResult<Json<ProjectList>> {
    let mut db = store.pool.acquire().await?;
    Ok(Json(ProjectList {
        groups: load_groups(&mut db).await?,
        projects: load_projects(&mut db).await?,
    }))
}

/// The body for a new project.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProject {
    name: String,
    group: Option<String>,
    #[serde(default)]
    description: String,
    version: Option<String>,
    #[serde(default)]
    published: bool,
    #[serde(default)]
    next: String,
}

/// Turns an empty text into nothing.
fn non_empty(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

/// Adds a project.
#[post("/projects/create", data = "<body>")]
pub async fn create(
    _user: User,
    store: &State<Store>,
    body: Body<CreateProject>,
) -> ApiResult<Json<Vec<Project>>> {
    let project = body.0;
    let name = check_name(&project.name)?;
    let mut write = store.write().await?;
    let group = match non_empty(project.group.as_deref()) {
        Some(group) => Some(find_group(&mut write.tx, group).await?),
        None => None,
    };
    sqlx::query(
        "INSERT INTO projects (name, group_id, description, version, published, next) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(name)
    .bind(group)
    .bind(project.description.trim())
    .bind(non_empty(project.version.as_deref()))
    .bind(project.published)
    .bind(project.next.trim())
    .execute(&mut *write.tx)
    .await
    .map_err(|e| name_taken(e, name))?;
    let projects = load_projects(&mut write.tx).await?;
    write.commit().await?;
    Ok(Json(projects))
}

/// The body for changing a project. Fields that are left out stay as they are, and an empty text
/// removes the group or the version.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateProject {
    project: String,
    name: Option<String>,
    group: Option<String>,
    description: Option<String>,
    version: Option<String>,
    published: Option<bool>,
    next: Option<String>,
    archived: Option<bool>,
}

/// Renames, describes, moves or archives a project.
#[post("/projects/update", data = "<body>")]
pub async fn update(
    _user: User,
    store: &State<Store>,
    body: Body<UpdateProject>,
) -> ApiResult<Json<Vec<Project>>> {
    let change = body.0;
    let mut write = store.write().await?;
    let id = find_project(&mut write.tx, &change.project).await?;

    let mut query = sqlx::QueryBuilder::new("UPDATE projects SET id = id");
    if let Some(name) = &change.name {
        query.push(", name = ").push_bind(check_name(name)?);
    }
    if let Some(group) = &change.group {
        let group = match non_empty(Some(group)) {
            Some(group) => Some(find_group(&mut write.tx, group).await?),
            None => None,
        };
        query.push(", group_id = ").push_bind(group);
    }
    if let Some(description) = &change.description {
        query.push(", description = ").push_bind(description.trim());
    }
    if let Some(version) = &change.version {
        query
            .push(", version = ")
            .push_bind(non_empty(Some(version)));
    }
    if let Some(published) = change.published {
        query.push(", published = ").push_bind(published);
    }
    if let Some(next) = &change.next {
        query.push(", next = ").push_bind(next.trim());
    }
    if let Some(archived) = change.archived {
        query.push(", archived = ").push_bind(archived);
    }
    query.push(" WHERE id = ").push_bind(id);
    query
        .build()
        .execute(&mut *write.tx)
        .await
        .map_err(|e| name_taken(e, change.name.as_deref().unwrap_or_default()))?;

    let projects = load_projects(&mut write.tx).await?;
    write.commit().await?;
    Ok(Json(projects))
}

/// The body for deleting a project or a group.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByName {
    name: String,
}

/// Deletes a project without issues. Others can only be archived.
#[post("/projects/delete", data = "<body>")]
pub async fn delete(
    user: User,
    store: &State<Store>,
    body: Body<ByName>,
) -> ApiResult<Json<Vec<Project>>> {
    user.require_owner("delete projects")?;
    let mut write = store.write().await?;
    let id = find_project(&mut write.tx, &body.0.name).await?;
    let issues: i64 =
        sqlx::query_scalar("SELECT count(*) FROM issue_projects WHERE project_id = ?")
            .bind(id)
            .fetch_one(&mut *write.tx)
            .await?;
    if issues > 0 {
        return Err(ApiError::conflict(format!(
            "'{}' still has issues, finished ones included. Archive it instead.",
            body.0.name
        )));
    }
    sqlx::query("DELETE FROM projects WHERE id = ?")
        .bind(id)
        .execute(&mut *write.tx)
        .await?;
    let projects = load_projects(&mut write.tx).await?;
    write.commit().await?;
    Ok(Json(projects))
}

/// Adds a group.
#[post("/groups/create", data = "<body>")]
pub async fn create_group(
    _user: User,
    store: &State<Store>,
    body: Body<ByName>,
) -> ApiResult<Json<Vec<Group>>> {
    let name = check_name(&body.0.name)?;
    let mut write = store.write().await?;
    sqlx::query("INSERT INTO project_groups (name) VALUES (?)")
        .bind(name)
        .execute(&mut *write.tx)
        .await
        .map_err(|e| name_taken(e, name))?;
    let groups = load_groups(&mut write.tx).await?;
    write.commit().await?;
    Ok(Json(groups))
}

/// The body for renaming a group.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameGroup {
    group: String,
    name: String,
}

/// Renames a group.
#[post("/groups/update", data = "<body>")]
pub async fn update_group(
    _user: User,
    store: &State<Store>,
    body: Body<RenameGroup>,
) -> ApiResult<Json<Vec<Group>>> {
    let name = check_name(&body.0.name)?;
    let mut write = store.write().await?;
    let id = find_group(&mut write.tx, &body.0.group).await?;
    sqlx::query("UPDATE project_groups SET name = ? WHERE id = ?")
        .bind(name)
        .bind(id)
        .execute(&mut *write.tx)
        .await
        .map_err(|e| name_taken(e, name))?;
    let groups = load_groups(&mut write.tx).await?;
    write.commit().await?;
    Ok(Json(groups))
}

/// Deletes a group. Its projects stay, without a group.
#[post("/groups/delete", data = "<body>")]
pub async fn delete_group(
    user: User,
    store: &State<Store>,
    body: Body<ByName>,
) -> ApiResult<Json<Vec<Group>>> {
    user.require_owner("delete groups")?;
    let mut write = store.write().await?;
    let id = find_group(&mut write.tx, &body.0.name).await?;
    sqlx::query("DELETE FROM project_groups WHERE id = ?")
        .bind(id)
        .execute(&mut *write.tx)
        .await?;
    let groups = load_groups(&mut write.tx).await?;
    write.commit().await?;
    Ok(Json(groups))
}
