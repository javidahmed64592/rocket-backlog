//! Tests that send requests to the whole server, with a database in a temporary folder.

use rocket::figment::providers::Serialized;
use rocket::http::{ContentType, Header, Status};
use rocket::local::asynchronous::Client;
use rocket::serde::json::{Value, json};
use rocket_backlog::{Settings, build};
use tempfile::TempDir;

/// The user who can do everything.
const OWNER: &str = "alice";

/// A user who isn't the owner.
const ASSISTANT: &str = "claude";

/// A running server with two projects: Boat and Kite, in the group Toys.
struct TestServer {
    client: Client,
    /// Deletes the database when the test ends.
    folder: TempDir,
}

impl TestServer {
    /// Starts a server with an empty database.
    async fn empty() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let figment = rocket::Config::figment()
            .merge(Serialized::global(
                "databases.backlog_db.url",
                folder.path().join("backlog.sqlite"),
            ))
            .merge(("log_level", "off"));
        let settings = Settings {
            owner: OWNER.into(),
            local_user: None,
            backup_folder: folder.path().join("backups"),
        };
        Self {
            client: Client::tracked(build(figment, settings)).await.unwrap(),
            folder,
        }
    }

    /// Starts a server and adds the projects.
    async fn start() -> Self {
        let server = Self::empty().await;
        server.ok("groups/create", json!({"name": "Toys"})).await;
        for name in ["Boat", "Kite"] {
            let project = json!({"name": name, "group": "Toys", "version": "1.0.0"});
            server.ok("projects/create", project).await;
        }
        server
    }

    /// Sends a GET request, and returns the status and the text.
    async fn get_text(&self, path: &str) -> (Status, String) {
        let response = self
            .client
            .get(format!("/api/{path}"))
            .header(Header::new("X-User", OWNER))
            .dispatch()
            .await;
        (
            response.status(),
            response.into_string().await.unwrap_or_default(),
        )
    }

    /// Sends a GET request that has to work, and returns the JSON.
    async fn get(&self, path: &str) -> Value {
        let (status, text) = self.get_text(path).await;
        assert_eq!(status, Status::Ok, "{path}: {text}");
        serde_json::from_str(&text).unwrap()
    }

    /// Sends a POST request, and returns the status and the JSON.
    async fn post(&self, user: &str, path: &str, body: Value) -> (Status, Value) {
        let response = self
            .client
            .post(format!("/api/{path}"))
            .header(Header::new("X-User", user.to_string()))
            .header(ContentType::JSON)
            .body(body.to_string())
            .dispatch()
            .await;
        (response.status(), response.into_json().await.unwrap())
    }

    /// Sends a POST request from the owner that has to work, and returns the JSON.
    async fn ok(&self, path: &str, body: Value) -> Value {
        self.ok_as(OWNER, path, body).await
    }

    /// Sends a POST request that has to work, and returns the JSON. For an issue that's all of
    /// it, also what the answer leaves out.
    async fn ok_as(&self, user: &str, path: &str, body: Value) -> Value {
        let (status, json) = self.post(user, path, body).await;
        assert_eq!(status, Status::Ok, "{path}: {json}");
        match json["id"].as_i64() {
            Some(id) if path.starts_with("issues/") => self.get(&format!("issue?id={id}")).await,
            _ => json,
        }
    }

    /// Sends a POST request that has to fail, and returns the message.
    async fn fails(&self, user: &str, path: &str, body: Value, expected: Status) -> String {
        let (status, json) = self.post(user, path, body).await;
        assert_eq!(status, expected, "{path}: {json}");
        json["error"].as_str().unwrap().to_string()
    }

    /// Adds an issue as the owner, with extra fields, and returns its ID.
    async fn issue(&self, title: &str, extra: Value) -> i64 {
        let mut body = json!({"title": title, "projects": "Boat"});
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        self.ok("issues/create", body).await["id"].as_i64().unwrap()
    }

    /// Returns the titles in a part of the overview.
    async fn overview(&self, part: &str) -> Vec<String> {
        titles(&self.get("overview").await[part])
    }
}

/// Returns the titles in a list of issues.
fn titles(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["title"].as_str().unwrap().to_string())
        .collect()
}

/// The health check works without a user, and nothing else does.
#[rocket::async_test]
async fn requests_need_a_user() {
    let server = TestServer::empty().await;
    let client = &server.client;
    let status = |path: &'static str| async move { client.get(path).dispatch().await.status() };
    assert_eq!(status("/api/health").await, Status::Ok);
    for path in ["/api/me", "/api/issues", "/api/export", "/api/summary"] {
        assert_eq!(status(path).await, Status::Unauthorized, "{path}");
    }

    let twice = server
        .client
        .get("/api/me")
        .header(Header::new("X-User", ASSISTANT))
        .header(Header::new("X-User", OWNER))
        .dispatch()
        .await;
    assert_eq!(twice.status(), Status::Unauthorized);
}

/// Every endpoint except the health check refuses a request that doesn't say who sent it.
#[rocket::async_test]
async fn every_endpoint_checks_the_user() {
    let server = TestServer::empty().await;
    for route in server.client.rocket().routes() {
        let path = route.uri.path();
        if !path.starts_with("/api/") || path == "/api/health" || path.contains('<') {
            continue;
        }
        let uri = if path == "/api/issue" {
            "/api/issue?id=1"
        } else {
            path
        };
        let response = server
            .client
            .req(route.method, uri.to_string())
            .header(ContentType::JSON)
            .body("{}")
            .dispatch()
            .await;
        assert_eq!(response.status(), Status::Unauthorized, "{path}");
    }
}

/// Browsers can send a form from another website, but not JSON.
#[rocket::async_test]
async fn only_json_can_change_things() {
    let server = TestServer::start().await;
    let response = server
        .client
        .post("/api/issues/create")
        .header(Header::new("X-User", OWNER))
        .header(ContentType::Plain)
        .body(r#"{"title": "Sneaky", "projects": "Boat"}"#)
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::UnsupportedMediaType);
    assert_eq!(server.get("issues").await["total"], 0);
}

/// Mistakes are explained, so that an assistant can correct them.
#[rocket::async_test]
async fn errors_say_what_is_wrong() {
    let server = TestServer::start().await;
    for (body, expected) in [
        (json!({"title": "A", "projects": "Bote"}), "'Bote'"),
        (json!({"title": " ", "projects": "Boat"}), "title is empty"),
        (
            json!({"title": "A", "projects": ""}),
            "at least one project",
        ),
        (
            json!({"title": "A", "projects": "Boat", "type": "big"}),
            "Use one of: idea",
        ),
        (
            json!({"title": "A", "projects": "Boat", "colour": 1}),
            "unknown field `colour`",
        ),
        (
            json!({"title": "A", "projects": "Boat", "asked_on": "1/2/26"}),
            "isn't a date",
        ),
        (
            json!({"title": "A", "projects": "Boat", "part_of": 99}),
            "no issue #99",
        ),
    ] {
        let (status, json) = server.post(OWNER, "issues/create", body).await;
        let message = json["error"].as_str().unwrap();
        assert!(status == Status::BadRequest || status == Status::NotFound);
        assert!(message.contains(expected), "{message}");
    }
    assert_eq!(server.get("issues").await["total"], 0);

    let (status, text) = server.get_text("nothing").await;
    assert_eq!(status, Status::NotFound);
    assert!(text.contains("error"), "{text}");
}

/// The owner can add an idea with only a title and a project.
#[rocket::async_test]
async fn a_title_and_project_are_enough() {
    let server = TestServer::start().await;
    let issue = server
        .ok(
            "issues/create",
            json!({"title": "Paint it", "project": "boat"}),
        )
        .await;
    assert_eq!(issue["status"], "idea");
    assert_eq!(issue["type"], "idea");
    assert_eq!(issue["priority"], "normal");
    assert_eq!(issue["asked_by"], "me");
    assert_eq!(issue["approved"], true);
    assert_eq!(issue["projects"][0]["name"], "Boat");
    assert_eq!(issue["history"][0]["author"], OWNER);
    assert_eq!(issue["history"][0]["by_assistant"], false);
}

/// An assistant's idea can't go anywhere until the owner approves it.
#[rocket::async_test]
async fn only_the_owner_approves_ideas() {
    let server = TestServer::start().await;
    let new = |status: &str| json!({"title": "A sail", "projects": "Boat", "status": status});
    server
        .fails(
            ASSISTANT,
            "issues/create",
            new("ready to start"),
            Status::Forbidden,
        )
        .await;
    let issue = server.ok_as(ASSISTANT, "issues/create", new("idea")).await;
    let id = &issue["id"];
    assert_eq!(issue["asked_by"], "assistant");
    assert_eq!(issue["approved"], false);
    assert_eq!(server.overview("to_approve").await, ["A sail"]);

    for (path, body) in [
        ("issues/update", json!({"id": id, "status": "in progress"})),
        ("issues/update", json!({"id": id, "status": "done"})),
        ("issues/update", json!({"id": id, "asked_by": "me"})),
        ("issues/approve", json!({"id": id})),
        (
            "issues/project-done",
            json!({"id": id, "project": "Boat", "done": true}),
        ),
    ] {
        server.fails(ASSISTANT, path, body, Status::Forbidden).await;
    }

    let approved = server.ok("issues/approve", json!({"id": id})).await;
    assert_eq!(approved["status"], "ready to start");
    assert_eq!(server.overview("next").await, ["A sail"]);
    server
        .ok_as(
            ASSISTANT,
            "issues/update",
            json!({"id": id, "status": "in progress"}),
        )
        .await;
}

/// When the owner moves an assistant's idea along, that approves it too.
#[rocket::async_test]
async fn starting_an_idea_approves_it() {
    let server = TestServer::start().await;
    let issue = server
        .ok_as(
            ASSISTANT,
            "issues/create",
            json!({"title": "A sail", "projects": "Boat"}),
        )
        .await;
    let started = server
        .ok(
            "issues/update",
            json!({"id": issue["id"], "status": "in progress"}),
        )
        .await;
    assert_eq!(started["approved"], true);
}

/// Only the owner can delete anything.
#[rocket::async_test]
async fn only_the_owner_deletes() {
    let server = TestServer::start().await;
    let id = server.issue("A", json!({})).await;
    let issue = server
        .ok("issues/comment", json!({"id": id, "text": "Hi"}))
        .await;
    let comment = &issue["history"][1]["id"];
    let created = &issue["history"][0]["id"];
    server
        .ok(
            "releases/create",
            json!({"project": "Kite", "version": "2"}),
        )
        .await;

    let requests = [
        (
            "issues/delete-entry",
            json!({"id": id, "kind": "comment", "entry": comment}),
        ),
        ("issues/delete", json!({"id": id})),
        (
            "releases/delete",
            json!({"project": "Kite", "version": "2"}),
        ),
        ("projects/delete", json!({"name": "Kite"})),
        ("groups/delete", json!({"name": "Toys"})),
    ];
    for (path, body) in requests.clone() {
        server.fails(ASSISTANT, path, body, Status::Forbidden).await;
    }
    for path in ["backups/create", "backups/restore"] {
        server
            .fails(ASSISTANT, path, json!({"name": "x"}), Status::Forbidden)
            .await;
    }
    // Changes stay in the history, also for the owner
    let change = json!({"id": id, "kind": "comment", "entry": created});
    server
        .fails(OWNER, "issues/delete-entry", change, Status::NotFound)
        .await;
    let in_use = json!({"name": "Boat"});
    server
        .fails(OWNER, "projects/delete", in_use, Status::Conflict)
        .await;

    for (path, body) in requests {
        server.ok(path, body).await;
    }
    assert_eq!(server.get("issues").await["total"], 0);
    let left = server.get("projects").await;
    assert_eq!(left["groups"], json!([]));
    assert_eq!(left["projects"][0]["group"], Value::Null);
}

/// Nobody starts on something that waits, unless they change what it waits for first.
#[rocket::async_test]
async fn waiting_issues_stay_out_of_the_way() {
    let server = TestServer::start().await;
    let mast = server
        .issue("Mast", json!({"status": "ready to start"}))
        .await;
    let sail = server
        .issue(
            "Sail",
            json!({"status": "ready to start", "depends_on": mast}),
        )
        .await;
    let waits = json!({"status": "ready to start", "waits_for": "my go-ahead"});
    let flag = server.issue("Flag", waits).await;
    assert_eq!(server.overview("next").await, ["Mast"]);
    assert_eq!(server.overview("later").await, ["Sail", "Flag"]);
    let issue = server.get(&format!("issue?id={flag}")).await;
    assert_eq!(issue["waits_on"], "me");

    let start = |id: i64| json!({"id": id, "status": "in progress"});
    let message = server
        .fails(ASSISTANT, "issues/update", start(sail), Status::Conflict)
        .await;
    assert!(message.contains(&format!("#{mast}")), "{message}");
    let message = server
        .fails(ASSISTANT, "issues/update", start(flag), Status::Conflict)
        .await;
    assert!(message.contains("my go-ahead"), "{message}");

    server
        .ok("issues/update", json!({"id": mast, "status": "done"}))
        .await;
    server.ok_as(ASSISTANT, "issues/update", start(sail)).await;
    let go = json!({"id": flag, "status": "in progress", "waits_for": ""});
    let started = server.ok_as(ASSISTANT, "issues/update", go).await;
    assert_eq!(started["waits_on"], Value::Null);
}

/// Issues can't wait for each other, or be part of each other.
#[rocket::async_test]
async fn circles_are_refused() {
    let server = TestServer::start().await;
    let a = server.issue("A", json!({})).await;
    let b = server
        .issue("B", json!({"depends_on": a, "part_of": a}))
        .await;
    let c = server
        .issue("C", json!({"depends_on": b, "part_of": b}))
        .await;
    for target in [a, b, c] {
        for body in [
            json!({"id": a, "revision": 1, "depends_on": target}),
            json!({"id": a, "part_of": target}),
        ] {
            server
                .fails(OWNER, "issues/update", body, Status::BadRequest)
                .await;
        }
    }
    let cleared = server
        .ok("issues/update", json!({"id": b, "part_of": 0}))
        .await;
    assert_eq!(cleared["part_of"], Value::Null);
}

/// Two sessions can't overwrite each other's work without knowing.
#[rocket::async_test]
async fn changes_are_not_lost() {
    let server = TestServer::start().await;
    let id = server.issue("A", json!({"description": "First"})).await;
    let write =
        |revision: i64, text: &str| json!({"id": id, "revision": revision, "description": text});

    server
        .ok_as(ASSISTANT, "issues/update", write(1, "Second"))
        .await;
    let message = server
        .fails(
            ASSISTANT,
            "issues/update",
            write(1, "Third"),
            Status::Conflict,
        )
        .await;
    assert!(message.contains("revision 2"), "{message}");
    let blind = json!({"id": id, "labels": "x"});
    server
        .fails(ASSISTANT, "issues/update", blind, Status::BadRequest)
        .await;

    // A change of another field doesn't touch the description
    let issue = server
        .ok(
            "issues/update",
            json!({"id": id, "priority": "high", "comment": "Soon"}),
        )
        .await;
    assert_eq!(issue["description"], "Second");
    let history: Vec<_> = issue["history"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| (event["field"].as_str(), event["author"].as_str().unwrap()))
        .collect();
    assert_eq!(
        history,
        [
            (Some("created"), OWNER),
            (Some("description"), ASSISTANT),
            (Some("priority"), OWNER),
            (None, OWNER),
        ]
    );
    assert_eq!(issue["history"][1]["old"], "First");
    assert_eq!(issue["history"][1]["by_assistant"], true);
}

/// Many changes at once all arrive.
#[rocket::async_test]
async fn changes_at_the_same_time_all_count() {
    let server = TestServer::start().await;
    let id = server.issue("A", json!({})).await;
    let comments = (0..20).map(|n| {
        server.ok_as(
            ASSISTANT,
            "issues/comment",
            json!({"id": id, "text": format!("Comment {n}")}),
        )
    });
    rocket::futures::future::join_all(comments).await;
    let issue = server.get(&format!("issue?id={id}")).await;
    assert_eq!(issue["history"].as_array().unwrap().len(), 21);
}

/// The order can be changed, and new issues go to the end.
#[rocket::async_test]
async fn issues_can_be_put_in_order() {
    let server = TestServer::start().await;
    let a = server.issue("A", json!({})).await;
    let b = server.issue("B", json!({})).await;
    let c = server.issue("C", json!({})).await;
    for (body, expected) in [
        (json!({"id": c}), ["C", "A", "B"]),
        (json!({"id": a, "after": b}), ["C", "B", "A"]),
        (json!({"id": a, "before": b}), ["C", "A", "B"]),
    ] {
        server.ok("issues/move", body).await;
        assert_eq!(titles(&server.get("issues").await["issues"]), expected);
    }
    let both = json!({"id": a, "before": b, "after": c});
    server
        .fails(OWNER, "issues/move", both, Status::BadRequest)
        .await;
    server
        .fails(
            OWNER,
            "issues/move",
            json!({"id": a, "after": a}),
            Status::NotFound,
        )
        .await;
}

/// Filters combine, and the search looks at every text.
#[rocket::async_test]
async fn issues_can_be_found() {
    let server = TestServer::start().await;
    let mast = server
        .issue(
            "Mast",
            json!({"type": "bug", "labels": "wood, 100%", "description": "It creaks"}),
        )
        .await;
    let tail = json!({"projects": "Kite", "priority": "high", "status": "ready to start"});
    let tail = server.issue("Tail", tail).await;
    let body = json!({"id": tail, "decision": "Make it of silk", "reason": "Light"});
    server.ok("issues/decide", body).await;
    server
        .ok("issues/comment", json!({"id": mast, "text": "Oil helped"}))
        .await;
    let link = json!({"id": mast, "url": "https://example.com/pull/7"});
    server.ok("issues/link", link).await;
    server
        .ok("issues/update", json!({"id": mast, "status": "done"}))
        .await;

    for (query, expected) in [
        ("q=creaks", vec!["Mast"]),
        ("q=OIL%20mast", vec!["Mast"]),
        ("q=silk", vec!["Tail"]),
        ("q=pull/7", vec!["Mast"]),
        ("q=100%25", vec!["Mast"]),
        ("q=%25", vec!["Mast"]),
        ("q=_", vec![]),
        (&format!("q=%23{tail}"), vec!["Tail"]),
        ("project=kite", vec!["Tail"]),
        ("group=toys&open=false", vec!["Mast"]),
        ("open=true", vec!["Tail"]),
        ("type=bug,chore", vec!["Mast"]),
        ("priority=high&status=ready%20to%20start,done", vec!["Tail"]),
        ("label=WOOD", vec!["Mast"]),
        ("asked_by=player", vec![]),
        ("project=&status=", vec!["Mast", "Tail"]),
    ] {
        let found = server.get(&format!("issues?{query}")).await;
        assert_eq!(titles(&found["issues"]), expected, "{query}");
    }
    let limited = server.get("issues?limit=1").await;
    assert_eq!(limited["total"], 2);
    assert_eq!(limited["issues"].as_array().unwrap().len(), 1);
    assert_eq!(
        server.get_text("issues?status=lost").await.0,
        Status::BadRequest
    );

    let archive = json!({"project": "Kite", "archived": true});
    server.ok("projects/update", archive).await;
    assert_eq!(titles(&server.get("issues").await["issues"]), ["Mast"]);
    assert_eq!(
        titles(&server.get("issues?project=Kite").await["issues"]),
        ["Tail"]
    );
}

/// Addresses that could run a script are refused, and the same link isn't added twice.
#[rocket::async_test]
async fn links_are_web_addresses() {
    let server = TestServer::start().await;
    let id = server.issue("A", json!({})).await;
    for url in [
        "javascript:alert(1)",
        "data:text/html,x",
        "example.com",
        "https://a b",
    ] {
        let body = json!({"id": id, "url": url});
        server
            .fails(ASSISTANT, "issues/link", body, Status::BadRequest)
            .await;
    }
    for _ in 0..2 {
        let body = json!({"id": id, "url": "https://example.com"});
        let issue = server.ok_as(ASSISTANT, "issues/link", body).await;
        assert_eq!(issue["links"].as_array().unwrap().len(), 1);
    }
}

/// Finished issues collect until a release, and become released once every project has them.
#[rocket::async_test]
async fn releases_collect_finished_issues() {
    let server = TestServer::start().await;
    let both = server
        .issue("Both", json!({"projects": ["Boat", "Kite"]}))
        .await;
    let mast = server.issue("Mast", json!({"status": "done"})).await;
    server.issue("Open", json!({})).await;

    // One project has it already, while the other one is still being worked on
    server
        .ok_as(
            ASSISTANT,
            "issues/project-done",
            json!({"id": both, "project": "boat", "done": true}),
        )
        .await;
    let waiting = server.get("releases?project=Boat").await;
    assert_eq!(
        titles(&waiting["unreleased"][0]["issues"]),
        ["Both", "Mast"]
    );

    let body = json!({"project": "Boat", "version": "1.1.0"});
    let releases = server
        .ok_as(ASSISTANT, "releases/create", body.clone())
        .await;
    assert_eq!(releases["unreleased"], json!([]));
    assert_eq!(titles(&releases["releases"][0]["issues"]), ["Both", "Mast"]);
    server
        .fails(OWNER, "releases/create", body.clone(), Status::Conflict)
        .await;

    let status = |id: i64| {
        let server = &server;
        async move { server.get(&format!("issue?id={id}")).await["status"].clone() }
    };
    assert_eq!(status(mast).await, "released");
    assert_eq!(status(both).await, "idea");
    let undo = json!({"id": both, "project": "Boat", "done": false});
    server
        .fails(OWNER, "issues/project-done", undo, Status::Conflict)
        .await;

    let overview = server.get("overview").await;
    assert_eq!(overview["unpublished"][0]["version"], "1.1.0");
    server.ok("releases/publish", body.clone()).await;
    assert_eq!(server.get("overview").await["unpublished"], json!([]));
    let project = &server.get("projects").await["projects"][0];
    assert_eq!(
        (&project["version"], &project["published"]),
        (&json!("1.1.0"), &json!(true))
    );

    server
        .ok("issues/update", json!({"id": both, "status": "done"}))
        .await;
    server
        .ok(
            "releases/create",
            json!({"project": "Kite", "version": "2.0.0"}),
        )
        .await;
    assert_eq!(status(both).await, "released");

    server.ok("releases/delete", body).await;
    assert_eq!(status(mast).await, "done");
    let waiting = server.get("releases?project=Boat").await;
    assert_eq!(
        titles(&waiting["unreleased"][0]["issues"]),
        ["Both", "Mast"]
    );
}

/// The overview has each issue once, and the summary says the same in words.
#[rocket::async_test]
async fn the_overview_and_summary_agree() {
    let server = TestServer::start().await;
    for (title, status) in [
        ("Started", "in progress"),
        ("Look at it", "waiting for my review"),
        ("Try it", "waiting for me to test"),
        ("Up next", "ready to start"),
        ("Maybe", "idea"),
        ("Finished", "done"),
        ("Never", "dropped"),
    ] {
        server.issue(title, json!({"status": status})).await;
    }
    let maybe = json!({"id": 5, "decision": "Blue", "reason": "It's prettier"});
    server.ok("issues/decide", maybe).await;
    for (part, expected) in [
        ("in_progress", vec!["Started"]),
        ("waiting_for_me", vec!["Look at it", "Try it"]),
        ("next", vec!["Up next"]),
        ("ideas", vec!["Maybe"]),
        ("finished", vec!["Finished"]),
        ("later", vec![]),
    ] {
        assert_eq!(server.overview(part).await, expected, "{part}");
    }

    let (status, text) = server.get_text("summary?project=boat").await;
    assert_eq!(status, Status::Ok);
    for line in [
        "# Boat\n",
        "- Boat: 1.0.0, not published, 5 open.\n",
        "## In progress\n- #1 Started (idea)\n",
        "#2 Look at it (idea). waiting for my review\n",
        "#5: Blue (because: It's prettier)\n",
        "- Boat: finished but not released: #6\n",
    ] {
        assert!(text.contains(line), "{line:?} isn't in:\n{text}");
    }
    assert!(!text.contains("Never"));
    assert_eq!(
        server.get_text("summary?project=Bote").await.0,
        Status::NotFound
    );
    assert!(
        server
            .get_text("summary?group=Toys")
            .await
            .1
            .starts_with("# Toys\n")
    );
}

/// A file in the format of the first import.
const FILE: &str = r#"
groups:
  - name: Garden
projects:
  - {name: Shed, group: Garden, version: 0.9.0, published: true, next: "1.0.0, when it's dry"}
  - {name: Pond, group: Garden, version: null, published: false, next: Fish}
issues:
  - title: Second step
    type: feature
    status: idea
    priority: high
    projects: [Shed]
    asked_by: me
    asked_on: 2026-12-01
    depends_on: [first]
    part_of: big
    waits_for: the player who reported it
    description: >
      One line
      and another.
    decisions:
      - {date: 2026-12-02, decision: "Wood, not stone", reason: Cheaper}
  - id: first
    title: First step
    type: chore
    status: done
    priority: low
    projects: [Shed, Pond]
    asked_by: assistant
    links: ["https://example.com/1"]
  - id: big
    title: The whole thing
    type: feature
    status: idea
    priority: normal
    projects: [Pond]
    asked_by: assistant
"#;

/// A file can be imported, also after trying it, and importing it again adds nothing.
#[rocket::async_test]
async fn files_can_be_imported() {
    let server = TestServer::empty().await;
    let tried = server
        .ok("import", json!({"yaml": FILE, "dry_run": true}))
        .await;
    assert_eq!(
        (&tried["projects"], &tried["issues"]),
        (&json!(2), &json!(3))
    );
    assert_eq!(server.get("issues").await["total"], 0);

    server.ok("import", json!({"yaml": FILE})).await;
    let issue = server.get("issue?id=1").await;
    assert_eq!(issue["description"], "One line and another.");
    assert_eq!(issue["depends_on"], json!([2]));
    assert_eq!(issue["blocked_by"], json!([]));
    assert_eq!(issue["parent"]["title"], "The whole thing");
    assert_eq!(issue["waits_on"], "player");
    assert_eq!(issue["decisions"][0]["reason"], "Cheaper");
    // Work that was finished must have been approved, but an idea may not have been
    assert_eq!(server.get("issue?id=2").await["approved"], true);
    assert_eq!(server.get("issue?id=3").await["approved"], false);

    let again = server.ok("import", json!({"yaml": FILE})).await;
    assert_eq!(again["issues"], 0);
    assert_eq!(again["skipped"].as_array().unwrap().len(), 3);
}

/// A mistake in a file is explained, and nothing in the file is added.
#[rocket::async_test]
async fn a_wrong_file_changes_nothing() {
    let server = TestServer::start().await;
    let issues = |text: &str| format!("groups: [{{name: New}}]\nissues:\n{text}");
    for (file, expected) in [
        (issues("  - {title: A}"), "missing field `projects`"),
        (
            issues("  - {title: A, projects: [Bote]}"),
            "no project 'Bote'",
        ),
        (
            issues("  - {title: A, projects: [Boat], status: lost}"),
            "Issue 'A'",
        ),
        (
            issues("  - {title: A, projects: [Boat], part_of: b}"),
            "'b'",
        ),
        (
            issues("  - {title: A, id: a, projects: [Boat], part_of: a}"),
            "part of itself",
        ),
        (
            issues("  - {title: A, id: a, projects: [Boat], depends_on: [a]}"),
            "can't depend",
        ),
        (
            issues("  - {title: A, projects: [Boat], links: ['javascript:x']}"),
            "web address",
        ),
        (String::from("nonsense"), "can't be read"),
    ] {
        let message = server
            .fails(OWNER, "import", json!({"yaml": file}), Status::BadRequest)
            .await;
        assert!(message.contains(expected), "{message}");
    }
    assert_eq!(server.get("issues").await["total"], 0);
    assert_eq!(
        server.get("projects").await["groups"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

/// An assistant can't use an import to approve ideas, or to write in someone else's name.
#[rocket::async_test]
async fn assistants_import_only_their_own_words() {
    let server = TestServer::start().await;
    let file = |extra: &str| json!({"yaml": format!("issues: [{{title: A, projects: [Boat], asked_by: assistant, {extra}}}]")});
    for extra in [
        "status: ready to start",
        "approved: true",
        "history: [{at: 2026-12-01T00:00:00Z, author: alice, text: Yes}]",
        "decisions: [{date: 2026-12-01, decision: Yes, author: alice}]",
    ] {
        server
            .fails(ASSISTANT, "import", file(extra), Status::Forbidden)
            .await;
    }
    let decided = "decisions: [{date: 2026-12-01, decision: Yes}]";
    server.ok_as(ASSISTANT, "import", file(decided)).await;
    let issue = server.get("issue?id=1").await;
    assert_eq!(issue["decisions"][0]["author"], ASSISTANT);
}

/// An export has everything, so importing it into an empty server gives the same export.
#[rocket::async_test]
async fn an_export_can_be_imported() {
    let server = TestServer::start().await;
    let first = server
        .issue(
            "First",
            json!({"projects": ["Boat", "Kite"], "labels": "x, y"}),
        )
        .await;
    let second =
        json!({"depends_on": first, "part_of": first, "waits_for": "spring", "status": "done"});
    let second = server.issue("Second", second).await;
    server
        .ok_as(
            ASSISTANT,
            "issues/create",
            json!({"title": "Third: \"it's\" #3", "projects": "Kite"}),
        )
        .await;
    for (path, body) in [
        (
            "issues/project-done",
            json!({"id": first, "project": "Kite", "done": true}),
        ),
        ("issues/comment", json!({"id": first, "text": "Two\nlines"})),
        (
            "issues/decide",
            json!({"id": second, "decision": "Yes", "reason": "Why not"}),
        ),
        (
            "issues/link",
            json!({"id": second, "url": "https://example.com", "title": "Here"}),
        ),
        (
            "issues/link",
            json!({"id": second, "url": "https://example.org"}),
        ),
        (
            "releases/create",
            json!({"project": "Boat", "version": "1.10", "published": true}),
        ),
        (
            "projects/update",
            json!({"project": "Kite", "archived": true, "next": "Fly"}),
        ),
    ] {
        server.ok_as(ASSISTANT, path, body).await;
    }
    let (_, export) = server.get_text("export").await;

    let copy = TestServer::empty().await;
    let result = copy.ok("import", json!({"yaml": export})).await;
    assert_eq!(
        (&result["issues"], &result["releases"]),
        (&json!(3), &json!(1))
    );
    assert_eq!(copy.get_text("export").await.1, export);
}

/// Texts that mean something in YAML stay as they are in an export.
#[rocket::async_test]
async fn exports_keep_every_text() {
    let server = TestServer::start().await;
    let long = "A long line that goes on and on, ".repeat(20);
    let texts = [
        "yes",
        "null",
        "~",
        "1.10",
        "0x1F",
        "2026-12-17",
        "12:30",
        "- a list",
        "a: b",
        "# no",
        "'single' and \"double\"",
        "C:\\new\\table",
        "{a: 1}",
        "[x]",
        "*star",
        "&and",
        "!bang",
        "| pipe",
        "> fold",
        "%percent",
        "@at",
        "`tick`",
        "emoji \u{1F680} and é",
        "a\ttab",
        "one\ntwo",
        "one\n\n\ntwo",
        "one\n  indented\n\nback",
        "first\n- item\n- item\n\n    code",
        "trailing space \nand more",
        "windows\r\nline",
        long.trim(),
        "---",
        "...",
        "a #b",
        "end:",
    ];
    for text in texts {
        let id = server
            .issue(text, json!({"description": text, "projects": "Boat"}))
            .await;
        server
            .ok("issues/comment", json!({"id": id, "text": text}))
            .await;
        server
            .ok(
                "issues/decide",
                json!({"id": id, "decision": text, "reason": text}),
            )
            .await;
    }
    let (_, export) = server.get_text("export").await;
    let copy = TestServer::empty().await;
    copy.ok("import", json!({"yaml": export})).await;
    for (index, text) in texts.iter().enumerate() {
        let issue = copy.get(&format!("issue?id={}", index + 1)).await;
        assert_eq!(issue["title"], *text);
        assert_eq!(issue["description"], *text);
        assert_eq!(issue["history"][1]["text"], *text);
        assert_eq!(issue["decisions"][0]["reason"], *text);
    }
}

/// Going back to a backup brings everything back, and can itself be undone.
#[rocket::async_test]
async fn backups_can_be_restored() {
    let server = TestServer::start().await;
    let id = server.issue("Precious", json!({"labels": "x"})).await;
    // The first one is made by itself when the server starts, so it may not have the issue
    rocket::tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let backups = server.ok("backups/create", json!({})).await;
    let name = backups[0]["name"].as_str().unwrap().to_string();
    let (_, before) = server.get_text("export").await;

    server.ok("issues/delete", json!({"id": id})).await;
    server.issue("Later", json!({})).await;
    rocket::tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let backups = server.ok("backups/restore", json!({"name": name})).await;
    assert_eq!(server.get_text("export").await.1, before);

    let undo = json!({"name": backups[0]["name"]});
    assert_ne!(undo["name"], name);
    server.ok("backups/restore", undo).await;
    assert_eq!(titles(&server.get("issues").await["issues"]), ["Later"]);
    // Numbers are never used again, so old links can't lead to another issue
    assert!(server.issue("New", json!({})).await > id + 1);

    let outside = server.folder.path().join("backlog.sqlite");
    for name in [outside.to_str().unwrap(), "../backlog.sqlite", ""] {
        let body = json!({"name": name});
        server
            .fails(OWNER, "backups/restore", body, Status::NotFound)
            .await;
    }
}

/// A backup downloaded from one server can be added to another and gone back to there, with the
/// same issue numbers. Only the owner can do either, and only with a real backup.
#[rocket::async_test]
async fn backups_can_be_moved_to_another_server() {
    let old = TestServer::start().await;
    old.issue("Gone", json!({})).await;
    let id = old.issue("Moved", json!({"labels": "x"})).await;
    old.ok("issues/delete", json!({"id": id - 1})).await;
    rocket::tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let name = old.ok("backups/create", json!({})).await[0]["name"]
        .as_str()
        .unwrap()
        .to_string();

    let download = |user: &'static str, name: String| {
        old.client
            .get(format!("/api/backups/download?name={name}"))
            .header(Header::new("X-User", user))
            .dispatch()
    };
    let response = download(OWNER, name.clone()).await;
    assert_eq!(response.status(), Status::Ok);
    let disposition = response.headers().get_one("Content-Disposition").unwrap();
    assert!(disposition.contains(&name), "{disposition}");
    let file = response.into_bytes().await.unwrap();
    assert!(file.starts_with(b"SQLite format 3"));
    assert_eq!(download(ASSISTANT, name).await.status(), Status::Forbidden);
    for name in ["../backlog.sqlite", "backlog.sqlite"] {
        let status = download(OWNER, name.into()).await.status();
        assert_eq!(status, Status::NotFound, "{name}");
    }

    let new = TestServer::empty().await;
    let upload = |user: &'static str, content_type: ContentType, body: Vec<u8>| {
        new.client
            .post("/api/backups/upload")
            .header(Header::new("X-User", user))
            .header(content_type)
            .body(body)
            .dispatch()
    };
    let refused = [
        (
            ASSISTANT,
            ContentType::Binary,
            file.clone(),
            Status::Forbidden,
        ),
        (
            OWNER,
            ContentType::JSON,
            file.clone(),
            Status::UnsupportedMediaType,
        ),
        (
            OWNER,
            ContentType::Binary,
            b"not a database".to_vec(),
            Status::BadRequest,
        ),
        (OWNER, ContentType::Binary, Vec::new(), Status::BadRequest),
        (
            OWNER,
            ContentType::Binary,
            vec![0; 17 << 20],
            Status::PayloadTooLarge,
        ),
    ];
    for (user, content_type, body, expected) in refused {
        let response = upload(user, content_type, body).await;
        assert_eq!(response.status(), expected);
    }
    // Only the uploads' files, as the server may still be writing its first daily backup
    let folder = new.folder.path().join("backups");
    let left: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("uploading-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");

    let response = upload(OWNER, ContentType::Binary, file).await;
    assert_eq!(response.status(), Status::Ok);
    let backups: Value = response.into_json().await.unwrap();
    let uploaded = backups[0]["name"].clone();
    new.ok("backups/restore", json!({"name": uploaded})).await;
    let issue = new.get(&format!("issue?id={id}")).await;
    assert_eq!(issue["title"], "Moved");
    assert_eq!(issue["labels"], json!(["x"]));
    assert_eq!(new.get("issues").await["total"], 1);
}

/// The server makes a backup when it starts.
#[rocket::async_test]
async fn a_backup_is_made_by_itself() {
    let server = TestServer::empty().await;
    for _ in 0..50 {
        if !server.get("backups").await.as_array().unwrap().is_empty() {
            return;
        }
        rocket::tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("there is no backup after five seconds");
}

/// Projects can be renamed and moved, and two can't have the same name.
#[rocket::async_test]
async fn projects_can_be_changed() {
    let server = TestServer::start().await;
    let id = server.issue("A", json!({})).await;
    server
        .ok("groups/update", json!({"group": "Toys", "name": "Games"}))
        .await;
    let change =
        json!({"project": "boat", "name": "Ship", "group": "", "version": "", "next": "Float"});
    let projects = server.ok_as(ASSISTANT, "projects/update", change).await;
    let ship = projects
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Ship")
        .unwrap();
    assert_eq!(
        (&ship["group"], &ship["version"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(ship["open"], 1);
    let issue = server.get(&format!("issue?id={id}")).await;
    assert_eq!(issue["projects"][0]["name"], "Ship");

    for (path, body) in [
        ("projects/create", json!({"name": "SHIP"})),
        (
            "projects/update",
            json!({"project": "Kite", "name": "Ship"}),
        ),
        ("groups/create", json!({"name": "games"})),
    ] {
        let message = server.fails(OWNER, path, body, Status::Conflict).await;
        assert!(message.contains("already exists"), "{message}");
    }
    let comma = json!({"name": "Ship, the second"});
    server
        .fails(OWNER, "projects/create", comma, Status::BadRequest)
        .await;
}

/// Every tool for pi-mcp-server calls an endpoint that exists, and only sends fields it knows.
#[rocket::async_test]
async fn the_mcp_tools_fit_the_api() {
    let server = TestServer::start().await;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/mcp-tools");
    let mut tools = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let tool: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(path.file_stem().unwrap().to_str(), tool["name"].as_str());
        let url = tool["url"].as_str().unwrap();
        let endpoint = url.strip_prefix("http://rocket-backlog:8000/api/").unwrap();
        let params = tool["params"].as_array().unwrap();
        if tool["method"] == "GET" {
            assert_eq!(tool["read_only"], true);
            let names = ["q=a", "project=Boat", "group=Toys", "open=true", "limit=1"];
            let query: Vec<_> = names
                .into_iter()
                .filter(|pair| {
                    params
                        .iter()
                        .any(|p| pair.split('=').next() == p["name"].as_str())
                })
                .collect();
            let path = if endpoint == "issue" {
                format!("issue?id={}", server.issue("A", json!({})).await)
            } else {
                format!("{endpoint}?{}", query.join("&"))
            };
            assert_eq!(server.get_text(&path).await.0, Status::Ok, "{path}");
        } else {
            // An unknown or missing field would be an error about the request, not about a value
            let body: serde_json::Map<_, _> = params
                .iter()
                .map(|param| {
                    let value = match param["type"].as_str().unwrap() {
                        "integer" => json!(12345),
                        "boolean" => json!(true),
                        _ => json!("12345"),
                    };
                    (param["name"].as_str().unwrap().to_string(), value)
                })
                .collect();
            let (status, answer) = server.post(ASSISTANT, endpoint, body.into()).await;
            let message = answer["error"].as_str().unwrap_or_default();
            assert!(
                !message.contains("Invalid request"),
                "{endpoint}: {message}"
            );
            assert_ne!(message, "Not Found", "{endpoint}");
            assert_ne!(status, Status::MethodNotAllowed);
        }
        tools += 1;
    }
    assert!(tools > 10);
}
