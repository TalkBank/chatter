# CLIARE Compliance

**Status:** Current
**Last updated:** {{git-dates:page}}

[CLIARE (CLI Agent Readiness Evaluation)](https://github.com/modiqo/cliare/tree/v0.1.9)
measures command-line behavior through bounded black-box probes. Chatter uses
its findings alongside independent subprocess contracts to review whether an
agent can discover commands, interpret results and predict effects. Compliance
here means satisfying the review obligations below; a score is supporting
evidence, not certification of correctness or complete surface coverage.

## Compliance ledger

The latest packaged measurement covers the native macOS ARM64 archive built locally
for 0.38.0. The matching release artifacts, other platforms, terminal
contexts and file effects need their own evidence. The linked tests identify
each contract's owner.

| Obligation | Contract evidence | Current assessment status |
| --- | --- | --- |
| Discover executable commands, arguments and maturity through help and structured discovery | `command_surface_manifest.rs`: independent command-leaf oracle, real help and JSON catalog | CLIARE confirmed 55 paths. Direct root and validation help also passed. |
| Publish process outcomes consistently in help, discovery and execution | `ExitStatus`; discovery oracle checks success, failure, usage, internal failure, review and interruption | Packaged controls on both parsers returned 0 for valid files, 1 for E756 and 2 for retired W111 passed to `--suppress`. |
| Keep structured results parseable and logging on stderr | `command_execution_tests.rs`, conversion and validation subprocess contracts | With either parser, direct packaged probes decoded file and summary records and distinguished clean custom tiers, E756 and W257. With `--log-format json` the result stream remained parseable. |
| Make mutations and preconditions explicit; preserve preview/apply boundaries | Discovery effect metadata; fixture-backed `fix_tests.rs`, `cache_identity_recovery.rs` and review contracts | Isolated CLIARE probes observed no file effects. Data-operation contexts remain open. |
| Reject invalid invocations and handle output/terminal failure without fabricated success | CLI argument, `closed_stdout_tests.rs` and PTY contracts | Packaged argument refusal passed. Packaged terminal checks remain open. |
| Review each finding, coverage gap, timeout and blocked probe against actual evidence | Measurement and independent subprocess probes | Three issues reconciled below. No timeouts, spawn failures or remaining traversal frontier. |

The [CLI integration tests](https://github.com/TalkBank/chatter/tree/main/crates/chatter/tests/integration)
own these real-process contracts. Tests must use isolated caches and canonical
fixtures. When a finding exposes an illegal state or transition, tighten its
type or consuming API first. Remove tests only when that state is no longer
constructible; retain admission, wire-format, policy and external-boundary tests.

## JSON import outcome review

`json_import_contracts.rs` carries one successful export of an authored
reference document through the real `convert from-json` command. Its admitted
fixture retains the decoded object, line array and selected participant slot;
consuming candidates retain their original export through process completion.
This replaces four separate tests and two repeated export processes while
preserving all five import outcomes. Each destination starts absent:

| Input | Exit status | Result channel | CHAT destination |
| --- | ---: | --- | --- |
| Valid exported document | 0 | Canonical CHAT in the requested output file | Created |
| Malformed JSON | 1 | Explanation on stderr | Absent |
| Document without its required participant declaration | 1 | Invalid-file diagnostic record on stdout | Absent |
| Document retaining a recorded transcript parse error | 1 | Source-repair explanation on stderr | Absent |
| Document retaining a recorded internal parser failure | 3 | Tool-failure explanation on stderr | Absent |

These are subprocess contracts, not a new CLIARE measurement. The latest
measurement below still belongs to its named executable. The exact packaged
release candidate needs fresh measurement and reconciliation of these outcomes.

## 0.35.0 output review

The [0.35.0 release notes](https://github.com/TalkBank/chatter/blob/main/CHANGELOG.md)
change these observable outputs. Each belongs to the obligation named
beside it; none adds a command.

| Surface | Change in 0.35.0 | Obligation |
| --- | --- | --- |
| `%wor` model JSON | An `xxx`, `yyy` or `www` entry is written as item `"kind": "untranscribed"` with a word's fields. Import still reads the older `"kind": "unintelligible"` and a `"kind": "word"` entry holding one of the three markers | Structured results parseable |
| `%wor` alignment JSON | A supplied stretch that cannot be placed is `"kind": "unplaced_untranscribed"` with `reason` `ambiguous` or `unmatched` (was `unplaced_unintelligible`); it grants no timing slot | Structured results parseable |
| `convert to-json` | Converts valid files only. An invalid file writes no JSON; its `type: file` diagnostics record goes to stdout as one line and the command exits 1 (3 for an internal failure). `--skip-validation`, `--skip-alignment` and `--skip-schema-validation` are removed | Process outcomes; mutations and preconditions |
| `convert from-json` | Validates the document before writing; an invalid one writes nothing, its diagnostics record goes to stdout and the command exits 1 | Process outcomes; mutations and preconditions |
| `format` | Writes valid transcripts only; `--validate` and `--skip-alignment` are removed | Mutations and preconditions; invalid invocations |
| `validate` | One verdict: `--suppress` hides lines only, so a file whose errors are all suppressed is still invalid and exits 1. `--skip-alignment` reports a file `unverified` (JSON `"status":"unverified"`) and does not fail the run. `--suppress` takes error codes only; a group name or retired code is a usage error, exit 2 | Process outcomes; invalid invocations |
| Diagnostic records | Each diagnostic in a `validate --format json` or `convert to-json` record has `line` and `column` (`null` when it has no place in a line) | Structured results parseable |
| Diagnostic links and help | Each diagnostic links to its code's page at the release tag; root help describes `--log-format` and links to the published book | Discovery |
| `inspect overlaps` | Reports the file-level overlap relation; the summary columns and `--database` records changed shape | Structured results parseable |

The subprocess contracts cover these changes. The packaged 0.35.0
executables remain unmeasured.

## 0.38.0 output review

Custom tier names such as `%xpho` and `%xmor` retain their spelling and
uninterpreted text without W111. Empty custom tiers still produce E756.
Remove `--suppress W111` from invocations that upgrade to 0.38.0. The current
diagnostic vocabulary rejects that retired code with exit 2. The authored
custom-tier and empty-tier examples, plus a W257 control, exercise diagnostic
reporting, process outcomes and argument admission.

## Latest measurement

The development build `0.40.0-source-d0fa3a4687922ed4` was measured on
2026-12-17 with Rust 1.100.1 on macOS 27.3 ARM64. The source was
`7666cf0b8` plus the CLI crate diff with SHA-256
`d43374a04a331a6eb39a1427f31b05a61087a191ea472da41fced18f08fe112c`.
The debug executable had SHA-256
`2d7e0ec44de375e8fd3b4ef294955ff1319934c0fc0bc504ac77f4e339081538`.

Using the same CLIARE 0.1.9 binary and isolation settings as the archive
below, traversal converged after 183 probes with zero file changes.
Readiness was 89/100 and shape confidence 67/100. The same three findings
and dispositions below apply. Independent probes reproduced the root usage
refusal and equivalent validation help forms.

The warning display change affects discovery and terminal output.
`integration_tests.rs` exercises default, quiet and opt-in text against
one W257 input with a shared cache. Independent probes covered all six
warning examples on both parsers in text, quiet, opt-in, explicit
suppression, JSON and audit modes. On the doubled-percent fixture
tree-sitter reported E324 with W600, while re2c reported E309 alone.
Both failed in every mode. Packaged binaries and interactive display
still need their own assessment.

## Latest packaged measurement

Measured 2026-12-05 against the local, unsigned cargo-dist 0.34.0 ARM64 packet
for 0.38.0. The executable was produced by the `dist` profile with Rust
1.100.1 and run on macOS 27.2.1.

- **Build:** `0.38.0-source-c49c246e94684946`
- **Executable SHA-256:** `281a5f27daa93e2302dc661ef64ba4e719ab646fe2b7f3e8d213ad1bf06ef94a`
- **Archive SHA-256:** `6016958cce96928746b41035386514b2557b445b646f4bc65d77bba8fd787788`
- **CLIARE:** 0.1.9, SHA-256
  `8e3f5e3d842e3effd031e2e521916db980767292266a911057004218eda84406`.
  Isolated deep profile, network denied, depth 4, at most 200 probes, concurrency
  4 and 3,000 ms per probe.
- **Result:** traversal converged after 183 probes. CLIARE reported 89/100
  experimental readiness and 67/100 shape confidence. It observed zero file
  changes. Its single output contract probe omitted the required subcommand.

| Finding | Disposition | Independent evidence |
| --- | --- | --- |
| Root output probe blocked | Tool extraction gap | `chatter --log-format json` exits 2 and asks for a subcommand. Supplying `validate --format json` and an authored input produces valid file and summary records. |
| Root command not confirmed | Tool extraction gap | Root `--help` and `--version` succeeded. The probe that lacked a subcommand reached the CLI's argument admission. |
| `help --help` refused | Intentional | `chatter help validate` and `chatter validate --help` return identical help. |

On this archive the manual probes checked both parsers against authored inputs.
They verified the text and JSON diagnostics for custom tiers, E756 and W257,
and the exit-2 refusal for `--suppress W111`. Signed release executables, native
Linux and Windows, terminal behavior and data-operation contexts remain open.

### Earlier measurements

| Date | Executable | CLIARE | Probes | Readiness | Findings |
| --- | --- | --- | ---: | ---: | --- |
| 2026-11-30 | native ARM64 development build | 0.1.9 | 166 | 92 | Incorrect machine-readable mode finding and optional help form |
| 2026-11-24 | development build, release profile | 0.1.9 | 170 | 89 | Two reports for the expected root usage refusal and the optional help form |
| 2026-10-28 | development build | 0.1.9 | 166 | 92 | No machine-readable mode found (extraction error); `help --help` (intentional) |
| Recorded 2026-11-11 | local cargo-dist 0.34.0 candidates, ARM64 and Intel under Rosetta | 0.1.9 | 170 each | 89 | Three misreadings of the root output options (extraction errors); `help --help` (intentional) |

Qualification records carry the artifact digests, probe scope and issue
dispositions. The released `chatter-languages` binary has a separate command
surface. Its authored subprocess contracts live in
`crates/chatter-languages/tests/journey.rs`; CLIARE measurement there remains
open.

## Required development review

Every change affecting command discovery, arguments, output, diagnostics,
statuses, effects, preconditions or interactive behavior must include a CLIARE
impact review: say in the commit message which obligation it touches and
which subprocess contract covers it, and put what a user sees in the
CHANGELOG. Update the ledger above only when an obligation's status changes,
and replace the latest measurement when you take a new one; this page is the
current record, not a history (the history is in git and the release notes).
This is an explicit review responsibility, not an automatic commit hook or a
per-edit sweep.

For a CLI-affecting candidate, complete a bounded measurement and disposition
review at the coherent acceptance boundary. Before a release, require a current
assessment of the exact packaged executable and its supported contexts. An
unmeasured or blocked context stays open; a historical score cannot close it.

1. **Bind the candidate.** Record the source commit and any patch hash, binary
   version and SHA-256, platform, toolchain, CLIARE version and executable or
   archive SHA-256. Use the newest CLIARE release, which is published on
   GitHub (crates.io stops at 0.1.7), and record its version; when it changes,
   say so beside the result, since scores from different versions are not
   comparable. Record profile, budgets, runtime context and limitations.
2. **Prepare safe probes.** Inspect the pinned planner and target surface before
   execution. Use disposable directories, synthetic/reference fixtures and no
   production credentials or live data. Isolated mode clears most environment
   variables and bounds probes; it does not establish OS-level network denial.
   Network, authenticated and mutating contexts require their own explicit scope
   and controls. Context declarations describe evidence, not enforced barriers.
3. **Measure once for the missing fact.** Use the reviewed executable by absolute
   path and a fresh artifact directory. A bounded starting configuration is:

   ```bash
   cliare measure /path/to/chatter --out /path/to/assessment \
     --execution-mode isolated --profile deep --max-depth 4 \
     --max-probes 200 --concurrency 4 --timeout-ms 3000
   cliare summary --out /path/to/assessment
   cliare issues list --out /path/to/assessment --format markdown
   ```

   Verify the actual pinned tool's help before use. Retain exit status, stdout
   and stderr; inspect traversal limits, timeouts, blocked probes, inferred
   surface and side effects. Expand a budget only to resolve an identified gap.
4. **Adjudicate findings.** Retain raw evidence, command index, scorecard, issue
   ledger and dispositions. Classify product defects, extraction failures,
   intentional behavior and missing fixtures separately. Give each disposition
   its causal explanation and independent reproducer or contract test. Preserve
   the original finding; a suppressed issue or high score is not a repair.
5. **Close the review.** Resolve actionable defects, run affected contracts and
   update the ledger with candidate identity, measured scope, dispositions and
   remaining gaps. Reuse results only while the relevant executable and context
   remain applicable. Retain a shareable, privacy-reviewed evidence packet for
   release review; do not embed credentials, private data or local paths here.

No scalar score gate is adopted. Release acceptance requires reviewed findings,
independent contract evidence and explicit disposition of scope gaps, alongside
the other [1.0 conditions](one-zero-readiness.md#release-conditions).
