# Direct Supabase sign-in (owner-requested GitHub Pages development)

The account holder explicitly requested direct Supabase authentication, without Cloudflare activation. Publish a distinct, narrowly scoped HTML entry using the project's active publishable key, fixed project Auth origin and server-verified user readback. The existing landing and inert visual review remain credential-free. The direct page accepts existing email/password, does not register, reset passwords, assign roles or issue AUREKA staff sessions. No provider secret, patient data, refresh token persistence, or browser storage of access tokens. Local access token lifetime bounded to ten minutes; provider JWT expiry is independent, and logout revocation is not a guarantee of instant JWT invalidation.

GitHub Pages project paths share an origin. This provider-only development sign-in refuses framing and a controlling service worker but cannot make other same-origin projects a separate security boundary. Do not connect protected data or operational ADMIN rights to this page without a dedicated trusted application origin and server-side authorization. Existing Worker gates, Neon RLS, exact production release evidence and all clinical data boundaries stay unchanged.

Browser tests intercept Auth requests with synthetic responses (invalid password, verified user, logout), never real credentials. Real acceptance by account owner remains required after deployment.


Reconciliation with PR #188: preserve the primary Arctic visual-review entry and its normal-state UI. The provider-only candidate is linked separately from the unavailable staff portal panel; it must not be treated as an operational staff login. Keep this PR in draft until the owner reviews the candidate and the dedicated trusted-origin architecture is validated. CI must run again on the reconciled commit. No production release approval is implied.
