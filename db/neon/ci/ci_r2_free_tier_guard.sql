-- Disposable superuser fixture only. Production has no runtime grants.
\set ON_ERROR_STOP on
DO $$
BEGIN
    IF (SELECT allowed FROM aureka_r2_quota.reserve('get',0)) THEN
        RAISE EXCEPTION 'Missing baseline must deny';
    END IF;
END $$;
INSERT INTO aureka_r2_quota.account_guard
(period_start,period_end,verified_at,enabled,reserved_bytes,class_a,class_b)
VALUES (now()-interval '1 day',now()+interval '1 day',now(),true,7999999999,799999,7999999);
DO $$
BEGIN
    IF NOT (SELECT allowed AND warning FROM aureka_r2_quota.reserve('put_standard',1)) THEN
        RAISE EXCEPTION 'Upload/warning mismatch';
    END IF;
    IF NOT (SELECT allowed AND warning FROM aureka_r2_quota.reserve('get',0)) THEN
        RAISE EXCEPTION 'Read/warning mismatch';
    END IF;
    IF (SELECT allowed FROM aureka_r2_quota.reserve('put_standard',0))
       OR (SELECT allowed FROM aureka_r2_quota.reserve('put_standard',52428801))
       OR (SELECT allowed FROM aureka_r2_quota.reserve('copy',0))
       OR (SELECT allowed FROM aureka_r2_quota.reserve('put_ia',1))
       OR (SELECT allowed FROM aureka_r2_quota.reserve('get',1))
       OR (SELECT allowed FROM aureka_r2_quota.reserve(NULL,0)) THEN
        RAISE EXCEPTION 'Invalid request allowed';
    END IF;
END $$;
UPDATE aureka_r2_quota.account_guard SET class_a=900000,class_b=9000000,reserved_bytes=9000000000;
DO $$
BEGIN
    IF (SELECT allowed FROM aureka_r2_quota.reserve('list',0))
       OR (SELECT allowed FROM aureka_r2_quota.reserve('head',0))
       OR (SELECT allowed FROM aureka_r2_quota.reserve('put_standard',1)) THEN
        RAISE EXCEPTION 'Quota exceeded';
    END IF;
END $$;
UPDATE aureka_r2_quota.account_guard SET enabled=false,class_a=0,class_b=0,reserved_bytes=0;
DO $$ BEGIN
    IF (SELECT allowed FROM aureka_r2_quota.reserve('get',0)) THEN
        RAISE EXCEPTION 'Disabled guard allowed';
    END IF;
END $$;
UPDATE aureka_r2_quota.account_guard SET enabled=true,verified_at=now()-interval '25 hours',period_start=now()-interval '2 days';
DO $$ BEGIN
    IF (SELECT allowed FROM aureka_r2_quota.reserve('get',0)) THEN
        RAISE EXCEPTION 'Stale reconciliation allowed';
    END IF;
END $$;
UPDATE aureka_r2_quota.account_guard SET verified_at=now(),period_end=now()+interval '1 minute';
DO $$ BEGIN
    IF (SELECT allowed FROM aureka_r2_quota.reserve('get',0)) THEN
        RAISE EXCEPTION 'Period boundary allowed';
    END IF;
END $$;
UPDATE aureka_r2_quota.account_guard SET period_end=now()+interval '1 day',class_a=899999;
-- Concurrent check follows from Python. Exactly one remaining Class A slot.
