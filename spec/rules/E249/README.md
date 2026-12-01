# E249: Language shortcut with no language to resolve to

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E249/README.md)

The bare `@s` shortcut means the other of the first two languages in `@Languages`. Chatter reports E249 at a word with bare `@s` when there is no second language to mean: `@Languages` lists one language, or none is declared. A precode naming an undeclared language is also an undeclared utterance language (E755).

## The rule

- A word with bare `@s` stands in a file whose `@Languages` declares at least two languages.

## Why

With one language declared, "the other language" names nothing. CLAN CHECK rejects the files whose declarations are broken (its errors 61, 77 and 152) and accepts a lone shortcut with one language; Chatter is stricter there.

CHAT manual:
[Second Language Marker](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single), [Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-shortcut-with-no-second-language.cha` | A shortcut with no second language declared | E249 line 6 |
| `bare-shortcuts-toggle-in-both-declared-language-contexts.cha` | Bare shortcuts toggle in both declared language contexts | nothing |
| `delete-the-language-declaration-from-the-bilingual-control.cha` | Delete the language declaration from the bilingual control | E504 end of file; E249 line 5; E249 line 6 |
| `remove-the-secondary-declaration-without-changing-the-shortc.cha` | Remove the secondary declaration without changing the shortcuts | E249 line 6; E249 line 7; E755 line 7 |
| `change-the-secondary-precode-to-an-undeclared-language.cha` | Change the secondary precode to an undeclared language | E249 line 7; E755 line 7 |
