// Public dashboard-only artifact: exact hosted origin, no live traffic.
import {chromium} from "playwright";
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import path from "node:path";
const root=path.resolve(process.argv[2]||"apps/web/dist");
const base=new URL("https://feriprasetio.github.io/aureka-rsudssma/");
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".webp":"image/webp",".ico":"image/x-icon",".woff":"font/woff",".woff2":"font/woff2",".webmanifest":"application/manifest+json"};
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
    const indicators=page.locator(".public-indicator-catalog li");
    assert.equal(await indicators.count(),13);
    const indicatorQuery=page.getByRole("searchbox",{name:"Cari indikator",exact:true});
    await indicatorQuery.fill("tidak-ada-indikator");
    await page.locator(".public-indicator-catalog").getByText("0 dari 13 indikator").waitFor();
    await indicatorQuery.fill("");
    await page.locator(".public-indicator-catalog").getByText("13 dari 13 indikator").waitFor();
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
    await search.press("Enter");
    await page.waitForFunction(()=>document.activeElement?.id==="workspace-global-query");
    const searchPanel=await page.locator("#workspace-search-panel").boundingBox();
    assert.ok(searchPanel&&searchPanel.x>=0&&searchPanel.x+searchPanel.width<=width);
    await query.fill("Clinical Pathway");
    await page.locator(".workspace-search-results a").first().waitFor();
    await query.press("Escape");
    assert.equal(await query.isVisible(),false);
    assert.equal(await search.getAttribute("aria-expanded"),"false");
  }
  assert.deepEqual(denied,[],"no requests outside approved static assets");
  assert.deepEqual(errors,[]);
  console.log("Anonymous dashboard and read-only workspace checks passed; no API requests.");
}finally{await browser.close();}
