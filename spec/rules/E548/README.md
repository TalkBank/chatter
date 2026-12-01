# E548: @ID header out of order

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E548/README.md)

Each participant's `@ID` line describes a speaker named in
`@Participants`. CHAT keeps the `@ID` lines together, directly after
`@Participants`, so a reader finds every speaker's details in one block.
Chatter reports E548 when something else interrupts that block.

## The rule

- The first `@ID` comes directly after `@Participants`, or after the
  optional `@Options` that may sit between them.
- Each further `@ID` comes directly after the one before.
- Nothing else, not even a `@Comment`, may come between them. A header
  such as `@Comment` belongs after the `@ID` block.

An `@ID` written before `@Participants` is a different mistake, reported
as E543.

## Why

The `@ID` block is the transcript's table of speakers. Splitting it hides
part of the table among other headers and makes the preamble harder to read
and to check by eye. This is Chatter's decision, and CLAN CHECK reports the
same mistake as its error 126 ("@ID header must immediately follow
@Participants: or @Options header").

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

Each file shows one thing. A file in `fixed/` has the same name as the
mistake it repairs and differs from it only by the repair.

| File | What it shows | Must report |
| --- | --- | --- |
| `comment-between-participants-and-id.cha` | A `@Comment` between `@Participants` and the first `@ID` | E548 line 6 |
| `fixed/comment-between-participants-and-id.cha` | The comment moved after the `@ID` | nothing |
| `comment-between-two-ids.cha` | A `@Comment` between two `@ID` lines | E548 line 7 |
| `fixed/comment-between-two-ids.cha` | The comment moved after the `@ID` block | nothing |
