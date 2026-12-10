// Browser interaction checks against locally served synthetic WASM build.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
// Values transcribed from the six approved source palette blocks at 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311.
const approved={"alkadrie/terang":{"canvas":"#f7faf8","surface":"#ffffff","elevated":"#ffffff","field":"#edf5ef","text":"#142019","muted":"#506359","border":"#dce7df","accent":"#087a3c","on-accent":"#ffffff","gold":"#ffc810","header-bg":"#ffffff","header-text":"#142019","header-muted":"#506359","header-border":"#dce7df","nav":"#edf5ef","nav-text":"#142019","nav-muted":"#506359","error":"#b91c1c"},"alkadrie/gelap":{"canvas":"#0b1410","surface":"#14201a","elevated":"#14201a","field":"#1b2b22","text":"#eff8f1","muted":"#a0b5a6","border":"#2d4035","accent":"#4ade80","on-accent":"#10261a","gold":"#ffc810","header-bg":"#14201a","header-text":"#eff8f1","header-muted":"#a0b5a6","header-border":"#2d4035","nav":"#1b2b22","nav-text":"#eff8f1","nav-muted":"#a0b5a6","error":"#fca5a5"},"minimalis/terang":{"canvas":"#ffffff","surface":"#ffffff","elevated":"#ffffff","field":"#f4f4f5","text":"#18181b","muted":"#62626b","border":"#e4e4e7","accent":"#18181b","on-accent":"#ffffff","gold":"#71717a","header-bg":"#ffffff","header-text":"#18181b","header-muted":"#62626b","header-border":"#e4e4e7","nav":"#f4f4f5","nav-text":"#18181b","nav-muted":"#62626b","error":"#b91c1c"},"minimalis/gelap":{"canvas":"#09090b","surface":"#141416","elevated":"#141416","field":"#222225","text":"#f4f4f5","muted":"#a1a1aa","border":"#34343a","accent":"#f4f4f5","on-accent":"#18181b","gold":"#a1a1aa","header-bg":"#141416","header-text":"#f4f4f5","header-muted":"#a1a1aa","header-border":"#34343a","nav":"#222225","nav-text":"#f4f4f5","nav-muted":"#a1a1aa","error":"#fca5a5"},"modern/terang":{"canvas":"#f3f6fb","surface":"#ffffff","elevated":"#ffffff","field":"#e9eff7","text":"#101d31","muted":"#52637a","border":"#d9e2ef","accent":"#163c6b","on-accent":"#ffffff","gold":"#3979c9","header-bg":"#10223d","header-text":"#f3f7ff","header-muted":"#bdcde3","header-border":"#345071","nav":"#e9eff7","nav-text":"#101d31","nav-muted":"#52637a","error":"#b91c1c"},"modern/gelap":{"canvas":"#0a1120","surface":"#121e31","elevated":"#121e31","field":"#1b2a41","text":"#eef4ff","muted":"#9cadc4","border":"#2e405d","accent":"#93bbff","on-accent":"#10223d","gold":"#60a5fa","header-bg":"#0d182b","header-text":"#eef4ff","header-muted":"#9cadc4","header-border":"#2e405d","nav":"#1b2a41","nav-text":"#eef4ff","nav-muted":"#9cadc4","error":"#fca5a5"}};
const browser=await chromium.launch({headless:true,args:['--no-sandbox']});
try {
 const context=await browser.newContext({viewport:{width:1280,height:800}});
 const page=await context.newPage();
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.goto('http://127.0.0.1:8765/',{waitUntil:'networkidle'});
 await page.locator('#calculate').waitFor();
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
 await peer.locator('#theme').waitFor();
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
 await peer.selectOption('#theme', 'modern');
 await peer.reload();
 await peer.waitForFunction(() => document.querySelector('.shell')?.dataset.theme === 'modern'
   && document.querySelector('.shell')?.dataset.mode === 'light');
 await peer.close();
 console.log('AUREKA_THEME_PREFERENCES=reload, cross-tab synchronization, legacy theme and mode');
 console.log('AUREKA_APPROVED_PALETTES=6 palettes, 18 tokens each, system mode light and dark');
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
 assert.match(await page.locator('#public-preview').innerText(),/sintetis/);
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
 assert.match(await page.locator('#spm-summary').innerText(),/86\.67%/);
 await page.fill('#spm-n-1','0');
 assert.match(await page.locator('#spm-summary').innerText(),/60\.00%/);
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
 await page.route('**/api/v1/staging/**',async route=>{
   const req=route.request(),url=new URL(req.url()),path=url.pathname;
   const reply=(body,status=200)=>route.fulfill({status,contentType:'application/json',body:JSON.stringify(body)});
   if(path.endsWith('/capabilities'))return reply({staging_session:true,quality_reads:true});
   if(path.endsWith('/login')){
     assert.equal(req.postDataJSON().username,'unit.test');
     return reply({access_token:'synthetic.header.signature',session:{role:'PIC',primary_room_id:30,must_change_password:false}});
   }
   assert.equal(req.headers().authorization,'Bearer synthetic.header.signature');
   if(path.endsWith('/logout'))return reply({signed_out:true});
   assert.equal(url.searchParams.get('room_id'),'30');
   assert.equal(url.searchParams.get('year'),'2026');
   stageCalls++;
   if(path.endsWith('/profiles'))return reply({room_id:30,year:2026,items:[{code:url.searchParams.has('after')?'SYN2':'SYN1',title:'Synthetic profile',target_operator:'>=',target_value:80}],next_cursor:url.searchParams.has('after')?null:'00000000-0000-4000-8000-000000000001'});
   if(path.endsWith('/month-counts'))return reply({room_id:30,year:2026,items:[{month:1,measurement_grain:'monthly',total:5}]});
   return reply({room_id:30,year:2026,items:[{month:1,latest_period:'2026-01-31',total:5}]});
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
 await page.setViewportSize({width:390,height:844});
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),true);
 assert.deepEqual(errors,[]);
 console.log('AUREKA_BROWSER_PREVIEW=7 calculators, 9 theme/mode selections, invalid input, reset, mobile width');
}finally{await browser.close();}
