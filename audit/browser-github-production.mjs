// Test exact production artifact without calling real Google, Neon or clinical data.
import {chromium} from "playwright";
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import path from "node:path";
const root=path.resolve(process.argv[2]||"apps/web/dist");
const base=new URL("https://feriprasetio.github.io/aureka-rsudssma/");
const api="https://aureka-github-auth.feri-prasetio.workers.dev";
const fixtureSession={user_id:"00000000-0000-4000-8000-000000000001",role_code:"ADMIN",primary_room_id:null,must_change_password:false};
const fixtureToken="a".repeat(64);
let sessionReadbacks=0;
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".glb":"model/gltf-binary",".webmanifest":"application/manifest+json"};
const browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
try {
  const context=await browser.newContext({serviceWorkers:"block",viewport:{width:390,height:844}});
  await context.route("**/*",async route=>{
    const url=new URL(route.request().url());
    if(url.origin===api && url.pathname==="/api/v1/managed/active") {
      const cors={"access-control-allow-origin":base.origin,"access-control-allow-methods":"GET","access-control-allow-headers":"authorization","cache-control":"no-store"};
      if(route.request().method()==="OPTIONS") return route.fulfill({status:204,headers:cors});
      if(route.request().method()!=="GET" || route.request().headers().authorization!=="Bearer "+fixtureToken)
        return route.fulfill({status:401,headers:cors,contentType:"application/json",body:'{"error":"unauthorized"}'});
      sessionReadbacks++;
      return route.fulfill({status:200,headers:cors,contentType:"application/json",body:JSON.stringify(fixtureSession)});
    }
    if(url.origin!==base.origin||!url.pathname.startsWith(base.pathname)) return route.abort();
    const rel=decodeURIComponent(url.pathname.slice(base.pathname.length))||"index.html";
    const file=path.resolve(root,rel);
    if(!file.startsWith(root+path.sep)||!mime[path.extname(file)]) return route.abort();
    try{return await route.fulfill({status:200,contentType:mime[path.extname(file)],body:await readFile(file)});}
    catch{return route.abort();}
  });
  const page=await context.newPage();
  await page.goto(base.href+"#/dashboard");
  await page.locator("#native-session").waitFor();
  await page.getByRole("button",{name:"Login with Google",exact:true}).waitFor();
  assert.equal(await page.locator("#workspace-nav,#actionable-dashboard,#native-password,#login-visual-review,#staff-portal-unavailable").count(),0);
  assert.equal(await page.locator('a[href*="login-review.html"]').count(),0);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await page.goto(base.href);
  await page.locator("#public-landing").waitFor();
  await page.locator("#header-account a.entry-primary").click();
  await page.getByRole("button",{name:"Login with Google",exact:true}).waitFor();
  // Inject only a synthetic exchange response; the real Rust listener must
  // independently read it back from the mock gateway before opening dashboard.
  await page.evaluate(application=>window.dispatchEvent(new CustomEvent("aureka-managed-session",{detail:JSON.stringify(application)})),{access_token:fixtureToken,expires_in:240,session:fixtureSession});
  await page.waitForURL(url=>url.hash==="#/dashboard");
  assert.equal(sessionReadbacks,1);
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
}finally{await browser.close();}
