-- Dedicated synthetic table only. A missing table/grant is a failed probe.
SELECT COALESCE((
    SELECT NOT r.rolsuper
       AND NOT r.rolbypassrls
       AND c.relrowsecurity
       AND c.relforcerowsecurity
       AND NOT pg_has_role(current_user, c.relowner, 'MEMBER')
       AND current_setting('transaction_read_only') = 'on'
       AND current_setting('row_security') = 'on'
       AND COALESCE(current_setting('request.jwt.claims', true), '') = '{}'
       AND COALESCE(current_setting('app.current_user_id', true), '') = ''
       AND COALESCE(current_setting('app.current_unit_id', true), '') = ''
       AND COALESCE(current_setting('app.current_role', true), '') = ''
    FROM pg_roles r
    CROSS JOIN pg_class c
    JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE r.rolname = current_user
      AND n.nspname = 'aureka_probe' AND c.relname = 'unit_probe'
      AND c.relkind = 'r'
), false)
AND NOT EXISTS (SELECT 1 FROM aureka_probe.unit_probe);
