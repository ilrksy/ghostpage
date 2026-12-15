# GhostPage

Create. Share. Disappear.

GhostPage is a Rust-first service for publishing temporary websites. Use a template or start from scratch, preview the actual Rust-rendered page, save your draft in your workspace and publish a link for 5 minutes to 24 hours. Accounts and drafts sync through PostgreSQL. A published link always serves a snapshot of the last explicit publication.

## Run locally

Requirements are Docker with Compose or Rust 1.98, Node 22 and PostgreSQL 17.

```sh
cp .env.example .env
# Set POSTGRES_PASSWORD to a random URL-safe value, such as openssl rand -hex 24.
docker compose up --build
```

Open [http://localhost:18770](http://localhost:18770). Testing or production with an external PostgreSQL database can instead run `npm ci --prefix web`, `npm run build --prefix web`, then `cargo run --release -p ghostpage-api` with `DATABASE_URL` and `APP_URL` exported. Use the same local origin in the browser as `APP_URL`.

The template library provides built-in starter content. Registration auto-creates a workspace; no seeded users or moderator credentials are needed. The moderator role is enabled only when `GHOST_MODERATOR_TOKEN` is set, using a random token of at least 32 characters. Set the Gemini server key and model to enable AI draft generation.

## Google sign-in

Create a Web application client in [Google Cloud Auth Platform](https://console.cloud.google.com/auth/clients). Register the callback for the exact `APP_URL` you use and enter the OAuth client ID and secret in the server environment.

| Environment | Authorized redirect URI |
| --- | --- |
| Local preview on 127.0.0.1 | `http://127.0.0.1:18770/api/auth/google/callback` |
| Local preview on localhost | `http://localhost:18770/api/auth/google/callback` |
| Production | `https://ghost.ilrksy.com/api/auth/google/callback` |

Set `GOOGLE_OAUTH_CLIENT_ID` and `GOOGLE_OAUTH_CLIENT_SECRET` together. For the existing local Docker stack, use the same private environment file passed to Docker Compose. When the Google consent screen is in testing mode, add the Google account to its test users. The server requests `openid email` and validates Google's signed ID token. Password users can connect Google from **Account** after signing in. A matching email alone cannot link or take over an account.

See [Google's OpenID Connect setup](https://developers.google.com/identity/openid-connect/openid-connect) for the consent screen and web client configuration.

## Verification

```sh
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run build --prefix web
```

On a running stack backed by a disposable PostgreSQL database, set `GHOST_TEST_URL`, `GHOST_MODERATOR_TOKEN` and either `GHOST_TEST_DB_CONTAINER` (isolated Docker container) or `GHOST_TEST_PG_URL` (requires psql). Run `node tests/integration.mjs` for DB-backed API integration and `node tests/benchmark.mjs` for public renderer load. Tests create disposable users and the integration test forces a page expiration directly in PostgreSQL.

For browser verification, install Chromium with `cd web && npm exec -- playwright install chromium`, then run `npm run test:e2e` from `web` against the running stack. Alternatively, set `GHOST_CHROME_CHANNEL=chrome` to test with installed Chrome. Keep the browser base URL equal to `APP_URL`.

## Phase 1 boundaries

- Email/password sessions, a single-owner workspace, template/blank creation, block editing, local preview, explicit save with revision conflicts, publication, expiry, revocation and abuse moderation are available.
- Gemini provides optional text drafting. Phase 1 has a three-draft daily AI limit and refunds provider errors. The published page has no arbitrary HTML, scripts or forms.
- Pricing, payments, access gates, single-use links, uploads, generated QR codes, traffic analytics, other identity providers, email verification and password recovery belong to later work.
- Expiry and revocation stop future GhostPage responses. Copies and screenshots are outside GhostPage’s control.

[Architecture](docs/ADR-001.md) · [API](docs/api.md) · [OpenAPI](docs/openapi.json) · [Threat model](docs/threat-model.md) · [Deployment](docs/deployment.md) · [Verification](docs/verification.md)
