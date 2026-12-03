//! Create new minimal valid CHAT files.
//!
//! Generates a transcript containing exactly the required headers (`@UTF8`, `@Begin`,
//! `@End`, `@Languages`, `@Participants`, `@ID`) so the output is immediately parseable
//! by `chatter validate`. An optional utterance line can be included as a starting point.
//!
//! The file is built as a typed [`talkbank_model::model::ChatFile`] and rendered with [`WriteChat`],
//! the same path every other CHAT-emitting surface takes.
//!
//! It used to delegate to a `MinimalChatFile` template in the parser-tests
//! crate, "ensuring the template stays in sync with the parser's own test
//! fixtures". That reason was not true: no fixture ever used it, this command
//! was its only consumer, and the coupling put a test crate in the release
//! binary. The template also hand-wrote `@UTF8`/`@Begin`/`@End` with format
//! strings, which design rule 15 forbids by name.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>

use std::io::Write;
use std::path::Path;
use talkbank_model::errors::ErrorCollector;
use talkbank_model::model::{
    LanguageCode, NonEmptyVec, SpeakerCode, StandardRole, TranscriptName, WriteChat,
};
use talkbank_model::validation::{MainTierSpeaker, SpeakerSpelling};
use talkbank_transform::build_chat::{
    BodyItem, MainTierInput, ParticipantDesc, StatedCorpus, TranscriptDescription, UtteranceDesc,
    build_chat,
};

/// Create a minimal valid CHAT file that conforms to the File Format and Header sections of the manual.
///
/// The generated transcript always contains the required `@UTF8`, `@Begin`, `@End`, `@Languages`, `@Participants`, and `@ID` headers.
/// These headers establish the file encoding, participant list, and utterance metadata that the manual describes before any tiers are parsed.
///
/// Generates a valid CHAT file with:
/// - Required `@UTF8` header
/// - Required `@Begin` and `@End` markers
/// - Required `@Languages`, `@Participants`, and `@ID` headers
/// - Optional utterance line
///
/// # Arguments
///
/// * `output` - Output file path (None = print to stdout)
/// * `speaker` - Speaker code (e.g., "CHI", "MOT")
/// * `language` - ISO 639-3 language code (e.g., "eng", "spa")
/// * `role` - Participant role, already one of CHAT's (clap reads `--role`)
/// * `corpus` - Corpus identifier (e.g., "corpus", "mydata")
/// * `utterance` - Optional utterance content
///
/// When an utterance is provided, it becomes the first utterance line (Main Tier) in the file so callers can start
/// from a ready-to-parse transcript. The generated structure follows the CHAT manual’s canonical ordering so downstream
/// validation/alignment tools see predictable headers.
pub fn create_new_file(
    output: Option<&Path>,
    speaker: &str,
    language: &str,
    role: StandardRole,
    corpus: &str,
    utterance: Option<&str>,
) -> crate::exit_codes::CommandResult {
    let content = match build_validated(speaker, language, role, corpus, utterance, output) {
        Ok(text) => text,
        Err(why) => {
            eprintln!("Error: {why}");
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    // Write to output
    match output {
        Some(path) => {
            let write =
                || -> Result<(), talkbank_transform::report_destination::ReportDestinationError> {
                    let destination =
                        talkbank_transform::report_destination::StagedReportDestination::admit(
                            path,
                            [],
                        )?;
                    let mut writer = destination.into_writer()?;
                    writer.write_all(content.as_bytes())?;
                    writer.finish()?.publish()?;
                    Ok(())
                };
            if let Err(e) = write() {
                eprintln!("Error writing file: {}", e);
                return Err(crate::exit_codes::ReportedFailure::Input.into());
            }
            eprintln!("✓ Created {}", path.display());
        }
        None => {
            out!("{content}");
        }
    }
    Ok(())
}

/// Describe the file this command writes, for the shared CHAT builder.
///
/// # Why a description and not lines
///
/// `talkbank_transform::build_chat` is the project's general CHAT-generation
/// entry point, used by format converters and documented as the path "for
/// any converter". This command assembled its own `Vec<Line>` instead, which
/// made it a second owner of what a minimal file's header block IS: a header
/// added to `build_header_lines` would not have reached `new-file`, and
/// nothing would have caught the drift.
///
/// The struct literal is deliberate over a builder: a new
/// `TranscriptDescription` field breaks this line rather than silently
/// defaulting, which is the failure worth having.
fn describe(
    speaker: SpeakerSpelling,
    language: LanguageCode,
    role: StandardRole,
    corpus: StatedCorpus,
    utterance: Option<FirstUtterance<'_>>,
) -> TranscriptDescription {
    TranscriptDescription {
        langs: NonEmptyVec::new(language, []),
        participants: NonEmptyVec::new(ParticipantDesc::new(speaker, role, corpus), []),
        media: None,
        pid: None,
        date: None,
        situation: None,
        options: None,
        transcriber: None,
        // The flag's text is CHAT the user typed, so it takes the builder's
        // text route.
        body: utterance
            .map(|FirstUtterance { speaker, text }| {
                BodyItem::Utterance(UtteranceDesc::new(
                    speaker,
                    MainTierInput::Text(text.to_string()),
                ))
            })
            .into_iter()
            .collect(),
    }
}

/// The `--utterance` line: its text, nonblank, and the speaker admitted as
/// one a main tier can carry. Made only by [`first_utterance`].
struct FirstUtterance<'a> {
    speaker: MainTierSpeaker,
    text: &'a str,
}

/// Read the `--utterance` flag. A blank one asks for no utterance, as an
/// absent one does: the builder refuses blank text, so the command omits the
/// body item rather than handing it a line to drop. Only a file that has an
/// utterance needs `--speaker` to be a main-tier speaker (at most eight
/// characters); a speaker only declared in the headers has no length limit,
/// so the declared spelling goes on to the length rule only here.
fn first_utterance<'a>(
    speaker: &SpeakerSpelling,
    utterance: Option<&'a str>,
) -> Result<Option<FirstUtterance<'a>>, String> {
    utterance
        .filter(|text| !text.trim().is_empty())
        .map(|text| {
            speaker
                .clone()
                .on_main_tier()
                .map(|speaker| FirstUtterance { speaker, text })
                .map_err(|refusal| speaker_refusal(speaker.as_code().as_str(), refusal))
        })
        .transpose()
}

/// The `--speaker` flag's refusal by either speaker-code rule, naming the flag.
fn speaker_refusal(code: &str, refusal: impl std::fmt::Display) -> String {
    format!("--speaker: Speaker ID '{code}' {refusal}")
}

/// Build and serialize only a model accepted by the validation boundary.
fn build_validated(
    speaker: &str,
    language: &str,
    role: StandardRole,
    corpus: &str,
    utterance: Option<&str>,
    output: Option<&Path>,
) -> Result<String, String> {
    // The FLAGS are this command's input, so their names are this command's to
    // report, and this is where they become the typed values `build_chat`
    // takes. A blank language is refused here, before `LanguageCode::new`
    // (which refuses only the empty string) could admit one.
    if language.trim().is_empty() {
        return Err("--language cannot be empty".to_string());
    }
    let language = LanguageCode::new(language).map_err(|e| format!("--language: {e}"))?;
    let corpus = StatedCorpus::new(corpus).map_err(|_| "--corpus cannot be empty".to_string())?;
    // The participant's code meets the character rule (nonempty, the
    // parsers' speaker class), which is all a declared code must meet; the
    // utterance's speaker is the same proof taken on to the main-tier
    // length rule.
    let speaker = SpeakerSpelling::admit(SpeakerCode::new(speaker))
        .map_err(|refusal| speaker_refusal(speaker, refusal))?;
    let utterance = first_utterance(&speaker, utterance)?;

    let desc = describe(speaker, language, role, corpus, utterance);
    let file = build_chat(desc).map_err(|e| e.to_string())?;

    // Rules about a transcript's own file name (E531) compare against the stem
    // the file will be WRITTEN as, so the destination is what to validate under.
    let errors = ErrorCollector::new();

    // Rules about a transcript's own file name (E531) compare against the stem
    // it will be WRITTEN as, so the destination is what to validate under.
    // `Anonymous` for stdout is a DECISION: with no file there is no file name,
    // so those rules correctly do not run.
    let name = match output {
        Some(path) => TranscriptName::for_path(path),
        None => TranscriptName::Anonymous,
    };

    let validated = file
        .validate_construction(talkbank_model::RuleSelection::new(), &errors, name)
        .map_err(|failure| {
            format!(
                "the requested file does not validate, so it was not written. \
                 `chatter validate` would reject it:\n{failure}"
            )
        })?;
    Ok(validated.to_chat_string())
}

#[cfg(test)]
mod tests {
    use super::{StandardRole, build_validated};

    /// Guards: An empty language from argv is refused with the relevant flag name.
    /// Kind: boundary
    /// Not a type: The builder requires an admitted language code. This raw
    ///   string must fail before construction and identify the CLI option.
    /// State: No external state. The check submits a literal empty argument.
    /// Concurrency: All inputs and the result are local to the test.
    #[test]
    fn an_empty_language_is_refused_by_name() -> Result<(), String> {
        let why = build_validated("CHI", "", StandardRole::TargetChild, "corpus", None, None)
            .err()
            .ok_or("an empty language code must be refused")?;
        assert!(why.contains("--language"), "{why}");
        Ok(())
    }

    /// Guards: A speaker the character rule refuses is refused at the flag, with or without an
    ///   utterance, and a speaker longer than a main tier allows is refused only when it speaks.
    /// Kind: boundary
    /// Not a type: `SpeakerSpelling` and `MainTierSpeaker` are the admissions; this checks that
    ///   argv text reaches the right one and the refusal names the CLI option.
    /// State: No external state. Each check submits literal arguments.
    /// Concurrency: All inputs and results are local to the test.
    #[test]
    fn the_speaker_flag_is_admitted_as_a_declared_code() -> Result<(), String> {
        for utterance in [None, Some("hello .")] {
            let why = build_validated(
                "C:HI",
                "eng",
                StandardRole::TargetChild,
                "corpus",
                utterance,
                None,
            )
            .err()
            .ok_or("a colon in a speaker code must be refused")?;
            assert!(why.contains("--speaker"), "{why}");
        }
        let long = "PARTICIPANT";
        build_validated(long, "eng", StandardRole::TargetChild, "corpus", None, None)?;
        let why = build_validated(
            long,
            "eng",
            StandardRole::TargetChild,
            "corpus",
            Some("hello ."),
            None,
        )
        .err()
        .ok_or("a main tier's speaker is at most eight characters")?;
        assert!(why.contains("--speaker"), "{why}");
        Ok(())
    }
}
