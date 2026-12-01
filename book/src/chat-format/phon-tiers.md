# Phon Tiers (%modsyl, %phosyl, %phoaln, %phoint)

**Status:** Reference
**Last updated:** {{git-dates:page}}

The Phon dependent tiers carry syllabification, model-to-actual phone alignment,
and per-phone timing. Chatter implements their checks independently against the
[Phon CHAT tier specification 1.0 draft at c9fc8966](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md).
The specification is the shared reference for comparing validators; neither
validator's output alone establishes that the other is wrong. The pinned
revision is labelled "1.0 (draft)" and has no release tag: it is the
[v1.0-rc.3 release](https://github.com/speechmetrics/phon-chat-tiers/releases/tag/v1.0-rc.3)
plus rule 2.8, merged in
[pull request 18](https://github.com/speechmetrics/phon-chat-tiers/pull/18)
on 2026-11-12. The specification link above fixes the exact source revision
implemented here, and this chapter does not certify a particular exporter. Its
[definitions](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md#definitions),
[rule index](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md#appendix-c-rule-index)
and [IPA inventory](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md#appendix-d-ipa-characters)
are the authority for those rules. A newer project page or release does not
silently change the version Chatter implements.

Only `%modsyl`, `%phosyl`, `%phoaln` and `%phoint` select structured Phon
interpretation. Writers emit those same names. The former `%xmodsyl`,
`%xphosyl`, `%xphoaln` and `%xphoint` forms are ordinary custom tiers: their
labels and content are preserved without Phon parsing, validation or alignment.
[Former x-prefixed names](#former-x-prefixed-names) says what happens to a
file that still uses them and how to migrate it.

Chatter exercises every numbered rule with authored fixtures. The chapter
describes its [known differences from the specification](#known-differences-from-the-specification).

CLAN's dependent-tier definitions declare `%phoint` since
[`clan-info` commit `f062b58`](https://github.com/TalkBank/clan-info/commit/f062b58b39d03b8974aa9876e2fc2a37b5d04e7b),
which added it to `lib/depfile.cut`. CHECK acceptance depends on the
definitions actually loaded; an older bundled `depfile.cut` may still reject
it. Declaring the tier name does not validate its internal phone-interval
grammar.

## Try the validator

From a Chatter source checkout, these reference transcripts exercise syllabification,
phone alignment and timing through the ordinary validator. Use the Chatter
executable built from the same checkout:

```sh
chatter validate \
  corpus/reference/tiers/phon-syllabification.cha
chatter validate \
  corpus/reference/tiers/phon-intervals.cha --parser re2c
```

Each command should finish successfully and report one valid file. Replace the
path with your transcript to check your own data. Phon checks run by default.

To inspect the count diagnostic on an intentionally invalid example:

```sh
chatter validate \
  spec/rules/E727/two-slots-one-alignment-word.cha \
  --format json
```

This command should fail validation and include E727 with `Phon rule 2.5`.
Review the D5 source slots and the authored alignment words before editing;
adding or deleting phones merely to equalize raw tier lengths can misalign
later words. Use `--parser re2c` with the same command to inspect that backend.

The [rule to code table](#rule-numbers-and-chatter-codes) below gives the
Chatter code for each numbered rule, and each code has a page in the
[error reference](https://github.com/TalkBank/chatter/blob/main/docs/errors/index.md)
with examples labelled as violations or as legal controls. The
[validation errors guide](../chatter/user-guide/validation-errors.md) covers
general CHAT findings, including the main-line count codes E714, E715, E733
and E734 and the main-line pause position code E775 that a file with Phon
tiers can also receive.

## The four tiers

| Tier | Required source | Carries | Word separator |
|------|-----------------|---------|----------------|
| `%modsyl` | `%mod` | Model syllabification | space |
| `%phosyl` | `%pho` | Actual syllabification | space |
| `%phoaln` | both `%mod` and `%pho` | Model-to-actual phone alignment | space |
| `%phoint` | `%pho` | Timed elements with CHAT bullets | ` / ` |

A word on `%mod` or `%pho` is a space-delimited transcription or pause,
except that a complete phonetic group `‹...›` counts as one word (D1).
The group's comparison text removes its delimiters and inner spaces:
`‹o ʁəvwaʁ›` becomes `oʁəvwaʁ` (D2). A pause inside a phonetic group is invalid
for these dependent tiers; a standalone pause is a source word.

Every companion tier is derived from a source tier, and each one is compared
with a different projection of the source words. The main line is not a
source for any of the four; its own pairing with `%mod` and `%pho` is CHAT's,
checked separately (see [the two alignment layers](#a-pause-on-every-tier-or-on-none)).

```mermaid
flowchart TD
    main["Main line<br/>words"]
    mod["%mod<br/>model words, D1"]
    pho["%pho<br/>actual words, D1"]
    modsyl["%modsyl"]
    phosyl["%phosyl"]
    phoaln["%phoaln"]
    phoint["%phoint"]

    main -. "CHAT pairing, one token per word,<br/>pauses at the same positions<br/>E733, E734, E775" .-> mod
    main -. "CHAT pairing, one token per word,<br/>pauses at the same positions<br/>E714, E715, E775" .-> pho
    mod -- "D2 comparison text<br/>rules 1.3, 1.4" --> modsyl
    pho -- "D2 comparison text<br/>rules 1.3, 1.4" --> phosyl
    mod -- "D3 alignment text in D5 slots<br/>rules 2.3, 2.5" --> phoaln
    pho -- "D3 alignment text in D5 slots<br/>rules 2.4, 2.5" --> phoaln
    pho -- "D4 timed elements<br/>rules 3.2, 3.6" --> phoint
    main -. "record bullet, D6<br/>rule 3.5" .-> phoint
```

Solid arrows are the specification's derivations; dotted arrows are checks
that involve the main line. D2 keeps a word's characters and drops only group
delimiters and the spaces inside a group. D3 also drops every mark, leaving
the sounds. D4 lists a word's timed elements. D5 pairs the two source word
lists into slots.

## Source words and phones (D8)

D8 and Appendix D define the accepted source characters and how base glyphs,
diacritics, length marks and ligatures form phones. These checks apply to
every `%mod` and `%pho` word, whether or not the utterance has a companion
tier. Each word that D8 refuses gets one E773 on its source tier, however
many companions use it. The tier's other words are still checked. Both parser
backends read every whitespace-delimited token of `%mod` and `%pho` as one
word, so no word, however malformed, refuses the whole tier at parse time.

D8 reads a word left to right and gives each character its place by its
Appendix D role. The specification's own example `ⁿdʰa̤ː²¹⁴` has two phones
and one tone unit:

```mermaid
flowchart LR
    subgraph first["Phone 1"]
        direction TB
        c1["ⁿ<br/>prefix diacritic<br/>step 5: prefix of the<br/>next base glyph"]
        c2["d<br/>base glyph<br/>step 1: begins a phone"]
        c3["ʰ<br/>suffix diacritic<br/>step 4: joins the phone<br/>before it"]
        c1 --> c2 --> c3
    end
    subgraph second["Phone 2"]
        direction TB
        c4["a<br/>base glyph<br/>step 1: begins a phone"]
        c5["U+0324<br/>combining diacritic<br/>step 2: joins the phone<br/>before it"]
        c6["ː<br/>length mark<br/>step 3: joins the phone<br/>before it"]
        c4 --> c5 --> c6
    end
    subgraph tone["Tone unit"]
        direction TB
        c7["²¹⁴<br/>tone numbers<br/>step 7: one unit,<br/>ends the phone"]
    end
    first --> second --> tone
```

The phones are what D3 and D4 are built from: this word's alignment text is
`ⁿdʰa̤ː` (two `%phoaln` columns) and it has two timed elements on `%phoint`,
while the tone unit appears only on the syllabification tiers, coded `U`. A
word needs at least one base glyph, so a mark or a tone number is not a word
on its own. Inside a phonetic group each part between spaces is read
separately, and the group needs a base glyph somewhere: a part holding only
marks, such as the major intonation-group mark standing alone in
`‹ka ‖ ta›`, is accepted.

## Syllabification: %modsyl and %phosyl

Each word is a complete pause token or a sequence of coded lexical units and
bare marks. A coded unit is `phone:CODE`, with no internal whitespace. IPA
length uses `ː`, never the ASCII colon that introduces a code.

The marks `^`, `ˈ`, `ˌ`, `.`, `+`, `|` and `‖` stand bare and take no code.
Stress is therefore separate from the following coded phone. Superscript tone
numbers and the linking ties `‿` and `⁀` are coded units, with code `U`.

| Code | Constituent |
|------|-------------|
| `O` | Onset |
| `N` | Nucleus |
| `C` | Coda |
| `L` | Left appendix |
| `R` | Right appendix |
| `E` | Onset of an empty-headed syllable |
| `A` | Ambisyllabic |
| `D` | Diphthong nucleus member |
| `U` | Unknown; also the code for tone numbers, linking ties and `*` |

Other Phon internal mnemonics such as `B`, `S`, `W` and `T` are not constituent
codes on these tiers. A grammatical but unknown code remains explicit so that
E736 can report it without losing the text needed for reconstruction.

```chat
*CHI:	I want three .
%mod:	aɪ wɑnt θɹi
%modsyl:	a:Dɪ:D w:Oɑ:Nn:Ct:C θ:Oɹ:Oi:N
%pho:	aɪ wɑn fwi
%phosyl:	a:Dɪ:D w:Oɑ:Nn:C f:Ow:Oi:N
```

Removing each `:CODE` while preserving bare marks must reproduce the source
word's D2 comparison text exactly. Each syllabification tier has the same word
count as its own source tier, including standalone pauses.

A pause has one definition, on the source tiers and on every companion
tier: `(.)`, `(..)`, `(...)`, an unsigned integer such as `(2)`, a decimal
such as `(2.)` or `(2.5)`, and minutes:seconds with a dot, such as `(1:3.)`
or `(1:3.5)`. Recognition and comparison preserve the authored spelling
without requiring a machine-sized numeric projection, so a companion pause
must be spelled as its source spells it.

Minutes:seconds with no dot, such as `(1:3)`, is not a pause. On `%mod` or
`%pho` both parser backends read it as a word, which is not a pause token:
D8 refuses it (E773), as the specification's example
`invalid-4-1-timed-pause-without-dot` requires. A companion tier is not accepted
with it either: `(1:3)` is E735 as a syllabification word and E739 as a
`%phoaln` side. The specification's grammar requires the dot after
minutes and seconds, as CHAT does (rule 4.1).
These Phon source-tier rules do not decide whether a pause omitted from the
CHAT main tier is legal.

## Phone alignment: %phoaln

An alignment word consists of comma-separated `model↔actual` pairs. Each side
is one D8 phone, a complete pause token, `*`, or the explicit null symbol `∅`.
An insertion has `∅` on the model side; a deletion has `∅` on the actual side.
An empty side is malformed, and `∅↔∅` is a separate semantic violation.

```chat
*CHI:	the best .
%mod:	ðə bɛst
%pho:	ðə bɛs
%phoaln:	ð↔ð,ə↔ə b↔b,ɛ↔ɛ,s↔s,t↔∅
```

The alignment text (D3) is source comparison text with stress, syllable
boundaries, superscript tone numbers, `^`, `+`, `|`, `‖`, `‿` and `⁀` removed.
A pause retains its complete spelling. Alignment columns carry sounds, so
those marks are prohibited on non-pause sides; Chatter does not strip them
from an invalid authored column to make it appear valid.
The non-null columns must also preserve the source's ordered D8 phones.
Equal concatenated text cannot justify joining two phones or moving a
diacritic from one phone to another.

D5 defines slots by walking **the two source lists** by position: while both
lists have a word, the two words share a slot, and once one source ends, each
remaining word on the other source occupies a slot of its own. The authored
alignment cannot choose which source cursor advances. The same source-owned
slots drive E727's count, reconstruction and editor relationships. A missing
or incorrect alignment word cannot shift the later source bindings.

### A pause on every tier, or on none

A pause is a word on `%mod` and `%pho` (D1) and so takes a slot like any
other word. Rule 2.8 requires the two words of every slot to be both pause
tokens or both not; a missing word is not a pause, so a trailing pause on one
tier alone breaks it too. The two pauses of a slot need not be spelled alike.
A pause on both tiers pairs with itself:

```chat
*CHI:	cat (.) dog .
%mod:	kæt (.) dɔɡ
%pho:	kæt (.) dɔɡ
%phoaln:	k↔k,æ↔æ,t↔t (.)↔(.) d↔d,ɔ↔ɔ,ɡ↔ɡ
```

The specification's example `invalid-2-8-one-sided-pause.cha` has a pause on
`%mod` that neither the main line nor `%pho` has:

```chat
*CHI:	cat dog .
%mod:	kæt (.) dɔɡ
%pho:	kæt dɔɡ
%phoaln:	k↔k,æ↔æ,t↔t (.)↔∅ d↔d,ɔ↔ɔ,ɡ↔ɡ
```

Two different pairings are involved, and the pause breaks each of them.

```mermaid
flowchart TB
    pause["The pause (.) written on %mod only"]
    subgraph chat["Layer 1: CHAT pairing"]
        direction TB
        w1["main line: cat<br/>%mod: kæt"]
        w2["main line: dog<br/>%mod: (.)"]
        w3["main line: no word left<br/>%mod: dɔɡ<br/>E734"]
        w1 --- w2 --- w3
    end
    subgraph phon["Layer 2: Phon D5 slots"]
        direction TB
        s1["slot 1<br/>%mod: kæt<br/>%pho: kæt"]
        s2["slot 2<br/>%mod: (.)<br/>%pho: dɔɡ<br/>E774, rule 2.8"]
        s1 --- s2
    end
    pause -->|"counts as a token:<br/>takes the place of dog"| w2
    pause -->|"a pause opposite a word"| s2
```

- **Layer 2, the specification's.** D5 pairs `%mod` and `%pho` word by word.
  Slot 2 holds the pause on `%mod` and `dɔɡ` on `%pho`, so rule 2.8 is broken
  and Chatter reports E774 at `%mod`, naming the slot: `%phoaln cannot pair
  %mod word 2, pause '(.)': %pho word 2 is not a pause (Phon rule 2.8)`. The
  rule is checked after rules 2.6 and 2.7 and before the grammar (2.1); when
  it fails, no other `%phoaln` rule is reported for the utterance and no
  binding is recorded.
- **Layer 1, CHAT's.** CHAT pairs the main line with `%mod`, and separately
  with `%pho`, one token per alignable word, and a pause is a token. The
  main line has two words and `%mod` has three tokens, so Chatter also
  reports E734. The same pause written on `%pho` alone gives E715 instead.

So the file reports E774 and E734. CHAT requires an inter-word pause on the
main line, `%mod` and `%pho` alike; the specification's author confirmed
this at
[speechmetrics/phon-chat-tiers issue 1](https://github.com/speechmetrics/phon-chat-tiers/issues/1),
and the specification states it in its section on pauses. Moving the pause to
the main line does not help while it stays one-sided: with `cat (.) dog .` on
the main line and the pause on `%mod` only, `%pho` then has one token too few
(E714) and rule 2.8 still fails. Chatter accepts the utterance when the pause
is written on all three tiers, as above.

Until this rule, rc.3's D5 gave a pause on one tier a slot of its own and the
example was labelled valid; Chatter 0.34.0 refused it with E734 alone.

### A pause at the same position

The pause must also stand at the same position on every tier, not only be
present on each. CHAT checks this between the main line and each of `%mod`
and `%pho` (E775); rule 2.8 checks it between `%mod` and `%pho` (E774). A
PhonBank French session wrote the pause first on the main line and second on
both IPA tiers:

```chat
*CHI:	(.) ouh l'est pa(r)tout .
%mod:	u (.) lɛ paʁtu
%pho:	u (.) le patu
```

Each tier has four items, so no count code fires, and `%mod` and `%pho` agree
with each other, so rule 2.8 holds. Only the main line is out of place, and
Chatter reports E775 once for `%mod` and once for `%pho`: `the main tier has
a pause at position 1, but the %mod tier has a pause at position 2`, with
the two tiers shown side by side. The corrected main line is
`ouh (.) l'est pa(r)tout .`.

The main line's positions are read once, and the two facts are judged in
order: first the count, then, only when the counts agree, the pause
positions. When the counts differ every position after the difference is
shifted, so the count code (E714, E715, E733 or E734) is the only diagnostic
for that tier; E775 is never added to it.

## Phone intervals: %phoint

Each `%pho` word supplies one interval group, separated by ` / `. Within a
group, each timed element is followed by a CHAT bullet: byte `0x15`, integer
`start_end` in milliseconds, then byte `0x15`.

D4 timed elements retain source phones and intra-word `^` pauses. Its geminate
rule makes two identical adjacent consonants one timed element; a standalone
pause or `*` also supplies one element. Tone numbers, stress, syllable
boundaries, compound and intonation marks, and linking ties are not timed.
Matching concatenated text is insufficient: the element boundaries must match.

```chat
*CHI:	cat . •0_300•
%pho:	kæt
%phoint:	k •0_100• æ •100_200• t •200_300•
```

The authored interval cases include a standalone pause between spoken
word groups, a geminate in one interval, two phonetic groups that each
supply one interval group, and a timed standalone wildcard.

The display above uses `•` for the actual `0x15` delimiter. Every interval has
`start < end`. Across all groups, each start must be at least the preceding
**end minus 1 ms**. A 1 ms rounding overlap is allowed, a larger overlap is
invalid, and arbitrary gaps are allowed. Contiguity is not required. The
record media bullet has a separate 1 ms endpoint tolerance.

## Validation order and diagnostics

Checks run by default, as ordinary CHAT validity checks. There is no separate
enablement flag and no selector for the family: `--suppress` takes individual
error codes only, so a run that sets one of these checks aside names it.

### Admission order

The position of a paused group is kept if every other source word passes
D8. At the first such group the reader gives up its retained word
collection, and it still checks the rest of the tier. A later D8 refusal
supplies the source-tier finding before any companion reports a group pause.

For each companion tier the specification fixes the order of the first
checks: source presence, then no pause inside a source group, then, for
`%phoaln` alone, the pause positions of rule 2.8, then the tier's own
grammar. When one of them fails, it is the only rule reported for that tier,
and the section's other rules are not evaluated. This is why
fixing an early diagnostic can reveal a later one. Other tiers of the
utterance are checked independently.

```mermaid
flowchart TD
    tier["One companion tier"] --> present{"Required source tier present?"}
    present -->|"No"| e771["E771<br/>rule 1.5, 2.6 or 3.7<br/>stop"]
    present -->|"Yes, parsed or kept as raw text"| groups{"Pause inside a source phonetic group?"}
    groups -->|"Yes"| e772["E772<br/>rule 1.6, 2.7 or 3.8<br/>stop"]
    groups -->|"No, %modsyl, %phosyl or %phoint"| grammar{"Tier text matches its grammar?"}
    groups -->|"No, %phoaln"| positions{"A pause on %mod or %pho<br/>opposite no pause?"}
    positions -->|"Yes"| e774["E774<br/>rule 2.8<br/>stop"]
    positions -->|"No"| grammar
    grammar -->|"No"| e601["E601 naming rule 1.1, 2.1 or 3.1<br/>(E735 or E739 for a word or side<br/>that is read but not well formed,<br/>or for an empty %modsyl, %phosyl or %phoaln;<br/>E316 for an empty %phoint)<br/>stop"]
    grammar -->|"Yes"| usable{"Source words usable?"}
    usable -->|"Source unparsed or damaged"| limited["Rules that need no source:<br/>1.2, 2.2, 3.3, 3.4, 3.5"]
    usable -->|"A source word fails D8"| e773["E773 on the source tier, once per refused word<br/>then the rules that need no source"]
    usable -->|"Yes"| rest["All remaining rules of the section<br/>see the rule table"]
```

A source tier that the parser kept as raw text counts as present, so it never
produces E771, but it cannot supply comparison text. The same holds for a
source word that D8 refuses: the source tier owns that diagnostic (E773, or
the parser's own diagnostic for unparsed text), and the companion's
source-independent rules (an illegal constituent code, a two-null pair,
interval timing) are still checked. Neither a skipped comparison nor passing
Phon checks certifies the whole CHAT file.

A comparison is also skipped when the parser recovered from damage in the
companion tier or in a source tier it names, or when the file's parse
provenance is unknown (it was read from JSON, or assembled in code without
going through the model's checked construction, which vouches for what it
builds). Then the
rules that need the source's words (1.3 and 1.4; 2.3 to 2.5; 3.2 and 3.6)
are not run, and one E600 warning per companion says so. All four companion
tiers report it, under the same condition: the companion and every source
tier it names are parsed.

Several companions can use the same source. Each keeps its own numbered
requirement: a group pause on `%pho` is rule 1.6 for `%phosyl`, rule 2.7 for
`%phoaln` and rule 3.8 for `%phoint`, each reported for its own tier. For
`%phoaln`, both sources must be present (rule 2.6) before either is examined
for a group pause, and neither may hold one before their pause positions are
compared (rule 2.8). A source kept as raw text has no words to compare, so it
passes rule 2.8 as it passes the group-pause rule.

### Where a diagnostic comes from

Three stages can report on a Phon tier, and it helps to know which one
spoke. The parser reports only damage to the line as CHAT text. Whether a
companion's content follows the Phon grammar is decided by validation, so a
malformed companion is one E601 naming its rule, not a parser error followed
by secondary diagnostics. Alignment metadata is where the main line is paired
with `%mod` and `%pho`.

```mermaid
flowchart TD
    text["Transcript text"] --> parser["Parser<br/>either backend"]
    parser -->|"line is not well-formed CHAT"| pdiag["Parse diagnostic such as E316<br/>tier kept as raw text"]
    parser -->|"companion content the Phon grammar refuses"| kept["No parse diagnostic<br/>tier kept as raw text with the refusal"]
    parser -->|"well formed"| parsed["Parsed tier"]
    kept --> validation
    parsed --> validation["Validation<br/>Phon admission and rules"]
    pdiag --> validation
    validation --> vdiag["E771, E772, E774, E601 with rule number,<br/>E773, E725 to E727, E735 to E746<br/>E600 when a companion's comparison is skipped"]
    parsed --> metadata["Alignment metadata"]
    metadata --> mdiag["Main line to %mod and %pho:<br/>E714, E715, E733, E734, then E775<br/>E600 when recovery withholds a main-line pairing"]
    metadata --> status["JSON alignments.modsyl, phosyl, phoaln:<br/>status skipped, source_unavailable,<br/>refused or aligned"]
```

Every Phon diagnostic belongs to validation, the count rules 1.4 and 2.5
(E725, E726, E727) and the skipped warning included: they are reported
whether or not alignment metadata was computed. In JSON output each
of `alignments.modsyl`, `alignments.phosyl` and `alignments.phoaln` is
omitted when the utterance has no such tier and is otherwise an object
tagged by `status`; see
[Phon alignment outcomes](../architecture/alignment.md#phon-alignment-outcomes).

### Rule numbers and Chatter codes

The specification asks a validator to report a broken rule by its number.
Chatter reports a diagnostic code, and the message text of every Phon
diagnostic names the rule, for example `(Phon rule 2.5)`. Several rules
share a code, so read the number in the message. The names are those of the
specification's [rule index](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md#appendix-c-rule-index).

| Rule | Name in the specification | Chatter code |
|------|---------------------------|--------------|
| 1.1 | Syllabification grammar | E601 when the tier text cannot be read as words (for example two spaces between words); E735 when a word is not coded units and bare marks, or the tier has no body at all |
| 1.2 | Legal constituent code | E736 |
| 1.3 | Unit text matches the source word | E737 (`%modsyl`), E738 (`%phosyl`) |
| 1.4 | Word count matches the source tier | E725 (`%modsyl`), E726 (`%phosyl`) |
| 1.5 | Source tier present | E771 |
| 1.6 | No pause inside a phonetic group on the source tier | E772 |
| 2.1 | Alignment grammar | E601 when a pair or side is malformed as text (an empty side, a D3 mark or group delimiter on a side); E739 when a side is read but is not one phone or a pause, or the tier has no body at all |
| 2.2 | No null pair | E739 |
| 2.3 | Left sides rebuild the `%mod` word | E740 |
| 2.4 | Right sides rebuild the `%pho` word | E741 |
| 2.5 | Alignment word count matches the slots | E727 |
| 2.6 | Source tiers present | E771 |
| 2.7 | No pause inside a phonetic group on `%mod` or `%pho` | E772 |
| 2.8 | Pauses at the same positions on `%mod` and `%pho` | E774 |
| 3.1 | Interval grammar | E601 for every tier that has a body (a missing bullet, an empty group, a bullet where a text belongs); E316 only for a `%phoint` tier with no body at all |
| 3.2 | Token text matches the timed element | E745 |
| 3.3 | Start before end | E742 |
| 3.4 | Start before the previous end | E743 |
| 3.5 | Fit inside the record interval | E744 |
| 3.6 | Group count matches `%pho` | E746 |
| 3.7 | `%pho` present | E771 |
| 3.8 | No pause inside a phonetic group on `%pho` | E772 |
| 4.1 with D8, Appendix D | Every source word a companion reads is a pause token or is built from listed characters and forms phones | E773, on the source tier, once per refused word |

A companion tier with no body at all (`%phoint:` and nothing after the tab)
is the one case the grammar rules report on a parsed tier with nothing in
it. It is also E756, the rule for any dependent tier that declares no
content. A parsed tier cannot hold an empty word, group or token: the text
that would produce one is refused as E601 before a tier exists.

Rule 3.5 compares the intervals with the bullet that ends the main line and
with no other bullet on it. E728 is retired: E727 reports the single D5
slot-count obligation where two codes once reported the model side and the
actual side separately.

Two other diagnostics can appear beside these on a file that uses the former
tier names or omits a pause from the main line: W111
([Former x-prefixed names](#former-x-prefixed-names)) and E734 or E715
([A pause on every tier, or on none](#a-pause-on-every-tier-or-on-none)).

## Known differences from the specification

Chatter implements the 1.0 draft at commit `c9fc8966`. Both backends report
each of the 23 numbered rules on an authored witness and cite it by number.

Rule 4.1 (every `%mod` and `%pho` word is a pause token or accepted by D8)
covers an utterance only when it holds a companion tier. Chatter applies D8
to every `%mod` and `%pho` word, with a companion or without one, and reports
each refused word as E773. The message cites `Phon rule 4.1 and D8` in an
utterance with a companion tier and `D8` alone in one without, where the
requirement is Chatter's and not the specification's.

Two points Chatter read stricter than the earlier draft's wording are now the
specification's own rules
([speechmetrics/phon-chat-tiers pull request 19](https://github.com/speechmetrics/phon-chat-tiers/pull/19)):

- A `%phoaln` side is exactly one D8 phone, a complete pause token, `*` or
  `∅` (rule 2.1). `ka↔ka` for the word `ka` is refused with E739.
- A minutes-and-seconds pause needs its dot. `(1:3)` on a source tier is a
  word but not a pause, refused by D8 (E773); on a companion tier it is E735
  as a syllabification word and E739 as a `%phoaln` side. `(2)`, `(2.)`,
  `(1:3.)` and `(1:3.5)` are pauses everywhere.

## Conformance examples

The [reference corpus](https://github.com/TalkBank/chatter/tree/main/corpus/reference/tiers)
contains complete CHAT transcripts using the Phon tiers. The
[rule examples](https://github.com/TalkBank/chatter/tree/main/spec/rules)
state the expected results for small legal and violating examples. Both
backends exercise an authored witness for every numbered rule and the
additional priority, recovery and reconstruction cases. These cases give
bounded conformance evidence. External examples can inform authored cases
through the [standalone testing policy](../contributing/testing.md#standalone-test-inputs).

## Former x-prefixed names

Phon releases before 4.0 wrote these tiers as `%xmodsyl`, `%xphosyl`,
`%xphoaln` and `%xphoint`, and Chatter releases through 0.34.0 accepted both
spellings and wrote the x-prefixed one. The specification's Appendix A says a
reader may treat the x forms as aliases. Chatter does not:

- A tier with one of the four x-prefixed labels is an ordinary custom tier.
  Its label and text are preserved as written, and no Phon parsing,
  validation or alignment applies to it.
- Each such tier gets warning **W111**: the label looks like a standard tier
  commented out with `x`. W111 is a warning, so the file still validates. The
  same warning covers other standard names, such as `%xmor` and `%xgra`.
- Nothing converts the labels. To have the content checked, rename the four
  labels in the file: `%xmodsyl` to `%modsyl`, `%xphosyl` to `%phosyl`,
  `%xphoaln` to `%phoaln` and `%xphoint` to `%phoint`. Then validate: the
  content now has to satisfy the pinned specification's rules, which are stricter than
  the checks Chatter 0.34.0 applied to the x-prefixed tiers, so expect
  diagnostics that were not reported before.
- Chatter 0.34.0 and earlier serialized these tiers with the x-prefixed
  labels whichever spelling the input used, so a file one of those releases
  wrote back carries the x-prefixed labels and needs the same rename.

## Comparing with Phon's checker

For an optional independent comparison, the
[validation guide at the same revision](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/VALIDATING.md)
documents Phon's `phon-chat-check` command and `check_chat_tiers` MCP tool.
Record the checker build and its reported `--spec-version` with a comparison;
the guide's revision and the installed executable are separate identities.
A report of `1.0` alone cannot distinguish release candidates. For example,
the [Phon 4.2.0-beta.4 release notes](https://github.com/speechmetrics/phon-releases/releases/tag/4.2.0-beta.4)
name RC2, so that release cannot serve as a conformance oracle for the
pinned revision. Confirm
the exact executable's supported specification revision before interpreting
a disagreement.

Two disagreements are expected and are not defects in either tool. That
guide says Phon's checker applies the same rules to the x-prefixed tier
names; Chatter does not interpret them (see
[Former x-prefixed names](#former-x-prefixed-names)). And Phon's report
covers only the four companion tiers, while Chatter also checks general CHAT
structure, so a pause missing from the main line receives E734 or E715 from
Chatter alone, and a pause away from the main line's position E775 (see
[A pause on every tier, or on none](#a-pause-on-every-tier-or-on-none)).
Specification pull request 18 also records that `phon-chat-check` 4.2.0 does
not yet implement rule 2.8 and accepts `invalid-2-8-one-sided-pause.cha`, so
that checker disagrees with Chatter's E774 until Phon adds the rule. Compare the
numbered Phon rules separately from main-tier, header and other CHAT
diagnostics. Use the pinned specification to investigate any other
disagreement; neither validator is a substitute for that source. The external
checker is optional and is not a dependency of Chatter's validator.

## Reading a diagnostic

A diagnostic identifies a disagreement between the tiers being checked. It
does not establish whether the cause is source annotation, conversion or a
later edit. Review source words and the intended transcription before
changing a file; do not discard phones merely to equalize counts. These
checks do not validate an upstream XML document or certify an exporter's
behavior.

For how the tiers are represented and admitted in the model, see
[Phon tier-to-tier alignment](../architecture/alignment.md#phon-tier-to-tier-alignment).
For JSON conversion and Rust integration, see
[one identity for Phon tier bodies](../architecture/chat-model/chat-model.md#one-identity-for-phon-tier-bodies):
the enclosing variant owns the label, and a redundant `tier_type` field is
rejected.
