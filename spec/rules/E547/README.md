# E547: Constant participant header out of order

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E547/README.md)

The headers that describe one participant for the whole session,
`@Birth of`, `@Birthplace of` and `@L1 of`, belong with the participant
table: directly after the `@ID` block. Chatter reports E547 when another
header comes between the `@ID` block and one of them.

## The rule

- `@Birth of`, `@Birthplace of` and `@L1 of` come directly after the `@ID`
  lines, one after another.
- No other header, whether a changeable one such as `@Comment` or `@Date`
  or another opening header such as `@Media`, may come between the `@ID`
  block and them.

## Why

These headers complete the description of each speaker that the `@ID` lines
begin. Keeping them in one block with the `@ID` lines means a reader, or a
program, finds everything about the speakers in one place. A common source
of this mistake is a tool that inserts a provenance `@Comment` straight
after the `@ID` block. This is Chatter's decision, and CLAN CHECK reports
the same mistake as its error 127 ("Header must follow @ID: or @Birth of or
@Birthplace of or @L1 of header").

CHAT manual:
[Birth Header](https://talkbank.org/0info/manuals/CHAT.html#Birth_Header),
[Birthplace Header](https://talkbank.org/0info/manuals/CHAT.html#Birthplace_Header),
[L1 Header](https://talkbank.org/0info/manuals/CHAT.html#L1_Header).

## Examples

Each file shows one thing. A file in `fixed/` has the same name as the
mistake it repairs and differs from it only by the repair.

| File | What it shows | Must report |
| --- | --- | --- |
| `comment-before-birth.cha` | A `@Comment` between the `@ID` block and `@Birth of CHI` | E547 line 7 |
| `fixed/comment-before-birth.cha` | `@Birth of CHI` moved above the comment | nothing |
| `media-between-id-and-l1.cha` | `@Media` between the `@ID` block and `@L1 of CHI` | E547 line 7 |
| `fixed/media-between-id-and-l1.cha` | `@L1 of CHI` moved above `@Media` | nothing |
