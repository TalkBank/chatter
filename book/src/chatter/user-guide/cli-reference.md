# CLI Reference

**Status:** Current
**Last modified:** {{git-dates:page}}

Run `chatter` for the task overview, or append `--help` to any command.
Every namespace also shows its help when invoked without a subcommand.
Everyday tasks are at the top level; specialist speaker and review workflows
are under `experimental`.

```bash
chatter validate transcript.cha
chatter fix transcript.cha                  # preview available catalog repairs
chatter format transcript.cha --output formatted.cha
chatter convert to-json transcript.cha
chatter inspect words transcript.cha
chatter checks explain E241
chatter commands list --format json
```

## Discovery

`chatter commands list` lists every executable leaf. Use
`chatter commands show convert to-json` for a command's full help and effects.
Both support `--format json`. The JSON document has schema identifier
`chatter.commands.v1` and a `commands` array. Each entry includes:

- `path`: the command words after `chatter`;
- `about` and `help`: the executable's descriptions;
- `semantics`: maturity, effects, stdout product, prerequisites and completion;
- `arguments`: clap-owned names, position, requiredness, arity, values,
  defaults, conflicts and help.

Argument groups and conditional constraints also appear in full `help`.
Machine discovery needs no transcript, cache, provider or credential. It
performs no update or model request. Wait for successful process exit before
accepting a complete result. A partial stdout stream is not a success receipt.

Separate regular-file artifacts are staged and flushed before replacement.
Write failures preserve an existing destination; replacement changes only the
selected name, leaving other hard links untouched. Existing symlinks select
their regular target, while dangling symlinks are refused. Source aliases are
still rejected. This protects bytes and ordinary permissions, the same policy
in-place transforms use. Publication
is per file, not a transaction across a batch or a pair of outputs. Streams
and devices cannot be rolled back. Directory conversion still removes stale
JSON when its source fails conversion, as documented below.

`chatter checks list` lists all diagnostic codes and their Active, Opt-in or
Planned enforcement status. `chatter checks explain CODE` identifies a code's
status and authoritative documentation. These commands do not validate files.

## Validation

```bash
chatter validate PATH...
chatter validate corpus/ --format json
chatter validate transcript.cha --refresh-cache
chatter validate corpus/ --audit diagnostics.jsonl
chatter watch transcript.cha
```

Validation walks directories recursively. Its default policy includes
supported dependent-tier alignment and the Phon tier checks; a file is valid
only when that complete check finds no error. `--skip-alignment` runs a partial
check without dependent-tier alignment: it can find a file invalid, but a file
in which it finds no error is reported `unverified` ("Not verified" in the
summary), never valid. `--strict-linkers` enables the opt-in cross-utterance
linker checks. `--suppress CODE[,CODE...]` hides the named error codes from the
output and changes nothing else: a file whose only error is suppressed is still
invalid, still fails the run, and says how many errors it is not showing. It
takes codes only.

`--parser tree-sitter|re2c` selects the parser backend. Both use the shared
validation policy. `--roundtrip` adds a serializer round-trip check.
`--jobs N` and `--max-errors N` require positive integers. A stopped run reports
incomplete validation and fails; in-flight files may finish after the limit.

`--refresh-cache` clears the selected inputs' cached results and validates
again. It is independent of JSON export's `--rebuild`. `--audit FILE` writes
JSONL diagnostics and only reads existing cache state. It conflicts with
`--format`, `--quiet` and `--refresh-cache`. Audit output may remain partial
if writing fails; always preserve the exit status.

Validation `--format json` currently emits **JSON Lines**, one typed record
per line, including completion. It is not transcript-model JSON. See the
[diagnostic contract](../integrating/diagnostic-contract.md).
Text and the terminal UI show errors and skipped checks (W600). Use
`chatter validate --warnings PATH` to include advice about media spelling,
language markers and overlap pairing. JSON and audit output already include
these findings. Explicit `--suppress` codes still apply in every mode.
`--quiet` shows only errors and omits the summary. It conflicts with
`--warnings`. These choices leave validation and the exit status unchanged.

Terminal presentation belongs to validation: `--tui-mode auto|force|disable` and `--theme PRESET` are not global
options. JSON output cannot force a TUI.

`watch PATH` continuously validates changes, with its own `--parser`,
`--skip-alignment` and `--clear` options. It is a long-running stream rather
than a finite validation receipt.

## Repairs

```bash
chatter fix PATH...
chatter fix transcript.cha --apply
chatter fix transcript.cha --code E305 --apply
```

Bare `fix` reports proposed catalog repairs and leaves inputs unchanged.
`--apply` selects mechanical repairs. A semantic repair additionally requires
its explicit `--code`; ambiguous alternatives are never chosen automatically.
Unknown diagnostic codes are usage errors. `--skip-alignment` chooses the
validation coverage used around the repair.

This is a finite repair catalog. It does not invent participants, languages,
roles or other missing facts, nor does it promise to make any transcript valid.
Review the proposals and revalidate the result. An unoffered or refused repair
is not proof that the input is valid. There is no `--dry-run` or generic
`--force` repair authority.

Changed repairs and in-place experimental transforms write their complete
output beside the file as `<name><random>.chatter-tmp`, synchronize it, and
rename it over the file. Publication checks that the source identity and bytes
still match the input used to prepare the edit. Read-only files and symlinks
are refused. A refused replacement leaves nothing behind: the temporary file is
removed and the original is untouched. One refused file does not prevent
processing other inputs, but the run exits unsuccessfully. This is per-file
replacement, not a transaction across the selected files or a lock against
concurrent writers.

Existing-file replacement, also for `format --output` when the output already
exists, behaves the same on every platform. The new file keeps the old file's
ordinary permissions and nothing else: extended attributes, ACLs, owner and
group, timestamps and file flags are not carried over. Replacement changes only
the selected name, so other hard links to the old file keep the old bytes, and
a program that has the old file open keeps reading the old bytes. Publication
synchronizes file contents, but does not promise directory crash durability.
If the process is killed mid-write, the visible `.chatter-tmp` file is the only
possible leftover.

## Formatting and new files

```bash
chatter format INPUT --output formatted.cha
chatter format INPUT
chatter new --output new.cha
chatter new --speaker CHI --language eng --role Target_Child --corpus example
```

`format` emits canonical CHAT to stdout or `--output`, and only for a valid
transcript: it always parses, aligns and validates under every rule, and
there are no flags that skip any of it (`--validate` and `--skip-alignment`
were removed). Validation runs under the name of the file written: the
`--output` path, or the input's when the output goes to stdout, so a
`@Media` name (E531) is checked against the file that will hold it. A file
that is not valid returns exit 1 with its diagnostics, without emitting CHAT
or publishing an output file. A file whose parse reports an error is refused
the same way. It also refuses source loss rather than silently serializing a
partial transcript.

`new` emits a minimal template to stdout or `--output`. Defaults are template
parameters: speaker `CHI`, language `eng`, role `Target_Child`, corpus `corpus`.
`--utterance TEXT` adds initial content. These defaults are not inferred facts
about an existing recording.

## JSON conversion

```bash
chatter convert to-json INPUT
chatter convert to-json INPUT --output transcript.json
chatter convert to-json corpus/ --output-dir json/
chatter convert to-json corpus/ --output-dir json/ --rebuild
chatter convert from-json INPUT --output transcript.cha
chatter schema
chatter schema --url
```

Single-file `to-json` emits a model JSON artifact to stdout or `--output`.
Directory mode requires `--output-dir`, preserves relative structure, and
skips up-to-date outputs. `--rebuild` requests regeneration; `--prune` separately
removes orphan JSON outputs. `--jobs N` belongs to directory mode. A file-mode
request with directory-only options fails instead of ignoring them.

`--compact` chooses compact JSON. `to-json` converts valid files only: every
transcript is parsed, aligned and validated under every rule, with no flag to
skip any of it. A file that is not valid writes no JSON; its diagnostics
record (the `type: file` record of `validate --format json`) goes to stdout
and the run exits nonzero. Directory mode removes the JSON an earlier run
wrote for a file that is now refused, and its summary counts files that were
not valid apart from those that failed.

`from-json` imports model JSON as a valid transcript and emits its CHAT. A
document holding a line that did not parse (an unparsed header or structured
tier, or an `UnreadableText` marker) describes a file with parse errors and is
refused, naming the first such line, for example
`lines[6].dependent_tiers[0] (%mor) did not parse`; nothing is written. Any
other document is validated under every rule with tier alignment, named after
the output file (or the input's stem for stdout); an invalid one writes nothing
and its diagnostics record goes to stdout with exit status 1. Malformed
JSON and retained transcript parse errors also exit 1, with their explanation
on stderr. A retained internal parser failure exits 3 and identifies a tool
failure. These refusal paths publish no CHAT.
`schema` emits the current schema; `--url` emits only its canonical URL. Artifact stdout remains raw:
logging and diagnostics must be captured separately on stderr. See
[JSON output](../integrating/json-output.md) and
[JSON schema](../integrating/json-schema.md).

## Inspection

```bash
chatter inspect alignment INPUT --tier mor
chatter inspect words INPUT --diff-only --format json
chatter inspect overlaps PATH...
chatter inspect linkers PATH...
```

`alignment` displays dependent-tier alignment, optionally selecting
`mor|gra|pho|sin`; `--compact` changes its layout. `words` displays raw and
cleaned word projections, with `--diff-only` and `--format text|json`.
Neither command changes the transcript.

`overlaps` and `linkers` are exploratory reports, not validity certification.
Each input must parse without error: the audit stops at the first file with
parse errors, naming it (exit 1), rather than undercount what it cannot
read.
Their optional `--database PATH` and `--anomalies PATH` destinations are new
JSONL report files, respectively; existing destinations are refused. A failed
report can retain partial output. Review any suggested changes independently.
`overlaps` reports the file-level CA overlap relation: per file, how many
openings are settled, proposed by preference only, or unresolved, and with
`--database`, one record per opening and per stray end. See
[Overlap Pairing](../../architecture/overlap-pairing.md).

The language audit is a separate program, `chatter-languages`, released
beside `chatter`: it compares each transcript's language labels with what a
language detector says its words are. See [Language Audit](language-audit.md).

## Cache

```bash
chatter cache stats --format json
chatter cache clear --all                   # preview
chatter cache clear --prefix corpus/        # preview a selected subtree
chatter cache clear --prefix corpus/ --apply
```

The validation cache stores per-file results under the platform cache directory.
`stats` supports text and JSON. `clear` requires exactly one scope: `--all` or
`--prefix PATH`. It counts without removing by default; `--apply` authorizes
removal. A preview does not create or migrate the cache. Cache results are tied
to validation identity and policy, not merely the visible version number.

## Experimental workflows

Experimental commands can change as their workflows mature. Every command is
under an explicit namespace, with a separate input shape for each mode.

| Command | Purpose |
| --- | --- |
| `chatter experimental speakers map` | Explicit `--mapping SPEC`; emits relabeled CHAT |
| `chatter experimental speakers match` | Requires `--reference`, `--anchor`, and `--inserted-role`; may refuse insufficient confidence |
| `chatter experimental speakers replay` | Requires `--override-file` and `--session-id`; replays a recorded decision |
| `chatter experimental speakers suggest` | Requests an LLM suggestion; requires `--write-pending`, never emits a relabeled transcript |
| `chatter experimental speakers rediarize` | Reattributes timed utterances using required `--turns` input |
| `chatter experimental speakers scan` | Heuristic QA with a required pending-decision destination |
| `chatter experimental review scripted` | Uses a required `--script` and `--operator` to resolve pending decisions |
| `chatter experimental review interactive` | Uses terminal input and a required `--operator` to resolve pending decisions |
| `chatter experimental transform language-runs` | Previews whole-utterance language-marker rewrites |
| `chatter experimental transform retag-language` | Previews explicit `--from` / `--to` substitutions |
| `chatter experimental transform primary-language` | Previews making a declared `--to` code the primary language |
| `chatter experimental transform drop-redundant-precodes` | Previews removing redundant precodes (W780) a `--vetting` file confirms |
| `chatter experimental transform tag-languages` | Previews the `[- code]` precodes a person's `--decisions` file records |
| `chatter experimental transform tag-word-languages` | Previews the word-level language markers a person's `--decisions` file records |
| `chatter experimental transform reorder-languages` | Previews the `@Languages` order a person's `--decisions` file records, rewriting only that line |
| `chatter experimental transform join-retrace` | Previews joins under `--scope repetition|corrections|all` |
| `chatter experimental transform redact` | Emits structurally preserved redacted CHAT; no anonymity guarantee |
| `chatter experimental update` | Contacts GitHub Releases and replaces a supported installer-managed executable |

In-place transforms require `--apply` to publish. Every transform here
refuses a file whose parse reports an error (`it has parse errors and must
be fixed first`, or for `redact` `the source has parse errors and must be
fixed first`), leaving it untouched; the in-place transforms go on to the
next file and exit 1. The in-place repairs (`language-runs`,
`retag-language`, `primary-language`, `drop-redundant-precodes`, `tag-languages`, `tag-word-languages`, `reorder-languages`, `join-retrace`) write the original bytes plus their edit:
every untouched line is copied verbatim, and a repaired file is written even
when it still has other errors, which are reported as a warning. The
commands that produce a new transcript (`speakers map|match|replay`,
`speakers rediarize`, `redact`) validate it under the name of the file
written (`-o`, or the input's on stdout) and write only a valid one,
printing the diagnostics otherwise. `chatter fix` is the command that repairs
files with errors. Join previews also report
loss of dependent tiers that need regeneration.

`primary-language --to X` repairs a `@Languages` declaration listed in the
wrong order (`ita, deu` where the lines without a precode are German): X
moves to first place, the former primary becomes second, the other codes keep
their order, and `[- X]` precodes, which would now name the language already
in force (W780), are removed. `[- former-primary]` precodes stay. Because the
first two declared languages are what a bare `@s` (or `<...> [@s]`) switches
between, a bare shortcut can now resolve to a different language; that is the
intended repair, unlike `retag-language`, which refuses meaning changes, and
the report counts how many words marked that way resolve differently. Explicit `@s:code`
markers and `@ID` lines are not changed. A file where X is already primary is
left unchanged and reported as such; a file not declaring X, or with no
usable `@Languages`, is refused by name and the command exits 1. Dependent
tiers generated from the old labels, such as %mor, are not changed and should
be regenerated. `drop-redundant-precodes --vetting FILE` removes `[- code]` precodes naming
the primary language (W780), but only those a language detector confirmed:
FILE is the output of `chatter-languages --format precodes` for the same
files (see [Language Audit](language-audit.md)). A redundant precode is often
the trace of a reversed `@Languages` order, where it is the one correct
label, so a precode whose utterance read as another language, or could not
be read confidently (too short, not confident), is kept and listed by line,
and a vetting item at a line with no precode it could remove is reported as
not applied.

`tag-languages --decisions FILE` gives an utterance with no precode the
`[- code]` precode a person decided on by reading it in context. FILE holds
`read_decisions` records (see [Language Audit](language-audit.md)), each
bound to the digest of the bytes that were read; `chatter-languages --format
unmarked` proposes the candidates and its reading travels in FILE as
evidence only. Only a `tag` decision naming a declared language other than
the primary is applied; `keep`, `unclear` and undecided utterances are left
and listed by line with the reason, and a decision at a line that is not an
unmarked utterance is reported as not applied. A file whose bytes do not
match a record's digest is refused unchanged and the command exits 1, so a
second run after `--apply` refuses every file it edited. Tagging an
utterance that holds a bare `@s` word changes what that word resolves to;
the report counts those words. A bare `@s` has a meaning only between the
first two `@Languages` codes, so a tag naming a third or later code first
writes each bare `word@s` as `word@s:code`, with the code it resolved to
before, and the report counts those too; an utterance holding a bare
`<...> [@s]` span is left, with the reason, for a person to mark.
`tag-word-languages --decisions FILE` is its word-level sibling: it puts
single words in the language a person decided. FILE holds `word_decisions`
records (see [Language Audit](language-audit.md)), each bound to the digest
of the bytes that were read; an item names the utterance's main-tier line,
the word's spelling, which occurrence of that spelling in the utterance, the
language and a reason. Each word gets the smallest marker that resolves to
that language relative to its utterance's language (its precode's, or the
first `@Languages` code): none when they are the same, a bare `@s` when the
decided language is the other of the first two codes, `@s:code` otherwise,
whether or not `@Languages` declares the code, since a word-level `@s:code`
needs no declaration. `@Languages` is never changed, so no other word
changes language. The decisions for one line are applied together or not at
all: a word that is not there, sits inside a `<...> [@s]` span (whose marker
governs it), or cannot take a marker (a phonetic form, or a form marker such
as `@b`) leaves the whole line, listed with each word's reason. A word
already in its decided language is reported as already right. A file whose
bytes do not match a record's digest is refused unchanged and the command
exits 1.
`reorder-languages --decisions FILE` sets `@Languages` to the order a
person decided after reading `chatter-languages --format orders` and
`--format shortcuts`, and changes nothing else. FILE holds one
`order_decision` record per transcript (see [Language Audit](language-audit.md)),
bound to the digest of the bytes assessed. Only the `@Languages` line is
rewritten, so every utterance keeps its bytes while what the file claims
changes: utterances without a precode are now in the new first language,
and a bare `@s` switches between the new first two codes. The report counts
those utterances, the bare `@s` words that now resolve differently, and the
`[- code]` precodes that now name the first language; those are kept (W780)
for `drop-redundant-precodes`, which removes only the ones a detector
confirms. `@ID` lines and explicit `@s:code` markers are untouched. A file
already in its decided order is left unchanged; a file whose decided order
is not exactly its declared codes in another order, whose order would leave
a word marked by a bare `@s` with no language (its utterance's language is
not among the first two, E248), or whose bytes match no record is refused
by name and the command exits 1. Dependent tiers such as %mor should be
regenerated.
The vetting is bound to the bytes it judged by a digest: a file changed
since, or never vetted, is refused by name and the command exits 1. Every
removal and every kept precode is printed with its line, so the preview is
the record of the edit. No word changes language, so `%mor` stays correct.
Broad joining scopes are
semantic decisions, not automatic general repair. Review commands require an
explicit decision source and override destination; interactive review refuses
pipes instead of guessing whether to prompt. Provider options exist only on
`speakers suggest`, so mapping/replay cannot silently ignore LLM options.

Detailed guides: [Speaker ID](speaker-id.md), [Rediarize](rediarize.md),
[Review tools](merge-workflow.md), and [Redaction](sanitize.md).

## Migration

This command overhaul makes a clean break: old spellings are not aliases.

| Previous spelling | Canonical replacement |
| --- | --- |
| `normalize` | `format` |
| `to-json`, `from-json` | `convert to-json`, `convert from-json` |
| `show-alignment`, `clean` | `inspect alignment`, `inspect words` |
| `new-file` | `new` |
| `validate --list-checks` | `checks list` |
| `validate --force` | `validate --refresh-cache` |
| `to-json --force` | `convert to-json --rebuild` |
| `speaker-id` mode flags | Separate `experimental speakers map|match|replay|suggest` commands |
| `adjudicate` mode flags | Separate `experimental review scripted|interactive` commands |
| `rediarize`, `sanity-scan` | `experimental speakers rediarize|scan` |
| `debug overlap-audit`, `debug linker-audit` | `inspect overlaps|linkers` |
| `debug fix-s`, `debug retag-language`, `debug join-retrace` | `experimental transform language-runs|retag-language|join-retrace` |
| `debug sanitize` | `experimental transform redact` |
| `update` | `experimental update` |
| Cache/transform `--dry-run` | Omit `--apply` for preview; add it only to publish |

## Exit codes and output

`chatter --help` and the `exit_codes` array in
`chatter commands list --format json` expose the same process contract used
by the executable. The array describes possible process outcomes, not a claim
that every command produces every outcome. Code 0 reflects the selected
operation and policy; suppressed diagnostics and previewed changes are not
proof of an independently clean or rewritten transcript.

| Exit | Meaning |
| --- | --- |
| 0 | Command completed successfully under its selected policy |
| 1 | Invalid or unreadable input, output failure, or incomplete processing |
| 2 | Usage error or unsatisfied precondition |
| 3 | Internal startup or encoding failure where classified |
| 4 | Speaker reference decision needs review due to insufficient confidence |
| 130 | Forced validation interruption |

A failed stdout write, including a closed pipe, returns 1 and stops further
command work. JSON validation keeps stderr empty on output failure. Unpublished
regular audit stages are discarded on error or interruption; earlier published
files are retained. During validation, the first Ctrl-C requests cancellation;
the second requests exit 130 through the event loop. Terminal restoration runs
before returning, including after TUI setup or drawing failures.

Do not infer success from an output file, a JSON prefix or a report alone.
Preserve process exit and stderr. No command's preview is later-process
publication authority, and no inspection output certifies transcript validity.
Global `-v`/`--verbose` and `--log-format text|json` configure logging, not the
command's result encoding.
