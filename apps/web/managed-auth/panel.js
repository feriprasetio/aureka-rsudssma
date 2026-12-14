import { createAuthClient } from "@neon/auth";

const production = "https://aureka-rsudssma.pages.dev";
const github = "https://feriprasetio.github.io";
const githubPath = "/aureka-rsudssma/";
const githubApi = "https://aureka-github-auth.feri-prasetio.workers.dev";
const githubRelease = location.origin === github &&
  [githubPath, githubPath + "index.html"].includes(location.pathname);
const allowedRelease = (location.origin === production && AUREKA_API_ORIGIN === production) ||
  (githubRelease && AUREKA_API_ORIGIN === githubApi);
const callbackURL = githubRelease ? github + githubPath + "#native-session" : production + "/#native-session";
const apiBase = githubRelease ? githubApi : "";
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
function isJwt(value) {
  return typeof value === "string" && value.length <= 8192 &&
    /^[A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/.test(value);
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
        <button type="button" data-action="logout" hidden>Ganti akun Google</button>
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
    let hasProvider = false;
    let phase = "provider";
    const showProvider = present => {
      hasProvider = present;
      logout.hidden = !present;
      login.textContent = present ? "Lanjutkan ke AUREKA" : "Login with Google";
    };
    const refresh = async () => {
      if (!restoreAllowed || signingOut) return;
      phase = "provider";
      status.textContent = "Memeriksa akun Google…";
      // Capture the documented JWT header on the same request that checks the
      // authenticated provider session. Keep it local to this refresh only.
      let headerToken;
      const provider = assertSuccess(await client.getSession({
        fetchOptions: {
          onSuccess: ctx => {
            const value = ctx.response?.headers?.get("set-auth-jwt");
            if (isJwt(value)) headerToken = value;
          },
        },
      }));
      if (!active || !restoreAllowed) return;
      showProvider(Boolean(provider?.user));
      if (!provider?.user) {
        status.textContent = "";
        return;
      }
      if (provider.user.emailVerified !== true) {
        status.textContent = "Identitas Google belum terverifikasi.";
        return;
      }
      phase = "token";
      status.textContent = "Memvalidasi identitas Google…";
      // Neon SDK documents a JWT in getSession().data.session.token.
      // Older SDK responses can expose an opaque session token instead.
      // Only forward JWT-shaped values; the Worker verifies all claims and signatures.
      let token = [headerToken, provider.session?.token].find(isJwt);
      if (!token && typeof client.getJWTToken === "function") {
        try {
          const value = await client.getJWTToken();
          if (isJwt(value)) token = value;
        } catch { /* The version-specific helper is optional. */ }
      }
      if (!active || !restoreAllowed) return;
      if (!token) {
        const result = await client.token();
        token = assertSuccess(result)?.token;
      }
      if (!active || !restoreAllowed) return;
      if (!isJwt(token)) throw new Error("Missing access token");
      phase = "exchange";
      status.textContent = "Membuka sesi AUREKA…";
      const response = await fetch(apiBase + "/api/v1/managed/session", {
        method: "POST",
        mode: requestMode,
        headers: { Authorization: `Bearer ${token}` },
        credentials: "omit",
        cache: "no-store",
        redirect: "error",
        signal: AbortSignal.timeout(20000),
      });
      if (!response.ok) {
        if (!active) return;
        if (response.status === 401 || response.status === 403) {
          status.textContent = "Akun belum memiliki akses AUREKA atau sesi tidak valid. Hubungi Super Admin.";
          return;
        }
        if (response.status === 429) {
          status.textContent = "Terlalu banyak percobaan. Coba lagi setelah satu menit.";
          return;
        }
        status.textContent = "Akun Google terhubung, tetapi server AUREKA belum menerbitkan sesi (HTTP " + response.status + "). Tekan Lanjutkan ke AUREKA untuk mencoba kembali.";
        return;
      }
      phase = "response";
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
          if (hasProvider) {
            await refresh();
          } else {
            phase = "redirect";
            status.textContent = "Membuka Google…";
            assertSuccess(await client.signIn.social({ provider: "google", callbackURL }));
          }
        } else if (action === "logout") {
          phase = "logout";
          await providerLogout();
          if (!active) return;
          showProvider(false);
          status.textContent = "Pilih akun Google untuk masuk kembali.";
        } else {
          await refresh();
        }
      } catch {
        if (active) {
          const errors = {
            provider: "Sesi Google tidak dapat diperiksa. Tekan Login with Google untuk mencoba kembali.",
            redirect: "Google tidak dapat dibuka. Coba kembali.",
            token: "Akun Google terhubung, tetapi token Neon tidak dapat diperoleh. Coba lanjutkan atau ganti akun.",
            exchange: "Koneksi ke server AUREKA gagal atau melewati batas waktu. Coba lanjutkan kembali.",
            response: "Respons sesi AUREKA tidak valid. Hubungi pengelola AUREKA.",
            logout: "Sesi Google belum berhasil diakhiri. Coba ganti akun kembali."
          };
          status.textContent = errors[phase] || "Autentikasi belum berhasil. Coba kembali.";
        }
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
