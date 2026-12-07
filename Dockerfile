FROM node:24-bookworm-slim AS frontend
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY vite.config.ts tsconfig.json ./
COPY resources/js resources/js
RUN npm run build

FROM rust:1.99-bookworm AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --locked --release && mkdir storage

FROM gcr.io/distroless/cc-debian12:debug-nonroot
WORKDIR /app
COPY --from=backend --chown=65532:65532 /app/storage storage
COPY --from=backend /app/target/release/nabe-twitter /usr/local/bin/nabe-twitter
COPY --from=frontend /app/public/build public/build
COPY resources/views resources/views
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0
USER 65532:65532
ENTRYPOINT []
CMD ["/busybox/sh", "-c", "export SERVER_PORT=${PORT:-8080}; exec nabe-twitter"]
