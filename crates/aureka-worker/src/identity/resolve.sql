-- SQL backing for a cryptographically preverified UUID subject/session pair.
-- $1 subject, $2 access session ID, $3 optional requested unit. No hashes,
-- credentials, private profile fields, or unscoped room lists are returned.
SELECT app_role.code AS role_code, p.primary_room_id, p.must_change_password,
       (NOT p.must_change_password AND EXISTS (
           SELECT 1 FROM public.master_rooms r
           WHERE r.id = $3::bigint AND r.is_active AND (
               app_role.code IN ('ADMIN', 'PMKP')
               OR p.primary_room_id = r.id
               OR EXISTS (
                   SELECT 1 FROM aureka_system.user_room_assignments a
                   WHERE a.user_id = p.user_id AND a.room_id = r.id AND a.is_active
               )
           )
       )) AS quality_room_read
FROM aureka_auth.sessions s
JOIN aureka_auth.auth_users u ON u.id = s.user_id
JOIN aureka_system.user_profiles p ON p.user_id = u.id
JOIN aureka_system.app_roles app_role ON app_role.id = p.role_id
WHERE s.user_id = $1::text::uuid AND s.id = $2::text::uuid
  AND s.revoked_at IS NULL AND s.created_at <= statement_timestamp()
  AND s.expires_at > statement_timestamp()
  AND u.disabled_at IS NULL
  AND p.is_active AND p.deactivated_at IS NULL AND app_role.is_active
  AND app_role.code IN ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS','PIC','VALIDATOR')
