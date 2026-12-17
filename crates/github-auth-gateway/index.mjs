// Dedicated GitHub Pages authentication gateway. No database bindings.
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
  ["/api/v1/managed/supabase-login", "POST"],
]);
function headers(cors) {
  const h = new Headers({"Cache-Control":"no-store, max-age=0","Vary":"Origin","X-Content-Type-Options":"nosniff","Content-Type":"application/json"});
  if (cors) h.set("Access-Control-Allow-Origin", FRONTEND);
  return h;
}
function fail(status, cors) {
  const error = status === 401 ? "unauthorized" : status === 403 ? "origin_or_request_not_allowed" : "unavailable";
  return new Response(JSON.stringify({error}), {status,headers:headers(cors)});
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
async function boundedQualityBody(request) {
  if (request.headers.get("Content-Type")?.split(";")[0] !== "application/json") return null;
  const encoding = request.headers.get("Content-Encoding");
  if (encoding !== null && encoding !== "identity") return null;
  const length = request.headers.get("Content-Length");
  if (length !== null && (!/^[0-9]{1,4}$/.test(length) || Number(length) > MAX_QUALITY_BODY || Number(length) === 0)) return null;
  if (!request.body) return null;
  const reader = request.body.getReader();
  const bytes = new Uint8Array(MAX_QUALITY_BODY);
  let size = 0;
  try {
    for (;;) {
      const {value, done} = await reader.read();
      if (done) break;
      if (size + value.byteLength > MAX_QUALITY_BODY) return null;
      bytes.set(value, size);
      size += value.byteLength;
    }
    return size > 0 && (length === null || Number(length) === size) ? bytes.slice(0, size) : null;
  } finally {
    reader.cancel().catch(() => {});
  }
}
async function gatewayIdentity(key, method, path, ip) {
  const encoder = new TextEncoder();
  const bytes = encoder.encode(key);
  if (bytes.length < 32) throw new Error("Invalid gateway identity key");
  const signingKey = await crypto.subtle.importKey("raw", bytes, {name:"HMAC", hash:"SHA-256"}, false, ["sign"]);
  const payload = Math.floor(Date.now() / 1000) + ";" + ip;
  const message = encoder.encode(`aureka-github-auth-v1\n${method}\n${path}\n${payload}`);
  const signature = new Uint8Array(await crypto.subtle.sign("HMAC", signingKey, message));
  const encoded = btoa(String.fromCharCode(...signature)).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
  return payload + ";" + encoded;
}
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const allowed = request.headers.get("Origin") === FRONTEND;
    if (!allowed || url.origin !== GATEWAY) return fail(403,false);
    const quality = url.pathname === QUALITY_READ && env.AUREKA_QUALITY_GATEWAY_ENABLED === "1";
    const method = quality ? "POST" : routes.get(url.pathname);
    if (!method || url.search || request.headers.has("Cookie")) return fail(403,true);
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
    const supabaseLogin = url.pathname === "/api/v1/managed/supabase-login";
    const jsonRequest = registration || usernameLogin || supabaseLogin || quality;
    const auth = request.headers.get("Authorization") || "";
    const pattern = registration || url.pathname.endsWith("/session") ? /^Bearer [A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/ : /^Bearer [0-9a-f]{64}$/;
    if ((publicRooms || usernameLogin || supabaseLogin) ? Boolean(auth) : auth.length > 8200 || !pattern.test(auth)) return fail(401,true);
    let body;
    if (quality) {
      try { body = await boundedQualityBody(request); } catch { return fail(503,true); }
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
      if (!quality && env.AUREKA_GATEWAY_IDENTITY_KEY) {
        forwarded.set("X-Aureka-Gateway-Identity", await gatewayIdentity(env.AUREKA_GATEWAY_IDENTITY_KEY, method, url.pathname, ip));
        forwarded.delete("CF-Connecting-IP");
      }
      if (!publicRooms && !usernameLogin && !supabaseLogin) forwarded.set("Authorization",auth);
      if (jsonRequest) forwarded.set("Content-Type","application/json");
      const upstream = await env.AUREKA_API.fetch(new Request(BACKEND_ORIGIN + url.pathname,{method,headers:forwarded,redirect:"manual",...(jsonRequest?{body}: {})}));
      if (![200,400,401,403,429,503].includes(upstream.status)) return fail(503,true);
      return new Response(upstream.body,{status:upstream.status,headers:headers(true)});
    } catch {
      return fail(503,true);
    }
  }
};
