# Correctness Architecture

**Status:** Current evidence contract with retained historical design narrative
**Last modified:** {{git-dates:page}}

This chapter retains the design reasoning that motivated the correctness work.
Its historical inventories, proposed migrations and deletion estimates are not
the current work queue, a release receipt or authority to change the tree.
Current contracts and the historical narrative are separated below so a
successor does not mistake an old proposal for an implemented invariant.

## Current evidence contract

- The target remains 100% handwritten primary parser, model, alignment,
  validation and transform line, region and branch coverage through canonical
  spec and reference workflows. Report alignment and validation as model
  subsets. Generated behavior and boundary/fault-injection evidence remain
  separate. Source, feature and semantic completeness need their own evidence;
  a percentage alone proves none of them. See
  [Coverage scope and completeness](testing.md#coverage-scope-and-completeness).
- Preserve legal controls, invalid boundaries, constructor/wire tests and
  genuine recovery/internal-failure handling. CHAT unreachability or zero
  marginal coverage does not prove a test or branch redundant. Types must close
  producer and consumer bypasses; their admitting constructors still need tests.
  See [Adding tests](testing.md#adding-tests-and-when-not-to).
- Use the [Spec Workflow](spec-workflow.md) and
  [Spec System](../architecture/spec-system.md) for current claims, authored CST
  review, example claims and artifact ownership. Historical proposals
  below to delete authored CSTs, derive implementation status from observed
  diagnostics or introduce exact-code/model claims are not current schema
  instructions. Corpus generation now checks each authored CST at its exact
  source range. Complete CHAT sources and fragment wrappers also keep their
  authored scope in the generated Rust fixtures. Review a disagreement against
  the intended CHAT construct before editing its expectation.
- Use the finite, Chatter-authored corpus for correctness work and release
  qualification. Adjudicated production observations inform synthetic
  controls. Keep the original observations outside Chatter. CHECK's
  [single assessment authority](../architecture/errors-and-validation/check-parity-audit.md)
  owns its scope and reopening rules.
- Use [Developer Verification Checks](dev-checks.md) for current commands,
  prerequisites and publication checks. The historical guard, timing estimates,
  automatic-gate proposals and broad coverage commands below are not a current
  execution recipe. Recover source-bound evidence before proposing another run.
- Use [Toward Chatter 1.0](one-zero-readiness.md) for release conditions.
  Coverage, successful tests and generated-file currency do not independently
  establish distribution, platform, compatibility or handover readiness.
- Carry completed computations through source-bound phase capabilities.
  Downstream consumers use the established result instead of revalidating,
  reparsing or traversing again to recover it. Mutation consumes or invalidates
  affected evidence. Each review identifies repeated work removed and the
  distinct result that justifies any additional pass. Keep admission, policy
  and wire tests while deleting tests for states the types make unreachable.

## Static-verification targets

Compiler-enforced ownership already binds source text to `MappedPlan`,
assembly to its producer-owned mapping and pending timing to its immutable
snapshot. A consuming regeneration draft retains the original transcript name
and completes construction admission before returning current evidence.
Negative compiler controls pin these public capabilities.

The following algorithmic obligations guide mechanized verification. The byte
model and the production splice coordinate arithmetic have checked proofs.
Source admission, string operation models and assembler refinement retain
open obligations. Each proof record pins the production source, input/output
model, assumptions, integer width or bounds, exact theorem and replay command.

| Priority | Production target | Residual property |
| --- | --- | --- |
| First | `MappedPlan::assemble` in `splice/mapping.rs` | Output equals the ordered concatenation of original untouched segments and declared replacement bytes, with exact recorded length |
| Partially checked | `mapped_edit_sites` and `mapping/offsets.rs` | The offset kernel proves placement, overflow refusal and final extent for ordered ranges. Source bounds, UTF-8 admission, sorting and wrapper correspondence have native qualification. |
| Follow-up | `WordTimingCandidate::reduce` and private tier attribution | Every successful reduction strictly decreases the finite retained-tier population, preserves source-bound removal identity and carries the monotone required validation phase |

For the first target, let admitted source bytes be `s` of length `n`, with
ordered targets `[a_i, b_i)` and replacement byte sequences `r_i`. Insertions
have `a_i = b_i`. The admission policy rejects equal-start targets and
intersecting extents. The intended output is
`s[0..a_0] ++ r_0 ++ s[b_0..a_1] ++ r_1 ++ ... ++ s[b_last..n]`.
The empty plan returns all of `s`. Each `MappedEdit::spliced` interval must name
exactly its `r_i` bytes in this output, including zero-width deletions.

```mermaid
flowchart TD
    raw[Input text and edit proposals] -->|Check source bounds and UTF-8| bounded[BoundedEdits]
    bounded -->|Sort and refuse overlaps| offsets[Consume mapped prefix and compute coordinates]
    offsets --> plan[Source-bound MappedPlan]
    offsets -. same Rust bodies .-> verus[Verus checks the arithmetic transitions]
    plan --> assembly[Production assembly]
    assembly --> verifier[Runtime byte comparison]
    verifier --> receipt[ByteVerifiedSplice]
    plan -. admission correspondence pending .-> model[Lean byte concatenation and extent theorems]
    assembly -. string operations and refinement pending .-> model
```

The proposed proof model treats Rust strings as valid UTF-8 byte sequences,
source borrows as immutable, allocation as available for the admitted output
extent, and offsets as machine-width integers with explicit overflow refusal.
The actual proof tool must qualify its models for slicing, sorting, vectors,
strings and checked arithmetic. A bounded result records its exact bounds.
An all-length result requires a model covering the complete reachable operation.

The owned `MappedPlan::apply_verified` path currently assembles the output and
then walks those same bytes for verification. A completed theorem for that
exact production assembler could justify removing this second linear
byte-comparison traversal. The independently supplied candidate accepted by
`verify_splice` has its own runtime byte-comparison obligation. Edit meaning belongs to the catalog and
policy owners, while real parser and editor controls establish source/model
identity, recovery behavior and diagnostics. The production assembler's theorem
would qualify that concrete transformation. Proof extraction and generated
files acquire evidence only through successful checking of the stated theorem.

### Checked foundations and the Rust bridge

`proofs/splice-assembly` contains a Lean 4.35.0 standard-library package with
five checked theorems. `Edit source` retains bounds for its exact source value.
`OrderedFrom` retains cursor ordering, and `Plan source` also requires strictly
ordered target starts. The accumulator theorem equates the iterative model
with a declarative concatenation of untouched gaps, replacements and the final
tail. Its length theorem states
`output.length + removed = source.length + inserted` for every admitted plan.
These results quantify over arbitrary finite byte lists and natural-number
offsets. The five axiom guards pin their dependencies to `propext` and
`Quot.sound`.

The proof package's README owns replay commands and the pinned Rust source
population. Its source-hash check identifies the implementation under review.
Rust-to-model correspondence, checked machine-word arithmetic and UTF-8 string
boundaries remain explicit production proof obligations.

A Hax 0.5.0, Charon nightly-2026.10.31 and Aeneas build-2b9e3ea trial emitted
the actual production assembler and loop. CoreModels v0.3.41 reaches four
observed string-operation model gaps at Lean elaboration, covering string
access, indexing, append and initial capacity. The extracted loop therefore
awaits library-model qualification and its refinement proof. The byte-model
package currently owns the five foundation theorems. The independent Unicode
reverse-edit oracle continues to compare production arithmetic and output with
a separately constructed expected result.

The assembly proof has four unweighted obligations. The byte-model recurrence
and extent foundation is checked. Rust admission and extent correspondence is
partially checked, covering the numeric transition. String/allocation models
and extracted-loop refinement remain pending.

### Checked production coordinate arithmetic

`BoundedEdits` keeps the exact source and immutable edit inputs after the
bounds and UTF-8 checks. Its consuming mapper sorts by original start and
refuses overlaps and repeated starts. It passes ordered numbers to the private
`MappedPrefix`. That prefix consumes its previous state on each edit and
returns the replacement interval and the state needed by the next edit.

The Verus replay reads `mapping/offsets.rs`, the same stable Rust module the
transform crate compiles, and adds contracts without rewriting its executable
bodies. The empty prefix starts at zero. Each successful transition advances
by the untouched gap and then the replacement length, and the final transition
includes the source tail. Overflow returns the original operands at the first
unrepresentable coordinate. Once a replacement end fits in `usize`, all
inserted bytes through that replacement fit as well. The transition uses that
fact to remove one checked addition per accepted edit.

The arithmetic theorem assumes ordered numeric ranges and a final source
length at least as large as the last edit end. `BoundedEdits` establishes
those premises in production. The proof covers the offset kernel, including
the empty state, extension and finish. Native tests exercise the wrapper,
public error conversion, Unicode coordinates, actual assembly and the byte
gate. See the [repository proof package](https://github.com/TalkBank/chatter/tree/main/proofs/splice-assembly)
for the isolated replay command.

### Practical value and scheduling

The five checked theorems support the byte model. The owned assembler and
independent candidate entry point both continue to verify the resulting bytes.
In a release-optimized microbenchmark of the splice layer, bulk segment
comparison reduced the successful scan for a 1 MiB source with one edit from
393 µs to 20 µs. Assembly plus verification fell from 405 µs to 33 µs. The run
repeated committed seed bytes and timed already mapped edits with warm buffers.
It measures the splice operation in isolation from parsing, file I/O and the
CLI. Refusal retains the first differing byte offset.

Verus `0.2026.11.02.8bf68ee` was tried on a projection containing the production
assembler's exact body. It stopped at `String::with_capacity`. Providing the
empty destination separately exposed a second gap: the available range
indexing specification did not establish the returned substring's bytes.
An experimental loop using `str::split_at` proved byte concatenation and output
length from an empty buffer and already-admitted, source-bound UTF-8 edit
ranges with a recorded extent. Omitting the final tail append caused the proof
to fail. The evidence covers the projected loop under those preconditions.
Production mapping admission, allocation, and correspondence to the current
indexing-based assembler remain open. The trial leaves the Lean package and
independent Unicode reverse-edit oracle in use.

The pinned CoreModels package maps Rust `String` to Lean `String`, while Aeneas
maps Rust `str` to `Slice U8`. A dereference model must connect the UTF-8 byte
view of those representations. Indexing needs its source-bound character and
extent admissions, append needs byte-concatenation correspondence, and capacity
needs an explicit allocation model. Filling the four missing operation names
alone would leave that correspondence unresolved.

Library-model development is deferred while the audit follows source ownership,
carried computations and Phon release qualification. The runtime verifier and
independent Unicode oracle retain their current roles.

Further proof work starts with a concrete failure in a production path and a
property that remains after designing the types. The splice example addresses
an error the assembler and the byte gate could share through their coordinate
map. For the editor, a comparable candidate is byte to UTF-16 round-trip
correctness at representable boundaries of an immutable source. Actual client
positions, document revisions and protocol effects continue to have their
own boundary contracts.

## Historical design narrative

**Everything following this heading is retained design history, including its
uses of “today,” “current,” “must,” and “deleted.”** Some proposals were later
implemented, some changed and others remain unresolved. The narrative is kept
to explain alternatives and earlier measurements, not to issue blanket deletion
or redesign instructions. A specific change needs current source evidence and
the applicable approval, not an old count or table entry. In particular, a
property test samples inputs; it is not a proof of universal quantification.

The [appendix](#appendix-a-how-every-number-here-was-produced) preserves the old
measurement commands. Their presence does not bind a number to today's source,
prove that the population was complete, or justify rerunning them by default.

## Properties of the gate mechanism and the measured suite

These are properties of the current machinery, stated as design a successor
must preserve. Counts are re-derived with the commands in Appendix A.

**The whole suite can be run.** Chatter's whole suite runs in well under a
minute, so the workspace guard permits running tests freely. A guard that
prevents measurement prevents the work it protects.

**Dead snapshots are found with two independent witnesses.** A snapshot is dead
only if it is unreferenced by a run AND no test function of that name exists
anywhere, or it is an exact duplicate at another path, or its crate prefix names
a target that no longer exists. A witness a different function can satisfy is
not a witness (`fn pho_tier` matches the accessor `pho_tier(`). The strict
test run, `just test-workspace`, rejects an unreferenced snapshot in the same
run that tests the workspace, in CI on every platform.

**Undemonstrated codes are read from the registry.** `spec/codes/error-codes.toml`
carries a status for every code, and three of its values legitimately have no
example: `not_implemented`, `deprecated` and `unreachable_from_chat`. A code is
undemonstrated only when it has none of those and no example. Production code
names a rule by its `ErrorCode` VARIANT, not by its number, and the number is
what a maintainer writes in comments; any scan for "is this code applied" must
use the registry's `variant` field over non-comment code.

**Plain construction and parsed syntax have different contracts.**
`Word::new(location, WordText::new(text)?)` constructs one plain lexical leaf;
`non_empty_literal!` supplies compile-time admission for literal text. The old
`Word::simple` and unchecked word/text constructors have been removed. Neither
plain construction nor nonempty admission parses CHAT markers: a literal
`un+do` is not a structured compound. Tests of authored CHAT must obtain their
values from a parser, while constructor, wire-format and validation-policy tests
remain at the model boundary. JSON recovery still admits malformed payloads and
requires validation. The fabrication ratchet excludes comments and string
literals, so historical explanations of removed APIs do not count as live calls.

*Since retired: the construct specifications and the generated grammar corpus
described in the next two paragraphs no longer exist. Valid constructs are
standalone example files under `spec/notation/`, and grammar shape is pinned only
by the hand-maintained cases under `grammar/test/corpus/manual/`.*

**The grammar corpus is self-certifying where it is generated.** No construct
spec declares an expected tree, and the branch that could set one is
unreachable, since it fires only for a `chat-file` or `document` input fence
that no spec uses. The field the corpus test asserts is `full_cst`, the
whole-document tree, so every GENERATED corpus case expects exactly what the
parser produced when the case was written: a wrong grammar rule regenerates a
wrong expectation and passes. The cases under `grammar/test/corpus/manual/` are
hand-authored and no generator touches them, so "self-certifying" is true of
the generated tree, not of the corpus.

The human-authored expectation is disconnected, not missing. Almost every
construct spec carries a fragment `cst` block and nothing asserts one: the
accessor is reachable only through a dead branch, the one function that would
compare it has no caller, and the sole gate on the block is a paren-balance
check whose own doc comment says the block is read only by humans. Many of those
blocks name node types the grammar does not have, and many contain a literal
`...` ellipsis. So "make the corpus assert the fragment the human wrote" is not
available as stated; the options are to repair the blocks first, or to make
`full_cst` required and derive it once under review, which buys review rather
than authorship. Either way the change is in
`spec/tools/src/output/tree_sitter.rs` around the substitution, and it
regenerates every generated case.

### How the gate-probe mechanism is built

Every gate must be able to fail, and the mechanism that proves it is itself
built so that its two advertised properties are not reachable around.

- **A clean verdict cannot be composed by its author.** A tuple variant of a
  public enum is a public constructor of whatever it holds, so `Outcome`
  carries no `Clean(String, Examined)` that would pair any summary with any
  witness. A clean verdict is produced only through `ReadTree::clean`, which
  requires the `Examined` witness. An absent directory mints a different
  witness from an empty one, so a gate whose whole scope was removed cannot
  report clean over nothing.
- **A probe suite always contains a real planted violation.** `ProbeSuite`'s
  constructor takes the first refusal as arguments and adds the control probe
  itself, so a suite with no probes and a suite of only the control (which
  satisfies "a gate that rejects everything" because a control IS a `MustPass`)
  are unconstructible, and there are no runtime checks for them.
- **A gate's tier is the caller's.** Each gate `Precondition` is compared at a
  tier: `Precondition::at` returns `Unmet::{Skip, Fail}` rather than an `if` on
  a bool inside a test. The tier is a private recipe ARGUMENT (`_test tier`),
  so `just test` and `just check` run at `inner-loop` (a missing input is a
  skip) and CI's test runs (`just test-workspace` on Linux, macOS and
  Windows) run strict (a missing input is a failure); a gate that can skip
  itself in CI is the state the mechanism exists to forbid.
- **A gate cannot open a second tree.** `Tree::live` is public and
  `pub(crate)` is no barrier inside the crate, and no type expresses "do not
  open a second tree". `gate_discipline` is a registered gate that reads the
  `fn check` body of every file declaring `impl Gate for` and refuses the calls
  that reach a checkout directly, scoped to those bodies so a helper in the same
  file may still build its own tree.
- **A walk failure is plantable.** A directory enumeration that fails is a
  `TreeEdit` set, so a walking gate proves its walk-failure half like any other
  rule, instead of declaring it unprobeable.
- **Ratchets are gates, not scripts.** A check written as Python under
  `scripts/` is at the wrong altitude; `scripts/lint/` holds no ratchet. The
  fabricated-AST gate counts neither comments nor string literals, and the
  demonstration gate decides whether a file IS a code's spec file rather than
  merely documents the code (`E202_missing_form_type` documents E202; it is not
  E202's file).
- **Fragment entry points rebase diagnostics, not sinks.** `rebase` moves the
  model; a diagnostic already handed to a sink is past moving, so the re2c
  fragment entry points do not pass the caller's raw sink into fallible `%gra`
  lowering.

What the mechanism cannot reach:

- A probe's plant and its expected message are both its author's invention, so
  a green suite certifies the author's understanding of the rule, not the rule.
- The unproven-rule record is two hand-written lists reconciled by a test, which
  catches drift between two files and is NOT the ratchet-against-reality that
  `UNPROTECTED` is. Deriving it needs a per-gate vocabulary of rule identifiers
  that a probe and an unproven entry each name, so the unproven set becomes
  `rules() - probed()`.
- The mechanism is general repository infrastructure living in a CHAT
  test-support crate, which is why `talkbank-parser-re2c`'s parity gate cannot
  register in `ALL` and keeps a degraded two-case copy of the shape.
- A speedup of one piece is not a speedup of the loop. Parallelising the probe
  run made the standalone binary faster and `just test` slower (`cargo test`
  already runs test binaries in parallel), and a shared read cache showed the
  reads were never the cost; time the loop, not the piece. The remaining lever
  is memoizing the derived per-file artifact each hygiene probe rebuilds (the
  blanked source), which needs a key a planted file invalidates.

## The thesis

1. **The spec system is the single normative source** of what CHAT is and what
   chatter must do. A claim about correctness that is not written in `spec/` is
   not a claim chatter makes.
2. **Everything else is derived from it, or is a property no example can
   express, or is deleted.** There is no fourth category. A test that is none
   of those three is volume, and volume is not evidence.
3. **Coverage is the completeness proof.** An unreached branch is either a
   missing spec example or dead code. Those are the only two verdicts, and each
   has a named consequence.
4. **Nothing depends on private data.** A successor who can read only this
   repository can run every gate, add every kind of evidence, and adjudicate
   every failure. The production corpus is read for evidence about which paths
   matter; its findings land as committed fixtures, and then it is not needed
   again.

## The answers, in one screen

**What proves what.** Six evidence classes, and nothing outside them survives:
spec examples (normative), comparisons (experimental backend and adjudicated CHECK fixtures), properties
(universally quantified), boundary tests (subprocess, stdio, cross-process),
algorithm units (behaviour no type can hold), and derived artifacts (which
prove nothing and are the mechanism). Section
[What proves what](#what-proves-what-six-classes-and-nothing-else) is the
table.

**Where to add evidence when you fix a bug.** A wrong verdict on CHAT input is
an example file with a claim row in `spec/rules/<CODE>/`. A wrong parse shape is a valid
example file under `spec/notation/`, whose model both parsers must produce identically, plus a
hand-maintained Tree-sitter corpus case under `grammar/test/corpus/manual/` when the grammar's
node shape itself is the point. An invariant over all inputs is a property test with a real case
budget. A bug that only appears through the CLI, the LSP or the desktop app is
a boundary test in that crate. A backend missing an error the other reports needs
an authored example and same-verdict evidence; different diagnostic codes alone
are not a defect. See
[Where evidence goes](#where-evidence-goes-when-you-fix-a-bug).

**What you may delete.** 335 orphaned snapshot files, a duplicated roundtrip
harness, a second error corpus at the repository root, a hand-mirrored CLI
command list, 137 rotted CST blocks, and roughly 210 unit tests that a type
change makes unwritable. Sizes and receipts in
[What is deleted](#what-is-deleted-with-sizes).

**How you know the suite is complete rather than green.** Three questions, three
instruments: did anything RUN the code (coverage attribution), did anything
OBSERVE what it did (mutation, scoped), and is what it does RIGHT (the oracles,
and human adjudication against the format authority). The first two are gated.
The third cannot be, and
[What the criterion cannot cover](#what-the-criterion-cannot-cover) says so
plainly.

## The one architectural fact that explains the current shape

`talkbank-model` cannot parse a CHAT file.

Its `Cargo.toml` declares no parser dependency; its dev-dependencies are
`insta`, `proptest` and `tokio`. It holds 671 of the repository's 2,868 test
attributes, 23% of the suite, and not one of those tests can turn CHAT text
into a model. Every one of them fabricates the AST it then judges. Repository
wide there are 288 `new_unchecked` call sites and 403 `Span::DUMMY`
constructions, the large majority of both inside that crate.

`Span::DUMMY` was `Span { start: 0, end: 0 }`, which is also the legal
zero-width position at the first byte of a file. The type carried a long
comment about this, opening with `KNOWN HAZARD, for maintainers` and conceding
that "the VALUE is still overloaded, and that part is not fixed". That comment
was a receipt: prose is gated by nothing, so a paragraph explaining why
something is safe is a work item with an address, not a mitigation. The
address was paid on 2026-10-18: a value with no source position is
`Location::Unlocated`, a variant, and the sentinel is gone from the language
(see row 8 below and the [errors page](../architecture/errors-and-validation/chat-core-errors.md)).

Three consequences follow from that single fact, and together they explain the
shape of everything else:

- **The spec corpus cannot reach the validation rules.** 436 spec examples are
  lowered into real `.cha` files and run through both stages, and they are the
  best evidence in the tree. But a rule that only fires on a shape the parser
  never produces cannot be demonstrated by any file, so those rules were
  demonstrated by hand-built models instead, in the crate that cannot parse.
  The E232 spec page of the time said this in its own words: the parser never
  constructs such a word from real input.
- **The test states the input twice.** A hand-built test writes the raw text in
  a comment or a string, and the parsed structure separately, and nothing forces
  the two to agree. A test that fabricates its own input cannot be wrong about
  the format, only about itself.
- **Volume accumulated as compensation.** 679 committed snapshot files totalling
  4.36 MB, of which 335 name a reference-corpus stem that does not exist; a roundtrip gate
  implemented twice over the same 107 files; and a second error corpus at
  `tests/error_corpus/`, 26 tracked files, whose generator walked one parent
  too many and had been writing a full corpus BESIDE the repository,
  touching nothing tracked. Confirmed by the 66 files it had left there.
  Fixed 2026-09-07; the duplication with the spec-derived corpus remains.

The redesign therefore begins with a type change, not a test cull. Make the AST
constructible only from a parse product, and the 671-test family stops
compiling. It does not get better tests; it stops being writable, and it has to
move onto spec-derived input, which is the permanent deliverable anyway.

## What proves what: six classes, and nothing else

| Class | What only this class can prove | Where | Size today | Who may add |
|---|---|---|---|---|
| **SPEC (normative)** | That a stated input violates, or does not violate, a stated rule. The only artifact a successor with no corpus can read and act on. | `spec/rules/`, `spec/notation/`, `spec/gallery/` (standalone example files with claim tables) | one example harness, run on both parsers | Anyone. This is the default destination for new evidence. |
| **COMPARISON** | A disagreement requiring independent policy adjudication; neither implementation is an oracle. | [Authoritative CHECK assessment](../architecture/errors-and-validation/check-parity-audit.md); experimental re2c comparisons | Derived by the owning reports | Add independently justified regression evidence, not diagnostic mimicry. |
| **PROPERTY** | A statement quantified over all inputs: never panics, roundtrip, span arithmetic, cleaned-text invariants. The spec format has no quantifier and never will. | `talkbank-parser-tests/tests/integration/property_tests/` | 27 files, 18 `proptest!` blocks | Anyone, at a real case budget (see below). |
| **BOUNDARY** | Behaviour of the actual seam: argv, exit codes, stdout contracts, LSP stdio lifecycle, Tauri async runtime, cross-process cache. No type of ours reaches the outside world. | `crates/chatter/tests/integration` (269 attrs, 136 spawns), `talkbank-lsp` stdio tests, `apps/chatter-desktop/src-tauri/tests` | 147 of 2,868 attrs (5.1%) reach a subprocess or runtime | Anyone. This class should GROW. |
| **ALGORITHM UNIT** | Behaviour no signature describes and no type can hold: number-to-words, POS mapping. | `talkbank-transform/src/num_words/`, `clan_ud_mapping.rs` | 65 attrs | Anyone, labelled in source with the category. |
| **DERIVED ARTIFACT** | Nothing. These are the mechanism, not the evidence: generated tests, the corpus sexp pins, the published error pages. | the seven registry artifacts | about 880 files written by one command | Nobody by hand. A generator owns every byte. |

There is a seventh class, and it is transitional by design:

| Class | Rule |
|---|---|
| **PRODUCTION ATTESTATION** | Retained production evidence supplies candidates for independently specified rules and minimal sanitized fixtures. Ordinary correctness tests consume the committed finite corpus. Production differential runs are not a release or CI requirement; completing the spec/reference coverage removes the need for that heavyweight process. An occurrence in production does not establish validity. |

**The rule that makes this a design and not a taxonomy: a test that is not in
one of these classes is deleted.** Not deprecated, not annotated, deleted. If
deleting it feels wrong, it belongs to a class and the class is the place to say
so, in one line, in the source.

## The normative core

### What a spec example can say today

| Property | How |
|---|---|
| "this input reports X at line N" | a claim row: `X line N` (or `X end of file`) |
| "this input reports nothing at all" | a claim row: `nothing` |
| "this input reports X and Y" | a claim row listing both, separated by `;` |
| "the grammar produces exactly this tree" | a tree-sitter corpus case |
| "this parses with zero diagnostics" | a notation or gallery example claimed `nothing` |
| "this valid input roundtrips" | every `nothing` example, through CHAT and JSON, checked by the harness |

The meaning of a claim has exactly one owner, `example_claims::judge`, and the
example harness calls it for both parsers. Keep that. It is the single best structural property of the
system, alongside the artifact registry.

### What it cannot say, and what the redesign adds

It cannot state a property over all inputs, an idempotence, a preservation
invariant other than the whole-file roundtrip, a performance bound, a claim
about the parsed MODEL, a claim about the exact code SET, or anything about the
CLI, LSP, transform layer or desktop app. Most of those stay outside forever;
that is what the PROPERTY and BOUNDARY classes are for.

Three of them must move inside, because without them the spec cannot carry the
completeness criterion:

**1. The exact per-stage code set becomes claimable.** Today, extra codes always
pass: the claim is set membership, so "E316 fired instead of the rule you meant"
is a recorded observation rather than a failing state. The snapshot already
holds the exact per-stage sets. Promote them from observation to claim wherever
a human has adjudicated them, and leave the rest observed. This is the smallest
change that makes a spec example a statement about chatter's behaviour rather
than about one bit of it.

**2. A construct spec claims a MODEL, not a CST.** (Superseded: the construct
specifications were retired instead. Each valid construct is now a standalone
example file whose model the harness requires both parsers to produce
identically.) The authored
`## Expected CST` block is dead data and has rotted: 137 of the 138 construct
examples carry one, and 41 of them name at least one node type the grammar does
not have (25 distinct dead names, led by `initial_word_segment` in 18 files).
The generator ignores the block entirely and substitutes the parser's own
`to_sexp()`, so the committed expectation is a recording of what the parser did.

Two repairs were available and they conflict. Making the authored CST normative
is the wrong one: a CST is a statement about the grammar's internal node names,
which change legitimately under refactoring, and 41 rotted blocks are the
receipt for exactly that. The model is the published contract; it has a JSON
schema, and that schema is already gated. So:

- the `## Expected CST` block, the unread `## Metadata` section, `update_cst`
  (a library function that writes into a human-authored spec file, bypassing the
  `.human-authored` marker, one call away from being re-enabled) and the second
  format reference are DELETED;
- a construct spec gains a declared model projection, which the generated test
  asserts, replacing the 138 bodies that today parse a string and discard the
  result;
- the sexp corpus stays and is relabelled honestly as a derived regression pin.
  It catches an accidental grammar change at the node level, which nothing else
  does. It is not a specification and must stop being described as one.

**3. An example and an emit site name the same rule.** Codes are emitted from
many branches: 670 `ErrorCode::` references over 214 distinct variants, 133 of
them referenced more than once, and `ErrorCode::TreeParsingError` (E316) alone
appearing 83 times. A per-code example demonstrates that a code CAN fire, never
that a given site can. Until an emit site and an example can name the same
identifier, "every reachable branch" is checkable only by instrumentation, never
by the spec. Adding that identifier is what lets the two meet.

### Two smaller repairs that the criterion depends on

- **Derive `status` from the snapshot.** It is authored today, and the format
  reference admits it. The system already knows, per example, whether a code
  fires. Leave only the genuine adjudications (`deprecated`,
  `unreachable_from_chat`) to a human.
- **Make the drop-outs visible.** 117 examples qualify for the tree-sitter error
  corpus and 71 files exist; the 46 that fall out are announced as generation-time
  stderr and leave no committed trace. They become a committed, gated list with a
  reason per entry, in the shape `node_coverage.rs` already uses, where an entry
  that becomes covered FAILS so the list cannot rot.

## The completeness criterion

### Coverage target and finite evidence

The target is 100% line, region and branch coverage of handwritten parser,
model, validation and transform code. Tree-sitter has first priority; re2c
remains experimental and lower priority. Generated code is reported separately. Uncovered executable
behavior remains work: do not exclude it or fabricate an impossible model to
raise the percentage. A path removed through a type invariant needs evidence
that the invariant holds at its producer and that no consumer bypass remains.

Coverage does not establish semantic completeness. Pair independently authored
spec expectations with legal boundaries, invalid witnesses, reference-corpus
combinations, and adjudicated CHECK behavior. Preserve constructor and wire
boundary tests where those APIs admit inputs that CHAT parsing cannot produce.

Reference-corpus traversal, roundtrip and backend comparison tests admit their
inputs through `talkbank_parser_tests::chat_corpus::ChatCorpus`. Its constructor
requires a nonempty recursive file inventory and reads every source before
returning. Missing directories, walk errors and unreadable sources fail the
measurement; the type does not certify CHAT validity. Directory enumeration
must never silently shrink the measured population.

An example is validated under its own file stem, or under the name its
directory's `transcript-names.toml` gives it, spelled exactly (a decomposed
Unicode name, or two names differing only in case, cannot be tracked file
names). The harness and the CHECK comparison write a copy under that name, so
filename-sensitive rules see the same input identity everywhere.

To regenerate one artifact without rebuilding unrelated generated outputs:

```bash
cargo run -p generators --bin spec_gen -- \
  --artifact-root docs/errors
```

`--artifact-root` selects an existing artifact owner and rejects unknown roots
before writing. It does not regenerate dependencies; use full generation when
the changed inputs affect other artifacts too.

### Stated mechanically

> **For every branch in hand-written, non-generated code, the attribution
> artifact carries a row, and every row carries a verdict from a closed set. A
> row with no verdict fails the gate. A row whose verdict says it is unreachable
> and which is then covered fails the gate. The count of rows awaiting a spec
> example may only go down.**

The gate is the VERDICT, not a percentage. That distinction is the whole design.
A coverage percentage as a gate is a number to be gamed; a verdict is a
statement a human made, with a reason, that a later measurement can contradict.

### The instrument

```bash
# Include integration fixtures and report production dependencies, not just
# the fixture crate. Branch coverage requires nightly.
cargo +nightly llvm-cov --branch --workspace --exclude chatter-desktop --tests \
  --json --output-path <out>.json -- --skip gates:: \
  --skip generated_views_current::
```

This measures the functional suite, excluding gate modules and generated-source
currency checks. The desktop runtime is not measured by this command; the spec
crates are workspace members, so their tests run and are measured with the rest. Record these limits with the report; a failed run is
not a complete baseline. The export also includes inline test code, so a source
directory's raw percentage is not automatically production-only coverage.

The region worklist's JSON field is `uncovered_region_starts`, because the
inventory counts uncovered region starts, not branches. The separate
`--branches-json <path>` output records independent uncovered true/false
outcomes from LLVM's branch records. Both inventories union source positions
across instantiations. They are not LLVM's summary percentages: LLVM merges
region summary counts by taking the maximum per instantiation group, so
complementary instantiations can cover more distinct positions than its
summary reports. See LLVM's
[RegionCoverageInfo::merge](https://github.com/llvm/llvm-project/blob/main/llvm/tools/llvm-cov/CoverageSummaryInfo.h).
The tool reconstructs that summary separately to check its arithmetic.
Unexplained disagreements remain explicit exclusions and cause a nonzero exit;
excluding every residual row must never produce a completeness claim. Reports
retain the caller's `--produced-by` command beside their rows.

For conservative inline-test attribution, the parser-test example
`coverage_source_ranges` reads a JSON array of repository-relative Rust paths
on stdin and emits source-hashed test ranges. It parses explicit `#[test]`
functions and `#[cfg(test)]` inline modules/functions/impls with `syn`, not
regular expressions or mangled-name guesses. Pass its output to the worklist
with `--test-ranges`. Stale source hashes are rejected. Other cfg expressions
and macro-generated code remain **production or unclassified**; this does not
claim to reproduce rustc's expansion or establish parse-backed evidence.
The inventories honor the export's `files` selection: LLVM can retain function
records for test files absent from its file report, and those must not silently
re-enter the reported scope.

Region coverage is a good proxy for match-arm coverage, because each arm body is
its own region. It is a bad proxy for two shapes that are everywhere in a
validator: `if cond { emit(...) }` with no `else`, where the not-taken path is
not a region at all, and `a && b`, where short-circuit operands get no separate
region. "The rule never declined to fire" is precisely the state this redesign
wants to detect, so the criterion runs on `--branch` and the toolchain choice is
a measurement decision, not a CI decision.

Generated code is excluded, and the list of what is generated has ONE owner. It
does not have one today: `mutants.toml` excludes exactly one generated file with
a header explaining why (a mutant there indicts the generator), and that
reasoning applies verbatim to ten other committed generated files it does not
exclude. Derive both the coverage `--ignore-filename-regex` and
`mutants.toml`'s `exclude_globs` from the artifact registry, so a new generated
artifact cannot be excluded from one instrument and measured by the other.

The exclusion is not cosmetic. `crates/talkbank-parser/src/generated_views.rs`
alone is 45,284 lines, 24,549 instrumented lines and 3,924 branches, more than
double the entire hand-written parser, at 18.1% line and 19.4% branch coverage.
Including it would drag the parser's reported figure down by about ten points
and every finding in the report would be a statement about the generator.

### The row

One JSON file, one row per branch, plus a rendered page:

```json
{
  "file": "crates/talkbank-model/src/validation/utterance/spacing.rs",
  "line": 214, "column": 21,
  "region_kind": "branch",
  "function": "...::check_separator_spacing",
  "function_regions_uncovered": 1,
  "function_region_total": 31,
  "covered_by": [],
  "witnesses": [],
  "verdict": "NEEDS_SPEC_EXAMPLE",
  "verdict_detail": "no example whose separator is trailing"
}
```

`function` comes from the export's function-to-region nesting, so it is an exact
lookup rather than a line-range guess, and it resolves correctly through the
`include!`d generated sources. `function_regions_uncovered` over
`function_region_total` helps prioritize investigation; it cannot decide
deletion versus a missing fixture. A ratio of 1.0 says only that this measured
population did not execute the function. Review its public boundary, supported
configuration and producer invariants before assigning a disposition.

The verdict set is closed:

| Verdict | Meaning | Consequence |
|---|---|---|
| `REACHED_BY_SPEC` | a spec example reaches it | none, this is the goal |
| `NEEDS_SPEC_EXAMPLE` | reachable from CHAT, nothing reaches it | write the example; this count ratchets down |
| `NEEDS_PROPERTY` | quantified, no single example expresses it | write the property |
| `UNREACHABLE_FROM_CHAT` | no CHAT input reaches it | Classify supported API, recovery and tool-failure boundaries separately; retain needed handling and its boundary evidence. CHAT unreachability alone does not justify deletion. |
| `UNREACHABLE_BY_TYPE` | the producer and all admitted consumers forbid the state | Remove the redundant arm only after checking construction, deserialization and mutation bypasses. |
| `REACHED_ONLY_BY_WILD_DATA` | only the production corpus reaches it | synthesize a fixture, then re-verdict |
| `COVERED_ONLY_BY_FABRICATION` | reached only by hand-built inputs | Not canonical CHAT evidence; convert semantic examples to parsed fixtures, but preserve legitimate constructor, wire and fault-boundary tests separately. |
| `OUT_OF_SCOPE_GENERATED` | generated code | excluded by the registry, never hand-marked |

### Coverage has a PROVENANCE, and fabricated coverage counts as uncovered

**The maintainer, 2026-09-08: "Fake useless tests that fabricate are
particularly dangerous and could inflate coverage numbers."** This is the
sharpest constraint on the whole criterion and it was missing from it.

A test that fabricates its input still EXECUTES the code beneath it, so it
covers branches. chatter has hundreds: `talkbank-model` declares no parser
dependency, so every test in it hand-builds the AST it then judges. Coverage
bought that way is worse than no coverage, because it converts "nobody has shown
this rule firing on a real CHAT file" into a green number, and the number is the
thing a successor will trust.

So a covered region is not a fact until you know WHAT covered it:

- **Parse-backed**: reached by a spec example, a fixture or a reference file,
  through a real parse. This is coverage in the sense the criterion means.
- **Fabrication-backed**: reached only by a hand-built model. The rule ran;
  nothing showed it firing on CHAT. Counts as UNCOVERED for the criterion, and
  the test is a deletion or conversion candidate rather than an asset.

The split is measurable, and `scripts/coverage_attribution.py` measures it, but
only with THREE exports: the full suite, the fabricating tests alone, and the
suite with the fabricating tests excluded from the run but not from the report
(`--exclude-from-test`). Two exports give an upper bound only, because the full
run is a superset of the fabricating one and no subtraction between them
isolates anything. Saying so is the point: the bound is honest and the exact
figure has a price.

### Pruning is on the table, and it is half the work

**The maintainer, 2026-09-08: "Make sure that radical reorganization and
pruning of tests is on the table."** The criterion above reads as a gap-filling
machine,
and read that way it can only make the suite bigger. It is equally a DELETION
instrument, and the deletions are the cheaper half:

- A function with a ratio of 1.00 was not run by the measured population.
  Remove it only if its supported ownership and producer paths prove it
  redundant; otherwise classify the missing workflow or boundary evidence.
- A region reached only through hand-built input does not establish CHAT
  coverage. Use parsed evidence for CHAT behavior, while retaining necessary
  constructor, serialization and fault-injection contracts separately.
- A test whose parse-backed coverage is a subset of another's, and which pins no
  policy of its own, is redundant. The suite is not better for having it.
- Type-enforced impossibility can remove a redundant implementation check.
  Keep tests of the constructor, policy and external boundary that establish
  the invariant; failure to reach a branch through CHAT is not that proof.

The standing rule that a test a type could obsolete should not exist is the same
instruction from the other end. Test count is not the goal. The canonical
coverage target remains 100%, without exclusions that conceal unfinished work.

The repository already trusts this exact shape twice: `node_coverage.rs` splits
its exclusions into `INVALID_BY_CONSTRUCTION` and `NOT_YET_IN_CORPUS` and argues
at length that an exclusion has a KIND which implies a check a flat list could
not express; `construct_coverage.rs` does the same for parent-child pairs, where
an entry that becomes covered fails. Follow both, in both directions.

### Where it stands today, honestly

**Measured over the WHOLE SUITE, every crate instrumented, generated
files excluded, and split by what BOUGHT the coverage** (values drift;
re-derive them with the appendix commands before quoting any). The command set is in
the appendix; the third run is what makes the split exact rather than bounded.

| Tree | Regions | Reported | **Parse-backed** | Fake |
|---|---|---|---|---|
| `talkbank-model/src/validation` | 9,455 | 89.2% | **47.7%** | 3,923 |
| `talkbank-model/src` | 38,881 | 83.8% | **43.0%** | 15,859 |
| `talkbank-parser/src` | 21,229 | 69.3% | 68.8% | 110 |
| `talkbank-transform/src` | 13,506 | 89.5% | 89.5% | 0 |

Read the third column, not the second. **The validator reports 89.2% and less
than half of it is backed by parsing CHAT**; for the model as a whole, 15,859
covered regions are reached only by tests that hand-build the AST they judge.
The parser and the transforms are almost entirely real, and the reason is
structural rather than cultural: those crates depend on a parser and
`talkbank-model` does not, so its tests cannot parse even when their authors
would prefer to.

That is the single largest fact about this repository's test suite: the
reported number is not the one that measures parsing-backed coverage.

The rows below are the `--lib` figures that the two-crate command produces:

| Tree | Lines | Regions | Branches | Functions |
|---|---|---|---|---|
| `talkbank-model/src/validation/` | 3121/5420 (57.6%) | 59.1% | **263/680 (38.7%)** | 292/393 (74.3%) |
| `talkbank-parser/src/`, hand-written | 4281/12295 (34.8%) | 34.2% | **478/1484 (32.2%)** | 369/691 (53.4%) |

**These are FLOORS, not the suite's coverage.** They were produced by `--lib`
runs of two crates. The spec-derived evidence (436 error fixtures, 138 construct
tests, 107 reference files) lives in `talkbank-parser-tests` integration
binaries, which were not in these runs; `talkbank-transform`, `talkbank-lsp` and
`chatter` were not measured at all. Do not quote these as chatter's coverage.
The real figure needs
`cargo +nightly llvm-cov --branch -p talkbank-parser-tests --tests`, and the
first job of the attribution harness is to produce it.

The uncovered-branch report already exists in draft form: 501 rows for the
validator and 1,078 for the parser. Their split is the useful part:

| Tree | neither side taken | false-only | true-only |
|---|---|---|---|
| validation | 401 | 51 | 49 |
| parser | 698 | 200 | 180 |

The 100 partial rows in the validator are the decidable ones, where the guard
fired but never declined or the reverse, and they are the immediate
`NEEDS_SPEC_EXAMPLE` worklist. The worst files by uncovered regions were
`validation/utterance/phon_tier.rs` (333), `validation/retrace/rendering/bracketed.rs`
(199, 0% branch), `validation/header/structure.rs` (185),
`validation/retrace/rendering/utterance.rs` (172, 0%) and
`validation/header/checkers.rs` (161, 0%). Five functions had a ratio of 1.00
over more than 70 regions each, which means five functions nothing ran. The
two `retrace/rendering` files were a second serializer of the main tier from
which a marker's location could be recovered, wrong on non-canonical spacing;
the parser records the marker's own span (`Retrace::marker_span`) instead.

### The precondition, and the deletion engine it unlocks

`validation_errors_detected` runs all 436 fixtures inside ONE test function. As
a class it attributes fine; per fixture it cannot, and "which spec example
reaches this branch" is the question the criterion asks. Converting it to one
`rstest` case per manifest fixture is about twenty lines, and the pattern
already exists in the same crate (`roundtrip_reference_corpus.rs` uses
`#[rstest] #[files(...)]`).

That change unlocks the most valuable output of the whole exercise, which is not
the uncovered list at all. With per-fixture attribution you run a greedy set
cover over the 436 error fixtures and the 107 reference files and rank each by
MARGINAL branches contributed. **Every fixture contributing zero marginal
branches is a deletion candidate.** That is "volume is not evidence" made
mechanical, and it is the pressure that stops the spec corpus growing without
improving.

The six evidence classes run as six passes over ONE instrumented build:
`cargo llvm-cov show-env`, one `--no-run` build, then each class's binaries with
its own `LLVM_PROFILE_FILE` and libtest filter, then one merge and export per
class. Because every class runs the same binaries, the region tables are
identical and the six exports join on region identity. The join result is one
bitmask per branch, and that bitmask IS the attribution.

One honesty note on the property class: proptest is nondeterministic across runs
unless seeded. Run it with a pinned seed and case count and label the column
with the seed, so the claim is falsifiable rather than a lucky draw.

## What the criterion cannot cover

A claim of total coverage is the failure this exercise exists to correct, so
this section is not a caveat, it is part of the design.

**A region executed is not a region observed.** This is the sharpest limit here
and it is structural. The primary spec-derived gate over the entire validator
asserts set membership of stringified codes; nothing reads a span, a message, a
severity or a multiplicity. So across the validator's functions and all 436
fixtures, a mutation that moves a diagnostic's span from the offending word to
the whole utterance, or emits it twice, or flips Error to Warning, leaves every
branch covered and the suite green. **The parser's output is byte-pinned; the
validator's output is set-membership-pinned.** That asymmetry is where the
mutation budget goes:

```bash
cargo mutants -p talkbank-model --file 'src/validation/**' --timeout 180
```

Its survivor list is directly actionable: a mutant that makes a guard
unconditionally true turns a rule into "always fires", and it survives exactly
when the code has no `legal` example. The survivors are therefore a worklist of
codes lacking a negative example, and the fix is a spec example rather than a
test. `Claim::satisfied_by` itself is the single highest-value mutation target
in the tree, three arms judging 436 fixtures, and nothing mutates it today
because it lives in the excluded spec workspace.

**Coverage cannot see a false positive on an input nobody wrote.** `legal` is
per example. There is no statement anywhere of the form "this rule fires on no
reference-corpus file", and no coverage measurement can produce one.

**Branch coverage is condition-level, not MC/DC.** `a && b` yields two
conditions, not four combinations.

**Coverage cannot distinguish an interesting value from a degenerate one.** In a
parser this bites at length and index boundaries: a span-arithmetic branch
reached by a one-word utterance says nothing about an empty one.

**Coverage cannot see the spec being wrong.** This is the deep one, and the
[objection](#the-strongest-objection-and-the-honest-answer) below is built on
it. A defect both parsers share is invisible to the differential; a rule that
encodes a wrong understanding of CHAT is invisible to everything in this
repository. There is no gold reference anywhere: not the reference corpus, not
CLAN CHECK, not a recorded verdict. Every comparison against a human artifact
is AGREEMENT, not accuracy, and its ceiling is that artifact's own reliability.

**Coverage says nothing about the desktop or the LSP** beyond the fact that
their code was executed, which is why the boundary class exists and why it is
the one class instructed to grow.

## Type changes that delete tests

The compiler is the best failing test that exists: red before the change and
green after, at every call site including the ones no test enumerates, failing
at the mistake instead of later. Each row below is a change that removes a
possible wrong value AND deletes tests, with the count.

| # | Change | Made unrepresentable | Tests deleted | What breaks |
|---|---|---|---|---|
| 1 | `Word` gets a structured body (segments joined by compound and clitic boundaries, at most one primary stress per segment, shortenings as balanced pairs); unchecked constructors are now removed, while the remaining structural constraints and private-field admission still need assessment | leading and trailing `+`, `++`, misplaced stress and lengthening, secondary stress without primary, empty content, unbalanced shortening | **36** (34 in `validation/word/{tests,snapshot_tests}.rs`, 2 parser regressions) | 147 fabricating test sites; both parsers' word builders move from mutate-then-patch to one fallible constructor; 11 error codes leave the model layer and become parse diagnostics; the `WordContents` wire format changes |
| 2 | Fragment coordinates are typed: `FragmentSource` witnesses the caller's document space and `Synthetic<T>` the wrapper's, mintable only by the wrapper's lowering and leavable only through its `rebase*`; coverage checks take `Synthetic<Span>`. Done 2026-10-18 in this form rather than as three offset newtypes: the spaces that needed separating were the wrapper's and the caller's, and a phase type on the lowered VALUE closes the omitted-rebase route where offset newtypes would only have renamed the arithmetic. Found one real omission (`parse_header` never rebased) and removed the nested wrappers of the participant and MOR-word fragments | rebasing a span into the wrong space, omitting the rebase, a silent clamp | the offset-arithmetic tests of `context_public_api.rs` that pinned subtraction by hand | `WrappedFragment`, `ParsedFragment`, `HeaderFragment`, the single-item lowerers |
| 3 | The header preamble becomes typed slots plus nested `GemScope`s built once at the boundary | duplicate single-only headers, missing required headers, wrong header order, unmatched and mismatched gems | **35** (24 + 11 in `validation/header/`) | `ChatFile::validate*` takes a preamble instead of scraping lines, which forces row 4 |
| 4 | `ChatFile` drops its four cached header-derived fields and `pub lines` | a cached `languages`/`options` drifting from the lines they came from; a JSON roundtrip that omits them silently yielding `ca_mode = false` on a CA file | few directly | 23 `ChatFile::new` sites and every consumer reading the cached fields; deliberate wire-format change |
| 5 | `GrammaticalRelation` stores `SemanticWordIndex1` and `GraHeadRef` in private fields (done 2026-11-17: 32-bit on every target, admitted once by `GraNumberFields::admit` for both parsers; `head_ref()`, `index_as_semantic()` and every raw `head == 0` and `index == 0` check are gone), and `Vec<_>` becomes a validated `DependencyForest` (open) | index 0 and a platform-dependent numeric range (done); dangling head, cycles, multiple roots, non-sequential indices (open) | **2** so far (the zero-dependent graph test and the raw constructor contract), plus the alignment range test's zero case and the serialization sink's positivity assertion | the forest half: tier construction and the splice's host admission. Also open: one sequential-tier proof that structure validation produces and the splice consumes (the 1..N index check is still written in the validator, the splice's host admission and its block admission), and a MOR chunk inventory type with `contains(SemanticWordIndex1)` for the alignment bound checks |
| 6 | `ParseHealth` gains one `Alignment` enum with `fn tiers()` and an `AlignPermit`, replacing twenty hand-written mirrored predicates | forgetting an alignment gate; `ParseHealthState::default()` meaning "unknown" invisibly | **6** | 18 call sites |
| 7 | File configuration consumes `ValidationContextBuilder` into frozen private facts. One admitted declaration derives its default. The alternate/tertiary forwarding queries are retired. | a separately writable default disagreeing with its declaration; reconfiguring shared facts through the context; validating an unfinished builder | **2** obsolete functions removed; one wire contract rewritten | shared-field consumers and configuration setup migrate to the frozen owner. Field-diagnostic relationships require a separate source-coordinate audit |
| 8 | `Span` is geometry only (`start <= end` asserted in every profile, no `Default`, no sentinel); every model value carries `location: Location` (`Located(Span)` or `Unlocated`) from its constructor's first argument; diagnostics carry `DiagnosticLocation` (`Known` with a paired `LineColumn`, or `Unlocated`). Done 2026-10-18: `Span::DUMMY`, `is_dummy()` and `with_span` are deleted, AST JSON carries no locations, and the fabricated-AST gate holds the parser crates on production `Location::Unlocated` (tree-sitter 0; re2c 2 on 2026-10-19, down from 110, the two being the fallback arms reached only for a slice not from the source being converted: the re2c lexer keeps every token's whole lexeme, the line machine owns tier extents, and containers are placed as hulls) | a fabricated span indistinguishable from offset 0; a validator branching on `is_dummy()` and getting a wrong answer | few directly | 403 construction sites, overwhelmingly test scaffolding that row 1 removes anyway; 37 `is_dummy()` branches become decidable |
| 9 | Finish the typed traversal migration: no `node.kind()` string comparison outside the generated carriers | a forgotten node kind compiling cleanly and dropping a subtree | **87** (30 characterization and visitor files) | 262 `.kind()` sites; `tokens.rs` and its 17 tests go too if the grammar's coarsened `token(...)` rules are un-coarsened |

That is roughly 210 tests deleted with a compiler receipt, before row 9, and
about 300 with it. None of them is culled: each stops being writable.

**The counterexample that keeps this honest.** 65 tests in `num2text.rs`,
`num2chinese.rs` and `clan_ud_mapping.rs` are genuine behaviour tests of
algorithms no signature describes and no type can hold. Label them in source
with their class so the next reviewer does not spend a pass re-deciding. Not
every test is a missing type, and a design that cannot say which ones are not is
not a design.

## What is deleted, with sizes

| What | Size | Why it goes |
|---|---|---|
| Reference-corpus whole-file JSON snapshots, orphaned half | 335 files, 2,277,490 bytes | They correspond to no live corpus stem. Nothing runs `cargo insta test --unreferenced`, which is why 76% of that directory can be orphaned undetected. |
| Orphaned insta snapshots from deleted test targets | 54 files, 53 KiB, in `crates/talkbank-parser/tests/snapshots` | Four prefixes, none of which exists as a test target in that crate. No test reads or writes them. |
| Reference-corpus whole-file JSON snapshots, live half | 104 files | Replaced, not merely deleted: see the decision below. |
| Duplicate roundtrip harness | `direct_parser_roundtrip_corpus.rs`, 107 cases plus a loop test | A verbatim duplicate of `roundtrip_reference_corpus.rs` over the same 107 files with the same parser; its `DIRECT_PARSER_SKIP` list is empty and its name refers to an integration that has happened. Two harnesses proving one property. |
| The repository-root error corpus | 26 tracked files under `tests/error_corpus/` | The obsolete hand-written generator and its sole-consumer string builder are retired. Five historical spec `source` labels name the old parse-error namespace. Complete migration of the 19 retained parse-error cases into `spec/rules/` with explicit current claims before retiring these evidence files. |
| CLI command-surface manifest | `command_surface_manifest.rs` + `SURFACE_GROUPS`, 5 tests | A hand-written second copy of a list clap already derives, compared by parsing help text. Its own comment records the failure: a wrapped description line produced a phantom command. Derive from clap's command tree; keep the per-family coverage EXPECTATION as an attribute beside the command definition. |
| Duplicate word-validation snapshots | `validation/word/snapshot_tests.rs`, 7 tests | Same helper, same fixtures, same codes as `tests.rs`, asserted through `insta` instead. A second assertion of one behaviour. |
| Orphaned golden lists at the repository root | `golden_words_featured.txt`, `golden_words_minimal.txt` | Written to the CWD by an audit binary, tracked, read by nothing, disagreeing with both the crate copies and the book page that documents their counts. Three-way drift with no owner. Done 2026-12-02: both deleted. Each golden list is now a `golden::GoldenList`, made from one file name that gives both the file the loaders compile in and the path `audit_golden_words` writes, in the `talkbank-parser-tests` directory wherever the binary is run from; the counts in the lists' headers and the binary's summary are computed, never written by hand. |
| Authored construct CST blocks | 137 blocks, 41 of them naming node types the grammar does not have, plus `## Metadata`, `update_cst`, and the second format reference | Dead data that has rotted. See the construct-claim decision above. |
| Characterization and visitor suites | 30 files, 87 tests | They pin a migration's endpoint, captured by running the pre-migration parser, and one of them opens with a paragraph arguing it is not scaffolding while the next names its migration task. Delete AFTER row 9 of the type table, never before: they are load-bearing until the last `.kind()` comparison is gone. |
| The 20-case property tests | 12 of 18 `proptest!` blocks | Not deleted outright: either restore a real budget (256+) on the roundtrip and span properties and accept the runtime, or delete those blocks and keep their committed regression seeds as ordinary examples. A property at 20 cases over a 1-8 lowercase-letter alphabet is an example test with extra machinery. |

**The one contested deletion, decided.** The 4 MB reference-snapshot population
is 92% of all committed snapshot bytes and its diffs are unreadable, so a real
regression and a field rename look identical and both get accepted. That argues
for deletion. Against it: those snapshots are what kills parser mutants, and
deleting them would leave the parser's structural output pinned by nothing while
the validator is already weakly pinned. Both are right, so the answer is to keep
the DETECTOR and drop the FORM: one derived artifact under the registry, one row
per reference file, carrying a hash of the canonical model JSON plus a
structural summary (counts by model node kind, diagnostic codes, roundtrip
byte-exactness), reviewed as a diff the way the (since retired) example observation snapshot
was. Detection is unchanged, because any model change flips the hash. The honest
cost: when only the hash moves and the summary does not, seeing WHAT changed
means regenerating the full JSON against the parent commit. That is a two-command
operation, and it is the price of a review artifact a human will actually read.

**Not deleted, wired.** 39 JavaScript tests in the desktop app are invoked by no
workflow and no justfile recipe. Tests that no gate runs are worse than none,
because their presence reads as coverage. Either `npm run test:unit` joins the
gate or the files go. The Rust Tauri bridge tests stay and grow: they are the
specific hole a four-week desktop validation outage went through.

## Migration order

Each step leaves the repository working and gated. Each names what it REMOVES,
because a step that only adds is suspect.

**Step 0. Make the instrument runnable.**
Add `llvm-tools` to `rust-toolchain.toml`'s `components`, beside the existing
`targets` entry and for the same reason the comment there already gives: rustup
installs it, rather than a runbook asking a human to remember. Derive the
generated-file exclusion list from the artifact registry and consume it from both
the coverage invocation and `mutants.toml`.
*Removes:* the second, hand-maintained notion of "which files are generated"
(one file listed where eleven qualify), and one manual prerequisite from the
coverage recipe.

**Step 1. Delete the dead weight and install the hygiene that stops it
returning.**
335 orphan snapshots, the 26-file root corpus and its misdirected generator, the
duplicate roundtrip harness, the two root golden files and the audit binary that
writes to the CWD, the command-surface manifest, the duplicate word snapshots.
In the same commit: `cargo insta test --unreferenced=reject` joins `just gate`,
and a ratchet counts `new_unchecked` and `from_checked_literal` construction in
test code (it counted `Span::DUMMY` until that sentinel was deleted on
2026-10-18) and refuses an increase.
*Removes:* about 2.4 MB and roughly 470 files and cases, plus the ability for
any of it to come back. The ratchet is what makes every later step provable:
the number can only fall.

**Step 2. Attribution.**
Convert `validation_errors_detected` to one `rstest` case per manifest fixture.
Build the six-class attribution pass in `xtask`, emitting the row artifact with
every verdict empty. Publish the real coverage figure for the full suite, which
this page cannot state today.
*Removes:* the single opaque test that did 436 fixtures' work anonymously, and
the state of not knowing what covers what. This is the one step that mostly
adds, and it earns that by producing the deletion list every later step consumes:
the marginal-contribution ranking of all 543 committed fixtures.

**Step 3. Read the corpus once.**
Run the attribution pass with the `#[ignore]`d production-corpus class included.
Record the branches reachable ONLY by it. Synthesize a fixture for each, seeded
from `corpus/reference/` with the existing perturbation generator, which needs a
valid seed rather than a large corpus.
*Removes:* the 22 ignored corpus tests, the external corpus dependency, and the
last route by which evidence is produced and discarded. After this step a
successor who cannot read the corpus inherits everything it taught us.

**Step 4. The `Word` body.**
Type table row 1. Rewrite the eleven affected specs' claims from "implemented,
unreachable by this fixture" to parse-level `violates` examples, which is the
honest version of what they already say. Re-baseline the differential.
*Removes:* 36 tests, 11 model-layer emitters, a character-by-character rescan of
raw text inside the CHAT core, and 147 fabricating call sites.

**Step 5. Coordinates, provenance and the preamble.**
Type table rows 2, 3, 4, 8. Do them together: rows 3 and 4 are one change seen
from two sides, and row 8's value is only realised once row 1 has removed the
scaffolding that constructs sentinels.
*Removes:* 51 tests, four cached fields that no longer have a source to drift
from, four `Option` fields on the validation context, one byte-duplicate function
pair, and the class of defect in which a fabricated span is indistinguishable
from a measured one.

**Step 6. Construct claims.** (Superseded: construct specifications were
retired; see item 2 above.)
Give a construct spec a model projection; make the generated test assert it;
delete the authored CST blocks, `## Metadata`, `update_cst` and the second
format reference; relabel the sexp corpus as a derived pin in the registry's own
vocabulary. Promote the exact per-stage code set to a claim where adjudicated,
and derive `status` from the observation snapshot.
*Removes:* 137 rotted blocks, one function that writes into a human-authored
directory, one duplicated format reference, one authored field the system can
observe, and 138 assertions that a string did not crash the parser.

**Step 7. Finish the traversal migration.**
Type table row 9, then delete the characterization and visitor suites.
*Removes:* 87 tests, 30 files, 262 string comparisons against node kinds, and,
if the grammar's coarsened tokens are opened up, `tokens.rs` and its 17 hand
written string parsers.

**Step 8. Close the criterion.**
Every row carries a verdict; the verdict list becomes the gate, ratcheting in
both directions. Run the scoped mutation pass over the validator against a suite
whose coverage is now attributable, and treat its survivors as the negative
example worklist.
*Removes:* the last unattributed branches, and the possibility of a green suite
nobody can account for.

**Step 9, standing.** Stop committing what a generator can lower at test time,
or exclude the lowered fixtures from review diffs. 436 committed fixtures are
noise in every diff that touches a spec. This is a judgement about review
ergonomics, not correctness, which is why it is last and optional.

## Where evidence goes when you fix a bug

| The bug is | The evidence is | Where |
|---|---|---|
| a wrong verdict on some CHAT input | a spec example with a claim | an example file and its claim row in `spec/rules/<CODE>/`, then `just examples` |
| a false positive (we reject valid CHAT) | an example claimed `nothing`, which is the negative half nothing else can state | same |
| a wrong parse SHAPE | a notation example whose `%mor` or other aligned tier shows the meaning, and a grammar shape case | `spec/notation/<construct>/`, `grammar/test/corpus/manual/` |
| an invariant that holds for all inputs | a property, at a real case budget, seeded | `property_tests/` |
| only reachable through the CLI, LSP or desktop | a boundary test in that crate | `crates/chatter/tests/integration`, `talkbank-lsp`, `src-tauri/tests` |
| one backend missing an error the other reports | an authored example through the same-verdict comparison, with isolated-fault and valid controls | `talkbank-parser-re2c` |
| a CLAN CHECK adjudication | a manifest row plus a fixture, and the CLAN identity it was verified against | `check_parity/manifest.json` |
| an algorithm producing the wrong output | a unit test, labelled with its class | beside the algorithm |

**Never**: a new hand-built AST in `talkbank-model`. **Never**: a new whole-file
JSON snapshot. **Never**: a second corpus, a second manifest, or a second copy
of a list a generator owns.

And one rule for reading a failure before writing anything: when `chatter`
rejects a file, the working assumption is that chatter has a defect, not that
the data does, until the construct is shown to genuinely fail to make sense.
Editing data to satisfy a validator is how a parser bug becomes permanent.

## How you know the suite is complete rather than green

Three questions, and each has exactly one instrument:

1. **Did anything RUN the code?** The attribution artifact. Gated: no row
   without a verdict, no covered row claiming to be unreachable, the
   `NEEDS_SPEC_EXAMPLE` count only falls.
2. **Did anything OBSERVE what the code did?** Mutation, scoped to the validator
   and to `Claim::satisfied_by`. Not gated per push (it is a report about the
   suite, not about a commit), run deliberately, its survivors triaged into spec
   examples.
3. **Is what the code does RIGHT?** The two oracles narrow it: an independent
   second parser catches a defect in one implementation, and the CLAN ledger
   catches drift against a recorded external verdict. Neither can catch a defect
   both sides share. Beyond them the answer is human adjudication against the
   format authority, recorded in the spec with a `source` and a `notes`, and it
   is not gateable.

A suite that answers 1 and 2 is not blind. Nothing in this repository can make
it right. Say that out loud in every report; a claim of total coverage is the
failure this architecture exists to correct.

## The strongest objection, and the honest answer

**The objection.** Coverage cannot see whether the spec is right, so a
completeness criterion built on coverage measures our own arithmetic rather than
the language. This repository could reach 100% branch coverage entirely from
spec examples that encode a wrong understanding of CHAT, and every gate would be
green while the tool is wrong about the format. Worse, the design deliberately
demotes the only three instruments that could catch that: the production corpus
is read once and then discarded, the CLAN grounding half is `#[ignore]`d and
depends on a binary a successor may not have, and human adjudication with the
format authority is explicitly outside every gate. The design therefore optimises
for a property it can measure (branches touched by committed fixtures) and
retreats from the property that matters (agreement with CHAT as it is actually
practised).

**The answer, in four parts, and the first is a concession.**

1. **Conceded, without qualification.** The criterion proves the suite is not
   blind. It never proves chatter is right. That is why the gate is a verdict
   and not a percentage, why "there is no gold" is stated in the limits section
   rather than buried, and why every comparison against a human artifact is
   called agreement rather than accuracy. A design whose strongest claim is "no
   branch is unaccounted for" is a smaller claim than "chatter is correct", and
   it is the largest claim any repository-internal gate can support.

2. **The instruments are demoted, not removed, and demotion is what makes them
   survive.** A gate that needs a private corpus is a gate that a successor
   cannot run, which means in practice it is a gate nobody runs, which is
   strictly worse than an evidence pass with a committed output. Step 3 converts
   every branch the corpus alone can reach into a committed fixture: the corpus
   is spent once and its findings are permanent. The CLAN half keeps its
   grounding test and gains a recorded CLAN identity in the manifest, so "last
   verified against" is visible rather than assumed. The differential baselines
   shrink as ratchets rather than sitting as hand-typed constants. In each case
   the instrument's OUTPUT enters the repository, which is the only form in
   which it outlives the person who ran it.

3. **A wrong belief gets an address.** The alternative on offer is not a suite
   that knows CHAT better; it is the current suite, which encodes the same
   beliefs implicitly across 2,868 tests, unaddressably, half of them over ASTs
   no parser produces. Under this design a belief about CHAT is one spec file
   with a code, a description, a rule statement, examples with claims, and a
   `source`. When it turns out to be wrong, a successor changes one file and
   watches the observation snapshot show every behavioural consequence at once.
   That is not correctness, but it is the precondition for correcting anything.

4. **What genuinely remains uncovered.** Nothing prevents a maintainer from
   writing shallow examples that touch branches and assert little, and no gate
   can detect intent. Three pressures bound it and none eliminates it: mutation
   kills a shallow example, because a fixture that touches a branch without
   observing its output lets the mutant survive; marginal-contribution ranking
   deletes fixtures that add no branches, so the corpus is pushed down as well as
   up; and the verdict is a written adjudication with a reason, which a later
   measurement can contradict in public. The residual risk is real and permanent:
   correctness against CHAT as practised is a question about the world, and the
   honest posture is to keep saying so rather than to let a green gate imply
   otherwise.

**Two runners-up, answered briefly.**

*"Forcing validation tests through the parser couples two crates, so a parser
defect can now mask a validator defect."* True, and intended. A validation rule
that can only be triggered by an AST no parser produces is not a rule about
CHAT through that parser alone. Independent authored expectations, legal and
invalid controls, and separately admitted constructor/wire boundaries limit
the masking risk; a second parser is not a required correctness oracle.
Where no CHAT input reaches a guard, record that fact and assess all supported
producers. Preserve genuine recovery and internal-failure handling until
producer invariants justify removal. Do not invent CHAT fixtures to exercise
tool failures or delete those failures merely to improve coverage.

*"Branch coverage as a gate is Goodhart bait."* It would be, as a percentage.
It is gated as a verdict per row, and the percentage is deliberately not a gate
anywhere in this design. The number appears in this document exactly once, as a
floor, with the reason it is a floor.

## Appendix A: how every number here was produced

Run from the repository root. No number in this document was written from
memory.

```bash
# Test attributes, repo-wide and per crate
rg -c '^\s*#\[(test|tokio::test)\]' $(git ls-files '*.rs') | awk -F: '{s+=$2} END{print s}'
rg -c '^\s*#\[(test|tokio::test)\]' $(git ls-files 'crates/talkbank-model') | awk -F: '{s+=$2} END{print s}'

# Fabricated-AST construction, and parser-minted unlocated values (the gate
# counts code only, not comments or strings, and production text only for the
# second; these are the raw lexical upper bounds)
rg -c 'new_unchecked' $(git ls-files '*.rs') | awk -F: '{s+=$2} END{print s}'
rg -c --pcre2 '(?<![A-Za-z0-9_])Location::Unlocated' $(git ls-files 'crates/talkbank-parser*/src/*.rs' 'crates/talkbank-parser*/src/**/*.rs') | awk -F: '{s+=$2} END{print s}'

# Construct specs, and the corpus cases derived from them. The `cst` fence is
# written both as ```cst and as ``` cst, with a space; a scan anchored on the
# first form misses the second and under-counts the blocks.
# The three coverage runs. The THIRD is what makes the fabrication split exact:
# it excludes the fabricating package from the RUN but not from the REPORT, so
# the regions only those tests reach are `full - without`.
cargo +nightly llvm-cov --branch --workspace --tests \
    --json --output-path /tmp/cov-all.json
cargo +nightly llvm-cov --branch -p talkbank-model -p talkbank-parser --lib \
    --json --output-path /tmp/cov-fab.json
cargo +nightly llvm-cov --branch --workspace --tests \
    --exclude-from-test talkbank-model --json --output-path /tmp/cov-nofab.json
just coverage-attribution /tmp/cov-all.json crates/talkbank-model/src/validation

rg -N -c '^={3,}$'  grammar/test/corpus/manual/    -g '*.txt' | awk -F: '{s+=$2} END{print s/2}'

# Committed snapshots
git ls-files '*.snap' | wc -l
git ls-files '*.snap' | xargs wc -c | tail -1
git ls-files '*.snap' | sed 's|/[^/]*$||' | sort | uniq -c | sort -rn

# Spec system
git ls-files 'spec/rules/*/README.md' | wc -l
git ls-files 'spec/rules/**/*.cha' 'spec/notation/**/*.cha' 'spec/gallery/**/*.cha' | wc -l
git ls-files 'corpus/reference/**/*.cha' | wc -l

# Error-code multiplicity (why per-code examples cannot prove per-branch coverage)
rg -o 'ErrorCode::[A-Z][A-Za-z0-9]*' crates/talkbank-model/src crates/talkbank-parser/src \
  --no-filename --glob '!*generated*' | wc -l
rg -o 'ErrorCode::[A-Z][A-Za-z0-9]*' crates/talkbank-model/src crates/talkbank-parser/src \
  --no-filename --glob '!*generated*' | sort -u | wc -l

# Generated code, for the exclusion list
rg -l --glob '*.rs' -e '@generated' -e 'DO NOT EDIT' -e 'do not edit' crates/ spec/ apps/
wc -l crates/talkbank-parser/src/generated_views.rs

# Branch coverage (nightly; stable gives regions only)
cargo +nightly llvm-cov --branch -p talkbank-model  --lib --json --output-path model.json
cargo +nightly llvm-cov --branch -p talkbank-parser --lib --json --output-path parser.json
```

The coverage figures in this document came from those two commands with
generated files excluded in post-processing, and they are floors for the reasons
given in
[Where it stands today](#where-it-stands-today-honestly). The construct-CST rot
count (41 of 137 blocks naming node types the grammar lacks) was produced by
checking each authored block's node names against `grammar/src/node-types.json`;
the snapshot-orphan count by matching
`talkbank_parser_tests__snapshot__<name>.snap` against the tracked reference
corpus stems. Both are one-off scans; re-derive them rather than trusting these
numbers after any spec or corpus change.

## Source-bound rewrite and editor-coordinate tightening

The completed dependency graph now carries exclusive whole-tier rewrite
admission into consuming application and immutable editor geometry into native
analysis, rejection readers and response admission. The
[ownership diagrams](../architecture/memory-and-ownership.md#exclusive-whole-tier-language-rewrites)
show the actual mutation and lifetime boundaries.

This batch removes 12 test functions through consolidation into canonical
source-owned contracts, including four rename cases, five linked-editing cases,
two references cases and one duplicate line-index forwarding case. Those
consolidations are separate from the static restrictions. Compiler controls
reject plan reuse, mutation during the retained source/declaration loan, private
plan construction, detached word authority and substitution of coordinate
source bytes. Legal consuming construction and retained coordinate access
compile under the same native dependencies.

The retained speaker contract exercises three canonical source/identity
populations and six legal rename spellings. It reuses one completed analysis
per population for linked editing, references, cursor selection and rename
preparation. Exact byte-edit grammar acceptance and externally changing editor
sessions retain runtime contracts. At that checkpoint the rubric inventory contained 3,575
compliant functions, with zero grandfathered functions or stale baseline entries.

## Completed diagnostic producers and source-line capabilities

Diagnostic projection now borrows one completed `ParsedAnalysis` owner carrying
its original URI loan, native source, admitted model outcome and findings.
Pending input cannot validate, project or release an analysis. Admitted parsing
must still complete model validation, and parse refusal has its own consuming
completion edge. Header-location observations remain tied to this producer and
are retained once per requested kind.

`ResolvedColumn`, `LineCursor` and `CompleteLine` retain successively narrower
row, byte-boundary and whole-line facts. Draft consumers reuse their exact text
and range. The [ownership diagrams](../architecture/memory-and-ownership.md#admitting-source-line-completion)
show the external wire admission and source borrow.

Three hint tests and one diagnostic-range test are consolidated into existing
source-owned contracts. The rubric inventory is 3,571 compliant functions with
zero grandfathered functions or stale entries. That count is separate from
retired optional-context guards, finding-reference vectors and repeated line or
header traversals.


## Writer geometry and immutable MOR observations

Writer admission retains the parsed file and the producing analysis's prepared
source geometry through `WriterSource`. The enclosing consuming revision keeps
current editor identity. The native snapshot contract uses separately allocated
equal bytes to distinguish shared source facts from editor-session selection.

MOR computation retains role-specific cardinality and streams its positional
rows. The private computed, explicit and blocked states close empty construction,
row mutation and accumulator reconstruction. JSON admission retains exact sparse
rows and observes populated sides once. Native diagnostic source-context absence
is checked in the existing E705/E706 contract, retiring the separate fabricated
model fixture. Two accumulator reconstruction paths and their adapter assertions
are removed from that contract. Rubric annotation changes are counted separately
from these reductions.

The [alignment graph](../architecture/alignment.md#retained-main-to-mor-cardinality)
shows both native and wire admission. The immutable result exposes observed
counts to hints and ordinal rows to transformations, while imported row identity
still needs explicit membership admission in its consumer.

At this checkpoint the rubric inventory contains 3,570 compliant functions,
with zero grandfathered functions, failures or stale entries. Two legal compiler
controls and ten negative controls qualify source/model field privacy, consuming
writer completion, retained count privacy and retired MOR construction routes.
The negative cases match their intended Rust error codes.


## Shared positional ownership and retained fixtures

Closed computed, explicit and blocked correspondence states carry completed
populations across MOR, PHO, MOD and SIN. Phonology's count-matched state retains
the actual source, target and rows before pause admission. CLI selection carries
the chosen actual domain into rendering. These boundaries retire mutable SIN
setup, the final generic accumulator helper and two boolean-selection policy tests.

Five SIN semantic populations now borrow their actual completed fixture reviews
in one contract, retiring four test functions. Two nonlexical hover functions
become one source-owned contract,
with active lexical positive controls. One pure imported-row matrix is added
because first matching absent endpoints and ordinal-versus-identity semantics
remain choices determined by external JSON. The inventory is 3,564 compliant
functions with zero grandfathered functions, failures or stale entries.

Shared native references reuse parse, validation, geometry and model work. Real
protocol and filesystem contracts retain the resources that their claims observe.
The [positional architecture](../architecture/alignment.md#shared-positional-admission)
and [fixture guidance](lsp-testing.md#shared-positional-fixture-admission) describe
these admitted observations and their effect boundaries.

The five SIN populations now execute five alignment computations, reducing the
previous ten by retaining their completed fixture reviews. A native producer
counter observes the actual aligner calls. The shared clitic fixture comparison
reduces two independent native fixture producers to one first admission and zero
warm admissions. The [ownership measurements](../architecture/memory-and-ownership.md#positional-ownership-measurements)
record native allocation, inline-layout and relationship-lookup observations.

## Markdown and GRA phase ownership

Error prose admission binds its actual Comrak root, source lines, section meaning
and bounded windows through consuming transitions. GRA count admission binds its
actual tier sources and populations before authoring-index policy is available.
The explicit-row owner retains populated-side counts at decoding while native
projection retains its completed head evidence.

Two identical successful spec-load fixtures become one admitted-source contract,
preserving registry facts and exact example bytes through one loader invocation.
The prose source contract covers twenty LF/CRLF inputs. The existing imported-row
contract now also covers repeated and absent GRA sides and repeated retained-count
queries. Its supplied bytes remain the residual semantic observation after the
private native constructors are designed. The inventory is 3,563 compliant test
functions with zero grandfathered functions, failures or stale entries.

The ownership graph removes one fixture admission, the independent body/root
helper and the per-relation count-equality branch. Whole authored-spec and native
GRA comparisons retain complete output identity while measuring inventories,
node/row visits, allocation requests and inline layout. See the
[Markdown and GRA measurements](../architecture/memory-and-ownership.md#markdown-and-gra-observations).

Final iterator review found that the two custom row cursors inherited walking
implementations of direct `count`, `last` and `nth`. One private source-bound
cursor now derives its range from the actual immutable row owner and carries
standard bounded iteration forward. Compiler controls refuse independently
supplied ranges/lengths and cross-domain pair returns. This consolidates both
cursor implementations and their manual cursor arithmetic. The wire comparison
retains actual absent-endpoint rows when selecting the final ordinal.
