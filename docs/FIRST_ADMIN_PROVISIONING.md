# First Super Admin bootstrap (offline, owner-operated)

The native database identity store starts empty. The application role for Super Admin is `ADMIN`, not `SUPERADMIN`. This tool is not an HTTP route and cannot create a second account. It does not enable any Worker, change runtime grants, import patient data, or grant global database scope.

## Preconditions

Review the exact deployed branch and release evidence. Run the native-auth catalog preflight, confirm forced RLS, approved runtime policies and dedicated AUTH_HYPERDRIVE (query caching disabled), edge/IP rate limits, backup/rollback and exact-commit browser/Worker tests. Do not enable the authentication flag before positive and negative production-role tests pass. The database owner credential is offline only; never bind it to a Worker.

On a trusted operator computer, set AUREKA_OFFLINE_ADMIN_DATABASE_URL via a local password manager or secret injection, AUREKA_OFFLINE_ADMIN_EXPECTED_HOST to the separately checked Neon endpoint hostname, and AUREKA_OFFLINE_ADMIN_EXPECTED_DATABASE to neondb. Never paste connection strings or passwords into chat, PRs, CI logs or shell history. Direct connections require TLS certificate and hostname verification. The only non-Neon exception is the isolated aureka_synthetic database on loopback with its CI role.

Run the dry-run:
```sh
cargo run --locked -p aureka-api --bin first_admin
```

Only after explicit owner approval, create a one-time temporary password in a trusted local password manager and generate a bcrypt 2a cost-12 hash using a reviewed local password hashing tool. Pipe that hash via standard input (never arguments or logs) to:
```sh
cargo run --locked -p aureka-api --bin first_admin -- --execute-first-admin superadmin "Super Admin"
```

The tool validates an empty identity store and active ADMIN role under an identity lock, uses bound parameters, and atomically creates the account/profile with forced first-login password rotation. It will not overwrite existing accounts. Treat the hash as sensitive; do not store it in repository or plaintext files. The operator alone retains the temporary password. No email verification or recovery is implied. An ADMIN account is not automatic authorization to read all patient data.

Verify counts, actual Pages-bound native login, password rotation, new login, session expiration, logout and role/unit denials before operational release. If commit outcome is unknown, check identity counts; do not blindly retry. Preserve release_allowed=false until every independent release gate passes.
