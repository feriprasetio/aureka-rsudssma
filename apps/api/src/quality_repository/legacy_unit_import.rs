//! Legacy logbook adapters. All rows are validated before the first write.
//! These are internal Rust candidates, not registered endpoints.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegacyLogbookRow {
    pub payload: Value,
    pub responses: Vec<Value>,
    #[serde(default)]
    pub attributions: Vec<Value>,
}
struct Master {
    id: Uuid,
    code: String,
    options: Value,
}
async fn masters(
    tx: &mut Transaction<'_, Postgres>,
    room: i64,
    year: i32,
    codes: &[&str],
    grain: &str,
) -> Result<Vec<Master>> {
    let rows=sqlx::query_as::<_,(String,String,String)>("SELECT id::text,code,options_json::text FROM aureka_quality.indicator_profiles
        WHERE room_id=$1 AND profile_year=$2 AND code=ANY($3::text[]) AND measurement_grain=$4 AND is_active AND status='published' FOR SHARE")
        .bind(room).bind(year).bind(codes.iter().map(|s|s.to_string()).collect::<Vec<_>>()).bind(grain).fetch_all(&mut **tx).await?;
    if rows.len() != codes.len() {
        return Err(RpcError::Conflict);
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (id, code, opts) in rows {
        if !seen.insert(code.clone()) {
            return Err(RpcError::Conflict);
        }
        let options: Value = serde_json::from_str(&opts).map_err(|_| RpcError::Database)?;
        if !options.is_array() {
            return Err(RpcError::Conflict);
        }
        out.push(Master {
            id: Uuid::parse_str(&id).map_err(|_| RpcError::Database)?,
            code,
            options,
        });
    }
    Ok(out)
}
fn required<'a>(p: &'a Value, k: &str) -> Result<&'a str> {
    text(p, k)
        .map(|s| s.trim_matches(' '))
        .filter(|s| !s.is_empty())
        .ok_or(RpcError::Invalid)
}
fn eq(a: &Value, ak: &str, b: &Value, bk: &str) -> bool {
    field(a, ak).unwrap_or_default() == field(b, bk).unwrap_or_default()
}
fn flag(v: &Value, k: &str) -> Result<bool> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(RpcError::Invalid),
    }
}
fn base(row: &LegacyLogbookRow, room: i64, grain: &str, unit: &str, year: i32) -> Result<()> {
    let p = &row.payload;
    let c = &p["core_data"];
    let f = &c["form_fields"];
    let s = &c["source_import"];
    if !p.is_object()
        || !c.is_object()
        || !f.is_object()
        || !s.is_object()
        || !c["indicator_values"].is_object()
        || !row.attributions.is_empty()
        || integer(p, "room_id") != Some(room)
        || integer(p, "profile_year") != Some(i64::from(year))
        || text(p, "measurement_grain") != Some(grain)
        || text(p, "status") != Some("ready")
        || !p["review_required"].is_boolean()
        || integer(c, "room_id") != Some(room)
        || text(c, "unit_name") != Some(unit)
        || text(s, "source_sheet") != Some("Logbook")
        || required(s, "source_workbook").is_err()
    {
        return Err(RpcError::Invalid);
    }
    required(p, "subject_key")?;
    date(p, "record_date")?.ok_or(RpcError::Invalid)?;
    Ok(())
}
fn option<'a>(m: &'a Master, r: &Value) -> Result<&'a Value> {
    let label = required(r, "response_label")?;
    let code = field(r, "response_code");
    let opts = m.options.as_array().ok_or(RpcError::Conflict)?;
    let mut found = opts
        .iter()
        .filter(|o| text(o, "label") == Some(label) && field(o, "code") == code);
    let result = found.next().ok_or(RpcError::Invalid)?;
    if found.next().is_some() {
        return Err(RpcError::Conflict);
    }
    Ok(result)
}
fn hhmm(s: Option<String>) -> Result<Option<i32>> {
    let Some(s) = s else { return Ok(None) };
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' || ![b[0], b[1], b[3], b[4]].iter().all(|x| x.is_ascii_digit())
    {
        return Err(RpcError::Invalid);
    }
    let h = i32::from(b[0] - b'0') * 10 + i32::from(b[1] - b'0');
    let m = i32::from(b[3] - b'0') * 10 + i32::from(b[4] - b'0');
    if h >= 24 || m >= 60 {
        return Err(RpcError::Invalid);
    }
    Ok(Some(h * 60 + m))
}
fn timestamp_minute(s: &str) -> Result<()> {
    if s.len() != 16
        || s.as_bytes()[10] != b'T'
        || aureka_engine::encounter_trace::history_iso_day(s.get(..10).ok_or(RpcError::Invalid)?)
            .is_none()
    {
        return Err(RpcError::Invalid);
    }
    hhmm(Some(s.get(11..).ok_or(RpcError::Invalid)?.to_owned()))?;
    Ok(())
}
fn ambulance(row: &mut LegacyLogbookRow, m: &[Master]) -> Result<()> {
    base(row, 3, "event", "Ambulance", 2026)?;
    let p = &row.payload;
    let c = &p["core_data"];
    let f = &c["form_fields"];
    let s = &c["source_import"];
    if p["review_required"] != true
        || row.responses.len() != 1
        || !c["calculated_fields"].is_object()
        || !s["source_warnings"].is_array()
    {
        return Err(RpcError::Invalid);
    }
    let n = integer(s, "source_excel_row")
        .filter(|n| (3..=5003).contains(n))
        .ok_or(RpcError::Invalid)?;
    if integer(s, "source_excel_no") != Some(n - 2)
        || text(p, "subject_key") != Some(format!("excel-pmkp-ambulance-2026:row:{n}").as_str())
        || !eq(c, "patient_name", f, "Nama Pasien")
        || !eq(c, "admission_at", f, "Tanggal Permintaan")
        || !eq(p, "record_date", f, "Tanggal Permintaan")
    {
        return Err(RpcError::Invalid);
    }
    let day = required(p, "record_date")?;
    if flag(s, "allow_cross_year")? != !day.starts_with("2026-") {
        return Err(RpcError::Invalid);
    }
    let start = hhmm(optional(f, "Waktu Permintaan"))?;
    let end = hhmm(optional(f, "Waktu Diantar"))?;
    let rollover = flag(s, "overnight_rollover")?;
    let carry = flag(s, "arrival_time_day_carry")?;
    if rollover && !carry {
        return Err(RpcError::Invalid);
    }
    let minutes = match (start, end) {
        (Some(a), Some(b)) if b >= a => Some(b - a),
        (Some(a), Some(b)) if rollover && carry => Some(b + 1440 - a),
        _ => None,
    };
    let r = &row.responses[0];
    if id(r, "indicator_id")? != m[0].id
        || !matches!(field(r, "response_code").as_deref(), Some("1" | "2" | "3"))
        || !eq(&r["raw_value"], "source_value", s, "source_indicator_value")
    {
        return Err(RpcError::Invalid);
    }
    option(&m[0], r)?;
    row.payload["core_data"]["calculated_fields"]["Kecepatan Respon (Menit)"] =
        serde_json::json!(minutes);
    Ok(())
}
fn it(row: &LegacyLogbookRow, m: &[Master]) -> Result<()> {
    base(row, 2, "activity", "Informatika dan Teknologi", 2026)?;
    let p = &row.payload;
    let c = &p["core_data"];
    let f = &c["form_fields"];
    let s = &c["source_import"];
    let n = field(s, "source_excel_no").ok_or(RpcError::Invalid)?;
    let sha = required(s, "source_file_sha256")?;
    if n.is_empty()
        || n.len() > 9
        || n.starts_with('0')
        || !n.bytes().all(|b| b.is_ascii_digit())
        || sha.len() != 64
        || !sha
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || !integer(s, "source_excel_row").is_some_and(|n| (3..=5003).contains(&n))
        || text(p, "subject_key")
            != Some(format!("excel-pmkp-informatika-teknologi-2026:no:{n}").as_str())
        || field(f, "No.").as_deref() != Some(&n)
        || text(c, "measurement_grain") != Some("activity")
        || row.responses.len() != 1
    {
        return Err(RpcError::Invalid);
    }
    for k in [
        "Gangguan IT",
        "Asal Ruangan",
        "Tanggal Keluhan",
        "Petugas IT",
        "Tingkat Kesulitan",
        "Tindak Lanjut",
    ] {
        required(f, k)?;
    }
    let t = required(f, "Tanggal Keluhan")?;
    timestamp_minute(t)?;
    if !t.starts_with("2026-")
        || t.get(..10) != text(p, "record_date")
        || text(c, "admission_at") != Some(t)
    {
        return Err(RpcError::Invalid);
    }
    let r = &row.responses[0];
    let raw = &r["raw_value"];
    let source_only = flag(raw, "source_option")?;
    if id(r, "indicator_id")? != m[0].id
        || !raw.is_object()
        || !raw["review_required"].is_boolean()
        || required(r, "response_label").is_err()
        || !eq(raw, "answer", r, "response_label")
        || !eq(raw, "source_value", f, "Tindak Lanjut")
        || !eq(raw, "source_label", f, "Tindak Lanjut")
        || c["indicator_values"]["2.1"] != *raw
    {
        return Err(RpcError::Invalid);
    }
    let code = field(r, "response_code");
    let review = if source_only {
        if code.is_some() {
            return Err(RpcError::Invalid);
        }
        true
    } else {
        if code
            .as_deref()
            .is_some_and(|s| !matches!(s, "1" | "2" | "3"))
        {
            return Err(RpcError::Invalid);
        }
        flag(option(&m[0], r)?, "review_required")?
    };
    if flag(raw, "review_required")? != review
        || flag(p, "review_required")? != review
        || text(r, "review_status").unwrap_or("not_required")
            != if review { "pending" } else { "not_required" }
    {
        return Err(RpcError::Invalid);
    }
    Ok(())
}
fn rehab(row: &LegacyLogbookRow, m: &[Master], year: i32) -> Result<()> {
    base(row, 12, "patient_episode", "Instalasi Rehab Medik", year)?;
    let p = &row.payload;
    let c = &p["core_data"];
    let f = &c["form_fields"];
    let s = &c["source_import"];
    let values = &c["indicator_values"];
    if p["review_required"] != false
        || text(c, "measurement_grain") != Some("patient_episode")
        || text(c, "status") != Some("Final")
        || text(c, "workflow_status") != Some("Final")
        || !(1..=6).contains(&row.responses.len())
        || values.as_object().map(|x| x.len()) != Some(row.responses.len())
    {
        return Err(RpcError::Invalid);
    }
    let n = integer(s, "source_excel_row")
        .filter(|n| (3..=5002).contains(n))
        .ok_or(RpcError::Invalid)?;
    let day = required(p, "record_date")?;
    if !day.starts_with(&format!("{year}-"))
        || text(f, "Tanggal Dilayani") != Some(day)
        || text(c, "admission_at") != Some(day)
        || text(p, "subject_key") != Some(format!("12:{year}:source-row:{n}").as_str())
        || text(c, "patient_name") != Some(required(f, "Nama Pasien")?)
        || text(c, "medical_record_no") != Some(required(f, "No. Rekam Medis")?)
    {
        return Err(RpcError::Invalid);
    }
    required(f, "Nama Terapis")?;
    let mut seen = HashSet::new();
    for r in &row.responses {
        let id = id(r, "indicator_id")?;
        let master = m.iter().find(|m| m.id == id).ok_or(RpcError::Invalid)?;
        if !seen.insert(id)
            || r["raw_value"] != values[&master.code]
            || !eq(&r["raw_value"], "answer", r, "response_label")
            || required(&r["raw_value"], "source_value").is_err()
        {
            return Err(RpcError::Invalid);
        }
        let opt = option(master, r)?;
        let review = field(r, "response_code").is_none()
            || flag(opt, "review_required")?
            || !opt["numerator"].is_boolean();
        if text(r, "review_status") != Some(if review { "pending" } else { "not_required" }) {
            return Err(RpcError::Invalid);
        }
    }
    Ok(())
}

fn ibs(row: &LegacyLogbookRow, m: &[Master]) -> Result<()> {
    base(row, 4, "patient_episode", "Instalasi Bedah Sentral", 2026)?;
    let p = &row.payload;
    let c = &p["core_data"];
    let f = &c["form_fields"];
    let s = &c["source_import"];
    let values = &s["source_indicator_values"];
    if p["review_required"] != true
        || row.responses.len() != 5
        || !values.is_object()
        || !s["source_warnings"].is_array()
    {
        return Err(RpcError::Invalid);
    }
    let n = integer(s, "source_excel_row")
        .filter(|n| (3..=5003).contains(n))
        .ok_or(RpcError::Invalid)?;
    let day = required(p, "record_date")?;
    let cross = !day.starts_with("2026-");
    if integer(s, "source_excel_no") != Some(n - 2)
        || text(p, "subject_key") != Some(format!("excel-pmkp-ibs-2026:row:{n}").as_str())
        || !eq(c, "patient_name", f, "Nama Pasien")
        || !eq(c, "medical_record_no", f, "No. Rekam Medis")
        || text(c, "admission_at") != Some(day)
        || text(f, "Tanggal Masuk") != Some(day)
        || flag(s, "allow_cross_year")? != cross
        || flag(s, "exclude_from_profile_year_metrics")? != cross
    {
        return Err(RpcError::Invalid);
    }
    let suffix =
        regex::Regex::new(r"(?i)\s*\(code\s*([1-3])\)$").map_err(|_| RpcError::Database)?;
    let mut seen = HashSet::new();
    for r in &row.responses {
        let id = id(r, "indicator_id")?;
        let master = m.iter().find(|m| m.id == id).ok_or(RpcError::Invalid)?;
        if !seen.insert(id) {
            return Err(RpcError::Invalid);
        }
        let label = required(r, "response_label")?;
        let code = field(r, "response_code").ok_or(RpcError::Invalid)?;
        let source = required(values, &master.code)?;
        let captures = suffix.captures(source).ok_or(RpcError::Invalid)?;
        if captures.get(1).map(|m| m.as_str()) != Some(code.as_str())
            || suffix.replace(source, "").as_ref() != label
        {
            return Err(RpcError::Invalid);
        }
        for v in [&r["raw_value"], &c["indicator_values"][&master.code]] {
            if text(v, "answer") != Some(label)
                || field(v, "code").as_deref() != Some(code.as_str())
                || text(v, "source_value") != Some(source)
            {
                return Err(RpcError::Invalid);
            }
        }
        option(master, r)?;
    }
    Ok(())
}
fn rekam_medis(row: &LegacyLogbookRow, m: &[Master]) -> Result<()> {
    base(row, 13, "event", "Instalasi Rekam Medis", 2026)?;
    let p = &row.payload;
    let c = &p["core_data"];
    let f = &c["form_fields"];
    let s = &c["source_import"];
    let n = integer(s, "source_excel_row")
        .filter(|n| (3..=5003).contains(n))
        .ok_or(RpcError::Invalid)?;
    let no = field(s, "source_excel_no").ok_or(RpcError::Invalid)?;
    let sha = required(s, "source_file_sha256")?;
    let day = required(p, "record_date")?;
    if row.responses.len() != 2
        || text(c, "measurement_grain") != Some("event")
        || no.is_empty()
        || no.starts_with('0')
        || !no.bytes().all(|b| b.is_ascii_digit())
        || sha.len() != 64
        || !sha
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || text(p, "subject_key") != Some(format!("excel-pmkp-rekam-medis-2026:row:{n}").as_str())
        || field(f, "No.").as_deref() != Some(no.as_str())
        || !day.starts_with("2026-")
        || text(c, "admission_at") != Some(format!("{day}T00:00:00").as_str())
        || text(f, "Tanggal Masuk") != Some(day)
        || !eq(c, "patient_name", f, "Nama Pasien")
        || !eq(c, "medical_record_no", f, "No. Rekam Medis")
    {
        return Err(RpcError::Invalid);
    }
    for k in [
        "Nama Pasien",
        "No. Rekam Medis",
        "Tanggal Masuk",
        "SEP",
        "DPJP",
        "Klaim",
        "KLPCM",
    ] {
        required(f, k)?;
    }
    let mut seen = HashSet::new();
    let mut any_review = false;
    for r in &row.responses {
        let id = id(r, "indicator_id")?;
        let master = m.iter().find(|m| m.id == id).ok_or(RpcError::Invalid)?;
        if !seen.insert(id) {
            return Err(RpcError::Invalid);
        }
        let label = required(r, "response_label")?;
        let raw = &r["raw_value"];
        let code = field(r, "response_code");
        let source = required(
            f,
            if master.code == "13.1" {
                "Klaim"
            } else {
                "KLPCM"
            },
        )?;
        if !raw.is_object()
            || !raw["source_option"].is_boolean()
            || !raw["review_required"].is_boolean()
            || text(raw, "answer") != Some(label)
            || text(raw, "source_value") != Some(source)
            || text(raw, "source_label") != Some(source)
            || field(raw, "code") != code
            || c["indicator_values"][&master.code] != *raw
        {
            return Err(RpcError::Invalid);
        }
        let source_only = flag(raw, "source_option")?;
        let review = if let Some(code) = code.as_deref() {
            if source_only || !matches!(code, "1" | "2" | "3") {
                return Err(RpcError::Invalid);
            }
            flag(option(master, r)?, "review_required")?
        } else if source_only {
            if !flag(raw, "review_required")?
                || required(r, "other_text").is_err()
                || label != source
            {
                return Err(RpcError::Invalid);
            }
            true
        } else {
            let opt = option(master, r)?;
            if opt["review_required"].is_null() {
                true
            } else {
                flag(opt, "review_required")?
            }
        };
        if flag(raw, "review_required")? != review
            || text(r, "review_status").unwrap_or("not_required")
                != if review { "pending" } else { "not_required" }
        {
            return Err(RpcError::Invalid);
        }
        any_review |= review;
    }
    if flag(p, "review_required")? != any_review {
        return Err(RpcError::Invalid);
    }
    Ok(())
}

impl QualityRepository {
    pub async fn import_ambulance_logbook_batch(
        &self,
        actor: Uuid,
        rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        self.import_legacy_unit(actor, 3, rows).await
    }
    pub async fn import_it_logbook_batch(
        &self,
        actor: Uuid,
        rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        self.import_legacy_unit(actor, 2, rows).await
    }
    pub async fn import_rehab_medik_logbook_batch(
        &self,
        actor: Uuid,
        rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        self.import_legacy_unit(actor, 12, rows).await
    }
    pub async fn import_ibs_logbook_batch(
        &self,
        actor: Uuid,
        rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        self.import_legacy_unit(actor, 4, rows).await
    }
    pub async fn import_rekam_medis_logbook_batch(
        &self,
        actor: Uuid,
        rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        self.import_legacy_unit(actor, 13, rows).await
    }
    async fn import_legacy_unit(
        &self,
        actor: Uuid,
        room: i64,
        mut rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        let (limit, grain, codes): (usize, &str, &[&str]) = match room {
            3 => (500, "event", &["3.1"]),
            2 => (100, "activity", &["2.1"]),
            12 => (
                20,
                "patient_episode",
                &["12.1", "12.2", "12.3", "12.4", "12.5", "12.6"],
            ),
            4 => (500, "patient_episode", &["4.1", "4.2", "4.3", "4.4", "4.5"]),
            13 => (100, "event", &["13.1", "13.2"]),
            _ => return Err(RpcError::Invalid),
        };
        if !(1..=limit).contains(&rows.len()) {
            return Err(RpcError::Invalid);
        }
        let mut years = std::collections::BTreeSet::new();
        let mut seen = HashSet::new();
        let mut source_nos = HashSet::new();
        for row in &rows {
            let year = integer(&row.payload, "profile_year")
                .filter(|y| (2026..=2100).contains(y))
                .ok_or(RpcError::Invalid)? as i32;
            if room != 12 && year != 2026 {
                return Err(RpcError::Invalid);
            }
            years.insert(year);
            if room == 13
                && !source_nos.insert(
                    field(&row.payload["core_data"]["form_fields"], "No.")
                        .ok_or(RpcError::Invalid)?,
                )
            {
                return Err(RpcError::Invalid);
            }
            if !seen.insert(required(&row.payload, "subject_key")?.to_owned()) {
                return Err(RpcError::Invalid);
            }
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        if !matches!(role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &role, primary, room).await?;
        let mut catalog = std::collections::BTreeMap::new();
        for year in years {
            lock_profile_year(&mut tx, year).await?;
            catalog.insert(year, masters(&mut tx, room, year, codes, grain).await?);
        }
        for row in &mut rows {
            let year = integer(&row.payload, "profile_year").ok_or(RpcError::Invalid)? as i32;
            let m = catalog.get(&year).ok_or(RpcError::Conflict)?;
            match room {
                3 => ambulance(row, m)?,
                2 => it(row, m)?,
                12 => rehab(row, m, year)?,
                4 => ibs(row, m)?,
                13 => rekam_medis(row, m)?,
                _ => return Err(RpcError::Invalid),
            }
        }
        let received = rows.len();
        let mut imported = Vec::new();
        let mut skipped = 0;
        for row in rows {
            let key = required(&row.payload, "subject_key")?.to_owned();
            let year = integer(&row.payload, "profile_year").ok_or(RpcError::Invalid)? as i32;
            let exists=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.quality_records
                WHERE room_id=$1 AND profile_year=$2 AND subject_key=$3 AND ($1 IN (3,4,13) OR (measurement_grain=$4 AND status<>'archived' AND ($1<>2 OR archived_at IS NULL))))")
                .bind(room).bind(year).bind(&key).bind(grain).fetch_one(&mut *tx).await?;
            if exists {
                skipped += 1;
                continue;
            }
            let saved = Self::save_logbook_in_transaction(
                &mut tx,
                actor,
                SaveLogbook {
                    record_id: None,
                    payload: row.payload,
                    responses: row.responses,
                    attributions: row.attributions,
                },
            )
            .await?;
            imported.push(serde_json::json!({"subject_key":key,"record_id":saved.record_id}));
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"received_count":received,"imported_count":imported.len(),"skipped_existing_count":skipped,"imported_records":imported}),
        )
    }
}
