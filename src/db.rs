//! The user database, which the server only reads, and the application's own database.

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, SaltString, rand_core::OsRng};
use rocket::fairing::{self, AdHoc};
use rocket::figment::Figment;
use rocket::{Build, Rocket};
use rocket_db_pools::{Database, sqlx};
use sqlx::SqlitePool;

/// The users who can log in. Only the `create-user` command writes to it, and it can be shared
/// between servers.
#[derive(Database)]
#[database("users_db")]
pub struct UsersDb(SqlitePool);

/// The application's own data.
#[derive(Database)]
#[database("app_db")]
pub struct AppDb(SqlitePool);

/// Connects to both databases, and creates the application's tables.
pub fn stage() -> AdHoc {
    AdHoc::on_ignite("Databases", |rocket| async {
        rocket
            .attach(UsersDb::init())
            .attach(AppDb::init())
            .attach(AdHoc::try_on_ignite("App DB tables", create_app_tables))
    })
}

/// Creates the application's tables if they don't exist. Replace `app_data` with yours.
// Rocket decides the error type, so it can't be made smaller.
#[allow(clippy::result_large_err)]
async fn create_app_tables(rocket: Rocket<Build>) -> fairing::Result {
    let Some(db) = AppDb::fetch(&rocket) else {
        return Err(rocket);
    };

    let result = sqlx::query(
        "CREATE TABLE IF NOT EXISTS app_data (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            data TEXT NOT NULL
        )",
    )
    .execute(&**db)
    .await;

    match result {
        Ok(_) => Ok(rocket),
        Err(e) => {
            error!("Failed to create the tables in app_db: {}", e);
            Err(rocket)
        }
    }
}

/// Stops the program with an explanation if the user database doesn't exist.
///
/// The server opens it read-only, so it can't create it.
pub fn ensure_users_db_exists(figment: &Figment) {
    let url: String = figment
        .extract_inner("databases.users_db.url")
        .expect("set ROCKET_DATABASES in .env");

    let path = url
        .trim_start_matches("file:")
        .split('?')
        .next()
        .unwrap_or(&url);

    if !std::path::Path::new(path).exists() {
        eprintln!(
            "Users database not found at '{}'.\nRun the create-user tool first to create it.",
            path
        );
        std::process::exit(1);
    }
}

/// Adds a user, and creates the table if it's the first one.
///
/// Returns `false`, and changes nothing, if the username is taken.
pub async fn create_user(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;

    let password_hash = Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .expect("hashing failed")
        .to_string();

    let result = sqlx::query(
        "INSERT INTO users (username, password_hash) VALUES (?, ?)
         ON CONFLICT (username) DO NOTHING",
    )
    .bind(username)
    .bind(&password_hash)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() == 1)
}
