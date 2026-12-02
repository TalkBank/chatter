# E702: Unparsable %mor item

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E702/README.md)

Each `%mor` item is a part of speech and a lemma joined by a pipe (`n|dog`), with optional features (`-PL`, `-Case=Acc`), compounds (`n|+n|cat+n|fish`) and clitics joined by `~`. Chatter reports E702 on a `%mor` line holding an item it cannot read: no pipe, a second pipe, an empty part of speech or lemma, a part of speech holding a character it cannot hold, a compound without its leading part of speech, a clitic joiner with nothing after it, a comma as a lemma, or features it cannot read. A feature is flat (`-Plur`, `-S1`) or keyed (`-Number=Plur`); a keyed feature's value is letters, with single commas between them (`Int,Rel`), and a keyed feature is the last feature of its word. In a lemma, a flat feature or a keyed value, a comma separates two nonempty parts. Both parsers report the table's codes: an item that does not lex (no pipe, a second pipe, a part of speech holding a character outside its class such as `no;un` or `n_x`) through the model's one constructor for an unlexed item, and a feature or a colon with an empty side (`n:`) through the model's admission of the lexed part. An item that opens with its pipe (`|we`) is E702 on both parsers; it was also E760 on the re2c parser until that code was retired into this one (2026-11-26), since one fault had two codes.

## The rule

- Every `%mor` item has a part of speech, a pipe and a lemma.
- A part of speech is ASCII letters and digits in nonempty parts joined by single colons (`noun`, `pro:sub`, `n:prop`, `L2`, `NOUN`): nothing else, so no `_`, `*`, `'`, `;`, `,`, whitespace, control character, non-ASCII letter (`nóun`) or emoji, and no colon with an empty side (`n:`, `n::x`, `:n`).
- Every feature has a value, after `=` when it has a key (`-Case=Nom`, never `-Case=`).
- A clitic after `~` is an item of the same form.
- A lemma does not start with a comma: CHAT writes the comma's item as `cm|cm`.
- A keyed feature has a key and a value of letters and commas (`Int,Rel`), and nothing follows it in its word; flat features may hold digits (`S1`) and come before it. A letter may carry combining marks, so a decomposed `Nóm` reads as the composed one does.
- A comma in a lemma, a flat feature or a keyed value has a nonempty part on each side: no doubled, leading or trailing comma.

## Why

An item that cannot be read has no part of speech or lemma for analyses to count, and it breaks the item-by-item alignment with the words of the utterance. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies, and CLAN CHECK rejects the same files (its errors 11, 65, 79, 80 and 87; 65 and 140 for the comma lemma). A keyed value with a digit (`Person=1`) or a second feature after a keyed one is a shape no generator writes, and reading it would mean guessing which feature was meant. A comma between two parts is how CHAT writes a multivalue (`Int,Rel`); a comma with nothing on one side records a part that is not there, and CHECK rejects the doubled and leading forms (its errors 80 and 140). A part of speech is a code from a closed tag set the analysis counts by (CLAN MOR codes, UD names), and every one in the CHAT manual is ASCII letters and digits with colons between subcategories, so that is the rule, stated as a positive class that both parsers and the model read; CHECK rejects a semicolon in one (its errors 80 and 140) and a colon with an empty side (its errors 65 and 11). A feature with no value records that a property was analysed and then says nothing about it. Chatter is stricter than CHECK on these points, which CHECK accepts: a part of speech holding any other character (`n_x`, `n*x`, `n'x`, `n/x`, `n^x`, `nóun`, an emoji, a no-break space), a keyed feature with nothing after `=` (`-Number=`), a keyed value that is only a comma (`-Number=,`), and a trailing comma in a keyed value (`-Number=Plur,`), a flat feature (`-Int,`) or a lemma (`a,`).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `item-without-a-pipe.cha` | `hello` with no part of speech | E702 line 7 |
| `pos-with-no-lemma.cha` | `co\|`, a pipe and no lemma | E702 line 7 |
| `empty-lemma-before-another-item.cha` | `v\|` before a well-formed item | E702 line 7 |
| `first-item-without-pos.cha` | `\|we v\|go`, a lemma with no part of speech | E702 line 7 |
| `later-item-without-pos.cha` | `\|home` as the last item | E702 line 7 |
| `pos-on-every-item-control.cha` | `pro\|we v\|go` | nothing |
| `item-without-pos-on-a-continuation.cha` | `\|go` on a continuation line of `%mor` | E316 line 7; E702 line 8 |
| `utf-8-lemma-control.cha` | `n\|café` | nothing |
| `utf-8-lemma-without-pos.cha` | `\|café` | E702 line 7 |
| `second-pipe-in-an-item.cha` | `n\|cat\|fish` | E702 line 7 |
| `compound-without-its-leading-pos.cha` | `n\|cat+n\|fish` | E702 line 7 |
| `single-lemma-control.cha` | `n\|catfish` | nothing |
| `repeated-clitics-control.cha` | An item with two clitics, `we'd've` | nothing |
| `host-lemma-missing.cha` | The host of the two clitics has no lemma | E702 line 15 |
| `first-post-clitic-lemma-missing.cha` | The first clitic has no lemma | E702 line 15 |
| `second-post-clitic-pos-missing.cha` | The second clitic has no part of speech | E702 line 15 |
| `extra-pipe-in-the-second-post-clitic.cha` | A second pipe inside the second clitic | E702 line 15 |
| `trailing-tilde.cha` | A clitic joiner with nothing after it | E702 line 15 |
| `keyed-value-with-a-digit.cha` | `noun\|dog-Person=1`, a digit in a keyed value | E702 line 7 |
| `keyed-value-ending-in-a-digit.cha` | `noun\|dog-X=a1` | E702 line 7 |
| `two-keyed-features.cha` | `verb\|have-Mood=Ind-Polarity=Pos` | E702 line 7 |
| `flat-feature-after-a-keyed-one.cha` | `noun\|dog-Number=Sing-Plur` | E702 line 7 |
| `keyed-feature-after-a-keyed-one.cha` | `noun\|dog-Case=Nom-Number=Plur` | E702 line 7 |
| `comma-as-a-lemma.cha` | `punct\|,`, a comma as the lemma | E702 line 7 |
| `comma-lemma-written-as-cm-control.cha` | The comma written `cm\|cm` | nothing |
| `flat-feature-control.cha` | `noun\|dog-Plur` | nothing |
| `short-flat-feature-control.cha` | `noun\|dog-PL` | nothing |
| `flat-feature-with-a-digit-control.cha` | `pron\|I-S1`, a digit in a flat feature | nothing |
| `two-flat-features-control.cha` | `noun\|dog-Nom-Plur` | nothing |
| `keyed-feature-control.cha` | `noun\|dog-Case=Nom` | nothing |
| `keyed-number-control.cha` | `noun\|dog-Number=Plur` | nothing |
| `keyed-multivalue-control.cha` | `pron\|which-PronType=Int,Rel` | nothing |
| `unlisted-keyed-feature-control.cha` | `noun\|dog-Foo=Bar`, a key no list names | nothing |
| `flat-then-keyed-feature-control.cha` | `noun\|dog-Plur-Number=Sing`, a keyed feature last | nothing |
| `doubled-comma-in-a-keyed-value.cha` | `pron\|which-PronType=Int,,Rel` | E702 line 7 |
| `leading-comma-in-a-keyed-value.cha` | `noun\|dog-Case=,Nom` | E702 line 7 |
| `trailing-comma-in-a-keyed-value.cha` | `noun\|dog-Number=Plur,`, which CHECK accepts | E702 line 7 |
| `keyed-value-of-only-a-comma.cha` | `noun\|dog-Number=,`, which CHECK accepts | E702 line 7 |
| `doubled-comma-in-a-flat-feature.cha` | `pron\|which-Int,,Rel` | E702 line 7 |
| `leading-comma-in-a-flat-feature.cha` | `pron\|which-,Int` | E702 line 7 |
| `trailing-comma-in-a-flat-feature.cha` | `pron\|which-Int,`, which CHECK accepts | E702 line 7 |
| `doubled-comma-in-a-lemma.cha` | `noun\|a,,b` | E702 line 7 |
| `lemma-ending-in-a-comma.cha` | `noun\|a,`, which CHECK accepts | E702 line 7 |
| `refused-feature-against-the-terminator.cha` | `noun\|dog-Person=1.`, also with no space before the terminator | E702 line 7 |
| `comma-inside-a-lemma-control.cha` | `noun\|a,b` | nothing |
| `flat-multivalue-control.cha` | `pron\|which-Int,Rel` | nothing |
| `non-ascii-keyed-value-control.cha` | `noun\|dog-Case=Nóm` | nothing |
| `decomposed-letter-in-a-keyed-value-control.cha` | `Nóm` written as `o` and a combining acute | nothing |
| `semicolon-inside-a-pos.cha` | `no;un\|dog-Plur` | E702 line 7 |
| `pos-ending-in-a-semicolon.cha` | `noun;\|dog-Plur` | E702 line 7 |
| `semicolon-in-a-pos-subcategory.cha` | `pro:sub;x\|I` | E702 line 7 |
| `no-break-space-inside-a-pos.cha` | `no` U+00A0 `un\|dog-Plur`, which CHECK accepts | E702 line 7 |
| `verb-pos-control.cha` | `verb\|run` | nothing |
| `pos-subcategory-control.cha` | `pro:sub\|I`, a subcategory after a colon | nothing |
| `proper-noun-subcategory-control.cha` | `n:prop\|Mary` | nothing |
| `uppercase-ud-pos-control.cha` | `NOUN\|dog-Plur`, a UD-style tag | nothing |
| `a-feature-with-no-content.cha` | `n\|dog-Num=`, which CHECK accepts | E702 line 7 |
| `host-and-clitic-flat-features-control.cha` | `it's` with flat features on the host and the clitic | nothing |
| `host-and-clitic-keyed-features-control.cha` | `it's` with keyed features on the host and the clitic | nothing |
| `host-keyed-value-missing.cha` | The host's keyed value missing | E702 line 7 |
| `post-clitic-keyed-value-missing.cha` | The clitic's keyed value missing | E702 line 7 |
| `both-keyed-values-missing.cha` | Both values missing | E702 line 7 |
| `empty-host-feature-value.cha` | The host's keyed value missing, before two clitics | E702 line 15 |
| `empty-second-post-clitic-feature.cha` | The second clitic's keyed value missing | E702 line 15 |
| `both-second-post-clitic-features-empty.cha` | Two keyed features of the second clitic, both empty | E702 line 15 |
| `empty-multivalue-feature.cha` | `PronType=` where `Int,Rel` belongs | E702 line 15 |
| `pos-ending-in-a-colon.cha` | `n:\|dog`, a colon with no subcategory after it | E702 line 7 |
| `doubled-colon-in-a-pos.cha` | `n::x\|dog`, an empty subcategory | E702 line 7 |
| `pos-starting-with-a-colon.cha` | `:n\|dog`, a colon with no head before it | E702 line 7 |
| `underscore-in-a-pos.cha` | `n_x\|dog`, which CHECK accepts | E702 line 7 |
| `asterisk-in-a-pos.cha` | `n*x\|dog`, which CHECK accepts | E702 line 7 |
| `non-ascii-letter-in-a-pos.cha` | `nóun\|dog`, which CHECK accepts | E702 line 7 |
| `emoji-in-a-pos.cha` | an emoji inside a part of speech | E702 line 7 |
| `a-space-before-the-tab-of-a-mor-tier.cha` | `%mor: ` with a space before its tab | E316 line 7; E702 line 7 |
| `a-wor-tier-label-without-its-percent-sign.cha` | A continuation line written `wor:` with no `%` | E316 line 8; E702 line 9 |
