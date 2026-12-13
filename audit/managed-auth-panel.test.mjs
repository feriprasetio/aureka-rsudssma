import { readFileSync } from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
import test from "node:test";

const source = readFileSync(new URL("../apps/web/managed-auth/panel.js", import.meta.url), "utf8")
  .replace(/^import .*createAuthClient.*\n/m, "");
const flush = () => new Promise(resolve => setImmediate(resolve));

function setup({href="https://aureka-rsudssma.pages.dev/#native-session", getSession=async()=>({data:null}), code=200}={}) {
  const requests=[], social=[], timers=new Map();
  let init=0, tokens=0, signouts=0, id=0, Panel;
  const login={}, logout={hidden:true,addEventListener(name,fn){this[name]=fn;}};
  const status={textContent:""}, session={hidden:true,textContent:""};
  const form={querySelector:s=>s==='[type="submit"]'?login:logout,addEventListener(name,fn){this[name]=fn;}};
  class Element {
    isConnected=true;
    markup="";
    set innerHTML(v){this.markup=v;}
    querySelector(s){return !this.markup?null:s==="form"?form:s==="[role=status]"?status:session;}
    replaceChildren(){this.markup="";}
  }
  vm.runInNewContext(source,{
    location:new URL(href),AUREKA_NEON_AUTH_URL:"https://fixture.invalid/auth",
    createAuthClient:()=>{init++;return {
      getSession,token:async()=>{tokens++;return {data:{token:"aaa.bbb.ccc"}};},
      signIn:{social:async v=>{social.push(v);return {data:{}};}},
      signOut:async()=>{signouts++;return {data:{}};}
    };},HTMLElement:Element,customElements:{define:(_,ctor)=>{Panel=ctor;}},
    AbortSignal,fetch:async(url,options)=>{requests.push({url,options});return {status:code,ok:code===200,json:async()=>({role_code:"fixture"})};},
    setTimeout:fn=>{timers.set(++id,fn);return id;},clearTimeout:i=>timers.delete(i)
  });
  const panel=new Panel();panel.connectedCallback();
  return {panel,form,logout,status,session,requests,social,timers,calls:()=>({init,tokens,signouts})};
}

test("only Google login, fixed callback and no password or OTP fields",async()=>{
  const h=setup();await flush();
  assert.match(h.panel.markup,/Login with Google/);
  assert.doesNotMatch(h.panel.markup,/<input|OTP|password/i);
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.social.length,1);
  assert.equal(h.social[0].provider,"google");
  assert.equal(h.social[0].callbackURL,"https://aureka-rsudssma.pages.dev/#native-session");
});

test("verified provider identity is checked by same-origin Worker but does not open workspace",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}})});await flush();
  assert.equal(h.requests.length,1);
  assert.equal(h.requests[0].url,"/api/v1/managed/session");
  assert.equal(h.requests[0].options.credentials,"omit");
  assert.equal(h.requests[0].options.redirect,"error");
  assert.equal(h.session.hidden,false);
  assert.match(h.session.textContent,/workspace belum aktif/);
  h.logout.click();await flush();
  assert.equal(h.calls().signouts,1);
  assert.equal(h.session.hidden,true);
  assert.equal(h.timers.size,0);
});

test("denied identity receives no application access",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:true}}}),code:403});await flush();
  assert.equal(h.session.hidden,true);
  assert.match(h.status.textContent,/belum memiliki akses/);
});

test("unverified identity does not fetch a token",async()=>{
  const h=setup({getSession:async()=>({data:{user:{emailVerified:false}}})});await flush();
  assert.equal(h.calls().tokens,0);
  assert.equal(h.requests.length,0);
});

test("no provider initialization on GitHub or preview",async()=>{
  const h=setup({href:"https://feriprasetio.github.io/aureka-rsudssma/"});await flush();
  assert.equal(h.calls().init,0);
  assert.equal(h.panel.markup,"");
});

test("disconnect during provider lookup stops token retrieval",async()=>{
  let resolve;
  const h=setup({getSession:()=>new Promise(r=>{resolve=r;})});
  h.panel.isConnected=false;h.panel.disconnectedCallback();
  resolve({data:{user:{emailVerified:true}}});await flush();
  assert.equal(h.calls().tokens,0);
  assert.equal(h.timers.size,0);
});
