import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import vm from "node:vm";
const source=readFileSync(new URL("../apps/web/managed-auth/supabase-panel.js",import.meta.url),"utf8");
const session={access_token:"a".repeat(64),expires_in:240,session:{must_change_password:false}};
function setup({href="https://feriprasetio.github.io/aureka-rsudssma/",status=200,payload=session,usernameEnabled="0"}={}){
  let Panel;const requests=[],events=[];
  const el=()=>({value:"",type:"password",focus(){},setAttribute(){},addEventListener(n,f){this[n]=f;}});
  const email=el(),password=el(),toggle=el(),change=el(),submit=el(),notice=el();
  const form={querySelector:s=>s.includes('name="email"')?email:s.includes('name="password"')?password:s.includes("toggle-password")?toggle:s.includes("switch-account")?change:submit,setAttribute(){},addEventListener(n,f){this[n]=f;}};
  class Element{markup="";isConnected=true;set innerHTML(s){this.markup=s;}querySelector(s){return !this.markup?null:s==="form"?form:notice;}replaceChildren(){this.markup="";}}
  const window={dispatchEvent:e=>events.push(e)};window.top=window.self=window;
  vm.runInNewContext(source,{location:new URL(href),AUREKA_API_ORIGIN:"https://aureka-github-auth.feri-prasetio.workers.dev",AUREKA_SUPABASE_USERNAME_ENABLED:usernameEnabled,window,HTMLElement:Element,customElements:{define:(_,x)=>Panel=x},CustomEvent:class{constructor(type,init){this.type=type;this.detail=init.detail;}},AbortSignal,fetch:async(url,options)=>{requests.push({url,options});return {ok:status===200,status,json:async()=>payload};}});
  const panel=new Panel();panel.connectedCallback();
  return {panel,email,password,form,toggle,change,notice,requests,events};
}
test("Supabase login sends only credentials to the fixed Worker and emits opaque session",async()=>{
  const h=setup({usernameEnabled:"1"});h.email.value="pic.unit";h.password.value="test-password";
  await h.form.submit({preventDefault(){}});
  assert.match(h.panel.markup,/Username atau email/);
  assert.match(h.panel.markup,/Kata sandi/);
  assert.equal(h.requests[0].url,"https://aureka-github-auth.feri-prasetio.workers.dev/api/v1/managed/supabase-login");
  assert.equal(h.requests[0].options.credentials,"omit");
  assert.deepEqual(JSON.parse(h.requests[0].options.body),{email:"pic.unit",password:"test-password"});
  assert.equal(h.password.value,"");
  assert.equal(h.events[0].type,"aureka-managed-session");
  assert.deepEqual(JSON.parse(h.events[0].detail),session);
});
test("denial, oversized expiry and unrelated GitHub path fail closed",async()=>{
  for(const h of [setup({status:401}),setup({payload:{...session,expires_in:301}})]){
    h.email.value="test@example.invalid";h.password.value="test-password";
    await h.form.submit({preventDefault(){}});
    assert.equal(h.events.length,0);
    assert.equal(h.password.value,"");
  }
  const h=setup({href:"https://feriprasetio.github.io/other-project/"});
  assert.equal(h.panel.markup,"");assert.equal(h.requests.length,0);
});

test("default email-only form rejects username locally and accepts email",async()=>{
  const h=setup();
  assert.match(h.panel.markup,/<label>Email<input name="email" type="email"/);
  assert.doesNotMatch(h.panel.markup,/Username atau email/);
  h.email.value="pic.unit";h.password.value="test-password";
  await h.form.submit({preventDefault(){}});
  assert.equal(h.requests.length,0);
  h.email.value="test@example.invalid";
  await h.form.submit({preventDefault(){}});
  assert.equal(h.requests.length,1);
  assert.equal(h.events.length,1);
});

test("signup requires a long password, clears it and never emits a session", async()=>{
  const h=setup({payload:{accepted:true}});
  h.change.click();
  h.email.value="signup@example.invalid";
  h.password.value="short";
  await h.form.submit({preventDefault(){}});
  assert.equal(h.requests.length,0);
  h.password.value="synthetic-long-password";
  await h.form.submit({preventDefault(){}});
  assert.equal(h.requests[0].url,"https://aureka-github-auth.feri-prasetio.workers.dev/api/v1/managed/supabase-signup");
  assert.equal(h.events.length,0);
  assert.equal(h.password.value,"");
  assert.match(h.notice.textContent,/verifikasi akun/);
});

const bridge=readFileSync(new URL("../apps/web/managed-auth/session-handoff.js",import.meta.url),"utf8");
function handoff(){
  let receive,now=1000;
  const scope="https://feriprasetio.github.io/aureka-rsudssma/";
  const self={registration:{scope},addEventListener(type,fn){assert.equal(type,"message");receive=fn;}};
  vm.runInNewContext(bridge,{self,URL,Date:{now:()=>now},setTimeout(){}});
  const key="00000000-0000-4000-8000-000000000001";
  function send(action,source={},fields={}){
    let response;
    receive({source:{id:action,type:"window",frameType:"top-level",url:scope+"#/dashboard",...source},
      data:{action,key,session,expires:241000,...fields},ports:[{postMessage:value=>response=value}]});
    return response;
  }
  return {send,tick:ms=>now+=ms};
}
test("reload handoff is scoped to a new document of one entry, consumed once and short lived",()=>{
  const h=handoff();
  h.send("leave");
  assert.equal(h.send("resume",{}, {key:"a".repeat(36)}),null);
  assert.equal(h.send("resume",{frameType:"nested"}),undefined);
  assert.equal(h.send("resume",{url:"https://feriprasetio.github.io/other/"}),undefined);
  assert.equal(h.send("resume").expires,241000);
  assert.equal(h.send("resume"),null);
  h.send("leave");
  h.tick(21000);
  assert.equal(h.send("resume"),null);
  h.send("leave");
  assert.equal(h.send("resume",{id:"leave"}),null);
});
test("handoff does not admit expired, overlong or unverified credential shapes",()=>{
  const h=handoff();
  for(const data of [{expires:1000},{expires:302000},{session:{...session,access_token:"invalid"}},
    {session:{...session,session:{must_change_password:true}}}]){
    h.send("leave",{},data);
    assert.equal(h.send("resume"),null);
  }
  assert.doesNotMatch(bridge,/localStorage|sessionStorage|indexedDB|caches\.|fetch\(/);
});
