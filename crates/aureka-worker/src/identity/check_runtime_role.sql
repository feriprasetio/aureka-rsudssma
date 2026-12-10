SELECT NOT r.rolsuper AND NOT r.rolbypassrls AND NOT r.rolcreaterole
       AND pg_has_role(current_user, 'aureka_identity_reader', 'USAGE')
       AND count(c.oid) = 6
       AND bool_and(c.relrowsecurity AND c.relforcerowsecurity
                    AND NOT pg_has_role(current_user, c.relowner, 'MEMBER'))
FROM pg_roles r
CROSS JOIN pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE r.rolname = current_user AND c.relkind = 'r' AND (
    (n.nspname = 'aureka_auth' AND c.relname IN ('auth_users', 'sessions'))
    OR (n.nspname = 'aureka_system' AND c.relname IN ('user_profiles', 'app_roles', 'user_room_assignments'))
    OR (n.nspname = 'public' AND c.relname = 'master_rooms')
)
GROUP BY r.rolsuper, r.rolbypassrls, r.rolcreaterole
