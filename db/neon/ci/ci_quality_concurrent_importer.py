"""Test concurrent restricted import transactions in disposable PostgreSQL only."""
import os
import subprocess
import time

PSQL = ["psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1",
        "-p", "5432", "-U", "postgres", "-d", "aureka_ci"]
PREFIX = "SET SESSION AUTHORIZATION aureka_quality_concurrency_ci; "
REV = "a" * 40
STAMP = "2020-01-01T00:00:00Z"


def query(sql):
    return subprocess.check_output(PSQL, input=sql, text=True, timeout=15).strip()


def apply(batch, room=30, generation=1, total=7, stamp=STAMP):
    payload = (
        '{"counts":[{"room_id":%d,"month":2,"measurement_grain":"daily","total":%d}],'
        '"reporting":[]}' % (room, total)
    )
    return (
        "SELECT aureka_quality_v1.apply_aggregate_manifest("
        f"'00000000-0000-4000-8000-{batch:012d}',{room},2027,{generation},"
        f"'{REV}','{stamp}',true,'{payload}'::jsonb);"
    )


def launch(name, sql):
    env = {**os.environ, "PGAPPNAME": name}
    return subprocess.Popen(PSQL + ["-c", sql], env=env,
                            text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def wait_blocked(name, blocker):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        result = query(
            "SELECT count(*) FROM pg_stat_activity a JOIN pg_stat_activity b "
            "ON b.pid=ANY(pg_blocking_pids(a.pid)) "
            f"WHERE a.application_name='{name}' AND b.application_name='{blocker}' "
            "AND a.wait_event_type='Lock';"
        )
        if result == "1":
            return
        time.sleep(0.05)
    raise AssertionError(f"{name} did not demonstrably block on {blocker}")


def finish(p, expected=None, error=None):
    out, err = p.communicate(timeout=15)
    if error is None:
        assert p.returncode == 0 and expected in out.splitlines(), (out, err)
    else:
        assert p.returncode != 0 and error in err, (out, err)


def concurrent_case(name, first_sql, second_sql, expected, error=None, commit=True,
                    independent=None):
    # Hold the first transaction open via interactive psql; observe actual lock wait,
    # not arbitrary sleeps. Only release after the second is confirmed blocked.
    first = subprocess.Popen(PSQL, env={**os.environ, "PGAPPNAME": name + "_a"},
                             text=True, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    children = [first]
    try:
        first.stdin.write(PREFIX + "BEGIN; " + first_sql + "\n")
        first.stdin.flush()
        assert first.stdout.readline().strip() == "applied", name
        second = launch(name + "_b", PREFIX + second_sql)
        children.append(second)
        wait_blocked(name + "_b", name + "_a")
        if independent is not None:
            other = launch(name + "_other", PREFIX + independent)
            children.append(other)
            finish(other, "applied")
        first.stdin.write(("COMMIT;" if commit else "ROLLBACK;") + "\n\\q\n")
        first.stdin.flush()
        first.stdin.close()
        first.stdin = None
        first.wait(timeout=15)
        assert first.returncode == 0, first.stderr.read()
        finish(second, expected, error)
    finally:
        for child in children:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=5)


assert query("SELECT current_database() || ':' || current_user") == "aureka_ci:postgres"
query("CREATE ROLE aureka_quality_concurrency_ci LOGIN NOSUPERUSER NOBYPASSRLS "
      "NOCREATEROLE NOCREATEDB; GRANT aureka_quality_snapshot_importer "
      "TO aureka_quality_concurrency_ci;")
# Same batch and payload; only one committed journal row; independent unit progresses.
concurrent_case("same_batch", apply(301), apply(301), "already_applied",
                independent=apply(302, room=31))
# Competing batches at same generation: exactly one wins.
concurrent_case("same_generation", apply(303, generation=2, total=9,
                stamp="2020-01-02T00:00:00Z"),
                apply(304, generation=2, total=15, stamp="2020-01-02T00:00:00Z"),
                None, error="stale or noncontiguous snapshot")
# A rolled-back first writer leaves no journal/snapshot; the waiter may commit.
concurrent_case("rolled_back", apply(305, generation=3, total=21,
                stamp="2020-01-03T00:00:00Z"),
                apply(306, generation=3, total=22, stamp="2020-01-03T00:00:00Z"),
                "applied", commit=False)

assert query("SELECT string_agg(generation::text, ',' ORDER BY generation) "
             "FROM aureka_quality_v1.aggregate_snapshot_manifest "
             "WHERE room_id=30 AND profile_year=2027;") == "1,2,3"
assert query("SELECT total FROM aureka_quality_v1.month_count "
             "WHERE room_id=30 AND profile_year=2027 AND month=2;") == "22"
assert query("SELECT total FROM aureka_quality_v1.month_count "
             "WHERE room_id=31 AND profile_year=2027 AND month=2;") == "7"
assert query("SELECT count(*) FROM aureka_quality_v1.aggregate_snapshot_manifest "
             "WHERE batch_id IN ('00000000-0000-4000-8000-000000000304',"
             "'00000000-0000-4000-8000-000000000305');") == "0"
print("PASS: concurrent replay, competing generation, rollback waiter, independent room")
