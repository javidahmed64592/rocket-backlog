//! What's going on: an overview for the page, and a summary for assistants.

use rocket::State;
use rocket::serde::json::Json;
use serde::Serialize;
use sqlx::SqliteConnection;
use std::fmt::Write as _;

use crate::clock::days_ago;
use crate::db::Store;
use crate::error::{ApiError, ApiResult};
use crate::issues::{Filter, Issue, find_issues};
use crate::projects::{Project, load_projects};
use crate::releases::{Release, Unreleased, load_releases};
use crate::user::User;
use crate::values::{Priority, Status};

/// How many days finished issues stay in the overview.
const RECENT_DAYS: i64 = 14;

/// The longest list in a summary.
const SUMMARY_LIMIT: usize = 15;

/// Every issue that matters now, each in one list only.
#[derive(Debug, Default, Serialize)]
pub struct Overview {
    /// The owner has to review or test these.
    waiting_for_me: Vec<Issue>,
    /// Assistants' ideas that the owner hasn't approved.
    to_approve: Vec<Issue>,
    /// Someone is working on these.
    in_progress: Vec<Issue>,
    /// Anyone can start on these, the first one first.
    next: Vec<Issue>,
    /// These wait for something, or for another issue.
    later: Vec<Issue>,
    /// Nothing has been decided about these.
    ideas: Vec<Issue>,
    /// These were finished lately, the newest first.
    finished: Vec<Issue>,
    /// Finished work that isn't in a release.
    unreleased: Vec<Unreleased>,
    /// Releases that aren't published.
    unpublished: Vec<Release>,
}

/// Finds the projects that a request is about, which are all current ones if it names none.
async fn select_projects(
    db: &mut SqliteConnection,
    project: Option<&str>,
    group: Option<&str>,
) -> ApiResult<Vec<Project>> {
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    let mut projects = load_projects(db).await?;
    if let Some(name) = project {
        projects.retain(|p| same(&p.name, name));
        if projects.is_empty() {
            return Err(ApiError::not_found(format!(
                "There is no project called '{name}'"
            )));
        }
    } else if let Some(name) = group {
        crate::projects::find_group(db, name).await?;
        projects.retain(|p| !p.archived && p.group.as_deref().is_some_and(|g| same(g, name)));
    } else {
        projects.retain(|p| !p.archived);
    }
    Ok(projects)
}

/// Sorts the issues of a project, of a group or of everything into the overview.
async fn load_overview(
    db: &mut SqliteConnection,
    project: Option<&str>,
    group: Option<&str>,
) -> ApiResult<(Vec<Project>, Overview)> {
    let projects = select_projects(db, project, group).await?;
    let filter = Filter {
        project: project.map(String::from),
        group: group.map(String::from),
        ..Filter::default()
    };
    let ids: Vec<_> = projects.iter().map(|project| project.id).collect();
    let releases = load_releases(db, Some(&ids)).await?;
    let mut overview = Overview {
        unreleased: releases.unreleased,
        unpublished: releases
            .releases
            .into_iter()
            .filter(|release| !release.published)
            .collect(),
        ..Overview::default()
    };

    let since = days_ago(RECENT_DAYS);
    for issue in find_issues(db, &filter).await? {
        let list = match issue.status {
            Status::Done | Status::Released => {
                if issue
                    .finished_at
                    .as_ref()
                    .is_none_or(|finished| *finished < since)
                {
                    continue;
                }
                &mut overview.finished
            }
            Status::Dropped => continue,
            Status::Review | Status::Test => &mut overview.waiting_for_me,
            _ if !issue.approved => &mut overview.to_approve,
            _ if issue.obstacle().is_some() => &mut overview.later,
            Status::InProgress => &mut overview.in_progress,
            Status::Ready => &mut overview.next,
            Status::Idea => &mut overview.ideas,
        };
        list.push(issue);
    }
    overview
        .finished
        .sort_by(|a, b| b.finished_at.cmp(&a.finished_at));
    Ok((projects, overview))
}

/// Treats an empty value like a missing one.
fn given(value: Option<&str>) -> Option<&str> {
    value.filter(|text| !text.trim().is_empty())
}

/// Returns the overview of a project, of a group or of everything.
#[get("/overview?<project>&<group>")]
pub async fn overview(
    _user: User,
    store: &State<Store>,
    project: Option<&str>,
    group: Option<&str>,
) -> ApiResult<Json<Overview>> {
    let mut db = store.pool.acquire().await?;
    let (_, overview) = load_overview(&mut db, given(project), given(group)).await?;
    Ok(Json(overview))
}

/// Writes one line about an issue.
fn write_issue(text: &mut String, issue: &Issue, several_projects: bool) {
    let _ = write!(text, "- #{} {} ({}", issue.id, issue.title, issue.kind);
    if issue.priority != Priority::Normal {
        let _ = write!(text, ", {} priority", issue.priority);
    }
    if several_projects || issue.projects.len() > 1 {
        let names: Vec<_> = issue
            .projects
            .iter()
            .map(|project| {
                if project.done && !issue.status.is_closed() {
                    format!("{} has it", project.name)
                } else {
                    project.name.clone()
                }
            })
            .collect();
        let _ = write!(text, ", {}", names.join(" + "));
    }
    if issue.parts.total > 0 {
        let _ = write!(
            text,
            ", {} of {} parts closed",
            issue.parts.closed, issue.parts.total
        );
    }
    text.push(')');
    if matches!(issue.status, Status::Review | Status::Test) {
        let _ = write!(text, ". {}", issue.status);
    }
    if !issue.status.is_closed()
        && let Some(obstacle) = issue.obstacle()
    {
        let _ = write!(text, ". {obstacle}");
    }
    text.push('\n');
}

/// Writes a list of issues under a heading, unless it's empty.
fn write_issues(text: &mut String, heading: &str, issues: &[Issue], several_projects: bool) {
    if issues.is_empty() {
        return;
    }
    let _ = write!(text, "\n## {heading}\n");
    for issue in issues.iter().take(SUMMARY_LIMIT) {
        write_issue(text, issue, several_projects);
    }
    if issues.len() > SUMMARY_LIMIT {
        let _ = writeln!(text, "- and {} more", issues.len() - SUMMARY_LIMIT);
    }
}

/// Returns a short text for an assistant to read at the start of a session.
#[get("/summary?<project>&<group>")]
pub async fn summary(
    _user: User,
    store: &State<Store>,
    project: Option<&str>,
    group: Option<&str>,
) -> ApiResult<String> {
    let (project, group) = (given(project), given(group));
    let mut db = store.pool.acquire().await?;
    let (projects, overview) = load_overview(&mut db, project, group).await?;
    let several = projects.len() != 1;

    let mut text = match (projects.as_slice(), group) {
        ([only], _) => format!("# {}\n", only.name),
        (_, Some(group)) => format!("# {group}\n"),
        _ => String::from("# All projects\n"),
    };
    text.push('\n');
    for project in &projects {
        let version = match (&project.version, project.published) {
            (Some(version), true) => format!("{version}, published"),
            (Some(version), false) => format!("{version}, not published"),
            (None, _) => String::from("no versions"),
        };
        let next = if project.next.is_empty() {
            String::new()
        } else {
            format!(" Next: {}", project.next)
        };
        let _ = writeln!(
            text,
            "- {}: {version}, {} open.{next}",
            project.name, project.open
        );
        if !several && !project.description.is_empty() {
            let _ = write!(text, "\n{}\n", project.description);
        }
    }

    for (heading, issues) in [
        ("In progress", &overview.in_progress),
        ("Waiting for the owner", &overview.waiting_for_me),
        ("Ready to start, in order", &overview.next),
        ("Don't start yet", &overview.later),
        ("Ideas", &overview.ideas),
        (
            "Assistants' ideas that the owner has to approve first",
            &overview.to_approve,
        ),
        ("Finished lately", &overview.finished),
    ] {
        write_issues(&mut text, heading, issues, several);
    }

    let open: Vec<_> = overview
        .in_progress
        .iter()
        .chain(&overview.waiting_for_me)
        .chain(&overview.next)
        .chain(&overview.later)
        .chain(&overview.ideas)
        .map(|issue| issue.id)
        .collect();
    let decisions: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT issue_id, date, decision, reason FROM decisions
         WHERE issue_id IN (SELECT value FROM json_each(?)) ORDER BY date DESC, id DESC LIMIT ?",
    )
    .bind(serde_json::to_string(&open).expect("numbers can be written"))
    .bind(i64::try_from(SUMMARY_LIMIT).unwrap_or(i64::MAX))
    .fetch_all(&mut *db)
    .await?;
    if !decisions.is_empty() {
        text.push_str("\n## Decided about open issues, newest first\n");
        for (id, date, decision, reason) in decisions {
            let reason = if reason.is_empty() {
                reason
            } else {
                format!(" (because: {reason})")
            };
            let _ = writeln!(text, "- {date} #{id}: {decision}{reason}");
        }
    }

    if !overview.unreleased.is_empty() || !overview.unpublished.is_empty() {
        text.push_str("\n## Releases\n");
        for entry in &overview.unreleased {
            let ids: Vec<_> = entry
                .issues
                .iter()
                .map(|issue| format!("#{}", issue.id))
                .collect();
            let _ = writeln!(
                text,
                "- {}: finished but not released: {}",
                entry.project,
                ids.join(", ")
            );
        }
        for release in &overview.unpublished {
            let _ = writeln!(
                text,
                "- {} {} waits to be published",
                release.project, release.version
            );
        }
    }
    Ok(text)
}
