# E377: Retrace of a retrace marker alone

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E377/README.md)

A retracing marker (`[/]`, `[//]`, `[///]`, `[/-]`) retraces the words immediately to its left. Chatter reports E377 at a marker whose only material is another marker, so it has nothing of its own to retrace, written unbracketed (`the [//] [/] the`) or bracketed (`<<a> [/]> [//] b`).

## The rule

- Each retracing marker has words of its own before it, not only another marker.

## Why

A marker is not words, so a marker that retraces only a marker refers to nothing. Two markers are legal with words between them, which is how the CHAT manual presents the combination. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Retracing](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope), [Repetition](https://talkbank.org/0info/manuals/CHAT.html#Repetition_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-second-marker-right-after-the-first.cha` | A second marker right after the first | E377 line 6 |
| `a-repetition-followed-by-a-second-marker.cha` | A repetition followed by a second marker | E377 line 6 |
| `a-marker-that-retraces-only-a-marker.cha` | A bracketed marker that retraces only a marker | E377 line 6 |
| `a-correction-followed-by-a-second-marker.cha` | A correction followed by a second marker | E377 line 6 |
| `words-between-the-markers-are-legal.cha` | Words between the two markers | nothing |
