# E718: %sin has fewer items than the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E718/README.md)

`%sin` gives the gesture or sign accompanying each word, one item per word. Chatter reports E718 at the utterance when `%sin` has fewer items than it has words.

## The rule

- `%sin` has one item per word; an action (`0`) counts as an item, and a sign group (`〔bar baz〕`) as one item.

## Why

Each gesture is aligned with its word; a missing one misaligns the rest. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Sign Tier](https://talkbank.org/0info/manuals/CHAT.html#Sign_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `sin-missing-a-word.cha` | Three words, two `%sin` items | E718 line 6 |
| `actions-and-sign-group-one-missing.cha` | Actions and a sign group, one item missing | E718 line 6 |
| `one-token-per-word.cha` | One `%sin` item per word | nothing |
| `actions-and-sign-group.cha` | Actions and a sign group, each one item | nothing |
