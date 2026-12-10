# Password rotation metadata (candidate)

The source migration `supabase/migrations/20261022080000_unit_accounts_username_validator_first_password.sql` at the candidate source SHA adds a nullable `must_change_password_at timestamptz`. A read-only live catalog comparison confirmed this column is absent in the current target identity foundation. The new additive migration preserves this metadata only.

The existing target password-required default remains true. The source default is false; the difference is intentional fail-closed behavior pending lifecycle parity. No generic profile update or change to an authentication row's ordinary update timestamp should count as sufficient proof that a password actually changed. The replacement credential-change operation still needs verified evidence, atomic flag clearing, authorization and session revocation tests. Do not port a privileged Supabase helper blindly or grant runtime access to silence failures.

CI applies both identity migrations to an isolated PostgreSQL service, verifies the column, exercises null and timezone round-trip semantics using synthetic data, and checks the existing RLS and restricted privileges. This is not a production migration, auth implementation or release gate promotion. Existing production database and bindings remain untouched.
