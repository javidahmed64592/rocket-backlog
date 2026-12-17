# Stage 1: Frontend build
FROM node:24-alpine AS frontend-builder

WORKDIR /frontend

COPY frontend/package*.json ./
RUN npm ci

COPY frontend/ ./
RUN npm run build

# Stage 2: Backend build
FROM rust:1-slim-trixie AS backend-builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src/ src/

RUN cargo build --release --locked

# Stage 3: Runtime. Uses the same Debian release as the backend build, so the C library matches
FROM debian:trixie-slim

RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=backend-builder /app/target/release/rust-base-server ./
COPY --from=backend-builder /app/target/release/create-user ./
COPY --from=frontend-builder /static ./static

EXPOSE ${ROCKET_PORT}

HEALTHCHECK --interval=30s --timeout=10s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:${ROCKET_PORT}/api/health || exit 1

CMD ["./rust-base-server"]
