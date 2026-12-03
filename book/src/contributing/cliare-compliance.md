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

The latest measurement below covers one development build on native macOS
ARM64. Packaged release artifacts, other platforms, terminal and fixture
contexts, and later executable changes remain open; no measurement here
qualifies a context it did not run in. The linked tests identify contract
owners; their presence alone is not a passing result for a candidate.

| Obligation | Contract evidence | Current assessment status |
| --- | --- | --- |
| Discover executable commands, arguments and maturity through help and structured discovery | `command_surface_manifest.rs`: independent command-leaf oracle, real help and JSON catalog | Development build measured 2026-11-30; packaged artifacts and other platforms pending |
| Publish process outcomes consistently in help, discovery and execution | `ExitStatus`; discovery oracle checks success, failure, usage, internal failure, review and interruption | Development build measured 2026-11-30; packaged artifacts and other platforms pending |
| Keep structured results parseable and logging on stderr | `command_execution_tests.rs`, conversion and validation subprocess contracts | Direct JSON probes verified E555 locations and the linked-omission rule. Both parsers returned exit 0 for an admitted linkage and exit 1 with E209 for an entirely unspoken ordinary linkage. Both emitted a file record and summary with empty stderr. |
| Make mutations and preconditions explicit; preserve preview/apply boundaries | Discovery effect metadata; fixture-backed `fix_tests.rs`, `cache_identity_recovery.rs` and review contracts | Isolated probes show no file effects; data-operation contexts pending |
| Reject invalid invocations and handle output/terminal failure without fabricated success | CLI argument, `closed_stdout_tests.rs` and PTY contracts | Development build measured; packaged artifacts pending |
| Review every finding, coverage gap, timeout and blocked probe against actual evidence | Measurement artifacts plus finding dispositions and independent tests | Both findings of the latest measurement adjudicated below |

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

A fresh CLIARE measurement was not rerun for the 0.35.0 release. The latest
measurement below is of a development build; these changes are covered by
the subprocess contracts linked in the ledger, and the packaged 0.35.0
executables remain unmeasured.

## Unreleased output review

These unreleased changes add observable outputs. Each belongs to the
obligation named beside it.

| Surface | Change | Obligation |
| --- | --- | --- |
| `chatter-languages` | New experimental, read-only program, released beside `chatter` (not a `chatter` subcommand: its detector makes it about 216 MB). Text report, or with `--format json` one `type: file` object per input (`status` `audited`, `unreadable`, `parse_errors`, `parser_fault` or `no_declaration`) and a final `type: summary`. Exits 0 when every file was audited whatever it found, 1 when a file could not be audited, 3 on a parser fault. Discovery declares it read-only and experimental | Discovery; process outcomes; structured results parseable |

`crates/chatter-languages/tests/journey.rs` holds the JSON record shape and
exit status on an authored reversed-`@Languages` transcript. `chatter`'s own
command surface is unchanged by it. No CLIARE measurement of
`chatter-languages` has been taken.

## Latest measurement

Taken 2026-11-30 on a native development build.

- **Executable:** `chatter 0.35.0`, development profile, built from source
  identical to commit `32703fdb9`, SHA-256
  `f4c3e239a4f5fd93d7884c2c4e3c909842bb19da4e47f3051b6983c5b5153938`, on
  macOS 27.2.1 ARM64 with Rust 1.100.1.
- **Tool and budget:** CLIARE 0.1.9, isolated execution, deep profile, depth
  4, at most 200 probes, concurrency 4, 3,000 ms per probe. Tool SHA-256
  `8e3f5e3d842e3effd031e2e521916db980767292266a911057004218eda84406`.
- **Result:** traversal converged after 166 probes with all 50 discovered
  commands confirmed at runtime and no observed file effects. CLIARE
  reported experimental readiness 92/100 and shape confidence 77/100.
  It scheduled zero output contract probes.

| Finding | Disposition | Independent evidence |
| --- | --- | --- |
| No discoverable machine-readable output mode | Tool extraction gap | `validate --help` advertises `--format json`. Both backends emitted E555 as JSON, and CLI export/import preserved all six `xxx` timing cases authored at that commit. Eleven are authored now; the example harness holds each to both parsers and to the JSON round trip. |
| No `help <path> --help` form | Intentional | `<command> --help` is the canonical help for every command. |

The November 24 report's two root findings did not recur in this traversal.
A direct replay of `chatter --log-format json` still exits 2 and requests a
subcommand. The current independent E555 checks exercise the nonzero invalid
status, both related locations in text, and the primary line in JSON. The
timing checks compare exported placement outcomes and numeric intervals after
a real JSON-to-CHAT round trip.

### Earlier measurements

| Date | Executable | CLIARE | Probes | Readiness | Findings |
| --- | --- | --- | ---: | ---: | --- |
| 2026-11-24 | development build, release profile | 0.1.9 | 170 | 89 | Two reports for the expected root usage refusal and the optional help form |
| 2026-10-28 | development build | 0.1.9 | 166 | 92 | No machine-readable mode found (extraction error); `help --help` (intentional) |
| Recorded 2026-11-11 | local cargo-dist 0.34.0 candidates, ARM64 and Intel under Rosetta | 0.1.9 | 170 each | 89 | Three misreadings of the root output options (extraction errors); `help --help` (intentional) |

The raw measurement artifacts are kept by the maintainers. A shareable,
privacy-reviewed evidence packet, other platforms, signed published
artifacts, terminal behavior and data-operation contexts remain release
obligations.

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
