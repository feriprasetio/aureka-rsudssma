# Legacy staff registration parity

Observed legacy commit: d25b6a335add22456e0f4bfc931d59f083d61952. Source: components/HomeClient.tsx (signup, login, activation screen) and supabase/migrations/20260911151600_user_profile_bootstrap_and_signup_rooms.sql.

The legacy public form accepts an employee name, active primary unit, username, email and password. It sends an email verification, starts the profile and room assignment inactive, and shows the PMKP activation step. An inactive profile is denied at sign-in. Registration does not set an administrator role.

This batch provides a Rust validation and presentation-state contract only. It does not collect credentials on a public preview, configure a provider, create a registration route, persist an enrollment, send email, or activate a staff account. The complete candidate must validate active units server-side, verify the provider subject independently, assign only inactive lowest-privilege staff, require separate PMKP activation, preserve idempotency and rate limits, and prove end-to-end unit isolation before release. Owner ADMIN is a separately approved identity, not an outcome of signup.
