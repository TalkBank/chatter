# E257: Redundant explicit word language

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E257/README.md)

Chatter reports E257 on an explicit single-language word marker such as
`@s:eng` when removing it leaves the word in the same language. An enclosing
span supplies the inherited language first. Otherwise the utterance precode,
or the file default when there is no precode, supplies it.

## The rule

- Omit an explicit word marker when its inherited language already names
  the same language.
- Keep markers that change the language, and keep mixed or ambiguous markers.

## Why

A repetition makes a word look like a switch. When the language is already
active, check that the marker was intended and remove the repetition.
E255 covers a different case, where a genuine utterance-wide switch calls
for an utterance precode. Chatter enforces the explicit repetition rule
more strictly than CLAN CHECK.

CHAT manual:
[Single word language marker](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `word-repeats-file-language.cha` | One explicit marker repeats the default language | E257 line 6 |
| `word-repeats-utterance-language.cha` | One explicit marker repeats the utterance precode | E257 line 6 |
| `word-repeats-enclosing-span.cha` | The explicit span supplies the same language | E257 line 6 |
| `word-keeps-its-override-inside-span.cha` | The word really overrides the enclosing span | nothing |
| `a-local-language-switch.cha` | The word switches away from the active language | nothing |
| `all-markers-repeat-the-utterance-language.cha` | Each repetition is reported where it occurs | E257 line 6; E257 line 6 |
| `all-markers-repeat-the-file-language.cha` | Both markers repeat the default without an utterance precode | E257 line 6; E257 line 6 |
| `word-repeats-enclosing-shortcut.cha` | An enclosing shortcut resolves to the same language | E257 line 6 |
