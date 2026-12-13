// Candidate Pages advanced-mode service proxy. No external fetch or credentials.
const PRODUCTION_ORIGIN = "https://aureka-rsudssma.pages.dev";
const portalRoutes = new Map([
  ["/staff-login", ["GET"]],
  ["/staff-login.js", ["GET"]],
  ["/staff-login.css", ["GET"]],
  ["/staff-login/status", ["GET"]],
  ["/staff-workspace", ["GET"]],
  ["/api/v1/firebase/password", ["POST"]],
  ["/api/v1/firebase/verify-email", ["POST"]],
  ["/api/v1/firebase/register", ["POST"]],
  ["/api/v1/firebase/staff-session", ["GET", "POST"]],
  ["/api/v1/firebase/staff-logout", ["POST"]],
]);
const isPortal = path => portalRoutes.has(path) || path.startsWith("/api/v1/firebase/") ||
  path.startsWith("/staff-login/") || path.startsWith("/staff-workspace/");
const isApi = path => path === "/api" || path.startsWith("/api/") ||
  path === "/functions/v1" || path.startsWith("/functions/v1/") ||
  path === "/healthz" || path === "/readyz";
function fail(status) {
  return new Response(JSON.stringify({error:status === 403 ? "origin_not_allowed" : status === 404 ? "not_found" : status === 405 ? "method_not_allowed" : "unavailable"}), {
    status, headers:{"Content-Type":"application/json","Cache-Control":"no-store","X-Content-Type-Options":"nosniff"}
  });
}
function unavailablePage() {
  return new Response('<!doctype html><html lang="id"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>AUREKA — Layanan masuk</title><main><h1>AUREKA</h1><p>Layanan masuk belum tersedia. Jangan memasukkan kata sandi pada halaman lain.</p><a href="/">Kembali ke beranda</a></main></html>', {
    status:503,headers:{"Content-Type":"text/html; charset=utf-8","Cache-Control":"no-store","X-Content-Type-Options":"nosniff","Referrer-Policy":"no-referrer","Content-Security-Policy":"default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"}
  });
}
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const path = url.pathname;
    const portal = isPortal(path);
    const publicMode = env.AUREKA_FIREBASE_PUBLIC_PORTAL_ENABLED === "1";
    const document = path === "/staff-login" || path === "/staff-workspace";
    const unavailable = () => document ? unavailablePage() : fail(503);
    if (!portal && !isApi(path)) return env.ASSETS.fetch(request);
    if (url.origin !== PRODUCTION_ORIGIN) return fail(403);
    const origin = request.headers.get("Origin");
    if (origin !== null && origin !== PRODUCTION_ORIGIN) return fail(403);
    if (portal) {
      if (!publicMode) return unavailable();
      const methods = portalRoutes.get(path);
      if (!methods || url.search) return fail(404);
      if (!methods.includes(request.method)) return fail(405);
      if (request.method === "POST" && origin !== PRODUCTION_ORIGIN) return fail(403);
    } else if (publicMode) {
      // The public Firebase release is deliberately auth-only. Business APIs,
      // native auth, legacy functions and readiness are not exposed here.
      return fail(404);
    }
    if (!env.AUREKA_API || typeof env.AUREKA_API.fetch !== "function") return unavailable();
    try {
      const upstream = await env.AUREKA_API.fetch(new Request(request, {redirect:"manual"}));
      const headers = new Headers(upstream.headers);
      if (upstream.status >= 300 && upstream.status < 400) {
        // Only the authenticated workspace's fixed same-origin login redirect.
        if (!(publicMode && path === "/staff-workspace" && request.method === "GET" &&
              upstream.status === 303 && headers.get("Location") === "/staff-login")) return unavailable();
      } else if (portal) {
        // Never display a placeholder Worker or unexpected upstream HTML.
        const expected = document ? "text/html" : path === "/staff-login.js" ? "text/javascript" :
          path === "/staff-login.css" ? "text/css" : "application/json";
        const type = (headers.get("Content-Type") || "").split(";")[0].trim().toLowerCase();
        if (type !== expected || (expected !== "application/json" && headers.get("X-Aureka-Staff-Portal") !== "1")) return unavailable();
      }
      headers.set("Cache-Control","no-store");
      headers.set("X-Content-Type-Options","nosniff");
      return new Response(upstream.body, {status:upstream.status,statusText:upstream.statusText,headers});
    } catch {
      return unavailable();
    }
  }
};
