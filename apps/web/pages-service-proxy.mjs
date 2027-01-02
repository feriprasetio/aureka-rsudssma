// Candidate Pages advanced-mode service proxy. No external fetch or credentials.
const PRODUCTION_ORIGIN = "https://aureka-rsudssma.pages.dev";
const GITHUB_ORIGIN = "https://feriprasetio.github.io";
const githubMethods = new Map([
  ["/api/v1/managed/session", "POST"],
  ["/api/v1/managed/active", "GET"],
  ["/api/v1/managed/logout", "POST"],
]);
function githubCors(response) {
  const headers = new Headers(response.headers);
  headers.set("Access-Control-Allow-Origin", GITHUB_ORIGIN);
  headers.set("Vary", "Origin");
  headers.set("Cache-Control", "no-store");
  headers.delete("Access-Control-Allow-Credentials");
  headers.delete("Set-Cookie");
  return new Response(response.body, {status:response.status,statusText:response.statusText,headers});
}
// Reserve the old Edge Function namespace as well as native API routes.
// The Rust Worker owns route allowlisting, authorization and all business logic.
const isApi = path => path === "/api" || path.startsWith("/api/") ||
  path === "/functions/v1" || path.startsWith("/functions/v1/") ||
  path === "/healthz" || path === "/readyz";
const expectsJson = path => path.startsWith("/api/v1/managed/") ||
  path.startsWith("/api/v1/dashboard/") || path.startsWith("/api/v1/clinical/") ||
  path.startsWith("/api/v1/secretariat/") || path.startsWith("/api/v1/safety/") ||
  path.startsWith("/api/v1/risk/") || path.startsWith("/api/v1/ops/") ||
  path.startsWith("/api/v1/diklat/") || path.startsWith("/api/v1/gov/") ||
  path.startsWith("/api/v1/exec/") || path.startsWith("/api/v1/settings/") ||
  path.startsWith("/api/settings/") || path.startsWith("/api/public/") ||
  path.startsWith("/api/v1/quality/validations/") || path.startsWith("/api/v1/imports/") ||
  path.startsWith("/api/v1/staff/aliases/") || path.startsWith("/api/v1/certificates/") ||
  path.startsWith("/api/v1/approvals/") || path.startsWith("/api/v1/spo/") ||
  path.startsWith("/api/v1/storage/") || path.startsWith("/api/v1/public-portal/") ||
  path.startsWith("/api/v1/security/") || path.startsWith("/api/v1/accreditation/") ||
  path.startsWith("/api/v1/exports/") || path.startsWith("/api/v1/comms/") ||
  path.startsWith("/api/v1/cron/") || path.startsWith("/api/v1/session/") ||
  path.startsWith("/api/v1/nara/") || path.startsWith("/api/v1/monitoring/") ||
  path.startsWith("/api/v1/patients/") ||
  path.startsWith("/api/v1/quality/cross-unit-comparison") ||
  path === "/api/v1/workspaces/mutate" ||
  path === "/api/v1/quality/achievements" ||
  path === "/api/v1/quality/catalog" || path === "/api/v1/quality/logbook-records" ||
  path === "/api/v1/quality/episode-drafts" ||
  path === "/api/safety/survey/recap" || path === "/api/safety/survey/submit" ||
  path === "/api/safety/survey/hsopsc" || path === "/api/safety/incidents/submit" ||
  path === "/api/v1/quality/read-bundle" || path === "/healthz" || path === "/readyz";
function fail(status) {
  return new Response(JSON.stringify({error:status === 403 ? "origin_not_allowed" : "unavailable"}), {
    status, headers:{"Content-Type":"application/json","Cache-Control":"no-store","X-Content-Type-Options":"nosniff"}
  });
}
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (!isApi(url.pathname)) return env.ASSETS.fetch(request);
    if (url.origin !== PRODUCTION_ORIGIN) return fail(403);
    const origin = request.headers.get("Origin");
    const githubRequest = origin === GITHUB_ORIGIN;
    if (origin !== null && origin !== PRODUCTION_ORIGIN && !githubRequest) return fail(403);
    if (!githubRequest && request.headers.get("Sec-Fetch-Site") === "cross-site") return fail(403);
    if (githubRequest) {
      const allowedMethod = githubMethods.get(url.pathname);
      if (!allowedMethod || url.search) return fail(403);
      if (request.method === "OPTIONS") {
        const requestedMethod = request.headers.get("Access-Control-Request-Method");
        const requestedHeaders = (request.headers.get("Access-Control-Request-Headers") || "")
          .toLowerCase().split(",").map(value => value.trim()).filter(Boolean);
        if (requestedMethod !== allowedMethod ||
            requestedHeaders.some(value => !["authorization","content-type"].includes(value))) return fail(403);
        return githubCors(new Response(null,{status:204,headers:{
          "Access-Control-Allow-Methods": allowedMethod,
          "Access-Control-Allow-Headers":"authorization, content-type",
          "X-Content-Type-Options":"nosniff"
        }}));
      }
      if (request.method !== allowedMethod || request.headers.has("Cookie")) return fail(403);
      if (!/^Bearer [A-Za-z0-9._-]{1,8192}$/.test(request.headers.get("Authorization") || "")) {
        return githubCors(new Response('{"error":"unauthorized"}',{status:401,headers:{"Content-Type":"application/json"}}));
      }
    }
    const unavailable = () => githubRequest ? githubCors(fail(503)) : fail(503);
    if (!env.AUREKA_API || typeof env.AUREKA_API.fetch !== "function") return unavailable();
    try {
      // The trusted edge translates only the three bearer-only managed routes
      // after checking the exact caller origin/method. Rust still validates
      // token signature, identity, session, role and rate limit.
      const forwarded = new Headers(request.headers);
      if (githubRequest || origin === null) {
        forwarded.set("Origin", PRODUCTION_ORIGIN);
      }
      forwarded.delete("Cookie");
      const upstream = await env.AUREKA_API.fetch(new Request(request, {redirect:"manual",headers:forwarded}));
      if (upstream.status >= 300 && upstream.status < 400) return unavailable();
      // An Access page or static Worker fallback must not look like a
      // successful session, quality response or readiness check.
      if (expectsJson(url.pathname) && upstream.status >= 200 && upstream.status < 300 &&
          upstream.headers.get("Content-Type")?.split(";")[0].trim().toLowerCase() !== "application/json") {
        return unavailable();
      }
      const headers = new Headers(upstream.headers);
      headers.set("Cache-Control","no-store");
      headers.set("X-Content-Type-Options","nosniff");
      const response = new Response(upstream.body, {status:upstream.status,statusText:upstream.statusText,headers});
      return githubRequest ? githubCors(response) : response;
    } catch {
      return unavailable();
    }
  }
};
