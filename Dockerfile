FROM node:24-bookworm-slim AS frontend
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY vite.config.ts tsconfig.json ./
COPY resources/js resources/js
RUN npm run build

FROM rust:1.100-bookworm AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --locked --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /app/storage && chown 65532:65532 /app/storage
WORKDIR /app
COPY --from=backend /app/target/release/nabe-twitter /usr/local/bin/nabe-twitter
COPY --from=frontend /app/public/build public/build
COPY resources/views resources/views
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0
USER 65532:65532
CMD ["sh", "-c", "export SERVER_PORT=${PORT:-8080}; exec nabe-twitter"]
