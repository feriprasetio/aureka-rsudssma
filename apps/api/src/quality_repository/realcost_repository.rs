//! Native Realcost access, staging and exact-candidate analytics.
//! Identifiable batch envelopes are trusted server inputs, never logged.
use super::canonical_encounter::{require, scoped_rooms};
use super::governance_rpc::{Caller, me};
use super::*;
fn can_read(c: &Caller) -> bool {
    matches!(
        c.role.as_str(),
        "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR" | "DEWAN_PENGAWAS" | "VALIDATOR"
    )
}
fn can_write(c: &Caller) -> bool {
    matches!(c.role.as_str(), "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID")
}
async fn completed(tx: &mut Transaction<'_, Postgres>, import: Uuid) -> Result<()> {
    if sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_quality.realcost_imports WHERE id=$1::text::uuid AND status='completed' FOR SHARE")
        .bind(import.to_string()).fetch_optional(&mut **tx).await?.is_none(){return Err(RpcError::Forbidden);}
    Ok(())
}
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
const DASHBOARD: &str = r#"SELECT (with e as materialized (
    select * from aureka_quality.realcost_episodes where import_id = $1::text::uuid
  ),
  component_totals as (
    select component.key as code, sum(coalesce(nullif(component.value #>> '{}', '')::numeric, 0)) as total
    from e
    cross join lateral jsonb_each(e.cost_components) component
    group by component.key
  ),
  monthly as (
    select to_char(discharge_date, 'YYYY-MM') as month,
      count(*)::integer as episodes,
      sum(tarif_rs) as tarif_rs,
      sum(tariff_inacbg) as tarif_inacbg,
      sum(tarif_rs - tariff_inacbg) as gap
    from e group by 1
  ),
  class_groups as (
    select class_code, count(*)::integer as episodes,
      sum(tarif_rs) as tarif_rs, sum(tariff_inacbg) as tarif_inacbg,
      avg(los) as average_los
    from e group by class_code
  ),
  cbg_groups as (
    select inacbg_code as code, max(inacbg_description) as description,
      count(*)::integer as episodes, sum(tarif_rs) as tarif_rs,
      sum(tariff_inacbg) as tarif_inacbg, sum(tarif_rs - tariff_inacbg) as gap,
      avg(los) as average_los
    from e group by inacbg_code
  ),
  status_groups as (
    select discharge_status as code, count(*)::integer as episodes
    from e group by discharge_status
  ),
  diagnosis_groups as (
    select code, count(*)::integer as episodes
    from (
      select distinct episode.id, trim(code) as code
      from e episode
      cross join lateral unnest(episode.diagnosis_codes) as diagnosis(code)
      where nullif(trim(code), '') is not null
    ) d group by code
  ),
  procedure_groups as (
    select code, count(*)::integer as episodes
    from (
      select distinct episode.id, trim(code) as code
      from e episode
      cross join lateral unnest(episode.procedure_codes) as procedure_item(code)
      where nullif(trim(code), '') is not null
    ) p group by code
  ),
  component_check as (
    select count(*) filter (where abs(
      coalesce((select sum(value::numeric) from jsonb_each_text(cost_components)), 0) - tarif_rs
    ) > 1)::integer as mismatch_count,
    coalesce(sum(
      coalesce((select sum(value::numeric) from jsonb_each_text(cost_components)), 0) - tarif_rs
    ) filter (where abs(
      coalesce((select sum(value::numeric) from jsonb_each_text(cost_components)), 0) - tarif_rs
    ) > 1), 0) as mismatch_amount
    from e
  ),
  billing_check as (
    select count(*)::integer as mismatch_count
    from e
    where exists (
      select 1
      from (values
        ('PROSEDUR_NON_BEDAH','procedure_amt'),
        ('PROSEDUR_BEDAH','surgical_amt'),
        ('KONSULTASI','consul_amt'),
        ('TENAGA_AHLI','expert_amt'),
        ('KEPERAWATAN','nursing_amt'),
        ('PENUNJANG','ancillary_amt'),
        ('RADIOLOGI','radiology_amt'),
        ('LABORATORIUM','laboratory_amt'),
        ('PELAYANAN_DARAH','blood_amt'),
        ('REHABILITASI','rehab_amt'),
        ('KAMAR_AKOMODASI','room_amt'),
        ('RAWAT_INTENSIF','intensive_amt'),
        ('OBAT','drug_amt'),
        ('ALKES','device_amt'),
        ('BMHP','consumable_amt'),
        ('SEWA_ALAT','device_rent_amt'),
        ('OBAT_KRONIS','drug_chronic_amt'),
        ('OBAT_KEMO','drug_chemo_amt')
      ) mapping(cost_key, billing_key)
      where billing_group <> '{}'::jsonb
        and (
          not (billing_group ? mapping.billing_key)
          or abs(
            coalesce((cost_components ->> mapping.cost_key)::numeric, 0)
            - coalesce((billing_group ->> mapping.billing_key)::numeric, 0)
          ) > 1
        )
    )
  )
  select jsonb_build_object(
    'episode_count', (select count(*) from e),
    'tarif_inacbg_total', coalesce((select sum(tariff_inacbg) from e), 0),
    'tarif_rs_total', coalesce((select sum(tarif_rs) from e), 0),
    'total_tarif_total', coalesce((select sum(total_tarif) from e), 0),
    'tarif_gap_total', coalesce((select sum(tarif_rs - tariff_inacbg) from e), 0),
    'tarif_gap_positive_count', (select count(*) from e where tarif_rs > tariff_inacbg),
    'tarif_gap_negative_count', (select count(*) from e where tarif_rs < tariff_inacbg),
    'tarif_gap_positive_total', coalesce((select sum(tarif_rs - tariff_inacbg) from e where tarif_rs > tariff_inacbg), 0),
    'tarif_gap_negative_total', coalesce((select sum(tarif_rs - tariff_inacbg) from e where tarif_rs < tariff_inacbg), 0),
    'average_tarif_rs', coalesce((select avg(tarif_rs) from e), 0),
    'average_tarif_inacbg', coalesce((select avg(tariff_inacbg) from e), 0),
    'median_tarif_rs', coalesce((select percentile_cont(0.5) within group (order by tarif_rs) from e), 0),
    'p90_tarif_rs', coalesce((select percentile_cont(0.9) within group (order by tarif_rs) from e), 0),
    'tarif_rs_per_los_day', case when coalesce((select sum(los) from e),0) > 0
      then (select sum(tarif_rs) from e) / (select sum(los) from e) else 0 end,
    'average_los', coalesce((select avg(los) from e), 0),
    'median_los', coalesce((select percentile_cont(0.5) within group (order by los) from e), 0),
    'p90_los', coalesce((select percentile_cont(0.9) within group (order by los) from e), 0),
    'maximum_los', coalesce((select max(los) from e), 0),
    'long_stay_over_30', (select count(*) from e where los > 30),
    'icu_episode_count', (select count(*) from e where icu_indicator),
    'icu_episode_rate', case when (select count(*) from e) > 0
      then (select count(*)::numeric from e where icu_indicator) * 100 / (select count(*)::numeric from e)
      else 0 end,
    'monthly', coalesce((select jsonb_agg(to_jsonb(m) order by m.month) from monthly m), '[]'::jsonb),
    'cost_components', coalesce((
      select jsonb_agg(jsonb_build_object(
        'code', c.code,
        'label', c.code,
        'total', c.total,
        'share_pct', case when (select sum(tarif_rs) from e) > 0 then c.total * 100 / (select sum(tarif_rs) from e) else 0 end
      ) order by c.total desc) from component_totals c
    ), '[]'::jsonb),
    'class_distribution', coalesce((select jsonb_agg(to_jsonb(c) order by c.class_code) from class_groups c), '[]'::jsonb),
    'top_inacbg', coalesce((select jsonb_agg(to_jsonb(c) order by c.episodes desc, c.code) from (select * from cbg_groups order by episodes desc, code limit 15) c), '[]'::jsonb),
    'top_diagnoses', coalesce((select jsonb_agg(to_jsonb(d) order by d.episodes desc, d.code) from (select * from diagnosis_groups order by episodes desc, code limit 20) d), '[]'::jsonb),
    'top_procedures', coalesce((select jsonb_agg(to_jsonb(p) order by p.episodes desc, p.code) from (select * from procedure_groups order by episodes desc, code limit 20) p), '[]'::jsonb),
    'discharge_status_distribution', coalesce((select jsonb_agg(to_jsonb(s) order by s.code) from status_groups s), '[]'::jsonb),
    'reconciliation', jsonb_build_object(
      'component_total_mismatch_count', (select mismatch_count from component_check),
      'component_total_mismatch_amount', (select mismatch_amount from component_check),
      'c2_billing_group_mismatch_count', (select mismatch_count from billing_check),
      'c2_total_tarif_mismatch_count', (select count(*) from e where billing_group_total_tarif_rs is null or abs(billing_group_total_tarif_rs - tarif_rs) > 1),
      'total_tarif_vs_package_mismatch_count', (select count(*) from e where abs(total_tarif - (tariff_inacbg + tarif_poli_eks)) > 1)
    )
  ))::text"#;
const LINKAGE: &str = r#"SELECT (with r0 as materialized (
    select e.id,e.admission_date,e.discharge_date,e.inacbg_code,e.class_code,e.tarif_rs,e.tariff_inacbg,e.los,
      case when trim(i.medical_record_number) ~ '^[0-9][0-9 .-]{0,20}$' then aureka_quality.normalize_no_rm(i.medical_record_number) end as mrn
    from aureka_quality.realcost_episodes e left join aureka_quality.realcost_patient_identity i on i.episode_id=e.id
    where e.import_id=$1::text::uuid
  ), r as (
    select r0.*,count(*) over(partition by mrn,admission_date,discharge_date) as key_count from r0
  ), cp0 as materialized (
    select a.id,a.template_code,a.status,a.admission_date,a.discharge_date,
      case when trim(a.medical_record_no) ~ '^[0-9][0-9 .-]{0,20}$' then aureka_quality.normalize_no_rm(a.medical_record_no) end as mrn
    from aureka_quality.clinical_pathway_audits a
    where a.status is distinct from 'archived' and a.room_id=ANY($2::bigint[])
      and a.admission_date is not null and a.discharge_date is not null
      and exists(select 1 from r0 where r0.admission_date=a.admission_date and r0.discharge_date=a.discharge_date)
  ), cp as (
    select mrn,admission_date,discharge_date,count(*) n,min(template_code) template_code,
      bool_and(status='validated') validated from cp0 where mrn is not null
    group by mrn,admission_date,discharge_date
  ), classified as (
    select r.*,
      case when r.mrn is null or r.admission_date is null or r.discharge_date is null or r.discharge_date<r.admission_date then 'identity_or_dates_missing'
        when r.key_count<>1 or coalesce(cp.n,0)>1 then 'ambiguous'
        when cp.n is null then 'no_exact_candidate'
        when cp.validated then 'unique_validated_candidate'
        else 'unique_unvalidated_candidate' end as match_state,
      cp.template_code
    from r left join cp on r.mrn=cp.mrn and r.admission_date=cp.admission_date and r.discharge_date=cp.discharge_date
  ), grouped as (
    select match_state,count(*) n from classified group by match_state
  ), comparable as (
    select template_code,inacbg_code,class_code,count(*) n,
      round(avg(tarif_rs),2) mean_tarif_rs,round(avg(tariff_inacbg),2) mean_tariff_inacbg,
      round(avg(tarif_rs-tariff_inacbg),2) mean_gap,round(avg(los),2) mean_los,
      count(tarif_rs) tarif_n,count(tariff_inacbg) ina_n,count(los) los_n
    from classified where match_state='unique_validated_candidate'
      and template_code is not null and inacbg_code is not null and class_code is not null
    group by template_code,inacbg_code,class_code having count(*)>=5
    order by count(*) desc,template_code,inacbg_code,class_code limit 100
  )
  select jsonb_build_object('import_id',$1::text::uuid,'method','mrn_normalized_admission_discharge_unique_candidate_v1',
    'episodes',(select count(*) from classified),
    'states',coalesce((select jsonb_agg(jsonb_build_object('state',match_state,'count',n) order by match_state) from grouped),'[]'::jsonb),
    'cohorts',coalesce((select jsonb_agg(to_jsonb(c) order by c.n desc,c.template_code,c.inacbg_code,c.class_code) from comparable c),'[]'::jsonb),
    'cohort_limit',100,'minimum_cohort',5))::text"#;
const COVERAGE: &str = r#"SELECT (with batch0 as materialized(
 select e.id,e.admission_date,e.discharge_date,
 case when trim(i.medical_record_number) ~ '^[0-9][0-9 .-]{0,20}$' then aureka_quality.normalize_no_rm(i.medical_record_number) end mrn
 from aureka_quality.realcost_episodes e left join aureka_quality.realcost_patient_identity i on i.episode_id=e.id
 where e.import_id=$1::text::uuid
 ), batch as materialized(
 select b.*,count(*) over(partition by mrn,admission_date,discharge_date) batch_keys from batch0 b
 ), index_rows as materialized(
 select aureka_quality.normalize_no_rm(p.no_rm) mrn,p.patient_id
 from aureka_quality.patient_index p
 where p.patient_id is not null and trim(p.no_rm) ~ '^[0-9][0-9 .-]{0,20}$'
 ), indexed as materialized(
 select distinct i.mrn,i.patient_id from index_rows i where i.mrn is not null and exists(select 1 from batch b where b.mrn=i.mrn)
 ), indexed_counts as materialized(
 select mrn,count(*) patient_matches from indexed group by mrn
 ), approved as materialized(
 select distinct l.encounter_id,l.patient_id,l.admission_day,l.discharge_day
 from aureka_quality.approved_canonical_encounter_links l
 where l.room_id=ANY($2::bigint[])
 ), matched as materialized(
 select b.id,count(distinct a.encounter_id) encounter_matches
 from batch b join indexed i on i.mrn=b.mrn join approved a on a.patient_id=i.patient_id and a.admission_day=b.admission_date and a.discharge_day=b.discharge_date
 group by b.id
 ), classified as (
 select b.id,case when b.mrn is null or b.admission_date is null or b.discharge_date is null or b.discharge_date<b.admission_date then 'identity_or_dates_missing' when b.batch_keys<>1 or coalesce(i.patient_matches,0)>1 or coalesce(m.encounter_matches,0)>1 then 'ambiguous' when coalesce(i.patient_matches,0)=0 then 'patient_not_indexed' when coalesce(m.encounter_matches,0)=0 then 'no_approved_encounter' when i.patient_matches=1 and m.encounter_matches=1 then 'unique_approved_encounter_candidate' else 'ambiguous' end state
 from batch b left join indexed_counts i on i.mrn=b.mrn left join matched m on m.id=b.id
 ), counts as (select state,count(*) n from classified group by state)
 select jsonb_build_object('import_id',$1::text::uuid,'basis','approved_encounter_exact_candidate_v1','episodes',(select count(*) from batch),
 'states',coalesce((select jsonb_agg(jsonb_build_object('state',state,'count',n) order by state) from counts),'[]'::jsonb)))::text"#;

const EPISODE_KEYS: &[&str] = &[
    "id",
    "source_row",
    "episode_key_hash",
    "admission_date",
    "discharge_date",
    "class_code",
    "inacbg_code",
    "inacbg_description",
    "tariff_inacbg",
    "tarif_rs",
    "total_tarif",
    "tarif_poli_eks",
    "los",
    "icu_indicator",
    "icu_los",
    "vent_hour",
    "discharge_status",
    "diagnosis_codes",
    "procedure_codes",
    "cost_components",
    "billing_group",
    "billing_group_total_tarif_rs",
    "source_payload",
];
const IDENTITY_KEYS: &[&str] = &[
    "episode_id",
    "patient_name",
    "medical_record_number",
    "sep_number",
    "insurance_number",
    "attending_physician",
    "coder_id",
];
impl QualityRepository {
    pub async fn can_read_realcost(&self, actor: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let ok = can_read(&c);
        tx.commit().await?;
        Ok(ok)
    }
    pub async fn can_write_realcost(&self, actor: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let ok = can_write(&c);
        tx.commit().await?;
        Ok(ok)
    }
    pub async fn realcost_dashboard(&self, actor: Uuid, import: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_read(&c) {
            return Err(RpcError::Forbidden);
        }
        require(&mut tx, &c, "realcost.read.aggregate").await?;
        completed(&mut tx, import).await?;
        let result = parse(
            sqlx::query_scalar::<_, String>(DASHBOARD)
                .bind(import.to_string())
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn realcost_clinical_linkage(&self, actor: Uuid, import: Uuid) -> Result<Value> {
        self.realcost_linkage(actor, import, false).await
    }
    pub async fn realcost_canonical_coverage(&self, actor: Uuid, import: Uuid) -> Result<Value> {
        self.realcost_linkage(actor, import, true).await
    }
    async fn realcost_linkage(&self, actor: Uuid, import: Uuid, canonical: bool) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        for key in [
            "realcost.read.aggregate",
            "realcost.read.detail",
            "patient.read.identifiable",
            "patient.read.clinical_detail",
            "patient.read.quality_profile",
        ] {
            require(&mut tx, &c, key).await?;
        }
        completed(&mut tx, import).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw = sqlx::query_scalar::<_, String>(if canonical { COVERAGE } else { LINKAGE })
            .bind(import.to_string())
            .bind(rooms)
            .fetch_one(&mut *tx)
            .await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    /// A paired, atomic batch. The server parser must strip identifying fields
    /// from the analytical source_payload before invoking this candidate.
    pub async fn stage_realcost_batch(
        &self,
        actor: Uuid,
        import: Uuid,
        offset: i32,
        episodes: Vec<Value>,
        identities: Vec<Value>,
    ) -> Result<i32> {
        if offset < 0
            || episodes.is_empty()
            || episodes.len() > 250
            || episodes.len() != identities.len()
        {
            return Err(RpcError::Invalid);
        }
        let mut keys = HashSet::new();
        let mut source_rows = HashSet::new();
        let mut hashes = HashSet::new();
        for e in &episodes {
            let o = e.as_object().ok_or(RpcError::Invalid)?;
            if o.keys().any(|k| !EPISODE_KEYS.contains(&k.as_str()))
                || !keys.insert(id(e, "id")?)
                || !source_rows.insert(
                    integer(e, "source_row")
                        .filter(|n| *n > 0)
                        .ok_or(RpcError::Invalid)?,
                )
            {
                return Err(RpcError::Invalid);
            }
            let digest = text(e, "episode_key_hash").ok_or(RpcError::Invalid)?;
            if digest.len() != 64
                || !digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                || !hashes.insert(digest)
            {
                return Err(RpcError::Invalid);
            }
            let discharge = date(e, "discharge_date")?.ok_or(RpcError::Invalid)?;
            if date(e, "admission_date")?.is_some_and(|d| d > discharge) {
                return Err(RpcError::Invalid);
            }
            for k in ["cost_components", "billing_group", "source_payload"] {
                if !e[k].is_object() {
                    return Err(RpcError::Invalid);
                }
            }
            // Fail closed until the exact analytical source payload allowlist is ported.
            if !e["source_payload"]
                .as_object()
                .is_some_and(|o| o.is_empty())
            {
                return Err(RpcError::Invalid);
            }
        }
        for i in &identities {
            if i.as_object()
                .ok_or(RpcError::Invalid)?
                .keys()
                .any(|k| !IDENTITY_KEYS.contains(&k.as_str()))
                || !keys.remove(&id(i, "episode_id")?)
            {
                return Err(RpcError::Invalid);
            }
        }
        if !keys.is_empty() {
            return Err(RpcError::Invalid);
        }
        let size = episodes.len() as i32;
        let ep = serde_json::to_string(&episodes).map_err(|_| RpcError::Invalid)?;
        let ident = serde_json::to_string(&identities).map_err(|_| RpcError::Invalid)?;
        if ep.len() + ident.len() > 8_000_000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_write(&c) {
            return Err(RpcError::Forbidden);
        }
        require(&mut tx, &c, "realcost.import").await?;
        let (current,limit)=sqlx::query_as::<_,(i32,i32)>("SELECT imported_rows,source_rows FROM aureka_quality.realcost_imports
            WHERE id=$1::text::uuid AND imported_by=$2::text::uuid AND status='processing' FOR UPDATE")
            .bind(import.to_string()).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let next = current
            .checked_add(size)
            .filter(|n| *n <= limit)
            .ok_or(RpcError::Conflict)?;
        if current != offset {
            return Err(RpcError::Conflict);
        }
        let n=sqlx::query("INSERT INTO aureka_quality.realcost_episodes SELECT e.* FROM jsonb_array_elements($1::text::jsonb) item(payload),
            LATERAL jsonb_populate_record(NULL::aureka_quality.realcost_episodes,item.payload||jsonb_build_object('import_id',$2::text::uuid,'created_at',now())) e")
            .bind(ep).bind(import.to_string()).execute(&mut *tx).await?.rows_affected();
        let m=sqlx::query("INSERT INTO aureka_quality.realcost_patient_identity SELECT i.* FROM jsonb_array_elements($1::text::jsonb) item(payload),
            LATERAL jsonb_populate_record(NULL::aureka_quality.realcost_patient_identity,item.payload||jsonb_build_object('created_at',now())) i")
            .bind(ident).execute(&mut *tx).await?.rows_affected();
        if n != size as u64 || m != n {
            return Err(RpcError::Conflict);
        }
        if sqlx::query("UPDATE aureka_quality.realcost_imports SET imported_rows=$2 WHERE id=$1::text::uuid AND imported_rows=$3 AND status='processing'")
            .bind(import.to_string()).bind(next).bind(current).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(next)
    }
}

impl QualityRepository {
    /// Replace a draft audit's cost and revenue items in one transaction.
    /// The parent row lock serializes all cooperating writers. PostgreSQL
    /// generated numeric totals retain exact currency precision.
    pub async fn replace_realcost_items(
        &self,
        actor: Uuid,
        audit: Uuid,
        cost: Vec<Value>,
        revenue: Vec<Value>,
    ) -> Result<Value> {
        if cost.len() + revenue.len() > 2000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_write(&c) {
            return Err(RpcError::Forbidden);
        }
        require(&mut tx, &c, "realcost.read.detail").await?;
        let (room,status)=sqlx::query_as::<_,(i64,String)>("SELECT room_id,status FROM aureka_quality.realcost_audits WHERE id=$1::text::uuid FOR UPDATE")
            .bind(audit.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        if status != "draft" {
            return Err(RpcError::Conflict);
        }
        for (items, is_cost) in [(&cost, true), (&revenue, false)] {
            for item in items {
                let keys = if is_cost {
                    &[
                        "cost_category",
                        "item_code",
                        "item_name",
                        "quantity",
                        "unit_name",
                        "unit_cost",
                        "source_reference",
                    ][..]
                } else {
                    &[
                        "revenue_category",
                        "item_name",
                        "quantity",
                        "unit_price",
                        "source_reference",
                    ][..]
                };
                if item
                    .as_object()
                    .ok_or(RpcError::Invalid)?
                    .keys()
                    .any(|k| !keys.contains(&k.as_str()))
                    || text(item, "item_name").is_none_or(|s| s.trim().is_empty())
                {
                    return Err(RpcError::Invalid);
                }
                for key in ["quantity", if is_cost { "unit_cost" } else { "unit_price" }] {
                    let s = field(item, key).ok_or(RpcError::Invalid)?;
                    if s.len() > 24
                        || !s.bytes().any(|b| b.is_ascii_digit())
                        || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                    {
                        return Err(RpcError::Invalid);
                    }
                }
            }
            let payload = serde_json::to_string(items).map_err(|_| RpcError::Invalid)?;
            if payload.len() > 2_000_000 {
                return Err(RpcError::Invalid);
            }
            let (delete, insert) = if is_cost {
                ("DELETE FROM aureka_quality.realcost_cost_items WHERE audit_id=$1::text::uuid",
                 "INSERT INTO aureka_quality.realcost_cost_items(audit_id,cost_category,item_code,item_name,quantity,unit_name,unit_cost,source_reference,created_by)
                  SELECT $1::text::uuid,x.cost_category,x.item_code,x.item_name,x.quantity,coalesce(x.unit_name,'unit'),x.unit_cost,x.source_reference,$3::text::uuid
                  FROM jsonb_to_recordset($2::text::jsonb)x(cost_category text,item_code text,item_name text,quantity numeric,unit_name text,unit_cost numeric,source_reference text)")
            } else {
                ("DELETE FROM aureka_quality.realcost_revenue_items WHERE audit_id=$1::text::uuid",
                 "INSERT INTO aureka_quality.realcost_revenue_items(audit_id,revenue_category,item_name,quantity,unit_price,source_reference,created_by)
                  SELECT $1::text::uuid,x.revenue_category,x.item_name,x.quantity,x.unit_price,x.source_reference,$3::text::uuid
                  FROM jsonb_to_recordset($2::text::jsonb)x(revenue_category text,item_name text,quantity numeric,unit_price numeric,source_reference text)")
            };
            sqlx::query(delete)
                .bind(audit.to_string())
                .execute(&mut *tx)
                .await?;
            let n = sqlx::query(insert)
                .bind(audit.to_string())
                .bind(payload)
                .bind(actor.to_string())
                .execute(&mut *tx)
                .await?
                .rows_affected();
            if n != items.len() as u64 {
                return Err(RpcError::Conflict);
            }
        }
        let raw=sqlx::query_scalar::<_,String>("UPDATE aureka_quality.realcost_audits a SET total_cost=coalesce((
            SELECT sum(i.total_cost) FROM aureka_quality.realcost_cost_items i WHERE i.audit_id=a.id),0),
            total_revenue=coalesce((SELECT sum(i.total_revenue) FROM aureka_quality.realcost_revenue_items i WHERE i.audit_id=a.id),0),
            updated_at=now(),updated_by=$2::text::uuid WHERE id=$1::text::uuid AND status='draft'
            RETURNING jsonb_build_object('id',id,'total_cost',total_cost,'total_revenue',total_revenue,'cost_variance',cost_variance,'cost_to_revenue_ratio',cost_to_revenue_ratio)::text")
            .bind(audit.to_string()).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
