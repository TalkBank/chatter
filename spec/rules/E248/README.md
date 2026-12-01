# E248: Bare language shortcut in a tertiary-language utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E248/README.md)

The bare `@s` shortcut means the other of the first two languages in `@Languages`. Chatter reports E248 at a word with bare `@s` in an utterance whose precode switches it to a third or later language, where `@s` could mean either of the first two.

## The rule

- In an utterance switched to a tertiary language, a word from another language names its language explicitly (`@s:eng`).

## Why

Bare `@s` cannot say which of the first two languages it means once the utterance is in neither. CLAN CHECK rejects the file (its error 47). No legal control yet: the obvious repair, `ni3hao3@s:eng`, keeps tone digits in an English word (E220) and is a one-word switch better written as a precode (E255).

CHAT manual:
[Second Language Marker](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single), [Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bare-shortcut-in-a-precoded-utterance.cha` | A bare shortcut in an utterance switched to a tertiary language | E248 line 6 |
