# E303: Header without its tab

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E303/README.md)

A header's label, with its colon, is followed by exactly one tab and then its value. Chatter reports a header with no tab there, or a space or no-break space in its place, as E303 or as an unparsable line (E316), and an unrecognised label as E525.

## The rule

- A header's colon is followed by one tab.

## Why

The tab is what separates a header's label from its value; without it the line reads as some other label. This is Chatter's decision. CLAN CHECK rejects most of these files (its errors 3, 4, 17 and 132) and accepts the bare colon; Chatter is stricter there.

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-multiword-free-text-header-with-its-required-tab.cha` | A multiword free-text header with its required TAB | nothing |
| `a-multiword-header-name-with-its-required-tab.cha` | A multiword header name with its required TAB | nothing |
| `a-nonbreaking-space-cannot-replace-the-header-tab.cha` | A nonbreaking space cannot replace the header TAB | E316 line 6 |
| `a-single-tab-after-the-colon.cha` | A single TAB after the colon | nothing |
| `colon-at-the-end-of-the-line.cha` | Deleting the separator and value leaves the colon at end of line | E303 line 6; E525 line 6 |
| `delete-only-the-tab-after-a-multiword-header-name.cha` | Delete only the TAB after a multiword header name | E303 line 6 |
| `deleting-the-colon-does-not-make-the-retained-tab-missing.cha` | Deleting the colon does not make the retained TAB missing | E316 line 6 |
| `deleting-the-tab-in-a-multiword-free-text-header.cha` | Deleting the TAB in a multiword free-text header | E316 line 6 |
| `nothing-between-the-colon-and-the-value.cha` | Nothing between the colon and the value | E316 line 6 |
| `space-after-the-colon.cha` | A space after the header colon | E316 line 6 |
