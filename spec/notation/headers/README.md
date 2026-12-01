# Headers

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/headers/README.md)

Headers are the lines that start with `@`. After `@UTF8`, `@Begin`,
`@Languages` and `@Participants`, and the `@ID` line of each participant,
a transcript may say more about itself: when and where it was recorded,
what was going on, who transcribed it, its recording, and its options. The
order of the opening headers is E543's page.

## How to write them

| Header | Holds |
| --- | --- |
| `@ID` | one participant: language, corpus, code, age, sex, group, socioeconomic status, role, education and a custom field, separated by `\|` |
| `@Date` | the recording date, `DD-MMM-YYYY` |
| `@Location`, `@Situation`, `@Activities`, `@Transcriber`, `@Comment` | free text |
| `@Types` | the design, activity and group, separated by commas |
| `@Time Duration` | the stretch of the recording the transcript covers |
| `@Time Start` | the time the transcript starts at |
| `@Media` | the recording's name (the file's own) and type, and `unlinked` while no bullet links to it |
| `@Options` | transcription options, such as `CA` |
| `@PID` | a persistent identifier, written before `@Begin` |
| `@New Episode`, `@Blank` | a new episode begins; a blank line or new paragraph in a written text. Neither has a value |
| `@Room Layout`, `@Warning`, `@Bck`, `@Videos`, `@T`, `@Page` | free text: the room's layout, a warning about the transcript, background material, the camera views, where a video thumbnail goes, the page a written text comes from |

A space at the end of a header line is extra whitespace, not an error: it
is not part of the value.

A header's value may begin on a continuation line: `@ID:` and a tab, then a
line that starts with a tab and holds the value. A continuation line is
legal throughout CHAT. For a header whose value has its own form (a date, a
list of codes, the participants, an `@ID`, the media, the options) the
continuation is extra whitespace before the value, which is read as if it
were written on the header's own line. Free text keeps it as written.

CHAT manual:
[Initial Headers](https://talkbank.org/0info/manuals/CHAT.html#Initial_Headers),
[ID](https://talkbank.org/0info/manuals/CHAT.html#ID_Header),
[Constant Headers](https://talkbank.org/0info/manuals/CHAT.html#Constant_Headers),
[Date](https://talkbank.org/0info/manuals/CHAT.html#Date_Header),
[Types](https://talkbank.org/0info/manuals/CHAT.html#Types_Header),
[Time Duration](https://talkbank.org/0info/manuals/CHAT.html#Time_Duration_Header),
[Time Start](https://talkbank.org/0info/manuals/CHAT.html#Time_Start_Header),
[Media](https://talkbank.org/0info/manuals/CHAT.html#Media_Header),
[Options](https://talkbank.org/0info/manuals/CHAT.html#Options_Header),
[PID](https://talkbank.org/0info/manuals/CHAT.html#PID_Header),
[New Episode](https://talkbank.org/0info/manuals/CHAT.html#New_Episode_Header),
[Blank](https://talkbank.org/0info/manuals/CHAT.html#Blank_Header),
[Room Layout](https://talkbank.org/0info/manuals/CHAT.html#Room_Layout_Header),
[Warning](https://talkbank.org/0info/manuals/CHAT.html#Warning_Header),
[Bck](https://talkbank.org/0info/manuals/CHAT.html#Bck_Header),
[Videos](https://talkbank.org/0info/manuals/CHAT.html#Videos_Header),
[Page](https://talkbank.org/0info/manuals/CHAT.html#Page_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `participant-id.cha` | An `@ID` with age, sex, group, role and a custom field | nothing |
| `setting.cha` | `@Date`, `@Location`, `@Situation`, `@Activities`, `@Types`, `@Transcriber` and `@Comment` | nothing |
| `custom-types.cha` | `@Types` with custom alphanumeric design, activity and group fields | nothing |
| `times.cha` | `@Time Duration` as a range and `@Time Start` as one time | nothing |
| `media-and-options.cha` | `@Options: CA` and an unlinked `@Media` naming the file itself | nothing |
| `pid.cha` | `@PID` between `@UTF8` and `@Begin` | nothing |
| `trailing-spaces.cha` | A space at the end of `@Languages`, `@Options`, `@ID` and `@Media` | nothing |
| `more-headers.cha` | `@New Episode`, `@Blank`, `@Room Layout`, `@Warning`, `@Bck`, `@Videos`, `@T` and `@Page` between utterances | nothing |
| `qualified-headers-with-bilingual-participants.cha` | Two speakers with separate qualified headers and bilingual metadata. The qualified block follows the IDs and precedes the media declaration. | nothing |
| `id-two-languages.cha` | An `@ID` whose language field lists two languages, `eng,spa` | nothing |
| `values-begun-on-continuation-lines.cha` | `@Options`, `@ID`, `@Birth of`, `@L1 of`, `@Media`, `@Date`, `@Types`, `@Time Duration`, `@Time Start`, `@Number`, `@Recording Quality`, `@Transcription` and `@Page`, each value begun on a continuation line | nothing |
| `languages-begun-on-a-continuation-line.cha` | `@Languages` with its code on a continuation line (CLAN CHECK rejects it; see `spec/check-divergences.toml`) | nothing |
| `participants-begun-on-a-continuation-line.cha` | `@Participants` with its list on a continuation line (CLAN CHECK rejects it; see `spec/check-divergences.toml`) | nothing |
