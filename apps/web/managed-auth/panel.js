import { createAuthClient } from "@neon/auth";

const production = "https://aureka-rsudssma.pages.dev";
const callbackURL = production + "/#native-session";

function assertSuccess(result) {
  if (result.error) throw new Error("Authentication request failed");
  return result.data;
}

class ManagedAuthPanel extends HTMLElement {
  connectedCallback() {
    if (location.origin !== production || this.querySelector("form")) return;
    const auth = createAuthClient(AUREKA_NEON_AUTH_URL);
    this.innerHTML = `
      <form>
        <button type="submit">Login with Google</button>
        <button type="button" data-action="logout" hidden>Keluar</button>
      </form>
      <p>Hak akses operasional ditentukan oleh Super Admin AUREKA.</p>
      <p role="status" aria-live="polite"></p>
      <p data-session hidden></p>`;
    const form = this.querySelector("form");
    const login = form.querySelector('[type="submit"]');
    const logout = form.querySelector('[data-action="logout"]');
    const status = this.querySelector("[role=status]");
    const session = this.querySelector("[data-session]");
    let busy = false;
    let active = true;
    let timer;
    const clear = () => {
      clearTimeout(timer);
      session.hidden = true;
      session.textContent = "";
    };
    const refresh = async () => {
      clear();
      const provider = assertSuccess(await auth.getSession());
      if (!active) return;
      logout.hidden = !provider?.user;
      if (!provider?.user) return;
      if (provider.user.emailVerified !== true) {
        status.textContent = "Identitas Google belum terverifikasi.";
        return;
      }
      const token = assertSuccess(await auth.token())?.token;
      if (!active) return;
      if (typeof token !== "string" || !/^[A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/.test(token)) throw new Error("Missing access token");
      const response = await fetch("/api/v1/managed/session", {
        mode: "same-origin",
        headers: { Authorization: `Bearer ${token}` },
        credentials: "omit",
        cache: "no-store",
        redirect: "error",
        signal: AbortSignal.timeout(10000),
      });
      if (!active || !this.isConnected) return;
      if (response.status === 401 || response.status === 403) {
        status.textContent = "Akun belum memiliki akses AUREKA atau sesi tidak valid. Hubungi Super Admin.";
        return;
      }
      if (!response.ok) throw new Error("Application session unavailable");
      const profile = await response.json();
      if (!active || !this.isConnected) return;
      if (typeof profile.role_code !== "string" || !profile.role_code) throw new Error("Invalid application identity");
      session.textContent = `Identitas AUREKA terverifikasi (${profile.role_code}). Integrasi sesi workspace belum aktif.`;
      session.hidden = false;
      status.textContent = "";
      timer = setTimeout(() => void run("refresh"), 60_000);
    };
    const run = async (action) => {
      if (!active || busy) return;
      busy = true;
      login.disabled = logout.disabled = true;
      try {
        if (action === "login") {
          clear();
          status.textContent = "Membuka Google…";
          assertSuccess(await auth.signIn.social({ provider: "google", callbackURL }));
        } else if (action === "logout") {
          clear();
          assertSuccess(await auth.signOut());
          if (!active) return;
          logout.hidden = true;
          status.textContent = "Sesi Neon diakhiri.";
        } else {
          await refresh();
        }
      } catch {
        if (active) {
          clear();
          status.textContent = "Layanan autentikasi belum tersedia atau permintaan gagal. Silakan coba lagi.";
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
    this.stopRefresh = () => { active = false; clear(); };
    void run("refresh");
  }

  disconnectedCallback() {
    this.stopRefresh?.();
    this.replaceChildren();
  }
}

customElements.define("aureka-managed-auth", ManagedAuthPanel);
