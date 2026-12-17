//! Logging in and out, and the check that protects an endpoint.

use argon2::password_hash::PasswordVerifier;
use argon2::{Argon2, PasswordHash};
use rocket::Route;
use rocket::http::{Cookie, CookieJar, Status};
use rocket::request::{FromRequest, Outcome, Request};
use rocket::serde::json::Json;
use rocket_db_pools::{Connection, sqlx};
use serde::Deserialize;

use crate::db::UsersDb;

/// The name of the encrypted cookie that holds the username.
const SESSION_COOKIE: &str = "session";

/// The body of a login request.
#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

/// The user who sent the request.
///
/// An endpoint that takes this answers 401 unless the request has a valid session cookie.
pub struct AuthenticatedUser {
    /// The name that the user logged in with.
    pub username: String,
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AuthenticatedUser {
    type Error = ();

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match req.cookies().get_private(SESSION_COOKIE) {
            Some(cookie) => Outcome::Success(AuthenticatedUser {
                username: cookie.value().to_string(),
            }),
            None => Outcome::Error((Status::Unauthorized, ())),
        }
    }
}

/// Checks the username and password, and sets the session cookie if they're correct.
#[post("/login", data = "<creds>")]
async fn login(
    creds: Json<Credentials>,
    mut db: Connection<UsersDb>,
    cookies: &CookieJar<'_>,
) -> Status {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT username, password_hash FROM users WHERE username = ?")
            .bind(&creds.username)
            .fetch_optional(&mut **db)
            .await
            .unwrap_or(None);

    let (username, password_hash) = match row {
        Some(row) => row,
        None => return Status::Unauthorized,
    };

    let parsed_hash = match PasswordHash::new(&password_hash) {
        Ok(hash) => hash,
        Err(_) => return Status::InternalServerError,
    };

    match Argon2::default().verify_password(creds.password.as_bytes(), &parsed_hash) {
        Ok(()) => {
            cookies.add_private(Cookie::new(SESSION_COOKIE, username));
            Status::Ok
        }
        Err(_) => Status::Unauthorized,
    }
}

/// Removes the session cookie.
#[post("/logout")]
fn logout(cookies: &CookieJar<'_>) -> Status {
    cookies.remove_private(SESSION_COOKIE);
    Status::Ok
}

/// Returns the routes to mount at `/api`.
pub fn routes() -> Vec<Route> {
    routes![login, logout]
}
