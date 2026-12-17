//! A backlog for all of your projects, which you share with AI assistants.
//!
//! [`build`] puts the server together. See the [`maintenance_guide`] for how to set up a
//! development environment.

#[macro_use]
extern crate rocket;

pub mod backups;
pub mod body;
pub mod clock;
pub mod db;
pub mod edit;
pub mod error;
pub mod issues;
pub mod overview;
pub mod projects;
pub mod releases;
pub mod transfer;
pub mod user;
pub mod values;

#[cfg(doc)]
#[doc = include_str!("../docs/maintenance_guide.md")]
pub mod maintenance_guide {}

use rocket::figment::Figment;
use rocket::fs::{FileServer, NamedFile, Options};
use rocket::{Build, Rocket, Route};
use std::path::PathBuf;

/// The app's own settings. Rocket reads the others.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The username that can delete things and approve ideas. Everyone else is an assistant.
    pub owner: String,
    /// Who a request without an `X-User` header comes from. Only for development.
    pub local_user: Option<String>,
    /// Where to put the backups.
    pub backup_folder: PathBuf,
}

impl Settings {
    /// Reads the settings from the environment, or explains what is missing.
    pub fn from_env() -> Result<Self, String> {
        let read = |name| {
            std::env::var(name)
                .ok()
                .map(|value: String| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        Ok(Self {
            owner: read("BACKLOG_OWNER")
                .ok_or("Set BACKLOG_OWNER in .env to the username that you log in with.")?,
            local_user: read("BACKLOG_LOCAL_USER"),
            backup_folder: read("BACKLOG_BACKUPS")
                .unwrap_or_else(|| String::from("backups"))
                .into(),
        })
    }
}

/// Returns the folder that holds the built frontend.
///
/// Debug builds use `static/` in the repository. Release builds use `static/` next to the
/// executable.
pub fn static_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/static"))
    } else {
        std::env::current_exe()
            .expect("failed to get current exe path")
            .parent()
            .expect("exe has no parent dir")
            .join("static")
    }
}

/// Reports that the server is running.
#[get("/health")]
fn health() -> &'static str {
    "OK"
}

/// Serves the frontend for any address that isn't a file, so that its own router can handle it.
#[get("/<_..>", rank = 20)]
async fn spa_fallback() -> Option<NamedFile> {
    NamedFile::open(static_dir().join("index.html")).await.ok()
}

/// Answers unknown API addresses with 404 instead of the frontend.
#[get("/<_..>", rank = 15)]
fn unknown_api_route() -> Option<()> {
    None
}

/// Returns the API's routes, to mount at `/api`.
fn api_routes() -> Vec<Route> {
    routes![
        health,
        unknown_api_route,
        user::me,
        overview::overview,
        overview::summary,
        projects::list,
        projects::create,
        projects::update,
        projects::delete,
        projects::create_group,
        projects::update_group,
        projects::delete_group,
        issues::list,
        issues::get,
        edit::create,
        edit::update,
        edit::approve,
        edit::delete,
        edit::move_issue,
        edit::project_done,
        edit::comment,
        edit::decide,
        edit::link,
        edit::delete_entry,
        releases::list,
        releases::create,
        releases::publish,
        releases::delete,
        transfer::export,
        transfer::import,
        backups::list,
        backups::create,
        backups::restore,
        backups::download,
        backups::upload,
    ]
}

/// Builds the server from the given configuration.
///
/// The API still works when the frontend hasn't been built.
pub fn build(figment: Figment, settings: Settings) -> Rocket<Build> {
    rocket::custom(figment)
        .manage(settings)
        .attach(db::stage())
        .attach(backups::stage())
        .mount("/api", api_routes())
        .register("/api", catchers![error::api_catcher])
        .mount(
            "/",
            FileServer::new(static_dir(), Options::Index | Options::Missing).rank(10),
        )
        .mount("/", routes![spa_fallback])
}
