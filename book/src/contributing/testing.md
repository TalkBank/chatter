# Testing

**Status:** Current
**Last modified:** {{git-dates:page}}

What the test layers are and which one to reach for. The commands to run
routinely, and what each costs, are in
[Developer Verification Checks](dev-checks.md); how they relate to CI is in
[Testing and Quality Gates](quality-gates.md).

Start with [test targets and name filters](#test-targets-and-name-filters) and
[what to run when](#what-to-run-when). For interpretation, see
[the test layers](#the-layers), [gate verdicts](#the-gate-registry), and
[coverage scope](#coverage-scope-and-completeness).
The detailed contracts below describe distinct obligations and their limits;
they are not an instruction to rerun every population after each edit.

The shared `talkbank_parser_tests::test_error::strict_parse` adapter admits
the complete diagnostic batch before applying severity policy. Internal faults
reject (an E001 is always an error, since severity is derived from the code's
kind); ordinary warnings may accompany a
successful model, while error-severity findings and unbuildable products reject.
Rejection retains every diagnostic. This is test-instrument admission, not model
validation or a proof that a production parser emits the injected fault cases.

Source-based fixture readers retain their immutable parse or validation owner.
When a contract needs model diagnostics, `observe_validation` carries either
completed outcome alongside the same model and input warnings. Avoid releasing
a raw model merely to invoke validation or serialization. A raw producer-effect
double may deliberately start before admission, as long as its source bytes and
injected observations remain explicit. Actual edits consume `ChatFileEdit` and
complete admission before supplying a sealed reader capability.

The shared `from_source` method harness uses one native parse. Its immutable
`ModelReview` retains model findings until the expected code-set check completes.
`into_uncomputed` returns the original raw input after withdrawing validation
computations in one line pass, preserving source health and coordinates.
Findings-only callers drop the model directly. `CompletedDiagnostics::append`
combines completed batches by ownership transfer. The
[fixture ownership graph](../architecture/memory-and-ownership.md#uncomputed-fixture-inputs)
distinguishes this producer-method input from admitted reader capabilities.

Phon section fixtures retain the grammar's `NonEmptyVec` through construction
of `PhonTierBody::Declared`. Their first-word and first-pair observations use
the collection's total `first()` method. Group fixtures take a required first
part and a remaining slice, then construct `PhoGroupWords` from that same
nonempty owner. This removes fixture conversions to plain vectors, repeated
empty-list admission and removable-first-element setup.

```mermaid
flowchart TD
    raw[Raw companion body] --> body[PhonBody admission]
    body --> grammar[Section grammar]
    grammar --> items[NonEmptyVec of admitted items]
    items --> declared[PhonTierBody Declared]
    declared --> observations[Tier and wire observations]
```

Retained lexical controls name the exact outside bytes and semantic choice
left after admission. Examples include empty JSON versus explicit recovery,
ASCII digits versus signed offsets, ordinary spaces versus CHAT continuation,
and the field-specific meaning of a two-component time. Immutable types carry
those decisions forward. The Phon rule table's distinct increasing numbers are
admitted during const evaluation, so duplicate or reordered numbers fail
compilation. Rule citations and generated code membership retain their concrete
output contracts.

The alignment-segment schema retains its completed Unicode classification in
`OnceLock`. Schema controls observe the real generated regex and constructor
agreement. Their shared-state documentation records safe immutable publication
and avoids depending on which parallel test performs initialization.

The fixture completion contract exercises accepted input, short GRA and short
MOR input, source metadata retention and uncomputed output. A recovered-source
control compares exact native parser-health states across withdrawal.
Those three verdict rows replace separate checks that repeated the fixture's validation verdict. The
producer-failure matrix also exercises refusal through model review and draft
repair. Public compiler controls pin immutable shared rejection access and
accepted/rejected capability separation. Review counts distinguish these
boundary obligations from merely running all source-based fixture callers.

Repair-boundary compiler controls prohibit splitting rejection into a raw tuple,
accessing a draft before planning and retaining a mutable callback borrow after
completion. The existing producer-failure contract exercises planner and
application refusals with their exact error messages. Its positive plan derives
a speech-line position from the original immutable model and applies that plan
to its owned draft, checking the actual removal. Native replacement contracts
retain their concrete parser, timing and attribution obligations after the
candidate's consuming phases are introduced.

The pure splice-engine contracts retain five concrete assembly outputs and
seven invalid-coordinate admissions in two value matrices. The source-bound
`MappedPlan` already owns checked geometry and source identity. Those types
remove forged post-admission inputs while the real concatenation and raw
UTF-8/integer admission still need their byte-level verdicts. The numeric
output-offset contract retains `usize::MAX + 1` refusal separately from physical
string allocation. The [static-verification targets](correctness-architecture.md#static-verification-targets)
state the residual algorithmic properties.

The independent splice oracle constructs disjoint targets from `NonEmptyGap`,
whose required first Unicode scalar makes empty-gap fixture setup
unconstructible. A `Segment` keeps that gap, removed text and typed
`Replacement` together. Expected output uses reverse in-place edits against
original coordinates. It shares neither the production cumulative-delta mapper
nor its assembly gap walk. `NonEmptyOutput` retains its actual first scalar and
last scalar boundary for tampering and truncation. Reading the two ends shares one iterator and removes an unwrap. Rust already
implements `CharIndices::last` through `next_back`, so both forms have
constant-time end lookup.
The runner retains its configurable seed and case count. Qualification records
those values, and failure persistence is disabled for this in-memory byte
contract.

```mermaid
flowchart TD
    gap[First scalar and gap remainder] --> segment[Segment with removed text and Replacement]
    segment --> population[Source-bound DisjointCase]
    population --> reverse[Independent reverse edits]
    population --> mapper[Production mapping and assembly]
    reverse --> expected[Expected bytes]
    mapper --> compare[Compare bytes and replacement spans]
    expected --> compare
    expected --> observed[NonEmptyOutput observations]
    observed --> altered[Changed first scalar and truncated tail]
    altered --> refusal[Actual verifier refusal]
```

The Lean splice foundation package uses source-indexed plans to encode model
geometry and ordering. Its five theorem-dependency guards carry a shared
compiler-contract rubric and check the actual compiled constants. Current
runtime rubric inventory and compiler-proof evidence have their own counts.
The [proof frontier](correctness-architecture.md#checked-foundations-and-the-rust-bridge)
records the remaining Rust correspondence and string-model obligations.

## Retrospective rubric review

The November 14, 2026 checkpoint records 1,000 rubric-compliant functions among
3,956 recognized tests, with 2,956 awaiting retrospective disposition. The
continuation from 500 reviews 546 functions, retains 500 concrete obligations
and removes 46 redundant functions. Model-library tests and derive-owner tests
have complete rubric coverage within this inventory. This count measures
reviewed obligations rather than exercised statements or release readiness.

Retained controls describe the exact imported JSON, raw lexical input, generated
Rust, semantic policy or allocation behavior that remains after type design.
Constructor/getter replays leave when their claim is already carried by the
type or checked by the owning wire or semantic contract. Complete snapshots
retain native recovery observations. A recovered main tier can lack a
terminator, with `MissingTerminator` emitted later by validation.

The review strengthens two previously incomplete observations. Header-family
coverage now checks each exact resulting header label. The missing-terminator
location contract selects the typed diagnostic, requires exactly one finding
and compares its location with the actual parsed tier. Its former E304 branch
never checked the current E305 finding. Fingerprint code-set sensitivity now
holds the model-behavior input constant while varying the code set.

Completed validation-rule fingerprinting is published once through `OnceLock`.
Calls retain the existing owned-string API and copy its short result. The
registry and behavior bytes are folded only during initialization. The fixed
37-element universal-relation table also proves uniqueness during constant
evaluation, replacing its runtime distinct-count replay.

### Native query resources and source-owned fixture observations

The continuation toward 2,000 compliant tests first reaches 1,217 among 3,924
recognized functions. This batch reviews 249 existing functions, retains 217
concrete obligations and removes 32 redundant functions. Parser-native metadata,
source ranges, public fragment coordinates, header recovery, word timing and
transform lexical policies receive explicit retained-test justifications.

`SourceBound` already owns its readable source slice. Dependent-tier recovery
uses that slice directly in six paths, removing six repeated UTF-8 range
admissions and their rejection branches. A source-bound tier can still contain
CHAT errors, so lexical and semantic rejection controls remain. Equal source
bytes parsed into another native tree still require identity admission.

The native metadata controls share a private `NativeGraph` owner. It retains
the linked language alongside a non-null graph and destroys the graph before
releasing that language. Whole-rule and prefix queries accept fixed arrays of
C strings. The array length supplies the native count and whole-rule optional
position, removing independently supplied counts from these controls. Native
query results remain observed ABI values.

```mermaid
flowchart LR
    language[Linked language] --> create[Create native graph]
    create --> owner[NativeGraph with non-null graph and language]
    args[Fixed array of C string arguments] --> query[Borrow owner and derive array count]
    owner --> query
    query --> verdict[Observe native query result]
    owner --> drop[Drop graph then release language]
    source[Immutable CHAT source] --> capture[HeaderObservation owns source model and findings]
    capture --> recovery[Inspect retained rejected-language source]
    recovery --> consume[Consume observation into model representations and findings]
```

Header recovery controls inspect one `HeaderObservation` before consuming its
model representations and diagnostic list. This removes two repeated native
parses of language rejection examples. Shared utterance capture moves models
from the consumed line stream. Alignment controls consume their parsed model
for mutable validation, removing ten deep-clone call sites. The top-level
native recovery control borrows a locally owned parsed source, eliminating its
leaked tree.

Seven artificial hundred-read loops now make one observation of each immutable
admitted value. The nonempty morphology-run constructor makes a later empty-run
assertion redundant. A wall-clock round-trip replay leaves because explicit
summer, winter, fractional-second and TOML controls already exercise the
whole-second timestamp wire policy. Property tests retain their generated
lexical values and identify the runner's random draws and failure persistence.

### Fragment admission and retained model review

The next checkpoint reaches 1,345 compliant functions among 3,880. Every
recognized Tree-sitter parser test now carries its retained obligation. The
cumulative audit removes 77 functions. One existing `rstest` function becomes
visible to the checker after removal of an intervening ordinary comment.

`SourceObservation<Model>` retains one immutable source, its native findings
and its model. Utterance and dependent-tier fixtures borrow the original
model and consult its completed parse diagnostics. A fixture that expects
one utterance checks cardinality once before borrowing it. Tests that assert
diagnostic wording can project records for comparison. Tests that check
absence or diagnostic codes borrow the original findings directly.
Consuming `review` replaces the raw `ChatFile` payload with the
completed `ModelReview`, including alignment computations and findings. Shared
read-only methods preserve source identity across phases. Only the raw phase
exposes parse-only diagnostic records. Validation consumers borrow the retained
review instead of parsing the same source again.

```mermaid
flowchart TD
    bytes[Immutable source bytes] --> native[Native parse]
    native --> raw[SourceObservation of ChatFile]
    raw --> recovery[Borrow utterances, tiers and original findings]
    raw --> review[Consume into completed ModelReview]
    review --> checked[SourceObservation of ModelReview]
    checked --> findings[Borrow retained parse and model findings]
    generator[Generated fragment spelling] --> admit[Concrete word or tier admission]
    admit --> observation[FragmentObservation owns source and model]
    observation --> serialize[Compare canonical source and serialization]
    form[Form registry admission] --> declared[Declared form requires successful parse]
    form --> refused[Undeclared form requires E203]
```

Fragment properties use private `FragmentObservation` constructors for word,
main, GRA, MOR-tier and MOR-word admission. Positive properties require a model
and an empty finding set. The unchanged form domain includes undeclared `@a`.
Its registry refusal now requires E203, preserving the negative case that the
old success-only branch silently skipped. Failure seeds retain that discovered
input. Complete MOR inputs carry their required terminator, while isolated MOR
words enter through the word-specific parser.

The native backend fixture returns a fixed single-element array. Destructuring
it removes heap-backed parser suites and the possibility of an empty iteration.
A dead two-backend comparison and three properties of a test-only alignment
simulation are removed. Nested-span and translatable-span fixture payloads
carry their construction constraints, removing conditional success skips from
the geometry properties.

`DocumentRoot::full_document` returns the source-bound carrier retained by root
classification. Shared native fixtures reuse that result, replacing duplicated
root searches and range admission. Five range families share one admitted
native metadata bridge, and repeated hundred-read loops become single
observations. Native-tree identity and actual layout measurements remain
external obligations. The source-index integration consumer also uses the
source owner's line bounds after removal of the earlier independent line-end
API.

### Transform and editor fixture computations

The next checkpoint reaches 1,600 compliant functions among 3,865. The cumulative
audit removes 92 test functions. Retained transform controls now distinguish
actual file adapters from JSON shape policy. Six session-context temporary-file
setups leave the pure wire matrix. Real successful, malformed-file and missing-file
reads retain their separate adapter contracts. Fixed timestamps replace two
unneeded wall-clock observations.

Ten JSON semantic journeys export their retained `ParsedChatFile` directly,
removing ten repeated native parses. Rendering controls require an actual input
refusal and compare the resulting diagnostic code across all three renderer
entry points. Their source-name arguments remain advisory in the current API.
The rendering implementation uses the diagnostic's checked source context.

`QuietChatReview` has private construction and retains the diagnostic-free
native model review. Aligned editor fixtures borrow its real computed
relationships. Parse-only fixtures consume it through `into_uncomputed`, which
withdraws those computations while preserving source health. The former
whole-model validation clone and alignment rebuilding pass leave this path.
Explicit raw utterance copies remain for tests of public unavailable-evidence
states.

```mermaid
flowchart TD
    parse[Native model and complete parse findings] --> review[Consume raw model into ModelReview]
    review --> quiet[Admit empty parse and model findings]
    quiet --> retained[QuietChatReview owns computed alignment]
    retained --> feature[Borrow graph or hover relationships]
    retained --> withdraw[Consume into uncomputed parse-only fixture]
    source[Current request source] --> decomposition[SelectionDocument builds line table and final extent once]
    cursors[Protocol cursor positions] --> line[Admit SelectedLine against that same document]
    decomposition --> line
    line --> chain[Consuming SelectionChain admits nested candidates]
    chain --> wire[Return protocol selection ranges]
```

`SelectionDocument` shares one line decomposition and final protocol extent
across a nonempty multi-cursor request. `SelectedLine` privately binds a cursor
to its actual line and document. Block-end discovery carries the observed end
line with its number, removing a missing-line fallback and a redundant endpoint
repair branch. Empty requests return without decomposing the source. Word,
content and block selection still perform their distinct local computations.
These are structural work reductions without a throughput or peak-memory claim.

`TerminalGuard::disarm` consumes the armed guard, preventing a second completion
operation. Its real channel and unwind contracts remain. Runner coverage
fixtures carry a nonzero discovered-file count, while cache-identity admission
uses the recording double instead of opening SQLite merely to compare identities.
Native worker scheduling, real file reading and permission effects retain
explicit isolation and lifecycle explanations.

### Stateful adapters and admitted effect observations

The next checkpoint reaches **1,805 compliant functions out of 3,822**, with
2,017 baseline functions remaining. This is a source-review count. Runtime
execution, platform qualification and release readiness have separate evidence.

Review each stateful test by identifying the observation its claim consumes.
A decision matrix can consume admitted observations from a shared effect double.
A focused adapter contract establishes how actual files, sockets, runtimes or
processes produce those observations. Retain real journeys for interactions
that cross these boundaries. A double must preserve the effect protocol and
fail when a consumer requests an observation outside its admitted script.

The HTTP provider now passes classified `AttemptOutcome` values into one retry
policy. A private `RetryBudget` consumes its remaining authority after each
retryable failure. Fatal status ends the attempt graph immediately. The final
error carries the actual failure reason, eliminating the empty last-error
sentinel. Total attempts use `u64`, which represents every supported `u32`
retry count plus its initial attempt. Four existing policy/decoder controls
now use finite `ScriptedAttempts` or literal response bytes without sockets.
Two retained HTTP adapter controls verify authenticated request serialization
and real 500/400 classification, including actual attempt counts. The cache-hit
journey retains its loopback server and persistent cache because suppression of
an actual second request is its claim.

```mermaid
flowchart TB
    HTTP[HTTP status and body observation] --> Outcome[Closed AttemptOutcome]
    Script[Finite ScriptedAttempts double] --> Outcome
    Outcome --> Policy[Consuming RetryBudget policy]
    Policy -->|Retryable and authority remains| Next[Next attempt]
    Next --> Outcome
    Policy -->|Body| Decode[Completion byte admission]
    Policy -->|Fatal or exhausted| Refusal[Provider refusal with observed reason]
    Decode --> Judgment[Typed judgment or decoding refusal]
```

The cache fixture `FileSnapshot` resolves one canonical location and hashes the
bytes read there once. Its methods query that captured identity without more
filesystem access. Observing a changed external file requires a new snapshot.
The two-generation/two-parser rotation contract now uses **one file observation
instead of 32**, and **four cache reopens instead of 12**, retaining all eight
stored values and a terminal eight-row population check. The build toolchain
matrix hashes pure admitted settings directly, reducing full source-closure
passes from seven to two. Cache runtime contracts own unique temporary roots,
and maintenance shares one ambient runtime. A duplicated file-backed runtime
open probe has been removed. Real runtime/SQLite interaction still requires
those adapters.

The editor harness carries `Editor<ChildStdin>` into `Editor<StdinClosed>` by
consuming the input capability. Exit observation consumes the editor and joins
its stdout reader. A process guard owns cleanup even during partial startup.
Diagnostic observations match the exact document revision, and close waits for
its clearing publication. A queued publication from an earlier revision cannot
satisfy either observation. Consolidating same-capability policy populations
removes ten server starts while retaining the existing cases. Semantic-token
kinds and legend order come from one declaration, replacing a bounds replay.

```mermaid
stateDiagram-v2
    [*] --> ProcessOwned: spawn under cleanup guard
    ProcessOwned --> InputOpen: admit stdin and stdout reader
    InputOpen --> InputClosed: consume and close stdin
    InputOpen --> Exited: observe exit and join reader
    InputClosed --> Exited: observe exit and join reader
    ProcessOwned --> Cleaned: startup failure
    InputOpen --> Cleaned: failure or abandonment
    InputClosed --> Cleaned: failure or abandonment
    Exited --> [*]
    Cleaned --> [*]
```

The CLAN bridge audit removes print-only GUI probes, an unsupported concurrent
send probe, environment self-comparisons and duplicate ABI projections. NUL
admission and error-policy controls remain pure. The native capability contract
is explicitly opt-in and requires success when run. The Windows C double harness
continues to own deterministic Win32 effect contracts. Native Windows execution
and live macOS GUI delivery remain separately qualified. The native bridge's
`1.0.0` ABI version is independent of the Rust workspace's `0.35.0` version.

### Completed 2,000-review target

The completed batch has **2,004 compliant source-declared tests out of 3,798**,
with **1,794 baseline tests remaining**. It adds 1,004 retained reviews to the
initial 1,000 and removes 156 test functions. Eight existing functions move
between unit/integration modules for their proper effect boundary. Their moves
add no test cases. One pre-existing parameterized function becomes recognizable
after its intervening comment is removed.

The canonical rubric scanner now constructs `RustSource`, retaining raw lines
and a position-preserving lexical code view together. Literals and comments are
masked once before attribute discovery and body-boundary detection. This removes
three fixture-text false positives from the baseline. The Rust hygiene scanner
similarly constructs one `SourceFile` observation and passes that owner to its
consumers, eliminating independently supplied raw/blanked strings and an empty
fallback for mismatched source coordinates. These are source-declaration counts.
Macro expansion, executed cases and runtime coverage have their own evidence.

The lexical mask allocates region/line chunks instead of a list slot for every
source character. Both implementations produce identical views for all 1,574
tracked Rust files at this checkpoint. On the largest file (5,800,312 bytes), one
traced call per implementation reduced peak Python allocations from 52,203,265
to 12,976,969 bytes. This observation measures the masking function on that file.

Two retired runtime-vacuity exceptions have been removed. Their exception
representation, two filtering traversals, two temporary result vectors and the
stale-exception probe are also removed. The book's interface-only sink recipe
is compiled as a const expression. Runtime recipes retain concrete source,
wire-format or semantic observations.

The stateful-test search now includes the adjudication clock. Four existing
operator-policy scenarios move next to the decision engine and combine
`ScriptedPrompter` with a fixed-clock function. The public entry point supplies
the system clock to that same private engine. Each scenario asserts the exact
recorded instant, alongside mapping, role, evidence and queue effects. Native
terminal and persistence journeys keep their actual adapters.

`ObservedRun` consumes discovery, start, file outcomes, terminal outcome and
channel EOF before issuing its completed transcript. Three directory journeys
reuse that owner, removing six independent observation flags, three duplicated
event loops and three config clones. Cache-corpus `CompletedRun` likewise returns
only from its actual terminal observation, removing its optional terminal state
and the guard repeated for every event.

### Ranked evidence and static metadata admission

Speaker identification builds every donor speaker bag in **one document pass**.
The old path performed a speaker-discovery pass and one document scan for each
donor speaker. Reference presence and lexical support now come from one pass
together. Each `ScoredSpeaker` carries its source-order tie key and counted
support through sorting. `RankedDonors` requires actual winner and runner-up
payloads before constructing `DonorMatchReport`. Sorting and report construction
use those retained observations, removing the old indexed ranking/map lookups.
The source-order tie policy and counted-score semantics retain their existing
source-based controls. This is a structural reduction without a measured
throughput or peak-memory claim.

```mermaid
flowchart TB
    Source[Parsed donor speech] --> Bags[Collect speaker bags in one pass]
    Reference[Reference anchor presence and token bag] --> Scores
    Bags --> Scores[ScoredSpeaker retains support and source order]
    Scores --> Ranking[RankedDonors owns winner and runner-up]
    Ranking --> Report[DonorMatchReport retains all counted evidence]
    Report --> Confidence[Confidence policy admits or refuses the decision]
```

The language-metadata fixture now consumes its producing utterance into
`LanguageObservation`. Its completed metadata and utterance-wide resolution
travel together. Ten deep metadata clones and repeated `Computed` projections
are removed. Source-derived MOR/WOR fixtures move their tiers from consumed
owners. The MOR-repair scenario retains `ModelReview` through diagnosis and
consumes it back into editable raw data, removing its full-model clone.

Every CHECK reference row admits its number as `CheckErrorNumber`, a handle to
its static definition. The 161 definitions check order and nonempty messages
during const evaluation. The direct mapping table names Chatter enum variants
and admits their CHECK definitions at compile time. The mapping report indexes
the direct table once, consumes each matching group, and adds the curated
supplemental links. Duplicate reference rows and out-of-range numbers refuse
admission. Report messages come from the input reference, which may contain
several observed messages for the same number.

```mermaid
flowchart TB
    Definitions[161 const-checked definitions] --> Admission[Admit unique external CHECK references]
    Reference[External numbers and observed messages] --> Admission
    Definitions --> Mapping[Const-admitted direct links]
    Mapping --> Index[Group direct links by CHECK number once]
    Admission --> Join[Consume each reference row and its matching links]
    Index --> Join
    Supplemental[Additional curated links] --> Join
    Join --> Report[Render curated or unmapped evidence]
```

The original mapping contract replayed declarations from within the table.
The committed report comparison observes the full generated link inventory and
message bytes. A separate contract feeds repeated and out-of-range numbers
through JSON admission. The mapping stays separate from the fixture run that
measures behavior against the authored CHECK assessment.

Gate readers now retain shared immutable UTF-8 text through `ReadTree::read_text`.
A cache hit increments the evidence for the tree that asked, even when the
bytes were first read by a different overlay. A plant can contribute admitted
text, a UTF-8 refusal or a deletion before its read-only phase. An invalid
plant is classified when installed, and repeated reads carry that failure
without decoding again. Successful base-file observations share one cache.

```mermaid
flowchart LR
    Plant[Apply in-memory plant] --> Read[Consume edit phase into ReadTree]
    Read --> Choice{Overlay has a decision}
    Choice -->|Present text| Shared[Return shared text and record this read]
    Choice -->|Invalid bytes or deletion| Refused[Return the path-bound refusal]
    Choice -->|No override| Base[Reuse or load the base-file text]
    Base --> Shared
```

The alignment fixture matrix admits each of 24 authored source rows once.
A closed `Projection` distinguishes positional domains from WOR timing membership,
removing the fallible conversion and its catch-all interpretation. Public WOR
membership and slot counts share those source observations and their independently
adjudicated expectations. The removed second test's self-comparisons require no
second fixture parse. Catalog controls similarly select their actual finding
once, removing sixteen existence preflights. Retired participant-cache wire
projections are removed while current header-mutation, declaration and JSON
contracts remain. Retained raw models are explicit editable/import states.

Local qualification includes the full parser-test library and integration target,
transform library and integration target, LSP library and stdio journeys, and
cache/build/repository/HTTP/CLAN bridge boundaries. Scoped Clippy uses denied
warnings. Existing ignored controls and native Windows/live GUI qualification
are recorded separately from executed results. The book diagrams and built
internal links have their own inspection receipts. The remaining 1,794 baseline
tests and broader release qualification continue beyond this source-review target.

### Continuing toward 3,000 reviewed tests

The next completed source-review checkpoint has **2,328 compliant functions out
of 3,753**, with **1,425 baseline functions remaining**. From the 2,004 checkpoint,
320 retained baseline functions receive review and 49 functions are removed.
Four pre-existing functions become recognizable after intervening attribute
comments or a multiline ignore declaration are corrected. Two already-compliant
contracts receive further ownership review. These counts describe declarations.

`FixtureEntries` now admits a nonempty population of newline-terminated logical
entries. Its filesystem adapter passes successful bytes into the same pure text
admission used by empty/comment/continuation controls. Consumers borrow complete
entries. This removes 28 newline-repair branches and their per-entry allocations.
Eight separate snapshot functions move their sampled assertions into the existing
full-population parse passes, removing eight repeated population reads and 55
sampled reparses while retaining the original snapshot names and payloads.
Prefix extraction refuses a mismatched fixture family explicitly.

```mermaid
flowchart TD
    File[Read fixture file] -->|bytes| Decode[Pure logical-entry admission]
    Script[Literal empty and continuation controls] --> Decode
    File -->|read error| Refused[Typed fixture refusal]
    Decode -->|empty population| Refused
    Decode -->|nonempty terminated entries| Entries[FixtureEntries owns complete population]
    Entries --> Borrow[Borrow each complete input]
    Borrow --> Parse[Parse once into the native model]
    Parse --> Population[Check complete-population admission]
    Parse --> Sample[Compare the existing sampled snapshot]
```

The lexer reference contract uses complete checked corpus discovery and verifies
lossless UTF-8 token partitions. Missing directories cannot turn it into a pass.
A rich-word observation is constructed only by matching `Token::Word`, so the
40-row suffix matrix loses its temporary word vectors and unreachable variant
branch. Smaller contracts reuse completed source observations, including one
parse for each linker's two policy selections and one parsed filler/WOR pair.

The CLI harness retains its admitted `TestProgram` for its command sequence.
The program-admission decision uses a scripted metadata observation for negative
cases, with one focused native file-metadata control. Actual process startup
still observes execution failure. A supplied missing program keeps its real child
process contract. No negative metadata matrix needs scratch directories.

`SuccessfulJson` consumes one complete process result, requires success and
retains its decoded JSON alongside the original stdout. Pretty/compact and
phonetic-word consumers borrow that carried result. They cannot inspect its JSON
before status and decoding admission, and no longer clone captured stdout.
Conversion journeys inspect saved output bytes, including exact CHAT roundtrip
fidelity. The previously ignored warning-headline contract now uses a canonical
W257-only fixture and executes normally. Real permissions, links, broken pipes,
mtime reuse and publication continue to require focused process/OS contracts.

```mermaid
flowchart TD
    Selection[Selected program path] --> Observation[Observe regular-file admission]
    Scripted[Scripted metadata outcomes] --> Observation
    Observation --> Program[TestProgram retained by harness]
    Program --> Child[Spawn actual child]
    Child --> Output[Complete process Output]
    Output -->|failed status| Failure[Admission failure with evidence]
    Output -->|successful status| Decode[Decode stdout once]
    Decode -->|invalid JSON| Failure
    Decode --> JSON[SuccessfulJson retains Output and Value]
    JSON --> Wire[Transport and wire assertions]
```

These test-harness changes preserve CLI behavior. Parser checks cover both
backends' current public boundaries. Re2c's broader refactoring and parity work
retain their separately recorded schedule after the Phon release.

#### Generator and effect-boundary checkpoint

The next checkpoint has **2,511 compliant functions out of 3,725**, with
**1,214 baseline functions remaining**. This adds 183 retained baseline reviews
and removes 28 functions after the 2,328 checkpoint. Across the continuation
from 2,004, 503 retained baseline functions have been reviewed and 77 functions
removed. Four pre-existing declarations became recognizable, and two previously
compliant contracts received further review. **489 additional compliant
functions remain toward the 3,000 target.**

Generator admission now retains normalized nonempty construct names and a closed
fragment or complete-document expectation. Markdown is traversed once into an
admitted owner holding the exact CST block's exclusive typed borrow. Replacement
consumes that owner, checks the replacement text, releases the write borrow, and
then serializes the document. Source-only wrapping fixtures carry source, fence
and level directly. They require no fabricated name, description or unused CST.
Missing participant identity is an explicit generation failure.

```mermaid
flowchart TD
    Bytes[Markdown bytes] --> Admit[Admit name input and balanced CST]
    Admit --> Owner[AdmittedMarkdown retains typed CST block]
    Owner --> Read[Immutable construct observation]
    Owner --> Edit[Consume owner for CST replacement]
    Edit --> Render[Release write borrow then serialize]
    Read --> Mode{Expectation mode}
    Mode --> Fragment[Wrap fragment through template effect]
    Mode --> Document[Retain authored document and CST together]
    Fragment --> Parse[Parse exact normalized source once]
    Document --> Parse
    Parse --> Capture[CapturedCorpusCase owns source and selected CST]
    Capture --> Corpus[Render corpus entry from carried evidence]
```

The complete immutable core artifact registry is checked during const evaluation
for disjoint component-aware roots and named-file ownership of the shared
construct destination. Two runtime registry replays are removed. `ErrorSpec`
keeps source, definition and registry facts private after admission. A test that
previously changed a checked claim now changes raw frontmatter before admission.
`SpecOrigin` carries the completed basename range into its exact UTF-8 path text,
removing the empty-name fallback and repeated filename interpretation. Code-page
rendering derives its title identity from its required-first `CodeSpecs` owner.
Consuming append refuses a foreign code. Fixtures share that constructor and
cannot request an empty page through a sentinel-producing helper.

Lexer qualification uses authored CHAT committed to the repository. Token
snapshots borrow payload text and retain their structured `Debug` projection.

Twenty prefix/retrace policy cases now consume completed in-memory native
parse/validation observations. This removes 20 subprocesses and temporary source
files per suite run. Representative CLI verdict and formatting contracts remain.
Eleven weak cache/CLI replays are removed in favor of exact row-state and output
journeys. The cache invalidation journey changes bytes while retaining both file
size and modification time, then requires E370 and zero cache hits. It uses no
clock wait. Phon journeys retain an isolated harness and an owning fixture path.
Audit absence is admitted only for `NotFound`. Other read failures propagate,
and present output passes strict JSONL admission.

### Three-thousand-function checkpoint

The completed continuation has **3,006 compliant functions out of 3,691
recognized tests (81.4%)**, with **685 baseline entries remaining**. The requested
3,000-function threshold is reached. This does not mean that all tests or all
possible typestate improvements are finished.

Relative to the 2,004-function starting point, the disposition ledger records
998 newly reviewed baseline identities, two previously compliant contracts
reviewed again, and four pre-existing declarations newly recognized by the
scanner. Eleven class/name moves preserve existing tests; they are not new
coverage. There are **115 deleted test functions**, including **111 recognized
by the scanner** and four previously unrecognized ignored probes. Rubric
annotation, removal and compile-time verification have separate counts.

The final batch removes 38 functions after the 2,511 checkpoint: 34 recognized
tests and four ignored probes. Three public error-type nameability tests now
exist as unconditional compile-time references. A fourth runtime test, for
syntax-exclusion disjointness, becomes a const-evaluated assertion. The two
previously established const artifact-registry checks remain in effect.

The ignored morphology tests demanding an obsolete CLAN interpretation are
removed. They do not define current CHAT behavior. Current CA rules remain
intentional language policy. Former `xmodsyl`, `xphosyl`, `xphoaln` and
`xphoint` labels still carry uninterpreted user-tier text; suspicious commented
standard-tier warnings remain required through parsing, JSON and validation.

#### Carry review artifacts and withdraw them deliberately

`ObservedFile` keeps a `ModelReview` behind an immutable `ReviewedFile` view.
The view lends the model and its completed diagnostics, delegates serialization,
and exposes no mutable model borrow. The consuming `into_uncomputed` transition
uses the model owner's withdrawal operation. A fresh-validation contract cannot
clear two remembered cache fields by hand or mutate the still-reviewed model.
The raw source's parse provenance survives the transition.

The validation-manifest runner also retains one parse while comparing selected
and default rule scopes. Each scope requires its own semantic review, but the
second review consumes the first review's uncomputed model. It no longer
reparses source or substitutes a storage filename for the declared transcript
identity. Intrinsic internal failures are admitted before code matching.

```mermaid
flowchart TD
    Source[Exact fixture source and transcript identity] --> Parse[One native parse and completed findings]
    Parse --> Review[ModelReview retains computed model and findings]
    Review --> Read[Immutable ReviewedFile observation]
    Review --> Withdraw[Consume into uncomputed model]
    Withdraw --> Fresh[Review under a distinct rule policy]
    Read --> Wire[Serialize the same model]
    Read --> Findings[Borrow completed findings]
    Fresh --> Compare[Compare independent policy outcomes]
    Findings --> Compare
```

Phon tests borrow authored CHAT from the reference corpus or exercise a
specific rule with an in-repository control. Golden tier validation borrows
its fixture strings, eliminating three extra owned-string populations. Overlap
anchor checks retain one utterance index for all anchors in the dialogue.

#### Put effects behind the boundary that needs them

`GrammarProducer` is shared by the native pinned producer and a finite scripted
producer. A complete grammar-output owner derives every source/target pair from
its held staging directory. Generation failure, incomplete output and completed
output are distinct states; only complete output reaches check/publication.
The native adapter revalidates its producer before and after execution, before
publication begins. Tests no longer replace process-global subprocess or grammar
root functions to select an outcome.

```mermaid
flowchart TD
    Selection[Pin and explicit environment selection] --> Checkout[Clean pinned checkout]
    Checkout --> Native[Native GrammarProducer]
    Script[Finite scripted GrammarProducer] --> Stage[Owned temporary grammar stage]
    Native --> Stage
    Stage --> Outcome{Producer outcome}
    Outcome --> Failed[Retain failure and discard stage]
    Outcome --> Required[Admit every required artifact]
    Required --> Incomplete[Refuse incomplete batch]
    Required --> Complete[CompleteGrammarOutput retains artifact plans]
    Complete --> Check[Check committed bytes]
    Complete --> Publish[Publish changed artifacts]
```

`CoverageFiles` makes report inputs, outputs and source-header reads explicit.
A finite effect double replaces global argv, file and stdout patches.
`CoverageSources` retains each generated-header observation once per report.
Source-bound ranges still require the exact source digest; export shape
admission does not certify that an export was produced by a particular command
or that every LLVM metric uses the same arithmetic.

Other concrete reductions in this batch include:

- Twenty-five CLI processes and temporary source files per ordinary suite run
  move to completed in-memory lexical-policy observations. Together with the
  earlier twenty, this continuation removes forty-five such process/file pairs.
  Representative real command contracts remain.
- Three mdBook rendering-policy cases lose their temporary Git repositories;
  renderer probing is pure. Pin-selection and date-header policy cases likewise
  use admitted values rather than observing presumed ambient state.
- The checks command borrows the generated static code sequence and counts
  statuses while rendering. One vocabulary allocation and three preliminary
  counting traversals are removed.
- One redundant concurrent-cache test removes 200 temporary source files from
  the ordinary suite. Three parser smoke functions and three ignored scale
  variants are removed. The retained native isolation contract checks actual
  valid/invalid findings and alternating source identity.
- Source-claim planning uses `ErrorSpec::from_frontmatter` directly for three
  policy cases, removing their temporary spec files and directory scans. The
  real artifact-loader/publication contracts remain.
- `FixFixture` keeps its written source and isolated command environment in one
  owner, passes paths directly to the child, and removes the repeated UTF-8 path
  conversion helper. Failed coordinated edits now assert actual MOR/GRA
  preservation, not just the returned error tag.

The Python development helpers pass their scoped strict type checks and native
contracts. Rust qualification covers the changed library/integration targets,
the CLI binary's unit contracts and the separate spec workspace. These are local
results, not a hosted-CI, foreign-platform or release qualification. Platform
metadata tests remain platform-qualified. The external raw-corpus sweep remains
opt-in and separate from this committed-fixture audit.

## Completed baseline audit

All **685 original baseline functions have dispositions (100%)**. The audit
retains **624 reviewed functions** and removes **61 original baseline functions**.
The current inventory contains **3,617 rubric-compliant functions**, with **zero
baseline entries remaining**. Across this pass, 80 existing runtime test
functions were removed, including nineteen previously compliant functions.
Six focused runtime functions were added, giving a net reduction of 74.
Rubric annotations and runtime-function reductions are separate measurements.

### Carry source coordinates and completed outcomes

The fixture-only `NativeCapture` binds the exact source and actual origin to
the native model and `CompletedDiagnostics`. A consuming transition selects
model review, raw JSON replay or error-free admission. Each wire replay encodes
and decodes once. Construction review consumes the decoded raw model while
retaining its native peer, source coordinates, exact JSON and accepted/refused
outcome. A consumer cannot substitute another source after observing a span or
clone a decoded model merely to satisfy a consuming validation API.

```mermaid
flowchart TD
    Source[Exact source and origin] --> Capture[NativeCapture]
    Capture --> Findings[CompletedDiagnostics]
    Findings --> Warnings[ParseWarnings admission]
    Warnings --> Admitted[Recovery-free source owner]
    Capture --> Review[Consuming ModelReview]
    Capture --> Replay[RawReplay]
    Replay --> Peer[Retain native peer and JSON]
    Replay --> Construction[Consume decoded model]
    Construction --> Outcome[Retain construction outcome]
    Peer --> Bound[Source-bound comparison]
    Outcome --> Bound
```

The public `ParseWarnings::from_completed` transition consumes existing
intrinsic-completion evidence before input-severity admission. It reuses the
completed batch and retains the first input-error position and count on refusal.
`ParseWarnings::admit` delegates after its own intrinsic admission. Structural
recovery still has its distinct admission edge.

Canonical fixture lookup borrows an exact stored path with binary search over
the admitted sorted population. Admission establishes native path-component
ordering explicitly, because slash-separated path strings can order differently.
Display, rediarization, WOR generation, splice,
per-file parsing, roundtrip and golden consumers share immutable native parses
where their producer and origin coincide. Shifted origins, independent backends
and parsing newly rendered bytes retain their separate native observations.
The historical whole-file golden population remains 104 named snapshots. The
complete reference parsing and roundtrip populations contain 167 files.

The ID recovery matrix removes fifteen native whole-file parses, ten raw ID
parses, ten header-fragment parses, twenty-nine control transforms and twenty-nine
mapping admissions. The phonology recovery matrix keeps all 72 damaged cases
while reducing accepted-control parses from 72 to 36. Interposed-word controls
reuse the admitted spec deck and schema, removing 48 repeated whole-file
renderings. These reductions describe the actual fixture matrices.

### Observe real effects before admitting completion

A process exit alone can succeed when a libtest selector matches nothing.
The cache-race journey now selects the fully qualified child name. Every child
admits all harness paths, performs real open/write/read operations and publishes
a unique receipt. The parent owns cleanup and consumes the completed child only
after observing that receipt. Four rounds exercise eight actual children each.

```mermaid
flowchart TD
    Running[RunningChild owns process] --> Selected[Qualified libtest selection]
    Selected --> Invocation[Admit all child paths]
    Invocation --> Cache[SQLite open and write/read]
    Cache --> Receipt[Publish unique child receipt]
    Receipt --> Verify[Consume completed child]
    Running --> Failure[Early failure]
    Failure --> Cleanup[Kill and reap owned process]
```

The holistic LLM contracts carry actual pending records through flag-selected
cache fill and environment-selected replay. Three children and two loopback
servers replace six children and four servers. The replay compares the complete
relevant result against the first observation and requires one actual HTTP call.
Unknown-annotation policy matrices use twenty in-process native observations.
Two native CLI controls retain exact rendered diagnostic-count qualification.

Documentation synchronization now runs directly in the xtask test target.
`DocumentationPopulation` retains its actual root and every successfully read
source through consuming policy checking. A typed source double covers discovery
failure, empty populations, read failure, clean text and stale-flag text. The
focused current-checkout contract preserves native reader coverage. This removes
the recursive Cargo subprocess formerly launched by a CLI integration test.

The independent recovery-node oracle admits intrinsic completion before it can
count a finding. Rejection without a diagnostic remains silent in that oracle.
The CA registry admits a closed role and actual expected symbol kind before
parsing examples, and requires the complete generated element/delimiter sets.
Unknown metadata roles can no longer disappear through a catch-all branch.

The optional external-model survey also admits every discovered/read source and
both complete parser attempts before publication. Its nonempty completed survey
owns the report. Discovery/read failures and intrinsic producer faults refuse
publication, and prepared JSON bytes publish through an atomic stage. A bounded
public-source contract and the shared parser-effect double qualify these edges.
The external corpus survey remains an explicitly selected investigation.

### Earlier accepted ownership reductions

The updater audit replaces six overlapping native tests with two retained
native contracts and two pure effect contracts. The retained receipt matrix
owns five authored filesystem cases and their child configuration. It clears
the working-directory override, selects its owned receipt directory explicitly
and uses the shared isolated command harness. Group and leaf help share one
journey. The retired launcher test only reached missing-receipt refusal, so its
hard link, two executable shell scripts, permission changes, restricted PATH and
sentinel are removed. Alternate-receipt precedence setup is retired as well.

`InstalledUpdater<Backend>` retains the exact loaded receipt backend after its
only source/installation admission edge. The backend's install operation itself
requires that admitted owner, and execution consumes it. A shared typed double
covers seven admission refusals and three execution outcomes without native
files, subprocesses, network, credentials or installation. The real adapter
retains axoupdater's installation-identity observation immediately before its
network decision. That changing external state remains the upstream library's
responsibility. These local contracts qualify receipt admission and effect
wiring. Actual download and executable replacement require release-install
qualification.

The private pseudonymization prototype shares one admitted golden proof across
its publication and receipt adapters. Separate immutable `OnceLock` owners keep
the name map, source/CST/validated input and completed stable output alive through
genuine borrows. Seven former constructions become one. This removes twelve
whole-document parses, twelve alignment-aware admission passes, six map decodes
and twelve lexical plan computations from the combined population. The
low-level staging-abandonment observations join the publication lifecycle
contract, removing one function and one temporary destination allocation while
preserving actual cleanup checks.

No-clobber installation now constructs `InstalledOutput`. Consuming
synchronization alone constructs `PublishedOutput`, removing the repeatable
sync capability and withholding the completed-publication view until the file
has actually synchronized. A sync failure leaves the installed file with an
honestly prepared receipt. Six retained native contracts require real cleanup,
Unix permissions and symlinks, collision preservation and committed SQLite
visibility. Their input semantics come from the shared completed proof. The refusal-receipt audit additionally removes the independent source/reason
pair and the recorder's separate key parameter. Input admission alone constructs
`InputRejection`, borrowing the exact failed bytes while keeping Display, Debug
and error chains value-free. The private receipt outcome binds the selected key
to unmapped, rejected or actual plan evidence. Recording consumes that owner.
Two native receipt contracts pin real SQL row encodings, carried source hashes
and clean zero-edit publication. Three existing source-policy contracts also
qualify the new error owner. One redundant missing-map assertion is removed.
This source-association change adds no runtime test functions and removes no
native parsing or validation observations.

CLI formatting now obtains `PreparedNormalization` from the exact snapshot's
fixed normalization operation. Repair diagnosis similarly constructs a private
`SourceFix` retaining that snapshot and its completed `PostCheckedFix`.
Publication consumes either associated owner. This removes the independent
snapshot/fix pair, its whole-source equality comparison, conditional refusal,
`WrongSource` error variant and source-projection accessor. Source reads before
and after staging remain necessary observations of changing external files.

The native publication contracts merge snapshot identity and before/after-stage
refusals under one owned path fixture. The hardlink-only repair observations
join the batch-continuation journey while retaining both native command
executions and their original platform coverage. Two test functions, two
temporary directories, two initial source writes and one hardlink setup are
removed. Three low-level filesystem contracts now stage literal adapter bytes,
removing their unrelated full CHAT normalization pipelines. The former macOS ACL
failure, Unix SIGXFSZ termination and per-platform metadata-preservation
contracts were deleted with the per-platform publication code they tested;
publication is now one portable route, and its refusal contracts assert that
no stage remains.

The following rewrite audit replaces twelve functions with eight retained
contracts and adds one in-memory source-origin contract. `SourceFixture` keeps
actual written/read bytes, their path and the isolated child adapter together.
Completed child observations borrow that exact owner, and their preservation
operation takes no independent source argument. Fixed operations pass native
paths directly,
removing 24 UTF-8 path unwrap sites. Five explicit source-anchor checks admit
controlled mutations, and a UTF-8 stdout observation replaces status-only
acceptance for whitespace rewrites. Authored E375 and E708 fixtures plus source-truncated and complete curated references replace independent inline CHAT builders. The
original 25-byte non-CHAT failure packet remains verbatim.

The formatting refusals now target the actual input file, where the historical
loss occurred. In-place language editors require exact status 1 and whole-source
preservation. Direct, hardlink and Unix symlink refusals share their source
owner, and canonical whitespace controls assert the actual rewritten fragments.
Twelve baseline entries are dispositioned, including four removed functions.

Redaction consumes `RedactionSource` into `PreparedRedaction`, carrying its
actual input identity and completed `SanitizedDocument`. `DistinctOutput` consumes
that owner before serialization or writing, and its write method takes no raw
byte argument. The original full input buffer ends at the admission edge.
Three alias-refusal observations avoid output serialization. Input reading
uses File::open followed by a UTF-8 read through the retained handle.

Generic redaction admission shares its implementation across source origins.
The real file origin carries the held handle and path. A typed in-memory spec
origin carries its case provenance and borrowed source bytes through the same
actual parser and sanitizer. Only the file-origin prepared state can enter the
native publication adapter.

Seven in-memory source-refusal observations and three native adapter probes
replace the former seven-by-three filesystem/process cross-product. Closed
prepared-output construction keeps each refused source before destination
admission. This removes eighteen native child executions, six recovery-case harness roots,
six recovery input-file writes and 21 temporary argument vectors. Across the
whole rewritten population, shared sources remove ten harness roots and nine
initial source writes. The
complete Unix population has 40 native child observations by source-derived
call counting, plus seven in-memory parser observations. There is no end-to-end
speedup measurement for this batch. Full input/output validity through both
peers and redaction idempotence remain separate native obligations, since
`SanitizedDocument` alone establishes no full CHAT validity claim.

Each immutable `ChatFixture` now owns an optional completed ordinary tree-sitter
parse, admitted through `ErrorFreeChatFile` and the private no-warning edge of
`CleanTreeSitterFixture`. `OnceLock` retains the successful
proof or original refusal with its exact source. Boxed phase payloads keep the
uninitialized fixture small. Three reference consumers share this result,
removing 334 native parses across 167 sources. Contextual, incremental and
independent-backend contracts still invoke their selected producer.

```mermaid
flowchart TD
    Read["Read and admit exact fixture bytes"] --> Fixture["ChatFixture owns immutable source"]
    Fixture --> Once["OnceLock ordinary native parse"]
    Once --> Accepted["CleanTreeSitterFixture with no parser findings"]
    Once --> Refused["Native refusal or warning-bearing model"]
    Accepted --> Consumers["Read-only word and JSON sink consumers"]
    Refused --> Failure["Retain failure with source owner"]
```

The tree-sitter parser suite borrows the same admitted fixture model for
headers, dependent tiers, main tiers and selected whole utterances. Its reference
work removes 154 repeated native parses, 175 repeated source-file reads and one
full discovery walk. Borrowed iteration removes 38 header clones and 654
dependent-tier clones. Both duplicated discovery implementations and their
intermediate header/tier vector builders are gone.

`CleanFragment` keeps an operation's exact bytes and read-only model together.
Its constructor supplies the sink, admits complete diagnostics and requires
absence of ordinary findings before exposing the model. `GoldenInputs` admits
the nonempty corpus once. Six tier populations share these capabilities, and
`TierSource` binds a native dependent tier to its rendered line, admitted body
offset and selected typed entry point. Consumers cannot pair an independent
body with that expected tier.

The former singleton parser-suite factory and compatibility alias are removed,
along with seventeen singleton loops. The empty golden bug manifest and its
suppression framework are retired, including six already-compliant tests and
two TOML decodes. Every golden word now runs unconditionally. Main-tier context
comes from typed source headers, covering all 167 files and 852 turns, including
the 21 option-bearing files previously skipped. The two concrete CA context
controls share one contract and parser while retaining both native operations.
Reviewed word, morphology and utterance snapshots retain their exact bytes.

The superseded root-corpus generator and its sole-consumer raw string builder
are retired, removing two path-arithmetic tests and six already-compliant builder
tests. New fixtures come from authored specifications through the pinned
pipeline. The retained root corpus still supplies nineteen ordinary-rejection
byte contracts. Its inventory uses `ChatCorpus`, and its failures retain the
`ParseRefusal` variant. An internal fault or unreported recovery cannot satisfy
an ordinary rejection. Historical filenames provide attribution. Current spec
controls pin the individual rule identities. An authored spec example's `source`
retains its historical origin label and supplies the transcript-name stem used
by filename-sensitive rules such as E531. Its inline `chat` carries the actual
fixture bytes. Preserve both facts through admission.

The W108 contract consumes actual current violating and legal spec fixtures,
with parse admission preceding completed model findings and exact warning
severity. Its directory walk and retired-code exclusion are gone.
`WordFeatureSignature` fields are private, so classification comes through its
single model-derived constructor. Parsed plain and featured controls share one
contract, and plain descriptions skip unused feature-string assembly. Inventory
rendering reuses one body character count for both layout judgments.

Native fragment comparison retains both independently admitted outcomes in
`PairObservation`. Agreement borrows them, and original document meaning consumes
the retained native result. `ParseWarnings` supplies the common diagnostic
admission. Original main and utterance comparisons borrow `ErrorFreeUtterance`
capabilities, removing fake parse callbacks and 17,542 model clones across the
qualified populations. One pair replaces 852 duplicate native fragment parses.
The low-level AST-returning main-tier API retains its own acceptance contract
because the public model adapter uses a separate file-dispatch route.

Opaque source modules own native witness constructors. Their consumers can only
borrow real witnesses and complete decks. Missing-route controls borrow filtered
populations, removing 9,819 deep witness clones and 156 fabricated API witnesses.
Raw UTF-8 geometry admission yields a generic `SourceFragment`, which carries no
API-specific witness authority. Whole-utterance operations derive their offsets
from a closed local/document origin choice inside the source owner.

The leaf deck retains the producing CST from the same lowering operation.
Immutable authored decks share admission, and derived transport decks drop at
the end of their phase. Together with shared ordinary reference models, this
removes 1,002 repeated full-source parses. The 11,103 native leaf and typed-tier
witnesses share per-source context and attribution through Arc. Each witness
measures 64 bytes on the qualified 64-bit target. A closed in-memory `Meaning`
double supplies the comparison policy matrix, removing two native setup parses.

```mermaid
flowchart TD
    Source["Source and admitted file"] --> Expected["ErrorFreeUtterance"]
    Source --> Input["Bound fragment input"]
    Input --> Native["Admit each native call"]
    Native --> Pair["PairObservation"]
    Pair --> Agreement["Peer agreement"]
    Pair --> Meaning["Consume native outcome"]
    Expected --> Meaning
    Meaning --> Verdict["Original document meaning"]
```

The error-spec harness shares one resolved immutable source snapshot and one
privately constructed `SpecCorpus` measurement plan. Every example retains its
declared transcript name and rule selection. `SpecInput` borrows authored CHAT
bytes and names from that snapshot. `Cow` allocates text for changed transport
endings. Across the reviewed population, sharing removes fifteen full spec
reloads and six repeated plan constructions. Tests that modify an input tree
continue to use the fresh repository loader.

Header observation identities retain exact bytes, origin and invocation.
Deduplication borrows the offered bytes before creating a retained key, removing
119,940 repeated header-string copies from the measured spec population.
`HeaderProbe` carries an admitted `FragmentSource` to both backends, including
its already representable extent.

Contextual samples retain their own `FragmentSource`, and source judgments
read its bytes and extent directly. Local coordinates and actual rebasing
judgments have separate enum payloads. A local sample carries no fabricated
successful rebasing flags. Before consuming a model for coordinate comparison,
`ModelWitness` retains its native word category and shortening count or text
continuation count. Rejected outcomes have their own variant. These facts
remove eight repeated word parses and fold the two-parse comment continuation
test into the existing matrix. All 630 text controls now compare independently
specified continuation counts across nine APIs. Native group contracts transfer
the actual parsed main tier by ownership, removing six deep model clones.

```mermaid
flowchart TD
    Specs[Resolved immutable spec snapshot] --> Plan[Private SpecCorpus plan]
    Plan --> Input[Borrowed bytes with declared name and rules]
    Input --> Transport[Borrow authored text or own changed endings]
    Transport --> Source[Admitted FragmentSource]
    Source --> Parse[Native model and findings]
    Parse --> Facts[Retain word or text semantic witness]
    Parse --> Move[Consume model for coordinate comparison]
    Facts --> Verdict[Source and semantic judgments]
    Move --> Verdict
```

The remaining native admission contracts use
`NativeObservation<'source, State>`. Shared `impl<State>` source access preserves
its admitted `FragmentSource`. Only `Unparsed` offers fixed native operations,
and each operation consumes that source owner. Its private capture function
supplies the actual input, origin and sink. The completed state retains the
native outcome and `CompletedDiagnostics` together. Its consuming clean and
reported-refusal edges establish their actual predicates before exposing the
corresponding capabilities.

A completed file can instead consume full model review. This reuses
`ModelReview` and retains its alignment computations, source name, parse findings
and validation findings with the original source owner. The reviewed state
exposes immutable model inspection. A refusal retains either the original
rejected parse or the validation failure with its source and parse findings.
These payload states keep phase-specific data together.

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 20}}}%%
flowchart TD
    Bytes[Caller bytes and origin] --> Source[Admitted NativeSource]
    Source -->|Consume native operation| Completed[Completed native observation]
    Completed -->|Zero findings| Clean[Clean model]
    Completed -->|Rejection and error| Refused[Reported refusal]
    Completed -->|Model review| Reviewed[Computed review]
    Completed -->|Review failure| Failure[Retained failure]
    Clean --> Meaning[Semantic fields]
    Reviewed --> Meaning
    Refused --> Rejection[Original error]
```

The action route population uses a fixed two-origin, three-route array,
removing fourteen temporary observation vectors across seven authored cases.
Phon companion checks borrow their single retained tier and compare user-label
iterators directly, removing ten further temporary vectors. Empty-POS and
postcode diagnostics use singleton iterators, and four named text-case lookups
also avoid intermediate vectors. These retain exact cardinality checks on
externally produced results.

The empty-POS selector includes both violating and subsumed claims. Its previous
`Violates`-only selector omitted all four authored faults after their canonical
classification moved to E702. A nonempty authored population now supplies the
first case before the derived mutation can be appended. The resulting five
cases retain ten native observations, restoring eight authored observations
that had disappeared. This contract continues to pin the re2c-specific empty-POS
diagnostic and its exact item location.

The numeric-phonology contract borrows the primary model already retained by
`PairObservation`, removing two whole-file reparses before source-tier selection.
Its eighteen native semantic comparisons remain. Separator review carries
computed alignment through its judgments, and diagnostic snapshots share one
lazily constructed `SourceIndex` per finding batch. The owned diagnostic rendering
API still requires a finding snapshot copy. Changed canonical output receives
its own native parse and review.

The word-wire population carries one original encoding through import,
identifier updates and typed-leaf reconstruction. Across 3,100 words this
removes 6,200 serializations and 3,100 intermediate content-vector clones.
The zero-offset forwarding golden-word test is removed, leaving the standalone
admission population and dedicated coordinate contracts. Closed suffix variants
bind scalar and candidate-list payloads, removing its unknown-tag panic.
Parsed rule expectations exclude refusal, and replacement roles carry their own
spelling, removing a dead rule arm and an impossible-state panic. The EOF range
contract retains the producing CST with its lowered model, removing three
independent parses. Raw body coordinates and forged wire fields continue to
exercise their actual admission edges.

The error-word fixture admits a complete nonempty header/word population before
parsing begins. It rejects overwritten pending headers, unpaired words and
unfinished entries. Native diagnostic batches complete before ordinary negative
assertions. Bounded `Cursor` writers provide the shared write-exhaustion double,
while the channel contract retains actual sender closure and disconnection.

Desktop session selection uses the native and scripted cancellation capabilities
through the same lease-admission graph. Complete native stream observations
retain unique file completions and computed statistics once. The desktop
reference contract now compares `Severity` directly. Its previous JSON spelling
comparison overlooked an actual E531 in a constructed timed-gem reference, whose
media basename now matches its transcript name. The dedicated E531 rejection
contract continues to require a filename mismatch.

Diagnostic contracts retain intrinsic completion evidence before semantic
predicates, so a tool fault cannot satisfy a malformed-input rejection. Their
source-coordinate graph admits each readable range once and lends that exact
slice to rebasing, excerpt projection and coordinate checks.

```mermaid
flowchart TD
    Native[Native parser and validator findings] --> Completion[CompletedFindings retains intrinsic completion]
    Source[Immutable exact fixture source] --> Bind[LocatedFindings admits source ranges]
    Completion --> Bind
    Bind --> Range[LocatedFinding retains raw finding span and source slice]
    Range --> Rebase[Document translation and inverse translation]
    Range --> Excerpt[Snippet-relative context and JSON projection]
    Range --> Display[Checked coordinate and rendering contracts]
```

This removes four silent range-skip guards, a repeated location-variant guard
and a downstream span unwrap, replacing them with two admission checks per
finding. Immutable diagnostic borrows remove a full diagnostic-vector clone
and two mutation-replay assertions per source. A duplicate render-replay block
removes three rendering calls per diagnostic. The CLAN coordinate matrix now
uses its two representable states directly, eliminating three redundant cases
per physical line in each newline transport.

Catalog policies carry one computed resolution through each branch. The full
catalog population computes original finding counts once, and verified assembly
owns splice-fidelity verification. The redundant second verification is removed.
Unchanged LF source/control strings are borrowed alongside their CRLF transports.
Incremental peer comparisons retain admitted completed findings before comparing
actual models and recovery. The native desktop, catalog and incremental
contracts retain their focused real effects and independent source expectations.

Canonical reference discovery admits one immutable process snapshot in
`OnceLock`, shared as `Arc<[ChatFixture]>`. Fresh `ChatCorpus::read` remains the
entry point for test-owned directories whose contents change. Failed canonical
admission retains the typed original error. Sharing source snapshots avoids
repeated directory reads while each contract still chooses its required parser
and semantic policy.

Source-derived fragment and recovery observations retain the CST that actually
produced their model. `ReferenceObservation`, `ObservedCombination` and
`MainObservation` carry source association into native-slot inspection. Model
review retains completed alignment and diagnostics. A fragment's parent tier
also supplies semantic provenance. Tree-sitter uses `PhoWordsNode` for both
`%mod` and `%pho`, so a native-item cursor consumes the preceding model-IPA
nodes even when its current contract selects only actual-IPA model items.
A node's shape alone cannot distinguish these tier domains.

```mermaid
flowchart TD
    Control[Admitted immutable control and producing CST] --> Edit[Consume source-owned token edit]
    Edit --> Candidate[Exact candidate bytes and translated ranges]
    Candidate --> Parse[One parse yields model CST and findings]
    Parse --> Review[ModelReview retains alignment and completed diagnostics]
    Review --> Native[Inspect held CST and parent-tier ownership]
    Review --> Model[Inspect held model and semantic findings]
    Native --> Compare[Compare authored retention and refusal policy]
    Model --> Compare
```

The dependent-composition graph closes policy and tier selection together.
`GraFault` derives its native carrier and diagnostic codes, removing two
impossible-state panics. One native census replaces five full walks per
candidate. Eleven candidates reuse their producing CST and completed alignment,
removing 11 reparses, 11 full-model clones and 11 duplicate alignment validations.
Five families share their admitted control, removing four repeated admissions.
The repeated-clitic deck similarly admits one control per newline transport.

Runner policy contracts share a synchronized `MemoryCache` effect double with
separate typed validation and roundtrip stores. Its key retains resolved path,
content hash and alignment coverage. The focused SQLite replay contract keeps
real adapter behavior. Five SQLite database constructions leave the policy,
partial-write and disconnect matrices. Actual worker channels remain necessary
for disconnection, cancellation, unwind and completion ordering. Expected
results borrow source bytes and retain intrinsically completed diagnostics.

Generated extraction conformance checks every observed field through the
mechanically generated dispatch inventory. Two duplicate corpus walks that
discarded their results, a hand-maintained 113-arm dispatch and its stale empty
allowlist machinery are removed. Source-bound speaker parity compares borrowed
values from the same producing CST and model. A separate test of standard vector
equality and six redundant miniature extraction/option tests are removed.

Immutable pseudonymization plans share one admitted name map across 12 consumers.
Four before/after serialization pairs that replayed immutable input observations
are removed. The authored full-output golden and the genuinely different
idempotence pass retain their byte-level obligations. Tuple semantic-diff
projections borrow source words, while cross-fixture comparisons retain owned
payloads only where the preceding native owner has ended.

Gate probe reports retain one completed `Result<CleanVerdict, String>`.
`into_result` consumes that report, removing problem-vector cloning and the
unreachable probe-level unavailable outcome. Gate-level missing-input policy
still has its three explicit outcomes. A clean verdict admits actual tree-read
evidence at its single private constructor.

```mermaid
flowchart TD
    Suite[ProbeSuite requires refusal and supplies control] --> Overlay[Fresh typed Tree overlay]
    Overlay --> Gate[Actual gate Outcome]
    Gate --> Judgment[Judge against declared probe obligation]
    Judgment --> Report[ProbeReport retains observations and completed Result]
    Report --> Consume[Consume into clean witness or actual problems]
```

The CHECK fixture harness retains assessed manifest admission behind private
constructors. Fixture views borrow only admitted named obligations, and closed
grounding alternatives distinguish numeric evidence, exact message evidence and
an exclusive CHECK-code banner. The external process adapter must admit both a
successful exit and an actual CHECK result. Its retained negative controls use
in-memory `Output` values. Current upstream CLAN behavior remains an explicitly
configured real-adapter contract.

The closed-collection consumer API inventory is an anonymous const function.
The compiler still checks every inherent method signature from outside the model
crate, with no runtime test wrapper. Its source census propagates directory-entry
failures. Content-shape fixtures use closed variants and admit all native findings
before classifying annotations or borrowing retrace content. Repeated source
controls now share the same annotation matrix.

Bullet-text fixture capabilities come from the registered body-family table.
Only a bullet-text kind can issue those sources, removing the separate nine-label
string table and duplicate document scaffolding. Ordinary-text controls now
require complete clean admission and exact payload output. Retained recovery
specifications share one immutable snapshot across peer backends. Sanitization
consumes each encoded import once, and rejected text models retain their owning
validation failure through inspection instead of cloning a document to validate
it. Diagnostic multiset keys borrow code/message values and retain typed severity
and optional byte geometry.

The authored Phon reference journey shares the reference corpus's fixture
snapshot and retained Tree-sitter parse. It checks the model, actual and
paired companion bindings from Tree-sitter, re2c and validating JSON import.
Refused-companion checks select a sealed `PhonRelation` type, so the relation
and companion accessor share one identity.

```mermaid
flowchart TD
    Source["Chatter-authored Phon reference transcript"] --> Tree["Shared Tree-sitter parse and validation"]
    Source --> Native["Independent re2c parse and validation"]
    Tree --> Wire["Serialize and validate JSON import"]
    Tree --> Relation["Compare retained model, actual and paired positions"]
    Native --> Relation
    Wire --> Relation
```

Source-derived bracketed-content checks retain one source/model owner and
borrow its item slices, removing six detached content-list clones. Alignment
location checks consume the completed review into diagnostics. GRA cycle
expectations use closed graph cases that derive required and forbidden codes
together. Native and decoded models each consume into a completed review.

Language and pause contracts admit actual findings before
selecting policy codes. The two pause matrices each load their authored source
inventory once for both backends. One schema result per wire value feeds both
constructor and serde comparisons. Phon raw-recovery contracts compare writer
admission against the already decoded model before consuming validation,
removing twenty-four duplicate JSON decodes. Six whole-document serialization
replays leave immutable language-resolution queries.

Native CLI observations bind their process result to the records it emitted.
`CompletedValidation` decodes the whole JSONL stream once and admits exactly
one summary while retaining file records. Its consuming singleton transition
changes the file-state payload before `file()` becomes available. Tests reuse
the carried summary and file observations, removing repeated searches and
separate file-record vectors. Pure `Output` doubles exercise malformed stream
roles and singleton refusal without starting child processes.

```mermaid
flowchart TD
    Process[Completed native validation process] --> Records[Decode every JSONL record once]
    Records --> Stream[CompletedValidation owns process summary and file population]
    Stream --> Many[Borrow complete file population and summary]
    Stream --> Single[Consume exact singleton admission]
    Single --> File[Borrow unique file and its producing summary]
```

Audit-writer policy uses the existing generic `Write` seam. Warning accounting
uses a byte vector. `RefusingWriter` observes one refused write, zero flushes
and a queue drained through shutdown. Three temporary report setups and two
worker threads leave these checks. The failure specimen constructs two
findings instead of two hundred. Focused native contracts retain real joins,
publication, cleanup, flush failure and panic propagation. The empty initial
statistics test is removed, with zero counters exercised by the retained
warning and aggregate-output contracts.

Three language-rewrite cases share one closed fixture matrix, preserving all
three native command executions while removing two test wrappers, harnesses
and temporary directory setups. The no-op writer contract explicitly sets an
older modification time, removing a one-second sleep and avoiding a false pass
from coarse filesystem timestamp granularity.

`SurfaceManifest` admits the raw immutable command declarations in compiler
const evaluation. Empty commands, missing coverage/rationale and duplicate
names cannot reach executable-surface tests. The previous uniqueness test
projected names through a `BTreeSet` before checking them and could never fail.
Both it and the runtime nonempty-metadata test are removed. Three temporary
compile probes independently require E0080 for a duplicate command, empty
coverage and empty rationale. Real help, machine discovery and book coverage
retain their external byte-level contracts. Three help consumers borrow one
admitted process-wide top-level help observation.

Speaker confidence contracts use the
[completed-ranking admission graph](../chatter/user-guide/speaker-id.md#implementation-and-evidence).
Accepted and refused phantom states carry their compared threshold and actual
report. State-specific record and override builders remove interchangeable
report/threshold arguments. Two threshold cases consume reassessment instead of
rebuilding token bags and ranking. Private `TokenBag` retains its completed total,
and overlap comparison iterates the smaller vocabulary without allocating a
union set. Symmetric counted-bag controls exercise both size directions.

Eight speaker-advice contracts share six admitted source models, replacing
fourteen repeated reference admissions across that complete population.
Fourteen context scenarios reuse two completed sample populations. Fourteen
second-render prompt replays are removed. Closed speaker layouts bind expected
roles to their adult population, and each expected role must be present.
Replacement controls clone retained lines after source selection. Immutable
mapping and replacement queries lose 159 whole-document serialization replays.

Configured context shape matrices remain in memory. The focused file adapter
reuses one owned path for syntax, shape and encoding failures, removing five
temporary-file setups and two duplicated shape cases. Native low-confidence
and optional-pending checks share one sequential fixture journey, preserving
both child executions and removing one test wrapper, harness and repeated source
writes. Actual pending and override artifacts are admitted through their typed
readers before checking exact mappings, roles, engine and threshold. The pending
source has PAR1 overlap 8/16 and PAR0 overlap 9/20. Exact assertions now cover
which source speaker is dropped and which receives the inserted role.

Raw `ParseError` lends its current `ErrorContext` directly to `miette`. Its
former private rendering cache is gone. Retained immutable source ownership
removes obsolete cache-mutation replays. Across 1,712 source findings this
eliminates 3,424 finding clones, 5,136 Debug renders and 3,424 JSON snapshots.
A single twenty-row kind/profile wire matrix replaces 6,848 repeated rows while
also exercising every declared kind. Expected severity counts are reused across
three delivery adapters. Closed `View` variants derive each concrete policy,
preventing independently paired operation and expectation setup.

The sanitizer population retains the completed first output through inspection
and consumes its reparsed model only after source comparisons finish. Across
167 sources this removes 167 duplicate sanitizations and 334 model clones.
Changed-input fixed-point and actual fallible-writer contracts retain their
semantic and transport obligations.

Gem specifications retain one raw model and its completed parse findings in a
private `Observation`, then consume that producing pair into error-free
admission. A real named header supplies its exterior selector. Unnamed and
lazy-only cases retain their authored claims without fabricated empty selectors.
The obsolete partial-validation module, level/error types and ten sole-caller
tests are retired. Processing uses the existing parser-bound and consuming
validation/construction capabilities. The mutable-header CA control now observes
current E305 diagnostics through the full model validator.


### Native artifact fixture ownership

The custom-form and POS import probes start from actual successful exports.
`WordSeed<Field>` discovers its selected word once and retains the completed
JSON with that position. Marker-specific methods expose only the corresponding
raw-wire mutations, and each `ImportProbe` holds its producing seed. Immutable
form seeds are shared across custom-label and conflicting-suffix observations.
The nested scalar and suffix constructors already cover their byte matrices.
One native import per refusal family retains the actual status, diagnostics,
empty stdout and protected-destination obligations. This removes ten child
executions, nine whole-JSON clones and ten repeated word searches.

```mermaid
flowchart TD
    Seed[Successful marker-specific export] --> Probe[Source-bound raw ImportProbe]
    Probe --> Import[Native import refusal and preservation]
    World[Owned artifact filesystem fixture] --> Prepare[Consume into PreparedArtifact]
    Prepare --> Complete[Native child completion]
    Complete --> Observe[ObservedArtifact with same world]
    Observe --> Check[Qualify publication or kernel refusal]
    Check --> World
```

The seven artifact writers share a consuming filesystem world. Its prepared
state owns the exact command, target and closed fault state. Completed native
qualification alone returns the world for reuse. The hardlink path exists only
in its hardlink state. Unix write-limit setup changes only each child. Native
inode replacement, destination preservation and stage cleanup still require
real filesystem and kernel observations. These fixture transitions add no
production admission checks and remove no runtime test functions.


### Adjudication admission and retained replay

The scripted reader requires schema version two. Version one is refused through
the same byte admission used by `ScriptedPrompter::from_toml` and its native file
reader. Nine malformed/version controls and four choice/replay controls use
in-memory TOML. The three policy contracts share an admitted fixed recorded
instant through `run_adjudication_at`, removing their live-clock dependence. One native obsolete-version probe retains the actual failure
status and persistent-file preservation contract. This reduces that native
matrix from eight children to one and removes four temporary choice files.

`PendingAdjudications` represents current-schema pending work. Its writable
version field is removed. Serialization emits the fixed current version, and
direct serde admission checks raw metadata. A malformed native input is authored
as a raw TOML table. It no longer requires an invalid in-memory queue or a clone
of that queue. Two assertions of a now-static model property are removed.

```mermaid
flowchart TD
    Bytes[Untrusted decision bytes] --> Table[Parse TOML once]
    Table --> Admit[Admit matching version]
    Body[Body type and required schema] --> Admit
    Admit --> Pending[AdmittedDocument for PendingBody]
    Admit --> Override[AdmittedDocument for OverrideFile]
    Pending --> Queue[Current pending queue]
    Override --> Records[Read decision records]
    Queue --> Run[Consume operator decisions]
    Run --> Retry[Preserve uncommitted suffix]
    Run --> Complete[Completed decision source]
```

Version admission owns a spanned parse tree tied by lifetime to its exact
source and selected body type.
Body decoding consumes that owner. Callers supply no separate supported-version
number or later body type. Pending and override file readers each remove one
full source parse. Direct serde admission remains its own raw-input edge. A plain semantic table
was rejected during self-review because it lost native error coordinates and
the marked source line. The retained spanned-tree contract compares its actual
body diagnostic with the native TOML decoder, including that context.
The pending version-assignment prohibition has a compile-fail documentation
control. Native unsupported-version priority remains independently qualified.

Three immutable reference witnesses retain source-selected requests and an
admitted preserving mapping. Source identity and removal payload checks finish
once per fixture. Phantom mapping states distinguish preserving and removing
inputs, and a three-element witness array supplies bounded accepted-prefix
states. Six refusal/retry cases compare their actual accepted records against
that carried mapping. This removes 51 identity rewrites, 15 drop transforms,
15 drop-output native parses, 170 mapping-string admissions and eighteen
retained-turn vectors from the former cross-product. Four additional source
reads use the canonical fixture owner, and its ordinary native parse is shared.
These are source-derived operation counts.

Native scripted and terminal fixtures expose population-specific operations.
Successful child completion and actual empty-queue/matching-session readback
alone construct `ResolvedReview`. Typed records replace substring and alternate
TOML-spelling assertions. Three real PTY journeys retain accept, choose and
override lexical input after the observed prompt. The shared semantic evidence
and current multi-adult scripted journey make one standalone scripted function
redundant. Its child, harness root, directory and two input writes are removed.


### Source-bound native rediarization

The track-label constructor and raw JSON edge cover eight accepted labels,
ten unspellable labels and an overlong model-refused label. Original turn indices
and rich model diagnostics survive admission. One native spaced-label probe
retains status two, diagnostic routing and protection of both outputs. This
replaces ten native label probes. The same machine-summary journey now observes
both complete flag records and the human diagnostic, removing one redundant
function and child. Unix native executions fall from 33 to 23. Initial fixture
writes fall by 29, including eighteen protected-output rewrites. One harness
root, directory and source/turn pair are removed.

Private fixture factories supply complete curated media/basic inputs. A shared
timed control uses the actual speaker-mapping library, two anchored main-time
changes and a distinct utterance from the basic reference. Fresh native syntax
admission checks its three source-selected speakers. Three distinct payloads
and complete timing bytes remain independently observable in the native split
journey. The control retains its final bytes and releases the temporary ASTs.
Its one-time cost is two reference reads, two native parses and one mapping.
The handwritten whole-CHAT builder is retired.

```mermaid
flowchart TD
    Plain[Request NoSummary] -->|Add summary path| Summary[Request WithSummary]
    Plain --> Run[Consume into native observation]
    Summary --> Run
    Run --> Admit[Check status and exact input readback]
    Admit --> Refused[Refused retains original request]
    Admit --> Published[Published retains summary state]
    Refused -->|Retarget summary| Summary
    Published --> Chat[Read actual CHAT result]
    Published -->|WithSummary| Json[Decode actual summary file]
```

Summary paths live only in `WithSummary`. Summary decoding is exposed by its
published state. Input-preservation checks take their expected bytes from the
same request owner. Missing-parent refusal consumes into a reconfigured request
in the same filesystem world, preserving the original retry obligation. Native
alias coverage retains all fifteen Unix role/spelling combinations. Two-file
preparation still has its own real filesystem observations.

Native arguments use paths directly, removing 28 UTF-8 conversion/unwrap sites.
One native output scan checks all three exact main lines, header ordering and
terminal End, removing its temporary ID-index vector. The scalar wire control
replaces two indexing sites with one exact-cardinality admission. Native input
readback adds three observations across the complete population. These count
source operations and fixture resources. Elapsed speed and physical memory
were unmeasured.


### Early-exit traversal and native retrace ownership

The shared word walker carries `ControlFlow` through top-level, bracketed,
annotated-word, replacement and container steps. Full walks use an `Infallible`
break payload. Early-exit consumers reuse the same domain and leaf policy.
Reference correspondence contracts retain the exact first leaf returned by a
break and observe exactly one callback. The complete reference container journey
applies that control across all five domain choices. Existing mutable and scoped
observations retain their independent authored byte expectations.

Mutable walk fixtures now consume native parse admission into editing. Fresh
admission completes before accepted observations or completed model review.
Validation runs after mutable inspection, preserving the association between its
findings and the actual observed model. Read-only action and CA-overlap controls
borrow their source-bound canonical fixture parse. The canonical corpus may
initialize during a focused invocation; full-suite consumers share its completed
source reads and native admission.

```mermaid
flowchart TD
    Edit[Admitted edit owns source model] --> Scan[Owned adjacent utterances]
    Scan --> Requirement[Select JoinRequirement]
    Requirement -->|No eligible retrace| Keep[Keep source utterances]
    Requirement -->|Repetition| Prefix[Borrow material and successor words]
    Prefix --> Walk[Shared recursive word walker]
    Walk -->|Break Matched| Eligible[EligibleJoin owns successor and borrows target]
    Walk -->|Break Refused or exhausted| Keep
    Requirement -->|Correction or broad scope| Eligible
    Eligible --> Apply[Consume into joined edit]
    Apply --> Admission[Fresh construction admission]
```

Speaker, successor-attribute and source-adjacency admission precede the eligible
operation. Prefix matching removes two word-vector allocation sites, both
word-spelling copy sites and the impurity flag. It also removes the callback's
repeated collected-length guard and final vector equality operation. The walk
stops visiting the successor once its answer is determined. Correction and broad
scopes perform no material walk. These are structural changes; elapsed speed
and physical memory are unmeasured.

Native fixtures consume `PreparedJoin` into an observation retaining its exact
source, directory and isolated CLI adapter. Apply and preview observations
retain distinct mode types. Only apply exposes publication admission. Exact status and complete main-line
readback construct `PublishedJoin`; its validation uses that same actual file.
No-change and preview outcomes compare the entire original source. All controls
derive their speech-region mutation from the complete basic reference, retaining
its real CHI/MOT declarations. The former single-speaker header builder permitted
a different-speaker control with an undeclared MOT. That incidental defect is
removed, so its refusal isolates the intended speaker distinction.

Two redundant native functions are removed. Two conservative-scope probes
retain their existing in-memory policy obligations. Native executions fall from eighteen to
fourteen, including five actual post-publication validation children. This removes
four initial fixture writes, two harness roots and thirteen UTF-8 path-conversion
sites. The complete dependent-tier loss count, exact preview report, complete
chain output and whole-file header-barrier preservation are strengthened.
Twenty-five existing policy controls retain their concrete semantic choices
through the new requirement graph and source-derived header owner.

The complete reference mutable-container journey borrows its original model
from canonical native admission. One independent edit supplies the mutable view.
Recursive comparisons now borrow the original child directly, removing two
subtree-clone sites and their repeated copying of nested descendants. A final
whole-model equality check replaces both full CHAT renderings and recursive
whole-subtree equality checks. One explicit editable model copy per reference is
added. Its separate leaf-view comparison still retains one content snapshot per
utterance. These source counts describe the tradeoff without claiming measured
elapsed or physical-memory improvement.

### Source-bound native sanity scanning

`SanityScanThreshold` admits finite positive factors before scanning. The pure
constructor/`FromStr` matrix retains NaN, both infinities, signed zeros, negative
one and malformed text, plus positive wire roundtrips. One native NaN probe
qualifies argument routing, status two, complete pending preservation and
still-absent required inputs. Five native children are removed. The remaining
three missing-input and four real direct/hardlink alias cases retain their
distinct filesystem admission obligations.

Private fixture constructors write the actual sources before issuing their
request phase. `PreparedScan<State>` owns the directory, exact protected bytes
and isolated CLI adapter. Ready records completion of both input writes.
Their semantic admission occurs in the native command. Consuming execution preserves that state in
`ObservedScan<State>`. Missing, invalid-threshold and alias observations expose
only their matching refusal operation. Alias refusal checks both full inputs
before consuming restoration into the same ready world. The hardlink variant
carries removal authority for its actual pending path; restoration performs no
existence probe. Only the ready observation exposes published-review admission.

```mermaid
flowchart TD
    Missing[Incomplete inputs] --> Blocked[Matching native refusal and preserved bytes]
    Threshold[Raw invalid threshold] --> Blocked
    Blocked ~~~ Ready
    Ready[Ready source-bound request] --> Alias[Protected input alias]
    Alias --> Refuse[Alias refusal preserves both inputs]
    Refuse -->|Consuming restoration| Ready
    Ready --> Run[Consume native execution]
    Run --> Admit[Status four and strict pending readback]
    Admit --> Review[PublishedReview retains observation and exact entry]
```

The real advisory journey copies the complete phonological-group reference,
whose authored mean word counts are five and three. Its actual default threshold
produces one review. Strict decoding checks both exact swapped actions, the
complete role map, both reason counts, deterministic engine and absent unrelated
score/margin/judgment data. A flagged ratio is advisory review evidence. Operator
acceptance retains its separate source-backed policy contract.

This retires the handwritten seven-turn CHAT builder. One runtime canonical
source read is shared by the alias and publication controls. Native executions
fall from fourteen to nine. Initial source-write and hardlink populations are
preserved. Complete input readbacks increase by five net. The standalone
pending-exists assertion is subsumed by actual typed file decoding. No runtime
test function is removed in this batch. These source counts do not establish
elapsed speed or physical-memory improvement.

## Design the dependency graph before retaining a test

The Phon admission contracts retain completed observations in private owners.
`AdmissionObservation` owns its exact utterance and fresh-validation diagnostics.
Inspecting warning contents and then consuming the observation into comparisons
of the quiet/carrying policies reuses that completed validation. Consolidating
the ten model tests into eight preserves every grammar/count row and removes
two repeated validation runs, two fixture builds and a fresh-cache setup check.
The retained policy comparisons execute distinct quiet and reported code paths.

The public acceptance contract selects authored examples by typed `ErrorCode`
and title from loaded `SpecFile` values. Selection admits the expected clean or
rule-violation role against the authored claim once. A `SelectedCase` consumes into an
`ObservedCase` through `ParseProduct`, `ErrorFreeChatFile::admit` and model
validation. The observation retains the complete accepted or rejected record
and its original selection until checking consumes it. Raw CHAT strings cannot
enter this adapter, and parse refusal cannot appear as an empty diagnostic-code
result. One parser serves eight canonical pause/reconstruction examples.
Positive controls consume the completed attempt into accepted validation and
check that its parse warnings and model findings are empty. Negative controls
retain the rejected owner and check the required typed diagnostic. Migration
of the caret control exposed a two-phone alignment pair that emitted E739 while
its old assertions only excluded E740/E741. The canonical example uses one
phone per side and the stronger clean-result contract.

```mermaid
flowchart TD
    specs[Loaded SpecFile and authored example] --> selected[SelectedCase with typed expectation]
    selected --> product[ParseProduct from the selected source]
    product --> admitted[ErrorFreeChatFile parse admission]
    admitted --> observation[ObservedCase retaining ValidationAttempt and selection]
    observation --> checked[Consume into authored claim and acceptance checks]
    raw[Owned raw utterance] --> reviewed[AdmissionObservation with completed findings]
    reviewed --> contents[Inspect warning contents]
    contents --> modes[Consume into distinct recording-policy comparisons]
```

Trace the complete path from raw input through effects to outcomes. Record
which artifact owns each fact and which transition establishes it. Carry
source identity, provenance, computed indexes, alignment and validation results
into the next phase. A state marker must retain the work its state certifies.
Mutation consumes or invalidates the affected evidence.

```mermaid
flowchart TD
    raw[Raw source and identity] --> parsed[Parsed model with source provenance]
    parsed --> validation[Consuming validation]
    validation --> valid[Validated model and computed relationships]
    validation --> rejected[Rejected input with diagnostics]
    valid --> analysis[Analysis with the same input identity]
    analysis --> outcome[Admitted outcome]
```

Rust phantom states can share implementations while restricting operations to
the states that admit them. This API sketch keeps constructors private and
puts the successful transition in the validation owner.

```rust,ignore
use std::{marker::PhantomData, sync::Arc};

pub struct Unchecked;
pub struct Validated;

pub struct Transcript<State> {
    source: Arc<str>,
    model: Arc<ChatFile>,
    state: PhantomData<State>,
}

impl<State> Transcript<State> {
    pub fn source(&self) -> &str { &self.source }
}

impl Transcript<Unchecked> {
    // Consumes the parsed model and retains validation's computed artifacts.
    pub fn validate(self) -> Result<Transcript<Validated>, RejectedTranscript>;
}

impl Transcript<Validated> {
    pub fn analyze(self) -> Analysis;
}
```

The signatures describe the capability boundary. The transition implementation
must perform real validation and retain its results. Unchecked values have no
analysis method, and callers cannot forge the private fields or deserialize a
proof. When states carry different data, use state payloads or closed enum
variants so each artifact belongs to the state that established it. Shared
implementations must expose only operations valid for every covered state.

For example, parsing produces a model tied to its exact source. Validation
consumes that model and retains its computed alignment. Analysis borrows the
admitted model and alignment. A fixture factory takes the same admitted type,
so an invalid fixture cannot call analysis. Remove the old repeated validation,
alignment reconstruction, unchecked fixture constructor and tests that only
exercised those now-unreachable calls.

Some observations remain dynamic. An immutable snapshot retains valid model
admission for its own source, while an editor can replace the selected session
during computation. Check the session at response admission. Keep a boundary
journey for real editor edits and close/reopen events. Similarly, a type that
owns an opened file cannot prove what a later filesystem read will return.

Each review names the old and new state graph, proof-carrying artifacts,
bypass APIs removed and the actual reductions in checks, branches, panics,
tests, traversals and fixture setup. Rubric annotations are counted separately.
A retained test's `Not a type` field identifies the exact external bytes, real
effect or semantic choice that remains after this design. A category label
alone does not justify retaining a test.

## Runtime checkout and fixture paths

Tests and checkout-based development tools use `talkbank-repo` to admit a
`RepoRoot` at runtime. By default it searches upward from the current directory,
checking for `spec/rules`, `crates`, and the root `Cargo.toml`. Cargo starts tests
in their package directory (for a spec crate, a directory under `spec/`); the
upward search still finds the checkout root.
A directly launched test binary can instead select an exact checkout:

```sh
CHATTER_REPO_ROOT=/path/to/chatter /path/to/test-binary <filter>
```

An invalid explicit root fails admission; it never falls back to another tree.
The shared admission is cached for the process, so select the root before
launching it. Reusing a binary against another checkout selects that checkout's
runtime inputs, not its original build location. It does not prove that the
binary matches those inputs or that cached test results remain valid.

Do not construct runtime paths from `env!("CARGO_MANIFEST_DIR")`: that compiles
the build checkout into the executable. Small immutable fixtures can use
`include_str!` or `include_bytes!`, which embed contents. Build scripts may read
Cargo's runtime `CARGO_MANIFEST_DIR` to locate their compilation inputs. Cargo's
executable locations, debug information and other toolchain paths are separate
portability concerns; this source-root contract does not qualify a build cache.

## Canonical output boundary contracts

The authored `E370_split_retrace` specimens pair complete repetitions and
corrections with deliberate turn splits. Repair contracts exercise all three
typed `RetraceJoinScope` policies: exact repetition, mismatching or short
prefixes, replacement targets, correction opt-in, intervening headers, and
three-turn repetition chains.
Successful matching joins must equal the independently authored unsplit model;
refusals preserve the original model, and a second repair is a no-op. A repair
policy is not evidence of speaker intent or a waiver of the input's E370.
The repair scan owns the untouched source suffix and the resulting line prefix.
Only adjacent utterances can enter admission. An `EligibleJoin` exclusively
borrows the target and owns the successor until consumed, so mutation never
looks up raw indices or rechecks endpoints. Refusal returns the untouched
successor. Header barriers and chain behavior remain policy contracts; the
types prevent endpoint invalidation, not mistaken repair-policy choices.

The canonical test harness enables both model `async` and `channels` features.
Channel transport controls use legal, parse-invalid and validation-invalid
specimens: connected delivery must preserve ordered diagnostics, and a dropped
receiver must not change the validated proof/refusal. Sender ownership closes
the connected stream before it is drained. These transport contracts do not
certify every feature combination or complete macro/source attribution.

The single MOR-word fragment boundary rejects source-bound slices containing
post-clitics or multiple morphology items from the valid `mor-gra` reference.
An admitted single-word projection must contain exactly one item and no
post-clitics; it cannot silently discard either. The refusal test verifies
diagnostic multiplicity, code and caller-coordinate rebasing. Existing reference
item contracts retain acceptance of each independently selected MOR word.
GRA-relation, PHO-word and participant-entry projections use the same private
single-item admission. Reference-derived multi-item inputs must be refused;
PHO groups cannot stand in for a word. Empty input produces diagnostics at the
requested insertion point. A direct single-relation tier control establishes
that GRA needs no synthetic `PUNCT` relation, so the wrapper adds no such
scaffold and filters no diagnostic for it. PHO likewise needs no appended dot. Passing caller coordinates
directly into these tier wrappers avoids losing zero-width positions through
an intermediate `0..0` span.
Complete dependent-tier fragments also require full-input coverage. A private
parse-owned phase associates the selected tier with its wrapper, admits only
one tier and checks that no non-whitespace caller bytes lie outside its span.
Both generic and content-only adapters consume that phase. Reference slices
containing adjacent tiers or a tier followed by speech must be refused with
rebased diagnostics; normal tier and continuation inputs remain covered by the
complete reference fragment contract. Wrapper-supplied tier labels are outside
the caller range and are accounted for by this coverage check.

The reference body workflow also checks the concrete constructors and allocating
output helpers of all nine ordinary text-tier types. Structured construction
preserves the complete body and its spans. Plain-text construction is exercised
only after matching a single typed text segment, never by flattening media or
continuations; it preserves semantics and output without claiming source spans.
Each concrete type requires its own reference witness, including the seven
types supplied by the shared text-tier macro.

The canonical serialization-sink workflow includes content-only `%pho`,
`%mod` and `%gra` writers alongside `%mor`. Parsed reference/spec tiers supply
the values; the test compares allocating, streaming and full-prefix output,
then refuses each actual content-write boundary and requires error propagation.
JSON replay must preserve content, while `%gra` parser-completeness provenance
returns as `Unknown`. Recovered spec tiers are serialization inputs here, not
certificates of valid CHAT. Reference roundtrip tests separately own correctness
of the canonical spelling.

Body-only output for bullet-capable dependent tiers uses the existing media and
multiline references. The contract requires text, timing, picture and continuation
witnesses, preserves typed segments through JSON, and compares allocating and
streaming output while checking every sink-refusal boundary. These are ordinary
tier payloads; `%com` receives no special editing or validation semantics.

## Coverage source omissions

An LLVM export describes its linked, instrumented code, not automatically every
source file or feature configuration. Compare its paths with the tracked source
inventory before claiming complete scope. A missing file can contain re-exports,
declarations, test-only helpers, or macro inputs rather than uncovered runtime
statements; file counts are not executable coverage percentages.

Derive-generated methods need independent evidence too. A compiler-expansion
and executable-symbol audit found the `SemanticEq`, `SemanticDiff` and
`SpanShift` implementations for both `ActTier` and `UtteranceContent` in the
runner but not in its LLVM function records. Instrumented collection helpers
do not substitute for the missing element-method records. A focused compiler
probe also finds early coverage points but no final mappings or virtual counters
for these methods immediately after `InstrumentCoverage`, while a handwritten
equality control has both. Their absence from raw profiles precedes sparse
profile merging. More test executions cannot supply instrumentation that the
compiler did not emit.

Inspect expansion spans when diagnosing this boundary. In the sampled methods,
the function bodies occupy the source token naming their derive, rather than
distinct written function bodies. The inspected compiler's
[span refiner](https://github.com/rust-lang/rust/blob/7df81381d027710708209f36b98d11b1c88f8d2e/compiler/rustc_mir_transform/src/coverage/spans.rs)
discards code spans equal to the whole body and only enlarges empty spans beside
braces; its
[branch mapper](https://github.com/rust-lang/rust/blob/7df81381d027710708209f36b98d11b1c88f8d2e/compiler/rustc_mir_transform/src/coverage/mappings.rs)
excludes expanded branch spans. Early MIR coverage points and branch descriptions
are not final mapping records. An absent mapping is not an execution count of
zero, and changing source spans merely to obtain a percentage would not provide
honest attribution.

This is a measured attribution limit for those six methods on the inspected
compiler, not a claim about every compiler or every derive. Keep generated
behavior separate from handwritten source totals:
use derive-owner shape tests and reference-backed model workflows, and retain
the broader expansion-completeness obligation. Do not modify runtime code just
to manufacture coverage mappings or silently adjust the denominator.

`SemanticEq` derives both equality and structured diff implementations. Its
owner tests compare unit, single/multiple tuple and named enum variants against
an independently specified semantic partition, including skipped metadata.
Named/tuple structs check exact diff paths; skipped source spans remain useful
diagnostic context without becoming semantic differences. The feature-gated
`talkbank-derive` UI suite separately checks accepted inputs and compile-time
rejections. These are generator contracts, not canonical CHAT coverage.

`SpanShift` owner contracts cover unit, tuple and named enum variants, nested
optional spans and insertion/deletion reversibility. A skipped payload does not
need to implement `SpanShift` and remains untouched. The compile-pass fixture
denies unused variables: skipped tuple fields must emit wildcard patterns, not
unused bindings. The generator retains admitted field participation and hygienic
bindings, then emits shift calls only for active fields. Equality and diff
consume the same `InputPlan<Semantic>`, while shifting consumes `InputPlan<Shift>`.

Pattern emission accepts `PatternUse::Left`, `Right` or `LeftWithContext`.
Only the diff's left pattern binds a skipped diagnostic-context field. The
former independent side/context flags allowed a meaningless right-context
request. `FieldAccess::Member` and `Binding` distinguish struct member access
from matched enum bindings for diff calls and their selected source location.

```mermaid
flowchart TD
    syntax[Raw derive syntax] --> admission[Field and metadata admission]
    admission --> semantic[InputPlan Semantic]
    admission --> shift[InputPlan Shift]
    semantic --> equality[Equality with Left and Right patterns]
    semantic --> diff[Diff with LeftWithContext and Right patterns]
    shift --> movement[Span movement with Left patterns]
    diff --> location[Member or bound context access]
```

The `coverage_source_ranges` example accepts a JSON array of repository-relative
Rust paths on stdin. It parses each file with `syn` and binds byte ranges to the
exact source SHA-256. Alongside explicit test-only ranges, `non_test_items`
distinguishes written function bodies, unexpanded macro tokens, non-doc attribute
inputs, and external module declarations. Trait signatures without bodies are
not counted as written bodies. Unknown cfg expressions remain candidates.

This is a syntax inventory, not macro expansion or cfg evaluation. A helper in
an external test module can appear as a candidate until its parent's test-only
declaration is traced; names such as `tests.rs` do not prove that relationship.
Macro and attribute inputs must not be silently reclassified as non-executable.
The tool's Rust/wire boundary tests are measurement evidence, not canonical CHAT
coverage gains or a substitute for spec/reference-corpus execution.

The adjudication corpus contract derives pending requests from actual parsed
reference speakers, then supplies authored operator choices. Prompt exhaustion,
out-of-order sessions, decision-kind mismatches, and missing rename roles must preserve every
uncommitted request and the already accepted override prefix. Retrying must
resolve only the remaining requests. This exercises the public in-memory
workflow, not filesystem transactionality or inferred speaker-role truth.
Each resolved override is then admitted through `to_mapping_spec` and applied
to the corresponding parsed document. The authored identity mapping must
preserve the original CHAT bytes, connecting queue recovery to its real consumer.
The separate CLI wire test requires missing-role refusal to exit with status 2,
preserve the pending file byte-for-byte, and create no override file. It is not
counted as canonical CHAT coverage.

The same reference-backed workflow admits authored operator mapping strings,
with and without token whitespace, and compares them with the override record's
typed mapping. Both routes must preserve the source bytes for an identity
mapping. Drop commands must retain every other speaker's turn semantically
after parsing the output. Empty assignments, stray commas, missing equals signs,
missing role separators, and repeated source assignments are typed refusals.
Both identical repeats and conflicting rename/drop commands are rejected; the
mapping parser only inserts through a vacant map entry, never replacing an
earlier assignment. This is not a claim that
mapping syntax admission validates speaker identities or full output validity.

## Validation and incremental contracts

The E344 paired specimens change only an intervening speaker code, and since
2026-12-02 both are legal: an aside by any speaker, the same one included,
leaves a quotation pending until its `+".`. A policy-boundary contract proves
default validation emits no E344 and the strict diagnostic points to the
attribution turn.
The same policy/location contract covers first-turn self-completion (E351) and
consumed interruption reuse (E352). Paired E352 specimens verify that a turn
can consume an earlier interruption and then issue a new one with its own
terminator, while an extra completion cannot reuse either consumed interruption.
The validator owns one per-speaker history: map occupancy establishes a prior
turn, and non-copyable interruption tokens are issued only from typed `+/.`
terminators. There is no second last-seen map or unused utterance index stack.
An other-completion (`++`) needs no trailing-off turn before it (E354 was
retired on 2026-12-02: `++` also marks latching), so the E353 page holds its
trailing-off, complete and CA-unterminated predecessors as controls.
An `@Birth of` header with no date is not an allowed-empty boundary: it is
empty header content, refused by E553 like every other colon-bearing header
written empty (an unknown birth date is written by omitting the header).
`empty_birth_header_spec_keeps_its_participant_and_is_refused` in
`talkbank-parser-tests/tests/integration/validation_corpus.rs` requires the
parsed model to keep a `Header::EmptyContent` naming the participant, never a
`Header::Birth` with a fabricated or empty date and never a dropped header,
and requires validation to report exactly E553, rather than inferring the
outcome from one error code alone.
CA delimiter traversal uses the shared `ContentStructure` walk and typed
`WordRef::words` ordering rather than separate main-tier/bracketed variant
lists. The delimiter policy covers replacement targets as well.
E230's paired replacement specimens retain this policy despite CHECK's opposite
results. Source analysis traces CHECK's duplicate scan of replacement text:
once inside its bracket token and once after re-entry into the target words.
The [authoritative CHECK assessment](../architecture/errors-and-validation/check-parity-audit.md)
defines adjudication policy and completion; this chapter records test mechanics.
Underline traversal remains
separate because it requires leaf marker payloads that this view does not carry.
Word validation also uses one structural dispatcher at every depth, establishing
each item's annotation-selected language scope before validating its payload.
Replaced words retain their own validation rather than being flattened. Group
and retrace payloads provide enclosed content infallibly.
The E542/E546 specimens also exercise typed unsupported header values. Header
dispatch selects `Unsupported` once and passes its payload to the diagnostic
reporter; reporters do not reclassify an already-selected enum. Valid and absent
values remain distinct from unsupported text, which is preserved for roundtrip.
E546's absent-field/comma-only pair proves that distinction through the parsed
`Option<SesValue>`, not just diagnostic presence. CHECK source review explains
its different token-list policy: commas and whitespace are skipped, so a field
containing only separators has no token to reject. This is distinct from the
duplicate-traversal execution defect in the CA example above.
E725's complete two-word control and final-source-word deletion cover the
opposite cardinality direction from its original example. The deletion reports
E725 and the independent main-to-model count error E733, not E737: an absent
source word cannot be compared with reconstructed text. This is a reachable
absence guard, not a candidate for removal based on clean-input coverage.
E256's shortening mutations place each curly single quote inside a larger CST
error region. The generated CST and stage observations pin recovery's specific
E256 report; only the legal shortening control is byte-exact. Current CHECK's
runtime results and `isBadQuotes` source path agree on the character-validity
policy without serving as Chatter's parsing architecture.
E220's adjacent-fault specimens additionally keep digit validation independent
of quote recovery. CHECK's three-byte quote advance plus its loop increment
skips the following byte: it misses the digit in `hello’3`, but catches it in
`hello’x3`. Chatter reports E256 and E220 in both. This source-derived mutation
family records an execution defect rather than treating CHECK silence as a
new legal language context.
The E761 subtype pair changes one character in the universal dependency head
while retaining a multi-part subtype. Its contract inspects the typed relation
and checks the diagnostic's triple, separated head, severity and tier span.
CHECK accepts both; that observation does not redefine the stricter UD rule.

The canonical `incremental_corpus` family compares producer-owned revisions
against cold parsing across the finite reference and diagnostic populations,
including complete deletion and restoration. Both models (including spans) and
ordered diagnostics must match. A separate raw-tree misuse witness retains
the range-refusal boundary: an unedited stale tree is not a revision proof.
Three small reference files additionally supply a finite typing/backspacing
sweep: clitics/compounds, Unicode IPA and multiline continuation. Every UTF-8
character boundary is visited in both directions through the revision owner.
Each partial buffer must match a cold parse in model and ordered diagnostics,
retain its exact source, and avoid internal-tool errors. Partial buffers are
not asserted valid, nor are observed diagnostic codes promoted into goldens.
The complete references remain the controls; no production-corpus scan is used.
An interior-edit deck uses the MOR/GRA, PHO-grouping and SIN-grouping references.
Parsed dependent-tier content spans select each Unicode scalar for deletion,
followed immediately by restoration. The rest of the document stays present,
exercising a different incremental-recovery shape from prefix typing. Each
revision must match the cold model and ordered diagnostics; restoration must
recover the complete original model without residual diagnostics. The deck
includes diagnosed and undiagnosed edits, but does not assert that every
undiagnosed edit is semantically valid CHAT or invent new diagnostic goldens.
The same comparison owner exercises identity-header edits selected from parsed
`@Participants`, `@Languages` and `@ID` spans. Multilingual speaker metadata and
Portuguese participant names supply separators, identifier boundaries and
multibyte text; deleting header prefix/newline characters keeps following speech
in place. Every edit is restored before the next deletion. These contracts
test editor recovery consistency, not a separate parser or a new CHAT policy.
Main-tier spans are exercised through that same owner using the nested-group,
retrace/replacement and timing-bullet references. Interior mutations keep later
speech and dependent tiers present, including when a deleted prefix or newline
changes their grammatical attachment. Model/spans and ordered diagnostics must
match a cold parse, and restoration must remove all transient recovery.
The LSP consumes the same revision owner; its focused tests cover editor
changes and source-bound diagnostic presentation. Its manual phase benchmark
measures edit, parse, and lowering together through that same transition.

### Standalone test inputs

Chatter's test suite and release gates run from its own checkout with the
ordinary build and test tools. Use Chatter-authored examples in the spec and
reference corpora. When a production or upstream case exposes a gap, find the
rule, author the smallest equivalent case with synthetic text and metadata,
and record its expected result. Preserve the original as evidence outside
Chatter. An operator's independent comparison on other data stays outside
the test suite.

The re2c integration target resolves its reference corpus and authored
specifications and fixtures from the selected Chatter checkout. The former
ignored divergence sampler was removed because it opened transcripts from a
sibling checkout. The reference equivalence and authored error-parity tests
provide repeatable comparisons from local inputs.

```mermaid
flowchart LR
    found[Observation from a report or comparison] --> rule[Adjudicate the CHAT rule]
    rule --> authored[Author a synthetic spec or reference case]
    authored --> engines[Run both parser backends]
    found --> receipt[Preserve original evidence separately]
```

### Retired external corpus

`TalkBank/testchat` belongs to the retired Java Chatter workflow. Do not use it
as the current Rust Chatter conformance target, update it for new rules, or
infer validity from its `good`, `bad` or `check-good` directories. Preserve it
as historical evidence, not an executable authority.

Current expectations belong in the example directories
(`spec/rules/`, `spec/notation/`, `spec/gallery/`) and `corpus/reference/`,
with reviewed claims. If an
old example exposes a missing case, adjudicate it against current rules and
promote the justified case into those canonical sources; do not copy its old
good/bad label as the expected verdict. This policy does not claim the current
finite corpus is already complete or that the external repository is archived.

The recursive validation-event test uses owned root/nested copies of a
canonical error spec and checks both paths and diagnostics. It does not
depend on a developer's external corpus and never silently skips.

### Corpus-backed contracts

E541's clock-boundary family pairs valid two-/three-component start times with
single-component overflows and a bare-seconds shape; five of its values are
ones CHECK rejects. Time-start assessment
uses the shared clock-range predicate as well as shape admission and issues a
borrowed refusal capability; the E541 renderer cannot accept unassessed text.
Invalid parsed values remain available for byte-exact roundtrip, rather than
being discarded or relabeled as syntactic recovery.

E540 duration assessment likewise issues a borrowed refusal before diagnostic
rendering. Its canonical duration examples exercise unsupported values, shape
refusals, clock bounds and legal controls through header-only validation and
JSON roundtrip. The numeric-boundary deck checks both malformed semicolon
endpoints and surplus clock fields: neither may be discarded to recover a valid
prefix, and serialization must preserve the original spelling and findings. A
separate public-model boundary check confirms that neither the duration
constructor nor the JSON wire can build an empty duration: an empty time
header is `Header::EmptyContent`, refused as E553.

The E537/E538/E539 vocabulary families enumerate supported `@Number`,
`@Recording Quality` and `@Transcription` tokens, alongside near-miss numeric,
case and punctuation variants. Controls are diagnostic-free; malformed values
are preserved byte-exactly and refused during validation. CHECK rejects eight
of the nine mutations with code 11, but accepts `eye-dialect`, which Chatter's
existing exact-token rule rejects. Exhausting these vocabularies improves their
parse/serialization coverage; it does not exhaust header recovery states.

E546's SES vocabulary control exercises every declared ethnicity and all four
socioeconomic codes through real `@ID` headers. Component substitutions and
deletions retain the comma, separating unknown vocabulary from missing parts.
Both unknown components are rejected by CHECK (144) and Chatter (E546);
the incomplete pairs are an existing stricter Chatter boundary. A separate
space-delimited control records accepted normalization to comma, not byte-exact
roundtrip. This family adds measured source coverage in SES classification
and serialization without changing the implementation or denominator.

E246's lengthening-category matrix pairs two and three colons in ordinary
words, fillers and phonetic `@u` fillers. All six parse without diagnostics
and roundtrip byte-exactly. CHECK (21-Sep-2026) rejects only the three-colon
ordinary filler with code 48. Preserve this shape-specific difference rather
than imposing CHECK's category-dependent colon limit on Chatter's existing
repeated-lengthening rule. These examples improve the finite behavioral
inventory but added no line, region or branch coverage in the measured run.

E209's CA-shortening pairs contrast a single `(ab)` with adjacent `(a)(b)`,
both directly and inside a replacement annotation. All four parse and roundtrip
byte-exactly. Only the single-shortening shapes normalize to CA omissions;
the double-shortening variants reach E209, including replacement-specific
spoken-content validation. CHECK accepts all four, so these are coverage
witnesses for an existing behavior difference, not a CHECK-parity gain.

E203's embedded-marker mutations reuse its legal shortening controls. Inserting
two markers inside a shortening, or inserting one inside a word that already
has a valid outer suffix, reaches the model's repeated-marker recovery check.
Both malformed sources produce parse E316 and validation E203; CHECK rejects
both too. An undeclared outer suffix and an embedded marker are different
producer states: coverage of one does not justify deleting recovery for the other.

E243's word-control family inserts U+0007, U+007F and U+0085 into a printable
word control. Bell is rejected during parsing; delete and next-line controls
are retained and rejected during validation as well. U+0085 witnesses the
word-whitespace validation path directly from CHAT source, so that path must
not be dismissed as requiring synthetic model construction. CHECK's acceptance
of the latter two variants is recorded separately from Chatter's validity rule.

E342's empty-scoped-content pairs remove the sole word from a retraced or
explained group while preserving subsequent speech. They pin E342 recovery
and the empty retrace's additional E378. Source emptiness must not be confused
with an empty model collection: these cases do not demonstrate the serializer's
empty `BracketedContent` path, which remains a separate coverage residual.

The E305 bullet-retention specimens separately assert timing preservation:
internal plus terminal bullets, consecutive bullets without a terminator, and
an internal bullet immediately before a terminator. The regression checks each
model position and byte-exact serialization even for the invalid specimen.
Lowering installs the grammar-owned terminal slot first; fallback extraction
transfers at most one owned bullet only when no terminator or terminal bullet
already establishes the boundary. A non-bullet tail is returned unchanged.
CHECK's separate error 73 for empty inter-bullet scopes is not adjudicated by
these E305 claims; preserving evidence is not certification of every rule.
Additional paired controls isolate `multi` versus `multiple` options (both
unsupported E534 in Chatter), explicit `0` between timing scopes, and a leading
bullet. The CHECK witness for a bracket-first code does not establish parity
for these bullet-specific paths; keep each observation tied to its shape.

E770 covers the leading-bullet shape. Its canonical contract checks exact
diagnostic counts and original bullet spans, nested retrace traversal, explicit
zero/event/pause controls, linker non-material, and recovery uncertainty.
The state machine distinguishes awaiting material, established material and
unknown preceding material after main-tier recovery. It does not reset after
each bullet or implement the separate inter-bullet option policy. The invalid
leading-bullet retrace also roundtrips byte-exactly: the container's first/rest
split owns separators, and a bullet leaf adds no leading space of its own.
The recovered stray-bracket example retains its parse refusal and is excluded
from byte-exact roundtrip claims.

The E305 timed-terminator specs pair the media-bullets reference with
two source-bound single-token deletions. They retain dependent-tier timing,
pictures and continuation text. Both mutations parse cleanly but fail the
missing-terminator validation rule; they also exercise terminal-bullet extraction
at the parse-to-model boundary. A runtime-tool contract checks that the promoted
fixtures are byte-identical to the admitted seed and its generated deletions.
This provenance check is separate from the canonical fixture runner's claims.

The repetition-recovery E375 specs intentionally combine retired `[x N]`
notation with missing terminators, with and without spoken material. They
complement single-fault cases; their claims do not imply a particular CST
recovery location or a new coverage gain. Keep observed recovery and intended
validity separate when promoting mutation candidates.

E330's free-text recovery specs retain a shared `%eng`/`%com`/`%xnote` control
and bare-bullet-opener mutations in each dispatch family, now claimed
`subsumed_by` E316. Their typed clean/recovered test cases distinguish valid
roundtrip from refusal evidence: a damaged tier reports exactly one E316, at
the first stray U+0015, and no E330, in both backends; it becomes the
`UnreadableText` marker in its own slot (never an empty tier or E756), and
its healthy siblings are preserved. The backend-agreement test
(`unreadable_text_bodies_agree_across_backends`) holds both backends to the
same model and diagnostic multiset on `%com`, `%eng` and `%xmod`. These
witnesses do not justify removing other recovery arms.

Disk validation obtains its named context from `StoredTranscript`, not the
argument's Unicode spelling. `StoredNameResolver` reuses directory snapshots
within a run and invalidates them when the directory timestamp changes;
resolution failures are explicit I/O failures, never anonymous validation.
The snapshot is retained through map-entry ownership, with no fallible second
lookup. Canonical media-control bytes also exercise directory-entry admission,
snapshot refresh after a rename, missing-name refusals, and symlink identity.
The symlink test checks the link's own basename, not its target's name. Linux
additionally exercises non-UTF-8 filesystem names; normalization-sensitive
filesystems must refuse nonexistent aliases rather than inventing a match.
CLI filesystem tests compare NFC and NFD aliases with directory traversal on
normalization-insensitive filesystems. They also verify that fixing content
does not rename a file or normalize a media URL.

The W109 catalog uses generated, source-bound `MediaHeaderNode` fields to
admit one clean filename token. Public callers resolve a `FixFinding` issued
by `FixDiagnosis`, which owns the actual parse, findings, policy and transcript
name. The internal `catalog_fix` resolver is not a public independent
diagnostic/CST API. Selection consumes that diagnosis and cannot accept findings
from another owner. Missing source ownership refuses planning, while changed
output still undergoes verification. Its private header-edit capability does not
license arbitrary header edits or recovered headers. Canonical corpus tests
compare the repaired bytes with the authored NFC control, then revalidate
under the same transcript identity: a remaining file-only warning is expected
when the stored basename still needs normalization.

The E241 partial-recovery example tests fixing a clean first utterance while
preserving malformed morphology in a separately owned second utterance. The
CLI contract checks both parse-health states before expecting a repair. An
unstructured following main-tier fragment may instead taint the enclosing
domain; its refusal control requires unchanged bytes. Apparent line boundaries
do not authorize a narrower recovery domain or a guessed repair.

E604's authored controls place an ordinary dependent tier before a continued
GRA tier, with an independent expected-output control. The catalog locates
the unique complete GRA node inside the typed utterance; it does not assume
physical adjacency or treat the intervening tier specially. Multiple GRA nodes
refuse selection. The CLI verifies explicit semantic opt-in and byte preservation.
Missing participant/role/language facts never produce guessed proposals; the
canonical diagnostic sweep retains refusal witnesses for reachable cases.
The E306 empty-content control contains a grammar-recovered missing node;
its diagnostic does not authorize deletion of the recovered main tier.
The separator-only E306 specs supply a cleanly parsed semantic-invalidity
counterpart. Deletion remains an explicit semantic choice and is proposed only
when the complete source-bound utterance is exactly its main tier. An attached
dependent tier refuses the proposal, preserving its content and ownership;
`%com` is an ordinary dependent tier here, not a special diagnostic channel.
The repair contract checks the exact main-tier range, successful admission for
the isolated turn, and diagnostic-free parsing after that turn is removed.

W109's named canonical specs cover media-only, transcript-only and both-side
Unicode normalization, canonical controls, identical-decomposed warnings, and a real
filename mismatch after normalization. The diagnostic contract consumes the
manifest's authored transcript identity, not the generated storage filename,
and checks side-specific advice and unchanged CHAT serialization. Explicit
comparison outcomes rule out a warning with no noncanonical side.

The E307 speaker examples separate the ASCII rule, which holds wherever a
code appears, from the eight-character limit, which holds only for the speaker
of a main tier. An accented code is refused for its character alone, so a
multibyte character never also counts toward a length. Every E307 example is
held to CLAN CHECK by `just examples-check`: CHECK stops on a main-tier name
over eight characters and accepts a longer code that is only declared.

The E243 punctuation specs pair valid CHAT controls with deliberate mutations:
Unicode ellipses and standalone slash words, including nested and replacement
positions. Their shared boundary contract checks exact diagnostic multiplicity,
source spans and unchanged serialization. The slash controls retain repetition
annotations and free-text `%com:` slashes, so a broad slash ban cannot satisfy
the contract. CHECK observations establish rejection, not diagnostic-count
identity: Chatter reports each invalid word once.

The canonical parse, fragment, incremental, validation and roundtrip families
exercise source-preserving document/header dispatch and participant/media lowering.
The scalar/text family and three single-value option headers use generated
associated payload projections too. Existing valid and malformed header specs
exercise those entry points across full-file, fragment and incremental APIs;
the shared reader retains missing/error/absent and range-refusal handling.
Participant/value headers use the same source reader with a generated
speaker-kind constraint and named admitted fields. Canonical fragments retain
their recovery diagnostics. The reader still refuses on the speaker before
attempting the value; semantic date/language checks remain separate from source
admission.
Comment bodies also retain generated association through admission, with
non-present content still retained as an Unknown header. Their bullet-text
adapter is an explicitly separate boundary; source binding does not license
discarding its recovery segments. There is no unbound `HeaderSite` constructor.
Media filename/type/status and whitespace-before-comma specimens retain their
diagnostics and typed payloads through full-file, fragment and incremental APIs;
source-bound payload reads do not replace recovery or filename admission.
The media-field deletion specimens in E342 and E535 distinguish source
association from lexical admission: a present, zero-width generic media value
can reach an `Unsupported` model variant without a parse diagnostic. An omitted
optional status and an empty status introduced by a comma are different states.
Keep both their authored controls and mutations; neither a typed CST identity
nor absence of MISSING recovery proves a nonempty, supported value. CHECK's
token-skipping policy is documented separately from Chatter's validity policy
in the E535/E536 reference pages.

The E303 multiword-header control/deletion pair also guards the structural
MISSING-tab route. The generated `header_sep` slot proves which token is
missing, permitting E303 instead of generic E342 without guessing from ERROR
text. The backstop retains other missing-token diagnostics and does not treat
the recovered, separator-inserting serialization as valid authored CHAT.
The companion `@Tape Location` pair instead produces a whole ERROR header:
the same missing-separator policy needs both shapes, not a fixture assumption
that every malformed header receives an identical CST.

Underline validation consumes `ContentStructure` throughout. Its leaf view
retains opening/closing identity and optional source span, while group/retrace
variants carry their contents without an optional-container check. Existing
E356/E357 specimens cover word-internal, nested standalone and replacement-target
markers; their canonical contract additionally checks the exact authored marker
span in each unmatched diagnostic. These are pairing/location policy tests, not
tests that duplicate the structural invariant enforced by the enum variants.

Prefix-marker diagnostics similarly require an admitted illegal position,
rather than accepting a legal position and relying on a preceding boolean
check. E762/E763 specifications continue to own the position/language policy;
no fixture should be invented to reach a diagnostic description for a legal
position that the admitted type cannot represent.

The E763 language-header deletion deck guards against treating unresolved
language as "no language allows this", which would emit E763 alongside the
genuine missing-header E504 even with full local coverage. The admitted
language-refusal value requires at least one candidate and no permissive
candidate. The finite deck preserves both sides: missing evidence suppresses
only the language-specific diagnosis, while an explicit `@s:eng` word marker
still establishes that diagnosis without a file language header. Coverage
closure does not replace these policy counterexamples.
The ambiguous-language E763 pair additionally distinguishes `eng&heb` (one
permitting alternative) from `eng&fra` (neither permits the marker). Both parse
and roundtrip cleanly; only the second emits E763. Owned governing marks
dispatch their actual marked payload directly to the borrowed resolver, leaving
the utterance-default variant on its separate no-marker path rather than
reclassifying an already matched value. Borrowed internal marks retain the
word's diagnostic location at the same admission edge as owned public marks;
validation, metadata and language-switch normalization cannot supply a second
word to relocate a selected marker. Both representations use the same private
state shape and resolver, with no clone for a borrowed word-level marker.

Overlap points carry their own location and their utterance's location,
speaker and bullet, copied once when the overlap relation collects them
([Overlap Pairing](../architecture/overlap-pairing.md)). Diagnostics point at
the marker. The relation's two decision tables
(`overlap_relation_from_source.rs`) state, per row, each opening's evidence,
preference or reason, each end's closure or fault, the exact diagnostics, and
that every overlap diagnostic's span is its marker; they replaced seven
group-count tests and two corpus tests that pinned E347 multiplicity and
utterance spans. Lexical controls that exhibit a lone overlap marker state
its W347 or E348 verdict; `beyond_overlap_pairing_warnings` lets a control about
something else require that nothing beyond those warnings fires.

Existing participant recovery specs remain the witnesses for missing speaker
placeholders and doubled-comma ERROR groups; source association does not justify
removing them. Generator reconstruction tests separately verify source-bound
choices, groups, extras and ERROR-root extraction against real parsed trees.

Conformance inventory admission distinguishes generated positional carriers
from generic runtime wrappers by their declared shape, not a `Children` name
suffix. A carrier or choice may declare the tree lifetime followed by the
defaulted range-phase and kind-proof axes, and is inspected as `X<'tree>`, the
reading the dispatch produces; any other generics are refused, never skipped.
The boundary regression also retains collision-suffixed carrier names. This
generator-input check is not a new CHAT specimen or a canonical coverage gain.

The authored `edge-cases/bracketed-content-combinations.cha` reference combines
existing constructs inside groups, including annotated and retraced quotations.
It is not a new production attestation. It exercises both serialization and
generic transform consumers; cross-parser semantic comparison additionally
guards marker attachment and ordering. Parser admission checks separately
ensure quotation markers do not consume word replacements or tier-level codes.
The same fixture includes an internal timing bullet and a nested replacement.

The same refusing-sink contract also runs over every canonical error-spec
fixture, including its recovered model. These outputs are not treated as valid
CHAT or as byte-exact reconstructions of invalid source. The contract checks
only prefix preservation and immediate error propagation at every actual write
boundary, with separate witnesses for clean and recovered parsing. Existing
spec claims and roundtrip observations remain the semantic authorities.

The canonical validation-proof workflow exercises accepted and rejected models
from both reference and error-spec fixtures. Accepted proofs serialize to the
same CHAT and JSON as their payloads; neither wire format carries validation
authority. JSON-decoded utterances retain unknown parser provenance and cannot
be admitted merely because the original model was accepted. Consuming a proof
before editing preserves the content, while consuming a rejection makes that
content available for repair. Rejection presentation retains all diagnostics
and distinguishes incomplete parsing from ordinary model-validation failure.
These are model-boundary contracts, not permission to ignore source parsing
diagnostics in a file pipeline.

Accepted-proof CHAT output and rejected-model diagnostic presentation also
pass through the one-way refusing sink. Each observed write boundary is refused
once; the formatter must stop immediately and preserve the accepted prefix.
Canonical specs supply separate witnesses for accepted models, ordinary model
rejections and incomplete parsing. This tests fallible reporting without
turning any rejected model into a valid transcript.

`reference_serialization_propagates_every_writer_refusal` parses each reference
file and records its normal serialization writes. It then refuses each observed
write boundary once, requiring error propagation and preservation of the
already-accepted output prefix. A refused sink cannot resume writing. This is
reference-backed output-boundary coverage, not an invalid-CHAT golden corpus or
evidence of operating-system I/O behavior; spelling and semantic preservation
remain the responsibility of the independent roundtrip checks.
The same parsed references also exercise the public `Line` writer for both
header and utterance variants. Its output must equal the owned payload's
serialization and propagate every observed refusal. This checks enum dispatch
that whole-document writing may bypass, without another corpus parse pass.

The CA `overlaps` reference pins the public utterance-item overlap queries to
authored item positions: opening and closing, top and bottom, indexed and plain,
plus lexical negative controls. Attached closing marks in `b⌉` and `h⌋` remain
inside their words and do not make the enclosing word a standalone overlap
item. The contract checks those retained word-content markers separately;
classification must respect the model's structural level.

The missing-`@End` spec supplies a real zero-width EOF diagnostic with and
without a final newline. Display enrichment must retain its exact source span
and the source index's EOF line/column, rather than treating EOF as out of bounds
and moving the caret to a previous byte. The corpus-wide coordinate contract
also admits EOF when independently counting source newlines and byte columns.
Deleting that spec document through the incremental revision API supplies the
adjacent empty-editor-buffer case. Parsing and validation must still report
diagnostics; enrichment with an empty source index must preserve their complete
serialized payload rather than inventing coordinates or display context.
Before enrichment, the spec-wide diagnostic contract also admits every source
label through checked source-location construction and verifies UTF-8 boundaries.
Display-relative labels are checked separately against the resulting context;
passing that display check alone would not establish valid producer coordinates.

Compound word content delegates output to its typed marker's writer rather
than duplicating the delimiter. Reference word-wire and output-refusal contracts
check its spelling, preserved spans and propagation of sink failure.

The word-root carrier contract uses four existing reference files and the E203
repeated-form specimen. It admits selected root ranges while retaining the
compiled kind proof, requires witnesses for all five positions and checks
canonical source slices through repeated reads. Equal-text foreign parses
cannot supply the owner. Counted admission and transient carrier sizes are
reported separately; they establish neither peak memory nor a speedup. The
word spelling/JSON, fragment, replacement and WOR workflows retain their own
semantic and recovery assertions after this internal transition.

The MOR carrier contract uses the existing morphology/grammar and
clitics-and-compounds references. Word POS/pipe/lemma and zero/nonzero feature
lists retain compiled kind and source ownership; feature hyphen/value fields
retain their own readable slices. Counts distinguish word-root admission from
each feature's two-position admission, including the additional delimiter
checks. Inline word/feature and repeated-element layouts are reported, not
heap/peak-memory or throughput. Existing fragment, clitic, lexical-recovery and
document semantics remain independently checked; this finite carrier sample
does not certify every recovery state or supported platform.

The reference group traversal also checks the public bracket-content writer
directly, apart from each enclosing group's spacing and decoration. Existing
grouped actions and annotations supply its inputs; every observed write can
refuse without losing the accepted prefix. The word-wire traversal attaches
caller-owned alignment IDs to parsed words and requires JSON to change only
the `word_id` field. Source spans, raw/cleaned spelling and CHAT output remain
unchanged; JSON reconstruction retains the ID without inventing source spans.
The spec writer traversal applies the direct group-content sink contract to
both parse-clean and recovered models and requires witnesses for each. It uses
only parser-produced groups, including nested groups. Successful serialization
does not certify recovery as valid or make its output an expected repaired file.
The grouped-content reference distinguishes bare `0` from `0 [=! points]`
through typed action variants. The nested E342 scope pair deletes only the
inner annotation from its legal control. That deletion yields a whole-tier
ERROR and E316, not a retained inner group with a MISSING slot; its subsumption
claim prevents reconstructing narrower structure merely to emit E342.

The `1082` reference's `cm|cm` and `punct|‡` morphology items exercise the
public punctuation-counting classification alongside lexical negative controls.
They remain real MOR/GRA chunks: the contract counts every main word,
post-clitic and terminator and compares that total with the authored GRA tier.
This counting classification is not permission to discard punctuation during
alignment. These witnesses do not establish coverage of the helper's older
`beg` and `end` spellings.

The scoped-annotation display contract traverses both canonical populations
through `ContentStructure::walk`, including nested and replaced annotations.
It requires diagnostic `Display` to agree with CHAT serialization and propagates
every observed writer refusal through the same irreversible sink state. This
exercises a separate formatting boundary without inventing AST values or
mistaking a recovered model's printable annotations for valid source.

The reference non-word-display contract exercises all thirteen non-word leaf
adapters exposed by the canonical content traversal: other-speaker spoken events,
long-feature beginnings/endings, nonvocal beginnings/endings/simple markers,
separators, sound events, pauses, actions, overlap points, freecodes and internal
timing bullets. Word and replacement display retain their separate contracts;
underline markers do not offer a standalone `Display` adapter.
The canonical content traversal supplies parsed values, including nested content,
without alignment-domain filtering. Every adapter requires a reference witness;
its standalone `Display` must agree with `WriteChat`, and both must propagate
each observed sink refusal without writing after rejection. The existing
irreversible writer state owns that refusal check. Reference roundtrips remain
the independent spelling contract; adapter agreement alone is not a golden
spelling oracle or evidence that every supported content type was exercised.

The authored `word/pos-hint-vocabulary.cha` reference covers transcriber `$POS`
hints. A parsed-reference test pins the public CLAN-to-UD helper's conservative
mapping, including proper-noun refinement and unknown-tag refusal. These are
API compatibility expectations, not automatic linguistic gold annotations or
evidence that every downstream tagger uses this helper. The direct API tests
retain boundary inputs, such as an empty tag, that do not require CHAT fixtures.

Language-metadata queries use the language-switching reference, E504's
missing-header spec, and E249's bilingual control and context mutations.
They pin counts, switching decisions and unresolved-word
counts through completed immutable `DocumentLanguages` observations, without
changing CHAT text or language declarations. Private constructors and input
borrows exclude pending payloads, unrelated cached fields and concurrent model
edits. The tests retain exact semantic decisions over the actual source words. The single-word ambiguous reference
control distinguishes ambiguity itself from switching between separate words.
The E249 variants remove the declaration, remove its secondary member, or
replace the secondary precode with an undeclared language. Ordinary words may
still inherit a precode while bare shortcuts remain explicitly unresolved;
metadata computation must not invent an alternate language or repair headers.
The language resolver uses one ordered classification for a borrowed alternate,
missing alternate, tertiary or undeclared language. Whole-document source
contracts retain actual shortcut decisions and declaration failures.
`ValidationContextBuilder::build()` consumes configuration before the frozen
context reaches validation. File facts have private fields and a derived default.
The old copy-on-write configuration matrix and unavailable-language forwarding
test are retired. Compiler controls challenge phase access, private ownership,
checked declaration input and the consumed builder. The JSON boundary retains
actual empty and absent declarations, with the concrete E507 finding.
Switch-method fixtures retain the whole parsed document and borrow its actual
main tier and declaration. Seven cases avoid reconstructing separate language
vectors and defaults beside their source. Mixed-language rewrite fixtures retain
completed validation through the consuming edit transition. Their independent
before/after snapshots still observe the real mutation's semantic behavior.

Spec diagnostics also exercise fragment-coordinate projection through single,
vector and inline-batch sink delivery. Primary and secondary document spans
must use the same clipped projection; snippet text and snippet-relative spans
remain unchanged. These checks retain the diagnostic's code, message and other
payload rather than treating a rendered string as the golden authority.
Forward/inverse document-rebasing tests derive cached coordinates from actual
spec sources, require those caches to be cleared on translation, and preserve
the documented dummy-span policy for unlocated diagnostics.
For confirmed non-dummy source ranges with retained context, the suite also
constructs a fresh excerpt and checks snippet-relative span, source line offset,
unchanged found/expected evidence and JSON roundtrip. The public excerpt helper
returns a typed error for invalid source slices, then uses `FragmentSource` to
admit snippet coordinate capacity. Reference-derived Unicode controls distinguish
valid whole-scalar and zero-width ranges from reversed, out-of-source and
split-scalar ranges. No empty excerpt is fabricated on refusal. These controls
do not allocate oversized source buffers or certify reconstructed contexts.

The JSON word boundary has a separate suffix contract: serialize a parsed
reference word, append a dangling or repeated `@` to only its wire spelling,
then deserialize and validate. A dangling marker requires E202; a repeated
marker requires E203 without an additional E202. The unchanged spelling is the
control. These intentionally inconsistent imports carry no parser provenance;
they justify retaining model guards, not claiming that CHAT parsing produces
those states or treating arbitrary constructed ASTs as CHAT goldens.
The legal E203 shortening/form-marker seed adds explicit payload controls:
unchanged suffix, a `$` part-of-speech tail, invalid trailing text, a repeated
marker and a missing payload. These assertions concern E202/E203 only; excluding
a part-of-speech tail from the form-marker rule does not certify consistency of
the remaining imported fields.
The validator classifies raw marker suffixes into absent, missing, repeated and
single states. Only the single state proceeds to payload checks, so repeated or
missing markers cannot fall through to a second classification. A single suffix
contains no further `@`; downstream checks do not repeat that impossible case.
This is validator-input admission, not a new claim of parser provenance.
Raw spelling and typed suffix metadata are not yet one admitted value: public
deserialization and recovery mutation can make them disagree, while CHAT output
uses the typed fields. The existing prefix comparison must not be deleted based
on clean-parser invariants. A mismatching import's current diagnostic behavior
is not an approved consistency policy; boundary hardening must distinguish
retained recovery spelling from an admitted typed word before reconciling them.
The same parsed lexical seed supplies JSON shortening controls: balanced text,
an unmatched closing parenthesis, and a closing-then-opening sequence. The last
must retain both errors instead of allowing equal totals to hide invalid order.
The validator's nonnegative nesting depth is bounded by traversed source bytes;
checked closing transitions leave zero depth on refusal without underflow.
An independent lexical-content import places U+0015 inside the seed's serialized
text element as well as its raw spelling. Decoding must derive cleaned text from
that element, retain absent timing metadata, and report the illegal lexical
bullet. The unchanged seed has no illegal-character diagnostic. This is a wire
boundary control, not a CHAT timing-bullet specimen or parser-reachability claim.
The E525 model-boundary control starts from an imported spec-derived model and
varies optional recovery metadata. Its unsupported-header producer retains a
reason but supplies no correction; validation owns the E525 report. Removing
the imported reason must not invent parser evidence. Explicit caller advice
following the spec's `@Comment` policy must survive validation; absent advice
uses the manual reference. These metadata variants are not new CHAT goldens.
The CA-omission import contract starts with E212's legal normalized omission,
then deletes its content or substitutes/appends typed shortening and compound
components from existing E212/E232 specimens. Both construction policies must
admit the untouched control as Constructed, never parser-backed Clean, and
reject each malformed draft with E212 without silently normalizing it. JSON
replay preserves the edited structure and supplies no parse provenance; failed
construction leaves provenance Unknown. These are editable-model workflow
checks, not claims that the parser can produce the malformed omission shapes.
Retrace import controls instead leave the serialized model unchanged: E370,
E377 and E378 specimens are parsed, encoded and decoded. Located diagnostics
must retain source labels; imported models must report the same violations,
messages and advice without inventing labels at byte zero. Missing source
coordinates are not permission to suppress the semantic violation. These
checks exercise both literal and constructed diagnostic-message paths.
The legal E315 underline specimens also supply incomplete editor buffers:
exact source prefixes end after either marker's lead byte or its complete pair.
A lone lead at EOF requires one E315 at that byte; the complete pair does not.
The parser may report other errors for the unfinished document. These lexical
boundary assertions neither suppress that recovery nor declare the prefix valid.
CA quotation controls exercise omitted ordinary terminators under explicit
strict-linker selection. The quotation-follows chain remains valid, as does a
quotation-precedes chain with its explicit ending, and removing only that ending
leaves bare quoted lines, which are legal (E346 was retired on 2026-12-02).
Reference semantic-diff contracts exercise both vector-backed document lines
and small-vector-backed word content. Both storage adapters share one borrowed
slice comparison: shared elements precede a tail difference, and equal lengths
produce no tail. Bounded reports preserve the same difference prefix and restore
the caller's path and source context; storage choice does not own a second policy.
Reference-backed judgment prompt tests continue the sampling/context workflow
through transport-neutral rendering without a network call. English and Chinese
samples preserve speaker order, utterance numbering and Unicode; absent context
stays explicitly unknown. Authored sidecar ages exercise both sides of the
18-, 36- and 72-month prompt-hint boundaries. These approximate hints and labels
are input controls, not demographic, consent or speaker-identity findings.
The advisory-response workflow uses speaker codes sampled from the reference
model and explicitly authored responses. Even confidence 1.0 returns a pending
human-review proposal with model/endpoint/prompt provenance, never an applied
mapping or invented lexical score. Missing adult roles and a merge claim with
no adult are refused; all-drop advice invents no role. Shared adult-role
proposals retain deterministic numbered codes and labels. These controls do
not certify the advice as true or validate a live external model.
Transform lenient-parsing contracts use existing malformed morphology and
grammar-tier specs plus a primary-speech failure and clean reference control.
Suppressing generated-tier parse diagnostics must retain the recovered model
and its E600 alignment refusal; it cannot certify validity. Primary-speech
diagnostics remain visible, and clean strict/lenient results agree. These
controls include similarly named `%morx` and `%grax` E315 specimens:
their diagnostics must remain visible. Suppression is owned by a private typed
`Mor`/`Gra` view of the same parse, not by text-prefix matching. Only wholly
contained, located diagnostics may be suppressed; unknown or cross-tier spans
are retained. Continuation ownership comes from the parsed tier's full span,
not a second line scanner.

E347's authored overlap controls start with matching indexed speakers and
deliberately remove a marker pair or substitute an index. Unindexed orphan
controls pin the rule's exclusion, and a third speaker pins one-to-many
matching. The spec claims own diagnostic presence/absence; the relation's
decision tables check exact multiplicity and marker spans.
These are reviewed, finite mutations with retained valid controls, not goldens
inferred from whatever diagnostics the current implementation emits.

E756's namespace controls distinguish retained empty unsupported tiers from
intentional `%x` tiers. They assert the existing E605-over-E756 suppression
policy, Unicode-whitespace emptiness, optional payload presence, tier labels
and diagnostic spans. Unsupported-tier trimming may normalize whitespace;
the contract does not falsely promise byte-exact spelling for that case.

The options-based validation helper is exercised over parsed reference and
error-spec models at every `CheckLevel`, with and without strict
linkers. Its diagnostics and derived alignment state must match the
explicit rule-selected validator. `ParseValidateOptions::validation_policy`
admits either no validation phase or an explicit typed policy, shared by the
model helper and transform pipeline. Strict linkers alone remain parse-only;
alignment without validation is not a value the options can hold. An admitted policy is a request, not proof that
the document is valid; the separate accepted-document API owns that proof.

E243's Unicode boundary specs replace one scalar inside an otherwise unchanged
word. They retain ordinary high-BMP and supplementary-plane controls, all 66
noncharacters, every private-use range endpoint and the endpoints of CLAN's exemption
ranges. The diagnostic
contract checks retained word text, source spans and one error per rejected
word; a deduplicated error-code set alone would miss lost diagnostics. The
recorded U+10000 disagreement with CHECK does not override the independent
Chatter claim or turn one private-use parity fixture into universal parity.

Semantic-report contracts compare both reference documents and individual
parsed reference words. Word-level comparisons exercise nested content without
earlier document metadata deciding the first mismatch. They compare semantic
equality in both directions, preserve bounded report prefixes and source/path
context, and check zero, exact, spare and maximum capacity. The report budget
uses explicit Available, AtCapacity and Truncated states: filling the last slot
does not prove truncation until another difference is found. The original
display limit is derived from stored entries plus remaining capacity. These
are reporting-API contracts, not generated CHAT-validity goldens or a new
production-corpus differential-testing process.

Participant-map reports additionally compare unchanged conversation, overlap,
and speaker-metadata reference transcripts. They pin the first declared speaker
key, map length differences, both comparison directions, and report truncation
inside keys and values. Container traversal consumes paired borrowed entries
from zipped iterators, so an indexed lookup cannot silently abort an otherwise
complete comparison. Sequence tail differences remain reported after value
differences unless the report has actually been truncated.
Tuple projections additionally change each field independently, preserving
preceding fields so a later mismatch cannot hide behind an earlier refusal.
Participant equality is checked alongside report prefixes for changed map
lengths, keys and same-key metadata values. Metadata replacements come from
another parsed reference record with the same speaker key and preserve map
insertion order; these comparison projections are not modified-document
validity or source-origin certificates.
An authored speaker-removal workflow also parses the transformed reference CHAT
and pins the unmatched sequence tail in both comparison directions. Exact and
smaller report budgets preserve the full report's prefix; a filled budget alone
must not invent truncation. This is a report of an explicit operator transform,
not a speaker-identity inference.

The user-defined-tier reference contains authored labels around a legacy reader
length boundary and a longer descriptive `%xcommunicativefunction` label.
Validation and roundtrip tests must preserve their full labels and payloads;
acceptance by these tests is not itself a runtime CLAN CHECK observation.

Terminator classification uses canonical spellings of terminators parsed from
the reference corpus, comparing recovered typed meaning and requiring absent
source provenance for free-string conversion. Parsed content separators supply
the refusal cases. This complements file roundtripping without maintaining a
second hand-written inventory of terminator spellings in the test.

## Build artifact hygiene and runner choice

Both Cargo workspaces set `split-debuginfo = "off"` for development and test
profiles. This is a build configuration, not a promise about artifact counts,
startup time or performance on every platform. Existing artifacts may have
been produced with different settings.

Before changing runners or cleaning build output, distinguish compilation,
artifact discovery, process startup and test execution. Libtest's execution
time is not the total command time. Retain the selected source, compiler,
features, target, command and cold/warm state with a performance observation;
a historical benchmark is not a current universal budget or runner verdict.

The maintained recipes use Cargo. A runner change needs scoped evidence for
discovery, failure reporting, prerequisites, isolation and supported platforms,
not just a faster small-suite result. One repaired concurrency bug does not
prove that all tests are independent of process or scheduling behavior.

Compare runners on the same source, compiled test population and worker count.
Keep compilation outside execution measurements and retain discovery overhead
in command timing. Include pure contracts, native adapter journeys and shared
fixture populations. A process-per-test runner initializes process-local
`OnceLock` caches separately for each test. Account for those source and model
constructions when comparing CPU and memory. Distinguish native maximum RSS
from a sampled sum of child-process RSS, which can count shared pages repeatedly.
Warm scoped runs and whole-workspace first-execution discovery establish
different platform observations.

Do not use blanket `cargo clean` as a routine diagnostic step. It deletes build
output and invalidates reusable binaries. Identify the exact target directory,
preserve required artifacts and receipts, and coordinate with active builds or
runs before deciding that removal is necessary. Source correctness and native
platform behavior still require their own checks; artifact cleanup proves neither.

## Exercise the owned behavior

Property tests must call the production operation whose contract they claim
to verify. A property test that copies a hashing algorithm instead of calling
the real cache-key function can pass with the real cache completely broken, and
the absence of sampled hash collisions is not a correctness property. Cache
coverage lives in the `cache_tests` integration module, which exercises the
real `CachePool` with temporary files, including independent paths, parser
identity, alignment mode, overwrites, and clearing.

## Regeneration must preserve unchanged outputs

The generators stage command output, publish changed bytes and prune obsolete
files only in their exclusively owned directories. Unchanged outputs should
retain bytes and modification times. This avoids invalidating consumers merely
because generation ran; it does not guarantee that generation or a subsequent
test command compiles nothing. `just regen` invokes compiled generators and a
schema-generation test, whose own artifacts and dependencies may need building.

For an intentional no-change verification, hold source inputs and tools fixed,
record the producer-owned output inventory before and after generation, and
compare path membership, bytes and modification times. Checking only the old
path list would miss newly created files. Separate expected additions/deletions
after a source change from unexpected churn on unchanged inputs. Preserve
unrelated work rather than resetting the checkout to obtain a clean comparison.
Use [Grammar Workflow](grammar-workflow.md) and [Spec Workflow](spec-workflow.md)
for the owning commands, dependencies and generated-output review. A successful
generation command does not itself prove artifact correctness or test success.

<a id="one-integration-binary-per-crate"></a>

## Test targets and name filters

Many regression modules share a target named `integration`, but this is not a
one-target-per-crate invariant. For example, `talkbank-parser-tests` also has
`parser_suite`, and the cache crate has separate runtime-boundary targets.
Inspect Cargo metadata or the package manifest rather than deriving a target
name from a source filename.

```bash
cargo test -p talkbank-parser-tests --test integration --locked -- --list
python3 scripts/run_focused_tests.py talkbank-parser-tests gem_merge_contracts:: --test integration
```

The first command builds if necessary and lists that target's test names; it
does not execute their assertions. The second selects the target and filters
its test names and requires at least one passing test. Use `--minimum N` for
a population with a known lower bound, or `--exact` with a full name from
the list. For library unit tests, pass `--lib` in place of `--test TARGET`.
The runner distinguishes Cargo failure from a successful invocation that
matched zero tests. It removes its temporary log after reporting the result.

Use `just test-merge` to run the source-bound merge, gem and transform suites
through that runner. Each suite must select and pass at least one test.
The transform suite groups draft repair, frontier decisions, metadata and
source-order placement under `transcript_merge_tests/`. The parent module
supplies shared fixtures and keeps the output provenance contracts.

## Test generation pipeline

Specs are the source of truth. Grammar corpus tests, the construct example
table and the local error pages are all **generated** from specs and are never
hand-edited. Error examples are not generated into anything: they are the
committed files under `spec/rules/`, `spec/notation/` and `spec/gallery/`.

Spec-tool registry fixtures share one TOML representation built from admitted
diagnostic-code spellings. In-memory tests use the registry parser directly.
Tests of file discovery and publication write those same bytes into their own
checkout and exercise the real loader.

The terminator-mutation tests admit each source once. They use the same
candidate bytes for comparison with the promoted E305 examples and for
restoring the deleted span.

```mermaid
flowchart LR
    rules["spec/rules/, spec/notation/, spec/gallery/<br/>(example files + claim tables)"]
    gen_docs["just spec-gen: docs/errors/"]
    harness["example harness<br/>(reads the files as they are)"]
    deck["example_fragments<br/>(each file's fragments through each public API)"]
    grammar["grammar/test/corpus/manual/<br/>(hand-maintained tree shapes)"]
    rules --> gen_docs
    rules --> harness
    rules --> deck
```

No example becomes a test function of its own: every example is a standalone
file the example harness (`example_specification`) judges against its page's
claim on both parsers, with no generated copy in between, and the
`example_fragments` deck feeds its valid files' fragments to the fragment
APIs. So adding an example adds data, never a test that would need its own
rubric. The grammar's own corpus is hand-maintained and pins tree shape only.

To add a valid-construct example, add a file and its `nothing` row under
`spec/notation/<construct>/`; to add an error example, add a file and its
claim row under `spec/rules/<CODE>/`. [Spec Workflow](spec-workflow.md) owns
those commands and writes each one out; they are not repeated here.

## Never-regress gates

These guard behaviour a successor cannot easily re-derive. Select the contracts
affected by a coherent change and reuse applicable retained results. They are
explicit verification tools, not automatic per-commit gates. The gate for any
candidate is CI on its `candidate/**` branch, which runs the whole suite on
Linux, macOS and Windows (see [CI and Release](ci-and-release.md#the-development-loop)).

**A red gate is a bug until proven otherwise**, never a test expectation to
quietly update. That cuts both ways: a diagnostic that looks BETTER after a
change earns the same scrutiny as one that looks worse.

| Gate | Command | What it protects |
|---|---|---|
| Valid backend comparison | `cargo test -p talkbank-parser-re2c --test integration equivalence_reference_corpus` | Requires error-free acceptance and identical models (semantic agreement and structural equality, positions and written spellings included) for every readable reference. Recovery and diagnostic identity are not requirements; canonical-suite success does not establish cross-backend acceptance. |
| Valid example models | `cargo test -p talkbank-parser-re2c --test integration equivalence_legal_specification_examples` | Requires the same identical models for every specification example that is valid CHAT (claimed `nothing` or warnings only), under LF, CRLF and CR. |
| Authored invalidity on both parsers | `cargo test -p talkbank-parser-re2c --test integration error_parity::backends_reject_each_invalid_authored_example` | Each authored invalid example must produce an input error through both backends. Valid examples have their own model and JSON comparison. |
| Reference transcript journey | `cargo test -p talkbank-parser-tests --test integration roundtrip_reference_corpus::` | Each authored file parses cleanly and validates completely through both backends. Each backend's CHAT output is validated and compared semantically. One valid JSON export per file conforms to the schema and preserves semantics through import. |
| Reference transform workflows | `cargo test -p talkbank-parser-tests --test integration transform_corpus::` | Public normalization admits a loss-checked `Rewrite`, preserves typed semantics and is idempotent. Compact and pretty CHAT-to-JSON output deserialize into semantically equivalent typed models. These wire tests do not imply optional model validation or JSON-schema admission. |
| Example specification | `cargo test -p talkbank-parser-tests --test integration example_specification` (`just examples`) | Every rule, notation and gallery example satisfies its page's claim on both parsers, or is a listed known failure; every `nothing` example survives the CHAT and JSON roundtrips; under CRLF and CR line endings an invalid example still reports an error and any other reports exactly what it does with LF. |
| The gate registry | `cargo test -p talkbank-parser-tests --tests gates` | Runs every gate registered in `gate::ALL`. Ask the registry what that is rather than a list here: `cargo run -p talkbank-parser-tests --bin audit_gate_probes` names each gate, runs every probe against it, and prints the rules no probe reaches. |

An example requesting both a JSON verdict and a roundtrip shares its first
export. The verdict borrows the result to compare it with the validation
runner. The roundtrip consumes the JSON and carries the transcript name
through import and re-export.

```mermaid
flowchart LR
    example["Authored CHAT with transcript name"] --> once["Initial JSON export or refusal"]
    runner["Default-rule validation verdict"] --> comparison["Compare verdicts"]
    once --> comparison
    once -->|"Positive roundtrip claim"| imported["Consume JSON into a valid transcript"]
    imported --> output["Write CHAT and export again"]
    output --> compare["Compare JSON texts"]
```

The transform corpus tests also send canonical error-spec inputs through
required validation under structural and alignment policies. They compare
typed `ValidChatFile` admission, parse/validation refusal and streamed
diagnostics with the compatibility API. This checks a public boundary contract
under anonymous/default-rule settings; the validation-corpus runner separately
owns each authored claim, transcript name and opt-in rule selection. Acceptance
or rejection under one policy is not a substitute for those claims.

The media-name workflow additionally passes the E531 specs' authored transcript
identity and rule selection through required validation, checking their claims
and the identity retained by both admitted and rejected products. Matching,
case-only, mismatching and anonymous controls distinguish transcript identity
from the generated fixture's storage filename.

Media-timing workflows reuse E544, E552 and E752 examples to check typed
untimed/linked admission and missing-media refusal. Internal main-tier bullets
and recorded `%wor` bullets count as timing; a `%wor` tier without bullets does
not. Reconciliation also checks untimed preservation, serialization semantics
and idempotence using canonical spec inputs.
Timed E535/E536 controls and single-field mutations additionally check that
unsupported media types and statuses produce distinct typed refusals retaining
the authored value, rather than a linked-media capability.
E501's timed duplicate-header mutation also checks refusal with the exact
declaration count. A unique declaration is retained by exclusive borrow during
reconciliation rather than located again after a separate count.
The fix-catalog contract separately requires an earlier byte-identical,
source-bound header and refuses any conflicting declaration of the same kind,
including a conflict after an identical pair. This proof allows a proposal,
not a header-write capability: existing admission restrictions remain intact.
No line-prefix scan or independently supplied header text establishes identity.
Continued language-header controls require the proposed range to include the
complete continuation and conservatively refuse equivalent values with different
line layouts. Canonical output may normalize that layout; source edits must not.
Mixed-error E501/E258 spec pairs retain the actual duplicate-header/comma
finding alongside E316 from an unmatched closing bracket. Their controls retain
E316 without the duplicate finding. The catalog contract requires a proposal
for the clean duplicate controls and refuses one for the recovered carriers;
diagnosing an error is not proof that its source is safe to rewrite. These
checks use observed diagnostics and the original source-bound parse, not
synthetic diagnostic locations or a second catalog parser.
The same matrix includes E259's unlicensed comma and distinguishes two other
recovery boundaries. E305 is absent on a tainted main tier, even after deletion
of its terminator: E316 records the incomplete evidence. E244 remains reportable
for a complete stress-bearing word before an unrelated stray bracket. Its local
proposal survives, but edit admission refuses writing into the tainted turn.
The test uses explicit absent/proposed/refused verdicts rather than equating
any document recovery with suppression of every local proposal. These controls
do not prove reachability of a stress diagnostic inside a recovered word itself.
E305's existing untimed and timed terminator-deletion specs also exercise LF
and CRLF transport. Each user-selected alternative preserves the complete line
ending, passes source-edit admission, and resolves the missing-terminator
finding without structural recovery. Its insertion position comes from the
typed utterance ending for main tiers and terminal newline for MOR, never
subtraction from the diagnostic's last byte. The reduced postcode reference
pair additionally requires insertion before both final postcodes; inserting
after them leaves E305 and introduces structural recovery. The canonical
catalog contract exercises all three choices on that pair under both transports.
The separate morphology deletion pair proves parser-stage E305 is reachable
without CST recovery. Rejected morphology nevertheless taints the utterance:
the catalog can propose an insertion, but the admission contract refuses each
alternative under LF and CRLF. A clean CST is not proof of valid typed content
or permission to write a proposal.
E259 initial-comma specs exercise one and several separator spaces under LF
and CRLF. Semantic deletion must reproduce the legal spoken control exactly.
The proposal binds a complete comma token and clean tier body; initial position
comes from their structural ranges, and widening consumes the generated
whitespace node. Interior and nested-group cases instead retain their separator.
No preceding-tab heuristic or one-byte whitespace assumption establishes this
distinction. These remain user-reviewed semantic proposals, not automatic fixes.
E244's later-run pair places an isolated primary stress before a duplicate
primary-stress run. The repair must traverse typed stress tokens rather than
stop at the first matching character, and reproduce the paired control exactly.
A checked primary-token witness licenses deletion only of an immediately
adjacent primary token. Distinct token spans compose across every run, retaining
the first token of each; there is no first-run-only accumulator. This resolves
E244 without suppressing the separate E247 finding about distinct primary
stress positions. Secondary and mixed-stress repair policy is outside this contract.
The stress-run spec deck also covers three primary markers, runs followed by
separated primary/secondary stress, two separate duplicate runs in one word,
and refusal of mixed/secondary-only pairs.
Each word emits one E244: reporting once per adjacent pair would propose the
same edit twice for a triple run, making the real edit batch fail on overlap. The regression submits all actual diagnostic proposals together and
checks exact paired controls or unchanged source, not isolated successful edits.
E258's three-comma specs exercise two distinct edits in one admission batch,
both at top level and within an annotated group. The changed source must equal
the paired single-comma control, with no diagnostics. E258 and E259 share exact
source-bound comma-token admission and require a clean tier body; a comma-shaped
substring elsewhere is not token evidence. No new raw-text scan is involved.
E241's marker-boundary specs sample shortened and miscased forms across the
three marker categories. Their admitted batch must equal the canonical control
while preserving identical marker-like text in `%com`. Omission and shortening
notation remain diagnosed but refuse whole-word replacement; sound-material
controls do not acquire marker-spelling semantics. The catalog binds an exact,
clean standalone word before asking the existing model spelling classifier,
rather than interpreting an independently supplied diagnostic substring.

Reference language-retagging tests establish a collision-free temporary code,
then rename each declared language and reverse the operation. They check model
semantics and per-notation counts, and require unsupported-span refusal to leave
the model unchanged. Both success and refusal must be witnessed by the corpus.
Identity retagging must preserve the language-list owner's declarations and
return unchanged transform statistics, even on files with span notation.
This inverse-property test complements, rather than replaces, authored examples
of exact forward retagging output.
The authored `word-features/retag-source.cha` and `retag-expected.cha` pair
checks exact forward serialization, declaration deduplication, utterance scopes,
nested and replacement word markers, and unchanged ordinary words. The
`retag-primary-source.cha` and `retag-primary-expected.cha` pair retags the
primary language into a declared code: the merged code keeps the primary
position, and the scope that would name the new primary is removed rather than
written as a precode W780 warns about. All four files must pass required
validation. Direct transformed-model equality is inappropriate
here because words retain original `raw_text` provenance; semantic comparison
is made after reparsing the serialized result at the wire boundary.

The `async_corpus` workflow enables the model's async feature in the test
dependency graph. Cleanly parsed canonical spec documents are admitted through
both synchronous and async default-policy validation with their authored names.
Proof/refusal models, policies and diagnostics must agree, even when the async
streaming sink discards diagnostics. Both acceptance and refusal must occur.
This is a transport/admission contract, not an oracle for optional-rule claims;
the canonical validation-corpus runner continues to own those claims.
The same workflow sends each manifest's rule selection through
`validate_with_rules_async` and the real unbounded channel sink, requiring its
complete diagnostic stream to match synchronous rule-selected validation.
Successful task completion is not confused with document validity.
An external-consumer failure control uses the canonical duplicate-language
header (E501 example 3) and a test-only diagnostic sink that panics. Both async
APIs must return `AsyncValidationError::Join` carrying that panic, not successful
completion, a document-validity refusal, or a `ValidChatFile` proof. This tests
the task boundary; it introduces neither a new CHAT rule nor a production panic.

Dependent-tier regeneration uses the model's borrowed `DependentTierKey`,
which identifies a slot by its canonical label across parsed and recovery
payloads. Every reference tier from both backends must replace itself without
adding a duplicate. The `%mor`, `%gra`, `%wor` and user-defined controls also
check remove-and-append, retaining other entries.
A separate contract uses semantically distinct parsed reference donors with a
matching typed regeneration key (including the user-defined label). The exact
expected tier sequence changes only the first matching payload, preserving
later entries and source provenance. Morphology, grammar, word timing, custom,
comment and English-translation families must each have a distinct donor. This tests the regeneration helper's boundary, not whole-file
alignment validity after combining tiers from different reference utterances.

Whole-utterance language-switch rewrites compare E255's per-word violations
against independently authored legal precode controls, including exact output,
change counts and post-rewrite admission. The reference corpus also checks that
one rewrite reaches a stable serialized form. This exercises the shared typed
switch decision; it is not authorization to run parser-based corpus cleaning.
The E255 deck also includes grouped, replacement and filler words in one
authored before/after pair. Its governing-span control must yield no
`UnspannedSwitchTarget` and remain unchanged, pinning the capability's safety
boundary rather than merely checking the absence of E255.
E504's mixed-language control and missing-language-header mutation both remain
unchanged by this rewrite. The transform may extend an existing declaration;
it must not fabricate a missing header or report an append it did not perform.

The fragment corpus also exercises public age-token parsing from E517's typed
`@ID` fields. Lexical token acceptance is deliberately distinct from complete
CHAT date-pattern validity: the public validator must still emit E517 for the
authored violations, including values the token API accepts.
The age deck includes legal full, omitted-day and year-only forms plus missing
or non-digit component mutations. In particular, legal year-only CHAT is not
misclassified as an E517 violation merely because this token API rejects it.

Reference-derived fragment boundaries cover the inverse of successful header
parsing: two adjacent headers cannot become one header, and a speech tier cannot
be admitted as a header. Their rejection diagnostics must remain within caller
bytes and rebase with the requested offset. The ID-only adapter is a typed
selection: a valid non-ID header returns no ID value without inventing a syntax
diagnostic. These cases use parsed source spans, not fabricated CST nodes.
The strict `Result` APIs independently refuse adjacent headers as one header,
headers as main tiers or words, and whole main tiers as words. Each refusal must
retain nonempty diagnostic evidence; streaming-fragment checks alone do not
establish this contract for the strict entry points.

The validation corpus exercises header-only and alignment-only public entry
points over reference/spec models, including actual parser recovery. Header-only
diagnostics form the initial phase of full validation; anonymous trait validation
preserves the complete stream. JSON serialization/deserialization preserves
semantic content but deliberately loses parser provenance. Alignment-only
validation must warn for each relevant pair in that unknown state, rather than
certify alignment or report speculative count errors. This is a real wire-state
transition, not a test that manually assigns a parse-health flag.

The checked-construction contract rebuilds canonical main/dependent tiers and
preceding headers through the public utterance constructor, retaining authored
separators. Structure-only and alignment-inclusive policies must agree with
their parser-backed counterparts on acceptance and JSON output. Each policy
requires positive witnesses for acceptance, invalidity and recorded recovery
refusal. Constructed models cannot authorize source-byte edits; single-tier or
dependent-wide taint withdraws construction admission. Appending a dependent
tier also clears admission and derived alignment metadata. These are supported
model-construction workflows over canonical content, not fabricated parser faults.

Reference decoration-editing contracts relocate parsed linkers and postcodes
through their public mutable iterators, then restore them. Both families require
real source-span witnesses, exact coordinate shifts, unchanged CHAT/JSON and
semantic content, and exact restoration. The postcode decoder also checks its
span against the actual CST token boundary; successful decoding must not discard
that provenance. Its input is source-bound; an independent equal-text parse
cannot admit the node, and source-field failures remain internal failures.

Coordinated morphological/grammatical replacements use parsed reference tiers.
Reversed, empty and out-of-range replacement requests must refuse without
mutating either tier. Admitted lexical-block replacements preserve donor heads,
and outside dependents follow the caller's `HostRedirects`: a block replaced by
itself item by item leaves every outside head unchanged, and a donor block with
no item correspondence sends them where the stated per-item targets say. They
are not assumed to be whole-tier identity operations. L2 fixtures written as
CHAT and parsed (`host_redirects_corpus.rs`: a host utterance and one donor
utterance per span) pin the corrected heads for two `@s` sentences, one
spliced span at a time, a dependent placed through a unique head chunk with a
span root anchored after a growing range, and the refusals (unequal item
counts by item, a wrong target count, an out-of-block target or a missing
counterpart per item, an ambiguous head chunk only when a host relation
depends on it, and a span root inside the replaced range, past the host,
under a host chunk that depends on the span, or at the utterance's root
beside the host's own), each leaving both tiers unchanged. `SplicedBlock`'s
unit tests refuse every block that is not a one-rooted tree, and
`AttachmentRelation`'s refuse every spelling of a root label. The model's
private admitted host range exclusively borrows both tiers before mutation, and
single-item replacement shares the same admission and rewrite path.
Two admitted reference donor blocks with different chunk counts exercise both
growth and shrinkage, preserving index validity and the declared head mapping.
Single-item cases cover admission of a block holding the utterance's root,
and the refusal of unrebased donor heads and wrong relation counts where the
block is built. Donor admission
retains the actual parsed tier pair with its checked lexical-block extent.

Word-timing sequence tests follow the full capability chain: count binding,
lexical corroboration, then complete positive timing assessment. Same-count
lexical refusals must expose every mismatching slot in order, with its projected
main-tier text and recorded `%wor` text under the selected membership policy.
The canonical workflow checks that complete explanation against the two typed
tiers; count agreement alone never admits timing. E544's timing
deck supplies gaps, touching intervals, overlaps, backward starts, a partially
timed/non-positive sequence and an empty projection. All sequence states and
adjacency classes require corpus witnesses. Hulls must equal the minimum onset
and maximum offset of their admitted slots; every refusal retains all missing
or non-positive timing issues. Neither linkage evidence nor a complete timing
hull certifies acoustic accuracy, and lexical ownership stays on the main tier.

Sanitizer corpus tests run every reference document through deterministic
redaction, fresh parsing and a second redaction for byte-idempotence. Speaker
codes, main-tier timing and grammatical relations must survive. These wire
contracts guard against delimiter collisions in inline placeholder output; they do not
certify complete privacy coverage or authorize disclosure of sanitized data.
The same population witnesses all nine additional free-text header payloads:
each must become the redaction marker without changing header kind or its
speaker reference, while unrelated preserved headers remain semantically equal.

Builder corpus tests project reference headers and main tiers into the public
transcript-description schema, preserving all representable ID demographics.
They compare the built main tiers and participant join with serialized output,
and require missing-language refusal. A description that emits `@Options: CA` must
not interpret parentheticals as shortenings, so the builder carries that CA
parsing context. Its admitted context owns nonempty languages and contextual
fragment parsing. Header and utterance construction obtain their inputs from
the description borrowed by that capability, rather than accepting a second
description. Participant names and first-language headers are also preserved
where represented by the input schema. These are explicit projections, not a claim that the builder
can reconstruct every source header or dependent tier, or that a returned
mutable model carries full validation evidence.
Recorded reference bullets also supply the builder's separate start/end fields.
The complete pair must preserve main-tier semantics; deliberately removing
either endpoint or removing the timed text must refuse, not silently erase
timing. A private admitted text input separates empty, untimed and completely
timed cases before rendering. These mutations concern the description API,
not newly authored CHAT invalidity claims.
Reference media declarations also exercise exact type preservation and the
documented absent-type audio default. Replacing the type with the authored
unsupported E535 value must refuse. Media is admitted once into the bound
construction context, making header rendering infallible instead of allowing
it to silently change an unknown declared type to audio.

Morphological co-construction tests admit parsed reference `%mor`/`%gra` pairs
through the canonical alignment owner, then reconstruct their actual items,
relations and paired terminator. Semantic identity and the constructor's shared
span policy are checked separately. Clitic witnesses distinguish chunks from
items. Deliberately omitting a relation or double-including the terminal relation
must produce the documented typed count mismatch. These are API error variants
derived from corpus data, not newly adjudicated golden CHAT or a certificate of
dependency-tree validity. Direct constructor boundary tests remain necessary.
E720 separately supplies authored CHAT claims: a reference-derived clitic
control and mutations removing or appending one terminal relation. These run
through ordinary parsing and validation, checking both count-mismatch directions
without changing the control's morphology. Their observations are reviewed
separately from the claims.
Mismatch rendering consumes the typed `MorChunk` variants directly; there is
no second kind classifier with an uncalled main-chunk fallback.

The clitic reference also pins authored projection results: `it~be a cookie`
has five chunks including punctuation, but only three word items. Both clitic
chunks retain the same borrowed host; item starts and dependency heads use
their distinct typed index spaces, including ROOT. Out-of-range item/chunk
requests refuse without inventing a host, and error-spec tiers witness missing
relation slots. These projections do not certify an invalid dependency graph.
Content-only `%mor` serialization is checked against full-tier framing and
the same one-way refusing sink, with real empty and post-clitic tier witnesses.
Recovered-tier output remains boundary evidence, not a valid-CHAT golden.

Replacement serialization has one payload owner: `ReplacedWord` emits its
original word and separator, delegates `[: ...]` to its typed `Replacement`,
then emits trailing scoped annotations. Canonical reference and error-spec
replacements exercise both standalone payload output and enclosing `Display`,
including multiword and annotated cases. The one-way refusing sink checks every
observed write boundary; successful output must agree with CHAT serialization.
Recovered annotation output is not treated as proof of source validity.

E702's flat and keyed controls for a host and its clitic hold the two
feature shapes through both parsers, JSON and CHAT rendering. A keyed feature
with an empty value no longer reaches validation: `KeyedFeature` refuses it,
both parsers report the item as unreadable (E702), and the example harness
holds those claims on E702's page. CHECK accepts an empty keyed value;
Chatter is stricter. A part of speech is admitted the same way, by
`PosCategory::new` on every route in, so no test checks a tier for an empty
one: the retired E711 had nothing left to report.

E220's bare-numeral matrix distinguishes digit-bearing words from numerals:
tone and homonym digits keep their resolved-language exemption, but a mixed
language candidate cannot license a word consisting only of ASCII digits.
Omission and unresolved-language policies remain separate. CHECK observations
and the manual's number-spelling rule support this boundary. The written
Mandarin reference supplies authored spelling controls for the numeral spec;
the generation API must match them without rewriting either source document.
Its skipped-group case guards against duplicate zero emission: one group-prefix state
carries first/adjacent/skipped context to the sole zero-emission path.
This is a generation contract, not automatic repair or pronunciation inference.

The Spanish number-spelling reference checks standalone cardinals around the
hundred boundary: `cien` for 100, `ciento` when further cardinal content follows,
and the corresponding form inside 1101. The expected forms are authored from
the [RAE numeral table](https://www.rae.es/diccionario-estudiante/docs/numerales.pdf),
not copied from transform output. Controls also cover thousands, including
`100000 -> cien mil`, which must not multiply the complete phrase `diez mil`.
The Spanish composer admits standalone groups and thousands below one million,
selecting hundred forms from numeric structure. Thousands multipliers requiring
apocopation are refused (for example 21, 31 and 101); one thousand is `mil`.
Larger noun-based scales are unsupported. Refused input is preserved, including
currency tokens and ranges containing an unsupported numeral; it is not thereby
certified as valid CHAT. These controls do not certify feminine agreement,
prenominal apocope, other languages' decomposition or non-English currency names.

Other table-backed languages use exact entries only, never generic arithmetic
composition of complete phrases. French and German reference controls retain
their authored spellings. Unsupported numerals preserve the whole input token,
including currency, digit-leading compounds and number groups; a supported
part cannot license a partial rewrite. Existing language-specific composers
remain separate. Preservation is not certification of CHAT validity.

Dutch ordinal API controls cover authored irregular/compound spellings, every
rank 1-1000 with all four accepted lowercase suffixes, and exact preservation
outside the supported whole-token ASCII domain. A private admitted rank owns
the boundary; missing cardinal-table evidence cannot create a guessed word.
Leading zeros and superscript `ᵉ` are explicit compatibility policies rather
than parser rules or recommended numeric typography. Tests freeze Dutch
cardinals/currencies and other-language suffix abstention separately. See
[the Dutch generation policy](../chatter/integrating/library-usage.md#explicit-dutch-ordinal-generation).

The English number-spelling reference extends that contract to irregular and
compound ordinals, short-scale cardinals, decade shorthand and century decades.
Authored written controls pair with the E220 numeric-form specimen.
Thousands with remainders retain the ordinal conjunction convention but omit
prose commas: generation emits spoken words, not a formatted prose number.
The ordinal composer admits only 0-9999 through a private checked type.
Unsupported suffix-bearing inputs are preserved exactly, not given a guessed
`th` suffix. E220 specs exercise this refusal independently of CHAT validity;
leading-zero preservation is a raw-string API test because CHAT gives an
initial zero its own omission semantics.
Decade composition likewise consumes a private admitted shorthand/full-year
sum, so unsupported magnitudes or nonmultiples of ten cannot reach inflection.
Supported endpoint controls and deliberate unsupported suffix variants enforce
the [public number-generation policy](../chatter/integrating/library-usage.md#explicit-english-number-generation).
Year-form lexical tests remain separate: a valid year such as 2007 need not
be admitted as a decade. No guessed decade phrase becomes a golden control.
The contract admits the written document through validation, requires E220 for
every numeric token, compares generation output with the authored word sequence,
and verifies that neither source was edited. These selected pronunciations are
explicit policy examples, not an inference about an unseen recording.
Digit-leading compounds preserve their alphabetic tails after expansion;
all-numeric dash sequences expand each group separately. Already-written
reference words, including alphabetic hyphen compounds, must remain unchanged.
The cardinal cases include multiplied scales, skipped groups and the `u64`
maximum. They guard against generic concatenation of complete phrases (2000 must not
become "two one thousand"). English admits a nonzero decimal scale and its unit
from the existing lexical table before composing the multiplier. Other-language
generic decomposition remains a separate policy-review target; this English
contract does not certify its linguistic correctness.
Generic table decomposition admits numeric keys as `NonZeroU64` before
iteration, so a zero divisor is not an iterable entry. Arithmetic admission
controls retain zero-value lookup and refusal for tables containing only zero,
malformed or overflowing keys; they are separate internal-boundary evidence,
not corpus coverage or certification of multilingual pronunciation.

The splice corpus contract proposes source-span identity edits in reverse order,
then verifies sorted mappings, distinct edit provenance and exact byte identity.
Canonical main-tier serialization supplies non-identity replacements whose
mapped regions and reparsed semantics must agree; original line framing stays
intact. Empty edit sets, unrecorded tails/truncation, duplicate targets and
mid-UTF-8 insertion points exercise protocol boundaries. None of these checks
certifies arbitrary semantic edits, and the tests never write corpus files.
Source-derived cross-utterance replacements must refuse even when their start
is clean; replacements spanning tiers of the same utterance remain admissible.
An internal utterance-scoped edit binds the insertion point or both replacement
endpoints before health admission. This does not certify arbitrary mutable
model spans or bind the external source string to that model.
The catalog contract additionally observes real parse/validation diagnostics
from canonical error-spec inputs, keeping each recovery model and diagnostic
set with its exact source. Only deterministic mechanical proposals enter edit
admission; a partially refused proposal is not applied piecemeal. Admitted
proposals must preserve bytes outside their edits and reduce the triggering
diagnostic count after reparse/validation. Semantic and ambiguous proposals
remain review-only. These checks do not establish whole-file validity, prove
the semantic correctness of every proposed repair, or replace authored spec
claims and their rule-selection-aware runner.

The timed-gem reference additionally supplies complementary speaker projections
with speech strictly before and after a named, fully timed gem. Source-bound
exterior admission must reconstruct the original speech/gem order, preserve
payload and timing, and return both placement receipts. An equal-content clone
cannot substitute for the bound reference. Existing untimed gems must refuse
the timed-exterior capability. These are structural timing contracts, not
evidence of acoustic accuracy or permission to omit speech. The E526-E530
authored controls and mutations also enter this boundary: unpaired, mismatched,
duplicate and lazy markers cannot issue timed placement evidence. Legal
untimed, nested or unlabelled examples still cannot provide that capability;
refusing the operation does not change their CHAT validity claims.

Structural merge corpus tests bind unchanged reference documents to their
original donor coordinates and refuse extra, out-of-bounds or reversed parent
mappings. Gem boundary specs also exercise repeated ends after a scope has
closed, with and without a different scope still open, and unlabelled versions
of unmatched/nested begins. Bare `@G` has a legal reference control; inserting
it inside an explicit scope violates E530. A colon without its required label
is a separate malformed-input claim, not the legal bare form.
Sequential reuse of a closed label and multiple unclosed begins exercise the
active-scope transition. Validation retains a nonempty set of actual begin
locations per active label; consuming the last begin removes the entry. Closed
labels cannot survive as zero-count pseudo-scopes, and begin multiplicity is
derived from retained locations rather than a separately mutable counter.
Fully validated, nonempty reference documents without section-placement
ambiguity exercise retain-all assembly, total reference/donor fates, unchanged
speech and dependent tiers, mandatory reporting, and output wire semantics.
Empty retain sets and overlapping unretained speakers must refuse. This does
not establish cross-source acoustic correspondence or authority to omit speech;
section placement and distinct-donor integration remain separate contracts.
The same documents supply typed header-only projections for donor insertion,
with both no stripping and the default donor-tier stripping policy. Every
inserted origin and stripping receipt must agree with the source; main tiers
and unstripped dependent tiers retain their semantics and order. An empty donor
speech selection still retains its participant declarations: collisions with
live non-retained reference speakers must refuse, even when roles match.
Complementary speaker projections reconstruct each eligible multi-speaker
reference's original utterance sequence. Cross-source adjacency constraints
come from that same original sequence, not fabricated timing. Exact origins,
speech, dependent tiers and recorded bullets survive; contradictory order and
an equal-content but differently owned reference cannot obtain admission.

Rediarization corpus tests use absent timelines and single-track timelines
derived from the reference documents' recorded bullets, with both existing and
new anonymous track labels. They check exact attribution/flag accounting,
preservation of everything except speaker attribution, reconciled participant
and ID sets, and full model wire equivalence. A returned model must not carry
stale participant metadata after header reconciliation. Metadata views borrow
current headers, and rediarization reports the canonical join's diagnostics
before returning the model;
the tests do not certify acoustic truth or invent source timestamps.
The first corpus-derived contested row also tests every truncated JSON output
capacity using standard bounded byte buffers. Each refusal must propagate an
I/O error and preserve exactly the accepted output prefix; exact-capacity output
must succeed. This is an output-boundary contract, not an extra CHAT construct.
Contested ownership tests duplicate source-backed turns for one track and
retain simultaneous turns for another. Same-track duplication cannot inflate
held time; cross-track overlap remains in both shares. Threshold and turn-order
changes affect neither attribution nor payload. Header-only references must
preserve declarations without inventing an empty participant list.
E524's timed legal control and one-field birth-reference mutation exercise the
content wrapper's admission boundary. Identity attribution retains the valid
birth reference; replacing its sole speaker preserves the birth header, reports
the resulting orphan through the required join sink, and refuses serialized
output. Invalid input is refused before attribution rather than silently repaired.

Alignment metadata tests recompute derived state over both parser-produced
models (including real recovery) and their JSON-decoded counterparts. All eight
structural alignment families require unknown-provenance witnesses with no
trusted pairs and one warning each; `%wor` cannot gain a timing binding from
unknown provenance. Recalculation preserves content and parse health, produces
stable metadata, and replaces rather than accumulates diagnostics.
The same dependency-policy table drives a recovery transition matrix over
clean parser-produced specimens. Each tier is tainted through the public
provenance API before recomputation: affected alignments must withdraw their
pairs and replace cached diagnostics with one recovery warning, while unrelated
alignments remain identical. Repeating computation must be stable. Every
structural family requires a nonzero withdrawal witness; `%wor` timing bindings
must likewise disappear when their participating tiers lose trust. These are
trust-transition contracts, not additional Phon syntax or validity rules.
The provenance fixture borrows each computed utterance and its exact metadata
in `Snapshot<Quiet>`. Consuming `report()` retains one fresh validation result
and the same context. `require_unknown()` admits the wire-only helpers.
Source mutation and repeated reporting are unavailable while that evidence lives.
Warning lookup borrows retained diagnostics. Explicit recomputation remains for
the separate stability contract. Companion-free models skip fresh Phon reporting.

```mermaid
flowchart TB
    source["Mutable fixture model + context"] -->|"compute once"| quiet["Snapshot Quiet"]
    quiet -->|"report consumes"| reported["Reported Unexamined + findings"]
    reported -->|"admit unknown provenance"| wire["Reported Unknown"]
    wire -->|"borrow"| checks["Metadata + diagnostic checks"]
    checks -->|"release borrow"| repeat["Independent stability recomputation"]
```

The wire contract also includes already-computed alignment metadata: decoded
cached pairs do not restore parse provenance, and recomputation replaces them
with warnings. Diagnostic contexts that serialize an empty expectation list by
omission must decode without requiring that field.
The legacy wire payload remains inspectable; its presence is not validation
evidence, and consumers must use the provenance-aware computation boundary.

Semantic-report corpus tests compare adjacent reference models and parsed
models with their JSON-decoded equivalents. All five difference kinds require
witnesses. Bounded reports retain exact prefixes of uncapped reports, including
source locations, and traversal restores its caller's path and span context.
A zero-capacity report may be empty but truncated; emptiness alone is not an
equality verdict. Wire-only provenance loss must not appear as semantic edits.
The same pass compares original top-level content items within each observed
enum variant, preventing an earlier header mismatch from short-circuiting every
payload equality check. Word, pause, replacement and annotated-group differences
require nonzero reference witnesses; bounded payload reports preserve the full
report's prefix and restore source/path context. This is not exhaustive coverage
of every derived field, nested variant, or procedural-macro expansion.
Error-spec models with parser diagnostics use the same payload/report contract.
They must compare equal to themselves even with a zero report budget, and
same-variant pairs require actual unequal recovered payloads. This inspection
does not validate, reparse, or require wire admission of recovered models;
recovery findings remain separate from semantic-comparison results.

Reference JSON roundtrips cover both the schema-skipping and default
schema-checked pipelines, in compact and pretty forms, with identical output.
The underline marker wire type is shared by decoding and schema generation;
in-memory source metadata must not make the schema reject serialized markers.
E531's authored name controls and mutations also run through both schema
policies: skipping JSON Schema never skips requested CHAT validation.
E356/E357 controls and deliberate word-internal/grouped marker mutations also
run through JSON roundtrips. Parsed markers retain optional source locations;
decoded markers explicitly have none, rather than a fabricated zero span.
Semantic equality ignores that provenance transition, while validation must
still satisfy each authored underline claim using the available enclosing span.
This includes standalone markers inside groups and markers inside replacement
text. The marker inspection exhaustively handles content variants and visits
both original and replacement words; ignoring the replacement wrapper would
leave the wire-location contract untested for its editorial text.
The balanced controls keep standalone markers away from angle-bracket edges:
CHECK strips the controls before its edge-spacing check. CHECK accepts the
isolated opening/closing-marker deletions too; Chatter retains its paired-marker
rule rather than treating that silence as a validity guarantee.

The diagnostic corpus runs spec-derived parser/validation errors through
source-location contracts for nested commas as well: E259 controls and
event/omission variants require the exact comma span, one diagnostic for a
violation, and unchanged CHAT. A later word in the group cannot license an
earlier comma; editorial replacement text cannot turn an omission into speech.
The validator consumes the shared in-order content traversal, with explicit
awaiting-content/licensed states instead of a separate recursive look-ahead.

The diagnostic corpus also runs spec-derived parser/validation errors through
source-indexed rendering. It preserves diagnostic codes, severity, messages
and help while checking byte-based line/column coordinates independently and
requiring primary/secondary highlights to be valid slices of display text.
Empty contexts retain zero-width positions, not fabricated one-byte spans.
The same raw diagnostics run through shared plain and ANSI rendering, requiring
the same enhanced evidence in each result and leaving raw evidence untouched.
Display-relative diagnostics are not fed back into the one-shot source
enhancement API; repeated enhancement is not an idempotence contract.
Standalone rendering consumes the enhanced error's embedded context. The
shared-source helper is exercised with both raw and enhanced spec diagnostics:
sharing the source buffer must not change rendering, and embedded display
context must take precedence over the full-file fallback. Each rendered form
retains its diagnostic code. These are presentation-boundary contracts, not
proof that raw and enhanced diagnostics are distinct types; that API distinction
remains an open hardening task.

Selected diagnostic contracts also check more than code presence. E532's
canonical-role control, paired misspellings and lowercase substitutions require two diagnostics per
invalid role (one per header occurrence), exact corrective advice, and unchanged
serialized spelling. This distinguishes role admission from suggestion text:
a heuristic hint must not become an accepted alias or a silent model rewrite.
The invalid-case variant owns its expected advice, so a canonical control
cannot accidentally inherit another case's correction table. The suggestion
matcher uses only the shortest equivalent substring predicates; longer
substrings already implied by them do not need separate runtime branches.

E518/E545 date contracts distinguish fixed-width ASCII digits from general
integer syntax. Paired recording/birth controls and signed or nonnumeric
components require the header-specific diagnostic and unchanged serialization.
The model-owned private digit-admission type is shared by date construction,
JSON decoding, and header validation. It proves width and alphabet before day
or year is interpreted numerically; the corpus still owns the 01-31 policy and
wire-format behavior. These tests do not certify full calendar validation.
The same canonical fixtures require invalid spellings to remain `Unsupported`
through parsing and JSON roundtrip, not merely receive a validation diagnostic.
The date contract also reconstructs admitted day/month/year components from
E518 legal controls and the metadata/speaker-info references. All twelve
distinct month spellings must retain their original CHAT and JSON strings;
recording and birth headers both pass document validation without rewriting.
This finite spelling contract does not introduce calendar or leap-year policy.

Timed-pause boundary specs distinguish admitted CHAT spelling from a bounded
numeric projection. Minutes-to-seconds multiplication and addition are checked
before entering `PauseTimedDuration::Parsed`; overflow retains the spelling in
`BeyondProjection`, with no fabricated wrapped duration. Canonical boundary cases
exercise parsing, validation, JSON decoding, numeric projection and unchanged
CHAT serialization. These are robustness witnesses, not production-frequency
claims. Submillisecond text remains intact even when its numeric projection
truncates to milliseconds under the existing policy.
The `Parsed` variant owns a `ParsedPauseDuration` whose fields are private.
Use `TimedPause::new` for admission (or `TimedPause::from_length` to write
a pause from a length) and the payload's `seconds()`, `millis()` and
`as_str()` accessors for inspection; callers cannot pair a spelling with
independently supplied numeric components, and no public route turns
arbitrary text into a projection.
The timed-pause reference also tests the external JSON boundary: `seconds`
contains the authored string, not a numeric projection. Removing that field or
replacing it with a JSON number must fail admission; neither operation may
invent a spelling or silently introduce a default duration.
The separate public-API boundary deck checks integer duration strings (including
the maximum supported seconds), numeric conversion overflow and malformed
fractions, including Unicode. Constructor and JSON admission must agree on
`Parsed` versus `Unsupported`, preserve the exact string, and never fabricate
a numeric duration. The model's integer-string API is broader than CHAT's
decimal-point pause grammar; these cases are not canonical CHAT coverage.

The validation-runner corpus sends canonical reference and spec paths through
the worker pool with caching disabled. Per-file event states require exact
diagnostics before completion, reject duplicate or missing events, and reconcile
the terminal statistics against the complete input. It tests actual storage
filename identity, not the manifest-authored names used for spec claims.
Recursive reference discovery additionally requests roundtrips: admitted files
must report successful serialization roundtrips before completion, and terminal
roundtrip counts must agree with those events. Invalid files skip that phase.
The cache workflow uses an isolated in-memory SQLite cache with the runner's
actual parser/rule identity. Only a cold reference-file run populates it; the
warm read-only run must preserve verdicts, diagnostics and roundtrip totals
while reporting the learned hits. No cache verdicts are preloaded as answers.
Validation-only entries first demonstrate that no roundtrip result exists;
requesting roundtrips then performs and stores the missing work, followed by a
warm roundtrip reuse pass. Validation success alone cannot certify roundtrips.

The same producer-issued events also exercise the public reporting contract.
Per-file `failed` agrees with the independently expected verdict, and typed
diagnostic payloads preserve the exact source and findings. `RunEnding::passed`
and `stats` distinguish complete success from invalid or unreadable files,
empty selection, cancellation and worker loss. A clean processed prefix cannot
certify an unfinished run. Cache-write refusals retain successful validation
and count both failed writes; an unwound worker retains its typed cause and
honest user-facing report without acquiring a per-file validity verdict.
These strengthen the existing workflows and scheduling controls, not a new
test population or an artificial successful ending.

The file-pipeline corpus checks disk parsing against the typed reference models
and compares spec-file admission/refusal evidence with the named in-memory
entry point, including strict-linker and alignment policies. Both sides use
the actual storage filename; authored manifest names remain the responsibility
of the separate spec-claim runner. A directory must produce an I/O refusal,
never an empty CHAT model.

Strict quotation/completion policy runs over the complete `FileUtterances`
view in two passes over the file, with no per-turn neighbour searches and no
caller-supplied index into the file. First-position absence of a predecessor is
still a real diagnostic case, not an impossible-index fallback. Canonical
strict-linker specs retain policy and diagnostic coverage across this boundary.
External overlap-analysis indices still use the separate fallible lookup.

Reserved bullet-rule specs are not evidence that stricter timing policy is
implemented or required. Their real bullet-bearing controls also run through
default validation: cross-speaker overlap, gaps, untimed turns, and exact-500-ms
self-overlap retain the adopted policy. CHECK's optional continuity flags are
observed separately. A paired E316 delimiter-deletion case distinguishes real
media bullets from bare timestamp text after an utterance terminator.

E744's phone-interval matrix covers both sides of the 1 ms media-boundary
tolerance, absent media timing, and the unsigned timestamp limit. Maximum
integer cases are robustness boundaries, not claims about real recording
durations. A borrowed `PhoneExtent` couples the first and latest observed
intervals; its presence certifies observation only, never valid ordering.
Bounds use saturating differences rather than overflowing tolerance addition.
The canonical contract keeps E742 interval-order evidence independent of E744
and proves validation preserves even invalid timestamps byte-for-byte.

Grouped E714/E718 controls and single-target deletions exercise the diagnostic
side of alignment: phonological/sign groups stay atomic in their own domains,
pauses appear in phonological positions, and action markers and their annotations
appear in sign positions. The contract pins displayed positions, descriptions,
the missing-target marker, and unchanged CHAT. It does not introduce another
counter or restate count/extraction equality: `PositionalDomain`, `AtomicUnit`
and the shared traversal remain the single policy owners. These authored pairs
specialize existing reference-corpus shapes rather than inventing model trees.

The E704 untranscribed-timing matrix pins the adopted CHECK133 rule: a timed
`xxx`, `yyy` or `www` turn constrains the same speaker's following speech just
as a lexical turn does. Transcription availability is not timing eligibility.
The canonical contract checks that lexical classification differs while all
four cases report exactly one E704 at the following bullet, preserve their
source, and accept the middle turn's exact-500-ms overlap. Retained real CHECK
observations agree with these four rejection claims.

The public collecting cross-utterance API also runs the authored E341 quotation
and E347 indexed-overlap controls and mutations with strict linkers off and on.
Disabling strict quotation checks must not suppress indexed overlap errors;
changing an overlap index must retain both orphan diagnostics. This is a
phase-specific policy contract, not full-file validity admission or a new
claim about CHECK's quotation policy.

The W347 same-speaker pair (formerly E704's marker case) distinguishes an
ordinary same-speaker continuation from one carrying a bottom overlap pair.
Both default and strict-linker configurations exercise these authored
controls; no new CHECK observation is implied.

E220's mixed and ambiguous language cases pair a digit-permitting candidate
with a candidate substitution that removes that permission. Both `+` and `&`
forms exercise the resolved candidate set: any permitting language suffices;
otherwise the diagnostic must retain the corresponding language interpretation.
These are parsed spec fixtures, not hand-constructed language resolutions.

The same E220 specimens and E504 header controls exercise downstream candidate
ordering, display, universal selection, and serialized language-resolution
identity. Universal selection is distinct from E220's permissive policy:
every candidate must qualify. The explicit `Unresolved` variant survives the
wire roundtrip; a vacuously true query over its empty candidate set does not
establish a language or authorize a language-specific operation.

Scoped E220 controls also run through NLP extraction in Mor, Pho, and Sin
domains. The enclosing language governs unmarked words and the Mor comma;
the word's own marker still wins. Extracted words resolve through their opaque
governing mark, preserving the source position captured during traversal.
CHECK rejects the Chinese-span digit control, so that observation is retained
as a scoped discrepancy rather than reported as parity.

Existing replacement and retrace reference files also have authored extraction
sequences for each domain. Mor selects replacement text and excludes retraced
or `[e]`-marked material; Pho/Sin retain the eligible spoken originals. Expected
sequences are not computed with the same selection helper as the implementation.

E370's CA repetition control and following-speech deletion exercise retracing
without a terminator. CA's terminator exemption does not waive the requirement
for substantive speech after a repetition marker. The pair tests those rules
independently, through the canonical spec runner rather than a fabricated tier.

Replacement-category spec pairs exercise omitted, untranscribed, fragment,
nonword, and filler filtering. Invalid examples retain their validation
diagnostics even when the extraction API can produce a sequence; extraction
does not certify validity or repair the source. Ordinary annotated-word
exclusion belongs to the shared scoped walker, while replacements carry their
own annotations into the replacement-specific selection path.

E769 pairs a comma control with a semicolon substitution, including nested
and retraced variants. The semicolon remains a typed separator for lossless
legacy parsing, but modern CHAT validation rejects it at its own span. The
extraction contract also verifies that this non-tag punctuation is not an NLP
word; that does not make the input valid. Current CHECK evidence supports the
rejection.

E243 ellipsis specs retain valid trailing-off and nested/replacement controls,
then insert U+2026 into word text. The diagnostic contract checks each rejected
word's full source span, exact multiplicity, and byte-preserving serialization.
CHECK accepts both controls and rejects both mutations; this grounds another
specific CHECK 48 shape, not every branch of that broad diagnostic.

Compound-part specs delete lexical material while retaining stress markers
before, between, or after compound joins. A typed progress state tracks whether
the current part has spoken material and whether a join has been crossed;
each join resets that evidence. E232/E233 cannot be bypassed by placing
prosody in an otherwise empty part. The corpus contract verifies exact codes,
source spans, and unchanged serialization. CHECK catches the leading case but
accepts the empty middle/final cases; its silence does not establish validity.

Prosodic measurement exhaustively matches the closed stress-marker enum.
Primary and secondary stress are the only representable variants; there is no
third, uncounted fallback. Existing E244/E247 controls and mutations remain
policy tests, while extending the marker enum requires handling it at compile
time rather than relying on another boolean-predicate test.

Roundtrip text-report tests use canonical transcript lines to check the
five-difference limit, actual truncation, missing trailing lines, and identical
text. Missing lines remain optional values until rendering; present lines are
quoted, so literal `<missing>` text cannot masquerade as absence. These are
report-format boundaries, not a claim that valid reference CHAT fails roundtrip.

Counts describing a particular contract are not a current whole-suite inventory.
Use the selected binary's test listing and execution summary to establish what
ran. A source-file count alone does not prove test discovery or execution.

## The gate registry

A repository-wide gate computes findings and must FAIL when there are any.
Written freehand that is two steps, and the second step is easy to omit: a
check inside `main()` that CI never invokes, a `#[test]` that prints its
findings and asserts nothing, a `--check-only` mode that reports "Found N
invalid words" and returns `Ok(())`, a coverage percentage compared to
nothing. Every one of those type-checks, because `()` and `Ok(())` are
perfectly good return types for "I printed something".

Registered checks implement the `Gate` trait in
`crates/talkbank-parser-tests/src/gate.rs`. Its `check` method returns an
`Outcome`: clean, failed or unavailable. The integration harness consumes that
verdict; a clean result also carries evidence of reads through its supplied
tree. This does not prove that the check recognized every violation or chose
the correct verdict. Keep the refusal probes, legal controls and documented
unproven rules. A separate integration test compares `ALL` with the source
`impl Gate for` declarations in both directions, catching unregistered checks
and entries without implementations.

Standalone inspection binaries are not automatically registered gates.
`validate_golden_words`, for example, has `test = false` in the crate
manifest. Running compiled test targets does not
execute their `main` functions. Establish the actual caller, failure behavior
and selected population before citing a tool as enforced coverage; a printed
percentage or an available executable is not that evidence.

### The ratchets among them, and how you lower one

Three gates hold reviewed baselines: `fabricated_ast` (a per-crate
`CEILING` on `new_unchecked` and `from_checked_literal`, and a
`PARSER_UNLOCATED_CEILING` on production `Location::Unlocated` in the parser
crates), `error_code_demonstration` (an
`UNDEMONSTRATED` list of identities absent from the canonical file snapshot), and `content_catch_alls` (an
`UNPROTECTED` list). Each baseline is a `const` in its own module, so lowering
one is an edit in the commit that earned it, reviewed like any other line.
There is no `--write`; instead **each gate names exactly what to edit**. The two list ratchets print
the entries that are accounted for and must go; `fabricated_ast`, whose
baseline holds numbers, prints its replacement row verbatim, so banking a drop
is a paste rather than a retyped number.

These counts are investigation tools, not CHAT policy. Backend/API-only
diagnostics must not force tree-sitter to reconstruct their diagnostic
identities. The inventory retains those identities explicitly while their
specs continue to enforce structural rejection and legal controls. A residual
entry does not claim the code has been reached or that coverage is complete.

Likewise, `fabricated_ast::BOUNDARY_SPANS` names reviewed diagnostic-admission,
splice-refusal and parsed-decoration tests. Their unknown-span sentinel counts
are checked exactly before the general count is computed; additions, removals,
missing files and unchecked-constructor substitutions refuse the inventory.
They are boundary evidence, not manufactured CHAT coverage. The general
per-crate ceiling remains strict. This lexical inventory does not prove test
semantics; retain the functional assertions and review same-count substitutions.

They need a Rust build:

```bash
cargo test -p talkbank-parser-tests --test integration gates:: --locked
cargo run -p talkbank-parser-tests --bin audit_gate_probes --locked
```

The first command selects the gate integration module, including its registry
and probe contracts. The second narrates the registered probes and returns
their aggregate verdict; its mutations use in-memory overlays, not checkout
edits. Review the selected/passed counts and prerequisite outcomes. Direct
execution defaults to the strict `pre-push` tier (the tier CI's test runs use)
unless `CHATTER_GATE_TIER` overrides it; `just test` and `just check`
deliberately select `inner-loop`, where some unavailable prerequisites can be
reported without failing the run.
Neither kind of unavailable result proves that the affected check passed.

## The layers

```mermaid
flowchart TD
    unit["Unit + integration tests<br/>(cargo test)"]
    specgen["Spec construct examples (one data-driven test)<br/>+ the claim-judging fixture corpus"]
    grammar["Grammar corpus<br/>(tree-sitter test)"]
    ref["Reference corpus<br/>(corpus/reference/)"]
    gates["Registered gates + CI"]

    unit --> specgen --> grammar --> ref --> gates
```

**Unit and integration.** `just test` selects compiled test targets with
`cargo test --workspace --tests --locked --no-fail-fast` at the inner-loop tier.
The `--tests` selection omits doctests; bare `cargo test` also runs doctests.
Run
`cargo test --doc --workspace` when you change public API examples.
`just test-all` combines strict workspace tests (the spec crates included),
doctests and derive UI tests. It is still not everything candidate CI runs.

**Grammar corpus.** `cd grammar && tree-sitter test`, the right gate for
grammar structure changes. It does NOT detect a stale `parser.c`; see
[Grammar Workflow](grammar-workflow.md).

**Reference corpus.** `corpus/reference/`, organised by surface
(`annotation/`, `audio/`, `ca/`, `content/`, `core/`, `edge-cases/`,
`languages/`, `tiers/`, `word-features/`). It must stay at 100%, but it is a
SYNTHESIZED regression signal, not a validity authority. When a change rejects
a reference file, adjudicate the FILE against `spec/`, the grammar and real
corpus data, and fix the data or move it to `spec/rules/` as an invalid example. Weakening the
parser to keep a reference file green is the one response that is always wrong.
The corpus is not "the ultimate arbiter of correctness"; that reasoning would
entrench a bad fixture.

### Successful reference transcript journeys

Every reference file has one independently attributable journey. Both
backends must produce an error- and warning-free parse, then pass complete
model validation under the file's name. Each CHAT output goes through the
same backend again and must preserve the model's meaning. JSON goes through
the published schema and validated import. The command-line JSON tests
exercise both layout choices.

```mermaid
flowchart LR
    Source[Authored reference transcript]
    Source --> Tree[Clean Tree-sitter parse]
    Source --> Native[Clean re2c parse]
    Tree --> TreeValid[Complete validation]
    Native --> NativeValid[Complete validation]
    TreeValid --> TreeChat[Write CHAT and revalidate with Tree-sitter]
    NativeValid --> NativeChat[Write CHAT and revalidate with re2c]
    TreeValid --> Json[Write JSON and check its schema]
    Json --> Imported[Decode and validate the imported model]
    TreeChat --> Equivalent[Compare with the producing model]
    NativeChat --> Equivalent
    Imported --> Equivalent
```

The reference suite shares each Tree-sitter fixture parse between the
roundtrip and the WOR projection journey. The projection builds the word-tier
model once, then consumes the same source-bound slots to check lexical
corroboration and word timing. A timed main utterance supplies no implicit
word intervals. Its authored `%wor` tiers exercise shorter and longer sidecars, equal-count
lexical drift, one complete sequence with all four adjacency classes,
and a partly timed sequence that retains every untimed slot in order.
The timing and CA overlap contracts read both already-admitted reference
models. The sibling overlap case uses the CHAT already written by the
roundtrip, with exact original marker order, relation and timing.

The reference population covers the three allowed duration header shapes:
`HH:MM:SS`, `HH:MM-HH:MM`, and `HH:MM:SS-HH:MM:SS`. The short range in
[clock contexts](https://github.com/TalkBank/chatter/blob/main/corpus/reference/core/clock-contexts.cha)
uses the same written endpoints in the duration header and timing tier, with
different units. The whole-file journey checks exact clock values and written
text for these cases and for the single-value and full-range duration examples.
The clock reference combines bare seconds, single points and both range
forms in one timing tier. The clitic dependency reference checks exact edges
and host relations from the paired MOR and GRA tiers on both admitted models
and the validated JSON import.
The authored specification exercises the public header and tier fragment APIs.

A passing reference journey establishes that the recorded inputs reached all
these boundaries. The coverage report below records the implementation
regions added by those journeys. The construct and combination inventories
track supported syntax, and the error specifications exercise invalid source.

## Coverage scope and completeness

Run this from a Chatter checkout with Rust's `llvm-tools-preview` component
and `cargo-llvm-cov` installed.

```sh
just coverage-authored target/authored-coverage
```

The report directory must be new so its profiles belong to this run.
`summary-full-authored.txt` covers standalone rule, notation and gallery CHAT,
their public parser fragments, reference-corpus conversion journeys and
alignment projections exercised with both reference and rule examples. `summary-with-deck.txt` retains
the examples-and-fragments population for comparison with earlier reports.
Both use the source classes in `scripts/coverage-scope.toml`. Cargo records
which test executable ran for each document suite. The collector exports
only those executables and the profiles in the run's own directory.
This matters when several runs share a Cargo build directory, where
older executables can still contain source maps from earlier revisions.
The reference journeys add profiles after the examples export and must
reuse the same test executable, verified by its path and SHA-256 digest.
The run records the number of authored reference
files and requires one successful roundtrip per file. Named controls exercise
strict linker import, generated word timing, and the fixed point of a
whole-utterance language rewrite on both parsers. The source-bound repair
control reuses a reference fixture's parsed model and checks the exact
output after replacing a comment with UTF-8 text and deleting an utterance.
The run also includes the alignment contracts.
The ordered annotation journey observes the source ranges and display order
on the same models used for the two backend roundtrips. The optional word
timing journey also checks where each supplied interval binds after validating
JSON import.

The report retains source identity, executed commands, the executable hashes
and profile list for each LLVM export, summaries, uncovered spans and a
digest manifest. A clean checkout yields a
revision-bound receipt. Reports taken during local edits are marked
exploratory. The interface subtotal can include instrumented derive macros
run by the compiler. Use the scoped language rows and uncovered inventories
to compare fresh builds and builds that reuse intermediates.

```mermaid
flowchart LR
    authored["Standalone authored CHAT"] --> documents["Whole-document examples"]
    authored --> fragments["Public fragment deck"]
    reference["Authored reference corpus"] --> journeys["Validated models from both parsers"]
    journeys --> output["CHAT and JSON roundtrips"]
    journeys --> positions["Check authored scope and timing positions"]
    reference --> repair["Repair a reference transcript and compare exact output"]
    authored --> rewrite["Rewrite authored language markers and reparse the output"]
    documents --> observed["Record executed binaries and run profiles"]
    observed --> examples["Export examples"]
    observed -->|Same executable bytes| extended["Admit reference runs and profiles"]
    journeys -->|Verify observed population| extended
    repair --> extended
    rewrite --> extended
    extended --> allDocs["Export examples and reference journeys"]
    fragments -->|Cargo artifact and run profiles| deck["Spec workspace LLVM export"]
    deck --> comparable["Examples and fragments summary"]
    examples --> comparable
    deck --> full["Full authored summary"]
    allDocs --> full
    comparable --> scoped["Classify source ranges and write the receipt"]
    full --> scoped
    scoped --> admitted["Verify the clean Git tree and receipt digests"]
    admitted --> ranked["Rank files by missed language regions"]
    ranked --> seed["Measure an authored seed in the probe executable"]
    seed -->|Represented targets missed by the seed| witness["Qualify a variant with both parsers and CHECK"]
    witness --> shrink["Try grouped model-owned utterance removals"]
    shrink -->|Same regions reached and CHECK accepts| witness
    ranked --> journey["Replay an exact authored test in the recorded executable"]
    journey --> evidence["List reached spans and count missed or uninstrumented targets"]
    witness -->|Measure updated examples| full
    admitted -->|Two receipts with the same measurement setup| compare["Compare execution on unchanged source ranges"]
```

```sh
just coverage-worklist target/authored-coverage crates/talkbank-model/src/validation 12
just coverage-targets target/authored-coverage crates/talkbank-model/src/validation > target/validation-gaps.tsv
just coverage-compare target/authored-coverage target/after-example
```

The worklist verifies the clean Git commit and the digests of the full authored
summary and gap inventory. It ranks files by missed language regions and prints
the first source span for each. The optional scope accepts a repository-relative
file or directory. Higher counts help find clusters to investigate. One CHAT
construct can reach several regions, and a forgotten fallback can account for
several gaps by itself. `coverage-targets` emits every scoped gap in source order
as `file<TAB>line:col-line:col` for a probe runner.

For a candidate example, run the example checks and CLAN CHECK, then measure it
from a clean commit. Compare the two receipts in the checkout path used to
produce them. The comparison uses the union of the document, reference and
fragment observations. A newly covered region must occur at the same coordinates
in both measurements on unchanged source and change from missed to executed. A
regression is the reverse. Changed source and absent instrumentation are
reported as incomparable, so removing a branch cannot register as a new hit.
The comparison takes the compiler and coverage tool versions, scope and
measurement scripts from the receipts and their commits.

Use the existing authored examples to build the smallest witness for a reachable
gap. Keep a new example when it demonstrates a distinct language behavior or
protects a real parser, validation, alignment or serialization boundary. When
the missing execution is an impossible state, strengthen the owning types and
record what they made unreachable. Treat a search that finds no witness as an
open investigation. Keep the compact comparison result and remove disposable
per-run coverage exports and profiles when the batch is complete. To reuse
instrumented Cargo intermediates across reports, set `CARGO_BUILD_BUILD_DIR`
to the same dedicated directory for each run. Give each run a fresh report
directory so its profiles remain isolated. Set a storage budget and eviction
condition for the persistent build cache.

Coverage search restricts generation to regions represented in the peer
executable that the unchanged seed leaves uncovered. Targets absent from that
executable remain in the authored worklist. Try a different measured journey
when the report shows missing instrumentation.

The witness reducer first tries removing larger groups of complete utterances
and their dependent tiers, then splits unsuccessful groups down to individual
utterances. Each proposal uses the accepted model's byte ranges and preserves
headers between removals and any claimed terminator. Both parsers, exact
region hits, and CLAN CHECK qualify a shorter candidate before its model
supplies the next set of removal ranges. The shrink budget bounds the number
of proposed transcripts measured. `just check-coverage-search REPORT` reports
native search and reduction runs separately using an authored timed-pause
control.

### Measure what a test does with authored CHAT

```sh
just coverage-journey target/authored-coverage target crates/talkbank-model/src/validation \
  reference temporal_from_source::speaker_timing_findings_are_the_reported_diagnostics
```

Use a current full authored receipt and an existing scratch directory. `reference`
selects the parser-tests integration executable and `peer` selects the re2c
integration executable. The command uses each executable's recorded digest and
requires exactly one passing test. It runs no Cargo build. It profiles that test
alone and prints a TSV of newly reached target spans, then removes the temporary
profiles. Targets with no matching region in the chosen executable are counted
separately from represented regions the test did not hit.

Use this to tell whether a gap needs a new transcript or an extra operation on
an existing transcript. For example, a merge timing edit requires a merge draft,
and displaying a structured timing finding requires a consumer to read it.
Replay reports the measured operation's contribution to the worklist. Review
the operation against the authored language population before crediting any
hits there. A TSGU traversal investigation starts with an expected Tree-sitter
node on an authored example and checks how the generated view delivers it to
the parser's lowering code.

### Search for small authored witnesses

```sh
just coverage-search target/authored-coverage corpus/reference/content/pauses-timed.cha \
  target/pause-witnesses crates/talkbank-parser-re2c/src '2:01.25'
```

Supply a committed authored seed, a source scope from the worklist, and a CHAT
timed-pause duration. The model's content walk selects pauses, including those
inside groups. Each edit uses the same checked pause constructor and CHAT
writer as the library. The search deduplicates variants and can apply successive
edits to a transcript only after both parsers agree and it passes validation and
serialization. The candidate and depth limits bound this search. It reuses the instrumented native test
executable from the coverage report. Keep that executable and the report until
the search finishes, and run from the same clean checkout and toolchain. Set
`CHATTER_CLAN_RUN` to the newest CLAN CHECK wrapper, as for `just examples-check`.
The search observes code instrumented in that peer executable. Other authored
journeys may exercise code linked only into their own executables.

```mermaid
flowchart LR
    subject["Verified report and authored seed"] --> variants["Apply typed pause edits to an admitted transcript"]
    subject --> control["Measure the seed in the same executable"]
    variants --> peers["Compare validated models and roundtrip each variant"]
    subject --> directed["Generate a candidate with an explicit semantic error claim"]
    directed --> reject["Compare clean parses and check the claimed validation refusal"]
    reject -->|Claim met on both parsers| evidence["Record exact region hits and the independent CHECK verdict"]
    control -->|Exclude unchanged-seed hits| evidence
    peers -->|Admitted model supplies next edit sites| variants
    peers -->|Qualified batch| hits["Match measured regions to the scoped gap list"]
    control -->|Exclude unchanged-seed hits| hits
    hits --> bisect["Bisect batches that reach a target"]
    bisect --> check["Run CLAN CHECK on each proposed witness"]
    check -->|Accepted| shrink["Remove utterances while retaining hits and both qualifications"]
    shrink --> receipt["Keep candidate CHAT and exact regions for review"]
```

The native oracle uses the same peer comparison as the authored coverage run.
It retains one validated model from each agreeing pair through JSON and CHAT
serialization. The reducer uses that model's canonical utterance ranges to
remove the main tier and its dependent tiers while retaining preceding headers.
If any variant fails qualification, the tool measures the
admitted subset in a fresh process before assigning hits. A CHECK refusal
leaves the target open for another variant. The result lists qualified witnesses
and observed region hits. Promote an example through the usual spec or
reference journey and remeasure the canonical authored population to claim a
coverage gain.

The native batch probe also accepts a semantic-refusal claim naming an error
code and a one-based line. Both parsers must produce identical, error-free
parsed models. Each validation must refuse for exactly that error at that
line. This route supplies a coverage observation, with no mutation or
reduction sites for the refused model. Record what CLAN CHECK did alongside
the Chatter result. A valid comparison uses the existing roundtrip route.

Run `just check-coverage-search target/authored-coverage` to replay a positive
control. The search retimes pauses in an untimed authored seed, attributes a
timed-pause hit to one variant, and removes utterances while retaining the hit
and approval from CLAN CHECK. This control uses already-covered regions to
qualify the search even when the current gap list yields no new witness.

`just grammar-minima terminator` lists each grammar alternative and its
shortest derivation made entirely from literal terminals. Use these fragments
to choose a branch to exercise inside an existing authored transcript.
Alternatives requiring an unbound regular-expression terminal are reported as
`null`. Reparse the resulting CHAT in context and apply the peer, validation,
serialization and CHECK evidence above before treating a variant as a witness.

```sh
just check-terminator-variants corpus/reference/content/terminators-standard.cha /path/to/scratch
just coverage-search-terminators target/authored-coverage \
  corpus/reference/content/terminators-standard.cha target/terminator-witnesses \
  crates/talkbank-model/src/validation
```

The first command qualifies variants with the normal integration executable,
using the authored example's filename and default validation rules. The second
looks for coverage hits with the instrumented executable from a full authored
receipt. Both derive the replacement spellings from the grammar and use the
validated model to select an existing main-tier terminator. A candidate must
retain the requested terminator at the edited byte range in its parsed model.
The witness reducer rebases that range when it removes an earlier utterance and
keeps the utterance that owns the target. The coverage search also reports which
scoped targets lack instrumentation in the seed profile.

The grammar-node inventory (`corpus_node_coverage`) measures concrete named
node presence, with explicit exclusions; it does not establish construct
combinations, semantic validity or Rust code coverage. Its result refuses
success when any input contains ERROR or MISSING nodes, even if every required
kind appeared. A paired instrument test preserves both the clean complete
control and the complete-but-recovered refusal. Keep this distinction when
using the inventory to select new reference cases.

An excluded node appearing is a policy-review trigger, not automatic progress.
The absent-node list includes unselected lexical alternatives, generic validation
fallbacks, recovery syntax and unsupported declarations. For example, clean CST
recognition of `@Thumbnail` still leads to E525 refusal during model lowering;
its witness belongs in the error specs. Verify support and validation before
promoting a specimen or removing an exclusion. Do not change denominators simply
to make the node inventory read 100%.

`core/headers-ses-vocabulary.cha` promotes the authored E546 legal control into
the reference corpus: standalone ethnicity values accompany combined
ethnicity/SES fields. Its explicit contract requires clean parsing, model
validation, all eight ordered SES payloads and exact CHAT output. The grammar
inventory therefore counts `ethnicity_value` instead of excluding it. Invalid
component mutations remain owned by the E546 specs, not the valid corpus.
When adding a file, verify that file-glob test discovery has rebuilt; a cached
integration binary can retain its previous case list. An explicit fixture
dependency and a nonzero named test witness prevent mistaking that old list for
verification of the new specimen.

`tiers/comment-media-segments.cha` is an authored combination control: pictures
can lead and repeat in `@Comment` and `%com`, with timing bullets and wrapped
text between them. Its public admission contract retains exact source/output
and an insta snapshot of the parsed header/comment/action segment sequences.
Independent picture, timing and continuation checks precede snapshot acceptance.
The parser retains the checked picture-filename proof until consuming it into
the owned picture segment; no intermediate plain string erases that proof.
This local producer guarantee does not certify arbitrary model construction or
remove recovery checks.

Fragment-coordinate limits belong to the API-boundary track. Small UTF-8 inputs
at boundary origins exercise checked byte extents without allocating enormous
CHAT files. The public-boundary tests require exactly one rejection diagnostic,
no invented source location, correct multi-step offset rebasing, and unchanged
snippet-relative context and unknown spans. These are coordinate/API contracts,
not new CHAT specimens or canonical coverage credit.
The same track checks diagnostic presentation with a downstream producer's
out-of-range offsets. An invalid start clamps to inclusive EOF, never the byte
before EOF (which may split a multibyte scalar); an invalid end clamps to EOF
without changing a valid start. ASCII, two-/three-/four-byte final scalars and
newline controls preserve sliceable source/context spans and the original
internal-failure identity. These injected locations are not parser recovery
specimens or evidence that any CHAT construct generates such offsets.
The public dependent-tier parser is checked separately from the range helper:
MOR/GRA, PHO and SIN slices from reference CHAT preserve their payload and exact
tier span across `i32::MAX` and past the former 32-bit byte extent. A range
whose end overflows `usize` must refuse admission with one location-free
diagnostic, without entering ordinary parser recovery.
The same track checks that mixed input findings and internal failures retain
their order and payload, reject completion regardless of severity or validation
profile, and propagate truncated diagnostic-output failures.

Replacement admission is nonempty in Rust, JSON and both parser backends.
`ReplacementWords::new`/`TryFrom<Vec<Word>>` return a typed error for empty input;
`Replacement::new` consumes that admission proof. Element editing cannot resize
the list. To filter or rebuild it, consume `into_vec` and re-admit the result;
an empty result is a decision for the caller, never a fabricated replacement.
Canonical replacement workflows still check valid spelling, ordering and writer
refusal. Separate API-boundary tests check empty constructor/JSON refusal.

Re2c tokenizes the replacement opening separately and uses its existing word
productions, with a required first word and an optional remainder. Conversion
neither reparses text nor falls back to a plain word. The reference compound and
multiword alternatives check full-file source spans; the E208 specimen and
unclosed-bracket controls require parse rejection. E208 has no model emit
site; it is not preserved through an impossible empty model value. The
primary parser's E376/E342 recovery remains. Re2c spacing diagnostics identify
its opening token rather than duplicating tree-sitter recovery locations.

A coverage percentage answers which instrumented code ran in one selected
configuration. It does not establish that every supported source file, feature,
platform or generic instantiation was present. Keep the two acceptance questions
separate; missing executable code is not covered code.

| Evidence | What it establishes | What it does not establish |
| --- | --- | --- |
| Canonical spec/reference workflows | Observed parser, model/validation and transform behavior for authored controls and errors | Completeness of supported CHAT or unlinked code |
| Source census and macro attribution | Written bodies and explicit ownership of macro invocation sites | Every derive expansion or generic instantiation |
| Feature-specific public workflow tests | Behavior in the selected configuration | Other feature combinations or platforms |
| Fault-injection boundary tests | Tool-failure and refusal contracts | Additional malformed-CHAT specimens |
| Build/package/platform checks | The particular build, installation or platform boundary checked | Canonical semantic coverage or native UI acceptance |

The canonical harness enables model `async` and `channels` together and uses
the transform's default `validation-runner` feature. Test runner-disabled
consumers separately: workspace feature unification can conceal a missing
feature guard. Do not blend these checks or internal unit-test profiles into
canonical coverage totals. Generated code must remain separately identified.

Configuration review must also follow conditions that are not Cargo features:

- Trace parent modules before treating a condition as production code. The
  async module's `all(test, feature = "async")` controls, runner fault-injection
  variants and pointer-width checks inside test modules are test-only surfaces.
- `docsrs`, `doc` and `doctest` select documentation/compiler support; they do
  not establish runtime platform behavior.
- The directory walk in `paths.rs` identifies directories by device/inode on
  Unix and by canonicalized path on non-Unix targets. A Unix symlink/cycle
  test does not exercise the other implementation or establish Windows behavior.
- Generated traversal has `debug_assertions`-gated memo-query instrumentation.
  Audit generated conditions through their source owner and actual output,
  separately from handwritten code. A feature matrix alone does not prove
  equivalence between debug and release builds.

The syntax classifier intentionally leaves macro expansion and inherited
configuration unresolved. Inspect its source-bound attribute ranges and their
owners; neither an indexed search nor a count of attributes is a completeness
certificate for compiler-expanded code or external build inputs.

Report three distinct evidence tracks: canonical spec/reference workflows,
API/internal-failure boundaries, and their combined coverage. The initial
boundary population reuses `closed_newtype_consumer_view` and
`public_error_types`; these are API contracts, not additional CHAT specimens.
Its catalog-boundary module now consumes actual `FixDiagnosis` findings:
callers cannot construct a `FixFinding` from an independent diagnostic code
and location. Valid words and canonical/URL media headers do not issue the
selected repair findings. An actual unsupported grammar finding remains
unsupported, while authored marker/comma findings provide positive controls
against an always-refuse catalog. Compile-fail controls separately check
forbidden construction and association. Keep these API-boundary obligations
distinct from canonical repair workflows; moving ownership into types does not
turn compiler refusals into additional malformed-CHAT coverage or eliminate
the need to test diagnosis and repair policy.
The JSON-export boundary module supplies a deliberately failing downstream
serializer to each compact/pretty, schema-checked/unchecked API. Each must
invoke it once, return no output, and retain the underlying serialization
error instead of claiming schema invalidity. Generic intermediate arrays are
permitted by unchecked export but refused by the CHAT schema; malformed JSON
retains its decoding error and position. These are generic wire/API contracts,
not extra CHAT fixtures or evidence of embedded-schema load failure.

The scalar semantic-equality boundary module checks the public `SemanticEq`
implementations for `char`, `i8`, `i16`, `i32` and `i64`. Distinct case/accent
scalars, Unicode boundary scalars, signed extrema and values around zero
must remain distinct; every selected value must equal itself. These are direct
downstream API contracts, not fabricated AST fields or additional CHAT fixtures.
Their execution belongs only to the boundary and combined tracks, never the
canonical spec/reference totals or a claim of generic-instantiation completeness.

The filesystem boundary module owns public discovery and resolved-location
contracts previously tested inside the libraries. It preserves argument
expansion, stable identity/deduplication, relative paths, link-follow/skip/cycle
policy and explicit missing/dangling-link failures. Temporary empty files are
filesystem witnesses, not CHAT specimens; their profiles belong only to the
boundary and combined tracks. Native Windows path behavior remains a separate
platform obligation when these tests execute elsewhere.

The canonical `transform_corpus::discovery_contracts` workflow copies an
unchanged authored media-spec control into a temporary directory tree. Public
discovery and argument expansion select each distinct stored location once,
then named admission retains the source, its normalization warning and stored
spelling through ownership transfer to valid CHAT. Directory selection excludes
sidecars and non-transcript extensions; an explicitly requested extension is
still admitted. Unix link traversal covers linked files, linked directories
and cycle termination. This is a source-positive workflow, distinct from the
empty-file filesystem boundary witnesses; native Windows link behavior is not
established by its Unix-specific assertions.

The word-only regeneration contract carries W110 and the original stored name
through pending admission, a consuming edit and fresh pending completion.
Writing an actual reference bullet then completes construction admission.
Empty-model validation refusal and retained parser recovery exercise the two
failure outcomes with their original name. Each scenario starts from the
public timed reference and its authored timing-removal derivative. Compiler
controls prohibit mutating a pending snapshot, publishing a draft and consuming
one draft twice. These controls protect the phase graph while the real source
rows exercise timing policy, W110, model mutation and recovery.

The failure-evidence consumer contract carries an explicitly injected producer
fault through diagnostic admission, ownership transfer and the public pipeline
error. Its user-facing text must state that validity was not determined; the
original diagnostic and source location survive recovery of the error payload.
The model-admission boundary also injects diagnostics through the public mutable
alignment-evidence field of an otherwise admitted reference document. Under
structure-only policy, E001 remains a tool failure regardless of severity or
diagnostic ordering. Reporting and refused `into_rejection` preserve the working
document, policy, stored name and all diagnostics; a truncated report remains a
failed write. Warning-only admission and ordinary input rejection are distinct
controls. These injected findings are not source gold or extra invalid CHAT
specimens, and do not prove fault production under alignment recomputation.
Keep existing canonical tests in their original population, including public
output-refusal and cache/lifecycle workflows already measured there.

The `transform_corpus::utterance_split_contracts` family owns the public
reference-backed split workflow contracts: word-timing and morphology admission,
atomic annotations, source-bound tier-loss receipts, and timeline-bound speaker
ownership. Its snapshot retains the authored child timing and `%wor` output.
Private group representation, the private retrace helper, and constructed empty
word-timing controls remain unit tests; those profiles do not enter canonical
coverage. The speaker-replacement contract compares authored reference utterances
with and without replacements, requires exact spoken-original support on both
sides, preserves confidence/wire evidence, and verifies neither input changes.

The `replacement_admission_contracts` family owns the existing public fixed,
planned and adaptive tier-removal contracts. Reference word timing and generated
error-spec fixtures exercise preservation, selective removal, source-bound loss
receipts, retained-source refusal and consuming pending word-timing completion. Its receipt
snapshot preserves the original source spans and recovery/validation causes.
The connected `source_admission_contracts` family carries complete producer
preservation into borrowed/owned source output, retains authored whitespace,
refuses duplicate-language source and preserves admitted policy/JSON semantics.
Synthetic producer faults, constructed empty output, forgotten parse provenance
and arbitrary non-CHAT input remain separate unit/boundary controls. Relocation
does not turn these controls into new CHAT specimens or change removal policy.

Measure the combined track with both populations in the same pinned runner,
source revision, feature configuration and instrumentation. LLVM then counts
shared lines, regions and branch outcomes once. Never add covered counts or
percentages from separate runs. All three tracks retain identical source
exclusions and distinct comparison identities; report each separately and keep
source/feature completeness as an independent obligation. A configured track or
a passing uninstrumented test is not a coverage measurement.

For macro and generic APIs, identify the actual type-specific public workflow;
an executed shared source line does not prove that every expansion ran. A source
classifier's unexpanded attribute/token inventory is a list of obligations, not
a compiler expansion or a reachability proof. Preserve internal-failure and
recovery handling until producer invariants justify narrowing it; do not invent
CHAT fixtures solely to force tool faults or remove code from the denominator.
An unused generic coverage record need not identify an untested concrete type.
Rustc can emit dummy records with placeholder type arguments even when downstream
code instantiates the same library function. Check concrete function counts,
region counts and binary symbols against the pinned compiler's
[unused-function mapping implementation](https://github.com/rust-lang/rust/blob/2e2b193f8ada105f27608b7be81c293e0d7292cb/compiler/rustc_codegen_llvm/src/coverageinfo/mapgen/unused.rs)
before inventing a fixture. This does not justify dropping records or changing
coverage denominators; retain the raw result and document the bounded attribution.

The tier-construction reference contract exercises macro-generated lexical
wrappers through borrowed/owned construction, text views, formatting and JSON.
Nonvocal constructors preserve parsed labels across begin, end and simple forms;
these open wrappers do not confer validation or source-ownership proof. Reuse
retained per-type function/region mappings when checking expansion execution,
keeping unexecuted generic instances distinct from executed shared lines.
The header-text contract independently requires reference witnesses for all 23
selected wrappers: PID, situation, gem label, tape location, location, room
layout, birthplace, transcriber, warning, activities, background, page, videos,
thumbnail, font, window, color words, participant name/role and ID
corpus/group/education/custom fields. Each preserves its parsed payload
through borrowed/owned constructors, From, AsRef/Deref, Display, WriteChat and
JSON reconstruction, while rejecting non-string JSON. Interned roles are tested
for text/value equality, not an unsupported universal pointer-identity promise.
Rebuilding a header field
is not semantic validation; structured headers and checked filename/date fields
retain separate admission contracts. These per-type witnesses close the selected
adapter contract, not universal macro or feature completeness.

## Running specific tests

```bash
cargo test -p talkbank-model                      # one crate
cargo test -p talkbank-parser-tests --tests mor   # by name filter
cargo test -p talkbank-model -- --nocapture       # show stdout from passing tests
```

`--nocapture` goes after `--`; it is an argument to the test harness, not to
cargo.

## What to run when

| What you changed | Run |
|---|---|
| Grammar (`grammar.js`) | the whole [Grammar Workflow](grammar-workflow.md), including the typed-traversal regeneration |
| Parser (CST to model) | `cargo test -p talkbank-parser`, plus parser equivalence and roundtrip |
| Model (types, validation, alignment) | `cargo test -p talkbank-model`, plus roundtrip |
| CLI | `cargo test -p talkbank-chatter` |
| LSP | `cargo test -p talkbank-lsp` |
| Spec files | regenerate per [Spec Workflow](spec-workflow.md), then `just test-spec` and the gate registry |
| Either registry (symbols, form markers) | `just test-spec`, which includes the drift gates |
| Before pushing a candidate | `just check`, commit, then `just push-candidate <name>`, which pushes HEAD to `candidate/<name>`, runs `just check-local-only` unless it already passed on that tree, and posts the `local-only` commit status; use it only with publication authorization. Candidate CI is the gate; `just gate` is an optional full local run |

## Mutation testing

Mutation testing is an optional, explicitly scoped investigation, not part of
the configured CI or a routine post-change requirement. It complements rather
than replaces canonical coverage, boundary controls and source/feature proof.

Before a run, identify the behavioral obligation and review the selected tests,
mutations and exclusions. A surviving mutation is a review candidate, not proof
that a validation rule can be silently disabled: establish whether it changes
supported behavior, whether the selected tests reach it, and whether their
assertions distinguish the changed result. Equivalent changes and execution
failures need separate dispositions; neither is a missing CHAT specimen.

The root `mutants.toml` excludes the generated traversal file and selected
functions. Those exclusions limit what the experiment can establish; they do
not prove the excluded behavior correct. Review generator inputs and consumer
contracts when investigating generated behavior. Do not hand-edit generated
code or infer generator correctness from an excluded population.

Choose build scope and concurrency for the selected experiment and available
resources. Retain actual timing and peak-memory observations with its source,
tool and configuration identity; an old workspace memory estimate is not a
universal per-job budget. No mutation run is required merely to edit this guide.

## Adding tests, and when not to

Before writing a test, ask whether ownership, a validated constructor or a
consuming phase transition can make the bad state unavailable to callers.
Then test the boundary that establishes that invariant. A private field does
not prove its constructor checks the right condition, and a deserializer or
conversion can accidentally bypass admission.

Keep constructor rejection and legal-boundary controls, wire-format tests,
policy tests, parser/formatter roundtrips and public-boundary regressions.
Compile-fail controls can verify that forbidden transitions are unavailable;
runtime controls verify the admission and behavior that types alone do not
establish. State each test's obligation rather than optimizing test counts.
Remove a test only when its specific obligation is genuinely redundant after
the refactor, explaining which owner or retained proof replaces it. Never
delete a boundary test merely because its successful result has a newtype.

When a test is the right answer:

- **Model behaviour**: the crate's `tests/` directory or a `#[cfg(test)]`
  module.
- **Grammar shape or validation contract**: add or update a SPEC and
  regenerate. A parser bug fixed without a spec will regress.
- **A repository-wide invariant**: use its existing owner and verification
  surface. A new automatic gate is a workflow change, not the default answer
  to a missing test; obtain the required approval before adding one.

### Mutable alignment fixture ownership

Use `SingleSpeaker::reviewed` when assertions need completed model findings and
alignment. The returned `ModelReview` retains the original source-bound model
and its computation. A test that needs a mutable raw model consumes that review
through `into_uncomputed`. Reusing the review avoids parsing or aligning the
same fixture again just to recover its existing results.

GRA row corruption contracts deserialize explicit JSON into an utterance.
Producer rows are read-only. Keep row-order, first-row precedence, missing-row
and out-of-range endpoint cases at that wire admission boundary. Native CHAT
contracts cover actual clitic hosts, punctuation chunks and diagnostic columns.
Source-coordinate assertions require the producing native cursor.

Mutable-view contracts compare `UtteranceTiers` and serialized CHAT for authored
content, then observe withdrawn runtime evidence explicitly. Callback repair
contracts use a real source rejection and consuming repair owner. Independently
injected cached findings no longer describe a constructible producer state.

### Producer evidence and privileged fixture callers

Computed GRA correspondence carries its counts and matched-head observation.
Wire decoding reconstructs explicit rows and performs endpoint admission before
graph rendering. Native/source contracts cover the actual count and diagnostic
policies. Wire contracts cover row order, first-row precedence, missing sides and
out-of-range values. Their common serialized representation has no runtime proof.

Private fields belong to the admission module. Compiler controls should attempt
reconstruction from an ordinary fixture nested under the consuming module. Such
a fixture can have greater access than a standalone downstream crate. A positive
control compiles the actual module graph before targeted refusals. A disposable
relaxed-visibility control establishes that field privacy blocks the attempted
substitution. Its copied sources stay outside the public tree.

Header-selected word-timing contracts retain actual source bytes and consuming
admission through their original full, partial, drifted and recovered timing
outcomes. `WordTimingPlan` cannot route tiers, `RetainAll` cannot hold a deferred
word value and the selected completion enum cannot be used as a routing owner.
Those illegal operations require compiler refusals. Source cases retain tests
for their actual bytes, removal receipts, source order and complete findings.
