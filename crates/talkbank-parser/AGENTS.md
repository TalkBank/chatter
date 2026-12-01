# Tree-sitter parser agent guidance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/talkbank-parser/AGENTS.md)

Read the [root guidance](../../AGENTS.md) first. This file adds the Tree-sitter
backend's ownership and boundary rules; it does not create separate gates.
Grammar changes are governed by [grammar/AGENTS.md](../../grammar/AGENTS.md).

## What this crate is

The Tree-sitter CHAT backend: its grammar's CST lowered into
`talkbank-model` values. `api/` is the public surface (`TreeSitterParser`,
`ChatParser` impl, fragment entry points, `fragment.rs` rebasing); `parser/`
is the lowering (`chat_file_parser/`, `tree_parsing/`, `tier_parsers/`,
`typed_cst.rs`); `generated_views.rs` and `node_types.rs` are generated.
Architecture: [parsing](../../book/src/architecture/parsing.md),
[parser-model contracts](../../book/src/architecture/parser-model-contracts.md),
[parser backends](../../book/src/architecture/parser-backends.md).
Both parsers have equal standing in shared-model design; Tree-sitter was
prototyped first, not granted ownership of its syntax or recovery types.

## Generated source-bound views

- Production lowering uses the deterministic views in `generated_views.rs`.
  Enter through `ParsedSource::root`, source-bound children or selected members.
  Carry the checked `SourceSlice` into kind and model admission. Never build a
  second child placement walker or infer a rule from ERROR-node text.
- The pinned TSGU producer owns the views module and the runtime it is built
  against: the source owners, classifiers, placement kernel and edit
  arithmetic live in the vendored `vendor/tsgu-runtime` and
  `vendor/tsgu-kernel`, which the module re-exports whole. Improve missing
  generator capabilities in TSGU and regenerate through `just traversal-gen`;
  never edit the module or a vendored file. The module records its producer
  commit as `PRODUCER_REVISION`.
- A node or slice carries its admitted grammar. Build a rule's view from its
  kind wrapper (`slice.typed::<rule::Node>()`, then `rule::SourceView::of`);
  do not thread a grammar handle or classify by kind name.
- Use the ordinary rule view for a node of that kind, including a node with
  native recovery. An actual ERROR in the document position must be admitted
  as `ErrorSource` before constructing its recovered document view. Preserve
  listed recovery evidence and siblings at the scope that owns them.

## Locations

- Every model value this crate builds is located: `node_span::span_of(node)`
  is the one adapter from a CST node to a `Span`, and the constructor takes
  that span first. This crate is held at **zero** production
  `Location::Unlocated` by the fabricated-AST gate in `talkbank-parser-tests`.
  A fallback arm that reads a location "in case" it is unlocated is a defect
  here, not caution: the parser has every node's span in hand.
- `DiagnosticLocation::Unlocated` is different and allowed where a diagnostic
  truly has nothing to point at (an unrepresentable fragment origin).
- Fragment APIs (`api/fragment.rs`) wrap the caller's input in a synthetic
  envelope, parse, then rebase. The tier's own span is clamped to the caller's
  input before the move (`DependentTier::map_location`); payload spans move by
  `SpanShift`; an empty input is located at the caller's offset, zero width;
  diagnostics are rebased through the fragment's `error_sink`. Fragment
  origins and option context must describe the actual caller input.

## Recovery and diagnostics

- The shared model's
  [no-defaults/no-sentinels principle](../../book/src/architecture/chat-model/chat-model.md#no-silent-defaults-or-sentinels)
  applies to lowering: retain explicit recovery or return failure. A fabricated
  period, empty body or other plausible placeholder can cause spurious cascades
  and silent corruption. Earlier Tree-sitter behavior does not justify it.
- Recovery is not validity. Keep the whole-tree recovery backstop beside
  per-position handling; both are load-bearing. Never drop a recovery node,
  never fabricate a model value for one, never read a `MISSING` node as the
  value it stands for.
- Header content reaches the model only through
  `parser_helpers/header_slots.rs`: `HeaderSite::complete_body` is the one
  decision that the header holds no ERROR, and only its `CompleteBody` proof
  lets `read_view_body` (or `read_empty_body`, a gem's bare form, the `@Types`
  field group) lower content or the empty state. A header holding an ERROR is
  kept as `Header::Unknown` with its text, never built from the part of a
  body before the ERROR. Do not add a header reader that bypasses that proof.
- Diagnostics are architecture-native: derived from CST kinds, source-bound
  recovery evidence and the owning traversal's context. Matching another
  validator's code, wording or count is not a goal. A construct or parser bug
  is fixed by writing the spec first (`spec/`), then `just regen`.
- CA arrows and TCU markers remain separators, linkers remain linkers; no
  conversion pass promotes them to terminators
  ([CA terminator resolution](../../book/src/architecture/parser-and-grammar/ca-terminator-resolution.md)).

## Replacement ownership

`LoweredAdmission<Plan>` carries the decided plan with its model and producing
source. Word-timing replacement consumes `WordTimingCandidate<State>` through
validation, rejection planning and completed repair. Keep source, parser
findings, tier maps and model outcomes in that owner. Receipt insertion carries
the required validation phase, so later rounds use the completed observation.
The [word-timing ownership graph](../../book/src/architecture/wor-timing.md#rejected-model-repair-ownership)
records the remaining native bounds and span obligations.

## Verification

`cargo test -p talkbank-parser --lib` and the crate's `tests/integration/`
cover lowering contracts; whole-document, fragment, recovery and backend
comparison evidence lives in `talkbank-parser-tests` and
`talkbank-parser-re2c`. A grammar or traversal change needs `just regen`
first; `tree-sitter test` alone does not detect a stale `parser.c`.
