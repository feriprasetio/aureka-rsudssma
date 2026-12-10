#!/usr/bin/env bash
# Only disposable CI, never reuse this fixture for a hospital database.
set -euo pipefail
readonly host=127.0.0.1 db=aureka_ci role=aureka_quality_ci_reader
readonly q=crates/aureka-worker/src/quality
PSQL=(psql -XAt -v ON_ERROR_STOP=1 -h "$host" -U "$role" -d "$db")
actual="$({
  printf '%s\n' 'SELECT count(*) FROM aureka_quality_v1.indicator_profile;' 'BEGIN READ ONLY;'
  cat crates/aureka-worker/src/clear_probe_context.sql
  printf '%s\n' "SELECT set_config('aureka.verified_room_id','30',true);"
  printf '%s\n' "PREPARE profiles(bigint,integer,text,bigint) AS "
  cat "$q/profiles.sql"; printf ';\n'
  printf '%s\n' "PREPARE months(bigint,integer) AS "
  cat "$q/month_counts.sql"; printf ';\n'
  printf '%s\n' "PREPARE reporting(bigint,integer) AS "
  cat "$q/reporting.sql"; printf ';\n'
  printf '%s\n' "SELECT 'PAGE_ONE';" "EXECUTE profiles(30,2027,'',1);" "SELECT 'PAGE_TWO';" \
    "EXECUTE profiles(30,2027,'00000000-0000-4000-8000-000000000001',1);" \
    "SELECT 'OTHER_ROOM';" "EXECUTE profiles(31,2027,'',100);" \
    "SELECT 'COUNTS';" "EXECUTE months(30,2027);" \
    "SELECT 'REPORTING';" "EXECUTE reporting(30,2027);" \
    "SELECT 'FINISH';" 'ROLLBACK;' 'SELECT count(*) FROM aureka_quality_v1.indicator_profile;'
} | "${PSQL[@]}")"
export ACTUAL="$actual"
python3 - <<'PY'
import json
import os

lines = os.environ["ACTUAL"].splitlines()
assert lines[0] == "0", lines
assert lines[-1] == "0", lines
def between(a, b):
    return lines[lines.index(a) + 1:lines.index(b)]
def row(a, b, cursor=None):
    values = between(a, b)
    assert len(values) == 1, values
    if cursor is not None:
        body, returned = values[0].rsplit("|", 1)
        assert returned == cursor, returned
    else:
        body = values[0]
    return json.loads(body)
p = row("PAGE_ONE", "PAGE_TWO", "00000000-0000-4000-8000-000000000001")
assert p["code"] == "SYN-A" and p["target_value"] == 98.5 and p["profile_year"] == 2027
p = row("PAGE_TWO", "OTHER_ROOM", "00000000-0000-4000-8000-000000000002")
assert p["code"] == "SYN-B" and p["target_value"] == "minimum"
assert not between("OTHER_ROOM", "COUNTS"), lines
assert row("COUNTS", "REPORTING") == dict(room_id=30, month=1, measurement_grain="monthly", total=3)
assert row("REPORTING", "FINISH") == dict(room_id=30, month=1, total=3, latest_report_at="2027-02-01T01:10:00.000000Z", latest_period="2027-01-01")
PY
# Verify the granted role does not have write privileges without attempting a write.
test "$("${PSQL[@]}" -c "SELECT NOT has_table_privilege(current_user,'aureka_quality_v1.indicator_profile','INSERT,UPDATE,DELETE,TRUNCATE')")" = t
