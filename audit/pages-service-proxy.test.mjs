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
