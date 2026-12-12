# Firebase staff identity bridge

The endpoint is disabled by default. It resolves an authenticated Firebase
identity to an existing AUREKA staff profile. It does not issue a workspace
session, grant roles, or replace the existing login. Do not expose this route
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
