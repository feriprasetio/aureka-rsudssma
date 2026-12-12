// Public-origin test of the exact GitHub Pages artifact; no live requests.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {readFile, stat, mkdir} from 'node:fs/promises';
import path from 'node:path';
const base = new URL('https://feriprasetio.github.io/aureka-rsudssma/');
const productionPortal = 'https://aureka-rsudssma.pages.dev/';
const productionLogin = productionPortal+'#native-session';
const root = path.resolve(process.argv[2] || 'apps/web/dist');
const mime = {'.html':'text/html; charset=utf-8','.js':'text/javascript','.css':'text/css','.wasm':'application/wasm','.glb':'model/gltf-binary','.svg':'image/svg+xml','.png':'image/png','.webp':'image/webp','.ico':'image/x-icon','.woff':'font/woff','.woff2':'font/woff2'};
const visualOut = process.env.AUREKA_VISUAL_REVIEW_DIR;
const developerCopy = /\b(?:preview|pratinjau|sintetis|simulasi|fiktif|migrasi|backend|wasm|rust|api|provider)\b/i;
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
  // Verify the destination without sending requests to production.
  await context.route(productionPortal, route => route.request().method()==='GET'
    && route.request().isNavigationRequest()
    ? route.fulfill({status:200,contentType:'text/html',body:'<h1>AUREKA baru (uji)</h1>'})
    : route.fallback());
  const page=await context.newPage();
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto(base.href);
  await page.locator('.shell').waitFor();
  await page.locator('#public-landing').waitFor();
  assert.equal(await page.locator('#public-landing .entry-indicator').count(),13);
  await page.locator('#public-inm-search').fill('KKT');
  await page.locator('#public-inm-count').filter({hasText:'1 dari 13 indikator'}).waitFor();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),1);
  await page.getByRole('button',{name:'Lihat rincian',exact:true}).click();
  await page.locator('.entry-detail').waitFor();
  await page.locator('#public-inm-search').fill('');
  await page.getByRole('button',{name:'Pencegahan Infeksi',exact:true}).click();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),2);
  await page.getByRole('button',{name:'Semua',exact:true}).click();
  assert.equal(await page.locator('#public-landing .entry-indicator:visible').count(),13);
  assert.equal(await page.locator('#workspace-nav').count(),0);
  await page.locator('#header-account a[href="#native-session"]').click();
  await page.locator('#native-session').waitFor();
  assert.equal(await page.locator('#native-user').isDisabled(),true);
  assert.equal(await page.locator('#native-password').isDisabled(),true);
  assert.equal(await page.locator('#native-login').isDisabled(),true);
  assert.equal(await page.locator('a[href*="AUREKA-Hospital-Quality-Intelligence"]').count(),0);
  const officialLogin = page.locator('#native-session').getByRole('link',{name:'Masuk ke AUREKA',exact:true});
  assert.equal(await officialLogin.getAttribute('href'),productionLogin);
  for (const width of [320,390,1363]) {
    await page.setViewportSize({width,height:936});
    await officialLogin.scrollIntoViewIfNeeded();
    assert.equal(await officialLogin.evaluate(link=>{
      const [rect]=link.getClientRects();
      if(link.getClientRects().length!==1||rect.height<44)return false;
      const hit=document.elementFromPoint(rect.x+rect.width/2,rect.y+rect.height/2);
      return hit===link||link.contains(hit);
    }),true);
  }
  await officialLogin.click();
  await page.waitForURL(productionLogin);
  await page.getByRole('heading',{name:'AUREKA baru (uji)'}).waitFor();
  await page.goBack();
  await page.locator('#native-login').waitFor();
  assert.equal(await page.locator('#native-login').isDisabled(),true);
  await page.setViewportSize({width:390,height:844});
  await page.locator('#native-session a[href="#landing"]').click();
  await page.locator('#public-landing').waitFor();
  await page.goto(base.href+'#/dashboard');
  await page.locator('#actionable-dashboard').waitFor();
  assert.equal(await page.locator('#preview').count(),0);
  await page.waitForFunction(()=>{const img=document.querySelector('.brandmark');return img?.complete&&img.naturalWidth>0});
  assert.deepEqual(await page.locator('.legacy-mobile-dock button').allInnerTexts(),['Ringkasan','Indikator','Insiden','Risiko','Lainnya']);
  assert.equal(await page.locator('#actionable-dashboard').evaluate(el=>getComputedStyle(el).boxShadow),'none');
  assert.equal(await page.locator('#dashboard-kpis .portal-card').first().evaluate(el=>getComputedStyle(el).backgroundColor),'rgba(0, 0, 0, 0)');
  for (const width of [390, 768, 769, 1280]) {
    await page.setViewportSize({width,height:844});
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
  assert.equal(await page.locator('#native-login').isDisabled(),true);
  assert.equal(await page.locator('#workspace-nav').count(),0);
  await page.locator('a.brand').click();
  await page.locator('#public-landing').waitFor();
  assert.equal(new URL(page.url()).hash,'#landing');
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  const cp = '#/peningkatan-kinerja-klinis/clinical-pathway';
  await page.goto(base.href+cp);
  const cpList = page.locator('#cp-diagnosis-list');
  const cpSearch = cpList.locator('#cp-diagnosis-search');
  const cpRows = cpList.locator('[data-cp-code] a');
  const stroke = page.locator('#cp-diagnosis-detail[data-diagnosis="stroke"]');
  const mastectomy = page.locator('#cp-diagnosis-detail[data-diagnosis="mastektomi"]');
  await cpList.waitFor();
  assert.deepEqual(await cpRows.allInnerTexts(),['Mastektomi — contoh','Stroke — contoh']);
  for (const query of ['  STROKE  ','I63','sim-cp-01']) {
    await cpSearch.fill(query);
    await cpList.locator('[data-cp-code="SIM-CP-02"]').waitFor({state:'detached'});
    assert.deepEqual(await cpRows.allInnerTexts(),['Stroke — contoh']);
  }
  await cpSearch.fill('tidak-ada-diagnosis-contoh');
  await cpList.getByRole('status').filter({hasText:'Tidak ada diagnosis contoh'}).waitFor();
  assert.equal(await cpRows.count(),0);
  await cpSearch.fill('I63');
  await cpList.getByRole('link',{name:'Stroke — contoh',exact:true}).click();
  await stroke.waitFor();
  assert.equal(await stroke.locator('.portal-value').first().innerText(),'80.00%');
  await stroke.getByRole('link',{name:'Kembali ke daftar diagnosis'}).click();
  await cpList.waitFor();
  assert.equal(await cpSearch.inputValue(),'I63');
  assert.deepEqual(await cpRows.allInnerTexts(),['Stroke — contoh']);
  await page.goBack();
  await stroke.waitFor();
  await page.goForward();
  await cpList.waitFor();
  assert.equal(await cpSearch.inputValue(),'I63');
  await cpList.getByRole('button',{name:'Hapus pencarian'}).click();
  await cpList.getByRole('link',{name:'Mastektomi — contoh',exact:true}).click();
  await mastectomy.waitFor();
  assert.equal(await mastectomy.locator('.portal-value').first().innerText(),'60.00%');
  assert.equal(await stroke.count(),0);
  await page.reload();
  await mastectomy.waitFor();
  assert.equal(await mastectomy.locator('.portal-value').first().innerText(),'60.00%');
  await page.goto(base.href+cp+'/tidak-dikenal');
  await page.locator('#cp-diagnosis-missing').waitFor();
  assert.equal(await page.locator('#cp-diagnosis-detail').count(),0);
  await page.getByRole('link',{name:'Kembali ke daftar diagnosis'}).click();
  await cpList.waitFor();
  await cpSearch.fill('Stroke');
  await page.goto(base.href+'#/dashboard');
  await page.locator('#actionable-dashboard').waitFor();
  await page.goto(base.href+cp);
  await cpList.waitFor();
  assert.equal(await cpSearch.inputValue(),'');
  assert.deepEqual(await cpRows.allInnerTexts(),['Mastektomi — contoh','Stroke — contoh']);
  await page.goto(base.href+'#/nara-ai');
  const mascot=page.locator('.nara-mascot-card');
  await mascot.getByRole('button',{name:'Buka maskot 3D'}).click();
  await mascot.locator('.nara-mascot-render').waitFor();
  assert.equal(await mascot.getByLabel('Animasi asli').locator('option').count(),6);
  assert.ok(served.some(s=>s.endsWith('.wasm')));
  assert.ok(served.some(s=>s.endsWith('.css')));
  assert.ok(served.some(s=>s.endsWith('/logo-aureka-v2.svg')));
  assert.ok(served.some(s=>s.endsWith('/models/nara-mascot.glb')));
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
        routeChecks.push({module:id,width,result:'pass',scope:'synthetic_navigation_render_only'});
        if (visualOut) await page.screenshot({path:path.join(visualOut,id+'-'+width+'.png'),animations:'disabled'});
      }
    }
    assert.equal(routeChecks.length,36);
    assert.equal(new Set(routeChecks.map(check=>check.module)).size,12);
    console.log('WORKSPACE_ROUTE_COVERAGE='+JSON.stringify(routeChecks));
  }
  assert.deepEqual(denied,[]);
  assert.deepEqual(errors,[]);
  console.log('GITHUB_PAGES_PREVIEW=project subpath, CSP, assets, navigation, mobile and no authentication or external requests');
} finally {await browser.close();}
