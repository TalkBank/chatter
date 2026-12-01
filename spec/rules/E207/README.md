# E207: Unknown annotation

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E207/README.md)

E207 named a bracketed annotation whose marker Chatter does not know. Such an annotation does not read: it is unparsable content (E316). A filler or annotation truncated to its marker alone is unparsable too, and an annotation with no word before it also leaves a required element missing (E342).

## The rule

- No transcript reports E207; an unknown or truncated annotation is E316.

## Why

An annotation Chatter cannot read says nothing a tool can use. CLAN CHECK rejects the same files (its errors 11, 65, 70 and 73).

CHAT manual:
[Explanation Scope](https://talkbank.org/0info/manuals/CHAT.html#Explanation_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-unknown-annotation-marker.cha` | `[@ xyz]`: an annotation marker Chatter does not know | E316 line 6 |
| `valid-explanation-control-for-the-unknown-marker-example.cha` | A known explanation | nothing |
| `valid-explanation-after-a-replacement.cha` | An explanation after a replacement | nothing |
| `unknown-marker-after-a-replacement.cha` | An unknown marker after a replacement | E316 line 6 |
| `filler-marker-before-truncation.cha` | A filler | nothing |
| `truncate-a-filler-marker-to-a-bare-ampersand.cha` | The filler cut to a bare `&` | E316 line 6 |
| `grouped-filler-before-truncation.cha` | A filler in a group | nothing |
| `truncate-a-grouped-filler-to-a-bare-ampersand.cha` | The grouped filler cut to a bare `&` | E316 line 6 |
| `inline-annotation-attached-to-a-spoken-word.cha` | An annotation on a spoken word | nothing |
| `delete-the-host-of-an-inline-annotation.cha` | The annotation's word deleted | E316 line 6; E342 line 6 |
