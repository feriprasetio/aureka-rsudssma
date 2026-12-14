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
  assert.equal(await page.locator('#public-landing').getAttribute('data-landing-design'),'v5');
  assert.equal(await page.locator('.entry-hero-index,.entry-tab-number,.entry-tab-copy').count(),0);
  assert.equal(await page.locator('.entry-tabs button').count(),4);
  assert.equal(await page.locator('.entry-hero h1').innerText(),'Data yang bermakna.\nPelayanan yang lebih baik.');
  assert.equal(await page.locator('#public-landing .entry-indicator').count(),13);
  await page.locator('#public-inm-search').fill('  kkt  ');
  await page.locator('#public-inm-count').filter({hasText:'1 dari 13 indikator'}).waitFor();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),1);
  await page.getByRole('button',{name:'Lihat rincian',exact:true}).click();
  await page.locator('.entry-detail').waitFor();
  await page.locator('#public-inm-search').fill('zzzz');
  await page.locator('#public-inm-count').filter({hasText:'0 dari 13 indikator'}).waitFor();
  await page.getByText('Tidak ada indikator sesuai pencarian.',{exact:true}).waitFor();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),0);
  assert.equal(await page.locator('.entry-detail').count(),0);
  await page.locator('#public-inm-search').fill('');
  await page.getByRole('button',{name:'Pencegahan Infeksi',exact:true}).click();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),2);
  await page.getByRole('button',{name:'Semua',exact:true}).click();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),13);
  assert.equal(await page.locator('#workspace-nav').count(),0);
  assert.equal(await page.locator('#public-landing a[href="#native-session"]').count(),0);
  await page.locator('#public-landing .nara-avatar').waitFor();
  await page.locator('#public-landing .nara-avatar').evaluate(image=>image.decode());
  assert.equal(served.some(s=>s.endsWith('/models/nara-mascot.glb')),false,'production must not load the low-poly GLB');
  assert.equal(await page.locator('#public-landing .nara-mascot-card :is(button,select,input,output)').count(),0);
  assert.match(await page.locator('#public-landing .nara-avatar').getAttribute('src'),/nara-tengkawang-portrait\.webp$/);
  const beforeGuide=served.length;
  await page.locator('#living-question').fill('apa itu FMEA');
  await page.locator('.living-search button').click();
  await page.locator('.living-response').filter({hasText:'FMEA menilai potensi kegagalan'}).waitFor();
  await page.locator('.living-open-topic').click();
  await page.locator('#public-risk').waitFor();
  await page.locator('#living-question').fill('zzzz');
  await page.locator('.living-search button').click();
  await page.locator('.living-response').filter({hasText:'Topik belum ditemukan'}).waitFor();
  await page.getByRole('button',{name:'Indikator Nasional Mutu',exact:true}).click();
  assert.equal(served.length,beforeGuide,'NARA local guide must not request data');
  const entryRequests=served.length;
  for(const width of [320,390,768,1363,1440]){
    await page.setViewportSize({width,height:936});
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'entry '+width);
    const heroColumns=await page.locator('.entry-hero').evaluate(el=>getComputedStyle(el).gridTemplateColumns.split(' ').length);
    assert.equal(heroColumns,width<=720?1:2,'hero layout '+width);
    assert.equal(await page.locator('.entry-indicators').evaluate(el=>getComputedStyle(el).gridTemplateColumns.split(' ').length),width<=720?1:width<=1050?2:3,'catalogue layout '+width);
    assert.equal(await page.locator('.entry-hero').evaluate(el=>getComputedStyle(el).backgroundImage.startsWith('linear-gradient')),true);
    assert.equal(await page.locator('.entry-indicator').first().evaluate(el=>parseFloat(getComputedStyle(el).borderRadius)>=12),true);
    assert.equal(await page.locator('.entry-tabs button[aria-pressed=true]').count(),1);
    assert.equal(await page.locator('.entry-tabs button').evaluateAll(els=>els.every(el=>el.getBoundingClientRect().height>=44)),true);
    await page.locator('#entry-explore').click();
    assert.equal(await page.locator('.entry-tabs').evaluate(el=>el===document.activeElement),true);
    await page.getByRole('button',{name:'Keselamatan Pasien',exact:true}).click();
    await page.locator('#public-safety').waitFor();
    assert.equal(await page.locator('.entry-indicator').count(),0);
    assert.match(await page.locator('#public-safety').innerText(),/berdasarkan Jenis Insiden/);
    assert.equal(await page.locator('#public-incident-chart[data-state="unavailable"] .incident-row').count(),5);
    assert.equal(await page.locator('#public-incident-chart .incident-bar').count(),0);
    assert.ok((await page.locator('#public-incident-chart .incident-count').allInnerTexts()).every(v=>v==='—'));
    await page.getByRole('button',{name:'Manajemen Risiko',exact:true}).click();
    await page.locator('#public-risk').waitFor();
    assert.match(await page.locator('#public-risk').innerText(),/Peta Risiko Rumah Sakit/);
    assert.equal(await page.locator('#public-risk-heatmap[data-state="unavailable"] td').count(),25);
    assert.ok((await page.locator('#public-risk-heatmap .risk-cell-count').allInnerTexts()).every(v=>v==='—'));
    assert.match(await page.locator('#public-risk-heatmap figcaption').innerText(),/Template matriks/);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'risk '+width);
    await page.getByRole('button',{name:'Verifikasi Sertifikat',exact:true}).click();
    await page.getByRole('button',{name:'Indikator Nasional Mutu',exact:true}).click();
    assert.equal(await page.locator('.entry-indicator').count(),13);
    if (visualOut && [390,1440].includes(width)) {
      await mkdir(visualOut,{recursive:true});
      await page.evaluate(()=>window.scrollTo(0,0));
      await page.screenshot({path:path.join(visualOut,'public-landing-'+width+'.png'),fullPage:true,animations:'disabled'});
    }
  }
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
    await page.locator('#header-account a.entry-primary').click();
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
  assert.deepEqual(await page.locator('.legacy-mobile-dock button').allInnerTexts(),['Ringkasan','Indikator','Insiden','Risiko','Lainnya']);
  assert.equal(await page.locator('#actionable-dashboard').evaluate(el=>getComputedStyle(el).boxShadow),'none');
  assert.equal(await page.locator('#dashboard-kpis .portal-card').first().evaluate(el=>getComputedStyle(el).backgroundColor),'rgba(0, 0, 0, 0)');
  for (const width of [390, 768, 769, 1280]) {
    await page.setViewportSize({width,height:844});
    assert.equal(await page.locator('.brand .aureka-brand-symbol').isVisible(),width<=768);
    assert.equal(await page.locator('.brand .aureka-brand-compact').isVisible(),width>768);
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
  await page.locator('a.brand').click();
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
            assert.match(await page.locator('.empty-register-table tbody').innerText(),/Belum ada data/);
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
        assert.equal(await page.locator('#empty-workspace-title').innerText(),title);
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
