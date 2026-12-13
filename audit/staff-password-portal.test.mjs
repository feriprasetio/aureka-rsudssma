import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../crates/aureka-worker/src/staff_portal/index.js', import.meta.url), 'utf8');

function harness(statuses, pathname = '/staff-login', adminWorkspace = false) {
  const make = () => {
    const events = new Map();
    return { hidden: true, value: '', textContent: '', disabled: false, events,
      addEventListener: (name, callback) => events.set(name, callback) };
  };
  const form = make(), email = make(), secret = make(), logout = make(), notice = make();
  const submit = make();
  const workspace = make();
  form.querySelector = () => submit;
  const doc = new Map([['#login', form], ['#email', email], ['#password', secret], ['#logout', logout], ['#notice', notice], ['#verify-email', make()], ['#workspace', workspace]]);
  const requests = [];
  const events = new Map();
  const redirects = [];
  vm.runInNewContext(source, {
    document: { querySelector: key => doc.get(key) },
    addEventListener: (name, callback) => events.set(name, callback),
    location: {pathname, replace: path => redirects.push(path)},
    fetch: async (path, options) => {
      requests.push({path, options});
      const status = statuses.shift();
      return {ok: status >= 200 && status < 300, status, json: async () => ({admin_workspace: adminWorkspace})};
    },
  });
  return {form,email,secret,logout,notice,requests,events,workspace,redirects};
}

test('checked session is read once on page entry, and logout is same-origin POST', async () => {
  const h = harness([200,200]);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(h.form.hidden, true);
  assert.equal(h.logout.hidden, false);
  await h.logout.events.get('click')();
  assert.equal(h.logout.hidden, true);
  assert.equal(h.requests.length, 2);
  assert.equal(h.requests[1].path, '/api/v1/firebase/staff-logout');
  assert.equal(h.requests[1].options.method, 'POST');
  for (const {options} of h.requests) {
    assert.equal(options.credentials, 'same-origin');
    assert.equal(options.cache, 'no-store');
    assert.equal(options.redirect, 'error');
  }
});

test('admin sign-in opens the workspace, refresh checks the session, and logout returns to sign-in', async () => {
  const login = harness([200], '/staff-login', true);
  await login.form.events.get('submit')({preventDefault() {}});
  assert.deepEqual(login.redirects, ['/staff-workspace']);
  const workspace = harness([200, 200, 401], '/staff-workspace', true);
  workspace.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(workspace.workspace.hidden, false);
  await workspace.logout.events.get('click')();
  assert.equal(workspace.workspace.hidden, true);
  assert.deepEqual(workspace.redirects, ['/staff-login']);
  workspace.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(workspace.workspace.hidden, true);
});

test('a denied password request clears the field and never reports a session', async () => {
  const h = harness([429]);
  await h.form.events.get('submit')({preventDefault() {}});
  assert.equal(h.secret.value, '');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.match(h.notice.textContent, /Terlalu banyak/);
  assert.equal(h.requests[0].path, '/api/v1/firebase/password');
  assert.equal(h.requests[0].options.method, 'POST');
});

test('verification is explicit, same-origin, and never appears as a session', async () => {
  const h = harness([202]);
  await h.form.events.get('submit')({preventDefault() {}, submitter: {id: 'verify-email'}});
  assert.equal(h.requests.length, 1);
  assert.equal(h.requests[0].path, '/api/v1/firebase/verify-email');
  assert.equal(h.requests[0].options.method, 'POST');
  assert.equal(h.requests[0].options.credentials, 'same-origin');
  assert.equal(h.requests[0].options.redirect, 'error');
  assert.equal(h.secret.value, '');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.match(h.notice.textContent, /verifikasi dari Firebase/);
});
