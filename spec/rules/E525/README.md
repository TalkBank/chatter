# E525: Unknown header

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E525/README.md)

CHAT has a fixed set of headers. Chatter reports E525 for a line that
begins with `@` but names none of them, including a known name with extra
letters on the end (`@Commentary`, `@DateExtra`): a header is recognised
by its whole name, never by a prefix. A known header with a value it does
not support is not unknown: it is reported by that header's own code, such
as E539 for `@Transcription`.

## The rule

- A header's name is one of CHAT's headers, spelled in full and exactly.
- A known header's unsupported value is its own code, never E525.
- `@Page` holds a page number; other content does not make a `@Page`
  header, and the line is unparsable (E316).

## Why

Each header has a meaning tools act on. An unknown one has none, and one
that only begins like a known name is most often a typing slip that would
otherwise be read as the header it resembles. By an existing maintainer ruling on header placement.
CLAN CHECK rejects the unknown names (its error 17, and 125 for the
`@Options` look-alike) and accepts `@Page` with text; Chatter is stricter
there.

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-header.cha` | `@UnknownHeader` | E525 line 6 |
| `thumbnail-header.cha` | `@Thumbnail`, not a CHAT header | E525 line 6 |
| `comment-with-extra-letters.cha` | `@Commentary`, not `@Comment` | E525 line 6 |
| `date-with-extra-letters.cha` | `@DateExtra`, not `@Date` | E525 line 6 |
| `options-with-extra-letters.cha` | `@OptionsExtra`, not `@Options` | E525 line 6 |
| `bg-with-extra-letters.cha` | `@BgExtra`, not `@Bg` | E525 line 6 |
| `page-without-number.cha` | `@Page` holding text instead of a number | E316 line 6 |
| `comment-header.cha` | `@Comment` | nothing |
| `a-phoaln-tier-after-a-header-without-its-separator.cha` | A `%phoaln` line after a header written without its separator | E316 line 7; E525 line 7 |
| `a-quote-inside-a-media-filename.cha` | A quotation mark inside the `@Media` file name | E525 line 6 |
| `a-bracket-before-the-tab-of-a-birth-header.cha` | `@Birth of CHI:[`: a bracket between the colon and the tab | E316 line 6; E525 line 6 |
| `a-header-indented-by-a-tab.cha` | An `@ID` header indented by a tab, read as a continuation of the line before | E316 line 5; E525 line 5; E342 line 6; E548 line 6 |
| `a-colon-inside-a-header-name.cha` | `@Lang:uages:`: a colon inside a header name | E316 line 3; E525 line 3; E504 end of file |
| `an-empty-option-between-commas.cha` | `@Options:` with an empty option between commas (`CA, , Nolign`) | E342 line 5; E525 line 5; E548 line 6 |
| `a-form-marker-before-the-tab-of-types.cha` | `@Types:@s` then a tab: a form marker between the colon and the tab | E316 line 6; E525 line 6 |
