# Language Audit (`chatter-languages`)

**Status:** Experimental
**Last updated:** {{git-dates:page}}

`chatter-languages` compares the language each word of a transcript is
labelled with against what a language detector says the words are, and
reports transcripts where they disagree. It reads only; it never edits a file.

It is a separate program from `chatter`, released beside it. The detector
carries a model for every language it knows, which makes the program about
216 MB; keeping it apart keeps `chatter` (about 33 MB) small for everyone who
does not audit languages. Install it the way `chatter` is installed
([Installation](installation.md)), using the `talkbank-chatter-languages`
installer.

Every word in a CHAT transcript has a language. A word marked `@s` or
`@s:code`, a word inside a `<...> [@s:code]` span, or an utterance with a
`[- code]` precode is in the language its mark names. Every other word is in
the primary language: the first code of `@Languages`. So when `@Languages`
lists its codes in the wrong order, every unmarked line carries the wrong
label, and every tool that reads the labels (morphological tagging above all)
analyzes those lines as the wrong language. Validation cannot see this: the
transcript is well formed, only mislabelled. This audit can.

```bash
chatter-languages PATH...
chatter-languages corpus/ --format json > languages.jsonl
chatter-languages corpus/ --jobs 4
```

Each path is a `.cha` file or a directory, searched the same way
`chatter validate` searches it.

## How it works

For each utterance, the audit takes the words `%mor` analysis would see (no
retraces, no `xxx`), resolves each word's language exactly as validation does,
and groups consecutive words that share a language and the reason for it
into a **run**. Each run is then judged by a detector that knows only the
languages the file declares. Three checks follow.

| Verdict | What it means |
| --- | --- |
| `default-language-mismatch` | The unmarked runs (in the primary language by default) are clearly in another declared language. This is the reversed `@Languages` case, whether or not the minority language was tagged. |
| `mixed-default-language` | No declared language clearly holds the unmarked runs (neither the primary nor another one has three quarters of them). Every unmarked line is labelled with the primary language, so the ones in the other language carry the wrong label; the repair is tagging those lines, not reordering `@Languages`. |
| `undeclared-language` | Read by a detector over every language it knows, the unmarked lines are clearly in a language `@Languages` does not declare at all. |
| `tag-mismatch` | A run with a precode, `@s` mark or span is confidently in a different declared language than its mark names. |

A file can carry more than one verdict. A file with none is reported as
`no verdict`, which means no check found a problem, not that every check could
judge it: read the abstentions too.

## Abstentions

The audit never guesses. When it cannot judge, it says why:

- **Too short.** A run with fewer than twelve letters is not judged (a Han,
  kana or Hangul character counts as three). Single words, fillers and short
  answers fall here.
- **Not confident.** The detector's best language scored below the threshold.
- **Undecidable.** The detector has one Chinese model, so a file declaring
  two Sinitic languages (`zho` and `yue`, say) cannot have its Han runs told
  apart. One rule helps: a run holding a character written only in Cantonese
  (嘅 唔 咗 喺 冇 啲 嘢 佢 哋) is Cantonese. Their absence proves nothing, so
  every other Han run stays undecidable, and the default-language check
  abstains for such a file.
- **Unsupported.** The detector has no model for the language (for example
  `und`, `jav`, `glg`); the code is named in the report. A file declaring
  one is not given an undeclared-language verdict, since the unmodelled
  language may be exactly what the text is.
- **Possibly romanized.** The detector's models for Japanese, Chinese,
  Hebrew, Greek, Arabic, Persian, Russian, Hindi, Tamil and other languages
  with their own scripts read only that script. In a file declaring one of
  them, a run written in Latin letters may be that language romanized
  (romaji, pinyin, jyutping, transliterated Hebrew), which no model can
  recognize, so it is not judged, and the undeclared-language check
  abstains when the unmarked text is in Latin letters. Runs in the
  language's own script are judged as usual.
- **Too few judged runs.** The default-language check needs eight judged
  runs before a share means anything.

`nor` is read as Norwegian Bokmal, `pes` as Persian and `srp` as Croatian
(the detector's Serbian model reads only Cyrillic, and TalkBank's Serbian
transcripts are in Latin letters). A file declaring a single Sinitic
language has its Han runs read as that language.

## Output

The text report gives each file a headline and, for an audited file, one line
per check, a few example runs with their line numbers, and a count of what
happened to every run:

```text
reversed.cha: default-language-mismatch
  declared: ita, deu
  default language: MISMATCH: unmarked lines are deu, not the primary ita (deu 10)
    line 7: was brauchst du denn heute
    line 8: ich will das rote Auto haben
    line 9: das ist aber nicht dein Auto
  open detector: deu (1.00), declared
  marked runs: no mismatch in 3
  runs: 13 (10 default, 3 marked), 13 judged; not judged: 0 too short, ...
```

With `--format json`, each file is one JSON object on its own line
(`"type": "file"`, with `"status"` one of `audited`, `unreadable`,
`parse_errors`, `parser_fault` or `no_declaration`), and a final
`"type": "summary"` object gives the totals. An audited record carries
`verdicts` and the full `audit`, each check tagged by `status` and each
abstention by `reason`.

Files are audited in parallel, on as many workers as the machine has cores
unless `--jobs N` says otherwise. The report is always in input order, and
the same files give the same bytes whatever the job count: detector
confidences are kept to nine decimal places, because the detector's own
last digits vary from run to run.

## Per precode: `--format precodes`

The file checks say whether a file's labels hold overall. A repair of a
redundant precode (`[- code]` naming the first `@Languages` code, W780) needs
an answer per precode: such a precode is lossless to remove only when its
utterance really is in the named language, and it is often the one correct
label in a file whose `@Languages` order is reversed. `--format precodes`
reads every `[- code]` precoded utterance instead of running the file checks:

```text
chatter-languages --format precodes corpus/ > vetting.jsonl
```

Each file is one `"type": "precodes"` object: `source`, the BLAKE3 digest
of the exact bytes read, and `items`, one entry per precoded utterance in
file order with its `line` (the utterance's main-tier line), `code`, `role`
in `@Languages` (`primary` is the redundant W780 case; `secondary`,
`further`; `null` for a code the header does not declare), the `text` of the
words it governs (not those under their own
`@s` or a span), the `reading` and the `evidence` it gives:

| `reading` | Means | `evidence` |
| --- | --- | --- |
| `named` | Confidently (0.9) the language the precode names | `confirmed` |
| `other_declared` | Confidently another declared language (`detected`) | `contradicted` |
| `undeclared` | The open detector confidently (0.8) reads a language the file does not declare | `contradicted` |
| `not_confident` | Read, below 0.9; `leaning` names the language it leans to | `unjudged` |
| `not_judged` | Not read; `reason` is `too_short`, `romanized`, `undecidable`, `unsupported`, ... | `unjudged` |

A file whose declaration gives the detector only one language (one code, or
codes it cannot tell apart, such as `zho, yue`) gives the file's detector
nothing to choose between, so there the open detector's reading decides, at
the same confidence. Codes the detector cannot tell apart stay apart: Han
text under `[- zho]` in a `zho, yue` file is `undecidable` unless it has
Cantonese-only characters, which read as `yue`. Files that could not be read keep
their `"type": "file"` record, and the `"type": "summary"` object comes
last.

The output is the `--vetting` input of `chatter experimental transform
drop-redundant-precodes`, which removes only the redundant precodes whose
evidence is `confirmed`, and refuses any file whose bytes no longer match the
digest.

## Per unmarked utterance: `--format unmarked`

`--format unmarked` reads every utterance with no `[- code]` precode
against the primary language it claims by default:

```text
chatter-languages --format unmarked corpus/ > unmarked.jsonl
```

Each file is one `"type": "unmarked"` object with `source` (the digest),
`primary`, and `items`, one per unmarked utterance with its main tier's
`line`, the `text` read (the words in the primary language by default; words
under their own `@s` or a span are not), the `reading` (as above, against
the primary) and the `evidence`: `in_force` (confidently the primary),
`{"declared": code}` (confidently another declared language), `other` or
`unjudged`.

These are candidates for a person, never edits. Tagging an utterance
`[- code]` is a judgement about what the speaker meant, made by reading it
with its neighbours, speaker and the transcript's conventions; a short `no`,
a name, or a German sentence with one Italian noun cannot be decided from
the words alone. The reader records each decision in a `read_decisions`
file, one object per transcript bound to the same `source` digest:

```json
{"type":"read_decisions","file":"a.cha","source":"<digest>","items":[
  {"line":7,"decision":{"tag":"ita"},"reason":"CHI non lo so: Italian","detector":{"declared":"ita"}},
  {"line":9,"decision":"unclear","reason":"CHI no: the word alone does not decide","detector":"unjudged"}]}
```

`decision` is `{"tag": code}`, `"keep"` or `"unclear"`, `reason` may not
be blank, `line` is the utterance's main-tier line, and `file` is for a
person and may be left out. `chatter experimental transform tag-languages --decisions FILE`
applies only the `tag` decisions and lists every other unmarked utterance
with its reason.

A word in another language inside a line is decided the same way, one word
at a time, in a `word_decisions` record:

```json
{"type":"word_decisions","file":"a.cha","source":"<digest>","items":[
  {"line":809,"word":"yaparsa","occurrence":1,"language":"tur","reason":"Turkish light verb in a Turkish line"},
  {"line":574,"word":"quien","occurrence":1,"language":"spa","reason":"Spanish, retraced"}]}
```

`word` is the word's spelling without its markers, `occurrence` counts that
spelling within the utterance from 1, and an unknown field is refused.
`chatter experimental transform tag-word-languages --decisions FILE` writes
each word's smallest marker (none, `@s` or `@s:code`) and never changes
`@Languages`.

## Per `@Languages` order: `--format orders`

A reversed `@Languages` order is repaired by reordering the header, and the
question is which order. `--format orders` compares them the literal way:
change the header and nothing else, and count how many of the transcript's
computed languages the detector then contradicts.

```text
chatter-languages --format orders corpus/ > orders.jsonl
```

Only two kinds of label move with the order: every unmarked line is in the
first code, and a bare `@s` (`word@s`, or `<...> [@s]`) means the other of
the first two codes. So for the transcriber's order, and for every other
choice of first and second code (the codes not chosen keep the transcriber's
relative order), the record counts:

- `unmarked_runs`: the unmarked runs judged, how many the detector reads as
  another language than the order's first code (`contradicted`), and the
  ones not judged, by reason (`unjudged`);
- `shortcut_words`: the same for each bare `@s` word, labelled with what it
  resolves to under that order, and `unresolved`, the words the order leaves
  with no language at all (a bare `@s` in an utterance precoded with the
  third or a later code, which validation rejects as E248).

Each word is judged on its own, so most single words are too short and are
counted under `unjudged`: an abstention, never agreement. Unmarked runs are
judged at the default-language check's confidence (0.75), bare `@s` words at
the marked-run check's (0.9).

Each order has a `standing`. An order is `comparable` when it judges every
item the detector read confidently; one whose first code the detector has no
model for (or cannot tell from another declared code) judges fewer, so its
small count is `not_comparable`; one that leaves bare `@s` words without a
language is `leaves_shortcuts_unresolved`. Only comparable orders are
compared.

The `proposal` is `{"outcome": "reorder", "order": [...]}` when the
transcriber's order is clearly wrong, that is the default-language check of
`--format json` finds a `mismatch` (the unmarked lines clearly in another
declared language), and the orders with the fewest contradicted computed
languages have fewer than the transcriber's, and one of them can be chosen: the only one, or, when several
share the same first code, the one that moves that code to the front and
keeps every other code in the transcriber's relative order (`cat, spa, eng`
read as Spanish becomes `spa, cat, eng`, not `spa, eng, cat`). Otherwise
the transcriber's order stands, with the `reason`:

| `reason` | Means |
| --- | --- |
| `fewest` | No order has fewer contradictions than the transcriber's |
| `not_clearly_wrong` | Another order has fewer, but the default-language check is not a `mismatch`; `default_language` is its finding (`consistent`, `mixed` or `abstained`, with the votes), exactly as `--format json` reports it. Mixed unmarked lines are repaired by tagging lines (`--format unmarked`), not by reordering |
| `tied` | Several orders share the fewest, fewer than the transcriber's, and the rule above picks none (their first codes differ, or the order that only moves the first code is not among them); `orders` names them |
| `too_few_judged` | Fewer than eight runs and words were judged |
| `transcriber_not_comparable` | The transcriber's own order blocks items or leaves words without a language |

A tie is common with three or more codes: orders with the same first code
differ only in what bare `@s` words mean, and one word rarely says. Such a
tie relabels the same unmarked lines whichever order wins, so it is broken
by moving the least, as above. Each file
is one `"type": "orders"` object with `source` (the digest of the bytes
read), `declared`, and `"status": "assessed"` with `transcriber`,
`alternatives` and `proposal`, or `"status": "abstained"` with the
`reason` (fewer than two declared languages the detector models). Like every
reading here, it only proposes; a person decides.

## Per bare `@s` word: `--format shortcuts`

A reorder changes what every bare `@s` means, so before deciding an order a
person reads those words. `--format shortcuts` lists them:

```text
chatter-languages --format shortcuts corpus/ > shortcuts.jsonl
```

Each file is one `"type": "shortcuts"` object with `source` (the digest of
the bytes read), `declared`, the `proposal` of `--format orders`, and
`proposed`, the order that proposal leaves the file in (the transcriber's
when it stands). Its `items` hold one entry per word governed by a bare
`@s`, in file order:

```json
{"line":16,"word":"desafortunadamente","scope":"word",
 "transcriber":{"utterance":{"status":"resolved_tier_scoped","code":"cat"},
                "resolution":"resolved","code":"spa","judgement":"agrees"},
 "proposed":{"utterance":{"status":"resolved_tier_scoped","code":"cat"},
             "resolution":"resolved","code":"eng","judgement":"contradicted"},
 "detector":{"reading":"read","detected":{"language":"spa"},"confidence":0.95}}
```

- `scope` is `word` for `word@s` and `span` for a word inside `<...> [@s]`.
- `transcriber` and `proposed` give the utterance's language under that
  order (`resolved_default` for the first code, `resolved_tier_scoped` for
  a precode), then what the word resolves to: `"resolution": "resolved"`
  with its `code` and the `judgement` of the detector's reading against it
  (`agrees`, `contradicted`, or `unjudged` with the `reason`), or
  `"resolution": "unresolved"` when that order leaves it no language
  (E248).
- `detector` is what the detector read, whatever the word is labelled
  with: `read` with the language and confidence (a judgement needs 0.9),
  or `not_judged` with the reason; most single words are `too_short`.

A file whose declaration gives the detector fewer than two languages is
`"status": "abstained"` with the `reason`, and no word is read.

## Recording an order decision

Once a person has decided a file's order, they record it as one
`order_decision` line per transcript, copying `source` from the file's
`orders` or `shortcuts` record:

```json
{"type":"order_decision","file":"a.cha","source":"<digest>",
 "order":["eng","cat","spa"],"reason":"the untagged lines are English"}
```

`order` is the declared codes in the decided order and `reason` must not be
blank. `chatter experimental transform reorder-languages --decisions FILE`
then rewrites each file's `@Languages` line, and nothing else; a file
changed since it was assessed matches no record and is refused.

## Exit status

| Exit | Meaning |
| ---: | --- |
| 0 | Every file was audited, whatever was found |
| 1 | At least one file could not be audited (unreadable, parse errors, no usable `@Languages`); the others were still audited and reported |
| 2 | Invalid arguments |
| 3 | A tool fault: the parser failed, or a worker could not start or died |

## Limits

- The detector is the [`lingua`](https://crates.io/crates/lingua) library with
  the languages that appear in TalkBank declarations compiled in. It reads
  text, not speech: names, nonce words, babbling written in one orthography
  and heavily abbreviated transcripts all mislead it.
- The thresholds are conservative on purpose: a false alarm costs a person a
  review, while a missed file is caught by a later run after the thresholds
  are tuned. Short transcripts will often have no verdict.
- Languages the detector cannot tell apart well (Bosnian, Croatian and
  Serbian; Danish and Bokmal) count as one family for the undeclared-language
  check, so a Croatian file read as Bosnian is not flagged.
- Text in Han characters with little or no kana (under a fifth of its
  characters) is never taken for Japanese: the detector would otherwise
  read Mandarin as Japanese.
- The undeclared-language check reads only utterances long enough to be
  judged on their own. A file of babble and one-word answers has no
  language a detector can name, so it abstains as too short.
- A verdict is a reason to look at a transcript, never a repair. Fixing a
  reversed `@Languages` or a wrong precode is a separate, reviewed edit
  (`chatter experimental transform primary-language`, or
  `reorder-languages` with a person's order decisions, or
  `drop-redundant-precodes` with a precode vetting, or `tag-languages`
  with a person's reading decisions, or `tag-word-languages` with a
  person's word decisions).
- The command is experimental: its thresholds, verdict names and JSON shape
  may change.

See [Language Audit architecture](../../architecture/language-audit.md) for
how the checks are built.
