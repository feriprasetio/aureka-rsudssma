import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, copyFileSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';

const sections = [
  'functional_parity', 'security', 'production_data_reconciliation',
  'performance', 'rollback', 'uat', 'production_cutover_approval',
];
const hash = s => createHash('sha256').update(s).digest('hex');

function fixture(t, options) {
  const dir = mkdtempSync(join(tmpdir(), 'aureka-release-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const write = (path, value) => writeFileSync(join(dir, path), value);
  const git = (...args) => execFileSync('git', ['-C', dir, ...args], { encoding: 'utf8' }).trim();
  mkdirSync(join(dir, 'audit'));
  mkdirSync(join(dir, 'release'));
  copyFileSync(new URL('./check-production-release.mjs', import.meta.url), join(dir, 'audit/check-production-release.mjs'));
  write('migration-state.json', '{"release_allowed":false}');
  write('app.txt', 'candidate');
  git('init', '-q');
  git('config', 'user.email', 'release-fixture@example.invalid');
  git('config', 'user.name', 'Release fixture');
  git('add', '.');
  git('commit', '-qm', 'candidate');
  const candidate = git('rev-parse', 'HEAD');
  const evidence = Object.fromEntries(sections.map(k =>
    [k, { result: 'pass', candidate_sha: candidate, reference: 'synthetic fixture only' }]));
  if (options.staleEvidence) evidence.uat.candidate_sha = 'a'.repeat(40);
  if (options.missingEvidence) delete evidence.uat;
  write('migration-state.json', JSON.stringify({
    release_allowed: !options.disabled, production_release_evidence: evidence,
  }));
  if (!options.noMarker) write('release/production-approved.json', JSON.stringify({
    schema_version: 1,
    candidate_sha: options.staleMarker ? 'b'.repeat(40) : candidate,
    artifacts: { pages_sha256: hash('pages bytes'), worker_sha256: hash('worker bytes') },
  }));
  if (options.sourceChange) write('app.txt', 'changed');
  git('add', '.');
  git('commit', '-qm', 'synthetic release marker');
  if (options.dirtyCheckout) write('app.txt', 'uncommitted change');
  write('pages.tar', options.badDigest ? 'wrong bytes' : 'pages bytes');
  write('worker.wasm', 'worker bytes');
  return spawnSync(process.execPath, [join(dir, 'audit/check-production-release.mjs')], {
    encoding: 'utf8',
    env: {
      ...process.env,
      AUREKA_RELEASE_PAGES_ARTIFACT: options.noArtifact ? '' : join(dir, 'pages.tar'),
      AUREKA_RELEASE_WORKER_ARTIFACT: join(dir, 'worker.wasm'),
    },
  });
}

test('synthetic, exact-parent evidence and matching payloads pass', t => {
  const run = fixture(t, {});
  assert.equal(run.status, 0, run.stderr);
  assert.match(run.stdout, /exact artifact digests verified/);
});
for (const [label, options, reason] of [
  ['release disabled', { disabled: true }, /blocked/],
  ['missing marker', { noMarker: true }, /Cannot read committed release record/],
  ['stale marker', { staleMarker: true }, /first parent/],
  ['stale gate evidence', { staleEvidence: true }, /not evidenced.*uat/],
  ['missing gate evidence', { missingEvidence: true }, /not evidenced.*uat/],
  ['tracked source change', { sourceChange: true }, /only additionally update/],
  ['dirty checkout', { dirtyCheckout: true }, /Tracked checkout differs/],
  ['mismatching payload', { badDigest: true }, /not equal to approved SHA-256/],
  ['missing payload', { noArtifact: true }, /Missing artifact file/],
]) {
  test('fails closed for ' + label, t => {
    const run = fixture(t, options);
    assert.equal(run.status, 1, run.stdout);
    assert.match(run.stderr, reason);
  });
}
