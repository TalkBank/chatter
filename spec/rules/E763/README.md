# E763: Prefix marker in a language that does not use it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E763/README.md)

A word ending in the prefix marker `#` is a bound prefix in a language that writes one (Hebrew `ha# kelev`). Chatter reports E763 on the utterance for such a word whose own language does not: the language of the word, from its `@s:` marker or its `[@s]` span, else the file's first language. With several candidate languages, one that uses the marker is enough. A file with no `@Languages` gives an unmarked word no language to judge.

## The rule

- A word ending in `#` is in a language that uses the prefix marker.

## Why

Elsewhere the marker is a stray character, usually a typo or a conversion leftover. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK accepts most of these files and rejects one for the marker inside a word (its error 48); Chatter is stricter.

CHAT manual:
[Separated Prefix](https://talkbank.org/0info/manuals/CHAT.html#Separated_Prefix).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `english-prefix.cha` | `sun#` in English | E763 line 6 |
| `english-marker-inside-a-word.cha` | `sun#shine` in English | E763 line 6 |
| `word-marked-english.cha` | `ha#@s:eng` | E763 line 6 |
| `english-span.cha` | `the dog#` inside an English span | E763 line 6 |
| `hebrew-span-control.cha` | `ha#` inside a Hebrew span | nothing |
| `hebrew-control.cha` | `ha# kelev` in Hebrew | nothing |
| `no-languages-header.cha` | The same with no `@Languages`: that error, and no E763 | E504 end of file |
| `word-marked-english-without-languages.cha` | `ha#@s:eng` with no `@Languages` | E763 line 5; E504 end of file |
| `hebrew-among-alternatives-control.cha` | `ha#@s:eng&heb` | nothing |
| `no-hebrew-among-alternatives.cha` | `ha#@s:eng&fra` | E763 line 6 |
