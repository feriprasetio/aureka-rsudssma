-- Native PostgreSQL dependencies required by candidate indexes and generated IDs.
-- No source sequence values or runtime privileges imported.
BEGIN;
CREATE SEQUENCE aureka_patient_safety.public_report_links_id_seq AS bigint
    START WITH 1 INCREMENT BY 1 MINVALUE 1 MAXVALUE 9223372036854775807 CACHE 1 NO CYCLE
    OWNED BY aureka_patient_safety.public_report_links.id;
ALTER TABLE aureka_patient_safety.public_report_links ALTER COLUMN id
    SET DEFAULT nextval('aureka_patient_safety.public_report_links_id_seq'::regclass);
REVOKE ALL ON SEQUENCE aureka_patient_safety.public_report_links_id_seq FROM PUBLIC;
CREATE FUNCTION aureka_quality.history_iso_day(v text) RETURNS date
LANGUAGE sql IMMUTABLE STRICT SET search_path TO ''
AS $function$
 SELECT CASE WHEN v ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}($|[T ])'
   AND pg_input_is_valid(left(v,10),'date') THEN left(v,10)::date END
$function$;
REVOKE ALL ON FUNCTION aureka_quality.history_iso_day(text) FROM PUBLIC;
CREATE INDEX quality_records_verified_episode_key_idx ON aureka_quality.quality_records USING btree (patient_index_id, aureka_quality.history_iso_day(COALESCE(NULLIF(btrim((core_data ->> 'admission_at'::text)), ''::text), NULLIF(btrim(((core_data -> 'form_fields'::text) ->> 'Tanggal Masuk'::text)), ''::text), NULLIF(btrim(((core_data -> 'form_data'::text) ->> 'Tanggal Masuk'::text)), ''::text), NULLIF(btrim((subject_json ->> 'admission_at'::text)), ''::text))), aureka_quality.history_iso_day(COALESCE(NULLIF(btrim((core_data ->> 'discharge_at'::text)), ''::text), NULLIF(btrim(((core_data -> 'form_fields'::text) ->> 'Tanggal Keluar'::text)), ''::text), NULLIF(btrim(((core_data -> 'form_data'::text) ->> 'Tanggal Keluar'::text)), ''::text), NULLIF(btrim((subject_json ->> 'discharge_at'::text)), ''::text)))) WHERE ((measurement_grain = 'patient_episode'::text) AND (archived_at IS NULL) AND (status <> 'archived'::text) AND (patient_index_id IS NOT NULL));
COMMIT;
