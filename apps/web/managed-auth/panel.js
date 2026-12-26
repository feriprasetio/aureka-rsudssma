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
let renewing = false;
let generation = 0;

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
  generation++;
  signingOut = true;
  try {
    assertSuccess(await auth().signOut());
  } finally {
    signingOut = false;
  }
}
// Renewal is independent of the login panel, which unmounts on navigation.
// All renewed sessions pass the same verified provider and Worker gates.
async function renewApplicationSession() {
  if (!restoreAllowed || signingOut || renewing) return;
  renewing = true;
  const version = generation;
  const current = () => restoreAllowed && !signingOut && version === generation;
  try {
    const client = auth();
    let headerToken;
    const provider = assertSuccess(await client.getSession({
      fetchOptions: {onSuccess: ctx => {
        const value = ctx.response?.headers?.get("set-auth-jwt");
        if (isJwt(value)) headerToken = value;
      }},
    }));
    if (!current() || provider?.user?.emailVerified !== true) return;
    let token = [headerToken, provider.access_token, provider.token, provider.session?.access_token, provider.session?.token].find(isJwt);
    if (!token && typeof client.getJWTToken === "function") {
      try { const value = await client.getJWTToken(); if (isJwt(value)) token = value; } catch {}
    }
    if (!current()) return;
    if (!token) token = assertSuccess(await client.token())?.token;
    if (!current() || !isJwt(token)) return;
    const response = await fetch(apiBase + "/api/v1/managed/session", {
      method:"POST", mode:requestMode, credentials:"omit", cache:"no-store", redirect:"error",
      headers:{Authorization:`Bearer ${token}`}, signal:AbortSignal.timeout(20000),
    });
    if (!response.ok) return;
    const application = await response.json();
    if (!validApplication(application)) return;
    if (!current()) {
      await fetch(apiBase + "/api/v1/managed/logout", {
        method:"POST", mode:requestMode, credentials:"omit", cache:"no-store", redirect:"error",
        headers:{Authorization:`Bearer ${application.access_token}`}, signal:AbortSignal.timeout(10000),
      });
      return;
    }
    window.dispatchEvent(new CustomEvent("aureka-managed-session", {detail:JSON.stringify(application)}));
  } catch {
    // The existing opaque session still expires on its original schedule.
  } finally { renewing = false; }
}
function validApplication(application) {
  return typeof application?.access_token === "string" && /^[0-9a-f]{64}$/.test(application.access_token)
    && Number.isInteger(application.expires_in) && application.expires_in >= 1 && application.expires_in <= 300
    && application.session?.must_change_password === false;
}
if (allowedRelease) {
  window.addEventListener("aureka-managed-signout", () => {
    void providerLogout().catch(() => {});
  });
  window.addEventListener("aureka-managed-renew", () => {
    void renewApplicationSession();
  });
}

class ManagedAuthPanel extends HTMLElement {
  connectedCallback() {
    if (!allowedRelease || window.top !== window.self || this.querySelector("form")) return;
    const client = auth();
    this.innerHTML = `
      <form data-email-auth aria-busy="false">
        <h2 data-mode-title>Masuk ke AUREKA</h2>
        <p data-mode-description>Gunakan username atau email terdaftar.</p>
        <input type="hidden" name="method" value="password">
        <label data-field="name" hidden>Nama lengkap<input name="name" autocomplete="name" maxlength="120" placeholder="Nama sesuai identitas pegawai"></label>
        <label data-field="room" hidden>Ruangan / unit<select name="room" id="signupRoom" disabled><option value="">Pilih unit kerja</option></select></label>
        <p data-room-status role="status" hidden></p>
        <button type="button" data-action="reload-rooms" hidden>Coba muat ulang unit</button>
        <label data-field="username" hidden>Username<input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="30" placeholder="contoh: pic.isolasi"><small>Huruf kecil, angka, titik, garis bawah, atau strip.</small></label>
        <label data-field="email"><span data-identifier-label>Username atau email</span><input type="text" name="email" autocomplete="username" autocapitalize="none" spellcheck="false" required maxlength="254" placeholder="Masukkan username atau email"></label>
        <div data-field="password" class="managed-password-field"><div class="managed-field-heading"><label for="managed-password">Kata sandi</label><button type="button" data-action="forgot" class="managed-text-button">Lupa kata sandi?</button></div><div class="managed-password-row"><input id="managed-password" type="password" name="password" autocomplete="current-password" maxlength="128" placeholder="Masukkan kata sandi"><button type="button" data-action="toggle-password" aria-pressed="false">Lihat</button></div><small data-password-hint hidden>Gunakan 12–128 karakter. Jangan gunakan kata sandi akun lain.</small></div>
        <label data-field="otp" hidden>Kode aktivasi / pemulihan<input name="otp" inputmode="numeric" autocomplete="one-time-code" maxlength="12"></label>
        <button type="button" data-action="send-otp" hidden>Kirim kode</button>
        <button type="submit">Masuk</button>
        <div class="managed-switch"><button type="button" data-action="signup" class="managed-text-button">Daftar akun unit</button><button type="button" data-action="back" class="managed-text-button" hidden>Masuk di sini</button></div>
      </form>
      <form data-google-auth>
        <button type="submit">Login with Google</button>
        <button type="button" data-action="complete" hidden>Lengkapi pengajuan akun unit</button>
        <button type="button" data-action="logout" hidden>Ganti akun / keluar</button>
      </form>
      <p class="managed-auth-hint">Masuk dengan email dan kata sandi tanpa kode OTP setiap kali masuk. Username dapat digunakan setelah disetujui dan diaktifkan Super Admin. Verifikasi email hanya saat aktivasi; kode pemulihan hanya jika lupa kata sandi.</p>
      <p class="managed-auth-hint">Akun baru belum memiliki akses operasional sampai Super Admin AUREKA menyetujui akun, peran dan unit kerja.</p>
      <p role="status" aria-live="polite" data-auth-status></p>
      <p data-session hidden></p>`;
    const form = this.querySelector("[data-google-auth]");
    const emailForm = this.querySelector("[data-email-auth]");
    const emailInput = emailForm.querySelector('[name="email"]');
    const method = emailForm.querySelector('[name="method"]');
    const password = emailForm.querySelector('[name="password"]');
    const otp = emailForm.querySelector('[name="otp"]');
    const nameInput = emailForm.querySelector('[name="name"]');
    const usernameInput = emailForm.querySelector('[name="username"]');
    const roomInput = emailForm.querySelector('[name="room"]');
    const sendOtp = emailForm.querySelector('[data-action="send-otp"]');
    const emailSubmit = emailForm.querySelector('[type="submit"]');
    const registrationEnabled = typeof AUREKA_MANAGED_REGISTRATION_ENABLED !== "undefined" && AUREKA_MANAGED_REGISTRATION_ENABLED === "1";
    const signupButton = emailForm.querySelector('[data-action="signup"]');
    const backButton = emailForm.querySelector('[data-action="back"]');
    const forgot = emailForm.querySelector('[data-action="forgot"]');
    const toggle = emailForm.querySelector('[data-action="toggle-password"]');
    const reloadRooms = emailForm.querySelector('[data-action="reload-rooms"]');
    const roomStatus = emailForm.querySelector("[data-room-status]");
    const complete = form.querySelector('[data-action="complete"]');
    let rooms = [];
    let loadingRooms = false;
    let draft;
    let verifiedToken;
    const resetVisibility = () => {
      password.type = "password"; toggle.textContent = "Lihat"; toggle.setAttribute("aria-pressed","false");
    };
    const loadRooms = async () => {
      if (!registrationEnabled) return;
      if (loadingRooms) return;
      loadingRooms = true; roomInput.disabled = true; reloadRooms.hidden = true;
      roomStatus.hidden = false; roomStatus.textContent = "Memuat daftar unit…";
      try {
        const response = await fetch(apiBase + "/api/v1/managed/rooms", {method:"GET",mode:requestMode,credentials:"omit",cache:"no-store",redirect:"error",signal:AbortSignal.timeout(15000)});
        if (!response.ok) throw new Error("Rooms unavailable");
        const result = await response.json();
        if (!Array.isArray(result.rooms) || !result.rooms.length || result.rooms.length > 1000
          || result.rooms.some(r => typeof r.id !== "string" || !/^[1-9][0-9]{0,15}$/.test(r.id) || typeof r.name !== "string" || !r.name.trim() || r.name.length > 240)
          || new Set(result.rooms.map(r=>r.id)).size !== result.rooms.length) throw new Error("Invalid rooms");
        rooms = result.rooms;
        const prior = roomInput.value;
        roomInput.replaceChildren(new Option("Pilih unit kerja",""),...rooms.map(r=>new Option(r.name,r.id)));
        roomInput.value = rooms.some(r=>r.id===prior) ? prior : "";
        roomStatus.hidden = true;
      } catch {
        rooms = []; roomInput.replaceChildren(new Option("Pilih unit kerja","")); roomInput.value="";
        roomStatus.textContent = "Daftar unit belum dapat dimuat.";
        reloadRooms.hidden = false;
      } finally { loadingRooms = false; roomInput.disabled = !rooms.length || busy; }
    };
    const renderMethod = () => {
      const mode = method.value;
      const registering = mode === "signup" || mode === "complete";
      emailForm.querySelector('[data-field="name"]').hidden = mode !== "signup";
      emailForm.querySelector('[data-field="room"]').hidden = !registering;
      emailForm.querySelector('[data-field="username"]').hidden = !registering;
      emailForm.querySelector('[data-field="email"]').hidden = mode === "complete";
      emailForm.querySelector('[data-field="password"]').hidden = !["password","signup","reset"].includes(mode);
      emailForm.querySelector('[data-field="otp"]').hidden = !["verify","reset"].includes(mode);
      emailInput.required = mode !== "complete";
      emailInput.type = mode === "password" ? "text" : "email";
      emailInput.autocomplete = mode === "password" ? "username" : "email";
      emailInput.placeholder = mode === "password" ? "Masukkan username atau email" : "nama@email.com";
      emailForm.querySelector("[data-identifier-label]").textContent = mode === "password" ? "Username atau email" : "Email aktif";
      nameInput.required = mode === "signup";
      roomInput.required = usernameInput.required = registering;
      roomInput.disabled = !rooms.length || busy;
      password.required = ["password","signup","reset"].includes(mode);
      password.autocomplete = mode === "password" ? "current-password" : "new-password";
      password.minLength = mode === "password" ? 1 : 12;
      password.placeholder = mode === "password" ? "Masukkan kata sandi" : "Minimal 12 karakter";
      emailForm.querySelector("[data-password-hint]").hidden = mode === "password" || !password.required;
      otp.required = ["verify","reset"].includes(mode);
      sendOtp.hidden = !otp.required;
      forgot.hidden = mode !== "password";
      signupButton.hidden = !registrationEnabled || mode !== "password";
      backButton.hidden = mode === "password";
      emailForm.querySelector("[data-mode-title]").textContent = ({password:"Masuk ke AUREKA",signup:"Daftar akun unit",complete:"Lengkapi pengajuan akun",verify:"Aktivasi email",reset:"Lupa kata sandi"})[mode] || "Masuk ke AUREKA";
      emailForm.querySelector("[data-mode-description]").textContent = registering ? "Akun dapat digunakan setelah verifikasi email dan persetujuan Super Admin." : mode === "password" ? "Gunakan username atau email terdaftar." : "Ikuti petunjuk aktivasi atau pemulihan akun.";
      emailSubmit.textContent = ({password:"Masuk",signup:"Daftar akun unit",complete:"Ajukan akun unit",verify:"Aktivasi email",reset:"Simpan kata sandi"})[mode] || "Masuk";
      if (registering && !rooms.length) void loadRooms();
      else if (!registering) { roomStatus.hidden = true; reloadRooms.hidden = true; }
    };
    const switchMode = mode => { if (!registrationEnabled && ["signup","complete"].includes(mode)) return; method.value=mode; password.value=""; otp.value=""; resetVisibility(); renderMethod(); };
    method.addEventListener("change", () => switchMode(method.value));
    signupButton.addEventListener("click",()=>switchMode("signup"));
    forgot.addEventListener("click",()=>switchMode("reset"));
    backButton.addEventListener("click",()=>{ if(hasProvider){emailForm.hidden=true;method.value="password";renderMethod();}else switchMode("password"); });
    toggle.addEventListener("click",()=>{const show=password.type!=="text";password.type=show?"text":"password";toggle.textContent=show?"Sembunyikan":"Lihat";toggle.setAttribute("aria-pressed",String(show));});
    reloadRooms.addEventListener("click",()=>void loadRooms());
    usernameInput.addEventListener("input",()=>{usernameInput.value=usernameInput.value.toLowerCase().replace(/\\s+/g,".");});
    const login = form.querySelector('[type="submit"]');
    const logout = form.querySelector('[data-action="logout"]');
    const status = this.querySelector("[data-auth-status]");
    let busy = false;
    let active = true;
    let hasProvider = false;
    let phase = "provider";
    renderMethod();
    const submitApplication = async token => {
      const response = await fetch(apiBase + "/api/v1/managed/registration", {
        method:"POST",mode:requestMode,credentials:"omit",cache:"no-store",redirect:"error",
        headers:{Authorization:`Bearer ${token}`,"Content-Type":"application/json"},
        body:JSON.stringify(draft),signal:AbortSignal.timeout(15000),
      });
      if (!response.ok || (await response.json()).submitted !== true) throw new Error("Registration request not saved");
      draft = undefined;
      complete.hidden=true;
      emailForm.hidden=true;
      status.textContent="Akun berhasil diajukan. Menunggu aktivasi Super Admin. Setelah disetujui, masuk dengan email dan kata sandi.";
    };
    const showProvider = present => {
      hasProvider = present;
      logout.hidden = !present;
      login.textContent = present ? "Lanjutkan ke AUREKA" : "Login with Google";
      emailForm.hidden = present;
      complete.hidden = true;
      if (!present) { verifiedToken=undefined; switchMode("password"); }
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
      verifiedToken=token;
      if (draft) {
        phase="registration";
        try { await submitApplication(token); } catch { complete.hidden=!registrationEnabled; status.textContent="Identitas telah terverifikasi, tetapi pengajuan unit belum tersimpan. Lengkapi pengajuan dan coba kembali."; }
        return;
      }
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
          complete.hidden=!registrationEnabled;
          status.textContent = !registrationEnabled ? "Akun belum memiliki akses AUREKA atau sesi tidak valid. Akses memerlukan persetujuan Super Admin." : "Akun belum memiliki akses AUREKA atau sesi tidak valid. Jika akun baru, lengkapi pengajuan dan tunggu persetujuan Super Admin; jika sudah disetujui, coba lanjutkan kembali.";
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
      if (!validApplication(application)) {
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
      const controls=[login,logout,emailSubmit,sendOtp,method,emailInput,password,otp,nameInput,usernameInput,roomInput,signupButton,backButton,forgot,toggle,reloadRooms,complete];
      controls.forEach(el=>el.disabled=true);
      emailForm.setAttribute("aria-busy","true");
      try {
        if (action === "email" || action === "send-otp") {
          restoreAllowed = true;
          phase = "email";
          let email = emailInput.value.trim();
          const mode = method.value;
          if (mode !== "complete" && (!emailInput.checkValidity() || !email)) {
            status.textContent = mode === "password" ? "Masukkan username atau email yang valid." : "Masukkan alamat email yang valid.";
            return;
          }
          if (action === "send-otp") {
            if (mode === "reset") assertSuccess(await client.forgetPassword.emailOtp({email}));
            else if (mode === "verify") assertSuccess(await client.emailOtp.sendVerificationOtp({email,type:"email-verification"}));
            else return;
            status.textContent = "Jika email dapat menerima kode, periksa kotak masuk dan folder spam.";
            return;
          }
          if (mode === "signup" || mode === "complete") {
            if (!registrationEnabled) return;
            const username=usernameInput.value.trim().toLowerCase();
            if (!/^[a-z0-9][a-z0-9._-]{2,29}$/.test(username) || !rooms.some(r=>r.id===roomInput.value)) {
              status.textContent="Pilih unit aktif dan username 3–30 karakter yang valid."; return;
            }
            draft={username,room_id:roomInput.value};
            if (mode === "complete") {
              if(!isJwt(verifiedToken)) {status.textContent="Sesi verifikasi berakhir. Masuk kembali.";return;}
              phase="registration"; await submitApplication(verifiedToken);return;
            }
            if (!nameInput.value.trim() || password.value.length < 12 || password.value.length > 128) {
              draft=undefined; status.textContent="Nama lengkap dan kata sandi 12–128 karakter wajib diisi.";return;
            }
          }
          const secret = password.value;
          const code = otp.value.trim();
          password.value = "";
          otp.value = "";
          resetVisibility();
          let signInHeader;
          const fetchOptions = {onSuccess: ctx => {
            const value = ctx.response?.headers?.get("set-auth-jwt");
            if (isJwt(value)) signInHeader = value;
          }};
          let result;
          if (mode === "password") {
            if (!email.includes("@")) {
              const username=email.toLowerCase();
              if (!/^[a-z0-9][a-z0-9._-]{2,29}$/.test(username) || !secret || secret.length>128) {
                status.textContent="Username atau kata sandi tidak valid."; return;
              }
              phase="alias";
              const alias=await fetch(apiBase+"/api/v1/managed/username-login",{
                method:"POST",mode:requestMode,credentials:"omit",cache:"no-store",redirect:"error",
                headers:{"Content-Type":"application/json"},body:JSON.stringify({username,password:secret}),
                signal:AbortSignal.timeout(25000),
              });
              if (!alias.ok) {
                status.textContent=alias.status===429 ? "Terlalu banyak percobaan. Coba kembali nanti." :
                  alias.status===401 ? "Username atau kata sandi tidak valid." :
                  "Login username belum tersedia. Gunakan email terdaftar.";
                return;
              }
              const identity=await alias.json();
              if(typeof identity.email!=="string" || identity.email.length>254 || !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(identity.email)) throw new Error("Invalid alias result");
              email=identity.email;
            } else if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email)) {
              status.textContent="Masukkan alamat email yang valid.";return;
            }
            phase="email";
            result = await client.signIn.email({email,password:secret,fetchOptions});
            if (result.error?.code === "EMAIL_NOT_VERIFIED") {
              switchMode("verify");
              status.textContent = "Email belum diaktivasi. Kirim kode verifikasi sekali; login selanjutnya cukup dengan kata sandi.";
              return;
            }
          } else if (mode === "signup") {
            assertSuccess(await client.signUp.email({email,password:secret,name:nameInput.value.trim(),callbackURL}));
            switchMode("verify");
            status.textContent = "Akun identitas dibuat. Aktifkan email sekali untuk mengirim pengajuan unit; Super Admin akan memeriksa dan mengaktifkan akun.";
            return;
          } else if (mode === "verify") {
            result = await client.emailOtp.verifyEmail({email,otp:code,fetchOptions});
          } else if (mode === "reset") {
            assertSuccess(await client.emailOtp.resetPassword({email,otp:code,password:secret}));
            switchMode("password");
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
          draft=undefined; verifiedToken=undefined;
          if (!active) return;
          showProvider(false);
          status.textContent = "Pilih metode masuk untuk melanjutkan.";
        } else {
          await refresh();
        }
      } catch {
        if (active) {
          const errors = {
            alias: "Login username belum dapat diselesaikan. Gunakan email terdaftar atau coba kembali.",
            registration: "Pengajuan akun unit belum tersimpan. Coba lagi; tidak ada hak akses yang diberikan.",
            email: "Autentikasi belum berhasil. Periksa email dan kata sandi, atau kode khusus aktivasi/pemulihan jika digunakan.",
            provider: "Sesi Neon tidak dapat diperiksa. Coba masuk kembali.",
            redirect: "Google tidak dapat dibuka. Coba kembali.",
            token: "Akun Neon terhubung, tetapi token Neon tidak dapat diperoleh. Coba lanjutkan atau ganti akun.",
            exchange: "Koneksi ke server AUREKA gagal atau melewati batas waktu. Coba lanjutkan kembali.",
            response: "Respons sesi AUREKA tidak valid. Hubungi pengelola AUREKA.",
            logout: "Sesi Neon belum berhasil diakhiri. Coba ganti akun kembali."
          };
          status.textContent = errors[phase] || "Autentikasi belum berhasil. Coba kembali.";
        }
      } finally {
        busy = false;
        controls.forEach(el=>el.disabled=false);
        roomInput.disabled=loadingRooms||!rooms.length;
        emailForm.setAttribute("aria-busy","false");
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
    complete.addEventListener("click",()=>{emailForm.hidden=false;switchMode("complete");});
    this.stopRefresh = () => { active = false; };
    void run("refresh");
  }

  disconnectedCallback() {
    this.stopRefresh?.();
    this.replaceChildren();
  }
}

customElements.define("aureka-managed-auth", ManagedAuthPanel);
