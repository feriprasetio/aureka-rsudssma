-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0018: Official SK Pemimpin BLUD Numbering
-- - Format baku: NN / UPT RSUD-SSMA / TAHUN YYYY (min 2-digit zero-padded)
-- - Draft otomatis (AUREKA) uses XX and never consumes sequence numbers
-- - Atomic publish allocation guarded by transaction advisory lock + unique index
-- - Manual numbering normalizes NOMOR/NO.: prefix, prevents duplicates per year
-- - Replaces legacy UPT RSUD-PTK with UPT RSUD-SSMA
--
-- SAFETY: 100% additive & idempotent. Zero DROP/TRUNCATE/column mutations.
-- SECURITY DEFINER, SET search_path = pg_catalog, REVOKE FROM PUBLIC.
-- ============================================================================

BEGIN;

CREATE UNIQUE INDEX IF NOT EXISTS uq_sk_year_seq
    ON aureka_quality.sk_documents (tahun, nomor_urut)
    WHERE nomor_urut IS NOT NULL;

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
    SELECT coalesce(jsonb_agg(
        jsonb_build_object(
            'tahun', tahun,
            'nomor_urut', seq,
            'label', CASE WHEN seq < 10 THEN '0' || seq::text ELSE seq::text END
        ) ORDER BY tahun DESC, seq ASC
    ), '[]'::jsonb)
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
    v_penetapan DATE := CASE WHEN (p_payload->>'tanggal_penetapan') ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' THEN (p_payload->>'tanggal_penetapan')::DATE ELSE current_date END;
    v_tahun INT;
    v_source TEXT := CASE WHEN upper(coalesce(p_payload->>'source', 'AUREKA')) = 'MANUAL' THEN 'MANUAL' ELSE 'AUREKA' END;
    v_kategori TEXT := CASE WHEN upper(coalesce(p_payload->>'kategori', 'MANAJEMEN')) = 'PELAYANAN' THEN 'PELAYANAN' ELSE 'MANAJEMEN' END;
    v_jenis TEXT := coalesce(NULLIF(btrim(p_payload->>'jenis_sk'), ''), 'Kebijakan & Penetapan');
    v_tentang TEXT := btrim(coalesce(p_payload->>'tentang', ''));
    v_unit TEXT := coalesce(NULLIF(btrim(p_payload->>'unit_pemilik'), ''), 'RSUD SSMA');
    v_status TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'status'), ''), 'DRAFT'));
    v_tahunan BOOLEAN := coalesce((p_payload->>'berlaku_tahunan')::BOOLEAN, false);
    v_revokes UUID := CASE WHEN (p_payload->>'revokes_sk_id') ~ '^[0-9a-fA-F-]{36}$' THEN (p_payload->>'revokes_sk_id')::UUID ELSE NULL END;
    v_has_lamp BOOLEAN := coalesce((p_payload->>'has_lampiran')::BOOLEAN, false);
    v_raw_manual TEXT := '';
    v_parts TEXT[];
    v_manual_year INT;
    v_seq INT;
    v_seq_label TEXT;
    v_nomor TEXT;
    v_norm_key TEXT;
    v_existing_seq INT := NULL;
    v_existing_tahun INT := NULL;
    v_saved_id UUID;
    v_cascaded INT := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_tentang = '' THEN RETURN '{"status":400,"error":"Tentang / Judul SK wajib diisi."}'::jsonb; END IF;

    v_tahun := EXTRACT(YEAR FROM v_penetapan)::INT;
    PERFORM pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('aureka_sk_seq_' || v_tahun::text));

    IF v_id IS NOT NULL THEN
        SELECT nomor_urut, tahun INTO v_existing_seq, v_existing_tahun
          FROM aureka_quality.sk_documents
         WHERE id = v_id;
        IF NOT FOUND THEN
            RETURN '{"status":404,"error":"SK tidak ditemukan."}'::jsonb;
        END IF;
    END IF;

    IF v_source = 'AUREKA' THEN
        IF v_id IS NOT NULL AND v_existing_seq IS NOT NULL AND v_existing_tahun = v_tahun THEN
            v_seq := v_existing_seq;
            v_seq_label := CASE WHEN v_seq < 10 THEN '0' || v_seq::text ELSE v_seq::text END;
            v_nomor := format('%s / UPT RSUD-SSMA / TAHUN %s', v_seq_label, v_tahun);
        ELSIF v_status = 'DRAFT' THEN
            v_seq := NULL;
            v_nomor := format('XX / UPT RSUD-SSMA / TAHUN %s', v_tahun);
        ELSE
            SELECT coalesce(max(nomor_urut), 0) + 1 INTO v_seq
              FROM aureka_quality.sk_documents
             WHERE tahun = v_tahun;
            v_seq_label := CASE WHEN v_seq < 10 THEN '0' || v_seq::text ELSE v_seq::text END;
            v_nomor := format('%s / UPT RSUD-SSMA / TAHUN %s', v_seq_label, v_tahun);
        END IF;
    ELSE
        v_raw_manual := coalesce(
            NULLIF(btrim(p_payload->>'nomor_manual'), ''),
            NULLIF(btrim(p_payload->>'nomor_sk'), ''),
            NULLIF(btrim(p_payload->>'nomor_urut'), ''),
            ''
        );
        WHILE v_raw_manual ~* '^\s*(nomor|no)([\s:.]+|$)' LOOP
            v_raw_manual := btrim(regexp_replace(v_raw_manual, '^\s*(nomor|no)([\s:.]+|$)', '', 'i'));
        END LOOP;
        v_raw_manual := btrim(regexp_replace(
            regexp_replace(v_raw_manual, 'UPT\s+RSUD-PTK', 'UPT RSUD-SSMA', 'gi'),
            '\s+', ' ', 'g'
        ));
        IF v_raw_manual = '' THEN
            RETURN '{"status":400,"error":"Nomor SK Eksisting wajib diisi pada mode Catat Manual."}'::jsonb;
        END IF;

        IF v_raw_manual ~ '^[0-9]+$' THEN
            v_seq := v_raw_manual::INT;
            IF v_seq <= 0 THEN
                RETURN '{"status":400,"error":"Nomor urut SK harus lebih besar dari 0."}'::jsonb;
            END IF;
            v_seq_label := CASE WHEN v_seq < 10 THEN '0' || v_seq::text ELSE v_seq::text END;
            v_nomor := format('%s / UPT RSUD-SSMA / TAHUN %s', v_seq_label, v_tahun);
        ELSE
            v_parts := regexp_match(v_raw_manual, '^([0-9]+)\s*/\s*UPT\s+RSUD-(SSMA|PTK)\s*/\s*TAHUN\s+([0-9]{4})$', 'i');
            IF v_parts IS NOT NULL THEN
                v_seq := v_parts[1]::INT;
                IF v_seq <= 0 THEN
                    RETURN '{"status":400,"error":"Nomor urut SK harus lebih besar dari 0."}'::jsonb;
                END IF;
                v_manual_year := v_parts[3]::INT;
                IF v_manual_year <> v_tahun THEN
                    v_tahun := v_manual_year;
                    PERFORM pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('aureka_sk_seq_' || v_tahun::text));
                END IF;
                v_seq_label := CASE WHEN v_seq < 10 THEN '0' || v_seq::text ELSE v_seq::text END;
                v_nomor := format('%s / UPT RSUD-SSMA / TAHUN %s', v_seq_label, v_tahun);
            ELSE
                v_seq := NULL;
                v_nomor := v_raw_manual;
            END IF;
        END IF;

        v_norm_key := regexp_replace(
            lower(regexp_replace(
                regexp_replace(
                    regexp_replace(v_nomor, '^\s*((nomor|no)([\s:.]+|$))+', '', 'i'),
                    '\s+', '', 'g'
                ),
                'uptrsud-ptk', 'uptrsud-ssma', 'gi'
            )),
            '^0+([0-9]+/uptrsud-ssma/tahun[0-9]{4})$', '\1'
        );

        IF EXISTS (
            SELECT 1 FROM aureka_quality.sk_documents s
             WHERE s.tahun = v_tahun
               AND (v_id IS NULL OR s.id <> v_id)
               AND (
                   (v_seq IS NOT NULL AND s.nomor_urut = v_seq)
                   OR regexp_replace(
                       lower(regexp_replace(
                           regexp_replace(
                               regexp_replace(s.nomor_sk, '^\s*((nomor|no)([\s:.]+|$))+', '', 'i'),
                               '\s+', '', 'g'
                           ),
                           'uptrsud-ptk', 'uptrsud-ssma', 'gi'
                       )),
                       '^0+([0-9]+/uptrsud-ssma/tahun[0-9]{4})$', '\1'
                   ) = v_norm_key
               )
        ) THEN
            RETURN jsonb_build_object(
                'status', 409,
                'error', format('Nomor SK %s sudah terdaftar pada register tahun %s. Gunakan nomor lain.', v_nomor, v_tahun)
            );
        END IF;
    END IF;

    BEGIN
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
                   nomor_urut = v_seq,
                   nomor_sk = v_nomor,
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
    EXCEPTION
        WHEN unique_violation THEN
            RETURN jsonb_build_object(
                'status', 409,
                'error', format('Nomor SK %s sudah terdaftar pada register tahun %s. Gunakan nomor lain.', v_nomor, v_tahun)
            );
    END;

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
        v_next_year, NULL, format('XX / UPT RSUD-SSMA / TAHUN %s', v_next_year),
        'AUREKA', v_src.kategori, v_src.jenis_sk,
        regexp_replace(v_src.tentang, v_src.tahun::text, v_next_year::text, 'g'),
        v_src.unit_pemilik, make_date(v_next_year, 1, 2), true, v_src.id,
        v_src.menimbang, v_src.mengingat, v_src.diktum,
        v_src.has_lampiran, v_src.lampiran_judul, v_src.lampiran_rows,
        v_src.penandatangan_snapshot, 'DRAFT', ctx.actor_id::text
    ) RETURNING id INTO v_new_id;

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_new_id,
        'tahun', v_next_year,
        'message', format('Draf SK tahun %s berhasil dibuat.', v_next_year)
    );
END
$fn$;

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'aureka_worksheets.rpc_sk_documents_list(text, jsonb)',
        'aureka_worksheets.rpc_sk_documents_save(text, jsonb)',
        'aureka_worksheets.rpc_sk_clone_next_year(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
