import test from "node:test";
import assert from "node:assert/strict";
import gateway from "../crates/github-auth-gateway/index.mjs";
const origin="https://feriprasetio.github.io";
const host="https://aureka-github-auth.feri-prasetio.workers.dev";
const route="/api/v1/managed/session";
const req=(path=route,method="POST",extra={})=>new Request(host+path,{method,headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1",...extra}});
test("exact CORS preflight only",async()=>{
  const r=await gateway.fetch(req(route,"OPTIONS",{"Access-Control-Request-Method":"POST","Access-Control-Request-Headers":"authorization"}),{});
  assert.equal(r.status,204);assert.equal(r.headers.get("Access-Control-Allow-Origin"),origin);
  assert.equal(r.headers.get("Access-Control-Allow-Credentials"),null);
  assert.equal((await gateway.fetch(req(route,"OPTIONS",{"Access-Control-Request-Method":"DELETE"}),{})).status,403);
});
test("reject unrelated origin, route, query, cookie, and malformed token",async()=>{
  for(const r of [req(route,"POST",{Origin:"https://evil.invalid"}),req("/api/v1/patients"),req(route+"?x=1"),req(route,"POST",{Cookie:"s=1"})]) assert.equal((await gateway.fetch(r,{})).status,403);
  assert.equal((await gateway.fetch(req(),{})).status,401);
});
test("forward only authorized shape, preserve backend denial, strip cookies",async()=>{
  let calls=0;
  const env={AUREKA_API:{fetch:async r=>{calls++;assert.equal(r.headers.get("Origin"),"https://aureka-rsudssma.pages.dev");assert.equal(r.headers.get("Authorization"),"Bearer aaa.bbb.ccc");assert.equal(r.headers.get("CF-Connecting-IP"),"192.0.2.1");assert.equal(r.url,"https://aureka-rsudssma.pages.dev"+route);return new Response('{"error":"unauthorized"}',{status:401,headers:{"Set-Cookie":"never=forward"}});}}};
  const r=await gateway.fetch(req(route,"POST",{Authorization:"Bearer aaa.bbb.ccc"}),env);
  assert.equal(calls,1);assert.equal(r.status,401);assert.equal(r.headers.get("Set-Cookie"),null);assert.equal(r.headers.get("Access-Control-Allow-Origin"),origin);
});
test("active and logout require a bounded opaque application token",async()=>{
  const env={AUREKA_API:{fetch:async r=>new Response("{}",{status:200})}};
  for(const [path,method] of [["/api/v1/managed/active","GET"],["/api/v1/managed/logout","POST"]]){
    assert.equal((await gateway.fetch(req(path,method,{Authorization:"Bearer "+"a".repeat(64)}),env)).status,200);
    assert.equal((await gateway.fetch(req(path,method,{Authorization:"Bearer aaa.bbb.ccc"}),env)).status,401);
  }
});
test("accept an empty POST body stream as Cloudflare Workers deliver it, reject real bodies",async()=>{
  let calls=0;
  const env={AUREKA_API:{fetch:async()=>{calls++;return new Response('{"error":"unauthorized"}',{status:401});}}};
  const empty=new Request(host+route,{method:"POST",body:"",headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer aaa.bbb.ccc","Content-Length":"0"}});
  assert.notEqual(empty.body,null);
  const r=await gateway.fetch(empty,env);
  assert.equal(r.status,401);assert.equal(calls,1);
  for(const body of ["{}","x"]){
    const withBody=new Request(host+route,{method:"POST",body,headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer aaa.bbb.ccc"}});
    assert.equal((await gateway.fetch(withBody,env)).status,403);
  }
  const lying=new Request(host+route,{method:"POST",body:"abc",headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer aaa.bbb.ccc","Content-Length":"0"}});
  assert.equal((await gateway.fetch(lying,env)).status,403);
  assert.equal(calls,1);
});

const qualityRoute="/api/v1/quality/read-bundle";
const qualityBody='{"room_id":30,"year":2027,"limit":20,"after":null}';
const qualityRequest=(body=qualityBody,extra={})=>new Request(host+qualityRoute,{
  method:"POST",body,headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer "+"a".repeat(64),"Content-Type":"application/json",...extra}
});
test("quality transport is disabled by default and auth remains independent",async()=>{
  let calls=0;
  const env={AUREKA_API:{fetch:async()=>{calls++;return new Response("{}");}}};
  assert.equal((await gateway.fetch(qualityRequest(),env)).status,403);
  assert.equal(calls,0);
  assert.equal((await gateway.fetch(req(route,"POST",{Authorization:"Bearer aaa.bbb.ccc"}),env)).status,200);
});
test("enabled quality transport preserves bounded JSON and backend denial",async()=>{
  let calls=0;
  const env={AUREKA_QUALITY_GATEWAY_ENABLED:"1",AUREKA_API:{fetch:async r=>{
    calls++;
    assert.equal(r.url,"https://aureka-rsudssma.pages.dev"+qualityRoute);
    assert.equal(r.headers.get("Content-Type"),"application/json");
    assert.equal(r.headers.get("Authorization"),"Bearer "+"a".repeat(64));
    assert.equal(await r.text(),qualityBody);
    return new Response('{"error":"forbidden"}',{status:403,headers:{"Set-Cookie":"never=forward"}});
  }}};
  const response=await gateway.fetch(qualityRequest(),env);
  assert.equal(response.status,403);
  assert.equal(response.headers.get("Set-Cookie"),null);
  assert.match(response.headers.get("Cache-Control"),/no-store/);
  assert.equal(calls,1);
  const preflight=await gateway.fetch(req(qualityRoute,"OPTIONS",{"Access-Control-Request-Method":"POST","Access-Control-Request-Headers":"authorization,content-type"}),env);
  assert.equal(preflight.status,204);
});
test("quality transport denies oversized, encoded or malformed transport and JWT",async()=>{
  let calls=0;
  const env={AUREKA_QUALITY_GATEWAY_ENABLED:"1",AUREKA_API:{fetch:async()=>{calls++;return new Response("{}");}}};
  for(const request of [qualityRequest("x".repeat(2049)),qualityRequest("",{}),qualityRequest(qualityBody,{"Content-Type":"text/plain"}),qualityRequest(qualityBody,{"Content-Encoding":"gzip"}),qualityRequest(qualityBody,{"Content-Length":"1"})]){
    assert.equal((await gateway.fetch(request,env)).status,400);
  }
  assert.equal((await gateway.fetch(qualityRequest(qualityBody,{Authorization:"Bearer aaa.bbb.ccc"}),env)).status,401);
  assert.equal((await gateway.fetch(qualityRequest(qualityBody,{Cookie:"s=1"}),env)).status,403);
  assert.equal(calls,0);
});
