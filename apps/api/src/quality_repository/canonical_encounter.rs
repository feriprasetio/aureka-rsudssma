//! Canonical encounter review candidates. Never accept actor from client JSON.
//! Views must be installed with invoker security and session-bound RLS before use.
use super::*;
use super::governance_rpc::{me,Caller};
use aureka_engine::encounter_cohort::{self,CivilDate,EncounterInput};

pub(super) async fn granted(tx:&mut Transaction<'_,Postgres>,c:&Caller,key:&str)->Result<bool>{
    Ok(sqlx::query_scalar::<_,bool>("SELECT granted FROM aureka_governance.role_permissions
        WHERE role_code=$1 AND permission=$2 FOR SHARE")
        .bind(&c.role).bind(key).fetch_optional(&mut **tx).await?.unwrap_or(false))
}
pub(super) async fn require(tx:&mut Transaction<'_,Postgres>,c:&Caller,key:&str)->Result<()>{
    if granted(tx,c,key).await?{Ok(())}else{Err(RpcError::Forbidden)}
}
pub(super) async fn clinical_access(tx:&mut Transaction<'_,Postgres>,c:&Caller)->Result<()>{
    for key in ["patient.read.identifiable","patient.read.quality_profile","patient.read.clinical_detail"]{
        require(tx,c,key).await?;
    }
    Ok(())
}
pub(super) async fn review_allowed(tx:&mut Transaction<'_,Postgres>,c:&Caller)->Result<()>{
    if !matches!(c.role.as_str(),"ADMIN"|"PMKP"){return Err(RpcError::Forbidden);}
    clinical_access(tx,c).await
}
async fn reference_hash(tx:&mut Transaction<'_,Postgres>,reference:&str)->Result<Vec<u8>>{
    let s=reference.trim_matches(' ');
    if !(3..=128).contains(&s.len())||!s.as_bytes()[0].is_ascii_alphanumeric()
        ||!s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._:/-".contains(&b)){return Err(RpcError::Invalid);}
    Ok(sqlx::query_scalar::<_,Vec<u8>>("SELECT sha256(convert_to('SIMRS:'||$1,'UTF8'))")
        .bind(s).fetch_one(&mut **tx).await?)
}
pub(super) async fn lock_encounter_scope(tx:&mut Transaction<'_,Postgres>)->Result<()>{
    sqlx::query("SELECT pg_advisory_xact_lock(775021,0)").execute(&mut **tx).await?;
    Ok(())
}
#[derive(Debug)]
struct Source{room:i64,status:String,state:String,patient:Option<String>,admit:Option<String>,discharge:Option<String>}
impl Source{
    fn eligible(&self)->bool{
        self.status=="validated"&&matches!(self.state.as_str(),"source_unique"|"repeated_key")
            &&self.patient.is_some()&&self.admit.is_some()&&self.discharge.is_some()
    }
}
async fn source(tx:&mut Transaction<'_,Postgres>,actor:Uuid,c:&Caller,record:Uuid,lock:bool)->Result<Source>{
    if lock{
        let room=sqlx::query_scalar::<_,i64>("SELECT room_id FROM aureka_quality.quality_records WHERE id=$1::text::uuid FOR UPDATE")
            .bind(record.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
        room_access(tx,actor,&c.role,c.primary,room).await?;
    }
    let (room,status,state,patient,admit,discharge)=sqlx::query_as::<_,(i64,String,String,Option<String>,Option<String>,Option<String>)>(
        "SELECT room_id,status,episode_state,patient_index_id::text,admission_day::text,discharge_day::text
        FROM aureka_quality.historical_record_candidates WHERE id=$1::text::uuid")
        .bind(record.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    room_access(tx,actor,&c.role,c.primary,room).await?;
    Ok(Source{room,status,state,patient,admit,discharge})
}
struct Link{id:String,status:String,proposer:String,encounter:String,patient:String,admit:String,discharge:String,hash:Vec<u8>}
impl Link{
    fn live(&self,s:&Source)->bool{s.eligible()&&s.patient.as_deref()==Some(&self.patient)
        &&s.admit.as_deref()==Some(&self.admit)&&s.discharge.as_deref()==Some(&self.discharge)}
}
async fn active_link(tx:&mut Transaction<'_,Postgres>,record:Uuid,lock:bool)->Result<Option<Link>>{
    let base="SELECT l.id::text,l.status,l.proposed_by::text,e.id::text,e.patient_id::text,e.admission_day::text,e.discharge_day::text,e.reference_hash
        FROM aureka_quality.canonical_encounter_links l JOIN aureka_quality.canonical_encounters e ON e.id=l.encounter_id
        WHERE l.record_id=$1::text::uuid AND l.status IN ('pending','approved')";
    let query=if lock{format!("{base} FOR UPDATE OF l FOR SHARE OF e")}else{base.into()};
    let rows=sqlx::query_as::<_,(String,String,String,String,String,String,String,Vec<u8>)>(&query)
        .bind(record.to_string()).fetch_all(&mut **tx).await?;
    if rows.len()>1{return Err(RpcError::Conflict);}
    Ok(rows.into_iter().next().map(|r|Link{id:r.0,status:r.1,proposer:r.2,encounter:r.3,patient:r.4,admit:r.5,discharge:r.6,hash:r.7}))
}
pub(super) async fn scoped_rooms(tx:&mut Transaction<'_,Postgres>,actor:Uuid,c:&Caller,room:Option<i64>)->Result<Vec<i64>>{
    let rooms=sqlx::query_scalar::<_,i64>("SELECT m.id FROM public.master_rooms m WHERE m.is_active
        AND ($1::bigint IS NULL OR m.id=$1) AND ($2 IN ('ADMIN','PMKP') OR m.id=$3
        OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments a WHERE a.user_id=$4::text::uuid AND a.room_id=m.id AND a.is_active))
        ORDER BY m.id").bind(room).bind(&c.role).bind(c.primary).bind(actor.to_string()).fetch_all(&mut **tx).await?;
    if rooms.is_empty(){return Err(RpcError::Forbidden);}
    Ok(rooms)
}
impl QualityRepository {
    pub async fn propose_canonical_encounter(&self,actor:Uuid,record:Uuid,reference:&str)->Result<Value>{
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        review_allowed(&mut tx,&c).await?;
        if c.role!="ADMIN"{return Err(RpcError::Forbidden);}
        lock_encounter_scope(&mut tx).await?;
        let s=source(&mut tx,actor,&c,record,true).await?;
        if !s.eligible()||active_link(&mut tx,record,true).await?.is_some(){return Err(RpcError::Conflict);}
        let hash=reference_hash(&mut tx,reference).await?;
        let existing=sqlx::query_as::<_,(String,String,String,String)>("SELECT id::text,patient_id::text,admission_day::text,discharge_day::text
            FROM aureka_quality.canonical_encounters WHERE reference_hash=$1 FOR SHARE")
            .bind(&hash).fetch_optional(&mut *tx).await?;
        let key=if let Some((key,patient,admit,discharge))=existing{
            if s.patient.as_deref()!=Some(&patient)||s.admit.as_deref()!=Some(&admit)||s.discharge.as_deref()!=Some(&discharge){
                return Err(RpcError::Conflict);
            }
            key
        }else{
            sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.canonical_encounters
                (reference_hash,patient_id,admission_day,discharge_day,created_by)
                VALUES($1,$2::text::uuid,$3::text::date,$4::text::date,$5::text::uuid) RETURNING id::text")
                .bind(hash).bind(s.patient).bind(s.admit).bind(s.discharge).bind(actor.to_string()).fetch_one(&mut *tx).await?
        };
        sqlx::query("INSERT INTO aureka_quality.canonical_encounter_links(encounter_id,record_id,proposed_by)
            VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid)")
            .bind(key).bind(record.to_string()).bind(actor.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(serde_json::json!({"record_id":record,"status":"pending"}))
    }
    pub async fn decide_canonical_encounter(&self,actor:Uuid,record:Uuid,decision:&str,reference:Option<&str>)->Result<Value>{
        if !matches!(decision,"approve"|"reject"|"withdraw"){return Err(RpcError::Invalid);}
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        review_allowed(&mut tx,&c).await?;
        lock_encounter_scope(&mut tx).await?;
        let room=sqlx::query_scalar::<_,i64>("SELECT room_id FROM aureka_quality.quality_records WHERE id=$1::text::uuid FOR UPDATE")
            .bind(record.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        room_access(&mut tx,actor,&c.role,c.primary,room).await?;
        let l=active_link(&mut tx,record,true).await?.ok_or(RpcError::Conflict)?;
        let status=if decision=="withdraw"{
            if l.status!="approved"{return Err(RpcError::Conflict);}
            sqlx::query("UPDATE aureka_quality.canonical_encounter_links SET status='withdrawn',withdrawn_by=$2::text::uuid,withdrawn_at=now() WHERE id=$1::text::uuid")
                .bind(&l.id).bind(actor.to_string()).execute(&mut *tx).await?;
            "withdrawn"
        }else{
            if l.status!="pending"||l.proposer==actor.to_string(){return Err(RpcError::Forbidden);}
            if decision=="approve"{
                let s=source(&mut tx,actor,&c,record,false).await?;
                if !l.live(&s)||l.hash!=reference_hash(&mut tx,reference.ok_or(RpcError::Invalid)?).await?{return Err(RpcError::Conflict);}
            }
            let status=if decision=="approve"{"approved"}else{"rejected"};
            sqlx::query("UPDATE aureka_quality.canonical_encounter_links SET status=$2,reviewed_by=$3::text::uuid,reviewed_at=now() WHERE id=$1::text::uuid")
                .bind(&l.id).bind(status).bind(actor.to_string()).execute(&mut *tx).await?;
            status
        };
        tx.commit().await?;
        Ok(serde_json::json!({"record_id":record,"status":status}))
    }
    pub async fn encounter_review_state(&self,actor:Uuid,record:Uuid)->Result<Value>{
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        clinical_access(&mut tx,&c).await?;
        let can=matches!(c.role.as_str(),"ADMIN"|"PMKP");
        let s=source(&mut tx,actor,&c,record,false).await?;
        let link=active_link(&mut tx,record,false).await?;
        let live=link.as_ref().is_some_and(|l|l.live(&s));
        let pending=link.as_ref().is_some_and(|l|l.status=="pending"&&l.proposer!=actor.to_string());
        let approved=link.as_ref().is_some_and(|l|l.status=="approved");
        let status=match &link{None=>"unlinked",Some(_) if !live=>"stale",Some(l)=>l.status.as_str()};
        let result=serde_json::json!({"record_id":record,"source_state":s.state,"admission_day":s.admit,"discharge_day":s.discharge,
            "eligible":s.eligible(),"status":status,"canonical_id":link.as_ref().filter(|_|live&&approved).map(|l|&l.encounter),
            "can_propose":can&&c.role=="ADMIN"&&link.is_none()&&s.eligible(),"can_review":can&&live&&pending,
            "can_reject":can&&pending,"can_withdraw":can&&approved});
        tx.commit().await?;
        Ok(result)
    }
    pub async fn approved_encounter_analytics(&self,actor:Uuid,year:i32,room:Option<i64>)->Result<Value>{
        if !(2000..=2100).contains(&year){return Err(RpcError::Invalid);}
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        require(&mut tx,&c,"quality.read.aggregate").await?;
        require(&mut tx,&c,"patient.read.clinical_detail").await?;
        let rooms=scoped_rooms(&mut tx,actor,&c,room).await?;
        let today=sqlx::query_scalar::<_,String>("SELECT (now() AT TIME ZONE 'Asia/Pontianak')::date::text").fetch_one(&mut *tx).await?;
        let raw=sqlx::query_scalar::<_,String>("WITH scoped AS MATERIALIZED(
            SELECT encounter_id,patient_id,admission_day,discharge_day,count(*) source_records
            FROM aureka_quality.approved_canonical_encounter_links WHERE room_id=ANY($1::bigint[]) AND discharge_day<=$2::text::date
            GROUP BY encounter_id,patient_id,admission_day,discharge_day
            ), bounds AS (SELECT patient_id,min(admission_day) earliest_admission,max(discharge_day)+30 latest_followup
            FROM scoped WHERE discharge_day>=make_date($3,1,1) AND discharge_day<make_date($3+1,1,1) GROUP BY patient_id),
            bounded AS (SELECT e.* FROM scoped e JOIN bounds b ON b.patient_id=e.patient_id
            WHERE e.discharge_day>=b.earliest_admission AND e.admission_day<=b.latest_followup LIMIT 100001)
            SELECT coalesce(jsonb_agg(to_jsonb(bounded)),'[]'::jsonb)::text FROM bounded")
            .bind(rooms).bind(&today).bind(year).fetch_one(&mut *tx).await?;
        let rows:Vec<EncounterInput>=serde_json::from_str(&raw).map_err(|_|RpcError::Database)?;
        if rows.len()>100000{return Err(RpcError::Conflict);}
        let as_of=CivilDate::parse(&today).ok_or(RpcError::Database)?;
        let metrics=encounter_cohort::canonical_encounter_cohort(&rows,year,as_of).map_err(|_|RpcError::Invalid)?;
        let mut result=serde_json::to_value(metrics).map_err(|_|RpcError::Database)?;
        result["year"]=serde_json::json!(year);
        result["room_id"]=serde_json::json!(room);
        result["as_of"]=serde_json::json!(today);
        result["basis"]=serde_json::json!("approved_encounter_discharge_year_v1");
        tx.commit().await?;
        Ok(result)
    }
}
