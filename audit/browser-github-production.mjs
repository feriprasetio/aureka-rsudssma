// Test exact production artifact without calling real Google, Neon or clinical data.
import {chromium} from "playwright";
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {tmpdir} from "node:os";
import {mkdtemp,rm,readFile} from "node:fs/promises";
import path from "node:path";
const root=path.resolve(process.argv[2]||"apps/web/dist");
const cloudflare = process.env.AUREKA_BROWSER_CLOUDFLARE === "1";
const base = new URL(cloudflare ? "https://aureka-rsudssma.pages.dev/" : "https://feriprasetio.github.io/aureka-rsudssma/");
const api = cloudflare ? base.origin : "https://aureka-github-auth.feri-prasetio.workers.dev";
const pagesProxy = cloudflare
  ? (await import("data:text/javascript;base64," + (await readFile(path.join(root, "_worker.js"))).toString("base64"))).default
  : null;
const gateway = cloudflare ? null : (await import(path.resolve("crates/github-auth-gateway/index.mjs"))).default;
const backendOrigin = "https://aureka-rsudssma.pages.dev";

async function fulfillApi(route, fixture) {
  const edge = pagesProxy ?? gateway;
  const browserRequest = route.request();
  const body = browserRequest.postDataBuffer();
  const headers = new Headers(await browserRequest.allHeaders());
  if (gateway) headers.set("CF-Connecting-IP", "192.0.2.1");
  const request = new Request(browserRequest.url(), {
    method: browserRequest.method(),
    headers,
    ...(body ? {body} : {})
  });
  const response = await edge.fetch(request, {
    AUREKA_QUALITY_GATEWAY_ENABLED: "1",
    AUREKA_EPISODE_DRAFTS_ENABLED: draftPort?"1":"0",
    AUREKA_API: {fetch: async forwarded => {
      assert.notEqual(request.method, "OPTIONS");
      assert.equal(forwarded.url, backendOrigin + new URL(request.url).pathname);
      assert.equal(forwarded.headers.get("Cookie"), null);
      assert.equal(forwarded.headers.get("Authorization"), request.headers.get("Authorization"));
      assert.equal(await forwarded.text(), body?.toString() ?? "");
      const forwardedOrigin = gateway || request.method === "POST" ? backendOrigin : null;
      assert.equal(forwarded.headers.get("Origin"), forwardedOrigin);
      if(draftPort && new URL(forwarded.url).pathname==="/api/v1/quality/episode-drafts"){
        return fetch("http://127.0.0.1:"+draftPort+"/api/v1/quality/episode-drafts",
          {method:"POST",headers:forwarded.headers,body,redirect:"error"});
      }
      return new Response(fixture.body, {status:fixture.status, headers:{"Content-Type":fixture.contentType}});
    }}
  });
  assert.ok(response.headers.get("Cache-Control")?.split(",").some(directive => directive.trim() === "no-store"));
  return route.fulfill({status:response.status, headers:Object.fromEntries(response.headers), body:await response.text()});
}
const fixtureSession={user_id:"00000000-0000-4000-8000-000000000001",role_code:"ADMIN",primary_room_id:null,must_change_password:false};
let fixtureToken="a".repeat(64), fixtureLifetime=240, readFailure=0;
let sessionReadbacks=0;
let sessionRevocations=0;
let supabaseLogins=0;
const supabase=process.env.AUREKA_AUTH_PROVIDER==="supabase";
let qualityMode="valid";
let qualityReads=0;
let catalogReads=0;
let reportsEnabled=true;
let catalogScope="two";
const draftPort=process.env.AUREKA_DRAFT_TEST_PORT;
if(draftPort)assert.match(draftPort,/^[1-9][0-9]{3,4}$/);
let simulateFailure=true;
// V6 pinned layout lengths. Only invented unit names and observations are used.
const fieldCounts=[12,5,9,6,3,9,7,5,8,14,4,5,4,9,3,3,3,9,9,11,12,13,9,9,9,9,9,7,27,7,9,4,7,5,11,13,9,2];
const headerCounts=[9,9,9,9,10,9,9,9,9,9,8,9,8,9,7,7,7,9,9,9,9,9,9,9,9,9,9,9,9,9,9,8,9,9,9,9,9,6];
const methods={patient_episode:"Per episode pasien",event:"Per kejadian",activity:"Per aktivitas",daily_metric:"Angka harian",provider_day:"Per dokter per hari"};
function grain(n){
  if(n===5)return "daily_metric";
  if(n===11)return "provider_day";
  if([1,3,9,10,13,29].includes(n))return "event";
  if([2,8,15,16,17,28,30,38].includes(n))return "activity";
  return "patient_episode";
}
const loadedSections=new Set();
const previouslyCovered=new Set(["patterns","visite","pemulangan","readmisi","quality-overview","result-unit","quality-reporting","audit-indicators",
    "register","fmea","fmea-overview","fmea-reactive","incidents","investigation","spm","audit-pathway",
    "pathway-analysis","pathway-manual","oppe-fppe","realcost"]);
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".webp":"image/webp",".glb":"model/gltf-binary",".webmanifest":"application/manifest+json"};
const browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
try {
  const context=await browser.newContext({serviceWorkers:supabase?"allow":"block",viewport:{width:390,height:844}});
  await context.route("**/*",async route=>{
    const url=new URL(route.request().url());
    if(draftPort && url.origin===api && url.pathname==="/api/v1/quality/episode-drafts"){
      const request=route.request();
      if(request.method()==="OPTIONS")return fulfillApi(route,{status:204});
      assert.equal(request.method(),"POST");
      assert.equal(request.headers().authorization,"Bearer "+fixtureToken);
      const data=request.postDataJSON();
      if(data.room===6 && data.save && simulateFailure){
        simulateFailure=false;
        return route.abort();
      }
      return fulfillApi(route,{});
    }
    if(url.origin===api && url.pathname==="/api/v1/quality/catalog"){
      const request=route.request();
      if(request.method()==="OPTIONS")return fulfillApi(route,{status:204});
      assert.equal(request.method(),"POST");
      assert.equal(request.headers().authorization,"Bearer "+fixtureToken);
      assert.equal(request.postData(),null);
      catalogReads++;
      if(catalogScope!=="two"){
        const headers={"access-control-allow-origin":base.origin,"cache-control":"no-store"};
        if(catalogScope==="denied") return route.fulfill({status:403,headers,json:{error:"forbidden"}});
        const ids=catalogScope==="single"?[6]:fieldCounts.map((_,i)=>i+1);
        const rooms=ids.map(n=>({name:"Unit "+n}));
        const profiles=ids.flatMap(n=>(catalogScope==="drafts"?[1,2]:[1]).map(i=>({profile_year:2026,version:1,room:"Unit "+n,code:n+"."+i,title:"Synthetic "+i,measurement_grain:grain(n)})));
        return route.fulfill({status:200,headers,json:{rooms,profiles,mappings:[],spm:[],episode_drafts:catalogScope==="drafts"}});
      }
      const rooms=[{name:"Unit A"},{name:"Unit B"}];
      const profiles=Array.from({length:12},(_,i)=>({code:"QC-"+i,title:"Indikator "+i,room:rooms[i%2].name,
        version:1,profile_year:2026,numerator_definition:"Pembilang uji",denominator_definition:"Penyebut uji",indicator_type:i%2?"IMP":"INM",target_operator:">=",target_value:85,target_text:"≥ 85%"}));
      profiles.forEach((p,i)=>Object.assign(p,{code:i%2?"5."+(1+(i>>1)):"6."+(1+(i>>1)),measurement_grain:i%2?"daily_metric":"patient_episode"}));
      Object.assign(profiles[5],{title:"Pelabelan High Alert"});
      profiles[11].title="QC-11";
      const spm=[{code:"S-1",title:"Ketepatan",profile_year:2026,group_name:"Layanan",source_mode:"standalone",
        calculation_config:{method:"ratio",result_unit:"proporsi",multiplier:1},target_value:0.8,target_operator:"≥",target_text:"0.8"}];
      return route.fulfill({status:200,headers:{"access-control-allow-origin":base.origin,"cache-control":"no-store"},
        json:{rooms,profiles,spm,mappings:[{profile_year:2026,room:"Unit A",source_header:"Waktu",target_label:"Jam",occurrence:1}],reports_enabled:reportsEnabled}});
    }
    assert.notEqual(url.pathname,"/api/v1/worksheets","generic worksheet call");
    if(url.origin===api && url.pathname==="/api/v1/managed/supabase-login") {
      const cors={"access-control-allow-origin":base.origin,"access-control-allow-methods":"POST","access-control-allow-headers":"content-type","cache-control":"no-store"};
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204,headers:cors});
      const request=route.request();
      assert.equal(request.method(),"POST");
      assert.equal(request.headers().authorization,undefined);
      assert.deepEqual(request.postDataJSON(),{email:"synthetic@example.invalid",password:"fixture-only-password"});
      supabaseLogins++;
      return fulfillApi(route,{status:200,headers:cors,contentType:"application/json",body:JSON.stringify({access_token:fixtureToken,expires_in:fixtureLifetime,session:fixtureSession})});
    }
    if(url.origin===api && url.pathname==="/api/v1/managed/active") {
      const cors={"access-control-allow-origin":base.origin,"access-control-allow-methods":"GET","access-control-allow-headers":"authorization","cache-control":"no-store"};
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204,headers:cors});
      if(route.request().method()!=="GET" || route.request().headers().authorization!=="Bearer "+fixtureToken)
        return fulfillApi(route,{status:401,headers:cors,contentType:"application/json",body:'{"error":"unauthorized"}'});
      sessionReadbacks++;
      if(readFailure) {
        const status=readFailure;
        readFailure=0;
        return fulfillApi(route,{status,headers:cors,contentType:"application/json",body:'{"error":"unavailable"}'});
      }
      return fulfillApi(route,{status:200,headers:cors,contentType:"application/json",body:JSON.stringify(fixtureSession)});
    }
    if(url.origin===api && url.pathname==="/api/v1/managed/logout"){
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204});
      assert.equal(route.request().method(),"POST");
      const expected=sessionRevocations===1?"a".repeat(64):fixtureToken;
      assert.equal(route.request().headers().authorization,"Bearer "+expected);
      sessionRevocations++;
      await fulfillApi(route,{status:200,contentType:"application/json",body:'{"signed_out":true}'});
      return;
    }
    if(url.origin===api && url.pathname==="/api/v1/quality/read-bundle"){
      const cors={"access-control-allow-origin":base.origin,"access-control-allow-methods":"POST","access-control-allow-headers":"authorization,content-type","cache-control":"no-store"};
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204,headers:cors});
      if(route.request().method()!=="POST"||route.request().headers().authorization!=="Bearer "+fixtureToken)
        return fulfillApi(route,{status:401,headers:cors,contentType:"application/json",body:'{"error":"unauthorized"}'});
      const input=route.request().postDataJSON();
      const cursor="00000000-0000-4000-8000-000000000020";
      assert.deepEqual(input,{room_id:30,year:2027,limit:20,after:qualityMode==="next"||qualityMode==="replay"?cursor:null});
      qualityReads++;
      if(qualityMode==="denied") return fulfillApi(route,{status:403,headers:cors,contentType:"application/json",body:'{"error":"forbidden"}'});
      const room=qualityMode==="wrong-scope"?31:30;
      const body={room_id:room,year:2027,
        profiles:{room_id:room,year:2027,next_cursor:qualityMode==="valid"||qualityMode==="replay"?cursor:null,
          items:Array.from({length:qualityMode==="valid"||qualityMode==="replay"?20:1},(_,i)=>{
            const index=qualityMode==="next"?21:i+1;
            return {id:"00000000-0000-4000-8000-"+String(index).padStart(12,"0"),room_id:room,profile_year:2027,status:"published",is_active:true,code:qualityMode==="next"?"QA-NEXT":"QA-TEST-"+index,title:"Synthetic quality profile",unit_of_measure:"%",target_operator:">=",target_value:80};
          })},
        month_counts:{room_id:room,year:2027,items:[{room_id:room,month:1,measurement_grain:"monthly",total:0}]},
        reporting_status:{room_id:room,year:2027,items:[]}};
      return fulfillApi(route,{status:200,headers:cors,contentType:"application/json",body:JSON.stringify(body)});
    }
    if(url.origin!==base.origin||!url.pathname.startsWith(base.pathname)) return route.abort();
    const rel=decodeURIComponent(url.pathname.slice(base.pathname.length))||"index.html";
    const file=path.resolve(root,rel);
    if(!file.startsWith(root+path.sep)||!mime[path.extname(file)]) return route.abort();
    try{return await route.fulfill({status:200,contentType:mime[path.extname(file)],body:await readFile(file)});}
    catch{return route.abort();}
  });
  const page=await context.newPage();
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message));
  await page.goto(base.href+"#/dashboard");
  await page.locator("#native-session").waitFor();
  await page.getByRole("button",{name:supabase?"Masuk":"Login with Google",exact:true}).waitFor();
  assert.equal(await page.locator("#workspace-nav,#actionable-dashboard,#native-password,#login-visual-review,#staff-portal-unavailable").count(),0);
  assert.equal(await page.locator('a[href*="login-review.html"]').count(),0);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  assert.equal(await page.locator("#mode, #theme").filter({visible:true}).count(),0);
  await page.goto(base.href+"#landing");
  await page.locator("#public-landing").waitFor();
  assert.equal(await page.locator("#public-landing .public-indicator-catalog tbody tr").count(),13);
  await assertInternal(page);
  await page.locator('#landing-verifikasi').getByText(/Hubungi unit penerbit/).waitFor();
  await page.locator("#gateway-access").click();
  await page.getByRole("button",{name:supabase?"Masuk":"Login with Google",exact:true}).waitFor();
  // Inject only a synthetic exchange response; the real Rust listener must
  // independently read it back from the mock gateway before opening dashboard.
  if(supabase && !process.env.AUREKA_BROWSER_CLOUDFLARE){
    const panel=page.locator("aureka-managed-auth");
    await panel.getByRole("button",{name:"Buat akun",exact:true}).click();
    await panel.locator('input[autocomplete="new-password"]').waitFor();
    await panel.getByRole("button",{name:"Kembali ke halaman masuk"}).click();
  }
  if(supabase){
    await page.locator('aureka-managed-auth input[name="email"]').fill("synthetic@example.invalid");
    await page.locator('aureka-managed-auth input[name="password"]').fill("fixture-only-password");
    await page.locator('aureka-managed-auth').getByRole("button",{name:"Masuk",exact:true}).click();
  }else{
    await page.evaluate(application=>window.dispatchEvent(new CustomEvent("aureka-managed-session",{detail:JSON.stringify(application)})),{access_token:fixtureToken,expires_in:fixtureLifetime,session:fixtureSession});
  }
  await page.waitForURL(url=>url.hash==="#/dashboard");
  assert.equal(sessionReadbacks,1);
  if(supabase)assert.equal(supabaseLogins,1);
  const period=page.locator("#dashboard-period");
  await period.waitFor();
  assert.equal(await period.locator("option").count(),12);
  await period.selectOption({index:1});
  assert.equal(await period.evaluate(s=>s.selectedIndex),1);
  assert.equal(await page.evaluate(()=>localStorage.getItem("aureka:dashboard-panels:v1")),null);
  assert.equal(await page.locator(".pattern-chip,#dashboard-source-status").count(),0);
  for(const size of [{width:320,height:568},{width:736,height:360},{width:769,height:650},{width:1280,height:720}]) {
    await page.setViewportSize(size);
  await assertLegacyControls(page);
    const account=page.locator(".account-menu summary");
    const menu=page.locator("#mobile-menu-toggle");
    if(size.width<960){
      await menu.click();
      await page.locator("#workspace-nav.mobile-menu-open").waitFor();
      await page.keyboard.press("Escape");
    }
    for(const [trigger,popup] of [[".account-menu summary",".account-menu-panel"],[".import-center summary",".import-center nav"],["#header-appearance-trigger",".workspace-header-preferences"],[".header-search-trigger","#workspace-search-panel"]]){
      await page.locator(trigger).click();
      await page.locator(popup).waitFor({state:"visible"});
      const rect=await page.locator(popup).boundingBox();
      assert.ok(rect && rect.x>=-1 && rect.y>=0 && rect.x+rect.width<=size.width+1 && rect.y+rect.height<=size.height+1,JSON.stringify({size,popup,rect}));
      assert.equal(await page.locator(".workspace-topbar details[open], .header-search-trigger[aria-expanded=true]").count(),1,popup);
      assert.equal(await menu.getAttribute("aria-expanded"),"false");
    }
    await page.keyboard.press("Escape");
    await account.click();
    await page.keyboard.press("Escape");
    await page.locator(".account-menu-panel").waitFor({state:"hidden"});
    assert.equal(await account.evaluate(el=>el===document.activeElement),true);
  }
  await page.setViewportSize({width:390,height:844});
  await page.locator("#dashboard-management table tbody .dashboard-action a").first().waitFor();
  await page.locator("#dashboard-trend").waitFor();
  await page.locator('.import-center summary').click();
  assert.equal(await page.locator('.import-center nav a').count(),9);
  await page.keyboard.press("Escape");
  await page.locator(".import-center nav").waitFor({state:"hidden"});
  await page.locator('.import-center summary').click();
  await page.locator('.import-center a[href="#/indikator-mutu/form-logbook"]').click();
  await assertLegacyControls(page);
  const popup = page.locator("#workbook-inspector dialog");
  const pick = page.locator('#workbook-inspector dialog[open] input[type="file"]');
  await pick.waitFor();
  const tmp = await mkdtemp(path.join(tmpdir(),"aureka-worksheet-"));
  try {
    const file = path.join(tmp, "Laporan.xlsx");
    execFileSync("python3",["audit/synthetic-workbook.py",file,"--tables"]);
    await pick.setInputFiles(file);
    await popup.getByRole("table",{name:"Pratinjau Excel"}).waitFor();
    await popup.locator("select").selectOption({label:"Profil"});
    await popup.getByLabel("Baris judul").fill("2");
    assert.ok(await popup.getByText("Terapkan tabel").isDisabled());
    await popup.getByLabel("Baris judul").fill("3");
    await popup.getByText("Pratinjau · 5 dari 27 baris · 3 kolom").waitFor();
    assert.equal(await popup.evaluate(d=>d.scrollWidth<=d.clientWidth),true);
    await popup.locator("details summary").click();
    assert.equal(await popup.locator("details th").count(),5);
    await popup.getByText("Terapkan tabel").click();
    const grid=page.getByRole("table",{name:"Tabel dari Excel"});
    await grid.waitFor();
    assert.equal(await page.locator("#quality-catalog").isVisible(),false);
    assert.deepEqual(await grid.locator("th").allTextContents(),["Kode","Kolom 2","Hasil"]);
    assert.equal(await grid.locator("tbody tr").count(),25);
    assert.deepEqual(await grid.locator("tbody tr").first().locator("td").allTextContents(),["001","-","0"]);
    assert.equal(await grid.locator("tbody tr").nth(1).locator("td").first().textContent(),"<img src=x>");
    assert.equal(await grid.locator("img").count(),0);
    await grid.locator("td button").first().click();
    const editor=grid.locator("input");
    await editor.fill("CheckEditOnly");
    await editor.press("Enter");
    await grid.getByText("CheckEditOnly").waitFor();
    await page.locator(".table-actions input").fill("CheckEditOnly");
    await grid.locator("tbody tr").nth(1).waitFor({state:"detached"});
    assert.equal(await grid.locator("tbody tr").count(),1);
    await page.locator(".table-actions input").fill("");
    await grid.locator("th button").first().click();
    assert.equal(await grid.locator("th").first().getAttribute("aria-sort"),"ascending");
    await page.locator(".table-actions summary").click();
    await page.locator(".table-actions select").first().selectOption("0");
    assert.equal(await grid.locator("th:visible").count(),2);
    assert.equal(await page.evaluate(()=>JSON.stringify(localStorage).includes("CheckEditOnly")),false);
    await page.getByRole("button",{name:"Atur ulang tampilan"}).click();
    console.log("Table editing, sorting, filtering, column visibility, local-only content passed");
    const pager=page.locator(".sheet-pager");
    assert.ok(await pager.getByText("Sebelumnya").isDisabled());
    await pager.getByText("Berikutnya").click();
    assert.ok(await pager.getByText("Berikutnya").isDisabled());
    assert.equal(await grid.locator("tbody tr").count(),2);
    await page.locator("#worksheet-open").click();
    await pick.setInputFiles({name:"bad.xlsx",mimeType:"application/octet-stream",buffer:Buffer.from("bad")});
    await popup.getByRole("alert").filter({hasText:"Workbook ditolak"}).waitFor();
    assert.ok(await popup.getByText("Terapkan tabel").isDisabled());
    await page.keyboard.press("Escape");
    assert.equal(await grid.locator("tbody tr").count(),2);
    await pager.getByText("Sebelumnya").click();
    assert.equal(await grid.locator("tbody tr").count(),25);
    await page.locator("#worksheet-open").click();
    await pick.setInputFiles(file);
    await popup.getByText("Terapkan tabel").click();
    assert.deepEqual(await grid.locator("th").allTextContents(),["Synthetic","0"]);
    assert.equal(await grid.locator("tbody tr").count(),1);
    assert.equal(await page.evaluate(()=>Object.values(localStorage).concat(Object.values(sessionStorage)).some(v=>v.includes("<img src=x>")||v.includes("Laporan.xlsx"))),false);
    await page.getByText("Pulihkan tabel awal").click();
    await page.locator("#quality-catalog").waitFor();
    assert.equal(await grid.count(),0);
    await page.setViewportSize({width:1280,height:820});
    const targets=await page.locator(".import-center nav a").evaluateAll(links=>links.map(a=>a.hash));
    for(const hash of targets.slice(1)) {
      await page.locator(".import-center summary").click();
      await page.locator('.import-center a[href="'+hash+'"]').click();
      await pick.waitFor();
      assert.equal(new URL(page.url()).hash,hash);
      assert.equal(await grid.count(),0);
      await pick.setInputFiles(file);
      await popup.getByText("Terapkan tabel").click();
      await grid.waitFor();
      assert.equal(await grid.locator("th").first().textContent(),"Synthetic");
      assert.equal(await page.locator("#workspace-data-unavailable:visible,#quality-catalog:visible").count(),0);
    }
    await page.setViewportSize({width:390,height:844});
    // Resizing from the desktop rail must not trigger a mobile drawer exit.
    assert.equal(await page.locator("#workspace-nav").isVisible(),false);
    assert.ok(await page.locator(".sidebar").evaluate(el=>el.getBoundingClientRect().right<=0));
    console.log("AUREKA_WORKSHEET_IMPORT=9 destinations, sheet/header, paging, error, reset and isolation passed");
  } finally {
    await rm(tmp,{recursive:true,force:true});
  }

  await page.goto(base.href+"#/manajemen-risiko/fmea");
  await page.locator('#workspace-route[data-workspace-section="fmea"] #workspace-data-unavailable').waitFor();
  await assertInternal(page);
  await assertLegacyControls(page);
  await page.goto(base.href+"#/nara-ai");
  const guide=page.getByRole("searchbox",{name:"Cari panduan NARA"});
  await page.locator(".nara-avatar").evaluate(image=>image.decode());
  await assertLegacyControls(page);
  await guide.fill("FMEA");
  await guide.press("Enter");
  await page.locator("#nara-local-guidance article").getByText("Metode FMEA").waitFor();
  const artifacts=page.locator("#nara-artifact-workspace");
  assert.equal(await artifacts.locator("article").isVisible(),false);
  await artifacts.locator('textarea').fill("| Ruang | Jumlah |\n| --- | --- |\n| A | 7 |");
  await artifacts.getByRole("button",{name:"Baca artefak"}).click();
  await artifacts.getByText("7",{exact:true}).first().waitFor();
  assert.equal(qualityReads,0);
  // Account Intelligence uses the verified server session, not reference grants.
  await page.evaluate(()=>{window.location.hash="#/pengaturan/profile";});
  await page.locator("#verified-account-workspace").waitFor();
  assert.equal(await page.locator("#verified-account-role").innerText(),"ADMIN");
  assert.equal(await page.locator("#verified-account-unit").innerText(),"Belum ditetapkan");
  assert.equal(await page.locator("#workspace-data-unavailable").count(),0);
  assert.equal(await page.locator("#verified-account-workspace").innerText().then(t=>t.includes(fixtureToken)),false);
  await page.evaluate(()=>{window.location.hash="#/pengaturan/security";});
  await page.locator('#workspace-route[data-workspace-section="security"] #verified-account-workspace').waitFor();
  await page.locator("#verified-account-refresh").click();
  await page.waitForFunction(()=>document.querySelector("#verified-account-workspace [role=status]")?.textContent==="Sesi diperbarui.");
  assert.equal(sessionReadbacks,2);
  await page.evaluate(()=>{window.location.hash="#/dashboard";});
  // Mobile navigation is deliberately hidden at this viewport; assert the actual dashboard.
  await page.locator("#actionable-dashboard").waitFor({state:"visible"});
  assert.equal(await page.locator("#native-session").count(),0);
  assert.equal(await page.locator("#workspace-nav").isVisible(),false);
  assert.match(await page.locator("#header-account").innerText(),/ADMIN/);
  // Hosted Quality reader: explicit read only, no local fixture or stale success.
  await page.evaluate(()=>{window.location.hash="#/indikator-mutu/monitoring";});
  await page.locator("#hosted-quality-reader").waitFor();
  assert.equal(qualityReads,0);
  await page.locator("#hosted-quality-unit").fill("30");
  await page.locator("#hosted-quality-year").fill("2027");
  await page.locator("#hosted-quality-load").click();
  await page.locator("#hosted-quality-ready").waitFor();
  assert.match(await page.locator("#hosted-quality-ready").innerText(),/QA-TEST/);
  assert.match(await page.locator("#hosted-quality-ready").innerText(),/Belum ada status laporan/);
  assert.equal(await page.locator("#hosted-quality-ready").innerText().then(t=>t.includes(fixtureToken)),false);
  assert.equal(await page.locator("#quality-aggregate").count(),0);
  assert.equal(await page.locator("#hosted-quality-counts tbody tr").count(),1);
  assert.equal(await page.locator("#hosted-quality-counts tbody tr td").last().innerText(),"0");
  await page.locator("#hosted-quality-month").selectOption("2");
  assert.equal(await page.locator("#hosted-quality-counts tbody tr").count(),0);
  assert.match(await page.locator("#hosted-quality-ready").innerText(),/Belum ada rekaman pada pilihan bulan/);
  await page.locator("#hosted-quality-month").selectOption("0");
  assert.equal(await page.locator("#hosted-quality-counts tbody tr").count(),1);
  assert.equal(qualityReads,1,"filter must not fetch again");
  qualityMode="next";
  await page.locator("#hosted-quality-next").click();
  await page.locator("#hosted-quality-ready").waitFor();
  assert.match(await page.locator("#hosted-quality-ready").innerText(),/QA-NEXT/);
  assert.equal(await page.locator("#hosted-quality-next").count(),0);
  qualityMode="valid";
  await page.locator("#hosted-quality-load").click();
  await page.locator("#hosted-quality-next").waitFor();
  qualityMode="replay";
  await page.locator("#hosted-quality-next").click();
  await page.locator("#hosted-quality-error").waitFor();
  assert.match(await page.locator("#hosted-quality-error").innerText(),/cakupan/);
  assert.equal(await page.locator("#hosted-quality-ready").count(),0);
  qualityMode="wrong-scope";
  await page.locator("#hosted-quality-load").click();
  await page.locator("#hosted-quality-error").waitFor();
  assert.match(await page.locator("#hosted-quality-error").innerText(),/cakupan/);
  assert.equal(await page.locator("#hosted-quality-ready").count(),0);
  qualityMode="denied";
  await page.locator("#hosted-quality-load").click();
  await page.locator("#hosted-quality-error").waitFor();
  assert.match(await page.locator("#hosted-quality-error").innerText(),/tidak diizinkan/);
  assert.equal(await page.locator("#hosted-quality-ready").count(),0);
  assert.equal(qualityReads,6);
  await page.evaluate(()=>{window.location.hash="#/indikator-mutu/profil-indikator";});
  await page.locator("#hosted-profile-read-only").waitFor();
  assert.equal(qualityReads,6);
  assert.equal(await page.locator("#hosted-quality-month").count(),0);
  qualityMode="valid";
  await page.locator("#hosted-quality-unit").fill("30");
  await page.locator("#hosted-quality-year").fill("2027");
  await page.locator("#hosted-quality-load").click();
  await page.locator("#hosted-quality-ready").waitFor();
  assert.match(await page.locator("#hosted-quality-ready").innerText(),/QA-TEST/);
  assert.equal(await page.locator("#hosted-quality-counts,#hosted-quality-reports").count(),0);
  assert.equal(qualityReads,7);
  if(!cloudflare){
    const catalog=page.locator("#quality-catalog");
    const reads=catalogReads;
    assert.equal(await catalog.locator(".catalog-table > table > tbody > tr").count(),10);
    assert.equal(await catalog.locator(".qc-indicator").count(),10);
    await catalog.getByRole("button",{name:"Berikutnya",exact:true}).click();
    assert.equal(await catalog.locator(".qc-indicator").count(),2);
    await catalog.getByRole("combobox",{name:"Unit",exact:true}).selectOption("Unit B");
    assert.equal(await catalog.locator(".qc-indicator").count(),6);
    await catalog.locator("input[type=search]").fill("no-such-indicator");
    await catalog.locator(".catalog-table tbody .table-message").waitFor();
    assert.equal(await catalog.locator(".catalog-table thead th").count(),5);
    await catalog.locator("input[type=search]").fill("qc-11");
    await catalog.locator(".qc-indicator summary").click();
    assert.equal(await catalog.locator(".qc-indicator input").count(),0);
    assert.match(await catalog.locator(".qc-indicator").innerText(),/Pengukuran harian/);
    await catalog.locator("input[type=search]").fill("High Alert");
    assert.equal(await catalog.locator(".qc-indicator input,.qc-high-alert").count(),0);
    assert.equal(catalogReads,reads);
    assert.doesNotMatch(await catalog.textContent(),/pembilang|penyebut/i);
    if(await catalog.locator(".qc-indicator:not([open])").count())await catalog.locator(".qc-indicator summary").click();
    const openLog=catalog.getByRole("link",{name:"Buka logbook unit"});
    assert.equal(await openLog.getAttribute("href"),"#/indikator-mutu/form-logbook/5.3");
    await openLog.click();
    await page.locator("#unit-logbook .focused-indicator").waitFor();
    assert.match(await page.locator("#unit-logbook .focused-indicator").innerText(),/5[.]3 · Pelabelan High Alert/);
    assert.equal(await page.locator("#unit-logbook select").first().inputValue(),"Unit B");
    await page.goto(base.href+"#/indikator-mutu/profil-indikator");
    await catalog.locator(".qc-indicator").first().waitFor();
    reportsEnabled=false;
    await page.evaluate(()=>{window.location.hash="#/indikator-mutu";});
    await catalog.locator(".qc-indicator").first().waitFor();
    assert.equal(await page.locator("#hosted-quality-reader").count(),0);
    await page.evaluate(()=>{window.location.hash="#/indikator-mutu/form-logbook";});
    await catalog.locator(".qc-mapping").waitFor();
    assert.match(await catalog.innerText(),/Waktu/);
    const unit=page.locator("#unit-logbook");
    await unit.locator("h3").filter({hasText:/^Per episode pasien$/}).waitFor();
    assert.equal(await unit.locator(".record-table thead th").first().evaluate(el=>getComputedStyle(el).overflowWrap),"normal");
    assert.deepEqual(await unit.locator(".record-table thead th").allInnerTexts(),["No.","Nama Pasien","No. Rekam Medis","Diagnosa IGD","Dokter Umum","Waktu Masuk","Indikator terisi","Status","Tindakan"]);
    assert.equal(await unit.locator('li[data-kind="datetime-local"]').count(),2);
    await unit.locator("select").selectOption("Unit B");
    await unit.locator("h3").filter({hasText:/^Angka harian$/}).waitFor();
    assert.equal(await unit.locator("li[data-kind=select]").textContent(),"Alur layanan");
    assert.doesNotMatch(await unit.innerText(),/Nama Pasien/);
    assert.equal(await unit.locator("input,textarea").count(),0,"read-only catalog must never collect clinical data");
    await page.evaluate(()=>{window.location.hash="#/indikator-mutu/spm";});
    await catalog.getByText("Ketepatan",{exact:true}).click();
    const spm=catalog.locator(".spm-logbook");
    assert.doesNotMatch(await catalog.textContent(),/pembilang|penyebut/i);
    assert.equal(await spm.locator("input").count(),0);
    const result=spm.getByLabel("Hasil pengamatan");
    const add=spm.getByRole("button",{name:"Tambah catatan"});
    assert.ok(await add.isDisabled());
    for(const value of ["1","1","0","1","1"]){
      await result.selectOption(value);
      await add.click();
      assert.equal(await result.inputValue(),"");
    }
    assert.match(await spm.locator("output").innerText(),/5 catatan · 0,8 .*Target tercapai/);
    assert.equal(await spm.locator("table tbody tr").count(),5);
    await spm.getByLabel("Bulan pengamatan").selectOption("2");
    assert.match(await spm.locator("output").innerText(),/Belum ada catatan/);
    await spm.getByLabel("Bulan pengamatan").selectOption("1");
    await spm.getByRole("button",{name:"Hapus catatan 1",exact:true}).click();
    assert.match(await spm.locator("output").innerText(),/4 catatan · 0,75 .*Target belum tercapai/);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  }
  if(!cloudflare){
    const form="#/indikator-mutu/form-logbook";
    const book=page.locator("#unit-logbook");
    for(const scope of ["all","single","denied"]){
      catalogScope=scope;
      await page.goto(base.href+form);
      if(scope==="denied"){
        await page.locator("#quality-catalog [role=alert]").waitFor();
        assert.equal(await book.count(),0);
      } else {
        await book.locator("select").waitFor();
        if(scope==="all"){
          assert.equal(await book.locator("option").count(),38);
          for(const [i,count] of fieldCounts.entries()){
            const name="Unit "+(i+1);
            await book.locator("select").selectOption({label:name});
            assert.equal(await book.locator("h3").textContent(),methods[grain(i+1)],name);
            assert.equal(await book.locator(".record-table thead th").count(),headerCounts[i],name);
            assert.equal(await book.locator(".unit-indicators tbody tr").count(),1,name);
            assert.equal(await book.locator(".record-table tbody td[colspan]").count(),1,name);
            assert.equal(await book.locator("[data-kind]").count(),count,name);
            assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,name);
          }
        }else{
          assert.deepEqual(await book.locator("option").allTextContents(),["Unit 6"]);
        }
      }
      await page.goto(base.href+"#/dashboard");
      await page.locator("#dashboard-title").waitFor();
      assert.equal(await book.count(),0);
    }
    if(draftPort){
      catalogScope="drafts";
      await page.goto(base.href+form);
      const unit=book.locator(":scope > label select");
      const drafts=book.locator(".episode-drafts");
      for(const room of [4,6,7,12,14,18,19,20,21,22,23,24,26,27,31,32,34,35,36]){
        await unit.selectOption({label:"Unit "+room});
        await drafts.getByText("Buka draf episode").click();
        await drafts.getByText("Tambah episode pasien").click();
        assert.ok(await unit.isDisabled());
        const name=drafts.getByLabel("Nama Pasien");
        if(room===6){
          await name.fill(" ");
          await name.press("Control+s");
          await drafts.getByText("Isi kolom Nama Pasien.").waitFor();
          assert.equal(await name.getAttribute("aria-invalid"),"true");
        }
        await name.fill("SYNTHETIC "+room);
        assert.equal(await name.getAttribute("aria-invalid"),null);
        await drafts.getByLabel(room===36?"No. RM":"No. Rekam Medis").fill("000001");
        await drafts.locator("input[type=date][required],input[type=datetime-local][required]").fill(room===6?"2026-02-03T14:25":"2026-02-03");
        if(room===6){
          const transfer=drafts.getByLabel("Waktu Transfer");
          await transfer.fill("2026-02-03T14:24");
          await drafts.getByText("Simpan draf",{exact:true}).click();
          await drafts.getByText("Waktu Transfer tidak boleh sebelum Waktu Masuk.").waitFor();
          assert.equal(await transfer.getAttribute("aria-invalid"),"true");
          await transfer.fill("2026-02-03T14:25");
        }
        if(room===4)await drafts.getByLabel("Jenis Tindakan").selectOption("Cyto");
        if(room===22 || room===23){
          await drafts.getByLabel("Hasil pengamatan stok").selectOption("event");
          await drafts.getByText("Simpan draf",{exact:true}).click();
          await drafts.getByText("Isi nama obat yang tidak tersedia.").waitFor();
          await drafts.getByLabel("Nama obat yang tidak tersedia").fill("Synthetic item");
        }
        if(room===26 || room===34){
          const diagnosis=drafts.getByLabel(room===26?"Diagnosa Tegak":"Diagnosa");
          const conditional=drafts.locator("select").nth(1);
          assert.ok(await conditional.isHidden());
          await diagnosis.fill(room===26?"Stroke":"Kanker payudara");
          await conditional.waitFor({state:"visible"});
          await conditional.selectOption({label:"Tinjau"});
          await diagnosis.fill("Synthetic");
          await conditional.waitFor({state:"hidden"});
          await diagnosis.fill(room===26?"Stroke":"Kanker payudara");
          await conditional.waitFor({state:"visible"});
          assert.equal(await conditional.inputValue(),"");
          await diagnosis.fill("Synthetic");
        }
        await drafts.getByLabel(room+".1 · Synthetic 1").selectOption({label:"Sesuai"});
        assert.equal(await drafts.getByText(/pembilang|penyebut/i).count(),0);
        assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
        const save=drafts.getByText("Simpan draf",{exact:true});
        if(room===6){
          await save.click();
          await drafts.getByText(/Periksa koneksi/).waitFor();
          assert.equal(await name.inputValue(),"SYNTHETIC 6");
        }
        await save.click();
        await drafts.getByText(/Draf tersimpan/).waitFor();
        const back=drafts.getByText("Kembali ke daftar");
        await back.click();
        // Unit 36 lists the care manager and record number, keeping the patient name inside the editor.
        const savedRow1=drafts.locator(".record-table tbody tr").filter({hasText:room===36?"000001":"SYNTHETIC "+room});
        await savedRow1.getByRole("button",{name:"Buka versi 1"}).waitFor();
        if(room===36)assert.doesNotMatch(await savedRow1.innerText(),/SYNTHETIC 36/);
        await savedRow1.getByRole("button",{name:"Buka versi 1"}).click();
        assert.equal(await name.inputValue(),"SYNTHETIC "+room);
        if(room===26 || room===34)assert.equal(await drafts.locator("select").nth(1).inputValue(),"");
        assert.equal(await drafts.getByLabel(room+".1 · Synthetic 1").inputValue(),"0");
        if(room===4)assert.equal(await drafts.getByLabel("Jenis Tindakan").inputValue(),"Cyto");
        if(room===22||room===23)assert.equal(await drafts.getByLabel("Nama obat yang tidak tersedia").inputValue(),"Synthetic item");
        await name.fill("EDITED "+room);
        await name.press("Control+s");
        await drafts.getByText(/Draf tersimpan/).waitFor();
        await back.click();
        // Unit 36 lists the care manager and record number, keeping the patient name inside the editor.
        const savedRow2=drafts.locator(".record-table tbody tr").filter({hasText:room===36?"000001":"EDITED "+room});
        await savedRow2.getByRole("button",{name:"Buka versi 2"}).waitFor();
        if(room===36)assert.doesNotMatch(await savedRow2.innerText(),/EDITED 36/);
        await savedRow2.getByRole("button",{name:"Buka versi 2"}).click();
        assert.equal(await name.inputValue(),"EDITED "+room);
        await back.click();
        await drafts.getByText(/versi 2/).waitFor();
        console.log("episode-draft",room,"pass");
      }
      await unit.selectOption({label:"Unit 5"});
      assert.equal(await drafts.count(),0);
      await page.goto(base.href+"#/dashboard");
      await page.locator("#dashboard-title").waitFor();
    }
    catalogScope="two";
  }
  // Verify the production-shaped artifact, not the local-origin laboratory.
  // Explicit snapshot of the navigation leaf registry, plus FMEA overview,
  // NARA and Insights. A deliberately mocked session is not live UAT.
  const routes=[
    ["#/pasien/statistik/icd","icd","Register Pasien"],
    ["#/pasien/statistik/los","los","Register Pasien"],
    ["#/register-pasien","directory","Register Pasien"],
    ["#/pasien/statistik/ringkasan","patterns","Register Pasien"],
    ["#/pasien/statistik/readmisi","readmisi","Register Pasien"],
    ["#/pasien/statistik/visite","visite","Register Pasien"],
    ["#/pasien/statistik/pemulangan","pemulangan","Register Pasien"],
    ["#/pasien/statistik/case-mix","case-mix","Register Pasien"],
    ["#/indikator-mutu","quality-overview","Indikator Mutu"],
    ["#/indikator-mutu/monitoring","quality-reporting","Indikator Mutu"],
    ["#/indikator-mutu/hasil-capaian","result-unit","Indikator Mutu"],
    ["#/indikator-mutu/spm","spm","Indikator Mutu"],
    ["#/indikator-mutu/monitoring/kinerja-pic","pic-performance","Indikator Mutu"],
    ["#/indikator-mutu/hasil-capaian/kategori-indikator","result-category","Indikator Mutu"],
    ["#/indikator-mutu/spo","sop","Indikator Mutu"],
    ["#/indikator-mutu/profil-indikator","profile-indicators","Indikator Mutu"],
    ["#/indikator-mutu/rekonsiliasi","quality-reconciliation","Indikator Mutu"],
    ["#/indikator-mutu/form-logbook","audit-indicators","Indikator Mutu"],
    ["#/peningkatan-kinerja-klinis/clinical-pathway","audit-pathway","Peningkatan Kinerja Klinis"],
    ["#/peningkatan-kinerja-klinis/clinical-pathway/hasil-capaian","pathway-analysis","Peningkatan Kinerja Klinis"],
    ["#/peningkatan-kinerja-klinis/clinical-pathway/manual","pathway-manual","Peningkatan Kinerja Klinis"],
    ["#/peningkatan-kinerja-klinis/audit-klinis","audit-clinical","Peningkatan Kinerja Klinis"],
    ["#/peningkatan-kinerja-klinis/audit-kematian","audit-death","Peningkatan Kinerja Klinis"],
    ["#/peningkatan-kinerja-klinis/audit-klinis-dan-kematian/hasil-capaian","result-clinical-death","Peningkatan Kinerja Klinis"],
    ["#/peningkatan-kinerja-klinis/realcost","realcost","Peningkatan Kinerja Klinis"],
    ["#/keselamatan-pasien","overview","Keselamatan Pasien"],
    ["#/keselamatan-pasien/incidents","incidents","Keselamatan Pasien"],
    ["#/keselamatan-pasien/investigation","investigation","Keselamatan Pasien"],
    ["#/keselamatan-pasien/fmea-reactive","fmea-reactive","Keselamatan Pasien"],
    ["#/keselamatan-pasien/survey","survey","Keselamatan Pasien"],
    ["#/keselamatan-pasien/responses","responses","Keselamatan Pasien"],
    ["#/manajemen-risiko","overview","Manajemen Risiko"],
    ["#/manajemen-risiko/register","register","Manajemen Risiko"],
    ["#/manajemen-risiko/fmea","fmea","Manajemen Risiko"],
    ["#/manajemen-risiko/mitigation","mitigation","Manajemen Risiko"],
    ["#/manajemen-risiko/connections","connections","Manajemen Risiko"],
    ["#/manajemen-risiko/profile","profile","Manajemen Risiko"],
    ["#/manajemen-risiko/evaluation","evaluation","Manajemen Risiko"],
    ["#/sumber-daya-manusia/directory","directory","Sumber Daya Manusia"],
    ["#/sumber-daya-manusia/team","team","Sumber Daya Manusia"],
    ["#/sumber-daya-manusia/oppe-fppe","oppe-fppe","Sumber Daya Manusia"],
    ["#/sumber-daya-manusia/fppe","fppe","Sumber Daya Manusia"],
    ["#/sumber-daya-manusia/training","training","Sumber Daya Manusia"],
    ["#/sumber-daya-manusia/student-orientation","student-orientation","Sumber Daya Manusia"],
    ["#/program","programs","Program & RTL"],
    ["#/sekretariat/program-kerja/area-prioritas","priorities","Program & RTL"],
    ["#/sekretariat/program-kerja/timeline","timeline","Program & RTL"],
    ["#/indikator-mutu/usulan-indikator","proposals","Program & RTL"],
    ["#/program/recommendations","recommendations","Program & RTL"],
    ["#/sekretariat","register","Sekretariat"],
    ["#/sekretariat/undangan","invitations","Sekretariat"],
    ["#/pengaturan/appearance","appearance","Pengaturan"],
    ["#/pengaturan/profile","profile","Pengaturan"],
    ["#/pengaturan/security","security","Pengaturan"],
    ["#/pengaturan/users","users","Pengaturan"],
    ["#/pengaturan/units","units","Pengaturan"],
    ["#/pengaturan/system","system","Pengaturan"],
    ["#/pengaturan/permissions","permissions","Pengaturan"],
    ["#/pengaturan/mydata","mydata","Pengaturan"],
    ["#/pengaturan/audit-log","audit","Pengaturan"],
    ["#/pengaturan/legal","legal","Pengaturan"],
    ["#/manajemen-risiko/fmea-overview","fmea-overview","Manajemen Risiko"],
    ["#/nara-ai","","NARA AI"],
    ["#/analitik-rumah-sakit","","Analitik Rumah Sakit"]
  ];
  assert.equal(routes.length,64);
  assert.equal(new Set(routes.map(([hash])=>hash)).size,64);
  const coverage=[];
  for(const viewport of [320,390,768,1024,1366,1440,1920].map(width=>({width,height:844}))){
    await page.setViewportSize(viewport);
    for(const [hash,section,module] of routes){
      await page.evaluate(hash=>{window.location.hash=hash;},hash);
      const workspace=page.locator('#workspace-route[data-workspace-section="'+section+'"][data-workspace-module="'+module+'"]');
      await workspace.waitFor({state:"visible"});
      if(await workspace.locator("#quality-catalog").count()){
        await workspace.locator('#quality-catalog .catalog-table,#quality-catalog table[aria-label="Daftar unit"]').first().waitFor();
        if(section==="units")assert.equal(await workspace.locator("#quality-catalog tbody tr").count(),2);
      }
      const tables=workspace.locator(".staff-table > table.portal-table:visible");
      await tables.first().waitFor();
      const layout=await tables.evaluateAll(nodes=>nodes.map(table=>{
        const region=table.parentElement;
        const headers=[...table.tHead.rows[0].cells];
        const body=table.tBodies[0];
        const overflow=region.scrollWidth>region.clientWidth;
        if(overflow)region.scrollLeft=region.scrollWidth;
        const reachable=!overflow||region.scrollLeft>0;
        region.scrollLeft=0;
        return {columns:headers.length,rows:body.rows.length,overflow,reachable,
          visible:headers.every(h=>h.textContent.trim()&&h.offsetWidth&&h.offsetHeight)&&body.offsetHeight>0};
      }));
      for(const table of layout){
        assert.ok(table.columns>=2&&table.rows>0&&table.visible&&table.reachable,hash+" "+JSON.stringify(table));
      }
      assert.ok(await workspace.locator(".workspace-heading h1").innerText(),hash+" missing page heading");
      assert.ok(await workspace.getAttribute("data-workspace-pattern"),hash+" missing presentation classification");
      assert.equal(await page.locator("#preview").count(),0,hash+" mounted local laboratory");
      assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,hash+" horizontal page overflow at "+viewport.width);
  await assertLegacyControls(page);
      assert.equal(await workspace.locator(".pattern-chip").count(),0,hash);
      await assertInternal(page);
      if(hash.startsWith("#/indikator-mutu")) {
        assert.doesNotMatch(await workspace.textContent(),/pembilang|penyebut/i);
        assert.equal(await workspace.getByLabel(/pembilang|penyebut/i).count(),0);
      }
      if((previouslyCovered.has(section) && (section!=="register" || hash==="#/manajemen-risiko/register")) || hash==="#/manajemen-risiko"){
        assert.ok(await workspace.locator("#quality-catalog,#hosted-quality-reader,#workspace-data-unavailable,#workbook-inspector").count()>0,hash);
        loadedSections.add(hash==="#/manajemen-risiko"?"risk-overview":section);
      }
      const fallback=workspace.locator("#workspace-data-unavailable");
      const unavailable=await fallback.count()>0;
      if(unavailable){
        assert.equal(await fallback.locator("input:not([disabled]),textarea:not([disabled]),button:not([disabled])").count(),0,hash+" enabled mutation in unavailable workspace");
        assert.doesNotMatch(await fallback.innerText(),/\bSIM-CP-0[12]\b/i,hash+" fixture record");
      }
      coverage.push({hash,section,module,layout,width:viewport.width,status:unavailable?"hosted-unavailable":"rendered",result:"pass"});
    }
  }
  assert.deepEqual([...loadedSections].sort(),[...previouslyCovered,"risk-overview"].sort());
  assert.equal(coverage.length,448);
  console.log("PRODUCTION_ROUTE_COVERAGE="+JSON.stringify(coverage));

  // A crafted bookmark must never be relayed to another application.
  await page.goto(base.href+"#/indikator-mutu/form-logbook/extra-test-segment");
  await page.locator('#workspace-route[data-workspace-section="audit-indicators"]').waitFor();
  await assertInternal(page);
  const workbook=page.locator("#workbook-inspector");
  await workbook.locator("#worksheet-open").click();
  await workbook.locator('input[type=file]').setInputFiles({name:"bad.xlsx",mimeType:"application/octet-stream",buffer:Buffer.from("bad")});
  await workbook.getByRole("alert").filter({hasText:"Workbook ditolak"}).waitFor();
  await workbook.getByRole("button",{name:"Bersihkan"}).click();
  assert.equal(await workbook.locator('input[type=file]').inputValue(),"");
  await page.keyboard.press("Escape");
  await page.evaluate(()=>{window.location.hash="#/pengaturan/security";});
  if (supabase) {
    const refresh=page.locator("#verified-account-refresh");
    await refresh.waitFor();
    const before=sessionReadbacks;
    const logins=supabaseLogins;
    const activeHash=new URL(page.url()).hash;
    await page.waitForFunction(async()=>!!(await navigator.serviceWorker.getRegistration())?.active);
    for (const width of [1366,390,1024,320]) {
      await page.setViewportSize({width,height:850});
      await refresh.waitFor();
      assert.equal(new URL(page.url()).hash,activeHash);
    }
    assert.equal(sessionReadbacks,before);
    for (const width of [1366,390]) {
      await page.setViewportSize({width,height:850});
      await page.reload();
      await refresh.waitFor();
      assert.equal(new URL(page.url()).hash,activeHash);
      assert.equal(await page.locator("#native-session").count(),0);
      assert.equal(await page.evaluate(t=>JSON.stringify([sessionStorage,localStorage,document.cookie,location.href]).includes(t),fixtureToken),false);
    }
    assert.equal(sessionReadbacks,before+2);
    readFailure=503;
    await page.reload();
    await refresh.waitFor();
    assert.equal(sessionReadbacks,before+4);
    assert.equal(sessionRevocations,0);
    assert.equal(supabaseLogins,logins);
    const other=await context.newPage();
    await other.goto(page.url());
    await other.locator('aureka-managed-auth input[name="email"]').waitFor();
    assert.equal(await other.locator("#verified-account-workspace").count(),0);
    await other.close();
    readFailure=503;
    await refresh.click();
    await page.getByText(/Pemeriksaan tertunda/).waitFor();
    await refresh.waitFor();
    readFailure=0;
    console.log("AUREKA_SESSION_SWITCH=4 viewport changes, 3 reloads, isolated tab and transient failure passed");
  }
  await page.locator("#verified-account-workspace").getByRole("button",{name:"Keluar dari AUREKA"}).click();
  await page.locator("#native-session").getByText("Anda telah keluar.").waitFor();
  assert.equal(sessionRevocations,1);
  await page.evaluate(()=>{window.location.hash="#/dashboard";});
  await page.locator("#native-session").waitFor();
  assert.equal(await page.locator("#actionable-dashboard").count(),0);
  if(supabase){
    const enter=async(panel)=>{
      await panel.locator('input[name="email"]').fill("synthetic@example.invalid");
      await panel.locator('input[name="password"]').fill("fixture-only-password");
      await panel.locator('button[type="submit"]').click();
    };
    const panel=page.locator("#native-session aureka-managed-auth");
    await page.reload();
    await panel.locator('input[name="email"]').waitFor();
    assert.equal(await page.locator("#actionable-dashboard").count(),0);
    fixtureLifetime=60;
    await enter(panel);
    await page.locator("#dashboard-period").waitFor();
    await page.evaluate(()=>{location.hash="#/pengaturan/security";});
    await page.locator("#verified-account-refresh").waitFor();
    const continueSession=page.getByRole("button",{name:"Lanjutkan sesi"});
    await continueSession.click();
    const renewal=page.locator("dialog.session-renewal");
    await renewal.waitFor();
    assert.equal(await renewal.getAttribute("aria-modal"),"true");
    await page.keyboard.press("Escape");
    await renewal.waitFor({state:"detached"});
    assert.ok(await continueSession.evaluate(el=>el===document.activeElement));
    await continueSession.click();
    fixtureLifetime=240;
    fixtureToken="b".repeat(64);
    const revoked=()=>page.waitForResponse(response=>response.url()===api+"/api/v1/managed/logout" && response.request().method()==="POST");
    const previousRetired=revoked();
    await enter(page.locator("dialog.session-renewal aureka-managed-auth"));
    await previousRetired;
    await page.locator(".session-warning").waitFor({state:"detached"});
    assert.equal(new URL(page.url()).hash,"#/pengaturan/security");
    await page.locator("#verified-account-refresh").waitFor();
    await page.waitForFunction(async()=>!!(await navigator.serviceWorker.getRegistration())?.active);
    readFailure=401;
    const denial=revoked();
    await page.reload();
    await panel.locator('input[name="email"]').waitFor();
    assert.equal(await page.locator("#verified-account-workspace").count(),0);
    await denial;
    assert.equal(sessionRevocations,3);
    readFailure=0;
    fixtureLifetime=7;
    await enter(panel);
    await page.locator("#dashboard-period").waitFor();
    await page.locator("#native-session").getByText("Sesi berakhir. Silakan masuk kembali.").waitFor();
    console.log("AUREKA_SESSION_ROTATION=manual logout, same-account renewal, server denial and expiry passed");
  }
  assert.deepEqual(errors,[]);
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

async function assertInternal(page){
  assert.equal(await page.locator('.official-register, a[href*="AUREKA-Hospital-Quality-Intelligence" i]').count(),0);
  assert.doesNotMatch(await page.locator("body").innerText(),/AUREKA lama/i);
}
