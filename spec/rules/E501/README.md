# E501: Duplicate header

**Last modified:** 2026-12-03 05:28 EST

Some headers say one thing about the whole transcript and appear once:
`@Languages`, `@Participants`, `@Media` and the like. Chatter reports
E501 at the second occurrence, whether or not it repeats the first. Some
headers may repeat (`@Comment`). A second `@Begin`, a second `@End`, or
anything after `@End` is not a header that can be read at all, and is an
unparsable line (E316).

## The rule

- A once-only header appears once, even when a repeat says the same.
- `@Begin` and `@End` each appear once, and nothing follows `@End`.

## Why

Two declarations of the same fact can disagree, and nothing says which
holds; an identical repeat is a copy that will drift. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter); a roster split over two `@Participants` headers is refused by an existing ruling. CLAN CHECK rejects most of the same files (its errors 44, 53, 61
and 77, and 157 for the conflicting recording) and accepts a repeated
identical `@Media` and participants split over two `@Participants`
headers; Chatter is stricter there. CHECK V 18-Nov-2026 11:00 also accepts
the repeated `@UTF8`, `@Types` and `@Videos` examples below. A repeated
`@PID` is E501 by a maintainer ruling of 2026-12-03 (CHECK accepts it): a
file has one persistent identifier, and two leave which one identifies it
undecided.

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `second-utf8.cha` | Two `@UTF8` declarations before `@Begin` | E316 line 1 |
| `duplicate-begin.cha` | `@Begin` twice | E316 line 3 |
| `second-languages.cha` | `@Languages` twice | E501 line 4 |
| `languages-in-other-order.cha` | `@Languages` twice, the same codes in another order | E501 line 4 |
| `identical-pair-then-conflicting.cha` | Two identical `@Languages`, then a third that differs | E501 line 4 |
| `differently-spaced-duplicate.cha` | `@Languages` twice, spaced differently | E501 line 4 |
| `duplicate-with-continuation.cha` | `@Languages` twice, each continued onto a second line | E501 line 5 |
| `one-continued-language-declaration.cha` | One `@Languages` continued onto a second line | nothing |
| `second-media.cha` | `@Media` twice in an unlinked transcript | E501 line 7 |
| `second-media-timed.cha` | `@Media` twice in a timed transcript | E501 line 7 |
| `conflicting-media.cha` | Two `@Media` naming different recordings | E501 line 7 |
| `second-types.cha` | `@Types` twice, even with identical fields | E501 line 7 |
| `second-videos.cha` | `@Videos` twice, naming different views | E501 line 7 |
| `second-pid.cha` | `@PID` twice: a file has one persistent identifier (CHECK accepts it; Chatter is stricter) | E501 line 3 |
| `second-participants.cha` | `@Participants` twice, the same speaker in each (CHECK error 13) | E501 line 5 |
| `participants-split-over-two-headers.cha` | Two `@Participants` declaring different speakers: one header declares them all (CHECK accepts it; Chatter is stricter) | E501 line 5 |
| `second-end.cha` | A second `@End` after the completed file | E316 line 8 |
| `utterance-after-end.cha` | An utterance after `@End` | E316 line 7 |
| `duplicate-and-stray-bracket.cha` | `@Languages` twice, and an utterance with a stray `]` | E501 line 4; E316 line 7 |
| `stray-bracket.cha` | One `@Languages`, and an utterance with a stray `]` | E316 line 6 |
| `comments-may-repeat.cha` | `@Comment` twice | nothing |
| `one-bilingual-languages.cha` | One `@Languages` with two codes | nothing |
| `one-media-timed.cha` | One `@Media` in a timed transcript | nothing |

The single-header controls for `@Types`, `@Videos` and `@PID` are
`spec/notation/headers/custom-types.cha`,
`spec/notation/headers/more-headers.cha` and
`spec/notation/headers/pid.cha`.
