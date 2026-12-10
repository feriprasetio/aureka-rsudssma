-- Staging only, synthetic data. Do not run on production.
CREATE SCHEMA IF NOT EXISTS aureka_probe;
CREATE TABLE IF NOT EXISTS aureka_probe.unit_probe (
  id bigint PRIMARY KEY, unit_id bigint NOT NULL, value text NOT NULL
);
ALTER TABLE aureka_probe.unit_probe ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_probe.unit_probe FORCE ROW LEVEL SECURITY;
CREATE POLICY unit_probe_scope ON aureka_probe.unit_probe FOR ALL
USING (unit_id = NULLIF(current_setting('app.current_unit_id', true), '')::bigint)
WITH CHECK (unit_id = NULLIF(current_setting('app.current_unit_id', true), '')::bigint);
INSERT INTO aureka_probe.unit_probe VALUES (1,101,'synthetic A'),(2,202,'synthetic B') ON CONFLICT (id) DO NOTHING;
