import { createAuthClient } from "@neon/auth";

const production = "https://aureka-rsudssma.pages.dev";
const github = "https://feriprasetio.github.io";
const githubPath = "/aureka-rsudssma/";
const githubRelease = location.origin === github &&
  [githubPath, githubPath + "index.html"].includes(location.pathname);
const allowedRelease = location.origin === production || githubRelease;
const callbackURL = githubRelease ? github + githubPath + "#native-session" : production + "/#native-session";
const apiBase = githubRelease ? production : "";
const requestMode = githubRelease ? "cors" : "same-origin";
let authClient;
let restoreAllowed = true;
let signingOut = false;

function auth() {
  return authClient ??= createAuthClient(AUREKA_NEON_AUTH_URL);
}
function assertSuccess(result) {
  if (result.error) throw new Error("Authentication request failed");
  return result.data;
}
async function providerLogout() {
  restoreAllowed = false;
  signingOut = true;
  try {
    assertSuccess(await auth().signOut());
  } finally {
    signingOut = false;
  }
}
if (allowedRelease) {
  window.addEventListener("aureka-managed-signout", () => {
    void providerLogout().catch(() => {});
  });
}

class ManagedAuthPanel extends HTMLElement {
  connectedCallback() {
    if (!allowedRelease || window.top !== window.self || this.querySelector("form")) return;
    const client = auth();
    this.innerHTML = `
      <form>
        <button type="submit">Login with Google</button>
        <button type="button" data-action="logout" hidden>Keluar dari akun Google</button>
      </form>
      <p>Hak akses operasional ditentukan oleh Super Admin AUREKA.</p>
      <p role="status" aria-live="polite"></p>
      <p data-session hidden></p>`;
    const form = this.querySelector("form");
    const login = form.querySelector('[type="submit"]');
    const logout = form.querySelector('[data-action="logout"]');
    const status = this.querySelector("[role=status]");
    let busy = false;
    let active = true;
    const refresh = async () => {
      if (!restoreAllowed || signingOut) return;
      const provider = assertSuccess(await client.getSession());
      if (!active || !restoreAllowed) return;
      logout.hidden = !provider?.user;
      if (!provider?.user) return;
      if (provider.user.emailVerified !== true) {
        status.textContent = "Identitas Google belum terverifikasi.";
        return;
      }
      const token = assertSuccess(await client.token())?.token;
      if (!active || !restoreAllowed) return;
      if (typeof token !== "string" || !/^[A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/.test(token)) throw new Error("Missing access token");
      const response = await fetch(apiBase + "/api/v1/managed/session", {
        method: "POST",
        mode: requestMode,
        headers: { Authorization: `Bearer ${token}` },
        credentials: "omit",
        cache: "no-store",
        redirect: "error",
        signal: AbortSignal.timeout(10000),
      });
      if (!response.ok) {
        if (!active) return;
        if (response.status === 401 || response.status === 403) {
          status.textContent = "Akun belum memiliki akses AUREKA atau sesi tidak valid. Hubungi Super Admin.";
          return;
        }
        throw new Error("Application session unavailable");
      }
      const application = await response.json();
      if (typeof application.access_token !== "string" || !/^[0-9a-f]{64}$/.test(application.access_token)
          || !Number.isInteger(application.expires_in) || application.expires_in < 1 || application.expires_in > 300
          || !application.session || application.session.must_change_password !== false) {
        throw new Error("Invalid application session");
      }
      if (!active || !this.isConnected || !restoreAllowed) {
        // Best effort revoke a newly issued session when the entry is unmounted.
        await fetch(apiBase + "/api/v1/managed/logout", {
          method: "POST", mode: requestMode, credentials: "omit", cache: "no-store", redirect: "error",
          headers: { Authorization: `Bearer ${application.access_token}` },
          signal: AbortSignal.timeout(10000),
        });
        return;
      }
      status.textContent = "Memeriksa sesi AUREKA…";
      window.dispatchEvent(new CustomEvent("aureka-managed-session", { detail: JSON.stringify(application) }));
    };
    const run = async (action) => {
      if (!active || busy || signingOut) return;
      busy = true;
      login.disabled = logout.disabled = true;
      try {
        if (action === "login") {
          restoreAllowed = true;
          status.textContent = "Membuka Google…";
          assertSuccess(await client.signIn.social({ provider: "google", callbackURL }));
        } else if (action === "logout") {
          await providerLogout();
          if (!active) return;
          logout.hidden = true;
          status.textContent = "Sesi Neon diakhiri.";
        } else {
          await refresh();
        }
      } catch {
        if (active) status.textContent = "Layanan autentikasi belum tersedia atau permintaan gagal. Silakan coba lagi.";
      } finally {
        busy = false;
        login.disabled = logout.disabled = false;
      }
    };
    form.addEventListener("submit", event => {
      event.preventDefault();
      void run("login");
    });
    logout.addEventListener("click", () => void run("logout"));
    this.stopRefresh = () => { active = false; };
    void run("refresh");
  }

  disconnectedCallback() {
    this.stopRefresh?.();
    this.replaceChildren();
  }
}

customElements.define("aureka-managed-auth", ManagedAuthPanel);
