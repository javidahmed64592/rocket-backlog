# Rocket Backlog

A backlog for all of the owner's projects, used in the browser and by AI assistants through [pi-mcp-server](https://github.com/javidahmed64592/pi-mcp-server).
Made from [rust-base-server](https://github.com/javidahmed64592/rust-base-server), without its login. Copy changes to shared files across by hand.
The workflows use the shared actions in [actions-template-rust](https://github.com/javidahmed64592/actions-template-rust) at `@main`, so change what a job does there.

This repository is public, and a backlog isn't. Never commit an export, an import file, a database, or real projects and issues in tests and examples.

## Layout

- `src/lib.rs` - `build()`, which puts the server together, the settings, and serving the frontend
- `src/user.rs` - Who sent a request: the owner or an assistant
- `src/body.rs`, `src/error.rs` - Reading JSON, and errors that explain themselves
- `src/values.rs` - The words for statuses, types and so on. `frontend/src/lib/types.ts` has the same ones
- `src/db.rs`, `src/schema.sql` - The database, its migrations, and the lock for changes
- `src/issues.rs` - Looking up issues, with the filters and the search
- `src/edit.rs` - Changing issues, and the rules for assistants
- `src/projects.rs`, `src/releases.rs` - Projects, groups and releases
- `src/overview.rs` - The overview for the page, and the summary for assistants
- `src/transfer.rs` - YAML import and export
- `src/backups.rs` - Daily backups, downloading and adding them, and going back to one
- `tests/server.rs` - Tests that send requests to the whole server
- `mcp-tools/` - Tool definitions for pi-mcp-server
- `frontend/` - The site (Vite, React, TypeScript and MUI), built into `static/`
- `docs/maintenance_guide.md` - Development guide, included in the published documentation

## Rules That Are Easy to Break

- **Never publish the port on a server.** The server believes the `X-User` header, so anyone who can reach it can claim to be the owner. `BACKLOG_LOCAL_USER` is only for development.
- **An endpoint is only protected if it takes a `User`.** A test checks every route. Deleting and approving also need `require_owner`.
- **Read JSON with `Body`,** which refuses other content types. That's what stops other websites from changing things through a logged-in browser.
- **Change the database through `store.write()`,** which lets one change happen at a time. Nothing is saved without `commit()`.
- **Replacing a whole text or list needs a `revision`,** so that two sessions can't undo each other's work.
- **Never change an old migration.** Add one, and see the maintenance guide for what else a new table needs.
- **Keep endpoints simple enough for pi-mcp-server's tools:** GET or POST, a fixed address and no nested values. Update `mcp-tools/` with them.
- **The job names in `.github/workflows/` are required checks on GitHub,** and the same in every Rust repository. Renaming one blocks every pull request. The rulesets are in [actions-template-rust](https://github.com/javidahmed64592/actions-template-rust).
- **`.github/workflows/release.yml` is generated.** Change `dist-workspace.toml` and run `dist generate` instead of editing it.

## Commands

```sh
cargo run                                           # Start the server on http://localhost:8000, needs .env
cargo test                                          # Run tests
cargo clippy --all-targets -- -D warnings           # Linting
cargo fmt                                           # Formatting
cargo deny check                                    # Check dependencies
dist generate --check                               # Check that the release workflow is up to date

# Frontend, from frontend/
npm ci
npm run dev                                         # Start with hot reload, using the API on port 8000
npm run quality                                     # Type checking, linting and formatting
npm run test                                        # Run tests
npm run build

# Docker
export COMPOSE_FILE=docker-compose.yml:docker-compose.dev.yml  # Publish on 127.0.0.1, no authnet needed
docker compose up --build -d                        # Build and start
```

## Conventions

- Doc comments on everything, including modules and tests. `missing_docs` is a warning, and CI treats warnings as errors.
- The neon terminal theme in `frontend/src/lib/theme.ts` is the same file in `rocket-auth-server`, `pi-mcp-server` and `rust-base-server`. Change it in all of them.
- The version must match in `Cargo.toml` and `Cargo.lock`.
