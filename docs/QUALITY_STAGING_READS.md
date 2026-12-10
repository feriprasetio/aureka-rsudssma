# Authenticated quality read staging adapter

Two native Rust endpoints, only when AUREKA_ENABLE_STAGING_QUALITY_READS=1 and bind is loopback with explicit Auth origin and publishable key. Use an isolated staging project, not the production hospital. No service-role credentials, no raw patient or quality record response, no writes, no frontend token handling.

- GET /api/v1/staging/quality/profiles?room_id=30&year=2026&limit=50&after=<UUID>: caller JWT, active published indicator profile projection, exact unit and year filters, UUID keyset pagination and bounded result.
- GET /api/v1/staging/quality/month-counts?room_id=30&year=2026: existing source RPC `aureka_quality_room_month_counts` with caller JWT, re-filter aggregate output to verified primary room; upstream may include other authorized aggregate rooms, bounded by 64 KiB. Not a full optimized source query or all-unit permission model.

Source contracts: supabase/functions/aureka-inm-calculate/quality-result-dataset.ts, migrations 20261130081840 and 20261130084729 (read only). Caller identity/profile verified on every request; forced rotation, missing room, cross-unit requests and supervisory role denied. Source RLS remains authoritative, no service-role bypass. Synthetic mock HTTP tests verify filters, cursor, denial and output projection. Live RLS validation, staging project configuration, full assignment-scope parity, authorization auditing, operational frontend and production deployment remain pending.

References: https://supabase.com/docs/guides/api and https://supabase.com/docs/guides/api/using-custom-schemas

Additional endpoint: GET /api/v1/staging/quality/reporting-status?room_id=30&year=2026. Same primary-unit gate and caller token; returns validated monthly count and latest report/period projection, no raw records. Mock-only until isolated staging/RLS verification.
