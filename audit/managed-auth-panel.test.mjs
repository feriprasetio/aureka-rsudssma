import { readFileSync } from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
import test from "node:test";

const source = readFileSync(new URL("../apps/web/managed-auth/panel.js", import.meta.url), "utf8")
  .replace(/^import .*createAuthClient.*\n/m, "");
const flush = () => new Promise(resolve => setImmediate(resolve));

function setup({getSession} = {}) {
  let tokenCalls = 0, fetchCalls = 0, loginCalls = 0, id = 0;
  const timers = new Map();
  const fields = {
    email: {value: "", checkValidity: () => true},
    password: {value: "", autocomplete: "current-password"},
    code: {value: ""}
  };
  const status = {textContent: ""}, session = {textContent: "", hidden:true};
  const buttons = Object.fromEntries(["sendCode","verify","forgot","reset","refresh","logout"].map(action => [action,{
    dataset:{action}, disabled:false, hidden:false,
    addEventListener(name, fn){this[name]=fn;}
  }]));
  const form = {
    elements:{namedItem:name=>fields[name]},
    contains:()=>false,
    querySelectorAll:()=>Object.values(buttons),
    addEventListener(name,fn){this[name]=fn;}
  };
  class Element {
    isConnected = true;
    markup = "";
    set innerHTML(value){this.markup=value;}
    querySelector(selector) {
      if (!this.markup) return null;
      if(selector==="form") return form;
      if(selector==="[role=status]") return status;
      if(selector==="[data-session]") return session;
      if(selector==='[data-action="reset"]') return buttons.reset;
      return null;
    }
    replaceChildren(){this.markup="";}
  }
  let Panel;
  const auth = {
    getSession: getSession || (async()=>({data:{user:{emailVerified:true}}})),
    token:async()=>{tokenCalls++;return {data:{token:"aaa.bbb.ccc"}};},
    signIn:{email:async()=>{loginCalls++;return {data:{}};}},
    signOut:async()=>({data:{}})
  };
  vm.runInNewContext(source,{
    createAuthClient:()=>auth, AUREKA_NEON_AUTH_URL:"https://fixture.invalid/auth",
    AUREKA_API_ORIGIN:"https://aureka-rsudssma.pages.dev",
    HTMLElement:Element, customElements:{define:(_name,ctor)=>{Panel=ctor;}},
    location:{origin:"https://aureka-rsudssma.pages.dev",href:"https://aureka-rsudssma.pages.dev/"},
    URL, history:{replaceState(){}}, document:{activeElement:null},
    FormData:class {get(name){return fields[name]?.value ?? null;}},
    AbortSignal,
    fetch:async()=>{fetchCalls++;return {ok:true,json:async()=>({role_code:"fixture"})};},
    setTimeout:fn=>{timers.set(++id,fn);return id;},
    clearTimeout:key=>{timers.delete(key);}
  });
  const panel = new Panel();
  panel.connectedCallback();
  return {panel,form,fields,buttons,status,session,timers,
    calls:()=>({tokenCalls,fetchCalls,loginCalls})};
}

test("closed enrollment and manual refresh preserve entered password",async()=>{
  const h=setup();await flush();
  assert.doesNotMatch(h.panel.markup,/data-action="register"|name="name"/);
  assert.equal(h.session.hidden,false);
  h.fields.password.value="synthetic-input";
  h.buttons.refresh.click();await flush();
  assert.equal(h.fields.password.value,"synthetic-input");
  assert.equal(h.calls().fetchCalls,2);
});
test("local login validation retains password without sending it",async()=>{
  const h=setup();await flush();
  h.fields.password.value="synthetic-input";
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.fields.password.value,"synthetic-input");
  assert.equal(h.calls().loginCalls,0);
});
test("background refresh defers while typing, then resumes",async()=>{
  const h=setup();await flush();
  h.fields.password.value="synthetic-input";
  let callback=[...h.timers.values()][0];assert.equal(typeof callback,"function");
  callback();await flush();
  assert.equal(h.calls().fetchCalls,1);
  assert.equal(h.fields.password.value,"synthetic-input");
  h.fields.password.value="";
  callback=[...h.timers.values()][0];callback();await flush();
  assert.equal(h.calls().fetchCalls,2);
});
test("disconnection during provider lookup prevents token and backend fetch",async()=>{
  let resolve;
  const pending=new Promise(r=>{resolve=r;});
  const h=setup({getSession:()=>pending});
  h.panel.isConnected=false;h.panel.disconnectedCallback();
  resolve({data:{user:{emailVerified:true}}});await flush();
  assert.equal(h.calls().tokenCalls,0);
  assert.equal(h.calls().fetchCalls,0);
  assert.equal(h.timers.size,0);
});
