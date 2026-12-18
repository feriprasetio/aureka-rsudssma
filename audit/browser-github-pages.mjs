// Public-origin test of the exact GitHub Pages artifact; no live requests.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {readFile, stat, mkdir} from 'node:fs/promises';
import path from 'node:path';
const base = new URL('https://feriprasetio.github.io/aureka-rsudssma/');
const root = path.resolve(process.argv[2] || 'apps/web/dist');
const mime = {'.html':'text/html; charset=utf-8','.js':'text/javascript','.css':'text/css','.wasm':'application/wasm','.glb':'model/gltf-binary','.svg':'image/svg+xml','.png':'image/png','.webp':'image/webp','.ico':'image/x-icon','.woff':'font/woff','.woff2':'font/woff2'};
const visualOut = process.env.AUREKA_VISUAL_REVIEW_DIR;
const developerCopy = /\b(?:preview|pratinjau|sintetis|simulasi|fiktif|contoh|dummy|migrasi|backend|wasm|rust|api|provider)\b/i;
const browser = await chromium.launch({headless:true,args:['--no-sandbox']});
try {
  const context = await browser.newContext({viewport:{width:390,height:844},serviceWorkers:'block'});
  const denied=[],served=[],errors=[];
  await context.route('**/*', async route => {
    const req=route.request(), url=new URL(req.url());
    if(req.method()!=='GET'||url.origin!==base.origin||!url.pathname.startsWith(base.pathname)){
      denied.push(req.url()); return route.abort();
    }
    const rel=decodeURIComponent(url.pathname.slice(base.pathname.length))||'index.html';
    const file=path.resolve(root,rel);
    if(!file.startsWith(root+path.sep)||!mime[path.extname(file)]){
      denied.push(req.url()); return route.abort();
    }
    try {
      if(!(await stat(file)).isFile()) throw Error('not a file');
      const body=await readFile(file);
      served.push(url.pathname);
      return route.fulfill({status:200,contentType:mime[path.extname(file)],body});
    } catch {
      denied.push(req.url()); return route.abort();
    }
  });
  const page=await context.newPage();
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto(base.href);
  await page.locator('.shell').waitFor();
  await page.locator('#public-landing').waitFor();
  assert.equal(await page.locator('#public-landing').getAttribute('data-landing-design'),'public-overview');
  assert.equal(await page.locator('#public-landing :is(.entry-tabs,.entry-indicator,.living-concierge,#public-risk,#public-safety)').count(),0);
  assert.equal(await page.locator('#workspace-nav').count(),0);
  assert.equal(await page.locator('#gateway-access').getAttribute('href'),'#native-session');
  await page.locator('.public-topbar .aureka-brand-compact').waitFor();
  assert.equal(await page.locator('.public-header-nav a').count(),5);
  assert.equal(served.some(s=>s.endsWith('/models/nara-mascot.glb')),false);
  const entryRequests=served.length;
  const setLandingAppearance = async (theme, mode) => {
    await page.evaluate(([theme, mode]) => {
      localStorage.setItem('aureka-theme', theme);
      localStorage.setItem('aureka-mode-preference', {light:'terang',dark:'gelap',system:'system'}[mode]);
      window.dispatchEvent(new StorageEvent('storage',{key:'aureka-mode-preference',storageArea:localStorage}));
    }, [theme, mode]);
  };
  for(const width of [320,390,768,1363,1440]){
    await page.setViewportSize({width,height:936});
    for(const theme of ['alkadrie','minimalis','modern']){
      for(const mode of ['light','dark','system']){
        await setLandingAppearance(theme, mode);
        await page.waitForFunction(([theme,mode])=>document.querySelector('.shell')?.dataset.theme===theme&&document.querySelector('.shell')?.dataset.mode===mode,[theme,mode]);
        const state=await page.evaluate(()=>{
          const shell=document.querySelector('.shell'), entry=document.querySelector('#public-landing');
          const logo=document.querySelector('.topbar>.brand').getBoundingClientRect();
          const cta=document.querySelector('#gateway-access').getBoundingClientRect();
          return {overflow:document.documentElement.scrollWidth>innerWidth, overlap:logo.left<cta.right&&logo.right>cta.left&&logo.top<cta.bottom&&logo.bottom>cta.top, token:getComputedStyle(entry).color===getComputedStyle(shell).color, cta:cta.height, headerLogo:logo.width};
        });
        assert.equal(state.overflow,false,'entry '+width+' '+theme+' '+mode);
        assert.equal(state.overlap,false,'logo/CTA '+width);
        assert.equal(state.token,true);
        assert.ok(state.cta>=48);
        assert.ok(state.headerLogo>0);
      }
    }
    if (visualOut && [390,1440].includes(width)) {
      await mkdir(visualOut,{recursive:true});
      await page.screenshot({path:path.join(visualOut,'public-landing-'+width+'.png'),fullPage:true,animations:'disabled'});
    }
  }
  await setLandingAppearance('alkadrie','system');
  await page.emulateMedia({colorScheme:'dark'});
  await page.getByRole('button',{name:'Ganti tema terang',exact:true}).press('Enter');
  await page.waitForFunction(()=>document.querySelector('.shell')?.dataset.mode==='light');
  await page.getByRole('button',{name:'Ganti tema gelap',exact:true}).press('Space');
  await page.waitForFunction(()=>document.querySelector('.shell')?.dataset.mode==='dark');
  await setLandingAppearance('alkadrie','system');
  await page.emulateMedia({colorScheme:null});
  assert.equal(served.length,entryRequests,'local entry interactions must not request data');
  await page.setViewportSize({width:390,height:844});
  const directEntry = page.locator('#header-account a.entry-primary');
  const publicPortalAvailable = process.env.AUREKA_PUBLIC_STAFF_PORTAL_AVAILABLE === '1';
  const portalUrl = 'https://aureka-rsudssma-staff.feri-prasetio.workers.dev/staff-login';
  assert.equal(await directEntry.getAttribute('href'),publicPortalAvailable ? portalUrl : '#native-session');
  assert.equal(await directEntry.getAttribute('rel'),'noreferrer');
  // Never contact a live auth service from synthetic CI.
  await page.goto(base.href+'#native-session');
  await page.locator('#native-session').waitFor();
  assert.equal(await page.locator('#native-session form, #native-user, #native-password, #native-login').count(),0);
  assert.equal(await page.locator('a[href*="AUREKA-Hospital-Quality-Intelligence"]').count(),0);
  assert.equal(await page.locator('a[href*="aureka-rsudssma.pages.dev"]').count(),0);
  const unavailable = page.locator('#native-session').getByText('Portal masuk staf',{exact:true});
  const staffPortal = page.locator(publicPortalAvailable ? '#official-staff-login' : '#staff-portal-unavailable');
  assert.equal(await page.locator('#official-staff-login').count(),publicPortalAvailable ? 1 : 0);
  if (publicPortalAvailable) {
    assert.equal(await staffPortal.getAttribute('href'),portalUrl);
    assert.equal(await staffPortal.getAttribute('rel'),'noreferrer');
  }
  assert.equal(await page.locator('a[href*="aureka-rsudssma.feri-prasetio.workers.dev"]').count(),0);
  for (const width of [320,390,768,1363,1440]) {
    await page.setViewportSize({width,height:936});
    assert.equal(await unavailable.isVisible(),true);
    assert.equal(await staffPortal.isVisible(),true);
    assert.equal(await page.locator('#native-session form').count(),0);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'login '+width);
  }
  assert.equal(await page.locator('#login-visual-review, a[href*="login-review.html"]').count(),0);
  await page.locator('#native-session a[href="#landing"]').click();
  await page.locator('#public-landing').waitFor();
  if (!publicPortalAvailable) {
    await page.locator('#gateway-access').click();
    await page.locator('#native-session').waitFor();
    assert.equal(await page.locator('#native-session form').count(),0);
    assert.equal(await page.locator('#staff-portal-unavailable').isVisible(),true);
    await page.locator('#native-session a[href="#landing"]').click();
    await page.locator('#public-landing').waitFor();
  }
  await page.setViewportSize({width:390,height:844});
  await page.goto(base.href+'#/dashboard');
  await page.locator('#actionable-dashboard').waitFor();
  assert.equal(await page.locator('#preview').count(),0);
  assert.equal(await page.locator('#csv-preflight').count(),0);
  await page.goto(base.href+'#/indikator-mutu/form-logbook');
  const preflight=page.locator('#csv-preflight');
  await preflight.waitFor();
  await preflight.locator('summary').click();
  await preflight.locator('input[type=file]').setInputFiles({name:'synthetic.csv',mimeType:'text/csv',buffer:Buffer.from('A;B\n1;2\n3\n')});
  await preflight.getByRole('button',{name:'Periksa CSV',exact:true}).click();
  await preflight.getByText('Pemeriksaan selesai. Belum ada data yang diimpor.',{exact:true}).waitFor();
  assert.deepEqual(await preflight.locator('dd').allInnerTexts(),['2','2','1','1','3']);
  await preflight.getByRole('button',{name:'Bersihkan file',exact:true}).click();
  assert.equal(await preflight.locator('dd').count(),0);
  assert.equal(await preflight.locator('input[type=file]').inputValue(),'');
  await page.goto(base.href+'#/dashboard');
  await page.locator('#actionable-dashboard').waitFor();
  assert.equal(await page.locator('#csv-preflight').count(),0);
  // Verify actual inherited brand paint for all three saved themes without a reload.
  await page.setViewportSize({width:1280,height:844});
  await page.waitForFunction(()=>{const el=document.querySelector('.brand .aureka-brand-compact svg use');return el?.getBBox().width>0});
  const appearanceTrigger=page.locator('#header-appearance-trigger');
  await appearanceTrigger.click();
  const brandTheme = await page.locator('#theme').inputValue();
  const brandMode = await page.locator('#mode').inputValue();
  await page.locator('#mode').selectOption('light');
  for (const [theme, expected] of [['alkadrie','rgb(21, 132, 63)'],['minimalis','rgb(24, 24, 27)'],['modern','rgb(147, 187, 255)']]) {
    await page.locator('#theme').selectOption(theme);
    await page.waitForFunction(expected=>getComputedStyle(document.querySelector('.brand .brand-primary')).fill===expected,expected);
    await page.waitForFunction(theme=>document.querySelector('#aureka-favicon')?.getAttribute('href')===`./favicon-${theme}-light.svg`,theme);
  }
  await page.locator('#mode').selectOption('dark');
  for (const [theme, expected] of [['alkadrie','rgb(74, 222, 128)'],['minimalis','rgb(244, 244, 245)'],['modern','rgb(147, 187, 255)']]) {
    await page.locator('#theme').selectOption(theme);
    await page.waitForFunction(expected=>getComputedStyle(document.querySelector('.brand .brand-primary')).fill===expected,expected);
    await page.waitForFunction(theme=>document.querySelector('#aureka-favicon')?.getAttribute('href')===`./favicon-${theme}-dark.svg`,theme);
  }
  await page.locator('#theme').selectOption(brandTheme);
  await page.locator('#mode').selectOption(brandMode);
  await appearanceTrigger.click();
  assert.deepEqual(await page.locator('.legacy-mobile-dock button').allInnerTexts(),['Ringkasan','Indikator','Insiden','Risiko','Lainnya']);
  assert.equal(await page.locator('#actionable-dashboard').evaluate(el=>getComputedStyle(el).boxShadow),'none');
  // Workspace design v2 (owner-approved, DESIGN.md): KPI cards are flat bordered surfaces, never shadowed.
  assert.deepEqual(await page.locator('#dashboard-kpis .portal-card').first().evaluate(el=>{const c=getComputedStyle(el);return [c.boxShadow,c.borderTopStyle,c.borderTopLeftRadius]}),['none','solid','12px']);
  for (const width of [390, 768, 769, 1280]) {
    await page.setViewportSize({width,height:844});
    assert.equal(await page.locator('.brand .aureka-brand-compact').isVisible(),true);
    assert.equal(await page.locator('.legacy-mobile-dock').isVisible(),width<=768);
    assert.equal(await page.locator('#workspace-nav').isVisible(),width>768);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  }
  await page.setViewportSize({width:390,height:844});
  assert.equal(await page.locator('#github-preview-notice').count(),0);
  assert.equal(await page.locator('.legacy-lab').count(),0);
  assert.equal(await page.locator('a[href="#preview"]').count(),0);
  assert.equal(await page.locator('#dashboard-quality-kpi .portal-value').innerText(),'Belum dinilai');
  assert.equal(await page.locator('#dashboard-pic-kpi .portal-value').innerText(),'—');
  assert.ok((await page.locator('.dashboard-action .portal-value').allInnerTexts()).every(v=>v==='—'));
  const expectedMonth = await page.evaluate(()=>new Date(Date.now()+7*3600000).toISOString().slice(0,7));
  assert.equal(await page.locator('#dashboard-period').inputValue(),expectedMonth);
  assert.equal(await page.locator('#dashboard-period option').count(),12);
  assert.equal(await page.locator('#dashboard-trend').isVisible(),true);
  assert.equal(await page.locator('#dashboard-source-status').isVisible(),true);
  await page.locator('#dashboard-settings-toggle').click();
  assert.equal(await page.locator('#dashboard-settings').isVisible(),true);
  await page.locator('#dashboard-settings').getByLabel('Tren mutu').uncheck();
  assert.equal(await page.locator('#dashboard-trend').isVisible(),false);
  await page.getByRole('button',{name:'Pulihkan default',exact:true}).click();
  assert.equal(await page.locator('#dashboard-trend').isVisible(),true);
  await page.locator('#dashboard-settings-toggle').click();
  assert.equal(await page.locator('#dashboard-settings').isVisible(),false);
  await page.getByRole('button',{name:'Nihil 0',exact:true}).click();
  assert.equal(await page.locator('.dashboard-action').count(),0);
  assert.match(await page.locator('#dashboard-action-list').innerText(),/Tidak ada kategori/);
  await page.getByRole('button',{name:/^Belum tersedia [78]$/}).click();
  assert.ok((await page.locator('.dashboard-action .portal-value').allInnerTexts()).every(v=>v==='—'));
  assert.doesNotMatch(await page.locator('body').innerText(),developerCopy);
  await page.locator('#mobile-menu-toggle').click();
  assert.equal(await page.locator('.legacy-lab').count(),0);
  assert.doesNotMatch(await page.locator('#workspace-nav').innerText(),developerCopy);
  await page.locator('#mobile-menu-toggle').click();
  for (const hash of ['#preview','#quality-preview','#staging-session','#clinical-form']) {
    await page.goto(base.href+hash);
    await page.locator('#actionable-dashboard').waitFor();
    assert.equal(await page.locator('#preview').count(),0);
  }
  assert.equal(await page.locator('meta[name=robots]').getAttribute('content'),'noindex, nofollow');
  assert.equal(await page.locator('#staging-session').count(),0);
  await page.goto(base.href+'#native-session');
  await page.locator('.shell').waitFor();
  await page.locator('#native-session').waitFor();
  assert.equal(await page.locator('#native-session form').count(),0);
  assert.equal(await page.locator('#workspace-nav').count(),0);
  await page.locator('#native-session .staff-login-back').click();
  await page.locator('#public-landing').waitFor();
  assert.equal(new URL(page.url()).hash,'#landing');
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  // Hosted builds must not mount local fixture records, even via direct deep links.
  const cp = '#/peningkatan-kinerja-klinis/clinical-pathway';
  for (const hash of [cp,cp+'/stroke',cp+'/mastektomi',cp+'/tidak-dikenal']) {
    await page.goto(base.href+hash);
    await page.locator('#workspace-data-unavailable').waitFor();
    assert.equal(await page.locator('#cp-diagnosis-list,#cp-diagnosis-detail,#cp-diagnosis-missing').count(),0);
    assert.doesNotMatch(await page.locator('#workspace-route').innerText(),/\b(?:contoh|SIM-CP-0[12])\b/i);
  }
  await page.goBack();
  await page.locator('#workspace-data-unavailable').waitFor();
  await page.reload();
  await page.locator('#workspace-data-unavailable').waitFor();
  await page.goto(base.href+'#/nara-ai');
  const mascot=page.locator('.nara-mascot-card');
  await mascot.getByRole('img',{name:'Avatar NARA'}).waitFor();
  await mascot.getByRole('img',{name:'Avatar NARA'}).evaluate(image=>image.decode());
  assert.equal(await mascot.locator('button,select,input,output').count(),0);
  assert.ok(served.some(s=>s.endsWith('.wasm')));
  assert.ok(served.some(s=>s.endsWith('.css')));
  assert.ok(served.some(s=>s.endsWith('/logo-aureka-v2.svg')));
  assert.ok(served.some(s=>s.endsWith('/models/nara-tengkawang-portrait.webp')));
  assert.equal(served.some(s=>s.endsWith('/models/nara-mascot.glb')),false);
  // All 12 workspace routes must be checked even when screenshot output is disabled.
  // Visual review artifacts contain synthetic UI only; no old hospital screenshots.
  {
    if (visualOut) await mkdir(visualOut,{recursive:true});
    const routeChecks=[];
    const routes=[
      ['dashboard','#/dashboard',null],
      ['patients','#/register-pasien','Register Pasien'],
      ['quality','#/indikator-mutu','Indikator Mutu'],
      ['clinical','#/peningkatan-kinerja-klinis/clinical-pathway','Peningkatan Kinerja Klinis'],
      ['safety','#/keselamatan-pasien/incidents','Keselamatan Pasien'],
      ['risk','#/manajemen-risiko/register','Manajemen Risiko'],
      ['insights','#/analitik-rumah-sakit','Analitik Rumah Sakit'],
      ['program','#/program','Program & RTL'],
      ['secretariat','#/sekretariat','Sekretariat'],
      ['staff','#/sumber-daya-manusia','Sumber Daya Manusia'],
      ['settings','#/pengaturan/appearance','Pengaturan'],
      ['nara','#/nara-ai','NARA AI'],
    ];
    for (const width of [390,768,1363]) {
      await page.setViewportSize({width,height:900});
      for (const [id,hash,module] of routes) {
        await page.goto(base.href+hash);
        await page.locator(module ? '#workspace-route[data-workspace-module="'+module+'"]' : '#actionable-dashboard').waitFor();
        await page.evaluate(()=>window.scrollTo(0,0));
        assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,id+' '+width);
        assert.doesNotMatch(await page.locator('body').innerText(),developerCopy,id+' '+width+' contains development terminology');
        if (module && id!=='settings') {
          assert.equal(await page.locator('#workspace-data-unavailable').count(),1,id+' exposes unverified data');
          assert.ok(await page.locator('#empty-workspace-title').innerText(),id+' missing domain title');
          assert.equal(await page.locator('#workspace-data-unavailable input:not([disabled]),#workspace-data-unavailable textarea:not([disabled]),#workspace-data-unavailable button:not([disabled])').count(),0,id+' unverified edit control');
          if (id==='nara') {
            assert.equal(await page.locator('.empty-conversation').count(),1);
            const guidance=page.locator('#nara-local-guidance');
            assert.equal(await guidance.count(),1);
            assert.equal(await guidance.locator('option').count(),8);
            await guidance.locator('select').selectOption('6');
            assert.match(await guidance.locator('article').innerText(),/Register risiko/);
          } else {
            assert.equal(await page.locator('.empty-register-table th').count(),4);
            assert.equal(await page.locator('.empty-register-table tbody tr').count(),1);
            assert.match(await page.locator('.empty-register-table tbody').innerText(),/Daftar belum dapat dimuat.*Jumlah data belum diketahui/s);
          }
        }
        assert.equal(await page.locator('#preview,.legacy-lab,#staging-session').count(),0);
        const workspace=page.locator(module?'#workspace-route':'#actionable-dashboard');
        const originalHash=await page.evaluate(()=>location.hash);
        assert.ok(await workspace.getAttribute('data-workspace-pattern'),id+' pattern');
        await workspace.locator('[data-layout-choice="data"]').click();
        assert.equal(await workspace.getAttribute('data-workspace-mode'),'data');
        assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,id+' data '+width);
        await workspace.locator('[data-layout-choice="focus"]').click();
        assert.equal(await workspace.getAttribute('data-workspace-mode'),'focus');
        assert.equal(await page.locator('.sidebar').isVisible(),false);
        await workspace.locator('[data-layout-choice="focus"]').press('Escape');
        assert.equal(await workspace.getAttribute('data-workspace-mode'),'standard');
        assert.equal(await page.evaluate(()=>location.hash),originalHash);
        await page.evaluate(()=>window.scrollTo(0,0));
        routeChecks.push({module:id,width,result:'pass',scope:'hosted_navigation_no_fixture_records_adaptive_modes'});
        if (visualOut) await page.screenshot({path:path.join(visualOut,id+'-'+width+'.png'),animations:'disabled'});
      }
    }
    assert.equal(routeChecks.length,36);
    // Distinct sections exercise domain-specific empty structure rather than one generic notice.
    const sectionRoutes=[
      ['#/pasien/statistik/icd','Distribusi diagnosis'],
      ['#/indikator-mutu/spm','Standar Pelayanan Minimal'],
      ['#/indikator-mutu/profil-indikator','Profil indikator'],
      ['#/peningkatan-kinerja-klinis/realcost','Audit Realcost'],
      ['#/peningkatan-kinerja-klinis/audit-kematian','Audit kematian'],
      ['#/keselamatan-pasien/investigation','Investigasi insiden'],
      ['#/manajemen-risiko/mitigation','Mitigasi dan RTP'],
      ['#/sumber-daya-manusia/training','In-house training'],
      ['#/sekretariat/undangan','Kirim undangan'],
      ['#/program/recommendations','Pemantauan RTL'],
      ['#/pengaturan/audit-log','Audit log'],
    ];
    for (const width of [390,1363]) {
      await page.setViewportSize({width,height:900});
      for (const [hash,title] of sectionRoutes) {
        await page.goto(base.href+hash);
        await page.locator('#empty-workspace-title').waitFor();
        const task = await page.locator('.workspace-heading h1').innerText();
        const subheading = await page.locator('#empty-workspace-title').innerText();
        assert.equal(subheading,task.toLowerCase()===title.toLowerCase()?'Ketersediaan layanan':title);
        assert.notEqual(task.toLowerCase(),subheading.toLowerCase());
        assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,hash+' '+width);
      }
    }
    assert.equal(new Set(routeChecks.map(check=>check.module)).size,12);
    console.log('WORKSPACE_ROUTE_COVERAGE='+JSON.stringify(routeChecks));
  }
  assert.deepEqual(denied,[]);
  assert.deepEqual(errors,[]);
  console.log('GITHUB_PAGES_PREVIEW=project subpath, CSP, assets, navigation, mobile and no authentication or external requests');
} finally {await browser.close();}
