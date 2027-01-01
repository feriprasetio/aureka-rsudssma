-- Disposable CI database, synthetic values only. Never run against Neon or a hospital database.
\set ON_ERROR_STOP on
DO $$
BEGIN
    IF current_database() <> 'aureka_ci' OR NOT EXISTS (
        SELECT 1 FROM pg_roles WHERE rolname = current_user AND rolsuper
    ) THEN
        RAISE EXCEPTION 'requires disposable CI database and administrator';
    END IF;
END
$$;
CREATE ROLE aureka_quality_ci_reader LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB
    PASSWORD 'ci-only-synthetic';
GRANT USAGE ON SCHEMA aureka_quality_v1 TO aureka_quality_ci_reader;
GRANT SELECT ON aureka_quality_v1.indicator_profile, aureka_quality_v1.month_count,
    aureka_quality_v1.reporting_status TO aureka_quality_ci_reader;
INSERT INTO public.master_rooms (id,code,name,sort_order) OVERRIDING SYSTEM VALUE VALUES
    (30,'SYN-U30','Synthetic unit 30',30),(31,'SYN-U31','Synthetic unit 31',31);
INSERT INTO aureka_quality_v1.indicator_profile
    (id,room_id,profile_year,code,title,target_value,status,is_active) VALUES
    ('00000000-0000-4000-8000-000000000001',30,2027,'SYN-A','Synthetic A','98.5','published',true),
    ('00000000-0000-4000-8000-000000000002',30,2027,'SYN-B','Synthetic B','"minimum"','published',true),
    ('00000000-0000-4000-8000-000000000003',30,2027,'SYN-D','Synthetic draft',NULL,'draft',true),
    ('00000000-0000-4000-8000-000000000004',31,2027,'SYN-C','Synthetic other unit',NULL,'published',true),
    ('00000000-0000-4000-8000-000000000005',30,2026,'SYN-E','Synthetic other year',NULL,'published',true);
INSERT INTO aureka_quality_v1.month_count VALUES (30,2027,1,'monthly',3),(31,2027,1,'monthly',10);
INSERT INTO aureka_quality_v1.reporting_status VALUES
    (30,2027,1,3,'2027-02-01T08:10:00+07','2027-01-01'),
    (31,2027,1,10,NULL,NULL);
