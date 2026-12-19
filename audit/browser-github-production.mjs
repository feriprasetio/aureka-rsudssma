// Test exact production artifact without calling real Google, Neon or clinical data.
import {chromium} from "playwright";
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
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
    AUREKA_API: {fetch: async forwarded => {
      assert.notEqual(request.method, "OPTIONS");
      assert.equal(forwarded.url, backendOrigin + new URL(request.url).pathname);
      assert.equal(forwarded.headers.get("Cookie"), null);
      assert.equal(forwarded.headers.get("Authorization"), request.headers.get("Authorization"));
      assert.equal(await forwarded.text(), body?.toString() ?? "");
      const forwardedOrigin = gateway || request.method === "POST" ? backendOrigin : null;
      assert.equal(forwarded.headers.get("Origin"), forwardedOrigin);
      return new Response(fixture.body, {status:fixture.status, headers:{"Content-Type":fixture.contentType}});
    }}
  });
  assert.ok(response.headers.get("Cache-Control")?.split(",").some(directive => directive.trim() === "no-store"));
  return route.fulfill({status:response.status, headers:Object.fromEntries(response.headers), body:await response.text()});
}
const fixtureSession={user_id:"00000000-0000-4000-8000-000000000001",role_code:"ADMIN",primary_room_id:null,must_change_password:false};
const fixtureToken="a".repeat(64);
let sessionReadbacks=0;
let sessionRevocations=0;
let supabaseLogins=0;
const supabase=process.env.AUREKA_AUTH_PROVIDER==="supabase";
let qualityMode="valid";
let qualityReads=0;
let catalogReads=0;
let reportsEnabled=true;
const sheets=new Map();
const loadedSections=new Set();
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".webp":"image/webp",".glb":"model/gltf-binary",".webmanifest":"application/manifest+json"};
const browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
try {
  const context=await browser.newContext({serviceWorkers:"block",viewport:{width:390,height:844}});
  await context.route("**/*",async route=>{
    const url=new URL(route.request().url());
    if(!cloudflare && url.origin===api && url.pathname==="/api/v1/quality/catalog"){
      const request=route.request();
      if(request.method()==="OPTIONS")return fulfillApi(route,{status:204});
      assert.equal(request.method(),"POST");
      assert.equal(request.headers().authorization,"Bearer "+fixtureToken);
      assert.equal(request.postData(),null);
      catalogReads++;
      const rooms=[{name:"Unit A"},{name:"Unit B"}];
      const profiles=Array.from({length:12},(_,i)=>({code:"QC-"+i,title:"Indikator "+i,room:rooms[i%2].name,
        version:1,profile_year:2026,indicator_type:i%2?"IMP":"INM",target_operator:">=",target_value:85,target_text:"≥ 85%"}));
      Object.assign(profiles[9],{code:"5.3",measurement_grain:"daily_metric",title:"Pelabelan High Alert"});
      const spm=[{code:"S-1",title:"Ketepatan",profile_year:2026,group_name:"Layanan",source_mode:"standalone",
        calculation_config:{method:"ratio",result_unit:"proporsi",multiplier:1},target_value:0.8,target_operator:"≥",target_text:"0.8"}];
      return route.fulfill({status:200,headers:{"access-control-allow-origin":base.origin,"cache-control":"no-store"},
        json:{rooms,profiles,spm,mappings:[{profile_year:2026,room:"Unit A",source_header:"Waktu",target_label:"Jam",occurrence:1}],reports_enabled:reportsEnabled}});
    }
    if(!cloudflare && url.origin===api && url.pathname==="/api/v1/worksheets"){
      const request=route.request();
      if(request.method()==="OPTIONS")return fulfillApi(route,{status:204});
      assert.equal(request.method(),"POST");
      assert.equal(request.headers().authorization,"Bearer "+fixtureToken);
      const cors={"access-control-allow-origin":base.origin,"cache-control":"no-store"};
      const {action,month,section,revision,rows}=request.postDataJSON();
      assert.match(month,/^20\d\d-\d\d$/);
      const key=section+"/"+month;
      const old=sheets.get(key)??{revision:0,rows:[]};
      if(action==="save"){
        if(old.revision!==revision)return route.fulfill({status:409,headers:cors,json:{error:"revision_conflict"}});
        assert.ok(rows.every(row=>row.every(Number.isSafeInteger)));
        sheets.set(key,{revision:revision+1,rows});
      }else {assert.equal(action,"load");loadedSections.add(section);}
      return route.fulfill({status:200,headers:cors,json:{section,month,...(sheets.get(key)??old)}});
    }
    if(url.origin===api && url.pathname==="/api/v1/managed/supabase-login") {
      const cors={"access-control-allow-origin":base.origin,"access-control-allow-methods":"POST","access-control-allow-headers":"content-type","cache-control":"no-store"};
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204,headers:cors});
      const request=route.request();
      assert.equal(request.method(),"POST");
      assert.equal(request.headers().authorization,undefined);
      assert.deepEqual(request.postDataJSON(),{email:"synthetic@example.invalid",password:"fixture-only-password"});
      supabaseLogins++;
      return fulfillApi(route,{status:200,headers:cors,contentType:"application/json",body:JSON.stringify({access_token:fixtureToken,expires_in:240,session:fixtureSession})});
    }
    if(url.origin===api && url.pathname==="/api/v1/managed/active") {
      const cors={"access-control-allow-origin":base.origin,"access-control-allow-methods":"GET","access-control-allow-headers":"authorization","cache-control":"no-store"};
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204,headers:cors});
      if(route.request().method()!=="GET" || route.request().headers().authorization!=="Bearer "+fixtureToken)
        return fulfillApi(route,{status:401,headers:cors,contentType:"application/json",body:'{"error":"unauthorized"}'});
      sessionReadbacks++;
      return fulfillApi(route,{status:200,headers:cors,contentType:"application/json",body:JSON.stringify(fixtureSession)});
    }
    if(url.origin===api && url.pathname==="/api/v1/managed/logout"){
      if(route.request().method()==="OPTIONS") return fulfillApi(route,{status:204});
      assert.equal(route.request().method(),"POST");
      assert.equal(route.request().headers().authorization,"Bearer "+fixtureToken);
      await fulfillApi(route,{status:200,contentType:"application/json",body:'{"signed_out":true}'});
      sessionRevocations++;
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
    await page.evaluate(application=>window.dispatchEvent(new CustomEvent("aureka-managed-session",{detail:JSON.stringify(application)})),{access_token:fixtureToken,expires_in:240,session:fixtureSession});
  }
  await page.waitForURL(url=>url.hash==="#/dashboard");
  assert.equal(sessionReadbacks,1);
  if(supabase)assert.equal(supabaseLogins,1);
  assert.equal(await page.locator(".tool-directory nav a").count(),8);
  assert.equal(await page.locator(".pattern-chip,#dashboard-source-status").count(),0);
  for(const size of [{width:320,height:568},{width:736,height:360},{width:769,height:650},{width:1280,height:720}]) {
    await page.setViewportSize(size);
    // Leptos updates the detail state on the next resize event.
    await page.locator(".detail-toggle[aria-expanded="+(size.width>=1180)+"]").waitFor();
    const account=page.locator(".account-menu summary");
    const menu=page.locator("#mobile-menu-toggle");
    if(size.width<=768){
      await menu.click();
      await page.locator("#workspace-nav.mobile-menu-open").waitFor();
    }
    for(const [trigger,popup] of [[".account-menu summary",".account-menu-panel"],[".import-center summary",".import-center nav"],["#header-appearance-trigger",".workspace-header-preferences"],[".header-search-trigger","#workspace-search-panel"]]){
      await page.locator(trigger).click();
      const rect=await page.locator(popup).boundingBox();
      assert.ok(rect && rect.x>=-1 && rect.y>=0 && rect.x+rect.width<=size.width+1 && rect.y+rect.height<=size.height+1,JSON.stringify({size,popup,rect}));
      assert.equal(await page.locator(".workspace-topbar details[open], .header-search-trigger[aria-expanded=true]").count(),1,popup);
      assert.equal(await menu.getAttribute("aria-expanded"),"false");
    }
    await page.keyboard.press("Escape");
    await account.click();
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".account-menu-panel").isVisible(),false);
    assert.equal(await account.evaluate(el=>el===document.activeElement),true);
  }
  await page.setViewportSize({width:390,height:844});
  const detail=page.locator("#context-panel");
  const toggle=page.locator(".detail-toggle");
  await detail.waitFor({state:"hidden"});
  assert.equal(await toggle.getAttribute("aria-expanded"),"false");
  assert.equal(await detail.isVisible(),false);
  await page.getByRole("searchbox",{name:"Cari prioritas"}).fill("Risiko");
  assert.equal(await page.locator(".priority-item").count(),1);
  await page.locator(".priority-item").click();
  await detail.getByRole("heading",{name:"Risiko terbuka sangat tinggi"}).waitFor();
  await detail.getByRole("button",{name:"Tutup detail"}).click();
  assert.equal(await toggle.getAttribute("aria-expanded"),"false");
  await page.getByRole("searchbox",{name:"Cari prioritas"}).fill("");
  // Exercise the same authenticated build at the project subpath, with only
  // synthetic inputs. Neither the calculator nor the guides need a network call.
  await page.locator('.import-center summary').click();
  assert.equal(await page.locator('.import-center nav a').count(),9);
  await page.keyboard.press("Escape");
  assert.equal(await page.locator('.import-center nav').isVisible(),false);
  await page.locator('.import-center summary').click();
  await page.locator('.import-center a[href="#/indikator-mutu/form-logbook"]').click();
  await page.locator('#csv-preflight[open]').waitFor();
  await page.locator('#workbook-inspector input[accept*="xlsx"]').waitFor();
  await page.goto(base.href+"#/manajemen-risiko/fmea");
  const localSheet=page.locator(".local-sheet");
  for(const [i,n] of ["4","1","1"].entries())await localSheet.locator("input[type=number]").nth(i).fill(n);
  await localSheet.getByRole("button",{name:"Tambah dan hitung"}).click();
  await localSheet.getByText("RPN 4 · Prioritas Tinggi",{exact:true}).waitFor();
  await localSheet.getByRole("button",{name:"Detail baris 1"}).click();
  await detail.getByText("RPN 4 · Prioritas Tinggi",{exact:true}).waitFor();
  await detail.getByRole("button",{name:"Tutup detail"}).click();
  if(!cloudflare){
    const save=localSheet.locator("#sheet-save");
    const sync=localSheet.locator("#sheet-sync");
    const month=await localSheet.locator('input[type=month]').inputValue();
    await page.keyboard.press("Control+s");
    await sync.filter({hasText:"versi 1"}).waitFor();
    const period=localSheet.locator('input[type=month]');
    await period.fill(month==="2024-01"?"2024-02":"2024-01");
    assert.equal(await localSheet.locator(".sheet-table").isVisible(),false);
    assert.equal(await save.isDisabled(),true);
    await period.fill(month);
    assert.equal(await localSheet.locator(".sheet-table").isVisible(),true);
    assert.deepEqual(sheets.get("fmea/"+month),{revision:1,rows:[[4,1,1]]});
    await page.goto(base.href+"#/dashboard");
    await page.locator("#actionable-dashboard").waitFor();
    await page.goto(base.href+"#/manajemen-risiko/fmea");
    await sync.filter({hasText:"Data dimuat"}).waitFor();
    await localSheet.getByRole("button",{name:"Edit",exact:true}).click();
    const first=localSheet.locator('input[type=number]').first();
    assert.equal(await first.inputValue(),"4");
    await first.fill("3");
    await localSheet.getByRole("button",{name:"Perbarui baris"}).click();
    await save.click();
    await sync.filter({hasText:"versi 2"}).waitFor();
    assert.deepEqual(sheets.get("fmea/"+month),{revision:2,rows:[[3,1,1]]});
    sheets.get("fmea/"+month).revision=3;
    await localSheet.getByRole("button",{name:"Edit",exact:true}).click();
    await first.fill("2");
    await localSheet.getByRole("button",{name:"Perbarui baris"}).click();
    await save.click();
    await sync.filter({hasText:"Versi berubah"}).waitFor();
    assert.deepEqual(sheets.get("fmea/"+month).rows,[[3,1,1]]);
    assert.equal(await save.isDisabled(),true);
    const warning=page.waitForEvent("dialog");
    const navigate=page.locator('[data-mobile-destination="#/dashboard"]').click();
    await (await warning).dismiss();
    await navigate;
    assert.equal(new URL(page.url()).hash,"#/manajemen-risiko/fmea");
  }
  await localSheet.locator("#sheet-csv summary").click();
  await localSheet.getByRole("button",{name:"Kosongkan"}).click();
  const csvFile=localSheet.locator('input[type=file]');
  await csvFile.setInputFiles({name:"fmea.csv",mimeType:"text/csv",buffer:Buffer.from("keparahan;kejadian;deteksi\n4;1;1")});
  await localSheet.getByText("RPN 4 · Prioritas Tinggi",{exact:true}).waitFor();
  await csvFile.setInputFiles({name:"invalid.csv",mimeType:"text/csv",buffer:Buffer.from("bad")});
  await localSheet.getByRole("status").filter({hasText:"Berkas ditolak"}).waitFor();
  assert.equal(await localSheet.locator(".sheet-table tbody tr").count(),1);
  const saved=await localSheet.locator('[download="aureka-masukan.csv"]').getAttribute('href');
  assert.ok(decodeURIComponent(saved).endsWith("keparahan;kejadian;deteksi\r\n4;1;1"));
  await localSheet.locator('textarea').fill("keparahan;kejadian;deteksi\n1;2;9");
  assert.equal(await localSheet.locator(".sheet-table").count(),0);
  await localSheet.getByRole('button',{name:'Hitung lembar kerja'}).click();
  assert.match(await localSheet.getByRole('status').innerText(),/Baris 2/);
  await page.goto(base.href+"#/nara-ai");
  const guide=page.getByRole("searchbox",{name:"Cari panduan NARA"});
  await page.locator(".nara-avatar").evaluate(image=>image.decode());
  assert.equal(await detail.locator(".row-result").count(),0);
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
    assert.equal(await catalog.locator(".qc-indicator").count(),10);
    await catalog.getByRole("button",{name:"Berikutnya",exact:true}).click();
    assert.equal(await catalog.locator(".qc-indicator").count(),2);
    await catalog.getByRole("combobox",{name:"Unit",exact:true}).selectOption("Unit B");
    assert.equal(await catalog.locator(".qc-indicator").count(),6);
    await catalog.locator("input[type=search]").fill("qc-11");
    await catalog.locator(".qc-indicator summary").click();
    await catalog.getByLabel("Capaian",{exact:true}).fill("84");
    assert.match(await catalog.locator(".qc-indicator output").innerText(),/belum tercapai/);
    await catalog.locator("input[type=search]").fill("High Alert");
    const item=catalog.locator(".qc-indicator");
    if(!await item.evaluate(el=>el.open)) await item.locator("summary").click();
    const simulation=catalog.getByRole("region",{name:"Simulasi High Alert"});
    const fields=simulation.locator("input");
    for(const [i,value] of ["1","2","0","8"].entries()) await fields.nth(i).fill(value);
    assert.match(await simulation.locator("output").innerText(),/9 dari 10 .*90,00%/);
    await fields.nth(3).fill("0");
    assert.match(await simulation.locator("output").innerText(),/Rawat Inap/);
    assert.equal(catalogReads,reads);
    reportsEnabled=false;
    await page.evaluate(()=>{window.location.hash="#/indikator-mutu";});
    await catalog.locator(".qc-indicator").first().waitFor();
    assert.equal(await page.locator("#hosted-quality-reader").count(),0);
    await page.evaluate(()=>{window.location.hash="#/indikator-mutu/form-logbook";});
    await catalog.locator(".qc-mapping").waitFor();
    assert.match(await catalog.innerText(),/Waktu/);
    await page.evaluate(()=>{window.location.hash="#/indikator-mutu/spm";});
    await catalog.getByText("Ketepatan",{exact:true}).click();
    await catalog.getByLabel("Pembilang",{exact:true}).fill("4");
    await catalog.getByLabel("Penyebut",{exact:true}).fill("5");
    assert.match(await catalog.locator("output").innerText(),/0,8 .*Target tercapai/);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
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
  for(const viewport of [{width:390,height:844},{width:1366,height:768}]){
    await page.setViewportSize(viewport);
    for(const [hash,section,module] of routes){
      await page.evaluate(hash=>{window.location.hash=hash;},hash);
      const workspace=page.locator('#workspace-route[data-workspace-section="'+section+'"][data-workspace-module="'+module+'"]');
      await workspace.waitFor({state:"visible"});
      assert.ok(await workspace.locator(".workspace-heading h1").innerText(),hash+" missing page heading");
      assert.ok(await workspace.getAttribute("data-workspace-pattern"),hash+" missing presentation classification");
      assert.equal(await page.locator("#preview").count(),0,hash+" mounted local laboratory");
      assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,hash+" horizontal page overflow at "+viewport.width);
      if(!cloudflare && await workspace.locator(".local-sheet").count()){
        await workspace.locator("#sheet-sync").filter({hasText:/Data dimuat|Belum ada data/}).waitFor();
        assert.equal(await workspace.locator(".empty-register").count(),0);
      }
      assert.equal(await workspace.locator(".pattern-chip").count(),0,hash);
      assert.equal(await workspace.locator("#context-panel").count(),1,hash);
      assert.equal(await detail.isVisible(),viewport.width>=1180,hash);
      if(viewport.width>=1180){
        const canvas=await workspace.locator(".frame-canvas").boundingBox();
        const aside=await detail.boundingBox();
        assert.ok(canvas && aside && canvas.x+canvas.width<=aside.x,hash+" detail overlaps content");
      }
      const fallback=workspace.locator("#workspace-data-unavailable");
      const unavailable=await fallback.count()>0;
      if(unavailable){
        assert.equal(await fallback.locator("input:not([disabled]),textarea:not([disabled]),button:not([disabled])").count(),0,hash+" enabled mutation in unavailable workspace");
        assert.doesNotMatch(await fallback.innerText(),/\bSIM-CP-0[12]\b/i,hash+" fixture record");
      }
      coverage.push({hash,section,module,width:viewport.width,status:unavailable?"hosted-unavailable":"rendered",result:"pass"});
    }
  }
  if(!cloudflare)assert.deepEqual([...loadedSections].sort(),[
    "patterns","visite","pemulangan","readmisi","quality-overview","result-unit","quality-reporting","audit-indicators",
    "register","risk-overview","fmea","fmea-overview","fmea-reactive","incidents","investigation","spm","audit-pathway",
    "pathway-analysis","pathway-manual","oppe-fppe","realcost"
  ].sort());
  assert.equal(coverage.length,128);
  console.log("PRODUCTION_ROUTE_COVERAGE="+JSON.stringify(coverage));

  // Manual SPM proportion is isolated from official data and uses pooled denominators.
  await page.evaluate(()=>{window.location.hash="#/indikator-mutu/spm";});
  const spm=page.locator("#spm-advisory");
  await spm.waitFor();
  await page.locator("#workspace-data-unavailable").waitFor();
  assert.match(await spm.locator("#spm-advisory-result").innerText(),/Belum dapat dihitung/);
  assert.equal(await spm.locator("input").count(),24);
  await spm.locator("#spm-n-1").fill("1");
  await spm.locator("#spm-d-1").fill("1");
  await spm.locator("#spm-n-2").fill("0");
  await spm.locator("#spm-d-2").fill("9");
  await page.waitForFunction(()=>document.querySelector("#spm-advisory-result")?.textContent.includes("10.00%"));
  assert.equal(await spm.locator("#spm-month-2").innerText(),"0.00%");
  assert.equal(await spm.locator("#spm-month-3").innerText(),"Belum dapat dihitung");
  await spm.locator("#spm-n-2").fill("10");
  await page.waitForFunction(()=>document.querySelector("#spm-advisory-result")?.textContent.includes("Perbaiki"));
  await spm.getByRole("button",{name:"Reset simulasi",exact:true}).click();
  await page.waitForFunction(()=>document.querySelector("#spm-advisory-result")?.textContent.includes("Belum dapat dihitung"));
  assert.equal(await spm.locator("#spm-n-1").inputValue(),"");

  // CP simulation keeps the three source-defined measurement grains separate.
  await page.evaluate(()=>{window.location.hash="#/peningkatan-kinerja-klinis/clinical-pathway/hasil-capaian";});
  const cp=page.locator("#cp-advisory");
  await cp.waitFor();
  await page.locator("#workspace-data-unavailable").waitFor();
  for(const [key,expected] of [["ppa","80.00%"],["component","72.73%"],["episode","80.00%"]]){
    const group=cp.locator('[data-cp-measure="'+key+'"]');
    const result=group.locator(".cp-advisory-result");
    assert.match(await result.innerText(),/Lengkapi/);
    for(const [i,value] of ["8","2","1","1"].entries()){
      await group.locator("input").nth(i).fill(value);
    }
    await page.waitForFunction(({key,expected})=>document.querySelector('[data-cp-measure="'+key+'"] .cp-advisory-result')?.textContent.includes(expected),{key,expected});
    await group.locator("input").nth(0).fill("1001");
    assert.match(await result.innerText(),/Masukan tidak valid/);
    await group.getByRole("button",{name:"Reset simulasi",exact:true}).click();
    assert.match(await result.innerText(),/Lengkapi/);
  }

  // Hosted advisory tools must remain separate from the unavailable register.
  await page.evaluate(()=>{window.location.hash="#/manajemen-risiko/register";});
  const advisory=page.locator("#risk-advisory");
  await advisory.waitFor();
  await page.locator("#workspace-data-unavailable").waitFor();
  const riskResult=advisory.locator("#risk-advisory-result");
  assert.match(await riskResult.innerText(),/Lengkapi skor inheren/);
  await advisory.locator("select").nth(0).selectOption("3");
  await advisory.locator("select").nth(1).selectOption("3");
  await page.waitForFunction(()=>document.querySelector("#risk-advisory-result")?.textContent.includes("Inheren: 13"));
  assert.match(await riskResult.innerText(),/Residual: Belum dinilai/);
  await advisory.locator("select").nth(2).selectOption("1");
  assert.match(await riskResult.innerText(),/Lengkapi skor inheren/);
  await advisory.locator("select").nth(3).selectOption("1");
  await page.waitForFunction(()=>document.querySelector("#risk-advisory-result")?.textContent.includes("Residual: 1"));
  await advisory.getByRole("button",{name:"Reset penilaian",exact:true}).click();
  assert.match(await riskResult.innerText(),/Lengkapi skor inheren/);

  for(const hash of ["#/manajemen-risiko/fmea","#/keselamatan-pasien/fmea-reactive"]){
    await page.evaluate(hash=>{window.location.hash=hash;},hash);
    await page.locator('#workspace-route[data-workspace-section="'+(hash.endsWith("fmea-reactive")?"fmea-reactive":"fmea")+'"] #risk-advisory').waitFor();
    assert.match(await riskResult.innerText(),/Lengkapi ketiga faktor/);
    await advisory.locator("select").nth(0).selectOption("4");
    await advisory.locator("select").nth(1).selectOption("1");
    await advisory.locator("select").nth(2).selectOption("1");
    await page.waitForFunction(()=>document.querySelector("#risk-advisory-result")?.textContent.includes("RPN 4 · Prioritas Tinggi"));
    assert.equal(await advisory.locator("input,textarea").count(),0);
    await advisory.getByRole("button",{name:"Reset penilaian",exact:true}).click();
    assert.match(await riskResult.innerText(),/Lengkapi ketiga faktor/);
  }

  await page.evaluate(()=>{window.location.hash="#/pengaturan/security";});
  await page.locator("#verified-account-workspace").getByRole("button",{name:"Keluar dari AUREKA"}).click();
  await page.locator("#native-session").getByText("Anda telah keluar.").waitFor();
  assert.equal(sessionRevocations,1);
  await page.evaluate(()=>{window.location.hash="#/dashboard";});
  await page.locator("#native-session").waitFor();
  assert.equal(await page.locator("#actionable-dashboard").count(),0);
  assert.deepEqual(errors,[]);
}finally{await browser.close();}
