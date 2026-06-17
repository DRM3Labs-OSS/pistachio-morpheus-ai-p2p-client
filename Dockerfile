# Stage 1: Build UI
FROM node:20-alpine AS ui-builder
WORKDIR /app/ui
COPY ui/package*.json ./
RUN npm ci
COPY ui/ ./
RUN npx vite build

# Stage 2: Build Rust binary (needs UI dist for rust-embed)
FROM rust:1.94-bookworm AS rust-builder
WORKDIR /app

# Copy path-dep sibling crates (vendored into .build-deps before docker build;
# see scripts/release.sh). The Cargo.toml uses ../drm3-provenance and
# ../drm3-base-rpc, so they must resolve above /app at build time.
COPY .build-deps/drm3-provenance/ /drm3-provenance/
COPY .build-deps/drm3-base-rpc/ /drm3-base-rpc/

# Cache dependency build — only re-runs when Cargo.toml/lock change
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main(){}' > src/main.rs && \
    cargo build --release 2>/dev/null || true && \
    rm -rf src

# Copy real source + UI dist — only this layer rebuilds on code changes
ARG CACHEBUST=1
COPY src/ src/
COPY model-catalog/ model-catalog/
COPY --from=ui-builder /app/ui/dist/ ui/dist/
RUN cargo build --release

# Stage 3: Runtime
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=rust-builder /app/target/release/pistachio .
COPY model-catalog/ model-catalog/

COPY scripts/docker-entrypoint.sh /app/docker-entrypoint.sh
RUN chmod +x /app/docker-entrypoint.sh

EXPOSE 19377
ENTRYPOINT ["/app/docker-entrypoint.sh"]
