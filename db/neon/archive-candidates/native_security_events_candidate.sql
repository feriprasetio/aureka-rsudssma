-- Dedicated native security audit, no password/hash/token payload.
BEGIN;
CREATE TABLE aureka_auth.native_security_events(
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 actor_id uuid NOT NULL,
 target_id uuid NOT NULL,
 event_kind text NOT NULL CHECK(event_kind IN ('admin_password_reset','password_change')),
 created_at timestamptz NOT NULL DEFAULT now()
);
ALTER TABLE aureka_auth.native_security_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.native_security_events FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.native_security_events FROM PUBLIC;
CREATE FUNCTION aureka_auth.native_security_events_immutable() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN RAISE EXCEPTION 'Security history is immutable' USING ERRCODE='23514'; END;
$$;
REVOKE ALL ON FUNCTION aureka_auth.native_security_events_immutable() FROM PUBLIC;
CREATE TRIGGER native_security_event_immutable BEFORE UPDATE OR DELETE ON aureka_auth.native_security_events FOR EACH ROW EXECUTE FUNCTION aureka_auth.native_security_events_immutable();
CREATE TRIGGER native_security_event_no_truncate BEFORE TRUNCATE ON aureka_auth.native_security_events FOR EACH STATEMENT EXECUTE FUNCTION aureka_auth.native_security_events_immutable();
COMMIT;
-- Actor IDs intentionally survive inactive account cleanup. No cascading FK.
-- No grant/role/policy here. Dedicated auth runtime must never expose this table.
