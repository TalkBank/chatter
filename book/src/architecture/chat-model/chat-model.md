# CHAT Data Model

**Status:** Current
**Last updated:** {{git-dates:page}}

The `talkbank-model` crate defines the shared typed AST, validation and
alignment primitives used by Chatter's parsers and consumers. This page
explains model admission, the three content layers and shared traversal
owners. Downstream task orchestration is separate from these core contracts.

## Parser-neutral ownership

The shared model serves Tree-sitter and re2c on equal footing. Tree-sitter was
prototyped first; its current lowering needs do not define the model's limits.
Either parser can require changes to shared syntax, malformed-state or recovery
representations. The model is deliberately evolvable, not a fixed target for
the other backend to imitate.

Use shared types when they represent the required meaning. Keep backend-specific
carriers for parsing mechanics or syntax evidence that warrants them, and
review whether extending the shared model would remove a duplicate semantic
AST. See [backend ownership](../parser-backends.md#equal-backends-one-shared-model).

## One line-break convention

A file's line endings (LF, CRLF or lone CR) are transport, like its byte
encoding: the same transcript builds the same model under all three, on
both parsers. The model has exactly one convention, LF, and every writer
emits it.

```mermaid
flowchart LR
    src["source: one\r\n\ttwo"] --> adm["admission edge<br/>canonical_line_breaks"]
    adm --> model["model: one\n\ttwo"]
    model --> chat["CHAT writer: LF"]
    model --> json["JSON: one\n\ttwo"]
```

Where a line break can survive into the model:

- A continuation between words is a separator, and inside bullet-aware
  free text (`%com`, `%act`, `@Comment`, ...) it is an explicit
  `BulletContentSegment::Continuation`. Neither holds the bytes.
- The free-text header payloads (`@Location`, `@Situation`, `@Activities`,
  `@Bck`, `@Transcriber`, `@Warning`, ...: every `non_empty_string_newtype!`)
  keep a continuation inside their text. Their only constructor,
  `from_content`, stores it through `canonical_line_breaks`, so no route
  (either parser, `try_new`, JSON) can store a CR. A gem label goes further
  and joins its lines with spaces.
- The plain-text tiers (`%alt`, `%coh`, `%def`, `%eng`, `%err`, `%fac`,
  `%flo`, `%gls`, `%ort`, `%par`) and `%x` tiers keep their text in a
  `RecoveryText`. Both parsers admit it with `RecoveryText::free_text` (or
  `NonEmptyString::free_text`), which canonicalizes the same way.

A continuation is exactly one line ending and a tab, in both grammars, so
canonicalizing never merges lines: a blank line is never part of a
continuation and is E747.

What is not yet a type: the tier content field is a public
`Option<RecoveryText>`, which a caller can fill with a CR-bearing value.
The example deck holds every valid example, whole and cut into fragments,
to the same model under CRLF and CR as under LF, so a parser route that
skips the canonical edge turns it red; a dedicated free-text type for that
field would make the bypass unrepresentable and is owed.

## No silent defaults or sentinels

Missing, malformed, unavailable and rejected data must remain explicit in the
types and transitions. Never substitute an ordinary model value for a fact the
producer does not know. Silent defaults and sentinels cause downstream checks
to diagnose invented data, creating spurious cascades; serializers and
transforms can then preserve the invention as if it came from the source,
causing silent corruption.

For example, a missing terminator must not become a period, failed text parsing
must not become a successful empty body, and rejected timing must not become
zero timestamps. Unknown source location is an explicit `Unlocated` state;
`0..0` is a real insertion point, not an absence marker.

Use a closed malformed/recovery variant with the evidence it needs, or an
explicit failed outcome such as `ParseOutcome::Rejected` or `Result::Err`.
Genuine source absence and genuinely empty content have their own meaning and
must not also encode parser failure. `Default`, `.unwrap_or_default()` and
fallback constructors must never manufacture semantic facts. Validation and
dependent checks may use only the facts established by the producing state.

This rule applies equally to both parsers and to shared-model changes. Adding
recovery support means representing what was observed, not weakening a checked
constructor or filling required fields with plausible placeholders. Successful
admission into `ValidChatFile` remains separate from a mutable recovery model.

Freecode and postcode payloads distinguish classified text from retained
unparsed source. Their private `TextPayload` can contain a code or missing
content; it cannot contain an unparsed lexeme. The lexer-facing constructor
consumes that classification: accepted text becomes a text payload, while
missing content retains the supplied whole lexeme as recovery. Wire-imported
text passes through the same text classifier. Validation still rejects missing
and unparsed content, and serialization preserves their respective spelling.

### Literal admission and remaining recovery boundaries

`non_empty_literal!` constructs `NonEmptyLiteral` evidence at compile time.
The public literal conversion accepts that evidence, never a raw string, so
direct callers cannot bypass the macro's check. The conversion needs no runtime
assertion. This proves non-emptiness, not CHAT lexical validity.

`NonEmptyString` has private storage and checked construction, including serde.
`RecoveryText` represents the mutable model's two observed states explicitly:
`NonEmpty(NonEmptyString)` and `Empty`. JSON still carries a string; an empty
string imports as `Empty`, survives rendering unchanged and receives the usual
contextual validation diagnostic. It cannot masquerade as admitted nonempty text.
Consuming `TryFrom<RecoveryText>` admits only the `NonEmpty` variant without
rechecking its bytes. Borrowing or rendering recovery text does not certify it.

Both parsers use this shared representation. This distinction proves lexical
non-emptiness only: whitespace can be nonempty but semantically invalid, and
whole-document acceptance still requires validation into a `ValidChatFile`. Other model wrappers
with lenient serde retain their own validation obligations; this change does not
claim to seal every model boundary.

Language-code recovery remains permissive, including JSON readback. Rewrites
that promote a code into a declaration or utterance precode require
`RegisteredLanguageCode`, admitted by the same shape, placeholder and registry
rules used by validation. This evidence cannot be deserialized. A code
written in the program is a constant, `language_code!("eng")`, checked by
those same rules when the program is compiled:
the rules are one `const fn`, and the registry is a sorted table that
`build.rs` generates from `data/iso639-3.tsv` and a `const` binary search
reads. `LanguageCode` is a `SmolStr` (a three-letter code is inline), so there
is no global language interner. An invalid
word or span code remains at its original site for E519; `fix-s` does not add it
to `@Languages`, and E255 does not recommend a precode for it.

Mixed and ambiguous word markers carry `MultipleLanguageCodes` from admission
onward. The parsers split the explicit payload and require a code on each side
of its first separator. JSON import checks the array length. Both routes yield
an immutable list with at least two codes in authored order. Resolution shares
that list and moves its result into `WordLanguages` metadata. Each code still
goes through the language registry rules during CHAT validation. Valid JSON
keeps the same array representation.

```mermaid
flowchart LR
    Text["Explicit CHAT payload"] -->|"Admit code segments"| Marker["Mixed or ambiguous marker"]
    JSON["JSON marker array"] -->|"Require two or more codes"| Marker
    Marker -->|"Share admitted list"| Resolution["Language resolution"]
    Resolution -->|"Move result"| Metadata["Per-word language metadata"]
    Resolution -->|"Check each code"| Findings["Language findings"]
```

### Unavailable analysis and provider transport

The shared model has no fallback constructor for `L2|xxx` morphology or `xbxxx`
cleaned text. Unavailable analysis must remain an explicit downstream outcome;
it cannot silently become a successful `MorWord`. Provider-specific substitutions
belong in a separate request type retaining the source-word association. Only
an admitted analysis may enter the shared morphology model. Do not migrate old
callers by moving the same fallback constructor into their local code.

These removals do not ban literal text in authored CHAT. The text projection
wrappers also support wire deserialization, so neither their types nor their
successful deserialization certify source provenance or CHAT validity.

### One word suffix

`Word::suffix()` borrows the word's single `@` slot when present. A suffix is
either `Form(FormType)` or `Language(WordLanguageMarker)`. The former independent
form and language fields could hold two individually legal markers together,
even though CHAT forbids that combination. Both parsers now admit external
field pairs with `WordSuffix::from_markers` and retain that same value through
lowering. Language rewrites mutate a borrowed language payload inside the slot.

JSON retains the `form_type` and `lang` property names. Admission refuses two
non-null values; explicit null and missing properties both express absence.
Undeclared or repeated source-marker text stays in `FormType::Undeclared`, and
shared validation reports E203 even after locations and parser diagnostics have
been lost on JSON readback. Rendering preserves recovery text and does not
certify validity.

### Word body ownership

A word's content keeps one leaf inline and admits longer sequences into the
same ordered storage. Readers borrow a slice, so callers do not select storage
or resize the sequence. In the authored reference corpus, 2,644 of 2,874
serialized words contain one leaf. Exactly 81 contain two and use a heap
allocation with this layout. The 64-bit compile-time budget for a word is
34 machine words.

```mermaid
flowchart LR
    leaves["Written or decoded leaves"] --> ordered["Admit runs in order"]
    ordered -->|One leaf| inline["Keep the leaf inline"]
    ordered -->|Several leaves| multipart["Keep the ordered sequence"]
    inline --> readers["Borrow a slice for alignment and writing"]
    multipart --> readers
```

Both parsers build a `WrittenWordBody` from typed written leaves. Plain text
and shortenings carry distinct nonempty segment types. Appending either
records the presence of text while constructing the ordered buffer.
Tree-sitter uses that evidence to distinguish an empty recovered body from
a marker-only body. re2c can retain its existing recovered structure.

`Word::from_written_body` consumes the admitted buffer, the prefix and the
suffix. The buffer's append API excludes opaque phonetic leaves, so ordinary
words need no second leaf scan. A single shape classification drives `@u`
admission. A sole plain-text leaf transfers its nonempty text. Other authored
pieces render together into one opaque leaf. The admitted leaf supplies its
marker when read or written. Either spelling
exposes the ordered leaves through the borrowed `Word::content()` slice.

General builders can submit any model leaf. JSON supplies the received leaf
types and authored fields. A single nonempty phonetic leaf and `@u` enter the
same phonetic state the parsers produce. A received empty phonetic leaf keeps
its leaf and marker in recovery, where E251 can report the empty field. An
absent body retains the marker in recovery with no leaves. A disagreement
between leaf types and marker retains the submitted fields for E212.

Whole-body edits retain the spelling's marker and fold phonetic edits back
into the phonetic state. Language rewrites can change only language markers.
The CA omission transition edits a qualifying structured shortening and
changes its role in the same operation. Body construction stores one
`AuthoredWordRole`, from which the written prefix can be read. An edit of the
leaves recomputes the role and withdraws its previous cleaned evidence.

An unprefixed leaf written as `xxx` authors an untranscribed marker.
`x(x)x` authors an orthographic body and `xxx@u` authors a phonetic body.
All three can produce `xxx` in cleaned output. A vocalization or omission
keeps its own role even when its body contains those letters. Structural
recovery retains the failed spelling and any received prefix.

```mermaid
flowchart TD
    Tree[Tree-sitter pieces] --> Collect[Append written leaves and retain text presence]
    Native[re2c word items] --> Collect
    Collect -->|Tree-sitter requires text| TreeFinish{Finish with text}
    TreeFinish -->|Text or shortening| Written[Admitted written buffer]
    TreeFinish -->|No leaves or marks only| Refuse[Tree-sitter recovery]
    Collect -->|re2c retains recovered bodies| Written
    Written -->|Ordinary marker| Structured[Structured spelling and marker]
    Written -->|Authored @u| Shape{Classify leaf shape once}
    Shape -->|Sole text| Move[Transfer admitted text]
    Shape -->|Other written pieces| Render[Render pieces together]
    Shape -->|Absent| Empty[Recovery carries @u]
    Move --> Phonetic[Nonempty phonetic spelling supplies @u]
    Render -->|Nonempty| Phonetic
    Render -->|Empty| Empty
```

```mermaid
flowchart TD
    Builder[General builder or whole-body edit] -->|Admit authored pieces| Admit{Check leaf kinds and marker}
    JSON[JSON leaves and suffix] -->|Use received leaf kinds| Admit
    Admit -->|Ordinary| Structured[Structured spelling and marker]
    Admit -->|Nonempty phonetic| Phonetic[One phonetic leaf supplies @u]
    Admit -->|Empty phonetic leaf| Empty[Recovery retains leaf and @u for E251]
    Admit -->|Absent body| Missing[Recovery retains @u with no leaves]
    Admit -->|Conflict| Recovery[Retain fields for E212]
```

The first read of cleaned text classifies the spelling. A single text or
phonetic leaf already owns the admitted text, so its lexical cache can share
the immutable buffer for a long spelling. Multiple contributions are joined
through the lexical walk. The resulting evidence carries empty recovery or
nonempty text with its marker observation. Case errors retain the exact
spelling for validation. Replacing the pieces withdraws their evidence.
A nonempty projection can include a shortening and still needs the
spoken-material check.

Owned cleaned text reuses this retained spelling. Short strings are stored
inline, and long strings share the word's immutable bytes. A selected tier
word can be handed directly to extraction with its producing word still
attached. JSON writes the resulting cleaned text as a string.

Tier selection starts with the authored role. An omission can be refused
without loading the lexical cache. MOR also refuses fillers and vocalizations
at that edge. Each admitted candidate retains its word and the applicable
spelling rule. Shortened and miscased markers have separate cache variants.
The lexical projection admits the shortened spelling and excludes complete
untranscribed markers, including miscased ones.

```mermaid
flowchart TD
    Body[Word body and authored role] --> Tier{Select role for the tier}
    Body --> Count[CountingPolicy chooses authored roles]
    Tier -->|Authored marker in PHO or SIN| Marker[Canonical spelling from marker]
    Tier -->|Role excluded| Refusal[Refuse before lexical projection]
    Tier -->|Role admitted| Rule[Source word and spelling rule]
    Rule --> Clean[Read cached text and marker observation]
    Body --> ProjectionSource[First lexical read retains a single leaf or joins contributions]
    ProjectionSource --> Clean
    Clean -->|Empty or spelling refused| NoSlot[No word slot]
    Clean -->|Per spelling rule| Text[Admitted nonempty text]
    Text -->|MOR, PHO or SIN| Position[Domain-specific position]
    Text -->|Extract| Owned[Owned cleaned text shares the cached spelling]
    Marker --> Owned
    Marker --> Position
    Text -->|WOR| Projection[WOR projection with root, text and slot count]
    Projection --> Equal[Count-matched pairs]
    Equal -->|All text matches| Timing[Corroborated timing slots]
    Equal -->|First text mismatch| Refused[Nonempty mismatch report]
```

`%wor` observes the full written `digits_digits` shape of an unprefixed
candidate through the CHAT writer without building an intermediate string.
An authored filler starts with `&-`, so its lexical candidate skips that
recognizer. Projection counts
slots when it selects them. After counts match, corroboration compares the
retained main-tier text with each sidecar slot. The first mismatch discards any
provisional timing slots and the remaining pairs contribute only mismatch
evidence.

### Custom form labels

`FormType::UserDefined(FormLabel)` represents a declared `@z:label` marker.
`FormLabel::new` admits the shared grammar's nonempty ASCII-letter, digit and
underscore alphabet without changing case or imposing a vocabulary. Both
parsers, JSON deserialization and the schema use that boundary. Construct a
custom form with `FormType::UserDefined(FormLabel::new("Code_9")?)`.
Valid JSON retains its `{"z":"Code_9"}` shape. Undeclared markers remain
`FormType::Undeclared` recovery values and still require validation; they are
never promoted to declared custom forms by replacing their text.

### Main-tier part-of-speech hints

`Word::part_of_speech` is `Option<WordPosTag>`. The present payload is nonempty
and contains only ASCII letters and colons, matching both parser grammars.
`WordPosTag::new` and JSON deserialization use the same admission boundary;
the JSON field remains a string, and its schema enforces that alphabet.
`with_part_of_speech` accepts the admitted type. Case, repeated colons and
custom labels retain their spelling; the type does not select a POS vocabulary
or infer Universal Dependencies morphology.

Native rich-word admission stores the shared tag directly, so lowering does
not reconstruct or recheck a string. Tree-sitter lowers the bound `$tag`
payload through the same constructor; a present but inadmissible payload
rejects word lowering instead of disappearing into `None`. The writer consumes
the admitted payload without repeating lexical checks. Optional absence and
parser recovery remain separate from an ordinary present hint.

### Participant role evidence

`ParticipantEntry` and joined `Participant` metadata carry `ParticipantDetails`.
`Complete { name, role }` holds an observed role and optional preceding name;
`MissingRole {}` preserves a declaration containing only a speaker code. CHAT's
positional syntax cannot identify a name without a final role token, so the
missing-role state cannot carry a name. Both parsers construct these same types.

The JSON `details` object requires a `state` tag (`complete` or `missing_role`).
Missing details and unknown fields are rejected, including a name or role attached
to `missing_role`. No deserialization default invents evidence. `name()` and
`role()` return only observed values. Rendering a role-less entry emits its code;
validation reports E513 even after JSON import. ID metadata cannot supply the
missing declaration role, and stale joined metadata cannot override declarations.
LSP speaker results expose absent roles as JSON null, and completion keeps the
known speaker with an explicit missing-role description.

The role itself is a `ParticipantRole`: `Known(StandardRole)`, one of
CHAT's closed set of roles (`Target_Child`, `Mother`, `Investigator` and the
rest), or `Unsupported(UnsupportedSpelling<ParticipantRole>)`, any other
nonempty word kept as written so validation can flag it (E532) and the line
writes back unchanged. Both come from `closed_vocabulary!`, like every
header vocabulary (below). `StandardRole` is the one list of legal roles:
E532 is a match on `Unsupported`, the speaker-identification mapping,
`chatter new-file --role` and `ParticipantDesc` take a `StandardRole`, and
nothing else spells a role name. The vocabulary's text readers (`from_text`, `try_new`, the crate's
`from_non_empty`) and `ParticipantRole::from_word` (an `@Participants` word)
are the only admissions; both parsers, JSON import and the `@ID` role field
(`RequiredIdField::read_text`, through `IdFieldValue`) use them. A builder's
`@ID` role is a `StandardRole` (`IDHeader::new`, `from_languages`,
`with_role`), written without reading text. `ChatFile::target_children()` yields the speakers declared
`Target_Child` in `@Participants`.

```mermaid
flowchart LR
    text["role text (@Participants word, @ID field, JSON)"] --> read["from_text / try_new / from_word"]
    read -->|"a StandardRole name"| std["Known(StandardRole)"]
    read -->|"any other nonempty text"| unr["Unsupported(UnsupportedSpelling)"]
    unr --> e532["validation: E532"]
    builder["builders, speaker mapping, new-file --role"] -->|"StandardRole"| std
```

Structurally damaged participant headers use `Header::UnparsedParticipants`,
which preserves their complete source, including rejected bytes. A recovered CST
may expose only a speaker prefix or promote the role token into the code position;
those leaves cannot establish identities. A rejected header remains present for
header ordering and duplicate checks, but its roster is indeterminate and its
metadata join yields no missing-ID or orphan-ID conclusions. Model validation
reports E316 after JSON import as well as on the original recovered model.

Rejected ID fields use `Header::UnparsedID`, retaining source rather than invented
metadata. They remain invalid after JSON import. When an ID's speaker is
unreadable, the join cannot prove that any unmatched declaration lacks an ID;
it withholds those missing-ID conclusions. Readable orphan IDs and birth
references remain independently checkable. Sanitization refuses the raw ID.

### Empty header content

A colon-bearing header with nothing after its separator (or only blanks) is
one model state, `Header::EmptyContent(EmptyHeader)`, whichever header it is.
`EmptyHeader` names the header by its kind: `Plain { kind: PlainKind, .. }`,
or `Qualified { kind: QualifiedKind, participant, .. }` for `@Birth of`,
`@Birthplace of` and `@L1 of`, which keep the participant the line names (a
qualified empty header without its participant is not expressible). It also
carries a `WrittenSeparator`, evidence minted from the separator's own text,
so a colon whose tab is a recovery placeholder never becomes empty content.

The kinds form one graph, owned by `header_enum/kind.rs`:

```mermaid
graph TD
    HK["HeaderKind (Header::kind)"] --> P["Plain(PlainKind)"]
    HK --> Q["Qualified(QualifiedKind)"]
    HK --> F["Fixed(FixedKind): Utf8, Begin, End, Languages, Participants, Id, NewEpisode, Blank"]
    HK --> U["Unknown: recovery, no prefix of its own"]
    P --> T["Text(TextKind): TextKind::header(HeaderText)"]
    P --> G["Gem(GemKind): bare / labelled(HeaderText)"]
    P --> S["Structured(StructuredKind): Comment, Options, Media, Types, Page"]
    Q --> QH["QualifiedKind::header(participant, HeaderText)"]
    P --> E1["PlainKind::empty(WrittenSeparator)"]
    Q --> E2["QualifiedKind::empty(participant, WrittenSeparator)"]
```

A kind owns its label (`HeaderKind::label`, so `Header::name` and the
writer's `HeaderPrefix` read one table), the header it builds from content,
and its empty form. A parser maps its node or token to a kind and nothing
else, so it cannot pair one header's empty form with another's builder.
`HeaderPrefix` is built only from a kind whose prefix is well formed: a
`FixedKind` or `PlainKind`, or a `QualifiedKind` together with its
participant (`HeaderPrefix::qualified`). A participant-free prefix such as
`@Birth of` alone is a diagnostic's keyword (`QualifiedKind::keyword`), never
something the writer can emit.

Both parsers make the one emptiness decision, `HeaderContent::classify`,
before building any payload. It is the only source of `HeaderText`, content
proven to hold a non-whitespace character, and every payload is built from
one (`from_content`): the header-content string types (`PidValue`,
`SituationDescription`, `GemLabel`, `WarningText` and their siblings),
`ChatDate`, `TimeDurationValue`, `TimeStartValue` and the closed vocabularies.
Every other route in (`try_new`, `TryFrom`, JSON) goes through the same
decision and refuses blank text with `BlankContent`, so a JSON payload of
`" "` cannot write a header that reparses as empty. `@Comment` carries bullet
content, so its payload is `CommentContent`, admitted by running the writer
against a probe that stops at the first fragment `classify` calls text: a
comment with no segments, or only blank text and continuations, is refused by
both parsers and by JSON. A closed vocabulary's `Unsupported` holds
`UnsupportedSpelling<Self>`, which only its `from_text` mints after refusing
every known spelling, so `Unsupported` is never blank and never a known value.
`ChatOptionFlags` is a nonempty list, read once by `ChatOptionFlags::parse`.
A malformed `ChatDate` keeps the model's own refusal (`InvalidChatDate`),
each refused component with the text `from_content` split it from, which
validation renders; it is never split or parsed a second time. Validation always refuses the empty state
(E553), and `WriteChat` writes the header prefix and the separator, so the
line roundtrips as written. Ordering rules match on `Header::kind`, so an
empty `@Options` or `@Birth of` line still occupies its header's position and
the one defect gets one diagnostic.

Nonblank content and safely serialized bullet text are separate facts.
`BulletContentText` admits a plain text run only when it contains no CR, LF or
U+0015 media delimiter. Its spelling is private, and constructor and JSON
admission use the same check. `BulletTextLiteral` applies that boundary to static
text, including construction in a constant expression. A caller reads admitted
text with `as_str()` or replaces it with another admitted value.
`BulletContent::from_text`, `BulletContentSegment::text` and the text-tier
convenience constructors therefore return `Result`. `InvalidBulletText`
distinguishes `LineBreak` from `MediaDelimiter`, retaining the rejected byte
offset. Existing ASCII space normalization consumes an admitted text value and
retains its admission proof; parser-specific copies of that normalization are
unnecessary.

Wrapping is represented by `BulletContentSegment::Continuation`, which writes
newline plus tab. Timing bullets use the typed `bullet` constructor; pictures
use `picture` or an admitted `PictureFilename` with `from_picture_filename`.
The serializer supplies their delimiters. Raw line breaks or media delimiters
inside a `Text` payload are rejected rather than changing the serialized
document's structure. `CommentContent::try_from_text` distinguishes
`CommentTextError::Blank` from `CommentTextError::Text(InvalidBulletText)`;
`from_content(HeaderText)` still needs bullet-text admission because the
nonblank header proof alone cannot establish it. Parsed content that cannot
meet the model boundary remains explicit source recovery, never an empty
replacement.

Pictures have a separate `PictureFilename` capability matching the existing
filename grammar in both parsers. Its constructor and JSON string admission
refuse empty names and characters outside that grammar, including line breaks,
quotes and media delimiters. The public `BulletContentPicture::filename` field
can only be replaced by another admitted filename. A parser carries that proof
into `from_picture_filename`; a builder uses fallible `picture`. Neither text
nor picture raw strings can escape their enclosing comment into a new line.

```mermaid
flowchart LR
    raw["Raw text / JSON text"] --> admission{"Bullet-text admission"}
    admission -->|CR or LF| linebreak["InvalidBulletText::LineBreak"]
    admission -->|U+0015| delimiter["InvalidBulletText::MediaDelimiter"]
    admission -->|accepted| text["BulletContentText"]
    literal["Checked BulletTextLiteral"] --> text
    text --> segment["Text segment"]
    continuation["Explicit Continuation"] --> body["BulletContent"]
    timing["Typed timing bullet"] --> body
    filename["PictureFilename"] --> picture["Picture segment"]
    picture --> body
    segment --> body
    body --> nonblank{"Visible content?"}
    nonblank -->|yes| comment["CommentContent"]
    nonblank -->|no| blank["BlankContent"]
```

Two macros in `talkbank-model/src/model/macros.rs` give every payload the
same admission surface, so no header type grows a route around the decision.
`header_content_admission!` takes a type's `from_content(HeaderText)` and
`as_str` and generates `try_new`, `TryFrom<String>`, `TryFrom<&str>`, serde
through `try_new`, and optionally `Display`, `WriteChat` and a `minLength: 1`
schema; `non_empty_string_newtype!` (the header-content string types) and the
parsed values `ChatDate`, `TimeDurationValue` and `TimeStartValue` use it.
`closed_vocabulary!` generates each closed vocabulary (`Number`,
`RecordingQuality`, `Transcription`, `MediaType`, `MediaStatus`,
`ChatOptionFlag`, `ParticipantRole`) as two types from one table of names.
The known type (`KnownNumber`, ..., `KnownMediaType`, `StandardRole`) is the
closed set alone: a `Copy` enum with `ALL`, `as_str`, `from_name`, a
`FromStr` whose error is a typed `NotInVocabulary`, serde by name and a JSON
schema listing the names. The written type is `Known(K)` or
`Unsupported(UnsupportedSpelling<Self>)`, with `from_text(HeaderText)` (and,
inside the crate, a reader from any proven-nonempty text) as the only
minting of `Unsupported`, plus `known()`, `From<K>`, `PartialEq<K>` and the
blank-refusing serde and schema. A builder input names the known type, so a
builder cannot be handed a value CHAT lacks, while a parsed file keeps
whatever it wrote for validation to flag. Neither macro offers an
infallible constructor from a raw string.

The flowchart below is the decision a parser makes for the body of a header
whose kind it recognized, in the order both parsers apply it. Tree-sitter
makes it in `HeaderSite::complete_body` and `read_body`
(`talkbank-parser/src/parser/tree_parsing/parser_helpers/header_slots.rs`),
re2c in its line parser (`talkbank-parser-re2c/src/parser/file/headers.rs`).
re2c has no MISSING placeholders, and a colon without its tab never matches
one of its header rules, so the lexer's catch-all keeps that line as
`Header::Unknown` before this decision starts.

```mermaid
flowchart TD
    line["Header line of a recognized kind<br/>(tree-sitter HeaderSite, re2c LineKind)"]
    unreadable{"Unreadable text anywhere in the header?<br/>tree-sitter: HeaderSite::complete_body finds an ERROR<br/>re2c: a content token the lexer marked malformed"}
    placeholder{"tree-sitter only: body slot MISSING,<br/>or blank text made of recovery placeholders?"}
    classify{"HeaderContent::classify(body text)<br/>an omitted body is Blank"}
    separator{"WrittenSeparator::admit<br/>(the separator's own source text)"}
    unknown1["Header::Unknown, text as written<br/>parse_reason MALFORMED_HEADER_CONTENT<br/>(E316, then E525)"]
    unknown2["Header::Unknown<br/>(E330 from the slot's refusal, then E525;<br/>no known file reaches it)"]
    build["The kind's constructor from HeaderText:<br/>TextKind::header, QualifiedKind::header,<br/>GemKind::labelled, the structured readers"]
    empty["Header::EmptyContent(EmptyHeader)<br/>PlainKind::empty / QualifiedKind::empty<br/>(validation: E553)"]
    unknown3["Header::Unknown<br/>(E303, then E525)"]

    line --> unreadable
    unreadable -->|"yes"| unknown1
    unreadable -->|"no"| placeholder
    placeholder -->|"yes"| unknown2
    placeholder -->|"no"| classify
    classify -->|"Text(HeaderText)"| build
    classify -->|"Blank"| separator
    separator -->|"Some"| empty
    separator -.->|"None: the tab is a recovery placeholder"| unknown3
```

Unreadable text is judged before the body slot, so an ERROR anywhere in the
header wins over a MISSING body, as re2c's malformed-token refusal does. A
structured body (`@Options`, `@Media`, `@Types`, `@Page`) that passes the
decision can still be refused by its own reader, for example an `@Options`
list with an empty position (`ChatOptionFlags::parse` returns
`MalformedOptionList`) or a `@Media` field left blank by a trailing comma;
such a header is likewise kept as `Header::Unknown` (E316, then E525), never
as partial content.

The `@Types` fields share one admitted atom for their nonempty ASCII
alphanumeric label. The model gives design, activity and group separate
types so assembling a header cannot interchange the fields. Both parsers
admit the source label. JSON import passes a string view to the same
constructor, which takes ownership only after admission. Long labels and
labels with leading zeros preserve their spelling through both writers.

```mermaid
flowchart LR
    chat["CHAT field in either parser"] --> atom["Admit the label bytes"]
    json["JSON string view"] --> atom
    atom --> design["Design type"]
    atom --> activity["Activity type"]
    atom --> group["Group type"]
    design --> triple["Types header"]
    activity --> triple
    group --> triple
    triple --> output["Write CHAT or JSON"]
```

`@Languages`, `@Participants` and `@ID` are deliberately not represented
there. They declare the transcript's languages and speakers; their malformed
forms, empty ones included, keep the declaration-admission states above
(`UnparsedLanguages`, `UnparsedParticipants`, `UnparsedID`). A generic state
would make every rule that needs the declaration see it as absent and report a
spurious missing declaration on top of the real defect. The `@ID` field
string types stay possibly empty, because an `@ID` field may legitimately be
blank.

Gem headers have a second, legal form with no colon (`@Bg`, `@Eg`, `@G`),
which is `label: None` on the gem variant (`GemKind::bare`); only the colon
form with nothing after the colon is empty content. A recovery node in a gem
header is neither: a MISSING label is recovery, and an ERROR in the group or
label position, or displaced beside the label, keeps the line as
`Header::Unknown` with its text (E316, then E525), never a gem labelled from
part of it. That is the recovery every malformed header body gets, under both
parsers: tree-sitter for an ERROR anywhere in the header, where a body
belongs, in or beside a body it read only in part, or after a gem's bare
marker, re2c for a content token its lexer marked, blank or not,
refused before any body reader runs. Neither keeps the part of a body before
the unparsable text as the header's content. In tree-sitter the decision is
made once, for every header family, by the body reader
(`HeaderSite::complete_body`): content is lowered only from a `CompleteBody`,
which nothing else can build. The `Header::Unknown` either parser keeps holds
the line as written without its line terminator, so the two recoveries of one
line are equal.
A label continued onto further lines is joined by one model function,
`GemLabel::from_label_content`, each continuation becoming one space.

`participant_declaration()` admits exactly one parsed declaration. Absent,
rejected and repeated declarations have distinct errors; no first declaration
wins. The optional `participant_entries()` convenience and `declared_speakers()`
expose only admitted declarations. Merge refuses unavailable declarations before
combining speakers. The unchecked-model speaker mapping and rediarization APIs
also admit readable participant identity headers before rewriting: an unparsed
ID refuses even when the participant declaration is readable. They never report an unchanged
fallback as successful output. Sanitization refuses unparsed participant headers
because their name boundaries are unknown. Pseudonymization's validated-input
boundary excludes them. A plain role omission is narrower than structural recovery:
`CHI` still identifies CHI and uses `MissingRole {}`. A genuinely empty
source body is an empty declaration and retains E506; it is never used as
a substitute for rejected nonempty syntax.

### Unparsed dependent tiers

`DependentTier::UnparsedMor(UnparsedTier)` preserves a MOR line that a
backend could not parse, including its prefix and observed ending. Both parsers
retain this state at the original tier position. It is always invalid morphology;
JSON deserialization preserves that fact even though source locations and parser
provenance are not serialized. `mor_tier()` returns only parsed morphology.

The raw tier counts as present for duplicate and missing-tier checks, but cannot
participate in MOR alignment. Model validation reports its unparsed state instead
of checking fabricated words or a fabricated terminator. `WriteChat` preserves its
source content; the enclosing utterance owns the output line ending. This is
recovery serialization, not a validity or normalization guarantee.

Regeneration replaces this slot in place through `replace_or_add_tier`.
Typed replacement admission removes the selected MOR and GRA tiers,
retains receipts from the producing CST and validates the retained
document. Ordinary parsing preserves the raw state and recovery
provenance. Sanitization refuses unparsed MOR.
Pseudonymization requires validated input. Utterance splitting applies its existing
MOR regeneration policy to both parsed and unparsed morphology.

### One identity for Phon tier bodies

`DependentTier::{Pho, Mod, Modsyl, Phosyl}` owns the identity of each parsed
Phon tier. `PhoTier` carries phonology items and location; `SylTier<R>`
carries syllable words and location, and its type names its relation
(`ModsylTier = SylTier<ModsylRelation>`, `PhosylTier = SylTier<PhosylRelation>`),
so a `%phosyl` body cannot be stored in the `Modsyl` variant. Neither body
stores a second label. Both parsers
select the enclosing variant from admitted source syntax, and `DependentTier`
uses that variant to write the complete CHAT line. A body can write content
only; writing a complete line requires its enclosing identity.

For example, a model pronunciation is represented as:

```json
{"type":"Mod","data":{"items":["a"]}}
```

The former `data.tier_type` field is removed. Deserialization rejects that
field even when it agrees with the enclosing variant. There is no compatibility
reader: accepting two identity claims and choosing either one permitted a
`Modsyl` value to write a `%phosyl` line. Required outer identity and required
body content remain admission obligations.

```mermaid
flowchart TB
    source["CHAT or tagged JSON"] --> identity["DependentTier owns identity"]
    source --> conflict["Payload claims tier_type"]
    conflict --> reject["Reject JSON"]
    identity --> pho["Pho / Mod + body"]
    identity --> syl["Modsyl / Phosyl + body"]
    pho --> view["PhonologyTierRef borrows body,<br/>tagged Mod or Pho from the variant"]
    view --> align["Alignment: diagnostics and<br/>index space follow the tag"]
    syl --> admission["SylTier&lt;R&gt; names its relation;<br/>kind and prefix are read from R"]
    admission --> admitted["AdmittedSyllables carries the relation"]
    pho --> writer["Enclosing variant writes prefix"]
    syl --> sylwriter["SylTier&lt;R&gt; writes R's prefix"]
```

`PhonologyTierRef<S>` borrows the body for main-to-phonology alignment; it
does not clone the item vector. Its tag `S` (`ModSource` or `PhoSource`) is
chosen in one place, `DependentTier::phonology_source`, from the enclosing
variant, and `Utterance::phonology_source` takes the first tier of the kind,
parsed or kept as text: the one definition of "the `%mod` tier" that
`mod_tier()`, the alignments and the Phon admission share. A syllable tier's
type is its relationship (`ModsylRelation` or `PhosylRelation`), which
supplies the label, the written prefix, the source tier, the index space of
the binding rows and the diagnostic family; `DependentTier::kind()` reads
the kind from the value, and the admission carries the type with the
admitted source evidence. Pseudonymization selects the matching
alignment from the enclosing variant before inspecting the shared body.

Rust callers construct `PhoTier::new(location, items)` or
`ModsylTier::new(location, words)` or `PhosylTier::new(location, words)`
and wrap the body in its variant (the type admits only its own). The old role-specific body constructors, body identity
predicates and complete-line body writers are removed. Boundary tests still
exercise all four identities, reject matching and conflicting embedded labels,
and preserve CHAT, JSON and sink-failure contracts. Constructor tests whose
sole purpose was checking the removed duplicate field are obsolete.

### Parsed and recovered Phon bodies

Phon tiers that cannot construct their parsed representation use
`DependentTier::UnparsedModsyl`, `UnparsedPhosyl`, `UnparsedPhoaln` or
`UnparsedPhoint`, each carrying a `RefusedPhonTier<K>`: the retained line (an
`UnparsedTier`) with the reason it was refused. Parsing starts with an
`ObservedTierLine` that borrows the exact label and body after checking the
single-line contract. A clean, grammatical companion lowers directly from
that observation. Recovery copies the full line into `UnparsedTier` and
carries the admitted label with it. JSON input shares the single-line check,
and each recovery variant checks the label against its own tier (the six
structured tiers through `UnparsedStructuredTier<L>`), so a `%com` line is
never held or read back as an unparsed `%mod` or `%modsyl` tier, and a
retained line never writes a second line of the file. Both backends retain the
original source and tier position rather than dropping the line or relabeling
a supported tier as unsupported. The enclosing enum preserves the tier's
identity; the raw payload is never an empty parsed tier.

The recovery path retains evidence without gaining the capabilities of a
parsed tier. In this diagram, serialization is a self-transition because it
does not repair the value or establish validity.

```mermaid
stateDiagram-v2
    state "Borrowed tier line" as Source
    state "Label and section grammar reading" as Judged
    state "Parsed Phon body" as Parsed
    state "UnparsedTier with source" as Raw
    state "PhonAdmission" as Admission
    state "Admission rejects raw body" as Rejected
    [*] --> Source
    Source --> Judged: Check label and read the body
    Judged --> Parsed: Construct typed body
    Judged --> Raw: Own the rejected source
    Parsed --> Admission: Admit body and enclosing kind
    Raw --> Rejected: Check source prerequisites
    Raw --> Raw: Serialize retained source
```

The types and recovery rendering live in
`talkbank-model/src/model/dependent_tier/types.rs`. Parser lowering lives in
`talkbank-parser/src/parser/chat_file_parser/dependent_tier_dispatch/raw.rs`
and `talkbank-parser-re2c/src/convert/tiers.rs`. The validation transition is
owned by `talkbank-model/src/validation/utterance/phon_tier.rs`; see
[Phon admission](../alignment.md#phon-tier-to-tier-alignment) for its ordered
checks and explicit unavailable-source state.

The model rejects these raw variants after construction or JSON import.
Their presence withdraws the corresponding alignment trust. A raw `%mod` or
`%pho` source still counts as present for Phon prerequisite checks but cannot
supply source words. Regeneration can replace the matching parsed or unparsed
tier in its original slot. Sanitization and utterance splitting drop raw
phonological tiers under the same policy as parsed phonological tiers.
Genuinely empty parsed tiers remain separate from malformed source and
continue to receive the applicable empty-content or grammar diagnostic.

## Custom dependent-tier labels

`UserDefinedDependentTierLabel::new(text)` admits the complete custom label,
including its leading `x` and excluding the percent sign. It requires an ASCII
letter after `x`, followed by ASCII alphanumerics, and excludes structured Phon
labels owned by `spec/symbols/phon_tier_labels.json`. The grammar's structured
prefixes and the model's exclusions are generated from that same registry.
Both parser backends construct this type before building a custom tier; JSON
deserialization and JSON Schema enforce the same boundary. The label has no
mutable string access or unchecked constructor.

The former standalone `UserDefinedTier` and suffix-only `UserDefinedTierLabel`
have been removed. Neither represented the payload used by the parsers or
`DependentTier`. Callers use `UserDefinedDependentTier` with a full checked
label; the label type's Rustdoc contains a compiled construction example.

`DependentTier::Unsupported` carries a separate `UnsupportedDependentTier`
recovery payload. Its raw label remains available for unsupported-tier
diagnostics. Empty custom-tier bodies remain representable and are judged by
the existing empty-content rule independently of label admission.

## Date admission

Construct `ChatDate` through `from_content(HeaderText)`, from content the one
emptiness decision admitted, or through the fallible `try_new` (and
`TryFrom<String>`, `TryFrom<&str>`), which refuses blank text with
`BlankContent`. There is no infallible constructor from a raw string, and a
date is never blank: a date header with nothing after its colon is
`Header::EmptyContent`. `Valid(CheckedChatDate)` contains private components
admitted together with the original spelling; read them with `day()`,
`month()`, `year()` and `as_str()`; match `Valid(date)` and use these
accessors. There is no mutable field access.

A writer that knows the parts builds a date with
`ChatDate::from_parts(ChatYear, Month, DayOfMonth)` (or
`CheckedChatDate::from_parts`), which spells `DD-MMM-YYYY` itself and is
always `Valid`, instead of formatting text and reading it back. `DayOfMonth`
(1 to 31) and `ChatYear` (0 to 9999) are `deranged` ranged integers, which
`CheckedChatDate` also stores and returns, and the parser's own day check is
`DayOfMonth::new`, so the two routes cannot disagree on the range. Like the parser, `from_parts` does not
check the day against the month: `31-FEB` is still a date of the right form.

This checks ASCII `DD-MMM-YYYY` syntax, uppercase month abbreviations and days
01-31, **not calendar validity**: impossible month/day combinations and year
0000 retain their existing admission behavior. Any other nonblank text is
`Unsupported(InvalidChatDate)`, which keeps the original spelling and the
model's own refusal: the wrong shape, or each refused day, month and year
component with the text it was split from (`refusals()`, reached through
`ChatDate::invalidity()`). Validation renders that refusal as E518 for
`@Date` or E545 for `@Birth of`, without splitting or parsing the date again;
`ChatDate` itself does not implement `Validate`, because a date alone has no
header to choose the code. JSON remains a string, deserialization uses the
same admission boundary, and the schema says `minLength: 1`; no unchecked
payload deserialization is exposed.

## Clock header admission

Both parsers and string JSON enter the clock model through the same nonblank
header boundary. Reading a clock point records its component count and units
along with any plus sign or fractional part. Duration ranges use hours and
minutes for two-component endpoints. Start times use minutes and seconds
for two-component points.

A parsed header owns its numeric values, original spelling, template fit,
and component bounds. Duration segments become a nonempty boxed slice when
admission completes. E540 and E541 consume the retained policy facts. An
unsupported value retains its text. A parsed value outside the template or
clock bounds retains its numbers too, so inspection and CHAT rendering still
work. JSON stores the original string and reconstructs the same observations
when imported.

```mermaid
flowchart TD
    Input["Nonblank header text from CHAT or JSON"] --> Clock{"Read complete numeric components"}
    Clock -->|Unreadable| Raw["Unsupported text"]
    Clock -->|Readable| Reading["Numbers and source spelling"]
    Reading --> Context{"Header kind"}
    Context --> Start["Start point in minutes and seconds or hours, minutes and seconds"]
    Context --> Duration["Duration point or ordered range endpoints"]
    Start --> Assessed["Parsed value with template fit and clock bounds"]
    Duration --> Assessed
    Assessed --> Review{"Both policy facts accepted?"}
    Review -->|Yes| Accepted["Header passes its clock check"]
    Review -->|No| Report["Report E540 or E541 with original text"]
    Raw --> Report
    Raw --> Write["Write original spelling to CHAT or JSON"]
    Assessed --> Write
```

### Dependent-tier clock times

The `%tim` model keeps complete numeric segments and their original text.
E603 reports a tier whose body cannot be read as complete numeric segments.
CLAN CHECK reports error 35 on out-of-range components such as `25:00:00`
or bare `60`, mixed field counts such as `00:10-00:00:20`, and fractional
seconds such as `12:34.567`. Both Chatter parsers currently admit those forms.

Chatter reads two-field `%tim` range endpoints as minutes and seconds.
For example, `12:00-12:05` is a five-second interval. CHECK applies an
hours-style range bound: it accepts `24:00-24:01` and rejects `25:00-25:01`
and `59:01-59:59`. This convention applies to `%tim` ranges. The authored
E603 controls include bare seconds, the last second of the day, and a
single time followed by a range.

## Timed pause admission

A timed pause is written `(S.F)` below a minute and `(M:SS.F)` from a
minute up (`(5.0)`, `(1:05.25)`). The grammar's `TIMED_PAUSE` has no hour
field: a pause of an hour or more is written in minutes (`(75:00.0)`), and
CLAN CHECK refuses `(1:01:05.0)` (its error 111), so no route writes one.
Both parsers read the token's payload through `TimedPause::new`, the one
admission of its spelling: optional minutes and a colon, then seconds with
a decimal point and optional fractional digits, or an empty seconds field
before fractional digits (`.5`). Text it refuses is never a pause: the
parsers flag the token (Tree-sitter as a traversal failure, re2c as a token
fault) and keep parsing, as for any other unreadable token.

An admitted spelling owns its numeric projection, computed once from the
fields the admission split it into:

```text
text --TimedPause::new--> TimedPause(PauseTimedDuration)
                              Parsed(ParsedPauseDuration)  whole seconds fit u32
                              BeyondProjection(spelling)   they do not
PauseLength --TimedPause::from_length--> TimedPause (always Parsed)
```

`BeyondProjection` is valid CHAT whose value exceeds the projection
(`(71582788:16.0)`): numeric range is not a CHAT syntax restriction, so it
is not a validation issue, and validation does not report it. It holds an
admitted spelling and nothing else: `PauseTimedDuration` has no public
constructor from text and no JSON reader of its own (`TimedPause`'s reader
goes through `TimedPause::new`), so arbitrary text cannot become a pause
that looks like data. Before this, `PauseTimedDuration::new("abc")` was
public and returned `Unsupported("abc")`, a value that wrote `(abc)` and
read as a pause with no length.

A producer that holds a length, not a spelling, builds the pause from a
`PauseLength`: whole seconds (`from_whole_seconds`, any `u32`) or
milliseconds (`from_millis`, refused only beyond the projection's range).
`TimedPause::from_length` is the one owner of the written form: seconds
below 60 as `S.F`; otherwise minutes, a colon and two-digit seconds; the
fraction is the milliseconds with trailing zeros dropped and at least one
digit kept (`5000` ms is `5.0`, `1250` is `1.25`, `61005` is `1:01.005`).
The written form reads back, through both parsers, into a `TimedPause`
equal to the one built: the same spelling and the same projection.

## ChatFile

The root type is `ChatFile`, representing a complete CHAT transcript:

```rust,ignore
pub struct ChatFile {
    lines: ChatFileLines,
}
```

The lines are private. `lines()` reads them and `lines_mut()` edits them in
place. Owned lines come out only through the file's consuming transitions:
`edit_lines(f)` rebuilds the whole list behind `&mut`. `ChatFileLines` itself
has no consuming accessor (no `take`, `into_vec` or owned iterator).

### A parse's model is read-only

A `ChatFile` is the editable model. No parse hands one out directly: every
whole-file parse, on both backends, yields a `LenientChatFile`, the model the
parse built behind read-only access, and the states that follow it carry the
same type (`ParseProduct::Built`, `SourceChatFile`, the refusals of parse
admission, a review of a parse).

```mermaid
stateDiagram-v2
    [*] --> Lenient: ParseFindings::parse (the one funnel)
    Lenient: LenientChatFile (read-only, may record recovery)
    Lenient --> Lenient: read, report, review, SpanShift
    Lenient --> ErrorFree: ErrorFreeChatFile::admit (no error, no record)
    Lenient --> Editable: into_editable (no record)
    Lenient --> Refused: into_editable (a record)
    Refused: RecoveredParse (holds the same read-only model)
    ErrorFree --> Edit: into_editable
    ErrorFree --> Valid: align, validated
    Edit: ChatFileEdit
    Editable: ChatFile (editable)
    Edit --> ErrorFree: admit
    Valid --> Edit: into_editable
```

Why. A recovered model is not the file, and it has no legitimate editor:
repairing invalid CHAT is a change to the source text followed by a fresh
parse. An edit of a recovered model can only drop or move what the parser
recorded about the damage (an unreadable line, a recovered header, a tainted
tier) and leave a model that looks clean. So the parse's product reaches
readers only through a view that cannot edit, and every record it holds is
on its lines, so a copy of the lines carries them.

- `LenientChatFile` derefs to `ReadOnlyChatFile`, never to `&ChatFile`. The
  view has the read accessors of `ChatFile` (lines, headers, utterances,
  participants, languages, timing evidence, which lends the bullet it found
  and never the file) and no `Clone`, no `Serialize`, no
  `validate_construction`, no rebuild
  (compile-fail doctests pin each).
  Readers handed either kind of file take `&impl ReadChatFile` or a
  `ChatFileRef` (an editable file or a parse's view, borrowed); the
  language server's shared document reads through `ChatFileRef`.
- Its own JSON and its clone carry every record, and `report(&mut self, ..)`
  stores derived alignment results without changing content.
- Made only by `ParseFindings::parse`, after its sweep has recorded every
  reported error on the model; an admitted parse is never relabeled as one
  (the streaming pipeline returns `StreamedChatFile`, whose two variants
  keep the admitted and the possibly recovered model apart). Holders of a parse
  (`SourceChatFile`, `UnreportedParse`, a review of a parse, the fix
  command's diagnosis) lend the view, not `&ChatFile`.
- The parser's file-level record (`FileRecovery`: an error placed on no
  line, or a tool failure) is a line, `Line::Record`, placed before the line
  a located tool failure lies in, else first, and never after `@End`. It has
  no bytes and writes no CHAT text; construction and JSON admission refuse a
  file holding one, as they refuse an unreadable line, so copying all the
  lines out of a parse carries the record. Model line indices count it: on
  a parse that records one, each later line sits one index after its
  source line's position, and refusal paths (`lines[i]`) name model
  indices. A tool failure outranks every recovered line when a refusal is
  classified, so it is never reported as damaged input. Two routes remain
  around the record, both new construction: dropping that one line from a
  copy, and writing the lines as CHAT text, which cannot carry it (a tier
  the parser dropped is then just absent, and the text can reparse clean).
  The closed JSON root holds only `lines`. Unknown fields are malformed input
  before construction starts.
- `into_editable` releases the model only when it records no recovery at
  all; a parse records one for every error it reports, so that is a parse
  that reported no error. Otherwise it returns `RecoveredParse`, which keeps
  the same read-only model.
- Model JSON enters only through `ValidChatFile::from_json`, which refuses a
  document recording any recovery before any model exists, so a file that
  holds a record, parsed or read from JSON, is never editable. Where a JSON
  read places a dependent tier's record (on the main tier, see below) is
  therefore never observable through an edit.

Residual: content copied out of a parse's model (`lines().to_vec()` into
`ChatFile::new`, or a cloned line or utterance) is new construction. Copies
keep their own line and tier records, the record line among them, which
construction admission refuses; a copy that leaves a recovered line or the
record line behind is a new file built from the readable rest, as deliberate
as leaving out an unreadable line. No type distinguishes a copied line from
an authored one.

A fragment parse (one header, one tier, one word, one utterance through a
`ChatParser` fragment entry point) has no enclosing model to hold a record,
so it never hands out recovered content at all: the shared fragment
admission refuses any fragment whose lowering reported an error, on both
backends (see the parser-backends chapter, "API shape"). Recovered content
is read through the whole-file parse and its read-only model.

Header lines are the authority for file options and media. `option_flags()`
borrows the last `@Options` header's flags (empty when absent), and
`media_header()` borrows the first `@Media` header (absent when undeclared).
These accessors preserve recovery-model selection; neither proves unique headers
or valid media linkage. Line edits take effect immediately. JSON has no duplicate
root `options` or `media` fields that could disagree with the headers. Language
declaration likewise comes from `language_declaration()`, not a cached field.
Participant metadata likewise borrows current `@Participants`, `@ID` and
`@Birth` headers through the shared join. `get_participant()` and
`all_participants()` return `ParticipantView` values; `declared_speakers()`
retains declarations even when their ID metadata is absent. The borrowed views
are tied to the immutably borrowed headers. Both parsers preserve qualified
headers after syntax admission. The semantic join resolves references to the
admitted roster and reports E524 at each undeclared `@Birth of`,
`@Birthplace of` or `@L1 of` header. An admitted birth reference supplies its
date to the participant view. Validation and transforms report the same
participant findings for parsed and imported models.

```mermaid
flowchart LR
    parser[Either parser] --> header[Authored qualified header]
    header --> join[Resolve the speaker against the admitted roster]
    join --> declared[Declared speaker]
    declared --> metadata[Retain first ID and first birth per speaker]
    metadata --> order[Produce views in declaration order]
    order --> report[Report diagnostics and publish borrowed or detached views]
    join --> undeclared[E524 at the authored header]
```
The join indexes the admitted roster's borrowed speaker codes once. Small
rosters use four inline slots, and larger rosters use an indexed lookup.
The first matched ID and birth date stay with the observed speaker. The
completed view follows declaration order, and the reporting transition
publishes it only after delivering its diagnostics. Detached snapshots
consume the same join directly.

Participant metadata lives in the authored headers inside `lines`. For an
explicitly detached snapshot, call `to_owned_participant()`.

Validation always runs on an aligned model (`AlignedChatFile`, made by
`ErrorFreeChatFile::align` or inside `validate_construction`). It returns either
an immutable `ValidChatFile` with rules/name/diagnostics or a
`ValidationFailure` retaining the rejected model. The owned diagnostic
collector determines admission even if the caller's sink discards errors;
unknown or recovered parse provenance also refuses complete admission.
`into_unchecked` consumes a proof and withdraws source parse health, alignment
and alignment findings before returning a mutable model. A withdrawal removes
trust, never a recorded parser recovery: a recovered utterance stays
recovered through every edit and release, so a refused model cannot be
re-exported as clean JSON. Language analysis
borrows its immutable input separately.

### Constructing rather than parsing

`Utterance::new` starts with unknown provenance. Authored fields live in
`UtteranceTiers`. An utterance exposes them through immutable dereferencing and
`tiers()`. `edit_tiers()` withdraws parse and alignment observations
before returning a mutable tier view. `into_tiers()` consumes the owner and
drops those observations. Appending a dependent tier uses the same withdrawal.
Raw tier data carries no runtime evidence and cannot compute alignments.

The parser's recovery record is authored data, carried by the tier values
themselves: `MainTier::recovery` and `DependentTierEntry::recovery` are
private fields, so a tier keeps its record through every copy and move.
`UtteranceTiers::new(main)`, `Utterance::new(main.clone())`, a rebuild from
`into_tiers()`, and assigning tiers through `edit_tiers()` or the public
fields of `UtteranceTiers` all keep the record of every tier they keep, and
no finishing step lowers it: a recovered parse is repaired on its source text
and parsed again, never in the model. What a route cannot keep is the record
of a tier it drops, and a tier value built anew carries none, as a newly
constructed utterance carries none: the model cannot tell a fresh value from
an authored one.

A parser records each tier's recovery on that tier as it lowers it
(`MainTier::record_parse`, and `LoweredTiers::attach_lowered`, which takes
a `DependentLowering`: `Kept { entry, parse }`, whose entry records its own
damage in its own domain or with no domain for `%com`, a custom or
unsupported tier, or `Dropped { kind, region, reported }` for a line whose
lowering kept no tier). A drop carries the `RecoveryFinding` of the error
reported for the lost line, so a tier cannot leave an utterance without a
record. The finding travels by type: Tree-sitter's tier lowering returns
`Result<DependentTierEntry, RecoveryFinding>`, each refusal carrying the
finding of the error it reported (`RecoveryFinding::report_refusal`, a
reported producer fault, the shared model's refusal to retain a line, or,
where a reader reported into the tier's recorder and returned nothing,
`TierFindings::refusal`, which reports a tool failure when nothing was
reported). re2c drops a line the shared model refuses to retain with the
finding of the tool failure the model reported, whether the refusal comes
at model conversion or when its AST is built (`DependentTierParsed::Refused`,
which conversion drops on the utterance in the tier's domain). `LoweredTiers` is
the parser-side form of `UtteranceTiers`: its dependent tiers are added only
through `attach_lowered` and `insert_lowered` (a deferred tier placed at its
source position). No `UtteranceTiers` converts to one, though any caller can
build one from parts (`LoweredTiers::new`, `DependentLowering::Kept`); only
`ParseFunnel::finish_utterance` turns it into parsed tiers, and only a
backend's own parse opens a funnel (with the residual stated above). A
recovery in content no kept tier holds is an `UnheldRecovery`, and each
carries the source region it lies in: `Utterance(region)`, an unrecognized
stretch between tiers (the main tier and every dependent domain);
`Dependents(region)`, an unreadable tier line or recovery adjacent to the
utterance (every dependent domain); and `DroppedTier { kind, region }`, a
damaged tier the lowering dropped (its own domain, or none). There is one
route to such a record, `record_unheld(UnheldRecovery, RecoveryFinding)`, on
`LoweredTiers` while the utterance is built and on `Utterance` once it is
finished. The record goes on the main tier, the one tier every rebuild of an
utterance from its parts carries, so no change to the dependent tiers moves
or drops it; the region goes beside it, as parse-phase evidence that is
never serialized. Recording on the tier that recovered keeps the record
while that tier remains. The wire's `recovered` is the join of the tiers'
records, so its spelling is unchanged; a JSON read keeps the wire's record
on the main tier, so the JSON route is never weaker than the parse route.
Equality follows the wire: tiers compare by content, and utterances compare
the join of their tiers' records, not which tier holds it, so a written
utterance equals itself read back.

The funnel's sweep (`ParseFindings::parse`) records every error the parse
reported on the lines it lies in. Within an utterance it places each error
by a closed `Placement`: inside the main tier (the main tier records it, and
any dependent tier it straddles into); inside kept dependent tiers only
(each records it in its own domain); in no kept tier but inside a recorded
unheld region (that record stands for it, so a dropped tier's error taints
only the dropped tier's domain and the main tier's own checks and
alignments still run); or in no tier and no region, between or after the
tiers (the main tier records it). Recording only joins, so an error is
recorded even beside a tier that records a recovery already: a main-tier
error beside a recovered `%mor` taints the main tier too.

The utterance's runtime provenance (parsed, constructed, or withdrawn) is
separate from the record. Withdrawn provenance vouches for nothing: tiers
that record a recovery read as tainted in every domain.

A parser finishes an utterance through `ParseFunnel::finish_utterance`,
which records the parser's observation as the utterance's provenance. A
`ParseFunnel` is made only by a whole-file parse's own sink
(`FunnelSink::funnel`), and a parse opens only with the backend's
`ParserBackend::FunnelKey`, which only that backend's crate can make, so
no caller of a backend mints parsed provenance. It is not a seal:
`ParserBackend` is a public trait and Rust has no friend crates, so a crate
that implements a whole backend of its own (with any key, `()` included) can
open a parse and finish tiers it assembled as parsed. That is deliberate
misuse in plain view, accepted as a residual.
`finish_utterance` takes `LoweredTiers`, never `UtteranceTiers`. The routes
that add a record to a finished utterance (`record_unheld`,
`record_main_recovery`, `record_dependent_recovery`) are public because they
can only taint: a record joins what the tiers hold and the same producer
observes them again. A tier lowered apart from its
utterance (a deferred `%wor` tier) joins it inside the parse, before the
utterance is finished, so no tier leaves a parse to be placed after it.
The one route that adds a tier to a finished utterance is
`ParseFunnel::append_parsed_tier` (a recovered tier adjacent to it), with
one provenance policy: a parsed utterance is observed as parsed again, with
the tier, and any other provenance is withdrawn, so a parse is never minted
on tiers no parse finished and a construction check never vouches for a
tier it did not see. `parse_health()` reads that provenance without a fresh
recovery traversal for every alignment gate; an explicit record observes the
tiers again. Every other route that lends the tiers mutably or releases them
withdraws the provenance; the tiers' records stay.

Every taint takes a `RecoveryFinding`, the proof that an error-severity
diagnostic was reported for it. The only ways to make one are
`RecoveryFinding::report`, which reports the error and returns the proof for an
error (none for a warning), and a `TierFindings` recorder, whose
`TierParse::Damaged` carries one when the tier's lowering reported an error. So
a parser cannot record a recovery it did not report. The proof says the error
reached a sink, not that a product kept it, which is why parse admission still
refuses a product whose model records a recovery while its diagnostics hold no
error (`ParseRefusal::UnreportedRecovery`).

The parser's own record (the origin, not the observation) is serialized on an
utterance as `recovered`: the alignment domains it recovered from, an empty
list for a recovery that withdrew none, absent when none was recorded. JSON
admission refuses an utterance carrying it (`RecoveredSlot::RecordedRecovery`),
so damage a parser handled by dropping bytes, with no item left to show it,
still refuses the JSON. The observation is not serialized: it also taints from
items the model shows itself, including a Phon companion tier kept unparsed,
which admission accepts. Canonical CA omission normalization preserves
recovery classification while withdrawing derived computations.

```mermaid
stateDiagram-v2
    [*] --> AuthoredTiers
    AuthoredTiers --> UnknownUtterance: consume into mutable model
    AuthoredTiers --> RecordedUtterance: native producer finishes complete tiers
    UnknownUtterance --> ConstructedUtterance: successful construction admission
    RecordedUtterance --> ComputedUtterance: compute and retain alignment
    ConstructedUtterance --> ComputedUtterance: compute and retain alignment
    ComputedUtterance --> UnknownUtterance: edit_tiers withdraws evidence
    RecordedUtterance --> UnknownUtterance: edit_tiers withdraws clean evidence
    RecordedUtterance --> RecordedUtterance: edit_tiers keeps a recorded recovery
    ConstructedUtterance --> UnknownUtterance: edit_tiers withdraws evidence
    UnknownUtterance --> AuthoredTiers: consuming into_tiers
    RecordedUtterance --> AuthoredTiers: consuming into_tiers keeps a recorded recovery
    AuthoredTiers --> RecordedUtterance: Utterance from tiers recording a recovery
```

The attached alignment metadata is uncomputed or computed, privately.
`alignments()` lends the computed set, if present. On a `ValidChatFile`,
`aligned_utterances()` admits each turn to an `AlignedUtterance` that holds
both borrows. An unexpectedly uncomputed turn stays at its original position
as an error. `alignment_errors()` streams findings from the
computed set. The result owns those findings directly, removing the duplicate
diagnostic vector and its cloned errors. Import discards serialized
alignments; validation computes fresh evidence for the current owner before
reporting findings.

ASR and resegmentation callers assemble typed structure, then consume the file
through `validate_construction(rules, errors, name)`. It first refuses a model
holding a line that did not parse (a recovery node), which no rule would
otherwise report, then aligns and runs the existing model rules, without
serializing and reparsing CHAT. Success returns `ValidChatFile`; newly admitted utterances
carry `ParseHealthState::Constructed`, **not** parser-backed `Clean`. Recorded
parser recovery still rejects. Failure withdraws new construction admission.
This proves the supplied structure under the selected rules, not completeness
relative to any original source or fidelity to audio.

Construction admission never authorizes source-byte splicing, even when copied
components retain spans. JSON omits runtime provenance other than a recorded
recovery and restores `Unknown` on import for every other utterance. Consuming a proof
with `into_unchecked` withdraws source and construction authority together with
its document-level computed metadata. Utterance tier mutation goes through `edit_tiers()`. `SourceIndex` binds
coordinate lookups to immutable text. `DocumentLanguages` borrows the complete
document while retaining language results, and lends no document back, so
the analysis of a parse's read-only view (`analyze_languages` is in the read
API, `ReadChatFile`) never becomes a `&ChatFile` of that parse. Those borrows
exclude input edits.

Each `Line` is either a `Header` or an `Utterance`. The main ownership relationships (not an exhaustive field inventory):

```mermaid
flowchart TD
    valid[ValidChatFile carries validation evidence] --> chatfile[ChatFile]
    chatfile --> lines[Ordered header and utterance lines]
    chatfile --> languages[analyze_languages borrows the document, lends none back]
    lines --> headers[Current header values]
    lines --> utterances[Actual utterance owners]
    headers --> declarations[Options, media, participants and languages]
    utterances --> authored[UtteranceTiers owns authored content]
    authored --> health[RecoveryRecord on each tier that recovered]
    utterances --> alignment[AlignmentMetadata]
    languages --> results[Completed baseline and word assignments]

```

Dependent tiers are ordered `DependentTierEntry` values: each combines its
typed tier with source-separator metadata. Use tier accessors or match
`entry.tier`; do not assume a unique fixed slot for each kind. See
[Dependent Tiers](../../chat-format/dependent-tiers.md) for their representations.

## Three-Level Content Hierarchy

CHAT main-tier content has three type layers. Groups can nest recursively;
three layers does not impose a maximum tree depth. The following is a
conceptual layout, not a copy-pasteable Rust declaration.

```text
ChatFile
└── Line::Utterance
    └── MainTier
        └── TierContent
            ├── content: TierContentItems         ← Level 1
            │   ├── Word(Box<Word>)
            │   │   └── word.content()            ← Level 3
            │   ├── OverlapPoint(OverlapPoint)
            │   ├── Group(Group)
            │   │   └── BracketedContent
            │   │       └── BracketedItems        ← Level 2
            │   ├── PhoGroup, SinGroup, Quotation
            │   │   └── (same BracketedContent)
            │   ├── Retrace(Box<Retrace>)
            │   ├── Pause, Event, Separator, ...
            │   └── AnnotatedWord, AnnotatedGroup, ...
            ├── bullet: Option<Bullet>
            ├── linkers: TierLinkers
            └── terminator: Option<Terminator>
```

### Level 1, `UtteranceContent`

Read items through `utterance.main.content.content.as_slice()`. The main
categories are:

| Category | Variants |
|---|---|
| Words | `Word`, `AnnotatedWord`, `ReplacedWord` |
| Groups and quoted spans | `Group`, `AnnotatedGroup`, `PhoGroup`, `SinGroup`, `Quotation`, `AnnotatedQuotation` |
| Retraces | `Retrace`, `AnnotatedRetrace` |
| CA markers | `OverlapPoint`, `Separator` |
| Events | `Event`, `AnnotatedEvent`, `OtherSpokenEvent` |
| Actions | `Action`, `AnnotatedAction` |
| Timing | `InternalBullet` |
| Scope markers | `LongFeatureBegin/End`, `NonvocalBegin/End/Simple`, `UnderlineBegin/End` |
| Other | `Freecode`, `Pause` |

**Critical rule:** every `match` on `UtteranceContent` must explicitly
list every variant. No `_ =>` catch-alls. Project policy: silent data
loss when new variants are added is unacceptable.

### Level 2, `BracketedItem`

Content inside groups (`<...>`, `‹...›`, `〔...〕`, `"..."`) is held in
`BracketedContent`. Read `group.content.content.as_slice()` rather than
reaching into the collection wrapper's private storage.

`BracketedItem` mirrors `UtteranceContent` closely. Retrace content
(`<word word> [/]`, `word [//]`) is a dedicated `Retrace` variant at
both levels, not hidden inside `AnnotatedGroup`. Groups can nest
arbitrarily deep.

### Level 3, `WordContent`

Content inside a single word token, read through `word.content()`:

| Variant | Example |
|---|---|
| `Text` | plain text segment |
| `Phonetic` | `@u` phonetic transcription segment |
| `Shortening` | `(lo)`, an omitted sound: one item holding its parentheses and a nonempty body of text and linkage items |
| `OverlapPoint` | `butt⌈er⌉`, overlap inside a word |
| `CAElement` | `↑ ↓` prosody markers |
| `CADelimiter` | `° ∆` paired delimiters |
| `StressMarker` | `ˈ ˌ` |
| `Lengthening` | `:` |
| `SyllablePause` | `^` |
| `CompoundMarker` | `+` in `ice+cream` |
| `CliticBoundary` | `~` in a cliticized form |
| `LinkageMarker` | `_` in `Santa_Claus` |
| `UnderlineBegin/End` | scope delimiters |

**Key insight:** overlap markers can appear at all three levels, as
standalone `UtteranceContent::OverlapPoint` (space-separated:
`⌈ word ⌉`), as `BracketedItem::OverlapPoint` (inside groups), or as
`WordContent::OverlapPoint` (intra-word: `butt⌈er⌉`). Any traversal
looking for overlap markers must check all three levels.

### Prosodic delimiter balance

Validation walks the existing content structure in order, including
nested groups and both sides of replacements. Only an open prosodic
delimiter needs a record. When the next occurrence of its kind arrives,
the accumulator removes the open location. The final iterator owns the
remaining openings in source order. A paired marker never reaches the
E230 reporter, and each delimiter kind holds at most one pending entry.

```mermaid
flowchart TD
    Walk[Walk word elements in source order] --> Seen{Opening of this kind pending?}
    Seen -->|Yes| Close[Remove the opening]
    Seen -->|No| Open[Keep the new opening and location]
    Close --> Next{More elements?}
    Open --> Next
    Next -->|Yes| Walk
    Next -->|No| Report[Consume the remaining openings as E230]
```

## Annotated Wrappers and Replaced Words

### `Annotated<T>`

Adds scoped content annotations (such as `[* m]` and `[= explanation]`) to
an annotatable inner type. Retraces have their own structure:

```rust,ignore
pub struct Annotated<T> {
    pub inner: T,
    pub scoped_annotations: AnnotatedContentAnnotations, // NEVER empty
    pub span: Span,
}
```

**The annotations are never empty**, and that is enforced by the type rather
than checked afterwards: `AnnotatedContentAnnotations::new` returns `None` for
an empty list, so an annotated wrapper cannot be built without an annotation.
A construct carrying none is the BARE variant instead, and that `Option` IS the
bare-versus-annotated decision at every construction site.

At Level 1: `AnnotatedWord(Box<Annotated<Word>>)`,
`AnnotatedGroup(Annotated<Group>)`,
`AnnotatedEvent(Annotated<Event>)`,
`AnnotatedAction(Annotated<Action>)`. The same variants exist at Level 2, and
so does every bare counterpart: see
[Annotations](../../chat-format/annotations.md) for the full pairing.

### `ReplacedWord`

Represents `word [: replacement]`, a surface form with a replacement:

```rust,ignore
pub struct ReplacedWord {
    pub word: Word,
    pub replacement: Replacement,
}
pub struct Replacement {
    pub words: ReplacementWords, // nonempty checked collection
}
```

Convention when extracting words for NLP depends on the domain. Mor uses
replacement words when present because morphology follows the correction.
Wor uses the original surface word because timing follows what was spoken.

## Tier Domains

Different NLP tasks need different views of the same content. The
`TierDomain` enum controls which words count for each tier and how
groups are traversed:

| Domain | Used by | Traversal / membership distinction | Counts separators? |
|---|---|---|---|
| `Mor` | `%mor` / `%gra` alignment | Retraces and alignment-excluded annotations are omitted | Yes, `,` `„` `‡` carry mor items (`cm\|cm`, `end\|end`, `beg\|beg`) |
| `Wor` | `%wor` generation and timing binding | Excludes omissions, fragments, nonwords and untranscribed tokens; retains eligible retraced/surface words | No |
| `Pho` | `%pho` alignment | A `PhoGroup` is one positional unit; leaf walkers do not enter it | No |
| `Sin` | `%sin` alignment | A `SinGroup` is one positional unit; leaf walkers do not enter it | No |

The content walker takes `Option<TierDomain>`: `Some(domain)` for
domain-aware descent and annotation gating, `None` to traverse without that
domain filter. A walker is not itself the complete count or timing-admission
policy. Use the alignment owner for positional units and
[`WorMainTierProjection`](../wor-timing.md#current-membership-policy) for word
timing membership and binding.

In particular, an atomic group is not excluded from alignment merely because
`walk_words` emits no words for it. Positional collectors consume the shared
descent decision's atomic payload; leaf walkers consume only its entered
content. Word eligibility and non-word positional units belong to those
domain-specific consumers, not to the number of walker callbacks.

## Content Walkers

`talkbank-model` exports closure-based walkers. Two layers:

- `walk_content`: visits supported content leaves through recursive
  containers; it does not emit container wrappers or each intra-word item.
- `walk_words` / `walk_words_mut`, filtered to words / replaced words
  / separators, with domain-aware gating. They do not replace alignment counts.

Choose the owner for the question:

| Task | API |
|---|---|
| Inspect content-level leaves | `walk_content` |
| Inspect or edit word-bearing leaves | `walk_words` / `walk_words_mut` |
| Inspect words with their governing code-switch scope | `walk_words_scoped` |
| The same words plus a boundary wherever something else stood (scope edges, non-word items, excluded content) | `walk_words_bounded` |
| Collect or count structural alignment positions | `collect_tier_items` / `count_tier_positions`, with `PositionalDomain` |
| Determine `%wor` membership and timing bindings | `WorMainTierProjection` |

```rust,ignore
use talkbank_model::alignment::helpers::{
    walk_words, walk_words_mut,
    WordItem, WordItemMut,
    TierDomain,
};

walk_words(content, Some(TierDomain::Mor), &mut |leaf| {
    match leaf {
        WordItem::Word(word) => { /* ... */ }
        WordItem::ReplacedWord(replaced) => { /* ... */ }
        WordItem::Separator(sep) => { /* ... */ }
    }
});
```

```mermaid
flowchart TD
    input["&[UtteranceContent]<br/>+ domain: Option&lt;TierDomain&gt;"]
    dispatch["Match content variant"]
    word["Word → emit WordItem::Word"]
    rw["ReplacedWord → emit WordItem::ReplacedWord"]
    sep["Separator → emit WordItem::Separator"]
    group["Groups / quotations / retraces<br/>(including annotated forms)"]
    gate{"Shared descent<br/>decision"}
    excluded["Excluded<br/>(no leaf callbacks)"]
    atomic["Atomic positional group<br/>(no leaf callbacks)"]
    recurse["Recurse into<br/>group.content"]

    input --> dispatch
    dispatch --> word & rw & sep & group
    group --> gate
    gate -->|"Excluded"| excluded
    gate -->|"Atomic"| atomic
    gate -->|"Into"| recurse
    recurse -->|back| dispatch
```

### What `walk_words` does NOT visit

Only words and separators. Not `OverlapPoint` (any level), not
`CAElement` within words, not events / pauses / actions, not internal
bullets. Use `walk_content` for content-level leaves and inspect `Word::content()`
when the operation needs intra-word markers. It does not automatically emit
each `WordContent` item; `extract_overlap_info` below is the worked example.

### `extract_overlap_info`, overlap regions

Walks content with `walk_content` at the `%wor` domain and applies
`TierWord::admit(..., TierDomain::Wor)` when advancing word positions. That
eligibility check, not the walker alone, keeps positions on the `%wor`
projection's scale. It inspects content-level markers and markers inside
surface words, not editorial replacement words, and pairs boundaries by kind
and index (⌈ with ⌉, ⌊ with ⌋) into `OverlapRegion` structs.
Used by the alignment pipeline (onset estimation). Pairing across
utterances is the file-level relation `FileOverlaps`
([Overlap Pairing](../overlap-pairing.md)), which E347, W347, E348 and
`chatter inspect overlaps` read.

## Validation

Beyond what the grammar enforces, validation (always aligned) checks semantic
constraints:

- `%mor` alignment: number of MOR items matches alignable main-tier words.
- `%gra` structure: sequential indices, ROOT checks, circular dependency.
- Header consistency: `@ID` codes match `@Participants`.
- Speaker references: all `*SPEAKER:` codes declared.

Structural alignment and `%wor` timing state are computed from the same typed
main-tier model:

```mermaid
flowchart TD
    main["MainTier content"]
    positions["Domain-specific positional traversal<br/>words, atomic groups and eligible non-word units"]

    subgraph "Structural Alignment and Timing State"
        mor["%mor<br/>custom logic<br/>(clitic handling)"]
        pho["%pho<br/>positional alignment<br/>(PhoGroup is one unit)"]
        sin["%sin<br/>positional alignment<br/>(SinGroup is one unit)"]
        wor["%wor timing sidecar<br/>Missing | Drifted | CountMatched<br/>main lexical + %wor bullets"]
        gra["%gra<br/>align to %mor chunks<br/>(not main tier)"]
    end

    main --> positions
    positions --> mor & pho & sin
    main --> projection["WorMainTierProjection<br/>FilteredLexicalV1"] --> wor
    mor --> gra
```

For the alignment algorithms themselves, see
[Alignment](../alignment.md).

## Common Pitfalls

1. **Choose the required notion of adjacency.** Consecutive lexical words,
   structural alignment positions, neighboring syntax items and adjacent source
   bytes are different relationships. Recursive word traversal accounts for
   nested content, but can skip intervening non-word leaves or excluded groups;
   its consecutive callbacks do not prove source adjacency. Use the relevant
   domain projection for alignment and source-bound syntax/spacing evidence
   for lexical adjacency. Flat array indices alone do not establish either.
2. **Missing intra-word content.** Overlap markers, CA elements, and
   other markers can appear inside `Word` content. Checking only
   `UtteranceContent::OverlapPoint` misses `WordContent::OverlapPoint`
   (e.g., `butt⌈er⌉`, `a⌈nd`).
3. **Missing annotated variants.**
   `UtteranceContent::AnnotatedWord` and `AnnotatedGroup` wrap inner
   types in `Annotated<T>` and are easy to forget.
4. **`BracketedContent` access.** `Group.content` →
   `BracketedContent` → `BracketedItems`; use slice/iterator APIs rather
   than private tuple storage.
5. **Separator counter sync (Mor domain).** Tag-marker separators
   (`,` `„` `‡`) count as NLP words because they have %mor items. Any
   code counting words in the Mor domain must count these separators
   too.

## Serialization

- **CHAT**: `WriteChat` serializes supported model values. Writing is not
  validation and need not reproduce original source bytes. Renderers use
  `ChatWriter`, whose associated error belongs to the destination. Existing
  `std::fmt::Write` sinks propagate `fmt::Error`; owned-string helpers use
  `ChatString` with `Infallible`, so they cannot suppress a rendering error and
  return a partial string as success. The rendering interface accepts text,
  characters and decimal integers, not arbitrary fallible `Display` callbacks.
  Streaming failure may leave a prefix in the caller's sink; callers must handle
  the returned error. Changing an implementation requires migrating its bound
  to `W: ChatWriter` and its result to `Result<(), W::Error>`.
- **JSON**: the transcript model has a serde representation; runtime trust,
  source indexes and accepted-document evidence are not reconstructed by
  deserialization. `ValidChatFile` has no deserialization path. See the
  [JSON Schema](../../chatter/integrating/json-schema.md) for wire shape,
  which is distinct from CHAT semantic validity.
- **JSON Schema**: derived via `JsonSchema`. Run
  `just schema-gen` to regenerate
  `schema/chat-file.schema.json`.

### Word JSON output

The serializer borrows a `Word` through one `WordJson` projection. Serde
reads its declared fields to decide which values to write, and the same
projection supplies the schema. The model's single suffix supplies either
the form or the language property. Raw spelling streams from the word;
cleaned text and structured leaves are borrowed from their owners.

```mermaid
flowchart LR
    word["Word"] --> borrowed["Borrowed WordJson fields"]
    suffix["One word suffix"] --> borrowed
    borrowed --> json["Serialize the word"]
    definition["WordJson field definitions"] --> schema["Generate the word schema"]
```

### Model import and completed edits

The JSON decoder supplies raw lines. One consuming admission checks for a
retained unreadable line. A successful admission owns the same document
through provenance preparation, alignment and complete validation. An
admitted edit already completed the unreadable-line check while discarding
old source and alignment evidence. Its construction validation consumes
that same proof.

```mermaid
flowchart LR
    Json[Decoded JSON lines] --> Admission{Admit readable structure}
    Raw[Explicit typed construction] --> Admission
    Edit[Mutable edit] --> CheckedEdit{Admit edit and withdraw old evidence}
    Admission -->|Readable| Construction[Admitted construction]
    CheckedEdit -->|Readable| Construction
    Admission -->|Unreadable| Refusal[First retained unreadable line]
    CheckedEdit -->|Unreadable| Refusal
    Construction --> Prepare[Prepare construction provenance]
    Prepare --> Alignment[Compute tier alignment]
    Alignment --> Validate{Complete validation}
    Validate -->|Accepted| Valid[ValidChatFile]
    Validate -->|Refused| Findings[Model and validation findings]
```

`ValidChatFile::from_json` reports a retained unreadable line at its model
path. Imported computed metadata has no authority. Alignment and validation
operate on the actual decoded tiers and headers.

## Memory and Interning

Storage details belong to the owning Rust types. For example, utterances use
`SmallVec` for preceding headers and dependent-tier entries, while shared
string representations avoid duplication in selected types. These choices
are not a memory bound or a performance guarantee for every transcript;
measure the operation and input population before changing them.
