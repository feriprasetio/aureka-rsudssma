import { createAuthClient } from "@neon/auth";

const production = "https://aureka-rsudssma.pages.dev";
const recoveryUrl = production + "/";

// Recovery callbacks already issued by the provider return to "/". Hand the
// callback to the login view before the custom element consumes its parameters.
if (location.origin === production) {
  const callback = new URL(location.href);
  if (callback.pathname === "/" && (!callback.hash || callback.hash === "#landing")
      && (callback.searchParams.has("token") || callback.searchParams.get("error") === "INVALID_TOKEN")) {
    callback.hash = "#native-session";
    history.replaceState(history.state, "", callback);
    window.dispatchEvent(new Event("hashchange"));
  }
}

function assertSuccess(result) {
  if (result.error) throw new Error("Authentication request failed");
  return result.data;
}

class ManagedAuthPanel extends HTMLElement {
  connectedCallback() {
    if (location.origin !== production || this.querySelector("form")) return;
    const auth = createAuthClient(AUREKA_NEON_AUTH_URL);
    const callback = new URL(location.href);
    let resetToken = callback.searchParams.get("token");
    const resetError = callback.searchParams.get("error");
    if (resetToken || resetError) {
      callback.searchParams.delete("token");
      callback.searchParams.delete("error");
      history.replaceState(history.state, "", callback);
    }
    this.innerHTML = `
      <form autocomplete="on">
        <label>Email <input name="email" type="email" autocomplete="username" maxlength="254"></label>
        <label>Kata sandi <input name="password" type="password" autocomplete="current-password" maxlength="128"></label>
        <label>Kode verifikasi <input name="code" inputmode="numeric" autocomplete="one-time-code" maxlength="10"></label>
        <button type="submit">Masuk</button>
        <button type="button" data-action="sendLoginCode">Kirim OTP masuk</button>
        <button type="button" data-action="loginOtp">Masuk dengan OTP</button>
        <button type="button" data-action="sendCode">Kirim kode verifikasi email</button>
        <button type="button" data-action="verify">Verifikasi email</button>
        <button type="button" data-action="forgot">Lupa kata sandi</button>
        <button type="button" data-action="reset" hidden>Atur kata sandi baru</button>
        <button type="button" data-action="refresh">Periksa sesi</button>
        <button type="button" data-action="logout">Keluar</button>
      </form>
      <p role="status" aria-live="polite"></p>
      <p data-session hidden></p>`;
    const form = this.querySelector("form");
    const password = form.elements.namedItem("password");
    const status = this.querySelector("[role=status]");
    const session = this.querySelector("[data-session]");
    const resetButton = this.querySelector('[data-action="reset"]');
    resetButton.hidden = !resetToken;
    if (resetToken) password.autocomplete = "new-password";
    if (resetError) status.textContent = "Tautan pemulihan tidak valid atau kedaluwarsa.";
    let refreshTimer;
    let busy = false;
    let active = true;
    const scheduleRefresh = () => {
      clearTimeout(refreshTimer);
      if (active) refreshTimer = setTimeout(() => {
        if (!active) return;
        if (busy || password.value || form.contains(document.activeElement)) scheduleRefresh();
        else void run("refresh");
      }, 60_000);
    };
    const clear = () => {
      clearTimeout(refreshTimer);
      session.textContent = "";
      session.hidden = true;
    };
    const applySession = async (expectedEmail = null) => {
      clear();
      const providerSession = assertSuccess(await auth.getSession());
      if (!active || !providerSession?.user) return false;
      if (expectedEmail !== null && (typeof providerSession.user.email !== "string"
          || providerSession.user.email.toLowerCase() !== expectedEmail.toLowerCase())) return false;
      if (!providerSession.user.emailVerified) {
        status.textContent = "Verifikasi email untuk melanjutkan.";
        return false;
      }
      const token = assertSuccess(await auth.token())?.token;
      if (!active) return false;
      if (typeof token !== "string" || !/^[A-Za-z0-9_-]+[.][A-Za-z0-9_-]+[.][A-Za-z0-9_-]+$/.test(token)) {
        throw new Error("Missing access token");
      }
      const response = await fetch("/api/v1/managed/session", {
        mode: "same-origin",
        headers: { Authorization: `Bearer ${token}` },
        credentials: "omit",
        cache: "no-store",
        redirect: "error",
        signal: AbortSignal.timeout(10000),
      });
      if (response.status === 401 || response.status === 403) {
        status.textContent = "Akun belum memiliki akses AUREKA atau sesi tidak valid. Hubungi Super Admin untuk persetujuan akses.";
        return false;
      }
      if (!response.ok) throw new Error("Application session unavailable");
      const profile = await response.json();
      if (!active || !this.isConnected) return false;
      if (typeof profile.role_code !== "string" || !profile.role_code) throw new Error("Invalid application session");
      session.textContent = `Identitas AUREKA terverifikasi (${profile.role_code}). Akses workspace melalui email belum tersedia.`;
      session.hidden = false;
      scheduleRefresh();
      return true;
    };
    const actions = {
      login: async ({ email, secret }) => {
        assertSuccess(await auth.signIn.email({ email, password: secret }));
        if (await applySession(email)) status.textContent = "Verifikasi masuk berhasil.";
      },
      sendLoginCode: async ({ email }) => {
        form.elements.namedItem("code").value = "";
        assertSuccess(await auth.emailOtp.sendVerificationOtp({ email, type: "sign-in" }));
        status.textContent = "Periksa email untuk kode masuk. Kode verifikasi email berbeda dari kode masuk.";
      },
      loginOtp: async ({ email, code }) => {
        assertSuccess(await auth.signIn.emailOtp({ email, otp: code }));
        form.elements.namedItem("code").value = "";
        if (await applySession(email)) status.textContent = "Verifikasi masuk berhasil.";
      },
      sendCode: async ({ email }) => {
        form.elements.namedItem("code").value = "";
        assertSuccess(await auth.emailOtp.sendVerificationOtp({ email, type: "email-verification" }));
        status.textContent = "Periksa kotak masuk jika kode tersedia.";
      },
      verify: async ({ email, code }) => {
        assertSuccess(await auth.emailOtp.verifyEmail({ email, otp: code }));
        form.elements.namedItem("code").value = "";
        status.textContent = "Email terverifikasi. Silakan masuk jika sesi belum aktif.";
        if (await applySession(email)) status.textContent = "Email dan profil AUREKA terverifikasi.";
      },
      forgot: async ({ email }) => {
        assertSuccess(await auth.requestPasswordReset({ email, redirectTo: recoveryUrl }));
        status.textContent = "Jika akun tersedia, tautan pemulihan akan dikirim.";
      },
      reset: async ({ secret }) => {
        if (!resetToken) return;
        assertSuccess(await auth.resetPassword({ token: resetToken, newPassword: secret }));
        resetToken = null;
        password.autocomplete = "current-password";
        resetButton.hidden = true;
        clear();
        status.textContent = "Kata sandi diperbarui. Silakan masuk.";
      },
      refresh: async () => {
        if (await applySession()) status.textContent = "Sesi terverifikasi.";
      },
      logout: async () => {
        clear();
        assertSuccess(await auth.signOut());
        status.textContent = "Sesi diakhiri.";
      },
    };
    const run = async (action) => {
      if (busy || !active || !Object.hasOwn(actions, action)) return;
      const data = new FormData(form);
      const email = String(data.get("email")).trim();
      const code = String(data.get("code")).trim();
      const consumesPassword = ["login", "reset"].includes(action);
      const secret = consumesPassword ? password.value : "";
      if ((["login", "sendLoginCode", "loginOtp", "sendCode", "verify", "forgot"].includes(action)
          && (!email || !form.elements.namedItem("email").checkValidity()))
          || (consumesPassword && !secret)
          || (["verify", "loginOtp"].includes(action) && !/^\d{1,10}$/.test(code))) {
        status.textContent = "Lengkapi data yang diperlukan.";
        return;
      }
      if (consumesPassword) password.value = "";
      busy = true;
      for (const button of form.querySelectorAll("button")) button.disabled = true;
      try {
        await actions[action]({ email, secret, code });
      } catch {
        clear();
        status.textContent = action === "forgot"
          ? "Jika akun tersedia, tautan pemulihan akan dikirim."
          : "Permintaan belum berhasil. Periksa data atau coba lagi.";
      } finally {
        busy = false;
        for (const button of form.querySelectorAll("button")) button.disabled = false;
      }
    };
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      void run(resetToken ? "reset" : "login");
    });
    for (const button of form.querySelectorAll("[data-action]")) {
      button.addEventListener("click", () => void run(button.dataset.action));
    }
    this.stopRefresh = () => { active = false; clear(); };
    if (!resetToken && !resetError) void run("refresh");
  }

  disconnectedCallback() {
    this.stopRefresh?.();
    this.replaceChildren();
  }
}

customElements.define("aureka-managed-auth", ManagedAuthPanel);
