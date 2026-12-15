//! Patient index and episode projections. Never expose without session-bound
//! RLS. Hospital-wide index metadata is restricted to globally authorized staff.
use super::canonical_encounter::{clinical_access, require, scoped_rooms};
use super::governance_rpc::{Caller, me};
use super::*;
const SUMMARY: &str = r#"SELECT (with allowed as (
    select $1::bigint[] as ids
  ), p as (
    select p.* from aureka_quality.patient_index p, allowed a where p.room_ids && coalesce(a.ids, '{}')
  )
  select jsonb_build_object(
    'total', (select count(*) from p),
    'kunjungan_berulang', (select count(*) from p where total_episode > 1),
    'dengan_nik', (select count(*) from p where nik is not null),
    'terhubung_simrs', (select count(*) from p where bridging_status = 'terhubung'),
    'terakhir_diperbarui', (select max(updated_at) from p)
  ))::text"#;
const OVERVIEW: &str = r#"SELECT (with allowed as (
    select $1::bigint[] as ids
  ), p as (
    select p.* from aureka_quality.patient_index p, allowed a where p.room_ids && a.ids
  ), ra as (
    select * from aureka_quality.native_patient_readmission_30((select ids from allowed))
  )
  select jsonb_build_object(
    'total', (select count(*) from p),
    'kunjungan_berulang', (select count(*) from p where total_episode > 1),
    'readmisi_30', (select count(*) from ra join p using (no_rm)),
    'dengan_nik', (select count(*) from p where nik is not null),
    'dengan_ihs', (select count(*) from p where no_ihs is not null),
    'dengan_simrs_id', (select count(*) from p where simrs_patient_id is not null),
    'dengan_nama', (select count(*) from p where nullif(trim(nama_pasien), '') is not null),
    'terhubung_simrs', (select count(*) from p where bridging_status = 'terhubung'),
    'bridging', (select coalesce(jsonb_object_agg(bridging_status, n), '{}'::jsonb)
                 from (select bridging_status, count(*) as n from p group by bridging_status) b),
    'terakhir_diperbarui', (select max(updated_at) from p)
  ))::text"#;
const INVALID: &str = r#"SELECT coalesce(jsonb_agg(to_jsonb(r) ORDER BY r.record_date DESC NULLS LAST,r.record_id),'[]'::jsonb)::text FROM (select q.id record_id, r.name room_name, q.record_date,
         coalesce(q.core_data->>'medical_record_no', coalesce(q.core_data->'form_fields', q.core_data->'form_data')->>'No. Rekam Medis') no_rm_asli
  from aureka_quality.quality_records q
  join public.master_rooms r on r.id = q.room_id
  where q.room_id=ANY($1::bigint[])
    and q.measurement_grain = 'patient_episode' and q.archived_at is null and q.status <> 'archived'
    and aureka_quality.normalize_no_rm(coalesce(q.core_data->>'medical_record_no', coalesce(q.core_data->'form_fields', q.core_data->'form_data')->>'No. Rekam Medis', coalesce(q.core_data->'form_fields', q.core_data->'form_data')->>'No. RM')) is null
  order by q.record_date desc nulls last, q.id
  limit $2) r(record_id,room_name,record_date,no_rm_asli)"#;
const SEARCH: &str = r#"SELECT coalesce(jsonb_agg(to_jsonb(r) ORDER BY r.last_seen DESC NULLS LAST,r.no_rm),'[]'::jsonb)::text FROM (with allowed as (
    select $1::bigint[] as ids
  ), q as (
    select nullif(trim(coalesce($2,'')), '') as t
  ), hit as (
    select p.* from aureka_quality.patient_index p, allowed a, q
    where p.room_ids && coalesce(a.ids, '{}')
      and (q.t is null
           or p.no_rm = aureka_quality.normalize_no_rm(q.t)
           or replace(p.no_rm, '-', '') like '%' || regexp_replace(q.t, '[^0-9]', '', 'g') || '%' and regexp_replace(q.t, '[^0-9]', '', 'g') <> ''
           or strpos(lower(p.nama_pasien), lower(q.t)) > 0
           or p.nik = q.t)
  )
  select h.no_rm, h.nama_pasien, h.nik, h.no_ihs, h.simrs_patient_id, h.tanggal_lahir, h.jenis_kelamin,
         h.first_seen, h.last_seen, h.total_episode, h.unit_terakhir, h.diagnosis_terakhir,
         h.bridging_status, h.bridging_at, count(*) over () as total_count
  from hit h
  order by h.last_seen desc nulls last, h.no_rm
  limit $3 offset $4) r"#;
const SEARCH_V2: &str = r#"SELECT coalesce(jsonb_agg(to_jsonb(r) ORDER BY r.last_seen DESC NULLS LAST,r.no_rm),'[]'::jsonb)::text FROM (with allowed as (
    select $1::bigint[] as ids
  ), q as (
    select nullif(trim(coalesce($2,'')), '') as t, regexp_replace(coalesce($2,''), '[^0-9]', '', 'g') as digits
  ), ra as (
    select * from aureka_quality.native_patient_readmission_30((select ids from allowed))
  ), hit as (
    select p.*, coalesce(ra.readmisi_30, 0) as readmisi_30, ra.readmisi_terakhir
    from aureka_quality.patient_index p
    cross join allowed a cross join q
    left join ra on ra.no_rm = p.no_rm
    where p.room_ids && a.ids
      and (q.t is null
           or p.no_rm = aureka_quality.normalize_no_rm(q.t)
           or (q.digits <> '' and replace(p.no_rm, '-', '') like '%' || q.digits || '%')
           or strpos(lower(p.nama_pasien), lower(q.t)) > 0
           or p.nik = q.t)
      and (coalesce($3, 'semua') = 'semua'
           or ($3 = 'berulang' and p.total_episode > 1)
           or ($3 = 'readmisi30' and ra.readmisi_30 > 0))
      and ($4::text::date is null or p.last_seen >= $4::text::date)
      and ($5::text::date is null or p.last_seen <= $5::text::date)
  )
  select h.no_rm, h.nama_pasien, h.nik, h.no_ihs, h.simrs_patient_id, h.tanggal_lahir, h.jenis_kelamin,
         h.first_seen, h.last_seen, h.total_episode, h.unit_terakhir, h.diagnosis_terakhir,
         h.bridging_status, h.bridging_at, h.readmisi_30, h.readmisi_terakhir, count(*) over () as total_count
  from hit h
  order by h.last_seen desc nulls last, h.no_rm
  limit $6 offset $7) r"#;
const EPISODES: &str = r#"SELECT coalesce(jsonb_agg(to_jsonb(r) - 'sort_created_at' ORDER BY r.record_date DESC NULLS LAST,r.sort_created_at DESC,r.id),'[]'::jsonb)::text FROM (with allowed as (
    select $1::bigint[] as ids
  ), qn as (
    select nullif(trim(coalesce($3, '')), '') as t
  ), x as (
    select q.id, q.room_id, q.record_date, q.status, q.created_at, q.core_data as c,
           coalesce(q.core_data->'form_fields', q.core_data->'form_data', '{}'::jsonb) as f
    from aureka_quality.quality_records q, allowed a
    where q.room_id = any(coalesce(a.ids, '{}')) and q.profile_year = $2 and q.measurement_grain = 'patient_episode'
      and q.archived_at is null and q.status <> 'archived'
  ), y as (
    select x.*,
      coalesce(nullif(trim(c->>'medical_record_no'),''), nullif(trim(f->>'No. Rekam Medis'),''), nullif(trim(f->>'No. RM'),'')) as rm_raw,
      coalesce(nullif(trim(c->>'patient_name'),''), nullif(trim(f->>'Nama Pasien'),'')) as nama
    from x
  ), hit as (
    select y.* from y, qn
    where qn.t is null
       or aureka_quality.normalize_no_rm(y.rm_raw) = aureka_quality.normalize_no_rm(qn.t)
       or strpos(lower(y.rm_raw), lower(qn.t)) > 0
       or strpos(lower(y.nama), lower(qn.t)) > 0
  ), page as (
    select h.*, count(*) over () as total_count from hit h
    order by h.record_date desc nulls last, h.created_at desc, h.id
    limit $4 offset $5
  )
  select p.id, p.room_id::bigint, r.name, p.record_date, p.status, p.nama, p.rm_raw, aureka_quality.normalize_no_rm(p.rm_raw),
    coalesce(nullif(trim(p.c->>'admission_at'),''), nullif(trim(p.f->>'Tanggal Masuk'),''), nullif(trim(p.f->>'Waktu Masuk'),''),
             nullif(trim(p.f->>'Tanggal Dilayani'),''), p.record_date::text),
    coalesce(nullif(trim(p.c->>'discharge_at'),''), nullif(trim(p.f->>'Tanggal Keluar'),'')),
    coalesce(nullif(trim(p.c->>'diagnosis'),''), nullif(trim(p.f->>'Diagnosa Tegak'),''), nullif(trim(p.f->>'Diagnosa IGD'),''),
             nullif(trim(p.f->>'Diagnosa'),''), nullif(trim(p.f->>'Diagnosa Operasi'),'')),
    coalesce(nullif(trim(p.c->>'dpjp'),''), nullif(trim(p.f->>'DPJP'),''), nullif(trim(p.f->>'Dpjp'),''), nullif(trim(p.f->>'Nama Dokter'),''),
             nullif(trim(p.f->>'Dokter Umum'),''), nullif(trim(p.f->>'Petugas'),''), nullif(trim(p.f->>'Nama Terapis'),''), nullif(trim(p.f->>'Nutrisionis'),'')),
    coalesce(p.c->>'los_days', p.c->'calculated_fields'->>'Length of Stay', p.c->'calculated_fields'->>'Lenght of Stay',
             p.f->>'Length of Stay', p.f->>'Lenght of Stay'),
    (p.c ? 'discharge_at' or p.f ? 'Tanggal Keluar'),
    p.total_count, p.created_at
  from page p left join public.master_rooms r on r.id = p.room_id
  order by p.record_date desc nulls last, p.created_at desc, p.id) r(id,room_id,unit,record_date,status,nama_pasien,no_rm,no_rm_norm,masuk,keluar,diagnosis,dpjp,los,rawat_inap,total_count,sort_created_at)"#;

fn parse(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(|_| RpcError::Database)
}
async fn global_index(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    identifiable: bool,
) -> Result<Vec<i64>> {
    if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
        return Err(RpcError::Forbidden);
    }
    require(tx, c, "quality.read.aggregate").await?;
    if identifiable {
        clinical_access(tx, c).await?;
    }
    let rooms = scoped_rooms(tx, actor, c, None).await?;
    // Cached patient-index metadata spans all historical rooms. Reject access
    // when even an inactive historical room falls outside the visible scope.
    let outside=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.patient_index p WHERE NOT p.room_ids <@ $1::bigint[])")
        .bind(&rooms).fetch_one(&mut **tx).await?;
    if outside {
        return Err(RpcError::Forbidden);
    }
    Ok(rooms)
}
fn page(query: Option<&str>, limit: i64, offset: i64) -> Result<()> {
    if !(1..=200).contains(&limit)
        || !(0..=100000).contains(&offset)
        || query.is_some_and(|s| s.chars().count() > 200)
    {
        return Err(RpcError::Invalid);
    }
    Ok(())
}
/// Validated request parameters for the repository operation; actor is supplied separately.
pub struct PatientIndexSearch<'a> {
    pub query: Option<&'a str>,
    pub filter: &'a str,
    pub room: Option<i64>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    pub limit: i64,
    pub offset: i64,
}

impl QualityRepository {
    pub async fn patient_index_summary(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let rooms = global_index(&mut tx, actor, &c, false).await?;
        let result = parse(
            sqlx::query_scalar::<_, String>(SUMMARY)
                .bind(rooms)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_index_overview(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let rooms = global_index(&mut tx, actor, &c, false).await?;
        let result = parse(
            sqlx::query_scalar::<_, String>(OVERVIEW)
                .bind(rooms)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_index_invalid_rm(&self, actor: Uuid, limit: i64) -> Result<Value> {
        if !(1..=500).contains(&limit) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let result = parse(
            sqlx::query_scalar::<_, String>(INVALID)
                .bind(rooms)
                .bind(limit)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_index_search(
        &self,
        actor: Uuid,
        query: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Value> {
        page(query, limit, offset)?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let rooms = global_index(&mut tx, actor, &c, true).await?;
        let result = parse(
            sqlx::query_scalar::<_, String>(SEARCH)
                .bind(rooms)
                .bind(query)
                .bind(limit)
                .bind(offset)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_index_search_v2(
        &self,
        actor: Uuid,
        input: PatientIndexSearch<'_>,
    ) -> Result<Value> {
        let PatientIndexSearch {
            query,
            filter,
            room,
            from,
            to,
            limit,
            offset,
        } = input;
        page(query, limit, offset)?;
        if !matches!(filter, "semua" | "berulang" | "readmisi30")
            || from.zip(to).is_some_and(|(a, b)| a > b)
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let mut rooms = global_index(&mut tx, actor, &c, true).await?;
        if let Some(room) = room {
            if !rooms.contains(&room) {
                return Err(RpcError::Forbidden);
            }
            rooms.retain(|r| *r == room);
        }
        let result = parse(
            sqlx::query_scalar::<_, String>(SEARCH_V2)
                .bind(rooms)
                .bind(query)
                .bind(filter)
                .bind(from)
                .bind(to)
                .bind(limit)
                .bind(offset)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_episodes_page(
        &self,
        actor: Uuid,
        room: Option<i64>,
        year: i32,
        query: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Value> {
        page(query, limit, offset)?;
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        let result = parse(
            sqlx::query_scalar::<_, String>(EPISODES)
                .bind(rooms)
                .bind(year)
                .bind(query)
                .bind(limit)
                .bind(offset)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patient_index_search_preserves_order_and_literal_name_matching() {
        for sql in [SEARCH, SEARCH_V2] {
            assert!(sql.contains("ORDER BY r.last_seen DESC NULLS LAST,r.no_rm"));
            assert!(sql.contains("order by h.last_seen desc nulls last, h.no_rm"));
            assert!(sql.contains("strpos(lower(p.nama_pasien), lower(q.t)) > 0"));
            assert!(!sql.contains("p.nama_pasien ilike"));
        }
    }

    #[test]
    fn episode_page_has_unique_tie_breaker_and_no_extra_response_field() {
        assert!(
            EPISODES.contains("order by h.record_date desc nulls last, h.created_at desc, h.id")
        );
        assert!(EPISODES.contains("r.record_date DESC NULLS LAST,r.sort_created_at DESC,r.id"));
        assert!(EPISODES.contains("to_jsonb(r) - 'sort_created_at'"));
        assert!(INVALID.contains("order by q.record_date desc nulls last, q.id"));
    }

    #[test]
    fn page_limits_reject_unbounded_requests() {
        assert!(page(None, 1, 0).is_ok());
        assert!(page(None, 200, 100000).is_ok());
        assert!(page(None, 0, 0).is_err());
        assert!(page(None, 201, 0).is_err());
        assert!(page(None, 50, -1).is_err());
        assert!(page(None, 50, 100001).is_err());
        assert!(page(Some(&"x".repeat(201)), 50, 0).is_err());
    }
}
