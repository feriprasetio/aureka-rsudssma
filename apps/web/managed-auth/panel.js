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
      <form data-email-auth>
        <label>Alamat email<input type="email" name="email" autocomplete="email" required maxlength="254"></label>
        <label>Metode masuk
          <select name="method">
            <option value="password">Email dan kata sandi</option>
            <option value="otp">Kode OTP email</option>
            <option value="signup">Daftar akun baru</option>
            <option value="verify">Verifikasi email</option>
            <option value="reset">Atur ulang / buat kata sandi</option>
          </select>
        </label>
        <label data-field="name" hidden>Nama lengkap<input name="name" autocomplete="name" maxlength="120"></label>
        <label data-field="password">Kata sandi<input type="password" name="password" autocomplete="current-password" maxlength="128"></label>
        <label data-field="otp" hidden>Kode OTP<input name="otp" inputmode="numeric" autocomplete="one-time-code" maxlength="12"></label>
        <button type="button" data-action="send-otp" hidden>Kirim kode OTP</button>
        <button type="submit">Masuk</button>
      </form>
      <form data-google-auth>
        <button type="submit">Login with Google</button>
        <button type="button" data-action="logout" hidden>Ganti akun / keluar</button>
      </form>
      <p>Hak akses operasional ditentukan oleh Super Admin AUREKA.</p>
      <p role="status" aria-live="polite"></p>
      <p data-session hidden></p>`;
    const form = this.querySelector("[data-google-auth]");
    const emailForm = this.querySelector("[data-email-auth]");
    const emailInput = emailForm.querySelector('[name="email"]');
    const method = emailForm.querySelector('[name="method"]');
    const password = emailForm.querySelector('[name="password"]');
    const otp = emailForm.querySelector('[name="otp"]');
    const nameInput = emailForm.querySelector('[name="name"]');
    const sendOtp = emailForm.querySelector('[data-action="send-otp"]');
    const emailSubmit = emailForm.querySelector('[type="submit"]');
    const renderMethod = () => {
      const mode = method.value;
      emailForm.querySelector('[data-field="name"]').hidden = mode !== "signup";
      emailForm.querySelector('[data-field="password"]').hidden = !["password","signup","reset"].includes(mode);
      emailForm.querySelector('[data-field="otp"]').hidden = !["otp","verify","reset"].includes(mode);
      nameInput.required = mode === "signup";
      password.required = ["password","signup","reset"].includes(mode);
      password.autocomplete = mode === "password" ? "current-password" : "new-password";
      password.minLength = mode === "password" ? 1 : 8;
      otp.required = ["otp","verify","reset"].includes(mode);
      sendOtp.hidden = !otp.required;
      emailSubmit.textContent = ({password:"Masuk",otp:"Masuk dengan OTP",signup:"Daftar",verify:"Verifikasi email",reset:"Simpan kata sandi"})[mode];
    };
    method.addEventListener("change", () => { password.value = ""; otp.value = ""; renderMethod(); });
    renderMethod();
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
      emailForm.hidden = present;
    };
    const refresh = async (initial, initialHeader) => {
      if (!restoreAllowed || signingOut) return;
      phase = "provider";
      status.textContent = "Memeriksa sesi Neon…";
      // Capture the documented JWT header on the same request that checks the
      // authenticated provider session. Keep it local to this refresh only.
      let headerToken = initialHeader;
      const hasInitialJwt = initial?.user?.emailVerified === true &&
        [initialHeader, initial.token, initial.access_token, initial.session?.token, initial.session?.access_token].some(isJwt);
      const provider = hasInitialJwt ? initial : assertSuccess(await client.getSession({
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
        status.textContent = "Alamat email belum terverifikasi.";
        return;
      }
      phase = "token";
      status.textContent = "Memvalidasi identitas Neon…";
      // Neon SDK documents a JWT in getSession().data.session.token.
      // Older SDK responses can expose an opaque session token instead.
      // Only forward JWT-shaped values; the Worker verifies all claims and signatures.
      let token = [headerToken, provider.access_token, provider.token, provider.session?.access_token, provider.session?.token].find(isJwt);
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
        status.textContent = "Akun Neon terhubung, tetapi server AUREKA belum menerbitkan sesi (HTTP " + response.status + "). Tekan Lanjutkan ke AUREKA untuk mencoba kembali.";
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
      login.disabled = logout.disabled = emailSubmit.disabled = sendOtp.disabled = method.disabled = true;
      try {
        if (action === "email" || action === "send-otp") {
          restoreAllowed = true;
          phase = "email";
          const email = emailInput.value.trim();
          const mode = method.value;
          if (!emailInput.checkValidity() || !email) {
            status.textContent = "Masukkan alamat email yang valid.";
            return;
          }
          if (action === "send-otp") {
            if (mode === "reset") assertSuccess(await client.forgetPassword.emailOtp({email}));
            else if (mode === "otp" || mode === "verify") assertSuccess(await client.emailOtp.sendVerificationOtp({email,type:mode === "verify" ? "email-verification" : "sign-in"}));
            else return;
            status.textContent = "Jika email dapat menerima kode, periksa kotak masuk dan folder spam.";
            return;
          }
          const secret = password.value;
          const code = otp.value.trim();
          password.value = "";
          otp.value = "";
          let signInHeader;
          const fetchOptions = {onSuccess: ctx => {
            const value = ctx.response?.headers?.get("set-auth-jwt");
            if (isJwt(value)) signInHeader = value;
          }};
          let result;
          if (mode === "password") {
            result = await client.signIn.email({email,password:secret,fetchOptions});
            if (result.error?.code === "EMAIL_NOT_VERIFIED") {
              method.value = "verify"; renderMethod();
              status.textContent = "Email belum terverifikasi. Kirim kode OTP untuk verifikasi.";
              return;
            }
          } else if (mode === "otp") {
            result = await client.signIn.emailOtp({email,otp:code,fetchOptions});
          } else if (mode === "signup") {
            assertSuccess(await client.signUp.email({email,password:secret,name:nameInput.value.trim(),callbackURL}));
            method.value = "verify"; renderMethod();
            status.textContent = "Periksa email untuk kode verifikasi. Setelah verifikasi, akses operasional tetap memerlukan persetujuan Super Admin.";
            return;
          } else if (mode === "verify") {
            result = await client.emailOtp.verifyEmail({email,otp:code,fetchOptions});
          } else if (mode === "reset") {
            assertSuccess(await client.emailOtp.resetPassword({email,otp:code,password:secret}));
            method.value = "password"; renderMethod();
            status.textContent = "Kata sandi diperbarui. Silakan masuk.";
            return;
          } else return;
          const identity = assertSuccess(result);
          await refresh(identity, signInHeader);
        } else if (action === "login") {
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
          status.textContent = "Pilih metode masuk untuk melanjutkan.";
        } else {
          await refresh();
        }
      } catch {
        if (active) {
          const errors = {
            email: "Autentikasi email belum berhasil. Periksa email, kata sandi atau kode OTP, lalu coba kembali.",
            provider: "Sesi Neon tidak dapat diperiksa. Coba masuk kembali.",
            redirect: "Google tidak dapat dibuka. Coba kembali.",
            token: "Akun Neon terhubung, tetapi token Neon tidak dapat diperoleh. Coba lanjutkan atau ganti akun.",
            exchange: "Koneksi ke server AUREKA gagal atau melewati batas waktu. Coba lanjutkan kembali.",
            response: "Respons sesi AUREKA tidak valid. Hubungi pengelola AUREKA.",
            logout: "Sesi Google belum berhasil diakhiri. Coba ganti akun kembali."
          };
          status.textContent = errors[phase] || "Autentikasi belum berhasil. Coba kembali.";
        }
      } finally {
        busy = false;
        login.disabled = logout.disabled = emailSubmit.disabled = sendOtp.disabled = method.disabled = false;
      }
    };
    emailForm.addEventListener("submit", event => {
      event.preventDefault();
      void run("email");
    });
    sendOtp.addEventListener("click", () => void run("send-otp"));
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
