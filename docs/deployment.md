# Managed deployment

The repository builds one non-root OCI image for both the Rust app and frontend. The Render Blueprint uses a production instance and private managed PostgreSQL in Singapore. These resources have recurring costs. Confirm plans and the intended workspace with the owner before provisioning. Use the platform’s current [Docker deployment](https://render.com/docs/docker), [Blueprint specification](https://render.com/docs/blueprint-spec) and [custom domain instructions](https://render.com/docs/custom-domains).

1. Connect this source repository to Render and create a Blueprint from the root `render.yaml`. Keep the PostgreSQL connection internal to the hosted service.
2. Configure the application URL as `https://ghost.ilrksy.com`. Render injects the internal database URL as `DATABASE_URL`. The app applies embedded migrations at startup. Wait for `/readyz` to return 200.
3. Add the DNS record shown by Render to the Cloudflare zone for `ilrksy.com`. Complete domain verification and wait for TLS. A home tunnel is unnecessary. If proxying through Cloudflare, bypass caching on `/p/*`, `/api/*`, `/dashboard*` and `/report/*`.
4. To enable Google sign-in, set `GOOGLE_OAUTH_CLIENT_ID` and `GOOGLE_OAUTH_CLIENT_SECRET` and register `https://ghost.ilrksy.com/api/auth/google/callback` in Google Cloud. Then set `GOOGLE_GENERATIVE_AI_API_KEY` and `AI_DEFAULT_MODEL` only when the project has an authorized Gemini key and supported model. AI controls are enabled by that configuration. Perform one provider smoke test before advertising the feature.
5. Confirm public HTML, no-store and noindex on user pages, forced expiry and revocation, and abuse moderation. Add the marketing sitemap to Search Console after domain verification. Run backup and restore drills on the hosted DB.
6. Optionally run `ghostpage-worker` daily against the same PostgreSQL service. It prunes expired sessions and old usage counters. Expiration and revocation are enforced directly on reads.

Deploying updates from a tested commit rolls the app forward. Roll back to the previous working image if the new version fails and its database schema remains compatible. Preserve backups before destructive migrations. Keep provider keys, moderator tokens and DB connection strings in the provider’s secret store. The host deployment and DNS verification are separate from running this stack locally.
