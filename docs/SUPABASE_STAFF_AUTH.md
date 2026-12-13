# Supabase staff authentication candidate

Project ref: cgiznqvgrwpgmxqrmlga. Supabase is the identity provider only.
Neon remains the authoritative staff profile, role, unit and clinical data store.
The existing AUREKA same-origin staff form is reused; Firebase remains available
for non-auth mobile services. No secret/service-role key is required.

## Release steps (not executed by this commit)
1. Review Supabase Auth email/password settings, email confirmation, allowed
   redirect URLs, SMTP delivery, CAPTCHA/abuse controls, registration and MFA.
   Use the fixed approved portal origin only; do not add wildcard redirects.
2. Verify the Neon managed identity role, RLS and current session schema.
   Apply the reviewed supabase_staff_sessions_candidate.sql after its Firebase
   session-table prerequisite. Check any constraints on external_identity_links
   and its FK. Do not use a database owner connection for runtime.
3. Provision an existing authorized staff member's Supabase account through
   approved invitation/enrollment, confirm email ownership, then privately map
   exact issuer https://cgiznqvgrwpgmxqrmlga.supabase.co/auth/v1 and Supabase UUID
   to the existing Neon staff user ID. Never link by email alone or create an
   ADMIN role from registration. Do not commit identity links.
4. Configure the Worker binding AUREKA_SUPABASE_PUBLISHABLE_KEY with the
   project publishable key (not a secret/service-role key), and select
   AUREKA_STAFF_AUTH_PROVIDER=supabase. The existing FIREBASE_AUTH_HYPERDRIVE
   binding, rate limiter, cookie store and flag/route names are retained as
   compatibility contracts; they do not invoke Firebase in Supabase mode.
   Keep the current Access recovery boundary, public gateway allowlist and
   deployment guard. Tracked defaults remain disabled; registration remains
   separately gated. No Firebase bearer exchange is accepted in Supabase mode.
5. Run locked WASM build/check, rustfmt, portal tests, migration verification,
   exact artifact CI and production release review. Before allowing public
   Super Admin login, implement and test MFA/step-up if required by policy;
   the password-only candidate does not implement the MFA challenge.
6. Real account acceptance: confirmed and linked user succeeds; invalid
   password, unconfirmed, unmapped, inactive and wrong-role accounts fail.
   Validate same-origin CSRF, rate limiting, expiry, cookie refresh readback,
   logout/replay, provider cutover and recovery, and session-level revocation.
   Provider account changes may lag until the bounded app session expires;
   urgent revocation requires disabling the Neon link and revoking app sessions.
   Cookie session lasts at most ten minutes; automatic refresh, password
   recovery, Android and operational module integration are not implemented.
7. Only after exact release approval publish the reviewed Worker/gateway
   artifacts and enable the landing link. Do not enable public data access
   or bypass release guards.

The provider response is validated against the fixed project's /auth/v1/user
endpoint; the user ID, issuer, expiry, authenticated role and confirmed email
must match. Provider tokens are not returned to the browser. Registration and
email resend never provision Neon roles or a workspace session.

References:
- https://supabase.com/docs/reference/javascript/auth-signinwithpassword
- https://supabase.com/docs/reference/javascript/auth-getuser
- https://supabase.com/docs/guides/auth/jwts
- docs/PRODUCTION_RELEASE_EVIDENCE.md

## Login form follow-up

Preserve the single-card Arctic sign-in layout, primary login action, password visibility, and Indonesian labels. Supabase resend uses only the email address; Firebase compatibility resend still requires its existing password exchange. A disabled/unconfigured portal offers retry without credential transmission. Availability requires the selected provider key to exist, but is not proof of account mapping or database readiness. The public return link targets the canonical Pages site. Username resolution, password recovery, and full unit onboarding remain separate reviewed work; no unsupported actions are presented as working.

## Source-derived compact entry and gated recovery (follow-up)

Reference: source main d25b6a335add22456e0f4bfc931d59f083d61952, `components/HomeClient.tsx`, `app/public-landing-auth-redesign.css`, and approved logo and Plus Jakarta Sans assets. Preserve 420px shell, branding, internal password toggle, mobile-safe spacing and return link. The isolated Worker uses default Alkadrie palette/system dark preference; it does not share browser-local preferences across origins. The logo is loaded only from the canonical public Pages asset with no referrer. The reviewed bundled font is reused; check Worker size and visual comparison in CI before promotion.

Recovery candidate requires the independent `AUREKA_SUPABASE_RECOVERY_ENABLED=1` flag, default 0. Review and set the Supabase recovery email template to a fixed approved portal link, e.g. `https://aureka-rsudssma-staff.feri-prasetio.workers.dev/staff-login#type=recovery&token_hash={{ .TokenHash }}`. The fragment is stripped immediately, token hash is held only in memory, and server verifies it via the fixed provider before updating password for a mapped active staff identity. No provider token is sent to the browser; no new session is issued. This is a candidate: review email scanners, recovery template/SMTP, abuse limits, MFA, and cross-device app-session revocation before enabling. Other existing app sessions expire within their existing bound (10 minutes); do not claim immediate global revocation. Username resolver and full unit onboarding (name/username/unit selection with approved linkage) remain separate security-reviewed work. No unsupported form actions masquerade as functioning; email-only sign-in remains available after approved activation.

## Username candidate and CI repair

The former 39-workflow run reported 35 passes and four failures, all stopped by the same rustfmt difference (see run 49077365843). Exact format correction applied. Browser event tests are now part of required edge CI. Staff JSON parser permits missing transport Content-Length while preserving stream limit, content type and encoding checks. Username login uses the separate, disabled-by-default alias migration with exact transaction-local lookup and the existing IP limiter. Provision a username only after independently confirming the Supabase account's verified email and exact subject and the approved existing Neon link. Worker checks returned Supabase subject against the alias before existing role/session checks; aliases cannot assign roles. No email is returned to browser. Review alias enumeration/timing, grants and lifecycle before activation; keep flag off pending review. Live schema check found the old Firebase-only session issuer constraint; existing session migration is still necessary. Full unit registration workflow and production proof remain pending.

## Owner-directed GitHub Pages frontend phase

Use the published GitHub Pages project for the staff portal logo and return link (including the gateway's fail-closed page), not the empty final Cloudflare Pages project. Keep the portal CSP restricted to the exact reviewed logo asset. The static review remains credential-free and uses its local asset. At the approved final frontend cutover, update the template, CSP, gateway fallback and visual-review asset rewrite together; verify both return navigation and logo in the browser. No authentication flags, runtime role, database, or release approval are changed by this correction.
