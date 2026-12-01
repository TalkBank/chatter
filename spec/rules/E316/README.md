# E316: Unparsable content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E316/README.md)

Chatter reports E316 where part of a line cannot be read as CHAT: a bracket, marker, annotation, bullet, separator or tier label that does not form any construct the grammar knows. The parser keeps the text exactly as written, marks the stretch it could not read, and goes on with the rest of the line and the file; it never reconstructs a construct from a fragment, invents a word, or moves material to another tier. Where a more specific rule applies, that rule reports instead (as E342, E375 or E702 here), and several such cases are kept beside their controls.

## The rule

- Every part of every line is a construct the CHAT grammar defines.
- A stretch that is not is reported where it stands, and the surrounding content is still read and checked.

## Why

Text that is not CHAT has no meaning a program can rely on, and guessing what it was meant to be would put content in the transcript that the transcriber never wrote. Keeping the neighbors readable means one broken stretch does not hide every other finding in the file. CLAN CHECK rejects most of these files, often with a different error for each shape, and accepts 54 of the 133 invalid ones; Chatter is stricter there.

CHAT manual:
[File Format](https://talkbank.org/0info/manuals/CHAT.html#File_Format).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bare-filler-marker.cha` | A bare filler marker | E316 line 10 |
| `a-backslash-in-a-word.cha` | A backslash starting a word and inside one: it is not CHAT word text, so the word does not form (CHECK 48) | E316 line 6 |
| `fixed/a-backslash-in-a-word.cha` | The backslashes removed | nothing |
| `trailing-whitespace-after-utf8.cha` | `@UTF8 `: a space after a header with no content (CHECK accepts it; Chatter is stricter) | E316 line 1 |
| `trailing-whitespace-after-languages-control.cha` | `@Languages:\teng `: the grammar admits trailing whitespace after `@Languages` content | nothing |
| `trailing-whitespace-after-media-control.cha` | `@Media:` with trailing whitespace after its content, which the grammar admits | nothing |
| `trailing-whitespace-after-options-control.cha` | `@Options:\tCA `: the grammar admits trailing whitespace after `@Options` content | nothing |
| `letters-for-gra-index.cha` | A `%gra` item whose index is `abc`, not a number (CHECK accepts it; Chatter is stricter) | E316 line 8 |
| `a-blank-freecode-on-a-annotated-angle-group.cha` | A blank freecode on a annotated angle group | E316 line 6; E316 line 6 |
| `a-blank-freecode-on-a-main-tier.cha` | A blank freecode on a main tier | E316 line 6; E316 line 6 |
| `a-blank-freecode-on-a-phonological-group.cha` | A blank freecode on a phonological group | E316 line 6; E316 line 6 |
| `a-blank-freecode-on-a-quotation.cha` | A blank freecode on a quotation | E316 line 6; E316 line 6 |
| `a-nonempty-freecode-on-a-quotation.cha` | A nonempty freecode closing a quotation | nothing |
| `a-blank-freecode-on-a-sign-group.cha` | A blank freecode on a sign group | E316 line 6; E316 line 6 |
| `a-colon-after-begin-is-recovery-not-a-valid-header.cha` | A colon after Begin is recovery, not a valid header | E316 line 2 |
| `a-suffix-after-begin-is-recovery-not-a-valid-header.cha` | A suffix after Begin is recovery, not a valid header | E316 line 2 |
| `a-complete-inline-picture-reference.cha` | A complete inline picture reference | nothing |
| `a-continuation-cannot-add-a-second-types-triple.cha` | A continuation cannot add a second Types triple | E316 line 6; E525 line 6 |
| `a-filler-prefix-without-content.cha` | A filler prefix without content | E316 line 10 |
| `a-following-interposed-event-belongs-to-its-own-speaker.cha` | A following interposed event belongs to its own speaker | E316 line 7 |
| `a-gem-colon-followed-by-a-space-is-unparsable-not-a-labelled.cha` | A gem colon followed by a space is unparsable, not a labelled gem | E316 line 6; E525 line 6 |
| `a-glued-action-annotation-lacks-required-whitespace.cha` | A glued action annotation lacks required whitespace | E316 line 6 |
| `a-glued-event-annotation-lacks-required-whitespace.cha` | A glued event annotation lacks required whitespace | E316 line 6 |
| `a-glued-group-annotation-lacks-required-whitespace.cha` | A glued group annotation lacks required whitespace | E316 line 6 |
| `a-glued-replacement-lacks-required-whitespace.cha` | A glued replacement lacks required whitespace | E316 line 6; E316 line 6 |
| `a-glued-word-annotation-lacks-required-whitespace.cha` | A glued word annotation lacks required whitespace | E316 line 6 |
| `a-labelled-gem-is-a-gem-header.cha` | A labelled gem is a gem header | nothing |
| `a-media-bullet-cannot-replace-its-underscore-with-a-letter.cha` | A media bullet cannot replace its underscore with a letter | E316 line 7; E544 line 6 |
| `a-modifier-tone-letter-after-a-vowel.cha` | A modifier tone letter after a vowel | nothing |
| `a-mor-word-with-no-part-of-speech.cha` | A `%mor` word with no part of speech | E702 line 7; E316 line 7 |
| `a-nonempty-date-value-still-requires-its-tier-separator.cha` | A nonempty date value still requires its tier separator | E316 line 7 |
| `a-nonempty-freecode-on-a-annotated-angle-group.cha` | A nonempty freecode on a annotated angle group | nothing |
| `a-nonempty-freecode-on-a-main-tier.cha` | A nonempty freecode on a main tier | nothing |
| `a-nonempty-freecode-on-a-phonological-group.cha` | A nonempty freecode on a phonological group | nothing |
| `a-nonempty-freecode-on-a-sign-group.cha` | A nonempty freecode on a sign group | nothing |
| `a-nonempty-language-value-still-requires-its-tier-separator.cha` | A nonempty language value still requires its tier separator | E316 line 3; E316 line 3 |
| `a-nonempty-media-value-still-requires-its-tier-separator.cha` | A nonempty media value still requires its tier separator | E316 line 6 |
| `a-nonword-event-keeps-its-source-after-a-damaged-interposed.cha` | A nonword event keeps its source after a damaged interposed word | E316 line 7 |
| `a-nonword-prefix-without-content.cha` | A nonword prefix without content | E316 line 10 |
| `a-page-number-with-a-letter-after-it-is-unparsable-not-the-n.cha` | A page number with a letter after it is unparsable, not the number before it | E316 line 6; E525 line 6 |
| `a-pause-remains-a-separate-item-after-a-damaged-interposed-w.cha` | A pause remains a separate item after a damaged interposed word | E316 line 7 |
| `a-retrace-marker-cannot-be-glued-to-its-preceding-group.cha` | A retrace marker cannot be glued to its preceding group | E316 line 6 |
| `a-second-bullet-cannot-replace-the-first.cha` | A second bullet cannot replace the first | E316 line 7; E316 line 7 |
| `a-second-tab-where-a-page-number-belongs-is-extra-whitespace.cha` | A second tab where a page number belongs is extra whitespace, so the header is empty | E553 line 6 |
| `a-space-separates-a-group-from-its-retrace-marker.cha` | A space separates a group from its retrace marker | nothing |
| `a-speaker-label-with-no-colon.cha` | A speaker label with no colon | E316 line 6 |
| `a-word-after-the-final-terminator.cha` | A word after the final terminator | E316 line 18 |
| `a-word-cannot-carry-two-replacements.cha` | A word cannot carry two replacements | E316 line 6 |
| `action-accepts-a-scoped-annotation.cha` | Action accepts a scoped annotation | nothing |
| `action-explanation-is-not-timing-content.cha` | Action explanation is not timing content | E316 line 8; E316 line 8; E544 line 6 |
| `admitted-body-and-ending-control.cha` | Admitted body and ending control | nothing |
| `admitted-whole-file-control.cha` | Admitted whole-file control | nothing |
| `alder-replace-one-word-with-a-bare-marker.cha` | alder: replace one word with a bare marker | E316 line 10 |
| `alder-unclosed-replacement-before-the-ending.cha` | alder: unclosed replacement before the ending | E316 line 10 |
| `an-angle-bracketed-mor-lemma-with-a-clitic.cha` | An angle-bracketed `%mor` lemma with a clitic | E702 line 7; E316 line 7 |
| `an-angle-bracketed-mor-lemma.cha` | An angle-bracketed `%mor` lemma | E702 line 7; E316 line 7 |
| `an-empty-slot-between-option-separators-requires-recovery.cha` | An empty slot between option separators requires recovery | E316 line 5; E548 line 6; E525 line 5 |
| `an-incomplete-marker-inside-an-annotated-group.cha` | An incomplete marker inside an annotated group | E316 line 12 |
| `an-unclosed-phonology-bullet-remains-a-syntax-error.cha` | An unclosed phonology bullet remains a syntax error | E316 line 7; E316 line 7 |
| `an-undelimited-backward-timestamp-after-a-postcode.cha` | An undelimited backward timestamp after a postcode | E316 line 6 |
| `an-undelimited-timestamp-after-a-postcode.cha` | Undelimited timestamps after postcodes | E316 line 7; E316 line 8 |
| `bare-action-is-not-a-display-word.cha` | Bare action is not a display word | E316 line 8; E316 line 8; E544 line 6 |
| `bullet-after-separator-has-no-word.cha` | Bullet after separator has no word | E316 line 7; E316 line 7 |
| `ca-alignment-spaces-after-the-separator.cha` | CA alignment spaces after the separator | nothing |
| `ca-delimiters-and-pitch-markers-without-lexical-material.cha` | CA delimiters and pitch markers without lexical material | E316 line 6 |
| `ca-healthy-structured-precode.cha` | CA healthy structured precode | nothing |
| `ca-malformed-or-hostless-precode-position-142.cha` | CA malformed or hostless precode position "[/]" | E316 line 11 |
| `ca-malformed-or-hostless-precode-position-z-ho.cha` | CA malformed or hostless precode position "[- z ho]" | E316 line 11 |
| `ca-malformed-or-hostless-precode-position-zho.cha` | CA malformed or hostless precode position "[- ZHO]" | E316 line 11 |
| `ca-malformed-or-hostless-precode-position.cha` | CA malformed or hostless precode position "[- ]" | E316 line 11 |
| `ca-pitch-marker-is-not-a-word-timing-separator.cha` | CA pitch marker is not a word timing separator | E316 line 7; E316 line 7 |
| `clitic-marker-without-lexical-material.cha` | Clitic marker without lexical material | E316 line 6; E342 line 6 |
| `closed-media-syntax-in-com-text-is-read-as-text.cha` | Closed media syntax in com text is read as text | nothing |
| `closed-media-syntax-in-xnote-text-is-read-as-text.cha` | Closed media syntax in xnote text is read as text | nothing |
| `complete-speaker-delimiter-control.cha` | Complete speaker delimiter control | nothing |
| `consecutive-damaged-interposed-events-keep-separate-delimite.cha` | Consecutive damaged interposed events keep separate delimiters | E316 line 7; E316 line 7 |
| `delete-only-the-closing-picture-nak-delimiter.cha` | Delete only the closing picture NAK delimiter | E316 line 7 |
| `delete-only-the-closing-picture-quote.cha` | Delete only the closing picture quote | E316 line 7 |
| `delete-only-the-colon-while-retaining-the-required-tab.cha` | Delete only the colon while retaining the required tab | E316 line 6 |
| `delete-only-the-picture-filename.cha` | Delete only the picture filename | E316 line 7 |
| `delete-the-colon-only.cha` | Delete the colon only | E316 line 9 |
| `delete-the-speaker-only.cha` | Delete the speaker only | E316 line 9 |
| `delete-the-star-only.cha` | Delete the star only | E326 line 9 |
| `delete-the-tab-only.cha` | Delete the tab only | E316 line 9 |
| `duplicate-a-language-list-comma.cha` | Duplicate a language-list comma | E507 line 3; E507 line 3 |
| `duplicate-the-colon.cha` | Duplicate the colon | E316 line 9 |
| `empty-sign-tier-after-an-event.cha` | The sign tier needs an item even when the utterance has no sign positions | E316 line 7 |
| `empty-sign-group.cha` | A bracketed sign group needs a gesture or a no-gesture token | E316 line 7 |
| `equals-is-not-spoken-word-text.cha` | Equals is not spoken word text | E316 line 6 |
| `event-accepts-a-scoped-annotation.cha` | Event accepts a scoped annotation | nothing |
| `five-angle-brackets-around-a-word.cha` | Five angle brackets around a word | E316 line 6 |
| `fragment-prefix-and-clitic-marker-without-lexical-material.cha` | Fragment prefix and clitic marker without lexical material | E316 line 6 |
| `group-accepts-a-scoped-annotation.cha` | Group accepts a scoped annotation | nothing |
| `header-values-separated-by-tabs.cha` | Header values separated by tabs | nothing |
| `internal-whitespace-is-not-an-activity-atom.cha` | Internal whitespace is not an activity atom | E316 line 6; E525 line 6 |
| `interposed-speech-has-one-delimiter-before-its-word.cha` | Interposed speech has one delimiter before its word | E316 line 7 |
| `language-precode-after-action.cha` | Language precode after action | E316 line 6; E342 line 6 |
| `language-precode-after-annotated-group.cha` | Language precode after annotated group | E316 line 6 |
| `language-precode-after-event.cha` | Language precode after event | E316 line 6 |
| `language-precode-after-quotation.cha` | Language precode after quotation | E316 line 6 |
| `language-precode-after-word.cha` | Language precode after word | E316 line 6 |
| `language-precode-precedes-content.cha` | Language precode precedes content | nothing |
| `larch-replace-one-word-with-a-bare-marker.cha` | larch: replace one word with a bare marker | E316 line 16 |
| `larch-unclosed-replacement-before-the-ending.cha` | larch: unclosed replacement before the ending | E342 line 16 |
| `leading-bullet-has-no-word.cha` | Leading bullet has no word | E316 line 7; E316 line 7 |
| `left-arrow-cannot-extend-an-event.cha` | Left arrow cannot extend an event | E316 line 6 |
| `left-arrow-is-not-spoken-word-text.cha` | Left arrow is not spoken word text | E316 line 6 |
| `lower-left-arrow-cannot-extend-an-event.cha` | Lower-left arrow cannot extend an event | E316 line 6 |
| `lower-left-arrow-is-not-spoken-word-text.cha` | Lower-left arrow is not spoken word text | E316 line 6 |
| `malformed-first-final-postcode.cha` | Malformed first final postcode | E316 line 18 |
| `malformed-media-syntax-in-com-text-is-marked-unreadable.cha` | Malformed media syntax in com text is marked unreadable | E316 line 7 |
| `malformed-media-syntax-in-com-text-leaves-morphology-alignme.cha` | Malformed media syntax in com text leaves morphology alignment judged | E316 line 8; E705 line 6 |
| `malformed-media-syntax-in-xmod-text-is-not-damage-to-model-p.cha` | Malformed media syntax in xmod text is not damage to model phonology | E316 line 8; E733 line 6; W111 line 8 |
| `malformed-media-syntax-in-xnote-text-is-marked-unreadable.cha` | Malformed media syntax in xnote text is marked unreadable | E316 line 7 |
| `malformed-terminal-bullet-syntax.cha` | Malformed terminal bullet syntax | E316 line 18 |
| `maple-replace-one-word-with-a-bare-marker.cha` | maple: replace one word with a bare marker | E316 line 12 |
| `maple-unclosed-replacement-before-the-ending.cha` | maple: unclosed replacement before the ending | E316 line 12 |
| `minute-multiplication-beyond-the-numeric-projection-boundary.cha` | Minute multiplication beyond the numeric projection boundary | nothing |
| `morphological-lemmas-and-nonempty-features.cha` | Morphological lemmas and nonempty features | nothing |
| `multilingual-metadata-with-unicode-situation-text.cha` | Multilingual metadata with Unicode situation text | nothing |
| `one-colon-introduces-a-contiguous-interposed-word.cha` | One colon introduces a contiguous interposed word | nothing |
| `one-second-beyond-the-numeric-projection-boundary-remains-re.cha` | One second beyond the numeric projection boundary remains readable CHAT | nothing |
| `optional-types-comma-whitespace-preserves-the-same-fields.cha` | Optional Types comma whitespace preserves the same fields | nothing |
| `ordinary-healthy-structured-precode.cha` | ordinary healthy structured precode | nothing |
| `ordinary-malformed-or-hostless-precode-position-137.cha` | ordinary malformed or hostless precode position "[/]" | E316 line 10 |
| `ordinary-malformed-or-hostless-precode-position-z-ho.cha` | ordinary malformed or hostless precode position "[- z ho]" | E316 line 10 |
| `ordinary-malformed-or-hostless-precode-position-zho.cha` | ordinary malformed or hostless precode position "[- ZHO]" | E316 line 10 |
| `ordinary-malformed-or-hostless-precode-position.cha` | ordinary malformed or hostless precode position "[- ]" | E316 line 10 |
| `ordinary-unicode-text-remains-legal.cha` | Ordinary Unicode text remains legal | nothing |
| `padding-inside-a-freecode-is-trimmed.cha` | Padding inside a freecode is trimmed | nothing |
| `partial-timing-control.cha` | Partial timing control | E752 line 7 |
| `pine-replace-one-word-with-a-bare-marker.cha` | pine: replace one word with a bare marker | E316 line 14 |
| `pine-unclosed-replacement-before-the-ending.cha` | pine: unclosed replacement before the ending | E316 line 14 |
| `pitch-marker-without-lexical-material.cha` | Pitch marker without lexical material | E316 line 6 |
| `postcode-before-terminator-after-action.cha` | Postcode before terminator after action | E316 line 6 |
| `postcode-before-terminator-after-annotated-group.cha` | Postcode before terminator after annotated group | E316 line 6 |
| `postcode-before-terminator-after-event.cha` | Postcode before terminator after event | E316 line 6 |
| `postcode-before-terminator-after-quotation.cha` | Postcode before terminator after quotation | E316 line 6 |
| `postcode-before-terminator-after-word.cha` | Postcode before terminator after word | E316 line 6 |
| `postcode-follows-the-terminator.cha` | Postcode follows the terminator | nothing |
| `punctuation-is-not-part-of-a-types-group-atom.cha` | Punctuation is not part of a Types group atom | E316 line 6; E525 line 6 |
| `quotation-accepts-a-scoped-annotation.cha` | Quotation accepts a scoped annotation | nothing |
| `removing-bullet-delimiters-leaves-bare-timestamps-after-the.cha` | Removing bullet delimiters leaves bare timestamps after the terminator | E316 line 8; E316 line 9; E544 line 7 |
| `removing-the-begin-suffix-repairs-the-document-boundary.cha` | Removing the Begin suffix repairs the document boundary | nothing |
| `replace-a-language-list-comma-with-a-semicolon.cha` | Replace a language-list comma with a semicolon | E320 line 3; E316 line 3; E507 line 3 |
| `replace-the-annotation-host-with-an-unmatched-bracket.cha` | Replace the annotation host with an unmatched bracket | E316 line 11; E342 line 11 |
| `replace-the-required-tab-with-a-space.cha` | Replace the required tab with a space | E316 line 9 |
| `replacement-cannot-attach-to-action.cha` | Replacement cannot attach to action | E316 line 6 |
| `replacement-cannot-attach-to-annotated-group.cha` | Replacement cannot attach to annotated group | E316 line 6 |
| `replacement-cannot-attach-to-event.cha` | Replacement cannot attach to event | E316 line 6 |
| `replacement-cannot-attach-to-quotation.cha` | Replacement cannot attach to quotation | E316 line 6 |
| `replacement-cannot-follow-a-scoped-word-annotation.cha` | Replacement cannot follow a scoped word annotation | E316 line 6 |
| `replacing-the-broken-bullet-with-a-phonology-item-repairs-th.cha` | Replacing the broken bullet with a phonology item repairs the tier | nothing |
| `restoring-the-media-bullet-underscore-repairs-its-syntax.cha` | Restoring the media bullet underscore repairs its syntax | nothing |
| `semicolon-is-not-a-word-timing-separator.cha` | Semicolon is not a word timing separator | E316 line 7; E316 line 7 |
| `space-after-a-dependent-tier-separator.cha` | Space after a dependent tier separator | nothing |
| `space-after-a-header-separator.cha` | Space after a header separator | nothing |
| `space-after-the-main-tier-separator.cha` | Space after the main tier separator | nothing |
| `space-inside-the-speaker-code.cha` | Space inside the speaker code | E316 line 9 |
| `a-tab-inside-an-id-field.cha` | A tab as the whole of an `@ID` field: a tab marks only the start of a line (re2c trimmed it to an empty field and accepted the header) | E316 line 5 |
| `a-tab-inside-a-participants-entry.cha` | A tab inside a participant's role | E320 line 4; E316 line 4; E316 line 4 |
| `a-damaged-tier-runs-on-to-a-line-without-a-tab.cha` | A damaged `%gra` whose next line starts with a bar, not a continuation tab: the tier is unparsable, not one line running into the next (Chatter reported a tool failure) | E316 line 8 |
| `a-phon-tier-label-with-a-trailing-comma.cha` | `%modsyl,:`, a label that is not `%modsyl` (re2c reported a tool failure) | E316 line 7 |
| `standalone-word-markers-control.cha` | Standalone word markers control | nothing |
| `superscript-tone-digits-one-two-and-three.cha` | Superscript tone digits one, two and three | nothing |
| `timed-pause-minute-field-exceeds-the-numeric-projection-rang.cha` | Timed pause minute field exceeds the numeric projection range | nothing |
| `timed-pause-projection-at-the-whole-seconds-model-boundary.cha` | Timed pause projection at the whole-seconds model boundary | nothing |
| `timed-pause-second-field-exceeds-the-numeric-projection-rang.cha` | Timed pause second field exceeds the numeric projection range | nothing |
| `trailing-space-on-mod.cha` | Trailing space on %mod | nothing |
| `trailing-space-on-pho.cha` | Trailing space on %pho | nothing |
| `trailing-space-on-sin.cha` | Trailing space on %sin | nothing |
| `triple-angle-brackets-around-an-explanation.cha` | Triple angle brackets around an explanation | E316 line 6 |
| `triple-braces-around-a-word.cha` | Triple braces around a word | E316 line 6 |
| `truncating-types-after-design-removes-the-required-activity.cha` | Truncating Types after design removes the required activity and group | E316 line 6; E525 line 6 |
| `unicode-free-text-cannot-extend-a-types-group-atom.cha` | Unicode free text cannot extend a Types group atom | E316 line 6; E525 line 6 |
| `upper-left-arrow-cannot-extend-an-event.cha` | Upper-left arrow cannot extend an event | E316 line 6 |
| `upper-left-arrow-is-not-spoken-word-text.cha` | Upper-left arrow is not spoken word text | E316 line 6 |
| `word-correction-is-not-timing-content.cha` | Word correction is not timing content | E316 line 8; E316 line 8; E544 line 6 |
| `word-error-annotation-is-not-timing-content.cha` | Word error annotation is not timing content | E316 line 8; E316 line 8; E544 line 6 |
| `word-explanation-is-not-timing-content.cha` | Word explanation is not timing content | E316 line 8; E316 line 8; E544 line 6 |
| `word-replacement-is-not-timing-content.cha` | Word replacement is not timing content | E316 line 8; E316 line 8; E544 line 6 |
| `word-replacement-precedes-its-scoped-annotation.cha` | Word replacement precedes its scoped annotation | nothing |
| `word-retrace-is-not-timing-content.cha` | Word retrace is not timing content | E316 line 8; E316 line 8; E544 line 6 |
| `a-replacement-with-no-host-and-no-close.cha` | A replacement opened before any word and never closed | E316 line 6 |
| `an-unclosed-replacement-mid-utterance.cha` | A replacement opened after a word and never closed | E316 line 6 |
| `a-closed-replacement.cha` | A closed replacement | nothing |
| `an-opening-bracket-inside-a-scoped-group.cha` | An opening bracket inside a scoped group | E316 line 6 |
| `an-unclosed-parenthesis-in-a-word.cha` | An unclosed parenthesis in a word | E316 line 6 |
| `balanced-parentheses-mark-a-noncompleted-word.cha` | Balanced parentheses mark a noncompleted word | nothing |
| `an-unclosed-parenthesis-inside-a-group.cha` | Unclosed parenthesis inside a group | E316 line 6 |
| `an-angle-bracket-inside-a-user-tier-label.cha` | `%x<a>note`, a tier label that is not a label (CHECK accepts it; Chatter is stricter) | E316 line 7 |
| `a-comma-inside-an-interposed-speaker-code.cha` | `‹&*M,OT:hello›`: a comma inside the other speaker's code | E316 line 7; E749 line 7 |
| `a-plus-before-a-language-precode.cha` | A stray `+` glued before a language precode after a linker | E316 line 7 |
| `a-tab-after-the-id-language.cha` | A tab after the language in `@ID` (Tree-sitter accepted it) | E316 line 5; E316 line 5 |
| `an-id-header-continued-at-a-field-edge.cha` | An `@ID` continued on a second line between two fields: the continuation pads the field as spaces do (re2c refused it) | nothing |
| `a-dependent-tier-prefix-before-a-speaker.cha` | `%*CHI:` (re2c opened a main tier inside the line and failed internally) | E316 line 7 |
| `a-structured-tier-begun-on-a-continuation-line.cha` | A `%mor` whose first item is on a continuation line, nothing after the tab (re2c accepted it; CLAN CHECK 31) | E316 line 7; E702 line 7 |
| `types-continued-before-a-comma.cha` | `@Types` carried onto a continuation line before a comma, padding as spaces are (re2c refused it) | nothing |
| `a-continuation-of-begin-opening-with-a-multibyte-character.cha` | A continuation line after `@Begin` whose first character is two bytes long (re2c crashed on it) | E316 line 2 |
| `a-comma-glued-before-a-sign-group.cha` | A `%sin` item list with a comma glued before a sign group (`,〔c d〕`) | E316 line 8 |
| `a-comma-inside-a-participant-role.cha` | `@Participants` with a comma inside a role (`MOT M,other`) | E316 line 4; E320 line 4 |
| `a-participants-list-beginning-with-a-comma.cha` | `@Participants:` whose list begins with a comma | E316 line 4 |
| `a-caret-for-a-gra-index.cha` | `%gra` with `^` in place of a word index | E316 line 6 |
| `a-quote-before-a-header-name.cha` | An apostrophe before `@Languages` | E326 line 4 |
| `a-header-name-run-into-its-value.cha` | `@Languageng,`: a header name run into its value with no colon | E316 line 4 |
| `a-repetition-count-before-a-bare-ampersand-word.cha` | `[x 2] &hey`: a repetition count before a word with a bare `&` | E316 line 6 |
| `a-continuation-line-with-no-line-to-continue.cha` | A tab-indented utterance after `@ID`, read as a continuation of it | E316 line 4; E504 end of file |
| `a-curly-quote-inside-a-wor-compound.cha` | `flower+“ose`: a curly quotation mark inside a `%wor` compound | E316 line 7 |
| `a-low-quotation-mark-after-a-form-marker-sign.cha` | `chirrup@‚o@b$n`: a low quotation mark after `@` inside a word, then a second form marker | E316 line 6 |
| `an-empty-event-before-postcodes-and-a-bullet.cha` | `hazel &= [+ fifth] [+ final]` and a bullet: an empty event and no terminator | E316 line 7 |
| `a-continuation-of-begin-in-a-file-with-no-end.cha` | A continuation line after `@Begin`, in a file with no `@End` | E316 line 1; E502 end of file |
| `a-mor-tier-of-bare-separators.cha` | `%mor:` holding only three bars, with no utterance above it and no `@End` | E316 line 6 |
| `a-dependent-tier-name-with-a-speaker-star.cha` | `%*pho:` (a speaker's `*` in a tier name) and `%phoaln`, in a file with no `@ID` | E522 line 4; E243 line 5; E308 line 5; E316 line 5; E522 line 5; E771 line 6 |
| `a-file-of-one-header-and-end.cha` | A file of `@Languages:` and `@End` only, with no `@UTF8` or `@Begin` | E316 line 2; E502 end of file; E503 end of file; E504 end of file |
| `an-id-header-missing-its-sex-field.cha` | An `@ID` written with its role in the sex field and too few fields; Tree-sitter refuses the `@ID` line, so both participants are then undeclared by an `@ID` | E316 line 5; E522 line 4 |
| `a-speaker-star-tier-under-no-utterance.cha` | `%*pho:` under the headers, with no utterance and no `@ID` | E522 line 4; E305 line 5; E308 line 5; E316 line 5; E522 line 5 |
| `an-utterance-continued-without-its-tab.cha` | `*CHI:` whose words are on the next line with no continuation tab, and `%phosyl` beside `%pho` | E316 line 6; E738 line 9 |
| `a-no-break-space-in-a-participant-code-and-an-empty-continuation.cha` | A no-break space inside the `@Participants` speaker code (between `C` and `HI`), then an empty continuation line before the role | E316 line 4 |
