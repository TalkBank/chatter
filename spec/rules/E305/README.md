# E305: Utterance without a terminator

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E305/README.md)

Every utterance ends with a terminator (`.`, `?`, `!` or one of the `+` forms), before any postcodes and its final bullet. Chatter reports E305 on an utterance with none, on a `%mor` tier that lacks the utterance's (an utterance with no terminator carries no `%mor` at all, E707), and on a `%flo` tier that does not end with one, and on a `%wor` tier that lacks the one its main tier has. A CA transcript (`@Options: CA`) needs no terminator on its main tier or `%flo`, and its `%wor` then has none either. A postcode is defined as following the terminator, so the ending type holds the two together: a postcode with no terminator before it is E783, never a postcode of an unterminated tier.

## The rule

- An utterance ends with a terminator, CA transcripts aside.
- A postcode follows the terminator, so even in a CA transcript an utterance with a postcode needs one: the CA waiver covers an utterance that simply stops, not a postcode with nothing before it to follow (CLAN CHECK error 75; no corpus tier is written this way). The ending type (`TierEnding`) makes a postcode without a terminator unrepresentable, so the parser refuses it as E783.
- Its `%wor` tier mirrors the main tier it is generated from: the utterance's words with their timing, ended as the utterance is. It has a terminator exactly when the main tier has one, so a CA `%wor` may have none (CLAN CHECK error 21 outside CA; in CA, CHECK also accepts a `%wor` with no terminator under a main tier that has one, and Chatter is stricter).
- So does its flowing version on `%flo`: the CHAT manual's Flow Tier is the utterance rewritten free of transcription conventions, and its example keeps the final period. CLAN CHECK requires it too (its error 21).

## Why

The terminator marks the utterance's end and its type; analyses read both. By existing maintainer rulings, a `%wor` tier mirrors its main tier's terminator and a Conversation Analysis transcript carries no `%mor`, and CLAN CHECK rejects the same files (its error 21).

CHAT manual:
[Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-basic-terminator-satisfies-the-rule.cha` | A basic terminator satisfies the rule | nothing |
| `admitted-body-and-ending-control.cha` | Admitted body and ending control | nothing |
| `admitted-standard-terminator-reference.cha` | Admitted standard-terminator reference | nothing |
| `an-internal-bullet-before-a-terminator-stays-internal.cha` | An internal bullet before a terminator stays internal | nothing |
| `check-multi-option-with-the-same-two-timing-scopes.cha` | CHECK multi option with the same two timing scopes | E534 line 5; E770 line 8 |
| `conversation-analysis-mode-waives-the-terminator-requirement.cha` | Conversation Analysis mode waives the terminator requirement | nothing |
| `conversation-analysis-postcode-still-needs-a-terminator.cha` | `hello [+ bch]` in a CA transcript: the waiver does not cover a postcode with no terminator before it, refused as E783 | E783 line 7 |
| `conversation-analysis-terminated-turn-with-a-postcode.cha` | `hello . [+ bch]` in a CA transcript | nothing |
| `delete-only-the-first-period.cha` | Delete only the first period | E305 line 11 |
| `delete-only-the-morphology-terminator.cha` | Delete only the morphology terminator | E305 line 7; E316 line 7 |
| `delete-only-the-second-question-mark.cha` | Delete only the second question mark | E305 line 13 |
| `delete-only-turn-1-s-terminator.cha` | Delete only turn 1's . terminator | E305 line 9 |
| `delete-only-turn-2-s-terminator.cha` | Delete only turn 2's ? terminator | E305 line 10 |
| `delete-only-turn-3-s-terminator.cha` | Delete only turn 3's ! terminator | E305 line 11 |
| `delete-only-turn-4-s-terminator.cha` | Delete only turn 4's . terminator | E305 line 12 |
| `delete-the-terminator-but-retain-both-final-postcodes.cha` | Delete the terminator: both final postcodes are kept as unreadable content | E783 line 6 |
| `explicit-zero-supplies-content-for-the-second-timing-scope.cha` | Explicit zero supplies content for the second timing scope | nothing |
| `leading-bullet-has-no-preceding-text-scope.cha` | Leading bullet has no preceding text scope | E770 line 7 |
| `manual-spelling-multiple-with-the-same-two-timing-scopes.cha` | Manual spelling multiple with the same two timing scopes | E534 line 5; E770 line 8 |
| `no-terminator-before-postcodes-and-bullet.cha` | Remove only the terminator before ordered postcodes and timing: the postcodes are kept as unreadable content | E783 line 18 |
| `no-terminator.cha` | `hello world` with no terminator | E305 line 6 |
| `stray-bracket-with-terminator.cha` | A terminated tier with an unmatched bracket requires structural recovery | E316 line 6 |
| `stray-bracket-without-terminator.cha` | Removing the terminator does not make the recovered tier complete evidence | E316 line 6 |
| `terminated-lexical-morphology.cha` | Terminated lexical morphology | nothing |
| `terminated-turn-with-two-final-postcodes.cha` | Terminated turn with two final postcodes | nothing |
| `timed-reference-control.cha` | Timed reference control | nothing |
| `two-trailing-bullets-on-an-unterminated-utterance.cha` | Two trailing bullets on an unterminated utterance | E305 line 7 |
| `a-file-ending-in-an-unterminated-main-tier.cha` | The file ends inside a main tier, before its terminator and with no `@End` | E502 end of file; E305 line 8 |
| `flow-tier-without-a-terminator.cha` | `%flo: I wanna I wanna go`, the flowing version without its terminator | E305 line 7 |
| `flow-tier-with-its-terminator.cha` | The same `%flo` ending with the utterance's period | nothing |
| `a-media-bullet-after-the-flow-terminator.cha` | `%flo: go . •0_1000•`, the utterance's media bullet after its period | nothing |
| `conversation-analysis-mode-waives-the-flow-tier-terminator.cha` | In a CA transcript neither the main tier nor `%flo` needs a terminator | nothing |
| `a-word-tier-with-no-terminator.cha` | `%wor:` whose last word is followed by a space and no terminator (both parsers accepted it) | E305 line 7 |
| `conversation-analysis-word-tier-mirrors-its-unterminated-main-tier.cha` | A CA main tier with no terminator and its `%wor`, which has none either and ends at its last item | nothing |
| `conversation-analysis-word-tier-without-its-main-tier-terminator.cha` | A CA main tier ending in `.` whose `%wor` has no terminator: `%wor` mirrors its main tier (CLAN CHECK accepts it; Chatter is stricter) | E305 line 9 |
