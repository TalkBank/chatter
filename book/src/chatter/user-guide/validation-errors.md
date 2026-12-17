# Validation Errors

**Status:** Current
**Last modified:** {{git-dates:page}}

**Errors** prevent a valid result. **Warnings** flag a question for review
or a check that could not run. A warning alone does not establish that
the transcript needs an edit. Each code maps to a documented rule.

Ordinary text and the terminal UI show errors and W600 (a skipped tier
check). Use `chatter validate --warnings PATH` for all warnings. JSON and
audit records include warnings by default.

`chatter validate` with the default tree-sitter backend is the production
validation surface. Its result is scoped to the selected checks and policies;
suppressed or disabled checks cannot be inferred to have passed.

Chatter is
under active development and its current behaviour is not sacred. If a
diagnostic does not make sense against your file, the fault may be ours, and we
would rather hear about it than have you edit a transcript to silence it. Tells
that a diagnostic is a chatter bug: the message names a construct your line does
not contain, the code is a generic "unparsable content" rather than a specific
rule, or no documented rule justifies it. Report it with the smallest file that
reproduces it, using synthetic content safe to share publicly. Editing data to quiet a wrong check destroys the evidence and
leaves the bug in place for the next person. Disagreements with CLAN's `check`
must be adjudicated against the documented CHAT rules, not by blindly copying
either tool's behavior. The [CHECK Parity Audit](../../architecture/errors-and-validation/check-parity-audit.md)
records those decisions; the [backend policy](../../architecture/parser-backends.md)
defines the limits of re2c comparisons.

## Reading Error Output

The validator emits rich diagnostics that include the error code, a
source-pointed snippet, and a suggested fix:

```text
  × error[E304]: Missing speaker in main tier (line 15, column 3)

15 │ *	hello world .
   ·  ╰── here
   ╰────
  help: Add a speaker code between * and : (e.g., *CHI:)
```

Each diagnostic contains:
- **File path** and **location** (line:column)
- **Severity**: `error` or `warning`
- **Error code**: stable identifier with a URL pointing at its documentation.
  Its letter states its severity: an `E` code is always an error and a `W`
  code always a warning
- **Message**: human-readable description
- **Suggestion**: actionable fix guidance where available

## Error Code Ranges

| Range | Category | Examples |
|-------|----------|----------|
| E1xx | UTF-8 and encoding | E101: Invalid line format |
| E2xx | Word-level content | E202: Missing form type after `@`, E203: Invalid form type marker, E207: Unknown annotation |
| E3xx | Main tier (speakers, terminators, content) | E301: Empty/missing main tier, E304: Missing speaker, E305: Missing terminator, E306: Empty utterance, E307: Invalid speaker, E308: Undeclared speaker |
| E4xx | Dependent tier structure | E401: Duplicate dependent tier |
| E5xx | Headers | E501: Duplicate header, E504: Missing @Participants, E505: Invalid @ID format, E553: Header with nothing after its colon |
| E6xx | Dependent tier validation | E601: Invalid dependent tier, E604: %gra without %mor |
| E7xx | Alignment, Phon tiers, structure | E705: Main/%mor count mismatch, E721: %gra index error, E747: Blank line, E748: Leading zero in bullet time, E749: Comma glued to next word, E751: Pause glued to word, E752: Timing bullets without @Media, E753: Word only repetition segments, E755: Undeclared utterance language, E756: Empty dependent tier, E757: Bracketed code glued to following word, E759: Annotation at utterance start, E761: %gra relation head not a UD relation, E762: Prefix marker `#` standalone or word-initial, E763: Prefix marker `#` in a language that does not use it, E764: Prefixed form glued to the preceding word, E765: Separator glued to following content, E766: Linker not utterance-initial, E768: @Media filename not representable, E776: `+` terminator glued to the word before it, E777: Participant code glued to its header label |
| W1xx-W7xx | Warnings | W109: @Media filename spelled in a non-canonical Unicode form, W257: Word marker repeating the language in force, W780: Precode naming the language already in force |

## Common Errors and Fixes

### E256: Curly single quote used as a word character

A curly single quotation mark (`U+2018` or `U+2019`), commonly introduced by
autocorrect or speech-to-text, is not a legal CHAT word character. CHAT words
use the ASCII apostrophe (`U+0027`, the plain `'`). For example, a contraction
typed as `don` + `U+2019` + `t` is rejected; write `don't` with the ASCII
apostrophe instead. `chatter` flags the curly form wherever it appears in word
content and points the diagnostic at the exact character. This mirrors CLAN
CHECK errors 138 and 139.

### E243: Private-use characters or noncharacters in a word

Chatter rejects Unicode private-use scalars and noncharacters in lexical words,
including supplementary planes. This is a transcription-interchange policy,
not a claim that those scalars are invalid UTF-8. The diagnostic identifies the
scalar, category and containing word. Use the intended standard transcription
character; do not silently delete text or assume changing the encoding repairs it.

Ordinary high-BMP and supplementary characters are not rejected by this rule,
and CLAN's private-use markup has no exemption. Existing control-character and
CHAT punctuation checks still apply. U+FFFD is not a noncharacter: this rule does
not reject it, but its presence can indicate earlier loss during decoding.
See the [Unicode FAQ](https://www.unicode.org/faq/private_use.html) for the
categories and the [CHECK assessment](../../architecture/errors-and-validation/check-parity-audit.md)
for the scope of the comparison.

### E304: Missing speaker code

A main tier line must have a speaker code after the `*`:

```text
*CHI:	hello world .
```

An empty speaker code (`*:	hello .`) triggers E304.

### E308: Undeclared speaker

Every `*SPEAKER:` code must be listed in `@Participants`. Add the missing speaker to the header:

```text
@Participants:	CHI Target_Child, MOT Mother
```

### E370: Retrace marker with nothing to retrace

A retrace or repetition marker (`[/]`, `[//]`, `[///]`) must be followed by the
repeated or corrected material; per the CHAT manual the marker always refers to
the text that follows it. A marker followed only by a terminator has nothing to
retrace:

```text
*CHI:	<the> [/] .          ← invalid: [/] is not followed by repeated material
*CHI:	<the> [/] the cat .  ← valid: the repeated material follows the marker
```

This mirrors CLAN CHECK error 119 (and the related retrace checks 151 and 159).

### E505: Invalid @ID format

Check that pipe-separated fields are correct and the speaker code matches `@Participants`:

```text
@ID:	eng|corpus|CHI|2;6.||||Target_Child|||
```

### E553: header with nothing after its colon

A header written with its colon and tab but no content (`@Date:` followed by
a tab and then the end of the line, or only spaces) says it carries
information and supplies none. Chatter refuses it with E553 for every
colon-bearing header except `@Languages`, `@Participants` and `@ID`, which
keep their own codes (E507, E506 and E316), and `@Thumbnail`, which is E525
whatever it holds. There is no per-header exception: `@Date`, `@Media`,
`@Options`, `@Time Duration`, `@Time Start`, `@PID`, `@Comment` and
`@Birth of` are all refused when empty.

To fix it, delete the header. An unknown birth date, for example, is written
by omitting `@Birth of`. For the gem headers, write the bare form with no
colon (`@Bg`, `@Eg`, `@G`), which is legal and needs no label.

A colon with no tab after it is a different defect: the header is malformed
(E303) and is kept as an unknown header, not as an empty one.

### E316 and E525 on a header: a body that cannot be read in full

When part of a header's body cannot be read (`1x` as an `@Page` number, a
`@Media` line with an extra or trailing comma, an `@Options` list with an
empty position such as `CA,,NoAlign`), Chatter keeps
the whole line as an unknown header with its text, reports the unparsable
content (E316) and the unknown header (E525), and builds no header from the
readable part. Both parsers make the same decision. Fix the body; the rest of
the header is not salvaged.

### E705: Main/%mor alignment mismatch

The number of `%mor` items must match the number of alignable words on the main tier. Retraces, pauses, and events are not counted. The validator shows a columnar diff:

```text
  Main tier       %mor tier
  ──────────────  ──────────────
  I               pro|I
  want            v|want
  to              inf|to
  go              v|go
  home, ⊖
```

### E714 / E715, E733 / E734 and E775: phonology count and pause position

E714 and E715 report too few or too many `%pho` tokens. E733 and E734 report
the corresponding `%mod` mismatch. The tier names use distinct codes because
actual and model phonology are different evidence layers.

A pause counts as a token. A pause written on `%mod` or `%pho` that the main
line lacks is therefore E734 or E715. In CHAT a pause appears on the main
line, `%mod` and `%pho` alike; a pause on only one of `%mod` and `%pho` is
also E774 when the utterance has `%phoaln` (see
[A pause on every tier, or on none](../../chat-format/phon-tiers.md#a-pause-on-every-tier-or-on-none)).
When the counts agree, each pause must also stand at the same position: a
main-line pause opposite a word on `%mod` or `%pho`, or a pause token there
opposite a main-line word, is E775, reported once per tier with the positions
of the pauses on both. A count mismatch is reported by its count code alone,
never with E775 beside it (see
[A pause at the same position](../../chat-format/phon-tiers.md#a-pause-at-the-same-position)).
The codes for the Phon tiers themselves (E725 to E727, E735 to E746, E771 to
E774, and E601 naming a Phon rule) are listed by rule number in
[Phon Tiers](../../chat-format/phon-tiers.md#rule-numbers-and-chatter-codes).

`%wor` does **not** use any of these codes. It is a timing sidecar, and a count
mismatch does not make legacy CHAT invalid. Timing consumers handle the state
explicitly:

- `Missing`: no `%wor` tier;
- `Drifted`: current main-tier and `%wor` slot counts differ;
- `CountMatched`: counts match, but no timing is exposed yet;
- `Uncorroborated`: canonical display tokens differ;
- `Corroborated`: positional slots are available, with lexical identity from
  the main tier and timing from `%wor` word bullets.

The current `FilteredLexicalV1` policy includes regular words, fillers,
retraced regular words, and the original spoken word of a replacement. It
excludes fragments, nonwords, `xxx`/`yyy`/`www`, omissions, pauses, and actions.
Changing that policy requires a new named policy and evaluation; it must not
silently reinterpret existing `%wor` data.

And this is valid too:

```chat
*EXP:	what's is dis [: this] ?
%wor:	what's •37050_37471• is •37491_37631• dis •37631_38131• ?
```

### E721: %gra sequential index error

`%gra` entries must have sequential 1-based indices: `1|...|... 2|...|... 3|...|...`

### E748: Leading zero in bullet timestamp

A media bullet time component is written with a leading zero before
another digit, for example `\u{15}012_200\u{15}`. Bullet times are
plain millisecond integers; write `12`, not `012`. A bare `0` (as in
`0_200`) is legal. This mirrors CLAN CHECK error 90 ("Illegal time
representation inside a bullet."). The bullet's numeric value still
parses, so downstream tooling sees the intended times; the diagnostic
alone makes the file invalid.

### E749: Comma glued to the following word

A comma on a speaker tier must be followed by a space or end-of-line:
write `hey , you`, not `hey ,you`. Mirrors CLAN CHECK error 92. The
check looks at the word immediately after the comma in document order
(including inside `<...>` groups); constructs that place their own
character after the comma (group and overlap marks, CA symbols) are
not flagged.

### E751: Pause glued to the preceding word

A pause marker must be space-delimited from the word before it: write
`hello (.) there`, not `hello(.) there`. Mirrors CLAN CHECK error 57.

### E531, W109, W110: transcript and @Media names

The `@Media` name must equal the transcript's own file name, spelled exactly.
E531 (error) means the two are different names. W109 (warning) means they are
the same name but not both in Unicode NFC, the standard composed spelling of
accented letters. W110 (warning) means they differ only in letter case. W109
and W110 do not stop validation, but a name that differs in either way is
found on macOS and not on Linux. See
[File Names and @Media](../../chat-format/file-names.md) for the rule, why it
matters and how to fix each.

### E543 `@Media` must precede the first utterance

`@Media` declares the recording for the whole transcript. When present, put
it in the preamble after the `@ID` block and any participant-specific headers,
before the first speaker turn. This applies to an `unlinked` declaration and
to a transcript whose first turn has no timing. To fix E543 on a late
`@Media`, move the existing line into the preamble.

CLAN CHECK can accept a late `@Media` in an untimed transcript or before
the first timing bullet. Chatter enforces the preamble placement specified
in the [CHAT manual’s Initial Headers section](https://talkbank.org/0info/manuals/CHAT.html#Initial_Headers).
See the [header order diagram](../../chat-format/headers.md#header-ordering)
and the [CHECK comparison](../../architecture/errors-and-validation/check-parity-audit.md#check-112-parity).

### E752: Timing bullets without an @Media header

The transcript carries timing evidence (an utterance-final bullet, a
bullet inside an utterance, or %wor word timing) but no `@Media` header
declares the recording those timestamps index. Add an `@Media` header
naming the media file in the preamble, or remove the timing bullets if
the transcript is genuinely unlinked. E544 covers declared linkage
without timing, and E552 covers an `unlinked` declaration contradicted
by timing. CHECK 112 covers the missing-declaration case.

### E347, W347 and E348 for CA overlap marks

CA overlap openings `⌈` and `⌊` pair across speakers. A closing mark
`⌉` or `⌋` ends a region opened by the same speaker, on the same side.
A written close of a numbered region requires the matching number. For
example, `⌉2` closes the speaker's open `⌈2` region even if `⌈3` is also
open. A bare close pairs with a bare opening. An opening may stand alone
when the end of the overlap is unknown.

E347 reports an unresolved numbered opening and E348 reports a close
with no compatible opening. Use `chatter inspect overlaps PATH` to review
pairings or `chatter validate --warnings PATH` to see W347. An unnumbered
opening can remain unresolved because of the search window or competing
partners. Check the source before changing any mark. CLAN CHECK can accept a transcript with missing
partners, mismatched numbers, or a stray close. Use Chatter to check
those relationships. [Developer comparison](../../architecture/overlap-pairing.md#what-clan-check-establishes)

### E753: Word consisting only of a repetition segment

A word whose entire material sits inside segment-repetition delimiters
(`↫hi↫` with nothing outside the arrows) marks the repetition of a word
that is not there; attach the repeated segment to its host word
(`↫p↫parents`) or transcribe a stand-alone fragment as a filler or
nonword form. Filler and other word-category prefixes (`&-`, `&~`, `0`)
count as material outside the arrows. Adopted from GUI CLAN CHECK error
151 as a chatter rule.


### E519 at word level: language codes must be real everywhere

The ISO 639-3 registry check that guards `@Languages` and `@ID` also
applies to explicit word-level switch codes (`word@s:CODE`, including
`+`/`&` multi-code forms) and to `@L1 of` values: the code needs no
declaration, but it must name a real language. Utterance-level `[- CODE]` precodes are covered
by E755 plus the header check.

### E755: Utterance language not declared in @Languages

A `[- CODE]` precode marks a whole utterance as being in another
language, which is substantial presence: declare that language in
`@Languages`. Deliberate contrast: a word-level `@s:CODE` insertion
needs NO declaration (`ok@s:eng` in a Cantonese transcript is valid
as-is), because `@Languages` lists the transcript's substantial
languages, not every language that appears. Mirrors CLAN CHECK error
152.

### W780 and W257: a language marker repeating the language in force

Use `chatter validate --warnings PATH` to review these optional findings.

Every utterance without a precode is in the first language of
`@Languages`, so a `[- CODE]` precode naming that language switches
nowhere: in a file declaring `eng, spa`, `[- eng] hello there .` gets the
warning W780 and `[- spa] hola amigo .` gets nothing. A speaker's `@ID`
language does not change the language in force, and a precode does not
carry over to the next utterance. W257 is the same case for one word: an
explicit marker such as `hello@s:eng` where the word is already English.
Neither changes any word's language, so the file stays valid, as CLAN
CHECK also says; check that the marker was meant, because a redundant
precode can be the trace of a header listed in the wrong order. Both were
errors (E780, E257) until 2026-12-04.

### E756: Empty dependent tier

A dependent tier with empty or whitespace-only content declares an
annotation that is not there; add the content or remove the line.
Whitespace-only counts as nothing on every free-text tier, `%com` and
`%add` included; CLAN
CHECK 31 rejects the same lines.

A body that is only a continuation (a line break and a tab with nothing
after them) is empty too: continuations and whitespace are not content.

This covers every tier whose body is free text, which is every
dependent tier except the structured ones (`%mor`, `%gra`, `%pho`,
`%mod`, `%sin`, `%wor`). An empty structured tier fails earlier and
more specifically, because its body is not free text and there is no
"you declared nothing" to report.

The rule covers standard tiers such as `%eng:` as well as user-defined
`%x` tiers, and is a hard error.

### E757: Bracketed code glued to the following word

A bracketed code's closing `]` must be space-delimited from what
follows: write `hello [/] x`, not `hello [/]x`. The parse is
unambiguous either way, which is exactly why this is a style rule: the
corpus stays canonically spaced. Mirrors CLAN CHECK error 19.

### E759: Annotation at utterance start

Postfix annotations (retraces `[/]` `[//]`, overlap markers `[<]`
`[>]`, replacements `[: text]`, the quotation code `["]`) scope over
the material BEFORE them; an utterance whose content begins with one
has nothing for the code to attach to. Mirrors CLAN CHECK error 52.

### E761: %gra relation head is not a Universal Dependencies relation

A `%gra` label is `HEAD` or `HEAD-SUBTYPE`. UD fixes the head set at 37
universal relations and defines subtypes as language-specific and
open-ended, so only the head is checked; a subtype such as `NMOD-POSS`
or `ACL-RELCL` passes untouched. CLAN CHECK does not validate relation
labels, so without this rule a typo like `PUNCTT` for `PUNCT` would ride
silently into every analysis that reads the dependency graph. Common causes: truncation (`IOB` for `IOBJ`), typos, and the
retired TalkBank labels (`SUBJ`, `JCT`, `POBJ`, `INCROOT`), none of
which occurs in the corpora.

### E762: prefix marker `#` stands alone or opens a word

The prefix marker separates a bound prefix from its stem and attaches
to the END of the prefix, which is a word of its own (Hebrew
`ha# kelev`, "the dog"). So a word that is nothing but `#`, or one that
opens with it (`#dog`), cannot be that construct in any language. This
covers CLAN CHECK 71 and the `#`-undeclared facet of CHECK 11.

### E763: prefix marker `#` in a language that does not use it

Languages that write the marker are `heb` and `ara`; anywhere else it
is a stray character, usually a typo or a conversion artifact. The gate
reads the WORD's resolved language, not the file's `@Languages` header,
exactly as the digits rule (E220) does, so a code-switched word marked
`@s:heb` inside an English file is accepted. Word-internal markers
(`mi#ha#shuk`) stay legal wherever the language allows the marker at
all.

### E765: separator glued to the following content

A free-standing `:` or `;`, or a pause, must have a space after it:
`:and`, `;;`, `(.)dog` are invalid. The preceding side is untouched:
`word↘` and `dog,` are documented CHAT convention, and `dog:` is not two
items at all (the colon fuses as lengthening).

**Every CA mark is out of scope**, on corpus evidence. Implementing the
whole separator class flagged 270 instances in a 2% corpus sample (about
13,500 corpus-wide), all legitimate notation: `≡` is latching and is
written glued on both sides (`y≡I≡`) because that is what it encodes, and
the intonation arrows attach to the material they mark, including
directly before an overlap close (`⌊I don't know⇗⌋`). Whether any CA mark
should forbid trailing glue is unresolved.

### E766: linker not utterance-initial

Linkers (`+"`, `++`, `+<`, `+^`, `+,`, `+≈`, `+≋`) tie an utterance to the
PREVIOUS one, so they may only open the utterance. One placed after content
(`the dog ran +" away .`) is meaningless and is named here, at the exact
token, instead of surfacing as generic unparsable content (E316).

One deliberate carve-out: a `++` glued to words on both sides (`un++do`) is
not a linker but a word run with an empty compound part, and keeps its E233
diagnosis.

### E768: `@Media` filename cannot be written and read back

The filename is delimited by the comma that introduces the media type, so a
few strings cannot survive a round trip through the header: an unquoted comma,
surrounding whitespace, a line break, a stray double quote, or an empty name. A
quoted remote URL may contain a comma.

You will not see this one from a transcript. Both parsers end the filename at
the comma, so no `.cha` file can express a violating value; the rule guards a
`ChatFile` that arrived as JSON, where deserialization is deliberately lenient
and validation is what reports the violation.

### E776: a `+` terminator glued to the word before it

Write `tower +/.`, not `tower+/.`: a terminator that begins with `+` needs a
space before it, because the `+` also joins compound word parts. The plain
`.`, `?` and `!` may touch the word (`hi.`). See
[Whitespace](../../chat-format/whitespace.md).

### E777: participant code glued to its header label

Write `@Birth of CHI:`, not `@Birth ofCHI:`; the same holds for
`@Birthplace of` and `@L1 of`. The header is still read; the missing space
is the only fault.

### E757 scope: every bracketed code, not only retraces

`hello [/]there`, `hello [!]there` and `bobo [= toy]there` are all caught: the
rule applies to any item that ends in a bracketed code.

An annotated word's wrapper carries a real span (as its annotated event,
action, and group siblings do), so the glue is visible to a span-adjacency
check, and a diagnostic reported on an annotated word points at the word.

### E764: prefixed form glued to the preceding word

`dog&-um` parses as TWO words, because `&` cannot continue a word. So a
single missing space silently manufactures a word boundary the
transcriber never wrote, and nothing else reports it. Applies
to the three `&` prefixes (`&-` filler, `&~` nonword, `&+` fragment).

Glued omission (`dog0is`) is a different shape: `0` is ordinary word
text, so it yields one malformed word and is already rejected by E220.

### E243 and the pipe character

`|` is the %mor tier's delimiter and has no meaning in main-tier word
text; a bare or embedded pipe in a word reports E243
(IllegalCharactersInWord). Covers the grounded shape of CLAN CHECK
error 48.

## Generated Error Documentation

The source of truth for error-code details is `spec/rules/`, one directory per
code. The browsable error catalog under `docs/errors/` is generated from those pages
and committed, so it is regenerated with every other artifact:

```bash
just spec-gen
```

That generated reference includes the error description, example inputs, suggested fixes, and the layer that catches the diagnostic.
