# Speaker identity (`chatter experimental speakers`)

**Status:** Current
**Last modified:** {{git-dates:page}}

This experimental command applies speaker mappings to CHAT. Renames change
speaker codes and participant/ID metadata; drops remove that speaker's turns
and corresponding metadata. It does not analyze voices, correct transcription,
prove recording identity or certify the output for publication.

This guide covers deterministic judgment. The separate holistic judgment engine
can call an external LLM and writes review-gated pending suggestions rather than
relabeled CHAT; see the [CLI reference](cli-reference.md). Do not treat local
deterministic checks as provider qualification.

Speaker assignments also apply to `@Birth of`, `@Birthplace of`, and `@L1 of`:
renaming changes the speaker reference while preserving the date, place, or
language; dropping a speaker removes those headers. Unmapped speakers and their
headers remain unchanged. Free-text comments are not searched for speaker codes.
Recognized unparsed ID headers refuse rewriting because their identity fields
are unavailable.

## Identification modes

For deterministic judgment, choose exactly one mapping source.

### 1. Reference mode

Supply a reference containing the known anchor speaker. Lexical similarity
selects a donor speaker for dropping; all other donor speakers are renamed to
the single supplied `CODE:ROLE`. Dropping is intended for later assembly with
the retained reference, not for producing a complete standalone transcript.

```bash
chatter experimental speakers match donor.cha \
  --reference reference.cha --anchor CHI --inserted-role INV:Investigator \
  --write-match-report match-report.json \
  --write-override overrides.toml --write-pending pending.toml \
  -o relabeled.cha
```

These are placeholder paths: establish source correspondence and speaker evidence
before using this operation on real inputs. Reference mode's single inserted
identity is not a safe way to distinguish several non-anchor speakers.

The default confidence threshold is two. It is hand-set: no session with
independently known speakers has measured how often an automatic decision at
that margin is wrong. No lexical information refuses;
positive winner/zero runner-up is unbounded. Low confidence exits four without
relabeled CHAT, and writes a pending entry when requested.
Inspect the support counts and evidence rather than lowering a threshold just
to obtain output.

### 2. Explicit-mapping mode

```bash
chatter experimental speakers map donor.cha \
  --mapping "PAR0=INV:Investigator,PAR1=drop" -o relabeled.cha
```

Assignments are comma-separated `OLD=CODE:ROLE` or `OLD=drop`.
Malformed/duplicate source assignments refuse.
Before rendering, every rename must have a valid speaker token and a canonical
participant role. A supplied participant name must be nonblank and contain no
comma or line break. These checks also apply to saved overrides and library
mappings; invalid replacements refuse with exit two before CHAT output.
Speakers absent from the map currently pass through unchanged; unused mapping
keys do not prove that those speakers existed in the input. Review the whole
mapping yourself. Retained participants must have distinct final codes: a rename
onto an unchanged participant or two renames onto the same target refuse before
CHAT output. Swapping two codes or reusing a dropped participant's code is legal.
This is a relabeling operation, not a participant merge. Complete source coverage
and general input validity remain separate requirements.

`--write-override` is rejected in explicit mode. Use
[adjudication](merge-workflow.md) to persist operator decisions; an explicit
mapping invocation does not automatically preserve scores from an earlier run.

### 3. Override-file mode

```bash
chatter experimental speakers replay donor.cha --override-file overrides.toml \
  --session-id session-demo -o relabeled.cha
```

The session ID is required explicitly. The requested entry must
exist and its renames must have role records. Replay applies the saved mapping
without rerunning lexical identification or updating the original record's
mode, operator or timestamp. A session key is not proof of recording identity.

## Outputs and failures

Without `-o`, relabeled CHAT goes to stdout. An output path is written with
replacement semantics, not exclusive creation: choose a new destination and
keep source files intact.

Before writing CHAT, the command refuses an output that aliases the donor,
reference or replay file, or an existing configured match-report, override or
pending file. Identity checks include hard links and symlinks; writing consumes
the same opened destination handle that passed admission. An unrelated existing
output still gets replaced. This is not atomic publication or protection against
concurrent replacement of source paths; a later I/O failure can leave partial
CHAT output.

Input parse/validation and I/O failures exit one; mapping/precondition refusals
exit two; low reference confidence exits four. Unsupported override versions
also exit two. The input and the relabeled result are validated under the
name of the file written (`-o`, or the input's on stdout), and only a valid
result is written; a refusal prints its diagnostics. Exit zero proves the
output is valid CHAT, not that the speaker assignment is correct.

The transform preserves retained content in the model and updates
`@Participants` and `@ID` for mapped speakers. It is not a general raw-byte
editing API. A supplied specific role can replace the participant name field.
Do not generalize fixture byte-stability checks to all source formatting.

Reference `--write-override` keys entries by input basename, with operator
from `USER` or `unknown`. It writes the decision before writing CHAT output,
so a later output failure can leave the override changed.
The match report can likewise exist before final CHAT destination admission.
An alias refusal preserves that evidence; it does not roll back earlier writes.
`--session-id` selects replay entries; it does not rename reference-mode
output records. Pending writes append requests and do not deduplicate repeated
runs. See [Override File Format](../integrating/merge-overrides.md).

After a low-confidence refusal, review the pending decision and prepare
adjudication input. On successful adjudication, replay the resulting override
into a new CHAT path. Validate and inspect that output separately.
No removed merge CLI or automatic two-pass orchestrator is implied.

## Algorithm (reference mode)

### Token cleaning

Both the reference anchor's bag of words and each input speaker's
bag of words are built by walking the typed CHAT AST. Word leaves supply
their model-owned `cleaned_text`; the matcher does not independently strip
CHAT markup or run a parallel text parser. Each word's token is its lexical key,
the model's one comparison rule for words (Unicode case folding, NFC, no key for
`xxx`, `yyy` or `www`). A token counts only when it is made of letters and
combining marks in any script, with at least one letter and at least two
characters. Digits, apostrophes and other punctuation disqualify a word.
Non-word items do not enter the bag.

Comma, tag-question and vocative separators contribute no tokens. The reference
separator control checks exact support counts and verifies that a stricter
confidence threshold refuses the same evidence without changing it.

For a `ReplacedWord` (`word [: replacement]`), the matcher counts the original
spoken word, not the replacement targets. Thus `goed [: went]` contributes
`goed`, while `child [: children]` contributes `child`. The same cleaning and
eligibility rules apply to these originals as to other words. This policy is
shared by reference and input speakers; it does not alter either transcript or
claim that an ASR system necessarily preserves the spoken form.

The two-character minimum is hand-set and has not been measured. It drops
one-letter English words (`a`, `I`) and, equally, one-character words in
every script: in a Mandarin transcript `这`, `一` and `个` contribute nothing
while `动物` and `今天` do. A transcript whose speakers use only one-character
words still yields no lexical information, and the operation refuses with
`low_confidence` / `no_information`; it must not promote the first speaker in
document order into an accepted identity match. Mixed-language speech is
scored on every eligible token, so inspect the reported token counts rather
than treating a high score as multilingual evidence.

### Multiset Jaccard

For two bags-of-words `A` and `B` (counted multisets):

```text
J(A, B) = sum_w min(A[w], B[w])  /  sum_w max(A[w], B[w])
```

Range `[0, 1]`. The multiset (rather than set) form rewards
speakers who say similar things to the anchor in similar volume,
not just speakers whose vocabulary happens to intersect.

### Decision

Scores are ranked with document order retained for ties. The reference must
contain anchor utterances, and the donor must contain at least two distinct
utterance speakers. The leading score supplies the drop candidate; the
runner-up supplies the margin comparison. A zero/zero comparison is
`NoInformation`, not an accepted tie.

The checked threshold admits finite values at least one. A finite ratio must
meet that threshold; an unbounded positive match does. Neither a high ratio nor
a large shared token count independently proves speaker identity.

### Match-evidence report

`--write-match-report` preserves the observations behind the scalar score and
the typed reason when matching could not begin.
This matters because a ratio alone cannot distinguish a winner supported by
one shared token from one supported by hundreds. The JSON schema records, for
each donor speaker, `reference_tokens`, `donor_tokens`, `shared_tokens`,
`union_tokens`, and the derived `score`. Its margin is one of
`no_information`, `finite`, or `unbounded`; no-information and a zero-scoring
runner-up are not represented by floating-point sentinels.

The outer outcome is `accepted`, `low_confidence`,
`reference_missing_anchor`, `donor_too_few_speakers`, or `input_rejected`.
Matched outcomes contain the lexical report; other outcomes cannot pretend to
contain one. Input rejection records donor versus reference, the typed
pipeline-failure category, and TalkBank diagnostic codes when available.

Within `input_rejected`, `failure_kind: "incomplete_validation"` means missing
or recovered parser provenance prevented complete validation. This differs from
`"validation"` (the model failed validation) and `"internal_failure"` (the tool
failed). Imported JSON may have unchanged model content but lack parser
provenance, so an incomplete result can have an empty `diagnostic_codes` array.
It still cannot supply a `match_report`. Consumers must handle this distinct
category rather than treating every input rejection as invalid CHAT. The outer
outcome and schema version remain unchanged.

The option is intended for audit and calibration tooling. It does not change
which speaker wins or the confidence threshold. Chatter stages the complete
JSON beside its destination and persists it without clobbering, so a later run
cannot silently replace the evidence used for an earlier decision and a failed
write cannot leave a partial final report. The no-clobber persist is not
guaranteed to be atomic on every platform; an interrupted persist can leave
the staging link behind, but it never replaces an existing report.

If `margin < --confidence-threshold` (default 2.0), the command
exits with code 4 and prints per-speaker scores to stderr. The
operator must inspect, adjudicate, and re-run with
`--mapping` or `--override-file`.

## Override file format

Use [Merge Override File Format](../integrating/merge-overrides.md) for the
version-three TOML representation, per-speaker roles, optional evidence and
replacement/recovery limits. The override wire margin is numeric; it is not
the tagged margin in the JSON match report.

## Implementation and evidence

The library owns lexical evidence and mappings in
`crates/talkbank-transform/src/speaker_id/`; CLI mode dispatch and persistence
live in `crates/chatter/src/commands/speaker_id/`.

The source walk builds private `TokenBag` values whose token multiplicities and
completed totals advance together. Each comparison iterates the smaller
vocabulary and looks up only potential intersections. The score derives its
union count from the carried totals and intersection, eliminating a temporary
union set and repeated total-count traversals.

`RankedDonors` retains actual winner and runner-up payloads before constructing
`DonorMatchReport`. Consuming `assess` compares its margin with one threshold
and issues `ConfidenceMatch<AcceptedConfidence>` or
`ConfidenceMatch<RefusedConfidence>`. Both states share read-only evidence
methods. Their private constructors bind the actual comparison to its report
and threshold. Automatic override and accepted-record builders require the
accepted state. Low-confidence recording and pending publication require the
refused state. Consuming `reassess` applies another threshold to the retained
evidence, preserving the completed tokenization and ranking.

```mermaid
flowchart TD
    Source[Parsed reference and donor speech] --> Bags[TokenBag retains multiplicities and completed totals]
    Bags --> Rank[RankedDonors owns winner and runner-up evidence]
    Rank --> Report[DonorMatchReport retains completed ranking]
    Report --> Policy{Consume confidence assessment}
    Policy --> Accepted[ConfidenceMatch with AcceptedConfidence]
    Policy --> Refused[ConfidenceMatch with RefusedConfidence]
    Accepted --> Automatic[Accepted report and automatic override]
    Refused --> Review[Low-confidence report and pending review]
    Accepted --> Reassess[Consume reassessment with another threshold]
    Refused --> Reassess
    Reassess --> Policy
```

[Merge Test Plan](../../architecture/merge-test-plan.md) identifies actual
integration and canonical-reference owners. Finite fixtures check lexical,
mapping and wire contracts, not universal speaker identity or multilingual
accuracy. No calibration-success census is claimed here.
