//! Starts the server.

use rust_base_server::{build, db};

/// Loads `.env`, checks that there is a user database, and starts the server.
#[rocket::launch]
fn rocket() -> _ {
    dotenvy::dotenv().ok();
    let figment = rocket::Config::figment();
    db::ensure_users_db_exists(&figment);
    build(figment)
}
