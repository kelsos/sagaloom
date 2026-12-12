# Self-hosted Sagaloom: the Rust API server plus the built web UI.
#   docker build -t sagaloom .
#   docker run -p 4321:4321 -v sagaloom-data:/data -e OLLAMA_HOST=http://host.docker.internal:11434 sagaloom

# ---- web UI ----
FROM node:24.22.1-slim@sha256:be8204d4bd327363357f532187b752ff62759c31bedf98e9e18fc08c9cbd605c AS web
WORKDIR /src
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml .node-version ./
RUN pnpm install --frozen-lockfile
COPY index.html vite.config.ts tsconfig.json ./
COPY public ./public
COPY src ./src
COPY scripts/precompress.mjs ./scripts/
RUN pnpm build && node scripts/precompress.mjs dist && CI=true pnpm prune --prod --ignore-scripts

# ---- web UI, as shipped ----
# The UI ships as bundled JavaScript, which no scanner can read. This stage
# holds the built files beside the production packages they were bundled
# from, and nothing else, so the image's SBOM scans it and lists the
# frontend's npm packages without the build tools around them.
FROM scratch AS web-shipped
ARG BUILDKIT_SBOM_SCAN_STAGE=true
COPY --from=web /src/package.json /src/package.json
COPY --from=web /src/node_modules /src/node_modules
COPY --from=web /src/dist /src/dist

# ---- server ----
# A static binary (musl), so the runtime image needs no C library at all.
FROM rust:1.100.1-slim@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS server
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends cmake clang perl musl-tools && rm -rf /var/lib/apt/lists/*
RUN rustup target add "$(uname -m)-unknown-linux-musl"
# Builds that record their crates in the binary, so trivy, the SBOM and
# `cargo audit bin` can see what's inside a static executable.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install --locked cargo-auditable --version 0.7.8
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# The desktop crate is a workspace member; only its manifest and sources are
# needed for cargo to resolve the workspace. It is not compiled here.
COPY src-tauri/Cargo.toml src-tauri/build.rs ./src-tauri/
COPY src-tauri/src ./src-tauri/src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    target="$(uname -m)-unknown-linux-musl" \
    && cargo auditable build --release --locked -p sagaloom-server --target "$target" \
    && cp "target/$target/release/sagaloom-server" /usr/local/bin/sagaloom-server
# The data folder, made here: the runtime image has no shell to make it.
RUN mkdir -p /out/data

# ---- runtime ----
# Distroless static: CA certificates, time zones and a user list, and nothing
# else. No C library, shell, package manager or coreutils.
FROM gcr.io/distroless/static-debian13@sha256:4c2cd1dee442c9a99924a378c7c126fac8fef14771579ef567c3f2bdd7a5122a
# Standard labels. A release overwrites version, revision and created with
# the tag's; a local build can pass them: --build-arg VERSION=... and so on.
ARG VERSION=dev
ARG REVISION=unknown
ARG CREATED=unknown
LABEL org.opencontainers.image.title="Sagaloom" \
      org.opencontainers.image.description="A local, private AI writing studio for novels and picture books." \
      org.opencontainers.image.url="https://github.com/kelsos/sagaloom" \
      org.opencontainers.image.source="https://github.com/kelsos/sagaloom" \
      org.opencontainers.image.documentation="https://github.com/kelsos/sagaloom#readme" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.version="$VERSION" \
      org.opencontainers.image.revision="$REVISION" \
      org.opencontainers.image.created="$CREATED"
COPY --from=server --chown=10001:10001 /out/data /data
COPY --from=server /usr/local/bin/sagaloom-server /usr/local/bin/sagaloom-server
COPY --from=web-shipped /src/dist /app/web
ENV SAGALOOM_DATA=/data \
    SAGALOOM_WEB_DIR=/app/web \
    SAGALOOM_HOST=0.0.0.0 \
    PORT=4321
# The same user ID as before, so data volumes made by earlier images stay writable.
USER 10001:10001
VOLUME /data
EXPOSE 4321
CMD ["sagaloom-server"]
