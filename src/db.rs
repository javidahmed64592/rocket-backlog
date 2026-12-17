//! The database: opening it, keeping its tables up to date, and changing it safely.

use rocket::fairing::{self, AdHoc};
use rocket::tokio::sync::{Mutex, MutexGuard};
use rocket::{Build, Rocket};
use rocket_db_pools::Database;
use sqlx::{Connection, Sqlite, SqliteConnection, SqlitePool, Transaction};
use std::sync::Arc;

/// The changes that made the database what it is now, oldest first.
///
/// Only add to the end, because existing databases and backups remember how many they have had.
/// Add columns with `ALTER TABLE`, so that they are in the same order everywhere.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];

/// The connection pool, which Rocket sets up from `ROCKET_DATABASES`.
#[derive(Database)]
#[database("backlog_db")]
pub struct BacklogDb(SqlitePool);

/// The database, for every endpoint. Copies share the same connections.
#[derive(Clone)]
pub struct Store {
    /// Connections for reading.
    pub pool: SqlitePool,
    /// Held by whoever is changing something.
    writer: Arc<Mutex<()>>,
}

/// A change to the database. Nothing is saved until [`Write::commit`].
pub struct Write<'a> {
    /// The transaction to run queries in.
    pub tx: Transaction<'static, Sqlite>,
    /// Keeps other changes waiting.
    _writer: MutexGuard<'a, ()>,
}

impl Store {
    /// Starts a change, after any other one has finished.
    ///
    /// Changes read something before they write it, so two at once could undo each other.
    pub async fn write(&self) -> Result<Write<'_>, sqlx::Error> {
        let writer = self.writer.lock().await;
        Ok(Write {
            tx: self.pool.begin().await?,
            _writer: writer,
        })
    }

    /// Keeps all changes waiting, for work that can't be one transaction.
    pub async fn pause_writes(&self) -> MutexGuard<'_, ()> {
        self.writer.lock().await
    }
}

impl Write<'_> {
    /// Saves the change.
    pub async fn commit(self) -> Result<(), sqlx::Error> {
        self.tx.commit().await
    }
}

/// The version of the newest database this app can open.
pub const fn latest_version() -> usize {
    MIGRATIONS.len()
}

/// Opens the database, and creates or updates its tables.
pub fn stage() -> AdHoc {
    AdHoc::on_ignite("Database", |rocket| async {
        rocket
            .attach(BacklogDb::init())
            .attach(AdHoc::try_on_ignite("Database tables", prepare))
    })
}

/// Updates the tables, and makes the [`Store`] available.
// Rocket decides the error type, so it can't be made smaller.
#[allow(clippy::result_large_err)]
async fn prepare(rocket: Rocket<Build>) -> fairing::Result {
    let Some(db) = BacklogDb::fetch(&rocket) else {
        return Err(rocket);
    };
    let pool = db.0.clone();

    let result: Result<(), sqlx::Error> = async {
        let mut connection = pool.acquire().await?;
        // Lets people read while something is being written. The database remembers it
        sqlx::query("PRAGMA journal_mode = WAL")
            .execute(&mut *connection)
            .await?;
        migrate(&mut connection).await
    }
    .await;

    match result {
        Ok(()) => Ok(rocket.manage(Store {
            pool,
            writer: Arc::default(),
        })),
        Err(e) => {
            error!("Failed to prepare the database: {e}");
            Err(rocket)
        }
    }
}

/// Runs the migrations that a database hasn't had yet.
pub async fn migrate(connection: &mut SqliteConnection) -> Result<(), sqlx::Error> {
    let applied: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *connection)
        .await?;
    let applied = usize::try_from(applied).unwrap_or_default();
    if applied > MIGRATIONS.len() {
        return Err(sqlx::Error::Configuration(
            "The database was made by a newer version of this app".into(),
        ));
    }

    for (index, migration) in MIGRATIONS.iter().enumerate().skip(applied) {
        let mut tx = connection.begin().await?;
        sqlx::raw_sql(*migration).execute(&mut *tx).await?;
        // PRAGMA can't take parameters
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "PRAGMA user_version = {}",
            index + 1
        )))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }
    Ok(())
}
