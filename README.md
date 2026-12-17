[![Rust](https://img.shields.io/badge/Rust-1.95.0-blue?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![CI](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rust-base-server/ci.yml?branch=main&style=flat-square&label=CI&logo=github)](https://github.com/javidahmed64592/rust-base-server/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rust-base-server/docs.yml?branch=main&style=flat-square&label=Docs&logo=github)](https://github.com/javidahmed64592/rust-base-server/actions/workflows/docs.yml)
[![Docker](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rust-base-server/docker.yml?branch=main&style=flat-square&label=Docker&logo=github)](https://github.com/javidahmed64592/rust-base-server/actions/workflows/docker.yml)
[![Release](https://img.shields.io/github/actions/workflow/status/javidahmed64592/rust-base-server/release.yml?style=flat-square&label=Release&logo=github)](https://github.com/javidahmed64592/rust-base-server/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

<!-- omit from toc -->
# Rust Base Server

A template for web servers built with Rust and [Rocket](https://rocket.rs/), with a React frontend.

<!-- omit from toc -->
## Table of Contents

- [Features](#features)
- [Quick Start](#quick-start)
  - [Configuration](#configuration)
  - [Creating a User](#creating-a-user)
  - [Managing the Container](#managing-the-container)
- [Using as a Template](#using-as-a-template)
- [Running Behind rocket-auth-server](#running-behind-rocket-auth-server)
- [License](#license)

## Features

- **Login:** Argon2 password hashes and an encrypted session cookie
- **Two SQLite databases:** a read-only one for users, which servers can share, and one for the application's data
- **React frontend:** Vite, TypeScript and MUI, served by Rocket
- **Docker:** a multi-stage build with a health check
- **CI, documentation and releases:** the same setup as [template-rust](https://github.com/javidahmed64592/template-rust)

## Quick Start

You need [Docker](https://docs.docker.com/get-docker/) with the Compose plugin. To run it without Docker, see the [maintenance guide](docs/maintenance_guide.md).

### Configuration

Copy the example environment file:

```sh
cp .env.example .env
```

| Variable | Description |
| --- | --- |
| `ROCKET_ADDRESS` | Address to listen on. Keep `0.0.0.0` in Docker |
| `ROCKET_PORT` | Port to listen on |
| `ROCKET_SECRET_KEY` | Encrypts the session cookie. Changing it logs everyone out |
| `ROCKET_DATABASES` | Where the two databases are |

Generate a secret key, and paste it into `ROCKET_SECRET_KEY`:

```sh
openssl rand -base64 32
```

### Creating a User

The server doesn't start until there is a user database, which is created with the first user:

```sh
docker compose run --rm rust-base-server ./create-user db/users.sqlite <username>
```

### Managing the Container

```sh
# Build and start the container
docker compose up --build -d

# Stop the container
docker compose down

# View the logs
docker compose logs -f rust-base-server
```

The site is at <http://localhost:8000>.

## Using as a Template

1. Follow the [template-rust guide](https://github.com/javidahmed64592/template-rust#implementation-guide) to rename the project and give it new installer IDs.
2. Also rename `rust-base-server` in `Dockerfile`, `docker-compose.yml`, `frontend/index.html` and `frontend/src/components/LoginForm.tsx`, and `rust_base_server` in `src/` and `tests/`.
3. Replace `/protected` in `src/api.rs` with your endpoints. An endpoint needs a login if it takes an `AuthenticatedUser`.
4. Replace the `app_data` table in `src/db.rs` with your tables.
5. Replace `frontend/src/pages/Home.tsx` with your pages.

## Running Behind rocket-auth-server

[rocket-auth-server](https://github.com/javidahmed64592/rocket-auth-server) puts one login in front of every site on a home network. To use it, follow its guide to adding a protected site, and remove `ports:` from `docker-compose.yml` so that nginx is the only way in.

This server's own login still applies after that, so people log in twice. To avoid it, remove `src/auth.rs` and the login page, and leave the login to rocket-auth-server.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
