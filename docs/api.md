# HTTP API

The machine-readable contract is in [openapi.json](openapi.json). Regenerate the frontend API types with `npm --prefix web run api:types`.

Browser mutations require the `X-GhostPage: 1` header, same origin and JSON when a body is present. Sign-in uses a host-only session cookie with a seven-day lifetime. Application errors use `{code,message,request_id}`.

| Method and route | Authentication | Request or behavior |
|---|---|---|
| POST /api/register, /api/login | None | `{email,password}`; sets a session. |
| POST /api/auth/google/start | Session for linking | `{resumeEditor?,connect?}`; returns the Google authorization URL and sets a browser binding cookie. |
| GET /api/auth/google/callback | Google response | Verifies the one-time attempt, exchanges the code and redirects to the app. |
| POST /api/logout, GET /api/me | Session | Invalidates the current session or returns account and workspace. |
| GET /api/config | None | Whether Google sign-in and AI are configured. |
| GET /api/pages | Session | Up to 50 pages from the account workspace, most recent first. |
| POST /api/pages | Session | Versioned `Page` object, creates draft. |
| GET /api/pages/{id} | Session | Fetch a draft and the current publication state. |
| PATCH /api/pages/{id} | Session | `{draft,revision}`; stale revision returns 409. |
| POST /api/pages/{id}/publish | Session | `{revision,minutes}`; 5–1440 minutes. Creates an immutable snapshot, increments revision and returns the page. |
| POST /api/pages/{id}/revoke | Session | Permanently ends the published link. Repeating revoke returns the revoked state. |
| POST /api/preview | None | Validate a `Page` and render preview HTML for a sandboxed iframe. |
| POST /api/ai/generate | Session | `{prompt}`; returns a structured draft for explicit review and publishing. |
| GET /p/{slug} | Link | Render live published HTML. A draft slug returns 404. Expired and revoked links return 410. |
| POST /api/abuse/report | None | `{slug, category, detail}`; categories are `phishing`, `harassment` and `other`. |
| GET /api/admin/reports | Moderator bearer token | Lists up to 100 open reports. |
| POST /api/admin/reports/{id} | Moderator bearer token | `{action:"revoke"}` or `{action:"dismiss"}`. |
| GET /healthz, /readyz | None | Process liveness and PostgreSQL readiness respectively. |

A `Page` has `schemaVersion:1`, `title`, `description`, `theme` (midnight, paper or violet) and up to 24 `sections`. A heading or paragraph carries `{type,text}`. A button carries `{type:"button",label,url}` with a validated HTTPS URL. Browser preview and public pages use the same Rust renderer.
