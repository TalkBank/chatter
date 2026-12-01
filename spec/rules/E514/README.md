# E514: Empty corpus field in @ID

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E514/README.md)

The second field of `@ID` names the corpus the transcript belongs to.
Chatter reports E514 when it is empty. The later optional fields may be
empty; the corpus may not.

## The rule

- The corpus field of `@ID` (its second field) is not empty.
- Optional fields may hold any text, including non-ASCII letters and
  trailing spaces.

## Why

The corpus name ties a participant to the collection their data comes
from, and tools group and cite by it. This is Chatter's decision, and
CLAN CHECK rejects the same lines (its error 63, "Missing Corpus name").

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-corpus.cha` | An `@ID` whose corpus field is empty | E514 line 5 |
| `all-fields-populated.cha` | All ten fields filled in | nothing |
| `unicode-optional-fields.cha` | Optional fields with accented and Greek letters and a trailing space | nothing |
