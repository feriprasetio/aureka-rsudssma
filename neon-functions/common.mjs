import { createHash, timingSafeEqual } from "node:crypto";
import pg from "pg";
import { attachDatabasePool } from "@neon/functions";
export function json(data,status=200) {
 return Response.json(data,{status,headers:{"cache-control":"no-store","x-content-type-options":"nosniff"}});
}
export async function readJson(req,max=4096) {
 const contentType=(req.headers.get("content-type")||"").split(";")[0].trim().toLowerCase();
 if(contentType!=="application/json") throw Error("invalid");
 const reader=req.body?.getReader(); if(!reader) throw Error("invalid");
 let bytes=0; const chunks=[]; try { while(true){const {done,value}=await reader.read();if(done)break;bytes+=value.length;if(bytes>max){await reader.cancel();throw Error("invalid");}chunks.push(value);} } finally {reader.releaseLock();}
 return JSON.parse(Buffer.concat(chunks).toString("utf8"));
}
export function validSecret(value,expected) {
 if(typeof expected!=="string"||expected.length<32||typeof value!=="string"||value.length>256)return false;
 const hash=x=>createHash("sha256").update(x).digest();
 return timingSafeEqual(hash(value),hash(expected));
}
export function makePool(key) {
 const connectionString=process.env[key];if(!connectionString)throw Error("missing_configuration");
 const u=new URL(connectionString);if(u.protocol!=="postgresql:"&&u.protocol!=="postgres:")throw Error("invalid_configuration");
 // Require libpq verify-full URI; no database-owner fallback.
 if(u.searchParams.get("sslmode")!=="verify-full")throw Error("invalid_configuration");
 const pool=new pg.Pool({connectionString,max:2,connectionTimeoutMillis:5000,statement_timeout:20000,application_name:"aureka-neon-automation"});
 attachDatabasePool(pool);return pool;
}
export async function verifyRole(client,role) {
 const {rows}=await client.query("SELECT current_user=$1 AND session_user=$1 AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole AND NOT rolcreatedb AND NOT rolreplication AND NOT EXISTS(SELECT 1 FROM pg_auth_members m WHERE m.member=r.oid) AS ok FROM pg_roles r WHERE rolname=current_user",[role]);
 if(rows.length!==1||rows[0].ok!==true)throw Error("unsafe_database_role");
}
export function localDate(iso) {
 const dt=new Date(iso);if(!Number.isFinite(dt.getTime()))throw Error("invalid_date");
 const parts=Object.fromEntries(new Intl.DateTimeFormat("en-CA",{timeZone:"Asia/Pontianak",year:"numeric",month:"2-digit",day:"2-digit"}).formatToParts(dt).map(p=>[p.type,p.value]));
 return parts.year+"-"+parts.month+"-"+parts.day;
}
export function closedPeriod(asOf) {
 const [y,m]=asOf.split("-").map(Number);const d=new Date(Date.UTC(y,m-2,1));
 return {year:d.getUTCFullYear(),month:d.getUTCMonth()+1,start:d.toISOString().slice(0,10)};
}
