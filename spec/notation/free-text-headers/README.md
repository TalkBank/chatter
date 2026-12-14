# Symbols in free-text headers

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/free-text-headers/README.md)

Headers such as `@Transcriber`, `@Location` and `@Situation` hold
free text: names, places and descriptions written as prose. A symbol
standing alone in that text, such as `&` between two names or `+`
between two participants, is part of the prose and is not an error.
Free text may carry on onto continuation lines that start with a tab;
the model keeps each line break as one LF whatever the file's line
endings, so the transcript reads the same under LF, CRLF and CR.

CLAN CHECK rejects these files (its error 11, a symbol not declared in
its depfile). It reads the header text as words and applies to each the
check it gives main-tier words, where `&` and `+` begin special forms.
In a free-text header they begin nothing, so Chatter accepts them; each
example is a recorded divergence in `spec/check-divergences.toml`.

Brackets are different: `[`, `]`, `{` and `}` begin a code in CHAT, and
CHECK and Chatter both reject them in these headers (E556).

CHAT manual:
[Transcriber Header](https://talkbank.org/0info/manuals/CHAT.html#Transcriber_Header),
[Location Header](https://talkbank.org/0info/manuals/CHAT.html#Location_Header),
[Situation Header](https://talkbank.org/0info/manuals/CHAT.html#Situation_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `ampersand-between-transcribers.cha` | `&` between two transcribers' names | nothing |
| `ampersand-in-a-location.cha` | `&` between two places | nothing |
| `plus-in-a-situation.cha` | `+` between two participants in a description | nothing |
| `continued-on-further-lines.cha` | Ten free-text headers, each carried on by a continuation line | nothing |
