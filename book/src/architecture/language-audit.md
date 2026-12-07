# Language Audit

**Status:** Current
**Last modified:** {{git-dates:page}}

`chatter-languages` asks whether a transcript's language labels are what its
words are. The logic is the `talkbank-language-audit` library
(`crates/talkbank-language-audit`); the binary (package
`talkbank-chatter-languages`, `crates/chatter-languages`) only expands paths
(`talkbank_transform::paths::inputs`, as `chatter` does), parses each file
and renders the typed findings. The user's view is in
[Language Audit](../chatter/user-guide/language-audit.md).

```mermaid
flowchart LR
    B["chatter-languages<br/>(binary, 216 MB)"] --> L["talkbank-language-audit<br/>(library)"]
    B --> T["talkbank-transform<br/>(inputs, worker pool, JSON lines)"]
    L --> T
    L --> G["lingua<br/>(compiled-in models)"]
    C["chatter<br/>(binary, 33 MB)"] --> T
```

`lingua` compiles each enabled language's model into whatever links it,
about 210 MB for the languages TalkBank declares. Only
`talkbank-language-audit` depends on lingua, and only
`chatter-languages` depends on that, so `chatter`, `chatter-desktop` and every
other crate build and link none of it.

## Parallel files, one ordered report

The command runs files through the shared worker pool
(`talkbank_transform::worker_pool::fan_out`). The grammar is admitted once
(`talkbank_parser::ParserSeed`) and each worker makes its Tree-sitter parser
from it; all share one `LinguaDetectors`, since lingua loads each language
model once per process and its detectors are thread-safe. Workers send
`(InputIndex, FileOutcome)` to a single printer thread, which keeps early
arrivals in a `BTreeMap` until the file before them is written, so the
report is in input order. It holds the outcomes that overtook a slower file;
when the stream ends it writes whatever is still held (behind a file whose
worker died) in order too, so no audited file goes unreported. A printer
that cannot write returns and drops the receiver, which stops every worker
at its next send. After the join the run's end is a `RunEnd` (`Clean`,
`InputRefused`, `ToolFault`, worst wins), and the pool's
`PoolOutcome::shortfalls(expected, produced)`, the reading it shares with
`chatter to-json`, reports worker faults and files with no outcome; those
are counted as not audited and the run exits 3.

Determinism is part of the contract: `Confidence::new` rounds every detector
value to nine decimal places, because lingua's values differ in the last
digits between runs on the same text, and `Scores::admit` breaks ties by
language, so rounded values that tie are ranked the same way every run.
With that, an audit of 552 corpus files was byte-identical at 1, 3 and 12
jobs (2026-12-02).

## Pipeline

```mermaid
flowchart TD
    S["ErrorFreeSourceChat<br/>(source bound to its parse)"] --> K["UtteranceAtLine<br/>bound main-tier line and utterance"]
    K -->|"TranscriptRuns::of"| R
    subgraph R["runs.rs"]
        W["visit_utterance_words(Mor)<br/>one walk per utterance"] --> L["label each word into reusable scratch<br/>ExtractedWord::resolve_language<br/>+ Utterance::baseline_language"]
        L --> G["group consecutive equal labels<br/>DetectionRun { label, text, place }"]
    end
    R --> P["FilePlan::of(Declared)<br/>declared code to Detectable,<br/>Sinitic and alias rules"]
    P --> C1["check 1: default runs vote<br/>(per-file detector)"]
    P --> C2["check 2: default text<br/>(open detector, once per file)"]
    P --> C3["check 3: marked runs<br/>(per-file detector)"]
    C1 --> A["LanguageAudit"]
    C2 --> A
    C3 --> A
```

## No second resolver

The audit adds no CHAT walking and no language resolution of its own. Words
come from `extract::visit_utterance_words` with `PositionalDomain::Mor`
(the words `%mor` sees). Each word's language comes from
`ExtractedWord::resolve_language`, which carries the word's governing mark
(its own `@s`, an enclosing span, or the utterance) so the mark cannot be
paired with another word's position. The utterance's baseline language (a
precode, or the primary) comes from `Utterance::baseline_language`, the public
face of the model's one baseline decision (`UtteranceBaseline`), which
language analysis also uses. A run's label is `RunLabel { provenance, code }`:
`Provenance` (`Default`, `Precode`, `WordMark`, `Span`) is what lets check 1
take only unmarked runs and check 3 only marked ones.

Words with no single language (`@s:eng+spa`, `@s:eng&spa`) end a run and are
counted as `unlabelled_words`; they are never judged.

## The detector seam

The policy sees a detector only through two traits in `detector.rs`:
`LanguageDetector::scores(&JudgeableText) -> Result<Option<Scores>, NotAProbability>`
and `DetectorFamily`, which yields a per-file detector restricted to a
`Candidates` set and the open detector built once per process.
`LinguaDetectors` is the real family; the policy tests use a double that
counts function words, and the adapter has its own contract tests on real
sentences.

Types along that seam carry the checks once:

- `JudgeableText` is made only by `RunText::judgeable(minimum)`, so a detector
  is never asked about a run below the letter minimum.
- `Confidence` is made only from a value in `[0, 1]`; a detector returning
  NaN is a counted fault (`detector_faults`), never a clamped vote.
- `Scores` is made only by `Scores::admit`, which admits each value as a
  `Confidence` and ranks them; it is a `NonEmptyVec`, so `best()` needs no
  check.
- `Candidates` holds at least one language, so lingua's empty-set panic is
  unreachable.

## The detector's languages are lingua's own

lingua compiles each language model into the binary as a Cargo feature, and
its `Language` enum (like its ISO 639-3 code enum) has a variant only for an
enabled feature. `Detectable` is a newtype over `lingua::Language`, so the set
of languages and their codes are lingua's, and no table here mirrors them.
`Detectable::kinship` matches the enum exhaustively, so enabling a feature
anywhere in the build (Cargo unifies features) adds a variant that match
misses, and the build fails there rather than silently ignoring a language.
The enabled set is the languages in TalkBank `@Languages` declarations that
lingua supports, plus Bokmal for `nor`, less Serbian, whose lingua model reads
only Cyrillic while every TalkBank Serbian transcript is in Latin script.
`coverage(code)` maps a declared CHAT code to the detector: the Sinitic codes
and the `nor`/`pes`/`srp` aliases by rule (`srp` is read by the Croatian
model), and every other code by parsing it as lingua's ISO 639-3 code.

### Scripts: a model reads only its own

A lingua model is trained on one script: its Japanese, Chinese, Hebrew,
Greek, Arabic or Hindi model scores Latin letters as nothing, so a romanized
run goes to whichever Latin-script language fits best. The first corpus run
(2026-12-02) reported romaji Japanese as Swahili and English, romanized
Arabic as Dutch and Turkish, jyutping Cantonese as Tswana, and 1,150
romanized Hindi runs under `[- hin]` as English. So `LetterCount` also
counts Latin letters (and kana, below), and `FilePlan` decides, once, a
`ScriptRule`: `NoLatinFor(code)` names the first declared code whose model
does not read Latin (`Detectable::reads_latin`, lingua's own
`all_with_latin_script`), and `AnyScript` otherwise. The rule is an argument
of `RunText::judgeable`, the only way to make the `JudgeableText` a detector
accepts, so no text reaches a detector without it: a Latin-script text in
such a file is refused as `Refusal::Romanized`, which a run records as
`RunAbstention::Romanized` and check 2 as `FileAbstention::Romanized { code }`.
Text in other scripts is judged as before; English is never written in
kana, so only the Latin direction is ambiguous.

A second script rule is about what a detection means: Japanese and Chinese
share Han characters, and the detector read Mandarin written only in Han
(Beijing, Xinjiang) as Japanese. `Detectable::as_read_in(letters)` makes a
Japanese reading of a text not written as Japanese (kana under a fifth of
its syllabic characters, `LetterCount::written_as_japanese`) a Chinese one,
before the reading is interpreted, in checks 1 and 3 and in check 2's
family sums. A share, not any kana: those Mandarin transcripts carry stray
kana among thousands of Han characters. Japanese text in a Chinese file is
still Japanese.

The models cost binary size: about 210 MB for the enabled languages in a
release build (measured 2026-12-03 on macOS ARM64: `chatter-languages` 216.3
MB, `chatter` 33.4 MB), which is why the audit is its own crate and binary.

## The file plan

`FilePlan::of(Declared)` maps each declared code once:

- Codes that meet in one detector language (`zho` and `yue` in Chinese, `nor`
  and `nob` in Bokmal) become one `Reading::Inseparable`; a detection of that
  language is `Detected::OneOf` those codes, never a guess at one.
- The primary's reading is decided while the plan is built
  (`PrimaryReading::{Judged, Inseparable, Unsupported}`), so check 1 needs no
  lookup that could miss.
- `interpret` is the one place the Cantonese rule applies: a Han run in a file
  declaring `yue` beside another Sinitic code is `yue` when
  `CantoneseEvidence::find` finds a Cantonese-only character. The rule is
  one-sided (absence proves nothing), which is why check 1 abstains outright
  for a file whose primary is inseparable: votes could only ever go to `yue`.

## The checks and their thresholds

The thresholds are named constants in `policy.rs`, each with the measurement
behind it. They lean toward abstaining: a false alarm costs a review, a miss
is caught by a later run.

| Constant | Value | Role |
| --- | --- | --- |
| `MIN_RUN_LETTERS` | 12 | Letters (Han, kana, Hangul count three) before a run is judged |
| `VOTE_CONFIDENCE` | 0.75 | A default run's best language counts as a vote |
| `MIN_JUDGED_DEFAULT_RUNS` | 8 | Votes before check 1 says anything |
| `MISMATCH_SHARE` | 0.75 | Share of the votes a language needs to hold the default runs: the primary (`Consistent`), another (`Mismatch`), or neither (`Mixed`) |
| `TAG_MISMATCH_CONFIDENCE` | 0.9 | A marked run is called mismatched |
| `MIN_OPEN_LETTERS` | 120 | Default text the open detector needs |
| `OPEN_TEXT_CAP` | 2,000 characters | Default text the open detector reads at most |
| `UNDECLARED_CONFIDENCE` | 0.8 | Combined family score for an undeclared language |

Check 2 sums the open detector's scores over a `Kinship` family (Bosnian
and Croatian, which `srp` is read as; Danish and Bokmal), because lingua
splits a Croatian paragraph almost evenly between Croatian and Bosnian. It
joins only default runs that meet `MIN_RUN_LETTERS` on their own
(`RunText::join` adds their letter counts rather than recounting): joined
one-word utterances and babble are text in no language, which the open
detector confidently called Sotho, Swahili or Tagalog. The joined text is
then admitted like any other, script rule included. It abstains when any
declared language is unsupported: the open detector would name the
unsupported language's nearest neighbour as "undeclared".

## Check 4, on request: per-precode readings

`vet_precodes` (the CLI's `--format precodes`) reads every `[- code]`
precoded utterance. `PrecodedUtterances::of` collects them with the same
walk that builds the runs (`runs::walk`, one walk per mode, each collecting
only what its mode reads): the utterance's `MainTierLine`, the precode's
code, its role as `Option<DeclaredRole>` (the model's
`DeclaredLanguagesRef::member` decides it; `Primary` is W780, `None` an
undeclared code), and the governed words, those whose run label has
`Precode` provenance. `SourceChat::utterances_at_lines` yields each utterance
with its line in one traversal, using the same source indexing as vetted
repairs. An utterance the parse left without a position refuses the audit
as a parser defect (`RunsRefusal::Unlocated`). The labelled-word buffer is
reused across utterances, and order comparison moves selected bare-`@s`
words into its result. `readings::read` then gives each precode a `LabelReading`:

```mermaid
flowchart TD
    U["precoded utterance"] --> A{"label admitted, 12+ letters?"}
    A -->|no| NJ["NotJudged(reason)"]
    A -->|yes| O{"open detector: undeclared family at 0.8?"}
    O -->|yes| UD["Undeclared"]
    O -->|no| N{"declaration gives the detector two or more languages?"}
    N -->|no| OP["open detector's leading family"]
    N -->|yes| F["file detector among declared"]
    OP --> I["FilePlan::interpret: one code, OneOf, Cantonese rule"]
    F --> I
    I --> D{"OneOf holding the named code?"}
    D -->|yes| UN["NotJudged(Undecidable)"]
    D -->|no| R{"0.9 and the named code?"}
    R -->|named| NM["Named"]
    R -->|another| OD["OtherDeclared"]
    R -->|below 0.9| NC["NotConfident(leaning)"]
```

The open detector goes first because the file's detector chooses only among
declared languages and would confirm Portuguese as Spanish. When the declaration gives the
detector only one language (one code, or several it cannot separate, such
as `zho, yue`), that detector has nothing to choose between and would
confirm any text at full confidence, so the open detector's leading family
decides (`readings::FileReader`, chosen once per file). Either way the detection goes through
`FilePlan::interpret`, the same mapping checks 1 to 3 use, so Han text in a
`zho, yue` file is `Undecidable` for a `[- zho]` precode unless the
Cantonese rule reads it as `yue`; it never confirms the precode merely
because Chinese was detected.
`READING_CONFIDENCE` is 0.9, the same as `TAG_MISMATCH_CONFIDENCE`: a
confirmation licenses a deletion, as strong a claim as calling a mark wrong.
The family sum of check 2 is shared (`policy::leading_family`).

Each `PrecodeVerdict` (private fields, made only by `PrecodeVerdict::of`)
flattens in a `talkbank_transform::redundant_precode::VettedPrecode` (line,
code, `PrecodeEvidence`), and `PrecodeVetting` is
`talkbank_transform::language_vetting::FileVetting<PrecodeVerdict>`: the
`SourceDigest` of the bytes read and the `items`. Every line
`chatter-languages` writes is one `EvidenceRecord`, the enum the transform
reads back as `ReadRecord`, so the writer and the reader share one record
type and neither parses the other's JSON by hand. The transform keys the
items by line once, at read (`ItemsByLine`: two different items for one
utterance refuse the evidence), looks each file up by the digest of its
current bytes, never by path, and removes a redundant precode only when the
item at its line names the same code and is `Confirmed`. A file edited after
it was vetted has no vetting and is refused. The detector stays out of
`chatter` this way.

## On request: unmarked-utterance readings, and reading decisions

`vet_unmarked` (the CLI's `--format unmarked`) reads every utterance with no
precode, the same way and with the same `FileReader`, against the primary
language it claims by default. `TranscriptRuns::of` records them in the same
walk (`UnmarkedUtterance`: the main tier's line and the words with `Default`
provenance, so words under their own `@s` or a span are not read). The
reading gives an `UnmarkedEvidence`: `InForce` (confidently the primary),
`Declared(code)` (confidently another declared language), `Other`, or
`Unjudged`.

That evidence **proposes and never decides**. Which language an utterance is
in is a semantic judgement a person makes by reading it with its neighbours,
its speaker and the transcript's conventions; a detector cannot tell a bare
`no` in Italian from one in German, or a German frame with an Italian noun
from an Italian sentence. So the repair reads a different record: a
`read_decisions` file, one `FileVetting<ReadDecision>` per transcript, bound
to the same `SourceDigest`, with one `ReadDecision` per utterance a person
read:
its line, a `Reading` (`Tag(code)`, `Keep` or `Unclear`), a `Reason` that
cannot be blank, and the detector's evidence carried beside it for the
audit trail only.

```mermaid
flowchart LR
    V["chatter-languages --format unmarked"] -->|candidates| P["a person reads each in context"]
    P -->|"line, decision, reason"| D["read_decisions file (digest-bound)"]
    D --> T["chatter experimental transform tag-languages --decisions"]
    T --> L{"Reading::Tag and a Secondary/Further role?"}
    L -->|yes| W["TagLicence, consumed by write_switch_language"]
    L -->|no| K["left, listed with the reason"]
```

Its word-level sibling, `talkbank_transform::word_tagging`, reads
`word_decisions` items (line, spelling, occurrence, language, reason),
grouped by line into one engine item. The scope takes the utterance's
declared language (or leaves the line when its precode names an undeclared
code); the judge walks the utterance once, finds each decided word by its
spelling and occurrence (one `WordOccurrences` count, which the writer's
walk shares, so the two cannot number a word differently), and resolves
only a decided word outside any span whose suffix slot can take a marker.
It admits all of a line's words or leaves the line. The marker is the `WordLanguageMark`
`DeclaredLanguagesRef::word_mark_for` makes from the utterance language's
role proof (none, bare `@s`, or `@s:code`, the last also for an undeclared
code, which a word-level marker may name), and `LanguageSlot::write_language`
is the one writer that takes it. The slot is the proof
`Word::language_slot_mut` returns when the word can take a marker (not a
phonetic form, no form marker in its one suffix slot), so the write itself
cannot fail. `@Languages` is never touched.

`talkbank_transform::language_vetting` holds what both repairs share: the
`SourceDigest`, the `MainTierLine` key, the `EvidenceRecord` that tells the
record kinds apart by their `type`, and `Vettings<T: VettedItem>`, so a
repair names in its type which kind it reads (`Vettings<VettedPrecode>`,
`Vettings<ReadDecision>`) and can never be handed the other kind.
`SourceBoundEdit::bind` consumes the fresh draft and attaches the items
judged on its source bytes. General editing consumes the same fresh state,
so it rules out any later binding of evidence for the original model.
`run_vetted_repair` locates and judges utterances in
one walk. Each planned change retains the exclusive borrow of its utterance
and its source line. The plan becomes applicable after every utterance has
a source position. The plan stores targets and licences only for utterances
with proposed edits. A batch with many edits retains those licences until
the file's source walk completes.

```mermaid
flowchart TD
    F["Fresh source-bound draft"] -->|bind| B["Vetted draft owns the model and its items"]
    B --> U["Locate each utterance"]
    U -->|unlocated| X["Refuse the whole draft before editing"]
    U -->|located| I{"item at its line?"}
    I -->|none| E{"VettedRepair::unevidenced"}
    E -->|"Left: scope; if Judged"| L
    E -->|NotLookedAt| N["skip judgement and reporting"]
    I -->|item| S{"VettedRepair::scope"}
    S -->|Outside| O["the item stays unmatched"]
    S -->|Passed| P["item taken, nothing reported"]
    S -->|"Judged"| J{"judge(item)"}
    J -->|Leave| L["left, with the reason"]
    J -->|"Apply(licence)"| A["Keep the licence with its exact mutable target"]
    A --> C["After all locations pass, consume the plan in file order"]
    C --> W["Editing draft and repair outcome"]
```

A repair supplies only `unevidenced`, `scope`, `judge` and `apply`. The
engine looks up the item once: an utterance without one goes to the
repair's `unevidenced` policy (a precode not vetted, an utterance not read,
or, for word tagging, not looked at at all), so `judge` always has an
item. In
`language_tagging`, a `TagLicence` is made only from a `Reading::Tag` whose
code the model's `DeclaredLanguagesRef::member` proves a switch
(`DeclaredLanguage::Switch`), and the writer
`TierContent::write_switch_language` takes that proof, so no detector
reading, missing decision or code naming the primary can reach it; in
`redundant_precode`, the `RemovalLicence` carries the `InForceLanguage`
proof `write_in_force_language` takes. No writer can disagree with the
decision, so nothing re-checks what it did. Every item no utterance in scope
took is reported as not applied, for both repairs, and the CLI's one driver
(`chatter/src/commands/debug/vetted_repair.rs`) owns the refusals, the
check that the published bytes agree with the changes, and the report.
Tagging an utterance with a bare `@s` word reports that the word now
resolves differently. `Utterance::write_switch_language` compares alternates
and writes the precode using the same admitted `SwitchLanguage`. After a
reversed declaration is repaired, tagging an Italian utterance is exactly
what restores its `Pferd@s` to German.

A bare shortcut has a meaning only between the first two declared codes
(`DeclaredLanguage::shortcut_alternate`): under a third or later code it
means nothing, and validation rejects it (E248). So `judge` picks a
`ShortcutPlan` for every licence. A tag naming the secondary is
`Reinterpret`: each bare `word@s` now resolves to the primary, which is a
change the report counts. A tag naming a further code is `MakeExplicit`:
before the precode is written, `make_shortcuts_explicit` resolves each bare
`word@s` under the utterance's old language, through the same
`GoverningMark::resolve_with_declaration` validation uses, and writes the
code it resolved to as `word@s:code`, so the word keeps its language and
the file stays valid. A bare `<...> [@s]` span under a further code has no
single word to rewrite without restructuring the group, so an utterance
holding one is left with `LeftReason::ShortcutSpanUnderFurther`; the person
marks the span explicitly.

## On request: comparing `@Languages` orders

`--format orders` (`assess_orders`, `orders.rs`) asks which order of
`@Languages` a transcript's words support, by literally changing the header
and nothing else. Only two kinds of computed language move with the order:
every unmarked run is in the order's first code, and every bare-`@s` word is
in "the other of the first two". Precoded words and words with an explicit
`@s:code` are the same under every order, so they cannot tell orders apart
and are not read.

```mermaid
flowchart TD
    S["ErrorFreeSourceChat"] -->|"OrderInputs::of (the one walk)"| I["unmarked runs (group: Default)<br/>+ bare-@s words (ExtractedWord::shortcut)"]
    I -->|"ReadInputs::of: detect once per item"| D["(item, Detection)"]
    O["Orders::of(Declared): transcriber + every (first, second)"] --> J
    D --> J["OrderReading::of(order):<br/>judge(label under the order)"]
    J --> ST["Standing: comparable / not_comparable / leaves_shortcuts_unresolved"]
    J --> PR["OrderProposal::of: reorder, or stands with a StandReason"]
```

- **The orders.** `HeaderOrder` is made only from the file's own
  `Declared` codes: the transcriber's, and for every first and second code
  `HeaderOrder::choosing`, which keeps the codes not chosen in the
  transcriber's relative order. So every order is a permutation of the
  declared codes by construction; `n` codes give `n * (n - 1)` orders.
- **One reading per item.** The policy's run reading is split in two:
  `detect` (the text admitted, then read among the declared languages) does
  not depend on the label, and `judge` (the label admitted, the reading made
  decidable, the bar applied) does. `read_run` is their composition, so the
  three checks are unchanged, and the order comparison reads each run and
  word once and judges it under every order's label. Check 1 itself is
  split the same way: `check_default` is its primary gate, its detector
  gate and `vote` over `read_run`, and `default_language` is the primary
  gate and the same `vote` over runs already detected, which is how the
  comparison asks check 1 about the transcriber's order without reading a
  run twice. Unmarked runs are
  judged at check 1's `VOTE_CONFIDENCE`, bare-`@s` words at check 3's
  `TAG_MISMATCH_CONFIDENCE`; a file whose declaration gives the detector
  fewer than two languages abstains as check 1 does.
- **Resolution is the model's.** A bare-`@s` word is kept with its
  utterance (`ShortcutWord`), and `ShortcutWord::under(order)` asks
  `Utterance::baseline_language` and `ExtractedWord::resolve_language`
  under the order's declaration, so the audit never re-derives what a bare
  `@s` means. `GoverningMark::shortcut` (new in the model) is how a bare
  `@s` is found whatever it resolves to.
- **Comparable orders.** An item the detector read confidently is judged
  under every order unless the order's label blocks it (a code the detector
  has no model for, one of codes it cannot tell apart). An order that
  blocks none is `Standing::Comparable`, and all comparable orders judge
  exactly the same items, so fewer contradicted means more agreed and an
  abstention can never pass for agreement. An order that leaves a bare `@s`
  with no language (E248) is `LeavesShortcutsUnresolved` and never proposed.
- **The proposal.** `OrderProposal::Reorder` when check 1 finds the
  transcriber's order clearly wrong (`DefaultLanguageFinding::clearly_wrong`:
  a mismatch), the comparable orders with the fewest contradicted computed
  languages have strictly fewer than the transcriber's, and `least_move`
  chooses one: the only one, or, when
  several share one first code, the one that is the model's
  `DeclaredLanguage::promote` of that code over the transcriber's order
  (that code first, the former primary second, the rest in relative order).
  Otherwise `Stands` with a `StandReason`: `Fewest` (the transcriber's is
  among the fewest), `NotClearlyWrong` (beaten, but check 1 is not a
  mismatch; it carries a `NotAMismatch`, which only `clearly_wrong` makes,
  so it never holds a mismatch), `Tied` (best orders `least_move` cannot choose
  between, named), `TooFewJudged` (check 1's minimum of eight judged items,
  runs and words together), or `TranscriberNotComparable`.

A tie is common in a file with three or more codes: two orders with the same
first code differ only in what bare `@s` words resolve to, and a single word
is usually too short to judge. Those orders relabel exactly the same
unmarked runs, so the evidence has already chosen the first code, and the
tie is broken by moving nothing else: the promotion. A tie remains, and is
reported with its orders, only when the best orders differ in their first
code (they disagree about every unmarked run) or when the promotion is not
among them (a tie decided by bare `@s` words alone, possible with four or
more codes).

`--format shortcuts` (`read_shortcuts`, `shortcuts.rs`) lists the bare-`@s`
words one by one for the person deciding. It reuses the comparison whole:
`ReadInputs` (one detection per word), `ReadInputs::assess` (the proposal)
and `WordUnderOrder::of`, the one word judgement that the order counts are
also made of, under the transcriber's order and the proposed one. So the
list and the counts cannot disagree: a word `agrees` under an order in the
list exactly when the counts count it as agreeing.

### Applying a decided order: `reorder-languages`

The assessment proposes; a person decides and records an `order_decision`
(`talkbank_transform::language_order::OrderDecision`: digest, order,
non-blank reason), and `chatter experimental transform reorder-languages`
applies it. It is the literal edit the comparison assessed: the header line
and nothing else, so unlike `primary-language` it removes no precode.

```mermaid
flowchart LR
    O["--format orders / shortcuts"] -->|"a person decides"| D["order_decision line"]
    D -->|"OrderDecisions::read: by digest, conflicts refused"| K["OrderDecisions"]
    K --> B["SourceBoundEdit::bind_order"]
    S["Fresh draft"] --> B
    B --> E["Decided draft"]
    E -->|"reorder_languages"| P["Permutation::of the declared codes"]
    P -->|"replace_language_declaration"| H["@Languages line rewritten"]
```

- **Bound to bytes.** `OrderDecisions::read` shares the one evidence reader
  (`language_vetting::read_by_digest`) with the per-utterance vettings, so
  the same digest, conflict and no-records rules hold. `bind_order` consumes
  a fresh draft to make a `Decided` draft. The decision travels with the
  original bytes and their model into `reorder_languages`.
- **A permutation, proved once.** `Permutation::of` compares the decided
  codes with the declared ones as multisets (`LanguageCode` has no order,
  so by counts) and is the only source of the declaration written. A code
  added, dropped or repeated is a relabel, not a reorder, and is refused.
- **Effects counted by the model's resolver.** `Utterance::compare_language_declarations`
  carries both baselines and the shortcut impact from one utterance. The proposed
  baseline already records whether a precode repeats the primary language (W780).
  The comparison shares the shortcut resolver with validation. Only a changed
  alternate needs a scoped word walk. A word's own explicit marker takes precedence
  over a surrounding shortcut span, as it does in language analysis.
- **One driver for whole-file repairs.** `reorder-languages` and
  `primary-language` run on `chatter/src/commands/debug/whole_file.rs`
  (`WholeFileRun`): opening, committing, the shared refusals, the REFUSED
  report and the exit code; each command supplies only its edit and its
  report lines.
- **Refused, not repaired.** A word whose bare `@s` resolved before and
  resolves to nothing after (`ShortcutImpact::Lost`: its
  utterance's language is now third or later, E248) would lose its
  language, which only a person writing `@s:code` can settle, so that order
  is refused. A redundant precode still names its utterance's language and is
  left for `drop-redundant-precodes`.

```mermaid
flowchart LR
    U["Same utterance under both declarations"] --> B["Resolve baselines and their alternates"]
    B -->|"Same alternate"| S["Keep shortcut readings"]
    B -->|"Different alternate"| G["Walk governing word markers once"]
    G --> W["Carry a nonzero changed or lost count when shortcuts govern words"]
    S --> R["Report baseline, precode and shortcut effects"]
    W --> R
    W -->|"Language lost during reorder"| F["Refuse before editing"]
```

## Findings are typed, abstentions included

`LanguageAudit` holds one finding per check, each an enum whose abstention
variant carries a `FileAbstention` reason, and a `RunTally` that counts every
run's outcome; its per-reason counts are one `Unjudged`, which the order
comparison counts with too, filled only by an exhaustive match on
`RunAbstention`. `LanguageAudit::verdicts()` derives the flags by exhaustive
match, so a new finding variant must say whether it flags a file. The CLI
serializes the same values to JSON and renders them to text; it adds only the
per-file outcome (`audited`, `unreadable`, `parse_errors`, `parser_fault`,
`no_declaration`) and the run totals.

## Known follow-ups

- Files are audited one after another. A corpus-scale run would benefit from
  the shared worker pool (`worker_pool::fan_out`), with output reordered to
  file order.
- The thresholds were set from lingua's behaviour on short phrases, before
  any reviewed corpus run; tune them against reviewed results.
