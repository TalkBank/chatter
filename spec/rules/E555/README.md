# E555: More than two open gem ranges

**Last modified:** 2026-12-01 15:53 EST

Up to two `@Bg` ranges may be open at once. One may nest inside
another, or the two can cross and close in opening order. An opening
while two or more ranges are already open is E555. Its diagnostic
points back to two still-open beginnings when their locations are known.
Each matching `@Eg` still frees its own range.

CHECK accepts the excessive openings. Chatter enforces the two-range
limit from the [CHAT manual's gem discussion](https://talkbank.org/0info/manuals/CHAT.html#Eg_Header).
Review the indicated boundaries to decide which range should move.

| File | What it shows | Must report |
| --- | --- | --- |
| `third-gem-is-outside-the-limit.cha` | Two different openings each exceed the limit. After two matching closes, a later opening stays within it. | E555 line 10; E555 line 13 |
| `two-crossing-gems-can-close-and-reopen.cha` | Closing the earlier label makes room before the later label ends. | nothing |
