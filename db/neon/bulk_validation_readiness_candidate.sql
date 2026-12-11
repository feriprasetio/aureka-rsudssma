-- Read-only exact source readiness contract. Requires history_iso_day.
BEGIN;
CREATE VIEW aureka_quality.bulk_validation_readiness WITH (security_invoker=true,security_barrier=true) AS
 WITH response_state AS (
         SELECT r_1.id,
            count(rr.id) AS n,
            count(rr.id) FILTER (WHERE rr.review_status IS NULL OR (rr.review_status <> ALL (ARRAY['classified'::text, 'not_required'::text]))) AS pending,
            count(rr.id) FILTER (WHERE ip.id IS NULL OR ip.room_id <> r_1.room_id OR ip.profile_year <> r_1.profile_year OR ip.measurement_grain <> r_1.measurement_grain OR ip.status <> 'published'::text OR NOT ip.is_active) AS mismatch
           FROM aureka_quality.quality_records r_1
             LEFT JOIN aureka_quality.quality_record_responses rr ON rr.record_id = r_1.id
             LEFT JOIN aureka_quality.indicator_profiles ip ON ip.id = rr.indicator_id
          WHERE r_1.archived_at IS NULL AND r_1.status = 'ready'::text AND NOT r_1.review_required
          GROUP BY r_1.id
        ), provider_source AS (
         SELECT r_1.id,
            r_1.record_date,
            (r_1.core_data -> 'form_fields'::text) ->> 'Waktu Tunggu Rawat Jalan (Menit)'::text AS f,
            (r_1.core_data -> 'calculated_fields'::text) ->> 'Waktu Tunggu Rawat Jalan (Menit)'::text AS c,
            (r_1.core_data -> 'form_fields'::text) ->> 'Tanggal pengamatan'::text AS d,
            (r_1.core_data -> 'form_fields'::text) ->> 'Dokter'::text AS doctor,
            (r_1.core_data -> 'form_fields'::text) ->> 'Klinik'::text AS clinic,
            r_1.profile_year
           FROM aureka_quality.quality_records r_1
          WHERE r_1.archived_at IS NULL AND r_1.status = 'ready'::text AND NOT r_1.review_required AND r_1.room_id = 11 AND r_1.measurement_grain = 'provider_day'::text
        ), provider_verified AS (
         SELECT s_1.id
           FROM provider_source s_1
          WHERE
                CASE
                    WHEN s_1.f ~ '^[0-9]{1,8}([.][0-9]{1,8})?$'::text AND s_1.c ~ '^[0-9]{1,8}([.][0-9]{1,8})?$'::text THEN s_1.f::numeric = s_1.c::numeric AND s_1.f::numeric >= 0::numeric
                    ELSE false
                END AND aureka_quality.history_iso_day(s_1.d) = s_1.record_date AND NULLIF(btrim(s_1.doctor), ''::text) IS NOT NULL AND NULLIF(btrim(s_1.clinic), ''::text) IS NOT NULL AND (( SELECT count(*) AS count
                   FROM aureka_quality.indicator_profiles ip
                  WHERE ip.room_id = 11 AND ip.profile_year = s_1.profile_year AND ip.status = 'published'::text AND ip.is_active AND ip.measurement_grain = 'provider_day'::text)) = 1 AND (EXISTS ( SELECT 1
                   FROM aureka_quality.indicator_profiles ip
                  WHERE ip.room_id = 11 AND ip.profile_year = s_1.profile_year AND ip.code = '11.1'::text AND ip.status = 'published'::text AND ip.is_active AND ip.measurement_grain = 'provider_day'::text))
        )
 SELECT r.id,
    r.room_id,
    r.profile_year,
    r.status,
        CASE
            WHEN r.status = 'validated'::text THEN 'validated'::text
            WHEN r.status <> 'ready'::text THEN 'not_ready'::text
            WHEN r.review_required IS DISTINCT FROM false THEN 'record_review_required'::text
            WHEN r.record_date IS NULL THEN 'missing_record_date'::text
            WHEN NOT (EXISTS ( SELECT 1
               FROM public.master_rooms m
              WHERE m.id = r.room_id AND m.is_active)) THEN 'inactive_room'::text
            WHEN COALESCE(s.pending, 0::bigint) > 0 THEN 'response_pending'::text
            WHEN COALESCE(s.mismatch, 0::bigint) > 0 THEN 'profile_mismatch'::text
            WHEN jsonb_typeof((r.core_data -> 'source_import'::text) -> 'source_warnings'::text) = 'array'::text AND jsonb_array_length((r.core_data -> 'source_import'::text) -> 'source_warnings'::text) > 0 THEN 'source_warning'::text
            WHEN COALESCE(s.n, 0::bigint) = 0 AND pv.id IS NULL THEN 'missing_response_evidence'::text
            ELSE 'eligible'::text
        END AS readiness
   FROM aureka_quality.quality_records r
     LEFT JOIN response_state s ON s.id = r.id
     LEFT JOIN provider_verified pv ON pv.id = r.id
  WHERE r.archived_at IS NULL AND r.status <> 'archived'::text;
REVOKE ALL ON aureka_quality.bulk_validation_readiness FROM PUBLIC;
COMMIT;
