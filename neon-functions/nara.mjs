import {json,readJson,validSecret,makePool,verifyRole} from "./common.mjs";
const fields={quality:["active_published_profiles","active_spm_profiles","spm_with_validated_measurements","reviewed_rooms","validated_rooms","on_time_validated_rooms"],risk:["risk_register_entries","high_or_very_high_risk_entries","overdue_unclosed_mitigations","overdue_unclosed_fmea","overdue_open_actions"],overview:["active_published_profiles","active_spm_profiles","reviewed_rooms","risk_register_entries","overdue_open_actions"]};
export function summarize(report,topic){
 const out={};for(const key of fields[topic]||[]){const x=report?.[key];if(!Number.isSafeInteger(x)||x<0)throw Error("invalid_report");
 // Never send incident counts, row-level records, identifiers or exact counts.
 out[key]=x<10?"not shared":x<50?"10-49":x<100?"50-99":x<500?"100-499":"500+";}return out;
}
export function selectBands(report,topic){const out={};for(const key of fields[topic]||[]){const value=report?.[key];if(!["not shared","10-49","50-99","100-499","500+"].includes(value))throw Error("invalid_report");out[key]=value;}return out;}
let pool;
async function load(topic){
 pool??=makePool("NARA_DATABASE_URL");const c=await pool.connect();
 try{await verifyRole(c,"aureka_nara_report_runtime");
 const r=await c.query("SELECT period_start::text,report FROM aureka_automation.nara_reports WHERE as_of_date >= (now() AT TIME ZONE 'Asia/Pontianak')::date-2 ORDER BY as_of_date DESC LIMIT 1");
 if(r.rowCount!==1)throw Error("no_recent_report");
 const safe={period:r.rows[0].period_start,counts:selectBands(r.rows[0].report,topic)};return safe;
 }finally{c.release();}
}
const labels={active_published_profiles:"Profil indikator aktif dan dipublikasikan",active_spm_profiles:"Profil SPM aktif",spm_with_validated_measurements:"Indikator SPM dengan pengukuran tervalidasi",reviewed_rooms:"Ruangan dengan review bulanan",validated_rooms:"Ruangan dengan validasi laporan",on_time_validated_rooms:"Ruangan dengan validasi tepat waktu",risk_register_entries:"Entri risk register",high_or_very_high_risk_entries:"Entri risiko tinggi atau sangat tinggi",overdue_unclosed_mitigations:"RTP belum ditutup dan melewati target",overdue_unclosed_fmea:"FMEA belum ditutup dan melewati target",overdue_open_actions:"Tindak lanjut terbuka melewati tenggat"};
export function localAnalysis(topic,report){
 if(!Object.hasOwn(fields,topic)||typeof report?.period!=="string"||!/^\d{4}-\d{2}-01$/.test(report.period))throw Error("invalid_report");
 const counts=selectBands(report.counts,topic);
 const lines=Object.entries(counts).map(([key,band])=>labels[key]+": "+(band==="not shared"?"tidak ditampilkan":band)+".");
 const next=topic==="quality"?"Verifikasi kelengkapan sumber dan denominator indikator sebelum menilai capaian.":topic==="risk"?"Tinjau tenggat dan status tindak lanjut bersama pemilik risiko.": "Verifikasi data sumber dan susun prioritas berdasarkan bukti.";
 return {mode:"deterministic",model:"aureka-rule-engine-v1",topic,period:report.period,counts,answer:["Ringkasan operasional AUREKA. Data mutu menggunakan periode bulan tertutup; inventaris risiko mengikuti snapshot harian.",...lines,next,"Rentang bukan angka persis; kategori tidak ditampilkan bukan nol. Ini bukan penilaian kepatuhan atau keputusan klinis."].join("\n")};
}
function stream(topic,report){
 const result=localAnalysis(topic,report);
 return new Response("event: analysis\ndata: "+JSON.stringify(result)+"\n\nevent: done\ndata: {}\n\n",{headers:{"content-type":"text/event-stream; charset=utf-8","cache-control":"no-store, no-transform","x-content-type-options":"nosniff"}});
}
export function handler({loadReport=load,streamReport=stream,env=process.env}={}){return {async fetch(req){
 if(new URL(req.url).pathname!=="/analysis")return json({error:"not_found"},404);
 if(req.method!=="POST")return json({error:"method_not_allowed"},405);
 // Server-to-server only. Worker must independently authenticate and authorize ADMIN/PMKP before forwarding.
 if(env.NARA_ENABLED!=="1"||!validSecret(req.headers.get("x-secret"),env.NARA_ORIGIN_SECRET))return json({error:"unauthorized"},401);
 let body;try{body=await readJson(req);}catch{return json({error:"invalid_body"},400);}
 if(!body||Object.keys(body).length!==1||typeof body.topic!=="string"||!Object.hasOwn(fields,body.topic))return json({error:"invalid_topic"},400);
 try{const report=await loadReport(body.topic);if(!report)return json({error:"report_unavailable"},503);if(req.headers.get("accept")==="application/json")return json(localAnalysis(body.topic,report));return await streamReport(body.topic,report);}catch{return json({error:"analysis_unavailable"},503);}
 }};}
export default handler();
