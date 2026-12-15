FROM node:22-bookworm-slim AS frontend
WORKDIR /build
COPY web/package*.json ./
RUN npm ci
COPY web/ ./
COPY docs/openapi.json /docs/openapi.json
RUN npm run build

FROM rust:1.98-bookworm AS rust-build
WORKDIR /build
COPY Cargo.* ./
COPY crates/ crates/
COPY apps/ apps/
COPY migrations/ migrations/
RUN cargo build --locked --release --workspace

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 ghostpage && useradd --uid 10001 --gid 10001 --no-create-home ghostpage
WORKDIR /opt/ghostpage
COPY --from=frontend /build/dist ./web/dist
COPY --from=rust-build /build/target/release/ghostpage-api /usr/local/bin/
COPY --from=rust-build /build/target/release/ghostpage-worker /usr/local/bin/
USER 10001:10001
ENV PORT=18770 WEB_DIR=/opt/ghostpage/web/dist
EXPOSE 18770
CMD ["ghostpage-api"]
