//! Releases: which finished issues are in which version of a project.

use rocket::State;
use rocket::serde::json::Json;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

use crate::body::Body;
use crate::clock::{check_date, today};
use crate::db::Store;
use crate::edit::{set_status, touch};
use crate::error::{ApiError, ApiResult};
use crate::issues::load_issue;
use crate::projects::find_project;
use crate::user::User;
use crate::values::Status;

/// An issue in a release.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ReleasedIssue {
    /// Identifies the issue.
    pub id: i64,
    /// What it's about.
    pub title: String,
    /// What kind of work it was.
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub kind: String,
}

/// A version of a project, and what is in it.
#[derive(Debug, Clone, Serialize)]
pub struct Release {
    /// The project's name.
    pub project: String,
    /// The version.
    pub version: String,
    /// When it was made.
    pub date: String,
    /// Whether people can get it.
    pub published: bool,
    /// What's in it.
    pub issues: Vec<ReleasedIssue>,
}

/// Finished issues that aren't in a release of the project yet.
#[derive(Debug, Clone, Serialize)]
pub struct Unreleased {
    /// The project's name.
    pub project: String,
    /// The issues.
    pub issues: Vec<ReleasedIssue>,
}

/// Every release, and what the next ones will have.
#[derive(Debug, Serialize)]
pub struct ReleaseList {
    /// Only projects that have something finished.
    pub unreleased: Vec<Unreleased>,
    /// Newest first.
    pub releases: Vec<Release>,
}

/// Returns the releases of some projects, or of all that aren't archived.
pub async fn load_releases(
    db: &mut SqliteConnection,
    projects: Option<&[i64]>,
) -> Result<ReleaseList, sqlx::Error> {
    let projects = match projects {
        Some(ids) => ids.to_vec(),
        None => {
            sqlx::query_scalar("SELECT id FROM projects WHERE NOT archived")
                .fetch_all(&mut *db)
                .await?
        }
    };
    let list = serde_json::to_string(&projects).expect("numbers can be written");

    let mut unreleased: Vec<Unreleased> = Vec::new();
    let rows: Vec<(String, i64, String, String)> = sqlx::query_as(
        "SELECT p.name, i.id, i.title, i.type FROM issue_projects ip
         JOIN projects p ON p.id = ip.project_id JOIN issues i ON i.id = ip.issue_id
         WHERE ip.done AND ip.release_id IS NULL AND i.status NOT IN ('released', 'dropped')
            AND p.version IS NOT NULL AND p.id IN (SELECT value FROM json_each(?))
         ORDER BY p.name COLLATE NOCASE, i.position, i.id",
    )
    .bind(&list)
    .fetch_all(&mut *db)
    .await?;
    for (project, id, title, kind) in rows {
        let issue = ReleasedIssue { id, title, kind };
        match unreleased.last_mut() {
            Some(entry) if entry.project == project => entry.issues.push(issue),
            _ => unreleased.push(Unreleased {
                project,
                issues: vec![issue],
            }),
        }
    }

    let mut releases = Vec::new();
    let rows: Vec<(i64, String, String, String, bool)> = sqlx::query_as(
        "SELECT r.id, p.name, r.version, r.date, r.published FROM releases r JOIN projects p ON p.id = r.project_id
         WHERE p.id IN (SELECT value FROM json_each(?)) ORDER BY r.date DESC, r.id DESC",
    )
    .bind(&list)
    .fetch_all(&mut *db)
    .await?;
    for (id, project, version, date, published) in rows {
        releases.push(Release {
            project,
            version,
            date,
            published,
            issues: sqlx::query_as(
                "SELECT i.id, i.title, i.type FROM issue_projects ip JOIN issues i ON i.id = ip.issue_id
                 WHERE ip.release_id = ? ORDER BY i.position, i.id",
            )
            .bind(id)
            .fetch_all(&mut *db)
            .await?,
        });
    }
    Ok(ReleaseList {
        unreleased,
        releases,
    })
}

/// Returns the releases of one project.
async fn load_project(
    db: &mut SqliteConnection,
    project: i64,
) -> Result<Json<ReleaseList>, sqlx::Error> {
    Ok(Json(load_releases(db, Some(&[project])).await?))
}

/// Lists a project's releases, or every project's.
#[get("/releases?<project>")]
pub async fn list(
    _user: User,
    store: &State<Store>,
    project: Option<&str>,
) -> ApiResult<Json<ReleaseList>> {
    let mut db = store.pool.acquire().await?;
    match project.filter(|name| !name.trim().is_empty()) {
        Some(name) => {
            let id = find_project(&mut db, name).await?;
            Ok(load_project(&mut db, id).await?)
        }
        None => Ok(Json(load_releases(&mut db, None).await?)),
    }
}

/// The body for a release.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRelease {
    project: String,
    version: String,
    date: Option<String>,
    #[serde(default)]
    published: bool,
}

/// Puts everything that is finished in a project into a new version of it.
///
/// An issue becomes "released" once every one of its projects has released it.
#[post("/releases/create", data = "<body>")]
pub async fn create(
    user: User,
    store: &State<Store>,
    body: Body<CreateRelease>,
) -> ApiResult<Json<ReleaseList>> {
    let new = body.0;
    let version = new.version.trim();
    if version.is_empty() {
        return Err(ApiError::invalid("The version is empty"));
    }
    let date = new.date.as_deref().map_or(Ok(today()), check_date)?;

    let mut write = store.write().await?;
    let db = &mut *write.tx;
    let project = find_project(db, &new.project).await?;
    let release: i64 = sqlx::query_scalar(
        "INSERT INTO releases (project_id, version, date, published) VALUES (?, ?, ?, ?)
         ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(project)
    .bind(version)
    .bind(date)
    .bind(new.published)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(|| {
        ApiError::conflict(format!(
            "{} {version} has been released already",
            new.project
        ))
    })?;

    let issues: Vec<i64> = sqlx::query_scalar(
        "UPDATE issue_projects SET release_id = ?
         WHERE project_id = ? AND done AND release_id IS NULL
            AND issue_id IN (SELECT id FROM issues WHERE status NOT IN ('released', 'dropped'))
         RETURNING issue_id",
    )
    .bind(release)
    .bind(project)
    .fetch_all(&mut *db)
    .await?;
    for id in issues {
        let issue = load_issue(db, id).await?;
        if issue.status == Status::Done && issue.projects.iter().all(|p| p.release.is_some()) {
            set_status(db, &user, &issue, Status::Released).await?;
        }
        touch(db, id).await?;
    }
    sqlx::query("UPDATE projects SET version = ?, published = ? WHERE id = ?")
        .bind(version)
        .bind(new.published)
        .bind(project)
        .execute(&mut *db)
        .await?;

    let releases = load_project(db, project).await?;
    write.commit().await?;
    Ok(releases)
}

/// The body for actions on one release.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByVersion {
    project: String,
    version: String,
}

/// Finds a release, or explains that it doesn't exist.
async fn find_release(
    db: &mut SqliteConnection,
    project: i64,
    release: &ByVersion,
) -> ApiResult<i64> {
    sqlx::query_scalar("SELECT id FROM releases WHERE project_id = ? AND version = ?")
        .bind(project)
        .bind(release.version.trim())
        .fetch_optional(db)
        .await?
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "{} has no release {}",
                release.project, release.version
            ))
        })
}

/// Says that people can get a release now.
#[post("/releases/publish", data = "<body>")]
pub async fn publish(
    _user: User,
    store: &State<Store>,
    body: Body<ByVersion>,
) -> ApiResult<Json<ReleaseList>> {
    let mut write = store.write().await?;
    let project = find_project(&mut write.tx, &body.0.project).await?;
    let release = find_release(&mut write.tx, project, &body.0).await?;
    sqlx::query("UPDATE releases SET published = 1 WHERE id = ?")
        .bind(release)
        .execute(&mut *write.tx)
        .await?;
    sqlx::query("UPDATE projects SET published = 1 WHERE id = ? AND version = ?")
        .bind(project)
        .bind(body.0.version.trim())
        .execute(&mut *write.tx)
        .await?;
    let releases = load_project(&mut write.tx, project).await?;
    write.commit().await?;
    Ok(releases)
}

/// Deletes a release that was made by mistake. Its issues are finished but unreleased again, and
/// the project's version stays as it is.
#[post("/releases/delete", data = "<body>")]
pub async fn delete(
    user: User,
    store: &State<Store>,
    body: Body<ByVersion>,
) -> ApiResult<Json<ReleaseList>> {
    user.require_owner("delete releases")?;
    let mut write = store.write().await?;
    let db = &mut *write.tx;
    let project = find_project(db, &body.0.project).await?;
    let release = find_release(db, project, &body.0).await?;
    let issues: Vec<i64> =
        sqlx::query_scalar("SELECT issue_id FROM issue_projects WHERE release_id = ?")
            .bind(release)
            .fetch_all(&mut *db)
            .await?;
    for id in issues {
        let issue = load_issue(db, id).await?;
        if issue.status == Status::Released {
            set_status(db, &user, &issue, Status::Done).await?;
        }
        touch(db, id).await?;
    }
    sqlx::query("DELETE FROM releases WHERE id = ?")
        .bind(release)
        .execute(&mut *db)
        .await?;
    let releases = load_project(db, project).await?;
    write.commit().await?;
    Ok(releases)
}
