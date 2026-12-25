// Browser interaction checks against locally served synthetic WASM build.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdtemp, readFile, rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
// Owner-approved mode and brand values. Verify computed tokens, including system mode.
const approved={
  "alkadrie/terang": {
    "canvas": "#f7f8fa",
    "surface": "#ffffff",
    "elevated": "#ffffff",
    "field": "#f0f2f5",
    "text": "#191c21",
    "muted": "#505966",
    "border": "#dce0e6",
    "control-border": "#757e89",
    "success": "#116435",
    "warning": "#8b4708",
    "danger": "#ae2424",
    "info": "#135886",
    "header-bg": "#ffffff",
    "header-text": "#191c21",
    "header-muted": "#505966",
    "header-border": "#dce0e6",
    "nav": "#ffffff",
    "nav-text": "#191c21",
    "nav-muted": "#505966",
    "error": "#ae2424",
    "bg": "#f7f8fa",
    "brand": "#15843f",
    "brand-700": "#106631",
    "brand-2": "#1f9d4e",
    "accent": "#ffc400",
    "on-brand": "#ffffff"
  },
  "minimalis/terang": {
    "canvas": "#f7f8fa",
    "surface": "#ffffff",
    "elevated": "#ffffff",
    "field": "#f0f2f5",
    "text": "#191c21",
    "muted": "#505966",
    "border": "#dce0e6",
    "control-border": "#757e89",
    "success": "#116435",
    "warning": "#8b4708",
    "danger": "#ae2424",
    "info": "#135886",
    "header-bg": "#ffffff",
    "header-text": "#191c21",
    "header-muted": "#505966",
    "header-border": "#dce0e6",
    "nav": "#ffffff",
    "nav-text": "#191c21",
    "nav-muted": "#505966",
    "error": "#ae2424",
    "bg": "#f7f8fa",
    "brand": "#18181b",
    "brand-700": "#09090b",
    "brand-2": "#52525b",
    "accent": "#71717a",
    "on-brand": "#ffffff"
  },
  "modern/terang": {
    "canvas": "#f7f8fa",
    "surface": "#ffffff",
    "elevated": "#ffffff",
    "field": "#f0f2f5",
    "text": "#191c21",
    "muted": "#505966",
    "border": "#dce0e6",
    "control-border": "#757e89",
    "success": "#116435",
    "warning": "#8b4708",
    "danger": "#ae2424",
    "info": "#135886",
    "header-bg": "#ffffff",
    "header-text": "#191c21",
    "header-muted": "#505966",
    "header-border": "#dce0e6",
    "nav": "#ffffff",
    "nav-text": "#191c21",
    "nav-muted": "#505966",
    "error": "#ae2424",
    "bg": "#f7f8fa",
    "brand": "#163c6b",
    "brand-700": "#0f294a",
    "brand-2": "#2d62a3",
    "accent": "#3979c9",
    "on-brand": "#ffffff"
  },
  "alkadrie/gelap": {
    "canvas": "#101216",
    "surface": "#181b20",
    "elevated": "#20242b",
    "field": "#22262d",
    "text": "#f4f5f7",
    "muted": "#b6bfcc",
    "border": "#353b45",
    "control-border": "#87909d",
    "success": "#73dfa2",
    "warning": "#ffc36c",
    "danger": "#ff9797",
    "info": "#82cfff",
    "header-bg": "#181b20",
    "header-text": "#f4f5f7",
    "header-muted": "#b6bfcc",
    "header-border": "#353b45",
    "nav": "#181b20",
    "nav-text": "#f4f5f7",
    "nav-muted": "#b6bfcc",
    "error": "#ff9797",
    "bg": "#101216",
    "brand": "#4ade80",
    "brand-700": "#86efac",
    "brand-2": "#15843f",
    "accent": "#ffc400",
    "on-brand": "#052e16"
  },
  "minimalis/gelap": {
    "canvas": "#101216",
    "surface": "#181b20",
    "elevated": "#20242b",
    "field": "#22262d",
    "text": "#f4f5f7",
    "muted": "#b6bfcc",
    "border": "#353b45",
    "control-border": "#87909d",
    "success": "#73dfa2",
    "warning": "#ffc36c",
    "danger": "#ff9797",
    "info": "#82cfff",
    "header-bg": "#181b20",
    "header-text": "#f4f5f7",
    "header-muted": "#b6bfcc",
    "header-border": "#353b45",
    "nav": "#181b20",
    "nav-text": "#f4f5f7",
    "nav-muted": "#b6bfcc",
    "error": "#ff9797",
    "bg": "#101216",
    "brand": "#f4f4f5",
    "brand-700": "#ffffff",
    "brand-2": "#a1a1aa",
    "accent": "#a1a1aa",
    "on-brand": "#09090b"
  },
  "modern/gelap": {
    "canvas": "#101216",
    "surface": "#181b20",
    "elevated": "#20242b",
    "field": "#22262d",
    "text": "#f4f5f7",
    "muted": "#b6bfcc",
    "border": "#353b45",
    "control-border": "#87909d",
    "success": "#73dfa2",
    "warning": "#ffc36c",
    "danger": "#ff9797",
    "info": "#82cfff",
    "header-bg": "#181b20",
    "header-text": "#f4f5f7",
    "header-muted": "#b6bfcc",
    "header-border": "#353b45",
    "nav": "#181b20",
    "nav-text": "#f4f5f7",
    "nav-muted": "#b6bfcc",
    "error": "#ff9797",
    "bg": "#101216",
    "brand": "#93bbff",
    "brand-700": "#bfd7ff",
    "brand-2": "#3979c9",
    "accent": "#60a5fa",
    "on-brand": "#07162a"
  }
};
const browser=await chromium.launch({headless:true,args:['--no-sandbox']});
try {
 const context=await browser.newContext({viewport:{width:1280,height:800}});
 const page=await context.newPage();
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 const localUrl='http://127.0.0.1:8765/';
 const pagesHeaders=await (await context.request.get(localUrl+'_headers')).text();
 const contentPolicy=pagesHeaders.match(/^  Content-Security-Policy: (.+)$/m)?.[1];
 assert.ok(contentPolicy,'Release build must emit its CSP');
 await context.route(localUrl,async route=>{
   const response=await route.fetch();
   await route.fulfill({response,headers:{...response.headers(),'content-security-policy':contentPolicy}});
 });
 const firstPaint=await context.newPage();
 await firstPaint.addInitScript(()=>{
   localStorage.setItem('aureka-theme','velvet-onyx');
   localStorage.removeItem('aureka-mode-preference');
 });
 await firstPaint.route('**/*.wasm',route=>route.abort());
 await firstPaint.goto(localUrl);
 assert.equal(await firstPaint.locator('html').getAttribute('data-mode'),'dark');
 assert.equal(await firstPaint.locator('html').getAttribute('data-theme'),'modern');
 assert.equal(await firstPaint.locator('html').evaluate(el=>getComputedStyle(el).backgroundColor),'rgb(13, 15, 18)');
 assert.equal(await firstPaint.locator('.shell').count(),0);
 await firstPaint.evaluate(()=>localStorage.clear());
 await firstPaint.close();
 await page.goto('http://127.0.0.1:8765/',{waitUntil:'networkidle'});
 if (await page.locator('#aureka-gateway').isVisible().catch(() => false)) {
   await page.locator('#aureka-gateway[data-landing-design="public-overview"]').waitFor();
   await page.locator('#gw-mode-toggle').waitFor();
   await page.locator('#tabLogin').waitFor();
   await page.locator('#tabSignup').waitFor();
   await assertLegacyControls(page);
   await page.locator('#gw-mode-toggle').click();
   await page.locator('#tabSignup').click();
   await page.locator('#tabLogin').click();
   await page.route('**/api/v1/managed/username-login', async route => {
     await route.fulfill({
       json: {
         access_token: 'a'.repeat(64),
         expires_in: 900,
         session: {
           user_id: '00000000-0000-4000-8000-000000000001',
           role_code: 'ADMIN',
           primary_room_id: 30,
           must_change_password: false,
         },
       },
     });
   });
   await page.route('**/api/v1/quality/catalog', async route => {
     await route.fulfill({
       json: { rooms: [], profiles: [], spm: [], mappings: [] },
     });
   });
   await page.locator('#aureka-gateway input[type="email"], #aureka-gateway input[type="text"]').first().fill('synthetic.admin');
   await page.locator('#aureka-gateway input[type="password"]').first().fill('synthetic-password');
   await page.locator('#aureka-gateway button[type="submit"]').first().click();
   await page.locator('main#main').waitFor();
   for (const slug of ['#/quality', '#/safety', '#/dashboard-exec', '#/dashboard']) {
     await page.evaluate(h => { location.hash = h; }, slug);
     await page.locator('main#main').waitFor();
   }
   assert.deepEqual(errors, []);
   console.log('AUREKA_OPSI_C_SMOKE=gateway, mode-toggle, neon-login, main-shell, routes, zero-errors');
   await browser.close();
   process.exit(0);
 }
 await page.locator('#calculate').waitFor();
 const entry=await context.newPage();
 await entry.route('**/api/v1/native/login', async route=>{
   assert.deepEqual(route.request().postDataJSON(),{username:'synthetic.admin',password:'synthetic-password'});
   await route.fulfill({json:{access_token:'a'.repeat(64),expires_in:900,session:{user_id:'00000000-0000-4000-8000-000000000001',role_code:'ADMIN',primary_room_id:30,must_change_password:false}}});
 });
 await entry.route('**/api/v1/native/logout', async route=>{
   assert.equal(route.request().headers().authorization,'Bearer '+'a'.repeat(64));
   await route.fulfill({json:{signed_out:true}});
 });
 await entry.goto(localUrl+'#landing');
 await entry.locator('#public-landing').waitFor();
 assert.equal(await entry.locator('.entry-indicator').count(),0);
 assert.equal(await entry.locator('#gateway-access').getAttribute('href'),'#native-session');
 assert.equal(await entry.locator('#workspace-nav').count(),0);
 await entry.locator('#gateway-access').click();
 await entry.locator('#native-user').fill('synthetic.admin');
 await entry.locator('#native-password').fill('synthetic-password');
 await entry.locator('#native-password').press('Enter');
 await entry.locator('#actionable-dashboard').waitFor();
 assert.match(await entry.locator('#header-account').innerText(),/synthetic.admin/);
 await entry.evaluate(()=>location.hash='#/pengaturan/profile');
 await entry.locator('#workspace-route[data-workspace-section="profile"]').waitFor();
 await entry.locator('#header-account summary').click();
 await entry.getByRole('button',{name:'Keluar dari AUREKA'}).click();
 await entry.locator('#native-login').waitFor();
 assert.equal(await entry.locator('#header-account a[href="#native-session"]').count(),1);
 await entry.close();
 console.log('AUREKA_ENTRY_ACCOUNT=landing, login, header, navigation and logout');
 const loadedFont = await page.evaluate(async()=>{
   const faces=await document.fonts.load('600 16px "Plus Jakarta Sans"','AUREKA');
   return faces.some(face=>face.family.replaceAll('"','')==='Plus Jakarta Sans'&&face.status==='loaded')&&getComputedStyle(document.documentElement).fontFamily.includes('Plus Jakarta Sans');
 });
 assert.equal(loadedFont,true,'source typography must load without external requests');
 await page.keyboard.press('Tab');
 assert.equal(await page.evaluate(()=>document.activeElement?.className),'skip-link');
 await page.keyboard.press('Enter');
 assert.equal(await page.evaluate(()=>document.activeElement?.id),'main-content');
 assert.equal(new URL(page.url()).hash,'');
 const blockedScript=await page.evaluate(()=>new Promise(resolve=>{
   setTimeout(()=>resolve(null),5000);
   addEventListener('securitypolicyviolation',event=>resolve(event.effectiveDirective),{once:true});
   const script=document.createElement('script');
   script.textContent='document.documentElement.dataset.unapprovedScript = "true";';
   document.head.append(script);
 }));
 assert.equal(blockedScript,'script-src-elem');
 assert.equal(await page.locator('html').getAttribute('data-unapproved-script'),null);
 const kinds=['sum','coverage','clinical-pathway','incident-grading','realcost','logbook','spm'];
 for(const kind of kinds){
   await page.selectOption('#calculator',kind);
   await page.click('#calculate');
   const result=JSON.parse(await page.locator('#result').innerText());
   assert.notEqual(result,null,kind);
   if(kind==='sum')assert.equal(result.sum,6);
   if(kind==='coverage')assert.equal(result.percentage,80);
   if(kind==='spm')assert.equal(result.aggregate.value,26/30*100);
 }
 await page.selectOption('#calculator','sum');
 await page.fill('#synthetic-input','{"patient_id":"synthetic","values":[1]}');
 await page.click('#calculate');
 assert.match(await page.locator('#result').innerText(),/Input tidak valid/);
 await page.click('#reset');
 await page.click('#calculate');
 assert.equal(JSON.parse(await page.locator('#result').innerText()).sum,6);
 await page.locator('#header-appearance-trigger').click();
 for(const theme of ['alkadrie','minimalis','modern'])for(const mode of ['light','dark','system']){
   await page.selectOption('#theme',theme);
   await page.selectOption('#mode',mode);
   assert.equal(await page.locator('.shell').getAttribute('data-theme'),theme);
   assert.equal(await page.locator('.shell').getAttribute('data-mode'),mode);
 }
 for(const theme of ['alkadrie','minimalis','modern'])for(const [mode,sourceMode] of [['light','terang'],['dark','gelap']]){
   await page.selectOption('#theme',theme);
   await page.selectOption('#mode',mode);
   const actual=await page.locator('.shell').evaluate((el,keys)=>Object.fromEntries(keys.map(k=>[k,getComputedStyle(el).getPropertyValue('--'+k).trim()])),Object.keys(approved[theme+'/'+sourceMode]));
   assert.deepEqual(actual,approved[theme+'/'+sourceMode]);
 }
 await page.selectOption('#mode','system');
 for(const colorScheme of ['light','dark']){
   await page.emulateMedia({colorScheme});
   const accent=await page.locator('.shell').evaluate(el=>getComputedStyle(el).getPropertyValue('--accent').trim());
   assert.equal(accent,approved['modern/'+(colorScheme==='light'?'terang':'gelap')].accent);
 }
 const peer = await context.newPage();
 await peer.goto(page.url());
 await peer.locator('#theme').waitFor({state:'attached'});
 await page.selectOption('#theme', 'minimalis');
 await page.selectOption('#mode', 'dark');
 await peer.waitForFunction(() => document.querySelector('.shell')?.dataset.theme === 'minimalis'
   && document.querySelector('.shell')?.dataset.mode === 'dark');
 await peer.reload();
 await peer.waitForFunction(() => document.querySelector('.shell')?.dataset.theme === 'minimalis'
   && document.querySelector('.shell')?.dataset.mode === 'dark');
 await peer.evaluate(() => {
   localStorage.removeItem('aureka-mode-preference');
   localStorage.setItem('aureka-theme', 'warm-silk');
 });
 await page.waitForFunction(() => document.querySelector('.shell')?.dataset.mode === 'light');
 await peer.reload();
 await peer.waitForFunction(() => document.querySelector('.shell')?.dataset.theme === 'minimalis'
   && document.querySelector('.shell')?.dataset.mode === 'light');
 await peer.locator('#header-appearance-trigger').click();
 await peer.selectOption('#theme', 'modern');
 await peer.reload();
 await peer.waitForFunction(() => document.querySelector('.shell')?.dataset.theme === 'modern'
   && document.querySelector('.shell')?.dataset.mode === 'light');
 await peer.close();
 console.log('AUREKA_THEME_PREFERENCES=reload, cross-tab synchronization, legacy theme and mode');
 await page.selectOption('#mode','system');
 await page.locator('#header-appearance-trigger').click();
 console.log('AUREKA_APPROVED_PALETTES=6 palettes, mode and brand tokens, system mode light and dark');
 const appearance = await context.newPage();
 await appearance.goto(new URL('#/pengaturan/appearance', page.url()).href);
 const settings = appearance.locator('#appearance-settings');
 await settings.waitFor();
 for(const width of [320,390,768,1024,1366]){
   await appearance.setViewportSize({width,height:844});
   const tooSmall=await settings.locator('select,button,.spatial-check').evaluateAll((nodes,min)=>
     nodes.filter(n=>n.getBoundingClientRect().height<min).length,width<=768?48:44);
   assert.equal(tooSmall,0,'Appearance control target size at '+width);
 }
 await appearance.setViewportSize({width:1280,height:800});
 await appearance.locator('#header-appearance-trigger').click();
 await appearance.locator('#theme').selectOption('modern');
 await appearance.locator('#header-appearance-trigger').click();
 const preferences = [
   ['Ukuran teks', 'l', 'data-aureka-text-size', 'm'],
   ['Kepadatan ruang kerja', 'compact', 'data-aureka-density', 'comfortable'],
   ['Kepadatan tabel', 'relaxed', 'data-aureka-table-density', 'regular'],
   ['Lebar baca', 'focused', 'data-aureka-reading-width', 'fluid'],
   ['Animasi', 'off', 'data-motion', 'on'],
   ['Latar ruang kerja', 'soft', 'data-aureka-surface', 'canvas'],
   ['Material', 'aurora', 'data-aureka-material', 'acrylic'],
   ['Kontras', 'high', 'data-aureka-contrast', 'standard'],
   ['Pemisah', 'none', 'data-aureka-dividers', 'subtle'],
   ['Header', 'standard', 'data-aureka-header', 'minimal'],
 ];
 const appearanceShell = appearance.locator('.shell');
 await appearance.evaluate(()=>window.addEventListener('aureka:appearance-change',e=>{window.lastAppearance=e.detail;}));
 for (const [label, value, attribute] of preferences) {
   await settings.getByRole("combobox",{name:label,exact:true}).selectOption(value);
   assert.equal(await appearanceShell.getAttribute(attribute), value);
   assert.equal(await appearance.locator('html').getAttribute(attribute), value);
 }
 assert.deepEqual(await appearance.evaluate(()=>window.lastAppearance),
   await appearance.evaluate(()=>JSON.parse(localStorage.getItem('aureka:appearance:v2'))));
 await appearance.reload();
 await settings.waitFor();
 for (const [label, value, attribute] of preferences) {
   assert.equal(await settings.getByRole("combobox",{name:label,exact:true}).inputValue(), value);
   assert.equal(await appearanceShell.getAttribute(attribute), value);
 }
 assert.equal(await appearance.locator('.main').evaluate(el => getComputedStyle(el).maxWidth), '1000px');
 await settings.getByRole('button', {name:'Reset preferensi tampilan'}).click();
 await appearance.reload();
 await settings.waitFor();
 for (const [label, , attribute, defaultValue] of preferences) {
   assert.equal(await settings.getByRole("combobox",{name:label,exact:true}).inputValue(), defaultValue);
   assert.equal(await appearanceShell.getAttribute(attribute), defaultValue);
 }
 assert.equal(await appearanceShell.getAttribute('data-theme'), 'modern');
 // Legacy fallback is used only if v2 is absent or empty, including across tabs.
 const otherTab = await context.newPage();
 await otherTab.goto(appearance.url());
 await otherTab.locator('#appearance-settings').waitFor();
 await otherTab.evaluate(()=>{
   localStorage.setItem('aureka-text-size','sangat-besar');
   localStorage.setItem('aureka-motion','off');
   localStorage.removeItem('aureka:appearance:v2');
 });
 await appearance.waitForFunction(()=>document.documentElement.dataset.aurekaTextSize==='l' && document.documentElement.dataset.motion==='off');
 await otherTab.evaluate(()=>localStorage.setItem('aureka:appearance:v2','{'));
 await appearance.waitForFunction(()=>document.documentElement.dataset.aurekaTextSize==='m' && document.documentElement.dataset.motion==='on');
 await otherTab.evaluate(()=>{
   localStorage.removeItem('aureka-text-size');
   localStorage.removeItem('aureka-motion');
 });
 await otherTab.close();
 await settings.getByRole('button', {name:'Reset preferensi tampilan'}).click();
 const restricted = await context.newPage();
 await restricted.addInitScript(()=>{
   const save = Storage.prototype.setItem;
   Storage.prototype.setItem = function(key,value) {
     if(key==='aureka:appearance:v2') throw new DOMException('Blocked','QuotaExceededError');
     return save.call(this,key,value);
   };
 });
 await restricted.goto(appearance.url());
 await restricted.locator('#appearance-settings').getByLabel('Ukuran teks').selectOption('xs');
 assert.equal(await restricted.locator('.shell').getAttribute('data-aureka-text-size'),'xs');
 await restricted.locator('#appearance-settings').getByText(/Penyimpanan browser/).waitFor();
 await restricted.close();
 // All spatial combinations use the same route registry and avoid page overflow.
 const spatial=appearance.locator('.spatial-settings');
 const positions=['Kiri','Atas','Bawah','Kanan'];
 const modes=['Lengkap','Ringkas','Tersembunyi'];
 for(const width of [390,768,769,959,960,1280]){
   await appearance.setViewportSize({width,height:844});
   for(const position of positions){
     await spatial.getByRole('button',{name:position,exact:true}).click();
     for(const mode of modes){
       await spatial.getByRole('button',{name:mode,exact:true}).click();
       assert.equal(await appearance.locator('a.workspace-link').count(),19);
       assert.equal(await appearance.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,`spatial ${width} ${position} ${mode}`);
       if(mode==='Ringkas'&&width>=960&&(position==='Kiri'||position==='Kanan')){
         const rail=await appearance.locator('.sidebar').boundingBox();
         assert.ok(rail&&rail.width<=72,'compact rail uses icon width');
         const category=appearance.locator('details[data-arctic-category="clinical_performance"]');
         if(!await category.evaluate(el=>el.open)) await category.locator('summary').click();
         assert.equal(await category.locator('a[href="#/peningkatan-kinerja-klinis"]').isVisible(),true);
         await category.locator('summary').press('Escape');
         assert.equal(await category.evaluate(el=>el.open),false);
       }
     }
   }
 }
 await spatial.getByRole('button',{name:'Reset navigasi'}).click();
 await appearance.close();
 console.log('AUREKA_APPEARANCE_SETTINGS=ten persisted controls, reading width, reset; 72 spatial combinations, compact rail and Escape');
 assert.equal(await page.locator('#portal-inm-panel [data-indicator]').count(),13);
 await page.click('#portal-kp');
 assert.equal(await page.locator('#portal-kp-panel').isVisible(),true);
 assert.equal(await page.locator('#portal-inm-panel').isVisible(),false);
 assert.match(await page.locator('#portal-kp-panel').innerText(),/KTD/);
 await page.click('#portal-risk');
 assert.match(await page.locator('#portal-risk-panel').innerText(),/Terkendali/);
 await page.click('#portal-cert');
 assert.match(await page.locator('#portal-cert-panel').innerText(),/belum terhubung/);
 await page.click('#portal-inm');
 assert.match(await page.locator('#public-preview').innerText(),/Data contoh, bukan capaian rumah sakit/);
 console.log('AUREKA_PUBLIC_PREVIEW=13 indicators, KP, risk and unavailable certificate state');
 assert.equal(await page.locator('[data-coverage=active]').innerText(),'6');
 await page.selectOption('#quality-month','2');
 assert.equal(await page.locator('[data-coverage=active]').innerText(),'6');
 assert.equal(await page.locator('#quality-result').innerText(),'Memenuhi target');
 await page.fill('#quality-actual','75');
 assert.equal(await page.locator('#quality-result').innerText(),'Belum memenuhi target');
 await page.fill('#quality-target','target belum ditetapkan pada sumber 2026');
 assert.equal(await page.locator('#quality-result').innerText(),'Belum dapat dinilai');
 console.log('AUREKA_QUALITY_PREVIEW=monthly coverage and governed target states');
 assert.match(await page.locator('#cp-summary').innerText(),/80\.00%/);
 await page.fill('#cp-pass','0');
 await page.fill('#cp-fail','0');
 assert.match(await page.locator('#cp-summary').innerText(),/Belum dapat dinilai/);
 await page.selectOption('#incident-kind','Sentinel');
 assert.match(await page.locator('#incident-summary').innerText(),/Merah/);
 await page.selectOption('#incident-likelihood','');
 await page.selectOption('#incident-impact','');
 assert.match(await page.locator('#incident-summary').innerText(),/Merah/);
 await page.selectOption('#incident-kind','KTD');
 assert.match(await page.locator('#incident-summary').innerText(),/Belum dapat dinilai/);
 const spmBook=page.locator('#spm-form .spm-logbook');
 assert.doesNotMatch(await spmBook.textContent(),/pembilang|penyebut/i);
 for(const answer of ['1','0']){
   await spmBook.getByLabel("Hasil pengamatan").selectOption(answer);
   await spmBook.getByRole("button",{name:"Tambah catatan"}).click();
 }
 assert.match(await spmBook.locator("output").innerText(),/50 % .*Target belum tercapai/);
 await spmBook.getByRole("button",{name:"Hapus catatan 2"}).click();
 assert.match(await spmBook.locator("output").innerText(),/100 % .*Target tercapai/);
 await page.click('#paste-validate');
 assert.match(await page.locator('#paste-status').innerText(),/2 baris material/);
 assert.equal(await page.locator('#paste-export').isVisible(),true);
 const download=page.waitForEvent('download');
 await page.click('#paste-export');
 assert.equal((await download).suggestedFilename(),'aureka-validasi-sintetis.csv');
 await page.fill('#paste-input','Indikator\tUnknown\nA\t1');
 await page.click('#paste-validate');
 assert.match(await page.locator('#paste-status').innerText(),/header yang tidak cocok/);
 assert.equal(await page.locator('#paste-export').isVisible(),false);
 console.log('AUREKA_STRUCTURED_FORMS=clinical, incident, SPM, paste validation and CSV download');
 assert.match(await page.locator('#gov-summary').innerText(),/Lewat tenggat: 1/);
 await page.selectOption('#gov-status','selesai');
 assert.match(await page.locator('#gov-summary').innerText(),/Lewat tenggat: 0/);
 await page.check('#gov-complete');
 assert.match(await page.locator('#gov-summary').innerText(),/Siklus belum lengkap: 0/);
 assert.match(await page.locator('#oppe-summary').innerText(),/100\.00%/);
 await page.selectOption('#oppe-clinical','not_met');
 await page.selectOption('#oppe-critical','critical');
 assert.match(await page.locator('#oppe-summary').innerText(),/Perlu tinjauan/);
 await page.selectOption('#oppe-behavior','pending');
 assert.match(await page.locator('#oppe-summary').innerText(),/Belum dapat dihitung/);
 console.log('AUREKA_GOVERNANCE_FORMS=PDSA review and OPPE completeness/criticality');
 let stageCalls=0;
 let heldProfile;
 let profileStarted;
 await page.route('**/api/v1/staging/**',async route=>{
   const req=route.request(),url=new URL(req.url()),path=url.pathname;
   const reply=(body,status=200)=>route.fulfill({status,contentType:'application/json',body:JSON.stringify(body)});
   if(path.endsWith('/capabilities'))return reply({staging_session:true,quality_reads:true});
   if(path.endsWith('/login')){
     assert.equal(req.postDataJSON().username,'unit.test');
     return reply({access_token:'synthetic.header.signature',session:{user_id:'00000000-0000-4000-8000-000000000001',role:'PIC',primary_room_id:30,must_change_password:false}});
   }
   assert.equal(req.headers().authorization,'Bearer synthetic.header.signature');
   if(path.endsWith('/logout'))return reply({signed_out:true});
   assert.equal(url.searchParams.get('room_id'),'30');
   assert.equal(url.searchParams.get('year'),'2026');
   stageCalls++;
   if(path.endsWith('/profiles')&&heldProfile){
     profileStarted();
     await heldProfile;
   }
   if(path.endsWith('/profiles'))return reply({room_id:30,year:2026,items:[{id:url.searchParams.has('after')?'00000000-0000-4000-8000-000000000002':'00000000-0000-4000-8000-000000000001',room_id:30,profile_year:2026,status:'published',is_active:true,code:url.searchParams.has('after')?'SYN2':'SYN1',title:'Synthetic profile',target_operator:'>=',target_value:80}],next_cursor:url.searchParams.has('after')?null:'00000000-0000-4000-8000-000000000001'});
   if(path.endsWith('/month-counts'))return reply({room_id:30,year:2026,items:[{room_id:30,month:1,measurement_grain:'monthly',total:5}]});
   return reply({room_id:30,year:2026,items:[{room_id:30,month:1,latest_period:'2026-01-31',total:5}]});
 });
 await page.click('#staging-check');
 await page.locator('#staging-login').waitFor({state:'visible'});
 await page.fill('#staging-user','unit.test');
 await page.fill('#staging-password','synthetic');
 await page.click('#staging-login');
 await page.locator('#staging-data-panel').waitFor({state:'visible'});
 assert.equal(await page.locator('#staging-password').inputValue(),'');
 await page.click('#staging-load');
 await page.locator('#staging-profiles tr').waitFor();
 assert.match(await page.locator('#staging-profiles').innerText(),/SYN1/);
 assert.match(await page.locator('#staging-counts').innerText(),/monthly/);
 assert.match(await page.locator('#staging-reports').innerText(),/2026-01-31/);
 await page.click('#staging-next');
 await page.getByText('SYN2',{exact:true}).waitFor();
 assert.equal(stageCalls,6);
 await page.click('#staging-logout');
 await page.locator('#staging-login-panel').waitFor({state:'visible'});
 assert.equal(await page.locator('#staging-profiles tr').count(),0);
 assert.equal(await page.evaluate(()=>localStorage.getItem('access_token')),null);
 console.log('AUREKA_STAGING_UI=capability, login, three read tables, cursor, logout (mock)');
 await page.fill('#staging-user','unit.test');
 await page.fill('#staging-password','synthetic');
 await page.click('#staging-login');
 await page.locator('#staging-data-panel').waitFor({state:'visible'});
 const profileRequest=new Promise(resolve=>{profileStarted=resolve;});
 let releaseProfile;
 heldProfile=new Promise(resolve=>{releaseProfile=resolve;});
 const callsBeforeNavigation=stageCalls;
 await page.click('#staging-load');
 await profileRequest;
 await page.evaluate(()=>location.hash='#/dashboard');
 await page.locator('#staging-session').waitFor({state:'detached'});
 releaseProfile();
 await page.evaluate(()=>location.hash='#preview');
 await page.locator('#staging-session').waitFor();
 assert.equal(await page.locator('#staging-data-panel').isVisible(),false);
 assert.equal(await page.locator('#staging-profiles tr').count(),0);
 assert.equal(stageCalls,callsBeforeNavigation+1);
 console.log('AUREKA_STAGING_SCOPE=late response ignored after leaving the laboratory');
 await page.setViewportSize({width:390,height:844});
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),true);
 await page.locator('#workspace-nav').waitFor({state:'hidden'});
 assert.equal(await page.locator('#mobile-menu-toggle').getAttribute('aria-expanded'),'false');
 await page.locator('#mobile-menu-toggle').click();
 await page.locator('#workspace-nav').waitFor({state:'visible'});
 assert.equal(await page.locator('#mobile-menu-toggle').getAttribute('aria-expanded'),'true');
 assert.equal(await page.locator('.legacy-mobile-dock button').count(),5);
 assert.deepEqual(await page.locator('.legacy-mobile-dock button').allInnerTexts(),['Ringkasan','Indikator','Insiden','Risiko','Lainnya']);
 await page.keyboard.press("Escape");
 await page.locator('[data-mobile-destination="#/indikator-mutu"]').click();
 await page.locator('#workspace-route[data-workspace-section="quality-overview"]').waitFor();
 assert.equal(await page.locator('[data-mobile-destination="#/indikator-mutu"]').getAttribute('aria-current'),'page');
 await page.locator('#mobile-menu-toggle').click();
 const clinicalCategory=page.locator('details[data-arctic-category="clinical_performance"]');
 await clinicalCategory.waitFor({state:'visible'});
 if(!await clinicalCategory.evaluate(node=>node.open)) await clinicalCategory.locator('summary').click();
 const clinicalDestination=clinicalCategory.locator('a.workspace-link[href="#/peningkatan-kinerja-klinis"]');
 await clinicalDestination.press('Escape');
 await page.locator('#workspace-nav').waitFor({state:'hidden'});
 assert.equal(await page.locator('#mobile-menu-toggle').getAttribute('aria-expanded'),'false');
 assert.equal(await page.evaluate(()=>document.activeElement?.id),'mobile-menu-toggle');
 await page.locator('#mobile-menu-toggle').click();
 if(!await clinicalCategory.evaluate(node=>node.open)) await clinicalCategory.locator('summary').click();
 await clinicalDestination.click();
 // The previous route remains mounted until the hashchange is processed.
 // Wait for the actual destination, not merely the shared route container.
 await page.locator('#workspace-route[data-workspace-section="audit-pathway"]').waitFor();
 await page.locator('#workspace-nav').waitFor({state:'hidden'});
 assert.equal(await page.locator('#mobile-menu-toggle').getAttribute('aria-expanded'),'false');
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),true);
 await page.setViewportSize({width:1280,height:800});
 await page.locator('#workspace-nav').waitFor({state:'visible'});
 assert.equal(await page.locator('#mobile-menu-toggle').isVisible(),false);
 await page.setViewportSize({width:390,height:844});
 await page.locator('#workspace-nav').waitFor({state:'hidden'});
 console.log('AUREKA_MOBILE_NAVIGATION=collapsed by default, toggle, close on route, desktop resize and no overflow');
 assert.equal(await page.locator('#workspace-route').getAttribute('data-workspace-section'),'audit-pathway');
 assert.equal(await page.locator('.workspace-breadcrumb').isVisible(),true);
 assert.equal(await page.getByRole('button',{name:'Geser tab ke kanan'}).isVisible(),true);
 assert.equal(await page.locator('a.workspace-link[aria-current=page]').count(),1);
 assert.equal(await page.locator('#calculate').isVisible(),false);
 await page.locator('#workspace-route a[href="#clinical-form"]').click();
 await page.locator('#clinical-form').waitFor({state:'visible'});
 await page.goBack();
 await page.locator('#workspace-route').waitFor();
 await page.goto('http://127.0.0.1:8765/#/mutu-klinis/clinical-pathway/hasil-capaian');
 await page.locator('#workspace-route[data-workspace-section="pathway-analysis"]').waitFor();
 assert.equal(await page.locator('#workspace-route a[href="#clinical-form"]').count(),0);
 await page.reload();
 await page.locator('#workspace-route[data-workspace-section="pathway-analysis"]').waitFor();
 await page.evaluate(()=>location.hash='#mutu-klinis/clinical-pathway/hasil-capaian');
 await page.locator('#workspace-route[data-workspace-section="pathway-analysis"]').waitFor();
 assert.equal(await page.locator('.shell').getAttribute('data-theme'),'modern');
 assert.equal(await page.locator('.shell').getAttribute('data-mode'),'system');
 const moduleLinks=await page.locator('a.workspace-link').count();
 assert.equal(moduleLinks,19);
 assert.deepEqual(await page.locator('#workspace-nav [data-arctic-category]').evaluateAll(nodes=>nodes.map(node=>node.dataset.arcticCategory)),[
   'command_center','patient_registry','clinical_performance','quality_patient_safety',
   'hospital_management','education_training','director_supervisory_board','settings'
 ]);
 assert.equal(await page.locator('#workspace-nav a.workspace-link[aria-current=page]').count(),1);
 await page.locator('#workspace-route a.workspace-shortcut[href="#/dashboard"]').click();
 await page.locator('#actionable-dashboard').waitFor();
 assert.equal(await page.locator('#calculate').isVisible(),false);
 assert.equal(await page.locator('.dashboard-action').count(),4);
 assert.equal(await page.locator('#dashboard-pic-kpi .portal-value').innerText(),'3 / 5');
 assert.match(await page.locator('#dashboard-pic-kpi').innerText(),/2 belum melapor · 1 parsial/);
 assert.equal(await page.locator('#dashboard-quality-kpi .portal-value').innerText(),'33,3%');
 assert.match(await page.locator('#dashboard-quality-kpi').innerText(),/2 tercapai · 3 belum tercapai · 1 belum dinilai/);
 await page.selectOption('#dashboard-period','2026-12');
 assert.equal(await page.locator('#dashboard-pic-kpi').isVisible(),false);
  await assertLegacyControls(page);
 assert.equal(await page.locator('.dashboard-action').count(),3);
 await page.getByRole('button',{name:'Semua 7',exact:true}).click();
 assert.equal(await page.locator('.dashboard-action').count(),7);
 await page.selectOption('#dashboard-period','2027-01');
 assert.equal(await page.locator('#dashboard-pic-kpi').isVisible(),true);
 assert.equal(await page.locator('#dashboard-pic-transition').count(),0);
 await page.getByRole('button',{name:'Semua 8',exact:true}).click();
 assert.equal(await page.locator('.dashboard-action').count(),8);
 await page.getByRole('button',{name:'Belum tersedia 2',exact:true}).click();
 assert.equal(await page.locator('.dashboard-action').count(),2);
 assert.deepEqual(await page.locator('.dashboard-action .portal-value').allInnerTexts(),['—','—']);
 await page.getByRole('button',{name:'Nihil 2',exact:true}).click();
 assert.deepEqual(await page.locator('.dashboard-action .portal-value').allInnerTexts(),['0','0']);
 await page.locator('.dashboard-action a[href="#/manajemen-risiko/register"]').click();
 await page.locator('#workspace-route[data-workspace-section="register"]').waitFor();
 await page.goBack();
 await page.locator('#actionable-dashboard').waitFor();
 await page.reload();
 await page.locator('#actionable-dashboard').waitFor();
 await page.locator('#actionable-dashboard a[href="#preview"]').click();
 await page.locator('#calculate').waitFor({state:'visible'});
 console.log('AUREKA_ACTIONABLE_DASHBOARD=8 synthetic categories, filter order, unknown vs zero, route/history/reload');
 console.log('AUREKA_WORKSPACE_ROUTES=8 legacy categories, 20 links, fixture navigation, history, reload, legacy CP alias, no fabricated clinical route');
 await page.goto('http://127.0.0.1:8765/#/peningkatan-kinerja-klinis/clinical-pathway');
 await page.locator('#cp-diagnosis-list').waitFor();
 await page.locator('#cp-diagnosis-search').fill('  i63  ');
 await page.locator('#cp-diagnosis-list [data-cp-code=SIM-CP-01]').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-list [data-cp-code]').count(),1);
 await page.locator('#cp-diagnosis-search').fill('sim-cp-02');
 await page.locator('#cp-diagnosis-list [data-cp-code=SIM-CP-02]').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-list [data-cp-code]').count(),1);
 await page.locator('#cp-diagnosis-search').fill('tidak ditemukan');
 await page.getByText('Tidak ada diagnosis contoh yang cocok.').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-list [data-cp-code]').count(),0);
 await page.locator('#cp-diagnosis-clear').click();
 await page.locator('#cp-diagnosis-list [data-cp-code=SIM-CP-02]').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-list [data-cp-code]').count(),2);
 await page.locator('#cp-diagnosis-search').fill('stroke');
 await page.locator('#cp-diagnosis-list [data-cp-code=SIM-CP-02]').waitFor({state:'detached'});
 console.log('AUREKA_CP_LIBRARY_SEARCH=name, ICD-10, pathway code, no matches, clear');

 await page.getByRole('link',{name:'Stroke — contoh'}).click();
 await page.locator('#cp-diagnosis-detail[data-diagnosis=stroke]').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-detail .portal-value').first().innerText(),'80.00%');
 await page.locator('#cp-library-toggle').click();
 await page.locator('#cp-context-library, .cp-context-library #cp-diagnosis-list').first().waitFor();
 assert.equal(await page.locator('#cp-diagnosis-search').inputValue(),'stroke');
 assert.equal(await page.locator('#cp-diagnosis-detail .portal-value').first().innerText(),'80.00%');
 await page.locator('#cp-library-toggle').click();
 assert.equal(await page.locator('.cp-context-library').count(),0);
 await page.getByRole('link',{name:'Kembali ke daftar diagnosis'}).click();
 await page.locator('#cp-diagnosis-list').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-search').inputValue(),'stroke');
 await page.locator('#cp-diagnosis-clear').click();
 await page.getByRole('link',{name:'Mastektomi — contoh'}).click();
 await page.locator('#cp-diagnosis-detail[data-diagnosis=mastektomi]').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-detail .portal-value').first().innerText(),'60.00%');
 await page.goBack();
 await page.locator('#cp-diagnosis-list').waitFor();
 await page.goForward();
 await page.locator('#cp-diagnosis-detail[data-diagnosis=mastektomi]').waitFor();
 await page.reload();
 await page.locator('#cp-diagnosis-detail[data-diagnosis=mastektomi]').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-detail .portal-value').first().innerText(),'60.00%');
 assert.equal(await page.locator('#cp-diagnosis-detail[data-diagnosis=stroke]').count(),0);
 await page.goto('http://127.0.0.1:8765/#MUTU-KLINIS/Clinical-Pathway/STROKE');
 const mixedCaseStroke = page.locator('#cp-diagnosis-detail[data-diagnosis=stroke]');
 const mixedCaseMastectomy = page.locator('#cp-diagnosis-detail[data-diagnosis=mastektomi]');
 await mixedCaseStroke.waitFor();
 assert.equal(await mixedCaseStroke.locator('.portal-value').first().innerText(),'80.00%');
 assert.equal(await mixedCaseMastectomy.count(),0);
 await page.reload();
 await mixedCaseStroke.waitFor();
 await page.goto('http://127.0.0.1:8765/#/peningkatan-kinerja-klinis/clinical-pathway/MASTEKTOMI');
 await mixedCaseMastectomy.waitFor();
 assert.equal(await mixedCaseMastectomy.locator('.portal-value').first().innerText(),'60.00%');
 assert.equal(await mixedCaseStroke.count(),0);
 await page.goto('http://127.0.0.1:8765/#/peningkatan-kinerja-klinis/clinical-pathway/contoh-tidak-ada');
 await page.locator('#cp-diagnosis-missing').waitFor();
 assert.equal(await page.locator('#cp-diagnosis-detail').count(),0);
 console.log('AUREKA_CP_WORKSPACE=synthetic diagnosis list, distinct audit summaries, back/forward/reload and unknown-route isolation');
 const priorStageCalls=stageCalls;
 let unexpectedQualityRequests=0;
 page.on('request',request=>{
   if(new URL(request.url()).pathname.startsWith('/api/'))unexpectedQualityRequests++;
 });
 await page.goto('http://127.0.0.1:8765/#/indikator-mutu/monitoring');
 await page.locator('#quality-aggregate').waitFor();
 assert.equal(await page.locator('#qa-profiles li').count(),2);
 assert.match(await page.locator('#qa-counts').innerText(),/monthly: 12/);
 assert.match(await page.locator('#qa-reports').innerText(),/Jumlah laporan: 8/);
 assert.match(await page.locator('#qa-profiles').innerText(),/Target: Belum ditetapkan/);
 await page.selectOption('#qa-month','2');
 assert.match(await page.locator('#qa-counts').innerText(),/monthly: 0/);
 assert.match(await page.locator('#qa-reports').innerText(),/Periode terakhir: Belum tercatat/);
 await page.selectOption('#qa-month','3');
 assert.match(await page.locator('#qa-counts').innerText(),/Belum ada rekaman/);
 await page.selectOption('#qa-scenario','empty');
 await page.locator('#qa-empty-profiles').waitFor();
 await page.selectOption('#qa-scenario','unavailable');
 await page.locator('#qa-unavailable').waitFor();
 assert.equal(await page.locator('#qa-ready').count(),0);
 await page.selectOption('#qa-scenario','scope');
 await page.getByText('Data di luar cakupan unit.',{exact:false}).waitFor();
 assert.equal(await page.locator('#qa-profiles').count(),0);
 await page.selectOption('#qa-scenario','envelope');
 await page.locator('#qa-unavailable').waitFor();
 assert.equal(await page.locator('#qa-ready').count(),0);
 await page.selectOption('#qa-scenario','standard');
 await page.selectOption('#qa-month','1');
 assert.match(await page.locator('#qa-counts').innerText(),/monthly: 12/);
 let testBridgeCalls=0;
 page.on('request',request=>{
   if(new URL(request.url()).pathname==='/__ci/quality-browser-bridge')testBridgeCalls++;
 });
 await page.goto('http://127.0.0.1:8765/?quality-ci=1#/indikator-mutu/monitoring');
 await page.locator('#qa-ready').waitFor();
 assert.equal(await page.locator('[data-quality-mode]').getAttribute('data-quality-mode'),'fixtures');
 assert.equal(testBridgeCalls,0,'normal build has no CI bridge');
 assert.equal(stageCalls,priorStageCalls);
 assert.equal(unexpectedQualityRequests,0);
 console.log('AUREKA_QUALITY_AGGREGATE=typed projection, monthly zero vs missing, empty profiles, unavailable and wrong scope; zero API requests');
 await page.goto('http://127.0.0.1:8765/#/manajemen-risiko/register');
 await page.locator('#risk-workspace').waitFor();
 assert.equal(await page.locator('#risk-inherent').innerText(),'13 — Sedang');
 assert.equal(await page.locator('#risk-residual').innerText(),'Belum dinilai');
 await page.selectOption('#risk-likelihood','5');
 await page.selectOption('#risk-impact','4');
 assert.equal(await page.locator('#risk-inherent').innerText(),'23 — Sangat Tinggi');
 await page.selectOption('#risk-residual-likelihood','2');
 assert.equal(await page.locator('#risk-residual').innerText(),'Belum dinilai');
 await page.selectOption('#risk-residual-impact','2');
 assert.equal(await page.locator('#risk-residual').innerText(),'7 — Rendah');
 await page.selectOption('#risk-residual-impact','0');
 assert.equal(await page.locator('#risk-residual').innerText(),'Belum dinilai');
 assert.equal(await page.locator('#risk-workspace tbody td').count(),25);
 assert.equal(unexpectedQualityRequests,0);
 console.log('AUREKA_RISK_MATRIX=25 source scores, inherent/residual inputs and incomplete residual semantics');

 for(const [hash,section,id] of [
   ['#/indikator-mutu/spm','spm','spm-form'],
   ['#/keselamatan-pasien/incidents','incidents','incident-form'],
   ['#/sumber-daya-manusia/oppe-fppe','oppe-fppe','oppe-preview'],
   ['#/program/recommendations','recommendations','governance-preview']
 ]){
   await page.goto('http://127.0.0.1:8765/'+hash);
   await page.locator('#workspace-route[data-workspace-section="'+section+'"] #'+id).waitFor();
   assert.equal(await page.locator('#'+id).count(),1);
   assert.equal(await page.locator('#calculate').isVisible(),false);
   await page.reload();
   await page.locator('#workspace-route #'+id).waitFor();
   assert.equal(await page.locator('#'+id).count(),1);
 }
 await page.goto('http://127.0.0.1:8765/#spm-form');
 await page.locator('#preview #spm-form').waitFor();
 assert.equal(await page.locator('#spm-form').count(),1);
 console.log('AUREKA_DIRECT_WORKSPACES=SPM, incidents, OPPE and RTL; direct route, reload, unique IDs, laboratory retained');

 for(const [root,hash,section,id] of [
   ['#/indikator-mutu/spo','#/indikator-mutu/spm','spm','spm-form'],
   ['#/keselamatan-pasien','#/keselamatan-pasien/incidents','incidents','incident-form'],
   ['#/sumber-daya-manusia','#/sumber-daya-manusia/oppe-fppe','oppe-fppe','oppe-preview'],
   ['#/manajemen-risiko','#/manajemen-risiko/register','register','risk-workspace']
 ]){
   await page.goto('http://127.0.0.1:8765/'+root);
   await page.locator('#workspace-route .workspace-section-link[href="'+hash+'"]').first().click();
   await page.locator('#workspace-route[data-workspace-section="'+section+'"] #'+id).waitFor();
   assert.equal(await page.locator('.workspace-section-link[aria-current=page]').count(),1);
   assert.equal(await page.locator('.workspace-section-link[aria-current=page]').getAttribute('href'),hash);
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),true);
 }
 console.log('AUREKA_WORKSPACE_SECTION_NAV=4 module paths, active section and mobile width');

 for(const [hash,expected,forbidden] of [
   ['#/indikator-mutu','quality-overview',['#/indikator-mutu/spm','#/indikator-mutu/spo']],
   ['#/indikator-mutu/spm','spm',['#/indikator-mutu/form-logbook','#/indikator-mutu/profil-indikator']],
   ['#/indikator-mutu/spo','sop',['#/indikator-mutu/form-logbook']],
   ['#/peningkatan-kinerja-klinis/clinical-pathway','audit-pathway',['#/peningkatan-kinerja-klinis/realcost','#/peningkatan-kinerja-klinis/audit-klinis']],
   ['#/sumber-daya-manusia/directory','directory',['#/sumber-daya-manusia/training','#/sumber-daya-manusia/student-orientation']],
   ['#/pengaturan/profile','profile',['#/pengaturan/appearance']],
   ['#/pengaturan/appearance','appearance',['#/pengaturan/profile']],
   ['#/sekretariat','register',['#/program/recommendations']]
 ]){
   await page.goto('http://127.0.0.1:8765/'+hash);
   await page.locator('#workspace-route[data-workspace-section="'+expected+'"]').waitFor();
   for(const hidden of forbidden) assert.equal(await page.locator('.workspace-section-link[href="'+hidden+'"]').count(),0);
   if(['spm','sop'].includes(expected)){
     assert.equal(await page.locator('#mobile-menu-toggle').getAttribute('aria-current'),'page');
     assert.notEqual(await page.locator('[data-mobile-destination="#/indikator-mutu"]').getAttribute('aria-current'),'page');
     assert.equal(await page.locator('a.workspace-link[aria-current=page]').getAttribute('href'),'#/indikator-mutu/spm');
   }
 }
 console.log('AUREKA_CONTEXTUAL_OWNER=SPM/SPO, clinical, SDM, settings and secretariat boundaries');
 for(const [hash,parent,other] of [
   ['#/indikator-mutu/hasil-capaian','quality-results','quality-monitoring'],
   ['#/indikator-mutu/monitoring','quality-monitoring','quality-results'],
   ['#/peningkatan-kinerja-klinis/clinical-pathway/manual','audit-pathway',null],
   ['#/keselamatan-pasien/survey','grp-culture','grp-incident'],
   ['#/manajemen-risiko/mitigation','grp-fmea','grp-register'],
   ['#/sekretariat/program-kerja/timeline','programs','administration'],
   ['#/sumber-daya-manusia/fppe','professional-performance',null]
 ]){
   await page.goto('http://127.0.0.1:8765/'+hash);
   await page.locator('.workspace-subtabs[data-contextual-parent="'+parent+'"]').waitFor();
   assert.equal(await page.locator('[data-contextual-group="'+parent+'"][aria-current=location]').count(),1);
   assert.equal(await page.locator('.workspace-subtabs [aria-current=page]').count(),1);
   if(other) assert.equal(await page.locator('.workspace-subtabs[data-contextual-parent="'+other+'"]').count(),0);
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
 }
 console.log('AUREKA_CONTEXTUAL_HIERARCHY=primary groups, active child and owner isolation');
 for(const [hash,active,forbidden] of [
   ['#/pasien/statistik/ringkasan','#/pasien/statistik/icd',['#/pasien/statistik/ringkasan']],
   ['#/indikator-mutu','#/indikator-mutu/form-logbook',['#/indikator-mutu']],
   ['#/program','#/sekretariat/program-kerja/timeline',['#/program']],
   ['#/keselamatan-pasien','#/keselamatan-pasien/incidents',['#/keselamatan-pasien']],
   ['#/manajemen-risiko/evaluation','#/manajemen-risiko/fmea',['#/manajemen-risiko/evaluation']],
   ['#/pengaturan/security','#/pengaturan/profile',['#/pengaturan/security','#/pengaturan/mydata','#/pengaturan/permissions']],
   ['#/pengaturan/permissions','#/pengaturan/users',['#/pengaturan/permissions']]
 ]){
   await page.goto('http://127.0.0.1:8765/'+hash);
   const selected=page.locator('#workspace-route .workspace-section-link[aria-current=page]');
   await selected.waitFor();
   assert.equal(await selected.getAttribute('href'),active);
   for(const removed of forbidden) {
     assert.equal(await page.locator('.workspace-subtabs .workspace-section-link[href="'+removed+'"], .legacy-workspace-tabs .workspace-section-link:not(.workspace-group-link)[href="'+removed+'"]').count(),0);
   }
 }
 await page.goto('http://127.0.0.1:8765/#/program/recommendations');
 await page.locator('#workspace-route #governance-preview').waitFor();
 assert.equal(await page.locator('#workspace-route .workspace-section-link').count(),0);
 assert.equal(await page.locator('#workspace-nav a.workspace-link[href="#/program"]').count(),0);
 console.log('AUREKA_LEGACY_TAB_EXACT=canonical leaves, alias selection and no duplicate RTL');

 await page.goto('http://127.0.0.1:8765/#/pasien/statistik/ringkasan');
 await page.locator('.workspace-section-link[href="#/pasien/statistik/icd"]').click();
 await page.locator('#patient-ready').waitFor();
 assert.equal(await page.locator('#patient-months tbody tr').count(),12);
 assert.equal(await page.locator('#patient-codes tbody tr').count(),2);
 assert.equal(await page.locator('#patient-los').innerText(),'3.4 hari');
 await page.selectOption('#patient-scenario','empty');
 assert.equal(await page.locator('#patient-los').innerText(),'—');
 assert.equal(await page.locator('#patient-codes tbody tr').count(),0);
 for(const scenario of ['denied','wrong']){
   await page.selectOption('#patient-scenario',scenario);
   await page.locator('#patient-unavailable').waitFor();
   assert.equal(await page.locator('#patient-ready').count(),0);
 }
 await page.locator('.workspace-section-link[href="#/pasien/statistik/los"]').click();
 await page.locator('#workspace-route[data-workspace-section="los"] #patient-ready').waitFor();
 assert.equal(await page.locator('#patient-los').innerText(),'3.4 hari');
 console.log('AUREKA_PATIENT_AGGREGATE=ICD and LOS routes, zero episodes, missing LOS, denied and wrong scope');

 await page.goto('http://127.0.0.1:8765/#/analitik-rumah-sakit');
 const studio=page.locator('#aggregate-report-studio');
 await studio.waitFor();
 assert.equal(await studio.getByRole('link',{name:'Unduh CSV'}).count(),0);
 await studio.getByRole('button',{name:'Tinjau draf contoh'}).click();
 for(const [label,extension] of [['Unduh CSV','csv'],['Unduh HTML','html']]){
   const link=studio.getByRole('link',{name:label});
   assert.equal(await link.getAttribute('download'),'aureka-draf-sintetis.'+extension);
   assert.match(await link.getAttribute('href'),new RegExp('^data:text/'+extension));
 }
 await studio.getByRole('button',{name:'Siapkan cetak PDF'}).click();
 assert.equal(await studio.locator('.aureka-print-draft').getAttribute('data-print-active'),'yes');
 await studio.getByRole('checkbox',{name:'Rincian per unit'}).uncheck();
 assert.equal(await studio.getByRole('link',{name:'Unduh CSV'}).count(),0);
 assert.equal(await studio.locator('.aureka-print-draft').getAttribute('data-print-active'),'no');

 for(const [section,title] of [['training','Tata letak in-house training'],['student-orientation','Tata letak orientasi mahasiswa']]){
   await page.goto('http://127.0.0.1:8765/#/sumber-daya-manusia/'+section);
   const editor=page.locator('#certificate-layout-preview');
   await editor.getByRole('heading',{name:title}).waitFor();
   await editor.getByRole('combobox',{name:'Elemen'}).selectOption('10');
   const x=editor.locator('input[type=range]').first();
   const initial=section==='training'?'25':'22';
   assert.equal(await x.inputValue(),initial);
   await x.press('End');
   assert.equal(await x.inputValue(),'98');
   await editor.getByRole('button',{name:'Reset tata letak'}).click();
   assert.equal(await x.inputValue(),initial);
 }
 console.log('AUREKA_DOCUMENT_PREVIEW=review invalidation, local exports, print state and both certificate layouts');
 await page.goto('http://127.0.0.1:8765/#/indikator-mutu/hasil-capaian/kategori-indikator');
 const category = page.locator('#category-results');
 await category.waitFor();
 assert.equal(await category.getByRole('heading',{name:'Capaian menurut kategori indikator'}).count(),1);
 await category.getByLabel('Program',{exact:true}).selectOption('INM');
 await category.getByLabel('Kategori',{exact:true}).selectOption('inm');
 assert.match(await category.innerText(),/Indikator Nasional Mutu/);
 await category.getByLabel('Bulan contoh 2026').selectOption('12');
 assert.match(await category.innerText(),/Belum dapat dinilai/);
 console.log('AUREKA_CATEGORY=source catalogue, program and period, missing observation');

 let mascotRequests=0;
 await page.route('**/models/nara-mascot.glb',route=>{
   mascotRequests++;
   return route.fulfill({status:404});
 });
 await page.goto('http://127.0.0.1:8765/#/nara-ai');
 const mascot = page.locator('.nara-mascot-card');
 await mascot.waitFor();
 const portrait = mascot.getByRole('img',{name:'Avatar NARA'});
 await portrait.waitFor({state:'visible'});
 await portrait.evaluate(image=>image.decode());
 assert.match(await portrait.getAttribute('src'),/nara-tengkawang-portrait\.webp$/);
 assert.equal(await mascot.locator('button,select,input,output').count(),0);
 assert.equal(await mascot.getAttribute('data-nara-activity'),'ready');
 await page.locator('#nara-guidance-topic').selectOption('1');
 await page.waitForFunction(()=>document.querySelector('.nara-mascot-card')?.dataset.naraActivity==='reading');
 await page.emulateMedia({reducedMotion:'reduce'});
 assert.equal(await portrait.evaluate(el=>getComputedStyle(el).animationName),'none');
 await page.emulateMedia({reducedMotion:'no-preference'});
 for(const width of [320,390,768,1280]){
   await page.setViewportSize({width,height:844});
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'NARA '+width);
   assert.ok((await mascot.boundingBox()).height<240,'compact NARA '+width);
 }
 assert.equal(mascotRequests,0);
 console.log('AUREKA_NARA_ANIMATION=automatic local portrait, no player controls or GLB requests, reduced motion');
 for(const width of [320,390,768,769,1024,1280]){
   await page.setViewportSize({width,height:844});
   await page.goto(localUrl+'#/dashboard');
   await page.locator('#actionable-dashboard').waitFor();
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,`dashboard ${width}px`);
   await page.goto(localUrl+'#/peningkatan-kinerja-klinis/clinical-pathway');
   await page.locator('#cp-diagnosis-list').waitFor();
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,`clinical pathway ${width}px`);
 }
 await page.goto(localUrl+'#native-session');
 const native=page.locator('#native-session');
 await native.waitFor();
 let nativeCalls=0;
 await page.route('**/api/v1/native/**',async route=>{
   nativeCalls++;
   const path=new URL(route.request().url()).pathname;
   const session={user_id:'00000000-0000-4000-8000-000000000001',role_code:'PIC',primary_room_id:30,must_change_password:true};
   const reply=body=>route.fulfill({status:200,contentType:'application/json',body:JSON.stringify(body)});
   if(path.endsWith('/login')){
     assert.deepEqual(route.request().postDataJSON(),{username:'unit.test',password:'synthetic'});
     return reply({access_token:'a'.repeat(64),session,expires_in:900});
   }
   assert.equal(route.request().headers().authorization,'Bearer '+'a'.repeat(64));
   if(path.endsWith('/session'))return reply(session);
   if(path.endsWith('/logout'))return reply({signed_out:true});
   throw Error('Unexpected native route '+path);
 });
 await native.locator('#native-user').fill('unit.test');
 await native.locator('#native-password').fill('synthetic');
 await native.locator('#native-login').click();
 await native.locator('#native-active').waitFor();
 assert.match(await native.innerText(),/Wajib mengganti kata sandi/);
 assert.equal(await native.locator('#native-password').inputValue(),'');
 await native.locator('#native-refresh').click();
 await native.getByRole('status').filter({hasText:'Sesi diperbarui.'}).waitFor();
 await native.locator('#native-logout').click();
 await native.getByRole('status').filter({hasText:'Anda telah keluar.'}).waitFor();
 assert.equal(await native.locator('#native-active').count(),0);
 assert.equal(nativeCalls,3);
 assert.equal(await page.evaluate(()=>JSON.stringify(localStorage).includes('a'.repeat(64))),false);
 const timed = await context.newPage();
 await timed.addInitScript(() => {
   const originalTimeout = window.setTimeout.bind(window);
   window.setTimeout = (callback, delay, ...args) =>
     originalTimeout(callback, delay === 20_000 ? 75 : delay, ...args);
   const originalFetch = window.fetch.bind(window);
   window.fetch = (request, options) => {
     if (!(request instanceof Request) || !request.url.endsWith('/api/v1/native/login')) {
       return originalFetch(request, options);
     }
     window.nativeRequestCache = request.cache;
     window.nativeLoginAttempts = (window.nativeLoginAttempts || 0) + 1;
     return new Promise((_, reject) => {
       request.signal.addEventListener('abort', () => reject(request.signal.reason), {once:true});
     });
   };
 });
 await timed.goto(localUrl+'#native-session');
 await timed.locator('#native-user').fill('unit.test');
 await timed.locator('#native-password').fill('synthetic');
 await timed.locator('#native-login').click();
 await timed.locator('#native-session').getByRole('status')
   .filter({hasText:'Waktu permintaan habis.'}).waitFor();
 assert.equal(await timed.locator('#native-login').isEnabled(),true);
 assert.deepEqual(await timed.evaluate(() => [window.nativeRequestCache, window.nativeLoginAttempts]),['no-store',1]);
 await timed.close();
 console.log('AUREKA_NATIVE_SESSION=opaque token, role_code, refresh, logout, no token persistence');
 const workbookDir = await mkdtemp(join(tmpdir(),'aureka-workbook-'));
 try {
   const filename = 'Logbook Instalasi Gawat Darurat 2026.xlsx';
   const path = join(workbookDir,filename);
   execFileSync('python3',['audit/synthetic-workbook.py',path]);
   await page.goto(localUrl+'#workbook-inspector');
   const inspector = page.locator('#workbook-inspector');
   await inspector.locator('input[type=file][accept^=".xlsx"]').setInputFiles({
     name:filename,
     mimeType:'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
     buffer:await readFile(path)
   });
   await inspector.getByRole('button',{name:'Periksa file',exact:true}).click();
   await inspector.getByRole('heading',{name:'Ringkasan workbook',exact:true}).waitFor();
   assert.deepEqual(await inspector.locator('tbody tr').evaluateAll(rows =>
     rows.map(row => Array.from(row.cells, cell => cell.textContent))),
     [['1','4','2','2','1'],['2','1','1','1','0']]);
   const csv = await inspector.getByRole('link',{name:'Unduh ringkasan metadata CSV'}).getAttribute('href');
   assert.equal(decodeURIComponent(csv.split(',')[1]),'\uFEFFLembar;Sel terisi;Baris;Kolom;Sel error\r\n1;4;2;2;1\r\n2;1;1;1;0');
   await inspector.getByRole('button',{name:'Bersihkan',exact:true}).click();
   assert.equal(await inspector.locator('tbody tr').count(),1);
   assert.equal(await inspector.locator('tbody td[colspan="5"]').count(),1);
   assert.equal(await inspector.locator('thead th').count(),5);
   assert.equal(await inspector.locator('a[download]').count(),0);
 } finally {
   await rm(workbookDir,{recursive:true,force:true});
 }
 console.log('AUREKA_WORKBOOK_INSPECTION=typed metadata, CSV and reset for synthetic workbook');
 assert.deepEqual(errors,[]);
 console.log('AUREKA_BROWSER_PREVIEW=7 calculators, 9 theme/mode selections, invalid input, reset, mobile width');
}finally{await browser.close();}

async function assertLegacyControls(page){
  const removed=[
    ".dashboard-jump",".dashboard-toolbar",".dashboard-workspace-quick",".dashboard-links",
    "#dashboard-settings-toggle","#dashboard-settings",".priority-search",".priority-item",
    "#dashboard-pic-transition",".workspace-layout-controls","[data-layout-choice]","[data-workspace-mode]",
    ".detail-toggle","#context-panel","#workspace-share-panel","#copy-workspace-link",
    ".tool-directory",".local-sheet","#csv-preflight","#risk-advisory","#cp-advisory","#spm-advisory"
  ];
  assert.equal(await page.locator(removed.join(",")).count(),0);
}
