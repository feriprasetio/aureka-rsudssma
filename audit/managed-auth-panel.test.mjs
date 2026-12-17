import { readFileSync } from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
import test from "node:test";

const source = readFileSync(new URL("../apps/web/managed-auth/panel.js", import.meta.url), "utf8")
  .replace(/^import .*createAuthClient.*\n/m, "");
const flush = () => new Promise(resolve => setImmediate(resolve));
const profile = { access_token:"a".repeat(64), expires_in:240, session:{role_code:"PMKP",must_change_password:false,user_id:"00000000-0000-4000-8000-000000000001",primary_room_id:1} };

function setup({registration="0",href="https://aureka-rsudssma.pages.dev/#native-session", getSession=async()=>({data:null}), tokenResult={data:{token:"aaa.bbb.ccc"}}, getJWTToken, code=200, application=profile, roomsResponse={rooms:[{id:"1",name:"Unit contoh"}]}, registrationCode=200, aliasCode=200, emailResult={data:{user:{emailVerified:true},session:{access_token:"email.signed.jwt"}}}, otpResult=emailResult}={}) {
  const requests=[], social=[], events=[], listeners={}, emails=[], otpCalls=[];
  let init=0, tokens=0, signouts=0, Panel;
  const login={}, logout={hidden:true,addEventListener(name,fn){this[name]=fn;}};
  const status={textContent:""};
  const complete={hidden:true,addEventListener(name,fn){this[name]=fn;}};
  const form={querySelector:s=>s==='[type="submit"]'?login:s.includes("complete")?complete:logout,addEventListener(name,fn){this[name]=fn;}};
  const el=()=>({value:"",type:"password",checkValidity:()=>true,setAttribute(){},replaceChildren(){},addEventListener(n,f){this[n]=f;}});
  const inputs={email:el(),method:el(),password:el(),otp:el(),name:el(),room:el(),username:el()};
  inputs.method.value="password";
  const sendOtp=el(), emailSubmit=el(), labels={name:{},password:{},otp:{},email:{},room:{},username:{}};
  const actions={signup:el(),back:el(),forgot:el(),"toggle-password":el(),"reload-rooms":el(),"send-otp":sendOtp};
  const meta={};
  const emailForm={hidden:false,querySelector(s){
    const n=s.match(/^\[name="([^"]+)"\]$/);
    if(n)return inputs[n[1]];
    const f=s.match(/^\[data-field="([^"]+)"\]$/);
    if(f)return labels[f[1]];
    const a=s.match(/^\[data-action="([^"]+)"\]$/);
    if(a)return actions[a[1]];
    if(s==='[type="submit"]')return emailSubmit;
    return meta[s]??=el();
  },setAttribute(){},addEventListener(n,f){this[n]=f;}};
  class Element {
    isConnected=true;
    markup="";
    set innerHTML(v){this.markup=v;}
    querySelector(s){return !this.markup?null:s==="form"||s==="[data-google-auth]"?form:s==="[data-email-auth]"?emailForm:status;}
    replaceChildren(){this.markup="";}
  }
  vm.runInNewContext(source,{
    location:new URL(href),AUREKA_NEON_AUTH_URL:"https://fixture.invalid/auth",
    AUREKA_API_ORIGIN:new URL(href).origin === "https://feriprasetio.github.io" ? "https://aureka-github-auth.feri-prasetio.workers.dev" : "https://aureka-rsudssma.pages.dev",
    createAuthClient:()=>{init++;return {
      getSession,...(getJWTToken ? {getJWTToken} : {}),token:async()=>{tokens++;return tokenResult;},
      signIn:{social:async v=>{social.push(v);return {data:{}};},email:async v=>{emails.push(v);return emailResult;},emailOtp:async v=>{otpCalls.push(v);return otpResult;}},
      emailOtp:{sendVerificationOtp:async v=>{otpCalls.push(v);return {data:{}};},requestPasswordReset:async v=>{otpCalls.push(v);return {data:{}};},resetPassword:async v=>{otpCalls.push(v);return {data:{}};},verifyEmail:async v=>{otpCalls.push(v);return otpResult;}},
      forgetPassword:{emailOtp:async v=>{otpCalls.push(v);return {data:{}};}},
      signUp:{email:async v=>{emails.push(v);return {data:{}};}},
      signOut:async()=>{signouts++;return {data:{}};}
    };},HTMLElement:Element,customElements:{define:(_,ctor)=>{Panel=ctor;}},
    window:{addEventListener:(name,fn)=>{listeners[name]=fn;},dispatchEvent:event=>events.push(event)},
    CustomEvent:class {constructor(type,init){this.type=type;this.detail=init.detail;}},
    Option:class {constructor(name,id){this.text=name;this.value=id;}},
    AUREKA_MANAGED_REGISTRATION_ENABLED:registration,AbortSignal,fetch:async(url,options)=>{requests.push({url,options});if(url.endsWith("/rooms"))return {status:200,ok:true,json:async()=>roomsResponse};if(url.endsWith("/registration"))return {status:registrationCode,ok:registrationCode===200,json:async()=>({submitted:true})};if(url.endsWith("/username-login"))return {status:aliasCode,ok:aliasCode===200,json:async()=>({email:"approved@example.invalid"})};return {status:code,ok:code===200,json:async()=>application};}
  });
  const panel=new Panel();panel.connectedCallback();
  return {panel,form,login,logout,status,requests,social,events,listeners,emailForm,inputs,sendOtp,emails,otpCalls,actions,complete,calls:()=>({init,tokens,signouts})};
}
test("direct email login and Google fallback with fixed callback",async()=>{
  const h=setup();await flush();
  assert.match(h.panel.markup,/Login with Google/);
  assert.match(h.panel.markup,/Username atau email/);
  assert.match(h.panel.markup,/type="password"/);
  assert.doesNotMatch(h.panel.markup,/<option value="otp">/);
  assert.match(h.panel.markup,/tanpa kode OTP setiap kali masuk/);
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.social.length,1);
  assert.equal(h.social[0].provider,"google");
  assert.equal(h.social[0].callbackURL,"https://aureka-rsudssma.pages.dev/#native-session");
});
test("verified provider token exchanges for bounded application session",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}})});await flush();
  assert.equal(h.requests.length,1);
  assert.equal(h.requests[0].url,"/api/v1/managed/session");
  assert.equal(h.requests[0].options.method,"POST");
  assert.equal(h.requests[0].options.credentials,"omit");
  assert.equal(h.requests[0].options.redirect,"error");
  assert.equal(h.events.length,1);
  assert.equal(h.events[0].type,"aureka-managed-session");
  assert.deepEqual(JSON.parse(h.events[0].detail),profile);
  h.listeners["aureka-managed-signout"]();await flush();
  assert.equal(h.calls().signouts,1);
});
test("denied identity receives no application access",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),code:403});await flush();
  assert.equal(h.events.length,0);
  assert.match(h.status.textContent,/belum memiliki akses/);
});
test("identity readback or oversized expiry cannot open workspace",async()=>{
  for (const application of [{role_code:"PMKP"},{...profile,expires_in:301}]) {
    const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),application});await flush();
    assert.equal(h.events.length,0);
  }
});
test("unverified identity does not fetch a token",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:false}}})});await flush();
  assert.equal(h.calls().tokens,0);
  assert.equal(h.requests.length,0);
});
test("no provider initialization on unrelated GitHub paths or nonproduction hosts",async()=>{
  for (const href of ["https://feriprasetio.github.io/other-project/","https://preview.aureka-rsudssma.pages.dev/"]) {
    const h=setup({href});await flush();
    assert.equal(h.calls().init,0);
    assert.equal(h.panel.markup,"");
  }
});
test("disconnect during provider lookup stops token retrieval",async()=>{
  let resolve;
  const h=setup({getSession:()=>new Promise(r=>{resolve=r;})});
  h.panel.isConnected=false;h.panel.disconnectedCallback();
  resolve({data:{user:{emailVerified:true}}});await flush();
  assert.equal(h.calls().tokens,0);
});

test("GitHub production sign-in uses its own callback and shared canonical API",async()=>{
  const h=setup({href:"https://feriprasetio.github.io/aureka-rsudssma/",getSession:async()=>({data:{user:{emailVerified:true}}})});await flush();
  assert.equal(h.requests[0].url,"https://aureka-github-auth.feri-prasetio.workers.dev/api/v1/managed/session");
  assert.equal(h.requests[0].options.mode,"cors");
  assert.equal(h.requests[0].options.credentials,"omit");
  assert.equal(h.events.length,1);
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.social.length,0);
  assert.equal(h.requests.length,2);
  const fresh=setup({href:"https://feriprasetio.github.io/aureka-rsudssma/"});await flush();
  fresh.form.submit({preventDefault(){}});await flush();
  assert.equal(fresh.social[0].callbackURL,"https://feriprasetio.github.io/aureka-rsudssma/#native-session");
});

test("existing Google account can retry session exchange without repeating OAuth",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),code:503});await flush();
  assert.equal(h.login.textContent,"Lanjutkan ke AUREKA");
  assert.equal(h.logout.hidden,false);
  assert.match(h.status.textContent,/HTTP 503/);
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.requests.length,2);
  assert.equal(h.social.length,0);
  assert.equal(h.events.length,0);
});
test("token failure is distinguished from server session failure",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),tokenResult:{error:{message:"private detail"}}});await flush();
  assert.match(h.status.textContent,/token Neon/);
  assert.doesNotMatch(h.status.textContent,/private detail/);
  assert.equal(h.requests.length,0);
});
test("rate limit and invalid application response never grant workspace",async()=>{
  const limited=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),code:429});await flush();
  assert.match(limited.status.textContent,/Terlalu banyak/);
  assert.equal(limited.events.length,0);
  const bad=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),application:{session:{}}});await flush();
  assert.match(bad.status.textContent,/Respons sesi AUREKA tidak valid/);
  assert.equal(bad.events.length,0);
});

test("documented session JWT avoids redundant token request",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true},session:{token:"header.payload.signature"}}}),tokenResult:{error:{message:"token endpoint unavailable"}}});
  await flush();
  assert.equal(h.calls().tokens,0);
  assert.equal(h.requests.length,1);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer header.payload.signature");
  assert.equal(h.events.length,1);
});
test("opaque session token uses JWT endpoint and is never forwarded",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true},session:{token:"opaque-session-value"}}})});
  await flush();
  assert.equal(h.calls().tokens,1);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer aaa.bbb.ccc");
  assert.equal(h.events.length,1);
});
test("neither opaque nor oversized token can create app access",async()=>{
  for (const token of ["opaque-token","a".repeat(8192)+".b.c"]) {
    const h=setup({getSession:async()=>({data:{user:{emailVerified:true},session:{token}}}),tokenResult:{data:{token}}});
    await flush();
    assert.equal(h.requests.length,0);
    assert.equal(h.events.length,0);
  }
});

test("documented response header yields JWT when session token is opaque and token endpoint fails",async()=>{
  const h=setup({getSession:async options=>{
    options.fetchOptions.onSuccess({response:{headers:{get:name=>name==="set-auth-jwt"?"signed.header.jwt":null}}});
    return {data:{user:{emailVerified:true},session:{token:"opaque-session"}}};
  },tokenResult:{error:{message:"endpoint failed"}}});
  await flush();
  assert.equal(h.calls().tokens,0);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer signed.header.jwt");
  assert.equal(h.events.length,1);
});
test("optional SDK JWT helper works when header and session token are absent",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true},session:{token:"opaque"}}}),getJWTToken:async()=>"sdk.signed.jwt",tokenResult:{error:{message:"endpoint failed"}}});
  await flush();
  assert.equal(h.calls().tokens,0);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer sdk.signed.jwt");
  assert.equal(h.events.length,1);
});
test("header JWT cannot authorize unverified or missing provider sessions",async()=>{
  for (const data of [null,{user:{emailVerified:false}}]){
    const h=setup({getSession:async options=>{
      options.fetchOptions.onSuccess({response:{headers:{get:()=>"signed.header.jwt"}}});
      return {data};
    }});
    await flush();
    assert.equal(h.requests.length,0);
    assert.equal(h.events.length,0);
  }
});
test("failed optional JWT helper falls back without forwarding opaque values",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),getJWTToken:async()=>{throw Error("helper unavailable");}});
  await flush();
  assert.equal(h.calls().tokens,1);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer aaa.bbb.ccc");
});

test("email password sign-in exchanges documented access_token and opens verified handoff",async()=>{
  const h=setup();await flush();
  h.inputs.email.value="admin@example.invalid";h.inputs.password.value="test-password";
  h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.emails.length,1);
  assert.equal(h.inputs.password.value,"");
  assert.equal(h.requests.length,1);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer email.signed.jwt");
  assert.equal(h.events.length,1);
  assert.equal(h.social.length,0);
});
test("OTP is not a routine login option and forged mode cannot invoke sign-in",async()=>{
  const h=setup();await flush();
  h.inputs.email.value="admin@example.invalid";h.inputs.method.value="otp";h.inputs.method.change();
  h.sendOtp.click();await flush();
  h.inputs.otp.value="123456";h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.otpCalls.length,0);assert.equal(h.requests.length,0);assert.equal(h.events.length,0);
});
test("verified email activation is one time and requires app approval",async()=>{
  const h=setup({code:403});await flush();
  h.inputs.email.value="user@example.invalid";h.inputs.method.value="verify";h.inputs.method.change();
  h.sendOtp.click();await flush();
  assert.equal(h.otpCalls[0].type,"email-verification");
  h.inputs.otp.value="123456";h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.otpCalls[1].otp,"123456");assert.equal(h.events.length,0);assert.equal(h.requests.length,1);
  assert.match(h.status.textContent,/persetujuan Super Admin/);
});
test("verified password alone cannot bypass app authorization",async()=>{
  const h=setup({code:403});await flush();
  h.inputs.email.value="user@example.invalid";h.inputs.password.value="test-password";
  h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.events.length,0);assert.equal(h.requests.length,1);assert.equal(h.otpCalls.length,0);
});
test("approved routine password login does not send an email or OTP",async()=>{
  const h=setup();await flush();
  h.inputs.email.value="admin@example.invalid";h.inputs.password.value="test-password";
  h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.emails.length,1);assert.equal(h.otpCalls.length,0);assert.equal(h.events.length,1);
});
test("password reset is provider-side and does not mint AUREKA session",async()=>{
  const h=setup();await flush();
  h.inputs.email.value="admin@example.invalid";h.inputs.method.value="reset";h.inputs.method.change();
  h.sendOtp.click();await flush();
  h.inputs.password.value="new-test-password";h.inputs.otp.value="123456";
  h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.otpCalls.length,2);assert.equal(h.requests.length,0);
  assert.equal(h.inputs.method.value,"password");assert.equal(h.events.length,0);
});
test("provider sign-in rejection never sends credentials to gateway",async()=>{
  const h=setup({emailResult:{error:{code:"INVALID_EMAIL_OR_PASSWORD"}}});await flush();
  h.inputs.email.value="admin@example.invalid";h.inputs.password.value="wrong-password";
  h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.requests.length,0);assert.equal(h.events.length,0);assert.equal(h.inputs.password.value,"");
});

test("verified direct sign-in supports top-level JWT returned by SDK",async()=>{
  const h=setup({emailResult:{data:{user:{emailVerified:true},token:"root.signed.jwt"}}});await flush();
  h.inputs.email.value="admin@example.invalid";h.inputs.password.value="test-password";
  h.emailForm.submit({preventDefault(){}});await flush();
  assert.equal(h.requests.length,1);assert.equal(h.events.length,1);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer root.signed.jwt");
});


test("automatic renewal remains available after login panel unmount",async()=>{
  let verified=false;
  const h=setup({getSession:async()=>({data:verified?{user:{emailVerified:true},session:{token:"renewed.signed.jwt"}}:null})});
  await flush();h.panel.disconnectedCallback();verified=true;
  h.listeners["aureka-managed-renew"]();await flush();
  assert.equal(h.requests.length,1);
  assert.equal(h.requests[0].options.headers.Authorization,"Bearer renewed.signed.jwt");
  assert.equal(h.events.length,1);
  assert.equal(h.otpCalls.length,0);
});
test("renewal fails closed for unverified provider and after explicit signout",async()=>{
  let verified=false;
  const h=setup({getSession:async()=>({data:{user:{emailVerified:verified}}})});
  await flush();h.listeners["aureka-managed-renew"]();await flush();
  assert.equal(h.requests.length,0);assert.equal(h.events.length,0);
  h.listeners["aureka-managed-signout"]();await flush();verified=true;
  h.listeners["aureka-managed-renew"]();await flush();
  assert.equal(h.requests.length,0);assert.equal(h.events.length,0);
});
test("renewal denied by application never produces a new dashboard session",async()=>{
  let verified=false;
  const h=setup({code:403,getSession:async()=>({data:verified?{user:{emailVerified:true}}:null})});
  await flush();verified=true;
  h.listeners["aureka-managed-renew"]();await flush();
  assert.equal(h.requests.length,1);assert.equal(h.events.length,0);
});

test("legacy registration requests live rooms and validates username and room before signup",async()=>{
 const h=setup({registration:"1"});await flush();h.actions.signup.click();await flush();
 assert.equal(h.requests[0].url,"/api/v1/managed/rooms");
 h.inputs.name.value="Test User";h.inputs.email.value="user@example.invalid";h.inputs.username.value="pic.test";h.inputs.room.value="999";h.inputs.password.value="test-password-long";h.emailForm.submit({preventDefault(){}});await flush();assert.equal(h.emails.length,0);
 h.inputs.room.value="1";h.emailForm.submit({preventDefault(){}});await flush();assert.equal(h.emails.length,1);assert.equal(h.inputs.method.value,"verify");
 h.inputs.otp.value="123456";h.emailForm.submit({preventDefault(){}});await flush();const request=h.requests.find(r=>r.url.endsWith("/registration"));assert.ok(request);assert.deepEqual(JSON.parse(request.options.body),{username:"pic.test",room_id:"1"});assert.equal(h.events.length,0);assert.match(h.status.textContent,/Menunggu aktivasi/);
});
test("no phantom room list permits account signup",async()=>{const h=setup({registration:"1",roomsResponse:{rooms:[]}});await flush();h.actions.signup.click();await flush();h.inputs.email.value="user@example.invalid";h.inputs.name.value="Test User";h.inputs.username.value="pic.test";h.inputs.room.value="1";h.inputs.password.value="test-password-long";h.emailForm.submit({preventDefault(){}});await flush();assert.equal(h.emails.length,0);assert.equal(h.inputs.room.disabled,true);});

test("legacy username login preserves direct Neon browser session and Google fallback",async()=>{
 const h=setup();await flush();h.inputs.email.value="PIC.ISOLASI";h.inputs.password.value="test-password-long";h.emailForm.submit({preventDefault(){}});await flush();
 assert.equal(h.requests[0].url,"/api/v1/managed/username-login");assert.deepEqual(JSON.parse(h.requests[0].options.body),{username:"pic.isolasi",password:"test-password-long"});
 assert.equal(h.emails[0].email,"approved@example.invalid");assert.equal(h.events.length,1);assert.equal(h.otpCalls.length,0);assert.equal(h.inputs.password.value,"");
 assert.match(h.panel.markup,/Login with Google/);
});
test("username failure never attempts browser sign-in or session exchange",async()=>{
 for (const aliasCode of [401,429,503]) {const h=setup({aliasCode});await flush();h.inputs.email.value="pic.unknown";h.inputs.password.value="incorrect-password";h.emailForm.submit({preventDefault(){}});await flush();assert.equal(h.requests.length,1);assert.equal(h.emails.length,0);assert.equal(h.events.length,0);}
});

test("staff registration stays closed by default",async()=>{
 const h=setup();await flush();
 assert.equal(h.actions.signup.hidden,true);
 h.actions.signup.click();await flush();
 assert.equal(h.requests.some(r=>r.url.endsWith("/rooms")),false);
});
