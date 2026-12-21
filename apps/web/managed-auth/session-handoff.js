// Short-lived, single-use handoff between two documents in the same tab.
// No fetch handler, network calls, cookies, cache or persistent storage.
const pending = new Map();
const timeout = 20_000;
self.addEventListener("message", event => {
  const client = event.source;
  if (!client || client.type !== "window" || client.frameType !== "top-level") return;
  const scope = self.registration.scope;
  const url = new URL(client.url);
  url.hash = "";
  if (url.href !== scope && url.href !== scope + "index.html") return;
  const {action,key,session,expires} = event.data || {};
  if (typeof key !== "string" || !/^[0-9a-f-]{36}$/i.test(key)) return;
  const now = Date.now();
  for (const [id,item] of pending) if (item.until <= now) pending.delete(id);
  if (action === "leave") {
    if (pending.size >= 32 || !Number.isFinite(expires) || expires <= now + 5000 ||
        expires > now + 300_000 || !/^[0-9a-f]{64}$/.test(session?.access_token) ||
        session.session?.must_change_password !== false) return;
    const item = {session, expires, until:Math.min(expires, now+timeout), from:client.id};
    pending.set(key,item);
    setTimeout(()=>{ if (pending.get(key)===item) pending.delete(key); },timeout);
  } else if (action === "resume" && event.ports[0]) {
    const item = pending.get(key);
    pending.delete(key);
    event.ports[0].postMessage(item && item.from!==client.id ?
      {session:item.session, expires:item.expires} : null);
  }
});
