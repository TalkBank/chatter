//! Both parser backends read fragments alike: whitespace around a header
//! line (on a header fragment and in a whole file), and the refusal of an
//! utterance fragment holding two utterances. Also the real-backend witness
//! of a file-level record line.
//!
//! The rule: a header line starts with its `@` and ends with at most one
//! line ending. Trailing spaces or tabs after the content are admitted only
//! where the grammar has a place for them: `@Languages`, `@Media` and
//! `@Options` (its `header_trailing_space`), and the free-text headers,
//! whose content they are part of (a later rule may still refuse that
//! content, as E518 does for `@Date`). After a header with no content
//! (`@UTF8`, `@Begin`, `@End`, `@New Episode`, `@Blank`) or a single value
//! (`@Number`, `@Recording Quality`, `@Transcription`, `@L1 of`) or a
//! structured body (`@ID`, `@Types`, `@Page`) they are E316. re2c once read
//! `@UTF8 ` as an unknown header with nothing reported, trimmed trailing
//! whitespace after single values, and admitted a blank line after a header
//! fragment; Tree-sitter trimmed whitespace around labelled fragments and
//! admitted a blank line after a header fragment.

use talkbank_model::{ChatParser, ErrorCode, ErrorCollector, ParseOutcome};

/// Whether the grammar admits trailing whitespace after the header's
/// content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Trailing {
    /// A place for it: `header_trailing_space`, or free-text content.
    Admitted,
    /// No place for it: E316.
    Refused,
}

/// One header line of each kind, as written in a valid file.
const HEADERS: &[(&str, Trailing)] = &[
    ("@UTF8", Trailing::Refused),
    ("@Begin", Trailing::Refused),
    ("@End", Trailing::Refused),
    ("@New Episode", Trailing::Refused),
    ("@Blank", Trailing::Refused),
    ("@Languages:\teng", Trailing::Admitted),
    ("@Participants:\tCHI Target_Child", Trailing::Admitted),
    (
        "@ID:\teng|corpus|CHI|||||Target_Child|||",
        Trailing::Refused,
    ),
    ("@Options:\tCA", Trailing::Admitted),
    ("@Media:\tsample, audio", Trailing::Admitted),
    ("@Date:\t04-JAN-2020", Trailing::Admitted),
    ("@Comment:\thello there", Trailing::Admitted),
    ("@Location:\tPittsburgh", Trailing::Admitted),
    ("@Situation:\tplaying", Trailing::Admitted),
    ("@Activities:\tplaying", Trailing::Admitted),
    ("@Transcriber:\tJane", Trailing::Admitted),
    ("@Time Duration:\t10:00-10:30", Trailing::Admitted),
    ("@Time Start:\t10:00", Trailing::Admitted),
    ("@Types:\tlong, toyplay, TD", Trailing::Refused),
    ("@PID:\t11312/c-00016447-1", Trailing::Admitted),
    ("@Bck:\tsomething", Trailing::Admitted),
    ("@Warning:\tsomething", Trailing::Admitted),
    ("@Font:\tCAfont:13:0", Trailing::Admitted),
    ("@Number:\t1", Trailing::Refused),
    ("@Recording Quality:\t1", Trailing::Refused),
    ("@Transcription:\teasy", Trailing::Refused),
    ("@Room Layout:\tsomething", Trailing::Admitted),
    ("@Tape Location:\tsomething", Trailing::Admitted),
    ("@Window:\t0_0_100_100_0_0", Trailing::Admitted),
    ("@Page:\t1", Trailing::Refused),
    ("@Videos:\tsomething", Trailing::Admitted),
    ("@Birth of CHI:\t01-JAN-2018", Trailing::Admitted),
    ("@Birthplace of CHI:\tPittsburgh", Trailing::Admitted),
    ("@L1 of CHI:\teng", Trailing::Refused),
    ("@Exceptions:\tsomething", Trailing::Admitted),
];

/// The valid file each header line is placed in: replacing the line of its
/// own kind, or inserted before `@End`.
const BASE: &[&str] = &[
    "@UTF8",
    "@Begin",
    "@Languages:\teng",
    "@Participants:\tCHI Target_Child",
    "@ID:\teng|corpus|CHI|||||Target_Child|||",
    "@End",
];

fn file_with(line: &str, header: &str) -> String {
    let kind = |text: &str| text.split(':').next().unwrap_or(text).trim().to_owned();
    let mut lines: Vec<&str> = BASE.to_vec();
    match lines.iter().position(|base| kind(base) == kind(header)) {
        Some(slot) => lines[slot] = line,
        None => lines.insert(lines.len() - 1, line),
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// One backend's reading: whether the fragment was admitted, its codes, and
/// the whole file's parse codes, each sorted.
#[derive(Debug, PartialEq, Eq)]
struct Reading {
    fragment_admitted: bool,
    fragment: Vec<ErrorCode>,
    whole: Vec<ErrorCode>,
}

fn sorted(errors: ErrorCollector) -> Vec<ErrorCode> {
    let mut codes: Vec<_> = errors.into_vec().into_iter().map(|e| e.code).collect();
    codes.sort_by_key(|code| code.as_str());
    codes
}

fn read(parser: &impl ChatParser, fragment: &str, file: &str) -> Reading {
    let errors = ErrorCollector::new();
    let fragment_admitted = matches!(
        parser.parse_header(fragment, 0, &errors),
        ParseOutcome::Parsed(_)
    );
    let fragment = sorted(errors);
    let errors = ErrorCollector::new();
    let _ = parser.parse_chat_file(file, 0, &errors);
    Reading {
        fragment_admitted,
        fragment,
        whole: sorted(errors),
    }
}

/// Guards: the two backends agree, header kind by header kind, on trailing whitespace after
///   the content, leading whitespace, and a second line ending, both on a header fragment and
///   in a whole file, and the codes are the rule's: E316 for trailing whitespace the grammar
///   has no place for, E600 for a fragment that is not one header line. See the module
///   documentation for the defects on each backend this replaced.
/// Kind: policy
/// Not a type: which bytes around a header each grammar admits is a property of two
///   independently written grammars; only reading the same bytes with both shows agreement.
/// State: none, one parser of each backend and in-memory inputs.
/// Concurrency: none, every input is parsed in sequence with its own collector.
#[test]
fn both_backends_read_header_whitespace_alike() {
    let tree_sitter = talkbank_parser::TreeSitterParser::new().expect("grammar");
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    for &(header, trailing) in HEADERS {
        let cases = [
            ("as written", header.to_owned(), format!("{header}\n")),
            (
                "trailing whitespace",
                format!("{header} "),
                format!("{header} "),
            ),
            (
                "leading whitespace",
                format!(" {header}"),
                format!(" {header}"),
            ),
            (
                "a second line ending",
                header.to_owned(),
                format!("{header}\n\n"),
            ),
        ];
        for (case, line, fragment) in cases {
            let file = file_with(&line, header);
            let ours = read(&tree_sitter, &fragment, &file);
            let theirs = read(&re2c, &fragment, &file);
            let context = format!("{header:?}, {case}");
            // Both refuse a leading space before the file's first two lines,
            // but Tree-sitter reads the damaged prelude as unparsable content
            // and re2c as an unsupported line: the fragment and every other
            // line agree, so only the whole-file code differs there.
            let prelude = case == "leading whitespace" && matches!(header, "@UTF8" | "@Begin");
            if prelude {
                assert_eq!(ours.whole, [ErrorCode::UnparsableContent], "{context}");
                assert_eq!(theirs.whole, [ErrorCode::UnexpectedLineType], "{context}");
                assert_eq!(
                    (ours.fragment_admitted, &ours.fragment),
                    (theirs.fragment_admitted, &theirs.fragment),
                    "{context}"
                );
            } else {
                assert_eq!(ours, theirs, "{context}");
            }
            let refused = |codes: &[ErrorCode]| Reading {
                fragment_admitted: false,
                fragment: codes.to_vec(),
                whole: ours.whole.clone(),
            };
            match case {
                "as written" => assert_eq!(
                    ours,
                    Reading {
                        fragment_admitted: true,
                        fragment: vec![],
                        whole: vec![],
                    },
                    "{context}"
                ),
                "trailing whitespace" => match trailing {
                    Trailing::Admitted => assert_eq!(
                        ours,
                        Reading {
                            fragment_admitted: true,
                            fragment: vec![],
                            whole: vec![],
                        },
                        "{context}"
                    ),
                    Trailing::Refused => {
                        assert_eq!(ours, refused(&[ErrorCode::UnparsableContent]), "{context}");
                        assert_eq!(ours.whole, [ErrorCode::UnparsableContent], "{context}");
                    }
                },
                _ => {
                    assert_eq!(
                        ours,
                        refused(&[ErrorCode::TierValidationError]),
                        "{context}"
                    );
                }
            }
        }
    }
}

/// Guards: an utterance fragment holding two utterances is refused for its cardinality on
///   both backends even when the first utterance's parse reported an error: a second
///   utterance is the caller's own defect, not a consequence of the first one's damage. The
///   no-cascade rule once suppressed it, so the caller learned only of the first error.
/// Kind: policy
/// Not a type: which refusals are consequences of an earlier error is a policy choice over
///   run-time diagnostics; `UtteranceCardinalityError` names the two cases and this pins that
///   only `Missing` is treated as a consequence.
/// State: none, one parser of each backend and an in-memory input.
/// Concurrency: none, the two backends parse the one input in turn, each into its own collector.
#[test]
fn a_second_utterance_is_reported_after_a_damaged_first() {
    let input = "*CHI:\thello [ .\n*CHI:\tbye .\n";
    let tree_sitter = talkbank_parser::TreeSitterParser::new().expect("grammar");
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let cardinality = |parser: &dyn Fn(&ErrorCollector) -> bool| {
        let errors = ErrorCollector::new();
        let admitted = parser(&errors);
        let messages: Vec<_> = errors.into_vec().into_iter().map(|e| e.message).collect();
        assert!(!admitted, "{messages:?}");
        assert!(
            messages.len() >= 2,
            "the first utterance's error is reported: {messages:?}"
        );
        messages
            .iter()
            .any(|message| message.contains("multiple utterances"))
    };
    assert!(cardinality(&|errors| matches!(
        tree_sitter.parse_utterance(input, 0, errors),
        ParseOutcome::Parsed(_)
    )));
    assert!(cardinality(&|errors| matches!(
        re2c.parse_utterance(input, 0, errors),
        ParseOutcome::Parsed(_)
    )));
}

/// Guards: a real backend's file-level record line ([`talkbank_model::Line::Record`]) is
///   refused by every whole-file route: editing access, error-free admission and model JSON
///   import. The model-crate witness builds its record by hand; this one is a Tree-sitter parse.
/// Kind: contract
/// Not a type: the record is a line, so copies carry it by construction; what remains is that
///   a real parse places one and each admission refuses it. Of every authored reference and
///   specification input, only the empty file (`spec/rules/E003/an-empty-file.cha`, an error
///   with no line to hold it) yields a record, and only on Tree-sitter: no otherwise valid
///   multi-line input reaches one on either backend (each places a located error on its
///   line), and re2c reports nothing at parse time for an empty file (validation reports
///   E003), so no re2c parse yields one.
/// State: none, one Tree-sitter parser and an authored spec file read at compile time.
/// Concurrency: none, the parse owns its collector.
#[test]
fn a_real_parse_record_line_is_refused_by_every_admission() {
    let source = include_str!("../../../../spec/rules/E003/an-empty-file.cha");
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar");
    let errors = ErrorCollector::new();
    let parsed = ChatParser::parse_chat_file(&parser, source, 0, &errors)
        .into_option()
        .expect("an empty file still has a model");
    assert_eq!(
        parsed.file_recovery(),
        Some(talkbank_model::model::FileRecovery::UnplacedError)
    );
    assert!(
        parsed
            .lines()
            .iter()
            .any(|line| matches!(line, talkbank_model::Line::Record(_)))
    );
    let json = serde_json::to_string(&parsed).expect("model JSON");
    assert!(matches!(
        talkbank_model::validation::ValidChatFile::from_json(
            &json,
            talkbank_model::model::TranscriptName::Anonymous
        ),
        Err(talkbank_model::validation::JsonImportRefusal::Recovered(_))
    ));
    assert!(
        talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
            file: parsed.clone(),
            diagnostics: errors.into_vec(),
        })
        .is_err()
    );
    assert!(parsed.into_editable().is_err());
}
