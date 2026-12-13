import { readFileSync } from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
import test from "node:test";

const source = readFileSync(new URL("../apps/web/managed-auth/panel.js", import.meta.url), "utf8")
  .replace(/^import .*createAuthClient.*\n/m, "");
const flush = () => new Promise(resolve => setImmediate(resolve));

function setup({getSession, verifyEmail, loginOtp, sendOtp, href = "https://aureka-rsudssma.pages.dev/"} = {}) {
  let tokenCalls = 0, fetchCalls = 0, loginCalls = 0, id = 0;
  const timers = new Map();
  const location = new URL(href);
  const requests = [], navigation = [];
  let authInitCalls = 0, resetCalls = 0;
  const fields = {
    email: {value: "", checkValidity: () => true},
    password: {value: "", autocomplete: "current-password"},
    code: {value: ""}
  };
  const status = {textContent: ""}, session = {textContent: "", hidden:true};
  const buttons = Object.fromEntries(["sendLoginCode","loginOtp","sendCode","verify","forgot","reset","refresh","logout"].map(action => [action,{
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
    getSession: getSession || (async()=>({data:{user:{emailVerified:true,email:"synthetic@example.invalid"}}})),
    token:async()=>{tokenCalls++;return {data:{token:"aaa.bbb.ccc"}};},
    signIn:{email:async()=>{loginCalls++;return {data:{}};},emailOtp:loginOtp || (async()=>({data:{}}))},
    signOut:async()=>({data:{}}),
    emailOtp: {verifyEmail: verifyEmail || (async()=>({data:{}})),sendVerificationOtp:sendOtp || (async()=>({data:{}}))},
    resetPassword: async()=>{resetCalls++;return {data:{}};}
  };
  vm.runInNewContext(source,{
    createAuthClient:()=>{authInitCalls++;return auth;}, AUREKA_NEON_AUTH_URL:"https://fixture.invalid/auth",
    AUREKA_API_ORIGIN:"https://not-the-app.invalid",
    HTMLElement:Element, customElements:{define:(_name,ctor)=>{Panel=ctor;}},
    location, window:{dispatchEvent(event){navigation.push(event.type);}}, Event,
    URL, history:{replaceState(_state,_title,url){location.href=url.href;}}, document:{activeElement:null},
    FormData:class {get(name){return fields[name]?.value ?? null;}},
    AbortSignal,
    fetch:async(url, options)=>{fetchCalls++;requests.push({url,options});return {ok:true,json:async()=>({role_code:"fixture"})};},
    setTimeout:fn=>{timers.set(++id,fn);return id;},
    clearTimeout:key=>{timers.delete(key);}
  });
  const panel = new Panel();
  panel.connectedCallback();
  return {panel,form,fields,buttons,status,session,timers,location,requests,navigation,
    calls:()=>({tokenCalls,fetchCalls,loginCalls,authInitCalls,resetCalls})};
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

test("email login does not initialize on GitHub or preview origin",async()=>{
  const h=setup({href:"https://feriprasetio.github.io/aureka-rsudssma/?token=synthetic"});
  await flush();
  assert.equal(h.panel.markup,"");
  assert.equal(h.calls().authInitCalls,0);
  assert.equal(h.calls().fetchCalls,0);
  assert.deepEqual(h.navigation,[]);
});

test("email sign-in confirms app identity only through the same-origin Worker proxy",async()=>{
  const h=setup({href:"https://aureka-rsudssma.pages.dev/#native-session"});
  await flush();
  h.fields.email.value="synthetic@example.invalid";
  h.fields.password.value="synthetic-not-a-real-credential";
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.calls().loginCalls,1);
  assert.equal(h.fields.password.value,"");
  assert.equal(h.requests.at(-1).url,"/api/v1/managed/session");
  assert.equal(h.requests.at(-1).options.mode,"same-origin");
  assert.equal(h.requests.at(-1).options.redirect,"error");
  assert.match(h.session.textContent,/Akses workspace melalui email belum tersedia/);
});

test("root recovery callback mounts on the login hash and removes callback parameters",async()=>{
  const h=setup({href:"https://aureka-rsudssma.pages.dev/?token=synthetic"});
  await flush();
  assert.deepEqual(h.navigation,["hashchange"]);
  assert.equal(h.location.hash,"#native-session");
  assert.equal(h.location.search,"");
  assert.equal(h.buttons.reset.hidden,false);
  assert.equal(h.calls().tokenCalls,0);
  h.fields.password.value="synthetic-not-a-real-credential";
  h.form.submit({preventDefault(){}});await flush();
  assert.equal(h.calls().resetCalls,1);
  assert.equal(h.buttons.reset.hidden,true);
});

test("verified email refreshes only the matching provider account without opening workspace", async () => {
  for (const matching of [true, false]) {
    let verified = false;
    const h = setup({
      getSession: async () => ({data: verified ? {user: {emailVerified: true, email: matching ? "staff@example.invalid" : "other@example.invalid"}} : null}),
      verifyEmail: async () => { verified = true; return {data: {}}; },
    });
    await flush();
    h.fields.email.value = "staff@example.invalid";
    h.fields.code.value = "000000";
    h.buttons.verify.click();
    await flush();
    assert.equal(h.fields.code.value, "");
    assert.equal(h.calls().fetchCalls, matching ? 1 : 0);
    assert.equal(h.session.hidden, !matching);
    assert.match(h.status.textContent, /Email.*terverifikasi/);
    assert.deepEqual(h.navigation, []);
  }
});


test("OTP sign-in and verification email use distinct purposes", async () => {
  const sent = [];
  const h = setup({getSession: async () => ({data:null}),sendOtp:async request=>{sent.push(request.type);return {data:{}};}});
  await flush();
  h.fields.email.value = "staff@example.invalid";
  h.fields.code.value = "123456";
  h.buttons.sendLoginCode.click();await flush();
  assert.equal(h.fields.code.value,"");
  h.buttons.sendCode.click();await flush();
  assert.deepEqual(sent,["sign-in","email-verification"]);
  assert.equal(h.calls().fetchCalls,0);
});
test("OTP login only confirms a matching verified provider account", async () => {
  for (const matching of [true,false]) {
    let signedIn=false, otpCalls=0;
    const h=setup({getSession:async()=>({data:signedIn?{user:{emailVerified:true,email:matching?"staff@example.invalid":"other@example.invalid"}}:null}),loginOtp:async request=>{otpCalls++;assert.equal(request.otp,"123456");signedIn=true;return {data:{}};}});
    await flush();
    h.fields.email.value="staff@example.invalid";
    h.fields.code.value="not-a-code";h.buttons.loginOtp.click();await flush();
    assert.equal(otpCalls,0);
    h.fields.code.value="123456";h.buttons.loginOtp.click();await flush();
    assert.equal(otpCalls,1);
    assert.equal(h.fields.code.value,"");
    assert.equal(h.calls().fetchCalls,matching?1:0);
    assert.equal(h.session.hidden,!matching);
  }
});
