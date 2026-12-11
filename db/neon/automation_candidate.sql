-- Candidate migration. Review and apply transactionally only after synthetic CI
-- and DBA review. No production credentials or actual records in this file.
BEGIN;
CREATE ROLE aureka_pmkp_report_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
CREATE ROLE aureka_nara_report_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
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
REVOKE ALL ON ALL TABLES IN SCHEMA aureka_automation FROM PUBLIC;
GRANT SELECT,INSERT ON aureka_automation.daily_reports TO aureka_pmkp_report_runtime;
GRANT SELECT(as_of_date,period_start,report) ON aureka_automation.daily_reports TO aureka_nara_report_runtime;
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
