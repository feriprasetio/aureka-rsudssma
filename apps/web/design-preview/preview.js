'use strict';

/* ============================================================
   ICONS
   ============================================================ */
const ICONS = {
  grid:'<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  users:'<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>',
  activity:'<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>',
  shield:'<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>',
  building:'<rect x="4" y="2" width="16" height="20" rx="2"/><path d="M9 22v-4h6v4"/><path d="M8 6h.01M16 6h.01M12 6h.01M8 10h.01M16 10h.01M12 10h.01M8 14h.01M16 14h.01M12 14h.01"/>',
  book:'<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>',
  briefcase:'<rect x="2" y="7" width="20" height="14" rx="2"/><path d="M16 7V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v2"/>',
  settings:'<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h0a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h0a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v0a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
  sparkles:'<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"/><path d="M19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9L19 15z"/>',
  chart:'<path d="M3 3v18h18"/><path d="M7 16l4-6 4 3 5-8"/>',
  list:'<path d="M8 6h13M8 12h13M8 18h13"/><path d="M3 6h.01M3 12h.01M3 18h.01"/>',
  search:'<circle cx="11" cy="11" r="7"/><path d="M21 21l-4.3-4.3"/>',
  upload:'<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="M17 8l-5-5-5 5"/><path d="M12 3v12"/>',
  sun:'<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon:'<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
  maximize:'<path d="M8 3H5a2 2 0 0 0-2 2v3M21 8V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3M16 21h3a2 2 0 0 0 2-2v-3"/>',
  x:'<path d="M18 6L6 18M6 6l12 12"/>',
  chevronDown:'<path d="M6 9l6 6 6-6"/>',
  chevronRight:'<path d="M9 18l6-6-6-6"/>',
  chevronUp:'<path d="M18 15l-6-6-6 6"/>',
  download:'<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="M7 10l5 5 5-5"/><path d="M12 15V3"/>',
  plus:'<path d="M12 5v14M5 12h14"/>',
  check:'<path d="M20 6L9 17l-5-5"/>',
  alert:'<path d="M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><path d="M12 9v4M12 17h.01"/>',
  clock:'<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  file:'<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/>',
  refresh:'<path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.5 9a9 9 0 0 1 14.9-3.4L23 10M1 14l4.6 4.4A9 9 0 0 0 20.5 15"/>',
  menu:'<path d="M3 6h18M3 12h18M3 18h18"/>',
  bell:'<path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.7 21a2 2 0 0 1-3.4 0"/>',
  arrowRight:'<path d="M5 12h14M13 6l6 6-6 6"/>',
  layers:'<path d="M12 2l10 6-10 6L2 8l10-6z"/><path d="M2 16l10 6 10-6"/>',
  database:'<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5v14c0 1.7 4 3 9 3s9-1.3 9-3V5"/><path d="M3 12c0 1.7 4 3 9 3s9-1.3 9-3"/>',
  lock:'<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
  eye:'<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/>',
  zap:'<path d="M13 2L3 14h7l-1 8 10-12h-7l1-8z"/>',
  palette:'<circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 0 0 0 18c1.5 0 2.5-1 2.5-2.2 0-.8-.4-1.4-.4-2.1 0-.9.7-1.6 1.6-1.6H17a4 4 0 0 0 4-4c0-4.5-4-8.1-9-8.1z"/><circle cx="7.5" cy="10.5" r="1"/><circle cx="10.5" cy="7.5" r="1"/><circle cx="14.5" cy="8.5" r="1"/>',
  checkSmall:'<path d="M4 12l5 5L20 6"/>',
  wifiOff:'<path d="M2 2l20 20"/><path d="M8.5 8.5a10 10 0 0 1 7 0"/><path d="M5 11.5a14 14 0 0 1 3.5-2.5"/><path d="M1 5.5a20 20 0 0 1 6-3.5"/><path d="M12 20h.01"/>',
  helpCircle:'<circle cx="12" cy="12" r="10"/><path d="M9.1 9a3 3 0 0 1 5.8 1c0 2-3 3-3 3"/><path d="M12 17h.01"/>'
};
function icon(name, cls=''){
  return `<svg class="icon ${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]||''}</svg>`;
}
function hydrateIcons(root=document){
  root.querySelectorAll('[data-icon]').forEach(el=>{
    const cls = el.dataset.iconClass ? ' '+el.dataset.iconClass : '';
    el.outerHTML = icon(el.dataset.icon, cls.trim());
  });
}

/* ============================================================
   STORAGE
   ============================================================ */
const Storage = {
  prefix:'aureka-design:',
  get(key, def){
    try{
      const v = localStorage.getItem(this.prefix+key);
      return v === null ? def : JSON.parse(v);
    }catch(e){ return def; }
  },
  set(key, val){
    try{ localStorage.setItem(this.prefix+key, JSON.stringify(val)); }catch(e){}
  },
  remove(key){
    try{ localStorage.removeItem(this.prefix+key); }catch(e){}
  }
};

/* ============================================================
   STATE
   ============================================================ */
const state = {
  view: 'dashboard',
  sub: null,
  theme: Storage.get('theme', 'alkadrie'),
  mode: Storage.get('mode', 'light'),
  density: Storage.get('density', 'comfortable'),
  panelOpen: Storage.get('panel', 'open') === 'open',
  sidebarCollapsed: Storage.get('sidebarCollapsed', []),
  sim: Storage.get('sim', 'normal'),
  simDelay: 800,
  paletteOpen: false,
  shortcuts: { buffer:'', timer:null }
};

/* ============================================================
   NAVIGATION MODEL
   ============================================================ */
const NAV = [
  { id:'g-dashboard', label:'Dashboard', icon:'grid', items:[
    { id:'dashboard', label:'Dashboard' }
  ]},
  { id:'g-patient', label:'Register Pasien', icon:'users', items:[
    { id:'patient-directory', label:'Direktori Pasien' },
    { id:'patient-patterns', label:'Pola Perawatan' }
  ]},
  { id:'g-clinical', label:'Peningkatan Kinerja Klinis', icon:'activity', items:[
    { id:'realcost', label:'Audit Realcost' },
    { id:'clinical-pathway', label:'Audit Clinical Pathway' },
    { id:'clinical-death', label:'Audit Klinis dan Kematian' }
  ]},
  { id:'g-quality', label:'Peningkatan Mutu dan Keselamatan Pasien', icon:'shield', items:[
    { id:'secretariat', label:'Sekretariat' },
    { id:'quality', label:'Indikator Mutu' },
    { id:'safety', label:'Keselamatan Pasien' },
    { id:'risk', label:'Manajemen Risiko' }
  ]},
  { id:'g-management', label:'Manajemen Rumah Sakit', icon:'building', items:[
    { id:'spm', label:'Pengembangan dan Pengendalian Mutu' },
    { id:'staff', label:'Sumber Daya Manusia' }
  ]},
  { id:'g-education', label:'Pendidikan dan Pelatihan', icon:'book', items:[
    { id:'training-iht', label:'In House Training' },
    { id:'training-orientation', label:'Orientasi Mahasiswa' }
  ]},
  { id:'g-board', label:'Direktur dan Dewan Pengawas', icon:'briefcase', items:[
    { id:'executive-rtl', label:'Rekomendasi dan Rencana Tindak Lanjut' }
  ]},
  { id:'g-settings', label:'Pengaturan', icon:'settings', items:[
    { id:'settings-account', label:'Preferensi Akun' },
    { id:'settings-system', label:'Preferensi Sistem' }
  ]}
];
const QUICK = [
  { id:'nara', label:'NARA AI', icon:'sparkles' },
  { id:'insights', label:'Analitik Rumah Sakit', icon:'chart' },
  { id:'program-rtl', label:'Program & RTL', icon:'list' }
];

/* ============================================================
   HELPERS
   ============================================================ */
let gradSeq = 0;
function sparkline(values, w=88, h=28){
  const max=Math.max(...values), min=Math.min(...values), r=(max-min)||1;
  const pts=values.map((v,i)=>[i*(w-2)/(values.length-1)+1, h-3-((v-min)/r)*(h-6)]);
  const d=pts.map((p,i)=>(i?'L':'M')+p[0].toFixed(1)+' '+p[1].toFixed(1)).join(' ');
  return `<svg class="spark" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" aria-hidden="true"><path d="${d}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
}
function kpiCard({label, value, unit='', cls='neutral', delta='', note='', spark, ic}){
  return `<div class="kpi" role="group" aria-label="${label}">
    <div class="kpi-top"><span class="kpi-label">${label}</span><span class="kpi-icon">${icon(ic)}</span></div>
    <div class="kpi-value">${value}${unit?`<small>${unit}</small>`:''}</div>
    <div class="kpi-foot">${delta?`<span class="delta ${cls}">${delta}</span>`:''}${note?`<span>${note}</span>`:''}${spark?sparkline(spark):''}</div>
  </div>`;
}
function areaChart(values, labels, opts={}){
  const gid = 'g'+(++gradSeq);
  const w=620,h=220,padL=36,padR=12,padT=14,padB=30;
  const max=Math.max(...values), min=Math.min(...values);
  const lo = Math.floor((min-5)/5)*5, hi = Math.ceil((max+5)/5)*5;
  const r = hi-lo;
  const x = i => padL + i*(w-padL-padR)/(values.length-1);
  const y = v => padT + (1-(v-lo)/r)*(h-padT-padB);
  let grid='';
  for(let k=0;k<=4;k++){
    const gv = lo + r*k/4;
    const gy = y(gv);
    grid += `<line x1="${padL}" y1="${gy}" x2="${w-padR}" y2="${gy}" stroke="var(--border)" stroke-width="1" stroke-dasharray="3 4"/>`;
    grid += `<text x="${padL-8}" y="${gy+4}" text-anchor="end" font-size="10" fill="var(--muted)">${Math.round(gv)}</text>`;
  }
  const pts = values.map((v,i)=>[x(i),y(v)]);
  const line = pts.map((p,i)=>(i?'L':'M')+p[0].toFixed(1)+' '+p[1].toFixed(1)).join(' ');
  const area = `${line} L ${x(values.length-1)} ${h-padB} L ${padL} ${h-padB} Z`;
  const xlabels = labels.map((l,i)=>`<text x="${x(i)}" y="${h-10}" text-anchor="middle" font-size="10" fill="var(--muted)">${l}</text>`).join('');
  const dots = pts.map((p,i)=>`<circle cx="${p[0].toFixed(1)}" cy="${p[1].toFixed(1)}" r="3" fill="var(--brand)" stroke="var(--surface)" stroke-width="1.5"><title>${labels[i]}: ${values[i]}%</title></circle>`).join('');
  return `<svg class="chart" viewBox="0 0 ${w} ${h}" width="100%" role="img" aria-label="${opts.ariaLabel||'Grafik tren'}">
    <defs><linearGradient id="${gid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="var(--brand)" stop-opacity=".28"/>
      <stop offset="100%" stop-color="var(--brand)" stop-opacity="0"/>
    </linearGradient></defs>
    ${grid}
    <path d="${area}" fill="url(#${gid})"/>
    <path d="${line}" fill="none" stroke="var(--brand)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>
    ${dots}
    ${xlabels}
  </svg>`;
}
function genericContext(){
  return `
  <div class="field"><label for="ctxPeriod">Periode</label><select id="ctxPeriod"><option>Desember 2026</option><option>November 2026</option><option>Triwulan IV 2026</option></select></div>
  <div class="field"><label for="ctxUnit">Unit</label><select id="ctxUnit"><option>Semua Unit</option><option>Rawat Inap</option><option>ICU</option><option>IGD</option></select></div>
  <div class="field search-field">${icon('search')}<input placeholder="Cari data…" aria-label="Cari dalam halaman"></div>`;
}

/* ============================================================
   STATUS BAR
   ============================================================ */
function statusHTML(extra=''){
  const sim = state.sim;
  const statusMap = {
    normal: {cls:'', text:'Data segar • diperbarui 2 mnt lalu'},
    loading: {cls:'warn', text:'Memuat data…'},
    offline: {cls:'err', text:'Offline — perubahan ditahan'},
    quota: {cls:'warn', text:'Kuota 72% — operasi berat ditunda'},
    error: {cls:'err', text:'Gangguan data — coba lagi'},
    conflict: {cls:'warn', text:'Konflik versi pada 1 record'},
    unauthorized: {cls:'err', text:'Sebagian data dibatasi role'},
    'filtered-empty': {cls:'', text:'Filter aktif — tidak ada hasil'},
    'stale-race': {cls:'warn', text:'Respons lama diabaikan'}
  };
  const s = statusMap[sim] || statusMap.normal;
  return `
  <span class="status-item"><span class="status-dot ${s.cls}"></span> ${s.text}</span>
  <span class="status-item">${icon('database','icon-sm')} Neon PostgreSQL • sintetis</span>
  <span class="status-item">${icon('lock','icon-sm')} Sesi aman • RBAC aktif</span>
  ${extra}
  <span class="status-item chip warning" style="border:0">Data sintetis</span>
  <span class="status-item push">AUREKA v1.0.0 • Asia/Pontianak</span>`;
}

/* ============================================================
   SIM BANNER HELPER
   ============================================================ */
function simBannerHTML(){
  const sim = state.sim;
  if(sim === 'offline'){
    return `<div class="banner danger" role="alert">${icon('wifiOff')}<div class="banner-body"><strong>Anda offline.</strong> Perubahan ditahan dan akan dikirim saat koneksi kembali. Data yang ditampilkan mungkin tidak terbaru. <button class="link" data-sim-retry>Coba lagi</button></div></div>`;
  }
  if(sim === 'quota'){
    return `<div class="banner warning" role="status">${icon('zap')}<div class="banner-body"><strong>Kuota provider mendekati batas (72%).</strong> Prefetch spekulatif dan analitik berat ditunda. Operasi tulis dan keselamatan tetap diprioritaskan. <button class="link" data-sim-detail>Detail</button></div></div>`;
  }
  if(sim === 'error'){
    return `<div class="banner danger" role="alert">${icon('alert')}<div class="banner-body"><strong>Gagal memuat data terbaru.</strong> Menampilkan data tersimpan terakhir (stale). <button class="link" data-sim-retry>Coba lagi</button></div></div>`;
  }
  return '';
}

/* ============================================================
   SKELETON HELPER
   ============================================================ */
function skeletonHTML(){
  return `
  <section class="kpis" aria-hidden="true">
    ${Array(4).fill(0).map(()=>`<div class="skeleton skeleton-kpi"></div>`).join('')}
  </section>
  <div class="dash-grid" aria-hidden="true">
    <div class="col">
      <div class="skeleton-card">
        <div class="skeleton skeleton-title"></div>
        <div class="skeleton skeleton-line"></div>
        <div class="skeleton skeleton-line short"></div>
        <div class="skeleton skeleton-line"></div>
      </div>
      <div class="skeleton-card">
        <div class="skeleton skeleton-title"></div>
        <div class="skeleton" style="height:180px"></div>
      </div>
    </div>
    <div class="col">
      <div class="skeleton-card">
        <div class="skeleton skeleton-title"></div>
        <div class="skeleton skeleton-line"></div>
        <div class="skeleton skeleton-line short"></div>
      </div>
    </div>
  </div>`;
}

/* ============================================================
   GENERIC STATE VIEWS
   ============================================================ */
function emptyStateHTML({icon:ic='layers', title='Belum ada data', desc='Data akan muncul setelah tersedia.', cta=''}){
  return `<div class="empty-state">
    ${icon(ic)}
    <strong>${title}</strong>
    <p>${desc}</p>
    ${cta?`<button class="btn">${icon('plus')} ${cta}</button>`:''}
  </div>`;
}
function errorStateHTML({title='Gagal memuat data', desc='Terjadi gangguan saat mengambil data. Coba lagi atau hubungi admin.'}){
  return `<div class="error-state">
    <span class="icon-wrap">${icon('alert')}</span>
    <strong>${title}</strong>
    <p>${desc}</p>
    <button class="btn btn-primary" data-sim-retry>${icon('refresh')} Coba lagi</button>
    <code>kode: DATA_LOAD_FAILED • trace: 7c4a…e9</code>
  </div>`;
}
function unauthStateHTML(){
  return `<div class="unauth-state">
    <span class="icon-wrap">${icon('lock')}</span>
    <strong>Akses terbatas</strong>
    <p>Role Anda tidak memiliki kewenangan untuk sebagian data di halaman ini. Data yang ditampilkan telah disaring sesuai scope.</p>
    <a class="btn" href="#/dashboard">${icon('arrowRight')} Kembali ke Dashboard</a>
  </div>`;
}
function filteredEmptyHTML(resetLabel='Reset filter'){
  return `<div class="filtered-empty">
    <span class="icon-wrap">${icon('search')}</span>
    <strong>Tidak ada hasil untuk filter ini</strong>
    <p>Coba longgarkan filter atau kata kunci. Data mungkin ada di periode/unit lain.</p>
    <button class="btn" data-filter-reset>${icon('refresh')} ${resetLabel}</button>
  </div>`;
}

/* ============================================================
   DATA (SYNTHETIC)
   ============================================================ */
const KPI_DATA = [
  {label:'Indikator tercapai', value:'78', unit:'%', cls:'good', delta:'▲ 4,2%', note:'vs Nov', spark:[70,72,71,74,76,78], ic:'shield'},
  {label:'Insiden aktif', value:'12', unit:'kasus', cls:'good', delta:'▼ 2', note:'vs Nov', spark:[16,15,14,13,13,12], ic:'alert'},
  {label:'RTL jatuh tempo', value:'5', unit:'item', cls:'bad', delta:'2 lewat tenggat', note:'', spark:[2,3,3,4,4,5], ic:'clock'},
  {label:'Validasi menunggu', value:'9', unit:'berkas', cls:'neutral', delta:'3 baru', note:'hari ini', spark:[6,7,6,8,7,9], ic:'check'}
];
const PRIO_DETAIL = [
  { title:'Kepatuhan kebersihan tangan ICU', status:'danger', statusText:'Di bawah target',
    metaShort:'ICU • 62% vs target 85% • PIC: Komite PPI',
    body:'Capaian turun 6 poin dari bulan sebelumnya. Observasi bulan ini mencakup 128 kepatuhan dari 206 kesempatan.',
    facts:[['Capaian','62%'],['Target','85%'],['Gap','-23 poin'],['Observasi','206']],
    actions:['Buat RTL','Lihat data unit'] },
  { title:'Insiden jatuh pasien belum di-RCA', status:'warning', statusText:'Belum di-RCA',
    metaShort:'Rawat Inap — Melati • 2 hari • PIC: Komite Mutu',
    body:'Laporan terverifikasi dan masuk tahap investigasi. RCA dijadwalkan bersama KSM terkait; belum ada kesimpulan.',
    facts:[['Status','Investigasi'],['Hari','2'],['Grading','Kuning'],['PIC','Komite Mutu']],
    actions:['Mulai RCA','Lihat kronologi'] },
  { title:'Validasi capaian Triwulan IV', status:'warning', statusText:'Jatuh tempo 14 Des',
    metaShort:'9 berkas capaian • PIC: Sekretariat PMKP',
    body:'Sembilan indikator menunggu validasi. Formula dan denominator sudah diperiksa otomatis; validasi manusia tetap wajib.',
    facts:[['Berkas','9'],['Tenggat','14 Des'],['Validator','PMKP'],['Unit','5']],
    actions:['Buka antrean','Lihat ringkasan'] },
  { title:'RTL keterlambatan pelaporan IKP', status:'danger', statusText:'Lewat tenggat',
    metaShort:'2 RTL • PIC: Kabid Pelayanan',
    body:'Dua rencana tindak lanjut melewati tenggat tanpa bukti penyelesaian. Status tidak ditutup otomatis.',
    facts:[['RTL','2'],['Lewat','5 hari'],['PIC','Kabid'],['Bukti','0/2']],
    actions:['Tindak lanjuti','Lihat RTL'] }
];

const QUALITY_ROWS = [
  {kode:'IKP-01', nama:'Kepatuhan kebersihan tangan', kat:'IKP', n:412, d:530, cap:'77,7%', capNum:77.7, target:'≥ 85%', status:'danger', statusText:'Di bawah target', pic:'Komite PPI', formula:'(Jumlah kepatuhan / Jumlah observasi) × 100', sumber:'Observasi langsung • Logbook PPI', versi:'v3.2'},
  {kode:'IKP-02', nama:'Kepatuhan penggunaan APD', kat:'IKP', n:388, d:402, cap:'96,5%', capNum:96.5, target:'≥ 90%', status:'success', statusText:'Tercapai', pic:'Komite PPI', formula:'(Kepatuhan APD / Total observasi) × 100', sumber:'Observasi langsung • Logbook PPI', versi:'v3.2'},
  {kode:'INM-01', nama:'Kepatuhan waktu tanggap operasi SC', kat:'INM', n:176, d:199, cap:'88,4%', capNum:88.4, target:'≥ 90%', status:'warning', statusText:'Perlu tindak lanjut', pic:'KSM Obstetri', formula:'(SC ≤ 30 menit / Total SC) × 100', sumber:'Rekam medis • Register OK', versi:'v2.0'},
  {kode:'INM-02', nama:'Angka infeksi luka operasi (ILO)', kat:'INM', n:6, d:500, cap:'1,2%', capNum:1.2, target:'≤ 2%', status:'success', statusText:'Tercapai', pic:'Komite PPI', formula:'(Jumlah ILO / Jumlah operasi) × 100', sumber:'Surveilans PPI • Register OK', versi:'v1.8', arah:'↓ lebih rendah lebih baik'},
  {kode:'IMP-RS-01', nama:'Kepatuhan visite dokter', kat:'IMP-RS', n:320, d:360, cap:'88,9%', capNum:88.9, target:'≥ 90%', status:'warning', statusText:'Perlu tindak lanjut', pic:'Komite Medik', formula:'(Visite terdokumentasi / Total visite) × 100', sumber:'Rekam medis elektronik', versi:'v2.4'},
  {kode:'IMP-RS-02', nama:'Kepatuhan identifikasi pasien', kat:'IMP-RS', n:448, d:450, cap:'99,6%', capNum:99.6, target:'100%', status:'warning', statusText:'Perlu tindak lanjut', pic:'Komite Mutu', formula:'(Identifikasi lengkap / Total observasi) × 100', sumber:'Audit langsung • Logbook unit', versi:'v3.0'},
  {kode:'IMP-Unit-01', nama:'Kepatuhan serah terima pasien', kat:'IMP-Unit', n:152, d:168, cap:'90,5%', capNum:90.5, target:'≥ 90%', status:'success', statusText:'Tercapai', pic:'Kepala Ruangan', formula:'(Serah terima lengkap / Total serah terima) × 100', sumber:'Logbook unit', versi:'v1.6'},
  {kode:'IMP-Unit-02', nama:'Kepatuhan protokol transfusi', kat:'IMP-Unit', n:96, d:100, cap:'96,0%', capNum:96, target:'≥ 95%', status:'success', statusText:'Tercapai', pic:'KSM Anestesi', formula:'(Transfusi sesuai protokol / Total transfusi) × 100', sumber:'Rekam medis • Bank Darah', versi:'v1.3'},
  {kode:'INM-03', nama:'Kepatuhan penandaan lokasi operasi', kat:'INM', n:208, d:210, cap:'99,0%', capNum:99, target:'≥ 98%', status:'success', statusText:'Tercapai', pic:'KSM Bedah', formula:'(Operasi bertanda / Total operasi) × 100', sumber:'Register OK • Checklist', versi:'v2.1'},
  {kode:'IKP-03', nama:'Kepatuhan penggunaan antibiotik empiris', kat:'IKP', n:142, d:190, cap:'74,7%', capNum:74.7, target:'≥ 80%', status:'danger', statusText:'Di bawah target', pic:'Komite PPI', formula:'(Kepatuhan empiris / Total resep empiris) × 100', sumber:'Audit resep • Farmasi', versi:'v2.7'}
];

const SPM_ROWS = [
  {id:'spm-01', nama:'Kepatuhan standar pelayanan rawat inap', target:'≥ 90%', targetNum:90, cap:'94%', status:'success', statusText:'Tercapai', bukti:'12/12 bulan', rtl:'—', months:[88,89,90,91,92,93,93,94,94,95,94,94]},
  {id:'spm-02', nama:'Waktu tunggu rawat jalan', target:'≥ 90%', targetNum:90, cap:'96%', status:'success', statusText:'Tercapai', bukti:'11/12 bulan', rtl:'—', months:[86,87,88,89,90,91,92,93,94,95,96,96]},
  {id:'spm-03', nama:'Kepatuhan standar pelayanan ICU', target:'≥ 95%', targetNum:95, cap:'91%', status:'warning', statusText:'Perlu tindak lanjut', bukti:'10/12 bulan', rtl:'1 aktif', months:[88,89,90,89,90,91,92,91,90,91,91,91]},
  {id:'spm-04', nama:'Kepatuhan standar pelayanan IGD', target:'≥ 90%', targetNum:90, cap:'88%', status:'warning', statusText:'Perlu tindak lanjut', bukti:'9/12 bulan', rtl:'1 aktif', months:[84,85,86,87,86,87,88,88,87,88,88,88]},
  {id:'spm-05', nama:'Kepatuhan standar pelayanan bedah', target:'≥ 92%', targetNum:92, cap:'84%', status:'danger', statusText:'Di bawah target', bukti:'6/12 bulan', rtl:'2 aktif', months:[80,81,82,83,82,83,84,84,83,84,84,84]},
  {id:'spm-06', nama:'Kepatuhan standar pelayanan laboratorium', target:'≥ 95%', targetNum:95, cap:'96%', status:'success', statusText:'Tercapai', bukti:'12/12 bulan', rtl:'—', months:[94,95,95,96,96,95,96,96,97,96,96,96]}
];

const CP_ROWS = [
  {id:'cp-001', diag:'Appendicitis Akut', icd:'K35.8', versi:'v2.1', episode:42, capaian:'86%', capNum:86, deviasi:5, status:'warning', statusText:'3 deviasi terbuka', items:cpItems([true,true,false,true,true,true])},
  {id:'cp-002', diag:'Pneumonia Komunitas', icd:'J18.9', versi:'v1.4', episode:38, capaian:'91%', capNum:91, deviasi:3, status:'success', statusText:'Tercapai', items:cpItems([true,true,true,true,false,true])},
  {id:'cp-003', diag:'Diabetes Melitus Tipe 2', icd:'E11.9', versi:'v3.0', episode:56, capaian:'88%', capNum:88, deviasi:4, status:'warning', statusText:'2 deviasi terbuka', items:cpItems([true,true,true,true,true,false])},
  {id:'cp-004', diag:'Stroke Iskemik', icd:'I63.9', versi:'v1.2', episode:21, capaian:'79%', capNum:79, deviasi:6, status:'danger', statusText:'Di bawah target', items:cpItems([true,false,false,true,true,true])},
  {id:'cp-005', diag:'PPOK Eksaserbasi', icd:'J44.1', versi:'v1.1', episode:19, capaian:'84%', capNum:84, deviasi:3, status:'warning', statusText:'1 deviasi terbuka', items:cpItems([true,true,true,false,true,true])}
];
function cpItems(flags){
  const labels=['Triase & diagnosis awal','Antibiotik profilaksis','Waktu ke kamar operasi','Informed consent terdokumentasi','Asesmen nyeri','Rencana pulang'];
  return labels.map((l,i)=>({label:l, ok:flags[i]}));
}

const PATIENT_ROWS = [
  {id:'p-001', rm:'RM-004512', inisial:'N. S.**', unit:'Rawat Inap — Melati', episode:3, last:'12 Des 2026', status:'Aktif',
   episodes:[{date:'12 Des 2026', name:'Rawat Inap — Melati', status:'Aktif'},{date:'02 Nov 2026', name:'IGD', status:'Selesai'},{date:'18 Jul 2026', name:'Poliklinik Penyakit Dalam', status:'Selesai'}]},
  {id:'p-002', rm:'RM-004498', inisial:'Tn. A.**', unit:'ICU', episode:2, last:'11 Des 2026', status:'Aktif',
   episodes:[{date:'11 Des 2026', name:'ICU', status:'Aktif'},{date:'20 Okt 2026', name:'Rawat Inap — Anggrek', status:'Selesai'}]},
  {id:'p-003', rm:'RM-004477', inisial:'Ny. R.**', unit:'Rawat Inap — Anggrek', episode:4, last:'10 Des 2026', status:'Aktif',
   episodes:[{date:'10 Des 2026', name:'Rawat Inap — Anggrek', status:'Aktif'},{date:'03 Sep 2026', name:'Poliklinik Bedah', status:'Selesai'},{date:'14 Mei 2026', name:'IGD', status:'Selesai'},{date:'22 Feb 2026', name:'Rawat Inap — Melati', status:'Selesai'}]},
  {id:'p-004', rm:'RM-004460', inisial:'Sdr. B.**', unit:'Poliklinik Penyakit Dalam', episode:1, last:'09 Des 2026', status:'Selesai',
   episodes:[{date:'09 Des 2026', name:'Poliklinik Penyakit Dalam', status:'Selesai'}]},
  {id:'p-005', rm:'RM-004439', inisial:'Ny. L.**', unit:'Rawat Inap — Bedah', episode:2, last:'08 Des 2026', status:'Aktif',
   episodes:[{date:'08 Des 2026', name:'Rawat Inap — Bedah', status:'Aktif'},{date:'15 Jun 2026', name:'IGD', status:'Selesai'}]}
];

/* Safety workflow: stages + items with guard info */
const SAFETY_STAGES = ['verifikasi','grading','investigasi','monitoring'];
const SAFETY_STAGE_LABEL = {
  verifikasi:'Verifikasi',
  grading:'Grading',
  investigasi:'Investigasi / RCA',
  monitoring:'Monitoring'
};
const SAFETY_ITEMS = [
  {id:'INS-2026-041', title:'Pasien jatuh di rawat inap', unit:'Melati', time:'2 jam lalu', stage:'verifikasi', tone:'warning', tag:'Prioritas sedang',
   guard:'Dapat diverifikasi tanpa dependensi'},
  {id:'INS-2026-040', title:'Kesalahan pemberian obat', unit:'ICU', time:'5 jam lalu', stage:'verifikasi', tone:'danger', tag:'Prioritas tinggi',
   guard:'Dapat diverifikasi tanpa dependensi'},
  {id:'INS-2026-039', title:'Reaksi transfusi', unit:'IGD', time:'1 hari lalu', stage:'verifikasi', tone:'info', tag:'Perlu telaah',
   guard:'Dapat diverifikasi tanpa dependensi'},
  {id:'INS-2026-038', title:'Keterlambatan diagnostik', unit:'IGD', time:'1 hari lalu', stage:'grading', tone:'warning', tag:'Kuning',
   guard:'Verifikasi selesai ✓'},
  {id:'INS-2026-037', title:'Dokumentasi tidak lengkap', unit:'Bedah', time:'2 hari lalu', stage:'grading', tone:'info', tag:'Hijau',
   guard:'Verifikasi selesai ✓'},
  {id:'INS-2026-034', title:'Jatuh pasien saat transfer', unit:'Melati', time:'4 hari lalu', stage:'investigasi', tone:'danger', tag:'RCA aktif',
   guard:'Grading kuning ✓ • RCA owner ditetapkan'},
  {id:'INS-2026-031', title:'Kesalahan identifikasi sampel', unit:'Lab', time:'6 hari lalu', stage:'investigasi', tone:'warning', tag:'RCA aktif',
   guard:'Grading kuning ✓'},
  {id:'INS-2026-029', title:'Kejadian nyaris cedera obat', unit:'ICU', time:'1 minggu lalu', stage:'investigasi', tone:'info', tag:'Review',
   guard:'Grading hijau ✓'},
  {id:'INS-2026-021', title:'Rekomendasi: double-check obat LASA', unit:'ICU', time:'Berjalan', stage:'monitoring', tone:'success', tag:'Efektif',
   guard:'Rekomendasi & RTL ditetapkan'},
  {id:'INS-2026-018', title:'Rekomendasi: tanda risiko jatuh', unit:'Melati', time:'Berjalan', stage:'monitoring', tone:'warning', tag:'Perlu evaluasi',
   guard:'Rekomendasi ditetapkan, bukti 0/2'}
];

const PROGRAM_ROWS = [
  {id:'PRG-001', nama:'Penurunan angka infeksi luka operasi', sumber:'Rekomendasi Komite Medik', pic:'KSM Bedah', due:'31 Des 2026', progres:72, status:'On track', tone:'success'},
  {id:'PRG-002', nama:'Peningkatan kepatuhan kebersihan tangan', sumber:'RTL Audit PPI', pic:'Komite PPI', due:'15 Jan 2027', progres:48, status:'Perlu perhatian', tone:'warning'},
  {id:'PRG-003', nama:'Perbaikan waktu tunggu rawat jalan', sumber:'Rapat Manajemen', pic:'Kabid Pelayanan', due:'28 Feb 2027', progres:35, status:'Perlu perhatian', tone:'warning'},
  {id:'PRG-004', nama:'Penguatan budaya keselamatan', sumber:'Survey Budaya 2026', pic:'Komite Mutu', due:'30 Jun 2027', progres:20, status:'On track', tone:'success'},
  {id:'PRG-005', nama:'Penutupan RTL keterlambatan pelaporan IKP', sumber:'Rekomendasi Dewas', pic:'Sekretariat PMKP', due:'20 Des 2026', progres:90, status:'Hampir selesai', tone:'success'}
];

const INSIGHTS_UNITS = [
  {n:'ICU', v:62, N:128, D:206, st:'danger', stt:'Di bawah target'},
  {n:'IGD', v:81, N:212, D:262, st:'warning', stt:'Perlu tindak lanjut'},
  {n:'Ranap', v:84, N:392, D:468, st:'warning', stt:'Perlu tindak lanjut'},
  {n:'Bedah', v:79, N:168, D:212, st:'danger', stt:'Di bawah target'},
  {n:'Poli', v:88, N:276, D:314, st:'success', stt:'Tercapai'},
  {n:'Lab', v:92, N:184, D:200, st:'success', stt:'Tercapai'}
];

/* ============================================================
   PANEL RENDERERS
   ============================================================ */
function prioPanel(i){
  const p = PRIO_DETAIL[i];
  return `
  <div class="panel-block"><div class="panel-chips" style="margin-top:0"><span class="chip ${p.status}">${p.statusText}</span></div></div>
  <div class="panel-block"><div class="pb-label">Ringkasan</div><p style="line-height:1.55">${p.body}</p></div>
  <div class="metric-row">${p.facts.map(([k,v])=>`<div class="metric"><span class="m-label">${k}</span><span class="m-value">${v}</span></div>`).join('')}</div>
  <div class="panel-actions">
    <button class="btn btn-primary btn-sm">${icon('plus')} ${p.actions[0]}</button>
    <button class="btn btn-sm">${icon('eye')} ${p.actions[1]}</button>
  </div>
  <div class="panel-note">${icon('lock')} Setiap metrik dapat ditelusuri ke definisi, sumber, dan periode. Tidak ada data pasien pada ringkasan agregat.</div>`;
}
function qualityPanel(i){
  const r = QUALITY_ROWS[i];
  return `
  <div>
    <div class="panel-code">${r.kode} • ${r.kat}</div>
    <h4 class="panel-title">${r.nama}</h4>
    <div class="panel-chips">
      <span class="chip ${r.status}">${r.statusText}</span>
      <span class="chip">Target ${r.target}</span>
      <span class="chip">${r.arah||'↑ lebih tinggi lebih baik'}</span>
    </div>
  </div>
  <div class="metric-row">
    <div class="metric"><span class="m-label">Numerator</span><span class="m-value">${r.n}</span></div>
    <div class="metric"><span class="m-label">Denominator</span><span class="m-value">${r.d}</span></div>
    <div class="metric"><span class="m-label">Capaian</span><span class="m-value">${r.cap}</span></div>
  </div>
  <div class="panel-block"><div class="pb-label">Definisi (${r.versi})</div><div class="formula">${r.formula}</div></div>
  <div class="panel-block"><div class="pb-label">Sumber data</div><div>${r.sumber}</div></div>
  <div class="panel-block"><div class="pb-label">PIC</div><div>${r.pic}</div></div>
  <div class="panel-actions">
    <button class="btn btn-primary btn-sm">${icon('check')} Validasi</button>
    <button class="btn btn-sm">${icon('file')} Riwayat versi</button>
  </div>
  <div class="panel-note">${icon('lock')} Perhitungan resmi diverifikasi server; pratinjau browser hanya sementara. Perubahan formula melalui change control dan versioning.</div>`;
}
function spmPanel(i){
  const r = SPM_ROWS[i];
  return `
  <div class="panel-chips" style="margin-top:0">
    <span class="chip ${r.status}">${r.statusText}</span>
    <span class="chip">Target ${r.target}</span>
    <span class="chip">${r.bukti}</span>
  </div>
  <div class="metric-row">
    <div class="metric"><span class="m-label">Capaian</span><span class="m-value">${r.cap}</span></div>
    <div class="metric"><span class="m-label">RTL</span><span class="m-value">${r.rtl}</span></div>
    <div class="metric"><span class="m-label">Bukti</span><span class="m-value">${r.bukti}</span></div>
  </div>
  <div class="panel-block"><div class="pb-label">Tren bulanan 2026</div>
    <div class="month-grid">${r.months.map((m,idx)=>{
      const cls = m>=r.targetNum ? 'ok' : (m>=r.targetNum-5 ? 'warn' : 'bad');
      return `<div class="month-cell ${cls}" title="Bulan ${idx+1}: ${m}%"><span>${m}</span><small>${['J','F','M','A','M','J','J','A','S','O','N','D'][idx]}</small></div>`;
    }).join('')}</div>
  </div>
  <div class="panel-note">${icon('layers')} SPM memiliki domain dan kewenangan sendiri. Rata-rata persentase bulanan tidak otomatis benar; agregasi mengikuti definisi versi aktif.</div>`;
}
function cpPanel(i){
  const r = CP_ROWS[i];
  return `
  <div class="panel-chips" style="margin-top:0">
    <span class="chip">ICD ${r.icd}</span>
    <span class="chip">CP ${r.versi}</span>
    <span class="chip ${r.status}">${r.statusText}</span>
  </div>
  <div class="panel-block"><div class="pb-label">Capaian audit</div>
    <div class="progress"><i style="width:${r.capNum}%"></i></div>
    <div style="display:flex;justify-content:space-between;font-size:11px;color:var(--muted);margin-top:4px"><span>${r.capaian} kepatuhan</span><span>${r.episode} episode</span></div>
  </div>
  <div class="panel-block"><div class="pb-label">Item audit kunci</div>
    <ul class="check-list">${r.items.map(it=>`<li class="${it.ok?'ok':'no'}">${icon(it.ok?'check':'x','icon-sm')}<span>${it.label}</span></li>`).join('')}</ul>
  </div>
  <div class="panel-actions">
    <button class="btn btn-primary btn-sm">${icon('plus')} Mulai audit episode</button>
    <button class="btn btn-sm">${icon('alert')} Lihat deviasi</button>
  </div>
  <div class="panel-note">${icon('lock')} State audit per diagnosis terisolasi. Perpindahan A→B→A tidak membawa data diagnosis sebelumnya; respons lama diabaikan.</div>`;
}
function patientPanel(i){
  const p = PATIENT_ROWS[i];
  return `
  <div class="panel-chips" style="margin-top:0">
    <span class="chip info">${icon('lock')} PHI disamarkan</span>
    <span class="chip">${p.status}</span>
  </div>
  <div class="panel-block"><div class="pb-label">Identitas</div>
    <div class="kv-list">
      <div class="kv"><span>No. RM</span><strong>${p.rm}</strong></div>
      <div class="kv"><span>Pasien</span><strong>${p.inisial}</strong></div>
      <div class="kv"><span>Unit terakhir</span><strong>${p.unit}</strong></div>
    </div>
  </div>
  <div class="panel-block"><div class="pb-label">Episode (${p.episodes.length})</div>
    <ul class="ep-list">${p.episodes.map(e=>`<li><span class="ep-date">${e.date}</span><span class="ep-name">${e.name}</span><span class="chip">${e.status}</span></li>`).join('')}</ul>
  </div>
  <div class="panel-actions">
    <button class="btn btn-primary btn-sm">${icon('file')} Buka episode</button>
    <button class="btn btn-sm">${icon('clock')} Riwayat akses</button>
  </div>
  <div class="panel-note">${icon('lock')} PHI tidak disimpan di URL, log, atau cache persisten. Detail episode dimuat lazy sesuai izin.</div>`;
}
function programPanel(i){
  const r = PROGRAM_ROWS[i];
  return `
  <div class="panel-chips" style="margin-top:0">
    <span class="chip ${r.tone}">${r.status}</span>
    <span class="chip">Tenggat ${r.due}</span>
  </div>
  <div class="panel-block"><div class="pb-label">Progres</div>
    <div class="progress ${r.tone==='warning'?'warn':''}"><i style="width:${r.progres}%"></i></div>
    <div style="font-size:11px;color:var(--muted);margin-top:4px">${r.progres}% • PIC ${r.pic}</div>
  </div>
  <div class="panel-block"><div class="pb-label">Alur program</div>
    <ol class="step-list">
      <li>Usulan &amp; sumber masalah</li>
      <li>Persetujuan</li>
      <li>Pelaksanaan</li>
      <li>Monitoring</li>
      <li>Evaluasi efektivitas</li>
      <li>Penutupan berbasis bukti</li>
    </ol>
  </div>
  <div class="panel-actions">
    <button class="btn btn-primary btn-sm">${icon('plus')} Tambah aktivitas</button>
    <button class="btn btn-sm">${icon('file')} Bukti</button>
  </div>
  <div class="panel-note">${icon('check')} Program tidak ditutup otomatis tanpa bukti dan evaluasi efektivitas sesuai kriteria resmi.</div>`;
}
function safetyPanel(item){
  const nextStage = SAFETY_STAGES[SAFETY_STAGES.indexOf(item.stage) + 1];
  const canAdvance = !!nextStage && (item.stage === 'verifikasi' || item.stage === 'grading' || item.stage === 'investigasi');
  return `
  <div class="panel-chips" style="margin-top:0">
    <span class="chip ${item.tone}">${item.tag}</span>
    <span class="chip">${SAFETY_STAGE_LABEL[item.stage]}</span>
    <span class="chip">${item.unit}</span>
  </div>
  <div class="panel-block"><div class="pb-label">Kasus</div><h4 class="panel-title" style="font-size:13px">${item.title}</h4></div>
  <div class="panel-block"><div class="pb-label">Guard transisi</div>
    <div class="formula">${item.guard}</div>
    <p style="font-size:11px;color:var(--muted);margin-top:6px">Transisi status resmi divalidasi server. UI tidak dapat memaksa transisi ilegal.</p>
  </div>
  <div class="panel-block"><div class="pb-label">Alur</div>
    <ol class="step-list">
      <li>Verifikasi laporan</li>
      <li>Klasifikasi &amp; grading</li>
      <li>Investigasi / RCA sesuai kewenangan</li>
      <li>Rekomendasi &amp; monitoring efektivitas</li>
    </ol>
  </div>
  <div class="panel-actions">
    ${canAdvance
      ? `<button class="btn btn-primary btn-sm" data-wf-advance="${item.id}" data-wf-next="${nextStage}">${icon('arrowRight')} Lanjut ke ${SAFETY_STAGE_LABEL[nextStage]}</button>`
      : `<button class="btn btn-primary btn-sm" disabled>${icon('check')} Evaluasi efektivitas</button>`}
    <button class="btn btn-sm">${icon('file')} Lihat bukti</button>
  </div>
  <div class="panel-note">${icon('shield')} Just culture: investigasi berfokus pada sistem, bukan mencari kesalahan individu. Tidak ada auto-assign blame.</div>`;
}

/* ============================================================
   VIEWS
   ============================================================ */
function viewDashboard(){
  const vals=[72,75,74,78,80,79,82,84,83,86,85,88];
  const labels=['Jan','Feb','Mar','Apr','Mei','Jun','Jul','Agu','Sep','Okt','Nov','Des'];
  return {
    crumb:['Dashboard'],
    title:'Dashboard',
    subtitle:'Ringkasan prioritas • Role: PMKP • Data per 12 Des 2026',
    pattern:'Command Center',
    tabs:['Ringkasan','Prioritas Saya','Tren','Keputusan'],
    contextHTML:`
      <div class="field"><label for="dashPeriod">Periode</label><select id="dashPeriod"><option>Desember 2026</option><option>November 2026</option><option>Triwulan IV 2026</option></select></div>
      <div class="field"><label for="dashUnit">Unit</label><select id="dashUnit"><option>Semua Unit</option><option>Rawat Inap</option><option>ICU</option><option>IGD</option></select></div>
      <div class="field search-field">${icon('search')}<input placeholder="Cari indikator, insiden, atau RTL…" aria-label="Cari"></div>`,
    actionsHTML:`
      <button class="btn btn-ghost" data-action="refresh">${icon('refresh')} Segarkan</button>
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor ringkasan</button>
      <button class="btn btn-primary" data-action="new">${icon('plus')} Tindakan</button>`,
    canvasHTML:`
      <section class="kpis">
        ${KPI_DATA.map(k=>kpiCard(k)).join('')}
      </section>
      <div class="dash-grid">
        <div class="col">
          <section class="card">
            <div class="card-head"><div><h2>Prioritas &amp; tenggat</h2><div class="sub">Diurutkan berdasarkan risiko dan SLA</div></div><button class="link">Lihat semua</button></div>
            <ul class="prio-list">
              ${PRIO_DETAIL.map((p,i)=>`<li><button class="prio ${i===0?'selected':''}" data-prio="${i}">
                <span class="prio-dot ${p.status}"></span>
                <div class="prio-body">
                  <div class="prio-title">${p.title} <span class="chip ${p.status}">${p.statusText}</span></div>
                  <div class="prio-meta">${p.metaShort}</div>
                </div>
                ${icon('chevronRight','icon-sm')}
              </button></li>`).join('')}
            </ul>
          </section>
          <section class="card">
            <div class="card-head">
              <div><h2>Tren capaian indikator mutu</h2><div class="sub">Rata-rata 12 indikator prioritas • 2026</div></div>
              <div class="field" style="height:28px"><select style="font-size:11px" aria-label="Kategori"><option>IKP</option><option>INM</option><option>IMP-RS</option></select></div>
            </div>
            ${areaChart(vals, labels, {ariaLabel:'Tren capaian indikator 2026'})}
            <div class="chart-note">Angka adalah capaian rata-rata berbobot sesuai definisi; hover titik untuk nilai. Tabel data alternatif tersedia di Analitik.</div>
          </section>
        </div>
        <div class="col">
          <section class="card">
            <div class="card-head"><h2>Antrean tindakan</h2><button class="link">Lihat semua</button></div>
            <div class="queue">
              <div class="queue-item"><span class="avatar">SK</span><div class="q-body"><div class="q-title">Validasi capaian IKP Desember</div><div class="q-meta">Sekretariat PMKP • batas 14 Des</div></div><span class="chip warning">9</span></div>
              <div class="queue-item"><span class="avatar">KM</span><div class="q-body"><div class="q-title">RCA insiden jatuh pasien</div><div class="q-meta">Komite Mutu • 2 hari</div></div><span class="chip danger">1</span></div>
              <div class="queue-item"><span class="avatar">PP</span><div class="q-body"><div class="q-title">Tindak lanjut kebersihan tangan ICU</div><div class="q-meta">Komite PPI • jatuh tempo 18 Des</div></div><span class="chip warning">1</span></div>
              <div class="queue-item"><span class="avatar">KB</span><div class="q-body"><div class="q-title">Review RTL keterlambatan laporan</div><div class="q-meta">Kabid Pelayanan • lewat tenggat</div></div><span class="chip danger">2</span></div>
            </div>
          </section>
          <section class="card">
            <div class="card-head"><h2>Kesiapan data</h2><span class="sub">ringkasan per domain</span></div>
            <div class="ready-row"><div class="ready-head"><span>Logbook mutu</span><span>84%</span></div><div class="progress"><i style="width:84%"></i></div></div>
            <div class="ready-row"><div class="ready-head"><span>Bukti RTL</span><span>71%</span></div><div class="progress warn"><i style="width:71%"></i></div></div>
            <div class="ready-row"><div class="ready-head"><span>Data realcost</span><span>63%</span></div><div class="progress warn"><i style="width:63%"></i></div></div>
            <div class="ready-row" style="margin-bottom:0"><div class="ready-head"><span>Validasi triwulan</span><span>92%</span></div><div class="progress success"><i style="width:92%"></i></div></div>
            <div class="chart-note">Persentase adalah kelengkapan administrasi, bukan capaian klinis. Data kosong tidak diterjemahkan menjadi 0 atau 100%.</div>
          </section>
        </div>
      </div>`,
    panelTitle:'Detail prioritas',
    panelHTML: prioPanel(0),
    onMount(canvas, panel){
      canvas.querySelectorAll('.prio').forEach(el=>{
        el.addEventListener('click',()=>{
          canvas.querySelectorAll('.prio').forEach(x=>x.classList.remove('selected'));
          el.classList.add('selected');
          const pb = panel.querySelector('.panel-body');
          if(pb) pb.innerHTML = prioPanel(+el.dataset.prio);
          panel.querySelector('.panel-head h3').textContent = 'Detail prioritas';
          setPanel(true);
        });
      });
    }
  };
}

function viewQuality(){
  let sortKey = 'kode', sortDir = 1;
  let filterKat = 'Semua';
  let searchTerm = '';
  let selected = new Set();
  const allKats = ['Semua','IKP','INM','IMP-RS','IMP-Unit'];

  function getRows(){
    let rows = QUALITY_ROWS.slice();
    if(filterKat !== 'Semua') rows = rows.filter(r=>r.kat === filterKat);
    if(searchTerm) rows = rows.filter(r=>r.kode.toLowerCase().includes(searchTerm) || r.nama.toLowerCase().includes(searchTerm));
    rows.sort((a,b)=>{
      const av = a[sortKey], bv = b[sortKey];
      if(av < bv) return -1 * sortDir;
      if(av > bv) return 1 * sortDir;
      return 0;
    });
    return rows;
  }

  function tableHTML(){
    const rows = getRows();
    if(rows.length === 0){
      return filteredEmptyHTML();
    }
    return `
    <div class="table-wrap">
      <table>
        <thead><tr>
          <th style="width:32px"><button class="checkbox" aria-label="Pilih semua" data-check-all>${icon('check','icon-sm')}</button></th>
          <th class="sortable" data-sort="kode" aria-sort="${sortKey==='kode'?(sortDir===1?'ascending':'descending'):'none'}">Kode<span class="sort-ind">${sortKey==='kode'?(sortDir===1?'▲':'▼'):'⇅'}</span></th>
          <th class="sortable" data-sort="nama" aria-sort="${sortKey==='nama'?(sortDir===1?'ascending':'descending'):'none'}">Indikator<span class="sort-ind">${sortKey==='nama'?(sortDir===1?'▲':'▼'):'⇅'}</span></th>
          <th>Kategori</th>
          <th class="num sortable" data-sort="n" aria-sort="${sortKey==='n'?(sortDir===1?'ascending':'descending'):'none'}">Numerator<span class="sort-ind">${sortKey==='n'?(sortDir===1?'▲':'▼'):'⇅'}</span></th>
          <th class="num sortable" data-sort="d" aria-sort="${sortKey==='d'?(sortDir===1?'ascending':'descending'):'none'}">Denominator<span class="sort-ind">${sortKey==='d'?(sortDir===1?'▲':'▼'):'⇅'}</span></th>
          <th class="num sortable" data-sort="capNum" aria-sort="${sortKey==='capNum'?(sortDir===1?'ascending':'descending'):'none'}">Capaian<span class="sort-ind">${sortKey==='capNum'?(sortDir===1?'▲':'▼'):'⇅'}</span></th>
          <th>Target</th>
          <th>Status</th>
          <th>PIC</th>
        </tr></thead>
        <tbody>
          ${rows.map(r=>`<tr data-ind="${r.kode}" class="clickable ${selected.has(r.kode)?'checked':''}">
            <td><button class="checkbox" aria-label="Pilih ${r.kode}" aria-checked="${selected.has(r.kode)?'true':'false'}" data-check="${r.kode}">${icon('check','icon-sm')}</button></td>
            <td class="mono">${r.kode}</td>
            <td><strong style="font-weight:650">${r.nama}</strong></td>
            <td><span class="chip">${r.kat}</span></td>
            <td class="num">${r.n}</td>
            <td class="num">${r.d}</td>
            <td class="num"><strong>${r.cap}</strong></td>
            <td>${r.target}</td>
            <td><span class="chip ${r.status}">${r.statusText}</span></td>
            <td>${r.pic}</td>
          </tr>`).join('')}
        </tbody>
      </table>
    </div>
    <div class="table-foot">
      <span>Menampilkan ${rows.length} dari 84 indikator • Data per 12 Des 2026 ${selected.size>0?`• ${selected.size} dipilih`:''}</span>
      <div style="display:flex;gap:6px">
        ${selected.size>0?`<button class="btn btn-primary btn-sm" data-batch-validate>${icon('check')} Validasi ${selected.size}</button>`:''}
        <button class="link">Muat berikutnya (cursor)</button>
      </div>
    </div>`;
  }

  function panelFor(id){
    const r = QUALITY_ROWS.find(x=>x.kode===id);
    return r ? qualityPanel(QUALITY_ROWS.indexOf(r)) : '';
  }

  return {
    crumb:['Peningkatan Mutu dan Keselamatan Pasien','Indikator Mutu'],
    title:'Indikator Mutu PMKP',
    subtitle:'Profil, logbook, capaian dan validasi • data sintetis',
    pattern:'Spreadsheet + Workflow + Analytical',
    tabs:['Profil Indikator','Logbook','Monitoring Pelaporan','Hasil Capaian','Validasi'],
    contextHTML:`
      <div class="field"><label for="qPeriod">Periode</label><select id="qPeriod"><option>Desember 2026</option><option>November 2026</option><option>Triwulan IV 2026</option></select></div>
      <div class="field"><label for="qUnit">Unit</label><select id="qUnit"><option>Semua Unit</option><option>ICU</option><option>IGD</option><option>Rawat Inap</option></select></div>
      <div class="chips" role="group" aria-label="Filter kategori">${allKats.map(k=>`<button class="chip-btn ${k==='Semua'?'active':''}" data-kat="${k}">${k}</button>`).join('')}</div>
      <div class="field search-field">${icon('search')}<input id="qSearch" placeholder="Cari kode atau indikator…" aria-label="Cari indikator"></div>`,
    actionsHTML:`
      <button class="btn btn-primary" data-action="new">${icon('plus')} Input capaian</button>
      <button class="btn" data-action="validate">${icon('check')} Validasi</button>
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor</button>`,
    canvasHTML:`
      <div id="qBanner"></div>
      <div id="qTable">${tableHTML()}</div>
      <div class="banner warning">${icon('alert')}<div><strong>Batas domain.</strong> SPM/SPO manajemen tidak ditampilkan sebagai tab PMKP. Workspace SPM berdiri sendiri di Manajemen Rumah Sakit.</div></div>`,
    panelTitle:'Detail indikator',
    panelHTML: qualityPanel(0),
    onMount(canvas, panel){
      const tableWrap = canvas.querySelector('#qTable');
      const banner = canvas.querySelector('#qBanner');
      const refresh = ()=>{
        tableWrap.innerHTML = tableHTML();
        bindTable();
        if(state.sim === 'filtered-empty' && getRows().length === 0){
          banner.innerHTML = '';
        }
      };
      const bindTable = ()=>{
        tableWrap.querySelectorAll('[data-sort]').forEach(th=>{
          th.addEventListener('click',()=>{
            const k = th.dataset.sort;
            if(sortKey === k) sortDir *= -1;
            else { sortKey = k; sortDir = 1; }
            refresh();
          });
        });
        tableWrap.querySelectorAll('tr[data-ind]').forEach(tr=>{
          tr.addEventListener('click', e=>{
            if(e.target.closest('[data-check]')) return;
            tableWrap.querySelectorAll('tr[data-ind]').forEach(x=>x.classList.remove('selected'));
            tr.classList.add('selected');
            const kode = tr.dataset.ind;
            const pb = panel.querySelector('.panel-body');
            if(pb) pb.innerHTML = panelFor(kode);
            panel.querySelector('.panel-head h3').textContent = kode + ' • Detail';
            setPanel(true);
            history.replaceState(null,'', '#/quality/' + kode);
          });
        });
        tableWrap.querySelectorAll('[data-check]').forEach(b=>{
          b.addEventListener('click', e=>{
            e.stopPropagation();
            const k = b.dataset.check;
            if(selected.has(k)) selected.delete(k); else selected.add(k);
            refresh();
          });
        });
        const allBtn = tableWrap.querySelector('[data-check-all]');
        if(allBtn){
          allBtn.addEventListener('click', e=>{
            e.stopPropagation();
            if(selected.size === getRows().length) selected.clear();
            else getRows().forEach(r=>selected.add(r.kode));
            refresh();
          });
        }
        tableWrap.querySelectorAll('[data-batch-validate]').forEach(b=>{
          b.addEventListener('click', ()=>{
            toast(`Validasi batch: ${selected.size} indikator dikirim. Menunggu otorisasi server.`, 'success');
            selected.clear();
            refresh();
          });
        });
        tableWrap.querySelectorAll('[data-filter-reset]').forEach(b=>{
          b.addEventListener('click', ()=>{
            filterKat = 'Semua'; searchTerm = '';
            canvas.querySelectorAll('[data-kat]').forEach(x=>x.classList.toggle('active', x.dataset.kat==='Semua'));
            const s = canvas.querySelector('#qSearch'); if(s) s.value='';
            refresh();
          });
        });
      };
      bindTable();
      canvas.querySelectorAll('[data-kat]').forEach(b=>{
        b.addEventListener('click', ()=>{
          filterKat = b.dataset.kat;
          canvas.querySelectorAll('[data-kat]').forEach(x=>x.classList.toggle('active', x===b));
          refresh();
        });
      });
      const search = canvas.querySelector('#qSearch');
      if(search){
        let timer = null;
        search.addEventListener('input', ()=>{
          clearTimeout(timer);
          timer = setTimeout(()=>{ searchTerm = search.value.trim().toLowerCase(); refresh(); }, 250);
        });
      }
      // Apply sim state
      if(state.sim === 'error'){
        tableWrap.innerHTML = errorStateHTML({title:'Gagal memuat daftar indikator', desc:'Koneksi ke backend terputus. Menampilkan state error.'});
      }
      if(state.sim === 'unauthorized'){
        tableWrap.innerHTML = unauthStateHTML();
      }
      if(state.sim === 'filtered-empty'){
        filterKat = 'IMP-Unit'; searchTerm = 'tidak-ada';
        refresh();
      }
    }
  };
}

function viewSPM(){
  function tableHTML(){
    return `
    <div class="table-wrap">
      <table>
        <thead><tr>
          <th>Standar / Indikator SPM</th><th>Target</th><th class="num">Capaian Tahunan</th><th>Status</th><th>Bukti</th><th>RTL</th>
        </tr></thead>
        <tbody>
          ${SPM_ROWS.map((r,i)=>`<tr data-spm="${r.id}" class="clickable ${i===0?'selected':''}">
            <td><strong style="font-weight:650">${r.nama}</strong></td>
            <td>${r.target}</td>
            <td class="num"><strong>${r.cap}</strong></td>
            <td><span class="chip ${r.status}">${r.statusText}</span></td>
            <td>${r.bukti}</td>
            <td>${r.rtl}</td>
          </tr>`).join('')}
        </tbody>
      </table>
    </div>
    <div class="table-foot">
      <span>Menampilkan 6 dari 6 standar SPM • Tahun 2026</span>
      <span>Agregasi tahunan mengikuti definisi versi aktif</span>
    </div>`;
  }
  return {
    crumb:['Manajemen Rumah Sakit','Pengembangan dan Pengendalian Mutu'],
    title:'SPM dan SPO Manajemen',
    subtitle:'Workspace terpisah dari PMKP • data sintetis',
    pattern:'Spreadsheet + Analytical + Document Evidence',
    tabs:['SPM','SPO','Gap Analysis','RTL'],
    contextHTML:`
      <div class="field"><label for="spmYear">Tahun</label><select id="spmYear"><option>2026</option><option>2025</option></select></div>
      <div class="field"><label for="spmService">Jenis Layanan</label><select id="spmService"><option>Semua Layanan</option><option>Rawat Inap</option><option>ICU</option><option>IGD</option><option>Bedah</option></select></div>
      <div class="field"><label for="spmUnit">Unit</label><select id="spmUnit"><option>Semua Unit</option><option>Rawat Inap</option><option>ICU</option></select></div>
      <div class="field search-field">${icon('search')}<input placeholder="Cari standar SPM…" aria-label="Cari standar"></div>`,
    actionsHTML:`
      <button class="btn btn-primary" data-action="new">${icon('plus')} Input data SPM</button>
      <button class="btn" data-action="spo">${icon('file')} Lihat SPO</button>
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor</button>`,
    canvasHTML:`
      <div class="banner info">${icon('layers')}<div><strong>Domain terpisah dari PMKP.</strong> SPM dan SPO dikelola Manajemen Rumah Sakit. Workspace ini tidak muncul sebagai tab pada Indikator Mutu PMKP; URL lama tetap menjadi alias kompatibel.</div></div>
      <div id="spmTable">${tableHTML()}</div>`,
    panelTitle:'Detail SPM',
    panelHTML: spmPanel(0),
    onMount(canvas, panel){
      const wrap = canvas.querySelector('#spmTable');
      wrap.querySelectorAll('tr[data-spm]').forEach(tr=>{
        tr.addEventListener('click',()=>{
          wrap.querySelectorAll('tr[data-spm]').forEach(x=>x.classList.remove('selected'));
          tr.classList.add('selected');
          const r = SPM_ROWS.find(x=>x.id===tr.dataset.spm);
          const pb = panel.querySelector('.panel-body');
          if(pb && r) pb.innerHTML = spmPanel(SPM_ROWS.indexOf(r));
          setPanel(true);
          history.replaceState(null,'', '#/spm/' + tr.dataset.spm);
        });
      });
    }
  };
}

function viewClinicalPathway(){
  function listHTML(){
    return CP_ROWS.map((r,i)=>`<button class="cp-item ${i===0?'selected':''}" data-cp="${r.id}">
      <div class="cp-main">
        <strong>${r.diag}</strong>
        <span class="chip">ICD ${r.icd}</span>
        <span class="chip">CP ${r.versi}</span>
      </div>
      <div class="cp-meta">${r.episode} episode • capaian ${r.capaian}</div>
      <span class="chip ${r.status}">${r.statusText}</span>
      ${icon('chevronRight','icon-sm')}
    </button>`).join('');
  }
  return {
    crumb:['Peningkatan Kinerja Klinis','Audit Clinical Pathway'],
    title:'Audit Clinical Pathway',
    subtitle:'Daftar diagnosis, versi CP & audit episode • data sintetis',
    pattern:'Split + Workflow + Analytical',
    tabs:['Daftar Diagnosis','Audit Episode','Deviasi','Hasil Capaian'],
    contextHTML:`
      <div class="field"><label for="cpPeriod">Periode</label><select id="cpPeriod"><option>Desember 2026</option><option>November 2026</option></select></div>
      <div class="field"><label for="cpUnit">Unit</label><select id="cpUnit"><option>Semua Unit</option><option>Rawat Inap</option><option>ICU</option><option>Bedah</option></select></div>
      <div class="field search-field">${icon('search')}<input placeholder="Cari diagnosis atau ICD…" aria-label="Cari diagnosis"></div>`,
    actionsHTML:`
      <button class="btn btn-primary" data-action="new">${icon('plus')} Audit baru</button>
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor</button>`,
    canvasHTML:`
      <section class="card">
        <div class="card-head">
          <div><h2>Daftar diagnosis</h2><div class="sub">5 diagnosis aktif • CP berversi • state per diagnosis terisolasi</div></div>
          <span class="chip brand">Split</span>
        </div>
        <div class="cp-list" id="cpList">${listHTML()}</div>
      </section>
      <div class="banner info">${icon('alert')}<div><strong>Isolasi state.</strong> Perpindahan diagnosis A→B→A tidak boleh membawa data episode diagnosis sebelumnya. Respons lama diabaikan saat konteks berubah.</div></div>`,
    panelTitle:'Detail Clinical Pathway',
    panelHTML: cpPanel(0),
    onMount(canvas, panel){
      const list = canvas.querySelector('#cpList');
      const bind = ()=>{
        list.querySelectorAll('.cp-item').forEach(btn=>{
          btn.addEventListener('click', ()=>{
            list.querySelectorAll('.cp-item').forEach(x=>x.classList.remove('selected'));
            btn.classList.add('selected');
            const id = btn.dataset.cp;
            const idx = CP_ROWS.findIndex(x=>x.id===id);
            const pb = panel.querySelector('.panel-body');
            if(pb && idx>=0) pb.innerHTML = cpPanel(idx);
            setPanel(true);
            history.replaceState(null,'', '#/clinical-pathway/' + id);
          });
        });
      };
      bind();
      // Support deep-link: preset selected from URL
      if(state.sub){
        const btn = list.querySelector(`[data-cp="${state.sub}"]`);
        if(btn){
          list.querySelectorAll('.cp-item').forEach(x=>x.classList.remove('selected'));
          btn.classList.add('selected');
          const idx = CP_ROWS.findIndex(x=>x.id===state.sub);
          if(idx>=0){
            const pb = panel.querySelector('.panel-body');
            if(pb) pb.innerHTML = cpPanel(idx);
          }
        }
      }
    }
  };
}

function viewPatientDirectory(){
  function tableHTML(){
    return `
    <div class="table-wrap">
      <table>
        <thead><tr>
          <th>No. RM</th><th>Pasien</th><th>Unit terakhir</th><th class="num">Episode</th><th>Kunjungan terakhir</th><th>Status</th>
        </tr></thead>
        <tbody>
          ${PATIENT_ROWS.map((p,i)=>`<tr data-patient="${p.id}" class="clickable ${i===0?'selected':''}">
            <td class="mono">${p.rm}</td>
            <td><strong style="font-weight:650">${p.inisial}</strong></td>
            <td>${p.unit}</td>
            <td class="num">${p.episode}</td>
            <td>${p.last}</td>
            <td><span class="chip ${p.status==='Aktif'?'success':''}">${p.status}</span></td>
          </tr>`).join('')}
        </tbody>
      </table>
    </div>
    <div class="table-foot">
      <span>Menampilkan 1–5 dari 12.480 pasien (sintetis)</span>
      <button class="link">Muat berikutnya (cursor)</button>
    </div>`;
  }
  return {
    crumb:['Register Pasien','Direktori Pasien'],
    title:'Direktori Pasien',
    subtitle:'Daftar searchable & episode terpisah • PHI disamarkan • data sintetis',
    pattern:'Split + Spreadsheet',
    tabs:['Direktori','Episode','Deteksi Duplikasi'],
    contextHTML:`
      <div class="field"><label for="pUnit">Unit</label><select id="pUnit"><option>Semua Unit</option><option>Rawat Inap</option><option>ICU</option><option>IGD</option></select></div>
      <div class="field"><label for="pStatus">Status</label><select id="pStatus"><option>Semua Status</option><option>Aktif</option><option>Selesai</option></select></div>
      <div class="field search-field">${icon('search')}<input placeholder="Cari No. RM atau inisial…" aria-label="Cari pasien"></div>`,
    actionsHTML:`
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor terbatas</button>
      <button class="btn" data-action="audit">${icon('clock')} Riwayat akses</button>`,
    canvasHTML:`
      <div class="banner info">${icon('lock')}<div><strong>PHI dilindungi.</strong> Daftar memakai projection kolom terbatas dan cursor pagination; detail episode dimuat lazy. URL memakai ID opaque (bukan No. RM).</div></div>
      <div id="pTable">${tableHTML()}</div>`,
    panelTitle:'Detail pasien',
    panelHTML: patientPanel(0),
    onMount(canvas, panel){
      const wrap = canvas.querySelector('#pTable');
      wrap.querySelectorAll('tr[data-patient]').forEach(tr=>{
        tr.addEventListener('click', ()=>{
          wrap.querySelectorAll('tr[data-patient]').forEach(x=>x.classList.remove('selected'));
          tr.classList.add('selected');
          const idx = PATIENT_ROWS.findIndex(x=>x.id===tr.dataset.patient);
          const pb = panel.querySelector('.panel-body');
          if(pb && idx>=0) pb.innerHTML = patientPanel(idx);
          setPanel(true);
          history.replaceState(null,'', '#/patient-directory/' + tr.dataset.patient);
        });
      });
      if(state.sub){
        const tr = wrap.querySelector(`[data-patient="${state.sub}"]`);
        if(tr) tr.click();
      }
    }
  };
}

function viewSafety(){
  function boardHTML(){
    return SAFETY_STAGES.map(stage=>{
      const items = SAFETY_ITEMS.filter(x=>x.stage===stage);
      return `<div class="col-card" data-stage="${stage}">
        <div class="col-head"><span>${SAFETY_STAGE_LABEL[stage]}</span><span class="count">${items.length}</span></div>
        ${items.map(it=>`<button class="wf-card ${it.id==='INS-2026-041'?'selected':''}" data-wf="${it.id}">
          <div class="wc-title">${it.title}</div>
          <div class="wc-meta"><span class="mono">${it.id}</span><span>${it.unit}</span><span>${it.time}</span></div>
          <div class="wc-meta"><span class="chip ${it.tone}">${it.tag}</span></div>
        </button>`).join('')}
      </div>`;
    }).join('');
  }
  return {
    crumb:['Peningkatan Mutu dan Keselamatan Pasien','Keselamatan Pasien'],
    title:'Keselamatan Pasien dan Budaya',
    subtitle:'Antrean laporan, investigasi & monitoring • data sintetis',
    pattern:'Workflow + Split + Document Evidence',
    tabs:['Antrean Laporan','Investigasi & RCA','Rekomendasi','Monitoring'],
    contextHTML:`
      <div class="field"><label for="sfPeriod">Periode</label><select id="sfPeriod"><option>Desember 2026</option><option>November 2026</option></select></div>
      <div class="field"><label for="sfUnit">Unit</label><select id="sfUnit"><option>Semua Unit</option><option>ICU</option><option>IGD</option><option>Rawat Inap</option></select></div>
      <div class="field"><label for="sfType">Jenis Insiden</label><select id="sfType"><option>Semua Jenis</option><option>Medikasi</option><option>Jatuh</option><option>Transfusi</option></select></div>`,
    actionsHTML:`
      <button class="btn btn-primary" data-action="new">${icon('plus')} Lapor insiden</button>
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor</button>`,
    canvasHTML:`
      <div class="banner warning">${icon('shield')}<div><strong>Just culture.</strong> Antrean ini tidak untuk ranking individu. Investigasi berfokus pada sistem; transisi status resmi divalidasi server, bukan drag-drop bebas.</div></div>
      <div class="board" id="safetyBoard">${boardHTML()}</div>`,
    panelTitle:'Tata kelola keselamatan',
    panelHTML: safetyPanel(SAFETY_ITEMS[0]),
    onMount(canvas, panel){
      const board = canvas.querySelector('#safetyBoard');
      const bind = ()=>{
        board.querySelectorAll('.wf-card').forEach(c=>{
          c.addEventListener('click', ()=>{
            board.querySelectorAll('.wf-card').forEach(x=>x.classList.remove('selected'));
            c.classList.add('selected');
            const item = SAFETY_ITEMS.find(x=>x.id===c.dataset.wf);
            if(!item) return;
            const pb = panel.querySelector('.panel-body');
            if(pb) pb.innerHTML = safetyPanel(item);
            panel.querySelector('.panel-head h3').textContent = item.id;
            setPanel(true);
            bindAdvance();
          });
        });
      };
      const bindAdvance = ()=>{
        const btn = panel.querySelector('[data-wf-advance]');
        if(!btn) return;
        btn.addEventListener('click', ()=>{
          const id = btn.dataset.wfAdvance;
          const nextStage = btn.dataset.wfNext;
          const item = SAFETY_ITEMS.find(x=>x.id===id);
          if(!item) return;
          // Guard check (simulasi server-side)
          if(item.stage === 'verifikasi' && nextStage === 'grading'){
            // allowed
          } else if(item.stage === 'grading' && nextStage === 'investigasi'){
            // allowed
          } else if(item.stage === 'investigasi' && nextStage === 'monitoring'){
            if(item.id === 'INS-2026-029'){
              toast('Transisi ditolak: rekomendasi & RTL belum ditetapkan.', 'danger');
              return;
            }
          } else {
            toast('Transisi ditolak: guard tidak terpenuhi.', 'danger');
            return;
          }
          item.stage = nextStage;
          toast(`Transisi ${id} → ${SAFETY_STAGE_LABEL[nextStage]} (disimulasikan)`, 'success');
          board.innerHTML = boardHTML();
          bind();
          board.querySelector(`[data-wf="${id}"]`)?.click();
        });
      };
      bind();
      if(state.sub){
        board.querySelector(`[data-wf="${state.sub}"]`)?.click();
      } else {
        bindAdvance();
      }
    }
  };
}

function viewNara(){
  return {
    crumb:['NARA AI'],
    title:'NARA AI',
    subtitle:'Deterministik dulu, LLM hanya bila perlu • output berlabel • data sintetis',
    pattern:'Document Evidence + Analytical',
    tabs:['Tanya','Riwayat','Sumber'],
    contextHTML:`
      <div class="field"><label for="naraCtx">Konteks</label><select id="naraCtx"><option>Indikator Mutu</option><option>Keselamatan Pasien</option><option>SPM</option></select></div>
      <div class="field"><label for="naraUnit">Unit</label><select id="naraUnit"><option>Semua Unit</option><option>ICU</option><option>IGD</option></select></div>
      <div class="field"><label for="naraPeriod">Periode</label><select id="naraPeriod"><option>Triwulan III 2026</option><option>Desember 2026</option></select></div>`,
    actionsHTML:`
      <button class="btn btn-ghost" data-action="clear">${icon('refresh')} Bersihkan konteks</button>`,
    canvasHTML:`
      <section class="card nara-card">
        <div class="chat">
          <div class="msg user">
            <span class="avatar">PM</span>
            <div class="bubble">Berapa capaian IKP Triwulan III 2026?</div>
          </div>
          <div class="msg">
            <span class="avatar">N</span>
            <div class="bubble">
              <div class="badge-row"><span class="chip success">${icon('zap')} Deterministik • Rust engine</span><span class="chip">0 panggilan LLM</span></div>
              <p>Capaian rata-rata 12 indikator prioritas <strong>84,6%</strong> (target 85%). Dua indikator di bawah target: kepatuhan kebersihan tangan ICU (62%) dan waktu tanggap SC (88,4% terhadap target 90%).</p>
              <table class="mini-table">
                <thead><tr><th>Indikator</th><th class="num">Capaian</th><th class="num">Target</th></tr></thead>
                <tbody>
                  <tr><td>Kebersihan tangan ICU</td><td class="num">62%</td><td class="num">≥ 85%</td></tr>
                  <tr><td>Waktu tanggap SC</td><td class="num">88,4%</td><td class="num">≥ 90%</td></tr>
                  <tr><td>Kepatuhan APD</td><td class="num">96,5%</td><td class="num">≥ 90%</td></tr>
                </tbody>
              </table>
              <div class="chat-source">Sumber: ringkasan IKP Q3 2026 • revisi 2026-10-01 • dihitung ulang server</div>
            </div>
          </div>
          <div class="msg user">
            <span class="avatar">PM</span>
            <div class="bubble">Buat draf narasi untuk laporan mutu Triwulan III.</div>
          </div>
          <div class="msg">
            <span class="avatar">N</span>
            <div class="bubble">
              <div class="badge-row"><span class="chip warning">${icon('sparkles')} LLM • draf</span><span class="chip">Perlu review manusia</span></div>
              <p>Pada Triwulan III 2026, capaian indikator mutu prioritas menunjukkan tren perbaikan dibanding Triwulan II. Sebanyak 10 dari 12 indikator mencapai target, sementara kepatuhan kebersihan tangan ICU dan waktu tanggap operasi SC masih memerlukan tindak lanjut terarah.</p>
              <div class="chat-source">Sumber: Ringkasan IKP Q3, Logbook PPI, RTL 2026</div>
            </div>
          </div>
        </div>
        <div class="ctx-chips">
          <span class="chip brand">Konteks: Indikator Mutu</span>
          <span class="chip">Unit: Semua</span>
          <span class="chip">Periode: Q3 2026</span>
        </div>
        <form class="chat-input" id="naraForm">
          ${icon('sparkles')}
          <input placeholder="Tanya NARA… (mis. tren infeksi, capaian unit, draf narasi)" aria-label="Pertanyaan NARA">
          <button type="submit" class="btn btn-primary btn-sm">${icon('arrowRight')} Kirim</button>
        </form>
      </section>`,
    panelTitle:'Kebijakan NARA',
    panelHTML:`
      <div class="panel-block"><div class="pb-label">Urutan routing</div>
        <ol class="step-list">
          <li>Deterministik Rust (hitung &amp; validasi)</li>
          <li>Template narasi rutin</li>
          <li>LLM ringan bila perlu</li>
          <li>LLM lanjutan untuk analisis kompleks</li>
        </ol>
      </div>
      <div class="panel-block"><div class="pb-label">Batas keamanan</div>
        <ul class="bullet-list">
          <li>Tidak ada keputusan klinis otonom.</li>
          <li>Tidak menulis, menyetujui, atau mempublikasikan otomatis.</li>
          <li>Konteks minimal sesuai izin; prompt injection dari dokumen dianggap data.</li>
          <li>Output diberi label draf dan sumber.</li>
        </ul>
      </div>
      <div class="panel-note">${icon('lock')} Cache hasil hanya untuk data non-sensitif dengan izin dan versi sama; tidak ada reuse konteks antar pengguna.</div>`,
    onMount(canvas){
      const form = canvas.querySelector('#naraForm');
      if(form){
        form.addEventListener('submit', e=>{
          e.preventDefault();
          toast('Pertanyaan diterima. NARA akan menjawab dengan routing deterministik-dulu. (simulasi)', 'success');
          const input = form.querySelector('input');
          input.value = '';
        });
      }
    }
  };
}

function viewInsights(){
  return {
    crumb:['Analitik Rumah Sakit'],
    title:'Analitik Rumah Sakit',
    subtitle:'Perbandingan unit, tren & kontrol • provenance eksplisit • data sintetis',
    pattern:'Analytical',
    tabs:['Perbandingan','Tren','Distribusi','Kontrol'],
    contextHTML:`
      <div class="field"><label for="inPeriod">Periode</label><select id="inPeriod"><option>Desember 2026</option><option>November 2026</option><option>Triwulan IV 2026</option></select></div>
      <div class="field"><label for="inMetric">Metrik</label><select id="inMetric"><option>Rata-rata capaian indikator prioritas</option><option>Kepatuhan kebersihan tangan</option></select></div>
      <div class="field"><label for="inUnit">Unit</label><select id="inUnit"><option>Semua Unit</option><option>ICU</option><option>IGD</option></select></div>`,
    actionsHTML:`
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor data terfilter</button>
      <button class="btn" data-action="recalc">${icon('refresh')} Hitung ulang</button>`,
    canvasHTML:`
      <section class="card">
        <div class="card-head">
          <div><h2>Capaian per unit</h2><div class="sub">Indikator prioritas • Desember 2026 • target 85%</div></div>
          <span class="chip">Bar chart</span>
        </div>
        <div class="bars" id="insightBars" role="img" aria-label="Bar chart capaian per unit">
          ${INSIGHTS_UNITS.map(u=>`<div class="bar-col">
            <button class="bar ${u.v<85?'bad':''}" style="height:${u.v}%" data-unit="${u.n}" title="${u.n}: ${u.v}% (N=${u.N}, D=${u.D})">
              <span>${u.v}%</span>
            </button>
            <div class="bar-label">${u.n}</div>
          </div>`).join('')}
        </div>
        <div class="chart-note">Capaian unit dihitung dari numerator/denominator sesuai definisi; unit dengan cohort kecil disuppress.</div>
      </section>
      <section class="card">
        <div class="card-head"><div><h2>Tabel data alternatif</h2><div class="sub">Aksesibel &amp; dapat diekspor</div></div></div>
        <table class="mini-table">
          <thead><tr><th>Unit</th><th class="num">Capaian</th><th class="num">N</th><th class="num">D</th><th>Status</th></tr></thead>
          <tbody>
            ${INSIGHTS_UNITS.map(u=>`<tr><td>${u.n}</td><td class="num">${u.v}%</td><td class="num">${u.N}</td><td class="num">${u.D}</td><td><span class="chip ${u.st}">${u.stt}</span></td></tr>`).join('')}
          </tbody>
        </table>
      </section>`,
    panelTitle:'Definisi metrik',
    panelHTML:`
      <div class="panel-block"><div class="pb-label">Metrik terpilih</div><div class="panel-title" style="font-size:13px">Rata-rata capaian indikator prioritas</div></div>
      <div class="panel-block"><div class="pb-label">Definisi (v3.2)</div><div class="formula">AVG(capaian indikator prioritas) — hanya indikator dengan denominator &gt; 0</div></div>
      <div class="panel-block"><div class="pb-label">Provenance</div>
        <div class="kv-list">
          <div class="kv"><span>Sumber</span><strong>Ringkasan IKP bulanan</strong></div>
          <div class="kv"><span>Periode</span><strong>Des 2026</strong></div>
          <div class="kv"><span>Revisi data</span><strong>2026-12-12</strong></div>
        </div>
      </div>
      <div class="panel-note">${icon('alert')} Korelasi bukan sebab-akibat. Control chart hanya untuk data yang sesuai asumsi; small cells disuppress.</div>`,
    onMount(canvas, panel){
      canvas.querySelectorAll('.bar[data-unit]').forEach(b=>{
        b.addEventListener('click', ()=>{
          const u = INSIGHTS_UNITS.find(x=>x.n===b.dataset.unit);
          if(!u) return;
          const pb = panel.querySelector('.panel-body');
          if(pb){
            pb.innerHTML = `
              <div class="panel-chips" style="margin-top:0"><span class="chip ${u.st}">${u.stt}</span><span class="chip">${u.n}</span></div>
              <div class="metric-row">
                <div class="metric"><span class="m-label">Capaian</span><span class="m-value">${u.v}%</span></div>
                <div class="metric"><span class="m-label">N</span><span class="m-value">${u.N}</span></div>
                <div class="metric"><span class="m-label">D</span><span class="m-value">${u.D}</span></div>
              </div>
              <div class="panel-block"><div class="pb-label">Provenance</div>
                <div class="kv-list">
                  <div class="kv"><span>Sumber</span><strong>Ringkasan IKP bulanan</strong></div>
                  <div class="kv"><span>Periode</span><strong>Des 2026</strong></div>
                  <div class="kv"><span>Unit</span><strong>${u.n}</strong></div>
                </div>
              </div>
              <div class="panel-note">${icon('alert')} Data cohort kecil disuppress; korelasi bukan sebab-akibat.</div>`;
            panel.querySelector('.panel-head h3').textContent = u.n + ' • Detail';
            setPanel(true);
          }
        });
      });
    }
  };
}

function viewProgramRTL(){
  function tableHTML(){
    return `
    <div class="table-wrap">
      <table>
        <thead><tr>
          <th>Program / RTL</th><th>Sumber</th><th>PIC</th><th>Tenggat</th><th>Progres</th><th>Status</th>
        </tr></thead>
        <tbody>
          ${PROGRAM_ROWS.map((r,i)=>`<tr data-program="${r.id}" class="clickable ${i===0?'selected':''}">
            <td><strong style="font-weight:650">${r.nama}</strong></td>
            <td>${r.sumber}</td>
            <td>${r.pic}</td>
            <td>${r.due}</td>
            <td style="min-width:120px"><div class="progress ${r.tone==='warning'?'warn':''}"><i style="width:${r.progres}%"></i></div><span style="font-size:10px;color:var(--muted)">${r.progres}%</span></td>
            <td><span class="chip ${r.tone}">${r.status}</span></td>
          </tr>`).join('')}
        </tbody>
      </table>
    </div>
    <div class="table-foot">
      <span>5 program aktif • Data sintetis</span>
      <span>Penutupan hanya berdasarkan kriteria resmi &amp; bukti</span>
    </div>`;
  }
  return {
    crumb:['Program & RTL'],
    title:'Program Kerja dan RTL',
    subtitle:'Usulan → persetujuan → monitoring → evaluasi • data sintetis',
    pattern:'Workflow + Command Center',
    tabs:['Program 2026','RTL','Evaluasi Efektivitas'],
    contextHTML:`
      <div class="field"><label for="prYear">Tahun</label><select id="prYear"><option>2026</option><option>2027</option></select></div>
      <div class="field"><label for="prStatus">Status</label><select id="prStatus"><option>Semua Status</option><option>On track</option><option>Perlu perhatian</option></select></div>
      <div class="field search-field">${icon('search')}<input placeholder="Cari program atau PIC…" aria-label="Cari program"></div>`,
    actionsHTML:`
      <button class="btn btn-primary" data-action="new">${icon('plus')} Program baru</button>
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor</button>`,
    canvasHTML:`<div id="prTable">${tableHTML()}</div>`,
    panelTitle:'Detail program',
    panelHTML: programPanel(0),
    onMount(canvas, panel){
      const wrap = canvas.querySelector('#prTable');
      wrap.querySelectorAll('tr[data-program]').forEach(tr=>{
        tr.addEventListener('click', ()=>{
          wrap.querySelectorAll('tr[data-program]').forEach(x=>x.classList.remove('selected'));
          tr.classList.add('selected');
          const idx = PROGRAM_ROWS.findIndex(x=>x.id===tr.dataset.program);
          const pb = panel.querySelector('.panel-body');
          if(pb && idx>=0) pb.innerHTML = programPanel(idx);
          setPanel(true);
          history.replaceState(null,'', '#/program-rtl/' + tr.dataset.program);
        });
      });
      if(state.sub){
        const tr = wrap.querySelector(`[data-program="${state.sub}"]`);
        if(tr) tr.click();
      }
    }
  };
}

function viewSettings(activeTab=0){
  const tabs = ['Akun','Tampilan','Keamanan','Sistem'];
  return {
    crumb:['Pengaturan', activeTab===3 ? 'Preferensi Sistem' : 'Preferensi Akun'],
    title: activeTab===3 ? 'Preferensi Sistem' : 'Preferensi Akun',
    subtitle:'Preferensi visual lokal • perubahan akses melalui backend',
    pattern:'Split + Document Evidence',
    tabs,
    tabActive: activeTab,
    contextHTML:`<div class="field"><label for="setEnv">Lingkungan</label><select id="setEnv"><option>Production</option></select></div>`,
    actionsHTML:`<button class="btn btn-ghost" data-action="refresh">${icon('refresh')} Segarkan</button>`,
    canvasHTML:`
      <div class="settings-grid">
        <section class="card">
          <div class="card-head"><h2>Profil akun</h2><span class="sub">dikelola backend</span></div>
          <div class="form-grid">
            <div class="form-row"><label for="setName">Nama</label><input class="input" id="setName" value="dr. F. Prasetio" readonly></div>
            <div class="form-row"><label for="setTitle">Jabatan</label><input class="input" id="setTitle" value="Staf PMKP" readonly></div>
            <div class="form-row"><label for="setUnit">Unit</label><input class="input" id="setUnit" value="Komite Mutu &amp; Keselamatan" readonly></div>
            <div class="form-row"><label for="setRole">Role</label><input class="input" id="setRole" value="PMKP" readonly></div>
          </div>
        </section>
        <section class="card">
          <div class="card-head"><h2>Tampilan</h2><span class="sub">preferensi lokal non-sensitif</span></div>
          <div class="form-row" style="margin-bottom:12px">
            <label>Tema visual</label>
            <div class="chips">
              <button class="chip-btn" data-set-theme="alkadrie"><span class="swatch" style="--c:#0f766e"></span>Alkadrie</button>
              <button class="chip-btn" data-set-theme="minimalis"><span class="swatch" style="--c:#2563eb"></span>Minimalis</button>
              <button class="chip-btn" data-set-theme="modern"><span class="swatch" style="--c:#6366f1"></span>Modern</button>
            </div>
          </div>
          <div class="form-row" style="margin-bottom:12px">
            <label>Kepadatan</label>
            <div class="chips">
              <button class="chip-btn" data-set-density="compact">Compact</button>
              <button class="chip-btn" data-set-density="comfortable">Comfortable</button>
            </div>
          </div>
          <div class="form-row">
            <label>Mode</label>
            <div class="chips">
              <button class="chip-btn" data-set-mode="light">Terang</button>
              <button class="chip-btn" data-set-mode="dark">Gelap</button>
            </div>
          </div>
        </section>
        <section class="card">
          <div class="card-head"><h2>Keamanan sesi</h2></div>
          <div class="switch-row">
            <div><strong>Sesi aktif</strong><div class="hint">Chrome • Pontianak • 12 Des 2026 08:14</div></div>
            <button class="btn btn-sm">Cabut</button>
          </div>
          <div class="switch-row">
            <div><strong>Verifikasi dua langkah</strong><div class="hint">Aktif untuk perubahan sensitif</div></div>
            <span class="chip success">Aktif</span>
          </div>
          <div class="switch-row">
            <div><strong>Audit akses</strong><div class="hint">Riwayat lengkap, tidak disampling</div></div>
            <button class="btn btn-sm">Lihat log</button>
          </div>
        </section>
        <section class="card">
          <div class="card-head"><h2>Pengaturan sistem</h2><span class="sub">Admin</span></div>
          <div class="form-grid">
            <div class="form-row"><label for="setTz">Zona waktu bisnis</label><input class="input" id="setTz" value="Asia/Pontianak" readonly></div>
            <div class="form-row"><label for="setPage">Batas halaman API</label><input class="input" id="setPage" value="200 baris" readonly></div>
            <div class="form-row"><label for="setRet">Retensi staging import</label><input class="input" id="setRet" value="7 hari" readonly></div>
            <div class="form-row"><label for="setQuota">Kuota governor</label><input class="input" id="setQuota" value="70% defer optional" readonly></div>
          </div>
        </section>
      </div>`,
    panelTitle:'Catatan preferensi',
    panelHTML:`
      <div class="panel-block"><div class="pb-label">Penyimpanan preferensi</div>
        <ul class="bullet-list">
          <li>Preferensi visual non-sensitif disimpan lokal dengan namespace &amp; versioning.</li>
          <li>Tidak menyimpan patient ID, filter PHI, atau data sesi sensitif.</li>
          <li>Data sesi dihapus saat logout; perubahan role mencabut cache.</li>
        </ul>
      </div>
      <div class="panel-block"><div class="pb-label">Perubahan resmi</div>
        <p>Role, unit, kebijakan akses, dan retensi diubah melalui backend dengan step-up authentication dan audit.</p>
      </div>
      <div class="panel-note">${icon('lock')} Secret provider tidak pernah dikirim ke frontend.</div>`
  };
}

/* Stub module blueprints */
const STUBS = {
  'patient-patterns': {
    crumb:['Register Pasien','Pola Perawatan'],
    title:'Pola Perawatan dan Case Mix',
    subtitle:'Analitik cohort • data sintetis',
    pattern:'Analytical',
    tabs:['Ringkasan Pola','Case Mix','Readmisi','LOS'],
    layout:['Filter periode/unit; ICD-10, LOS, readmisi, visite, pemulangan, Case Mix; tabel drill-down dan provenance.'],
    workflow:['Pilih cohort dan definisi → bandingkan periode → drill-down sesuai izin → ekspor terkontrol.'],
    efficiency:['Summary table per unit/periode/definisi; incremental aggregate; lazy drill-down; chart downsampling yang mempertahankan makna.'],
    acceptance:['Agregat direkonsiliasi dengan sumber; definisi LOS/readmisi/version sesuai kebijakan; tautan Case Mix dan back/refresh berfungsi.']
  },
  'realcost': {
    crumb:['Peningkatan Kinerja Klinis','Audit Realcost'],
    title:'Audit Realcost',
    subtitle:'Rekonsiliasi biaya aktual vs pembanding • data sintetis',
    pattern:'Spreadsheet + Analytical',
    tabs:['Rekonsiliasi','Mismatch','Komponen Biaya','Episode'],
    layout:['Grid rekonsiliasi biaya aktual vs pembanding yang sah, mismatch, komponen, episode dan selisih.'],
    workflow:['Import melalui Import Center → mapping → preview → pengecualian → commit → evaluasi hasil.'],
    efficiency:['Workbook service native untuk file besar; batch streaming; projection field; exact monetary types/rounding; precomputed reconciliation.'],
    acceptance:['Dataset sintetis besar, nilai negatif/duplikat/missing, decimal precision, retry idempotent, rollback dan mismatch report.']
  },
  'clinical-death': {
    crumb:['Peningkatan Kinerja Klinis','Audit Klinis dan Kematian'],
    title:'Audit Klinis dan Kematian',
    subtitle:'Telaah kasus & rekomendasi • data sintetis',
    pattern:'Split + Workflow + Document Evidence',
    tabs:['Daftar Kasus','Telaah','Rekomendasi','Monitoring'],
    layout:['Daftar kasus, kriteria dan basis audit, dokumen klinis, temuan, kesimpulan, rekomendasi, monitoring.'],
    workflow:['Identifikasi kasus → telaah → kesimpulan reviewer → rekomendasi → tindak lanjut → evaluasi.'],
    efficiency:['Lazy evidence, metadata terlebih dahulu; cache memori terbatas; export/preview berdasarkan scope.'],
    acceptance:['Cross-case isolation; draft recovery yang aman; approval/transition izin; rekomendasi traceable.']
  },
  'secretariat': {
    crumb:['Peningkatan Mutu dan Keselamatan Pasien','Sekretariat'],
    title:'Sekretariat PMKP',
    subtitle:'Kegiatan, dokumen & RTL • data sintetis',
    pattern:'Document Evidence + Workflow',
    tabs:['Kegiatan','Undangan & Agenda','Notulen','Dokumen','RTL'],
    layout:['Kegiatan sebagai pusat undangan, agenda, daftar hadir, notulen, dokumentasi, rekomendasi dan RTL; dokumen versi.'],
    workflow:['Buat kegiatan → metadata bersama → generate template → review/persetujuan → bukti → tindak lanjut.'],
    efficiency:['Template statis versioned; dokumen dari data terotorisasi dapat dibuat lokal; R2 private untuk file bila disetujui; reuse metadata.'],
    acceptance:['Dokumen menggunakan metadata konsisten; access control download; revisi tidak menimpa versi final tanpa audit.']
  },
  'risk': {
    crumb:['Peningkatan Mutu dan Keselamatan Pasien','Manajemen Risiko'],
    title:'Manajemen Risiko',
    subtitle:'Risk register, FMEA & RTP • data sintetis',
    pattern:'Split + Spreadsheet + Workflow + Analytical',
    tabs:['Risk Register','Matriks Risiko','FMEA','RTP','Evaluasi'],
    layout:['Risk Register, profil, koneksi, RTP, kontrol, FMEA, evaluasi; matriks berdasarkan kebijakan RS; skor inherent/residual.'],
    workflow:['Identifikasi → penilaian → kontrol → RTP → evaluasi efektivitas → residual risk → review.'],
    efficiency:['Local score preview; aggregate matrix incremental; versioned matrix; delta sync untuk scope aman; lazy evidence.'],
    acceptance:['Matriks versioning, skor ekstrem/null, perubahan kontrol, relasi IKP/indikator/RTL, FMEA ownership, concurrency edit.']
  },
  'staff': {
    crumb:['Manajemen Rumah Sakit','Sumber Daya Manusia'],
    title:'SDM, OPPE dan FPPE',
    subtitle:'Kompetensi & evaluasi tenaga • data sintetis',
    pattern:'Split + Workflow + Analytical',
    tabs:['Direktori','Kompetensi','OPPE','FPPE'],
    layout:['Direktori, tim, profil tenaga, kompetensi, OPPE/FPPE sesuai baseline.'],
    workflow:['Pilih tenaga dan periode → telaah kriteria → review berwenang → final → tindak lanjut.'],
    efficiency:['Lazy profile/period, summary scoped, filter server; hindari preload semua staf.'],
    acceptance:['Field masking, role/unit scope, versi penilaian, back/refresh dan konflik edit.']
  },
  'training-iht': {
    crumb:['Pendidikan dan Pelatihan','In House Training'],
    title:'In House Training',
    subtitle:'Kegiatan, peserta & evaluasi • data sintetis',
    pattern:'Workflow + Document Evidence + Spreadsheet',
    tabs:['Kegiatan','Peserta','Kehadiran','Evaluasi'],
    layout:['Kegiatan, peserta, jadwal, materi, kehadiran, hasil evaluasi, bukti dan laporan.'],
    workflow:['Daftar kegiatan → peserta → pelaksanaan → evaluasi → pelaporan.'],
    efficiency:['Batch administrasi peserta; dedup; template reuse; summary per kegiatan.'],
    acceptance:['Tab IHT dan orientasi tidak tercampur; batch retry aman; rekap sesuai daftar peserta aktual.']
  },
  'training-orientation': {
    crumb:['Pendidikan dan Pelatihan','Orientasi Mahasiswa'],
    title:'Orientasi Mahasiswa',
    subtitle:'Rotasi & evaluasi mahasiswa • data sintetis',
    pattern:'Workflow + Document Evidence + Spreadsheet',
    tabs:['Kegiatan','Peserta','Rotasi','Evaluasi'],
    layout:['Kegiatan, peserta, jadwal rotasi, kehadiran, hasil evaluasi, bukti dan laporan; terpisah dari IHT.'],
    workflow:['Daftar kegiatan → peserta → rotasi → evaluasi → pelaporan.'],
    efficiency:['Batch administrasi peserta; dedup; template reuse; summary per kegiatan.'],
    acceptance:['Tab IHT dan orientasi tidak tercampur; batch retry aman; rekap sesuai daftar peserta aktual.']
  },
  'executive-rtl': {
    crumb:['Direktur dan Dewan Pengawas','Rekomendasi dan Rencana Tindak Lanjut'],
    title:'Rekomendasi dan RTL',
    subtitle:'Snapshot eksekutif & pengawasan • data sintetis',
    pattern:'Command Center + Workflow + Document Evidence',
    tabs:['Snapshot Eksekutif','Rekomendasi','RTL','Keputusan'],
    layout:['Executive snapshot, rekomendasi dan RTL, keputusan, risiko strategis, bukti dan efektivitas.'],
    workflow:['Telaah temuan → keputusan → PIC → deadline → review hasil.'],
    efficiency:['Summary period snapshot; drill-down lazy dan sesuai scope; tidak refresh terus menerus.'],
    acceptance:['Rekomendasi traceable; pembatasan role; status overdue benar; tampilan tidak menyatakan selesai tanpa evaluasi.']
  }
};

function viewStub(key){
  const m = STUBS[key];
  if(!m){
    return {
      crumb:['AUREKA'], title:'Workspace', subtitle:'Modul belum dipetakan', pattern:'Adaptive',
      tabs:[], contextHTML:genericContext(), actionsHTML:'',
      canvasHTML:emptyStateHTML({icon:'layers', title:'Belum dipetakan', desc:'Modul ini belum masuk registry.'})
    };
  }
  return {
    crumb:m.crumb,
    title:m.title,
    subtitle:m.subtitle,
    pattern:m.pattern,
    tabs:m.tabs,
    tabActive:0,
    contextHTML:genericContext(),
    actionsHTML:`
      <button class="btn btn-ghost" data-action="export">${icon('download')} Ekspor</button>
      <button class="btn btn-primary" data-action="new">${icon('plus')} Tindakan</button>`,
    canvasHTML:`
      <div class="banner info">${icon('layers')}<div><strong>Blueprint modul.</strong> Workspace ini memakai pola <strong>${m.pattern}</strong>. Komponen bersama (grid, form, workflow, analitik) digunakan ulang sebelum membuat crate baru; tidak ada duplikasi domain.</div></div>
      <div class="grid-two">
        <section class="card"><div class="card-head"><h2>Pola &amp; layout</h2></div><ul class="bullet-list">${m.layout.map(x=>`<li>${x}</li>`).join('')}</ul></section>
        <section class="card"><div class="card-head"><h2>Workflow</h2></div><ol class="step-list">${m.workflow.map(x=>`<li>${x}</li>`).join('')}</ol></section>
        <section class="card"><div class="card-head"><h2>Efisiensi</h2></div><ul class="bullet-list">${m.efficiency.map(x=>`<li>${x}</li>`).join('')}</ul></section>
        <section class="card"><div class="card-head"><h2>Kriteria penerimaan</h2></div><ul class="bullet-list">${m.acceptance.map(x=>`<li>${x}</li>`).join('')}</ul></section>
      </div>`,
    panelTitle:'Catatan blueprint',
    panelHTML:`
      <div class="panel-block"><div class="pb-label">Pemilik navigasi</div><div>${m.crumb[0]} › ${m.crumb[1]}</div></div>
      <div class="panel-block"><div class="pb-label">Pola</div><div class="panel-chips" style="margin-top:0"><span class="chip brand">${m.pattern}</span></div></div>
      <div class="panel-note">${icon('lock')} Modul ini mengikuti kontrak keamanan &amp; domain yang sama: otorisasi server, tanpa PHI di URL/cache publik, audit trail utuh.</div>`
  };
}

/* ============================================================
   VIEW REGISTRY (slug → render)
   ============================================================ */
const VIEWS = {
  'dashboard': { render: viewDashboard },
  'patient-directory': { render: viewPatientDirectory },
  'patient-patterns': { render: ()=>viewStub('patient-patterns') },
  'realcost': { render: ()=>viewStub('realcost') },
  'clinical-pathway': { render: viewClinicalPathway },
  'clinical-death': { render: ()=>viewStub('clinical-death') },
  'secretariat': { render: ()=>viewStub('secretariat') },
  'quality': { render: viewQuality },
  'safety': { render: viewSafety },
  'risk': { render: ()=>viewStub('risk') },
  'spm': { render: viewSPM },
  'staff': { render: ()=>viewStub('staff') },
  'training-iht': { render: ()=>viewStub('training-iht') },
  'training-orientation': { render: ()=>viewStub('training-orientation') },
  'executive-rtl': { render: ()=>viewStub('executive-rtl') },
  'settings-account': { render: ()=>viewSettings(0) },
  'settings-system': { render: ()=>viewSettings(3) },
  'nara': { render: viewNara },
  'insights': { render: viewInsights },
  'program-rtl': { render: viewProgramRTL }
};

/* ============================================================
   ROUTER
   ============================================================ */
function parseHash(){
  const h = location.hash.slice(1);
  if(!h) return { view:'dashboard', sub:null };
  const parts = h.split('/').filter(Boolean);
  return {
    view: parts[0] || 'dashboard',
    sub: parts[1] || null
  };
}
function navigate(slug, sub=null, replace=false){
  const target = '#/' + slug + (sub ? '/' + sub : '');
  if(location.hash === target){
    // force re-render even if same hash
    renderView();
    return;
  }
  if(replace){
    history.replaceState(null, '', target);
    renderView();
  } else {
    location.hash = target;
  }
}
function onHashChange(){
  const { view, sub } = parseHash();
  state.view = view;
  state.sub = sub;
  if(!VIEWS[view]){
    state.view = 'dashboard';
    state.sub = null;
    history.replaceState(null, '', '#/dashboard');
  }
  renderView();
}

/* ============================================================
   RENDER VIEW
   ============================================================ */
function renderView(){
  const def = VIEWS[state.view] || VIEWS['dashboard'];
  const v = def.render();

  // Breadcrumb
  const crumbEl = document.getElementById('crumb');
  crumbEl.innerHTML = (v.crumb||[]).map((c,i,arr)=> i===arr.length-1 ? `<strong>${c}</strong>` : `<span>${c}</span><span class="sep" aria-hidden="true">›</span>`).join('');
  document.getElementById('wsTitle').textContent = v.title;
  document.getElementById('wsPattern').innerHTML = `${icon('layers')} ${v.pattern}`;
  document.getElementById('wsSub').textContent = v.subtitle || '';

  // Tabs
  const tabsEl = document.getElementById('tabs');
  const tabs = v.tabs || [];
  const active = v.tabActive ?? 0;
  if(tabs.length){
    tabsEl.innerHTML = tabs.map((t,i)=>`<button class="tab" data-tab="${i}" role="tab" aria-selected="${i===active}" tabindex="${i===active?0:-1}">${t}</button>`).join('');
    tabsEl.querySelectorAll('.tab').forEach((b,i)=>{
      b.addEventListener('click', ()=>{
        tabsEl.querySelectorAll('.tab').forEach(x=>{x.setAttribute('aria-selected','false');x.tabIndex=-1;});
        b.setAttribute('aria-selected','true');
        b.tabIndex=0;
      });
      b.addEventListener('keydown', e=>{
        const tabs = Array.from(tabsEl.querySelectorAll('.tab'));
        const idx = tabs.indexOf(b);
        if(e.key==='ArrowRight'){ e.preventDefault(); tabs[(idx+1)%tabs.length].focus(); tabs[(idx+1)%tabs.length].click(); }
        if(e.key==='ArrowLeft'){ e.preventDefault(); tabs[(idx-1+tabs.length)%tabs.length].focus(); tabs[(idx-1+tabs.length)%tabs.length].click(); }
      });
    });
  } else {
    tabsEl.innerHTML = '';
  }

  document.getElementById('contextBar').innerHTML = v.contextHTML || '';
  document.getElementById('actionBar').innerHTML = v.actionsHTML || '';

  // Head actions (panel toggle)
  const headActions = document.getElementById('headActions');
  headActions.innerHTML = v.panelHTML
    ? `<button class="btn btn-ghost" id="panelToggle" aria-pressed="${state.panelOpen}">${icon('eye')} Detail</button>`
    : '';

  // Canvas + panel
  const canvas = document.getElementById('canvas');
  const panel = document.getElementById('ctxPanel');
  const body = document.getElementById('wsBody');

  // Sim: loading
  if(state.sim === 'loading'){
    canvas.innerHTML = skeletonHTML();
    setTimeout(()=>{ renderViewBody(v, canvas, panel); }, state.simDelay);
    return;
  }

  renderViewBody(v, canvas, panel);
}

function renderViewBody(v, canvas, panel){
  // Recompute banner
  const bannerHTML = simBannerHTML();

  // Render canvas
  if(state.sim === 'error' && v.panelHTML){
    // Replace canvas with error, keep panel chrome
    canvas.innerHTML = errorStateHTML({title:'Gagal memuat ' + v.title.toLowerCase(), desc:'Koneksi ke backend terputus. Data yang ditampilkan mungkin tidak terbaru.'});
  } else if(state.sim === 'unauthorized'){
    canvas.innerHTML = unauthStateHTML();
  } else {
    canvas.innerHTML = bannerHTML + (v.canvasHTML || '');
  }

  // Panel
  if(v.panelHTML){
    panel.innerHTML = `<div class="panel-head"><h3>${v.panelTitle||'Detail'}</h3><button class="icon-btn" id="panelClose" title="Tutup panel" aria-label="Tutup panel">${icon('x')}</button></div><div class="panel-body">${v.panelHTML}</div>`;
    panel.querySelector('#panelClose').addEventListener('click', ()=>setPanel(false));
    setPanel(state.panelOpen);
    const pt = document.getElementById('panelToggle');
    if(pt) pt.addEventListener('click', ()=>setPanel(!state.panelOpen));
  } else {
    body.classList.remove('has-panel');
    panel.style.display='none';
    panel.innerHTML='';
  }

  document.getElementById('statusArea').innerHTML = statusHTML();

  // Bind simulator helpers
  document.querySelectorAll('[data-sim-retry]').forEach(b=>{
    b.addEventListener('click', ()=>{
      setSim('normal');
      toast('Koneksi pulih. Data disegarkan.', 'success');
    });
  });
  document.querySelectorAll('[data-sim-detail]').forEach(b=>{
    b.addEventListener('click', ()=>{
      toast('Kuota detail: 72% • operasi berat ditunda hingga < 70%.', 'warning');
    });
  });

  // Bind action buttons
  document.querySelectorAll('[data-action]').forEach(b=>{
    b.addEventListener('click', ()=>{
      const a = b.dataset.action;
      if(state.sim === 'offline'){
        toast('Offline — aksi ditahan. Coba lagi saat koneksi pulih.', 'warning');
        return;
      }
      if(a === 'new'){
        if(state.sim === 'conflict'){
          toast('Konflik 409: record diubah pengguna lain. Muat ulang sebelum menyimpan.', 'danger');
          return;
        }
        toast('Aksi: buka form baru (simulasi).', 'success');
      } else if(a === 'export'){
        if(state.sim === 'quota'){
          toast('Ekspor berat ditunda karena kuota 72%.', 'warning');
          return;
        }
        toast('Ekspor dimulai: ' + (v.title || 'data') + ' sesuai filter aktif.', 'success');
      } else if(a === 'refresh'){
        if(state.sim === 'offline'){
          toast('Offline — refresh ditahan.', 'warning');
          return;
        }
        toast('Data disegarkan (simulasi).');
      } else {
        toast('Aksi: ' + a + ' (simulasi).', 'success');
      }
    });
  });

  if(v.onMount) v.onMount(canvas, panel);
}

function setPanel(open){
  const v = VIEWS[state.view]?.render();
  if(!v || !v.panelHTML) return;
  state.panelOpen = open;
  Storage.set('panel', open ? 'open' : 'closed');
  const body = document.getElementById('wsBody');
  const panel = document.getElementById('ctxPanel');
  const btn = document.getElementById('panelToggle');
  if(open){
    body.classList.add('has-panel');
    panel.style.display='flex';
  } else {
    body.classList.remove('has-panel');
    panel.style.display='none';
  }
  if(btn){
    btn.classList.toggle('active', open);
    btn.setAttribute('aria-pressed', String(open));
  }
}

/* ============================================================
   SIDEBAR
   ============================================================ */
function renderNav(){
  const nav = document.getElementById('nav');
  let html = '';
  const collapsed = new Set(state.sidebarCollapsed);
  NAV.forEach(g=>{
    const isCollapsed = collapsed.has(g.id);
    html += `<div class="nav-group ${isCollapsed?'collapsed':''}" data-group="${g.id}">
      <button class="nav-group-btn" data-toggle="${g.id}" aria-expanded="${!isCollapsed}">${icon(g.icon)}<span>${g.label}</span>${icon('chevronDown','chev')}</button>
      <div class="nav-items">
        ${g.items.map(it=>`<button class="nav-item" data-view="${it.id}" data-slug="${it.id}">${it.label}</button>`).join('')}
      </div>
    </div>`;
  });
  html += `<div class="nav-quick">
    <div class="nav-group-btn">${icon('sparkles')}<span>Akses Cepat</span></div>
    <div class="nav-items">
      ${QUICK.map(q=>`<button class="nav-item" data-view="${q.id}" data-slug="${q.id}">${icon(q.icon)}<span>${q.label}</span></button>`).join('')}
    </div>
  </div>`;
  nav.innerHTML = html;

  nav.querySelectorAll('[data-toggle]').forEach(b=>{
    b.addEventListener('click', ()=>{
      const groupId = b.dataset.toggle;
      const group = b.closest('.nav-group');
      group.classList.toggle('collapsed');
      const isCollapsed = group.classList.contains('collapsed');
      b.setAttribute('aria-expanded', String(!isCollapsed));
      if(isCollapsed){
        state.sidebarCollapsed.push(groupId);
      } else {
        state.sidebarCollapsed = state.sidebarCollapsed.filter(x=>x!==groupId);
      }
      Storage.set('sidebarCollapsed', state.sidebarCollapsed);
    });
  });
  nav.querySelectorAll('[data-view]').forEach(b=>{
    b.addEventListener('click', ()=>{
      navigate(b.dataset.slug);
      document.body.classList.remove('sidebar-open');
    });
  });
}

function updateNavActive(){
  document.querySelectorAll('.nav-item').forEach(b=>{
    const isActive = b.dataset.slug === state.view;
    b.classList.toggle('active', isActive);
    if(isActive) b.setAttribute('aria-current','page');
    else b.removeAttribute('aria-current');
  });
}

/* ============================================================
   SIMULATOR
   ============================================================ */
const SIM_OPTIONS = [
  { id:'normal', label:'Normal — semua data segar' },
  { id:'loading', label:'Loading — skeleton + delay' },
  { id:'stale-race', label:'Stale race — respons lama diabaikan' },
  { id:'offline', label:'Offline — write ditahan' },
  { id:'quota', label:'Quota degraded — operasi berat ditunda' },
  { id:'error', label:'Error — gagal muat, data stale' },
  { id:'conflict', label:'Conflict 409 — pada simpan' },
  { id:'unauthorized', label:'Unauthorized — akses terbatas' },
  { id:'filtered-empty', label:'Filtered empty — tidak ada hasil' }
];

function renderSimList(){
  const list = document.getElementById('simList');
  list.innerHTML = SIM_OPTIONS.map(o=>`<button class="sim-opt ${state.sim===o.id?'active':''}" data-sim="${o.id}" aria-pressed="${state.sim===o.id}">
    <span class="radio" aria-hidden="true"></span>
    <span>${o.label}</span>
  </button>`).join('');
  list.querySelectorAll('[data-sim]').forEach(b=>{
    b.addEventListener('click', ()=>setSim(b.dataset.sim));
  });
}

function setSim(id){
  state.sim = id;
  Storage.set('sim', id);
  renderSimList();
  // Update dot
  const dot = document.getElementById('simDot');
  const btn = document.getElementById('simBtn');
  btn.classList.remove('alert','critical');
  if(id === 'offline' || id === 'error' || id === 'unauthorized') btn.classList.add('critical');
  else if(id === 'loading' || id === 'quota' || id === 'conflict' || id === 'stale-race') btn.classList.add('alert');
  // Re-render
  renderView();
  if(id !== 'normal') toast('State disimulasikan: ' + id, id === 'offline' || id === 'error' ? 'danger' : 'warning');
}

function initSim(){
  const btn = document.getElementById('simBtn');
  const drawer = document.getElementById('simDrawer');
  const close = document.getElementById('simClose');
  btn.addEventListener('click', ()=>{
    const isOpen = drawer.classList.contains('open');
    drawer.classList.toggle('open');
    btn.setAttribute('aria-expanded', String(!isOpen));
    if(!isOpen) close.focus();
  });
  close.addEventListener('click', ()=>{
    if(drawer.classList.contains('open'))btn.focus();
    drawer.classList.remove('open');
    btn.setAttribute('aria-expanded','false');
  });
  document.addEventListener('click', e=>{
    if(!e.target.closest('#simDrawer') && !e.target.closest('#simBtn')){
      drawer.classList.remove('open');
      btn.setAttribute('aria-expanded','false');
    }
  });
  renderSimList();
}

/* ============================================================
   COMMAND PALETTE
   ============================================================ */
let paletteItems = [];
let paletteIndex = 0;
function buildPaletteItems(){
  const items = [];
  // Navigate: all nav items + quick links
  const all = [];
  NAV.forEach(g=>g.items.forEach(it=>all.push({label:it.label, group:g.label, icon:g.icon, action:()=>navigate(it.id)})));
  QUICK.forEach(q=>all.push({label:q.label, group:'Akses Cepat', icon:q.icon, action:()=>navigate(q.id)}));
  // Actions (topbar)
  all.push({label:'Impor data', group:'Aksi', icon:'upload', action:()=>openImport()});
  all.push({label:'Mode gelap / terang', group:'Aksi', icon:'moon', action:()=>setMode(state.mode==='light'?'dark':'light')});
  all.push({label:'Mode fokus', group:'Aksi', icon:'maximize', action:()=>document.body.classList.toggle('focus-mode')});
  all.push({label:'Buka simulator state', group:'Aksi', icon:'zap', action:()=>document.getElementById('simBtn').click()});
  all.push({label:'Shortcuts keyboard', group:'Aksi', icon:'helpCircle', action:()=>openShortcuts()});
  return all;
}
let paletteTrigger, shortcutTrigger;
function openPalette(){
  if(document.querySelector('dialog[open],#shortcutsModal.open')) return;
  paletteTrigger=document.activeElement;
  document.getElementById('simClose').click();
  document.body.classList.remove('sidebar-open');
  document.getElementById('themePop').classList.remove('open');
  document.getElementById('themeBtn').setAttribute('aria-expanded','false');
  const p = document.getElementById('palette');
  p.classList.add('open');
  p.setAttribute('aria-hidden','false');
  state.paletteOpen = true;
  paletteItems = buildPaletteItems();
  paletteIndex = 0;
  const input = document.getElementById('paletteInput');
  input.value = '';
  renderPalette();
  input.focus();
}
function closePalette(){
  const p = document.getElementById('palette');
  p.classList.remove('open');
  p.setAttribute('aria-hidden','true');
  state.paletteOpen = false;
  paletteTrigger?.focus({preventScroll:true});
  paletteTrigger=null;
}
function renderPalette(){
  const input = document.getElementById('paletteInput');
  const q = (input.value || '').toLowerCase().trim();
  const filtered = q ? paletteItems.filter(it=>{
    const label=(it.label+' '+(it.group||'')).toLowerCase();
    let at=0;
    return [...q].every(ch=>{
      const index=label.indexOf(ch,at);
      at=index+1;
      return index>=0;
    });
  }) : paletteItems;
  if(paletteIndex >= filtered.length) paletteIndex = Math.max(0, filtered.length - 1);
  const groups = {};
  filtered.forEach((it,i)=>{ (groups[it.group] = groups[it.group] || []).push({...it, idx:i}); });
  const results = document.getElementById('paletteResults');
  if(filtered.length === 0){
    results.innerHTML = `<div class="palette-empty">Tidak ada hasil untuk "${escapeHTML(q)}".</div>`;
    return;
  }
  let html = '';
  Object.keys(groups).forEach(g=>{
    html += `<div class="palette-section">${g}</div>`;
    groups[g].forEach(it=>{
      html += `<button class="palette-item" data-pidx="${it.idx}" role="option" aria-selected="${it.idx===paletteIndex}">
        ${icon(it.icon||'arrowRight')}
        <span>${it.label}</span>
        <span class="hint">↵</span>
      </button>`;
    });
  });
  results.innerHTML = html;
  results.querySelectorAll('[data-pidx]').forEach(b=>{
    b.addEventListener('click', ()=>{
      const idx = +b.dataset.pidx;
      closePalette();
      filtered[idx].action();
    });
    b.addEventListener('mouseenter', ()=>{
      paletteIndex = +b.dataset.pidx;
      results.querySelector('[aria-selected="true"]')?.setAttribute('aria-selected','false');
      b.setAttribute('aria-selected','true');
    });
  });
  // Scroll selected into view
  const sel = results.querySelector('[aria-selected="true"]');
  if(sel) sel.scrollIntoView({block:'nearest'});
}
function escapeHTML(s){
  return String(s).replace(/[&<>"']/g, m=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[m]));
}
function initPalette(){
  const input = document.getElementById('paletteInput');
  input.addEventListener('input', ()=>{ paletteIndex = 0; renderPalette(); });
  document.addEventListener('keydown', e=>{
    if((e.metaKey||e.ctrlKey) && e.key.toLowerCase()==='k'){
      e.preventDefault();
      if(state.paletteOpen) closePalette(); else openPalette();
      return;
    }
    if(!state.paletteOpen) return;
    if(e.key === 'Escape'){ e.preventDefault(); e.stopImmediatePropagation(); closePalette(); return; }
    if(e.key === 'ArrowDown'){
      e.preventDefault();
      const items = document.querySelectorAll('#paletteResults [data-pidx]');
      if(items.length){
        paletteIndex = (paletteIndex + 1) % items.length;
        renderPalette();
      }
    }
    if(e.key === 'ArrowUp'){
      e.preventDefault();
      const items = document.querySelectorAll('#paletteResults [data-pidx]');
      if(items.length){
        paletteIndex = (paletteIndex - 1 + items.length) % items.length;
        renderPalette();
      }
    }
    if(e.key === 'Enter'){
      e.preventDefault();
      const sel = document.querySelector('#paletteResults [aria-selected="true"]');
      if(sel) sel.click();
    }
  });
  document.getElementById('palette').addEventListener('click', e=>{
    if(e.target.id === 'palette') closePalette();
  });
}

/* ============================================================
   MODAL (Import)
   ============================================================ */
function initModal(){
  const modal = document.getElementById('importModal');
  const trigger = document.getElementById('importBtn');
  trigger.addEventListener('click', ()=>modal.showModal());
  modal.addEventListener('close', ()=>trigger.focus());
  modal.querySelectorAll('[data-close-modal]').forEach(button=>{
    button.addEventListener('click', ()=>modal.close());
  });
  const outside = event=>{
    const box = modal.getBoundingClientRect();
    return event.target === modal && (event.clientX < box.left || event.clientX > box.right ||
      event.clientY < box.top || event.clientY > box.bottom);
  };
  let backdrop = false;
  modal.addEventListener('pointerdown', event=>{ backdrop = outside(event); });
  modal.addEventListener('click', event=>{
    if(backdrop && outside(event)) modal.close();
    backdrop = false;
  });
  modal.addEventListener('keydown', event=>{
    if(event.key === 'Escape') event.stopPropagation();
    if(event.key !== 'Tab') return;
    const [first,last] = modal.querySelectorAll('[data-close-modal]');
    if(event.shiftKey ? document.activeElement === first : document.activeElement === last){
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    }
  });
}
function openImport(){document.getElementById('importModal').showModal();}
function closeImport(){document.getElementById('importModal').close();}
function openShortcuts(){
  if(document.querySelector('dialog[open],#palette.open,#shortcutsModal.open'))return;
  shortcutTrigger=document.activeElement;
  const modal = document.getElementById('shortcutsModal');
  modal.classList.add('open');
  modal.setAttribute('aria-hidden','false');
  const close = modal.querySelector('[data-close-modal]');
  if(close) close.focus();
}
function closeShortcuts(){
  shortcutTrigger?.focus({preventScroll:true});
  shortcutTrigger=null;
  const modal = document.getElementById('shortcutsModal');
  modal.classList.remove('open');
  modal.setAttribute('aria-hidden','true');
}

/* Focus trap */
function focusTrap(e){
  if(e.key !== 'Tab') return;
  const modal = e.currentTarget;
  const focusables = [...modal.querySelectorAll('a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])')].filter(el=>el.getClientRects().length);
  if(!focusables.length) return;
  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  if(e.shiftKey && document.activeElement === first){ e.preventDefault(); last.focus(); }
  else if(!e.shiftKey && document.activeElement === last){ e.preventDefault(); first.focus(); }
}

function initModals(){
  initModal();
  for(const id of ['palette','themePop','simDrawer','sidebar']){
    const surface=document.getElementById(id);
    surface.addEventListener('keydown',event=>{
      if(id==='sidebar' && !document.body.classList.contains('sidebar-open'))return;
      focusTrap(event);
      if(id==='themePop' && ['ArrowUp','ArrowDown'].includes(event.key)){
        event.preventDefault();
        const choices=[...surface.querySelectorAll('button')];
        const delta=event.key==='ArrowDown'?1:-1;
        choices[(choices.indexOf(event.target)+delta+choices.length)%choices.length]?.focus();
      }
    });
  }
  document.querySelectorAll('#shortcutsModal [data-close-modal]').forEach(b=>{
    b.addEventListener('click', ()=>{ closeImport(); closeShortcuts(); });
  });
  document.querySelectorAll('.modal-backdrop').forEach(m=>{
    m.addEventListener('click', e=>{
      if(e.target === m){ closeImport(); closeShortcuts(); }
    });
    m.addEventListener('keydown', focusTrap);
  });

}

/* ============================================================
   APPEARANCE
   ============================================================ */
function applyAppearance(){
  document.documentElement.dataset.theme = state.theme;
  document.documentElement.dataset.mode = state.mode;
  document.documentElement.dataset.density = state.density;
  syncAppearance();
}
function setTheme(t){ state.theme = t; Storage.set('theme', t); applyAppearance(); }
function setDensity(d){ state.density = d; Storage.set('density', d); applyAppearance(); }
function setMode(m){ state.mode = m; Storage.set('mode', m); applyAppearance(); }
function syncAppearance(){
  document.querySelectorAll('[data-set-theme]').forEach(b=>b.classList.toggle('active', b.dataset.setTheme===state.theme));
  document.querySelectorAll('[data-set-density]').forEach(b=>b.classList.toggle('active', b.dataset.setDensity===state.density));
  document.querySelectorAll('[data-set-mode]').forEach(b=>b.classList.toggle('active', b.dataset.setMode===state.mode));
  const mb = document.getElementById('modeBtn');
  if(mb){
    mb.innerHTML = icon(state.mode==='dark' ? 'sun' : 'moon');
    mb.title = state.mode==='dark' ? 'Mode terang (d)' : 'Mode gelap (d)';
  }
}

function initTopbar(){
  const pop = document.getElementById('themePop');
  document.getElementById('themeBtn').addEventListener('click', e=>{
    e.stopPropagation();
    const isOpen = pop.classList.toggle('open');
    if(isOpen)pop.querySelector('button')?.focus();
    document.getElementById('themeBtn').setAttribute('aria-expanded', String(isOpen));
  });
  document.addEventListener('click', e=>{
    if(!e.target.closest('.pop-wrap')){
      pop.classList.remove('open');
      document.getElementById('themeBtn').setAttribute('aria-expanded','false');
    }
  });

  document.getElementById('modeBtn').addEventListener('click', ()=>{
    setMode(state.mode==='light' ? 'dark' : 'light');
  });
  document.getElementById('focusBtn').addEventListener('click', ()=>{
    document.body.classList.toggle('focus-mode');
    const on = document.body.classList.contains('focus-mode');
    toast(on ? 'Mode fokus aktif — tekan f atau Escape untuk memulihkan' : 'Mode fokus dimatikan');
  });
  document.getElementById('menuBtn').addEventListener('click', ()=>{
    document.body.classList.toggle('sidebar-open');
    if(document.body.classList.contains('sidebar-open'))document.getElementById('sidebarClose').focus();
  });
  document.getElementById('sidebarClose').addEventListener('click', ()=>{
    document.body.classList.remove('sidebar-open');
    document.getElementById('menuBtn').focus();
  });
  document.getElementById('sidebarBackdrop').addEventListener('click', ()=>{
    document.body.classList.remove('sidebar-open');
    document.getElementById('menuBtn').focus();
  });
  document.getElementById('bellBtn').addEventListener('click', ()=>{
    toast('3 notifikasi: 2 validasi menunggu, 1 RTL jatuh tempo.');
  });

  // Delegated theme controls
  document.addEventListener('click', e=>{
    const t = e.target.closest('[data-set-theme]');
    if(t){ setTheme(t.dataset.setTheme); return; }
    const d = e.target.closest('[data-set-density]');
    if(d){ setDensity(d.dataset.setDensity); return; }
    const m = e.target.closest('[data-set-mode]');
    if(m){ setMode(m.dataset.setMode); return; }
  });
}

/* ============================================================
   GLOBAL SEARCH (filters sidebar)
   ============================================================ */
function initSearch(){
  const input = document.getElementById('globalSearch');
  const apply = ()=>{
    const q = input.value.trim().toLowerCase();
    document.querySelectorAll('#nav .nav-group').forEach(g=>{
      let any = false;
      g.querySelectorAll('.nav-item').forEach(it=>{
        const match = !q || it.textContent.toLowerCase().includes(q);
        it.style.display = match ? '' : 'none';
        if(match) any = true;
      });
      g.style.display = any ? '' : 'none';
      if(q && any) g.classList.remove('collapsed');
    });
    const quick = document.querySelector('#nav .nav-quick');
    if(quick){
      let any = false;
      quick.querySelectorAll('.nav-item').forEach(it=>{
        const match = !q || it.textContent.toLowerCase().includes(q);
        it.style.display = match ? '' : 'none';
        if(match) any = true;
      });
      quick.style.display = any ? '' : 'none';
    }
  };
  input.addEventListener('input', apply);

}

/* ============================================================
   KEYBOARD SHORTCUTS (sequence: g then key)
   ============================================================ */
function initShortcuts(){
  document.addEventListener('keydown', e=>{
    // Ignore if typing in input/textarea/select
    const tag = (e.target.tagName || '').toLowerCase();
    const isTyping = tag === 'input' || tag === 'textarea' || tag === 'select' || e.target.isContentEditable;

    if(e.key === 'Escape'){
      if(document.querySelector('#shortcutsModal.open'))return closeShortcuts();
      if(document.querySelector('#simDrawer.open'))return document.getElementById('simClose').click();
      if(document.body.classList.contains('sidebar-open'))return document.getElementById('sidebarClose').click();
      if(document.querySelector('#themePop.open')){
        document.getElementById('themeBtn').click();
        document.getElementById('themeBtn').focus();
        return;
      }
      document.body.classList.remove('focus-mode');
      return;
    }
    if(document.querySelector('dialog[open],#shortcutsModal.open,#palette.open'))return;
    if(isTyping) return;

    if(e.key === '?'){
      e.preventDefault();
      openShortcuts();
      return;
    }

    if(e.key === 'f' || e.key === 'F'){
      e.preventDefault();
      document.body.classList.toggle('focus-mode');
      return;
    }

    if(e.key === 'd' || e.key === 'D'){
      // only if not in sequence buffer
      if(state.shortcuts.buffer !== 'g'){
        e.preventDefault();
        setMode(state.mode === 'light' ? 'dark' : 'light');
        return;
      }
    }

    // Sequence buffer
    if(e.key === 'g'){
      state.shortcuts.buffer = 'g';
      clearTimeout(state.shortcuts.timer);
      state.shortcuts.timer = setTimeout(()=>{ state.shortcuts.buffer = ''; }, 1000);
      return;
    }
    if(state.shortcuts.buffer === 'g'){
      clearTimeout(state.shortcuts.timer);
      state.shortcuts.buffer = '';
      const map = { d:'dashboard', q:'quality', s:'safety', p:'patient-directory', c:'clinical-pathway', m:'spm', r:'program-rtl' };
      const dest = map[e.key.toLowerCase()];
      if(dest){
        e.preventDefault();
        navigate(dest);
      }
    }
  });
}

/* ============================================================
   TOAST
   ============================================================ */
function toast(msg, tone=''){
  const wrap = document.getElementById('toastWrap');
  const el = document.createElement('div');
  el.className = 'toast' + (tone ? ' ' + tone : '');
  el.textContent = msg;
  wrap.appendChild(el);
  const close=document.createElement('button');
  close.type='button';
  close.textContent='×';
  close.setAttribute('aria-label','Tutup pemberitahuan');
  el.append(close);
  const dismiss=()=>{
    el.classList.add('leaving');
    Promise.allSettled(el.getAnimations().map(animation=>animation.finished)).then(()=>el.remove());
  };
  close.addEventListener('click',dismiss,{once:true});
  if(tone!=='danger')setTimeout(dismiss,4000);
}

/* ============================================================
   BOOT
   ============================================================ */
function boot(){
  // Apply stored appearance
  applyAppearance();

  // Hydrate static icons
  hydrateIcons();

  // Render nav
  renderNav();

  // Init components
  initTopbar();
  initModals();
  initSearch();
  initPalette();
  initSim();
  initShortcuts();

  // Route
  const { view, sub } = parseHash();
  state.view = VIEWS[view] ? view : 'dashboard';
  state.sub = sub;

  if(!VIEWS[view]){
    history.replaceState(null, '', '#/dashboard');
  }

  updateNavActive();
  renderView();

  // Also update active nav on hashchange
  window.addEventListener('hashchange', ()=>{
    const { view, sub } = parseHash();
    state.view = VIEWS[view] ? view : 'dashboard';
    state.sub = sub;
    if(!VIEWS[view]){
      history.replaceState(null, '', '#/dashboard');
    }
    updateNavActive();
    renderView();
    // Scroll to main for screen readers
    document.getElementById('canvas').focus({preventScroll:true});
  });

  // Sim state persistence
  if(state.sim !== 'normal'){
    // Don't auto-apply on boot; let user opt in via sim panel
    // (we keep state.sim but treat boot as normal)
    state.sim = 'normal';
    Storage.set('sim', 'normal');
  }
  renderSimList();
}

document.addEventListener('DOMContentLoaded', boot);
