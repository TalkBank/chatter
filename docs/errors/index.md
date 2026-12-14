# CHAT Error Reference

Every error and warning code, in code order. Follow a code for its
description, its examples, and the CHAT rule it enforces.

Status: ✅ = active in the validator, 🔧 = active only when its rule option is enabled, ⏳ = documented but not yet enforced, ? = deprecated.

| Code | Name | Kind | Status |
|------|------|------|--------|
| [E001](E001.md) | Internal error | InternalFailure | ✅ |
| [E002](E002.md) | Test error | Invalidity | ✅ |
| [E003](E003.md) | Empty string | Invalidity | ⏳ |
| [E101](E101.md) | Invalid line format | Invalidity | ⏳ |
| [E202](E202.md) | Missing form type | Invalidity | ✅ |
| [E203](E203.md) | More than one form marker | Invalidity | ✅ |
| [E207](E207.md) | Unknown annotation | Invalidity | ✅ |
| [E209](E209.md) | Word with no spoken content | Invalidity | ✅ |
| [E212](E212.md) | Invalid word format | Invalidity | ✅ |
| [E220](E220.md) | Digits in a word | Invalidity | ✅ |
| [E230](E230.md) | Unbalanced CA delimiter | Invalidity | ✅ |
| [E231](E231.md) | Unbalanced shortening | Invalidity | ✅ |
| [E232](E232.md) | Compound marker with no first part | Invalidity | ✅ |
| [E233](E233.md) | Empty compound part | Invalidity | ✅ |
| [E241](E241.md) | Misspelled untranscribed marker | Invalidity | ✅ |
| [E242](E242.md) | Unbalanced quotation marks | Invalidity | ✅ |
| [E243](E243.md) | Illegal character in a word | Invalidity | ✅ |
| [E244](E244.md) | Consecutive stress marks | Invalidity | ✅ |
| [E245](E245.md) | Stress mark or word with no spoken material | Invalidity | ✅ |
| [E246](E246.md) | Lengthening with nothing spoken before it | Invalidity | ✅ |
| [E247](E247.md) | More than one primary stress | Invalidity | ✅ |
| [E248](E248.md) | Bare language shortcut in a tertiary-language utterance | Invalidity | ✅ |
| [E249](E249.md) | Language shortcut with no language to resolve to | Invalidity | ✅ |
| [E251](E251.md) | Empty word content text | Invalidity | ✅ |
| [E252](E252.md) | Syllable pause not between spoken material | Invalidity | ✅ |
| [E253](E253.md) | Word with no content | Invalidity | ✅ |
| [E255](E255.md) | Whole-utterance language switch written word by word | Invalidity | ✅ |
| [E256](E256.md) | Curly single quote in a word | Invalidity | ✅ |
| [E258](E258.md) | Consecutive commas | Invalidity | ✅ |
| [E259](E259.md) | Comma with no spoken word before it | Invalidity | ✅ |
| [E301](E301.md) | Main tier with no speaker code | Invalidity | ✅ |
| [E302](E302.md) | Speaker missing from the file's declarations | Invalidity | ✅ |
| [E303](E303.md) | Header without its tab | Invalidity | ✅ |
| [E304](E304.md) | Main tier with no speaker | Invalidity | ⏳ |
| [E305](E305.md) | Utterance without a terminator | Invalidity | ✅ |
| [E306](E306.md) | Utterance with no content | Invalidity | ✅ |
| [E307](E307.md) | Invalid speaker code | Invalidity | ✅ |
| [E308](E308.md) | Speaker not in @Participants | Invalidity | ✅ |
| [E309](E309.md) | Unexpected syntax | Invalidity | ✅ |
| [E310](E310.md) | Parse failure (reserved) | Invalidity | ⏳ |
| [E314](E314.md) | Incomplete annotation | Invalidity | ✅ |
| [E315](E315.md) | Control character | Invalidity | ✅ |
| [E316](E316.md) | Unparsable content | Invalidity | ✅ |
| [E319](E319.md) | Unparsable line | Invalidity | ✅ |
| [E320](E320.md) | Unparsable header | Invalidity | ✅ |
| [E321](E321.md) | Unparsable utterance | Invalidity | ✅ |
| [E322](E322.md) | Speaker without its colon | Invalidity | ⏳ |
| [E323](E323.md) | Missing colon after the speaker | Invalidity | ⏳ |
| [E324](E324.md) | Unrecognised content | Invalidity | ✅ |
| [E325](E325.md) | Unexpected line | Invalidity | ⏳ |
| [E326](E326.md) | Line not starting in column one | Invalidity | ✅ |
| [E330](E330.md) | Tree traversal error (unreachable) | Invalidity | ✅ |
| [E331](E331.md) | Unexpected node | Invalidity | ✅ |
| [E340](E340.md) | Unknown base content | Invalidity | ✅ |
| [E341](E341.md) | Quotation follows with no quotation after it | Invalidity | 🔧 |
| [E342](E342.md) | Missing required element | Invalidity | ✅ |
| [E344](E344.md) | Quotation precedes with no quotation before it | Invalidity | 🔧 |
| [E347](E347.md) | Indexed overlap with no partner | Invalidity | ✅ |
| [E348](E348.md) | Stray overlap end | Invalidity | ✅ |
| [E351](E351.md) | Self-completion with no earlier turn | Invalidity | 🔧 |
| [E352](E352.md) | Self-completion without an interruption | Invalidity | 🔧 |
| [E353](E353.md) | Other-completion with no earlier turn | Invalidity | 🔧 |
| [E355](E355.md) | Other-completion of the same speaker | Invalidity | 🔧 |
| [E356](E356.md) | Underline begin without an end | Invalidity | ✅ |
| [E357](E357.md) | Underline end without a begin | Invalidity | ✅ |
| [E358](E358.md) | Long feature never closed | Invalidity | ✅ |
| [E359](E359.md) | Long feature end without a begin | Invalidity | ✅ |
| [E360](E360.md) | Invalid media bullet | Invalidity | ✅ |
| [E361](E361.md) | Invalid timestamp | Invalidity | ⏳ |
| [E362](E362.md) | Bullet timing runs backwards | Invalidity | ✅ |
| [E363](E363.md) | Postcode without content | Invalidity | ✅ |
| [E364](E364.md) | Malformed word content | Invalidity | ⏳ |
| [E365](E365.md) | Malformed tier content | Invalidity | ⏳ |
| [E367](E367.md) | Nonvocal never closed | Invalidity | ✅ |
| [E368](E368.md) | Nonvocal end without a begin | Invalidity | ✅ |
| [E370](E370.md) | Structural order on the main tier | Invalidity | ✅ |
| [E371](E371.md) | Pause inside a phonological group | Invalidity | ✅ |
| [E373](E373.md) | Overlap index out of range | Invalidity | ✅ |
| [E375](E375.md) | Scoped annotation that cannot be read | Invalidity | ✅ |
| [E376](E376.md) | Empty replacement | Invalidity | ✅ |
| [E377](E377.md) | Retrace of a retrace marker alone | Invalidity | ✅ |
| [E378](E378.md) | Retrace of no words | Invalidity | ✅ |
| [E382](E382.md) | `%mor` parse error | Invalidity | ⏳ |
| [E387](E387.md) | Replacement on a fragment | Invalidity | ✅ |
| [E388](E388.md) | Replacement on a nonword | Invalidity | ✅ |
| [E389](E389.md) | Replacement on a filler | Invalidity | ✅ |
| [E390](E390.md) | Replacement holding an omitted word | Invalidity | ✅ |
| [E391](E391.md) | Replacement holding untranscribed material | Invalidity | ✅ |
| [E401](E401.md) | Two dependent tiers of one kind | Invalidity | ✅ |
| [E404](E404.md) | Dependent tier with no utterance | Invalidity | ✅ |
| [E501](E501.md) | Duplicate header | Invalidity | ✅ |
| [E502](E502.md) | Missing @End | Invalidity | ✅ |
| [E503](E503.md) | Missing @UTF8 | Invalidity | ✅ |
| [E504](E504.md) | Missing required header | Invalidity | ✅ |
| [E505](E505.md) | Invalid @ID format | Invalidity | ✅ |
| [E506](E506.md) | Empty @Participants header | Invalidity | ✅ |
| [E507](E507.md) | Empty @Languages header | Invalidity | ✅ |
| [E510](E510.md) | Empty language in @ID | Invalidity | ✅ |
| [E511](E511.md) | Empty speaker field in @ID | Invalidity | ✅ |
| [E512](E512.md) | Empty participant code in @Participants | Invalidity | ✅ |
| [E513](E513.md) | Participant entry without a role | Invalidity | ✅ |
| [E514](E514.md) | Empty corpus field in @ID | Invalidity | ✅ |
| [E515](E515.md) | Empty role field in @ID | Invalidity | ✅ |
| [E517](E517.md) | Invalid @ID age | Invalidity | ✅ |
| [E518](E518.md) | Invalid @Date | Invalidity | ✅ |
| [E519](E519.md) | Invalid language code | Invalidity | ✅ |
| [E522](E522.md) | Speaker not defined in @Participants | Invalidity | ✅ |
| [E523](E523.md) | @ID for an undeclared participant | Invalidity | ✅ |
| [E524](E524.md) | A participant header for an undeclared speaker | Invalidity | ✅ |
| [E525](E525.md) | Unknown header | Invalidity | ✅ |
| [E526](E526.md) | @Bg without a matching @Eg | Invalidity | ✅ |
| [E527](E527.md) | @Eg without a matching @Bg | Invalidity | ✅ |
| [E528](E528.md) | Gem begin and end labels differ | Invalidity | ✅ |
| [E529](E529.md) | Gem nested inside a gem of the same label | Invalidity | ✅ |
| [E530](E530.md) | Lazy gem inside a gem scope | Invalidity | ✅ |
| [E531](E531.md) | @Media names a different file | Invalidity | ✅ |
| [E532](E532.md) | Invalid participant role | Invalidity | ✅ |
| [E534](E534.md) | Unsupported @Options value | Invalidity | ✅ |
| [E535](E535.md) | Unsupported @Media type | Invalidity | ✅ |
| [E536](E536.md) | Unsupported @Media status | Invalidity | ✅ |
| [E537](E537.md) | Unsupported @Number value | Invalidity | ✅ |
| [E538](E538.md) | Unsupported @Recording Quality value | Invalidity | ✅ |
| [E539](E539.md) | Unsupported @Transcription value | Invalidity | ✅ |
| [E540](E540.md) | Invalid @Time Duration | Invalidity | ✅ |
| [E541](E541.md) | Invalid @Time Start | Invalidity | ✅ |
| [E542](E542.md) | Unsupported sex in @ID | Invalidity | ✅ |
| [E543](E543.md) | Header out of order | Invalidity | ✅ |
| [E544](E544.md) | Linked media without timing | Invalidity | ✅ |
| [E545](E545.md) | Invalid @Birth of date | Invalidity | ✅ |
| [E546](E546.md) | Unsupported @ID socioeconomic value | Invalidity | ✅ |
| [E547](E547.md) | Constant participant header out of order | Invalidity | ✅ |
| [E548](E548.md) | @ID header out of order | Invalidity | ✅ |
| [E549](E549.md) | A participant declared twice | Invalidity | ✅ |
| [E550](E550.md) | Trailing comma in @Participants | Invalidity | ✅ |
| [E551](E551.md) | @Options header out of order | Invalidity | ✅ |
| [E552](E552.md) | Timing bullets in an unlinked transcript | Invalidity | ✅ |
| [E553](E553.md) | Empty header content | Invalidity | ✅ |
| [E554](E554.md) | Participant entry with extra words | Invalidity | ✅ |
| [E555](E555.md) | More than two open gem ranges | Invalidity | ✅ |
| [E556](E556.md) | A bracket in a free-text header | Invalidity | ✅ |
| [E600](E600.md) | Header fragment not parsed | Invalidity | ✅ |
| [E601](E601.md) | Invalid dependent tier content | Invalidity | ✅ |
| [E602](E602.md) | Malformed dependent tier line | Invalidity | ✅ |
| [E603](E603.md) | Invalid %tim tier | Invalidity | ✅ |
| [E604](E604.md) | %gra without %mor | Invalidity | ✅ |
| [E605](E605.md) | Unsupported dependent tier | Invalidity | ✅ |
| [E701](E701.md) | Utterance bullet before the previous one | Invalidity | ✅ |
| [E702](E702.md) | Unparsable %mor item | Invalidity | ✅ |
| [E704](E704.md) | A speaker's utterance starts before their previous one ends | Invalidity | ✅ |
| [E705](E705.md) | %mor has fewer items than the utterance has words | Invalidity | ✅ |
| [E706](E706.md) | %mor has more items than the utterance has words | Invalidity | ✅ |
| [E707](E707.md) | %mor or %gra on an utterance without a terminator | Invalidity | ✅ |
| [E708](E708.md) | Malformed %gra relation | Invalidity | ✅ |
| [E709](E709.md) | Invalid %gra index | Invalidity | ✅ |
| [E710](E710.md) | Unexpected %gra content | Invalidity | ✅ |
| [E712](E712.md) | %gra word index out of range | Invalidity | ✅ |
| [E713](E713.md) | %gra head index out of range | Invalidity | ✅ |
| [E714](E714.md) | %pho has fewer items than the utterance | Invalidity | ✅ |
| [E715](E715.md) | %pho has more items than the utterance | Invalidity | ✅ |
| [E716](E716.md) | %mor terminator differs from the utterance's | Invalidity | ✅ |
| [E718](E718.md) | %sin has fewer items than the utterance | Invalidity | ✅ |
| [E719](E719.md) | %sin has more items than the utterance | Invalidity | ✅ |
| [E720](E720.md) | %gra relation count differs from %mor | Invalidity | ✅ |
| [E721](E721.md) | %gra indices out of order | Invalidity | ✅ |
| [E722](E722.md) | %gra without a ROOT | Invalidity | ✅ |
| [E723](E723.md) | %gra with several ROOTs | Invalidity | ✅ |
| [E724](E724.md) | %gra has a cycle | Invalidity | ✅ |
| [E725](E725.md) | %modsyl count differs from %mod | Invalidity | ✅ |
| [E726](E726.md) | %phosyl count differs from %pho | Invalidity | ✅ |
| [E727](E727.md) | %phoaln word count differs from its source slots | Invalidity | ✅ |
| [E729](E729.md) | Cross-speaker bullet overlap (reserved) | Invalidity | ⏳ |
| [E730](E730.md) | Gap between bullets (reserved) | Invalidity | ⏳ |
| [E731](E731.md) | Same-speaker bullet overlap (reserved) | Invalidity | ⏳ |
| [E732](E732.md) | Utterance without a bullet (reserved) | Invalidity | ⏳ |
| [E733](E733.md) | %mod has fewer items than the utterance | Invalidity | ✅ |
| [E734](E734.md) | %mod has more items than the utterance | Invalidity | ✅ |
| [E735](E735.md) | Malformed syllabification unit | Invalidity | ✅ |
| [E736](E736.md) | Unknown syllabification code | Invalidity | ✅ |
| [E737](E737.md) | %modsyl does not spell %mod | Invalidity | ✅ |
| [E738](E738.md) | %phosyl does not spell %pho | Invalidity | ✅ |
| [E739](E739.md) | Malformed %phoaln pair | Invalidity | ✅ |
| [E740](E740.md) | %phoaln model side does not spell %mod | Invalidity | ✅ |
| [E741](E741.md) | %phoaln actual side does not spell %pho | Invalidity | ✅ |
| [E742](E742.md) | %phoint interval ends before it starts | Invalidity | ✅ |
| [E743](E743.md) | %phoint interval starts before the previous one ends | Invalidity | ✅ |
| [E744](E744.md) | %phoint interval outside the utterance's bullet | Invalidity | ✅ |
| [E745](E745.md) | %phoint tokens do not match the %pho phones | Invalidity | ✅ |
| [E746](E746.md) | %phoint group count differs from %pho | Invalidity | ✅ |
| [E747](E747.md) | Blank line | Invalidity | ✅ |
| [E748](E748.md) | Leading zero in a bullet time | Invalidity | ✅ |
| [E749](E749.md) | Comma glued to the next word | Invalidity | ✅ |
| [E751](E751.md) | Pause glued to the word before | Invalidity | ✅ |
| [E752](E752.md) | Bullets without @Media | Invalidity | ✅ |
| [E753](E753.md) | Word made only of repetition segments | Invalidity | ✅ |
| [E755](E755.md) | Utterance language not in @Languages | Invalidity | ✅ |
| [E756](E756.md) | Empty dependent tier | Invalidity | ✅ |
| [E757](E757.md) | Bracketed code glued to its neighbour | Invalidity | ✅ |
| [E759](E759.md) | Annotation with no host | Invalidity | ✅ |
| [E761](E761.md) | %gra relation not in Universal Dependencies | Invalidity | ✅ |
| [E762](E762.md) | Prefix marker alone or opening a word | Invalidity | ✅ |
| [E763](E763.md) | Prefix marker in a language that does not use it | Invalidity | ✅ |
| [E764](E764.md) | Prefixed form glued to the word before | Invalidity | ✅ |
| [E765](E765.md) | Separator or pause glued to what follows | Invalidity | ✅ |
| [E766](E766.md) | Linker not at the start of an utterance | Invalidity | ✅ |
| [E768](E768.md) | @Media filename cannot be written and read back | Invalidity | ✅ |
| [E769](E769.md) | Semicolon on a main tier | Invalidity | ✅ |
| [E770](E770.md) | Bullet with no material to time | Invalidity | ✅ |
| [E771](E771.md) | Phon tier without its source tier | Invalidity | ✅ |
| [E772](E772.md) | Pause inside a phonetic group on a Phon source tier | Invalidity | ✅ |
| [E773](E773.md) | Source word Phon cannot read | Invalidity | ✅ |
| [E774](E774.md) | Pause on one Phon source tier only | Invalidity | ✅ |
| [E775](E775.md) | Pause away from the main tier's | Invalidity | ✅ |
| [E776](E776.md) | Plus terminator glued to the word before | Invalidity | ✅ |
| [E777](E777.md) | Participant code glued to its header label | Invalidity | ✅ |
| [E779](E779.md) | Flow tier terminator before the end | Invalidity | ✅ |
| [E781](E781.md) | Replacement not directly after its word | Invalidity | ✅ |
| [E782](E782.md) | Item after the utterance's ending | Invalidity | ✅ |
| [E783](E783.md) | Postcode with no terminator before it | Invalidity | ✅ |
| [E784](E784.md) | Terminator or postcode inside a group | Invalidity | ✅ |
| [E999](E999.md) | Unknown error | InternalFailure | ✅ |
| [W109](W109.md) | Media filename not in canonical Unicode form | Style | ✅ |
| [W110](W110.md) | Media filename differs from the file name only in letter case | Style | ✅ |
| [W257](W257.md) | Redundant explicit word language | Style | ✅ |
| [W347](W347.md) | Unresolved unindexed overlap opening | Unmodeled | ✅ |
| [W600](W600.md) | Alignment not checked | Unmodeled | ✅ |
| [W780](W780.md) | Redundant utterance language | Style | ✅ |

