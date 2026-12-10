//! Annual program, priority, and recommendation repository candidates.
use super::governance_rpc::{me, scoped, source_role, write_audit};
use super::*;

fn year(p: &Value, key: &str, min: i64) -> Result<i32> {
    integer(p, key)
        .filter(|n| (*n >= min) && *n <= 2200)
        .map(|n| n as i32)
        .ok_or(RpcError::Invalid)
}
fn nonempty(p: &Value, key: &str, min: usize) -> Result<String> {
    let s = text(p, key).unwrap_or("").trim_matches(' ');
    if s.chars().count() < min || s.chars().count() > 10000 {
        return Err(RpcError::Invalid);
    }
    Ok(s.into())
}
fn selected_id(p: &Value) -> Result<Option<String>> {
    optional(p, "id")
        .map(|s| {
            Uuid::parse_str(&s)
                .map(|u| u.to_string())
                .map_err(|_| RpcError::Invalid)
        })
        .transpose()
}
fn owner(p: &Value) -> Result<Option<i64>> {
    if optional(p, "owner_room_id").is_none() {
        return Ok(None);
    }
    integer(p, "owner_room_id")
        .filter(|r| *r > 0)
        .map(Some)
        .ok_or(RpcError::Invalid)
}
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
async fn ensure_room(tx: &mut Transaction<'_, Postgres>, room: Option<i64>) -> Result<()> {
    if let Some(room) = room {
        let found = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(room)
        .fetch_optional(&mut **tx)
        .await?;
        if found.is_none() {
            return Err(RpcError::Conflict);
        }
    }
    Ok(())
}
impl QualityRepository {
    pub async fn gov_program_activity_list(&self, actor: Uuid, year: i32) -> Result<Value> {
        if !(2020..=2200).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('activities',coalesce((
            SELECT jsonb_agg(to_jsonb(a)||jsonb_build_object('room_name',m.name) ORDER BY a.start_date,a.end_date,a.title,a.id)
            FROM aureka_governance.annual_program_activities a LEFT JOIN public.master_rooms m ON m.id=a.owner_room_id
            WHERE a.program_year=$1 AND ($2 IN ('ADMIN','PMKP','MANAGEMENT','DIREKTUR','DEWAN_PENGAWAS')
            OR (a.owner_room_id IS NOT NULL AND (a.owner_room_id=$3 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments x
            WHERE x.user_id=$4::text::uuid AND x.room_id=a.owner_room_id AND x.is_active))))),'[]'::jsonb),
            'can_manage',$2 IN ('ADMIN','PMKP'),'program_year',$1)::text")
            .bind(year).bind(&c.role).bind(c.primary).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        parse(raw)
    }

    pub async fn gov_program_activity_save(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        let id = selected_id(&p)?;
        let year = year(&p, "program_year", 2020)?;
        let title = nonempty(&p, "title", 5)?;
        let room = owner(&p)?;
        let start = date(&p, "start_date")?.ok_or(RpcError::Invalid)?;
        let end = date(&p, "end_date")?.ok_or(RpcError::Invalid)?;
        let prefix = format!("{year:04}-");
        if end < start || !start.starts_with(&prefix) || !end.starts_with(&prefix) {
            return Err(RpcError::Invalid);
        }
        let status = text(&p, "status")
            .filter(|s| !s.is_empty())
            .unwrap_or("planned");
        let progress = if optional(&p, "progress_percent").is_none() {
            0
        } else {
            integer(&p, "progress_percent")
                .filter(|n| *n <= 100)
                .ok_or(RpcError::Invalid)? as i32
        };
        if !matches!(
            status,
            "planned" | "in_progress" | "completed" | "on_hold" | "cancelled"
        ) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        scoped(&mut tx, actor, &c, room).await?;
        ensure_room(&mut tx, room).await?;
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_governance.annual_program_activities AS t
            (id,program_year,title,description,expected_output,owner_room_id,responsible_person,start_date,end_date,status,progress_percent,created_by,updated_by)
            SELECT coalesce($1::text::uuid,gen_random_uuid()),$2,$3,$4,$5,$6,$7,$8::text::date,$9::text::date,$10,$11,$12::text::uuid,$12::text::uuid
            WHERE $1::text IS NULL OR EXISTS(SELECT 1 FROM aureka_governance.annual_program_activities WHERE id=$1::text::uuid)
            ON CONFLICT(id) DO UPDATE SET program_year=excluded.program_year,title=excluded.title,description=excluded.description,
            expected_output=excluded.expected_output,owner_room_id=excluded.owner_room_id,responsible_person=excluded.responsible_person,
            start_date=excluded.start_date,end_date=excluded.end_date,status=excluded.status,progress_percent=excluded.progress_percent,
            updated_by=excluded.updated_by,updated_at=now() RETURNING id::text")
            .bind(id.as_deref()).bind(year).bind(title).bind(text(&p,"description").unwrap_or(""))
            .bind(text(&p,"expected_output").unwrap_or("")).bind(room).bind(text(&p,"responsible_person").unwrap_or(""))
            .bind(start).bind(end).bind(status).bind(progress).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        write_audit(
            &mut tx,
            actor,
            &c,
            if id.is_some() { "update" } else { "create" },
            "annual_program_activity",
            Some(&key),
            p,
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }

    pub async fn gov_save_priority_area(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        let id = selected_id(&p)?;
        let year = year(&p, "program_year", 2024)?;
        let title = nonempty(&p, "title", 5)?;
        let problem = nonempty(&p, "problem_statement", 10)?;
        let room = owner(&p)?;
        let due = date(&p, "due_date")?;
        let priority = text(&p, "priority").unwrap_or("tinggi");
        let status = text(&p, "status").unwrap_or("aktif");
        if !matches!(priority, "tinggi" | "sedang" | "rendah")
            || !matches!(
                status,
                "aktif" | "berjalan" | "tercapai" | "ditunda" | "dibatalkan"
            )
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        scoped(&mut tx, actor, &c, room).await?;
        ensure_room(&mut tx, room).await?;
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_governance.annual_priority_areas AS t
            (id,program_year,code,title,problem_statement,rationale,target_outcome,priority,owner_room_id,responsible_person,due_date,status,created_by)
            SELECT coalesce($1::text::uuid,gen_random_uuid()),$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::text::date,$12,$13::text::uuid
            WHERE $1::text IS NULL OR EXISTS(SELECT 1 FROM aureka_governance.annual_priority_areas WHERE id=$1::text::uuid)
            ON CONFLICT(id) DO UPDATE SET program_year=excluded.program_year,code=excluded.code,title=excluded.title,
            problem_statement=excluded.problem_statement,rationale=excluded.rationale,target_outcome=excluded.target_outcome,
            priority=excluded.priority,owner_room_id=excluded.owner_room_id,responsible_person=excluded.responsible_person,
            due_date=excluded.due_date,status=excluded.status,updated_at=now() RETURNING id::text")
            .bind(id.as_deref()).bind(year).bind(optional(&p,"code").map(|s|s.trim_matches(' ').to_owned()).filter(|s|!s.is_empty()))
            .bind(title).bind(problem).bind(text(&p,"rationale").unwrap_or("")).bind(text(&p,"target_outcome").unwrap_or(""))
            .bind(priority).bind(room).bind(text(&p,"responsible_person").unwrap_or("")).bind(due).bind(status).bind(actor.to_string())
            .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        write_audit(
            &mut tx,
            actor,
            &c,
            if id.is_some() { "update" } else { "create" },
            "annual_priority_area",
            Some(&key),
            p,
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }

    pub async fn gov_save_recommendation(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        let id = selected_id(&p)?;
        let source = text(&p, "source").filter(|s| !s.is_empty());
        let level = text(&p, "issued_by_level").filter(|s| !s.is_empty());
        let priority = text(&p, "priority").filter(|s| !s.is_empty());
        let status = text(&p, "status").filter(|s| !s.is_empty());
        if source.is_some_and(|s| {
            !matches!(
                s,
                "ketua_pmkp" | "audit" | "risiko" | "insiden" | "program" | "lainnya"
            )
        }) || level
            .is_some_and(|s| !matches!(s, "DEWAN_PENGAWAS" | "DIREKTUR" | "KETUA_PMKP" | "KABID"))
            || priority.is_some_and(|s| !matches!(s, "tinggi" | "sedang" | "rendah"))
            || status.is_some_and(|s| !matches!(s, "aktif" | "selesai" | "dibatalkan"))
        {
            return Err(RpcError::Invalid);
        }
        let given = date(&p, "given_at")?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        let key = if let Some(id) = id.as_deref() {
            sqlx::query_scalar::<_,String>("UPDATE aureka_governance.recommendations SET
                source=coalesce($2,source),issued_by_level=coalesce($3,issued_by_level),title=coalesce($4,title),
                description=coalesce($5,description),priority=coalesce($6,priority),given_by_name=coalesce($7,given_by_name),
                given_at=coalesce($8::text::date,given_at),status=coalesce($9,status),updated_at=now()
                WHERE id=$1::text::uuid RETURNING id::text")
                .bind(id).bind(source).bind(level).bind(text(&p,"title").filter(|s|!s.is_empty()))
                .bind(text(&p,"description")).bind(priority).bind(text(&p,"given_by_name")).bind(given).bind(status)
                .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?
        } else {
            let title = nonempty(&p, "title", 5)?;
            let year = if optional(&p, "program_year").is_none() {
                sqlx::query_scalar::<_, i32>("SELECT extract(year FROM now())::integer")
                    .fetch_one(&mut *tx)
                    .await?
            } else {
                year(&p, "program_year", 2024)?
            };
            let serial = sqlx::query_scalar::<_, i64>(
                "SELECT nextval('aureka_governance.recommendation_code_seq'::regclass)",
            )
            .fetch_one(&mut *tx)
            .await?;
            let code = format!("REK-{year}-{serial:03}");
            sqlx::query_scalar::<_,String>("INSERT INTO aureka_governance.recommendations
                (code,source,issued_by_level,title,description,priority,program_year,given_by_name,given_at,created_by)
                VALUES($1,$2,$3,$4,$5,$6,$7,$8,coalesce($9::text::date,current_date),$10::text::uuid) RETURNING id::text")
                .bind(code).bind(source.unwrap_or("ketua_pmkp")).bind(level.unwrap_or("KETUA_PMKP")).bind(title)
                .bind(text(&p,"description").unwrap_or("")).bind(priority.unwrap_or("sedang")).bind(year)
                .bind(optional(&p,"given_by_name")).bind(given).bind(actor.to_string()).fetch_one(&mut *tx).await?
        };
        write_audit(
            &mut tx,
            actor,
            &c,
            if id.is_some() { "update" } else { "create" },
            "recommendation",
            Some(&key),
            p,
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
}

impl QualityRepository {
    pub async fn gov_program_list(&self, actor: Uuid, year: Option<i32>) -> Result<Value> {
        if year.is_some_and(|y| !(2020..=2200).contains(&y)) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let levels: Vec<String> = match c.role.as_str() {
            "ADMIN" | "PMKP" | "MANAGEMENT" | "DIREKTUR" => {
                vec!["DEWAN_PENGAWAS", "DIREKTUR", "KABID", "UNIT"]
            }
            "DEWAN_PENGAWAS" => vec!["DEWAN_PENGAWAS"],
            "KABID" => vec!["KABID"],
            "PIC" | "VALIDATOR" => vec!["UNIT"],
            _ => return Err(RpcError::Forbidden),
        }
        .into_iter()
        .map(str::to_owned)
        .collect();
        let result=sqlx::query_scalar::<_,String>("WITH visible_actions AS (
            SELECT a.* FROM aureka_governance.actions a LEFT JOIN aureka_governance.recommendations r ON r.id=a.recommendation_id
            WHERE a.responsible_level=ANY($4::text[]) AND ($2 NOT IN ('PIC','VALIDATOR') OR a.assigned_room_id=$3)
            AND ($1::integer IS NULL OR r.program_year IS NULL OR r.program_year=$1)
            ) SELECT jsonb_build_object('role',$2::text,'can_manage',$2 IN ('ADMIN','PMKP'),
            'can_evaluate',$2 IN ('ADMIN','PMKP','DIREKTUR'),
            'recommendations',coalesce((SELECT jsonb_agg(to_jsonb(r) ORDER BY r.given_at DESC,r.created_at DESC,r.id)
                FROM aureka_governance.recommendations r WHERE ($1 IS NULL OR r.program_year=$1)
                AND ($2 IN ('ADMIN','PMKP','MANAGEMENT','DIREKTUR') OR r.issued_by_level=$2
                OR EXISTS(SELECT 1 FROM visible_actions a WHERE a.recommendation_id=r.id))),'[]'::jsonb),
            'actions',coalesce((SELECT jsonb_agg(to_jsonb(a)||jsonb_build_object('room_name',m.name,'last_evaluation',
                (SELECT to_jsonb(e) FROM aureka_governance.action_evaluations e WHERE e.action_id=a.id ORDER BY evaluated_at DESC,id LIMIT 1))
                ORDER BY a.due_date NULLS LAST,a.created_at,a.id) FROM visible_actions a
                LEFT JOIN public.master_rooms m ON m.id=a.assigned_room_id),'[]'::jsonb),
            'priority_areas',coalesce((SELECT jsonb_agg(to_jsonb(p)||jsonb_build_object('room_name',m.name)
                ORDER BY CASE p.priority WHEN 'tinggi' THEN 1 WHEN 'sedang' THEN 2 ELSE 3 END,p.created_at DESC,p.id)
                FROM aureka_governance.annual_priority_areas p LEFT JOIN public.master_rooms m ON m.id=p.owner_room_id
                WHERE ($1 IS NULL OR p.program_year=$1) AND ($2 IN ('ADMIN','PMKP','MANAGEMENT','DIREKTUR','DEWAN_PENGAWAS')
                OR (p.owner_room_id IS NOT NULL AND (p.owner_room_id=$3 OR EXISTS(SELECT 1
                FROM aureka_system.user_room_assignments x WHERE x.user_id=$5::text::uuid AND x.room_id=p.owner_room_id AND x.is_active))))),'[]'::jsonb))::text")
            .bind(year).bind(&c.role).bind(c.primary).bind(levels).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        parse(result)
    }
}
