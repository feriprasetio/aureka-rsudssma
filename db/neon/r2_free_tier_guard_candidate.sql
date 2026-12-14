-- Candidate only. Apply in isolated CI, not the production database.
-- One account-level row; never infer the provider's period from the calendar.
-- A trusted operator loads a reconciled baseline and exact provider period.
BEGIN;
CREATE SCHEMA aureka_r2_quota;
REVOKE ALL ON SCHEMA aureka_r2_quota FROM PUBLIC;
CREATE TABLE aureka_r2_quota.account_guard (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    period_start timestamptz NOT NULL,
    period_end timestamptz NOT NULL CHECK (period_end > period_start),
    verified_at timestamptz NOT NULL,
    enabled boolean NOT NULL DEFAULT false,
    reserved_bytes bigint NOT NULL CHECK (reserved_bytes BETWEEN 0 AND 9000000000),
    class_a bigint NOT NULL CHECK (class_a BETWEEN 0 AND 900000),
    class_b bigint NOT NULL CHECK (class_b BETWEEN 0 AND 9000000),
    CHECK (verified_at >= period_start AND verified_at < period_end)
);
ALTER TABLE aureka_r2_quota.account_guard ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_r2_quota.account_guard FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_r2_quota.account_guard FROM PUBLIC;

-- Each call reserves exactly one provider operation. Commit BEFORE touching
-- R2. Never retry an R2 call without reserving again; no refund for errors.
-- Deletions never credit bytes; audited reconciliation is separate.
-- No multipart, copy, direct-client credentials, IA or unclassified operation.
-- SECURITY INVOKER, no runtime role/policy/grant in this candidate.
CREATE FUNCTION aureka_r2_quota.reserve(p_operation text, p_bytes bigint)
RETURNS TABLE(allowed boolean, warning boolean)
LANGUAGE plpgsql SECURITY INVOKER SET search_path TO ''
AS $$
DECLARE
    v_a bigint;
    v_b bigint;
    v_bytes bigint;
    v_now timestamptz := clock_timestamp();
    v_used aureka_r2_quota.account_guard%ROWTYPE;
BEGIN
    IF p_operation IS NULL OR p_bytes IS NULL THEN
        RETURN QUERY SELECT false, false;
        RETURN;
    END IF;
    CASE p_operation
        WHEN 'put_standard' THEN
            IF p_bytes < 1 OR p_bytes > 52428800 THEN
                RETURN QUERY SELECT false, false;
                RETURN;
            END IF;
            v_a := 1; v_b := 0; v_bytes := p_bytes;
        WHEN 'list' THEN
            IF p_bytes <> 0 THEN RETURN QUERY SELECT false, false; RETURN; END IF;
            v_a := 1; v_b := 0; v_bytes := 0;
        WHEN 'get', 'head' THEN
            IF p_bytes <> 0 THEN RETURN QUERY SELECT false, false; RETURN; END IF;
            v_a := 0; v_b := 1; v_bytes := 0;
        ELSE
            RETURN QUERY SELECT false, false;
            RETURN;
    END CASE;
    -- UPDATE locks the single row; PostgreSQL rechecks these predicates
    -- after waiting for concurrent reservations. There is no read-then-write.
    UPDATE aureka_r2_quota.account_guard AS g
       SET reserved_bytes = g.reserved_bytes + v_bytes,
           class_a = g.class_a + v_a,
           class_b = g.class_b + v_b
     WHERE g.singleton AND g.enabled
       AND v_now >= g.period_start
       AND v_now < g.period_end - interval '5 minutes'
       AND g.verified_at <= v_now
       AND g.verified_at >= v_now - interval '24 hours'
       AND g.reserved_bytes <= 9000000000 - v_bytes
       AND g.class_a <= 900000 - v_a
       AND g.class_b <= 9000000 - v_b
     RETURNING g.* INTO v_used;
    IF NOT FOUND THEN
        RETURN QUERY SELECT false, false;
        RETURN;
    END IF;
    RETURN QUERY SELECT true, (
        v_used.reserved_bytes >= 8000000000 OR
        v_used.class_a >= 800000 OR v_used.class_b >= 8000000
    );
END;
$$;
REVOKE ALL ON FUNCTION aureka_r2_quota.reserve(text,bigint) FROM PUBLIC;
COMMIT;
