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
 try{await verifyRole(c,"aureka_nara_report_runtime");await c.query("BEGIN");
 const r=await c.query("SELECT period_start::text,report FROM aureka_automation.nara_reports WHERE as_of_date >= (now() AT TIME ZONE 'Asia/Pontianak')::date-2 ORDER BY as_of_date DESC LIMIT 1");
 if(r.rowCount!==1)throw Error("no_recent_report");
 const q=await c.query("INSERT INTO aureka_automation.nara_daily_quota(quota_day,calls) VALUES((now() AT TIME ZONE 'Asia/Pontianak')::date,1) ON CONFLICT(quota_day) DO UPDATE SET calls=aureka_automation.nara_daily_quota.calls+1 WHERE aureka_automation.nara_daily_quota.calls<10 RETURNING calls");
 if(q.rowCount!==1){await c.query("ROLLBACK");return null;}
 const safe={period:r.rows[0].period_start,counts:selectBands(r.rows[0].report,topic)};await c.query("COMMIT");return safe;
 }catch(e){await c.query("ROLLBACK").catch(()=>{});throw e;}finally{c.release();}
}
async function stream(topic,report){
 const base=process.env.NEON_AI_GATEWAY_BASE_URL,token=process.env.NEON_AI_GATEWAY_TOKEN,model=process.env.NARA_MODEL;
 if(!base||!token||!model)throw Error("gateway_unconfigured");
 const url=new URL(base);if(url.protocol!=="https:"||!url.hostname.endsWith(".aws.neon.tech")||url.pathname!=="/"||url.username||url.password||url.search||url.hash)throw Error("invalid_gateway");
 const upstream=await fetch(new URL("/v1/chat/completions",url),{method:"POST",headers:{"content-type":"application/json",authorization:"Bearer "+token},body:JSON.stringify({model,stream:true,max_tokens:400,messages:[{role:"system",content:"Anda NARA, asisten administrasi mutu. Jelaskan agregat berkelompok secara hati-hati dalam bahasa Indonesia. Jangan menebak angka, pasien, diagnosis, pencapaian target, atau kepatuhan. Nilai not shared berarti tidak dibagikan. Bukan rekomendasi klinis."},{role:"user",content:JSON.stringify({topic,report})}]}),redirect:"error",signal:AbortSignal.timeout(90000)});
 if(!upstream.ok||!upstream.body||!upstream.headers.get("content-type")?.includes("text/event-stream"))throw Error("gateway_unavailable");
 return new Response(upstream.body,{headers:{"content-type":"text/event-stream","cache-control":"no-store, no-transform","x-content-type-options":"nosniff"}});
}
export function handler({loadReport=load,streamReport=stream,env=process.env}={}){return {async fetch(req){
 if(new URL(req.url).pathname!=="/analysis")return json({error:"not_found"},404);
 if(req.method!=="POST")return json({error:"method_not_allowed"},405);
 // Server-to-server only. Worker must independently authenticate and authorize ADMIN/PMKP before forwarding.
 if(env.NARA_ENABLED!=="1"||!validSecret(req.headers.get("x-secret"),env.NARA_ORIGIN_SECRET))return json({error:"unauthorized"},401);
 let body;try{body=await readJson(req);}catch{return json({error:"invalid_body"},400);}
 if(!body||Object.keys(body).length!==1||typeof body.topic!=="string"||!Object.hasOwn(fields,body.topic))return json({error:"invalid_topic"},400);
 try{const report=await loadReport(body.topic);if(!report)return json({error:"quota_exceeded"},429);return await streamReport(body.topic,report);}catch{return json({error:"analysis_unavailable"},503);}
 }};}
export default handler();
