# Model crate agent guidance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/talkbank-model/AGENTS.md)

Read the [root guidance](../../AGENTS.md) first. This file adds the model's
ownership and boundary rules; it does not create separate gates.

## What this crate is

The typed CHAT AST (`model/`), its validation (`validation/`), cross-tier
alignment (`alignment/`), the diagnostic types (`errors/`), `WriteChat`
serialization and the `ChatParser` trait (`parser_api/`). It depends on no
parser. Both backends produce its values; every downstream crate reads them.
Tree-sitter and re2c are peers and can both drive model changes, including
malformed/recovery states. Follow
[shared model ownership](../../book/src/architecture/parser-backends.md#equal-backends-one-shared-model);
do not treat Tree-sitter's current lowering as a fixed model boundary.
Architecture: [CHAT data model](../../book/src/architecture/chat-model/chat-model.md),
[errors](../../book/src/architecture/errors-and-validation/chat-core-errors.md),
[validation](../../book/src/architecture/errors-and-validation/validation.md),
[alignment](../../book/src/architecture/alignment.md).

## Construction

- No silent defaults or sentinels in model data, ever. Preserve observed
  missing/malformed states explicitly; never invent a normal payload to make a
  constructor succeed. That causes spurious diagnostic cascades and silent
  corruption. Follow the
  [design principle](../../book/src/architecture/chat-model/chat-model.md#no-silent-defaults-or-sentinels).
- Every value with a source position carries `location: Location`
  (`Located(Span)` or `Unlocated`) and takes it as its constructor's first
  argument. There is no setter, `Default` or placeholder span. A builder
  writes `Location::Unlocated`; a parser passes its node's span. The
  serde default `Location::unlocated` exists only because located fields
  leave the AST wire and come back unlocated.
- `Span` is geometry (`start <= end`, asserted in every profile). Trusted
  producers use `Span::new`; untrusted offsets go through `Span::try_new` or
  `TryFrom<Range<usize>>`. Combine locations with `Location::or`, `map`,
  `start_point` and `span()`; a consumer that needs geometry matches and
  states its unlocated policy.
- Distinguish admitted `NonEmptyString` from `RecoveryText`, whose `Empty`
  variant preserves observed emptiness for contextual validation. Never infer
  admission from a constructor name: inspect serde and recovery paths too. `new_unchecked` and
  `from_checked_literal` are counted by the fabricated-AST ratchet; adding one
  is a reviewed exception, never a convenience.
- A header's identity is its `HeaderKind` (`model/header/header_enum/kind.rs`),
  which owns its label, its constructor from content and its empty form; match
  on the kind, never on a label string. Header payloads are built only from
  `HeaderText`, which only `HeaderContent::classify` (the one emptiness
  decision both parsers make) mints; a colon-bearing header with nothing after
  its colon is `Header::EmptyContent(EmptyHeader)`, never a payload holding
  blank text. A new payload type uses `non_empty_string_newtype!`,
  `header_content_admission!` or `closed_vocabulary!` (`model/macros.rs`),
  never an infallible constructor from a raw string.
- `ChatFile` is the mutable AST; validation consumes an aligned model
  (`AlignedChatFile`) into a read-only `ValidChatFile`, so a proof always
  covers alignment. Nothing deserializes into the accepted type and nothing
  edits it without `into_unchecked()`. JSON import does not reconstruct parser
  trust (E251 is checked at the model boundary for exactly that reason).

## Validation

- Presence decides, location points. A rule fires because the construct is in
  the model, never because it has a span; the span only chooses where the
  diagnostic points. A value with no location of its own (header payloads,
  leaf tokens) reports at `ValidationContext::field_diagnostic_location()`,
  which its parent narrowed with `with_field_location`; `Unlocated` is the
  honest answer when nothing narrowed, never `at_offset(0)`.
- Two facts, never one: `ParseHealth` taint answers whether cross-tier
  alignment is trustworthy; a tier's own failed lowering remains explicit
  rejection or an unparsed variant. GraLowering never constructs a partial
  GraTier. Recovery is not validity.
- Exhaustive matches over `UtteranceContent` and `BracketedItem`; "consecutive"
  on the main tier is `walk_words` order, never flat-index adjacency.
- A diagnostic's severity is its code's registry kind
  (`ParseError::severity`, `DiagnosticKind::severity`): an emit site chooses
  a code, never a severity. A finding that needs the other severity needs
  another code, registered with the kind that says what it means.
- Fabricated values are banned: no `_ => Separator::Comma`, no
  `unwrap_or("")`, no `Default` whose wrong value is invisible. Say unknown or
  invalid with a variant or a `Result`.

## Owners to find before writing

- Index spaces: `alignment/indices.rs` (the worked typestate graph). MOR
  items, MOR chunks, main words, phone items and authored GRA indices are not
  interchangeable; `GraHeadRef` distinguishes ROOT from a word reference.
  The Phon companion bindings (`alignment/phon.rs`) join `%mod` items
  (`ModItemIndex`), `%pho` items and syllabification words (`SylWordIndex`),
  never main words; read an item through `Utterance::mod_item`, `pho_item`
  or `SylTier::word`, never by converting an index. The main-tier alignment
  with `%mod` (`ModAlignment`) hands out the same `ModItemIndex`. "The
  `%mod` (or `%pho`) tier" is defined once, in
  `model/dependent_tier/phon/source_tier.rs`: the first tier of the kind,
  parsed or not (`Utterance::phonology_source`); do not look one up by
  matching `DependentTier::Mod` yourself. "The `%modsyl` (or `%phosyl`,
  `%phoaln`, `%phoint`) tier" is defined once too, in
  `model/dependent_tier/phon/companion.rs`: the first tier of the kind,
  parsed or refused (`Utterance::phon_companion::<K>()`); the parsed-tier
  accessors and the recorded outcome both read it. The other first-tier
  accessors are rows of the table in `model/file/utterance/accessors.rs`
  (`first_tier_accessors!`): each asks for the first tier of one variant. Everything that depends on which
  companion a tier is comes from one table, the `phon_relations!`
  invocation in `model/dependent_tier/phon/identity.rs`: the four relations
  and their parsed tier types (`PhonRelation::Tier`), what each reads
  (`BoundRelation`), `DependentTier::phon_companion_role`, the stopping
  rules, the parse-health domains and `PhonTierKind::lower`. Add a column
  there; never write a second match from kind to relation. The same file
  states the source tags (`ModSource`, `PhoSource`) and the rule numbers
  and codes (`PhonRule`). A companion body is a `PhonTierBody`
  (`Declared(NonEmptyVec<_>)` or `Empty`), so emptiness is asked once, on
  the grammar step. Parse health is asked once per companion and answered
  as `PhonBindingTrust` (`ParseHealthState::phon_binding_trust`), which
  names the recovered tiers; pass that value on, never ask again. A Phon
  binding stores counts (`SylCountMismatch`, `SlotCountMismatch`), never a
  diagnostic. The admission order (presence, group pause, for `%phoaln` the
  pause positions of rule 2.8, grammar, source words) is a private typed
  chain in
  `validation/utterance/phon_tier/sources.rs`; extend it there, never around
  it. Every Phon diagnostic, the skipped-binding warning included, is a
  finding of `PhonAdmission`; none is stored in `alignment_diagnostics`,
  and computing alignments formats none. A Phon pause has one definition
  (`PhonPauseRef::new` in `phon/notation.rs`), and a `%pho` or `%mod` word
  one constructor (`PhoWord::new`).
- What a dependent-tier label names, and what follows from the name:
  `model/dependent_tier/standard_kind.rs`. `DependentTierLabelKind::of` is
  the one classification of a label's text; `StandardDependentTierKind::body`
  is the one table from a standard tier to its body grammar, `health_tier`
  the one table to the alignment domain its damage belongs to (none for a
  tier no relationship reads), and `unreadable_body_message` the one wording
  of an unreadable structured body. Both parser backends read these; do not
  restate any of them in a backend.
- A tier line kept as source: `model/dependent_tier/unparsed.rs`.
  `UnparsedTier::new` is the one validating constructor of a retained line,
  for both parsers and for JSON: one tier line, with a label. Every
  recovery variant's payload is built from it and checks the line's label
  against its own (`UnparsedStructuredTier<L>` for the six structured
  tiers, `RefusedPhonTier<K>` for the Phon companions). Do not add a
  second route to a retained line, and do not store a label beside one. A
  parser calls `retain`, which reports a refused text as that parser's
  defect.
- A free-text tier whose body cannot be read:
  `model/dependent_tier/unreadable.rs`. `UnreadableTextTier::judge_line` is
  the one judgment, for both backends, of whether a `%com`, `%eng`, other
  standard text or `%x` body can be read (a U+0015 must open a media bullet,
  or a `%pic` reference on `%com`); it reports the one E316 and returns the
  marker, which keeps the label and location and no text. A backend reports
  nothing more for that line. Do not store a body for an unreadable tier.
- What a writer may receive: `parser_api/error_free.rs`.
  Parser admission and JSON import issue the default immutable
  `ErrorFreeChatFile`. Editing consumes `ChatFileEdit`, whose `admit` boundary
  issues a recovery-free `EditedChatFile` payload after withdrawing derived
  metadata. Sealed writers borrow admitted owners. Diagnostic readers keep
  `ErrorFreeChatFile<ValidationAttempt>` through either model outcome.
  `SharedParsedValidation` shares that same proof and native warnings through
  accepted or rejected model validation. `ParseWarnings` admits the complete
  diagnostic batch before structural admission. `UnreportedParse` retains the
  actual refused model and recovery path. Raw
  release withdraws source and derived runtime evidence. Recovery inspection
  uses the raw producer model. Raw method fixtures use `ModelReview` to retain
  completed findings and optionally withdraw validation computations from the
  same input. This preserves input provenance without issuing parse admission.
  Shared rejected readers retain `SharedValidationFailure`. Rejection repair
  consumes `RejectedChatFile::plan` before `PlannedChatRepair::apply` lends its
  draft and completes construction admission.
  Pending timing snapshots are immutable. Their consuming `into_editable`
  transition retains the name in `TimingRegenerationEdit`, and `complete`
  runs recovery admission plus construction-aware regeneration validation.
  Consumers retain the resulting complete, fresh-pending or failed owner.
  Successful model validation moves its already-owned name through
  `ValidationRecord` instead of converting it again.
  A recovery node is a line the parser could not read
  (`is_parse_recovery`); a refused Phon companion is not one.
- The two syllabification tiers are `SylTier<R>` (`ModsylTier`,
  `PhosylTier`): read a tier's kind and prefix from its relation `R`, never
  from a table beside the variant.
- Pairing, counting or aligning two tiers: `WorMainTierProjection`,
  `AlignmentSet`, `MorTier::chunks()`. A written `%wor` `xxx`, `yyy` or `www` is the slot of
  an untranscribed stretch, never a word. `UntranscribedStretch::admit`
  is the one test of a word, on either tier, and the one statement of
  which untranscribed markers have a slot (`xxx`, `yyy` and `www`; the
  proof carries the kind as `UntranscribedStatus`, and a written marker
  binds only a main-tier marker of its own kind). Its result is the proof both sides
  carry: `WorItem::from_word`, the one admission of a tier item
  and the only maker of a `WorWord`, and `WorSlotMembershipPolicy`, the
  one classification of a main-tier word, both ask it and neither tests a
  spelling. A stretch travels in its own types (`WorItem::Untranscribed`,
  `WorUntranscribedStretch`) beside the word slots, in no word count.
  Change a tier's words only through `WorTier::rewrite_words`. Travel the owner to its last verdict
  before adding a step beside it.
- Closed vocabularies (symbols, form markers, error codes) are generated under
  `generated/` from `spec/`; never hand-write a list of a closed set here.
- `errors/location.rs`, `errors/source_location.rs` and `errors/span_shift.rs`
  own `Location`, `DiagnosticLocation` and how both move after an edit.

## Rendering boundary

`WriteChat` implementations are generic over `ChatWriter` and return the sink's
associated error. Emit text, characters and decimal integers directly; do not
route through arbitrary `Display` formatting. Owned-string helpers use
`ChatString::render`, whose error type is `Infallible`; never discard a
`fmt::Result` or replace it with a panic. Existing `std::fmt::Write` sinks remain
supported and their errors must propagate. Rendering does not certify validity.

A whole file has two renderings and they are different types. Only a valid
transcript has the canonical writer (`WriteChat` on `ValidChatFile` and the
sealed `ErrorFreeDocument` owners). A model of any other standing is shown
to a person through `ChatFile::unvalidated_text()`, whose
`UnvalidatedChatText` has `into_unvalidated_string()` and
`write_unvalidated()` and nothing else that yields text or that an API
expecting CHAT accepts. Do not loop over `lines()` to
render a file, and do not add `Display`, `WriteChat`, `Deref`, `AsRef<str>` or
`Into<String>` to that type.

## Testing boundary

This crate cannot parse, so a test that needs a `ChatFile` built from CHAT
text belongs in `talkbank-parser-tests`, not here: a hand-built AST states
the input twice and can describe a shape no parser produces. Keep here the
tests of validating constructors, rejected raw inputs, wire formats,
`SpanShift`, `WriteChat` roundtrips and validation policy over values the
constructors can legitimately build. `cargo test -p talkbank-model --lib` is
the focused loop; schema doc comments regenerate `schema/chat-file.schema.json`
through `just schema-gen`.
