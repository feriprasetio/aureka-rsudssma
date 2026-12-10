# Isolated staging session integration

Explicit loopback staging only. Enable existing AUREKA_ENABLE_STAGING_QUALITY_READS=1, configure an isolated test DATABASE_URL, HTTPS AUREKA_AUTH_ORIGIN and matching AUREKA_AUTH_PUBLISHABLE_KEY. Never configure the hospital production project or production accounts for this preview. Serve static WASM via a same-origin development reverse proxy routing /api/ to the loopback Rust API. No cross-origin access. On public builds the staging capability check is disabled unless the browser is on localhost or 127.0.0.1.

The Rust login bridge calls the active pinned username-auth Edge Function, including its upstream rate limiting, then verifies identity and the server-owned profile. This is a transitional dependency, not a full Rust port of the username lookup, recovery, confirmation or rate-limiter. Client receives access token only; no refresh token, localStorage, cookies, persisted data, or automatic refresh. Password field clears after submit. Logout clears UI state and requests upstream local-scope sign-out; already-issued JWTs may remain valid until expiry. Full rotation, recovery and session-lifetime controls still pending.

Three existing read routes are now connected to structured frontend tables, scoped to verified primary unit, with 20-row cursor pages. No real database integration verified; mock API/browser checks only. No mutation endpoint. Forced rotation cannot load data.

References: https://supabase.com/docs/guides/auth/sessions and https://supabase.com/docs/guides/functions/auth. No new service-role key, RLS changes or production writes.
