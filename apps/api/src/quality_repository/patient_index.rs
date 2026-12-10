//! Patient-index maintenance candidate; only used inside an authorized logbook
//! transaction. Do not expose this helper or patient identity via a public route.
use super::*;

pub(super) async fn sync_patient_index(
    tx: &mut Transaction<'_, Postgres>,
    record: Uuid,
    room: i64,
    grain: &str,
    core: &Value,
    inserted: bool,
) -> Result<()> {
    if grain != "patient_episode" {
        // A stale link must not survive a change in measurement grain.
        sqlx::query(
            "UPDATE aureka_quality.quality_records SET patient_index_id=NULL
            WHERE id=$1::text::uuid AND patient_index_id IS NOT NULL",
        )
        .bind(record.to_string())
        .execute(&mut **tx)
        .await?;
        return Ok(());
    }
    let f = core
        .get("form_fields")
        .or_else(|| core.get("form_data"))
        .unwrap_or(&Value::Null);
    let rm = field(core, "medical_record_no")
        .or_else(|| field(f, "No. Rekam Medis"))
        .or_else(|| field(f, "No. RM"));
    let Some(rm) = aureka_engine::catalog_rules::normalize_no_rm(rm.as_deref()) else {
        sqlx::query(
            "UPDATE aureka_quality.quality_records SET patient_index_id=NULL
            WHERE id=$1::text::uuid AND patient_index_id IS NOT NULL",
        )
        .bind(record.to_string())
        .execute(&mut **tx)
        .await?;
        return Ok(());
    };
    let name = field(core, "patient_name")
        .or_else(|| field(f, "Nama Pasien"))
        .map(|s| s.trim_matches(' ').to_owned())
        .filter(|s| !s.is_empty());
    let diagnosis_keys = if inserted {
        vec![
            "Diagnosa Tegak",
            "Diagnosa IGD",
            "Diagnosa Primer",
            "Diagnosa Utama",
            "Diagnosa",
            "Diagnosa Operasi",
        ]
    } else {
        vec![
            "Diagnosa Tegak",
            "Diagnosa IGD",
            "Diagnosa",
            "Diagnosa Operasi",
        ]
    };
    let clean = |s: String| {
        let s = s.trim_matches(' ').to_owned();
        (!s.is_empty()).then_some(s)
    };
    let diagnosis = field(core, "diagnosis").and_then(clean).or_else(|| {
        diagnosis_keys
            .iter()
            .find_map(|k| field(f, k).and_then(clean))
    });
    let patient=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.patient_index AS p
        (no_rm,nama_pasien,first_seen,last_seen,total_episode,room_ids,unit_terakhir,diagnosis_terakhir)
        SELECT $1,$2,coalesce(q.record_date,q.created_at::date),coalesce(q.record_date,q.created_at::date),
            1,ARRAY[$3::bigint],r.name,$4 FROM aureka_quality.quality_records q
            JOIN public.master_rooms r ON r.id=q.room_id WHERE q.id=$5::text::uuid AND q.room_id=$3
            AND q.status<>'archived' AND q.archived_at IS NULL
        ON CONFLICT(no_rm) DO UPDATE SET
            nama_pasien=CASE WHEN excluded.last_seen>=coalesce(p.last_seen,excluded.last_seen)
                THEN coalesce(excluded.nama_pasien,p.nama_pasien) ELSE coalesce(p.nama_pasien,excluded.nama_pasien) END,
            first_seen=least(p.first_seen,excluded.first_seen),
            last_seen=greatest(p.last_seen,excluded.last_seen),
            total_episode=p.total_episode+CASE WHEN $6::boolean THEN 1 ELSE 0 END,
            room_ids=ARRAY(SELECT DISTINCT unnest(p.room_ids||excluded.room_ids) ORDER BY 1),
            unit_terakhir=CASE WHEN excluded.last_seen>=coalesce(p.last_seen,excluded.last_seen)
                THEN excluded.unit_terakhir ELSE p.unit_terakhir END,
            diagnosis_terakhir=CASE WHEN excluded.last_seen>=coalesce(p.last_seen,excluded.last_seen)
                THEN coalesce(excluded.diagnosis_terakhir,p.diagnosis_terakhir) ELSE p.diagnosis_terakhir END,
            updated_at=now() RETURNING patient_id::text")
        .bind(rm).bind(name).bind(room).bind(diagnosis).bind(record.to_string()).bind(inserted)
        .fetch_optional(&mut **tx).await?.ok_or(RpcError::Conflict)?;
    sqlx::query(
        "UPDATE aureka_quality.quality_records SET patient_index_id=$2::text::uuid
        WHERE id=$1::text::uuid",
    )
    .bind(record.to_string())
    .bind(patient)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
