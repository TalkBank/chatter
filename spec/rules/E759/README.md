# E759: Annotation at the start of an utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E759/README.md)

A retrace (`[/]`), an overlap marker (`[<]`), a replacement (`[: text]`) and the quotation marker scope over what comes before them, so none of them can start an utterance or a group. Chatter reports such an utterance as unparsable: the main parser as E316, the second parser by this code, E759. A freecode (`[^ note]`) needs nothing before it.

## The rule

- A postfix annotation follows the material it annotates.

## Why

An annotation with nothing before it annotates nothing. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 52, and others for the unclosed brackets).

CHAT manual:
[Group Scopes](https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `leading-retrace.cha` | `[/] we go home` | E316 line 6 |
| `leading-overlap-marker.cha` | `[<] no way` | E316 line 6 |
| `leading-replacement.cha` | `[: because] we go` | E316 line 6 |
| `unclosed-leading-retrace.cha` | `[/ we go home`, unclosed too | E316 line 6 |
| `retrace-after-its-word-control.cha` | `we [/] we go home` | nothing |
| `unclosed-retrace-after-a-word.cha` | `we [/ we go home`: an unclosed bracket, though it has a host | E316 line 6 |
| `leading-freecode-control.cha` | `[^ note] we go home` | nothing |
| `overlap-marker-at-group-start.cha` | `<[<] no way>` | E316 line 6 |
| `overlap-marker-after-its-word-control.cha` | `<no [<] way>` | nothing |
