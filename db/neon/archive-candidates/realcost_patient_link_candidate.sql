-- Candidate database invariant, not applied to production. Invoker security.
-- All writers must have restricted RLS access; no PUBLIC grants.
BEGIN;
CREATE FUNCTION aureka_quality.guard_realcost_patient_room_link()
 RETURNS trigger
 LANGUAGE plpgsql
 SET search_path TO ''
AS $function$
begin
  if new.patient_index_id is not null and not exists (
    select 1
    from aureka_quality.patient_index p
    where p.patient_id=new.patient_index_id
      and new.room_id=any(p.room_ids)
  ) then
    raise exception 'Relasi pasien-Realcost tidak cocok dengan unit pada rekam episode yang terverifikasi.'
      using errcode='23514';
  end if;
  return new;
end;
$function$

REVOKE ALL ON FUNCTION aureka_quality.guard_realcost_patient_room_link() FROM PUBLIC;
CREATE TRIGGER realcost_patient_room_link_guard BEFORE INSERT OR UPDATE OF patient_index_id, room_id
ON aureka_quality.realcost_audits FOR EACH ROW EXECUTE FUNCTION aureka_quality.guard_realcost_patient_room_link();
COMMIT;
