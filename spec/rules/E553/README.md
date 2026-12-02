# E553: Empty header content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E553/README.md)

A header written with a colon says it carries content. Chatter reports
E553 when it carries none: nothing after its tab, or only spaces. This is
one rule for every such header, including the ones before `@Begin`
(`@PID`, `@Font`, `@Window`, `@Color words`) and the gem headers. To mark
a gem without a label, use the bare form with no colon (`@Bg`, `@Eg`).
`@Languages`, `@Participants` and `@ID` have their own codes for an
empty declaration (E507, E506, E510 and the rest).

## The rule

- A header written with a colon has content after its tab.
- A header that needs no content is written without the colon.
- A header name followed by a colon and no tab is not a header line at
  all (E525).

## Why

An empty header states nothing, and readers cannot tell an omission from
a value that was lost. By an existing maintainer ruling, recorded on 2026-12-02, an empty header is an error. CLAN CHECK rejects the
empty `@Media` (its error 114) and the empty `@G:` (error 2), and accepts
the other empty headers; Chatter is stricter there. A bare `@G` (no
colon) is awaiting a ruling, so it has no example here.

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-activities.cha` | `@Activities:` with nothing after the tab | E553 line 6 |
| `empty-bck.cha` | `@Bck:` with nothing after the tab | E553 line 6 |
| `empty-birth-of.cha` | `@Birth of CHI:` with nothing after the tab | E553 line 6 |
| `empty-birthplace-of.cha` | `@Birthplace of CHI:` with nothing after the tab | E553 line 6 |
| `empty-color-words.cha` | `@Color words:` with nothing after the tab | E553 line 2 |
| `empty-comment.cha` | `@Comment:` with nothing after the tab | E553 line 6 |
| `empty-date.cha` | `@Date:` with nothing after the tab | E553 line 6 |
| `empty-font.cha` | `@Font:` with nothing after the tab | E553 line 2 |
| `empty-gem-pair.cha` | `@Bg:` and `@Eg:` with colons and no labels | E553 line 6; E553 line 8 |
| `empty-l1-of.cha` | `@L1 of CHI:` with nothing after the tab | E553 line 6 |
| `empty-lazy-gem.cha` | `@G:` with nothing after the tab | E553 line 6 |
| `empty-location.cha` | `@Location:` with nothing after the tab | E553 line 6 |
| `empty-media.cha` | `@Media:` with nothing after the tab | E553 line 6 |
| `empty-number.cha` | `@Number:` with nothing after the tab | E553 line 6 |
| `empty-options.cha` | `@Options:` with nothing after the tab | E553 line 5 |
| `empty-page.cha` | `@Page:` with nothing after the tab | E553 line 6 |
| `empty-pid.cha` | `@PID:` with nothing after the tab | E553 line 2 |
| `empty-recording-quality.cha` | `@Recording Quality:` with nothing after the tab | E553 line 6 |
| `empty-room-layout.cha` | `@Room Layout:` with nothing after the tab | E553 line 6 |
| `empty-situation.cha` | `@Situation:` with nothing after the tab | E553 line 6 |
| `empty-t.cha` | `@T:` with nothing after the tab | E553 line 6 |
| `empty-tape-location.cha` | `@Tape Location:` with nothing after the tab | E553 line 6 |
| `empty-time-duration.cha` | `@Time Duration:` with nothing after the tab | E553 line 6 |
| `empty-time-start.cha` | `@Time Start:` with nothing after the tab | E553 line 6 |
| `empty-transcriber.cha` | `@Transcriber:` with nothing after the tab | E553 line 6 |
| `empty-transcription.cha` | `@Transcription:` with nothing after the tab | E553 line 6 |
| `empty-types.cha` | `@Types:` with nothing after the tab | E553 line 6 |
| `empty-videos.cha` | `@Videos:` with nothing after the tab | E553 line 6 |
| `empty-warning.cha` | `@Warning:` with nothing after the tab | E553 line 6 |
| `empty-window.cha` | `@Window:` with nothing after the tab | E553 line 2 |
| `media-spaces-only.cha` | `@Media:` followed by a tab and spaces | E553 line 6 |
| `media-without-tab.cha` | `@Media:` with no tab, so not a `@Media` line | E525 line 6 |
| `media-named.cha` | `@Media` with a name, a type and a status | nothing |
| `options-named.cha` | `@Options` naming an option | nothing |
| `date-given.cha` | `@Date` with a date | nothing |
| `birth-date-given.cha` | `@Birth of` with a date | nothing |
| `bare-gem-pair.cha` | `@Bg` and `@Eg` with no colon and no label | nothing |
| `labelled-gem-pair.cha` | `@Bg:` and `@Eg:` with a label | nothing |
