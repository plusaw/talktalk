# syntax=docker/dockerfile:1

# --- Build -------------------------------------------------------------------
FROM rust:1-bookworm AS build

WORKDIR /app

# Cache dependency compilation separately from application sources.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs \
    && echo '' > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
COPY static ./static

# Rebuild with the real sources; touch so cargo never reuses the stub artifacts.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# --- Runtime -----------------------------------------------------------------
FROM debian:bookworm-slim

LABEL org.opencontainers.image.title="talktalk" \
      org.opencontainers.image.description="Anonymous 1-on-1 chat. One Rust binary, nothing stored." \
      org.opencontainers.image.url="https://github.com/plusaw/talktalk" \
      org.opencontainers.image.source="https://github.com/plusaw/talktalk" \
      org.opencontainers.image.licenses="MIT"

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 app \
    && useradd --uid 10001 --gid app --home-dir /tmp --shell /usr/sbin/nologin app

COPY --from=build /app/target/release/talktalk /usr/local/bin/talktalk

ENV PORT=3000 \
    PUBLIC_URL=https://talk.gigsourcehub.app \
    TRUST_PROXY=true \
    COOKIE_SECURE=auto \
    RUST_LOG=info,tower_http=warn
EXPOSE 3000

USER 10001:10001

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/talktalk", "healthcheck"]

ENTRYPOINT ["/usr/local/bin/talktalk"]
