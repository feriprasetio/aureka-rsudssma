'use strict';
const form = document.querySelector('#login');
const email = document.querySelector('#email');
const password = document.querySelector('#password');
const togglePassword = document.querySelector('#toggle-password');
const logout = document.querySelector('#logout');
const verifyEmail = document.querySelector('#verify-email');
const register = document.querySelector('#register');
const notice = document.querySelector('#notice');
const retry = document.querySelector('#retry');
const registrationEntry = document.querySelector('#registration-entry');
const workspace = document.querySelector('#workspace');
const forgot = document.querySelector('#forgot');
const recovery = document.querySelector('#recovery');
const recoveryEmail = document.querySelector('#recovery-email');
const recoveryEmailField = document.querySelector('#recovery-email-field');
const newPasswordField = document.querySelector('#new-password-field');
const newPassword = document.querySelector('#new-password');
const confirmPassword = document.querySelector('#confirm-password');
const recoverySubmit = document.querySelector('#recovery-submit');
const recoveryBack = document.querySelector('#recovery-back');
const heading = document.querySelector('#heading');
const intro = document.querySelector('#auth-intro');
const identifierLabel = document.querySelector('#identifier-label');
let usernameAvailable = false;
let recoveryAvailable = false;
let recoveryMode = null;
let recoveryHash = null;
if (typeof location.hash === 'string' && location.hash) {
  const fragment = new URLSearchParams(location.hash.slice(1));
  const token = fragment.get('token_hash');
  if (fragment.get('type') === 'recovery' && token && /^[A-Za-z0-9_-]{32,128}$/.test(token)) recoveryHash = token;
  if (fragment.has('token_hash') || fragment.has('access_token') || fragment.has('refresh_token') || fragment.get('type') === 'recovery') {
    history.replaceState(null, '', location.pathname);
  }
}
const onWorkspace = location.pathname === '/staff-workspace';
let busy = false;
let restoring = false;
let provider = null;
let portalAvailable = false;
let registrationAvailable = false;
const call = (url, options = {}) => fetch(url, {
  ...options, credentials: 'same-origin', cache: 'no-store', redirect: 'error',
});
const syncControls = () => {
  const disabled = busy || restoring || !portalAvailable || onWorkspace || recoveryMode !== null;
  if (retry) retry.disabled = busy || restoring;
  if (forgot) { forgot.hidden = !recoveryAvailable; forgot.disabled = disabled; }
  if (registrationEntry) registrationEntry.hidden = !registrationAvailable;
  form.setAttribute?.('aria-busy', String(busy || restoring));
  email.disabled = disabled;
  password.disabled = disabled;
  if (togglePassword) togglePassword.disabled = disabled;
  form.querySelector('button[type="submit"]').disabled = disabled;
  verifyEmail.disabled = disabled;
  register.disabled = disabled || !registrationAvailable;
};
const view = (signedIn, message) => {
  form.hidden = signedIn || onWorkspace || recoveryMode !== null;
  if (retry) retry.hidden = signedIn || portalAvailable || restoring || onWorkspace;
  syncControls();
  logout.hidden = !signedIn;
  workspace.hidden = !signedIn || !onWorkspace;
  notice.textContent = message;
};
async function showSession(res) {
  const session = await res.json();
  if (session.admin_workspace === true && !onWorkspace) {
    location.replace('/staff-workspace');
    return;
  }
  if (onWorkspace && session.admin_workspace !== true) {
    view(false, 'Sesi tidak memiliki hak akses Super Admin.');
    location.replace('/staff-login');
    return;
  }
  view(true, 'Sesi staf terverifikasi.');
}
const failure = status => {
  if (status === 429) return 'Terlalu banyak percobaan. Tunggu sebentar, lalu coba lagi.';
  if (status === 400 || status === 401 || status === 403) {
    return 'Tidak dapat masuk. Periksa username/email dan kata sandi, atau hubungi pengelola akses staf.';
  }
  return 'Layanan masuk belum tersedia. Coba lagi nanti.';
};
async function restore() {
  if (busy || restoring) return;
  restoring = true;
  try {
    portalAvailable = false;
    registrationAvailable = false;
    recoveryAvailable = false;
    usernameAvailable = false;
    provider = null;
    view(false, 'Memeriksa ketersediaan layanan masuk…');
    const availability = await call('/staff-login/status');
    if (!availability.ok) {
      view(false, 'Aktivasi akses staf belum selesai. Hubungi pengelola akses staf.');
      return;
    }
    const status = await availability.json();
    if (status.available !== true || !['firebase', 'supabase'].includes(status.provider)) throw new Error('Invalid availability response');
    provider = status.provider;
    portalAvailable = true;
    registrationAvailable = status.registration === true;
    recoveryAvailable = provider === 'supabase' && status.recovery === true;
    usernameAvailable = provider === 'supabase' && status.username === true;
    email.type = usernameAvailable ? 'text' : 'email';
    email.placeholder = usernameAvailable ? 'Masukkan username atau email' : 'Masukkan email';
    if (identifierLabel) identifierLabel.textContent = usernameAvailable ? 'Username atau email' : 'Email';
    if (intro) intro.textContent = usernameAvailable ? 'Gunakan username atau email terdaftar.' : 'Gunakan email terdaftar.';
    if (recoveryHash && recoveryAvailable && !onWorkspace) {
      openRecovery('reset');
      return;
    }
    if (recoveryHash && !recoveryAvailable) recoveryHash = null;
    syncControls();
    const res = await call('/api/v1/firebase/staff-session');
    if (res.ok) {
      await showSession(res);
    } else if (onWorkspace && (res.status === 401 || res.status === 403)) {
      view(false, 'Sesi berakhir.');
      location.replace('/staff-login');
    } else {
      view(false, res.status === 401 ? 'Masuk dengan akun staf yang sudah diaktifkan.' : failure(res.status));
    }
  } catch {
    portalAvailable = false;
    view(false, 'Tidak dapat menghubungi layanan sesi. Periksa jaringan.');
  } finally {
    restoring = false;
    syncControls();
    if (retry) retry.hidden = portalAvailable || onWorkspace;
  }
}
togglePassword?.addEventListener('click', () => {
  if (busy || !portalAvailable || onWorkspace) return;
  const show = password.type === 'password';
  password.type = show ? 'text' : 'password';
  togglePassword.textContent = show ? 'Sembunyikan' : 'Lihat';
  togglePassword.setAttribute('aria-pressed', String(show));
  togglePassword.setAttribute('aria-label', show ? 'Sembunyikan kata sandi' : 'Tampilkan kata sandi');
});
async function submit(action) {
  if (recoveryMode) return;
  const registering = action === 'register';
  const verifying = action === 'verify-email';
  const emailOnly = verifying && provider === 'supabase';
  if (busy || restoring || !portalAvailable || onWorkspace || (registering && !registrationAvailable)) return;
  const identifier = email.value.trim();
  const validEmail = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(identifier);
  const validUsername = usernameAvailable && !registering && !verifying && /^[a-z0-9][a-z0-9._-]{2,29}$/i.test(identifier);
  if (!validEmail && !validUsername) {
    notice.textContent = usernameAvailable && !registering && !verifying ? 'Masukkan username atau email terdaftar.' : 'Masukkan alamat email terdaftar yang valid.';
    email.focus?.();
    return;
  }
  if (!emailOnly && !password.value) {
    notice.textContent = 'Masukkan kata sandi.';
    password.focus?.();
    return;
  }
  if (registering && password.value.length < 12) {
    notice.textContent = 'Gunakan kata sandi minimal 12 karakter.';
    return;
  }
  busy = true;
  syncControls();
  notice.textContent = registering ? 'Mendaftarkan akun…' : verifying ? 'Meminta email verifikasi…' : 'Memeriksa akun…';
  try {
    const pending = call(registering ? '/api/v1/firebase/register' : verifying ? '/api/v1/firebase/verify-email' : '/api/v1/firebase/password', {
      method: 'POST', headers: {'Content-Type': 'application/json'},
      body: JSON.stringify(emailOnly ? {email: email.value.trim()} : {email: email.value.trim(), password: password.value}),
    });
    password.value = '';
    const res = await pending;
    if (registering) {
      view(false, res.status === 202 ? 'Periksa email verifikasi. Akses staf menunggu persetujuan pengelola.' : 'Pendaftaran belum berhasil. Gunakan kata sandi minimal 12 karakter atau hubungi pengelola.');
    } else if (verifying) {
      view(false, res.status === 202 ? 'Jika email terdaftar, buka tautan verifikasi email pada kotak masuk, lalu masuk kembali.' : failure(res.status));
    } else if (res.ok) {
      await showSession(res);
    } else {
      view(false, failure(res.status));
    }
  } catch {
    view(false, 'Tidak dapat menghubungi layanan masuk. Periksa jaringan.');
  } finally {
    password.value = '';
    password.type = 'password';
    if (togglePassword) { togglePassword.textContent = 'Lihat'; togglePassword.setAttribute('aria-pressed', 'false'); togglePassword.setAttribute('aria-label', 'Tampilkan kata sandi'); }
    busy = false;
    syncControls();
  }
}
function openRecovery(mode) {
  if (!recovery || !recoveryAvailable || busy || onWorkspace) return;
  recoveryMode = mode;
  password.value = '';
  newPassword.value = '';
  confirmPassword.value = '';
  recoveryEmail.value = email.value.includes('@') ? email.value.trim() : '';
  const reset = mode === 'reset';
  recoveryEmailField.hidden = reset;
  recoveryEmail.required = !reset;
  recoveryEmail.disabled = reset;
  newPasswordField.hidden = !reset;
  newPassword.required = reset;
  confirmPassword.required = reset;
  newPassword.disabled = !reset;
  confirmPassword.disabled = !reset;
  recoverySubmit.textContent = reset ? 'Simpan kata sandi baru' : 'Kirim tautan pemulihan';
  heading.textContent = reset ? 'Atur kata sandi baru' : 'Lupa kata sandi?';
  intro.textContent = reset ? 'Buat kata sandi baru untuk akun AUREKA.' : 'Masukkan email terdaftar untuk menerima tautan pemulihan.';
  recovery.hidden = false;
  view(false, '');
}
function closeRecovery(message = '') {
  recoveryMode = null;
  recoveryHash = null;
  if (recovery) recovery.hidden = true;
  if (newPassword) newPassword.value = '';
  if (confirmPassword) confirmPassword.value = '';
  if (heading) heading.textContent = 'Masuk ke AUREKA';
  if (intro) intro.textContent = usernameAvailable ? 'Gunakan username atau email terdaftar.' : 'Gunakan email terdaftar.';
  view(false, message);
}
forgot?.addEventListener('click', () => openRecovery('request'));
recoveryBack?.addEventListener('click', () => { if (!busy) closeRecovery(); });
recovery?.addEventListener('submit', async event => {
  event.preventDefault();
  if (busy || !recoveryAvailable || !recoveryMode) return;
  const reset = recoveryMode === 'reset';
  if (reset && (!recoveryHash || newPassword.value.length < 12 || newPassword.value.length > 128 || newPassword.value !== confirmPassword.value)) {
    notice.textContent = 'Gunakan 12–128 karakter dan pastikan konfirmasi cocok.';
    return;
  }
  if (!reset && (!recoveryEmail.value.trim() || !recoveryEmail.checkValidity())) {
    notice.textContent = 'Masukkan alamat email terdaftar yang valid.';
    return;
  }
  busy = true;
  recoverySubmit.disabled = true;
  recoveryBack.disabled = true;
  notice.textContent = reset ? 'Memperbarui kata sandi…' : 'Mengirim permintaan pemulihan…';
  try {
    const body = reset ? {token_hash:recoveryHash,password:newPassword.value} : {email:recoveryEmail.value.trim()};
    const res = await call(reset ? '/api/v1/supabase/reset' : '/api/v1/supabase/recover', {method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body)});
    if (reset && res.status === 200) closeRecovery('Kata sandi diperbarui. Silakan masuk.');
    else if (!reset && res.status === 202) notice.textContent = 'Jika email terdaftar, tautan pemulihan akan dikirim. Periksa juga folder Spam.';
    else if (reset) closeRecovery('Tautan tidak dapat digunakan. Minta tautan pemulihan baru.');
    else notice.textContent = failure(res.status);
  } catch {
    if (reset) closeRecovery('Pemulihan belum dapat dipastikan. Coba masuk atau minta tautan baru.');
    else notice.textContent = 'Tidak dapat menghubungi layanan pemulihan.';
  } finally {
    newPassword.value = '';
    confirmPassword.value = '';
    busy = false;
    recoverySubmit.disabled = false;
    recoveryBack.disabled = false;
    syncControls();
  }
});
form.addEventListener('submit', event => {
  event.preventDefault();
  return submit(event.submitter?.id === 'register' ? 'register' : 'login');
});
verifyEmail.addEventListener('click', () => submit('verify-email'));
retry?.addEventListener('click', () => restore());
logout.addEventListener('click', async () => {
  if (busy) return;
  busy = true;
  logout.disabled = true;
  try {
    const res = await call('/api/v1/firebase/staff-logout', {method: 'POST'});
    if (res.ok && onWorkspace) {
      view(false, 'Sesi berakhir. Kamu sudah keluar.');
      location.replace('/staff-login');
      return;
    }
    view(!res.ok, res.ok ? 'Sesi berakhir. Kamu sudah keluar.' : 'Sesi belum berhasil ditutup. Coba keluar lagi.');
  } catch {
    view(true, 'Sesi belum berhasil ditutup. Periksa jaringan dan coba lagi.');
  } finally {
    logout.disabled = false;
    busy = false;
  }
});
addEventListener('pageshow', event => {
  if (event?.persisted) password.value = '';
  void restore();
});
