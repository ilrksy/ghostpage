# Phase 1 threat model

## Boundaries

The browser is untrusted. Axum owns session checks, page validation, access decisions and rendering. Only the server reaches PostgreSQL and Gemini. PostgreSQL is the authority for publication lifecycle. The next permitted request after revocation reads the new state. Content served in earlier requests may be retained by recipients.

| Threat | Implemented in Phase 1 | Production operation |
|---|---|---|
| Stored XSS and executable uploads | Versioned schema, unknown-field rejection, enumerated blocks/themes, URL validation, escaping, public CSP, preview sandbox. | Keep media, embeds, custom code and scripts out of this release. |
| Phishing and impersonation | Plain text and HTTPS links, report link, audited moderator revocation. | Provide staffed review, edge abuse limits and accountable escalation. HTTPS destination validation does not establish trust. |
| Cross-tenant data exposure | All owner operations filter by session-derived workspace. The public query sees only the eligible published snapshot. | Keep PostgreSQL private. Add coverage when introducing multiple workspace memberships. |
| CSRF and session theft | Mutations require a custom header and check browser Origin. Sessions are random, hashed, rotated at login and use HttpOnly and SameSite cookies. Production uses Secure host-only cookies. | Terminate TLS on the managed platform. Protect logs, headers and database backups. |
| Brute force and denial of service | Bounded body, pool, database statements, request timeout, Argon2 worker concurrency and in-process rate limits. | Keep the instance count and limits in mind. Configure trusted upstream per-client/account limits before open signup. |
| Publishing races and caching | Row locking, draft revisions, immutable snapshots, statement-time expiration, owner/moderator revocation, no-store and search exclusion. | Exclude /p and /api from Cloudflare cache rules and verify headers on the public domain. |
| AI abuse and data exposure | Fixed provider host, secret kept server-side, bounded request and output, validated text fields, daily quota and provider failure refunds. | Apply provider budgets and retention terms. A process crash after quota reservation can hold one credit until the UTC date rolls over. |
| Moderation misuse | Off-by-default separate bearer role, constant-time comparison of token digests, bounded queue and audited decisions. | Use a random secret in a vault, restrict access to operators and rotate on staff changes. This phase uses a shared operator identity. |

## Launch assumptions

Email addresses entered with a password are unverified sign-in identifiers. Google sign-in validates a signed ID token, verified email, issuer, audience, expiry and nonce. One-time database state is bound to a browser cookie and PKCE protects the code exchange. Google users are identified by subject. Connecting Google to an existing account requires its active session. Phase 1 has no recovery email, multifactor authentication, public billing or private-page access gates. Treat the deployment as a limited beta until you can staff moderation, manage account recovery and test database restores. There is no background action that can bypass the public expiration query. The optional worker deletes expired sessions and old quota entries when invoked.
