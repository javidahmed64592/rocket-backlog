//! Tests that send requests to the whole server, with databases in a temporary folder.

use rocket::figment::providers::Serialized;
use rocket::http::{ContentType, Status};
use rocket::local::asynchronous::Client;
use rocket_db_pools::sqlx::sqlite::SqlitePoolOptions;
use rust_base_server::{build, db};
use tempfile::TempDir;

/// A running server with one user, `alice`, whose password is `secret`.
struct TestServer {
    client: Client,
    /// Deletes the databases when the test ends.
    _folder: TempDir,
}

impl TestServer {
    /// Creates the databases and starts the server.
    async fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let users_db = folder.path().join("users.sqlite");
        let app_db = folder.path().join("app.sqlite");

        let pool = SqlitePoolOptions::new()
            .connect(&format!("sqlite://{}?mode=rwc", users_db.display()))
            .await
            .unwrap();
        assert!(db::create_user(&pool, "alice", "secret").await.unwrap());
        assert!(!db::create_user(&pool, "alice", "other").await.unwrap());
        pool.close().await;

        let figment = rocket::Config::figment()
            .merge(Serialized::global(
                "databases.users_db.url",
                format!("file:{}?mode=ro", users_db.display()),
            ))
            .merge(Serialized::global("databases.app_db.url", &app_db))
            .merge(("log_level", "off"));

        Self {
            client: Client::tracked(build(figment)).await.unwrap(),
            _folder: folder,
        }
    }

    /// Sends a GET request and returns the status.
    async fn get(&self, path: &str) -> Status {
        self.client.get(path.to_string()).dispatch().await.status()
    }

    /// Logs in and returns the status.
    async fn login(&self, username: &str, password: &str) -> Status {
        self.client
            .post("/api/login")
            .header(ContentType::JSON)
            .body(format!(
                r#"{{"username": "{username}", "password": "{password}"}}"#
            ))
            .dispatch()
            .await
            .status()
    }
}

/// The health check works without a login.
#[rocket::async_test]
async fn health_needs_no_login() {
    let server = TestServer::start().await;
    assert_eq!(server.get("/api/health").await, Status::Ok);
}

/// Logging in gives access to a protected endpoint, and logging out takes it away.
#[rocket::async_test]
async fn login_and_logout_control_access() {
    let server = TestServer::start().await;
    assert_eq!(server.get("/api/protected").await, Status::Unauthorized);

    assert_eq!(server.login("alice", "secret").await, Status::Ok);
    let response = server.client.get("/api/protected").dispatch().await;
    assert_eq!(response.status(), Status::Ok);
    assert!(
        response
            .into_string()
            .await
            .unwrap()
            .contains("Hello, alice!")
    );

    server.client.post("/api/logout").dispatch().await;
    assert_eq!(server.get("/api/protected").await, Status::Unauthorized);
}

/// A wrong password, or an unknown user, is refused. A second user with a taken name doesn't
/// change the first one's password.
#[rocket::async_test]
async fn wrong_credentials_are_refused() {
    let server = TestServer::start().await;
    for (username, password) in [("alice", "wrong"), ("alice", "other"), ("bob", "secret")] {
        assert_eq!(
            server.login(username, password).await,
            Status::Unauthorized,
            "{username}/{password}"
        );
    }
    assert_eq!(server.get("/api/protected").await, Status::Unauthorized);
}

/// A session cookie that the server didn't encrypt is refused.
#[rocket::async_test]
async fn forged_cookie_is_refused() {
    let server = TestServer::start().await;
    let response = server
        .client
        .get("/api/protected")
        .cookie(("session", "alice"))
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Unauthorized);
}

/// An unknown API address is a 404, not the frontend.
#[rocket::async_test]
async fn unknown_api_address_is_not_found() {
    let server = TestServer::start().await;
    assert_eq!(server.get("/api/missing").await, Status::NotFound);
}
