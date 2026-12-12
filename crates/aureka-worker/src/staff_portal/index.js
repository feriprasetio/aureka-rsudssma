'use strict';
const form = document.querySelector('#login');
const email = document.querySelector('#email');
const password = document.querySelector('#password');
const logout = document.querySelector('#logout');
const notice = document.querySelector('#notice');
let busy = false;
const call = (url, options = {}) => fetch(url, {
  ...options, credentials: 'same-origin', cache: 'no-store', redirect: 'error',
});
const view = (signedIn, message) => {
  form.hidden = signedIn;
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
    const res = await call('/api/v1/firebase/staff-session');
    view(res.ok, res.ok ? 'Sesi staf terverifikasi.' : (res.status === 401 ? 'Masuk dengan akun staf yang sudah diaktifkan.' : failure(res.status)));
  } catch {
    view(false, 'Tidak dapat menghubungi layanan sesi. Periksa jaringan.');
  }
}
form.addEventListener('submit', async event => {
  event.preventDefault();
  if (busy) return;
  busy = true;
  const button = form.querySelector('button');
  button.disabled = true;
  notice.textContent = 'Memeriksa akun…';
  try {
    const pending = call('/api/v1/firebase/password', {
      method: 'POST', headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({email: email.value, password: password.value}),
    });
    password.value = '';
    const res = await pending;
    view(res.ok, res.ok ? 'Sesi staf terverifikasi.' : failure(res.status));
  } catch {
    view(false, 'Tidak dapat menghubungi layanan masuk. Periksa jaringan.');
  } finally {
    password.value = '';
    busy = false;
    button.disabled = false;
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
