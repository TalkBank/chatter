# Toward Chatter 1.0

**Status:** Current
**Last updated:** {{git-dates:page}}

This is the public readiness contract, not a certificate that its conditions
have been met. Candidate acceptance requires revision-bound results for each
applicable condition; source descriptions and test names below are not receipts.
Version 1.0 means a documented compatibility contract and reproducible evidence,
not merely a release-number change. No date is promised here.

## Where the numbers live

`just spec-status` reports the current spec counts (rule pages by their code's
status, example files) and the CHECK assessment summary. These are page and
example counts, not a count of independent validation rules. For codes the
registry calls not implemented, prioritize rules reachable through supported
CHAT input, preserve valid and invalid examples together, and use the example
harness's per-parser results (`just examples`) and `spec/known-failures.toml`
to adjudicate backend differences.

The [generated CHECK assessment](../architecture/errors-and-validation/check-parity-audit.md)
owns the current scope, adjudication counts, completion status and reopening
criteria. This readiness record does not maintain a second CHECK status.

The [authored coverage command](testing.md#coverage-scope-and-completeness)
produces a clean-commit receipt with separate whole-file and public-fragment
exports, plus uncovered language-path spans. Reference journeys and
fault-injection runs have their own evidence profiles.

## What matters

Chatter 1.0 is judged by four properties, in this order:

1. Every valid CHAT file passes `chatter validate` and becomes a proper data
   model, and both parsers produce identical data models for it.
2. Every invalid CHAT file is flagged as invalid by both parsers.
3. Every relevant parser, validator and model path is covered by the
   authored specification and reference corpus.
4. Every behaviour users can observe is documented.

## Non-goals

These are not 1.0 work and are not reasons to change code or add tests:

- the two parsers reporting identical errors (codes, messages, counts,
  order, places);
- refining which error code or message a defect gets, beyond being accurate
  enough to act on;
- whitespace nuance beyond documenting what is accepted;
- recovery fidelity: what a recovered (lenient) parse keeps of invalid input.

## Release conditions

- Define the stable CLI, exit-code, JSON/schema and Rust API surfaces. State
  which surfaces remain experimental and test the chosen compatibility contract.
- Adjudicate every deferred spec for the stable surface. Implement missing
  behavior or document why the rule is deprecated, unreachable or deferred;
  do not activate a spec merely by changing its status.
- Ground CHECK obligations against an identified executable and fixture set.
  Keep deliberate divergences justified in the manifest. Every observed
  disagreement needs a spec or validator adjudication before data repair.
- Review typestate transitions at parsing, validation, repair and writing.
  Output-producing APIs must consume the evidence their operation requires;
  a curated label, parsed AST or recovered node is not proof of validity.
- Require backend agreement where it matters: for every valid input both
  parsers produce identical data models, and every input one parser flags as
  invalid is flagged as invalid by the other. Warnings and internal tool
  failures cannot satisfy detection. Identical diagnostics and recovered
  models are non-goals. See the [backend contract](../architecture/parser-backends.md#backend-compatibility-mandate).
  The reference and legal-example equivalence tests parse each source once
  per backend and compare the complete structures. They then consume those
  models through complete validation and compare their computed alignments
  and exported JSON, including derived language assignments. Each comparison
  retains the validated owners until its output checks finish.
- Keep generated artifacts current and reader-facing documentation consistent
  with actual commands, validation behavior and release mechanics.
- Complete the [CLIARE compliance review](cliare-compliance.md) against the
  exact packaged CLI and supported contexts. Resolve actionable findings and
  explicitly adjudicate extraction errors, blocked probes and coverage gaps;
  a historical or high scalar score cannot establish current compliance.
- Reach 100% handwritten primary parser/model/validation/transform line, region
  and branch coverage through canonical public workflows. Report generated
  code separately and prove source/feature completeness independently. Approved
  fault-injection or boundary evidence is a separate track, not a substitute
  for canonical coverage. A zero-hit recovery branch needs an actual invariant
  argument before removal; measurements alone do not prove unreachability.
- Verify registry-resolved `cargo install` for CLI and LSP as well as binary
  artifacts, supported platforms, current stable Rust and the chosen API
  compatibility surfaces. There is no older-compiler or fixed-MSRV promise;
  record the exact Rust toolchain used for candidate verification.
  Local path installs do not establish registry resolution or clean-machine
  installation. Include LSP protocol and native desktop workflows, not only
  compilation or transport-double checks.
- Review all public documentation by its owner, including runnable tutorials,
  expected outcomes and safe recovery. Have an independent operator perform
  contributor and release/recovery drills; an author-run exercise on an already
  provisioned machine is not independent handover evidence.
- Complete the approved name-pseudonymizer scope after higher-priority re2c
  obligations. Partial implementation does not waive its CLI, policy and
  documentation acceptance; real-data operation has separate authorization.
- Pass the established release gate and platform jobs on the exact release
  commit. Verify packaged artifacts and deployment using the release runbook.

## Owed type changes

Found by reviews and not yet made. Each is a type that would make a defect
unrepresentable; until it lands, the defect is possible.

- **A position belongs only to positioned diagnostics.** `DiagnosticLocation::Known`
  still carries `position: Option<LineColumn>`, where `None` means both "not
  computed yet" and "the span lies outside this text". `PositionedDiagnostics`
  is now the only route to a wire, but the field lets other code read an
  absent position as "compute it" (`resolve_clan_location` does) and so
  produce one the projection refused. Keep `ParseError` span-only and give
  the projected type a closed place: at a line and column, outside the text,
  or unlocated.
- **One projection for every surface.** The text renderer and the TUI build
  their display windows from the span again (`enhance_errors_with_source`)
  instead of reading the placed position, so there are still two
  projections of one diagnostic.
- **Internal-failure evidence keeps the positions it has.** Records for an
  internal failure list position-free findings for every attempt, but only
  a failed roundtrip reparse points into the tool's own text; a failed
  validation attempt points into the file. `FailedAttempt` should choose,
  and `FileStatus::shown()` and `into_shown()` should then agree.
- **Repairs are values, not prose.** `ParseError::suggestion` is free text,
  so `chatter fix` and editor code actions cannot apply what E531 or W110
  suggest. A suggested repair should be a span with a replacement model
  value written by the canonical writer, with the prose rendered from it.

## Evidence boundaries already in place

These are implemented mechanisms on which the release conditions build.
Constructor, policy, wire-format and real public-boundary evidence still needs
to match the candidate. A private constructor or named gate is not proof that
its admission logic or test instrument is complete.

- **CHECK mapping audit.** It reads the compiled spec registry, renders only
  mapping evidence (unmapped or nonempty curated states) and has a
  report-currency integration gate. Explicit CLAN grounding cannot silently
  succeed without its wrapper.
- **Source-bound diagnostic indexes.** `SourceIndex<'source>` owns the line
  boundaries and immutably borrows their source; its constructor is the only
  way to pair them, so a line map from another source cannot be supplied.
  Indexed callers use `enhance_errors_with_index`. One-off lookups scan the
  source prefix; repeated batches use one explicit index (O(source bytes)
  construction, O(log lines) lookup).
- **Checked diagnostic presentation.** `SourceDiagnostic` retains immutable
  original evidence and separately admits its primary/label ranges for display.
  Unavailable context carries a reason, not guessed coordinates; display-local
  spans cannot re-enter raw-source enhancement. Readable ranges do not establish
  diagnostic/source origin, even if two sources have equal lengths.
- **Prosodic validation.** `Word` passes through a private `ProsodicWord`
  measurement before its prosodic checks. It borrows the word immutably and
  owns the stress counts and the first and last spoken positions; only its
  constructor can assemble them, so they cannot describe a different word or
  outlive a mutation.
- **JSON conversion.** `chat_to_json` is the one CHAT-to-JSON route; it
  requires a `TranscriptName` and always validates in full with alignment, so
  no option can discard transcript identity, bypass E531 or emit an invalid
  file's model.
- **Deserialized model values need validation.** CHAT text cannot construct an
  empty text, phonetic or shortening segment, so E251 is implemented at the
  model validation boundary (serde-constructed values), covered by
  `test_e251_deserialized_word_content`. A wrapper type's name is not evidence
  that deserialized content is valid.
- **Schema.** The generated JSON schema is native Draft 2020-12, with `$ref`
  siblings kept as the dialect allows; consumers must support that dialect. The
  generated `BracketedItem` definition is exercised by
  `generated_ref_siblings_enforce_tag_and_payload`. `just schema-gen` is an
  explicit operation; the normal suite checks currency without writing it.
- **Generated outputs preserve unchanged files.** Generators publish through
  `scripts/generate_if_changed.py` (staging, atomic replace, identical bytes
  keep their mtime, a failed generator leaves the existing file). The spec
  artifact writer deletes only explicitly retired names in shared directories,
  and `GeneratedDir` proves exclusive generated ownership before pruning.
  `just node-types-check` and `just grammar-generate-check` verify these.
  See [Testing](testing.md#regeneration-must-preserve-unchanged-outputs).
- **Publication set.** The publication check derives every non-first-wave
  workspace package from Cargo metadata and requires `publish = false` for it;
  `--metadata-only` runs it without package assembly. It is evidence of
  publication policy and metadata only; full package and registry verification
  remain part of the release review.
- **re2c backend.** It borrows the caller's source, owns only reconstructed
  subtoken text (`Cow<str>`) and has no production `Box::leak`.
  `just verify-vendored-lexer` confirms the committed lexer against the pinned
  generator. `SinTier::from_tokens` returns `Result`; JSON remains an
  unvalidated boundary, so utterance validation descends through `%sin` items
  to report empty tokens.

## Reproducing the CHECK evidence

From the Chatter checkout:

```bash
cargo test -p talkbank-parser-tests --test integration check_mapping_audit:: --offline
cargo test -p talkbank-parser-tests --test integration check_validity_parity:: --offline
CHATTER_CLAN_RUN=/path/to/clan-run.sh \
  cargo test -p talkbank-parser-tests --test integration clan_check_grounding \
  --offline -- --ignored --nocapture
```

The wrapper resolves its default CHECK executable from the CLAN checkout;
`CLAN_BIN_DIR` selects another binary directory. Retain the file-mode PTY
wrapper. Record the CHECK executable, wrapper and parity manifest SHA-256 and
the CLAN checkout HEAD with any result: the executable hash identifies what
actually ran, while the checkout HEAD identifies only the source inspected.
These results cover the committed fixture set, not all possible CHAT input.
