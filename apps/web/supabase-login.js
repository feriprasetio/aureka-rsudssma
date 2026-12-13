'use strict';
(() => {
  const origin = 'https://cgiznqvgrwpgmxqrmlga.supabase.co';
  const key = 'sb_publishable_sQTEDTbEMloj1TD3QRjbbQ_47I82DoF'; // Publishable key, never a service-role key.
  const form = document.querySelector('#login');
  const email = document.querySelector('#email');
  const password = document.querySelector('#password');
  const toggle = document.querySelector('#toggle-password');
  const submit = document.querySelector('#submit');
  const notice = document.querySelector('#notice');
  const account = document.querySelector('#account');
  const accountEmail = document.querySelector('#account-email');
  const logout = document.querySelector('#logout');
  let token = null, expiry = null, busy = false;
  const safePage = location.origin === 'https://feriprasetio.github.io'
    && location.pathname === '/aureka-rsudssma/supabase-login.html'
    && window.top === window.self && !navigator.serviceWorker?.controller;
  const controls = disabled => {
    for (const element of [email, password, toggle, submit]) element.disabled = disabled;
  };
  const request = async (path, body, bearer) => {
    const headers = {apikey:key, Accept:'application/json'};
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    if (bearer) headers.Authorization = 'Bearer '+bearer;
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 15000);
    try {
      return await fetch(origin+'/auth/v1/'+path, {
        method:body===undefined?'GET':'POST',headers,
        ...(body===undefined?{}:{body:JSON.stringify(body)}),
        credentials:'omit',cache:'no-store',redirect:'error',referrerPolicy:'no-referrer',
        signal:controller.signal
      });
    } finally {clearTimeout(timer);}
  };
  const clear = () => {
    token=null; clearTimeout(expiry); expiry=null; password.value=''; accountEmail.textContent='';
    account.hidden=true; form.hidden=!safePage; controls(!safePage);
  };
  const revoke = async value => {
    if (!value) return false;
    try {return (await request('logout?scope=local',{},value)).ok;} catch {return false;}
  };
  const end = async () => {
    const current=token; clear(); controls(true);
    const revoked=await revoke(current);
    controls(!safePage);
    notice.textContent=revoked?'Sesi Supabase diakhiri.':'Sesi lokal dihapus; pencabutan Supabase belum terkonfirmasi.';
  };
  form.addEventListener('submit',async event=>{
    event.preventDefault();
    if (!safePage || busy || token) return;
    const identifier=email.value.trim(), secret=password.value;
    if (!email.checkValidity() || !identifier || !secret) return;
    busy=true; controls(true); password.value=''; notice.textContent='Memeriksa akun…';
    let candidate=null;
    try {
      const res=await request('token?grant_type=password',{email:identifier,password:secret});
      if (!res.ok) {
        notice.textContent=res.status===429?'Terlalu banyak percobaan. Coba kembali nanti.':res.status>=500?'Layanan Supabase tidak tersedia.':'Email atau kata sandi tidak valid, atau akun belum terverifikasi.';
        return;
      }
      const session=await res.json();
      if (typeof session.access_token!=='string'||!session.access_token||typeof session.expires_in!=='number'||!Number.isFinite(session.expires_in)||session.expires_in<=0) throw Error('invalid session');
      candidate=session.access_token;
      const check=await request('user',undefined,candidate);
      if (!check.ok) throw Error('user verification');
      const user=await check.json();
      if (!user.id||user.id!==session.user?.id||!user.email_confirmed_at||typeof user.email!=='string'||user.email.toLowerCase()!==identifier.toLowerCase()||user.role!=='authenticated') throw Error('unverified identity');
      token=candidate; candidate=null;
      form.hidden=true; account.hidden=false; accountEmail.textContent=user.email;
      notice.textContent='Login Supabase berhasil.';
      expiry=setTimeout(()=>{void end();},Math.min(session.expires_in,600)*1000);
    } catch {
      notice.textContent='Login belum dapat diverifikasi. Periksa jaringan atau hubungi pengelola akun.';
    } finally {
      if(candidate) await revoke(candidate);
      busy=false; password.value=''; password.type='password'; toggle.textContent='Lihat'; toggle.setAttribute('aria-pressed','false');
      controls(!safePage||!!token);
    }
  });
  toggle.addEventListener('click',()=>{
    if(busy||!safePage) return;
    const show=password.type==='password';password.type=show?'text':'password';
    toggle.textContent=show?'Sembunyikan':'Lihat';toggle.setAttribute('aria-pressed',String(show));
  });
  logout.addEventListener('click',()=>{if(!busy)void end();});
  addEventListener('pagehide',()=>{const current=token;clear();if(current)void revoke(current);});
  if(safePage){form.hidden=false;controls(false);notice.textContent='Masuk dengan akun Supabase yang sudah terdaftar.';}
  else notice.textContent='Buka halaman login resmi AUREKA di tab baru tanpa pengendali service worker.';
})();
