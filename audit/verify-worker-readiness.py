"""Execute the exact Worker probe SQL on the local synthetic PostgreSQL service."""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1] / "crates/aureka-worker/src"
CLEAR = (ROOT / "clear_probe_context.sql").read_text()
PROBE = (ROOT / "readiness_probe.sql").read_text()
PSQL = ["psql", "-h", "127.0.0.1", "-U", "aureka_ci", "-d", "aureka_synthetic", "-X", "-qAt", "-v", "ON_ERROR_STOP=1"]

def run(sql, expected=None):
    p = subprocess.run(PSQL, input=sql, text=True, capture_output=True)
    if expected is None:
        assert p.returncode != 0, "Probe should fail with missing access"
        return
    assert p.returncode == 0, p.stderr
    assert p.stdout.strip().splitlines()[-1] == expected, p.stdout

# Actual limited role, empty context: true. Non-local prior state is cleared
# only inside the transaction; rollback does not leak the probe's context.
run("SET ROLE aureka_ci_probe; SELECT set_config('app.current_unit_id','101',false); BEGIN READ ONLY; " + CLEAR + PROBE + "ROLLBACK;", "t")
# Superuser/table owner cannot be accepted.
run("BEGIN READ ONLY; " + CLEAR + PROBE + "ROLLBACK;", "f")
# A populated unit context or a read-write transaction cannot be accepted.
run("SET ROLE aureka_ci_probe; BEGIN READ ONLY; " + CLEAR + "SELECT set_config('app.current_unit_id','101',true);" + PROBE + "ROLLBACK;", "f")
run("SET ROLE aureka_ci_probe; BEGIN; " + CLEAR + PROBE + "ROLLBACK;", "f")
# No grants: fail closed, not ready.
p = subprocess.run(PSQL, input="CREATE ROLE nobody_probe NOLOGIN NOSUPERUSER NOBYPASSRLS;", text=True, capture_output=True)
assert p.returncode == 0, p.stderr
run("SET ROLE nobody_probe; BEGIN READ ONLY; " + CLEAR + PROBE + "ROLLBACK;", None)
# Role membership in the probe owner is prohibited even with FORCE RLS.
p = subprocess.run(PSQL, input="CREATE ROLE synthetic_probe_owner NOLOGIN; ALTER TABLE aureka_probe.unit_probe OWNER TO synthetic_probe_owner; GRANT synthetic_probe_owner TO aureka_ci_probe;", text=True, capture_output=True)
assert p.returncode == 0, p.stderr
run("SET ROLE aureka_ci_probe; BEGIN READ ONLY; " + CLEAR + PROBE + "ROLLBACK;", "f")
print("AUREKA_WORKER_READINESS_PROBE_CASES=6")
