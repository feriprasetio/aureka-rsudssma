# Provider configuration preflight (read only)

Run `python3 audit/provider-config-preflight.py < sanitized.json`. Exit 1
means a required observation is absent or mismatched; exit 2 means invalid input.
Even an exit 0 is only configuration consistency, not release or connectivity
evidence. Use Cloudflare and Neon readbacks for the intended account and branch,
then record the actual approved same-release runtime tests independently.

Input sections: `pages` (production_branch, verified_production_artifact);
`worker` (approved_https_origin_verified, readiness_connection_verified,
provider_order, secret_names, hyperdrive_bindings); `hyperdrive_configs`
(alias to role, caching_disabled, validated_tls); `neon` (role to login,
connect, elevated). The unit test constructs a complete synthetic example.
Use aliases rather than actual provider IDs. Never include passwords, secret
values, connection strings, patient data or raw provider responses.

The six Hyperdrive checks are for the end of the cutover preparation. Before
approved data copy, keep operational service roles NOLOGIN and expect their
checks to report blocked. Do not borrow the owner binding to clear a check.
The NARA check observes only secret names and configured order, not provider
health, data-transfer approval or authority to enable external processing.
