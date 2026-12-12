# Offline first managed ADMIN candidate

This is a candidate operator-only tool, not an HTTP endpoint or deployment. Do not run against production before approved schema reconciliation, verified provider issuer/audience/subject, tested restricted roles, backup and release controls.

Use a trusted operator machine. Supply direct TLS-verified connection settings using protected environment injection: AUREKA_OFFLINE_ADMIN_EXPECTED_HOST, AUREKA_OFFLINE_PROVIDER_DATABASE_URL (aureka_identity), AUREKA_OFFLINE_ADMIN_DATABASE_URL (neondb), AUREKA_MANAGED_ADMIN_EXPECTED_ISSUER (actual reviewed verified JWT issuer), AUREKA_MANAGED_ADMIN_VERIFIED_SUBJECT (actual reviewed verified JWT subject), AUREKA_MANAGED_ADMIN_EMAIL and AUREKA_MANAGED_ADMIN_NAME. Do not put credentials, JWTs, subject IDs or actual owner emails into repository, CI, chat or logs. The tool checks exact subject and verified email against the provider directory; operator must independently verify JWT issuer/audience and approve the subject, not infer from email. The production provider and application database must be on the same explicitly approved direct endpoint.

Dry run: cargo run --locked -p aureka-api --bin first_managed_admin

Execute only after the independent evidence passes: cargo run --locked -p aureka-api --bin first_managed_admin -- --execute-first-managed-admin

It requires an empty identity store, exactly one active ADMIN role, forced RLS, and verified provider account. It atomically creates one identity, profile and issuer/subject link; no native password hash and no provider-wide admin role. It cannot overwrite an account. It does not enable auth flags, grant runtime access, supply native sessions for managed logins or deploy. Negative verification, nonempty-store, concurrent bootstrap and rollback scenarios require disposable synthetic rehearsal before real use. Use existing first_admin instead for a native password identity; do not run both bootstraps.
