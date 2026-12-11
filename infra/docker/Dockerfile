# Build from the repository root:
#   docker build -f infra/docker/Dockerfile -t sis .

FROM node:22-bookworm-slim AS web
WORKDIR /src/apps/web
COPY apps/web/package.json apps/web/package-lock.json ./
RUN npm ci
COPY apps/web ./
RUN npm run build

FROM rust:1-bookworm AS api
WORKDIR /src/apps/api
COPY apps/api ./
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=api /src/apps/api/target/release/sis-api /usr/local/bin/sis-api
COPY --from=web /src/apps/web/dist /app/dist
ENV STATIC_DIR=/app/dist
USER nobody
CMD ["sis-api"]
