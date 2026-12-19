#![forbid(unsafe_code)]
//! Run through audit/quality-parity/episodes.sh. Verifies transaction semantics
//! and application-level authorization, not the production database grants.
use aureka_api::quality_repository::{QualityRepository, RpcError, SaveLogbook};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires the disposable loopback PostgreSQL fixture in episodes.sh"]
async fn logbook_create_reload_edit_and_denials() {
    let port: u16 = std::env::var("AUREKA_EPISODE_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let pool = aureka_api::connect_pool(&format!(
        "postgresql://postgres@127.0.0.1:{port}/aureka_episode_ci"
    ))
    .await
    .unwrap();
    let repo = QualityRepository::new(pool.clone());
    let admin = Uuid::from_u128(1);
    let pic = Uuid::from_u128(2);
    let validator = Uuid::from_u128(3);
    let peer = Uuid::from_u128(4);
    for (unit, grain) in [
        (6_i64, "patient_episode"),
        (1, "event"),
        (2, "activity"),
        (5, "daily_metric"),
        (11, "provider_day"),
    ] {
        let actor = if unit == 6 { pic } else { admin };
        let ids = sqlx::query_scalar::<_, String>(
            "SELECT id::text FROM aureka_quality.indicator_profiles WHERE room_id=$1 ORDER BY code",
        )
        .bind(unit)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(ids.len(), 2);
        let input = |record_id, answer: &str| {
            let fields = match unit {
                6 => {
                    json!({"Nama Pasien":"SYNTHETIC","No. Rekam Medis":"00000001","Waktu Masuk":"2026-01-03T23:41"})
                }
                5 => json!({"Alur layanan":"Rawat Inap"}),
                11 => {
                    json!({"Klinik":"Synthetic","Dokter":"Synthetic","Waktu Tunggu Rawat Jalan (Menit)":"15"})
                }
                _ => json!({}),
            };
            let raw = json!({"answer":answer,"code":1});
            let core = json!({"form_fields":fields,"indicator_values":{format!("{unit}.1"):raw,format!("{unit}.2"):raw}});
            SaveLogbook{
                record_id,attributions:vec![],
                payload:json!({"room_id":unit,"profile_year":2026,"measurement_grain":grain,"record_date":"2026-01-03","subject_json":core,"core_data":core,"status":"ready"}),
                responses:ids.iter().map(|id|json!({"indicator_id":id,"response_label":answer,"response_code":1,"raw_value":raw})).collect()
            }
        };
        assert!(matches!(
            repo.save_quality_logbook(validator, input(None, "X")).await,
            Err(RpcError::Forbidden)
        ));
        if unit != 6 {
            assert!(matches!(
                repo.save_quality_logbook(pic, input(None, "X")).await,
                Err(RpcError::Forbidden)
            ));
        }
        let id = repo
            .save_quality_logbook(actor, input(None, "A"))
            .await
            .unwrap()
            .record_id;
        let saved = Some(id);
        let snapshot = || {
            sqlx::query_as::<_,(String,bool,String,i64)>("SELECT q.measurement_grain,q.patient_index_id IS NOT NULL,min(x.raw_value->>'answer'),count(x.id) FROM aureka_quality.quality_records q JOIN aureka_quality.quality_record_responses x ON x.record_id=q.id WHERE q.id=$1::text::uuid GROUP BY q.id").bind(id.to_string()).fetch_one(&pool)
        };
        assert_eq!(
            snapshot().await.unwrap(),
            (grain.into(), unit == 6, "A".into(), 2)
        );
        assert!(matches!(
            repo.save_quality_logbook(peer, input(saved, "X")).await,
            Err(RpcError::Forbidden)
        ));
        let mut duplicate = input(saved, "X");
        duplicate.responses.push(duplicate.responses[0].clone());
        assert!(matches!(
            repo.save_quality_logbook(actor, duplicate).await,
            Err(RpcError::Invalid)
        ));
        assert_eq!(snapshot().await.unwrap().2, "A");
        assert_eq!(
            repo.save_quality_logbook(actor, input(saved, "B"))
                .await
                .unwrap()
                .record_id,
            id
        );
        assert_eq!(
            snapshot().await.unwrap(),
            (grain.into(), unit == 6, "B".into(), 2)
        );
        sqlx::query(
            "UPDATE aureka_quality.quality_records SET status='validated' WHERE id=$1::text::uuid",
        )
        .bind(id.to_string())
        .execute(&pool)
        .await
        .unwrap();
        assert!(matches!(
            repo.save_quality_logbook(actor, input(saved, "X")).await,
            Err(RpcError::Forbidden)
        ));
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM aureka_quality.audit_log")
            .fetch_one(&pool)
            .await
            .unwrap(),
        10
    );
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT total_episode FROM aureka_quality.patient_index")
            .fetch_all(&pool)
            .await
            .unwrap(),
        [1]
    );
    if let Ok(driver) = std::env::var("AUREKA_EPISODE_DRIVER") {
        browser_round_trip(&pool, driver).await;
    }
}

// Only a child Chromium driver talks to this fixture over pipes. There is
// no listening write endpoint, account credential or production binding.
async fn browser_round_trip(pool: &sqlx::PgPool, driver: String) {
    use serde_json::Value;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let mut child = Command::new("node")
        .arg(driver)
        .env_remove("PGPASSWORD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reply = child.stdin.take().unwrap();
    let repo = QualityRepository::new(pool.clone());
    let mut saved = std::collections::HashMap::<i64, Uuid>::new();
    let mut writes = 0;
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let envelope: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let room = envelope["room"].as_i64().unwrap();
        let (actor, grain) = match room {
            6 => (Uuid::from_u128(2), "patient_episode"),
            2 => (Uuid::from_u128(1), "activity"),
            _ => panic!("unexpected unit"),
        };
        let response = if envelope["body"].is_null() {
            let profiles=sqlx::query_as::<_,(String,String,String)>("SELECT id::text,code,title FROM aureka_quality.indicator_profiles WHERE room_id=$1 AND profile_year=2026 AND status='published' AND is_active ORDER BY code")
                .bind(room).fetch_all(pool).await.unwrap().into_iter().map(|(id,code,title)|json!({
                   "room_id":room,"id":id,"profile_year":2026,"title":title,"code":code,"is_active":true,"status":"published","measurement_grain":grain,
                   "schema_json":{"response_capture_mode":"categorical"},
                   "options_json":[{"label":"Ya","code":1},{"label":"Tidak","code":2}]
                })).collect::<Vec<_>>();
            let core = if let Some(id) = saved.get(&room) {
                let data=sqlx::query_scalar::<_,String>("SELECT core_data::text FROM aureka_quality.quality_records WHERE id=$1::text::uuid AND room_id=$2 AND entered_by=$3::text::uuid AND status='ready'")
                    .bind(id.to_string()).bind(room).bind(actor.to_string()).fetch_one(pool).await.unwrap();
                serde_json::from_str::<Value>(&data).unwrap()
            } else {
                json!({})
            };
            json!({"room_id":room,"record_id":saved.get(&room),"profiles":profiles,"core_data":core})
        } else {
            let input: SaveLogbook = serde_json::from_value(envelope["body"].clone()).unwrap();
            assert_eq!(input.record_id, saved.get(&room).copied());
            assert_eq!(input.payload["room_id"], room);
            assert_eq!(input.payload["measurement_grain"], grain);
            assert_eq!(input.responses.len(), 2);
            for r in &input.responses {
                assert!(r["raw_value"].get("numerator").is_none());
                assert!(r["raw_value"].get("denominator").is_none());
            }
            let result = repo.save_quality_logbook(actor, input).await.unwrap();
            saved.insert(room, result.record_id);
            writes += 1;
            json!(result)
        };
        writeln!(reply, "{response}").unwrap();
    }
    assert!(child.wait().unwrap().success());
    assert_eq!((writes, saved.len()), (4, 2));
}
