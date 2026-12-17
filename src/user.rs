//! Who sent a request: the owner, or an assistant.

use rocket::http::Status;
use rocket::request::{FromRequest, Outcome, Request};
use serde::Serialize;

use crate::Settings;
use crate::error::{ApiError, ApiResult, remember};

/// The header that nginx and pi-mcp-server set.
const USER_HEADER: &str = "X-User";

/// The user who sent the request.
///
/// An endpoint that takes this answers 401 unless the request says who sent it. The server
/// believes the header, so nothing else may be able to reach its port.
#[derive(Debug, Clone, Serialize)]
pub struct User {
    /// The name to write in the history.
    pub name: String,
    /// Whether this is the owner. Everyone else is an assistant.
    pub is_owner: bool,
}

impl User {
    /// Stops assistants from doing something that only the owner can do.
    pub fn require_owner(&self, action: &str) -> ApiResult<()> {
        if self.is_owner {
            Ok(())
        } else {
            Err(ApiError::forbidden(format!("Only the owner can {action}")))
        }
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for User {
    type Error = ApiError;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let settings = req
            .rocket()
            .state::<Settings>()
            .expect("build() adds the settings");
        let mut names = req.headers().get(USER_HEADER);
        let name = match (names.next(), names.next()) {
            (Some(name), None) => Some(name.trim()),
            (None, None) => settings.local_user.as_deref(),
            _ => None,
        };

        match name.filter(|name| !name.is_empty() && name.len() <= 64) {
            Some(name) => Outcome::Success(User {
                name: name.to_string(),
                is_owner: name == settings.owner,
            }),
            None => {
                let error = ApiError::new(
                    Status::Unauthorized,
                    "The request doesn't say who sent it. It needs one X-User header.",
                );
                Outcome::Error((error.status, remember(req, error)))
            }
        }
    }
}

/// Returns who the request comes from, so that the page can hide what an assistant can't do.
#[get("/me")]
pub fn me(user: User) -> rocket::serde::json::Json<User> {
    rocket::serde::json::Json(user)
}
