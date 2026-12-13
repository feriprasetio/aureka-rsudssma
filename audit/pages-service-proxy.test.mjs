import assert from "node:assert/strict";
import test from "node:test";
import proxy from "../apps/web/pages-service-proxy.mjs";
const origin="https://aureka-rsudssma.pages.dev";
test("preserves method, path, query, body and authorization through service binding; forces no-store",async()=>{
  const env={AUREKA_API:{fetch:async req=>{
    assert.equal(req.url,origin+"/api/v1/example?limit=1");
    assert.equal(req.method,"POST");
    assert.equal(req.redirect,"manual");
    assert.equal(req.headers.get("Authorization"),"Bearer synthetic");
    assert.equal(await req.text(),"fixture");
    return new Response("ok",{status:201,headers:{"Cache-Control":"public","Content-Type":"text/plain"}});
  }}};
  const result=await proxy.fetch(new Request(origin+"/api/v1/example?limit=1",{method:"POST",headers:{Authorization:"Bearer synthetic",Origin:origin},body:"fixture"}),env);
  assert.equal(result.status,201);assert.equal(await result.text(),"ok");
  assert.equal(result.headers.get("Cache-Control"),"no-store");
});
test("health routes forward; static assets stay on assets binding",async()=>{
  const env={AUREKA_API:{fetch:async r=>new Response(new URL(r.url).pathname)},ASSETS:{fetch:async()=>new Response("asset")}};
  for(const path of ["/api","/api/","/healthz","/readyz"]){
    assert.equal(await (await proxy.fetch(new Request(origin+path),env)).text(),path);
  }
  assert.equal(await (await proxy.fetch(new Request(origin+"/style-abc.css"),env)).text(),"asset");
});
test("missing binding, exceptions, redirect, preview and cross-origin fail closed",async()=>{
  const forbidden={AUREKA_API:{fetch:async()=>{assert.fail("must not call");}}};
  for(const [req,env,status] of [
    [new Request(origin+"/api/v1/example"),{},503],
    [new Request(origin+"/api/v1/example"),{AUREKA_API:{fetch:async()=>{throw Error("private");}}},503],
    [new Request(origin+"/api/v1/example"),{AUREKA_API:{fetch:async()=>Response.redirect("https://example.invalid")}},503],
    [new Request("https://preview.aureka-rsudssma.pages.dev/api/v1/example"),forbidden,403],
    [new Request(origin+"/api/v1/example",{headers:{Origin:"https://example.invalid"}}),forbidden,403]
  ]){
    const result=await proxy.fetch(req,env);assert.equal(result.status,status);assert.equal(result.headers.get("Cache-Control"),"no-store");
    assert.ok(!(await result.text()).includes("private"));
  }
});

// All legacy Edge Function slugs observed in the source migration ledger.
const legacyPaths = [
  "/functions/v1/aureka-username-auth",
  "/functions/v1/aureka-admin-reset-unit-password",
  "/functions/v1/aureka-spo-analyze",
  "/functions/v1/aureka-secretariat-parse",
  "/functions/v1/aureka-provision-unit-accounts",
  "/functions/v1/aureka-document-ingest",
  "/functions/v1/aureka-inm-calculate",
  "/functions/v1/aureka-spm-source",
  "/functions/v1/aureka-public-dashboard",
  "/functions/v1/nara-ai",
  "/functions/v1/aureka-tanya"
];
test("all eleven source edge function paths reach Rust Worker, not static assets",async()=>{
  const seen=[];
  const env={AUREKA_API:{fetch:async req=>{
    seen.push(new URL(req.url).pathname);
    assert.equal(req.method,"POST");
    assert.equal(req.headers.get("Authorization"),"Bearer synthetic");
    assert.deepEqual(await req.json(),{fixture:true});
    return Response.json({error:"unavailable"},{status:503});
  }},ASSETS:{fetch:async()=>assert.fail("API must not fall through to SPA")}};
  for(const path of legacyPaths){
    const res=await proxy.fetch(new Request(origin+path,{method:"POST",headers:{Origin:origin,Authorization:"Bearer synthetic","Content-Type":"application/json"},body:JSON.stringify({fixture:true})}),env);
    assert.equal(res.status,503);
    assert.deepEqual(await res.json(),{error:"unavailable"});
    assert.equal(res.headers.get("Cache-Control"),"no-store");
  }
  assert.deepEqual(seen,legacyPaths);
});
test("legacy namespace preserves Worker status, denies cross-origin and never returns SPA",async()=>{
  const path="/functions/v1/aureka-spo-analyze";
  const env={AUREKA_API:{fetch:async()=>Response.json({error:"ENDPOINT_RETIRED_ZERO_FILE"},{status:410})},ASSETS:{fetch:async()=>assert.fail("no static fallback")}};
  const retired=await proxy.fetch(new Request(origin+path,{method:"POST"}),env);
  assert.equal(retired.status,410);
  assert.deepEqual(await retired.json(),{error:"ENDPOINT_RETIRED_ZERO_FILE"});
  const unknown=await proxy.fetch(new Request(origin+"/functions/v1/not-a-route"),{AUREKA_API:{fetch:async()=>Response.json({error:"not_found"},{status:404})},ASSETS:env.ASSETS});
  assert.equal(unknown.status,404);
  for(const target of ["/functions/v1",path]){
    assert.equal((await proxy.fetch(new Request(origin+target),{})).status,503);
    assert.equal((await proxy.fetch(new Request(origin+target,{headers:{Origin:"https://example.invalid"}}),env)).status,403);
  }
  const asset=await proxy.fetch(new Request(origin+"/functions/v10/example"),{ASSETS:{fetch:async()=>new Response("asset")}});
  assert.equal(await asset.text(),"asset");
});

test("native session requests stay on production service binding; denied previews never see credentials", async () => {
  const calls=[];
  const env={AUREKA_API:{fetch:async req=>{
    calls.push([req.method,new URL(req.url).pathname,req.headers.get("Authorization")]);
    if(new URL(req.url).pathname.endsWith("/login")) {
      assert.deepEqual(await req.json(),{username:"synthetic",password:"fixture-only"});
      return Response.json({error:"unavailable"},{status:503});
    }
    return Response.json({error:"unauthorized"},{status:401});
  }},ASSETS:{fetch:async()=>assert.fail("native session must not reach static assets")}};
  const credentials={method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({username:"synthetic",password:"fixture-only"})};
  assert.equal((await proxy.fetch(new Request(origin+"/api/v1/native/login",credentials),env)).status,503);
  assert.equal((await proxy.fetch(new Request(origin+"/api/v1/native/session",{headers:{Authorization:"Bearer synthetic"}}),env)).status,401);
  assert.equal((await proxy.fetch(new Request("https://preview.aureka-rsudssma.pages.dev/api/v1/native/login",credentials),env)).status,403);
  assert.deepEqual(calls,[["POST","/api/v1/native/login",null],["GET","/api/v1/native/session","Bearer synthetic"]]);
});

const publicPortal = {AUREKA_FIREBASE_PUBLIC_PORTAL_ENABLED:"1"};
test("public Firebase entry forwards only exact reviewed same-origin portal routes", async()=>{
  const calls=[];
  const env={...publicPortal,AUREKA_API:{fetch:async req=>{
    const p=new URL(req.url).pathname;
    calls.push([p,req.method]);
    if(p==="/staff-login") return new Response("<h1>AUREKA</h1>",{headers:{"Content-Type":"text/html","X-Aureka-Staff-Portal":"1"}});
    if(p==="/staff-workspace") return new Response(null,{status:303,headers:{Location:"/staff-login"}});
    if(p==="/api/v1/firebase/password") {
      assert.deepEqual(await req.json(),{email:"synthetic@example.invalid",password:"fixture-only"});
      return Response.json({admin_workspace:true},{headers:{"Set-Cookie":"__Host-aureka-staff=fixture; Secure; HttpOnly; SameSite=Strict; Path=/"}});
    }
    return Response.json({error:"unauthorized"},{status:401});
  }},ASSETS:{fetch:async()=>assert.fail("no SPA fallback for portal")}};
  assert.match(await (await proxy.fetch(new Request(origin+"/staff-login"),env)).text(),/AUREKA/);
  const denied=await proxy.fetch(new Request(origin+"/staff-workspace"),env);
  assert.equal(denied.status,303);assert.equal(denied.headers.get("Location"),"/staff-login");
  const request=()=>new Request(origin+"/api/v1/firebase/password",{method:"POST",headers:{Origin:origin,"Content-Type":"application/json"},body:JSON.stringify({email:"synthetic@example.invalid",password:"fixture-only"})});
  const login=await proxy.fetch(request(),env);
  assert.equal(login.status,200);assert.match(login.headers.get("Set-Cookie"),/HttpOnly/);
  assert.equal(login.headers.get("Cache-Control"),"no-store");
  for(const path of ["/api/v1/native/login","/functions/v1/aureka-admin-reset-unit-password","/api/v1/firebase/unknown","/staff-login?x=1","/staff-login/extra","/readyz"])
    assert.equal((await proxy.fetch(new Request(origin+path),env)).status,404);
  assert.equal((await proxy.fetch(new Request(origin+"/api/v1/firebase/password",{method:"POST",body:"fixture"}),env)).status,403);
  assert.equal((await proxy.fetch(new Request(origin+"/api/v1/firebase/password"),env)).status,405);
  assert.equal((await proxy.fetch(new Request("https://preview.aureka-rsudssma.pages.dev/staff-login"),env)).status,403);
  assert.equal((await proxy.fetch(request(),{})).status,503);
  assert.deepEqual(calls,[["/staff-login","GET"],["/staff-workspace","GET"],["/api/v1/firebase/password","POST"]]);
});
test("placeholder Worker and unsafe redirects never become the login page",async()=>{
  for(const response of [
    ()=>new Response("Hello World"),
    ()=>new Response("<h1>Untrusted HTML</h1>",{headers:{"Content-Type":"text/html"}}),
    ()=>Response.redirect("https://example.invalid"),
    ()=>new Response(null,{status:303,headers:{Location:"https://example.invalid"}})
  ]){
    const res=await proxy.fetch(new Request(origin+"/staff-login"),{...publicPortal,AUREKA_API:{fetch:async()=>response()}});
    assert.equal(res.status,503);assert.match(await res.text(),/Layanan masuk belum tersedia/);
  }
  const disabled=await proxy.fetch(new Request(origin+"/staff-login"),{AUREKA_API:{fetch:async()=>assert.fail("flag off")}});
  assert.equal(disabled.status,503);
});
