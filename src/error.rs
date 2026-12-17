//! Errors that explain to a person or an assistant what to do differently.

use rocket::http::{ContentType, Status};
use rocket::request::Request;
use rocket::response::{self, Responder, Response};
use rocket::serde::json::{Json, json};

/// The result of every endpoint.
pub type ApiResult<T> = Result<T, ApiError>;

/// An error, sent as `{"error": "<message>"}`.
#[derive(Debug, Clone)]
pub struct ApiError {
    /// The HTTP status to answer with.
    pub status: Status,
    /// What went wrong, shown to the person or the assistant as it is.
    pub message: String,
}

impl ApiError {
    /// Creates an error with any status.
    pub fn new(status: Status, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    /// The request can't be understood, or has a value that isn't allowed.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(Status::BadRequest, message)
    }

    /// Only the owner can do this.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(Status::Forbidden, message)
    }

    /// The thing doesn't exist.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(Status::NotFound, message)
    }

    /// The request is fine, but not for the way things are now.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(Status::Conflict, message)
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        error!("Database error: {e}");
        Self::new(
            Status::InternalServerError,
            "The database failed. The server's log has the details.",
        )
    }
}

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        error!("File error: {e}");
        Self::new(
            Status::InternalServerError,
            "A file couldn't be read or written. The server's log has the details.",
        )
    }
}

impl<'r> Responder<'r, 'static> for ApiError {
    fn respond_to(self, req: &'r Request<'_>) -> response::Result<'static> {
        Response::build_from(Json(json!({ "error": self.message })).respond_to(req)?)
            .status(self.status)
            .header(ContentType::JSON)
            .ok()
    }
}

/// Keeps the reason why a request guard failed, because Rocket only passes the status on.
pub fn remember(req: &Request<'_>, error: ApiError) -> ApiError {
    req.local_cache(|| Some(error.clone()));
    error
}

/// Answers failed API requests in the same format as [`ApiError`].
#[catch(default)]
pub fn api_catcher(status: Status, req: &Request<'_>) -> ApiError {
    req.local_cache(|| None::<ApiError>)
        .clone()
        .unwrap_or_else(|| ApiError::new(status, status.reason_lossy()))
}
