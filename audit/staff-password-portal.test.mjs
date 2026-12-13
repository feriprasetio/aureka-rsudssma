import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../crates/aureka-worker/src/staff_portal/index.js', import.meta.url), 'utf8');

function harness(statuses, registration = false, pathname = '/staff-login', adminWorkspace = false, provider = 'firebase') {
  const make = () => {
    const events = new Map();
    return { hidden: true, value: '', textContent: '', disabled: false, events,
      addEventListener: (name, callback) => events.set(name, callback) };
  };
  const form = make(), email = make(), secret = make(), logout = make(), notice = make();
  const submit = make();
  const register = make();
  const verifyEmail = make();
  const workspace = make();
  const retry = make();
  const registrationEntry = make();
  const redirects = [];
  form.querySelector = () => submit;
  const doc = new Map([['#login', form], ['#email', email], ['#password', secret], ['#logout', logout], ['#notice', notice], ['#verify-email', verifyEmail], ['#register', register], ['#workspace', workspace], ['#retry', retry], ['#registration-entry', registrationEntry]]);
  const requests = [];
  const events = new Map();
  vm.runInNewContext(source, {
    document: { querySelector: key => doc.get(key) },
    addEventListener: (name, callback) => events.set(name, callback),
    location: {pathname, replace: path => redirects.push(path)},
    fetch: async (path, options) => {
      requests.push({path, options});
      const status = statuses.shift();
      return {ok: status >= 200 && status < 300, status, json: async () => ({available: true, provider, registration, admin_workspace: adminWorkspace})};
    },
  });
  return {form,email,secret,submit,verifyEmail,register,logout,notice,requests,events,workspace,redirects,retry,registrationEntry};
}

test('checked session is read once on page entry, and logout is same-origin POST', async () => {
  const h = harness([200,200,200]);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(h.form.hidden, true);
  assert.equal(h.logout.hidden, false);
  await h.logout.events.get('click')();
  assert.equal(h.logout.hidden, true);
  assert.equal(h.requests.length, 3);
  assert.equal(h.requests[0].path, '/staff-login/status');
  assert.equal(h.requests[2].path, '/api/v1/firebase/staff-logout');
  assert.equal(h.requests[2].options.method, 'POST');
  for (const {options} of h.requests) {
    assert.equal(options.credentials, 'same-origin');
    assert.equal(options.cache, 'no-store');
    assert.equal(options.redirect, 'error');
  }
});

test('a denied password request clears the field and never reports a session', async () => {
  const h = harness([200,401,429]);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
    h.email.value = 'staff@example.invalid';
  h.secret.value = 'synthetic-password';
  await h.form.events.get('submit')({preventDefault() {}});
  assert.equal(h.secret.value, '');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.match(h.notice.textContent, /Terlalu banyak/);
  assert.equal(h.requests[2].path, '/api/v1/firebase/password');
  assert.equal(h.requests[2].options.method, 'POST');
});

test('verification is explicit, same-origin, and never appears as a session', async () => {
  const h = harness([200,401,202]);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  h.email.value = 'staff@example.invalid';
  h.secret.value = 'synthetic-password';
  await h.verifyEmail.events.get('click')();
  assert.equal(h.requests.length, 3);
  assert.equal(h.requests[2].path, '/api/v1/firebase/verify-email');
  assert.equal(h.requests[2].options.method, 'POST');
  assert.equal(h.requests[2].options.credentials, 'same-origin');
  assert.equal(h.requests[2].options.redirect, 'error');
  assert.equal(h.secret.value, '');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.match(h.notice.textContent, /verifikasi email/);
});

test('inactive staff portal shows the form but disables every credential control and request', async () => {
  const h = harness([503]);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(h.form.hidden, false);
  for (const control of [h.email,h.secret,h.submit,h.verifyEmail,h.register]) assert.equal(control.disabled,true);
    h.email.value = 'staff@example.invalid';
  h.secret.value = 'synthetic-password';
  await h.form.events.get('submit')({preventDefault() {}});
  assert.equal(h.requests.length, 1);
  assert.equal(h.requests[0].path, '/staff-login/status');
  assert.match(h.notice.textContent, /Aktivasi akses staf belum selesai/);
});

test('registration creates no staff session and is opt-in', async () => {
  const h = harness([200,401,202], true);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  h.email.value = 'staff@example.invalid';
  h.secret.value = 'synthetic-password';
  await h.form.events.get('submit')({preventDefault() {}, submitter: {id:'register'}});
  assert.equal(h.requests[2].path, '/api/v1/firebase/register');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.equal(h.secret.value, '');
  assert.match(h.notice.textContent, /menunggu persetujuan/);
  assert.equal(h.register.disabled, false);
  const disabled = harness([200,401], false);
  disabled.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(disabled.register.disabled, true);
  assert.equal(disabled.submit.disabled, false);
  await disabled.form.events.get('submit')({preventDefault() {}, submitter: {id:'register'}});
  assert.equal(disabled.requests.length, 2);
});

test('admin sign-in opens the workspace, refresh checks the session, and logout returns to sign-in', async () => {
  const login = harness([200,401,200], false, '/staff-login', true);
  login.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
    login.email.value = 'staff@example.invalid';
  login.secret.value = 'synthetic-password';
  await login.form.events.get('submit')({preventDefault() {}});
  assert.deepEqual(login.redirects, ['/staff-workspace']);
  const workspace = harness([200,200,200], false, '/staff-workspace', true);
  workspace.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(workspace.workspace.hidden, false);
  await workspace.logout.events.get('click')();
  assert.equal(workspace.workspace.hidden, true);
  assert.deepEqual(workspace.redirects, ['/staff-login']);
});

test('workspace rejects non-admin session readback', async () => {
  const h = harness([200,200], false, '/staff-workspace', false);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(h.workspace.hidden, true);
  assert.deepEqual(h.redirects, ['/staff-login']);
});

 test('Supabase resend needs email only and does not send a password', async () => {
  const h = harness([200,401,202], false, '/staff-login', false, 'supabase');
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  h.email.value = 'staff@example.invalid';
  await h.verifyEmail.events.get('click')();
  assert.deepEqual(JSON.parse(h.requests[2].options.body), {email:'staff@example.invalid'});
  assert.equal(h.logout.hidden, true);
  assert.equal(h.registrationEntry.hidden, true);
});

test('unavailable portal can retry without transmitting credentials', async () => {
  const h = harness([503,200,401], false, '/staff-login', false, 'supabase');
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(h.retry.hidden, false);
  await h.retry.events.get('click')();
  assert.equal(h.retry.hidden, true);
  assert.equal(h.submit.disabled, false);
  assert.deepEqual(h.requests.map(r => r.path), ['/staff-login/status','/staff-login/status','/api/v1/firebase/staff-session']);
});
