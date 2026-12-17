# Rust Base Server

A GitHub template for Rocket servers, with a login, two SQLite databases and a React frontend.
[rocket-auth-server](https://github.com/javidahmed64592/rocket-auth-server) was made from it. Repository files such as the CI workflows come from [template-rust](https://github.com/javidahmed64592/template-rust). Projects have their own copies, so copy changes across by hand.

## Layout

- `src/lib.rs` - `build()`, which puts the server together, and serves the frontend
- `src/main.rs` - Loads `.env` and starts the server
- `src/api.rs` - The application's endpoints, with an example of a protected one
- `src/auth.rs` - `/api/login`, `/api/logout`, and `AuthenticatedUser`
- `src/db.rs` - Both databases, and adding users
- `src/bin/create_user.rs` - Command to add users, which also creates the user database
- `tests/server.rs` - Tests that send requests to the whole server
- `frontend/` - Login and home pages (Vite, React, TypeScript and MUI), built into `static/`
- `docs/maintenance_guide.md` - Development guide, included in the published documentation

## Rules That Are Easy to Break

- **An endpoint is only protected if it takes an `AuthenticatedUser`.** There is no check that covers every route.
- **The server opens the user database read-only,** and stops at startup if it doesn't exist. Only `create-user` writes to it.
- **Settings belong in `.env`,** not `Rocket.toml`, which is committed. It only holds the default database locations.
- **Release builds need `ROCKET_SECRET_KEY`.** Changing it logs everyone out.
- **Route ranks matter.** The API comes first, then 404 for unknown `/api` addresses, then files, then the frontend for everything else.
- **Both Docker stages use the same Debian release.** A newer one for the build can need a C library that the runtime image doesn't have.
- **`.github/workflows/release.yml` is generated.** Change `dist-workspace.toml` and run `dist generate` instead of editing it.
- **The IDs in `Cargo.toml` and `wix/main.wxs` must match,** and every project needs its own. Windows treats applications with the same IDs as one application.

## Commands

```sh
cargo run                                           # Start the server on http://localhost:8000
cargo run --bin create-user db/users.sqlite <name>  # Add a user
cargo test                                          # Run tests
cargo clippy --all-targets -- -D warnings           # Linting
cargo fmt                                           # Formatting
cargo deny check                                    # Check dependencies
dist generate --check                               # Check that the release workflow is up to date
docker compose up --build -d                        # Build and start in Docker

# Frontend, from frontend/
npm ci
npm run quality                                     # Type checking, linting and formatting
npm run build
```

## Conventions

- Doc comments on everything, including modules and tests. `missing_docs` is a warning, and CI treats warnings as errors.
- The neon terminal theme in `src/lib/theme.ts` is the same file in `rocket-auth-server` and `pi-mcp-server`. Change it in all of them.
- The version must match in `Cargo.toml` and `Cargo.lock`.
