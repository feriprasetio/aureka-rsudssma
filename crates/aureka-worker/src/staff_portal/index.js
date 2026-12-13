'use strict';
const form = document.querySelector('#login');
const email = document.querySelector('#email');
const password = document.querySelector('#password');
const logout = document.querySelector('#logout');
const verifyEmail = document.querySelector('#verify-email');
const notice = document.querySelector('#notice');
const workspace = document.querySelector('#workspace');
const onWorkspace = location.pathname === '/staff-workspace';
let busy = false;
const call = (url, options = {}) => fetch(url, {
  ...options, credentials: 'same-origin', cache: 'no-store', redirect: 'error',
});
const view = (signedIn, message) => {
  form.hidden = signedIn || onWorkspace;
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
  try {
    const res = await call('/api/v1/firebase/staff-session');
    if (res.ok) {
      await showSession(res);
    } else if (onWorkspace && res.status === 401) {
      location.replace('/staff-login');
    } else {
      view(false, res.status === 401 ? 'Masuk dengan akun staf yang sudah diaktifkan.' : failure(res.status));
    }
  } catch {
    view(false, 'Tidak dapat menghubungi layanan sesi. Periksa jaringan.');
  }
}
form.addEventListener('submit', async event => {
  event.preventDefault();
  if (busy) return;
  busy = true;
  const button = form.querySelector('button');
  const verifying = event.submitter?.id === 'verify-email';
  button.disabled = true;
  verifyEmail.disabled = true;
  notice.textContent = verifying ? 'Meminta email verifikasi…' : 'Memeriksa akun…';
  try {
    const pending = call(verifying ? '/api/v1/firebase/verify-email' : '/api/v1/firebase/password', {
      method: 'POST', headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({email: email.value, password: password.value}),
    });
    password.value = '';
    const res = await pending;
    if (verifying) {
      view(false, res.status === 202 ? 'Buka tautan verifikasi dari Firebase, lalu masuk kembali.' : failure(res.status));
    } else if (res.ok) {
      await showSession(res);
    } else {
      view(false, failure(res.status));
    }
  } catch {
    view(false, 'Tidak dapat menghubungi layanan masuk. Periksa jaringan.');
  } finally {
    password.value = '';
    busy = false;
    button.disabled = false;
    verifyEmail.disabled = false;
  }
});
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
addEventListener('pageshow', () => void restore());
