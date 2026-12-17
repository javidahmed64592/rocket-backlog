//! The application's own endpoints. Replace `/protected` with yours.

use rocket::Route;
use rocket::serde::json::Json;
use serde::Serialize;

use crate::auth::AuthenticatedUser;

/// A response that only holds a message.
#[derive(Serialize)]
struct Message {
    message: String,
}

/// Reports that the server is running.
#[get("/health")]
fn health() -> &'static str {
    "OK"
}

/// An example of an endpoint that needs a login. Taking an [`AuthenticatedUser`] is what
/// protects it.
#[get("/protected")]
fn protected(user: AuthenticatedUser) -> Json<Message> {
    Json(Message {
        message: format!("Hello, {}! This is protected data.", user.username),
    })
}

/// Returns the routes to mount at `/api`.
pub fn routes() -> Vec<Route> {
    routes![health, protected]
}
