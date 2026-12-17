# ==============================================================================
# YMTV - Multi-stage Dockerfile for linux/amd64
# ==============================================================================

FROM node:20-alpine AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package*.json ./
RUN npm ci || npm install
COPY frontend/ ./
RUN npm run build

FROM rust:alpine AS backend-builder
RUN apk add --no-cache build-base musl-dev
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
COPY backend/Cargo.toml ./backend/
COPY backend/src/ ./backend/src/
COPY backend/migrations/ ./backend/migrations/
COPY backend/seed/ ./backend/seed/
COPY backend/tests/ ./backend/tests/
RUN cargo build --release --bin ymtv-server

FROM alpine:3.20
RUN apk add --no-cache ca-certificates tzdata curl ffmpeg libwebp-tools
ENV TZ=Asia/Shanghai

WORKDIR /app

COPY --from=backend-builder /app/target/release/ymtv-server /app/ymtv-server
COPY --from=frontend-builder /app/frontend/dist /app/frontend/dist
COPY config.example.yaml /app/config.example.yaml

RUN mkdir -p /app/data

ENV LISTEN_ADDR=0.0.0.0:8192 \
    DATA_DIR=/app/data \
    CONFIG_PATH=/app/config.yaml \
    FRONTEND_DIST=/app/frontend/dist
EXPOSE 8192

VOLUME ["/app/data"]

HEALTHCHECK --interval=30s --timeout=5s --retries=3 --start-period=10s \
  CMD curl -fsS http://127.0.0.1:8192/api/health || exit 1

CMD ["/app/ymtv-server"]
