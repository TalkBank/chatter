# E519: Invalid language code

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E519/README.md)

Every language code in a transcript is an ISO 639-3 code: three letters
the language registry knows (`eng`, `spa`, `fra`). Chatter reports E519
for a code it does not know, wherever it appears: in `@Languages`, in
`@ID`, in `@L1 of`, or in a word or span language marker (`@s:qzz`,
including each part of `@s:spa+qzz` and `@s:qzz&fra`). It also reports
E519 for an `@ID` language that `@Languages` does not declare.

## The rule

- Every language code is a three-letter ISO 639-3 code.
- An `@ID` language is one `@Languages` declares.
- A real code in a word or span language marker need not be declared.

## Why

Language codes drive morphology, search and language statistics, so an
unknown one silently drops words from all of them, and a two-letter form
like `en` is a different standard that CHAT does not use. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK rejects most of the same codes (its errors
120, 121 and 122) and accepts the unknown `@L1 of` code and two of the
unknown word markers; Chatter is stricter there.

CHAT manual:
[Languages Header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-code-in-languages.cha` | `@Languages: xxx` | E519 line 3 |
| `two-letter-code.cha` | `en`, not the three-letter `eng` | E519 line 3 |
| `id-language-not-declared.cha` | `@ID` language `eng` with only `fra` declared | E519 line 5 |
| `id-language-without-participants.cha` | A language still needs to be declared when the roster is missing. The same source also has independent missing-declaration and undeclared-speaker findings. | E519 line 4; E522 line 4; E522 line 5; E504 end of file |
| `word-instead-of-code-in-id.cha` | `@ID` languages `english,spa` | E519 line 5 |
| `l1-of-unknown-code.cha` | `@L1 of CHI: qzz` | E519 line 6 |
| `word-switch-unknown-code.cha` | `hi@s:qzz` | E519 line 6 |
| `span-switch-unknown-code.cha` | An explicit code-switch span with unknown `qzz` | E519 line 6 |
| `mixed-word-unknown-code.cha` | `hola@s:spa+qzz` | E519 line 6 |
| `ambiguous-word-first-unknown.cha` | `hola@s:qzz&fra` | E519 line 6 |
| `ambiguous-word-second-unknown.cha` | `hola@s:spa&qzz` | E519 line 6 |
| `two-unknown-codes-in-an-ambiguous-marker.cha` | Both alternatives name unknown languages and each is reported | E519 line 6; E519 line 6 |
| `empty-items-in-id-list.cha` | `,eng,,spa,`: real codes among empty items | E510 line 5 |
| `three-letter-code.cha` | `eng` | nothing |
| `undetermined-and-east-nyala.cha` | `und` is an explicit undetermined language and `nle` is the registered code for East Nyala. CHECK 121 rejects `nle` in its current table. | nothing |
| `id-language-declared.cha` | `@ID` language `fra`, declared | nothing |
| `id-language-among-several.cha` | `@ID` language `eng`, among two declared | nothing |
| `two-id-languages-no-space.cha` | `@ID` languages `eng,spa` | nothing |
| `word-switch-real-code.cha` | `hola@s:spa`, a real code not declared | nothing |
| `mixed-word-real-codes.cha` | `hola@s:spa+fra` | nothing |
| `ambiguous-word-real-codes.cha` | `hola@s:spa&fra` | nothing |
| `an-id-language-broken-by-a-line-break.cha` | An `@ID` whose language `nld` is split by a line break with no continuation tab | E316 line 6; E519 line 6 |

`spec/notation/code-switching/undeclared-span-language.cha` is the valid
control: its explicit span code is real, though not declared.
