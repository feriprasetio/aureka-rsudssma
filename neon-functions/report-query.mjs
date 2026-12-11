export const REPORT_SQL = `
SELECT jsonb_build_object(
 'active_published_profiles',(SELECT count(*) FROM aureka_quality.indicator_profiles WHERE profile_year=$1 AND is_active AND status='published'),
 'active_spm_profiles',(SELECT count(*) FROM aureka_quality.spm_indicators WHERE profile_year=$1 AND is_active),
 'spm_with_validated_measurements',(SELECT count(DISTINCT m.indicator_id) FROM aureka_quality.spm_monthly_measurements m JOIN aureka_quality.spm_indicators i ON i.id=m.indicator_id AND i.profile_year=m.profile_year AND i.is_active WHERE m.profile_year=$1 AND m.period_month=$2 AND m.status='validated'),
 'reviewed_rooms',(SELECT count(DISTINCT room_id) FROM aureka_quality.quality_monthly_reviews WHERE review_year=$1 AND review_month=$2),
 'validated_rooms',(SELECT count(DISTINCT room_id) FROM aureka_quality.monthly_report_validations WHERE report_year=$1 AND report_month=$2),
 'on_time_validated_rooms',(SELECT count(DISTINCT room_id) FROM aureka_quality.monthly_report_validations WHERE report_year=$1 AND report_month=$2 AND validated_on_time),
 'risk_register_entries',(SELECT count(*) FROM aureka_risk.risk_register),
 'high_or_very_high_risk_entries',(SELECT count(*) FROM aureka_risk.risk_register WHERE risk_level IN ('Tinggi','Sangat Tinggi')),
 'overdue_unclosed_mitigations',(SELECT count(*) FROM aureka_risk.mitigation_plans WHERE status <> 'closed' AND target_date<$3::date),
 'overdue_unclosed_fmea',(SELECT count(*) FROM aureka_risk.fmea_analyses WHERE status <> 'Closed' AND target_date<$3::date),
 'overdue_open_actions',(SELECT count(*) FROM aureka_governance.actions WHERE status IN ('terbuka','berjalan') AND due_date<$3::date),
 'incident_records_in_period',(SELECT count(*) FROM aureka_patient_safety.incidents WHERE incident_date >= $4::date AND incident_date < ($4::date + interval '1 month'))
) AS report`;
