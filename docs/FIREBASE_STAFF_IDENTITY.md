# Firebase staff identity bridge

The endpoint is disabled by default. It resolves an authenticated Firebase
identity to an existing AUREKA staff profile. It cannot grant roles or replace the existing login. Optional session
issuance is separately gated and does not connect the workspace UI by itself. Do not expose this route
on a public frontend origin.

Before activation, confirm that the staff Worker origin is still isolated and
protected by Cloudflare Access; leave GitHub Pages public without credentials.
Use the AUREKA Firebase project's Web API key through the Worker secret
binding, restricted to the required Google identity API as applicable. No
service-account private key or Firebase admin key is needed. The route fails
closed if the rate-limiter or the staff Hyperdrive binding is missing.

Bind `FIREBASE_AUTH_HYPERDRIVE` to the non-owner
`aureka_managed_auth_runtime` role over TLS, with query caching disabled. Apply
and verify the existing managed identity-link and policy migrations using
reviewed schema evidence. Only an authorized operator may record a verified
Firebase issuer and UID against an existing, approved staff profile. A
matching email by itself does not authorize a link or determine a role.

Required acceptance: verify that an approved staff identity resolves, that an
unmapped or disabled identity is denied, that cross-origin requests cannot
read staff information, and that the application consistently enforces the
role and unit on workspace routes. Verify logout and revocation before calling
staff login operational. Keep the production release guard intact.

## Optional browser session
Apply `db/neon/firebase_workspace_sessions_candidate.sql` only after the
identity-link and managed resolver migrations. Keep
`AUREKA_FIREBASE_WORKSPACE_SESSIONS_ENABLED=0` until the private staff UI,
the workspace API consumers and the production acceptance checks are ready.
The database retains only the session digest, provider subject and expiry.
Browser session lifetime is capped at ten minutes and by the remaining
Firebase ID-token lifetime. Logout revokes the stored session; staff mapping,
role and unit are rechecked on each session lookup. Provider-side account
changes without corresponding app revocation may not take effect until
the bounded app session expires. Set an operator-owned expired-session
retention procedure before onboarding regular staff.

After schema application, run
`db/verification/firebase_workspace_sessions_catalog.sql` using the reviewing
administrator account. This read-only check does not replace browser login,
cross-unit denial, role change, logout, replay, or recovery acceptance.


## Private Email/Password entry
The isolated Worker provides the candidate staff sign-in page at
`/staff-login`. A same-origin POST exchanges the password with the Firebase
project and checks the provider identity before issuing the app cookie.
The browser does not store a password, provider token or refresh token.
Page reload checks the app cookie once; logout revokes it. No new accounts
are automatically provisioned and GitHub Pages never receives credentials.

`AUREKA_FIREBASE_PASSWORD_PORTAL_ENABLED` defaults to zero and also requires
both existing Firebase auth/session flags. Keep it disabled until the Worker
release, real account mapping and authorization tests pass. The candidate
does not yet open business modules, renew provider sessions, or implement
account recovery. Run `node --test audit/staff-password-portal.test.mjs`
to verify browser event wiring without any account or token.

## Public entry and unavailable state
GitHub Pages links to the fixed staff Worker origin at /staff-login without collecting credentials. The Worker serves the static staff entry only on the approved origin, behind existing Access controls, even if the Firebase flags are off. A same-origin /staff-login/status check keeps the password form hidden until all three flags are on. This status checks feature flags, not actual account mappings or business-module readiness. All identity/session endpoints retain their original authorization gates. An empty identity-link table must be resolved by an authorized operator before enabling login. Do not grant anonymous access, remove Access policies, or auto-link by email.

## Opt-in self-service registration
The registration endpoint uses the fixed Firebase signUp endpoint, the existing same-origin request and IP rate limit, and requests email verification. It never inserts a staff profile, role, identity link or app session. Enable the separate registration flag only after Firebase signup quota, abuse controls and an approved onboarding procedure are verified. The existing Cloudflare Access boundary remains; publicly reachable onboarding requires a separately reviewed narrow entry policy, not removal of staff access controls. If verification delivery fails after account creation, use the existing verification action rather than creating duplicate accounts.

## Super Admin release candidate

For a reviewed private Super Admin release, supply
`AUREKA_FIREBASE_ADMIN_ONLY=1` with the three existing Firebase flags on the
Access-protected Worker. Review the effective deployment settings together
with the exact executable artifacts. Preserve the existing scoped Access
policy, rate limiter, Firebase secret and restricted Hyperdrive binding, and
keep preview URLs disabled. The tracked Wrangler defaults are disabled.

The Worker requires the existing Neon `ADMIN` role at session issuance,
session readback and direct navigation to `/staff-workspace`. The workspace
is an authenticated landing page. Operational modules need their own
session integration and authorization evidence before activation. Validate
direct navigation without a session, a linked non-admin denial, admin
refresh and logout, and immediate rejection of the revoked session on the
same origin. Keep the exact release procedure in
[Production release evidence](PRODUCTION_RELEASE_EVIDENCE.md).

## Direct staff entry and visible registration control
The hosted landing header links directly to the existing Access-protected `/staff-login` rather than requiring a second click on a public credential-free interstitial. Local synthetic native-login tests retain their same-origin route. The protected form displays disabled credential controls until the availability check succeeds, and the registration action remains visible but disabled unless its separate opt-in flag is active. No credentials are accepted from GitHub Pages, and this UI change does not enable registration, authentication or production release.

## GitHub Pages landing + dedicated Worker portal (supersedes direct recovery link)
Cloudflare Pages is deferred. Public landing remains `https://feriprasetio.github.io/aureka-rsudssma/` and never receives credentials. The proposed dedicated portal origin is `https://aureka-rsudssma-staff.feri-prasetio.workers.dev`; the account's existing Worker recovery hostname stays Access-protected. The new portal is not currently deployed.

The gateway at `crates/aureka-worker/portal/worker.mjs` has one service binding, `AUREKA_API` to the existing Rust backend. It has no database or Firebase secret of its own. The exact gateway source and disabled-default configuration are included as `portal/` entries in the reviewed `worker.tar`. Deploy the Rust entrypoint and gateway entrypoint separately from the approved archive, not by rebuilding. The gateway denies all business APIs, legacy APIs, unknown routes, preview hosts, foreign origins and bearer-token session exchange. It rejects Hello World and unsafe redirects; only a fixed same-origin workspace-to-login redirect is allowed.

Keep both public-portal flags disabled until the existing production guard and review requirements are satisfied. The backend also requires ADMIN-only, verified provider identity, linked active profile, restricted Hyperdrive and existing Firebase password/session flags. Validate real edge client-IP and rate limiting across the service binding, fail-closed responses, session cookie, logout/replay, and non-admin denial. Enable registration only after its separate abuse and onboarding review; it never provisions a staff role automatically. Do not remove or weaken the recovery Access policy.

The GitHub Pages build's separate owner variable `AUREKA_PUBLIC_STAFF_PORTAL_AVAILABLE=1` may advertise the fixed new Worker link only after the portal is deployed and real sign-in has been verified. Until then the landing presents an honest unavailable message instead of a recovery or missing-host redirect. PR previews never activate that link. The current workspace is an admin landing, not a completed operational module. Cloudflare Pages service proxy and its route contract remain unchanged.

The automatic release-candidate packaging now defaults to the dedicated Worker origin, with an empty Neon Auth URL. The exact static GitHub Pages candidate is built in isolation with the fixed link enabled, converted to the project-scoped static CSP, and archived with its `.nojekyll` marker as `pages.tar` (the existing frontend digest field is retained). Both Worker entrypoints are in `worker.tar`. This package is explicitly not authorized or published. The separate automatic public preview stays link-disabled until reviewed activation. A production cutover must publish the exact approved bytes, not rebuild a different public preview after the release check.
