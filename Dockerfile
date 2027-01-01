# syntax=docker/dockerfile:1.7
# Three-stage build: TS frontend → Rust binary → minimal runtime.

# 1. Build the Vite TS frontend so it can be embedded into the Rust binary.
FROM node:22-bookworm-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# 2. Build the Rust binary with the embedded frontend.
FROM rust:slim-bookworm AS rust
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libssl-dev \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
# Plain cargo build. Earlier we tried a stub-lib dep-cache trick; it raced
# cargo's incremental fingerprints in some environments (Railway's builder)
# and produced "could not find module" failures even after the real src/ was
# copied in. The honest, slow-but-correct path is the default.
COPY Cargo.toml Cargo.lock ./
# build.rs is REQUIRED: it sets SQUINTLY_BUILD_COMMIT, which handlers.rs bakes
# into every export manifest. Omitting it silently drops the build script, and
# every export then reports build_commit="unknown" (before 2026-07-27 it broke
# the build outright — that shipped an undeployable main from 2026-05-28 to
# 2026-07-27). SQUINTLY_BUILD_COMMIT can also be passed as a build arg by CI.
COPY build.rs ./
COPY src/ ./src/
COPY benches/ ./benches/
COPY migrations/ ./migrations/
COPY tests/ ./tests/
COPY --from=web /web/dist ./web/dist
ARG SQUINTLY_BUILD_COMMIT
ENV SQUINTLY_BUILD_COMMIT=${SQUINTLY_BUILD_COMMIT}
RUN cargo build --release --bin squintly \
 && strip target/release/squintly

# 3. Minimal runtime. ca-certificates is needed for outbound HTTPS to coefficient.
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tini \
 && rm -rf /var/lib/apt/lists/*
COPY --from=rust /app/target/release/squintly /usr/local/bin/squintly
# The demo corpus is NOT baked in. It is published to a public R2 bucket as a
# static coefficient HTTP store (scripts/publish_corpus_r2.py) and selected at
# runtime with SQUINTLY_COEFFICIENT_HTTP — see DEPLOY.md §15. Baking it cost a
# 119 MB image layer and a 121 MB build-context upload on every deploy, and
# meant re-deploying the whole service to change one image.
ENV SQUINTLY_BIND=0.0.0.0:3030 \
    SQUINTLY_DB=/data/squintly.db \
    RUST_LOG=info,squintly=debug
EXPOSE 3030
# NOTE: do not declare VOLUME — Railway rejects it in favour of its own volume
# attachment (`railway volume add --mount-path /data`). For local docker-run
# tests, mount with `-v /tmp/squintly-docker:/data`.
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/squintly"]
