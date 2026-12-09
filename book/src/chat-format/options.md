# CA notation and the legacy file option

**Status:** Reference
**Last modified:** {{git-dates:page}}

Overlap brackets, intonation arrows, pauses, lengthening and other supported
Conversation Analysis symbols belong to the CHAT grammar. Chatter reads
them in any transcript. The legacy `@Options: CA` header selects two
specific file rules.

Do not add this header by copying a convention from an older edition or by
looking for CA symbols. The direction for maintained data is to remove the
option where its actual exceptions are unnecessary, preserving the notation
and source meaning. Supporting legacy files does not require perpetuating the
option in newly generated transcripts.

## What Chatter does with CA notation

Each supported symbol has a spelling and a role. [Symbol catalog](symbols.md)
For example, in `*CHI:\twell→ .` the arrow is a separator and the
period terminates the utterance. With `@Options: CA` the period can be
omitted, unless postcodes follow (`well→ [+ bch]` still needs its
terminator). The arrow's role stays the same. [Terminator resolution](../architecture/parser-and-grammar/ca-terminator-resolution.md)

Word adjacency determines where an overlap point is stored. A later
file-level pass pairs points across speakers and resolves region ends.
Numbered openings can pair at any distance until another source turn
uses the same number. Unnumbered openings have a 30-utterance search limit.
It reports an unresolved indexed opening as E347, an unresolved unindexed
opening as W347, and an end without an open region as E348. An onset may
have no end. Column padding is layout, so the
canonical writer trims it. [Overlap binding](../architecture/overlap-binding.md) ·
[Overlap pairing](../architecture/overlap-pairing.md) ·
[Whitespace](whitespace.md)

Prosodic delimiters pair with the same symbol across an utterance.
The content walk holds at most one open location per symbol. A second
occurrence closes and removes that opening. At the end of the utterance
only unmatched openings reach E230, in source order. Underline scopes
have their own begin and end diagnostics, E356 and E357. These checks
apply with or without the option.

## What the legacy option changes

Write `@Options` immediately after `@Participants`, before the `@ID`
block. E551 reports an out-of-order option header.

| Effect | Current behavior | Consequence when removing CA |
| --- | --- | --- |
| Utterance terminators | Chatter waives E305 for a missing terminator. | Check whether each utterance has an ordinary CHAT terminator. |
| Standalone parentheticals | Both backends interpret standalone `(word)` as a CA omission in file context. | Check the intended meaning. The ordinary CHAT spelling for a word omission is `0word`. |

```mermaid
flowchart TD
    Source[CHAT document] --> Grammar[Symbols and word adjacency]
    Grammar --> Content[Typed utterance content]
    Source --> Options[File options]
    Options --> Omission[Standalone parenthetical interpretation]
    Content --> Omission
    Omission --> Scope[Utterance delimiters and file overlap checks]
    Options --> E305[Missing terminator policy]
    E305 --> Validation[File validation]
    Scope --> Validation
```

Unsupported option tokens such as `CA-Unicode` are recorded for E534
and select neither behavior. Timing checks including E362, E701 and E704
continue to apply. [Bullet validation](../architecture/bullet-validation.md)

The model names the terminator waiver and parenthetical meaning
separately in `CaOptionEffect`. The parsers select parenthetical
meaning from the parsed options. Validation retains file context for
the terminator rule. [Parser backends](../architecture/parser-backends.md)

## Processing conventions are a separate layer

Chatter parses, represents, validates and serializes the header. Downstream
applications have also attached processing policies to it. Those are
application decisions, not consequences of CA notation or Chatter validity.

Batchalign3's (BA3's) source-level policy distinguishes two flags:

- `NoAlign` opts a valid file out of the `align` command.
- `CA` defaults `morphotag` to validated pass-through under `--ca-policy honor`;
  `--ca-policy analyze` requests analysis while retaining the header. CA also
  currently suppresses `%wor` generation during `align`. CA alone does not
  skip the current forced-alignment implementation.

CA additionally selects `WordTimingPlan::Preserve` during BA3 alignment input
admission, rather than the ordinary `PreferRetained` plan. This prevents that
admission step from discarding retained word tiers; it does not promise
byte-identical output after alignment. `NoAlign` instead takes the admitted
unchanged-source path. Neither policy bypasses validation of retained data.
Input admission, whether a command runs, and which timing reaches disk are
separate decisions.

These inherited decisions must not be described as empirical evidence that
CA-marked transcripts cannot be aligned or analyzed. Difficulties with an older
algorithm do not establish a permanent restriction on later algorithms. Assess
current implementations against actual inputs and saved outputs.

In particular, a parser accepting a file, an aligner producing intervals in
memory, and a written CHAT file retaining those intervals are three separate
claims. A header-based output suppression must not make an in-memory coverage
count look like durable word-timing coverage. Processing options and their
actual effective output must be explicit and checked at the serialization
boundary.

See BA3's [Options reference](https://github.com/FranklinChen/talkbank-tools/blob/main/book/src/batchalign/reference/chat-options.md)
for its application-level policies and check the version used by the actual
job. Source inspection does not establish the identity or behavior of an
installed server, qualify a provider, or show that a runtime migration has
occurred. The implementation still supports the legacy behavior described here.

## Removing an unnecessary CA declaration

A source-preserving migration should:

1. Locate missing terminators and standalone parentheticals before removing
   the option. Preserve intended meaning.
2. Remove the option from a new version and validate with the normal parser and
   full applicable checks, including serialization roundtrip.
3. Compare source content and interpretations. Roundtrip proves stability of
   the new interpretation, not equivalence to the old one.
4. Reassess any downstream command policy and inspect the written artifact.
   Validity does not establish acoustic accuracy or authorize replacing data.

Retain source and transformation provenance. Do not erase CA notation, invent
terminators or rewrite omissions merely to make a checker pass. Conversely,
when a file does not need the exception, do not retain CA simply because an
older derivative carried it.
