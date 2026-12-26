// GitHub Pages gateway. Only scoped staff RPCs use WORKSHEET_DATABASE_URL.
const FRONTEND = "https://feriprasetio.github.io";
const GATEWAY = "https://aureka-github-auth.feri-prasetio.workers.dev";
const BACKEND_ORIGIN = "https://aureka-rsudssma.pages.dev";
const QUALITY_READ = "/api/v1/quality/read-bundle";
const MAX_QUALITY_BODY = 2048;
const routes = new Map([
  ["/api/v1/managed/session", "POST"],
  ["/api/v1/managed/active", "GET"],
  ["/api/v1/managed/logout", "POST"],
  ["/api/v1/managed/rooms", "GET"],
  ["/api/v1/managed/registration", "POST"],
  ["/api/v1/managed/username-login", "POST"],
]);
function headers(cors) {
  const h = new Headers({"Cache-Control":"no-store, max-age=0","Vary":"Origin","X-Content-Type-Options":"nosniff","Referrer-Policy":"no-referrer","Content-Type":"application/json"});
  if (cors) h.set("Access-Control-Allow-Origin", FRONTEND);
  return h;
}
function fail(status, cors, stage) {
  const error = status === 400 ? "invalid_request" : status === 401 ? "unauthorized" : status === 403 ? "origin_or_request_not_allowed" : "unavailable";
  const body = stage ? {error, stage} : {error};
  return new Response(JSON.stringify(body), {status,headers:headers(cors)});
}
// Cloudflare Workers expose an empty ReadableStream (not null) for a body-less POST,
// so "no body" must be checked by content, not by `request.body === null`.
async function bodyIsEmpty(request) {
  const length = request.headers.get("Content-Length");
  if (length !== null && length !== "0") return false;
  if (request.body === null) return true;
  const reader = request.body.getReader();
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return true;
      if (value && value.byteLength > 0) return false;
    }
  } finally {
    reader.cancel().catch(() => {});
  }
}
// Preserve original JSON bytes for the backend's duplicate-field and scope
// validation. No role inference or client identity authorization here.
async function boundedBody(request,limit) {
  if (request.headers.get("Content-Type")?.split(";")[0] !== "application/json") return null;
  const encoding = request.headers.get("Content-Encoding");
  if (encoding !== null && encoding !== "identity") return null;
  const length = request.headers.get("Content-Length");
  if (length !== null && (!/^[0-9]{1,5}$/.test(length) || Number(length) > limit || Number(length) === 0)) return null;
  if (!request.body) return null;
  const reader = request.body.getReader();
  const bytes = new Uint8Array(limit);
  let size = 0;
  try {
    for (;;) {
      const {value, done} = await reader.read();
      if (done) break;
      if (size + value.byteLength > limit) return null;
      bytes.set(value, size);
      size += value.byteLength;
    }
    return size > 0 && (length === null || Number(length) === size) ? bytes.slice(0, size) : null;
  } finally {
    reader.cancel().catch(() => {});
  }
}
async function gatewayIdentity(key, method, path, ip) {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) throw new Error("webcrypto_subtle_unavailable");
  const encoder = new TextEncoder();
  const bytes = encoder.encode(key);
  if (bytes.length < 32) throw new Error("Invalid gateway identity key");
  const signingKey = await subtle.importKey("raw", bytes, {name:"HMAC", hash:"SHA-256"}, false, ["sign"]);
  const payload = Math.floor(Date.now() / 1000) + ";" + ip;
  const message = encoder.encode(`aureka-github-auth-v1\n${method}\n${path}\n${payload}`);
  const signature = new Uint8Array(await subtle.sign("HMAC", signingKey, message));
  const encoded = btoa(String.fromCharCode(...signature)).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
  return payload + ";" + encoded;
}
// Apply the same numeric envelope in both directions. The database validates
// section-specific ranges. A successful save must acknowledge the submitted rows.
function worksheetRows(rows) {
  return Array.isArray(rows) && rows.length <= 250 && rows.every(row =>
    Array.isArray(row) && row.length >= 2 && row.length <= 41 &&
    row.length === rows[0].length &&
    row.every(n => Number.isSafeInteger(n) && n >= 0 && n <= 1e12));
}
// One fixed, parameterized Neon call. The database resolves the active session,
// actor and room. Never put credentials, data, or the bearer token in a URL.
async function worksheet(request, env, auth) {
  const raw = await boundedBody(request, 98304);
  if (!raw) return fail(400,true);
  let value;
  try { value=JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(raw)); }
  catch { return fail(400,true); }
  const save=value?.action==="save";
  if ((!save && value?.action!=="load") ||
      typeof value.section!=="string" || !/^[a-z-]{1,32}$/.test(value.section) ||
      typeof value.month!=="string" || !/^20\d\d-(0[1-9]|1[0-2])$/.test(value.month) ||
      Object.keys(value).some(key=>!(save?["section","month","action","revision","rows"]:["section","month","action"]).includes(key)) ||
      (save && (!Number.isSafeInteger(value.revision) || value.revision<0 || value.revision>2147483646 ||
        !worksheetRows(value.rows) || !value.rows.length))) return fail(400,true);
  return staffRpc(env,auth,value);
}

async function staffRpc(env,auth,value) {
  const catalog=value===null;
  const save=value?.action==="save";
  const uri=env.WORKSHEET_DATABASE_URL;
  if(!uri) return fail(503,true);
  const url=new URL(uri);
  if(url.protocol!=="postgresql:" || url.username!=="aureka_worksheet_runtime" ||
     !/^ep-[a-z0-9-]+[.]c-5[.]ap-southeast-1[.]aws[.]neon[.]tech$/.test(url.hostname) ||
     !url.password || url.pathname!=="/neondb") return fail(503,true);
  const subtle = globalThis.crypto?.subtle;
  if(!subtle) throw new Error("webcrypto_subtle_unavailable");
  const digest=await subtle.digest("SHA-256",new TextEncoder().encode(auth.slice(7)));
  const hash=Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,"0")).join("");
  const controller=new AbortController();
  const timer=setTimeout(()=>controller.abort(),15000);
  try {
    const reply=await fetch("https://api.c-5.ap-southeast-1.aws.neon.tech/sql",{
      method:"POST",redirect:"manual",signal:controller.signal,
      headers:{"Content-Type":"application/json","Neon-Connection-String":uri,
        "Neon-Array-Mode":"true","Neon-Raw-Text-Output":"true"},
      body:JSON.stringify(catalog ? {
        query:"SELECT aureka_worksheets.quality_catalog($1::text)",params:[hash]
      } : {
        query:"SELECT aureka_worksheets.exchange($1::text,$2::text,$3::text,$4::integer,$5::jsonb)",
        params:[hash,value.section,value.month,save?String(value.revision):null,save?JSON.stringify(value.rows):null]
      })
    });
    if(!reply.ok) return fail(503,true);
    const payload=JSON.parse((await reply.json()).rows[0][0]);
    if(catalog){
      if(payload.status===401) return fail(401,true);
      const {rooms,profiles,spm,mappings}=payload;
      if(payload.status!==200 || ![rooms,profiles,spm,mappings].every(Array.isArray)) return fail(503,true);
      const json=JSON.stringify({rooms,profiles,spm,mappings,reports_enabled:env.AUREKA_QUALITY_GATEWAY_ENABLED==="1",...(env.AUREKA_EPISODE_DRAFTS_ENABLED==="1"?{episode_drafts:true}:{})});
      if(new TextEncoder().encode(json).length>2097152) return fail(503,true);
      return new Response(json,{status:200,headers:headers(true)});
    }
    if(payload.status===409) return new Response('{"error":"revision_conflict"}',{status:409,headers:headers(true)});
    if(payload.status===400 || payload.status===401) return fail(payload.status,true);
    if(payload.status!==200 || !Number.isSafeInteger(payload.revision) ||
       payload.revision<0 || payload.revision>2147483647 ||
       !worksheetRows(payload.rows) || (payload.revision===0)!==(payload.rows.length===0) ||
       (save && (payload.revision!==value.revision+1 || JSON.stringify(payload.rows)!==JSON.stringify(value.rows))))
      return fail(503,true);
    return new Response(JSON.stringify({section:value.section,month:value.month,revision:payload.revision,
      rows:payload.rows,saved_at:payload.saved_at??null}),{status:200,headers:headers(true)});
  } finally { clearTimeout(timer); }
}

async function logbookRecords(request, env, auth) {
  const raw = await boundedBody(request, 2048);
  if (!raw) return fail(400, true);
  let value;
  try { value = JSON.parse(new TextDecoder("utf-8", {fatal: true}).decode(raw)); }
  catch { return fail(400, true); }
  const roomId = value?.room_id;
  const year = value?.profile_year;
  const search = typeof value?.search === "string" ? value.search : "";
  const limit = Number.isSafeInteger(value?.limit) ? Math.min(Math.max(value.limit, 1), 200) : 100;
  const offset = Number.isSafeInteger(value?.offset) ? Math.max(value.offset, 0) : 0;
  const month = value?.month === undefined || value?.month === null ? null : value.month;
  if (!Number.isSafeInteger(roomId) || roomId < 1 || roomId > 38 ||
      (year !== 2026 && year !== 2027) || search.length > 200 || search.includes("\0") ||
      (month !== null && (!Number.isSafeInteger(month) || month < 1 || month > 12))) {
    return fail(400, true);
  }
  const uri = env.WORKSHEET_DATABASE_URL;
  if (!uri) return fail(503, true);
  const url = new URL(uri);
  if (url.protocol !== "postgresql:" || url.username !== "aureka_worksheet_runtime" ||
      !/^ep-[a-z0-9-]+[.]c-5[.]ap-southeast-1[.]aws[.]neon[.]tech$/.test(url.hostname) ||
      !url.password || url.pathname !== "/neondb") return fail(503, true);
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) throw new Error("webcrypto_subtle_unavailable");
  const digest = await subtle.digest("SHA-256", new TextEncoder().encode(auth.slice(7)));
  const hash = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, "0")).join("");
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 15000);
  try {
    const reply = await fetch("https://api.c-5.ap-southeast-1.aws.neon.tech/sql", {
      method: "POST", redirect: "manual", signal: controller.signal,
      headers: {"Content-Type": "application/json", "Neon-Connection-String": uri,
        "Neon-Array-Mode": "true", "Neon-Raw-Text-Output": "true"},
      body: JSON.stringify({
        query: "SELECT aureka_worksheets.list_logbook_records($1::text,$2::bigint,$3::integer,$4::text,$5::integer,$6::integer,$7::integer)",
        params: [hash, String(roomId), String(year), search, String(limit), String(offset), month === null ? null : String(month)]
      })
    });
    if (!reply.ok) return fail(503, true);
    const payload = JSON.parse((await reply.json()).rows[0][0]);
    if (payload.status === 401 || payload.status === 403 || payload.status === 400) return fail(payload.status, true);
    if (payload.status !== 200 || !Array.isArray(payload.rows)) return fail(503, true);
    const json = JSON.stringify(payload);
    if (new TextEncoder().encode(json).length > 2097152) return fail(503, true);
    return new Response(json, {status: 200, headers: headers(true)});
  } finally { clearTimeout(timer); }
}

async function patientRegisterRpc(request, env, auth, isDirectory) {
  const raw = await boundedBody(request, 2048);
  if (!raw) return fail(400, true);
  let value;
  try { value = JSON.parse(new TextDecoder("utf-8", {fatal: true}).decode(raw)); }
  catch { return fail(400, true); }
  const year = value?.profile_year;
  const roomId = value?.room_id === undefined || value?.room_id === null ? null : value.room_id;
  const month = value?.month === undefined || value?.month === null ? null : value.month;
  const search = typeof value?.search === "string" ? value.search : "";
  const limit = Number.isSafeInteger(value?.limit) ? Math.min(Math.max(value.limit, 1), 200) : 50;
  const offset = Number.isSafeInteger(value?.offset) ? Math.max(value.offset, 0) : 0;
  if ((year !== 2026 && year !== 2027) ||
      (roomId !== null && (!Number.isSafeInteger(roomId) || roomId < 1 || roomId > 38)) ||
      (month !== null && (!Number.isSafeInteger(month) || month < 1 || month > 12)) ||
      (isDirectory && (search.length > 200 || search.includes("\0") ||
        (value?.offset !== undefined && (!Number.isSafeInteger(value.offset) || value.offset < 0))))) {
    return fail(400, true);
  }
  const uri = env.WORKSHEET_DATABASE_URL;
  if (!uri) return fail(503, true);
  const url = new URL(uri);
  if (url.protocol !== "postgresql:" || url.username !== "aureka_worksheet_runtime" ||
      !/^ep-[a-z0-9-]+[.]c-5[.]ap-southeast-1[.]aws[.]neon[.]tech$/.test(url.hostname) ||
      !url.password || url.pathname !== "/neondb") return fail(503, true);
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) throw new Error("webcrypto_subtle_unavailable");
  const digest = await subtle.digest("SHA-256", new TextEncoder().encode(auth.slice(7)));
  const hash = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, "0")).join("");
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 15000);
  try {
    const query = isDirectory
      ? "SELECT aureka_worksheets.patient_register_directory($1::text,$2::integer,$3::bigint,$4::integer,$5::text,$6::integer,$7::integer)"
      : "SELECT aureka_worksheets.patient_register_summary($1::text,$2::integer,$3::bigint,$4::integer)";
    const params = isDirectory
      ? [hash, String(year), roomId === null ? null : String(roomId), month === null ? null : String(month), search, String(limit), String(offset)]
      : [hash, String(year), roomId === null ? null : String(roomId), month === null ? null : String(month)];
    const reply = await fetch("https://api.c-5.ap-southeast-1.aws.neon.tech/sql", {
      method: "POST", redirect: "manual", signal: controller.signal,
      headers: {"Content-Type": "application/json", "Neon-Connection-String": uri,
        "Neon-Array-Mode": "true", "Neon-Raw-Text-Output": "true"},
      body: JSON.stringify({ query, params })
    });
    if (!reply.ok) return fail(503, true);
    const payload = JSON.parse((await reply.json()).rows[0][0]);
    if (payload.status === 401 || payload.status === 403 || payload.status === 400) return fail(payload.status, true);
    if (isDirectory) {
      if (payload.status !== 200 || !Array.isArray(payload.rows)) return fail(503, true);
    } else {
      if (payload.status !== 200 || !payload.overview || typeof payload.overview !== "object") return fail(503, true);
    }
    const json = JSON.stringify(payload);
    if (new TextEncoder().encode(json).length > 2097152) return fail(503, true);
    return new Response(json, {status: 200, headers: headers(true)});
  } finally { clearTimeout(timer); }
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const allowed = request.headers.get("Origin") === FRONTEND;
    if (!allowed || url.origin !== GATEWAY) return fail(403,false);
    if (["/api/v1/managed/rooms","/api/v1/managed/registration"].includes(url.pathname)
        && env.AUREKA_MANAGED_REGISTRATION_ENABLED !== "1") return fail(403,true);
    const quality = url.pathname === QUALITY_READ && env.AUREKA_QUALITY_GATEWAY_ENABLED === "1";
    const episode = url.pathname === "/api/v1/quality/episode-drafts" && env.AUREKA_EPISODE_DRAFTS_ENABLED === "1";
    const sheet = url.pathname === "/api/v1/worksheets";
    const catalog = url.pathname === "/api/v1/quality/catalog";
    const logbook = url.pathname === "/api/v1/quality/logbook-records";
    const patientsSummary = url.pathname === "/api/v1/patients/summary";
    const patientsDirectory = url.pathname === "/api/v1/patients/directory";
    const safetyRecap = url.pathname === "/api/safety/survey/recap";
    const safetyList = url.pathname === "/api/safety/incidents/list";
    const safetyPost = ["/api/safety/survey/submit", "/api/safety/incidents/submit"].includes(url.pathname);
    const method = safetyRecap || safetyList
      ? "GET"
      : episode || quality || sheet || catalog || logbook || patientsSummary || patientsDirectory || safetyPost
        ? "POST"
        : routes.get(url.pathname);
    const searchAllowed =
      (safetyRecap && (url.search === "" || /^\?period=20[2-3][0-9]$/.test(url.search))) ||
      (catalog && (url.search === "" || /^\?profile_year=20[2-9][0-9]$/.test(url.search)));
    if (!method || (url.search && !searchAllowed) || request.headers.has("Cookie")) return fail(403,true);
    if (request.method === "OPTIONS") {
      const asked = request.headers.get("Access-Control-Request-Method");
      const hs = (request.headers.get("Access-Control-Request-Headers") || "").toLowerCase().split(",").map(v=>v.trim()).filter(Boolean);
      if (asked !== method || hs.some(v=>!["authorization","content-type"].includes(v))) return fail(403,true);
      const h = headers(true);
      h.delete("Content-Type");
      h.set("Access-Control-Allow-Methods",method);
      h.set("Access-Control-Allow-Headers","authorization, content-type");
      return new Response(null,{status:204,headers:h});
    }
    if (request.method !== method) return fail(403,true);
    const publicRooms = url.pathname.endsWith("/rooms");
    const registration = url.pathname.endsWith("/registration");
    const usernameLogin = url.pathname.endsWith("/username-login");
    const jsonRequest = registration || usernameLogin || quality || episode || safetyPost;
    const auth = request.headers.get("Authorization") || "";
    const pattern = registration || url.pathname.endsWith("/session") ? /^Bearer [A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/ : /^Bearer [0-9a-f]{64}$/;
    if ((publicRooms || usernameLogin) ? Boolean(auth) : auth.length > 8200 || !pattern.test(auth)) return fail(401,true);
    if(catalog){
      try{
        if(!(await bodyIsEmpty(request))) return fail(400,true);
        return await staffRpc(env,auth,null);
      }catch(err){return fail(503,true,err?.message==="webcrypto_subtle_unavailable"?"catalog_crypto_unavailable":"catalog_rpc_error");}
    }
    if(logbook){
      try{return await logbookRecords(request,env,auth);}
      catch(err){return fail(503,true,err?.message==="webcrypto_subtle_unavailable"?"logbook_crypto_unavailable":"logbook_rpc_error");}
    }
    if(patientsSummary || patientsDirectory){
      try{return await patientRegisterRpc(request,env,auth,patientsDirectory);}
      catch(err){return fail(503,true,err?.message==="webcrypto_subtle_unavailable"?"patients_crypto_unavailable":"patients_rpc_error");}
    }
    if(sheet){
      try{return await worksheet(request,env,auth);}
      catch(err){return fail(503,true,err?.message==="webcrypto_subtle_unavailable"?"worksheet_crypto_unavailable":"worksheet_rpc_error");}
    }
    let body;
    if (quality || episode || safetyPost) {
      try { body = await boundedBody(request,(episode || safetyPost) ? 32768 : MAX_QUALITY_BODY); } catch { return fail(503,true); }
      if (body === null) return new Response('{"error":"invalid_request"}',{status:400,headers:headers(true)});
    } else if (jsonRequest) {
      if (request.headers.get("Content-Type")?.split(";")[0] !== "application/json" || request.headers.has("Content-Encoding")) return fail(403,true);
      if (!request.body) return fail(403,true);
      const reader=request.body.getReader(); const chunks=[]; let total=0;
      try {
        for (;;) { const {value,done}=await reader.read(); if(done)break; total+=value.byteLength; if(total>1024)return fail(403,true); chunks.push(value); }
      } finally { reader.cancel().catch(()=>{}); }
      if (!total) return fail(403,true);
      body=new Uint8Array(total);let offset=0;for(const part of chunks){body.set(part,offset);offset+=part.byteLength;}
    } else if (!(await bodyIsEmpty(request))) return fail(403,true);
    const ip = request.headers.get("CF-Connecting-IP");
    if (!ip || !env.AUREKA_API || typeof env.AUREKA_API.fetch !== "function") return fail(503,true);
    try {
      const forwarded = new Headers({Origin:BACKEND_ORIGIN,Accept:"application/json","CF-Connecting-IP":ip});
      if (routes.has(url.pathname) && env.AUREKA_GATEWAY_IDENTITY_KEY) {
        forwarded.set("X-Aureka-Gateway-Identity", await gatewayIdentity(env.AUREKA_GATEWAY_IDENTITY_KEY, method, url.pathname, ip));
        forwarded.delete("CF-Connecting-IP");
      }
      if (!publicRooms && !usernameLogin) forwarded.set("Authorization",auth);
      if (jsonRequest) forwarded.set("Content-Type","application/json");
      const targetUrl = BACKEND_ORIGIN + url.pathname + (safetyRecap ? url.search : "");
      const upstream = await env.AUREKA_API.fetch(new Request(targetUrl,{method,headers:forwarded,redirect:"manual",...(jsonRequest?{body}: {})}));
      if (!(episode && upstream.status === 409) && ![200,400,401,403,429,503].includes(upstream.status)) return fail(503,true);
      if (upstream.status === 200 &&
          upstream.headers.get("Content-Type")?.split(";")[0].trim().toLowerCase() !== "application/json") {
        return fail(503,true);
      }
      return new Response(upstream.body,{status:upstream.status,headers:headers(true)});
    } catch {
      return fail(503,true);
    }
  }
};
