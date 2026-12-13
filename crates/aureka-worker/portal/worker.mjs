// Dedicated public AUREKA authentication entry. No secrets or direct database binding.
// The existing recovery Worker remains Access-protected; only exact Firebase routes
// are callable over the service binding after the reviewed public release is enabled.
const ORIGIN = "https://aureka-rsudssma-staff.feri-prasetio.workers.dev";
const LANDING = "https://feriprasetio.github.io/aureka-rsudssma/";
const routes = new Map([
  ["/staff-login", ["GET", "text/html"]],
  ["/staff-login.js", ["GET", "text/javascript"]],
  ["/staff-login.css", ["GET", "text/css"]],
  ["/staff-login/status", ["GET", "application/json"]],
  ["/staff-workspace", ["GET", "text/html"]],
  ["/api/v1/firebase/password", ["POST", "application/json"]],
  ["/api/v1/firebase/verify-email", ["POST", "application/json"]],
  ["/api/v1/firebase/register", ["POST", "application/json"]],
  ["/api/v1/supabase/recover", ["POST", "application/json"]],
  ["/api/v1/supabase/reset", ["POST", "application/json"]],
  ["/api/v1/firebase/staff-session", ["GET", "application/json"]],
  ["/api/v1/firebase/staff-logout", ["POST", "application/json"]],
]);
function fail(status, document = false) {
  const headers = {"Cache-Control":"no-store, max-age=0","X-Content-Type-Options":"nosniff","Referrer-Policy":"no-referrer"};
  if (document) {
    return new Response('<!doctype html><html lang="id"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>AUREKA — Layanan masuk</title><main><h1>AUREKA</h1><p>Layanan masuk belum tersedia. Jangan memasukkan kata sandi pada halaman lain.</p><a href="'+LANDING+'">Kembali ke beranda</a></main></html>',{status,headers:{...headers,"Content-Type":"text/html; charset=utf-8","Content-Security-Policy":"default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"}});
  }
  return Response.json({error:status===403?"origin_not_allowed":status===404?"not_found":status===405?"method_not_allowed":"unavailable"},{status,headers});
}
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.origin !== ORIGIN) return fail(403);
    if (url.search) return fail(404);
    const path = url.pathname;
    const document = path === "/staff-login" || path === "/staff-workspace";
    if (path === "/" && request.method === "GET") return new Response(null,{status:303,headers:{Location:"/staff-login","Cache-Control":"no-store"}});
    const route = routes.get(path);
    if (!route) return fail(404);
    if (request.method !== route[0]) return fail(405);
    const origin = request.headers.get("Origin");
    if ((origin !== null && origin !== ORIGIN) || (request.method === "POST" && origin !== ORIGIN)) return fail(403);
    // No service call or credential acceptance until the independent release flag is on.
    if (env.AUREKA_FIREBASE_PUBLIC_PORTAL_ENABLED !== "1") return fail(503, document);
    if (!env.AUREKA_API || typeof env.AUREKA_API.fetch !== "function") return fail(503, document);
    try {
      const upstream = await env.AUREKA_API.fetch(new Request(request,{redirect:"manual"}));
      const headers = new Headers(upstream.headers);
      if (upstream.status >= 300 && upstream.status < 400) {
        if (!(path === "/staff-workspace" && upstream.status === 303 && headers.get("Location") === "/staff-login")) return fail(503,document);
      } else {
        const type=(headers.get("Content-Type")||"").split(";")[0].trim().toLowerCase();
        if (type !== route[1] || (type !== "application/json" && headers.get("X-Aureka-Staff-Portal") !== "1")) return fail(503,document);
      }
      headers.set("Cache-Control","no-store, max-age=0");
      headers.set("X-Content-Type-Options","nosniff");
      headers.set("Referrer-Policy","no-referrer");
      return new Response(upstream.body,{status:upstream.status,statusText:upstream.statusText,headers});
    } catch {
      return fail(503,document);
    }
  }
};
