-- Private relational live-link validation. Apply after canonical encounter views.
BEGIN;
CREATE FUNCTION aureka_quality.clinical_event_time_valid(p_start timestamp without time zone, p_end timestamp without time zone, p_admit date, p_discharge date, p_now timestamp without time zone)
 RETURNS boolean
 LANGUAGE sql
 IMMUTABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
 select coalesce(p_start::date between p_admit and p_discharge and p_start<=p_now and (p_end is null or (p_end>=p_start and p_end::date between p_admit and p_discharge and p_end<=p_now)),false)
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.clinical_event_time_valid(timestamp without time zone,timestamp without time zone,date,date,timestamp without time zone) FROM PUBLIC;
CREATE VIEW aureka_quality.live_canonical_unit_transfers WITH (security_invoker=true,security_barrier=true) AS
 SELECT t.id,
    t.encounter_id,
    t.from_record_id,
    t.to_record_id,
    t.from_room_id,
    t.to_room_id,
    t.departed_at,
    t.arrived_at,
    t.reference_hash,
    t.status,
    t.proposed_by,
    t.proposed_at,
    t.reviewed_by,
    t.reviewed_at,
    t.withdrawn_by,
    t.withdrawn_at
   FROM aureka_quality.canonical_unit_transfers t
     JOIN aureka_quality.approved_canonical_encounter_links f ON f.record_id = t.from_record_id AND f.encounter_id = t.encounter_id AND f.room_id = t.from_room_id
     JOIN aureka_quality.approved_canonical_encounter_links d ON d.record_id = t.to_record_id AND d.encounter_id = t.encounter_id AND d.room_id = t.to_room_id
  WHERE t.status = 'approved'::text AND aureka_quality.clinical_event_time_valid(t.departed_at, t.arrived_at, f.admission_day, f.discharge_day, (now() AT TIME ZONE 'Asia/Pontianak'::text));
REVOKE ALL ON aureka_quality.live_canonical_unit_transfers FROM PUBLIC;
COMMIT;
