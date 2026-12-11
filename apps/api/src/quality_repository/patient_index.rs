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

impl QualityRepository {
    /// Maintenance-only rebuild from verified source records. Never invoke
    /// from public endpoints. Requires complete hospital-wide source visibility.
    pub async fn patient_index_sync(&self, actor: Uuid) -> Result<i64> {
        let mut tx = self.pool.begin().await?;
        let c = super::governance_rpc::me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        super::canonical_encounter::clinical_access(&mut tx, &c).await?;
        // Serializes all source changes during recomputation. Run only in
        // maintenance mode; application and source writers cannot interleave.
        sqlx::query("LOCK TABLE aureka_quality.quality_records IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
        sqlx::query("LOCK TABLE aureka_quality.patient_index IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
        let rooms = super::canonical_encounter::scoped_rooms(&mut tx, actor, &c, None).await?;
        let incomplete=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.quality_records
            WHERE measurement_grain='patient_episode' AND archived_at IS NULL AND status<>'archived' AND NOT room_id=ANY($1::bigint[]))")
            .bind(&rooms).fetch_one(&mut *tx).await?;
        if incomplete {
            return Err(RpcError::Forbidden);
        }
        let count=sqlx::query_scalar::<_,i64>(r#"WITH e AS MATERIALIZED (
            SELECT q.id,aureka_quality.normalize_no_rm(d.no_rm) rm,d.nama_pasien nama,d.diagnosis diag,
            q.room_id,coalesce(q.record_date,(q.created_at AT TIME ZONE 'Asia/Pontianak')::date) day,q.created_at
            FROM aureka_quality.quality_records q CROSS JOIN LATERAL aureka_quality.patient_directory_episode_fields(q.core_data)d
            WHERE q.measurement_grain='patient_episode' AND q.archived_at IS NULL AND q.status<>'archived' AND q.room_id=ANY($1::bigint[])
        ),g AS (
            SELECT rm,(array_agg(nama ORDER BY day DESC,created_at DESC,id) FILTER(WHERE nama IS NOT NULL))[1] nama,
            min(day) first_seen,max(day) last_seen,count(*)::integer total,array_agg(DISTINCT room_id ORDER BY room_id) rooms,
            (array_agg(room_id ORDER BY day DESC,created_at DESC,id))[1] last_room,
            (array_agg(diag ORDER BY day DESC,created_at DESC,id) FILTER(WHERE diag IS NOT NULL))[1] diag
            FROM e WHERE rm IS NOT NULL GROUP BY rm
        ),changed AS(
            INSERT INTO aureka_quality.patient_index AS p(no_rm,nama_pasien,first_seen,last_seen,total_episode,room_ids,unit_terakhir,diagnosis_terakhir)
            SELECT g.rm,g.nama,g.first_seen,g.last_seen,g.total,g.rooms,m.name,g.diag FROM g LEFT JOIN public.master_rooms m ON m.id=g.last_room
            ON CONFLICT(no_rm) DO UPDATE SET nama_pasien=coalesce(excluded.nama_pasien,p.nama_pasien),first_seen=excluded.first_seen,last_seen=excluded.last_seen,
            total_episode=excluded.total_episode,room_ids=excluded.room_ids,unit_terakhir=excluded.unit_terakhir,
            diagnosis_terakhir=coalesce(excluded.diagnosis_terakhir,p.diagnosis_terakhir),updated_at=now()
            RETURNING patient_id
        ) SELECT count(*) FROM changed"#).bind(rooms).fetch_one(&mut *tx).await?;
        // Never delete historical identities or silently relink evidence. A
        // separate reviewed reconciliation is needed for stale patient links.
        super::governance_rpc::write_audit(
            &mut tx,
            actor,
            &c,
            "patient_index_sync",
            "patient_index",
            None,
            serde_json::json!({"updated_count":count}),
        )
        .await?;
        tx.commit().await?;
        Ok(count)
    }
}
