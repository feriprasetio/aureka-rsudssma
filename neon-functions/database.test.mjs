import {test} from "node:test";
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import pg from "pg";
import {REPORT_SQL} from "./report-query.mjs";
test("synthetic PostgreSQL migration, aggregate coverage, replay, and restricted roles",async()=>{
 const c=new pg.Client({connectionString:process.env.SYNTHETIC_DATABASE_URL});await c.connect();
 try{
 await c.query(`
 CREATE SCHEMA aureka_quality; CREATE SCHEMA aureka_risk; CREATE SCHEMA aureka_governance; CREATE SCHEMA aureka_patient_safety;
 CREATE TABLE aureka_quality.indicator_profiles(profile_year int,is_active boolean,status text,indicator_type text,secret_text text);
 CREATE TABLE aureka_quality.spm_indicators(id uuid,profile_year int,is_active boolean);
 CREATE TABLE aureka_quality.spm_monthly_measurements(indicator_id uuid,profile_year int,period_month int,status text);
 CREATE TABLE aureka_quality.quality_monthly_reviews(review_year int,review_month int,room_id bigint);
 CREATE TABLE aureka_quality.monthly_report_validations(report_year int,report_month int,room_id bigint,validated_on_time boolean);
 CREATE TABLE aureka_risk.risk_register(status text,risk_level text,secret_text text);
 CREATE TABLE aureka_risk.mitigation_plans(status text,target_date date);
 CREATE TABLE aureka_risk.fmea_analyses(status text,target_date date);
 CREATE TABLE aureka_governance.actions(status text,due_date date);
 CREATE TABLE aureka_patient_safety.incidents(incident_date date,patient_identity text);
 INSERT INTO aureka_quality.indicator_profiles VALUES(2026,true,'published','INM','synthetic-secret'),(2026,false,'published','INM','synthetic-secret');
 INSERT INTO aureka_quality.spm_indicators VALUES('00000000-0000-0000-0000-000000000001',2026,true),('00000000-0000-0000-0000-000000000002',2026,true);
 INSERT INTO aureka_quality.spm_monthly_measurements VALUES('00000000-0000-0000-0000-000000000001',2026,11,'validated'),('00000000-0000-0000-0000-000000000001',2026,11,'validated');
 INSERT INTO aureka_quality.quality_monthly_reviews VALUES(2026,11,1),(2026,11,1),(2026,10,2);
 INSERT INTO aureka_quality.monthly_report_validations VALUES(2026,11,1,true),(2026,11,2,false);
 INSERT INTO aureka_risk.risk_register SELECT 'Open','Tinggi','synthetic-secret' FROM generate_series(1,12);
 INSERT INTO aureka_risk.mitigation_plans VALUES('in_progress','2026-12-10'),('closed','2026-12-10');
 INSERT INTO aureka_risk.fmea_analyses VALUES('Open','2026-12-10');
 INSERT INTO aureka_governance.actions VALUES('berjalan','2026-12-10');
 INSERT INTO aureka_patient_safety.incidents VALUES('2026-11-15','synthetic-patient'),('2026-12-01','synthetic-patient');
 `);
 const tables=["aureka_quality.indicator_profiles","aureka_quality.spm_indicators","aureka_quality.spm_monthly_measurements","aureka_quality.quality_monthly_reviews","aureka_quality.monthly_report_validations","aureka_risk.risk_register","aureka_risk.mitigation_plans","aureka_risk.fmea_analyses","aureka_governance.actions","aureka_patient_safety.incidents"];
 for(const table of tables){await c.query("ALTER TABLE "+table+" ENABLE ROW LEVEL SECURITY; ALTER TABLE "+table+" FORCE ROW LEVEL SECURITY");}
 await c.query(await readFile(new URL("../db/neon/automation_candidate.sql",import.meta.url),"utf8"));
 await c.query("SET ROLE aureka_pmkp_report_runtime");
 const {rows}=await c.query(REPORT_SQL,[2026,11,"2026-12-11","2026-11-01"]);const report=rows[0].report;
 assert.deepEqual(report,{active_published_profiles:1,active_spm_profiles:2,spm_with_validated_measurements:1,reviewed_rooms:1,validated_rooms:2,on_time_validated_rooms:1,risk_register_entries:12,high_or_very_high_risk_entries:12,overdue_unclosed_mitigations:1,overdue_unclosed_fmea:1,overdue_open_actions:1,incident_records_in_period:1});
 await assert.rejects(c.query("SELECT patient_identity FROM aureka_patient_safety.incidents"),{code:"42501"});
 const insert="INSERT INTO aureka_automation.daily_reports(as_of_date,period_start,invocation_id,report) VALUES($1,$2,$3,$4::jsonb) ON CONFLICT DO NOTHING";
 const args=["2026-12-11","2026-11-01","synthetic",JSON.stringify(report)];
 assert.equal((await c.query(insert,args)).rowCount,1);assert.equal((await c.query(insert,args)).rowCount,0);
 await c.query("RESET ROLE; SET ROLE aureka_nara_report_runtime");
 await assert.rejects(c.query("SELECT report FROM aureka_automation.daily_reports"),{code:"42501"});
 await assert.rejects(c.query("SELECT incident_date FROM aureka_patient_safety.incidents"),{code:"42501"});
 const bands=(await c.query("SELECT report FROM aureka_automation.nara_reports")).rows[0].report;
 assert.equal(bands.risk_register_entries,"10-49");assert.equal(bands.reviewed_rooms,"not shared");assert.equal(Object.hasOwn(bands,"incident_records_in_period"),false);
 // Exercise the exact additive grant and global daily budget on synthetic data.
 await c.query("RESET ROLE; CREATE ROLE aureka_nara_runtime NOLOGIN NOSUPERUSER NOBYPASSRLS");
 await c.query(await readFile(new URL("../db/neon/free_ai_quota_candidate.sql",import.meta.url),"utf8"));
 await c.query("SET ROLE aureka_nara_runtime");
 const quota="INSERT INTO aureka_automation.nara_daily_quota(quota_day,calls) VALUES($1,1) ON CONFLICT(quota_day) DO UPDATE SET calls=aureka_automation.nara_daily_quota.calls+1 WHERE aureka_automation.nara_daily_quota.calls<10 RETURNING calls";
 for(let expected=1;expected<=10;expected++){assert.equal((await c.query(quota,["2026-12-11"])).rows[0].calls,expected);}
 assert.equal((await c.query(quota,["2026-12-11"])).rowCount,0);
 assert.equal((await c.query(quota,["2026-12-12"])).rows[0].calls,1);
 await assert.rejects(c.query("SELECT report FROM aureka_automation.daily_reports"),{code:"42501"});
 await assert.rejects(c.query("SELECT report FROM aureka_automation.nara_reports"),{code:"42501"});
 await assert.rejects(c.query("DELETE FROM aureka_automation.nara_daily_quota"),{code:"42501"});
 }finally{await c.end();}
});
