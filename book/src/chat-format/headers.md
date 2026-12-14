# Headers

**Status:** Reference
**Last updated:** {{git-dates:page}}

Headers are lines beginning with `@` that provide metadata or delimit the
transcript. The metadata preamble follows `@Begin`; changeable headers such as
`@Comment` may also occur between utterances. The `@UTF8`, `@Begin` and `@End`
markers have their own positions, described below.

## Required Headers

### @UTF8

Must be the very first line of every CHAT file. Declares UTF-8 encoding.

```chat
@UTF8
```

### @Begin / @End

Mark the start and end of the transcript body. Every CHAT file must have exactly one `@Begin` and one `@End`.

### @Languages

Declares the language(s) used in the transcript. This is required, not an
optional metadata header; Chatter reports E504 when it is absent.

```chat
@Languages:	eng, fra
```

### @Participants

Declares all speakers in the transcript. Format:
`CODE [Name] Role`, comma-separated. The role is required; the name
is optional, so each entry is either `CODE Role` or `CODE Name Role`.

```chat
@Participants:	CHI Target_Child, MOT Mother, FAT Father
@Participants:	CHI Alex Target_Child, MOT Mary Mother
```

In the first line, `Target_Child`, `Mother`, and `Father` are roles,
not names. In the second line, `Alex` and `Mary` are optional names
sitting between the speaker code and the role.

The middle slot holds a name, a specific role in place of a name, or a
name joined with a specific role
([CHAT manual](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header)):

```chat
@Participants:	CHI Sue_Day Target_Child, TBO Toll_Booth_Operator Adult
@Participants:	ROS Rose_Maternal_Grandmother Grandmother, ANN Ann/Annie Sister
```

The slot is one word. A name or specific role of several words joins them
with `_` (`Sue_Day`, not `Sue Day`); an entry with more words than a code,
a name and a role is E554. The word may hold any character except a space,
tab, comma or line break, so `_`, `'`, `/`, digits and non-ASCII letters
are all accepted (`Ann/Annie` passes both CLAN CHECK and Chatter).

Role labels use their canonical, case-sensitive spelling in both
`@Participants` and the role field of `@ID`. For example, `Mother` is a role;
`Mom` is not an alias, and `Target_child` is not `Target_Child`. E532 can offer
a likely correction, but validation and serialization preserve the original
spelling rather than silently rewriting it. The accepted vocabulary is the
model's `StandardRole`. Suggestions are heuristic advice,
not additional entries in the accepted vocabulary.

#### Standard roles

The roles below are exactly the model's `StandardRole`, in its order; any
other word in the role position is E532. Purposes and specific forms follow
the CHAT manual. A specific form is not a role: write it in the name slot
before the standard role (`TEA Professor Teacher`).

| Role | Purpose | Specific forms |
| --- | --- | --- |
| `Target_Child` | The child whose language the transcript studies | |
| `Target_Adult` | The adult whose language the transcript studies | |
| `Child` | A child in a large group, sex or relation not known | |
| `Mother` | Mother of the target child | |
| `Father` | Father of the target child | |
| `Brother` | Brother of the target child | |
| `Sister` | Sister of the target child | |
| `Sibling` | Sibling of the target child | |
| `Grandfather` | Grandfather of the target child | `Paternal_Grandfather` |
| `Grandmother` | Grandmother of the target child | `Paternal_Grandmother` |
| `Relative` | Any other relation | `Aunt`, `Uncle`, `Cousin`, `Father_in_Law` |
| `Participant` | Generic adult participant in an interview or conversation | `Patient` |
| `Therapist` | A therapist; the manual lists it as a specific form of `Investigator` | |
| `Informant` | An informant; the manual lists it as a specific form of `Participant` | |
| `Subject` | A subject; the manual lists it as a specific form of `Participant` | |
| `Investigator` | The researcher's side of the interaction | `Researcher`, `Clinician`, `Observer`, `Camera_Operator` |
| `Partner` | A person accompanying the participant | |
| `Boy` | Generic role | |
| `Girl` | Generic role | |
| `Adult` | Very generic role, when little else is known | |
| `Teenager` | Generic role | |
| `Male` | An adult known only to be male | |
| `Female` | An adult known only to be female | |
| `Visitor` | A visitor to a conversation in the home | |
| `Friend` | A friend of the target participants | |
| `Playmate` | A child the target child plays with | |
| `Caretaker` | A person who takes care of the child | `Housekeeper`, `Nursemaid`, `Babysitter` |
| `Environment` | Environmental sound or speech (used in SBCSAE) | |
| `Group` | Simultaneous production by a whole group | |
| `Unidentified` | A participant who cannot be identified | |
| `Uncertain` | Not clear who produced an utterance | |
| `Other` | Generic role; give details in the name slot | `Technician`, `Patron`, `Policeman` |
| `Text` | Written segments | |
| `Media` | Speech from a television, computer or talking toy | `Computer_Talk` |
| `PlayRole` | A speaker pretending to be an animal or another person | |
| `LENA` | HomeBank LENA recordings | the specific LENA role |
| `Justice` | A justice or judge | `Judge` |
| `Attorney` | An attorney, lawyer or prosecutor | |
| `Doctor` | A doctor | |
| `Nurse` | A nurse | |
| `Student` | A student | `Graduate_Student`, `Senior`, `High_Schooler` |
| `Teacher` | A teacher | `Instructor`, `Advisor`, `Faculty`, `Professor`, `Tutor`, `T_A` |
| `Host` | A host | `ShowHost`, `Interviewer`, `CallTaker` |
| `Guest` | A guest | `ShowGuest`, `Interviewee`, `Caller` |
| `Leader` | A leader | `Group_Leader`, `Panel_Moderator`, `Committee_Chair`, `Facilitator`, `Tour_Guide`, `Discussion_Leader` |
| `Member` | A member | `Committee_Member`, `Group_Member`, `Panelist`, `Tour_Participant` |
| `Narrator` | A narrator of stories | |
| `Speaker` | A speaker | `Lecturer`, `Presenter`, `Introducer`, `Welcomer`, `Main_Speaker` |
| `Audience` | A single audience member | |

Speaker codes are short identifiers of ASCII letters (either case),
digits, `_` and `'`. A `+` or `-` is refused (E307) wherever the code
appears: `+` once joined speakers to give one utterance to several, and a
group speaking together now uses the role `Group` (`GRU`); CLAN CHECK
rejects a hyphen in a main tier's speaker. The speaker of a main tier is at
most eight characters, the longest tier name CLAN reads; a code only declared
in headers has no length limit (E307). The convention
is three uppercase letters; the most common codes are:

- `CHI`: target child
- `MOT`: mother
- `FAT`: father
- `INV`: investigator
- `OBS`: observer

### @ID

Provides detailed metadata for each participant. One `@ID` line per participant.

```chat
@ID:	eng|corpus|CHI|2;06.||||Target_Child|||
```

Fields (pipe-separated): language, corpus, speaker code, age, sex, group, SES, participant role, education, custom field.

Age format: `years;months.days`, with months and days written as two
digits: `2;06.05` is 2 years, 6 months and 5 days. Days may be left off
(`2;06.`, with the period kept), or months and days together (`2;`).
Months run from `00` to `11` and days from `00` to `30`. Any other form,
such as `2;6.`, is E517.

Group, education and custom field (fields 6, 9 and 10) are optional free
text. Each may be empty, and when present may hold any characters except
`|`, a tab or a line break, so spaces, commas and non-ASCII letters are
accepted. Chatter checks no vocabulary for them; the CHAT manual suggests
labels such as `TD` or `SLI` for the group and `Elem`, `HS`, `UG`, `Grad`
or `Doc` for education.

```chat
@ID:	eng|corpus|CHI|3;06.02|female|TD|MC|Target_Child|Grad school|wave 2, visit 3|
```

SES field: ethnicity (`White`, `Black`, `Asian`, `Latino`, `Pacific`, `Native`, `Multiple`, `Unknown`), socioeconomic code (`UC`, `MC`, `WC`, `LI`), or combined with comma separator (e.g., `White,MC`).

## Optional Headers

### @Options

`@Options: CA` requests specific legacy parsing/validation exceptions; it is
not required for CA-originated notation and is not a generic processing ban.
`NoAlign` is a distinct application-level alignment opt-out. See
[the CA option](options.md) for actual effects, downstream policies and how to
remove an unnecessary declaration without changing source meaning.

### @Date

Recording date in DD-MON-YYYY format.

The day and year require exactly two and four ASCII digits respectively;
numeric signs are not allowed. `@Birth of CODE` uses the same format checks.
E518/E545 report malformed components without rewriting the source value.

```chat
@Date:	15-JAN-2024
```

### @Time Start and @Time Duration

`@Time Start` accepts `HH:MM:SS` or `MM:SS`. `@Time Duration` accepts
`HH:MM:SS`, `HH:MM-HH:MM`, or `HH:MM:SS-HH:MM:SS`. A duration range
such as `17:30-18:00` uses hours and minutes, while a start time
such as `17:30` uses minutes and seconds.

All clock forms use ASCII digits. Hours run from 0 to 23, and minutes and
seconds from 0 to 59. A duration and a start time outside their respective
forms or bounds report `E540` and `E541`.

### @Location

Where the recording took place.

```chat
@Location:	Boston, MA, USA
```

### @Situation

Description of the recording context.

```chat
@Situation:	free play with toys in lab
```

### @Activities

Activities during the recording.

```chat
@Activities:	toyplay, reading
```

`@Location`, `@Situation`, `@Activities`, `@Bck`, `@Room Layout`,
`@Tape Location` and `@Transcriber` hold free description, which takes no
square or curly bracket: in CHAT a bracket begins a code. A bracket there
reports `E556`; put a bracketed note in an `@Comment`, which takes any text.
Parentheses and angle brackets are prose and are allowed.

### @Comment

Free-form comments may occur in the preamble or between utterances, inside the
`@Begin`/`@End` envelope. They must not interrupt the ordered participant,
options and ID blocks described below.

```chat
@Comment:	child was tired during this session
```

### @Media

Links the transcript to an audio or video file.

```chat
@Media:	session01, audio
```

When the transcript name is known, Chatter checks it against the media name.
A name that differs in more than ASCII letter case is E531. A name that
differs only in letter case (`Session.cha` declaring `@Media: session`) is
W110: CLAN's CHECK accepts it, but a case-sensitive filesystem will not find
the recording, so the names must be made identical. Different Unicode
spellings of the same name, such as
composed and decomposed accents, produce W109 normalization advice rather than
E531 filename mismatch. The warning identifies whether the media name, the
transcript name, or both need normalization; validation does not rename files
or rewrite the header. Identical decomposed spellings warn about both sides.
Disk-based commands use the name stored in the directory, not the spelling
typed at the command line. An unreadable or unusable stored name is reported,
not silently treated as an anonymous transcript.

To normalize only the `@Media` name, first preview
`chatter fix --code W109 <file>`, then add `--apply` after reviewing the proposed
change. This repair changes only the filename token
and never renames the transcript. A remaining file-name warning requires a
separate rename using a tool that preserves NFC (not Finder). Remote media URLs
are opaque and exempt from both the comparison and this repair.

[File Names and @Media](file-names.md) gathers these rules in one place: what
must match, why a Mac hides the difference, and how to fix each diagnostic.

### @Transcriber / @Coder

Identifies who created or coded the transcript.

```chat
@Transcriber:	JDS
@Coder:	ABC
```

## Header Ordering

The visible preamble begins with `@Begin`, `@Languages`, and
`@Participants`. The initial and participant-specific headers follow the
sequence below.

1. `@UTF8` (required, first line)
2. `@Begin` (required)
3. `@Languages` (required)
4. `@Participants` (required)
5. Optional `@Options`, immediately after `@Participants`
6. The `@ID` block, immediately after `@Participants` or `@Options`
7. Any qualified `@Birth of`, `@Birthplace of` and `@L1 of` headers, directly after `@ID`
8. Optional `@Media`, anywhere in the preamble after the `@ID` block
9. Constant headers such as `@Location` and `@Types`, and other metadata

E543 covers visible prefix order and an opening header (`@Options`, `@ID`,
a qualified header or `@Media`) written after the first utterance. E551
covers the position of `@Options`. E548 covers the ID block, and E547 covers
qualified-header adjacency. The position of `@Media` among the preamble's
other headers is not checked: many transcripts write a `@Comment` or
`@Date` before it. Constant headers such as `@Tape Location` and
`@Time Start`, and changeable headers such as `@Date` and `@Comment`, can
occur in the preamble and between utterances; a `@Time Start` between
utterances restarts the clock. The E543 spec exercises a comment before
`@Languages`. The reference transcript
`corpus/reference/core/headers-comments.cha` shows the qualified block,
`@Media` and comments in one common arrangement.

```mermaid
flowchart TD
    prefix[Begin, Languages, Participants] --> id[Optional Options, then ID block]
    id --> qualified[Optional qualified speaker headers]
    qualified --> metadata[Media, constant and changeable headers in any order]
    metadata --> body[First utterance closes the preamble]
    body --> later[Utterances, constant and changeable headers]
```

## Validation

Parsing and model validation together check header syntax and relationships,
including the following requirements:

- `@UTF8` declares encoding at the start of the file
- `@Begin` and `@End` are required and must appear exactly once
- `@Participants` is required and must declare all speakers used in utterances
- `@Languages` is required
- `@ID` participant codes must match `@Participants` declarations
- `@Birth of`, `@Birthplace of` and `@L1 of` must name declared speakers.
  A well-formed header reaches semantic validation, which reports E524 at
  the header that refers to an undeclared speaker.
- Age format validation in `@ID` lines

### Headers written empty

No header may be written with its colon and tab but nothing after them (or
only spaces). An optional header with no information is omitted, not written
empty: Chatter refuses the empty form with E553 for every colon-bearing
header, including `@Date`, `@Media`, `@Options`, `@Comment`,
`@Time Duration`, `@Time Start`, `@PID` and `@Birth of`. The exceptions keep
more specific codes: an empty `@Languages` is E507, an empty `@Participants`
is E506, an empty `@ID` is E316, and `@Thumbnail` is E525 whatever it holds.
The gem headers have a legal bare form with no colon (`@Bg`, `@Eg`, `@G`);
only `@G:` and its siblings written with a colon and nothing after it are
refused. A colon with no tab after it is a malformed header (E303), not an
empty one.

### Paired gem ranges

Keep at most two `@Bg` ranges open at once. A second distinct label may
nest inside the first range or cross it. Each `@Eg` closes its own
label and frees a place for another opening. Chatter reports E555 at
each excess opening and highlights two ranges to review. A repeated
active label still reports E529.

### Header bodies that cannot be read in full

When part of a header's body cannot be read, for example `1x` as an `@Page`
number, an extra or trailing comma in `@Media`, or an empty position in an
`@Options` list (`CA,,NoAlign`), the whole line is kept as an unknown header
with its text. Chatter reports the unparsable content (E316) and the unknown
header (E525) and builds no header from the readable part, under both of its
parsers.
