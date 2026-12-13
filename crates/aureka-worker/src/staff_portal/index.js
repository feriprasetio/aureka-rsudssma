'use strict';
const form = document.querySelector('#login');
const email = document.querySelector('#email');
const password = document.querySelector('#password');
const logout = document.querySelector('#logout');
const verifyEmail = document.querySelector('#verify-email');
const register = document.querySelector('#register');
const notice = document.querySelector('#notice');
let busy = false;
let portalAvailable = false;
let registrationAvailable = false;
const call = (url, options = {}) => fetch(url, {
  ...options, credentials: 'same-origin', cache: 'no-store', redirect: 'error',
});
const view = (signedIn, message) => {
  form.hidden = signedIn || !portalAvailable;
  logout.hidden = !signedIn;
  notice.textContent = message;
};
const failure = status => {
  if (status === 429) return 'Terlalu banyak percobaan. Tunggu sebentar, lalu coba lagi.';
  if (status === 400 || status === 401 || status === 403) {
    return 'Tidak dapat masuk. Periksa email dan kata sandi, atau hubungi pengelola akses staf.';
  }
  return 'Layanan masuk belum tersedia. Coba lagi nanti.';
};
async function restore() {
  try {
    portalAvailable = false;
    registrationAvailable = false;
    register.hidden = true;
    form.hidden = true;
    const availability = await call('/staff-login/status');
    portalAvailable = availability.ok;
    if (!portalAvailable) {
      view(false, 'Aktivasi akses staf belum selesai. Hubungi pengelola akses staf.');
      return;
    }
    const status = await availability.json();
    registrationAvailable = status.registration === true;
    register.hidden = !registrationAvailable;
    const res = await call('/api/v1/firebase/staff-session');
    view(res.ok, res.ok ? 'Sesi staf terverifikasi.' : (res.status === 401 ? 'Masuk dengan akun staf yang sudah diaktifkan.' : failure(res.status)));
  } catch {
    portalAvailable = false;
    view(false, 'Tidak dapat menghubungi layanan sesi. Periksa jaringan.');
  }
}
form.addEventListener('submit', async event => {
  event.preventDefault();
  const registering = event.submitter?.id === 'register';
  if (busy || !portalAvailable || (registering && !registrationAvailable)) return;
  busy = true;
  const button = form.querySelector('button');
  const verifying = event.submitter?.id === 'verify-email';
  button.disabled = true;
  verifyEmail.disabled = true;
  register.disabled = true;
  notice.textContent = registering ? 'Mendaftarkan akun…' : verifying ? 'Meminta email verifikasi…' : 'Memeriksa akun…';
  try {
    const pending = call(registering ? '/api/v1/firebase/register' : verifying ? '/api/v1/firebase/verify-email' : '/api/v1/firebase/password', {
      method: 'POST', headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({email: email.value, password: password.value}),
    });
    password.value = '';
    const res = await pending;
    if (registering) {
      view(false, res.status === 202 ? 'Periksa email verifikasi. Akses staf menunggu persetujuan pengelola.' : 'Pendaftaran belum berhasil. Gunakan kata sandi minimal 12 karakter atau hubungi pengelola.');
    } else if (verifying) {
      view(false, res.status === 202 ? 'Buka tautan verifikasi dari Firebase, lalu masuk kembali.' : failure(res.status));
    } else {
      view(res.ok, res.ok ? 'Sesi staf terverifikasi.' : failure(res.status));
    }
  } catch {
    view(false, 'Tidak dapat menghubungi layanan masuk. Periksa jaringan.');
  } finally {
    password.value = '';
    busy = false;
    button.disabled = false;
    verifyEmail.disabled = false;
    register.disabled = false;
  }
});
logout.addEventListener('click', async () => {
  if (busy) return;
  busy = true;
  logout.disabled = true;
  try {
    const res = await call('/api/v1/firebase/staff-logout', {method: 'POST'});
    view(!res.ok, res.ok ? 'Sesi berakhir. Kamu sudah keluar.' : 'Sesi belum berhasil ditutup. Coba keluar lagi.');
  } catch {
    view(true, 'Sesi belum berhasil ditutup. Periksa jaringan dan coba lagi.');
  } finally {
    logout.disabled = false;
    busy = false;
  }
});
addEventListener('pageshow', () => void restore());
