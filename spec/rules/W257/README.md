# W257: Redundant explicit word language

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/W257/README.md)

Chatter warns with W257 on an explicit single-language word marker such as
`@s:eng` when removing it leaves the word in the same language. An enclosing
span supplies the inherited language first. Otherwise the utterance precode,
or the file default when there is no precode, supplies it.

## The rule

- Omit an explicit word marker when its inherited language already names
  the same language.
- Keep markers that change the language, and keep mixed or ambiguous markers.

## Why

A repetition makes a word look like a switch. It changes no word's
language, so the file stays valid; check that the marker was intended and
remove the repetition. W257 is a warning: it does not make the file
invalid, and CLAN CHECK accepts these files too (maintainer ruling
2026-12-04, with the precode case W780: "Redundant precodes is not an error
should be a warning"; it was the error E257 until then). E255 covers a
different case, where a genuine utterance-wide switch calls for an
utterance precode.

CHAT manual:
[Single word language marker](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `word-repeats-file-language.cha` | One explicit marker repeats the default language | W257 line 6 |
| `word-repeats-utterance-language.cha` | One explicit marker repeats the utterance precode | W257 line 6 |
| `word-repeats-enclosing-span.cha` | The explicit span supplies the same language | W257 line 6 |
| `word-keeps-its-override-inside-span.cha` | The word really overrides the enclosing span | nothing |
| `a-local-language-switch.cha` | The word switches away from the active language | nothing |
| `all-markers-repeat-the-utterance-language.cha` | Each repetition is reported where it occurs | W257 line 6; W257 line 6 |
| `all-markers-repeat-the-file-language.cha` | Both markers repeat the default without an utterance precode | W257 line 6; W257 line 6 |
| `word-repeats-enclosing-shortcut.cha` | An enclosing shortcut resolves to the same language | W257 line 6 |
