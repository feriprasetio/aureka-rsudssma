# Worker access-token verification (synthetic only)

Scope: synthetic continuation of the pinned Rust Auth harness and Supabase session claim shape. Pinned source: 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311. Base: 8b9e1282ac279f2ac31c2d72c9e3dea83ff4100a.

There is one explicit HS256 fixture verifier. Its constructor accepts only a reserved `.invalid` HTTPS issuer and a supplied 32–128 byte key, approved audience/key ID, and maximum lifetime. The algorithm is fixed and no headers, URLs, keys or per-request hints can change it. It verifies the original bytes using RustCrypto HMAC before decoding identity claims, enforces bounded compact syntax, strict known headers, expected audience and issuer, authenticated non-anonymous claims, canonical UUID subject/session ID, issuance/expiry/not-before, and a trusted server clock. The only resulting proof fields are subject/session ID; database role and unit scope remain authoritative.

The Worker database verifier now requires the opaque proof, not request strings. Session expiry/revocation and role/room checks remain separate database-side controls, and a future handler must use a newly verified proof and evaluate database grants in the same transaction as business access.

This is not the choice of a production algorithm, issuer, JWKS, key material, signing service, login, or token refresh path. It does not authorize provisioning or the import of Supabase secrets. A deployment needs a separate approved institution-managed issuer/JWKS or identity contract and production verifier with exact issuer/audience/rotation and revocation checks. No HTTP endpoint or provider is configured; no fallback or default production verifier exists.

CI uses invented keys/claims only, scoped native tests and locked WASM checks. Five already-resolved dependency versions are reused directly; the existing edge lock digest is updated for the direct-link entries without adding packages or bumping locked versions.

Reference: [JWT Claims Reference](https://supabase.com/docs/guides/auth/jwt-fields), [User Sessions](https://supabase.com/docs/guides/auth/sessions), [RustCrypto HMAC](https://github.com/RustCrypto/MACs/tree/master/hmac).
