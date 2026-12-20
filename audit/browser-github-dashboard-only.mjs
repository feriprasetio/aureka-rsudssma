// Public dashboard-only artifact: exact hosted origin, no live traffic.
import {chromium} from "playwright";
import {createHash} from "node:crypto";
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import path from "node:path";
const root=path.resolve(process.argv[2]||"apps/web/dist");
const base=new URL("https://feriprasetio.github.io/aureka-rsudssma/");
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".webp":"image/webp",".ico":"image/x-icon",".woff":"font/woff",".woff2":"font/woff2",".webmanifest":"application/manifest+json"};
// Pin original symbol, wordmark, viewBox and approved colour variants.
for (const [name,digest] of Object.entries({
  "favicon-alkadrie-light.svg":"1791bf2de5c5892334edb4f055b88831a64047835777e44f6d445046fffb9e68",
  "favicon-alkadrie-dark.svg":"08b183c2fb8f7ace3407cb34c9d8e2578842de45c126455ba658b02f9af84ee7",
  "favicon-minimalis-light.svg":"638862c63fa6c996fd614915817fe6ca01e0b4123ab3c762d01834c11af79ead",
  "favicon-minimalis-dark.svg":"ceb8dabe85e2be6a03dd9942d8498dfd40ada442da8332d5e55f29c6d7ca052e",
  "favicon-modern-light.svg":"8b53890c71f871215670cf813675fae3009cedb62c78c69bd16034507df260c9",
  "favicon-modern-dark.svg":"e41623e9691ed7e53252a46a2722b98be53189ff9b49d0883411682e378572da",
  "logo-aureka-v2.svg":"8bfed26bd841f941252dd514bb27d9d912453f1e8fa090fa50bb0f3bdff9f2f1",
})) {
  assert.equal(createHash("sha256").update(await readFile(path.join(root,name))).digest("hex"),digest,name);
}
const browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
try {
  const context=await browser.newContext({serviceWorkers:"block"});
  const denied=[],errors=[];
  await context.route("**/*",async route=>{
    const req=route.request(),url=new URL(req.url());
    const reject=()=>{denied.push(url.href);return route.abort();};
    if(req.method()!=="GET"||url.origin!==base.origin||!url.pathname.startsWith(base.pathname))return reject();
    const rel=decodeURIComponent(url.pathname.slice(base.pathname.length))||"index.html";
    const file=path.resolve(root,rel);
    if(!file.startsWith(root+path.sep)||!mime[path.extname(file)])return reject();
    try{return await route.fulfill({status:200,contentType:mime[path.extname(file)],body:await readFile(file)});}
    catch{return reject();}
  });
  const page=await context.newPage();
  page.on("pageerror",error=>errors.push(error.message));
  for(const width of [320,360,390,768,769,1000,1001,1366,1440]){
    await page.setViewportSize({width,height:844});
    for(const fragment of ["","#native-session","#v/invalid","#landing"]){
      await page.goto(base.href+fragment);
      await page.locator(fragment.startsWith("#v/")?"#landing-verifikasi":"#public-landing").waitFor();
      assert.equal(await page.locator("#actionable-dashboard,#native-session,aureka-managed-auth").count(),0);
    }
    for(const fragment of ["#/dashboard"]){
      await page.goto(base.href+fragment);
      await page.locator("#actionable-dashboard").waitFor({state:"visible"});
      assert.equal(await page.locator("#public-landing,#native-session,#header-account,#preview,aureka-managed-auth").count(),0);
      await page.locator("#dashboard-only-status").waitFor();
      assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    }
    await page.goto(base.href+"#landing");
    await page.locator("#public-landing").waitFor();
    const publicHeader=page.locator(".public-topbar");
    assert.equal(await publicHeader.locator(".brand").isVisible(),true);
    for (const name of ["Indikator Mutu","Keselamatan Pasien","Manajemen Risiko","Verifikasi"]) {
      assert.equal(await publicHeader.getByRole("link",{name,exact:true}).isVisible(),true);
    }
    assert.equal(await publicHeader.getByRole("link",{name:"Beranda",exact:true}).isVisible(),width<=1000);
    assert.equal(await page.locator("#actionable-dashboard,#native-session").count(),0);
    const indicators=page.locator(".public-indicator-catalog tbody tr");
    assert.equal(await indicators.count(),13);
    const indicatorQuery=page.getByRole("searchbox",{name:"Cari indikator",exact:true});
    await indicatorQuery.fill("tidak-ada-indikator");
    await page.locator(".public-indicator-catalog").getByText("0 dari 13 indikator").waitFor();
    await indicatorQuery.fill("");
    await page.locator(".public-indicator-catalog").getByText("13 dari 13 indikator").waitFor();
    const filters=page.getByRole("group",{name:"Kelompok indikator mutu"});
    for(const [name,count] of [["Pencegahan Infeksi",2],["Ketepatan Waktu",5],["Kepatuhan Klinis",2],["Keselamatan dan Kepuasan",4]]){
      const filter=filters.getByRole("button",{name});
      await filter.press("Enter");
      assert.equal(await filter.getAttribute("aria-pressed"),"true");
      assert.equal(await indicators.count(),count);
    }
    await indicatorQuery.fill("kkt");
    await page.getByRole("button",{name:"Hapus pencarian dan filter"}).click();
    assert.equal(await indicatorQuery.inputValue(),"");
    assert.equal(await indicators.count(),13);
    assert.equal(await indicatorQuery.evaluate(el=>el===document.activeElement),true);
    const currentMode = await page.locator(".shell").getAttribute("data-mode");
    const themeControl = publicHeader.locator(".public-theme-toggle");
    for (const key of ["Enter", "Space"]) {
      const previous = await page.locator(".shell").getAttribute("data-mode");
      await themeControl.press(key);
      await page.waitForFunction(previous=>document.querySelector(".shell")?.dataset.mode!==previous,previous);
    }
    if (currentMode !== "system") {
      assert.equal(await page.locator(".shell").getAttribute("data-mode"),currentMode);
    }
    const verifyLink = publicHeader.getByRole("link",{name:"Verifikasi",exact:true});
    await verifyLink.click();
    await page.waitForURL("**/#landing-verifikasi");
    await page.locator("#landing-verifikasi h2").waitFor();
    await publicHeader.locator('a[href="#landing-verifikasi"][aria-current="location"]').waitFor();
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    await publicHeader.getByRole("link",{name:"Lihat pratinjau",exact:true}).click();
    await page.locator("#actionable-dashboard").waitFor();
    for(const fragment of ["#/register-pasien","#/indikator-mutu/monitoring","#/pengaturan/profile","#/manajemen-risiko/register","#/nara-ai"]){
      await page.goto(base.href+fragment);
      await page.locator("#workspace-data-unavailable").waitFor();
      assert.equal(await page.locator("#hosted-quality-reader,#verified-account-workspace,#risk-advisory,#native-session,#preview,aureka-managed-auth").count(),0);
      assert.equal(await page.locator("#workspace-data-unavailable input:not([disabled]),#workspace-data-unavailable textarea:not([disabled]),#workspace-data-unavailable button:not([disabled])").count(),0);
    }
    await page.goto(base.href+"#/pengaturan/appearance");
    await page.locator("#workspace-route").waitFor();
    const trigger=page.locator("#header-appearance-trigger");
    const theme=page.locator("#theme");
    const mode=page.locator("#mode");
    const brand=await page.locator(".topbar .aureka-brand-compact").boundingBox();
    const control=await trigger.boundingBox();
    assert.ok(brand&&control&&brand.x+brand.width<=control.x);
    assert.ok(brand.y>=control.y&&brand.y+brand.height<=control.y+control.height);
    assert.ok(control.height>=(width<=768?48:44));
    assert.equal(await theme.isVisible(),false);
    await trigger.focus();
    await trigger.press("Enter");
    const panel=await page.locator(".workspace-header-preferences").boundingBox();
    assert.ok(panel&&panel.x>=0&&panel.x+panel.width<=width);
    await theme.selectOption("modern");
    await mode.selectOption("dark");
    await page.waitForFunction(()=>document.querySelector(".shell")?.dataset.theme==="modern"
      &&document.querySelector(".shell")?.dataset.mode==="dark");
    await trigger.press("Space");
    assert.equal(await theme.isVisible(),false);
    const search=page.getByRole("button",{name:"Cari modul / halaman",exact:true});
    const query=page.locator("#workspace-global-query");
    const searchButton=await search.boundingBox();
    assert.ok(searchButton&&searchButton.x>=brand.x+brand.width&&searchButton.x+searchButton.width<=control.x);
    await trigger.press("Enter");
    await trigger.press("Escape");
    assert.equal(await theme.isVisible(),false);
    assert.ok(await trigger.evaluate(el=>el===document.activeElement));
    await trigger.press("Enter");
    await search.press("Enter");
    assert.equal(await theme.isVisible(),false);
    await page.waitForFunction(()=>document.activeElement?.id==="workspace-global-query");
    const searchPanel=await page.locator("#workspace-search-panel").boundingBox();
    assert.ok(searchPanel&&searchPanel.x>=0&&searchPanel.x+searchPanel.width<=width);
    await query.fill("Clinical Pathway");
    await page.locator(".workspace-search-results a").first().waitFor();
    await query.press("Escape");
    await query.waitFor({state:"hidden"});
    assert.equal(await search.getAttribute("aria-expanded"),"false");
  }
  await page.setViewportSize({width:1864,height:980});
  await page.goto(base.href+"#/dashboard");
  await assertLegacyControls(page);
  const period=page.locator("#dashboard-period");
  await period.waitFor();
  assert.equal(await period.locator("option").count(),12);
  await period.selectOption({index:1});
  assert.equal(await period.evaluate(s=>s.selectedIndex),1);
  assert.equal(await page.evaluate(()=>localStorage.getItem("aureka:dashboard-panels:v1")),null);
  await page.reload();
  await page.locator("#dashboard-title").waitFor();
  await page.locator("#dashboard-trend").waitFor();
  assert.equal(await period.evaluate(s=>s.selectedIndex),0);
  const management=await page.locator("#dashboard-management").boundingBox();
  const insights=await page.locator(".dashboard-insights").boundingBox();
  assert.ok(management.x+management.width<=insights.x && Math.abs(management.y-insights.y)<2);
  await page.setViewportSize({width:960,height:390});
  await page.goto(base.href+"#/indikator-mutu");
  await page.locator("#workspace-route").waitFor();
  await page.evaluate(()=>window.scrollTo(0,document.body.scrollHeight));
  await page.waitForFunction(()=>document.querySelector(".sidebar").getBoundingClientRect().top >=
    document.querySelector(".topbar").getBoundingClientRect().bottom - 1);
  await page.keyboard.press("Control+k");
  await page.waitForFunction(()=>document.activeElement?.id==="workspace-global-query");
  await page.keyboard.press("Escape");
  await page.locator(".header-search-trigger").click();
  const panel=await page.locator("#workspace-search-panel").boundingBox();
  assert.ok(panel.y+panel.height<=390);
  const field=page.locator("#workspace-global-query");
  const registered = await page.locator(".workspace-search-results a").evaluateAll(links =>
    [...new Set(links.map(link=>link.hash))]);
  assert.ok(registered.length>=68);
  await field.fill("FMEA");
  const overview="#/manajemen-risiko/fmea-overview";
  await field.press("ArrowDown");
  assert.ok(await page.locator(".workspace-search-results a").first().evaluate(el=>el===document.activeElement));
  await page.locator('.workspace-search-results a[href="'+overview+'"]').click();
  await page.waitForFunction(()=>document.activeElement.matches("#workspace-route h1"));
  assert.match(await page.title(),/FMEA/i);
  await assertLegacyControls(page);
  await page.reload();
  await page.locator('#workspace-route[data-workspace-section="fmea-overview"]').waitFor();
  assert.equal(new URL(page.url()).hash,overview);
  // Exercise the actual public registry and preferences without API traffic.
  for (const width of [320,360,768,1024,1363,1440,1920]) {
    await page.setViewportSize({width,height:844});
    for (const theme of ["alkadrie","minimalis","modern"]) for (const mode of ["light","dark"]) {
      await page.goto(base.href+"#/dashboard");
      await page.locator("#actionable-dashboard").waitFor();
      await page.locator("#header-appearance-trigger").click();
      await page.selectOption("#theme",theme);
      await page.selectOption("#mode",mode);
      await page.locator("#header-appearance-trigger").click();
      const failures=await page.evaluate(async ({registered,theme,mode})=>{
        const failures=[];
        await document.fonts.ready;
        for (const hash of [...registered,"#landing"]) {
          if(location.hash!==hash) await new Promise(resolve=>{
            window.addEventListener("hashchange",resolve,{once:true});
            location.hash=hash;
          });
          await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
          const selector=hash==="#landing"?"#public-landing":hash==="#/dashboard"?"#actionable-dashboard":"#workspace-route";
          if(document.querySelector(".local-sheet,.detail-toggle,#context-panel,#csv-preflight,[data-layout-choice],#workspace-share-panel,.tool-directory")) failures.push(hash);
          const shell=document.querySelector(".shell");
          if(!document.querySelector(selector)||document.documentElement.scrollWidth>innerWidth||
             shell.dataset.theme!==theme||shell.dataset.mode!==mode) failures.push(hash);
        }
        return failures;
      },{registered,theme,mode});
      assert.deepEqual(failures,[],[width,theme,mode].join(" "));
    }
  }
  console.log("Validated route/theme layouts:",18*(registered.length+1));
  assert.deepEqual(denied,[],"no requests outside approved static assets");
  assert.deepEqual(errors,[]);
  console.log("Anonymous dashboard and read-only workspace checks passed; no API requests.");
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
