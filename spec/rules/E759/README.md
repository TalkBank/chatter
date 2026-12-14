# E759: Annotation with no host

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E759/README.md)

A postfix annotation scopes over what comes before it, so it needs a host: a word, a nonword event or action, a quotation or a group (maintainer ruling, 2026-12-09). Chatter reports E759 at an annotation, retrace marker (`[/]`), overlap marker (`[<]`) or replacement (`[: text]`) with no host before it: at the start of an utterance or group, or after an item that cannot take one, such as a pause, separator, linker, freecode, interposed word, long-feature or nonvocal mark, overlap point, phonological or sign group, or bullet. A freecode (`[^ note]`) needs nothing before it. A replacement after a host that is not a bare word is E781.

## The rule

- A postfix annotation follows the material it annotates: a word, a nonword event or action, a quotation or a group.

## Why

An annotation with nothing before it annotates nothing. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 52, and others for the unclosed brackets).

CHAT manual:
[Group Scopes](https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `leading-retrace.cha` | `[/] we go home` | E759 line 6 |
| `leading-overlap-marker.cha` | `[<] no way` | E759 line 6 |
| `leading-replacement.cha` | `[: because] we go` | E759 line 6 |
| `unclosed-leading-retrace.cha` | `[/ we go home`, unclosed too | E316 line 6 |
| `retrace-after-its-word-control.cha` | `we [/] we go home` | nothing |
| `unclosed-retrace-after-a-word.cha` | `we [/ we go home`: an unclosed bracket, though it has a host | E316 line 6 |
| `leading-freecode-control.cha` | `[^ note] we go home` | nothing |
| `overlap-marker-at-group-start.cha` | `<[<] no way>` | E759 line 6 |
| `overlap-marker-after-its-word-control.cha` | `<no [<] way>` | nothing |
| `an-annotation-cannot-attach-to-a-bullet.cha` | An annotation cannot attach to a media bullet | E759 line 7 |
| `an-annotation-cannot-attach-to-a-freecode.cha` | An annotation cannot attach to a freecode | E759 line 6 |
| `an-annotation-cannot-attach-to-a-linker.cha` | An annotation cannot attach to a linker | E759 line 6 |
| `an-annotation-cannot-attach-to-a-long-feature-mark.cha` | An annotation cannot attach to a long-feature mark | E759 line 6 |
| `an-annotation-cannot-attach-to-a-nonvocal-mark.cha` | An annotation cannot attach to a nonvocal mark | E759 line 6 |
| `an-annotation-cannot-attach-to-a-pause.cha` | An annotation cannot attach to a pause | E759 line 6 |
| `an-annotation-cannot-attach-to-a-phonological-group.cha` | An annotation cannot attach to a phonological group | E759 line 6 |
| `an-annotation-cannot-attach-to-a-separator.cha` | An annotation cannot attach to a separator | E759 line 6 |
| `an-annotation-cannot-attach-to-a-sign-group.cha` | An annotation cannot attach to a sign group | E759 line 6 |
| `an-annotation-cannot-attach-to-an-interposed-word.cha` | An annotation cannot attach to an interposed word | E759 line 6 |
| `an-annotation-cannot-attach-to-an-overlap-point.cha` | An annotation cannot attach to an overlap point | E759 line 6 |
| `event-accepts-a-scoped-annotation.cha` | Event accepts a scoped annotation | nothing |
| `action-accepts-a-scoped-annotation.cha` | Action accepts a scoped annotation | nothing |
| `group-accepts-a-scoped-annotation.cha` | Group accepts a scoped annotation | nothing |
| `quotation-accepts-a-scoped-annotation.cha` | Quotation accepts a scoped annotation | nothing |
