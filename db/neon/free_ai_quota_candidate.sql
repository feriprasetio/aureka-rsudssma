-- Additive, narrowly scoped shared quota. Apply only after checking role ownership, grants and RLS.
BEGIN;
GRANT USAGE ON SCHEMA aureka_automation TO aureka_nara_runtime;
GRANT SELECT(quota_day,calls),INSERT(quota_day,calls),UPDATE(calls) ON aureka_automation.nara_daily_quota TO aureka_nara_runtime;
COMMIT;
