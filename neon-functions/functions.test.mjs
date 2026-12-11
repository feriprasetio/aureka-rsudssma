import {test} from "node:test";
import assert from "node:assert/strict";
import {handler as report} from "./report.mjs";
import {handler as nara,summarize,selectBands} from "./nara.mjs";
import {closedPeriod,localDate} from "./common.mjs";
const req=(path,body,headers={})=>new Request("https://example.invalid"+path,{method:"POST",headers:{"content-type":"application/json",...headers},body:JSON.stringify(body)});
test("Pontianak midnight / previous year",()=>{assert.equal(localDate("2026-12-31T17:05:00Z"),"2027-01-01");assert.deepEqual(closedPeriod("2027-01-01"),{year:2026,month:12,start:"2026-12-01"});});
test("unauthenticated cron cannot run",async()=>{assert.equal((await report(()=>assert.fail()).fetch(req("/cron",{}))).status,401);});
test("valid local trigger and mismatched invocation",async()=>{const body={version:1,invocation_id:"test",trigger:{type:"schedule",id:"trigger-local",name:"pmkp-daily"},data:{scheduled_at:new Date().toISOString()}};const h=report(async (date,id)=>{assert.match(date,/^\d{4}-\d{2}-\d{2}$/);assert.equal(id,"test");return true;});assert.equal((await h.fetch(req("/cron",body,{"x-neon-trigger-invocation-id":"wrong"}))).status,401);assert.equal((await h.fetch(req("/cron",body,{"x-neon-trigger-invocation-id":"test"}))).status,200);});
test("NARA fails closed without enable and secret",async()=>{assert.equal((await nara({env:{},loadReport:()=>assert.fail()}).fetch(req("/analysis",{topic:"risk"}))).status,401);});
test("NARA rejects unapproved prompts",async()=>{const secret="a".repeat(32);const h=nara({env:{NARA_ENABLED:"1",NARA_ORIGIN_SECRET:secret},loadReport:()=>assert.fail()});assert.equal((await h.fetch(req("/analysis",{topic:"risk",prompt:"patient data"},{"x-secret":secret}))).status,400);});
test("NARA bands values and ignores sensitive fields",()=>{const r=summarize({risk_register_entries:1,high_or_very_high_risk_entries:22,overdue_unclosed_mitigations:0,overdue_unclosed_fmea:100,overdue_open_actions:50,patient_name:"never",incident_records_in_period:9},"risk");assert.equal(r.risk_register_entries,"not shared");assert.equal(r.high_or_very_high_risk_entries,"10-49");assert.equal(r.overdue_unclosed_fmea,"100-499");assert.equal(Object.hasOwn(r,"patient_name"),false);assert.equal(Object.hasOwn(r,"incident_records_in_period"),false);});
test("NARA quota rejects request",async()=>{const secret="a".repeat(32);const h=nara({env:{NARA_ENABLED:"1",NARA_ORIGIN_SECRET:secret},loadReport:async()=>null,streamReport:()=>assert.fail()});assert.equal((await h.fetch(req("/analysis",{topic:"quality"},{"x-secret":secret}))).status,429);});

test("NARA rejects raw counts even if received from database",()=>{assert.throws(()=>selectBands({risk_register_entries:12},"risk"));});
