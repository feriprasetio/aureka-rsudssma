//! Native patient safety repository. No public routes, grants or live data migration.
//! Actor UUIDs originate only from verified sessions.
use super::*;
use super::governance_rpc::{me,scoped,Caller};
use aureka_engine::risk_workflow::recalculate_fmea;

fn can_manage(c:&Caller)->bool{matches!(c.role.as_str(),"ADMIN"|"PMKP"|"MANAGEMENT")}
async fn require_permission(tx:&mut Transaction<'_,Postgres>,c:&Caller,key:&str)->Result<()>{
    let granted=sqlx::query_scalar::<_,bool>("SELECT granted FROM aureka_governance.role_permissions
        WHERE role_code=$1 AND permission=$2 FOR SHARE").bind(&c.role).bind(key)
        .fetch_optional(&mut **tx).await?.unwrap_or(false);
    if granted{Ok(())}else{Err(RpcError::Forbidden)}
}
fn required(p:&Value,key:&str,min:usize)->Result<String>{
    let s=text(p,key).unwrap_or("").trim_matches(' ');
    if s.chars().count()<min||s.chars().count()>10000{return Err(RpcError::Invalid);}
    Ok(s.into())
}
fn uuid_opt(p:&Value,key:&str)->Result<Option<Uuid>>{
    optional(p,key).map(|s|Uuid::parse_str(&s).map_err(|_|RpcError::Invalid)).transpose()
}
async fn incident_scope(tx:&mut Transaction<'_,Postgres>,actor:Uuid,c:&Caller,id:Uuid)->Result<(i64,String,String,String)>{
    let (room,unit,kind,code,status)=sqlx::query_as::<_,(Option<i64>,String,String,String,String)>(
        "SELECT room_id,unit_name,incident_type,incident_code,status FROM aureka_patient_safety.incidents
        WHERE id=$1::text::uuid FOR UPDATE").bind(id.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    let room=room.ok_or(RpcError::Forbidden)?;
    room_access(tx,actor,&c.role,c.primary,room).await?;
    if status=="draft"{return Err(RpcError::Conflict);}
    Ok((room,unit,kind,code))
}
/// Internal source touch_and_audit equivalent; call in the same transaction as
/// incident/investigation insert or update, not as a separately exposed operation.
pub(super) async fn touch_and_audit(tx:&mut Transaction<'_,Postgres>,actor:Uuid,entity:&str,id:Uuid,action:&str)->Result<()>{
    if !matches!(action,"INSERT"|"UPDATE"){return Err(RpcError::Invalid);}
    let sql=match entity{
        "incident"=>"UPDATE aureka_patient_safety.incidents SET updated_at=now() WHERE id=$1::text::uuid",
        "investigation"=>"UPDATE aureka_patient_safety.investigations SET updated_at=now() WHERE id=$1::text::uuid",
        _=>return Err(RpcError::Invalid),
    };
    if sqlx::query(sql).bind(id.to_string()).execute(&mut **tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
    sqlx::query("INSERT INTO aureka_patient_safety.audit_log(entity_type,entity_id,action,actor_user_id)
        VALUES($1,$2::text::uuid,$3,$4::text::uuid)").bind(entity).bind(id.to_string()).bind(action)
        .bind(actor.to_string()).execute(&mut **tx).await?;
    Ok(())
}
impl QualityRepository {
    pub async fn can_manage_safety_workflow(&self,actor:Uuid)->Result<bool>{
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        let result=can_manage(&c);
        tx.commit().await?;
        Ok(result)
    }
    pub async fn can_export_safety_survey(&self,actor:Uuid)->Result<bool>{
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        let result=c.role=="ADMIN";
        tx.commit().await?;
        Ok(result)
    }
    pub async fn reactive_fmea_save(&self,actor:Uuid,p:Value)->Result<Uuid>{
        let incident=uuid_opt(&p,"source_incident_id")?.ok_or(RpcError::Invalid)?;
        let risk=uuid_opt(&p,"risk_register_id")?;
        let mode=required(&p,"failure_mode",5)?;
        let effect=required(&p,"failure_effect",5)?;
        let causes=required(&p,"causes",5)?;
        let action=required(&p,"action_plan",5)?;
        let owner=required(&p,"owner_name",2)?;
        let rating_input=|key|integer(&p,key).filter(|n|(1..=5).contains(n)).map(|n|n as i32).ok_or(RpcError::Invalid);
        let s=rating_input("severity")?;let o=rating_input("occurrence")?;let d=rating_input("detection")?;
        let rating=recalculate_fmea(s,o,d).map_err(|_|RpcError::Invalid)?;
        let due=date(&p,"target_date")?;
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        if !can_manage(&c){return Err(RpcError::Forbidden);}
        require_permission(&mut tx,&c,"incident.read.investigation_detail").await?;
        let (_room,unit,kind,incident_code)=incident_scope(&mut tx,actor,&c,incident).await?;
        if let Some(risk)=risk{
            require_permission(&mut tx,&c,"risk.read").await?;
            let room=sqlx::query_scalar::<_,Option<i64>>("SELECT unit_id FROM aureka_risk.risk_register
                WHERE id=$1::text::uuid FOR SHARE").bind(risk.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
            scoped(&mut tx,actor,&c,room).await?;
        }
        let exists=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_risk.fmea_analyses
            WHERE analysis_type='reactive' AND source_incident_id=$1::text::uuid)").bind(incident.to_string()).fetch_one(&mut *tx).await?;
        if exists{return Err(RpcError::Conflict);}
        let code=optional(&p,"fmea_code").map(|s|s.trim_matches(' ').to_owned()).filter(|s|!s.is_empty());
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_risk.fmea_analyses
            (fmea_code,risk_register_id,unit_name,process_name,failure_mode,failure_effect,causes,existing_controls,
            severity,occurrence,detection,rpn,priority,action_plan,owner_name,target_date,status,created_by,updated_by,
            source_data,analysis_type,source_incident_id,incident_code_snapshot)
            VALUES(coalesce($1,'FMEA-R-'||to_char(now(),'YYYY')||'-'||upper(substr(replace(gen_random_uuid()::text,'-',''),1,8))),
            $2::text::uuid,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16::text::date,'Open',
            $17::text::uuid,$17::text::uuid,jsonb_build_object('source','patient_safety_incident','incident_id',$18::text::uuid,
            'incident_code',$19::text),'reactive',$18::text::uuid,$19) RETURNING id::text")
            .bind(code).bind(risk.map(|r|r.to_string())).bind(if unit.is_empty(){"Unit tidak tercatat"}else{&unit})
            .bind(if kind.is_empty(){"Proses pelayanan"}else{&kind}).bind(mode).bind(effect).bind(causes)
            .bind(text(&p,"existing_controls").unwrap_or("")).bind(s as i16).bind(o as i16).bind(d as i16)
            .bind(rating.rpn as i16).bind(rating.priority).bind(action).bind(owner).bind(due).bind(actor.to_string())
            .bind(incident.to_string()).bind(incident_code).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_|RpcError::Database)
    }
    pub async fn reactive_fmea_update_status(&self,actor:Uuid,id:Uuid,status:&str)->Result<bool>{
        if !matches!(status,"Open"|"In Progress"|"Evaluated"|"Closed"){return Err(RpcError::Invalid);}
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        if !can_manage(&c){return Err(RpcError::Forbidden);}
        require_permission(&mut tx,&c,"incident.read.investigation_detail").await?;
        let incident=sqlx::query_scalar::<_,String>("SELECT source_incident_id::text FROM aureka_risk.fmea_analyses
            WHERE id=$1::text::uuid AND analysis_type='reactive'").bind(id.to_string())
            .fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let incident=Uuid::parse_str(&incident).map_err(|_|RpcError::Database)?;
        incident_scope(&mut tx,actor,&c,incident).await?;
        let n=sqlx::query("UPDATE aureka_risk.fmea_analyses SET status=$2,updated_by=$3::text::uuid,updated_at=now()
            WHERE id=$1::text::uuid AND analysis_type='reactive' AND source_incident_id=$4::text::uuid")
            .bind(id.to_string()).bind(status).bind(actor.to_string()).bind(incident.to_string()).execute(&mut *tx).await?.rows_affected();
        if n!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(true)
    }

    /// Anonymous survey submission. No actor identifiers stored in survey rows.
    /// A dedicated HTTP route must also omit request body/identity from logs.
    pub async fn submit_anonymous_safety_survey(&self,actor:Uuid,p:Value)->Result<()>{
        let fields=p.as_object().ok_or(RpcError::Invalid)?;
        if fields.keys().any(|k|!matches!(k.as_str(),"survey_period"|"unit_name"|"profession_group"|"hospital_tenure"|
            "unit_tenure"|"shift_pattern"|"primary_role"|"direct_patient_contact"|"answers")){return Err(RpcError::Invalid);}
        let period=required(&p,"survey_period",1)?;
        let unit=required(&p,"unit_name",1)?;
        let profession=required(&p,"profession_group",1)?;
        let answers=p.get("answers").and_then(Value::as_object).ok_or(RpcError::Invalid)?;
        // No free-text answers at this boundary: avoid indirect identification.
        if answers.len()>100||answers.keys().any(|k|k.is_empty()||k.len()>20||!k.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'))
            ||answers.values().any(|v|!v.is_null()&&!v.is_boolean()&&!v.is_number()&&
                !v.as_str().is_some_and(|s|s.len()<=3&&s.bytes().all(|b|b.is_ascii_digit()))){
            return Err(RpcError::Invalid);}
        let answered=answers.values().filter(|v|!v.is_null()).count() as i32;
        let mut tx=self.pool.begin().await?;
        let c=me(&mut tx,actor).await?;
        let room=sqlx::query_scalar::<_,i64>("SELECT id FROM public.master_rooms WHERE name=$1 AND is_active FOR SHARE")
            .bind(&unit).fetch_optional(&mut *tx).await?.ok_or(RpcError::Invalid)?;
        room_access(&mut tx,actor,&c.role,c.primary,room).await?;
        sqlx::query("INSERT INTO aureka_patient_safety.culture_responses
            (survey_period,unit_name,profession_group,hospital_tenure,unit_tenure,shift_pattern,primary_role,direct_patient_contact,
            answers,answered_item_count,identity_mode,respondent_identity_confirmed)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10,'anonymous',false)")
            .bind(period).bind(unit).bind(profession).bind(text(&p,"hospital_tenure").unwrap_or(""))
            .bind(text(&p,"unit_tenure").unwrap_or("")).bind(text(&p,"shift_pattern").unwrap_or(""))
            .bind(text(&p,"primary_role").unwrap_or("")).bind(text(&p,"direct_patient_contact").unwrap_or(""))
            .bind(Value::Object(answers.clone()).to_string()).bind(answered).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}
