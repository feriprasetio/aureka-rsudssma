import {parseTriggerDelivery} from "@neon/functions/triggers";
import {json,readJson,makePool,verifyRole,localDate,closedPeriod} from "./common.mjs";
import {REPORT_SQL} from "./report-query.mjs";
let pool;
async function persist(asOf,invocationId) {
 pool??=makePool("PMKP_DATABASE_URL");
 const client=await pool.connect();
 try {
  await verifyRole(client,"aureka_pmkp_report_runtime");
  await client.query("BEGIN ISOLATION LEVEL REPEATABLE READ");
  // Avoid re-reading all source tables on duplicate scheduler deliveries.
  const existing=await client.query("SELECT 1 FROM aureka_automation.daily_reports WHERE as_of_date=$1::date OR invocation_id=$2 LIMIT 1",[asOf,invocationId]);
  if(existing.rowCount!==0){await client.query("COMMIT");return false;}
  const period=closedPeriod(asOf);
  const {rows}=await client.query(REPORT_SQL,[period.year,period.month,asOf,period.start]);
  const report=rows[0]?.report;if(!report||Object.values(report).some(x=>!Number.isSafeInteger(x)||x<0))throw Error("invalid_counts");
  const saved=await client.query("INSERT INTO aureka_automation.daily_reports(as_of_date,period_start,invocation_id,report) VALUES($1,$2,$3,$4::jsonb) ON CONFLICT DO NOTHING RETURNING as_of_date",[asOf,period.start,invocationId,JSON.stringify(report)]);
  await client.query("COMMIT");return saved.rowCount===1;
 } catch(e){await client.query("ROLLBACK").catch(()=>{});throw e;}finally{client.release();}
}
export function handler(run=persist) {return {async fetch(req){
 const path=new URL(req.url).pathname;
 if(path!=="/cron")return json({error:"not_found"},404);
 if(req.method!=="POST")return json({error:"method_not_allowed"},405);
 if(!req.headers.has("x-neon-trigger-invocation-id"))return json({error:"unauthorized"},401);
 let body;try{body=await readJson(req);}catch{return json({error:"invalid_body"},400);}
 const parsed=parseTriggerDelivery({headers:req.headers,body});
 if(!parsed.ok)return json({error:"invalid_delivery"},parsed.error==="invalid_body"?400:401);
 const inv=parsed.invocation;
 if(inv.type!=="schedule"||inv.trigger.name!=="pmkp-daily"||typeof inv.invocationId!=="string"||inv.invocationId.length>256)return json({error:"invalid_trigger"},403);
 const now=Date.now(),at=new Date(inv.data.scheduledAt).getTime();
 if(!Number.isFinite(at)||at>now+60000||now-at>86400000)return json({error:"stale_delivery"},400);
 try{const asOf=localDate(inv.data.scheduledAt);const inserted=await run(asOf,inv.invocationId);return json({ok:true,inserted,as_of:asOf});}catch{return json({error:"report_unavailable"},503);}
 }};}
export default handler();
