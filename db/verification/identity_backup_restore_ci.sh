#!/usr/bin/env bash
set -euo pipefail

container="${1:?Pass the disposable PostgreSQL CI container ID}"
source_db=aureka_backup_source
restored_db=aureka_backup_restored
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

postgres() {
    docker exec -i "$container" "$@"
}

sql() {
    local database=$1
    shift
    postgres psql -X -U aureka_ci -d "$database" -v ON_ERROR_STOP=1 "$@"
}

postgres createdb -U aureka_ci "$source_db"
postgres createdb -U aureka_ci -T template0 "$restored_db"
sql "$source_db" < db/migrations/0001_identity_foundation.sql
sql "$source_db" < db/migrations/0002_password_rotation_metadata.sql

sql "$source_db" <<'SQL'
BEGIN;
INSERT INTO public.master_rooms (code, name, sort_order)
VALUES ('SYNTHETIC', 'Synthetic room', 1);
INSERT INTO aureka_auth.auth_users (id)
VALUES ('00000000-0000-4000-8000-000000000001');
INSERT INTO aureka_system.app_roles (id, code, name)
VALUES ('00000000-0000-4000-8000-000000000002', 'synthetic', 'Synthetic role');
INSERT INTO aureka_system.user_profiles (
    user_id, full_name, primary_room_id, role_id, must_change_password_at
)
VALUES (
    '00000000-0000-4000-8000-000000000001', 'Synthetic user', 1,
    '00000000-0000-4000-8000-000000000002', TIMESTAMPTZ '2026-12-10 17:00+07'
);
INSERT INTO aureka_system.user_room_assignments (user_id, room_id)
VALUES ('00000000-0000-4000-8000-000000000001', 1);
INSERT INTO aureka_auth.sessions (user_id, refresh_digest, expires_at)
VALUES (
    '00000000-0000-4000-8000-000000000001',
    decode(repeat('ab', 32), 'hex'), now() + interval '1 day'
);
COMMIT;
SQL

postgres pg_dump -U aureka_ci --format=custom "$source_db" > "$scratch/identity.dump"
postgres pg_restore -U aureka_ci --single-transaction --exit-on-error \
    --dbname="$restored_db" < "$scratch/identity.dump"

# Dump both databases using the same psql restriction key. Compare the schema,
# owners, ACLs, constraints, sequence positions and synthetic rows without
# allowing a restore that produces only a partial database.
for database in "$source_db" "$restored_db"; do
    postgres pg_dump -U aureka_ci --restrict-key=AurekaSyntheticRestore "$database" \
        > "$scratch/$database.sql"
done
cmp "$scratch/$source_db.sql" "$scratch/$restored_db.sql"

sql "$restored_db" <<'SQL'
CREATE ROLE aureka_backup_probe NOLOGIN NOSUPERUSER NOBYPASSRLS;
GRANT USAGE ON SCHEMA aureka_system TO aureka_backup_probe;
GRANT SELECT ON aureka_system.user_profiles TO aureka_backup_probe;
SET ROLE aureka_backup_probe;
DO $$
BEGIN
    IF has_schema_privilege(current_user, 'aureka_auth', 'USAGE')
        OR has_table_privilege(current_user, 'public.master_rooms', 'SELECT')
        OR NOT row_security_active('aureka_system.user_profiles')
        OR EXISTS (SELECT 1 FROM aureka_system.user_profiles)
    THEN
        RAISE EXCEPTION 'restored identity database did not deny access';
    END IF;
END $$;
RESET ROLE;

DO $$
DECLARE room_id bigint;
BEGIN
    INSERT INTO public.master_rooms (code, name, sort_order)
    VALUES ('NEXT', 'Next synthetic room', 2)
    RETURNING id INTO room_id;
    IF room_id <> 2 THEN
        RAISE EXCEPTION 'restored room identity sequence expected 2, got %', room_id;
    END IF;
END $$;
SQL

echo 'Identity backup and restore verified with synthetic PostgreSQL data.'
