//! Starts the server.

use rocket_backlog::{Settings, build};

/// Loads `.env` and starts the server.
#[rocket::launch]
fn rocket() -> _ {
    dotenvy::dotenv().ok();
    let settings = Settings::from_env().unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(1);
    });
    build(rocket::Config::figment(), settings)
}
