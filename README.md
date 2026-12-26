[![Rust](https://img.shields.io/badge/Rust-1.95.0-blue?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![CI](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rocket-backlog/ci.yml?branch=main&style=flat-square&label=CI&logo=github)](https://github.com/javidahmed64592/rocket-backlog/actions/workflows/ci.yml)
[![Build](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rocket-backlog/build.yml?branch=main&style=flat-square&label=Build&logo=github)](https://github.com/javidahmed64592/rocket-backlog/actions/workflows/build.yml)
[![Docs](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rocket-backlog/docs.yml?branch=main&style=flat-square&label=Docs&logo=github)](https://github.com/javidahmed64592/rocket-backlog/actions/workflows/docs.yml)
[![Docker](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rocket-backlog/docker.yml?branch=main&style=flat-square&label=Docker&logo=github)](https://github.com/javidahmed64592/rocket-backlog/actions/workflows/docker.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

<!-- omit from toc -->
# Rocket Backlog

A backlog for all of your projects in one place, on your own server. You use it in the browser, and AI assistants use it through [pi-mcp-server](https://github.com/javidahmed64592/pi-mcp-server).

<!-- omit from toc -->
## Table of Contents

- [Features](#features)
- [Trying It Out](#trying-it-out)
- [Running It on a Server](#running-it-on-a-server)
  - [Settings](#settings)
  - [Managing the Container](#managing-the-container)
- [Running Behind rocket-auth-server](#running-behind-rocket-auth-server)
- [Connecting Assistants](#connecting-assistants)
  - [What Assistants Can't Do](#what-assistants-cant-do)
- [Your Data](#your-data)
  - [Backups](#backups)
  - [Moving to Another Server](#moving-to-another-server)
  - [Importing and Exporting](#importing-and-exporting)
- [License](#license)

## Features

- **One overview** of what waits for you, what's in progress, what's next and what was finished lately, for a project, a group of projects or everything
- **A board and a list**, with filters and a search through all texts
- **Issues for several projects** at once, which show which of them have the change already
- **Waiting:** an issue that waits for something stays out of the way, and assistants can't start on it
- **Decisions** with their reason and date, so that nobody has to ask again
- **Releases** that collect finished issues
- **History** of every change, which always shows whether you or an assistant made it

## Trying It Out

You need [Docker](https://docs.docker.com/get-docker/) with the Compose plugin. To run it without Docker, see the [maintenance guide](docs/maintenance_guide.md).

```sh
cp .env.example .env
docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build -d
```

The site is at <http://localhost:8000>. With `docker-compose.dev.yml` there is no login and you are always the owner, so it's only for your own computer.

## Running It on a Server

The app has no login of its own. It runs behind [rocket-auth-server](https://github.com/javidahmed64592/rocket-auth-server), whose nginx checks the login and says who you are in the `X-User` header.

The server believes that header, so **nothing else may be able to reach its port**. The container publishes none. Only containers in the `authnet` Docker network can reach it, so only put ones there that you trust.

### Settings

Copy the example environment file, and set `BACKLOG_OWNER` to the username that you log in with:

```sh
cp .env.example .env
```

| Variable | Description |
| --- | --- |
| `ROCKET_ADDRESS` | Address to listen on. Keep `0.0.0.0` in Docker |
| `ROCKET_PORT` | Port to listen on |
| `ROCKET_DATABASES` | Where the database is |
| `BACKLOG_OWNER` | Your username. Everyone else counts as an assistant |
| `BACKUPS_DIRECTORY` | Where the daily backups go. Another disk than the database's is best |

### Managing the Container

```sh
# Build and start the container, also after an update
docker compose up --build -d

# Stop the container
docker compose down

# View the logs
docker compose logs -f rocket-backlog
```

## Running Behind rocket-auth-server

[rocket-auth-server](https://github.com/javidahmed64592/rocket-auth-server) puts one login in front of every site on the home network. The container publishes no ports, and joins the `authnet` Docker network, which rocket-auth-server creates, so start that one first.

Then follow its [guide to adding a protected site](https://github.com/javidahmed64592/rocket-auth-server#adding-a-new-protected-site), with:

| Subdomain | Container | Port |
| --- | --- | --- |
| `backlog` | `rocket-backlog` | `ROCKET_PORT` in `.env`, `8000` in the example |

Change three lines in the guide's example:

- **In the `location` block, add `proxy_set_header X-User $auth_user;`.** It says who is logged in, and replaces the header if the browser sends one. Without it, anyone who is logged in can say that they are you.
- In the `server` block, add `client_max_body_size 16m;`, as imports can be larger than nginx allows by default. It can't go in the `location` block, as the login check would still have the default limit.
- In the `location` block, leave out `proxy_intercept_errors on;`. With it, nginx replaces the app's 404 answers with its own error page, so the site only says "The server answered with HTTP 404" instead of what wasn't found.

## Connecting Assistants

Assistants use the tools in [mcp-tools/](mcp-tools/) through pi-mcp-server, which runs in the same Docker network.

1. Copy the files in `mcp-tools/` to pi-mcp-server's tools directory.
2. In pi-mcp-server's `.env`, add `http://rocket-backlog:8000/api/` to `TOOLS_ALLOWED_BASE_URLS`, and a name for the assistants to `TOOLS_UPSTREAM_HEADERS`:
   ```sh
   TOOLS_UPSTREAM_HEADERS='{"http://rocket-backlog:8000/api/": {"X-User": "claude"}}'
   ```
   It can be any name except yours.
3. Recreate pi-mcp-server's container.

To make assistants use the backlog without being asked, add something like this to your own instructions for them, such as `~/.claude/CLAUDE.md`:

> Open work for all projects is in Rocket Backlog. At the start of a session, get its summary of the project with `backlog_summary`. Keep the issue that you're working on up to date, with its status, what was decided, and where you stopped. Don't keep open work in your own notes.

### What Assistants Can't Do

- Delete anything, make backups or go back to one
- Approve ideas. An assistant's own idea stays an idea until you approve it
- Start on an issue that waits for something, or that needs another one first
- Replace a text or a list that someone changed since they read it

An assistant can write down that you asked for something, because you often do that in a chat. The history shows that an assistant added it.

## Your Data

Everything is in one SQLite database in `db/`. It stays on your server, and nothing is loaded from the internet.

### Backups

The server makes a backup every day. It keeps all of them for 30 days, and then the last one of each month. On the **Data** page you can go back to any of them. That makes a backup of the current state first, so you can undo it.

### Moving to Another Server

1. On the **Data** page of the old server, make a backup and download it.
2. On the new one, add it with **Add from a file**, and go back to it.

This keeps everything as it was, with the same issue numbers. A backup from an older version of the app works too. The YAML import gives issues new numbers instead, which change if an issue was deleted.

### Importing and Exporting

On the **Data** page you can download everything as a YAML file, and add the issues in a YAML file. Both use the same format, where only a few fields are needed:

```yaml
groups:
  - name: Garden

projects:
  - {name: Shed, group: Garden, version: 0.9.0, published: true, next: Paint it}

issues:
  - id: wood          # Only for depends_on and part_of in this file
    title: Buy wood
    projects: [Shed]
    type: chore
    status: ready to start

  - title: Build a shelf
    projects: [Shed]
    depends_on: [wood]
    waits_for: my go-ahead
    decisions:
      - {date: 2026-12-17, decision: Pine, reason: It's cheaper}
```

Importing only adds things. Projects and issues that exist already stay as they are, so importing a file twice does no harm.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
