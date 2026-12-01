# E378: Retrace of no words

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E378/README.md)

A retracing marker (`[/]`, `[//]`, `[///]`, `[/-]`) retraces the words immediately to its left. Chatter reports E378 once for each marker whose material holds no word at any depth: only an event such as `&=laughs`, a pause, or both.

## The rule

- The material a retracing marker retraces holds at least one word.

## Why

A laugh or a pause is not a word, so a marker applied to it has nothing to retrace. The rule is about the absence of words, not the presence of an event: an event inside retraced words is legal, and is the usual repair. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Retracing](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope), [Repetition](https://talkbank.org/0info/manuals/CHAT.html#Repetition_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-retraced-laugh.cha` | A retraced laugh | E378 line 6 |
| `a-retraced-group-holding-only-an-event.cha` | A retraced group holding only an event | E378 line 6 |
| `a-retraced-pause-and-event.cha` | A retraced pause and event | E378 line 6 |
| `a-laugh-retraced-after-words.cha` | A laugh retraced after words, the marker taking only the laugh | E378 line 6 |
| `a-retraced-laugh-with-an-error-code.cha` | A retraced laugh with an error code | E378 line 6 |
| `an-event-inside-retraced-words-is-legal.cha` | An event inside retraced words | nothing |
