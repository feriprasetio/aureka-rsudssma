// Supabase-only candidate. Passwords are exchanged by the Rust Worker;
// no Supabase JWT, refresh token or publishable key is needed by this panel.
const pages = "https://aureka-rsudssma.pages.dev";
const github = "https://feriprasetio.github.io";
const path = "/aureka-rsudssma/";
const gateway = "https://aureka-github-auth.feri-prasetio.workers.dev";
const githubRelease = location.origin === github && [path, path + "index.html"].includes(location.pathname);
const allowed = (location.origin === pages && AUREKA_API_ORIGIN === pages) ||
  (githubRelease && AUREKA_API_ORIGIN === gateway);
const api = githubRelease ? gateway : "";
const mode = githubRelease ? "cors" : "same-origin";
// Match the reviewed backend alias flag; email-only unless explicitly built otherwise.
const usernameEnabled = typeof AUREKA_SUPABASE_USERNAME_ENABLED !== "undefined" && AUREKA_SUPABASE_USERNAME_ENABLED === "1";
const identifierLabel = usernameEnabled ? "Username atau email" : "Email";
const identifierHint = usernameEnabled ? "username atau email" : "email";
function validSession(s) {
  return typeof s?.access_token === "string" && /^[0-9a-f]{64}$/.test(s.access_token)
    && Number.isInteger(s.expires_in) && s.expires_in >= 1 && s.expires_in <= 300
    && s.session?.must_change_password === false;
}

// A reload (including a browser's desktop-site switch) replaces the document.
// The browser supplies a unique history entry key. Never write a bearer,
// password, user record or recovery handle to web storage or the URL.
let activeSession, handoff, warning, warningTimer, renewalDialog;
let attemptedResume = false;
const sameTab = () => window.navigation?.currentEntry?.key;
const staffPage = () => location.hash.startsWith("#/") || location.hash==="#native-session";
const workerURL = () => new URL("./session-handoff.js",location.href).href;

function clearSession() {
  activeSession = null;
  clearTimeout(warningTimer);
  warning?.remove();
  renewalDialog?.remove();
  warning = renewalDialog = null;
}

function warnBeforeExpiry() {
  if (!activeSession || activeSession.expires <= Date.now()+5000 || warning) return;
  const main = document.querySelector("#main-content");
  if (!main) return;
  warning = document.createElement("aside");
  warning.className = "session-warning";
  warning.setAttribute("role","status");
  warning.innerHTML = '<span>Sesi segera berakhir. Verifikasi kembali akun Anda untuk melanjutkan.</span><button type="button">Lanjutkan sesi</button>';
  warning.querySelector("button").onclick = () => {
    if (renewalDialog?.open) return;
    renewalDialog = document.createElement("dialog");
    renewalDialog.className = "session-renewal";
    renewalDialog.setAttribute("aria-label","Lanjutkan sesi");
    renewalDialog.setAttribute("aria-modal","true");
    renewalDialog.innerHTML = '<aureka-managed-auth data-renew></aureka-managed-auth><button type="button" class="secondary">Batal</button>';
    renewalDialog.querySelector("button.secondary").onclick=()=>renewalDialog.close();
    renewalDialog.onclose=event=>{
      const closed=event.currentTarget;
      if (renewalDialog===closed) renewalDialog=null;
      // Wait only for the closing surface, never for a child loading indicator.
      const exit=closed.getAnimations().map(animation=>animation.finished);
      Promise.allSettled(exit).then(()=>closed.remove());
    };
    main.append(renewalDialog);
    renewalDialog.showModal();
  };
  main.prepend(warning);
}

function remember(session,expires) {
  clearSession();
  activeSession={session,expires};
  warningTimer=setTimeout(warnBeforeExpiry,Math.max(0,expires-Date.now()-65_000));
  if (sameTab() && navigator.serviceWorker && !location.search && (githubRelease || ["/","/index.html"].includes(location.pathname))) {
    navigator.serviceWorker.register(workerURL(),{scope:"./",updateViaCache:"none"})
      .then(()=>navigator.serviceWorker.ready)
      .then(reg=>{if(reg.active?.scriptURL===workerURL())handoff=reg.active;})
      .catch(()=>{}); // Unsupported browsers still have the live document.
  }
}
if (allowed && window.top===window.self && window.addEventListener) {
  window.addEventListener("aureka-managed-signout",clearSession);
  window.addEventListener("pagehide",event=>{
    if (!event.persisted && activeSession && handoff && sameTab() && staffPage()) {
      handoff.postMessage({action:"leave",key:sameTab(),...activeSession});
    }
  });
}

function verify(session,expires,resume,failed) {
  const event=new CustomEvent("aureka-managed-session",{detail:JSON.stringify(session)});
  event.resume=resume;
  event.acknowledge=accepted=>{
    if (accepted) remember(session,expires);
    else failed();
  };
  window.dispatchEvent(event);
}

async function resumeTab() {
  if (attemptedResume || !sameTab() || !staffPage() ||
      location.search || !navigator.serviceWorker ||
      performance.getEntriesByType("navigation")[0]?.type!=="reload") return;
  attemptedResume=true;
  const reg=await navigator.serviceWorker.getRegistration();
  const worker=reg?.active;
  if (!worker || worker.scriptURL!==workerURL()) return;
  handoff=worker;
  return new Promise(resolve=>{
    const {port1,port2}=new MessageChannel();
    const finish=value=>{clearTimeout(timer);port1.close();resolve(value);};
    const timer=setTimeout(()=>finish(null),1500);
    port1.onmessage=e=>finish(e.data);
    worker.postMessage({action:"resume",key:sameTab()},[port2]);
  });
}

class SupabasePanel extends HTMLElement {
  connectedCallback() {
    if (!allowed || window.top !== window.self || this.querySelector("form")) return;
    this.innerHTML = `
      <form data-email-auth aria-busy="false">
        <h2>Masuk ke AUREKA</h2>
        <p>Gunakan ${identifierHint} terdaftar.</p>
        <label>${identifierLabel}<input name="email" type="${usernameEnabled ? "text" : "email"}" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="254" required placeholder="Masukkan ${identifierHint}"></label>
        <div class="managed-password-field"><div class="managed-field-heading"><label for="managed-password">Kata sandi</label></div><div class="managed-password-row"><input id="managed-password" name="password" type="password" autocomplete="current-password" maxlength="128" required placeholder="Masukkan kata sandi"><button type="button" data-action="toggle-password" aria-pressed="false" aria-label="Tampilkan kata sandi">Lihat</button></div></div>
        <button type="submit">Masuk</button>
        <button type="button" data-action="switch-account">Buat akun</button>
        <p class="managed-auth-hint">Akses ruang kerja mengikuti peran yang ditetapkan administrator.</p>
      </form>
      <p role="status" aria-live="polite" data-auth-status></p>`;
    const form=this.querySelector("form");
    const email=form.querySelector('[name="email"]');
    const password=form.querySelector('[name="password"]');
    const toggle=form.querySelector('[data-action="toggle-password"]');
    const submit=form.querySelector('[type="submit"]');
    const status=this.querySelector("[data-auth-status]");
    let active=true, busy=false, signup=false;
    const change=form.querySelector('[data-action="switch-account"]');
    const renew=this.hasAttribute?.("data-renew");
    change.hidden=!githubRelease || renew;
    if (renew) {
      form.querySelector("h2").textContent="Lanjutkan sesi";
      form.querySelector("p").textContent="Masuk dengan akun yang sama sebelum sesi berakhir.";
      submit.textContent="Verifikasi akun";
    }
    if (!renew && sameTab() && staffPage() && performance.getEntriesByType("navigation")[0]?.type==="reload") {
      const showForm=()=>{form.hidden=false;status.textContent="";busy=false;};
      form.hidden=true;
      busy=true;
      status.textContent="Memeriksa sesi AUREKA…";
      resumeTab().then(item=>{
        if(!active || !this.isConnected)return;
        if (!item || !Number.isFinite(item.expires) || !validSession(item.session))return showForm();
        const seconds=Math.min(item.session.expires_in,Math.floor((item.expires-Date.now())/1000));
        if(seconds<=5)return showForm();
        verify({...item.session,expires_in:seconds},item.expires,true,showForm);
      }).catch(showForm);
    }
    function selectMode(create){
      signup=create;
      password.value="";
      hidePassword();
      password.autocomplete=create?"new-password":"current-password";
      password.minLength=create?12:1;
      email.type=create||!usernameEnabled?"email":"text";
      form.querySelector("h2").textContent=create?"Buat akun AUREKA":"Masuk ke AUREKA";
      form.querySelector("p").textContent=create?"Gunakan email aktif dan kata sandi minimal 12 karakter.":"Gunakan "+identifierHint+" terdaftar.";
      submit.textContent=create?"Buat akun":"Masuk";
      change.textContent=create?"Kembali ke halaman masuk":"Buat akun";
      status.textContent="";
      email.focus();
    }
    change.addEventListener("click",()=>{if(!renew&&githubRelease&&!busy)selectMode(!signup);});
    this.stop=()=>{active=false;password.value="";};
    function hidePassword() {
      password.type="password";
      toggle.textContent="Lihat";
      toggle.setAttribute("aria-pressed","false");
      toggle.setAttribute("aria-label","Tampilkan kata sandi");
    }
    toggle.addEventListener("click",()=>{
      if(busy)return;
      if(password.type==="text")hidePassword();
      else {password.type="text";toggle.textContent="Sembunyikan";toggle.setAttribute("aria-pressed","true");toggle.setAttribute("aria-label","Sembunyikan kata sandi");}
    });
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      if(busy||!active)return;
      const identifier=email.value.trim();
      if(!(/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(identifier)||(usernameEnabled&&/^[a-z0-9][a-z0-9._-]{2,29}$/i.test(identifier)))||!password.value||password.value.length>128){
        status.textContent=`Lengkapi ${identifierHint} dan kata sandi untuk melanjutkan.`;return;
      }
      if(signup && (Array.from(password.value).length<12 || !identifier.includes("@"))){
        status.textContent="Gunakan email aktif dan kata sandi minimal 12 karakter.";return;
      }
      const body=JSON.stringify({email:identifier,password:password.value});
      password.value="";hidePassword();
      busy=true;form.setAttribute("aria-busy","true");
      for(const el of [email,password,toggle,submit,change])el.disabled=true;
      submit.textContent=signup?"Mendaftarkan akun…":"Memeriksa akun…";status.textContent="";
      try{
        const response=await fetch(api+(signup?"/api/v1/managed/supabase-signup":"/api/v1/managed/supabase-login"),{method:"POST",mode,credentials:"omit",cache:"no-store",redirect:"error",headers:{"Content-Type":"application/json"},body,signal:AbortSignal.timeout(45000)});
        if(signup){
          if(!active)return;
          if(response.ok && (await response.json()).accepted===true){
            selectMode(false);
            status.textContent="Periksa email untuk verifikasi akun. Administrator perlu mengaktifkan akses ruang kerja Anda.";
          }else status.textContent=response.status===429?"Terlalu banyak percobaan. Coba lagi nanti.":"Pendaftaran belum berhasil. Periksa email dan kata sandi atau coba lagi nanti.";
          return;
        }
        if(!response.ok){
          if(active)status.textContent=response.status===429?"Terlalu banyak percobaan. Coba lagi beberapa menit lagi.":[400,401,403].includes(response.status)?`${identifierLabel} atau kata sandi salah, atau akses akun belum aktif.`:"Layanan masuk belum tersedia. Coba lagi.";
          return;
        }
        const session=await response.json();
        if(!validSession(session))throw new Error("Invalid application session");
        if(!active||!this.isConnected){
          await fetch(api+"/api/v1/managed/logout",{method:"POST",mode,credentials:"omit",cache:"no-store",redirect:"error",headers:{Authorization:"Bearer "+session.access_token},signal:AbortSignal.timeout(10000)});
          return;
        }
        status.textContent="Memeriksa sesi AUREKA…";
        if (renew && activeSession?.session.session.user_id !== session.session.user_id) {
          status.textContent="Gunakan akun yang sama untuk melanjutkan sesi.";
          await fetch(api+"/api/v1/managed/logout",{method:"POST",mode,credentials:"omit",cache:"no-store",redirect:"error",headers:{Authorization:"Bearer "+session.access_token},signal:AbortSignal.timeout(10000)});
          return;
        }
        verify(session,Date.now()+session.expires_in*1000,false,()=>{
          if(active)status.textContent="Sesi belum dapat diverifikasi. Silakan coba kembali.";
        });
      }catch{if(active)status.textContent="Autentikasi belum dapat diselesaikan. Periksa jaringan dan coba kembali.";}
      finally{busy=false;for(const el of [email,password,toggle,submit,change])el.disabled=false;submit.textContent=renew?"Verifikasi akun":signup?"Buat akun":"Masuk";form.setAttribute("aria-busy","false");}
    });
  }
  disconnectedCallback(){this.stop?.();this.replaceChildren();}
}
customElements.define("aureka-managed-auth",SupabasePanel);
