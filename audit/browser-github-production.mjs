// Test exact production artifact without calling real Google, Neon or clinical data.
import {chromium} from "playwright";
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import path from "node:path";
const root=path.resolve(process.argv[2]||"apps/web/dist");
const base=new URL("https://feriprasetio.github.io/aureka-rsudssma/");
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".glb":"model/gltf-binary",".webmanifest":"application/manifest+json"};
const browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
try {
  const context=await browser.newContext({serviceWorkers:"block",viewport:{width:390,height:844}});
  await context.route("**/*",async route=>{
    const url=new URL(route.request().url());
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
}finally{await browser.close();}
