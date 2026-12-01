// Current cargo-dist installer inputs and their release-bound admission.
import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

export const cliInstallers = Object.freeze(['sh', 'ps1'].map(extension =>
  `talkbank-chatter-installer.${extension}`));

// A symlinked CLI is still an invocation, not an import that may silently do
// nothing. Both release commands share this native filesystem identity check.
export function isMainModule(moduleUrl) {
  const entry = process.argv[1];
  return typeof entry === 'string' && existsSync(entry)
    && pathToFileURL(realpathSync(entry)).href === moduleUrl;
}

// SemVer 2.0 core/prerelease grammar (https://semver.org/), with the existing
// release policy of a leading v and no build metadata. The final assertion is
// absolute end-of-input: JavaScript's $ also accepts a trailing line terminator.
const releaseTagPattern = /^v(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*)?(?![\s\S])/;

export class ReleaseTag {
  #value;
  constructor(value) {
    if (typeof value !== 'string' || !releaseTagPattern.test(value)) {
      throw new Error('expected an exact version tag');
    }
    this.#value = value;
    Object.freeze(this);
  }
  get value() { return this.#value; }
  get version() { return this.#value.slice(1); }
  assertVersion(version) {
    if (version !== this.version) throw new Error('release version differs from tag');
  }
  assertSame(other) {
    if (this.#value !== other.#value) throw new Error('installer evidence belongs to another release');
  }
}
Object.freeze(ReleaseTag.prototype);
Object.freeze(ReleaseTag);

// What this evidence proves, and all it proves: at the moment `present()` read
// a directory, both canonical installer files were there and non-empty, and the
// plan that admitted them names exactly one talkbank-chatter release whose
// version is this tag's. It does not prove the bytes are the producer's: the
// plan carries no installer checksums, so no check here could. The type was
// once named for verification it never performed; it is named for presence.
const presentInputsKey = Symbol('present installer inputs');
const presentInputs = new WeakSet();
class PresentInstallerInputs {
  #tag;
  constructor(key, tag) {
    if (key !== presentInputsKey) throw new Error('installer evidence must come from input admission');
    this.#tag = tag;
    presentInputs.add(this);
    Object.freeze(this);
  }
  assertBeforeAnnouncement(tag, uploadedAssets) {
    this.#tag.assertSame(tag);
    for (const name of cliInstallers) {
      if (uploadedAssets.has(name)) throw new Error(`announcement input is already uploaded: ${name}`);
    }
  }
}
Object.freeze(PresentInstallerInputs.prototype);

// The pre-announcement prerequisite: the installers are present as inputs for
// this release and none is already uploaded. Nothing stronger is claimed.
export function requirePresentInstallerInputs(evidence, tag, uploadedAssets) {
  if (!presentInputs.has(evidence)) throw new Error('missing installer presence evidence');
  evidence.assertBeforeAnnouncement(tag, uploadedAssets);
}

export function admitInstallerInputs(manifest) {
  const tag = new ReleaseTag(manifest?.announcement_tag);
  const releases = manifest?.releases?.filter(release => release.app_name === 'talkbank-chatter');
  if (releases?.length !== 1) throw new Error('expected exactly one talkbank-chatter release');
  tag.assertVersion(releases[0].app_version);
  function read(directory) {
    return cliInstallers.map(name => {
      const bytes = readFileSync(join(directory, name));
      if (!bytes.length) throw new Error(`empty CLI installer: ${name}`);
      return { name, bytes };
    });
  }
  return Object.freeze({
    tag,
    stage(source, destination) {
      const inputs = read(source);
      for (const { name } of inputs) {
        if (existsSync(join(destination, name))) throw new Error(`retained installer exists: ${name}`);
      }
      for (const { name, bytes } of inputs) writeFileSync(join(destination, name), bytes, { flag: 'wx' });
    },
    // Read both installers from `directory` and mint presence evidence.
    present(directory) {
      read(directory);
      return new PresentInstallerInputs(presentInputsKey, tag);
    },
  });
}

if (isMainModule(import.meta.url)) {
  const [mode, directory, destination, manifestPath] = process.argv.slice(2);
  if (mode !== 'stage' || !directory || !destination || !manifestPath || process.argv.length !== 6) {
    throw new Error('expected stage, input directory, destination and dist manifest');
  }
  admitInstallerInputs(JSON.parse(readFileSync(manifestPath, 'utf8'))).stage(directory, destination);
}
