BEGIN;
SET LOCAL TIME ZONE 'UTC';
DO $verify$
DECLARE
  y integer;
  expected jsonb;
  actual jsonb;
  fingerprint text;
BEGIN
  FOREACH y IN ARRAY ARRAY[2026,2027,2028] LOOP
    expected := spm_legacy_reference.spm_shared_manifest(y);
    actual := aureka_quality.spm_shared_manifest(y);
    IF actual IS DISTINCT FROM expected OR jsonb_array_length(actual->'falls') <> 12 THEN
      RAISE EXCEPTION 'SPM manifest source mismatch for fixture year %', y;
    END IF;
  END LOOP;
  actual := aureka_quality.spm_shared_manifest(2027);
  fingerprint := actual->>'fingerprint';
  IF actual->'records' <> '6'::jsonb
    OR jsonb_array_length(actual->'profiles') <> 2
    OR actual#>>'{profiles,0,code}' <> '14.4'
    OR actual#>>'{profiles,1,code}' <> '18.4'
    OR actual#>'{falls,0}' <> '{"month":1,"denominator":2,"validated_records":1}'::jsonb
    OR actual#>'{falls,1}' <> '{"month":2,"denominator":0,"validated_records":0}'::jsonb
    OR actual#>'{falls,11}' <> '{"month":12,"denominator":1,"validated_records":1}'::jsonb
    OR fingerprint !~ '^[0-9a-f]{64}$'
  THEN
    RAISE EXCEPTION 'Expected SPM-022 scope, status, date, or result shape changed';
  END IF;
  UPDATE aureka_quality.quality_record_responses SET raw_value='{"changed":true}' WHERE record_id=7;
  IF aureka_quality.spm_shared_manifest(2027) IS DISTINCT FROM actual THEN
    RAISE EXCEPTION 'An excluded record unexpectedly invalidated the snapshot';
  END IF;
  UPDATE aureka_quality.quality_record_responses SET raw_value='{"changed":true}' WHERE record_id=2 AND indicator_id=1;
  expected := spm_legacy_reference.spm_shared_manifest(2027);
  actual := aureka_quality.spm_shared_manifest(2027);
  IF actual IS DISTINCT FROM expected OR actual->>'fingerprint' = fingerprint
    OR actual#>'{falls,0}' <> '{"month":1,"denominator":2,"validated_records":1}'::jsonb
  THEN
    RAISE EXCEPTION 'A scoped response edit must change the manifest digest, not the denominator';
  END IF;
END $verify$;
ROLLBACK;
SELECT 'Exact SPM manifest parity: 3 years / 36 monthly buckets; response digest invariants pass' AS result;
