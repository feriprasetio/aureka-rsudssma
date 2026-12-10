# AUREKA Rust security policy

Adapted from source SECURITY.md at candidate commit `d25b6a335add22456e0f4bfc931d59f083d61952` (blob `9ef70b61fe511699f8b155a7f0abded255b1d2c2`). Code in main may be an incomplete migration snapshot; branch membership is not approval of a production release.

## Reporting and response
Use private vulnerability reporting if enabled or an established private channel with the repository owner. Report synthetic reproduction, affected commit, impact, and mitigation; do not post real records, signatures, credentials or detailed private security findings in public issues, PRs, logs or artifacts. Never probe production destructively. Contain suspected exposure promptly, rotate compromised credentials, preserve restricted evidence, assess impact and obligations, remediate and verify. Target acknowledgement within two working days.

## Release controls
- Least privilege, owner MFA, short-lived credentials, backup/restore and rollback rehearsal.
- Worker validates sessions and RBAC; Neon enforces transaction-local context and RLS with non-owner, non-superuser, non-BYPASSRLS runtime roles. Deny by default, verify negative role/unit and cross-tenant tests. Do not disable RLS or broaden grants to silence failing tests.
- Keep keys only in approved secret storage; no production connection strings or project identifiers in public audit artifacts. No service-role equivalent in frontend. R2 is private and requires authorized access; no unapproved public bindings.
- The internal calculator DTO is not a public feed. Only approved aggregate/public certificate or reporting contracts may be exposed. Enforce source publication and privacy rules; no raw patient-level data in public endpoints.
- Require locked dependency review, redacted secret/security scans, synthetic application and authorization tests, production approval boundaries, and no automatic deployment or unapproved production writes. No persistent staging environment; keep synthetic tests isolated and ephemeral, never run test fixtures against production.
