# Software Maintenance Guide

How to set up a development environment for this project.

## Requirements

- [Rust](https://rustup.rs/), the latest stable version
- [Node.js](https://nodejs.org/) 24
- [cargo-deny](https://embarkstudios.github.io/cargo-deny/), to check dependencies: `cargo install --locked cargo-deny`
- [dist](https://axodotdev.github.io/cargo-dist), only needed to change how releases are built

## Running

Create the settings, build the frontend into `static/`, create a user, and start the server:

```sh
sed "s|^ROCKET_SECRET_KEY=.*|ROCKET_SECRET_KEY=$(openssl rand -base64 32)|" .env.example > .env
cd frontend && npm ci && npm run build && cd ..
mkdir -p db
cargo run --bin create-user db/users.sqlite <username>
cargo run
```

The server runs at <http://localhost:8000>, with its API under `/api`. All settings are in `.env`, which git ignores. `Rocket.toml` only says where the databases are when `.env` doesn't, so don't put settings or keys there. The server doesn't start while `ROCKET_SECRET_KEY` is empty, and changing it logs everyone out.

To work on the frontend with live reloading, leave the server running and start Vite in another terminal. It passes requests for `/api` to the server:

```sh
cd frontend
npm run dev
```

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
