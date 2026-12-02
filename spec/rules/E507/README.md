# E507: Empty @Languages header

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E507/README.md)

`@Languages` lists the transcript's languages as ISO 639-3 codes,
separated by commas. Chatter reports E507 when the header is present but
names no language: nothing after its tab, or only spaces or tabs.

## The rule

- `@Languages` names at least one language code.
- Spaces or tabs alone are not a language.
- `@Languages:` with no tab after the colon is not a header line at all,
  and is reported as an unparsable line (E316).

## Why

`@Languages` decides which language every word is in. An empty one leaves
every word without a language, so nothing downstream (morphology, language
checks) can work. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter), and CLAN CHECK rejects the
same headers (its errors 122, 123 and 132).

CHAT manual:
[Languages Header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `languages-without-tab.cha` | `@Languages:` with nothing after the colon, not even a tab | E316 line 3 |
| `tab-and-nothing.cha` | `@Languages:` followed by a tab and nothing | E507 line 3 |
| `spaces-only.cha` | `@Languages:` followed by a tab and spaces | E507 line 3 |
| `tab-only.cha` | `@Languages:` followed by two tabs | E507 line 3 |
| `one-language.cha` | One language declared | nothing |
| `two-languages.cha` | Two languages separated by a comma | nothing |
| `a-language-code-of-one-letter.cha` | `@Languages:` with a one-letter code (`ita, f`) | E316 line 3; E320 line 3; E507 line 3 |
| `a-form-marker-in-place-of-a-language.cha` | `@Languages:` with `@sng` in place of a code | E316 line 3; E320 line 3; E507 line 3; E763 line 6 |
