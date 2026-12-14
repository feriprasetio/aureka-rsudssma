# Quality Intelligence read transport candidate

Issue #227. Base 2980ff6e459bd94d04c4b6cda23ab7cb7e408b44.

The candidate POST /api/v1/quality/read-bundle accepts only bounded JSON room_id, year, limit and optional after. It requires an opaque native application bearer and the exact backend origin; it rejects cookies, query parameters and client-supplied actor/role. The gate defaults to 0. A dedicated QUALITY_READ_HYPERDRIVE binding with aureka_native_quality_runtime and neondb is required, and read_bundle_opaque performs fresh session/room/permission checks and read-only transaction with forced RLS. The response is no-store. No direct GitHub origin or gateway forwarding is enabled in this batch.

Before activation: verify the actual managed Google application token issuer and identity tables, reconcile production materialization and restore, configure restricted binding with query caching disabled, test transport success and denial using isolated Workerd and approved data, verify cancellation/timeout behavior, add reviewed gateway/frontend transport and authorized user acceptance. Do not use owner credentials or CI fixture endpoints. No approval marker, release flag, external deployment or live data changes. Exact candidate CI pending.
