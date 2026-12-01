# E220: Digits in a word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E220/README.md)

Chatter reports E220 at a main-tier word that contains digits in a language whose words do not use them. Languages that write tone or numbered homonyms with digits, such as Mandarin and Cantonese, permit them, and the language that governs a word decides: its own marker, a mixed or ambiguous candidate that permits digits, or an enclosing language group. Even there a word made only of digits, a bare numeral, is not permitted. Currency symbols, ordinal and decade suffixes, and magnitudes beyond a machine's numeric range do not make digits legal, and interposed words (`&*SPK:word`) are checked like any other word.

## The rule

- A word contains digits only where its governing language writes tones or numbered homonyms with them.
- Numbers are written out as the words that were spoken.

## Why

A transcript records what was said, so a number is written as its spoken words; digits would hide which words those were, and morphological analysis cannot read them. CLAN CHECK rejects most of these files (its errors 38 and 47) and accepts some digit words in interposed and explicit-language scopes; Chatter is stricter there. CHECK also rejects the enclosing-language control (47), which is a recorded divergence: the CHECK parity manifest entry for CHECK 47 records Chatter's governing-language policy. CHECK also rejects an interposed word opening a quotation, a phonological or a sign group (66 and 48), though it accepts one opening an angle group or later inside those groups; these are recorded divergences too (a ruling of 2026-11-25, for review).

CHAT manual:
[Numbers](https://talkbank.org/0info/manuals/CHAT.html#Numbers), [Interposed Word](https://talkbank.org/0info/manuals/CHAT.html#Interposed_Word), [Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching), [Second Language Marker](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-curly-quote-must-not-hide-the-following-digit.cha` | A curly quote must not hide the following digit | E256 line 6; E220 line 6 |
| `a-digit-in-a-spanish-word.cha` | A digit in a Spanish word | E220 line 6 |
| `a-digit-in-an-english-word.cha` | A digit in an English word | E220 line 6 |
| `a-mixed-language-candidate-cannot-license-a-bare-numeral.cha` | A mixed language candidate cannot license a bare numeral | E220 line 6 |
| `ambiguous-language-candidate-permits-tone-digits.cha` | Ambiguous language candidate permits tone digits | nothing |
| `angle-legal.cha` | An interposed word inside an angle group | nothing |
| `angle-violates.cha` | An interposed word with a digit inside an angle group | E220 line 7 |
| `quotation-legal.cha` | An interposed word opening a quotation | nothing |
| `phonological-legal.cha` | An interposed word opening a phonological group | nothing |
| `sign-legal.cha` | An interposed word opening a sign group | nothing |
| `cantonese-bare-numeral-beyond-machine-range.cha` | Cantonese bare numeral beyond machine range | E220 line 6 |
| `currency-amounts-written-with-digits.cha` | Currency amounts written with digits | E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6 |
| `digit-free-control-for-adjacent-fault-mutations.cha` | Digit-free control for adjacent-fault mutations | nothing |
| `enclosing-language-governs-a-word-and-comma-while-an-own-mar.cha` | Enclosing language governs a word and comma while an own marker wins | nothing |
| `english-unsupported-ranges-preserve-bare-ordinal-decade-and.cha` | English unsupported ranges preserve bare, ordinal, decade and compound tokens | E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6 |
| `explicit-language-legal.cha` | An interposed word with an explicit language | nothing |
| `explicit-language-violates.cha` | An interposed word with a digit and an explicit language | E220 line 7 |
| `mandarin-bare-numeral-beyond-machine-range.cha` | Mandarin bare numeral beyond machine range | E220 line 6 |
| `mandarin-bare-numeral-words.cha` | Mandarin bare numeral words | E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6 |
| `mixed-language-candidate-permits-tone-digits.cha` | Mixed language candidate permits tone digits | nothing |
| `move-the-digit-one-character-beyond-the-curly-quote.cha` | Move the digit one character beyond the curly quote | E256 line 6; E220 line 6 |
| `numeric-cardinal-ordinal-and-decade-tokens-require-written-p.cha` | Numeric cardinal, ordinal and decade tokens require written pronunciation | E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6 |
| `omission-notation-is-not-a-bare-numeral-word.cha` | Omission notation is not a bare numeral word | nothing |
| `phonological-violates.cha` | phonological: violates | E220 line 7 |
| `quotation-violates.cha` | quotation: violates | E220 line 7 |
| `replace-the-digit-permitting-ambiguous-candidate-with-french.cha` | Replace the digit-permitting ambiguous candidate with French | E220 line 6 |
| `replace-the-digit-permitting-mixed-candidate-with-french.cha` | Replace the digit-permitting mixed candidate with French | E220 line 6 |
| `replace-the-enclosing-language-without-changing-the-own-mark.cha` | Replace the enclosing language without changing the own marker | E220 line 6 |
| `root-legal.cha` | An interposed word without a digit | nothing |
| `root-violates.cha` | An interposed word with a digit | E220 line 7 |
| `sign-violates.cha` | sign: violates | E220 line 7 |
| `spanish-bare-numeral-beyond-machine-range.cha` | Spanish bare numeral beyond machine range | E220 line 6 |
| `tone-and-homonym-digits-retain-their-language-exemption.cha` | Tone and homonym digits retain their language exemption | nothing |
| `unsupported-scale-agreement-and-overflow-forms-retain-their.cha` | Unsupported scale, agreement and overflow forms retain their spelling | E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6; E220 line 6 |
