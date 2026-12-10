"""Synthetic catalog change detection; fixed local service, never a production connection."""
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
QUERY = (ROOT / "audit/effective-catalog-summary.sql").read_text()
PSQL = ["psql", "-h", "127.0.0.1", "-U", "aureka_ci", "-d", "aureka_synthetic",
        "-X", "-qAt", "-F", "|", "-v", "ON_ERROR_STOP=1"]
KINDS = {"schema", "table", "column", "constraint", "index", "policy", "trigger",
         "view", "sequence", "routine"}


def run(statement):
    result = subprocess.run(PSQL, input=statement, text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError("Synthetic catalog SQL failed: " + result.stderr)
    return result.stdout


def observe(mutation=""):
    result = run("BEGIN; SET LOCAL search_path = pg_catalog; " + mutation + "\n" + QUERY + "\nROLLBACK;")
    rows = {}
    for line in result.strip().splitlines():
        kind, count, digest, rls = line.split("|")
        assert kind not in rows and re.fullmatch(r"[0-9a-f]{32}", digest)
        rows[kind] = (int(count), digest, int(rls))
    assert set(rows) == KINDS
    return rows


# Existing identity migration is applied by the isolated CI workflow.
initial = observe()
assert initial["table"][0] == initial["table"][2] == 7  # six identity + unit probe
assert initial["column"][0] == 47
assert initial["policy"][0] == 1
assert observe() == initial

run("""
CREATE SCHEMA aureka_catalog_ci;
CREATE TABLE aureka_catalog_ci.sample (
    id integer PRIMARY KEY,
    label text DEFAULT 'original',
    CONSTRAINT positive_id CHECK (id > 0)
);
ALTER TABLE aureka_catalog_ci.sample ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_catalog_ci.sample FORCE ROW LEVEL SECURITY;
CREATE POLICY sample_read ON aureka_catalog_ci.sample FOR SELECT USING (true);
CREATE INDEX sample_label ON aureka_catalog_ci.sample (label);
CREATE SEQUENCE aureka_catalog_ci.sample_seq;
CREATE FUNCTION aureka_catalog_ci.bump() RETURNS trigger LANGUAGE plpgsql
AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER sample_trigger BEFORE INSERT ON aureka_catalog_ci.sample
FOR EACH ROW EXECUTE FUNCTION aureka_catalog_ci.bump();
CREATE VIEW aureka_catalog_ci.sample_view AS SELECT id FROM aureka_catalog_ci.sample;
CREATE SCHEMA excluded_catalog_ci;
CREATE TABLE excluded_catalog_ci.sample (id integer);
""")
baseline = observe()
assert observe() == baseline
assert baseline["schema"][0] == initial["schema"][0] + 1
assert baseline["table"][0] == initial["table"][0] + 1

# Same object counts are insufficient: each structural change must change its digest.
cases = {
    "column": "ALTER TABLE aureka_catalog_ci.sample ALTER COLUMN label SET DEFAULT 'changed';",
    "constraint": "ALTER TABLE aureka_catalog_ci.sample DROP CONSTRAINT positive_id; ALTER TABLE aureka_catalog_ci.sample ADD CONSTRAINT positive_id CHECK (id >= 0);",
    "index": "DROP INDEX aureka_catalog_ci.sample_label; CREATE INDEX sample_label ON aureka_catalog_ci.sample (label DESC);",
    "policy": "ALTER POLICY sample_read ON aureka_catalog_ci.sample USING (false);",
    "routine": "CREATE OR REPLACE FUNCTION aureka_catalog_ci.bump() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END $$;",
    "table": "ALTER TABLE aureka_catalog_ci.sample NO FORCE ROW LEVEL SECURITY;",
    "trigger": "ALTER TABLE aureka_catalog_ci.sample DISABLE TRIGGER sample_trigger;",
    "view": "CREATE OR REPLACE VIEW aureka_catalog_ci.sample_view AS SELECT id FROM aureka_catalog_ci.sample WHERE id > 0;",
    "sequence": "ALTER SEQUENCE aureka_catalog_ci.sample_seq INCREMENT BY 2;",
}
for kind, mutation in cases.items():
    changed = observe(mutation)
    assert changed[kind][0] == baseline[kind][0], kind
    assert changed[kind][1] != baseline[kind][1], kind
    assert observe() == baseline, "transaction rollback"

assert observe("CREATE SCHEMA aureka_catalog_ci_extra;")["schema"][0] == baseline["schema"][0] + 1
assert observe("ALTER TABLE excluded_catalog_ci.sample ADD COLUMN ignored text;") == baseline
assert observe("ALTER TABLE aureka_catalog_ci.sample DISABLE ROW LEVEL SECURITY;")["table"][2] == baseline["table"][2] - 1
print("AUREKA_CATALOG_SYNTHETIC_CASES=12; scope, deterministic replay, rollback and structural change detection PASS")
