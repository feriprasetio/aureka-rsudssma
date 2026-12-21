# Supabase managed login: gated candidate

The original AUREKA login reference is components/HomeClient.tsx (read only).
The new candidate preserves its username/email, password, visibility toggle,
and primary action while replacing the provider exchange with a dedicated
Supabase password bridge. No Supabase access or refresh token leaves the
Worker. Existing opaque session issuance, active readback, RLS and revocation
are retained. The existing five-minute lifetime is unchanged; Supabase
automatic refresh is not implemented in this slice.

Build opt-in: AUREKA_AUTH_PROVIDER=supabase with the canonical approved
AUREKA_API_ORIGIN. Default builds and deployed flags remain unchanged. The Supabase candidate defaults to email-only. Build with `AUREKA_SUPABASE_USERNAME_ENABLED=1` only after the matching Worker flag and reviewed alias mapping are active. The browser allows 45 seconds for the bounded provider requests and database connection; this is a client deadline, not a relaxation of backend limits.
Before enabling AUREKA_SUPABASE_MANAGED_LOGIN_ENABLED=1, verify the fixed
Supabase project's identity, operator-reviewed issuer/subject mapping, exact
managed Hyperdrive TLS and restricted runtime role, session schema, alias
migration/flag, real-account login and dashboard access, rate limiting,
revocation and exact artifact release gates. Do not use an owner database
connection, relax TLS or auto-link by email. Never disable the existing
recovery provider before acceptance.

Remaining parity gates: full unit registration (name, unit, username,
email, password and approved profile), verification resend and confirmation,
username/email recovery, first-login password change, MFA/step-up, session
renewal and browser comparison. These are not presented as working actions
in this opt-in candidate. No production change or release approval implied.

## Exact build candidates

The GitHub Pages workflow packages isolated, SHA-marked `aureka-supabase-github-pages-candidate` and `aureka-supabase-cloudflare-pages-candidate` artifacts on PR and main. Neither is automatically published. The normal Neon recovery release is rebuilt from a clean distribution afterwards; reject Cloudflare-only `_worker.js` and `_routes.json` in the GitHub release. The root candidate includes the service proxy, but live service bindings and real-account acceptance remain separate deployment gates.

## Hyperdrive transport correction

Cloudflare's internal Worker-to-Hyperdrive binding socket does not support inbound PostgreSQL TLS negotiation (Cloudflare engineering: https://github.com/cloudflare/developer-platform/issues/59). Use `binding.connect()` and `tokio_postgres::NoTls` with SSL mode disabled **only for the binding-local hop**. Hyperdrive-to-Neon must retain TLS `require` or stronger, cache disabled, and its restricted runtime role. No direct-origin socket or weaker origin TLS retry is allowed. Verify the exact Worker version, `/readyz`, managed session readback, real-account login, and revocation before activation; a build or mocked test is not production acceptance.

## Staff session continuity on a browser layout change

A viewport change keeps the current session and route. Some mobile browsers also reload the page when desktop mode changes. On supported browsers the Supabase staff panel hands the already verified application session to a memory-only service worker at page exit. The worker has no fetch handler and never writes storage. The next document can request that handoff once with the same Navigation API history entry key for up to 20 seconds. The app checks the original remaining lifetime and asks the existing managed active endpoint to verify identity before mounting private content. A transient connection or server failure during this readback allows one additional GET. A denial never grants access. The staff application does not retain passwords, provider tokens or application sessions on disk.

The server still limits the session to five minutes. About a minute before the local deadline the workspace offers “Lanjutkan sesi” for reauthentication with the same account. Verification and replacement must succeed before the old session expires. Explicit logout clears the active session. A manual status check interrupted by a transport error does not renew or remove the existing session. Unsupported browsers, suspended workers, slow reloads, new tabs, expired sessions and unverified readbacks can require login again. Reload does not restore unsaved worksheet data.

Synthetic checks in audit/browser-github-production.mjs cover viewport changes, reload, tab isolation, temporary failures, expiry, manual sign-out, renewal and denial. The tests use a mock gateway. They do not establish real-account acceptance or authorize clinical activation.
