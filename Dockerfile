# Stage 1: Build UI
FROM node:22-alpine AS ui-builder
WORKDIR /app/ui
COPY Cargo.toml ../Cargo.toml
COPY ui/package*.json ./
RUN npm ci
COPY ui/ ./
RUN npm run build

# Stage 2: Build Rust binary (needs UI dist for rust-embed)
FROM rust:1.94-bookworm AS rust-builder
WORKDIR /app

# Build from the public, locked dependency graph.
COPY Cargo.toml Cargo.lock ./
RUN cargo fetch --locked
COPY src/ src/
COPY model-catalog/ model-catalog/
COPY --from=ui-builder /app/ui/dist/ ui/dist/
RUN cargo build --release --locked

# Stage 3: Runtime
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

# The serve process runs as this unprivileged user, never root. State lives in
# /home/pistachio/.pistachio (mount a volume there). The entrypoint starts as
# root only to hand a root-owned volume to this user, then drops privileges
# with setpriv before pistachio runs.
RUN groupadd --system --gid 10001 pistachio && \
    useradd --system --uid 10001 --gid 10001 --home-dir /home/pistachio --create-home --shell /usr/sbin/nologin pistachio
ENV HOME=/home/pistachio

WORKDIR /app
COPY --from=rust-builder /app/target/release/pistachio .
COPY model-catalog/ model-catalog/

COPY scripts/docker-entrypoint.sh /app/docker-entrypoint.sh
RUN chmod +x /app/docker-entrypoint.sh

# /app stays root-owned and read-only to the serve user. The one file pistachio
# writes relative to its working directory, the closed-session blacklist, is
# pre-created and owned by the serve user.
RUN install -o pistachio -g pistachio -m 0600 /dev/null /app/.closed_sessions.json

EXPOSE 19377
ENTRYPOINT ["/app/docker-entrypoint.sh"]
