# E546: Unsupported @ID socioeconomic value

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E546/README.md)

The seventh field of `@ID` gives ethnicity and socioeconomic status
(`White,MC`, or with a space, `White MC`), either part optional, or the
field may be empty. Chatter reports E546 when either part is not a
recognised value, or when the separator stands without the part it
separates.

## The rule

- Each part is a recognised ethnicity or socioeconomic code (`UC`, `MC`
  and the rest).
- The parts are separated by a comma or a space, and a separator has a
  part on each side.
- The field may be empty.

## Why

Analyses group speakers by these values across corpora, which works only
with one vocabulary and one shape. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK
rejects the unknown values (its error 144) and accepts the stray
separators; Chatter is stricter there.

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unsupported-value.cha` | `badses` | E546 line 5 |
| `unknown-ethnicity.cha` | `Unlisted,MC` | E546 line 5 |
| `unknown-ses.cha` | `White,ZZ` | E546 line 5 |
| `comma-without-ethnicity.cha` | `,MC` | E546 line 5 |
| `comma-without-ses.cha` | `White,` | E546 line 5 |
| `comma-alone.cha` | `,` | E546 line 5 |
| `ethnicity-and-ses.cha` | `White,UC` | nothing |
| `space-separator.cha` | `White MC` | nothing |
| `empty-field.cha` | The field empty | nothing |
