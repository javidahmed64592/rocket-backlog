//! Copies of the database: one a day, made by itself, and going back to one of them.

use rocket::State;
use rocket::fairing::AdHoc;
use rocket::serde::json::Json;
use rocket::tokio::{self, fs};
use serde::{Deserialize, Serialize};
use sqlx::Connection;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use crate::Settings;
use crate::body::Body;
use crate::clock::{days_ago, now, today};
use crate::db::{Store, migrate};
use crate::error::{ApiError, ApiResult};
use crate::user::User;

/// Every backup made in this many days is kept. After that, the last one of each month is.
const KEEP_DAYS: i64 = 30;

/// How often to check whether today has a backup.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

/// Every table, with the ones that others refer to first.
const TABLES: &[&str] = &[
    "project_groups",
    "projects",
    "releases",
    "issues",
    "issue_projects",
    "issue_dependencies",
    "issue_labels",
    "links",
    "decisions",
    "history",
];

/// A copy of the database.
#[derive(Debug, Serialize)]
pub struct Backup {
    /// The file's name, which says when it was made in UTC.
    name: String,
    /// The file's size in bytes.
    size: u64,
}

/// Returns whether a file in the backup folder is one of ours, such as
/// `backlog-2026-12-17T093000Z.sqlite`.
fn is_backup(name: &str) -> bool {
    name.strip_prefix("backlog-")
        .and_then(|name| name.strip_suffix(".sqlite"))
        .is_some_and(|time| {
            time.len() == 18
                && time
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '-' | 'T' | 'Z'))
        })
}

/// Lists the backups, newest first.
async fn find_backups(folder: &Path) -> std::io::Result<Vec<Backup>> {
    let mut backups = Vec::new();
    if !fs::try_exists(folder).await? {
        return Ok(backups);
    }
    let mut entries = fs::read_dir(folder).await?;
    while let Some(entry) = entries.next_entry().await? {
        if let Ok(name) = entry.file_name().into_string()
            && is_backup(&name)
        {
            backups.push(Backup {
                name,
                size: entry.metadata().await?.len(),
            });
        }
    }
    backups.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(backups)
}

/// Copies the database into the backup folder. Others can keep using it in the meantime.
async fn make_backup(store: &Store, folder: &Path) -> ApiResult<String> {
    fs::create_dir_all(folder).await?;
    let name = format!("backlog-{}.sqlite", now().replace(':', ""));
    let path = folder.join(&name);
    if fs::try_exists(&path).await? {
        return Ok(name); // Two in the same second are the same
    }
    // A name that isn't a backup's until it's complete, in case the power goes
    let temporary = folder.join("unfinished.tmp");
    if fs::try_exists(&temporary).await? {
        fs::remove_file(&temporary).await?;
    }
    sqlx::query("VACUUM INTO ?")
        .bind(temporary.to_string_lossy().into_owned())
        .execute(&store.pool)
        .await?;
    fs::rename(&temporary, &path).await?;
    Ok(name)
}

/// Decides which backups to delete, from a list with the newest first.
fn outdated<'a>(names: &[&'a str], keep_since: &str) -> Vec<&'a str> {
    let mut months = HashSet::new();
    names
        .iter()
        .filter(|name| {
            let date = &name["backlog-".len()..];
            let first_of_month = months.insert(&date[..7]);
            date < keep_since && !first_of_month
        })
        .copied()
        .collect()
}

/// Makes today's backup if there is none, and deletes old ones.
async fn daily(store: &Store, folder: &Path) -> ApiResult<()> {
    let _paused = store.pause_writes().await;
    let backups = find_backups(folder).await?;
    let today = format!("backlog-{}", today());
    if !backups.iter().any(|backup| backup.name.starts_with(&today)) {
        let name = make_backup(store, folder).await?;
        info!("Made the backup {name}");
    }
    let names: Vec<_> = backups.iter().map(|backup| backup.name.as_str()).collect();
    for name in outdated(&names, &days_ago(KEEP_DAYS)) {
        fs::remove_file(folder.join(name)).await?;
        info!("Deleted the old backup {name}");
    }
    Ok(())
}

/// Makes a backup every day while the server runs.
pub fn stage() -> AdHoc {
    AdHoc::on_liftoff("Backups", |rocket| {
        Box::pin(async move {
            let store = rocket
                .state::<Store>()
                .expect("the database is ready")
                .clone();
            let folder = rocket
                .state::<Settings>()
                .expect("build() adds the settings")
                .backup_folder
                .clone();
            let mut shutdown = rocket.shutdown();
            tokio::spawn(async move {
                loop {
                    if let Err(e) = daily(&store, &folder).await {
                        error!("Failed to make a backup: {}", e.message);
                    }
                    tokio::select! {
                        () = tokio::time::sleep(CHECK_EVERY) => {}
                        () = &mut shutdown => break,
                    }
                }
            });
        })
    })
}

/// Lists the backups, newest first.
#[get("/backups")]
pub async fn list(_user: User, settings: &State<Settings>) -> ApiResult<Json<Vec<Backup>>> {
    Ok(Json(find_backups(&settings.backup_folder).await?))
}

/// Makes a backup now.
#[post("/backups/create")]
pub async fn create(
    user: User,
    store: &State<Store>,
    settings: &State<Settings>,
) -> ApiResult<Json<Vec<Backup>>> {
    user.require_owner("make backups")?;
    let _paused = store.pause_writes().await;
    make_backup(store, &settings.backup_folder).await?;
    Ok(Json(find_backups(&settings.backup_folder).await?))
}

/// The body for going back to a backup.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Restore {
    name: String,
}

/// Replaces everything with what is in a backup, after making a backup of how it is now.
#[post("/backups/restore", data = "<body>")]
pub async fn restore(
    user: User,
    store: &State<Store>,
    settings: &State<Settings>,
    body: Body<Restore>,
) -> ApiResult<Json<Vec<Backup>>> {
    user.require_owner("go back to a backup")?;
    let name = body.0.name;
    let folder = &settings.backup_folder;
    // Only names from the list, so that the request can't point to another file
    if !find_backups(folder).await?.iter().any(|b| b.name == name) {
        return Err(ApiError::not_found(format!(
            "There is no backup called '{name}'"
        )));
    }
    let _paused = store.pause_writes().await;
    make_backup(store, folder).await?;

    // Works on a copy, as a backup from an older version of the app has to get the new tables
    let copy = folder.join("restoring.tmp");
    fs::copy(folder.join(&name), &copy).await?;
    let result = replace_everything(store, &copy).await;
    fs::remove_file(&copy).await?;
    result?;
    info!("{} went back to the backup {name}", user.name);
    Ok(Json(find_backups(folder).await?))
}

/// Copies every table from another database into this one.
async fn replace_everything(store: &Store, source: &Path) -> Result<(), sqlx::Error> {
    let mut old = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(source)
            .create_if_missing(false),
    )
    .await?;
    let migrated = migrate(&mut old).await;
    old.close().await?;
    migrated?;

    let mut db = store.pool.acquire().await?;
    sqlx::query("ATTACH DATABASE ? AS old")
        .bind(source.to_string_lossy().into_owned())
        .execute(&mut *db)
        .await?;
    let copied: Result<(), sqlx::Error> = async {
        let mut tx = db.begin().await?;
        sqlx::query("PRAGMA defer_foreign_keys = ON")
            .execute(&mut *tx)
            .await?;
        for table in TABLES.iter().rev() {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DELETE FROM main.{table}")))
                .execute(&mut *tx)
                .await?;
        }
        for table in TABLES {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO main.{table} SELECT * FROM old.{table}"
            )))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await
    }
    .await;
    sqlx::query("DETACH DATABASE old").execute(&mut *db).await?;
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only files that this app named count as backups.
    #[test]
    fn other_files_are_not_backups() {
        assert!(is_backup("backlog-2026-12-17T093000Z.sqlite"));
        for name in [
            "backlog.sqlite",
            "unfinished.tmp",
            "backlog-../../etc/passwd00.sqlite",
        ] {
            assert!(!is_backup(name), "{name}");
        }
    }

    /// The last backup of each month stays, and so does everything recent.
    #[test]
    fn old_backups_are_thinned_out() {
        let names = [
            "backlog-2026-12-17T000000Z.sqlite",
            "backlog-2026-12-16T000000Z.sqlite",
            "backlog-2026-11-30T000000Z.sqlite",
            "backlog-2026-10-31T000000Z.sqlite",
            "backlog-2026-10-30T000000Z.sqlite",
            "backlog-2025-10-01T000000Z.sqlite",
        ];
        assert_eq!(
            outdated(&names, "2026-11-17"),
            ["backlog-2026-10-30T000000Z.sqlite"]
        );
    }
}
