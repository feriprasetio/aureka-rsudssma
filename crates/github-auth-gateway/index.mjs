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
  if (length !== null && (!/^[0-9]{1,7}$/.test(length) || Number(length) > limit || Number(length) === 0)) return null;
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

const WORKSPACE_RPCS = new Map([
  ["/api/v1/dashboard/overview", { post: "rpc_dashboard_overview" }],
  ["/api/v1/dashboard/monitoring", { post: "rpc_dashboard_monitoring" }],
  ["/api/v1/monitoring/unit-compliance", { post: "rpc_unit_reporting_compliance" }],
  ["/api/v1/monitoring/unit-reminder", { post: "rpc_unit_reminder_send" }],
  ["/api/v1/monitoring/ikp-nihil", { post: "rpc_ikp_nihil_submit" }],
  ["/api/v1/patients/icd10-synonyms/list", { post: "rpc_patients_icd10_synonyms_list" }],
  ["/api/v1/patients/icd10-synonyms/save", { post: "rpc_patients_icd10_synonyms_save" }],
  ["/api/v1/patients/pola-perawatan/diagnosis", { post: "rpc_pola_perawatan_diagnosis" }],
  ["/api/v1/patients/pola-perawatan/los", { post: "rpc_pola_perawatan_los" }],
  ["/api/v1/patients/pola-perawatan/readmisi", { post: "rpc_pola_perawatan_readmisi" }],
  ["/api/v1/patients/pola-perawatan/discharge", { post: "rpc_pola_perawatan_discharge" }],
  ["/api/v1/patients/pola-perawatan/visite-oppe", { post: "rpc_pola_perawatan_visite_oppe" }],
  ["/api/v1/patients/pola-perawatan/biaya-riil", { post: "rpc_pola_perawatan_biaya_riil" }],
  ["/api/v1/patients/directory-360", { post: "rpc_patients_directory_360" }],
  ["/api/v1/patients/detail-360", { post: "rpc_patients_detail_360" }],
  ["/api/v1/patients/eklaim/upsert", { post: "rpc_upsert_eklaim_episodes", maxBody: 262144 }],
  ["/api/v1/quality/achievements", { post: "rpc_quality_achievements" }],
  ["/api/v1/quality/cross-unit-comparison", { post: "rpc_quality_cross_unit_comparison" }],
  ["/api/v1/nara/chat", { post: "rpc_nara_chat", maxBody: 262144 }],
  ["/api/v1/workspaces/mutate", { post: "rpc_workspaces_mutate" }],
  ["/api/v1/clinical/pathways/list", { post: "rpc_clinical_pathways_list" }],
  ["/api/v1/clinical/pathways/save", { post: "rpc_clinical_pathways_save" }],
  ["/api/v1/clinical/ppk/list", { post: "rpc_clinical_ppk_list" }],
  ["/api/v1/clinical/ppk/save", { post: "rpc_clinical_ppk_save" }],
  ["/api/v1/clinical/audits/list", { post: "rpc_clinical_audits_list" }],
  ["/api/v1/clinical/audits/save", { post: "rpc_clinical_audits_save" }],
  ["/api/v1/clinical/medical-audit/summary", { post: "rpc_medical_audit_summary" }],
  ["/api/v1/clinical/medical-audit/review/save", { post: "rpc_medical_audit_review_save" }],
  ["/api/v1/clinical/medical-audit/review/copy-kemenkes", { post: "rpc_medical_audit_review_copy_kemenkes" }],
  ["/api/v1/clinical/medical-audit/cases", { post: "rpc_medical_audit_cases" }],
  ["/api/v1/clinical/oppe/list", { post: "rpc_clinical_oppe_list" }],
  ["/api/v1/clinical/oppe/save", { post: "rpc_clinical_oppe_save" }],
  ["/api/v1/clinical/fppe/list", { post: "rpc_clinical_fppe_list" }],
  ["/api/v1/clinical/fppe/save", { post: "rpc_clinical_fppe_save" }],
  ["/api/v1/secretariat/meetings/list", { post: "rpc_secretariat_meetings_list" }],
  ["/api/v1/secretariat/meetings/save", { post: "rpc_secretariat_meetings_save" }],
  ["/api/v1/secretariat/correspondence/list", { post: "rpc_secretariat_correspondence_list" }],
  ["/api/v1/secretariat/correspondence/save", { post: "rpc_secretariat_correspondence_save" }],
  ["/api/v1/safety/skp-signals", { post: "rpc_safety_skp_signals" }],
  ["/api/v1/safety/investigations/list", { post: "rpc_safety_investigations_list" }],
  ["/api/v1/safety/investigations/save", { post: "rpc_safety_investigations_save" }],
  ["/api/v1/risk/register/list", { post: "rpc_risk_register_list" }],
  ["/api/v1/risk/register/save", { post: "rpc_risk_register_save" }],
  ["/api/v1/risk/connections/list", { post: "rpc_risk_connections_list" }],
  ["/api/v1/risk/connections/link", { post: "rpc_risk_connections_link" }],
  ["/api/v1/risk/mitigation/list", { post: "rpc_risk_mitigation_list" }],
  ["/api/v1/risk/mitigation/save", { post: "rpc_risk_mitigation_save" }],
  ["/api/v1/ops/spm/list", { post: "rpc_ops_spm_list" }],
  ["/api/v1/ops/spm/save", { post: "rpc_ops_spm_save" }],
  ["/api/v1/ops/spm/import", { post: "rpc_ops_spm_import", maxBody: 262144 }],
  ["/api/v1/ops/spm/sync-config", { post: "rpc_ops_spm_sync_config" }],
  ["/api/v1/ops/staff/list", { post: "rpc_ops_staff_list" }],
  ["/api/v1/ops/staff/save", { post: "rpc_ops_staff_save" }],
  ["/api/v1/ops/staff/import", { post: "rpc_ops_staff_import", maxBody: 262144 }],
  ["/api/v1/ops/staff/assignments/list", { post: "rpc_ops_staff_assignments_list" }],
  ["/api/v1/ops/staff/assignments/save", { post: "rpc_ops_staff_assignments_save" }],
  ["/api/v1/diklat/events/list", { post: "rpc_diklat_events_list" }],
  ["/api/v1/diklat/events/save", { post: "rpc_diklat_events_save" }],
  ["/api/v1/diklat/students/list", { post: "rpc_diklat_students_list" }],
  ["/api/v1/diklat/students/save", { post: "rpc_diklat_students_save" }],
  ["/api/v1/diklat/certificates/list", { post: "rpc_diklat_certificates_list" }],
  ["/api/v1/gov/documents/list", { post: "rpc_gov_documents_list" }],
  ["/api/v1/gov/documents/save", { post: "rpc_gov_documents_save" }],
  ["/api/v1/gov/spo/list", { post: "rpc_gov_spo_list" }],
  ["/api/v1/gov/spo/save", { post: "rpc_gov_spo_save" }],
  ["/api/v1/gov/spo-v2/list", { post: "rpc_spo_documents_list" }],
  ["/api/v1/gov/spo-v2/save", { post: "rpc_spo_documents_save", maxBody: 131072 }],
  ["/api/v1/gov/spo-v2/audit", { post: "rpc_spo_documents_audit" }],
  ["/api/v1/gov/spo-v2/mark-revision", { post: "rpc_spo_mark_revision" }],
  ["/api/v1/gov/sk-v2/list", { post: "rpc_sk_documents_list" }],
  ["/api/v1/gov/sk-v2/save", { post: "rpc_sk_documents_save", maxBody: 131072 }],
  ["/api/v1/gov/sk-v2/audit", { post: "rpc_sk_documents_audit" }],
  ["/api/v1/gov/sk-v2/clone-next-year", { post: "rpc_sk_clone_next_year" }],
  ["/api/v1/gov/profiles", { post: "rpc_gov_profiles" }],
  ["/api/v1/gov/profiles/save", { post: "rpc_gov_profile_save", maxBody: 131072 }],
  ["/api/v1/exec/recommendations/list", { post: "rpc_exec_recommendations_list" }],
  ["/api/v1/exec/recommendations/save", { post: "rpc_exec_recommendations_save" }],
  ["/api/v1/exec/actions/list", { post: "rpc_exec_actions_list" }],
  ["/api/v1/exec/actions/save", { post: "rpc_exec_actions_save" }],
  ["/api/v1/exec/evaluations/list", { post: "rpc_exec_evaluations_list" }],
  ["/api/v1/exec/evaluations/save", { post: "rpc_exec_evaluations_save" }],
  ["/api/v1/settings/account", { get: "rpc_settings_account_get", post: "rpc_settings_account_save" }],
  ["/api/v1/settings/system", { get: "rpc_settings_system_get", post: "rpc_settings_system_save" }],
  ["/api/v1/settings/users", { get: "rpc_settings_users_list", post: "rpc_settings_user_role_save" }],
  ["/api/v1/settings/role-permissions", { post: "rpc_settings_role_permission_save" }],
  ["/api/v1/quality/validations/status", { post: "rpc_monthly_validation_status" }],
  ["/api/v1/quality/validations/submit", { post: "rpc_monthly_validation_submit" }],
  ["/api/v1/imports/batches/list", { post: "rpc_import_batches_list" }],
  ["/api/v1/imports/batches/stage-commit", { post: "rpc_import_batch_stage_commit", maxBody: 262144 }],
  ["/api/v1/staff/aliases/candidates", { post: "rpc_staff_alias_candidates" }],
  ["/api/v1/staff/aliases/merge", { post: "rpc_staff_alias_merge" }],
  ["/api/v1/clinical/pathways/templates", { post: "rpc_cp_templates_list" }],
  ["/api/v1/clinical/pathways/save-mapped", { post: "rpc_cp_audit_save_mapped", maxBody: 262144 }],
  ["/api/v1/safety/public-links/list", { post: "rpc_public_ikp_links_list" }],
  ["/api/v1/safety/public-links/rotate", { post: "rpc_public_ikp_link_rotate" }],
  ["/api/v1/safety/public-triage/list", { post: "rpc_public_ikp_triage" }],
  ["/api/v1/safety/public-triage/decide", { post: "rpc_public_ikp_triage" }],
  ["/api/v1/public-portal/publish", { post: "rpc_public_portal_publish" }],
  ["/api/v1/certificates/issue", { post: "rpc_certificate_issue" }],
  ["/api/v1/approvals/queue", { post: "rpc_approval_queue_list" }],
  ["/api/v1/approvals/decide", { post: "rpc_approval_decide" }],
  ["/api/v1/spo/expiry-radar", { post: "rpc_spo_expiry_radar" }],
  ["/api/v1/storage/r2-guard", { post: "rpc_r2_quota_check_and_reserve" }],
  ["/api/v1/nara/rag/search", { post: "rpc_nara_rag_search" }],
  ["/api/v1/nara/rag/index", { post: "rpc_nara_document_index_chunk", maxBody: 262144 }],
  ["/api/safety/survey/hsopsc", { get: "rpc_safety_culture_hsopsc", post: "rpc_safety_culture_hsopsc", query: true }],
  ["/api/settings/effective", { get: "rpc_settings_effective", settingsHeader: true }],
  ["/api/settings/preferences", { post: "rpc_settings_preferences_save", settingsHeader: true }],
  ["/api/settings/system", { post: "rpc_settings_update_system", settingsHeader: true }],
  ["/api/settings/rollback", { post: "rpc_settings_rollback", settingsHeader: true }],
  ["/api/settings/delegations", { post: "rpc_settings_delegation_manage", settingsHeader: true }],
  // Wave 3 (0007): HIPAA/STARKES Security Audit, Accreditation Evidence Vault, Standard Exports, Comms/RSVP, Cron Alerts
  ["/api/v1/security/phi-access", { post: "rpc_security_log_phi_access" }],
  ["/api/v1/security/export-log", { post: "rpc_security_log_export" }],
  ["/api/v1/security/audit-dashboard", { get: "rpc_security_audit_dashboard", post: "rpc_security_audit_dashboard", query: true }],
  ["/api/v1/accreditation/matrix", { post: "rpc_accreditation_matrix" }],
  ["/api/v1/accreditation/ep-update", { post: "rpc_accreditation_ep_update" }],
  ["/api/v1/accreditation/export-bundle", { post: "rpc_accreditation_export_bundle" }],
  ["/api/v1/exports/external", { post: "rpc_export_external_report" }],
  ["/api/v1/comms/inbox", { get: "rpc_comms_inbox_list", post: "rpc_comms_inbox_list", query: true }],
  ["/api/v1/comms/announce", { post: "rpc_comms_send_announcement", maxBody: 65536 }],
  ["/api/v1/comms/message", { post: "rpc_comms_send_message" }],
  ["/api/v1/comms/mark-read", { post: "rpc_comms_mark_read" }],
  ["/api/v1/comms/read-receipts", { post: "rpc_comms_announcement_read_receipts" }],
  ["/api/v1/comms/invitations/dispatch", { post: "rpc_comms_dispatch_meeting_invitations", maxBody: 65536 }],
  ["/api/v1/comms/invitations/rsvp", { post: "rpc_comms_rsvp_invitation" }],
  ["/api/v1/cron/alerts/run", { post: "rpc_cron_generate_alerts_authed" }],
  ["/api/v1/session/keepalive", { post: "rpc_session_keepalive" }],
]);

const PUBLIC_RPCS = new Map([
  ["/api/public/ikp/submit", { post: "rpc_public_ikp_submit" }],
  ["/api/public/verify-certificate", { get: "rpc_public_certificate_verify", post: "rpc_public_certificate_verify", query: true }],
  ["/api/public/portal-mutu", { get: "rpc_public_portal_get" }],
]);

async function workspaceRpc(request, env, auth, rpcName, isGet, opts = {}) {
  let parsedObj = {};
  if (!isGet) {
    if (!(await bodyIsEmpty(request.clone()))) {
      const raw = await boundedBody(request, opts.maxBody || 65536);
      if (!raw) return fail(400, true);
      let parsed;
      try { parsed = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(raw)); }
      catch { return fail(400, true); }
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return fail(400, true);
      parsedObj = parsed;
    }
  } else {
    if (!(await bodyIsEmpty(request))) return fail(400, true);
    if (opts.query) {
      const u = new URL(request.url);
      for (const [k, v] of u.searchParams.entries()) {
        if (k.length <= 32 && v.length <= 128) parsedObj[k] = v;
      }
    }
  }
  const payloadJson = JSON.stringify(parsedObj);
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
        query: `SELECT aureka_worksheets.${rpcName}($1::text,$2::jsonb)`,
        params: [hash, payloadJson]
      })
    });
    if (!reply.ok) return fail(503, true);
    const payload = JSON.parse((await reply.json()).rows[0][0]);
    const st = payload?.status;
    const h = headers(true);
    if (opts.settingsHeader) {
      h.set("X-Aureka-Settings-Version", String(payload?.settings_version ?? 1));
      h.set("Access-Control-Expose-Headers", "X-Aureka-Settings-Version");
    }
    if (st === 401 || st === 403) {
      const errText = st === 401 ? "unauthorized" : (typeof payload?.error === "string" ? payload.error : "origin_or_request_not_allowed");
      return new Response(JSON.stringify({error: errText}), {status: st, headers: h});
    }
    if ([400, 404, 409, 422, 429].includes(st)) return new Response(JSON.stringify(payload), {status: st, headers: h});
    if (st !== 200) return fail(503, true);
    const json = JSON.stringify(payload);
    if (new TextEncoder().encode(json).length > 2097152) return fail(503, true);
    return new Response(json, {status: 200, headers: h});
  } finally { clearTimeout(timer); }
}

async function publicRpc(request, env, rpcName, isGet, opts = {}) {
  let parsedObj = {};
  if (!isGet) {
    if (!(await bodyIsEmpty(request.clone()))) {
      const raw = await boundedBody(request, 16384);
      if (!raw) return fail(400, true);
      let parsed;
      try { parsed = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(raw)); }
      catch { return fail(400, true); }
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return fail(400, true);
      parsedObj = parsed;
    }
  } else {
    if (!(await bodyIsEmpty(request))) return fail(400, true);
    if (opts.query) {
      const u = new URL(request.url);
      for (const [k, v] of u.searchParams.entries()) {
        if (["code", "verification_code", "token", "domain"].includes(k) && v.length <= 128) parsedObj[k] = v;
      }
    }
  }
  const uri = env.WORKSHEET_DATABASE_URL;
  if (!uri) return fail(503, true);
  const url = new URL(uri);
  if (url.protocol !== "postgresql:" || url.username !== "aureka_worksheet_runtime" ||
      !/^ep-[a-z0-9-]+[.]c-5[.]ap-southeast-1[.]aws[.]neon[.]tech$/.test(url.hostname) ||
      !url.password || url.pathname !== "/neondb") return fail(503, true);
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) throw new Error("webcrypto_subtle_unavailable");
  const ip = request.headers.get("CF-Connecting-IP") || "unknown";
  const ipDigest = await subtle.digest("SHA-256", new TextEncoder().encode("public-ip:" + ip));
  parsedObj.ip_hash = Array.from(new Uint8Array(ipDigest), b => b.toString(16).padStart(2, "0")).join("");
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 15000);
  try {
    const reply = await fetch("https://api.c-5.ap-southeast-1.aws.neon.tech/sql", {
      method: "POST", redirect: "manual", signal: controller.signal,
      headers: {"Content-Type": "application/json", "Neon-Connection-String": uri,
        "Neon-Array-Mode": "true", "Neon-Raw-Text-Output": "true"},
      body: JSON.stringify({
        query: `SELECT aureka_worksheets.${rpcName}($1::jsonb)`,
        params: [JSON.stringify(parsedObj)]
      })
    });
    if (!reply.ok) return fail(503, true);
    const payload = JSON.parse((await reply.json()).rows[0][0]);
    const st = payload?.status;
    if (st === 400 || st === 404 || st === 429) return new Response(JSON.stringify(payload), {status: st, headers: headers(true)});
    if (st !== 200) return fail(503, true);
    const json = JSON.stringify(payload);
    if (new TextEncoder().encode(json).length > 2097152) return fail(503, true);
    return new Response(json, {status: 200, headers: headers(true)});
  } finally { clearTimeout(timer); }
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    if (request.method === "GET" && (url.pathname === "/healthz" || url.pathname === "/readyz")) {
      return new Response(
        JSON.stringify({ status: "ok", service: "aureka-github-auth", path: url.pathname }),
        { status: 200, headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" } }
      );
    }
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
    const wsSpec = WORKSPACE_RPCS.get(url.pathname) || null;
    const pubSpec = PUBLIC_RPCS.get(url.pathname) || null;
    const activeSpec = wsSpec || pubSpec;
    const allowedMethods = activeSpec
      ? [...(activeSpec.get ? ["GET"] : []), ...(activeSpec.post ? ["POST"] : [])]
      : null;
    const method = safetyRecap || safetyList
      ? "GET"
      : episode || quality || sheet || catalog || logbook || patientsSummary || patientsDirectory || safetyPost
        ? "POST"
        : routes.get(url.pathname);
    const searchAllowed =
      (safetyRecap && (url.search === "" || /^\?period=20[2-3][0-9]$/.test(url.search))) ||
      (catalog && (url.search === "" || /^\?profile_year=20[2-9][0-9]$/.test(url.search))) ||
      (url.pathname === "/api/safety/survey/hsopsc" && (url.search === "" || /^\?(period=20[2-9][0-9]|room_id=[0-9]{1,2})(&(period=20[2-9][0-9]|room_id=[0-9]{1,2}))?$/.test(url.search))) ||
      (url.pathname === "/api/public/verify-certificate" && (url.search === "" || /^\?(code|verification_code)=[A-Za-z0-9_-]{1,80}$/.test(url.search))) ||
      (url.pathname === "/api/v1/security/audit-dashboard" && (url.search === "" || /^\?days=[0-9]{1,3}$/.test(url.search))) ||
      (url.pathname === "/api/v1/comms/inbox" && (url.search === "" || /^\?filter=(all|announcements|invitations|all_invitations|chats)$/.test(url.search)));
    if ((!method && !activeSpec) || (url.search && !searchAllowed) || request.headers.has("Cookie")) return fail(403,true);
    if (request.method === "OPTIONS") {
      const asked = request.headers.get("Access-Control-Request-Method");
      const hs = (request.headers.get("Access-Control-Request-Headers") || "").toLowerCase().split(",").map(v=>v.trim()).filter(Boolean);
      const methodOk = allowedMethods ? allowedMethods.includes(asked) : asked === method;
      if (!methodOk || hs.some(v=>!["authorization","content-type"].includes(v))) return fail(403,true);
      const h = headers(true);
      h.delete("Content-Type");
      h.set("Access-Control-Allow-Methods", allowedMethods ? allowedMethods.join(", ") : method);
      h.set("Access-Control-Allow-Headers","authorization, content-type");
      if (wsSpec?.settingsHeader) h.set("Access-Control-Expose-Headers", "X-Aureka-Settings-Version");
      return new Response(null,{status:204,headers:h});
    }
    const reqMethodOk = allowedMethods ? allowedMethods.includes(request.method) : request.method === method;
    if (!reqMethodOk) return fail(403,true);
    const publicRooms = url.pathname.endsWith("/rooms");
    const registration = url.pathname.endsWith("/registration");
    const usernameLogin = url.pathname.endsWith("/username-login");
    const jsonRequest = registration || usernameLogin || quality || episode || safetyPost;
    const auth = request.headers.get("Authorization") || "";
    const pattern = registration || url.pathname.endsWith("/session") ? /^Bearer [A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/ : /^Bearer [0-9a-f]{64}$/;
    if (pubSpec) {
      if (Boolean(auth)) return fail(401, true);
      const isGet = request.method === "GET";
      const rpcName = isGet ? pubSpec.get : pubSpec.post;
      try { return await publicRpc(request, env, rpcName, isGet, pubSpec); }
      catch (err) { return fail(503, true, err?.message === "webcrypto_subtle_unavailable" ? "public_crypto_unavailable" : "public_rpc_error"); }
    }
    if ((publicRooms || usernameLogin) ? Boolean(auth) : auth.length > 8200 || !pattern.test(auth)) {
      if (wsSpec?.settingsHeader) {
        const h = headers(true);
        h.set("X-Aureka-Settings-Version", "1");
        h.set("Access-Control-Expose-Headers", "X-Aureka-Settings-Version");
        return new Response(JSON.stringify({error:"unauthorized"}), {status: 401, headers: h});
      }
      return fail(401,true);
    }
    if (wsSpec) {
      const isGet = request.method === "GET";
      const rpcName = isGet ? wsSpec.get : wsSpec.post;
      try { return await workspaceRpc(request, env, auth, rpcName, isGet, wsSpec); }
      catch (err) { return fail(503, true, err?.message === "webcrypto_subtle_unavailable" ? "workspace_crypto_unavailable" : "workspace_rpc_error"); }
    }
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
    const edgeCache = publicRooms && typeof caches !== "undefined" ? caches.default : null;
    const cacheKey = edgeCache ? new Request(url.toString(), { method: "GET" }) : null;
    if (edgeCache && cacheKey) {
      const cached = await edgeCache.match(cacheKey);
      if (cached) {
        const h = headers(true);
        h.set("Cache-Control", "public, max-age=300");
        return new Response(cached.body, { status: cached.status, headers: h });
      }
    }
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
      if (!(episode && upstream.status === 409) && ![200,400,401,403,404,422,429,503].includes(upstream.status)) return fail(503,true);
      if (upstream.status === 200 &&
          upstream.headers.get("Content-Type")?.split(";")[0].trim().toLowerCase() !== "application/json") {
        return fail(503,true);
      }
      const resHeaders = headers(true);
      if (publicRooms && upstream.status === 200) {
        resHeaders.set("Cache-Control", "public, max-age=300");
        const response = new Response(upstream.body, { status: upstream.status, headers: resHeaders });
        if (edgeCache && cacheKey) {
          const putPromise = edgeCache.put(cacheKey, response.clone());
          if (ctx && typeof ctx.waitUntil === "function") ctx.waitUntil(putPromise);
          else await putPromise;
        }
        return response;
      }
      return new Response(upstream.body,{status:upstream.status,headers:resHeaders});
    } catch {
      return fail(503,true);
    }
  },
  async scheduled(_event, env) {
    const uri = env.WORKSHEET_DATABASE_URL;
    if (!uri) return;
    let url;
    try { url = new URL(uri); } catch { return; }
    if (url.protocol !== "postgresql:" || url.username !== "aureka_worksheet_runtime" ||
        !/^ep-[a-z0-9-]+[.]c-5[.]ap-southeast-1[.]aws[.]neon[.]tech$/.test(url.hostname) ||
        !url.password || url.pathname !== "/neondb") return;
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 15000);
    try {
      await fetch("https://api.c-5.ap-southeast-1.aws.neon.tech/sql", {
        method: "POST", redirect: "manual", signal: controller.signal,
        headers: {"Content-Type": "application/json", "Neon-Connection-String": uri,
          "Neon-Array-Mode": "true", "Neon-Raw-Text-Output": "true"},
        body: JSON.stringify({
          query: "SELECT aureka_worksheets.rpc_cron_generate_alerts($1::jsonb)",
          params: ["{}"]
        })
      });
    } finally { clearTimeout(timer); }
  }
};
