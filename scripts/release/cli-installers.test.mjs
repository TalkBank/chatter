import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { admitInstallerInputs, cliInstallers } from './cli-installers.mjs';
const manifest = { announcement_tag: 'v1.2.3', releases: [{ app_name: 'talkbank-chatter', app_version: '1.2.3' }] };

test('staging preserves only canonical producer bytes without settings bridges', t => {
  const root = mkdtempSync(join(tmpdir(), 'cli-installers-'));
  t.after(() => rmSync(root, { recursive: true }));
  const source = join(root, 'source'), target = join(root, 'target');
  mkdirSync(source); mkdirSync(target);
  for (const name of cliInstallers) writeFileSync(join(source, name), `producer bytes: ${name}`);
  const admitted = admitInstallerInputs(manifest);
  admitted.stage(source, target);
  assert.deepEqual(readdirSync(target).sort(), [...cliInstallers].sort());
  for (const name of cliInstallers) assert.deepEqual(readFileSync(join(source, name)), readFileSync(join(target, name)));
  admitted.present(target);
  assert.throws(() => admitted.stage(source, target), /retained installer/);
});

test('missing, ambiguous or cross-version release plans refuse input admission', () => {
  for (const plan of [{}, { ...manifest, announcement_tag: 'v1.2.2' },
    { ...manifest, releases: [] }, { ...manifest, releases: [...manifest.releases, ...manifest.releases] }]) {
    assert.throws(() => admitInstallerInputs(plan));
  }
});

test('presence evidence refuses a missing or empty installer', t => {
  const root = mkdtempSync(join(tmpdir(), 'cli-installers-'));
  t.after(() => rmSync(root, { recursive: true }));
  const admitted = admitInstallerInputs(manifest);
  // Nothing staged yet: both files are missing.
  assert.throws(() => admitted.present(root));
  writeFileSync(join(root, cliInstallers[0]), 'producer bytes');
  writeFileSync(join(root, cliInstallers[1]), '');
  assert.throws(() => admitted.present(root), /empty CLI installer/);
});
