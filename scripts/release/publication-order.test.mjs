import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, rmSync,
  symlinkSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cliInstallers } from './cli-installers.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));

// Use the same YAML loader as the CI gate so this fixture executes the real
// workflow steps and can check where the generated workflow joins the builds.
function readWorkflows(files) {
  const reader = `
import importlib.util, json, sys
from pathlib import Path
spec = importlib.util.spec_from_file_location('gate_sync', sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
print(json.dumps([module._load_yaml(Path(file).read_text(encoding='utf-8')) for file in sys.argv[2:]]))
`;
  return JSON.parse(execFileSync('uv', ['run', '--locked', '--project', join(root, 'scripts'), 'python', '-c', reader,
    join(root, 'scripts/check_ci_gate_sync.py'), ...files.map(file => join(root, file))], { encoding: 'utf8' }));
}

const [release, desktop, candidate] = readWorkflows([
  '.github/workflows/release.yml', '.github/workflows/release-desktop.yml', '.github/workflows/release-candidate.yml',
]);

function runBody(workflow, marker) {
  const steps = Object.values(workflow.jobs).flatMap(job => job.steps ?? []);
  const matches = steps.map(step => step.run).filter(body => body?.includes(marker));
  assert.equal(matches.length, 1, `expected one executable boundary containing ${marker}`);
  return matches[0];
}

const fakeGithub = String.raw`
import { copyFileSync, existsSync, readdirSync, statSync, readFileSync, writeFileSync } from 'node:fs';
import { join, basename } from 'node:path';
const args = process.argv.slice(2);
const store = process.env.TEST_RELEASE_ASSETS;
const names = () => readdirSync(store).filter(name => name !== '.published');
const fail = message => { console.error(message); process.exit(1); };
if (args[0] !== 'release') fail('unexpected transport operation');
if (args[2] !== process.env.RELEASE_TAG) fail('cross-release transport operation');
if (args[1] === 'upload') {
  if (args.includes('--clobber')) fail('clobber is not an admitted transition');
  const files = [];
  for (let i = 3; i < args.length; i++) {
    if (args[i] === '--repo') {
      if (args[++i] !== process.env.GITHUB_REPOSITORY) fail('cross-repository upload');
    } else if (args[i].startsWith('--')) fail('unexpected upload option');
    else files.push(args[i]);
  }
  for (const file of files) {
    if (!existsSync(file)) fail('missing upload input: ' + file);
    if (existsSync(join(store, basename(file)))) fail('duplicate upload asset: ' + basename(file));
  }
  for (const file of files) {
    const destination = join(store, basename(file));
    copyFileSync(file, destination);
    if (basename(file) === process.env.TEST_CORRUPT_UPLOAD) {
      const bytes = readFileSync(destination);
      bytes[bytes.length - 1] ^= 1;
      writeFileSync(destination, bytes);
    }
  }
} else if (args[1] === 'download') {
  const pattern = args[args.indexOf('--pattern') + 1];
  const patterns = {
    'talkbank-chatter-installer.*': name => name.startsWith('talkbank-chatter-installer.'),
    'chatter-installer.*': name => name.startsWith('chatter-installer.'),
    '*chatter-installer.*': name => name.includes('chatter-installer.'),
  };
  if (!patterns[pattern]) fail('unexpected download selection');
  const matches = names().filter(patterns[pattern]);
  if (!matches.length) fail('no assets match the file pattern');
  const destination = args[args.indexOf('--dir') + 1];
  for (const name of matches) {
    if (existsSync(join(destination, name))) fail('download would overwrite evidence');
    copyFileSync(join(store, name), join(destination, name));
  }
} else if (args[1] === 'view') {
  console.log(JSON.stringify({ tagName: process.env.RELEASE_TAG, isDraft: !existsSync(join(store, '.published')),
    assets: names().map(name => ({ name, size: statSync(join(store, name)).size })) }));
} else if (args[1] === 'edit') {
  if (!args.includes('--draft=false')) fail('unexpected publication transition');
  for (const name of ['talkbank-chatter-installer.sh', 'talkbank-chatter-installer.ps1']) {
    if (!existsSync(join(store, name))) fail('publication before installer population is complete');
  }
  writeFileSync(join(store, '.published'), 'verified upload completed');
} else fail('unexpected transport operation');
`;

function fixture(t) {
  const directory = mkdtempSync(join(tmpdir(), 'release-publication-'));
  t.after(() => rmSync(directory, { recursive: true }));
  const work = join(directory, 'work'), runtime = join(directory, 'runtime');
  const store = join(directory, 'remote'), bin = join(directory, 'bin');
  for (const path of [work, runtime, store, bin, join(work, 'artifacts'), join(runtime, 'cli-dist-global')]) {
    mkdirSync(path, { recursive: true });
  }
  symlinkSync(join(root, 'scripts'), join(work, 'scripts'), 'dir');
  const executable = join(bin, 'github.mjs');
  writeFileSync(executable, fakeGithub);
  const quote = value => `'${value.replaceAll("'", "'\\''")}'`;
  writeFileSync(join(bin, 'gh'), `#!/bin/sh\nexec ${quote(process.execPath)} ${quote(executable)} "$@"\n`, { mode: 0o755 });
  const plan = { announcement_tag: 'v1.2.3', releases: [{ app_name: 'talkbank-chatter', app_version: '1.2.3',
    env: { install_dir_env_var: 'TALKBANK_CHATTER_INSTALL_DIR', no_modify_path_env_var: 'TALKBANK_CHATTER_NO_MODIFY_PATH' } }] };
  for (const name of cliInstallers) {
    const bytes = `producer bytes for ${name}\n`;
    writeFileSync(join(runtime, 'cli-dist-global', name), bytes);
    writeFileSync(join(work, 'artifacts', name), bytes);
  }
  const manifest = { version: '1.2.3', platforms: {} };
  const desktop = ['Chatter-macos-apple-silicon.dmg', 'Chatter-macos-intel.dmg', 'Chatter-windows-setup.exe',
    'Chatter-linux-x86_64.AppImage', 'Chatter-linux-x86_64.deb'];
  for (const platform of ['darwin-aarch64', 'darwin-x86_64', 'windows-x86_64', 'linux-x86_64']) {
    const name = `${platform}.bundle`;
    desktop.push(name, `${name}.sig`);
    manifest.platforms[platform] = { url: `https://github.com/example/project/releases/download/v1.2.3/${name}`,
      signature: 'signed-updater-evidence' };
  }
  for (const name of desktop) writeFileSync(join(store, name), 'built desktop evidence');
  writeFileSync(join(work, 'latest.json'), JSON.stringify(manifest));
  writeFileSync(join(store, 'latest.json'), JSON.stringify(manifest));
  const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, RUNNER_TEMP: runtime,
    TEST_RELEASE_ASSETS: store, RELEASE_TAG: plan.announcement_tag, GITHUB_REPOSITORY: 'example/project',
    DIST_PLAN: JSON.stringify(plan), RELEASE_COMMIT: '0123456789012345678901234567890123456789', PRERELEASE_FLAG: '' };
  function execute(body) {
    const expanded = body.replaceAll('${{ needs.plan.outputs.tag }}', plan.announcement_tag);
    assert.ok(!expanded.includes('${{'), 'unadmitted workflow expression in executed boundary');
    return spawnSync('/bin/bash', ['-e', '-u', '-o', 'pipefail', '-c', expanded], { cwd: work, env, encoding: 'utf8' });
  }
  const retain = () => execute(runBody(candidate, 'cli_installers='));
  const verify = () => execute(runBody(candidate, 'candidate-release.json'));
  const announce = () => execute(runBody(release, 'gh release upload'));
  return { directory, runtime, work, store, env, plan, retain, verify, announce };
}

function succeeded(result) {
  assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
}

test('actual publication stages canonical inputs, then uploads them exactly once', t => {
  const f = fixture(t);
  succeeded(f.retain());
  for (const name of cliInstallers) {
    assert.ok(!existsSync(join(f.store, name)), 'announcement owns the upload');
  }
  succeeded(f.verify());
  succeeded(f.announce());
  assert.ok(existsSync(join(f.store, '.published')));
  assert.deepEqual(readdirSync(f.store).filter(name => name.startsWith('chatter-installer.')), []);
});

test('every missing built installer refuses staging before publication', t => {
  for (const name of cliInstallers) {
    const f = fixture(t);
    rmSync(join(f.runtime, 'cli-dist-global', name));
    assert.notEqual(f.retain().status, 0);
    assert.ok(!existsSync(join(f.store, '.published')));
  }
});

test('pre-uploading an original is not treated as safe announcement evidence', t => {
  const f = fixture(t);
  succeeded(f.retain());
  writeFileSync(join(f.store, cliInstallers[0]), 'unexpected existing asset');
  const result = f.verify();
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /announcement input is already uploaded/);
  assert.ok(!existsSync(join(f.store, '.published')));
});

// Guards: Native CLI and desktop builds can start together. Candidate
// verification sees both outputs before announcement can begin.
// Kind: contract
// Not a type: cargo-dist generates this graph from independently editable
// configuration. GitHub interprets the emitted dependencies and artifact names.
// State: Reads only the generated and source-controlled workflow definitions.
// Concurrency: Immutable workflow definitions parsed once for the suite.
test('parallel builders join at verification before release announcement', () => {
  const jobs = release.jobs;
  const cli = jobs['build-local-artifacts'];
  const desktopBuild = jobs['custom-release-desktop'];
  assert.deepEqual(cli.needs, ['plan']);
  assert.deepEqual(desktopBuild.needs, ['plan']);
  assert.ok(jobs.host.needs.includes('custom-release-desktop'));
  assert.ok(jobs.host.needs.includes('build-global-artifacts'));
  assert.ok(jobs['custom-release-candidate'].needs.includes('host'));
  assert.ok(jobs.announce.needs.includes('custom-release-candidate'));

  const draft = desktop.jobs['version-guard'];
  assert.match(draft.env.REQUESTED_RELEASE_TAG, /toJSON\(fromJson\(inputs\.plan\)\.announcement_tag_is_implicit\) == 'false'/);
  assert.equal(draft.outputs['release-tag'], '${{ steps.draft.outputs.release-tag }}');
  for (const target of ['macos', 'linux', 'windows']) {
    const upload = desktop.jobs[target].steps.find(step => step.run?.includes('gh release upload'));
    assert.equal(upload.if, "needs.version-guard.outputs.release-tag != ''");
    assert.equal(upload.env.RELEASE_TAG, '${{ needs.version-guard.outputs.release-tag }}');
  }

  const emitted = jobs['build-global-artifacts'].steps.find(step => step.uses?.startsWith('actions/upload-artifact@'));
  assert.equal(emitted.with.name, 'artifacts-build-global');
  const downloads = candidate.jobs['updater-manifest'].steps.filter(step => step.uses?.startsWith('actions/download-artifact@'));
  assert.ok(downloads.some(step => step.with.pattern === 'updater-sidecar-*'));
  const downloaded = downloads.find(step => step.with.name === emitted.with.name);
  assert.equal(downloaded?.with.path, '${{ runner.temp }}/cli-dist-global');
});
