import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../crates/aureka-worker/src/staff_portal/index.js', import.meta.url), 'utf8');

function harness(statuses, registration = false) {
  const make = () => {
    const events = new Map();
    return { hidden: true, value: '', textContent: '', disabled: false, events,
      addEventListener: (name, callback) => events.set(name, callback) };
  };
  const form = make(), email = make(), secret = make(), logout = make(), notice = make();
  const submit = make();
  form.querySelector = () => submit;
  const doc = new Map([['#login', form], ['#email', email], ['#password', secret], ['#logout', logout], ['#notice', notice], ['#verify-email', make()], ['#register', make()]]);
  const requests = [];
  const events = new Map();
  vm.runInNewContext(source, {
    document: { querySelector: key => doc.get(key) },
    addEventListener: (name, callback) => events.set(name, callback),
    fetch: async (path, options) => {
      requests.push({path, options});
      const status = statuses.shift();
      return {ok: status >= 200 && status < 300, status, json: async () => ({registration})};
    },
  });
  return {form,email,secret,logout,notice,requests,events};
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
  await h.form.events.get('submit')({preventDefault() {}, submitter: {id: 'verify-email'}});
  assert.equal(h.requests.length, 3);
  assert.equal(h.requests[2].path, '/api/v1/firebase/verify-email');
  assert.equal(h.requests[2].options.method, 'POST');
  assert.equal(h.requests[2].options.credentials, 'same-origin');
  assert.equal(h.requests[2].options.redirect, 'error');
  assert.equal(h.secret.value, '');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.match(h.notice.textContent, /verifikasi dari Firebase/);
});

test('inactive staff portal does not collect credentials or attempt sign-in', async () => {
  const h = harness([503]);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(h.form.hidden, true);
  await h.form.events.get('submit')({preventDefault() {}});
  assert.equal(h.requests.length, 1);
  assert.equal(h.requests[0].path, '/staff-login/status');
  assert.match(h.notice.textContent, /Aktivasi akses staf belum selesai/);
});

test('registration creates no staff session and is opt-in', async () => {
  const h = harness([200,401,202], true);
  h.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  await h.form.events.get('submit')({preventDefault() {}, submitter: {id:'register'}});
  assert.equal(h.requests[2].path, '/api/v1/firebase/register');
  assert.equal(h.form.hidden, false);
  assert.equal(h.logout.hidden, true);
  assert.equal(h.secret.value, '');
  assert.match(h.notice.textContent, /menunggu persetujuan/);
  const disabled = harness([200,401], false);
  disabled.events.get('pageshow')();
  await new Promise(resolve => setImmediate(resolve));
  await disabled.form.events.get('submit')({preventDefault() {}, submitter: {id:'register'}});
  assert.equal(disabled.requests.length, 2);
});
