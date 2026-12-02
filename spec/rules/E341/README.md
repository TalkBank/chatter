# E341: Quotation follows with no quotation after it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E341/README.md)

The terminator `+"/.` says the quotation follows. Chatter reports E341 when the same speaker's next utterance does not begin with the quoted-utterance linker `+"`, or there is no next utterance.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- After `+"/.`, the same speaker's next utterance begins with `+"`; other speakers' turns in between do not count.

## Why

A quotation that is announced and never comes leaves the reader looking for the quoted words. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-quotation-follows-with-no-quotation-after-it.cha` | `+"/.` followed by the same speaker's ordinary speech | E341 line 7 |
| `a-quotation-follows-ending-the-file.cha` | `+"/.` in the file's last utterance | E341 line 6 |
| `a-quoted-line-follows-its-quotation-follows-terminator.cha` | `+"/.` followed by the same speaker's `+"` line | nothing |
| `quotation-follows-sequence-skips-another-speaker-and-ends-at.cha` | A quotation-follows sequence that skips another speaker and ends at ordinary speech | nothing |
| `quotation-follows-sequence-cannot-switch-to-a-quotation-prec.cha` | A quotation-follows sequence cannot switch to a quotation-precedes ending | E341 line 10 |
| `ca-quotation-follows-speech-does-not-require-an-ordinary-ter.cha` | CA quotation-follows speech does not require an ordinary terminator | nothing |
