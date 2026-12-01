# E551: @Options header out of order

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E551/README.md)

`@Options` declares how the rest of the transcript is to be read: for
example `@Options: CA`, which turns on Conversation Analysis notation. When
present it comes directly after `@Participants`, before the `@ID` block, so
it is known before anything it affects. Chatter reports E551 when
`@Options` comes later.

## The rule

- `@Options`, when present, comes directly after `@Participants` and before
  the first `@ID`.
- `@Options` written before `@Participants` is a different mistake,
  reported as E543, so one misplaced header is never reported twice.

## Why

`@Options` changes what the transcript's lines mean, so a reader must meet
it first. This is Chatter's decision, and CLAN CHECK reports the same
mistake as its error 125 ("@Options header must immediately follow
@Participants: header").

CHAT manual:
[Options Header](https://talkbank.org/0info/manuals/CHAT.html#Options_Header).

## Examples

Each file shows one thing. A file in `fixed/` has the same name as the
mistake it repairs and differs from it only by the repair.

| File | What it shows | Must report |
| --- | --- | --- |
| `options-after-id.cha` | `@Options` written after the `@ID` block | E551 line 6 |
| `fixed/options-after-id.cha` | `@Options` moved between `@Participants` and the `@ID` block | nothing |
