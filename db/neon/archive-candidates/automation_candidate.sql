-- Candidate migration. Review and apply transactionally only after synthetic CI
-- and DBA review. No production credentials or actual records in this file.
BEGIN;
CREATE ROLE aureka_pmkp_report_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
CREATE ROLE aureka_nara_report_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
CREATE SCHEMA aureka_automation;
REVOKE ALL ON SCHEMA aureka_automation FROM PUBLIC;
GRANT USAGE ON SCHEMA aureka_automation TO aureka_pmkp_report_runtime,aureka_nara_report_runtime;
CREATE TABLE aureka_automation.daily_reports (
  as_of_date date PRIMARY KEY,
  period_start date NOT NULL CHECK (extract(day FROM period_start)=1),
  invocation_id text NOT NULL UNIQUE CHECK(length(invocation_id) BETWEEN 1 AND 256),
  report jsonb NOT NULL CHECK(jsonb_typeof(report)='object'),
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE aureka_automation.nara_daily_quota (
  quota_day date PRIMARY KEY, calls integer NOT NULL CHECK(calls BETWEEN 1 AND 10)
);
ALTER TABLE aureka_automation.daily_reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_automation.daily_reports FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_automation.nara_daily_quota ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_automation.nara_daily_quota FORCE ROW LEVEL SECURITY;
REVOKE ALL ON ALL TABLES IN SCHEMA aureka_automation FROM PUBLIC;
GRANT SELECT,INSERT ON aureka_automation.daily_reports TO aureka_pmkp_report_runtime;
CREATE POLICY pmkp_daily_reports_select ON aureka_automation.daily_reports
  FOR SELECT TO aureka_pmkp_report_runtime USING (true);
CREATE POLICY pmkp_daily_reports_insert ON aureka_automation.daily_reports
  FOR INSERT TO aureka_pmkp_report_runtime WITH CHECK (true);
CREATE POLICY nara_daily_quota_select ON aureka_automation.nara_daily_quota
  FOR SELECT TO aureka_nara_report_runtime USING (true);
CREATE POLICY nara_daily_quota_insert ON aureka_automation.nara_daily_quota
  FOR INSERT TO aureka_nara_report_runtime WITH CHECK (true);
CREATE POLICY nara_daily_quota_update ON aureka_automation.nara_daily_quota
  FOR UPDATE TO aureka_nara_report_runtime USING (true) WITH CHECK (true);
-- NARA must not read raw snapshots or incident counts, even with its DB login.
CREATE VIEW aureka_automation.nara_reports WITH (security_barrier=true) AS
 SELECT d.as_of_date,d.period_start,
 (SELECT jsonb_object_agg(k,
 CASE WHEN (d.report->>k)::numeric < 10 THEN 'not shared'
      WHEN (d.report->>k)::numeric < 50 THEN '10-49'
      WHEN (d.report->>k)::numeric < 100 THEN '50-99'
      WHEN (d.report->>k)::numeric < 500 THEN '100-499'
      ELSE '500+' END)
 FROM unnest(ARRAY['active_published_profiles','active_spm_profiles','spm_with_validated_measurements','reviewed_rooms','validated_rooms','on_time_validated_rooms','risk_register_entries','high_or_very_high_risk_entries','overdue_unclosed_mitigations','overdue_unclosed_fmea','overdue_open_actions']) AS keys(k)
 WHERE jsonb_typeof(d.report->k)='number' AND (d.report->>k)::numeric >= 0) AS report
 FROM aureka_automation.daily_reports d;
REVOKE ALL ON aureka_automation.nara_reports FROM PUBLIC;
GRANT SELECT ON aureka_automation.nara_reports TO aureka_nara_report_runtime;
GRANT SELECT,INSERT,UPDATE ON aureka_automation.nara_daily_quota TO aureka_nara_report_runtime;
-- Access only columns required by fixed, organization-wide aggregate queries.
GRANT USAGE ON SCHEMA aureka_quality,aureka_risk,aureka_governance,aureka_patient_safety TO aureka_pmkp_report_runtime;
GRANT SELECT(profile_year,is_active,status,indicator_type) ON aureka_quality.indicator_profiles TO aureka_pmkp_report_runtime;
GRANT SELECT(id,profile_year,is_active) ON aureka_quality.spm_indicators TO aureka_pmkp_report_runtime;
GRANT SELECT(indicator_id,profile_year,period_month,status) ON aureka_quality.spm_monthly_measurements TO aureka_pmkp_report_runtime;
GRANT SELECT(review_year,review_month,room_id) ON aureka_quality.quality_monthly_reviews TO aureka_pmkp_report_runtime;
GRANT SELECT(report_year,report_month,room_id,validated_on_time) ON aureka_quality.monthly_report_validations TO aureka_pmkp_report_runtime;
GRANT SELECT(status,risk_level) ON aureka_risk.risk_register TO aureka_pmkp_report_runtime;
GRANT SELECT(status,target_date) ON aureka_risk.mitigation_plans,aureka_risk.fmea_analyses TO aureka_pmkp_report_runtime;
GRANT SELECT(status,due_date) ON aureka_governance.actions TO aureka_pmkp_report_runtime;
GRANT SELECT(incident_date) ON aureka_patient_safety.incidents TO aureka_pmkp_report_runtime;
-- Explicit cross-unit READ scope for this non-human reporting role only.
-- Does not alter other roles or disable RLS.
CREATE POLICY pmkp_automation_read ON aureka_quality.indicator_profiles FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_quality.spm_indicators FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_quality.spm_monthly_measurements FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_quality.quality_monthly_reviews FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_quality.monthly_report_validations FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_risk.risk_register FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_risk.mitigation_plans FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_risk.fmea_analyses FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_governance.actions FOR SELECT TO aureka_pmkp_report_runtime USING(true);
CREATE POLICY pmkp_automation_read ON aureka_patient_safety.incidents FOR SELECT TO aureka_pmkp_report_runtime USING(true);
COMMIT;
-- DBA must separately configure LOGIN + rotated passwords via secure means.
-- Verify no inherited privileged role, restricted-policy interactions, and
-- forbidden-column access as both runtime users before deploying either job.
