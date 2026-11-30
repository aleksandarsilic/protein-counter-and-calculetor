# Build context is the PROJECT ROOT, not server/, because the image builds the
# client too and the server serves it:
#   docker build -f server/Dockerfile .

# ---- Stage 1: build the client ----
FROM node:22-alpine AS client
WORKDIR /build

COPY client/package.json client/package-lock.json ./
RUN npm ci

COPY client/ ./

# VITE_API_URL is left EMPTY on purpose: the browser build calls the API on its
# own origin, so nothing third-party is baked into the bundle. The Android and
# iOS builds are separate and are given the absolute https address instead; see
# client/.env.example.
RUN npm run build

# ---- Stage 2: build the Rust server ----
FROM rust:1-slim AS builder
WORKDIR /build

# rustls needs no OpenSSL headers, and sqlx picks its TLS feature explicitly, so
# no system crypto library is required at build time.
COPY server/Cargo.toml server/Cargo.lock ./
COPY server/src ./src

# Release build. LTO is set in Cargo.toml, so this is a small, fast binary.
RUN cargo build --release --bin protein-server --bin seed_demo_user

# ---- Stage 3: runtime ----
FROM debian:bookworm-slim AS runtime

# libssl is not needed: every TLS connection is rustls. ca-certificates is, so
# the server can verify Open Food Facts and TheMealDB over https.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /srv app

WORKDIR /srv

# /data is not where production keeps anything: production stores in the MySQL
# service over the network. It is kept so the container can also be run against
# SQLite (DATABASE_URL unset) for a quick local check, where the file needs to
# outlive the container.
RUN mkdir -p /data && chown app:app /data
VOLUME ["/data"]

COPY --from=builder /build/target/release/protein-server ./protein-server
COPY --from=builder /build/target/release/seed_demo_user ./seed_demo_user

# The built SPA, served by the server so there is one origin and one CSP.
COPY --from=client /build/dist ./static

USER app

EXPOSE 5000

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
  CMD curl -fsS http://127.0.0.1:5000/api/health >/dev/null || exit 1

CMD ["./protein-server"]
