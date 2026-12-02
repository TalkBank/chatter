# E543: Header out of order

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E543/README.md)

A CHAT file opens with a fixed sequence of headers, so that every program
reading it finds the language and the speakers before anything that uses
them. Chatter reports E543 when that order is broken.

## The rule

- After `@UTF8`, the first three headers are `@Begin`, `@Languages` and
  `@Participants`, in that order. Nothing comes between them, not even a
  `@Comment`.
- The other opening headers (`@Options`, the `@ID` lines, headers about one
  participant such as `@Birth of CHI`, and `@Media`) come before the first
  utterance.
- Headers that describe a stretch of the recording, such as `@Date`,
  `@Tape Location` and `@Time Start`, may also appear between utterances.
- Where `@Media` sits among the opening headers is not checked.
- The hidden headers `@PID`, `@Font`, `@Window` and `@Color words` come
  before `@Begin`, after `@UTF8`.

E543 is reported once, at the first header out of place.

A file can break this rule and another at once. Writing `@Participants`
before `@Languages` also leaves `@Languages` between `@Participants` and the
first `@ID`, which E548 reports. Both statements are true and moving
`@Languages` back fixes both, so both are reported and both are claimed
(maintainer ruling, 2026-11-24).

## Why

`@Languages` and `@Participants` say how to read everything after them:
which language each word is in, and who each speaker code is. A reader,
human or program, should never meet a speaker or a participant's `@ID`
before learning who the participants are. Requiring the order also gives
every TalkBank file the same opening, which is what lets people skim a
transcript and lets tools stop reading after the preamble.

By an existing maintainer ruling on header placement. CLAN CHECK enforces the same opening slots
under its own numbers: CHECK 77 when a different header holds the second
slot, and CHECK 61 when the third slot lacks `@Participants`. CHECK accepts a hidden header after `@Begin`; Chatter is stricter there,
because the manual places the hidden headers before `@Begin`, where the
editors that write them read them. Tree-sitter's grammar admits a hidden header
only before `@Begin`, so after it Tree-sitter reads the line as an unknown
header (E525) or an unreadable line (E316); the re2c parser reads the header
and the placement rule reports E543.

CHAT manual:
[Initial Headers](https://talkbank.org/0info/manuals/CHAT.html#Initial_Headers),
[Constant Headers](https://talkbank.org/0info/manuals/CHAT.html#Constant_Headers).

## Examples

Each file shows one thing. A file in `fixed/` has the same name as the
mistake it repairs and differs from it only by the repair.

| File | What it shows | Must report |
| --- | --- | --- |
| `id-before-participants.cha` | An `@ID` line written before `@Participants` | E543 line 4 |
| `fixed/id-before-participants.cha` | `@Participants` moved above the `@ID` | nothing |
| `participants-before-languages.cha` | `@Participants` and `@Languages` swapped, which also leaves `@Languages` between `@Participants` and the first `@ID` | E543 line 3; E548 line 5 |
| `fixed/participants-before-languages.cha` | `@Languages` moved above `@Participants` | nothing |
| `options-before-participants.cha` | `@Options` written where `@Participants` belongs | E543 line 4 |
| `fixed/options-before-participants.cha` | `@Participants` moved above `@Options`, which may then sit before the `@ID` lines | nothing |
| `comment-before-languages.cha` | A `@Comment` between `@Begin` and `@Languages` | E543 line 3 |
| `fixed/comment-before-languages.cha` | The comment moved after the `@ID` | nothing |
| `media-after-first-utterance.cha` | `@Media` written after the first utterance | E543 line 7 |
| `fixed/media-after-first-utterance.cha` | `@Media` moved above the utterance | nothing |
| `headers-between-utterances.cha` | `@Tape Location`, `@Time Start` and `@Date` between utterances | nothing |
| `participant-headers-before-media.cha` | A header about one participant, `@Media` and `@Location` before the first utterance, and `@Date` later | nothing |
| `media-after-other-opening-headers.cha` | `@Media` after a `@Comment` and a `@Date`, still before the first utterance | nothing |
| `pid-after-begin.cha` | `@PID` written after `@Begin` | E525 line 6 |
| `fixed/pid-after-begin.cha` | `@PID` moved above `@Begin` | nothing |
| `font-after-begin.cha` | `@Font` written after `@Begin` | E525 line 6 |
| `fixed/font-after-begin.cha` | `@Font` moved above `@Begin` | nothing |
| `font-before-utf8.cha` | `@Font` written above `@UTF8`, which is the first line of a file (CHECK accepts it; Chatter is stricter; re2c reports E543) | E316 line 1 |
| `window-after-begin.cha` | `@Window` written after `@Begin` | E525 line 6 |
| `fixed/window-after-begin.cha` | `@Window` moved above `@Begin` | nothing |
| `color-words-after-begin.cha` | `@Color words` written after `@Begin` | E316 line 6 |
| `fixed/color-words-after-begin.cha` | `@Color words` moved above `@Begin` | nothing |
