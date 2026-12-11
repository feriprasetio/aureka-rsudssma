-- Must execute inside a read-only transaction; never accept caller identity.
SET LOCAL statement_timeout = '3s';
SET LOCAL row_security = on;
SELECT set_config('request.jwt.claims', '{}', true),
       set_config('app.current_access_digest', '', true),
       set_config('app.current_user_id', '', true),
       set_config('app.current_session_id', '', true),
       set_config('app.current_unit_id', '', true),
       set_config('app.current_role', '', true);
