# Coding Standards

**Status:** Current
**Last updated:** {{git-dates:page}}

## Rust Conventions

- **Edition**: 2024
- **Formatting**: `cargo fmt` before every commit
- **Linting**: clippy runs in `just check` and in candidate CI, not per edit. Stated in full under Rust Conventions below; do not restate it here, because this file already carried the policy twice and the two copies claimed different things.

## Error Handling

- No panics for recoverable conditions, use `thiserror`/`miette` for error types
- Use `ErrorSink` for streamed diagnostics and typed `Result` errors for
  fallible operations; these are different contracts, not competing styles.
- Streaming parser APIs return `ParseOutcome<T>` (parsed or rejected) with
  diagnostics in the sink. Whole-document Tree-sitter parsing returns
  `ParseProduct` (built or unbuildable) with collected diagnostics. Neither
  outcome alone certifies validity; see [Parser, Model, and API Contracts](../architecture/parser-model-contracts.md).

## Logging

- Library crates use `tracing` (never `println!` or `eprintln!`)
- CLI binaries write to stdout (results) and stderr (diagnostics)
- Use appropriate log levels: `error!`, `warn!`, `info!`, `debug!`, `trace!`

## Naming

- Follow standard Rust conventions (snake_case for functions, CamelCase for types)
- Conventional Commits for commit messages: `<type>[scope]: <description>`
  - Types: `feat`, `fix`, `refactor`, `test`, `docs`, `chore`

## Dependencies

**Use a best-of-class crate before writing infrastructure.** Before writing
code that is not CHAT domain logic (file writing, paths, locking, caching,
concurrency, retries, formats, CLI, HTTP, terminal or platform calls), look for
a crate, in this order:

1. [blessed.rs](https://blessed.rs/crates), the hand-curated directory of
   recommended crates (it lists `tempfile` for temporary files);
2. [lib.rs](https://lib.rs) and crates.io search (`cargo search`,
   `cargo info`);
3. the candidate's docs.rs page and source, read for its limitations.

Use the best maintained, portable option. Write it ourselves only when none
fits, and say why in the commit message.

Preferred crates:
- `clap`: CLI argument parsing
- `serde`: serialization
- `miette`: user-facing diagnostics
- `insta`: snapshot testing
- `tracing`: structured logging
- `rayon` / `crossbeam`, concurrency
- `smallvec`: small-buffer optimization
- `atomic-write-file`: atomic, portable file replacement
- `tempfile`: temporary files and directories

## Code Organization

- Keep crate boundaries clean, lower crates should not depend on higher ones
- The model crate should not depend on any parser
- Parsing code should not depend on serialization/transform code
- All CHAT parsing and serialization goes through the AST, never ad-hoc string manipulation
- Treat 10 or more named struct fields as an audit trigger. Wide boundary or
  report records can be acceptable, but wide runtime state bags need explicit
  review. See `architecture/chat-model/wide-structs.md`.

## Testing

- Prefer spec-driven tests over hand-written tests for parser behavior
- Select the needed Cargo package, target, features and test filter explicitly;
  `--tests` excludes doctests, while bare `cargo test` can include them.
- Snapshot tests with `insta` for complex output comparisons

## Generated Files

Never hand-edit generated artifacts:
- `parser.c`: generated from `grammar.js`
- `docs/errors/`: generated from the rule pages
- `crates/talkbank-parser-tests/tests/integration/generated/`: generated from the reference corpus
- `crates/talkbank-model/src/generated/symbol_sets.rs`: generated from symbol registry

Always regenerate from source inputs.

## Full Rust Standards Charter (canonical)

### Edition and Tooling

- Rust **2024 edition**.
- `cargo fmt` before committing. Use `cargo fmt` (not standalone
  `rustfmt`) for workspace-consistent formatting.
- Use the scoped commands in [Developer Verification Checks](dev-checks.md).
  `just test` selects workspace test binaries with `--tests`; doctests are
  separate in that recipe, not inherently excluded by bare `cargo test`.
- **Clippy runs in `just check` (on this host) and in candidate CI** (on
  Linux, macOS and Windows), never per edit, through `just clippy`. The recipe
  covers all targets of the one Cargo workspace, the spec crates included;
  `just check-feature-off`, which CI runs, adds `talkbank-transform` with
  default features off. The Clippy
  commands carry `-D warnings`, so
  ANY finding is red, not only a violation of the panic family the
  workspace `[lints]` table denies; test code relaxes that family via
  in-source attributes. A finding you intend to keep gets a scoped
  `#[allow]` naming the reason. See the clippy policy section above.

### Error Handling

- **No panics for recoverable conditions.** Use typed errors
  (`thiserror`); use `miette` for rich diagnostics where appropriate.
- **No silent swallowing.** Every unexpected condition must be
  handled with explicit error reporting, no `.ok()`,
  `.unwrap_or_default()`, or silent fallbacks that hide bugs.

### Output and Logging

- **Library crates:** `tracing` macros (`tracing::info!`,
  `tracing::warn!`, etc.), never `println!`/`eprintln!`.
- **CLI binaries:** results on stdout through `outln!`/`out!` (the
  `chatter` crate's `stdout.rs`), never `println!`/`print!`, which panic
  when a consumer such as `head` closes the pipe; the shared writer ends the
  command with exit status 1 instead. `eprintln!` for diagnostics; `tracing`
  for debug logging.
- **Test code:** `println!` is acceptable (cargo captures it).

### Lazy Initialization

- `LazyLock<Regex>` (from `std::sync`) for constant regex patterns.
  Never call `Regex::new()` inside functions or loops.
- `OnceLock` for per-instance memoization of runtime-determined
  values.
- Prefer `const` when possible (even better than lazy).
- All lazy init via `std::sync`, no external crate dependencies
  needed.

### Type Design

- **No boolean blindness.** Enums over bools for anything beyond
  simple on/off. This is a hard rule.
  - **Banned:** 2+ bool parameters on a function, 2+ related bool
    fields on a struct, opposite bool pairs (`foo`/`no_foo`), bool
    return where meaning is unclear without reading docs.
  - `#[derive(Default, clap::ValueEnum)]` enum with named variants.
    For clap CLI args, use `#[arg(value_enum)]` instead of
    `--flag`/`--no-flag` pairs.
  - **OK as bool:** `verbose`, `force`, `quiet`, `dry_run`, single
    `include_*`/`skip_*` flags, anything where the parameter name
    fully communicates what `true` means.
- **`BTreeMap` for deterministic JSON** in tests and snapshot tests
  (not `HashMap`). Ensures consistent, reviewable diffs.
- Prefer explicit enums over ambiguous `Option` when there are
  multiple meaningful states.

### Newtypes Over Primitives

- **No primitive obsession.** Domain values must have domain types.
  Function signatures should be self-documenting through type
  names, not parameter names.
- Use newtype structs or the model's existing wrapper constructors as
  appropriate. Use `From` only for infallible conversions; constrained input
  needs `TryFrom` or a checked constructor. Do not expose mutable/raw
  constructors or derive deserialization in a way that bypasses admission. Derive `Clone`,
  comparison or copying only when compatible with the value's ownership and
  evidence role; a consumable capability must not become freely duplicable.
  Keep constructor, wire and policy tests after introducing a newtype.
- **Scope:** Applies to public API boundaries, struct fields, and
  function signatures. Local variables inside a function body may
  use bare primitives when the context is unambiguous.
- **Parsing boundaries:** Parse raw strings into newtypes at the
  boundary (file I/O, CLI args, IPC). Interior code should never
  handle raw strings for typed values.
- **No ad-hoc format parsing.** Use real parsers (JSON:
  `serde_json`, etc.) not regex or string splitting for
  structured formats. Regex is appropriate only for flat text
  pattern matching (search, normalization, validation of simple
  formats).

### Integer Discipline

- **Distinguish meaning.** Not all `usize` values are
  interchangeable. Separate:
  - **Index**: position into a collection (`UtteranceIndex`,
    `GraIndex`)
  - **Count**: accumulated quantity (`WordCount`,
    `UtteranceCount`)
  - **Limit**: upper bound for iteration or reporting
    (`UtteranceLimit`, `WordLimit`)
  - **Threshold**: minimum value for inclusion
    (`FrequencyThreshold`)
  - **ID**: opaque identifier (`NodeId`, `SpeakerIndex`)
- Non-negative quantities use unsigned types; newtypes enforce
  domain semantics.
- **No bare numeric literals** except `0`, `1`, and simple loop
  bounds. All other numbers must be named constants. Assess whether
  each constant should be configurable.

### Closed-Set Strings and Constants

- **Closed sets must be enums.** If a string value comes from a
  known finite set (tier labels, command names, output formats),
  represent it as an `enum` with a `FromStr` parser and `Display`
  serializer. Use `Other(String)` escape hatch only when the set is
  genuinely extensible.
- **All remaining string literals must be defined constants.** No
  scattered `"mor"` or `"cod"` strings, use `TierKind::Mor` or
  `const DEFAULT_TIER: &str = "cod"`.
- **Config defaults:** Use `const` values or enum variants in
  `Default` impls, not `"string".to_owned()` (avoids runtime
  allocation, makes the default visible at the type level).

### File Path Discipline

- File paths use `PathBuf`/`&Path`, never `String`. Convert to
  strings only at display/serialization boundaries via `.display()`.
  `Path::to_string_lossy` is a disallowed method (`clippy.toml`): a use that
  only renders a path for a person or a wire format carries a scoped
  `#[allow(clippy::disallowed_methods)]` with its reason.
- A path relative to the repository or to `spec/` that identifies something
  (an example name, a page, a gate's policy entry, a fixture id) is a
  `talkbank_parser_tests::repo_paths::RelPath`: built from a host path's
  components or from text through the validating `RelPath::parse`, always
  spelled with `/`, and compared, keyed and looked up only as that type.
  `RelPath::on_disk_under` turns it back into a host path.
- Distinguish base filename (e.g., `MediaFilename` newtype, no
  extension) from full filesystem path (`PathBuf`).
- Use `.display()` for user-facing output. Lossy text is not a unique path
  identity and must not silently become a cache key or hash input. Preserve
  native path identity, or explicitly admit a validated wire representation
  appropriate to the cache/protocol.

### Configurability

- Hardcoded thresholds and limits belong in config struct fields
  with documented defaults.
- If a default is useful to change per-invocation → CLI flag.
- If a default is useful to change per-user → future `defaults.toml`
  file (not yet implemented).
- Config structs must be constructible in tests without filesystem
  or network access.

### Rustdoc as Primary Documentation

- **Types are the primary documentation layer.** A reader of
  crates.io rustdocs should understand the domain by reading type
  definitions alone.
- Every `pub` type and function must have a doc comment explaining
  role, ownership, invariants, and CHAT manual references where
  applicable.
- Newtypes must document valid values, units, and meaningful
  operations.
- Enum variants must document when each variant applies.

The book gate checks Rust and schema links against the reviewed CHAT manual
revision in `crates/talkbank-derive/references/chat-manual-anchors.txt`. To refresh the index, run
`python3 scripts/check_chat_manual_anchors.py extract <manual-checkout> <full-revision>`
and review the generated index and link changes together. The extractor reads
the HTML from the selected Git object and records the byte digest.

Use `#[chat_model(construct("Manual_Anchor", "grammar_node"))]` for a
reviewed CHAT construct and `#[chat_model(infrastructure)]` for a
support type. The attribute validates both references at compilation and
adds them to rustdoc. Regenerate the named grammar node reference index
with `just model-doc-grammar-gen` after a grammar shape change. It runs as
part of `just regen`. The book gate checks the committed index against the
grammar node inventory.

### File Size Limits

- **Recommended:** ≤400 lines per file.
- **Hard limit:** ≤800 lines per file (must be split).

### Testability

- **No global mutable state.** All command state flows through
  explicit `State` types (the `AnalysisCommand` trait pattern).
  Enforce this going forward.
- Config structs must be constructible in tests without filesystem,
  network, or environment setup.
- Stateful resources (caches, pools, registries) must accept
  injected dependencies for test control.

### Refactoring Triggers

Stop and refactor when you see:

- `x: i32, y: i32` for domain data → use domain structs
- `start_ms: u64, end_ms: u64` → use `TimestampMs` newtype or
  `TimeSpan` struct
- `fn foo(lang: &str, speaker: &str, path: &str)` → use
  `LanguageCode`, `SpeakerId`, typed path
- Multiple booleans for state → use enum with variants
- `fn foo(a: bool, b: bool)` or `--flag`/`--no-flag` pairs → use
  enum with `clap::ValueEnum`
- `fn parse() -> Option<T>` where failure reason matters → use
  `Result<T, ParseError>`
- `match s { "win" => ... }` on raw strings → parse to `enum` at
  boundary
- `"mor"` or `"cod"` string literals → use `TierKind::Mor` or
  `TierKind::Cod`
- `limit: usize` or `max_X: usize` → use domain-specific newtype
  (`UtteranceLimit`, `WordLimit`)
- Bare `0.5` or `60` in logic → named constant or config field
- Regex or `split()`/`find()` on XML, JSON, or other structured
  formats → use a proper parser
