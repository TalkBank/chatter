# LSP Testing and Diagnosis

**Status:** Current
**Last modified:** {{git-dates:page}}

For editor setup and a first diagnostic/edit cycle, use
[Editor Integration](../chatter/user-guide/editor-integration.md). This page is
for contributors investigating the server or its protocol boundary.

## Start with the observed boundary

Distinguish failure to launch, failure to initialize, failure to attach a CHAT
buffer, and a wrong result after a document update. Record the selected binary
path, server version from initialization, client version, filetype and whether
the CLI was reading the same saved bytes. Avoid changing a transcript merely to
silence a suspected tool defect.

The standalone `talkbank-lsp` executable speaks LSP over stdio; stdout is not a
log stream. Use the editor client's LSP log to inspect startup failures and
protocol traffic. That traffic can contain full document contents and paths,
so use synthetic/reference input and inspect any log before sharing it.

The library emits Rust `tracing` events, but the current standalone entrypoint
does not install a tracing subscriber. Setting `RUST_LOG` alone is therefore
not a supported promise of server-side debug output. An embedder must configure
its own subscriber, send logs to stderr or another sink, and keep stdout clean
when using stdio transport. Internal log labels are not a public protocol contract.

## A bounded manual editing drill

Use a copy of a canonical reference transcript or the tool-generated practice
file from the user tutorial. Keep the original. Check behavior after changes,
not only after opening the document:

| Edit or action | Observation |
| --- | --- |
| Remove and restore an ordinary utterance terminator | The missing-terminator diagnostic appears, then clears |
| Edit one utterance's words | Diagnostics and hover reflect the new buffer rather than stale content |
| Insert or delete an utterance with its dependent tiers | Positions and remaining tier relationships update coherently |
| Change participant or language headers | Context-sensitive diagnostics are recomputed for the changed facts |
| Edit around a non-BMP character or CRLF line ending | Highlights, edits and diagnostic ranges use the right positions |
| Request formatting or a quick fix | Review the returned edit and its scope before saving |
| Close the document and editor connection | Diagnostics clear as appropriate and the server exits normally |

The public contract is correct current results, not a particular internal
incremental/splice log path or an assertion that diagnostics never redraw.
A fallback may be correct. Investigate performance separately with the input,
operation and timing retained; do not prescribe a fast path before checking its
preconditions.

## Automated protocol contracts

Incoming ranged changes first construct `AdmittedDocumentEdit`, which holds
the mutable source revision together with ordered UTF-8 byte boundaries.
Construction distinguishes a valid boundary (including protocol line-end
clamping) from a split UTF-16 character or nonexistent line. Only the admitted
capability can apply the edit. A rejected batch transitions the existing
document session to `AwaitingReplacement` and exposes no partly edited source.
Read-only position conversion retains its documented tolerant clamping.

The real-stdio `invalid_change_coordinates_require_a_full_replacement`
regression covers split start/end endpoints, a missing line, discard of an
earlier valid edit in the same batch, and full-text recovery. Library boundary
controls retain overlong columns, final empty lines and LF/CRLF/CR behavior.

The existing `position_conversion_tests` integration target includes position
conversion and real stdio lifecycle cases. Discover its actual test names before
selecting a focused regression:

```bash
cargo test -p talkbank-lsp --test position_conversion_tests -- --list
```

The `document_links` selection checks model-owned `@Media` references. Its
real stdio case preserves a quoted URL containing commas and a non-BMP
character, then changes the unsaved buffer to a local filename and removes or
malforms the header. It checks the exact UTF-16 filename range on LF and CRLF
sources. A local-file control checks extension resolution. Rejected media
headers do not acquire links from a second text parser.

The `scoped_find` selection exercises literal and regex queries on the
current revision, including overlapping literal hits, Unicode positions,
tier filters, and the same query after a ranged edit. Search visits each
match as the matcher finds it. The response borrows its tier, speaker and
line text from the analyzed revision until JSON encoding owns those fields.
Speaker and utterance queries also borrow their text fields through encoding.

```mermaid
flowchart LR
    request["Decode query and tier scope"] --> revision["Borrow analyzed revision"]
    revision --> span["Admit each selected tier's source span"]
    span --> hit["Visit and project each match to UTF-16"]
    hit --> response["Encode ranges with borrowed source metadata"]
    response --> current["Admit response for the current revision"]
```

The lifecycle selection is:

```bash
cargo test -p talkbank-lsp --test position_conversion_tests stdio_lifecycle
```

To exercise an unpacked native release executable with the same journeys:

```sh
TALKBANK_LSP_TEST_BINARY=/absolute/path/to/unpacked/talkbank-lsp \
  cargo test -p talkbank-lsp --test position_conversion_tests stdio_lifecycle --locked
```

`TestProgram::selected` admits the override before spawning: it must be an
absolute existing regular-file path. An invalid explicit override fails rather
than falling back to the Cargo-built executable. The admission test uses the
same runtime selection as the editor journeys, so a copied harness can qualify
an archive on another runner even when the build checkout is absent. Retain
the harness, package and binary hashes with the result.

### Framed replies and process lifecycle

The reader admits complete JSON-RPC frames before a journey can match them.
It reuses the header and body buffers and distinguishes clean EOF from a
partial frame. On disconnect, the editor joins the reader and reports its
framing error or clean EOF with the available child status. An open pipe
that exceeds the wait deadline produces a separate timeout. An incoming
server request can share a numeric ID with a client request. The reader
validates the envelope and discards messages the harness never awaits.
Numeric replies carry their admitted ID into the queue. Buffered replies
are keyed by ID, while notifications retain arrival order. Diagnostic
publications match their URI and either the expected document version or
the close receipt.

```mermaid
flowchart TD
    stdout[Child stdout] --> reader[Read complete frame and classify envelope]
    reader -->|Observed frame| inbox[Route admitted frames]
    reader -->|Other valid envelope| skip[Discard unobserved message]
    reader -->|EOF or framing error| finished[Retain reader result until join]
    inbox --> reply[Index buffered replies by client request ID]
    inbox --> notice[Read notifications in arrival order and match URI and version]
    inbox -->|Disconnected before expected frame| diagnosis[Join reader and observe child status]
    finished --> diagnosis
    reply -->|Exact null shutdown success| stopped[ShutdownEditor]
    stopped -->|Send exit while stdin is open| status[Reap child and join reader]
```

The normal teardown consumes the live editor when the real null reply admits
`ShutdownEditor`. Separate journeys still exercise malformed shutdown, exit
before initialization, exit without shutdown and EOF. The production
service classifies shutdown requests and exit notifications at admission.
Those calls observe lifecycle completion. Ordinary calls return the
underlying service future directly.

An in-memory framing control interleaves a same-ID server request, an
out-of-order reply and two documents with equal versions. Its truncated
trailer exercises the real reader's terminal result without launching a
child process. The framing controls also check duplicate lengths and
incomplete headers.


The `stdio_lifecycle::completion` selection checks the completion transport
boundary with a reference transcript: initialization advertises the triggers,
the server returns an explicit postcode edit, and a later buffer revision moves
that edit's UTF-16 range. It applies the returned edit through an incremental
`didChange`, then checks current-version diagnostics and formatted server text.
The source uses CRLF and non-BMP text before the target. This complements the
per-feature handler tests; it does not certify every completion context or an
editor's suggestion UI. A second journey types unfinished speaker and dependent
tier prefixes, applies the returned prefix edits, and completes valid content
through incremental changes in LF, CRLF and CR documents. Unknown names,
indented continuations and prefix-looking content must not receive draft edits.

The `stdio_lifecycle::diagnostics::code_actions` selection checks quick-fix
admission. Client diagnostics select matching current server diagnostics; stale
or foreign diagnostics cannot authorize edits. Fixes carry the document version
in `documentChanges`, so clients must advertise
`workspace.workspaceEdit.documentChanges`. Without that capability the server
does not advertise or return quick-fix edits; there is no unversioned fallback.
The tests include edits during the diagnostic debounce interval, close/reopen,
UTF-16/CRLF geometry, application of returned edits, and resulting diagnostics.
E305/E306 proposals come from the shared diagnosis-owned repair catalog: the
terminator is inserted before the typed line ending, and deleting an empty turn
with dependent tiers is withheld to preserve their ownership.
The `stdio_lifecycle::diagnostics::rename` selection checks the same capability
requirement for speaker rename, including direct requests from unsupported
clients. It checks revision numbers after buffer changes and reopen, exact token
edits with CRLF/non-BMP text, preservation of prose and other speakers, and the
diagnostics after applying the returned edits. The same selection checks invalid replacement and collision refusals, explicit
no-op requests, syntax-recovery refusal, and rename with missing metadata.
Shared transform admission owns replacement policy; feature controls cover
speaker-specific headers and other-speaker speech events.
The personal-header protocol case initiates rename from `@Birth of`,
`@Birthplace of` and `@L1 of` in an unsaved revision, with LF and CRLF.
It checks prepare-rename ranges, versioned edits, exact preservation of header
payloads and identity-like comment text, and diagnostics after applying edits.

Separate native controls distinguish equal-text/equal-version reopened documents
by their open-document identity. These guarantees concern server admission and
wire version binding; actual rejection of a late edit is the client's job and
is not established by a transport harness alone.

An invalid change batch puts the document session into an explicit
resynchronization-required state. That state retains the last observed version,
but exposes no source to features. The server clears published diagnostics,
logs a request for full text or reopen, and returns `ContentModified` for pull
diagnostics. Saves and later incremental changes cannot restore synchronization.
A newer full replacement (optionally followed by ranged edits in the same
batch), or close/reopen, restores normal operation. The reversed-range stdio
control checks these transitions, stale-version refusal, document and workspace
symbol withholding, and fresh diagnostics after recovery. Native controls also
ensure that retained analysis snapshots cannot pass current-revision admission
while the session awaits replacement.

The `stdio_lifecycle::diagnostics::recovery` selection checks PHO/MOD/SIN
recovery through actual open, change, pull/push diagnostics, repair and reopen
cycles with LF and CRLF. Formatting retains raw dependent tiers when a rewrite
is admitted. A separate unrepresented-suffix control requires formatting to
refuse an edit that would drop source content; repairing the buffer restores
normal formatting. The handler consumes the transform crate's `Rewrite` proof,
which checks ordered source-line content ignoring whitespace. This is a loss
guard, not semantic-validity or byte-identity certification.

Formatting also retains the producing open-document identity until response
projection. If that revision changes, closes, reopens (even with equal source
and version), or loses synchronization, the response is `ContentModified`.
Native admission controls exercise each transition between preparation and
projection; the stdio resynchronization journey checks formatting refusal and
recovery after reopen. Formatting reuses the document-owned admission used by
quick fixes and rename, without requesting diagnostic validation just to format.
Unlike a versioned workspace edit, a formatting response contains plain text
edits. This server-side check does not prove that a graphical client discards
an edit which arrives after another local change.

Completion, on-type formatting and linked-editing ranges use the same private
revision-bound response owner. Their producers read the captured revision and
cannot return their response after its identity changes. The resynchronization
stdio journey requires `ContentModified` from all four edit-related endpoints,
then verifies formatting and linked editing after reopen. Existing completion
and on-type journeys retain their positive edit/application controls. This does
not add wire versions to these protocol responses or qualify client-side races.

The editor sends `shutdown`, waits for its successful response, then sends
`exit`. Successful shutdown permits exit code 0; `exit` without successful
shutdown requires code 1. The client may retain its stdin pipe until the child
exits: EOF is not required. See the
[LSP lifecycle specification](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#exit).

The server's lifecycle owner distinguishes those states. The standalone
entrypoint also avoids waiting for Tokio's uncancellable stdin read after the
protocol session ends; embedders own their runtime teardown. Existing process
tests use bounded waits and child cleanup. A library-only test cannot establish
that an actual editor child shuts down.

Add cases to the existing owner for the affected feature. Keep shared CHAT
semantics in the parser/model/transform crates, not an LSP-specific text parser
or alignment implementation. LSP coordinates are UTF-16 code units; use the
shared LSP conversion helpers and retain non-BMP and line-ending controls.
Use the [contributor workflow](setup.md) for focused feedback and final gates;
this page does not create a separate automatic commit gate.

The position helpers and line-based feature readers share a source-bound
protocol-line representation. LF, CRLF and lone CR are line endings; CRLF is
atomic and a trailing ending starts an empty final line, as required by the
[LSP text-document contract](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/types/textDocuments.md).
Mixed-ending boundary controls check UTF-16 columns, non-BMP characters and
clamping. The real-stdio journey compares speaker symbol ranges and semantic
tokens across all three transports, then checks a ranged emoji insertion
without replacing the document. This does not normalize the caller's bytes or
promise identical source offsets across different transports.

Workspace symbols come from the current buffer's parsed headers and utterances.
The source-bound analysis supplies both structure and navigation ranges; a line
starting with `@` or `*` is not sufficient by itself. The real-stdio control
replaces a reference utterance with an unparsed draft, checks that the draft
is absent while healthy regions remain navigable, restores the utterance, and
closes the document. It runs across LF, CRLF and CR. Retained recovery structures
can remain navigable; a symbol is not a whole-document validity certificate.

Document outline, folding and code lenses also consume source-bound analysis.
Navigation, inlay hints and read-only commands share the immutable revision's
completed analysis. Typed model/CST views replace independent source/tree/model
loaders. A cold reader or writer initializes full analysis.
Rename borrows the diagnostic snapshot's own CST. A native
contract starts three competing readers, then requires the same model in a
validated snapshot. Authored E503/E702 inputs separately require retained
rejected/recovered models and snapshot refusal. Current-session admission still
withholds superseded read-only results. The stdio edit journey checks actual
feature responses against fresh-open diagnostics across skipped revisions.
Recorded producer findings exercise warning retention and intrinsic internal
failure before validation. Native recovery with deliberately missing findings
retains `UnreportedParse` and its explicit producer defect. These adapter controls
qualify injected effects. `SharedParsedValidation` retains writer parse admission
through accepted and rejected model outcomes. `ErrorFreeRevision` shares that
source-bound proof through `WriterSource`, which retains the producing analysis's
prepared geometry. The native snapshot contract reopens equal bytes in a distinct
source allocation, observes shared writer source/model ownership, refuses the old
writer response and admits the replacement writer. Response admission follows
projection. Superseded commands
return `ContentModified`. The filter journey checks unreadable bytes, repair and
the authored E514 input whose semantic rejection preserves writer admission.

Gem validation and navigation share the model's label-scoped `GemState`:
different labels can overlap, and an unmatched end cannot close another label.
Only located pairs project to editor ranges. Folding includes the full closing
header, including continuation lines. The stdio controls exercise bare,
mismatched, multiline and overlapping gems through unsaved buffer replacements
in all three line endings, alongside current speaker counts and their parsed
participant-header anchors. These are navigation controls, not a claim that a
paired region or displayed count certifies the entire file.

All advertised `workspace/executeCommand` operations keep failures separate from
successful payloads. Malformed arguments or an unknown command name produce a
JSON-RPC error with code `-32602`; an admitted command that fails during execution
uses `-32001`. Errors have no `result` field. Clients must handle the error before
using a result as transcript text, an ID line or structured data; the old pre-1.0
successful error strings are no longer returned. Feature services retain typed
domain errors until the single execute-command wire boundary.
The real-stdio controls enumerate advertised commands, reject missing arguments,
exercise unavailable documents and invalid ID fields, then verify successful
payloads after opening the reference document. Closing the document restores
unavailability rather than returning replacement text containing an error.

The `talkbank/scopedFind` command returns each match as `range`, `tier`,
`speaker` and `line_text`. `range` is an LSP range with UTF-16 `start` and `end`
positions; clients must use both endpoints, including their line numbers.
`line_text` is the original start-line preview, not a reconstruction of a
multiline match. This replaces the pre-1.0 `line`/`character`/`length` fields.
Matching retains original-source spans; it never projects offsets from a
lowercased copy. Plain queries are escaped literals with Unicode simple case
folding (the regex library's case-insensitive policy), including overlapping
matches. An empty plain query returns no matches. Explicit regex queries keep
normal non-overlapping regex iteration and zero-width matching behavior.
Invalid regex input or a source span that cannot select UTF-8 text refuses the
request with a JSON-RPC error. A match whose endpoint splits a CRLF pair or
exceeds the protocol coordinate space also refuses the request: rounding would
select different bytes. Use complete line endings in such queries. Representable
zero-width matches remain valid empty ranges.
The real-stdio regression covers Unicode search, source-line previews and
multiline literal/regex matches across LF, CRLF and CR. It applies the returned
range as an incremental edit, verifies the joined line and preserved suffix,
then searches the updated buffer. This is server/protocol evidence, not a
qualification of a graphical client's search picker.

Header quick fixes for missing `@UTF8` and `@End` consume the shared transform
catalog. Insertions use the first observed LF, CRLF or CR ending; a document
without an ending uses LF. Existing mixed endings remain untouched. An `@End`
repair inserts a separator only when nonempty source has an unterminated final
line. The real stdio control applies each versioned edit, checks current
post-edit diagnostics and refuses the stale action after repair. Catalog header
proposals do not change the CLI splice engine's utterance-only admission policy.

Speaker references honor `includeDeclaration`: `@Participants` entries are
included only when requested, while `@ID` metadata and other parsed speaker
uses remain references. Go-to-definition consumes the same occurrence
classification and reaches the participant entry through its contents wrapper.
The real stdio journey checks exact ranges under LF, CRLF and CR, declaration-only
buffers, unsaved removal/restoration of uses, and close. Speaker text inside a
comment is not a reference. Navigation through a recovered document does not
certify that document's validity.

Alignment inlay hints use each annotation's own tier-end position, before the
physical line ending. The MOR mismatch label belongs to the main tier; the GRA
mismatch label belongs to `%gra`, even when the main tier is outside the visible
range. The full UTF-16 position must lie in the requested half-open range: its
start is included and its end excluded. Unlocated or inexact source positions
produce no hint. Counts still come from the shared model's alignment results.
The real-stdio journey checks both mismatch kinds, GRA-only views, column-sized
ranges, Unicode, LF/CRLF/CR, repair/restoration of unsaved text and document close.
This is protocol evidence, not a graphical client's rendering qualification.

## Evidence limits

A real stdio client can verify initialization, document updates, requests and
shutdown without a graphical editor. It does not prove UI keybindings, extension
installation, user preferences, signing or another operating system. Record the
actual client, server artifact, platform and observed interactions. A successful
source build is not a released-binary or independent-user drill.

## Retained dependency graph projections

`DocumentAnalysis` owns its immutable model and a lazily created boxed graph cache.
Only requested utterances get completion cells. Each cell retains the complete
`DependencyGraphResponse`, including an unavailable outcome. Repeated requests
serialize that borrowed result directly. The initial request consumes graph
preparation and renders the output once.

```mermaid
flowchart TD
    analysis[Immutable analysis selects an utterance] --> cell[Acquire its completion cell]
    cell -->|empty| prepare[Prepare and render once]
    prepare --> result[Retain complete graph response]
    cell -->|complete| result
    result --> project[Serialize borrowed response]
    project --> current{Producing editor session current?}
    current -->|yes| reply[Return graph response]
    current -->|changed or reopened| stale[ContentModified]
```

The cache-map guard is released before preparation and projection. Concurrent
callers share one completion cell, and a projection may safely request the same
completed graph again. Keys use the selected utterance's private address identity
within the retained immutable model. The address serves solely as a private
identity key, and the model and its cache are retired together. Changed source creates
a fresh analysis and cache, while equal-source reuse retains the completed work.
`AnalyzedRevision` checks the current open-document identity after projection,
including close/reopen with equal text and version.

The cache retains one DOT string or unavailable reason per requested utterance
until its analysis is released. Preparation also uses temporary node, relation
lookup and resolved-edge vectors. These costs accompany the removed repeated
preparation and label copies. Allocation totals and throughput remain unmeasured.

The existing snapshot contract uses three competing native requests against a
MOR/GRA reference and requires identical completed graph objects. It reopens the
session during a cached graph projection and requires response withholding.
Incremental/fresh analysis controls compare graph responses across six edits and
require nested repeated projections to share the completed object. The real-stdio
execute-command journey retains wire checks across edits. External alignment-row
controls qualify missing, unmatched, reordered, duplicate and out-of-range rows.

Parse admission now lives in `diagnostics/analysis/parse.rs`, and graph retention
in `diagnostics/analysis/graphs.rs`. Their parent owns completed read-only
analysis. Completion context handling, compile-time admitted header templates and
native completion contracts also have separate modules. Empty labels and
descriptions in the server's header catalog fail compilation at template admission.

## Source-bound syntax input

Completion, alignment hover, highlights and navigation consume `SyntaxAnalysis`, a private-construction view borrowed from
one `DocumentAnalysis`. The view retains that producer's native tree and reads
its model and exact source through the same immutable owner. Callers cannot
supply a separate model, tree or string. Admitting the view reuses the completed
native parse. A direct analysis view owns a cloned Tree-sitter handle; an already
admitted syntax revision lends its handle through `Cow`. It performs no new parse,
validation or alignment computation.

```mermaid
flowchart TD
    source[Immutable editor source] --> analysis[Parse and complete analysis once]
    analysis --> model[Retained model and findings]
    analysis --> tree[Retained native CST]
    model --> syntax[Admit source-bound syntax view]
    tree --> syntax
    syntax --> completion[Compute completion edits]
    completion --> admission{Producing session still current?}
    admission -->|yes| reply[Return completion response]
    admission -->|changed or reopened| withheld[Withhold stale response]
```

The syntax view also admits a retained recovery tree. Completion can therefore
help with unfinished prefixes and healthy regions while actual parse and
validation findings remain attached to their analysis. Syntax admission grants
read access to the producing evidence. The existing `RevisionResponse` owner
still checks the selected editor session after the feature finishes.

Native completion fixtures use the same completed analysis and source-bound
view. `QuietAnalysis` consumes an analysis with no retained findings for legal
controls, keeping its completed validation and alignment. Refused quiet admission returns the complete analysis. Draft and rejected
controls reuse their actual source and recovery tree through that owner. Fixtures reuse the producer's tree,
eliminating their second native parse. Source edits create a new analysis.
Candidate rendering, participant contracts and source-edit contracts occupy
separate modules. The offered tier catalog uses a fixed array, removing its
per-request intermediate vector allocation.
The speaker contract exercises both declared participants and actual ID-only
input, with exact labels and token-edit extents. The missing-role control retains
the declaration's absence of a role through presentation.

These internal feature entry points accept one producer capability. Native
fixture admission supplies the same owner. Other model-only projections retain
their own ownership contracts. Native stdio journeys
qualify transported edits across LF, CRLF, CR and Unicode. Compiler rejection
controls qualify raw-input construction and the view's borrow lifetime.

## Semantic-token capture and wire contracts

The native reference checks decode the full token deltas to positions on the
actual source lines, including every authored speaker label. The range check
requests bytes inside the first and last headers and requires the entire
overlapping header capture. A range result starts at the document's delta
origin even when its first token is on a later line.

The real stdio line-ending journey inserts a non-BMP character, then requests
full and ranged semantic tokens from the changed revision. It compares the
range reply with the matching line of the full reply under LF, CRLF and lone
CR. This retains the actual framing, Unicode coordinates and provider reuse
in one journey. The legend's names, order and mappings need only pure values.

## Alignment snippet presentation

Main-tier hover uses the shared model CHAT renderer, retaining annotations,
group delimiters and word markers. Sidecars render each canonical MOR position,
retaining local word annotations and selected correction words. Their source
ranges identify those selected payloads. Sidecars carry plain CHAT strings, and
the hover adapter escapes punctuation for Markdown. The
stdio alignment-snippet test checks both surfaces before and after an editor
change. Rendering is not a claim that recovered content is valid.

MOR items and GRA chunks are distinct index spaces. Hovering a main-tier word
or MOR item uses the shared item-start projection followed by the computed
GRA alignment pair. Reference clitic tests check both directions into GRA and
withhold the relation when alignment metadata is absent. The stdio check
requires the word after a cliticized item to display its own relation.


## Sidecar source and consumer contracts

Sidecar projection consumes an analyzed revision and reuses its completed
alignment. The native reference matrix checks fifteen source/line-ending cases
against independently specified MOR spellings and the exact source bytes selected
by each returned UTF-16 range. A rejected media-bullet specimen retains its
findings and unavailable timing through the same normal analysis route. Healthy
local speech remains available when the source supplies no dependent tiers.

The current playback timing object contains `start_ms` and `end_ms`. A native
stdio response from the media-bullet reference crosses the extension's actual
schema decoder and playback projection in the producer/consumer qualification.
The extension privately admits ordered, nonnegative, safely representable offsets
and retains those immutable bounds in `SidecarTiming`. Playback reads its branded
millisecond values directly. Schema version 2 is the current envelope.

Qualification distinguishes native JSON/decoder behavior from actual media
loading, playback and graphical editor use. The latter retain their own journeys.
Hover, highlights and navigation now consume canonical domain selections and
private-construction relationship views. Shared-model alignment mutation and
GraPairing retain their own construction boundaries.


## Canonical editor relationship contracts

`canonical_relationships_retain_payloads_and_selected_geometry` shares one
`QuietAnalysis` per source and line ending across hover, highlights and
navigation. Its 45 selection cases cover regular-group leaves, phonology pauses,
PHO/MOD positions, sign actions/groups, replacement targets and post-clitic MOR
hosts. It checks exact source spellings, native target ranges and MOR/GRA
jump destinations under LF, CRLF and CR. Main and correction-word selections
also check their forward counterparts. The source selectors retain their
context and expected token separately.

The native selection table retains the Languages-header, absent-line, local
word, terminator and COM observations in one completed fixture. The sparse-row
contract changes only an explicitly raw native model copy's computed row order
and adds source-less rows. It verifies admission by relationship identity before
presentation. That raw copy carries its stated origin and claims no new
validation proof.

Native admission refuses fixture diagnostics. An unannotated angle group can
enter Tree-sitter recovery expecting a retrace marker. The legal regular-group
control uses the annotated form demonstrated by the reference corpus. GRA
fixtures use current UD relation names, including `NSUBJ`.

The compiler protects private link construction, domain-specific target indices,
producer borrow lifetimes and mutation while source views are held.
The `ModelOnly` state supports raw relationship admission, and the native cursor
state grants CST selection and located-link operations. Fixture code consumes
that same native capability for geometry contracts. Sparse-row controls remain
pure model observations. The native cursor also retains the one incoming offset
and selected utterance across all feature adapters. `SourceCursor` precedes
utterance admission, preserving speaker-definition lookup on Participants and ID
headers. The real stdio declaration-scope journey exercises that phase boundary. Native tests
retain actual CHAT selection and UTF-16 geometry. End-to-end stdio tests retain
transport, current-session admission and process teardown. Runtime allocation and
throughput measurements remain separate evidence.


### Native Phon companion contracts

`native_phon_companions_retain_source_geometry_and_binding_outcomes` reuses one
native analysis and associated line index per source/layout/line-ending variant
for 69 selections. The 27 analyses replace 42 repeated fixture line-index builds. The 54
clean selections cover ordinary and continuation-indented bodies under LF,
CRLF and CR, including pauses, a large timed pause and second-word Unicode
syllabification. Six diagnostic-bearing selections distinguish E736's retained
reconstruction from E735's refused grammar. Nine missing-model selections retain
local content and the independent actual-phonology binding.

The fixture exposes its producing `SyntaxAnalysis` to cursor selection. It
supplies no independent model/tree/source tuple. `SelectedCompanion<K>` admits an
actual word before consuming counterpart lookup, and `ResolvedCompanion<K>`
consumes those completed results into presentation. Raw unavailable-state
matrices and rendered-length ordinal lookup controls have been retired.

The model lexer contracts measure original slice reuse, exact body-relative
ranges and word indices across continuation bytes. They also verify that an
invalid suffix refuses a selection made earlier in the body. These observations
remain external-byte contracts after private constructors and borrowed lifetimes
rule out forged geometry and dangling text.

Main-tier source queries retain one canonical position in each requested domain
cell. PHO and MOD reuse one selection. Reverse target queries stream a typed
index selection from completed rows. Both use the model's early-exit canonical
visitor. Exact matches carry the selected borrowed payload through `Break` and
stop the recursive tail. An anchor-only replacement fallback requires exhaustion
before admission, because a later correction position can be an exact match.
Qualification measures callback visits separately from selection storage.


A target-specific allocation probe compares the removed canonical phonology
vector collector with native PHO/MOD source selection. Native analysis, incoming
cursor admission and output formatting are outside the measured interval.
The probe tracks Rust allocation and reallocation calls on its own thread.

| Main words | Removed collector calls | Cumulative requested bytes | Current selection calls |
| --- | --- | --- | --- |
| 4 | 1 | 96 | 0 |
| 128 | 6 | 6,048 | 0 |
| 4,096 | 11 | 196,512 | 0 |

The companion lexer selection also records zero Rust allocation calls at all
three sizes, including continuation-indented bodies. These observations cover
selection storage. They provide no end-to-end latency ratio or C allocator
measurement. These storage observations retain their original full-walk scope.

A later native comparison covers 1,992 source inputs and 40,824 index queries
in the MOR, PHO and SIN domains. First, middle, final and absent queries retain
identical selected spellings, typed indices and locations. Callback visits fall
from 136,728 to 102,303, eliminating 34,425 visits, about 25.2%. Absent queries
still exhaust the sequence. These counts measure admitted-position callbacks,
with parsing and output formatting outside the interval. End-to-end latency,
excluded-node visits and peak memory have separate measurement scopes.

The native domain-count matrix also checks every prefix through its admitted
source model, including replacement words and nested groups. Compiler controls
pin borrowed-result lifetime, domain identity, handling of both ControlFlow
outcomes and the full visitor's unit callback. The retired prefix-count
example and its top-level prefix assertions are removed.

On the qualified target, `NativeUtteranceView` grows from 128 to 144 bytes.
MOR `Link`, `SelectedTarget` and `LocatedLink` grow from 48/40/24 to 72/64/48 bytes
because they retain borrowed source payloads by value. Those completed values
can outlive the request-local cache while their producing model remains held.
The source position types remain 32/24/32 bytes for MOR/PHO/SIN. Persistent AST
storage has no fields added by this change.

## Coordinate and response ownership contracts

Production editor readers obtain `LineIndex` from the retained source owner.
The coordinate contract compares both incoming and outgoing indexed conversions
with the independent streaming algorithm over ASCII, CJK, emoji, empty and
physical-line-ending inputs. Missing rows, long columns and surrogate interiors
are actual wire values requiring admission. Private geometry and source fields
prevent a consumer from substituting unrelated bytes beside an existing table.

Rename fixtures retain one completed native analysis per source. The canonical
header and spoken-event matrix checks exact occurrence counts, selection only
on speaker tokens and unchanged unrelated identities. Applying edits and
reparsing their new bytes checks the real grammar adapter. The close/reopen
contract retains an actual backend because equal source bytes, URI and version
can still belong to a new editor session.

The revision identity check also governs semantic-token responses. Source
ownership survives analysis, while editor selection remains externally mutable.
No detached current-token argument is accepted by prepared rename or quick-fix
completion. Compiler controls exercise private construction, retained borrows
and consuming application separately from these external-byte contracts.

## Completed diagnostic and line-draft boundaries

Diagnostic tests retain the producer through parse admission, validation or
refusal, wire projection and consuming completion. Injected native finding
controls remain inside the producer adapter. They model actual warning,
internal-failure and missing-finding observations before admission. Consumers
receive no constructor for a completed phase from an arbitrary model/index pair.

The retained value-only wire test checks severity, code, tags, source,
multiplicity and preservation of completed nonzero protocol ranges. It exercises
pure `ProjectedDiagnostic` formatting without a parser or editor. Actual
byte-to-protocol admission belongs to the source-line and real-stdio contracts. The source-line
matrix checks both directions of whole-line admission, including actual line
ends, surrogate interiors, missing rows and large columns. Compiler controls
reject skipped phases, replacement of a borrowed URI and mutation of private
cursor facts.

The hint matrix reuses one completed native analysis per source for full and
header-only viewports. Its positive mismatch control prevents an absent renderer
from masquerading as viewport suppression. Clitic-expanded GRA counts continue
to come from the model's retained relationships. These native byte/policy
contracts remain necessary after independent fixture model/index inputs retire.


## Shared positional fixture admission

`AlignmentReference` selects canonical clitic, multi-tier comment and German
pause sources. Each case's `OnceLock<QuietAnalysis>` retains one completed native
producer, including source, CST, validation, prepared geometry and alignment.
Read-only contracts borrow that owner. Edited-source variants admit their own
producer, and current-session journeys retain their actual backend observations.

The nonlexical-position contract derives its cursor from the producing source
and uses a lexical MOR hover in that same document as a positive control. This
keeps pause/comment absence tied to the intended syntax decision. The earlier
pause-only candidate lacked MOR relationships, which could pass for a different
reason. The selected references carry active lexical alignment.

Editor domain lookup now delegates relationship identity to `MainTierAlignment`.
The native computed state uses retained shape. Raw imported wire cases retain
first-row semantics, including reordered rows, duplicate identities and absent
endpoints. A model-only wire matrix exercises all four domains and distinguishes
phonology's ordinal query from its identity query. The pure wire matrix uses
local serde observations.

The isolated native fixture-owner comparison observes two independent producers
for two clitic consumers, one producer for their first shared admission, and zero
for a warm repeated access. Both shared consumers borrow the same owner. Native
source bytes and complete model JSON agree with the independent admission.
