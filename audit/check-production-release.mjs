// Fail closed: validation only. No provider calls, writes or deployment.
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

const repository = fileURLToPath(new URL('../', import.meta.url));
const markerFile = 'release/production-approved.json';
const stateFile = 'migration-state.json';
const required = [
  'functional_parity', 'security', 'production_data_reconciliation',
  'performance', 'rollback', 'uat', 'production_cutover_approval',
];
const sha = /^[0-9a-f]{40}$/;
const sha256 = /^[0-9a-f]{64}$/;

function requireRelease(condition, reason) {
  if (!condition) throw new Error(reason);
}

function git(...args) {
  const out = spawnSync('git', ['-C', repository, ...args], { encoding: 'utf8' });
  requireRelease(out.status === 0, 'Cannot verify complete Git checkout and release parent');
  return out.stdout.trimEnd();
}

function json(path) {
  try {
    return JSON.parse(git('show', 'HEAD:' + path));
  } catch {
    throw new Error('Cannot read committed release record: ' + path);
  }
}

async function verifyArtifact(path, expected, name) {
  requireRelease(typeof expected === 'string' && sha256.test(expected), 'Invalid approved digest: ' + name);
  requireRelease(Boolean(path), 'Missing artifact file for digest verification: ' + name);
  try {
    const details = await stat(path);
    requireRelease(details.isFile() && details.size > 0, 'Not a nonempty regular file');
    const hash = createHash('sha256');
    for await (const bytes of createReadStream(path)) hash.update(bytes);
    requireRelease(hash.digest('hex') === expected, 'Digest mismatch');
  } catch {
    throw new Error('Artifact unavailable or not equal to approved SHA-256: ' + name);
  }
}

try {
  const state = json(stateFile);
  requireRelease(state.release_allowed === true, 'Production release blocked by migration-state.json');

  const marker = json(markerFile);
  requireRelease(marker?.schema_version === 1, 'Unknown production approval schema');
  const candidate = marker.candidate_sha;
  requireRelease(typeof candidate === 'string' && sha.test(candidate), 'Invalid production candidate SHA');
  requireRelease(git('rev-parse', '--verify', 'HEAD^1') === candidate, 'Candidate must be the release commit first parent');
  requireRelease(git('status', '--porcelain', '--untracked-files=no') === '', 'Tracked checkout differs from the release commit');
  const relayFiles = git('diff', '--no-renames', '--name-only', '-z', candidate, 'HEAD').split('\0').filter(Boolean);
  requireRelease(
    relayFiles.includes(markerFile) && relayFiles.every(path => path === markerFile || path === stateFile),
    'Release commit must change the approval marker and may only additionally update migration state',
  );

  const evidence = state.production_release_evidence ?? {};
  for (const name of required) {
    const item = evidence[name];
    requireRelease(
      item?.result === 'pass' && item.candidate_sha === candidate &&
      typeof item.reference === 'string' && Boolean(item.reference.trim()),
      'Production gate not evidenced for this candidate: ' + name,
    );
  }
  await verifyArtifact(process.env.AUREKA_RELEASE_PAGES_ARTIFACT, marker.artifacts?.pages_sha256, 'Pages');
  await verifyArtifact(process.env.AUREKA_RELEASE_WORKER_ARTIFACT, marker.artifacts?.worker_sha256, 'Worker');
  console.log('Recorded release gates and exact artifact digests verified for ' + candidate +
    '; independent approval and deployment of these same bytes are still required.');
} catch (error) {
  console.error(error?.message ?? 'Invalid production evidence');
  process.exitCode = 1;
}
