# Cloudflare edge foundation — development only

This batch preserves the existing native Axum/SQLx, Leptos and tested engine/contract crates unchanged. The target repository does not contain Next.js, package.json, source security/design instructions, or the legacy SQL migrations; those remain in the read-only pinned source repository. Existing workspace is deliberately kept locked; the Worker is an isolated nested workspace until its dependency lock and WASM build can be verified.

Implemented: Rust Worker health/readiness routes, request-local Hyperdrive socket, transaction-local anonymous claims, non-bypass role check, no-store redacted replies, and default-deny routing. SQL preflight is read-only and is not a complete migration. Readiness is not proof of per-table RLS.

The SDK's supported Socket StartTls + PassthroughTls avoids OpenSSL/ring and preserves transport encryption; do not force NoTls without confirming binding behavior. Disable Hyperdrive query caching for all authenticated database access. Use a dedicated restricted, non-owner, NOBYPASSRLS runtime login and enforce server-derived identity on each request. For sensitive tables verify FORCE RLS and all policy/function/view/grant semantics; never translate policies by blanket string replacement.

The requested Neon branch is production. Do not apply migrations or connect tests to it. Hyperdrive ID is a placeholder. R2 must be enabled, and Pages configured separately. No secrets or data are included. No deploy is enabled.

Remaining: commit the Worker Cargo.lock after resolution, verify the dependency graph and WASM size, port auth/session revocation and identity policies, review all source migrations, implement per-module authorized operations and NARA skills, migrate storage, and integrate the legacy Next.js client in its actual repository only after parity tests. No business routes are enabled in this batch.

Build from the target repo:

    cargo test --locked --workspace
    cd crates/aureka-worker
    cargo generate-lockfile
    cargo check --target wasm32-unknown-unknown --locked
    worker-build --release
    find build -name '*.wasm' -type f

Use synthetic data and run the source Next.js verification gates before any cutover.
