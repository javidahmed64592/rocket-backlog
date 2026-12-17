//! Copies of the database: one a day, made by itself, and going back to one of them.

use rocket::State;
use rocket::data::{Data, ToByteUnit};
use rocket::fairing::AdHoc;
use rocket::http::{ContentType, Header, Status};
use rocket::serde::json::Json;
use rocket::tokio::{self, fs};
use serde::{Deserialize, Serialize};
use sqlx::Connection;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::Settings;
use crate::body::{Body, MAX_MEBIBYTES};
use crate::clock::{days_ago, now, today};
use crate::db::{Store, latest_version, migrate};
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

/// Returns a name for a new backup, which says when it was made.
///
/// Waits for the next second if there is a backup from this second already, as that could be an
/// uploaded one with other content.
async fn free_name(folder: &Path) -> std::io::Result<(String, PathBuf)> {
    loop {
        let name = format!("backlog-{}.sqlite", now().replace(':', ""));
        let path = folder.join(&name);
        if !fs::try_exists(&path).await? {
            return Ok((name, path));
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Copies the database into the backup folder. Others can keep using it in the meantime.
async fn make_backup(store: &Store, folder: &Path) -> ApiResult<String> {
    fs::create_dir_all(folder).await?;
    let (name, path) = free_name(folder).await?;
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
    check_listed(folder, &name).await?;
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

/// Refuses names that aren't in the list, so that a request can't point to another file.
async fn check_listed(folder: &Path, name: &str) -> ApiResult<()> {
    if find_backups(folder).await?.iter().any(|b| b.name == name) {
        Ok(())
    } else {
        Err(ApiError::not_found(format!(
            "There is no backup called '{name}'"
        )))
    }
}

/// A backup that the browser saves.
#[derive(Responder)]
pub struct BackupFile {
    file: fs::File,
    content_type: ContentType,
    disposition: Header<'static>,
}

/// Returns a backup as a file, such as to move everything to another server.
#[get("/backups/download?<name>")]
pub async fn download(user: User, name: &str, settings: &State<Settings>) -> ApiResult<BackupFile> {
    user.require_owner("download backups")?;
    let folder = &settings.backup_folder;
    check_listed(folder, name).await?;
    Ok(BackupFile {
        file: fs::File::open(folder.join(name)).await?,
        content_type: ContentType::new("application", "vnd.sqlite3"),
        disposition: Header::new(
            "Content-Disposition",
            format!("attachment; filename=\"{name}\""),
        ),
    })
}

/// Adds a backup from a file, such as one downloaded from another server. Going back to it is a
/// separate step, so that it can be looked at first.
///
/// The file must be sent as `application/octet-stream`. Like JSON, other websites can't send that.
#[post("/backups/upload", data = "<data>")]
pub async fn upload(
    user: User,
    content_type: Option<&ContentType>,
    store: &State<Store>,
    settings: &State<Settings>,
    data: Data<'_>,
) -> ApiResult<Json<Vec<Backup>>> {
    user.require_owner("add backups")?;
    if content_type != Some(&ContentType::Binary) {
        return Err(ApiError::new(
            Status::UnsupportedMediaType,
            "Send the backup as application/octet-stream",
        ));
    }
    let folder = &settings.backup_folder;
    fs::create_dir_all(folder).await?;

    // Its own name, in case two arrive at once
    static UPLOADS: AtomicU64 = AtomicU64::new(0);
    let number = UPLOADS.fetch_add(1, Ordering::Relaxed);
    let temporary = folder.join(format!("uploading-{number}.tmp"));
    let checked = receive(data, &temporary).await;
    if checked.is_err() {
        fs::remove_file(&temporary).await.ok();
    }
    checked?;

    // Not while a backup is made, which could take the same name
    let _paused = store.pause_writes().await;
    let (name, path) = free_name(folder).await?;
    fs::rename(&temporary, &path).await?;
    info!("{} added the backup {name}", user.name);
    Ok(Json(find_backups(folder).await?))
}

/// Saves an uploaded file, and checks that it's a backup that this app can go back to.
async fn receive(data: Data<'_>, path: &Path) -> ApiResult<()> {
    let written = data.open(MAX_MEBIBYTES.mebibytes()).into_file(path).await?;
    if !written.is_complete() {
        return Err(ApiError::new(
            Status::PayloadTooLarge,
            format!("The file is larger than {MAX_MEBIBYTES} MiB"),
        ));
    }
    check_backup(path).await.map_err(|reason| {
        ApiError::invalid(format!("This isn't a backup of Rocket Backlog: {reason}"))
    })
}

/// The reason for a file that SQLite can't read. Its own message is for programmers.
fn not_a_database(_: sqlx::Error) -> String {
    "it isn't an SQLite database".into()
}

/// Says what is wrong with a file that should be a backup, if anything.
async fn check_backup(path: &Path) -> Result<(), String> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(false);
    let mut db = SqliteConnection::connect_with(&options)
        .await
        .map_err(not_a_database)?;
    let result = async {
        let check: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&mut db)
            .await
            .map_err(not_a_database)?;
        if check != "ok" {
            return Err(format!("the database is damaged ({check})"));
        }
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut db)
            .await
            .map_err(not_a_database)?;
        if version < 1 {
            return Err("it has none of the tables".into());
        }
        if usize::try_from(version).unwrap_or(usize::MAX) > latest_version() {
            return Err("it was made by a newer version of this app".into());
        }
        let tables: Vec<String> =
            sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'table'")
                .fetch_all(&mut db)
                .await
                .map_err(not_a_database)?;
        match TABLES
            .iter()
            .find(|table| !tables.iter().any(|t| t == *table))
        {
            Some(missing) => Err(format!("it has no table called {missing}")),
            None => Ok(()),
        }
    }
    .await;
    db.close().await.ok();
    result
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
