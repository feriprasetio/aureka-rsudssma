-- Apply once in a single transaction. Provision the runtime password outside source control.
-- Only numeric worksheet inputs are stored. Official clinical registers remain separate.
CREATE ROLE aureka_worksheet_runtime LOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS CONNECTION LIMIT 12;
DO $connect$ BEGIN EXECUTE format('GRANT CONNECT ON DATABASE %I TO aureka_worksheet_runtime',current_database()); END $connect$;
CREATE ROLE aureka_sheet_executor NOLOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;
GRANT aureka_sheet_executor TO CURRENT_USER;
CREATE SCHEMA aureka_worksheets;
REVOKE ALL ON SCHEMA aureka_worksheets FROM PUBLIC;
GRANT USAGE ON SCHEMA aureka_worksheets TO aureka_worksheet_runtime, aureka_sheet_executor;
CREATE TABLE aureka_worksheets.sheets(
    author uuid NOT NULL, room bigint NOT NULL, section text NOT NULL,
    period date NOT NULL CHECK(extract(day from period)=1),
    revision integer NOT NULL CHECK(revision>0),
    cells jsonb NOT NULL CHECK(jsonb_typeof(cells)='array' AND jsonb_array_length(cells) BETWEEN 1 AND 250),
    saved_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    PRIMARY KEY(author,room,section,period)
);
CREATE TABLE aureka_worksheets.changes(
    author uuid NOT NULL, room bigint NOT NULL, section text NOT NULL,
    period date NOT NULL, revision integer NOT NULL, row_count integer NOT NULL,
    saved_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    PRIMARY KEY(author,room,section,period,revision)
);
ALTER TABLE aureka_worksheets.sheets ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_worksheets.sheets FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_worksheets.changes ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_worksheets.changes FORCE ROW LEVEL SECURITY;
CREATE POLICY own_sheet ON aureka_worksheets.sheets TO aureka_sheet_executor
    USING (author=current_setting('app.sheet_uid',true)::uuid AND room=current_setting('app.sheet_room',true)::bigint);
CREATE POLICY own_event ON aureka_worksheets.changes FOR INSERT TO aureka_sheet_executor
    WITH CHECK (author=current_setting('app.sheet_uid',true)::uuid AND room=current_setting('app.sheet_room',true)::bigint);
GRANT SELECT, INSERT, UPDATE(cells,revision,saved_at) ON aureka_worksheets.sheets TO aureka_sheet_executor;
GRANT INSERT ON aureka_worksheets.changes TO aureka_sheet_executor;
-- Resolve a digest, never a client-supplied account, unit or role. This static lookup
-- is the only privileged operation. Its private caller has no access to auth tables.
CREATE FUNCTION aureka_worksheets.identity_for(p_hash text)
RETURNS TABLE(uid uuid, scope_room bigint)
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog AS $identity$
    SELECT s.user_id,coalesce(p.primary_room_id::bigint,0)
      FROM aureka_auth.access_sessions s
      JOIN aureka_auth.external_identity_links m ON m.user_id=s.user_id
       AND m.issuer=s.provider_issuer AND m.subject=s.provider_subject AND m.disabled_at IS NULL
      JOIN aureka_auth.auth_users u ON u.id=s.user_id AND u.disabled_at IS NULL
      JOIN aureka_system.user_profiles p ON p.user_id=u.id AND p.is_active
       AND p.deactivated_at IS NULL AND p.must_change_password IS FALSE
      JOIN aureka_system.app_roles r ON r.id=p.role_id AND r.is_active
     WHERE s.token_digest=decode(p_hash,'hex') AND s.revoked_at IS NULL
       AND s.created_at<=statement_timestamp() AND s.expires_at>statement_timestamp()
       AND r.code IN ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS','PIC','VALIDATOR')
       AND (p.primary_room_id IS NULL OR p.primary_room_id>0)
$identity$;
REVOKE ALL ON FUNCTION aureka_worksheets.identity_for(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.identity_for(text) TO aureka_sheet_executor;
GRANT CREATE ON SCHEMA aureka_worksheets TO aureka_sheet_executor;
CREATE FUNCTION aureka_worksheets.exchange(p_hash text, p_section text, p_month text, p_revision integer, p_rows jsonb)
RETURNS jsonb LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $sheet$
DECLARE
    actor uuid; scope_id bigint; d date; width integer; rec aureka_worksheets.sheets%ROWTYPE;
    csv_bytes integer;
    row_data jsonb; n bigint[]; seen integer[]:='{}'; invalid constant jsonb:='{"status":400}';
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN RETURN '{"status":401}'; END IF;
    SELECT uid,scope_room INTO actor,scope_id FROM aureka_worksheets.identity_for(p_hash);
    IF actor IS NULL THEN RETURN '{"status":401}'; END IF;
    PERFORM set_config('app.sheet_uid',actor::text,true),set_config('app.sheet_room',scope_id::text,true);
    SELECT t.cols INTO width FROM (VALUES
      ('patterns',2),('visite',2),('pemulangan',2),('readmisi',2),
      ('quality-overview',2),('result-unit',2),('quality-reporting',2),('audit-indicators',2),
      ('risk-overview',2),('register',2),('fmea',3),('fmea-overview',3),('fmea-reactive',3),
      ('incidents',3),('investigation',3),('spm',3),('realcost',41),('oppe-fppe',5),
      ('audit-pathway',4),('pathway-analysis',4),('pathway-manual',4)
    ) AS t(k,cols) WHERE t.k=p_section;
    IF width IS NULL OR p_month IS NULL OR p_month !~ '^20[0-9]{2}-(0[1-9]|1[0-2])$' THEN RETURN invalid; END IF;
    d:=(p_month||'-01')::date;
    IF p_revision IS NULL AND p_rows IS NULL THEN
        SELECT * INTO rec FROM aureka_worksheets.sheets
        WHERE author=actor AND room=scope_id AND section=p_section AND period=d;
        IF NOT FOUND THEN RETURN '{"status":200,"revision":0,"rows":[]}'; END IF;
    ELSE
        IF p_revision IS NULL OR p_revision NOT BETWEEN 0 AND 2147483646 OR p_rows IS NULL
          OR jsonb_typeof(p_rows)<>'array' OR octet_length(p_rows::text)>98304 THEN RETURN invalid; END IF;
        IF jsonb_array_length(p_rows) NOT BETWEEN 1 AND 250 THEN RETURN invalid; END IF;
        -- Only the 41-column Real Cost sheet can exceed the editor's
        -- 64 KiB limit within 250 rows. Count header and line endings too.
        IF width=41 THEN
            SELECT length('tarif_rs;tarif_inacbg;total_tarif;poli_eks;total_billing') + 1
                 + sum(length(';biaya_'||i||';billing_'||i))
              INTO csv_bytes FROM generate_series(1,18) i;
        END IF;
        FOR row_data IN SELECT value FROM jsonb_array_elements(p_rows) LOOP
            IF jsonb_typeof(row_data)<>'array' THEN RETURN invalid; END IF;
            IF jsonb_array_length(row_data)<>width OR EXISTS(
              SELECT FROM jsonb_array_elements(row_data) c WHERE jsonb_typeof(c)<>'number' OR c::text !~ '^[0-9]{1,13}$'
            ) THEN RETURN invalid; END IF;
            n:=ARRAY(SELECT value::bigint FROM jsonb_array_elements_text(row_data));
            IF 1000000000000 < ANY(n) THEN RETURN invalid; END IF;
            IF width=41 THEN
              csv_bytes:=csv_bytes+length(array_to_string(n,';'))+1;
              IF csv_bytes>65536 THEN RETURN invalid; END IF;
            END IF;
            IF p_section IN ('risk-overview','register','fmea','fmea-overview','fmea-reactive') THEN
              IF 1>ANY(n) OR 5<ANY(n) THEN RETURN invalid; END IF;
            ELSIF width=2 AND n[1]>n[2] THEN RETURN invalid;
            ELSIF p_section IN ('incidents','investigation') AND (n[1]>1 OR n[2] NOT BETWEEN 1 AND 5 OR n[3] NOT BETWEEN 1 AND 5) THEN RETURN invalid;
            ELSIF p_section='spm' THEN
              IF n[1] NOT BETWEEN 1 AND 12 OR n[1]=ANY(seen) OR n[2]>n[3] THEN RETURN invalid; END IF;
              seen:=array_append(seen,n[1]::integer);
            ELSIF width IN (4,5) AND 1000<ANY(n) THEN RETURN invalid;
            ELSIF width=5 AND n[1] NOT BETWEEN 1 AND 4 THEN RETURN invalid;
            END IF;
        END LOOP;
        IF p_revision=0 THEN
            INSERT INTO aureka_worksheets.sheets(author,room,section,period,revision,cells)
            VALUES(actor,scope_id,p_section,d,1,p_rows)
            ON CONFLICT DO NOTHING RETURNING * INTO rec;
        ELSE
            UPDATE aureka_worksheets.sheets SET cells=p_rows,revision=revision+1,saved_at=statement_timestamp()
            WHERE author=actor AND room=scope_id AND section=p_section AND period=d AND revision=p_revision
            RETURNING * INTO rec;
        END IF;
        IF NOT FOUND THEN RETURN '{"status":409}'; END IF;
        INSERT INTO aureka_worksheets.changes(author,room,section,period,revision,row_count)
        VALUES(actor,scope_id,p_section,d,rec.revision,jsonb_array_length(rec.cells));
    END IF;
    RETURN jsonb_build_object('status',200,'revision',rec.revision,'rows',rec.cells,'saved_at',rec.saved_at);
END
$sheet$;
REVOKE ALL ON FUNCTION aureka_worksheets.exchange(text,text,text,integer,jsonb) FROM PUBLIC;
ALTER FUNCTION aureka_worksheets.exchange(text,text,text,integer,jsonb) OWNER TO aureka_sheet_executor;
REVOKE CREATE ON SCHEMA aureka_worksheets FROM aureka_sheet_executor;
GRANT EXECUTE ON FUNCTION aureka_worksheets.exchange(text,text,text,integer,jsonb) TO aureka_worksheet_runtime;
