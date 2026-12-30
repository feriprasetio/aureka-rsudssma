import test from "node:test";
import assert from "node:assert/strict";
import { webcrypto } from "node:crypto";
if (!globalThis.crypto) globalThis.crypto = webcrypto;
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
  const env={AUREKA_API:{fetch:async r=>Response.json({})}};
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

test("registration and rooms are closed by default",async()=>{
 let calls=0;
 const env={AUREKA_API:{fetch:async()=>{calls++;return Response.json({});}}};
 for(const request of [req("/api/v1/managed/rooms","GET"),req("/api/v1/managed/registration","POST",{Authorization:"Bearer aaa.bbb.ccc"})]){
   assert.equal((await gateway.fetch(request,env)).status,403);
 }
 assert.equal(calls,0);
});

test("active room directory is public but cannot forward credentials",async()=>{
 const env={AUREKA_MANAGED_REGISTRATION_ENABLED:"1",AUREKA_API:{fetch:async r=>{assert.equal(r.headers.get("Authorization"),null);return Response.json({rooms:[]});}}};
 assert.equal((await gateway.fetch(req("/api/v1/managed/rooms","GET"),env)).status,200);
 assert.equal((await gateway.fetch(req("/api/v1/managed/rooms","GET",{Authorization:"Bearer aaa.bbb.ccc"}),env)).status,401);
});
test("registration forwards only a bounded JSON request with a provider JWT",async()=>{
 const path="/api/v1/managed/registration";const body=JSON.stringify({username:"pic.unit",room_id:"1"});
 const env={AUREKA_MANAGED_REGISTRATION_ENABLED:"1",AUREKA_API:{fetch:async r=>{assert.equal(await r.text(),body);assert.equal(r.headers.get("Authorization"),"Bearer aaa.bbb.ccc");return Response.json({submitted:true});}}};
 const make=(b,auth)=>new Request(host+path,{method:"POST",body:b,headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1","Content-Type":"application/json",Authorization:auth}});
 assert.equal((await gateway.fetch(make(body,"Bearer aaa.bbb.ccc"),env)).status,200);
 assert.equal((await gateway.fetch(make(body,"Bearer "+"a".repeat(64)),env)).status,401);
 assert.equal((await gateway.fetch(make("x".repeat(1025),"Bearer aaa.bbb.ccc"),env)).status,403);
});

test("username proof route is bounded and cannot expose caller cookies or bearer credentials",async()=>{
 const path="/api/v1/managed/username-login";const body=JSON.stringify({username:"pic.unit",password:"test-password"});let calls=0;
 const env={AUREKA_API:{fetch:async r=>{calls++;assert.equal(r.headers.get("Authorization"),null);assert.equal(r.headers.get("Cookie"),null);assert.equal(await r.text(),body);return new Response('{"error":"unauthorized"}',{status:401});}}};
 const make=(b,headers={})=>new Request(host+path,{method:"POST",body:b,headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1","Content-Type":"application/json",...headers}});
 assert.equal((await gateway.fetch(make(body),env)).status,401);assert.equal(calls,1);
 assert.equal((await gateway.fetch(make(body,{Cookie:"s=1"}),env)).status,403);
 assert.equal((await gateway.fetch(make(body,{Authorization:"Bearer aaa.bbb.ccc"}),env)).status,401);
 assert.equal((await gateway.fetch(make("x".repeat(1025)),env)).status,403);assert.equal(calls,1);
});

const qualityRoute="/api/v1/quality/read-bundle";
const qualityBody='{"room_id":30,"year":2027,"limit":20,"after":null}';
const qualityRequest=(body=qualityBody,extra={})=>new Request(host+qualityRoute,{
  method:"POST",body,headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer "+"a".repeat(64),"Content-Type":"application/json",...extra}
});
test("quality transport is disabled by default and auth remains independent",async()=>{
  let calls=0;
  const env={AUREKA_API:{fetch:async()=>{calls++;return Response.json({});}}};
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
  const env={AUREKA_QUALITY_GATEWAY_ENABLED:"1",AUREKA_API:{fetch:async()=>{calls++;return Response.json({});}}};
  for(const request of [qualityRequest("x".repeat(2049)),qualityRequest("",{}),qualityRequest(qualityBody,{"Content-Type":"text/plain"}),qualityRequest(qualityBody,{"Content-Encoding":"gzip"}),qualityRequest(qualityBody,{"Content-Length":"1"})]){
    assert.equal((await gateway.fetch(request,env)).status,400);
  }
  assert.equal((await gateway.fetch(qualityRequest(qualityBody,{Authorization:"Bearer aaa.bbb.ccc"}),env)).status,401);
  assert.equal((await gateway.fetch(qualityRequest(qualityBody,{Cookie:"s=1"}),env)).status,403);
  assert.equal(calls,0);
});


test("retired supabase managed routes are rejected", async () => {
  const env = {AUREKA_API:{fetch:async () => assert.fail("retired route must not forward")}};
  for (const path of ["/api/v1/managed/supabase-login", "/api/v1/managed/supabase-signup"]) {
    const req = new Request(host + path, {method:"POST", body:"{}", headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1","Content-Type":"application/json"}});
    assert.equal((await gateway.fetch(req, env)).status, 403);
  }
});

test("managed authentication and quality reads reject upstream HTML success", async () => {
  const env = {AUREKA_QUALITY_GATEWAY_ENABLED:"1", AUREKA_API:{fetch:async () =>
    new Response("<h1>Sign in</h1>", {headers:{"Content-Type":"text/html"}})}};
  const auth = "Bearer " + "a".repeat(64);
  for (const request of [
    req("/api/v1/managed/active", "GET", {Authorization:auth}),
    req("/api/v1/managed/logout", "POST", {Authorization:auth}),
    qualityRequest(qualityBody)
  ]) {
    const response = await gateway.fetch(request, env);
    assert.equal(response.status,503);
    assert.equal(response.headers.get("Access-Control-Allow-Origin"),origin);
    assert.deepEqual(await response.json(),{error:"unavailable"});
  }
});

test("worksheet transport only sends numeric cells and a session digest to the scoped function",async t=>{
  const url=host+"/api/v1/worksheets";
  const token="a".repeat(64);
  const headers={Origin:origin,Authorization:"Bearer "+token,"Content-Type":"application/json"};
  const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:test@ep-fixture.c-5.ap-southeast-1.aws.neon.tech/neondb"};
  const post=(body,h=headers)=>gateway.fetch(new Request(url,{method:"POST",headers:h,body:JSON.stringify(body)}),env);
  let result={status:200,revision:1,rows:[[1,2,3]]},calls=0;
  t.mock.method(globalThis,"fetch",async (dest,opts)=>{
    calls++;
    assert.equal(dest,"https://api.c-5.ap-southeast-1.aws.neon.tech/sql");
    assert.equal(opts.redirect,"manual");
    assert.ok(!opts.body.includes(token));
    const {query,params}=JSON.parse(opts.body);
    assert.match(query,/^SELECT aureka_worksheets\.exchange/);
    assert.match(params[0],/^[a-f0-9]{64}$/);
    assert.deepEqual(params.slice(1,3),["fmea","2026-12"]);
    return Response.json({rows:[[JSON.stringify(result)]]});
  });
  const load={action:"load",month:"2026-12",section:"fmea"};
  const save={...load,action:"save",revision:0,rows:[[1,2,3]]};
  assert.equal((await post(load,{Origin:origin})).status,401);
  assert.equal((await post(save,{...headers,Origin:"https://invalid.example"})).status,403);
  for(const bad of [{...save,room:30},{...save,rows:[["patient"]]},{...load,month:"2026-13"},{...save,revision:-1}])
    assert.equal((await post(bad)).status,400);
  assert.equal(calls,0);
  const ok=await post(save);
  assert.equal(ok.status,200);
  assert.deepEqual((await ok.json()).rows,save.rows);
  assert.match(ok.headers.get("Cache-Control"),/no-store/);
  for (const rows of [[], [[2,"3",1]], [[3,1,2],[2,4]], [[1,2,-1]]]) {
    result={status:200,revision:1,rows};
    assert.equal((await post(load)).status,503);
  }
  result={status:200,revision:2,rows:save.rows};
  assert.equal((await post(save)).status,503);
  result={status:200,revision:1,rows:[[1,1,1]]};
  assert.equal((await post(save)).status,503);
  for(const status of [401,409,400]){
    result={status};
    assert.equal((await post(load)).status,status);
  }
});
test("quality catalog only sends a session digest and accepts no client scope",async t=>{
  const path="/api/v1/quality/catalog";
  const token="a".repeat(64);
  const headers={Origin:origin,Authorization:"Bearer "+token};
  const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:fixture@ep-fixture.c-5.ap-southeast-1.aws.neon.tech/neondb"};
  const mock=t.mock.method(globalThis,"fetch",async(_url,options)=>{
    const {query,params}=JSON.parse(options.body);
    assert.equal(query,"SELECT aureka_worksheets.quality_catalog($1::text)");
    assert.equal(params.length,1);
    assert.match(params[0],/^[0-9a-f]{64}$/);
    assert.notEqual(params[0],token);
    return Response.json({rows:[[JSON.stringify({status:200,rooms:[],profiles:[],mappings:[],spm:[],private:"omit"})]]});
  });
  assert.equal((await gateway.fetch(req(path),env)).status,401);
  assert.equal((await gateway.fetch(new Request(host+path,{headers,method:"POST",body:'{"room":1}'}),env)).status,400);
  assert.equal((await gateway.fetch(req(path+"?role=ADMIN","POST",headers),env)).status,403);
  const response=await gateway.fetch(req(path,"POST",headers),env);
  assert.deepEqual(await response.json(),{rooms:[],profiles:[],mappings:[],spm:[],reports_enabled:false});
  assert.equal(mock.mock.callCount(),1);
});
test("episode drafts require a separate capability, bounded JSON, and an opaque staff session",async()=>{
  const path="/api/v1/quality/episode-drafts";
  const body=JSON.stringify({room:6});
  const request=(value=body,extra={})=>new Request(host+path,{method:"POST",body:value,headers:{
    Origin:origin,"Content-Type":"application/json","CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer "+"a".repeat(64),...extra}});
  let calls=0;
  const env={AUREKA_QUALITY_GATEWAY_ENABLED:"1",AUREKA_API:{fetch:async r=>{
    calls++;
    assert.equal(r.url,"https://aureka-rsudssma.pages.dev"+path);
    assert.equal(await r.text(),body);
    return Response.json({error:"revision_conflict"},{status:409});
  }}};
  assert.equal((await gateway.fetch(request(),env)).status,403);
  env.AUREKA_EPISODE_DRAFTS_ENABLED="1";
  for(const [r,status] of [[request(body,{Cookie:"x"}),403],[request(body,{Authorization:"Bearer a.b.c"}),401],[request("x".repeat(32769)),400],[request(body,{"Content-Encoding":"gzip"}),400]]){
    assert.equal((await gateway.fetch(r,env)).status,status);
  }
  const response=await gateway.fetch(request(),env);
  assert.equal(response.status,409);
  assert.match(response.headers.get("cache-control"),/no-store/);
  assert.equal(calls,1);
});

test("signs edge identity for the managed route and replaces caller input", async () => {
  const { createHmac } = await import("node:crypto");
  const key = "synthetic-key-for-gateway-tests-only";
  let forwarded = false;
  const env = {
    AUREKA_GATEWAY_IDENTITY_KEY: key,
    AUREKA_API: { fetch: async (request) => {
      forwarded = true;
      assert.equal(request.headers.get("CF-Connecting-IP"), null);
      const value = request.headers.get("X-Aureka-Gateway-Identity");
      const [time, ip, signature] = value.split(";");
      assert.equal(ip, "192.0.2.1");
      assert.ok(Math.abs(Math.floor(Date.now() / 1000) - Number(time)) <= 1);
      const expected = createHmac("sha256", key)
        .update(`aureka-github-auth-v1\nPOST\n${route}\n${time};${ip}`)
        .digest("base64url");
      assert.equal(signature, expected);
      return new Response("{}", { status: 401 });
    } },
  };
  const response = await gateway.fetch(req(route, "POST", {
    Authorization: "Bearer aaa.bbb.ccc",
    "X-Aureka-Gateway-Identity": "caller-input",
  }), env);
  assert.equal(forwarded, true);
  assert.equal(response.status, 401);
});

test("episode gateway measures the 32 KiB envelope in UTF-8 bytes",async()=>{
  const path="/api/v1/quality/episode-drafts";
  const headers={Origin:origin,"Content-Type":"application/json","CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer "+"a".repeat(64)};
  const post=body=>gateway.fetch(new Request(host+path,{method:"POST",headers,body}),env);
  const body=JSON.stringify({room:6,save:null});
  const exact=body.padEnd(32768);
  let calls=0;
  const env={AUREKA_EPISODE_DRAFTS_ENABLED:"1",AUREKA_API:{fetch:async r=>{
    calls++;
    assert.equal(await r.text(),exact);
    return Response.json({status:200,room:6});
  }}};
  assert.equal((await post(exact)).status,200);
  const multibyte=JSON.stringify({room:6,save:"é".repeat(16384)});
  assert.ok(multibyte.length<32768);
  assert.equal((await post(multibyte)).status,400);
  assert.equal(calls,1);
});

test("logbook-records supports OPTIONS 204, optional month filter, and aggregates payload",async()=>{
  const path="/api/v1/quality/logbook-records";
  const preflight=await gateway.fetch(req(path,"OPTIONS",{"Access-Control-Request-Method":"POST","Access-Control-Request-Headers":"authorization, content-type"}),{});
  assert.equal(preflight.status,204);
  assert.equal(preflight.headers.get("Access-Control-Allow-Origin"),origin);
  assert.equal(preflight.headers.get("Access-Control-Allow-Methods"),"POST");
  assert.equal(preflight.headers.get("Access-Control-Allow-Headers"),"authorization, content-type");

  const origFetch=globalThis.fetch;
  let captured=null;
  globalThis.fetch=async(url,init)=>{
    captured={url,body:JSON.parse(init.body)};
    return Response.json({
      rows:[[JSON.stringify({
        status:200,room_id:27,profile_year:2026,month:5,total:120,limit:25,offset:0,
        aggregates:{"27.1":{c1:110,c2:5,c3:5,den:120}},
        rows:[{id:"r1",record_date:"2026-05-10",status:"imported",fields:{"Nama Pasien":"A"},answers:{"27.1":{code:1}},revision:0}]
      })]]
    });
  };
  try{
    const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:secret@ep-test-1.c-5.ap-southeast-1.aws.neon.tech/neondb"};
    const post=body=>gateway.fetch(new Request(host+path,{
      method:"POST",body:JSON.stringify(body),
      headers:{Origin:origin,"Content-Type":"application/json","CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer "+"a".repeat(64)}
    }),env);
    assert.equal((await post({room_id:27,profile_year:2026,month:13})).status,400);
    assert.equal((await post({room_id:27,profile_year:2026,month:0})).status,400);
    const ok=await post({room_id:27,profile_year:2026,search:"A",limit:25,offset:0,month:5});
    assert.equal(ok.status,200);
    const data=await ok.json();
    assert.equal(data.total,120);
    assert.equal(data.month,5);
    assert.deepEqual(data.aggregates["27.1"],{c1:110,c2:5,c3:5,den:120});
    assert.equal(data.rows.length,1);
    assert.equal(captured.body.params[6],"5");
  }finally{
    globalThis.fetch=origFetch;
  }
});

test("patients/summary and patients/directory support OPTIONS 204, validation, and Neon RPC forwarding",async()=>{
  const summaryPath="/api/v1/patients/summary";
  const dirPath="/api/v1/patients/directory";
  for(const path of [summaryPath,dirPath]){
    const pre=await gateway.fetch(req(path,"OPTIONS",{"Access-Control-Request-Method":"POST","Access-Control-Request-Headers":"authorization, content-type"}),{});
    assert.equal(pre.status,204);
    assert.equal(pre.headers.get("Access-Control-Allow-Origin"),origin);
    assert.equal(pre.headers.get("Access-Control-Allow-Methods"),"POST");
  }
  const origFetch=globalThis.fetch;
  const calls=[];
  globalThis.fetch=async(url,init)=>{
    const body=JSON.parse(init.body);
    calls.push({url,body});
    if(body.query.includes("patient_register_summary")){
      return Response.json({
        rows:[[JSON.stringify({
          status:200,profile_year:2026,room_id:null,month:5,
          overview:{total_episodes:42,unique_patients:30,units_with_data:4,valid_mrn:38,diagnosis_available:40,icd10_coded:25,los_count:20,los_mean:3.2,los_median:3.0,monthly:[],by_unit:[]},
          icd10:[],los:{count:20,mean:3.2,median:3.0,p25:2.0,p75:4.0,bands:[]},
          readmission:{eligible_episodes:38,repeat_30d:2,rate_pct:5.26,same_day_or_overlap:1},
          visite:{total_observations:20,dpjp_count:5,by_unit:[]},
          discharge:{total_observations:15,time_observations:0,mean_minutes:null,median_minutes:null,distribution:[]},
          realcost:{matched_episodes:10,total_tarif_rs:1000000,total_tariff_inacbg:1200000,total_selisih:200000,by_unit:[],top_inacbg:[]}
        })]]
      });
    }
    return Response.json({
      rows:[[JSON.stringify({
        status:200,profile_year:2026,room_id:27,month:null,total:1,limit:50,offset:0,
        rows:[{patient_key:"RM001",mrn:"001",patient_name:"Pasien Uji",episode_count:2,unit_count:1,units:["IGD"],first_date:"2026-01-10",last_date:"2026-02-01",latest_diagnosis:"Demam",latest_icd10:"R50",latest_dpjp:"dr. A",avg_los:2.5,has_readmission_30d:true,recent_episodes:[]}]
      })]]
    });
  };
  try{
    const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:secret@ep-test-1.c-5.ap-southeast-1.aws.neon.tech/neondb"};
    const post=(path,body)=>gateway.fetch(new Request(host+path,{
      method:"POST",body:JSON.stringify(body),
      headers:{Origin:origin,"Content-Type":"application/json","CF-Connecting-IP":"192.0.2.1",Authorization:"Bearer "+"a".repeat(64)}
    }),env);
    assert.equal((await post(summaryPath,{profile_year:2025})).status,400);
    assert.equal((await post(summaryPath,{profile_year:2026,room_id:99})).status,400);
    assert.equal((await post(summaryPath,{profile_year:2026,month:13})).status,400);
    const sumOk=await post(summaryPath,{profile_year:2026,room_id:null,month:5});
    assert.equal(sumOk.status,200);
    const sumData=await sumOk.json();
    assert.equal(sumData.overview.total_episodes,42);
    assert.equal(calls[0].body.params[1],"2026");
    assert.equal(calls[0].body.params[2],null);
    assert.equal(calls[0].body.params[3],"5");

    assert.equal((await post(dirPath,{profile_year:2026,offset:-1})).status,400);
    const dirOk=await post(dirPath,{profile_year:2026,room_id:27,search:"Pasien",limit:50,offset:0});
    assert.equal(dirOk.status,200);
    const dirData=await dirOk.json();
    assert.equal(dirData.total,1);
    assert.equal(dirData.rows[0].patient_key,"RM001");
    assert.equal(calls[1].body.params[2],"27");
    assert.equal(calls[1].body.params[4],"Pasien");
  }finally{
    globalThis.fetch=origFetch;
  }
});

test("safety routes allow OPTIONS 204, ?period=YYYY on recap, and bounded JSON on submit",async()=>{
  for(const [path,method] of [
    ["/api/safety/survey/recap","GET"],
    ["/api/safety/survey/submit","POST"],
    ["/api/safety/incidents/submit","POST"]
  ]){
    const pre=await gateway.fetch(req(path,"OPTIONS",{"Access-Control-Request-Method":method,"Access-Control-Request-Headers":"authorization, content-type"}),{});
    assert.equal(pre.status,204);
    assert.equal(pre.headers.get("Access-Control-Allow-Methods"),method);
  }
  let seen=[];
  const env={AUREKA_API:{fetch:async r=>{seen.push({url:r.url,method:r.method});return Response.json({ok:true});}}};
  const auth="Bearer "+"a".repeat(64);
  assert.equal((await gateway.fetch(req("/api/safety/survey/recap?period=2026","GET",{Authorization:auth}),env)).status,200);
  assert.equal((await gateway.fetch(req("/api/safety/survey/recap?period=evil","GET",{Authorization:auth}),env)).status,403);
  for(const path of ["/api/safety/survey/submit","/api/safety/incidents/submit"]){
    const r=await gateway.fetch(new Request(host+path,{
      method:"POST",body:JSON.stringify({unit:"IGD"}),
      headers:{Origin:origin,"CF-Connecting-IP":"192.0.2.1","Content-Type":"application/json",Authorization:auth}
    }),env);
    assert.equal(r.status,200);
  }
  assert.equal(seen.length,3);
  assert.equal(seen[0].url,"https://aureka-rsudssma.pages.dev/api/safety/survey/recap?period=2026");
});

test("safety incidents list allows OPTIONS 204 for approved origin, rejects others, and requires valid bearer token",async()=>{
  const listPath="/api/safety/incidents/list";
  const preOk=await gateway.fetch(req(listPath,"OPTIONS",{"Access-Control-Request-Method":"GET","Access-Control-Request-Headers":"authorization"}),{});
  assert.equal(preOk.status,204);
  assert.equal(preOk.headers.get("Access-Control-Allow-Origin"),origin);
  assert.equal(preOk.headers.get("Access-Control-Allow-Methods"),"GET");
  assert.equal(preOk.headers.get("Referrer-Policy"),"no-referrer");

  const preBadOrigin=await gateway.fetch(req(listPath,"OPTIONS",{Origin:"https://evil.invalid","Access-Control-Request-Method":"GET"}),{});
  assert.equal(preBadOrigin.status,403);

  const seen=[];
  const env={AUREKA_API:{fetch:async r=>{seen.push({url:r.url,method:r.method,auth:r.headers.get("Authorization")});return Response.json({status:200,incidents:[]});}}};

  const noAuth=await gateway.fetch(req(listPath,"GET"),env);
  assert.equal(noAuth.status,401);
  assert.equal(noAuth.headers.get("Referrer-Policy"),"no-referrer");
  assert.equal(seen.length,0);

  const auth="Bearer "+"b".repeat(64);
  const ok=await gateway.fetch(req(listPath,"GET",{Authorization:auth}),env);
  assert.equal(ok.status,200);
  assert.equal(ok.headers.get("Referrer-Policy"),"no-referrer");
  assert.equal(seen.length,1);
  assert.equal(seen[0].url,"https://aureka-rsudssma.pages.dev/api/safety/incidents/list");
  assert.equal(seen[0].method,"GET");
  assert.equal(seen[0].auth,auth);
});

test("quality catalog allows strict profile_year query and rejects invalid query strings",async()=>{
  const auth="Bearer "+"c".repeat(64);
  const badQuery=await gateway.fetch(req("/api/v1/quality/catalog?profile_year=evil","POST",{Authorization:auth}),{});
  assert.equal(badQuery.status,403);
  const validQueryMissingDb=await gateway.fetch(req("/api/v1/quality/catalog?profile_year=2026","POST",{Authorization:auth}),{});
  assert.equal(validQueryMissingDb.status,503);
  assert.equal(validQueryMissingDb.headers.get("Referrer-Policy"),"no-referrer");
});
test("connected workspace routes support OPTIONS 204, GET/POST settings, auth denial, and Neon RPC forwarding",async()=>{
  const routesToCheck=[
    ["/api/v1/dashboard/overview","POST","rpc_dashboard_overview"],
    ["/api/v1/dashboard/monitoring","POST","rpc_dashboard_monitoring"],
    ["/api/v1/monitoring/unit-compliance","POST","rpc_unit_reporting_compliance"],
    ["/api/v1/monitoring/unit-reminder","POST","rpc_unit_reminder_send"],
    ["/api/v1/monitoring/ikp-nihil","POST","rpc_ikp_nihil_submit"],
    ["/api/v1/patients/icd10-synonyms/list","POST","rpc_patients_icd10_synonyms_list"],
    ["/api/v1/patients/icd10-synonyms/save","POST","rpc_patients_icd10_synonyms_save"],
    ["/api/v1/patients/pola-perawatan/diagnosis","POST","rpc_pola_perawatan_diagnosis"],
    ["/api/v1/patients/pola-perawatan/los","POST","rpc_pola_perawatan_los"],
    ["/api/v1/patients/pola-perawatan/readmisi","POST","rpc_pola_perawatan_readmisi"],
    ["/api/v1/patients/pola-perawatan/discharge","POST","rpc_pola_perawatan_discharge"],
    ["/api/v1/patients/pola-perawatan/visite-oppe","POST","rpc_pola_perawatan_visite_oppe"],
    ["/api/v1/patients/pola-perawatan/biaya-riil","POST","rpc_pola_perawatan_biaya_riil"],
    ["/api/v1/patients/eklaim/upsert","POST","rpc_upsert_eklaim_episodes"],
    ["/api/v1/quality/achievements","POST","rpc_quality_achievements"],
    ["/api/v1/nara/chat","POST","rpc_nara_chat"],
    ["/api/v1/workspaces/mutate","POST","rpc_workspaces_mutate"],
    ["/api/v1/clinical/audits/list","POST","rpc_clinical_audits_list"],
    ["/api/v1/risk/register/list","POST","rpc_risk_register_list"],
    ["/api/v1/ops/spm/list","POST","rpc_ops_spm_list"],
    ["/api/v1/ops/staff/list","POST","rpc_ops_staff_list"],
    ["/api/v1/ops/staff/import","POST","rpc_ops_staff_import"],
    ["/api/v1/diklat/students/list","POST","rpc_diklat_students_list"],
    ["/api/v1/gov/profiles","POST","rpc_gov_profiles"],
    ["/api/v1/exec/actions/list","POST","rpc_exec_actions_list"],
    ["/api/v1/settings/account","GET","rpc_settings_account_get"],
    ["/api/v1/settings/system","GET","rpc_settings_system_get"],
    ["/api/v1/settings/system","POST","rpc_settings_system_save"],
    ["/api/v1/settings/users","GET","rpc_settings_users_list"],
    ["/api/v1/settings/users","POST","rpc_settings_user_role_save"],
    ["/api/v1/settings/role-permissions","POST","rpc_settings_role_permission_save"],
  ];
  for(const [path,method] of routesToCheck){
    const pre=await gateway.fetch(req(path,"OPTIONS",{"Access-Control-Request-Method":method,"Access-Control-Request-Headers":"authorization, content-type"}),{});
    assert.equal(pre.status,204,`preflight failed for ${method} ${path}`);
    assert.equal(pre.headers.get("Access-Control-Allow-Origin"),origin);
  }
  const origFetch=globalThis.fetch;
  const seen=[];
  globalThis.fetch=async(url,init)=>{
    const body=JSON.parse(init.body);
    seen.push({url,query:body.query,params:body.params});
    return Response.json({rows:[[JSON.stringify({status:200,ok:true})]]});
  };
  try{
    const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:secret@ep-test-1.c-5.ap-southeast-1.aws.neon.tech/neondb"};
    const auth="Bearer "+"d".repeat(64);
    assert.equal((await gateway.fetch(req("/api/v1/dashboard/overview","POST"),env)).status,401);
    assert.equal((await gateway.fetch(new Request(host+"/api/v1/dashboard/overview",{method:"POST",body:"[1,2]",headers:{Origin:origin,"Content-Type":"application/json",Authorization:auth}}),env)).status,400);
    for(const [path,method,rpc] of routesToCheck){
      const init=method==="GET"
        ? {method,headers:{Origin:origin,Authorization:auth}}
        : {method,body:JSON.stringify({profile_year:2026}),headers:{Origin:origin,"Content-Type":"application/json",Authorization:auth}};
      const r=await gateway.fetch(new Request(host+path,init),env);
      assert.equal(r.status,200,`call failed for ${method} ${path}`);
      const last=seen[seen.length-1];
      assert.ok(last.query.includes(`aureka_worksheets.${rpc}`),`expected ${rpc} got ${last.query}`);
    }
  }finally{
    globalThis.fetch=origFetch;
  }
});
test("10 platform engine routes: public no-JWT endpoints, HSOPSC query, and X-Aureka-Settings-Version header",async()=>{
  const origFetch=globalThis.fetch;
  const seen=[];
  globalThis.fetch=async(url,init)=>{
    const body=JSON.parse(init.body);
    seen.push({url,query:body.query,params:body.params});
    return Response.json({rows:[[JSON.stringify({status:200,settings_version:7,ok:true})]]});
  };
  try{
    const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:secret@ep-test-1.c-5.ap-southeast-1.aws.neon.tech/neondb"};
    const auth="Bearer "+"e".repeat(64);
    // Public routes must work WITHOUT Authorization and reject WITH Authorization
    for(const [path,method,rpc] of [
      ["/api/public/portal-mutu","GET","rpc_public_portal_get"],
      ["/api/public/verify-certificate?code=SSMA-2026-ABCD1234","GET","rpc_public_certificate_verify"],
      ["/api/public/ikp/submit","POST","rpc_public_ikp_submit"],
    ]){
      const init=method==="GET"
        ? {method,headers:{Origin:origin,"CF-Connecting-IP":"198.51.100.5"}}
        : {method,body:JSON.stringify({token:"abc123",summary:"Insiden uji publik"}),headers:{Origin:origin,"Content-Type":"application/json","CF-Connecting-IP":"198.51.100.5"}};
      const r=await gateway.fetch(new Request(host+path,init),env);
      assert.equal(r.status,200,`public route failed: ${path}`);
      assert.ok(seen[seen.length-1].query.includes(`aureka_worksheets.${rpc}`));
      // Public route must fail closed 401 if Authorization header is sent
      const leak=await gateway.fetch(new Request(host+path,{...init,headers:{...init.headers,Authorization:auth}}),env);
      assert.equal(leak.status,401,`public route accepted credentials: ${path}`);
    }
    // Settings v2 routes must return X-Aureka-Settings-Version header (even on 401 and 200)
    const unauthSettings=await gateway.fetch(req("/api/settings/effective","GET"),env);
    assert.equal(unauthSettings.status,401);
    assert.equal(unauthSettings.headers.get("X-Aureka-Settings-Version"),"1");
    const okSettings=await gateway.fetch(req("/api/settings/effective","GET",{Authorization:auth}),env);
    assert.equal(okSettings.status,200);
    assert.equal(okSettings.headers.get("X-Aureka-Settings-Version"),"7");
    assert.equal(okSettings.headers.get("Access-Control-Expose-Headers"),"X-Aureka-Settings-Version");
    // HSOPSC query parameter support
    const hsopsc=await gateway.fetch(req("/api/safety/survey/hsopsc?period=2026&room_id=6","GET",{Authorization:auth}),env);
    assert.equal(hsopsc.status,200);
    assert.ok(seen[seen.length-1].query.includes("aureka_worksheets.rpc_safety_culture_hsopsc"));
  }finally{
    globalThis.fetch=origFetch;
  }
});

test("Wave 3 (0007) enterprise routes: security, accreditation, exports, comms/RSVP, anti-503 422/409 preservation, and Cron",async()=>{
  const wave3Routes=[
    ["/api/v1/security/phi-access","POST","rpc_security_log_phi_access"],
    ["/api/v1/security/export-log","POST","rpc_security_log_export"],
    ["/api/v1/security/audit-dashboard","GET","rpc_security_audit_dashboard"],
    ["/api/v1/security/audit-dashboard","POST","rpc_security_audit_dashboard"],
    ["/api/v1/accreditation/matrix","POST","rpc_accreditation_matrix"],
    ["/api/v1/accreditation/ep-update","POST","rpc_accreditation_ep_update"],
    ["/api/v1/accreditation/export-bundle","POST","rpc_accreditation_export_bundle"],
    ["/api/v1/exports/external","POST","rpc_export_external_report"],
    ["/api/v1/comms/inbox","GET","rpc_comms_inbox_list"],
    ["/api/v1/comms/inbox","POST","rpc_comms_inbox_list"],
    ["/api/v1/comms/announce","POST","rpc_comms_send_announcement"],
    ["/api/v1/comms/message","POST","rpc_comms_send_message"],
    ["/api/v1/comms/mark-read","POST","rpc_comms_mark_read"],
    ["/api/v1/comms/read-receipts","POST","rpc_comms_announcement_read_receipts"],
    ["/api/v1/comms/invitations/dispatch","POST","rpc_comms_dispatch_meeting_invitations"],
    ["/api/v1/comms/invitations/rsvp","POST","rpc_comms_rsvp_invitation"],
    ["/api/v1/cron/alerts/run","POST","rpc_cron_generate_alerts_authed"],
  ];
  for(const [path,method] of wave3Routes){
    const pre=await gateway.fetch(req(path,"OPTIONS",{"Access-Control-Request-Method":method,"Access-Control-Request-Headers":"authorization, content-type"}),{});
    assert.equal(pre.status,204,`Wave 3 OPTIONS failed for ${method} ${path}`);
  }
  const origFetch=globalThis.fetch;
  const seen=[];
  let mockStatus=200;
  globalThis.fetch=async(url,init)=>{
    const body=JSON.parse(init.body);
    seen.push({url,query:body.query,params:body.params});
    return Response.json({rows:[[JSON.stringify({status:mockStatus,ok:mockStatus===200,phi_detected:mockStatus===422})]]});
  };
  try{
    const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:secret@ep-test-1.c-5.ap-southeast-1.aws.neon.tech/neondb"};
    const auth="Bearer "+"f".repeat(64);
    for(const [path,method,rpc] of wave3Routes){
      const init=method==="GET"
        ? {method,headers:{Origin:origin,Authorization:auth}}
        : {method,body:JSON.stringify({year:2026}),headers:{Origin:origin,"Content-Type":"application/json",Authorization:auth}};
      const r=await gateway.fetch(new Request(host+path,init),env);
      assert.equal(r.status,200,`Wave 3 call returned HTTP ${r.status} for ${method} ${path}`);
      assert.ok(seen[seen.length-1].query.includes(`aureka_worksheets.${rpc}`),`expected ${rpc}`);
    }
    // Verify query params on audit-dashboard and comms inbox
    assert.equal((await gateway.fetch(req("/api/v1/security/audit-dashboard?days=30","GET",{Authorization:auth}),env)).status,200);
    assert.equal((await gateway.fetch(req("/api/v1/comms/inbox?filter=invitations","GET",{Authorization:auth}),env)).status,200);
    // Anti-503 guarantee: 422 PHI warning and 409 conflict must NEVER become HTTP 503
    mockStatus=422;
    const phiResp=await gateway.fetch(new Request(host+"/api/v1/comms/message",{method:"POST",body:JSON.stringify({body:"NIK 6171010101900001"}),headers:{Origin:origin,"Content-Type":"application/json",Authorization:auth}}),env);
    assert.equal(phiResp.status,422);
    assert.equal((await phiResp.json()).phi_detected,true);
    mockStatus=409;
    const conflictResp=await gateway.fetch(new Request(host+"/api/v1/accreditation/ep-update",{method:"POST",body:JSON.stringify({ep_code:"PMKP 1 EP 1"}),headers:{Origin:origin,"Content-Type":"application/json",Authorization:auth}}),env);
    assert.equal(conflictResp.status,409);
    // Large 120 KiB bulk import payload must succeed (never 400 or 503)
    mockStatus=200;
    const largeBody=JSON.stringify({payload:"A".repeat(120000)});
    const largeResp=await gateway.fetch(new Request(host+"/api/v1/imports/batches/stage-commit",{method:"POST",body:largeBody,headers:{Origin:origin,"Content-Type":"application/json","Content-Length":String(largeBody.length),Authorization:auth}}),env);
    assert.equal(largeResp.status,200);
    // Cron scheduled handler invokes rpc_cron_generate_alerts
    await gateway.scheduled({},env);
    assert.ok(seen[seen.length-1].query.includes("aureka_worksheets.rpc_cron_generate_alerts"));
  }finally{
    globalThis.fetch=origFetch;
  }
});

test("gov/profiles/save supports OPTIONS 204, auth guard, and 25-component profile payload forwarding", async () => {
  const pre = await gateway.fetch(req("/api/v1/gov/profiles/save", "OPTIONS", { "Access-Control-Request-Method": "POST", "Access-Control-Request-Headers": "authorization,content-type" }), {});
  assert.equal(pre.status, 204);
  const unauth = await gateway.fetch(
    new Request(host + "/api/v1/gov/profiles/save", {
      method: "POST",
      body: JSON.stringify({ room_id: 1, title: "Test Indikator" }),
      headers: { Origin: origin, "Content-Type": "application/json" },
    }),
    {}
  );
  assert.equal(unauth.status, 401);
  const seen = [];
  const origFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => {
    seen.push(JSON.parse(init.body));
    return new Response(
      JSON.stringify({ rows: [[JSON.stringify({ status: 200, saved: true, code: "1.3", profile_year: 2026 })]] }),
      { status: 200, headers: { "Content-Type": "application/json" } }
    );
  };
  try {
    const env = { WORKSHEET_DATABASE_URL: "postgresql://aureka_worksheet_runtime:secret@ep-test-1.c-5.ap-southeast-1.aws.neon.tech/neondb" };
    const auth = "Bearer " + "a".repeat(64);
    const body = JSON.stringify({
      profile_year: 2026,
      room_id: 1,
      unit_name: "Informasi dan Pengaduan",
      title: "Kecepatan Respon Komplain Uji",
      dasar_pemikiran: "PMK 30/2022",
      dimensi_mutu: "Ketepatan Waktu",
      tujuan: "Evaluasi",
      definisi_operasional: "DO uji",
      indicator_type: "(INM) Indikator Nasional Mutu",
      category: "Proses",
      unit_of_measure: "Persentase (%)",
      numerator_definition: "N",
      denominator_definition: "D",
      target_text: "≥ 75%",
      kriteria_inklusi: "Semua",
      kriteria_eksklusi: "Code 2",
      dropdown_kode_alasan: "CODE 1 – Sesuai:\nTepat waktu",
      formula: "(N/D) x 100%",
      metode_pengumpulan_data: "Concurrent",
      sumber_data: "Logbook",
      instrumen_pengambilan_data: "Form",
      besar_populasi_sampel: "Total",
      cara_pengambilan_sampel: "Total Sampling",
      periode_pengumpulan_data: "Bulanan",
      penyajian_data: "Run Chart",
      periode_analisis_pelaporan: "Bulanan",
      penanggung_jawab: "Kepala Unit",
    });
    const resp = await gateway.fetch(
      new Request(host + "/api/v1/gov/profiles/save", {
        method: "POST",
        body,
        headers: { Origin: origin, "Content-Type": "application/json", Authorization: auth },
      }),
      env
    );
    assert.equal(resp.status, 200);
    const data = await resp.json();
    assert.equal(data.saved, true);
    assert.ok(seen[0].query.includes("aureka_worksheets.rpc_gov_profile_save"));
  } finally {
    globalThis.fetch = origFetch;
  }
});
