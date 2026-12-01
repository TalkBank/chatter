// @ts-check
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { randomUUID } = require('node:crypto');

/** @typedef {{kind: 'absent'} | {kind: 'present', names: Set<string>}} DirectoryObservation */
/** @typedef {readonly [string, string]} RenderedOutput */

/** Read-only observation of the checkout-relative names a generator owns. */
class OutputTree {
  #root;
  /** @type {Map<string, DirectoryObservation>} */
  #directories = new Map();

  /** @param {string} root */
  constructor(root) {
    this.#root = root;
  }

  /** @param {string} directory @returns {DirectoryObservation} */
  #directory(directory) {
    const observed = this.#directories.get(directory);
    if (observed) return observed;
    const stat = directory === this.#root
      ? fs.lstatSync(directory, { throwIfNoEntry: false })
      : this.entry(directory);
    if (stat && !stat.isDirectory()) {
      throw new Error(`expected a directory at ${directory} for generated output`);
    }
    /** @type {DirectoryObservation} */
    const entries = stat
      ? { kind: 'present', names: new Set(fs.readdirSync(directory)) }
      : { kind: 'absent' };
    if (entries.kind === 'present' && entries.names.has('.human-authored')) {
      throw new Error(`generated output directory ${directory} is human-authored`);
    }
    this.#directories.set(directory, entries);
    return entries;
  }

  /** @param {string} file @returns {fs.Stats | undefined} */
  entry(file) {
    const directory = this.#directory(path.dirname(file));
    if (directory.kind === 'absent') return undefined;
    const stat = fs.lstatSync(file, { throwIfNoEntry: false });
    if (stat && !directory.names.has(path.basename(file))) {
      throw new Error(`generated path ${file} does not match its spelling on disk`);
    }
    return stat;
  }
}

/** @typedef {{kind: 'create' | 'replace', file: string, relative: string, bytes: Buffer}} PendingOutput */
/** @typedef {{kind: 'current', file: string, relative: string} | PendingOutput} ObservedOutput */

/** @param {string} root @param {ReadonlyArray<RenderedOutput>} rendered @returns {ObservedOutput[]} */
function observeOutputs(root, rendered) {
  const tree = new OutputTree(root);
  const seen = new Set();
  return rendered.map(([name, contents]) => {
    const file = path.resolve(root, name);
    const relative = path.relative(root, file);
    if (!relative || relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
      throw new Error(`generated output ${file} must be inside ${root}`);
    }
    if (seen.has(file)) throw new Error(`duplicate generated output ${file}`);
    seen.add(file);

    const stat = tree.entry(file);
    const bytes = Buffer.from(contents, 'utf8');
    if (!stat) return { kind: 'create', file, relative, bytes };
    if (!stat.isFile()) throw new Error(`expected a regular generated file at ${file}`);
    if (fs.readFileSync(file).equals(bytes)) return { kind: 'current', file, relative };
    return { kind: 'replace', file, relative, bytes };
  });
}

/** Only a completely written, synchronized sibling reaches installation. */
class StagedOutput {
  #file;
  #kind;
  #temporary;

  /** @param {PendingOutput} output */
  constructor(output) {
    const temporary = path.join(path.dirname(output.file), `.symbol-stage-${randomUUID()}`);
    const fd = fs.openSync(temporary, 'wx', output.kind === 'replace' ? 0o600 : 0o666);
    try {
      try {
        fs.writeFileSync(fd, output.bytes);
        if (output.kind === 'replace') {
          const stat = fs.lstatSync(output.file);
          if (!stat.isFile()) throw new Error(`expected a regular generated file at ${output.file}`);
          if ((stat.mode & 0o222) === 0) throw new Error(`generated output ${output.file} is read-only`);
          fs.fchmodSync(fd, stat.mode & 0o7777);
        }
        fs.fsyncSync(fd);
      } finally {
        fs.closeSync(fd);
      }
    } catch (error) {
      fs.rmSync(temporary, { force: true });
      throw error;
    }
    this.#file = output.file;
    this.#kind = output.kind;
    this.#temporary = temporary;
  }

  install() {
    try {
      if (this.#kind === 'replace') {
        fs.renameSync(this.#temporary, this.#file);
        return;
      }
      // A new entry must not clobber a file that appeared after observation.
      fs.linkSync(this.#temporary, this.#file);
    } catch (error) {
      fs.rmSync(this.#temporary, { force: true });
      throw error;
    }
    fs.unlinkSync(this.#temporary);
  }
}

/** @param {ObservedOutput[]} outputs */
function checkOutputs(outputs) {
  for (const output of outputs) {
    if (output.kind === 'current') {
      console.log(`current: ${output.relative}`);
    } else {
      console.error(`STALE: ${output.file}. Regenerate with \`just symbols-gen\`.`);
      process.exitCode = 1;
    }
  }
}

/** @param {ObservedOutput[]} outputs */
function publishOutputs(outputs) {
  const parents = new Set();
  for (const output of outputs) {
    if (output.kind === 'current') {
      console.log(`unchanged: ${output.relative}`);
      continue;
    }
    const parent = path.dirname(output.file);
    if (!parents.has(parent)) {
      fs.mkdirSync(parent, { recursive: true });
      parents.add(parent);
    }
    try {
      new StagedOutput(output).install();
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      throw new Error(`publishing generated file ${output.file}: ${message}`, { cause: error });
    }
    console.log(`updated: ${output.relative}`);
  }
}

/**
 * Publish or compare the complete rendered set for one generator invocation.
 * @param {string} repoRoot
 * @param {readonly string[]} args
 * @param {ReadonlyArray<RenderedOutput>} rendered
 */
function emitGenerated(repoRoot, args, rendered) {
  const finish = args.includes('--check') ? checkOutputs : publishOutputs;
  finish(observeOutputs(path.resolve(repoRoot), rendered));
}

module.exports = { emitGenerated };
