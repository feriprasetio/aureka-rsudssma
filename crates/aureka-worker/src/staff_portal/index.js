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
  const disabled = busy || restoring || !portalAvailable || onWorkspace;
  if (retry) retry.disabled = busy || restoring;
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
  form.hidden = signedIn || onWorkspace;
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
    return 'Tidak dapat masuk. Periksa email dan kata sandi, atau hubungi pengelola akses staf.';
  }
  return 'Layanan masuk belum tersedia. Coba lagi nanti.';
};
async function restore() {
  if (busy || restoring) return;
  restoring = true;
  try {
    portalAvailable = false;
    registrationAvailable = false;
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
});
async function submit(action) {
  const registering = action === 'register';
  const verifying = action === 'verify-email';
  const emailOnly = verifying && provider === 'supabase';
  if (busy || restoring || !portalAvailable || onWorkspace || (registering && !registrationAvailable)) return;
  if (!email.value.trim() || (email.checkValidity && !email.checkValidity())) {
    notice.textContent = 'Masukkan alamat email terdaftar yang valid.';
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
    if (togglePassword) { togglePassword.textContent = 'Lihat'; togglePassword.setAttribute('aria-pressed', 'false'); }
    busy = false;
    syncControls();
  }
}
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
