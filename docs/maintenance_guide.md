# Software Maintenance Guide

How to set up a development environment for this project.

## Requirements

- [Rust](https://rustup.rs/), the latest stable version
- [Node.js](https://nodejs.org/) 24
- [cargo-deny](https://embarkstudios.github.io/cargo-deny/), to check dependencies: `cargo install --locked cargo-deny`
- [dist](https://axodotdev.github.io/cargo-dist), only needed to change how releases are built

## Running

Create the settings, build the frontend into `static/`, and start the server:

```sh
cp .env.example .env
echo "BACKLOG_OWNER=me
BACKLOG_LOCAL_USER=me
ROCKET_ADDRESS=127.0.0.1" >> .env
cd frontend && npm ci && npm run build && cd ..
mkdir -p db
cargo run
```

The server runs at <http://localhost:8000>, with its API under `/api`. All settings are in `.env`, which git ignores.

Every request has to say who sent it in the `X-User` header. `BACKLOG_LOCAL_USER` is who sent a request without one, which is how a browser works without nginx. Never set it on a server.

To see what an assistant can do, send another name:

```sh
curl -H "X-User: claude" http://localhost:8000/api/summary
curl -H "X-User: claude" -H "Content-Type: application/json" \
  -d '{"title": "An idea", "projects": "My project"}' http://localhost:8000/api/issues/create
```

To work on the frontend with live reloading, leave the server running and start Vite in another terminal. It passes requests for `/api` to the server:

```sh
cd frontend
npm run dev
```

## The API

- Everything that changes something is a `POST` with the ID in a JSON body, and has a fixed address. pi-mcp-server's tools can't put a value in an address, or send lists, so lists can also be texts with commas.
- Errors are `{"error": "<message>"}`. The page and assistants show the message as it is, so it should say what to do.
- After changing an endpoint, change its file in `mcp-tools/` too. A test checks that they fit together.

## Changing the Database

Add a migration at the end of `MIGRATIONS` in `src/db.rs`. Don't change the earlier ones, as existing databases and backups have had them already. A new table also has to be added to `TABLES` in `src/backups.rs`, and to the import and export in `src/transfer.rs`.

## Testing, Linting and Formatting

CI runs these on every pull request:

```sh
# Check dependencies' licences and known vulnerabilities
cargo deny check

# Format code (add --check to only report problems)
cargo fmt

# Lint code
cargo clippy --all-targets -- -D warnings

# Run tests
cargo test
```

And for the frontend, from `frontend/`:

```sh
npm run quality
npm run test
npm run build
```

`npm run quality` checks types, linting and formatting, and `npm run quality:fix` fixes what it can.

## Building Documentation

```sh
cargo doc --no-deps --open
```

This guide is part of the documentation. Its source is `docs/maintenance_guide.md`.

## Changing the Release Workflow

`.github/workflows/release.yml` is generated, so don't edit it by hand. Change `dist-workspace.toml`, or `.github/build-setup-frontend.yml` for the steps that build the frontend, then run:

```sh
dist generate
```
