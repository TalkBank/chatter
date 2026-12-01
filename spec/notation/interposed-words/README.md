# Interposed words

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/interposed-words/README.md)

A listener often says something short, such as `mhm`, while another
speaker keeps the floor. CHAT records it inside the speaker's utterance,
where it was said, instead of breaking the utterance in two: `&*` and the
listener's speaker code, a colon, and the word.

## How to write them

The interposed word is an ordinary word: it may carry a prefix such as
`&-`, marks inside it such as lengthening, and a special form marker or
part-of-speech hint. It belongs to the other speaker, so it gets no item
on the speaker's `%mor`. The utterance's terminator stays the utterance's,
even written against the interposed word.

Every word prefix is allowed in an interposed word, the fragment prefix `&+`
included. CLAN CHECK accepts `&*INV:&-uh`, `&*INV:&~hmm`, `&*INV:0is` and a
fragment `&+sh` outside an interposition, but reports its errors 19 and 11
for `&*INV:&+sh`. That is an inconsistency in how CHECK handles `+` as a
delimiter inside the token, not a rule: the interposed word is an ordinary
word, and `&+sh` is an ordinary fragment. So Chatter accepts the form.

CHAT manual:
[Interposed Word](https://talkbank.org/0info/manuals/CHAT.html#Interposed_Word).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `back-channel.cha` | `&*MOT:mhm` in the middle of a child's sentence | nothing |
| `filler.cha` | `&*MOT:&-uh`: a filler as the interposed word | nothing |
| `nonword.cha` | `&*INV:&~hmm`: a nonword as the interposed word, with no suffix | nothing |
| `fragment.cha` | `&*INV:&+sh`: a phonological fragment as the interposed word (CLAN CHECK rejects it; see below) | nothing |
| `lengthened-interjection.cha` | `&*INV:a:nda@i` in Spanish: lengthening and a special form marker | nothing |
| `before-the-terminator.cha` | `&*INV:&~hmm@s:spa$n.`: three interposed words, the last with a language marker and a part-of-speech hint, and the period written against it | nothing |
