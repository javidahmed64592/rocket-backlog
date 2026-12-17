//! A base for Rocket servers, with a login, two SQLite databases and a React frontend.
//!
//! [`build`] puts the server together. See the [`maintenance_guide`] for how to set up a
//! development environment.

#[macro_use]
extern crate rocket;

pub mod api;
pub mod auth;
pub mod db;

#[cfg(doc)]
#[doc = include_str!("../docs/maintenance_guide.md")]
pub mod maintenance_guide {}

use rocket::figment::Figment;
use rocket::fs::{FileServer, NamedFile, Options};
use rocket::{Build, Rocket};
use std::path::PathBuf;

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

/// Builds the server from the given configuration.
///
/// The API still works when the frontend hasn't been built.
pub fn build(figment: Figment) -> Rocket<Build> {
    rocket::custom(figment)
        .attach(db::stage())
        .mount("/api", api::routes())
        .mount("/api", auth::routes())
        .mount("/api", routes![unknown_api_route])
        .mount(
            "/",
            FileServer::new(static_dir(), Options::Index | Options::Missing).rank(10),
        )
        .mount("/", routes![spa_fallback])
}
