-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0009: Redesign Fullstack 3 Modul
-- 1. Monitoring Kinerja Unit (38 Unit x 12 Bulan + Lapor Nihil + Reminder Logs)
-- 2. Dokumen SPO Terkendali (Shared Index AUREKA+MANUAL, Revisions, Audit)
-- 3. Surat Keputusan / SK Direktur (Shared Index, Cascade SK->SPO, Audit)
--
-- SAFETY: 100% additive & idempotent. Zero DROP TABLE/COLUMN. Zero bytea files.
-- RLS + FORCE RLS enabled on all new tables. SECURITY DEFINER RPCs.
-- ============================================================================

BEGIN;

CREATE SCHEMA IF NOT EXISTS aureka_quality;
CREATE SCHEMA IF NOT EXISTS aureka_worksheets;

-- ----------------------------------------------------------------------------
-- 1. MODUL 1: MONITORING KINERJA UNIT (Audit Trail Pengingat & Lapor Nihil IKP)
-- ----------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS aureka_quality.unit_reminder_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    unit_id TEXT NOT NULL,
    room_id BIGINT,
    period_year INT NOT NULL,
    period_month INT NOT NULL CHECK (period_month BETWEEN 1 AND 12),
    report_type TEXT NOT NULL DEFAULT 'ALL',
    channel TEXT NOT NULL DEFAULT 'INTERNAL',
    sent_by TEXT NOT NULL,
    message TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_unit_reminder_logs_period
    ON aureka_quality.unit_reminder_logs (period_year, period_month, unit_id);

ALTER TABLE aureka_quality.unit_reminder_logs ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.unit_reminder_logs FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.unit_reminder_logs FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality'
          AND tablename = 'unit_reminder_logs'
          AND policyname = 'unit_reminder_logs_runtime_all'
    ) THEN
        CREATE POLICY unit_reminder_logs_runtime_all
            ON aureka_quality.unit_reminder_logs
            FOR ALL TO aureka_worksheet_runtime
            USING (true) WITH CHECK (true);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS aureka_quality.ikp_nihil_reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    room_id BIGINT NOT NULL,
    period_year INT NOT NULL,
    period_month INT NOT NULL CHECK (period_month BETWEEN 1 AND 12),
    reported_by TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (room_id, period_year, period_month)
);

ALTER TABLE aureka_quality.ikp_nihil_reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.ikp_nihil_reports FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.ikp_nihil_reports FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality'
          AND tablename = 'ikp_nihil_reports'
          AND policyname = 'ikp_nihil_reports_runtime_all'
    ) THEN
        CREATE POLICY ikp_nihil_reports_runtime_all
            ON aureka_quality.ikp_nihil_reports
            FOR ALL TO aureka_worksheet_runtime
            USING (true) WITH CHECK (true);
    END IF;
END $$;

-- ----------------------------------------------------------------------------
-- 2. MODUL 2: DOKUMEN SPO TERKENDALI (Zero Binary Storage, Shared Sequence)
-- ----------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS aureka_quality.spo_documents (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tahun INT NOT NULL,
    nomor_urut INT NULL,
    nomor_dokumen TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'AUREKA' CHECK (source IN ('AUREKA', 'MANUAL')),
    kategori TEXT NOT NULL DEFAULT 'PELAYANAN' CHECK (kategori IN ('PELAYANAN', 'MANAJEMEN')),
    judul TEXT NOT NULL,
    unit_pemilik TEXT NOT NULL DEFAULT 'RSUD SSMA',
    bidang TEXT NOT NULL DEFAULT 'Bidang Pelayanan Medik dan Keperawatan',
    no_revisi TEXT NOT NULL DEFAULT '00',
    tanggal_terbit DATE,
    tanggal_tinjau_ulang DATE,
    pengertian TEXT NOT NULL DEFAULT '',
    tujuan TEXT NOT NULL DEFAULT '',
    kebijakan TEXT NOT NULL DEFAULT '',
    linked_sk_ids JSONB NOT NULL DEFAULT '[]'::jsonb,
    prosedur_steps JSONB NOT NULL DEFAULT '[]'::jsonb,
    unit_terkait JSONB NOT NULL DEFAULT '[]'::jsonb,
    penandatangan_snapshot JSONB NOT NULL DEFAULT '{}'::jsonb,
    status TEXT NOT NULL DEFAULT 'DRAFT',
    needs_revision_reason TEXT NULL,
    created_by TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_spo_year_seq
    ON aureka_quality.spo_documents (tahun, nomor_urut)
    WHERE nomor_urut IS NOT NULL AND status <> 'ARSIP_REVISI';

CREATE INDEX IF NOT EXISTS idx_spo_documents_tahun_status
    ON aureka_quality.spo_documents (tahun DESC, nomor_urut ASC NULLS LAST, status);

ALTER TABLE aureka_quality.spo_documents ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.spo_documents FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.spo_documents FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality'
          AND tablename = 'spo_documents'
          AND policyname = 'spo_documents_runtime_all'
    ) THEN
        CREATE POLICY spo_documents_runtime_all
            ON aureka_quality.spo_documents
            FOR ALL TO aureka_worksheet_runtime
            USING (true) WITH CHECK (true);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS aureka_quality.spo_revisions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    spo_id UUID NOT NULL REFERENCES aureka_quality.spo_documents(id) ON DELETE CASCADE,
    no_revisi TEXT NOT NULL,
    snapshot JSONB NOT NULL,
    archived_by TEXT,
    archived_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE aureka_quality.spo_revisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.spo_revisions FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.spo_revisions FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality'
          AND tablename = 'spo_revisions'
          AND policyname = 'spo_revisions_runtime_all'
    ) THEN
        CREATE POLICY spo_revisions_runtime_all
            ON aureka_quality.spo_revisions
            FOR ALL TO aureka_worksheet_runtime
            USING (true) WITH CHECK (true);
    END IF;
END $$;

-- ----------------------------------------------------------------------------
-- 3. MODUL 3: SURAT KEPUTUSAN (SK) DIREKTUR (Zero Binary Storage, Cascade)
-- ----------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS aureka_quality.sk_documents (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tahun INT NOT NULL,
    nomor_urut INT NULL,
    nomor_sk TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'AUREKA' CHECK (source IN ('AUREKA', 'MANUAL')),
    kategori TEXT NOT NULL DEFAULT 'MANAJEMEN' CHECK (kategori IN ('PELAYANAN', 'MANAJEMEN')),
    jenis_sk TEXT NOT NULL DEFAULT 'Kebijakan & Penetapan',
    tentang TEXT NOT NULL,
    unit_pemilik TEXT NOT NULL DEFAULT 'RSUD SSMA',
    tanggal_penetapan DATE,
    berlaku_tahunan BOOLEAN NOT NULL DEFAULT false,
    revokes_sk_id UUID NULL,
    revoked_by_sk_nomor TEXT NULL,
    menimbang JSONB NOT NULL DEFAULT '[]'::jsonb,
    mengingat JSONB NOT NULL DEFAULT '[]'::jsonb,
    diktum JSONB NOT NULL DEFAULT '[]'::jsonb,
    has_lampiran BOOLEAN NOT NULL DEFAULT false,
    lampiran_judul TEXT NOT NULL DEFAULT '',
    lampiran_rows JSONB NOT NULL DEFAULT '[]'::jsonb,
    penandatangan_snapshot JSONB NOT NULL DEFAULT '{}'::jsonb,
    status TEXT NOT NULL DEFAULT 'DRAFT',
    created_by TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_sk_year_seq
    ON aureka_quality.sk_documents (tahun, nomor_urut)
    WHERE nomor_urut IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_sk_documents_tahun_status
    ON aureka_quality.sk_documents (tahun DESC, nomor_urut ASC NULLS LAST, status);

ALTER TABLE aureka_quality.sk_documents ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.sk_documents FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.sk_documents FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality'
          AND tablename = 'sk_documents'
          AND policyname = 'sk_documents_runtime_all'
    ) THEN
        CREATE POLICY sk_documents_runtime_all
            ON aureka_quality.sk_documents
            FOR ALL TO aureka_worksheet_runtime
            USING (true) WITH CHECK (true);
    END IF;
END $$;

-- ----------------------------------------------------------------------------
-- 4. RPC MODUL 1: MONITORING KINERJA UNIT (38 UNIT x 12 BULAN)
-- ----------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION aureka_quality.get_unit_reporting_compliance(
    p_year INT,
    p_report_type TEXT DEFAULT 'ALL'
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_year INT := CASE WHEN p_year BETWEEN 2024 AND 2030 THEN p_year ELSE 2026 END;
    v_type TEXT := upper(coalesce(NULLIF(btrim(p_report_type), ''), 'ALL'));
    v_cutoff INT := 5;
    v_now_date DATE := (now() AT TIME ZONE 'Asia/Pontianak')::date;
    v_units jsonb := '[]'::jsonb;
    v_monthly jsonb := '[]'::jsonb;
BEGIN
    SELECT coalesce(
        CASE
            WHEN s.key = 'logbook_deadline_day' AND (s.value_json#>>'{}') ~ '^[0-9]+$'
                THEN NULLIF((s.value_json#>>'{}')::INT, 0)
            WHEN jsonb_typeof(s.value_json) = 'object' AND (s.value_json->>'reporting_cutoff_day') ~ '^[0-9]+$'
                THEN NULLIF((s.value_json->>'reporting_cutoff_day')::INT, 0)
            WHEN jsonb_typeof(s.value_json) = 'object' AND (s.value_json->>'cutoff_day') ~ '^[0-9]+$'
                THEN NULLIF((s.value_json->>'cutoff_day')::INT, 0)
            ELSE 5
        END,
        5
    )
      INTO v_cutoff
      FROM aureka_auth.system_settings s
     WHERE s.key IN ('logbook_deadline_day', 'hospital_profile', 'reporting_policy', 'system_config')
     ORDER BY CASE WHEN s.key = 'logbook_deadline_day' THEN 0 ELSE 1 END, s.updated_at DESC
     LIMIT 1;
    v_cutoff := greatest(1, least(coalesce(v_cutoff, 5), 28));

    WITH rooms AS (
        SELECT
            m.id AS room_id,
            coalesce(m.code, 'R' || lpad(m.id::text, 2, '0')) AS code,
            m.name,
            'PIC ' || m.name AS pic,
            CASE
                WHEN lower(m.name) ~ '(tu|tata usaha|keuangan|umum|sdm|kepegawaian|perencanaan|humas|pemasaran|diklat|rekam medis|it|simrs)'
                     AND lower(m.name) ~ '(umum|tu|keuangan|sdm|kepegawaian|perencanaan)'
                    THEN 'Bagian Umum'
                WHEN lower(m.name) ~ '(mutu|pmkp|humas|pemasaran|diklat|pengembangan|komite)'
                    THEN 'Bidang Pengembangan dan Pengendalian Mutu, Pemasaran dan Hubungan Masyarakat'
                WHEN lower(m.name) ~ '(lab|radiologi|farmasi|gizi|cssd|laundry|ipsrs|kesling|rekam medis|bank darah|fisioterapi|rehab|penunjang)'
                    THEN 'Bidang Penunjang Medik dan Non Medik'
                ELSE 'Bidang Pelayanan Medik dan Keperawatan'
            END AS bidang
          FROM public.master_rooms m
         WHERE m.id BETWEEN 1 AND 38
    ),
    q_sub AS (
        SELECT
            q.room_id,
            EXTRACT(MONTH FROM coalesce(q.record_date, q.period_start, q.created_at::date))::INT AS m,
            count(q.id)::INT AS entries,
            max(q.created_at) AS last_submitted_at,
            bool_or(upper(coalesce(q.status, '')) IN ('READY', 'FINAL', 'VALIDATED', 'APPROVED', 'SUBMITTED', 'ACTIVE')) AS is_final
          FROM aureka_quality.quality_records q
         WHERE q.archived_at IS NULL
           AND EXTRACT(YEAR FROM coalesce(q.record_date, q.period_start, q.created_at::date))::INT = v_year
         GROUP BY 1, 2
    ),
    ikp_nihil AS (
        SELECT room_id, period_month AS m, submitted_at
          FROM aureka_quality.ikp_nihil_reports
         WHERE period_year = v_year
    ),
    rem AS (
        SELECT room_id, count(*)::INT AS reminder_count
          FROM aureka_quality.unit_reminder_logs
         WHERE period_year = v_year
         GROUP BY 1
    ),
    qual_ach AS (
        SELECT
            p.room_id,
            count(r.id) FILTER (WHERE r.response_code = 1)::NUMERIC AS c1,
            count(r.id) FILTER (WHERE r.response_code IN (1, 2, 3))::NUMERIC AS den
          FROM aureka_quality.indicator_profiles p
          JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
          JOIN aureka_quality.quality_records q ON q.id = r.record_id AND q.archived_at IS NULL
         WHERE p.profile_year = v_year AND p.is_active
         GROUP BY 1
    ),
    cells AS (
        SELECT
            rm.room_id,
            rm.code,
            rm.name,
            rm.pic,
            rm.bidang,
            gs.m,
            coalesce(qs.entries, 0) + CASE WHEN ikn.room_id IS NOT NULL THEN 1 ELSE 0 END AS entries,
            coalesce(qs.last_submitted_at, ikn.submitted_at) AS submitted_at,
            CASE
                WHEN coalesce(qs.entries, 0) = 0 AND ikn.room_id IS NULL THEN
                    CASE
                        WHEN v_now_date <= (make_date(v_year, gs.m, 1) + interval '1 month' + (v_cutoff - 1) * interval '1 day')::date
                            THEN 'belum_jatuh_tempo'
                        ELSE 'belum_lapor'
                    END
                WHEN v_type = 'IKP' AND ikn.room_id IS NOT NULL THEN 'tepat_waktu'
                WHEN coalesce(qs.entries, 0) > 0 AND NOT coalesce(qs.is_final, true) THEN 'draft'
                WHEN (coalesce(qs.last_submitted_at, ikn.submitted_at) AT TIME ZONE 'Asia/Pontianak')::date
                     <= (make_date(v_year, gs.m, 1) + interval '1 month' + (v_cutoff - 1) * interval '1 day')::date
                    THEN 'tepat_waktu'
                ELSE 'terlambat'
            END AS cell_status,
            GREATEST(
                0,
                coalesce(
                    ((coalesce(qs.last_submitted_at, ikn.submitted_at) AT TIME ZONE 'Asia/Pontianak')::date
                     - (make_date(v_year, gs.m, 1) + interval '1 month' + (v_cutoff - 1) * interval '1 day')::date),
                    0
                )
            )::INT AS delay_days
          FROM rooms rm
          CROSS JOIN generate_series(1, 12) AS gs(m)
          LEFT JOIN q_sub qs ON qs.room_id = rm.room_id AND qs.m = gs.m
          LEFT JOIN ikp_nihil ikn ON ikn.room_id = rm.room_id AND ikn.m = gs.m
    ),
    unit_agg AS (
        SELECT
            c.room_id,
            c.code,
            c.name,
            c.pic,
            c.bidang,
            count(*) FILTER (WHERE c.cell_status IN ('tepat_waktu', 'terlambat'))::INT AS reported_months,
            count(*) FILTER (WHERE c.cell_status = 'tepat_waktu')::INT AS ontime_months,
            count(*) FILTER (WHERE c.cell_status <> 'belum_jatuh_tempo')::INT AS elapsed_months,
            jsonb_agg(
                jsonb_build_object(
                    'month', c.m,
                    'status', c.cell_status,
                    'entries', c.entries,
                    'submitted_at', c.submitted_at,
                    'delay_days', c.delay_days
                ) ORDER BY c.m
            ) AS months
          FROM cells c
         GROUP BY 1, 2, 3, 4, 5
    )
    SELECT coalesce(jsonb_agg(
        jsonb_build_object(
            'room_id', u.room_id,
            'code', u.code,
            'name', u.name,
            'pic', u.pic,
            'bidang', u.bidang,
            'reported_months', u.reported_months,
            'ontime_months', u.ontime_months,
            'elapsed_months', u.elapsed_months,
            'compliance_pct', coalesce(round((u.reported_months::numeric / NULLIF(u.elapsed_months, 0)::numeric) * 100.0, 1), 0.0),
            'quality_achievement_pct', coalesce(round((qa.c1 / NULLIF(qa.den, 0)) * 100.0, 1), 0.0),
            'streak_months', u.ontime_months,
            'reminder_count', coalesce(r.reminder_count, 0),
            'months', u.months
        ) ORDER BY u.room_id
    ), '[]'::jsonb)
      INTO v_units
      FROM unit_agg u
      LEFT JOIN rem r ON r.room_id = u.room_id
      LEFT JOIN qual_ach qa ON qa.room_id = u.room_id;

    SELECT coalesce(jsonb_agg(
        jsonb_build_object(
            'month', m,
            'pct', coalesce(
                round(
                    (SELECT count(*)::numeric FROM jsonb_array_elements(v_units) el
                      WHERE (el->'months'->(m - 1)->>'status') IN ('tepat_waktu', 'terlambat'))
                    / NULLIF(jsonb_array_length(v_units), 0) * 100.0,
                    1
                ), 0.0
            )
        ) ORDER BY m
    ), '[]'::jsonb)
      INTO v_monthly
      FROM generate_series(1, 12) AS m;

    RETURN jsonb_build_object(
        'year', v_year,
        'report_type', v_type,
        'cutoff_day', v_cutoff,
        'monthly_rates', v_monthly,
        'units', v_units
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_unit_reporting_compliance(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year INT := CASE WHEN (p_payload->>'year') ~ '^[0-9]{4}$' THEN (p_payload->>'year')::INT
                       WHEN (p_payload->>'profile_year') ~ '^[0-9]{4}$' THEN (p_payload->>'profile_year')::INT
                       ELSE 2026 END;
    v_type TEXT := coalesce(NULLIF(btrim(p_payload->>'report_type'), ''), 'ALL');
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    RETURN jsonb_build_object(
        'status', 200,
        'data', aureka_quality.get_unit_reporting_compliance(v_year, v_type)
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_unit_reminder_send(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_unit_id TEXT := coalesce(NULLIF(btrim(p_payload->>'unit_id'), ''), '');
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::BIGINT ELSE NULL END;
    v_year INT := CASE WHEN (p_payload->>'period_year') ~ '^[0-9]{4}$' THEN (p_payload->>'period_year')::INT ELSE 2026 END;
    v_month INT := CASE WHEN (p_payload->>'period_month') ~ '^[0-9]+$' THEN greatest(1, least((p_payload->>'period_month')::INT, 12)) ELSE EXTRACT(MONTH FROM now())::INT END;
    v_type TEXT := coalesce(NULLIF(btrim(p_payload->>'report_type'), ''), 'ALL');
    v_msg TEXT := coalesce(NULLIF(btrim(p_payload->>'message'), ''), 'Mohon segera melengkapi pelaporan bulanan unit sebelum batas cut-off.');
    v_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_unit_id = '' AND v_room_id IS NULL THEN
        RETURN '{"status":400,"error":"unit_id wajib diisi"}'::jsonb;
    END IF;

    INSERT INTO aureka_quality.unit_reminder_logs (
        unit_id, room_id, period_year, period_month, report_type, channel, sent_by, message
    ) VALUES (
        coalesce(NULLIF(v_unit_id, ''), 'R' || v_room_id::text),
        v_room_id, v_year, v_month, v_type, 'INTERNAL', ctx.actor_id::text, v_msg
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_id,
        'message', 'Pengingat pelaporan berhasil dikirim dan dicatat ke log audit.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ikp_nihil_submit(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::BIGINT ELSE NULL END;
    v_year INT := CASE WHEN (p_payload->>'period_year') ~ '^[0-9]{4}$' THEN (p_payload->>'period_year')::INT ELSE 2026 END;
    v_month INT := CASE WHEN (p_payload->>'period_month') ~ '^[0-9]+$' THEN greatest(1, least((p_payload->>'period_month')::INT, 12)) ELSE EXTRACT(MONTH FROM now())::INT END;
    v_notes TEXT := coalesce(p_payload->>'notes', 'Lapor Nihil: tidak ada insiden keselamatan pasien pada periode ini.');
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    v_room_id := coalesce(v_room_id, ctx.primary_room_id);
    IF v_room_id IS NULL THEN RETURN '{"status":400,"error":"room_id wajib diisi"}'::jsonb; END IF;

    INSERT INTO aureka_quality.ikp_nihil_reports (room_id, period_year, period_month, reported_by, notes)
    VALUES (v_room_id, v_year, v_month, ctx.actor_id::text, v_notes)
    ON CONFLICT (room_id, period_year, period_month)
    DO UPDATE SET notes = EXCLUDED.notes, submitted_at = now();

    RETURN jsonb_build_object('status', 200, 'message', 'Laporan IKP Nihil berhasil tercatat.');
END
$fn$;

-- ----------------------------------------------------------------------------
-- 5. RPC MODUL 2: DOKUMEN SPO TERKENDALI
-- ----------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_spo_documents_list(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year INT := CASE WHEN (p_payload->>'tahun') ~ '^[0-9]{4}$' THEN (p_payload->>'tahun')::INT ELSE NULL END;
    v_rows jsonb := '[]'::jsonb;
    v_gaps jsonb := '[]'::jsonb;
    v_kpi jsonb := '{}'::jsonb;
    v_director jsonb := jsonb_build_object(
        'name', 'dr. Eva Nurfarihah, Sp.THT-KL, M.Kes',
        'name_plain', 'EVA NURFARIHAH',
        'nip', '197405272002122001'
    );
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(to_jsonb(s) ORDER BY s.tahun DESC, s.nomor_urut ASC NULLS LAST, s.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.spo_documents s
     WHERE s.status <> 'ARSIP_REVISI'
       AND (v_year IS NULL OR s.tahun = v_year);

    WITH seq_bounds AS (
        SELECT tahun, max(nomor_urut) AS max_seq
          FROM aureka_quality.spo_documents
         WHERE nomor_urut IS NOT NULL AND status <> 'ARSIP_REVISI'
           AND (v_year IS NULL OR tahun = v_year)
         GROUP BY tahun
    ),
    missing AS (
        SELECT b.tahun, gs.seq
          FROM seq_bounds b
          CROSS JOIN LATERAL generate_series(1, b.max_seq) AS gs(seq)
         WHERE NOT EXISTS (
             SELECT 1 FROM aureka_quality.spo_documents s
              WHERE s.tahun = b.tahun AND s.nomor_urut = gs.seq AND s.status <> 'ARSIP_REVISI'
         )
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object('tahun', tahun, 'nomor_urut', seq, 'label', lpad(seq::text, 3, '0')) ORDER BY tahun DESC, seq ASC), '[]'::jsonb)
      INTO v_gaps
      FROM missing;

    SELECT jsonb_build_object(
        'total_berlaku', count(*) FILTER (WHERE status = 'BERLAKU'),
        'pelayanan', count(*) FILTER (WHERE kategori = 'PELAYANAN' AND status <> 'ARSIP_REVISI'),
        'manajemen', count(*) FILTER (WHERE kategori = 'MANAJEMEN' AND status <> 'ARSIP_REVISI'),
        'perlu_tinjau', count(*) FILTER (
            WHERE status = 'PERLU_REVISI'
               OR (tanggal_tinjau_ulang IS NOT NULL AND tanggal_tinjau_ulang <= (current_date + interval '90 days')::date)
        )
    )
      INTO v_kpi
      FROM aureka_quality.spo_documents
     WHERE status <> 'ARSIP_REVISI'
       AND (v_year IS NULL OR tahun = v_year);

    RETURN jsonb_build_object(
        'status', 200,
        'rows', v_rows,
        'gaps', v_gaps,
        'kpi', v_kpi,
        'director_profile', v_director
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_spo_documents_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id UUID := CASE WHEN (p_payload->>'id') ~ '^[0-9a-fA-F-]{36}$' THEN (p_payload->>'id')::UUID ELSE NULL END;
    v_tahun INT := CASE WHEN (p_payload->>'tahun') ~ '^[0-9]{4}$' THEN (p_payload->>'tahun')::INT ELSE EXTRACT(YEAR FROM current_date)::INT END;
    v_source TEXT := CASE WHEN upper(coalesce(p_payload->>'source', 'AUREKA')) = 'MANUAL' THEN 'MANUAL' ELSE 'AUREKA' END;
    v_kategori TEXT := CASE WHEN upper(coalesce(p_payload->>'kategori', 'PELAYANAN')) = 'MANAJEMEN' THEN 'MANAJEMEN' ELSE 'PELAYANAN' END;
    v_judul TEXT := btrim(coalesce(p_payload->>'judul', ''));
    v_unit TEXT := coalesce(NULLIF(btrim(p_payload->>'unit_pemilik'), ''), 'RSUD SSMA');
    v_bidang TEXT := coalesce(NULLIF(btrim(p_payload->>'bidang'), ''), 'Bidang Pelayanan Medik dan Keperawatan');
    v_revisi TEXT := coalesce(NULLIF(btrim(p_payload->>'no_revisi'), ''), '00');
    v_status TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'status'), ''), 'DRAFT'));
    v_req_seq INT := CASE WHEN (p_payload->>'nomor_urut') ~ '^[0-9]+$' THEN (p_payload->>'nomor_urut')::INT ELSE NULL END;
    v_create_rev BOOLEAN := coalesce((p_payload->>'create_revision')::BOOLEAN, false);
    v_terbit DATE := CASE WHEN (p_payload->>'tanggal_terbit') ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' THEN (p_payload->>'tanggal_terbit')::DATE ELSE current_date END;
    v_tinjau DATE := (v_terbit + interval '3 years')::DATE;
    v_seq INT;
    v_nomor TEXT;
    v_old record;
    v_saved_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_judul = '' THEN RETURN '{"status":400,"error":"Judul SPO wajib diisi."}'::jsonb; END IF;

    IF v_id IS NOT NULL AND v_create_rev THEN
        SELECT * INTO v_old FROM aureka_quality.spo_documents WHERE id = v_id;
        IF v_old.id IS NOT NULL THEN
            INSERT INTO aureka_quality.spo_revisions (spo_id, no_revisi, snapshot, archived_by)
            VALUES (v_old.id, v_old.no_revisi, to_jsonb(v_old), ctx.actor_id::text);
            v_revisi := lpad((coalesce(NULLIF(regexp_replace(v_old.no_revisi, '[^0-9]', '', 'g'), ''), '0')::INT + 1)::text, 2, '0');
            v_seq := v_old.nomor_urut;
            v_nomor := v_old.nomor_dokumen;
            UPDATE aureka_quality.spo_documents
               SET no_revisi = v_revisi,
                   judul = v_judul,
                   kategori = v_kategori,
                   unit_pemilik = v_unit,
                   bidang = v_bidang,
                   tanggal_terbit = v_terbit,
                   tanggal_tinjau_ulang = v_tinjau,
                   pengertian = coalesce(p_payload->>'pengertian', pengertian),
                   tujuan = coalesce(p_payload->>'tujuan', tujuan),
                   kebijakan = coalesce(p_payload->>'kebijakan', kebijakan),
                   linked_sk_ids = coalesce(p_payload->'linked_sk_ids', linked_sk_ids),
                   prosedur_steps = coalesce(p_payload->'prosedur_steps', prosedur_steps),
                   unit_terkait = coalesce(p_payload->'unit_terkait', unit_terkait),
                   status = CASE WHEN v_status = 'BERLAKU' THEN 'BERLAKU' ELSE 'DRAFT' END,
                   needs_revision_reason = NULL,
                   updated_at = now()
             WHERE id = v_id
             RETURNING id INTO v_saved_id;
            RETURN jsonb_build_object('status', 200, 'id', v_saved_id, 'nomor_dokumen', v_nomor, 'no_revisi', v_revisi);
        END IF;
    END IF;

    IF v_status = 'DRAFT' AND v_source = 'AUREKA' AND v_req_seq IS NULL THEN
        v_seq := NULL;
        v_nomor := format('XX / UPT RSUD-SSMA / SPO / %s', v_tahun);
    ELSIF v_source = 'MANUAL' AND v_req_seq IS NOT NULL THEN
        IF EXISTS (
            SELECT 1 FROM aureka_quality.spo_documents
             WHERE tahun = v_tahun AND nomor_urut = v_req_seq
               AND status <> 'ARSIP_REVISI'
               AND (v_id IS NULL OR id <> v_id)
        ) THEN
            RETURN jsonb_build_object('status', 409, 'error', format('Nomor urut %s untuk tahun %s sudah digunakan.', lpad(v_req_seq::text, 3, '0'), v_tahun));
        END IF;
        v_seq := v_req_seq;
        v_nomor := format('%s / UPT RSUD-SSMA / SPO / %s', lpad(v_seq::text, 3, '0'), v_tahun);
    ELSE
        SELECT coalesce(max(nomor_urut), 0) + 1 INTO v_seq
          FROM aureka_quality.spo_documents
         WHERE tahun = v_tahun AND status <> 'ARSIP_REVISI';
        v_nomor := format('%s / UPT RSUD-SSMA / SPO / %s', lpad(v_seq::text, 3, '0'), v_tahun);
    END IF;

    IF v_id IS NULL THEN
        INSERT INTO aureka_quality.spo_documents (
            tahun, nomor_urut, nomor_dokumen, source, kategori, judul, unit_pemilik, bidang,
            no_revisi, tanggal_terbit, tanggal_tinjau_ulang, pengertian, tujuan, kebijakan,
            linked_sk_ids, prosedur_steps, unit_terkait, penandatangan_snapshot, status, created_by
        ) VALUES (
            v_tahun, v_seq, v_nomor, v_source, v_kategori, v_judul, v_unit, v_bidang,
            v_revisi, v_terbit, v_tinjau,
            coalesce(p_payload->>'pengertian', ''),
            coalesce(p_payload->>'tujuan', ''),
            coalesce(p_payload->>'kebijakan', ''),
            coalesce(p_payload->'linked_sk_ids', '[]'::jsonb),
            coalesce(p_payload->'prosedur_steps', '[]'::jsonb),
            coalesce(p_payload->'unit_terkait', '[]'::jsonb),
            coalesce(p_payload->'penandatangan_snapshot', jsonb_build_object('name', 'dr. Eva Nurfarihah, Sp.THT-KL, M.Kes', 'nip', '197405272002122001')),
            v_status, ctx.actor_id::text
        ) RETURNING id INTO v_saved_id;
    ELSE
        UPDATE aureka_quality.spo_documents
           SET tahun = v_tahun,
               nomor_urut = coalesce(v_seq, nomor_urut),
               nomor_dokumen = CASE WHEN v_seq IS NOT NULL THEN v_nomor ELSE nomor_dokumen END,
               source = v_source,
               kategori = v_kategori,
               judul = v_judul,
               unit_pemilik = v_unit,
               bidang = v_bidang,
               no_revisi = v_revisi,
               tanggal_terbit = v_terbit,
               tanggal_tinjau_ulang = v_tinjau,
               pengertian = coalesce(p_payload->>'pengertian', pengertian),
               tujuan = coalesce(p_payload->>'tujuan', tujuan),
               kebijakan = coalesce(p_payload->>'kebijakan', kebijakan),
               linked_sk_ids = coalesce(p_payload->'linked_sk_ids', linked_sk_ids),
               prosedur_steps = coalesce(p_payload->'prosedur_steps', prosedur_steps),
               unit_terkait = coalesce(p_payload->'unit_terkait', unit_terkait),
               status = v_status,
               updated_at = now()
         WHERE id = v_id
         RETURNING id INTO v_saved_id;
    END IF;

    RETURN jsonb_build_object('status', 200, 'id', v_saved_id, 'nomor_dokumen', v_nomor, 'nomor_urut', v_seq);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_spo_documents_audit(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_duplicates jsonb := '[]'::jsonb;
    v_affected jsonb := '[]'::jsonb;
    v_expiring jsonb := '[]'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'a_id', a.id, 'a_nomor', a.nomor_dokumen, 'a_judul', a.judul,
        'b_id', b.id, 'b_nomor', b.nomor_dokumen, 'b_judul', b.judul
    )), '[]'::jsonb)
      INTO v_duplicates
      FROM aureka_quality.spo_documents a
      JOIN aureka_quality.spo_documents b ON a.id < b.id
     WHERE a.status <> 'ARSIP_REVISI' AND b.status <> 'ARSIP_REVISI'
       AND lower(btrim(a.judul)) = lower(btrim(b.judul));

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'nomor_dokumen', nomor_dokumen, 'judul', judul, 'reason', needs_revision_reason
    )), '[]'::jsonb)
      INTO v_affected
      FROM aureka_quality.spo_documents
     WHERE status = 'PERLU_REVISI' OR needs_revision_reason IS NOT NULL;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'nomor_dokumen', nomor_dokumen, 'judul', judul, 'tanggal_tinjau_ulang', tanggal_tinjau_ulang
    ) ORDER BY tanggal_tinjau_ulang ASC), '[]'::jsonb)
      INTO v_expiring
      FROM aureka_quality.spo_documents
     WHERE status <> 'ARSIP_REVISI'
       AND tanggal_tinjau_ulang IS NOT NULL
       AND tanggal_tinjau_ulang <= (current_date + interval '90 days')::date;

    RETURN jsonb_build_object(
        'status', 200,
        'duplicates', v_duplicates,
        'affected_by_sk', v_affected,
        'expiring_90d', v_expiring
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_spo_mark_revision(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id UUID := CASE WHEN (p_payload->>'id') ~ '^[0-9a-fA-F-]{36}$' THEN (p_payload->>'id')::UUID ELSE NULL END;
    v_reason TEXT := coalesce(NULLIF(btrim(p_payload->>'reason'), ''), 'Ditandai perlu revisi melalui Audit SPO.');
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_id IS NULL THEN RETURN '{"status":400,"error":"id SPO wajib diisi."}'::jsonb; END IF;

    UPDATE aureka_quality.spo_documents
       SET status = 'PERLU_REVISI', needs_revision_reason = v_reason, updated_at = now()
     WHERE id = v_id;

    RETURN jsonb_build_object('status', 200, 'message', 'SPO ditandai perlu revisi.');
END
$fn$;

-- ----------------------------------------------------------------------------
-- 6. RPC MODUL 3: SURAT KEPUTUSAN (SK) DIREKTUR
-- ----------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_sk_documents_list(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year INT := CASE WHEN (p_payload->>'tahun') ~ '^[0-9]{4}$' THEN (p_payload->>'tahun')::INT ELSE NULL END;
    v_rows jsonb := '[]'::jsonb;
    v_gaps jsonb := '[]'::jsonb;
    v_kpi jsonb := '{}'::jsonb;
    v_director jsonb := jsonb_build_object(
        'name', 'dr. Eva Nurfarihah, Sp.THT-KL, M.Kes',
        'name_plain', 'EVA NURFARIHAH',
        'nip', '197405272002122001'
    );
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(to_jsonb(s) ORDER BY s.tahun DESC, s.nomor_urut ASC NULLS LAST, s.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.sk_documents s
     WHERE v_year IS NULL OR s.tahun = v_year;

    WITH seq_bounds AS (
        SELECT tahun, max(nomor_urut) AS max_seq
          FROM aureka_quality.sk_documents
         WHERE nomor_urut IS NOT NULL
           AND (v_year IS NULL OR tahun = v_year)
         GROUP BY tahun
    ),
    missing AS (
        SELECT b.tahun, gs.seq
          FROM seq_bounds b
          CROSS JOIN LATERAL generate_series(1, b.max_seq) AS gs(seq)
         WHERE NOT EXISTS (
             SELECT 1 FROM aureka_quality.sk_documents s
              WHERE s.tahun = b.tahun AND s.nomor_urut = gs.seq
         )
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object('tahun', tahun, 'nomor_urut', seq, 'label', lpad(seq::text, 3, '0')) ORDER BY tahun DESC, seq ASC), '[]'::jsonb)
      INTO v_gaps
      FROM missing;

    SELECT jsonb_build_object(
        'total_berlaku', count(*) FILTER (WHERE status = 'BERLAKU'),
        'pelayanan', count(*) FILTER (WHERE kategori = 'PELAYANAN' AND status <> 'DICABUT'),
        'manajemen', count(*) FILTER (WHERE kategori = 'MANAJEMEN' AND status <> 'DICABUT'),
        'perlu_tinjau', count(*) FILTER (
            WHERE status = 'PERLU_REVISI'
               OR (berlaku_tahunan AND status = 'BERLAKU' AND tahun <= EXTRACT(YEAR FROM current_date)::INT)
        )
    )
      INTO v_kpi
      FROM aureka_quality.sk_documents
     WHERE v_year IS NULL OR tahun = v_year;

    RETURN jsonb_build_object(
        'status', 200,
        'rows', v_rows,
        'gaps', v_gaps,
        'kpi', v_kpi,
        'director_profile', v_director
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_sk_documents_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id UUID := CASE WHEN (p_payload->>'id') ~ '^[0-9a-fA-F-]{36}$' THEN (p_payload->>'id')::UUID ELSE NULL END;
    v_tahun INT := CASE WHEN (p_payload->>'tahun') ~ '^[0-9]{4}$' THEN (p_payload->>'tahun')::INT ELSE EXTRACT(YEAR FROM current_date)::INT END;
    v_source TEXT := CASE WHEN upper(coalesce(p_payload->>'source', 'AUREKA')) = 'MANUAL' THEN 'MANUAL' ELSE 'AUREKA' END;
    v_kategori TEXT := CASE WHEN upper(coalesce(p_payload->>'kategori', 'MANAJEMEN')) = 'PELAYANAN' THEN 'PELAYANAN' ELSE 'MANAJEMEN' END;
    v_jenis TEXT := coalesce(NULLIF(btrim(p_payload->>'jenis_sk'), ''), 'Kebijakan & Penetapan');
    v_tentang TEXT := btrim(coalesce(p_payload->>'tentang', ''));
    v_unit TEXT := coalesce(NULLIF(btrim(p_payload->>'unit_pemilik'), ''), 'RSUD SSMA');
    v_status TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'status'), ''), 'DRAFT'));
    v_req_seq INT := CASE WHEN (p_payload->>'nomor_urut') ~ '^[0-9]+$' THEN (p_payload->>'nomor_urut')::INT ELSE NULL END;
    v_penetapan DATE := CASE WHEN (p_payload->>'tanggal_penetapan') ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' THEN (p_payload->>'tanggal_penetapan')::DATE ELSE current_date END;
    v_tahunan BOOLEAN := coalesce((p_payload->>'berlaku_tahunan')::BOOLEAN, false);
    v_revokes UUID := CASE WHEN (p_payload->>'revokes_sk_id') ~ '^[0-9a-fA-F-]{36}$' THEN (p_payload->>'revokes_sk_id')::UUID ELSE NULL END;
    v_has_lamp BOOLEAN := coalesce((p_payload->>'has_lampiran')::BOOLEAN, false);
    v_seq INT;
    v_nomor TEXT;
    v_saved_id UUID;
    v_cascaded INT := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_tentang = '' THEN RETURN '{"status":400,"error":"Tentang / Judul SK wajib diisi."}'::jsonb; END IF;

    IF v_status = 'DRAFT' AND v_source = 'AUREKA' AND v_req_seq IS NULL THEN
        v_seq := NULL;
        v_nomor := format('XX / UPT RSUD-PTK / TAHUN %s', v_tahun);
    ELSIF v_source = 'MANUAL' AND v_req_seq IS NOT NULL THEN
        IF EXISTS (
            SELECT 1 FROM aureka_quality.sk_documents
             WHERE tahun = v_tahun AND nomor_urut = v_req_seq
               AND (v_id IS NULL OR id <> v_id)
        ) THEN
            RETURN jsonb_build_object('status', 409, 'error', format('Nomor urut SK %s untuk tahun %s sudah digunakan.', lpad(v_req_seq::text, 3, '0'), v_tahun));
        END IF;
        v_seq := v_req_seq;
        v_nomor := format('%s / UPT RSUD-PTK / TAHUN %s', lpad(v_seq::text, 3, '0'), v_tahun);
    ELSE
        SELECT coalesce(max(nomor_urut), 0) + 1 INTO v_seq
          FROM aureka_quality.sk_documents
         WHERE tahun = v_tahun;
        v_nomor := format('%s / UPT RSUD-PTK / TAHUN %s', lpad(v_seq::text, 3, '0'), v_tahun);
    END IF;

    IF v_id IS NULL THEN
        INSERT INTO aureka_quality.sk_documents (
            tahun, nomor_urut, nomor_sk, source, kategori, jenis_sk, tentang, unit_pemilik,
            tanggal_penetapan, berlaku_tahunan, revokes_sk_id, menimbang, mengingat, diktum,
            has_lampiran, lampiran_judul, lampiran_rows, penandatangan_snapshot, status, created_by
        ) VALUES (
            v_tahun, v_seq, v_nomor, v_source, v_kategori, v_jenis, v_tentang, v_unit,
            v_penetapan, v_tahunan, v_revokes,
            coalesce(p_payload->'menimbang', '[]'::jsonb),
            coalesce(p_payload->'mengingat', '[]'::jsonb),
            coalesce(p_payload->'diktum', '[]'::jsonb),
            v_has_lamp,
            coalesce(p_payload->>'lampiran_judul', ''),
            coalesce(p_payload->'lampiran_rows', '[]'::jsonb),
            coalesce(p_payload->'penandatangan_snapshot', jsonb_build_object('name_plain', 'EVA NURFARIHAH')),
            v_status, ctx.actor_id::text
        ) RETURNING id INTO v_saved_id;
    ELSE
        UPDATE aureka_quality.sk_documents
           SET tahun = v_tahun,
               nomor_urut = coalesce(v_seq, nomor_urut),
               nomor_sk = CASE WHEN v_seq IS NOT NULL THEN v_nomor ELSE nomor_sk END,
               source = v_source,
               kategori = v_kategori,
               jenis_sk = v_jenis,
               tentang = v_tentang,
               unit_pemilik = v_unit,
               tanggal_penetapan = v_penetapan,
               berlaku_tahunan = v_tahunan,
               revokes_sk_id = v_revokes,
               menimbang = coalesce(p_payload->'menimbang', menimbang),
               mengingat = coalesce(p_payload->'mengingat', mengingat),
               diktum = coalesce(p_payload->'diktum', diktum),
               has_lampiran = v_has_lamp,
               lampiran_judul = coalesce(p_payload->>'lampiran_judul', lampiran_judul),
               lampiran_rows = coalesce(p_payload->'lampiran_rows', lampiran_rows),
               status = v_status,
               updated_at = now()
         WHERE id = v_id
         RETURNING id INTO v_saved_id;
    END IF;

    IF v_status = 'BERLAKU' AND v_revokes IS NOT NULL THEN
        UPDATE aureka_quality.sk_documents
           SET status = 'DICABUT',
               revoked_by_sk_nomor = v_nomor,
               updated_at = now()
         WHERE id = v_revokes;

        UPDATE aureka_quality.spo_documents
           SET status = 'PERLU_REVISI',
               needs_revision_reason = format('SK rujukan dicabut/diperbarui oleh SK No. %s', v_nomor),
               updated_at = now()
         WHERE status = 'BERLAKU'
           AND linked_sk_ids ? v_revokes::text;
        GET DIAGNOSTICS v_cascaded = ROW_COUNT;
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_saved_id,
        'nomor_sk', v_nomor,
        'nomor_urut', v_seq,
        'cascaded_spo_count', v_cascaded
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_sk_documents_audit(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_obsolete jsonb := '[]'::jsonb;
    v_annual jsonb := '[]'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'nomor_sk', nomor_sk, 'tentang', tentang,
        'saran', 'Perbarui dasar hukum ke UU 17/2023 tentang Kesehatan, PP 28/2024, atau KMK 1596/2024 STARKES.'
    )), '[]'::jsonb)
      INTO v_obsolete
      FROM aureka_quality.sk_documents
     WHERE status = 'BERLAKU'
       AND mengingat::text ~* '(36 Tahun 2009|44 Tahun 2009|36/2009|44/2009|1128/2022|1128 Tahun 2022)';

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'nomor_sk', nomor_sk, 'tentang', tentang, 'tahun', tahun
    ) ORDER BY tahun ASC), '[]'::jsonb)
      INTO v_annual
      FROM aureka_quality.sk_documents
     WHERE status = 'BERLAKU'
       AND berlaku_tahunan = true
       AND tahun <= EXTRACT(YEAR FROM current_date)::INT;

    RETURN jsonb_build_object(
        'status', 200,
        'obsolete_laws', v_obsolete,
        'annual_renewals', v_annual
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_sk_clone_next_year(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id UUID := CASE WHEN (p_payload->>'id') ~ '^[0-9a-fA-F-]{36}$' THEN (p_payload->>'id')::UUID ELSE NULL END;
    v_src record;
    v_next_year INT;
    v_new_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_id IS NULL THEN RETURN '{"status":400,"error":"id SK wajib diisi."}'::jsonb; END IF;

    SELECT * INTO v_src FROM aureka_quality.sk_documents WHERE id = v_id;
    IF v_src.id IS NULL THEN RETURN '{"status":404,"error":"SK tidak ditemukan."}'::jsonb; END IF;

    v_next_year := v_src.tahun + 1;
    INSERT INTO aureka_quality.sk_documents (
        tahun, nomor_urut, nomor_sk, source, kategori, jenis_sk, tentang, unit_pemilik,
        tanggal_penetapan, berlaku_tahunan, revokes_sk_id, menimbang, mengingat, diktum,
        has_lampiran, lampiran_judul, lampiran_rows, penandatangan_snapshot, status, created_by
    ) VALUES (
        v_next_year, NULL, format('XX / UPT RSUD-PTK / TAHUN %s', v_next_year),
        'AUREKA', v_src.kategori, v_src.jenis_sk,
        regexp_replace(v_src.tentang, v_src.tahun::text, v_next_year::text, 'g'),
        v_src.unit_pemilik, make_date(v_next_year, 1, 2), true, v_src.id,
        v_src.menimbang, v_src.mengingat, v_src.diktum,
        v_src.has_lampiran, v_src.lampiran_judul, v_src.lampiran_rows,
        v_src.penandatangan_snapshot, 'DRAFT', ctx.actor_id::text
    ) RETURNING id INTO v_new_id;

    RETURN jsonb_build_object('status', 200, 'id', v_new_id, 'tahun', v_next_year, 'message', format('Draf SK tahun %s berhasil dibuat.', v_next_year));
END
$fn$;

-- ----------------------------------------------------------------------------
-- 7. GRANTS (Least-Privilege Runtime Role)
-- ----------------------------------------------------------------------------

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'aureka_quality.get_unit_reporting_compliance(int, text)',
        'aureka_worksheets.rpc_unit_reporting_compliance(text, jsonb)',
        'aureka_worksheets.rpc_unit_reminder_send(text, jsonb)',
        'aureka_worksheets.rpc_ikp_nihil_submit(text, jsonb)',
        'aureka_worksheets.rpc_spo_documents_list(text, jsonb)',
        'aureka_worksheets.rpc_spo_documents_save(text, jsonb)',
        'aureka_worksheets.rpc_spo_documents_audit(text, jsonb)',
        'aureka_worksheets.rpc_spo_mark_revision(text, jsonb)',
        'aureka_worksheets.rpc_sk_documents_list(text, jsonb)',
        'aureka_worksheets.rpc_sk_documents_save(text, jsonb)',
        'aureka_worksheets.rpc_sk_documents_audit(text, jsonb)',
        'aureka_worksheets.rpc_sk_clone_next_year(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
