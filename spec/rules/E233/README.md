# E233: Empty compound part

**Last modified:** 2026-12-14 05:51 EST

A compound marker `+`, linkage `_`, or clitic boundary `~` joins written
components. E233 flags an empty or disallowed component. When a word
starts with a compound marker, the empty first part reports E232.

## The rule

- A linkage can include a wholly omitted component, such as `how_(about)`
  or `out_(of_here)`. A partly uttered linkage retains at least one
  pronounced contribution across the whole expression. A fully omitted
  linkage is written `0how_about`.
- Every component beside a compound or clitic join requires pronounced
  material. Spoken text and CA repetition count. A structural mark alone
  leaves an empty component.
- Each side of `_` must touch lexical material or the outer edge of a
  shortening. A suffix dash, apostrophe, quotation mark, or the inner
  edge of a shortening cannot stand at the join.

## Why

The linkage is the unit of partial omission. This preserves both the full
lexical expression and which components were wholly omitted. CHECK agrees
on the valid omitted-component examples and rejects missing components.
It also accepts an entirely parenthesized linkage. Chatter reports E209
in standard CHAT when the entire ordinary linkage is unspoken.

CHAT manual:
[Compounds and Linkages](https://talkbank.org/0info/manuals/CHAT.html#Compounds_and_Linkages).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `two-adjacent-compound-markers.cha` | Two adjacent compound markers | E233 line 6 |
| `a-trailing-compound-marker-has-no-right-hand-part.cha` | A trailing compound marker has no right-hand part | E233 line 6 |
| `removing-the-trailing-marker-leaves-an-ordinary-word.cha` | Removing the trailing marker leaves an ordinary word | nothing |
| `a-compound-with-material-on-both-sides-is-legal.cha` | A compound with material on both sides | nothing |
| `stress-introduces-a-nonempty-middle-compound-part.cha` | Stress introduces a nonempty middle compound part | nothing |
| `deleting-the-middle-lexical-part-leaves-stress-between-joins.cha` | Deleting the middle lexical part leaves stress between joins | E233 line 6 |
| `stress-introduces-a-nonempty-final-compound-part.cha` | Stress introduces a nonempty final compound part | nothing |
| `deleting-the-final-lexical-part-leaves-stress-after-the-join.cha` | Deleting the final lexical part leaves stress after the join | E233 line 6; E245 line 6 |
| `a-part-made-only-of-a-slash-is-no-compound-part.cha` | A part made only of a slash is no compound part | E233 line 6; E243 line 6 |
| `an-underscore-opening-a-word.cha` | `_the_Tramp`: an underscore opening a word | E233 line 6 |
| `an-underscore-closing-a-word.cha` | `Lady_and_`: an underscore closing a word | E233 line 6 |
| `an-underscore-standing-alone.cha` | `_` alone between two words: a join with no word, so no spoken material (E245) | E245 line 6 |
| `two-underscores-in-a-row.cha` | `Lady_and__the_Tramp`: two underscores in a row | E233 line 6 |
| `underscores-joining-the-parts-of-a-name-control.cha` | `Lady_and_the_Tramp` | nothing |
| `an-omitted-sound-alone-before-an-underscore.cha` | `(be)_cause`: the part before the `_` is wholly omitted, with speech elsewhere in the linkage | nothing |
| `an-omitted-sound-alone-after-an-underscore.cha` | `be_(cause)`: the part after the `_` is wholly omitted, with speech elsewhere in the linkage | nothing |
| `an-omitted-sound-with-spoken-material-beside-an-underscore-control.cha` | `(a)b_c`: a part with an omitted and a spoken sound | nothing |
| `an-underscore-before-a-suffix.cha` | `Hong_Kong_-s`: an underscore before a suffix | E233 line 6 |
| `a-suffix-after-the-whole-word-control.cha` | `Hong_Kong-s`: the suffix follows the whole word | nothing |
| `an-underscore-after-a-suffix-dash.cha` | `jack_-in_box`: a dash just after an underscore | E233 line 6 |
| `an-underscore-before-an-apostrophe.cha` | `Santa_Claus_'s`: an underscore before an apostrophe | E233 line 6 |
| `an-apostrophe-after-the-whole-word-control.cha` | `Santa_Claus's`: the apostrophe follows the last part | nothing |
| `an-underscore-before-a-clitic-boundary.cha` | `how_~about`: an underscore before a clitic boundary | E233 line 6 |
| `an-underscore-closing-a-shortening.cha` | `(be_)cause`: an underscore at a shortening's end | E233 line 6 |
| `an-underscore-opening-a-shortening.cha` | `be(_c)ause`: an underscore at a shortening's start | E233 line 6 |
| `an-underscore-inside-a-shortening-leaves-an-omitted-part.cha` | `(a_b)c`: the `_` inside the shortening leaves `a` a wholly omitted part, with speech elsewhere in the linkage | nothing |
| `an-underscore-inside-a-shortening-between-spoken-parts-control.cha` | `a(b_c)d`: an underscore inside a shortening, spoken material in both parts | nothing |
| `a-trailing-clitic-boundary.cha` | `le~`: a clitic boundary closing a word (D8; CHECK error 65) | E233 line 6 |
| `two-clitic-boundaries-in-a-row.cha` | `le~~ha`: two clitic boundaries in a row (D8; CHECK error 65) | E233 line 6 |
| `a-compound-marker-before-a-clitic-boundary.cha` | `a+~b`: a compound marker just before a clitic boundary (D8; CHECK error 67) | E233 line 6 |
| `a-clitic-boundary-before-a-compound-marker.cha` | `a~+b`: a clitic boundary just before a compound marker (D8; CHECK error 65) | E233 line 6 |
| `a-clitic-boundary-closing-a-linkage.cha` | `a_b~`: a clitic boundary after the last part of a linkage (D8; CHECK error 65) | E233 line 6 |
| `an-omitted-sound-alone-after-a-clitic-boundary.cha` | `le~(ha)`: the part after the `~` is only an omitted sound (D8; CHECK accepts) | E233 line 6 |
| `stress-alone-after-a-clitic-boundary.cha` | `le~ˈ`: the part after the `~` holds only a stress mark (D8; CHECK accepts) | E233 line 6; E245 line 6 |
| `a-clitic-boundary-between-two-parts-control.cha` | `le~ha`: a clitic boundary between two parts | nothing |
| `a-malformed-precode-after-linkers.cha` | Linkers before a precode in capitals (`[- ZHO]`) and a word ending in a broken compound | E233 line 7; E316 line 7 |
| `an-underscore-beside-inner-shortening-edges.cha` | `go(_ing)now` and `right(a_)way`: a linkage touches the inside of a shortening despite spoken material on both sides | E233 line 6; E233 line 7 |
| `an-underscore-beside-outer-shortening-edges.cha` | `go(ing)_now` and `right_(a)way`: a linkage can touch the outside of a shortening when both parts contain spoken material | nothing |
| `linked-omission-with-multiple-components.cha` | A linkage with two omitted components and a fully omitted linkage marked with `0` | nothing |
| `a-plus-terminator-written-twice-after-a-filler.cha` | `+...` glued into a `+/.` after a filler | E233 line 6; E782 line 6 |
