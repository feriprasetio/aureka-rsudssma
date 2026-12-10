\set ON_ERROR_STOP on
DO $$ BEGIN
    IF current_database() <> 'aureka_ci' THEN RAISE EXCEPTION 'disposable test database required'; END IF;
END $$;
CREATE ROLE aureka_ci_workerd_probe LOGIN NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE
    PASSWORD :'fixture_password';
GRANT USAGE ON SCHEMA aureka_probe TO aureka_ci_workerd_probe;
GRANT SELECT ON aureka_probe.unit_probe TO aureka_ci_workerd_probe;
