-- Disposable worksheet fixture only. Exercise both permission values independently
-- of role. These assignments are test inputs and never a source of real grants.
BEGIN;
INSERT INTO public.master_rooms
SELECT n,'U'||n,'Unit '||n,true,n FROM generate_series(1,38) n ON CONFLICT DO NOTHING;
INSERT INTO aureka_quality.indicator_profiles
SELECT gen_random_uuid(),2026,'IND-'||id,id,name,'Indikator','IMP',NULL,NULL,NULL,'=',1,NULL,NULL,'activity','{}','{}',1,
       'published',true,NULL,NULL,now(),now() FROM public.master_rooms WHERE id NOT BETWEEN 30 AND 32;

DO $grid$
DECLARE
    role_name text;
    actor uuid;
    token text := repeat('1',64);
    second_room int;
    excluded_room int;
    privileged boolean;
    response jsonb;
    found_rooms text[];
    expected_rooms text[];
    profile_rooms text[];
    cases int := 0;
BEGIN
    SELECT user_id INTO STRICT actor FROM aureka_auth.access_sessions
        WHERE token_digest=decode(token,'hex');
    FOREACH role_name IN ARRAY ARRAY['ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS','PIC','VALIDATOR'] LOOP
        UPDATE aureka_system.app_roles SET code=role_name;
        privileged := role_name IN ('ADMIN','PMKP');
        DELETE FROM aureka_governance.role_permissions;
        INSERT INTO aureka_governance.role_permissions VALUES (role_name,'quality.read.aggregate',true);
        FOR n IN 1..38 LOOP
            second_room := n%38+1;
            excluded_room := (n+1)%38+1;
            UPDATE public.master_rooms SET is_active=id<>excluded_room;
            UPDATE aureka_system.user_profiles SET primary_room_id=n WHERE user_id=actor;
            DELETE FROM aureka_system.user_room_assignments WHERE user_id=actor;
            INSERT INTO aureka_system.user_room_assignments VALUES
                (actor,second_room,true),(actor,excluded_room,true),(actor,(n+2)%38+1,false);
            SELECT array_agg(name ORDER BY name) INTO expected_rooms FROM public.master_rooms
                WHERE id<>excluded_room AND (privileged OR id IN (n,second_room));
            SET LOCAL ROLE aureka_worksheet_runtime;
            response := aureka_worksheets.quality_catalog(token);
            RESET ROLE;
            ASSERT response->>'status'='200';
            SELECT array_agg(r->>'name' ORDER BY r->>'name') INTO found_rooms FROM jsonb_array_elements(response->'rooms') r;
            SELECT array_agg(p->>'room' ORDER BY p->>'room') INTO profile_rooms FROM jsonb_array_elements(response->'profiles') p;
            ASSERT found_rooms=expected_rooms AND profile_rooms=expected_rooms;
            ASSERT jsonb_array_length(response->'mappings')=CASE WHEN privileged AND excluded_room<>30 THEN 1 ELSE 0 END;

            UPDATE aureka_system.user_room_assignments SET is_active=false WHERE user_id=actor;
            SET LOCAL ROLE aureka_worksheet_runtime;
            response := aureka_worksheets.quality_catalog(token);
            RESET ROLE;
            ASSERT jsonb_array_length(response->'rooms')=CASE WHEN privileged THEN 37 ELSE 1 END;
            ASSERT privileged OR response#>>'{rooms,0,code}'='U'||n;
            UPDATE aureka_governance.role_permissions SET granted=false;
            SET LOCAL ROLE aureka_worksheet_runtime;
            ASSERT aureka_worksheets.quality_catalog(token)->>'status'='401';
            RESET ROLE;
            UPDATE aureka_governance.role_permissions SET granted=true;
            UPDATE aureka_system.user_profiles SET is_active=false WHERE user_id=actor;
            SET LOCAL ROLE aureka_worksheet_runtime;
            ASSERT aureka_worksheets.quality_catalog(token)->>'status'='401';
            RESET ROLE;
            UPDATE aureka_system.user_profiles SET is_active=true WHERE user_id=actor;
            cases := cases+1;
        END LOOP;
    END LOOP;
    ASSERT cases=304;
    RAISE NOTICE 'Quality catalog role/unit cases: %', cases;
END
$grid$;
ROLLBACK;
