# December 15, 2026 — Phase 1 verification

Passed release compilation, cargo fmt, Clippy with warnings denied, Rust workspace tests, frontend type checking/build, generated OpenAPI types check, npm audit and real PostgreSQL integration. Playwright passed publication, reporting and revocation across separate Chrome sessions, plus the 390 px responsive layout check.

The API integration covers session rotation and independent device sessions, tenant isolation, mutation origin checks, unsafe URL rejection, preview escaping, immutable snapshots, two simultaneous edits, concurrent publishing quota, forced PostgreSQL expiration, owner and moderator revocation, abuse reporting and cache/index headers. Gemini parser tests and the disabled state passed. The live Gemini API requires a configured key and model and was not called.

## Public page load

Loopback client and native optimized Rust server on a shared Intel Core i3-4160 host with four logical CPUs, PostgreSQL 17 in Docker, default 12-connection pool, Node 26 load generator, warmed HTTP connections. The host was also running unrelated services and preparing the Docker build.

| Requests | Concurrency | Errors | Requests/sec | p50 | p95 | p99 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 100 | 0 | 739 | 128.16 ms | 212.72 ms | 233.34 ms |

The measured p95 exceeded the 100 ms target. Peak sampled Rust process RSS was 97,204 kB. Server CPU time increased by about 0.48 seconds over the registration, warm-up and timed requests combined. PostgreSQL showed 12 open application connections immediately after the run. This snapshot reports configured pool occupancy, without a continuous measurement of time spent waiting for a connection.

## Local container

The Compose deployment runs the verified release binaries and Vite output in the non-root Debian runtime image. Readiness returned HTTP 200 with UID 10001, and only the app was published on loopback. The app database has no host port. The independent Docker build from a fresh image reached Cargo registry resolution and stalled in this environment. The working local image was assembled from the release artifacts built and tested on the host.

## Light theme and Google sign-in update

The local Compose app was updated on the existing PostgreSQL volume. Both migrations succeeded and readiness returned HTTP 200. The React production build, generated OpenAPI type check, npm audit, Rust release build, Clippy and workspace tests passed. PostgreSQL integration, the Google account lifecycle test and all three Chrome tests passed. The OAuth authorization test intercepted Google's page instead of transmitting the test client details. The live callback needs a real registered Google OAuth client and was not exercised end to end.
