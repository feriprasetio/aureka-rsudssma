// Candidate Pages advanced-mode service proxy. No external fetch or credentials.
const PRODUCTION_ORIGIN = "https://aureka-rsudssma.pages.dev";
// Reserve the old Edge Function namespace as well as native API routes.
// The Rust Worker owns route allowlisting, authorization and all business logic.
const isApi = path => path === "/api" || path.startsWith("/api/") ||
  path === "/functions/v1" || path.startsWith("/functions/v1/") ||
  path === "/healthz" || path === "/readyz";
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
    if (origin !== null && origin !== PRODUCTION_ORIGIN) return fail(403);
    if (!env.AUREKA_API || typeof env.AUREKA_API.fetch !== "function") return fail(503);
    try {
      const upstream = await env.AUREKA_API.fetch(new Request(request, {redirect:"manual"}));
      if (upstream.status >= 300 && upstream.status < 400) return fail(503);
      const headers = new Headers(upstream.headers);
      headers.set("Cache-Control","no-store");
      headers.set("X-Content-Type-Options","nosniff");
      return new Response(upstream.body, {status:upstream.status,statusText:upstream.statusText,headers});
    } catch {
      return fail(503);
    }
  }
};
