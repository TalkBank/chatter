# E342: Missing required element

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E342/README.md)

Chatter reports E342 where the grammar requires an element and the text has none: a group with no annotation after it, a group or scope whose only word was deleted, a suffix with no word body, an empty `%mor` lemma or feature value, an omission marker with no word, or two utterances or headers joined on one line without the line break between them. The parser keeps what it read and does not invent the missing element. Some of these shapes are reported as unparsable content (E316) instead, and they sit here beside their controls.

## The rule

- Every element the grammar requires is present: a group's annotation, a word in each group and scope, a word body before each suffix, a value in each `%mor` slot, and a line break between tiers.

## Why

A required element that is missing leaves the construct without its meaning, and recovering it would fabricate content. CLAN CHECK rejects most of these files and accepts the suffix shapes and the deleted media status; Chatter is stricter there.

CHAT manual:
[Group Scopes](https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-joined-utterance-before-a-flattened-final-tier-still-needs.cha` | A joined utterance before a flattened final tier still needs its own line break | E342 line 6; E502 end of file |
| `a-language-suffix-has-an-actual-base-word.cha` | A language suffix has an actual base word | nothing |
| `a-language-suffix-with-no-word.cha` | A language suffix with no word | E342 line 6 |
| `a-media-status-supplies-the-field-introduced-by-its-comma.cha` | A media status supplies the field introduced by its comma | nothing |
| `a-replacement-of-a-bare-omission-marker.cha` | A replacement of a bare omission marker `0` | E342 line 6; E390 line 6 |
| `a-written-comment-continuation-remains-content.cha` | A written comment continuation remains content | nothing |
| `an-angle-group-with-no-annotation.cha` | An angle group with no annotation after it | E342 line 6; E342 line 6 |
| `an-annotated-inner-scope-inside-a-phonological-group.cha` | An annotated inner scope inside a phonological group | nothing |
| `an-annotated-inner-scope-inside-a-sign-group.cha` | An annotated inner scope inside a sign group | nothing |
| `an-empty-comment-header-cannot-invent-a-continuation.cha` | An empty comment header cannot invent a continuation | E553 line 6; E756 line 8 |
| `an-empty-mor-feature-value-reaches-the-mor-feature-value-slo.cha` | An empty %mor feature value reaches the mor_feature_value slot | E342 line 7; E316 line 7 |
| `an-empty-mor-lemma-before-a-clitic-reaches-the-mor-lemma-slo.cha` | An empty %mor lemma before a clitic reaches the mor_lemma slot | E342 line 7; E316 line 7 |
| `delete-only-the-inner-annotation-inside-a-phonological-group.cha` | Delete only the inner annotation inside a phonological group | E342 line 6; E342 line 6 |
| `delete-only-the-inner-annotation-inside-a-quotation.cha` | Delete only the inner annotation inside a quotation | E342 line 6; E342 line 6 |
| `delete-only-the-inner-annotation-inside-a-sign-group.cha` | Delete only the inner annotation inside a sign group | E342 line 6; E342 line 6 |
| `delete-only-the-inner-scope-annotation.cha` | Delete only the inner scope annotation | E316 line 6 |
| `delete-the-only-word-inside-a-retraced-group.cha` | Delete the only word inside a retraced group | E342 line 6 |
| `delete-the-only-word-inside-an-explained-group.cha` | Delete the only word inside an explained group | E342 line 6 |
| `deleting-the-media-status-retains-its-introducing-separator.cha` | Deleting the media status retains its introducing separator | E316 line 6; E525 line 6 |
| `each-nested-scope-has-its-own-annotation.cha` | Each nested scope has its own annotation | nothing |
| `explained-group-with-content.cha` | Explained group with content | nothing |
| `form-suffix-without-a-word-body.cha` | Form suffix without a word body | E316 line 6 |
| `language-suffix-without-a-word-body.cha` | Language suffix without a word body | E342 line 6 |
| `omitted-word-with-form-suffix.cha` | Omitted word with form suffix | nothing |
| `omitted-word-with-language-suffix.cha` | Omitted word with language suffix | nothing |
| `omitted-word-with-pos-suffix.cha` | Omitted word with POS suffix | nothing |
| `pos-suffix-without-a-word-body.cha` | POS suffix without a word body | E316 line 6 |
| `retraced-group-with-content.cha` | Retraced group with content | nothing |
| `standalone-action-with-explanation.cha` | Standalone action with explanation | nothing |
| `two-headers-joined-on-one-line.cha` | Two headers joined on one line | E342 line 2 |
| `two-utterances-joined-on-one-line.cha` | Two utterances joined on one line | E342 line 7 |
| `an-annotated-inner-scope-inside-a-quotation.cha` | An annotated angle group closing a quotation | nothing |
| `an-unclosed-quotation-mark-after-a-word.cha` | An opening quotation mark after the last word, never closed | E342 line 7 |
| `an-event-inside-a-bottom-overlap.cha` | An event inside a bottom overlap (`⌊hi&=⌋`) | E342 line 7 |
| `a-bottom-overlap-after-a-freecode-in-an-unclosed-group.cha` | A bottom overlap marker after a freecode inside an unclosed phonological group | E342 line 6 |
| `a-nonvocal-end-glued-to-a-bottom-overlap.cha` | `&}n=⌊rying`: a nonvocal end glued to a bottom overlap marker | E342 line 6 |
| `a-phonological-group-opened-at-a-word-end.cha` | `≈ and the‹ .`: a CA mark alone, then a phonological group opened at the end of a word | E342 line 7 |
