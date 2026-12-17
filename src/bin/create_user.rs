//! Adds a user to the user database, and creates the database if it doesn't exist.

use rocket_db_pools::sqlx::sqlite::SqlitePoolOptions;
use rust_base_server::db::create_user;
use std::env;

/// Asks for a password twice, and adds the user.
#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("Usage: create-user <db-path> <username>");
        std::process::exit(1);
    }
    let db_path = &args[1];
    let username = &args[2];

    let password = rpassword::prompt_password("Password: ").expect("failed to read password");
    let confirm =
        rpassword::prompt_password("Confirm password: ").expect("failed to read password");
    if password != confirm {
        eprintln!("Passwords did not match.");
        std::process::exit(1);
    }

    // mode=rwc creates the file if it's missing. Its folder must already exist.
    let pool = SqlitePoolOptions::new()
        .connect(&format!("sqlite://{}?mode=rwc", db_path))
        .await
        .expect("failed to open/create users database");

    if !create_user(&pool, username, &password)
        .await
        .expect("failed to create user")
    {
        eprintln!("User '{}' already exists.", username);
        std::process::exit(1);
    }

    println!("User '{}' created in {}", username, db_path);
}
