"""Database-side session and scope regression; no live identities or secrets."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PSQL = ["psql", "-XqAt", "-h", "127.0.0.1", "-U", "postgres", "-d", "aureka_ci",
        "-v", "ON_ERROR_STOP=1"]

def read(name):
    return (ROOT / name).read_text()

def identifier(series, i):
    return f"00000000-0000-4000-8000-{series:04d}{i:08d}"

def values(items):
    return ",".join(items)

u = lambda i: identifier(1, i)
s = lambda i: identifier(2, i)
r = lambda i: identifier(3, i)
sql = [
    "DO $$ BEGIN IF current_database() <> 'aureka_ci' THEN RAISE EXCEPTION 'requires disposable CI'; END IF; END $$;",
    "CREATE ROLE aureka_ci_session_runtime NOLOGIN;",
    "GRANT aureka_identity_reader TO aureka_ci_session_runtime;",
    "INSERT INTO public.master_rooms (id,code,name,sort_order,is_active) OVERRIDING SYSTEM VALUE "
    "VALUES (30,'SYN30','Synthetic Room 30',30,true),(31,'SYN31','Synthetic Room 31',31,true),"
    "(32,'SYN32','Synthetic Room 32',32,false),(33,'SYN33','Synthetic Room 33',33,true);",
    "INSERT INTO aureka_system.app_roles (id,code,name,is_active) VALUES " + values(
        f"('{r(i)}','{role}','{role}',{active})" for i, role, active in (
            (1, "PIC", True), (2, "ADMIN", True), (3, "PMKP", True),
            (4, "UNKNOWN_FIXTURE", True), (5, "KABID", False), (6, "DIREKTUR", True)
        )) + ";",
    "INSERT INTO aureka_auth.auth_users (id,disabled_at) VALUES " + values(
        f"('{u(i)}',{'now()' if i == 5 else 'NULL'})" for i in range(1, 12)) + ";",
    "INSERT INTO aureka_system.user_profiles "
    "(user_id,full_name,primary_room_id,role_id,is_active,must_change_password,deactivated_at) VALUES " + values(
        f"('{u(i)}','Synthetic',30,'{r(role)}',{is_active},{rotation},{deactivated})"
        for i, role, is_active, rotation, deactivated in (
            (1, 1, True, False, "NULL"), (2, 2, True, False, "NULL"),
            (3, 3, True, False, "NULL"), (4, 1, True, True, "NULL"),
            (5, 1, True, False, "NULL"), (6, 1, False, False, "NULL"),
            (7, 1, True, False, "now()"), (8, 4, True, False, "NULL"),
            (9, 5, True, False, "NULL"), (10, 6, True, False, "NULL")
        )) + ";",
    "INSERT INTO aureka_system.user_room_assignments (user_id,room_id,is_active) VALUES "
    f"('{u(1)}',31,true),('{u(1)}',33,false),('{u(1)}',32,true);",
    "INSERT INTO aureka_auth.sessions (id,user_id,refresh_digest,created_at,expires_at,revoked_at) VALUES " + values(
        f"('{s(i)}','{u(subject)}',decode(repeat('{i:02x}',32),'hex'),{created},{expires},{revoked})"
        for i, subject, created, expires, revoked in [
            *((j, j, "now() - interval '1 day'", "now() + interval '1 day'", "NULL") for j in range(1, 12)),
            (12, 1, "now() - interval '1 day'", "now() + interval '1 day'", "now()"),
            (13, 1, "now() - interval '2 day'", "now() - interval '1 day'", "NULL"),
            (14, 1, "now() + interval '1 day'", "now() + interval '2 day'", "NULL"),
        ]) + ";",
    "SET ROLE aureka_ci_session_runtime;",
    "SELECT 'role|' || (" + read("crates/aureka-worker/src/identity/check_runtime_role.sql") + ")::text;",
    "SELECT 'no_secret_columns|' || (NOT has_column_privilege(current_user,'aureka_auth.auth_users','password_hash','SELECT') "
    "AND NOT has_column_privilege(current_user,'aureka_auth.sessions','refresh_digest','SELECT'))::text;",
    "SELECT 'no_session_without_context|' || count(*)::text FROM aureka_auth.sessions;",
    "PREPARE resolver(text,text,bigint) AS " + read("crates/aureka-worker/src/identity/resolve.sql") + ";",
]
cases = [
    ("assigned", 1, 1, 31, "PIC|30|f|t"), ("primary", 1, 1, 30, "PIC|30|f|t"),
    ("disabled_assignment", 1, 1, 33, "PIC|30|f|f"),
    ("disabled_unit", 1, 1, 32, "PIC|30|f|f"),
    ("admin", 2, 2, 33, "ADMIN|30|f|t"), ("pmkp", 3, 3, 33, "PMKP|30|f|t"),
    ("admin_disabled_unit", 2, 2, 32, "ADMIN|30|f|f"),
    ("wrong_room", 1, 1, 44, "PIC|30|f|f"), ("no_room", 1, 1, None, "PIC|30|f|f"),
    ("different_subject", 2, 1, 30, None), ("no_such_session", 1, 99, 30, None),
    ("rotation_required", 4, 4, 30, "PIC|30|t|f"),
    ("disabled_identity", 5, 5, 30, None), ("inactive_profile", 6, 6, 30, None),
    ("deactivated_profile", 7, 7, 30, None), ("unknown_role", 8, 8, 30, None),
    ("inactive_role", 9, 9, 30, None), ("no_profile", 11, 11, 30, None),
    ("director_not_global", 10, 10, 31, "DIREKTUR|30|f|f"),
    ("revoked", 1, 12, 30, None), ("expired", 1, 13, 30, None),
    ("not_yet_issued", 1, 14, 30, None),
]
for name, a, b, room, _ in cases:
    room_sql = "NULL" if room is None else str(room)
    room_context = "" if room is None else str(room)
    sql.extend([
        "BEGIN READ ONLY;",
        read("crates/aureka-worker/src/clear_probe_context.sql"),
        f"SET LOCAL app.current_user_id = '{u(a)}';",
        f"SET LOCAL app.current_session_id = '{s(b)}';",
        f"SET LOCAL app.current_unit_id = '{room_context}';",
        f"SELECT 'BEGIN:{name}';",
        f"EXECUTE resolver('{u(a)}','{s(b)}',{room_sql});",
        f"SELECT 'END:{name}';",
        "ROLLBACK;",
    ])
sql.append("SELECT 'no_session_after_rollback|' || count(*)::text FROM aureka_auth.sessions;")
out = subprocess.check_output(PSQL, input="\n".join(sql), text=True).splitlines()
assert out[:3] == ["role|true", "no_secret_columns|true", "no_session_without_context|0"], out[:3]
assert out[-1] == "no_session_after_rollback|0", out[-1]
for name, _, _, _, expectation in cases:
    actual = out[out.index(f"BEGIN:{name}") + 1:out.index(f"END:{name}")]
    assert actual == ([] if expectation is None else [expectation]), (name, actual, expectation)
print(f"{len(cases)}/{len(cases)} session/quality scope cases passed with real PostgreSQL")
