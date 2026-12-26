-- Additive, narrowly scoped shared quota. Apply only after checking role ownership, grants and RLS.
BEGIN;
GRANT USAGE ON SCHEMA aureka_automation TO aureka_nara_runtime;
GRANT SELECT(quota_day,calls),INSERT(quota_day,calls),UPDATE(calls) ON aureka_automation.nara_daily_quota TO aureka_nara_runtime;
CREATE POLICY nara_runtime_daily_quota_select ON aureka_automation.nara_daily_quota
  FOR SELECT TO aureka_nara_runtime USING (true);
CREATE POLICY nara_runtime_daily_quota_insert ON aureka_automation.nara_daily_quota
  FOR INSERT TO aureka_nara_runtime WITH CHECK (true);
CREATE POLICY nara_runtime_daily_quota_update ON aureka_automation.nara_daily_quota
  FOR UPDATE TO aureka_nara_runtime USING (true) WITH CHECK (true);
COMMIT;
