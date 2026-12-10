-- Additive identity metadata only; never resets a password or opens runtime access.
BEGIN;
ALTER TABLE aureka_system.user_profiles
    ADD COLUMN must_change_password_at timestamptz;
COMMIT;
