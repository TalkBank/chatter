// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

use talkbank_model::ChatParser;
use talkbank_model::ErrorCollector;
use talkbank_model::FragmentSemanticContext;
use talkbank_parser::TreeSitterParser;

fn parser() -> TreeSitterParser {
    TreeSitterParser::new().expect("grammar loads")
}

// Test state native-parser-embedded-bytes: a parser owned by the test, with its own diagnostic
// collector, reads immutable CHAT bytes held in memory (literals, or reference and spec files
// compiled in with include_str!); those bytes decide recovery and the emitted model, and nothing
// reads the filesystem, the network or a process at run time.

/// Guards: Direct fragments preserve caller origins and UTF8 byte extents.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The café word and speaker ranges
///   must equal original bytes at origins zero two hundred and one thousand.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn direct_fragment_spans_do_not_subtract_a_nonexistent_wrapper() {
    let p = parser();
    for offset in [0, 200, 1000] {
        let errors = ErrorCollector::new();
        let word = p.parse_word("café", offset, &errors).into_option().unwrap();
        assert_eq!(
            word.location,
            talkbank_model::Location::Located(talkbank_model::Span::new(
                offset,
                offset + "café".len()
            ))
        );
        let main = p
            .parse_main_tier("*CHI:\thello .", offset, &errors)
            .into_option()
            .unwrap();
        assert_eq!(
            main.speaker_location,
            talkbank_model::Location::Located(talkbank_model::Span::new(offset + 1, offset + 4))
        );
        assert!(errors.is_empty());
    }
}

/// Guards: Direct fragment rejection reports document-relative diagnostic positions.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Malformed word and main-tier
///   strings must translate actual native findings through each supplied origin.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn direct_fragment_diagnostics_add_the_document_origin() {
    let p = parser();
    check_fragment_diagnostics("hello@@", |offset, errors| {
        assert!(p.parse_word("hello@@", offset, errors).is_rejected());
    });
    check_fragment_diagnostics("*CHI:\thello } .", |offset, errors| {
        assert!(
            p.parse_main_tier("*CHI:\thello } .", offset, errors)
                .is_rejected()
        );
    });
}

/// Guards: Header fragments reject a second header after the selected one.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Two raw multi-header strings must
///   fail complete consumption at the header fragment entry point.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn header_fragment_must_account_for_the_whole_input() {
    let p = parser();
    for input in [
        "@Languages:\teng\n@Comment:\tsecond header",
        "@Comment:\tfirst header\n@Date:\t01-JAN-2020",
    ] {
        let errors = ErrorCollector::new();
        assert!(
            p.parse_header(input, 200, &errors).is_rejected(),
            "accepted only part of {input:?}"
        );
        assert!(!errors.is_empty());
    }
}

/// Guards: Header fragments accept folded content and complete line endings.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Languages LF and Unicode comment
///   CRLF or continuation bytes exercise actual wrapper extent admission.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn complete_header_fragment_accepts_folded_content_and_line_endings() {
    let p = parser();
    for input in [
        "@Languages:\teng\n",
        "@Comment:\tcafé\r\n",
        "@Comment:\tfirst line\n\tcontinued content",
    ] {
        let errors = ErrorCollector::new();
        assert!(p.parse_header(input, 200, &errors).is_parsed(), "{input:?}");
        assert!(errors.is_empty());
    }
}

/// Guards: Unlocated header recovery reports the complete caller input.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The overlong repeated language
///   list must keep exact original context and full input extent at both origins.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn unlocated_header_reports_the_callers_source_and_origin() {
    let p = parser();
    // This malformed line prevents the wrapper's header lookup from finding
    // the requested CST node. That failure still belongs to this input.
    let input = format!("@Languages:\t{}a", "eng, ".repeat(60));
    for offset in [0, 200] {
        let errors = ErrorCollector::new();
        assert!(p.parse_header(&input, offset, &errors).is_rejected());
        let errors = errors.into_vec();
        assert!(!errors.is_empty());
        for error in errors {
            assert_eq!(
                error.location.span().expect("located diagnostic"),
                talkbank_model::Span::new(offset, offset + input.len())
            );
            let context = error.context.expect("diagnostic source");
            assert_eq!(context.source_text, input);
            assert_eq!(context.span, talkbank_model::Span::new(0, input.len()));
        }
    }
}

fn check_fragment_diagnostics(input: &str, parse: impl Fn(usize, &ErrorCollector)) {
    let local = ErrorCollector::new();
    parse(0, &local);
    let local = local.into_vec();
    assert!(!local.is_empty());
    let document = ErrorCollector::new();
    parse(200, &document);
    let document = document.into_vec();
    assert_eq!(local.len(), document.len());
    for (local, document) in local.iter().zip(&document) {
        assert!(
            local.location.span().expect("located diagnostic").end() <= input.len(),
            "{local:?}"
        );
        assert_eq!(local.code, document.code);
        assert_eq!(
            document
                .location
                .span()
                .expect("located diagnostic")
                .start(),
            local.location.span().expect("located diagnostic").start() + 200
        );
        assert_eq!(
            document.location.span().expect("located diagnostic").end(),
            local.location.span().expect("located diagnostic").end() + 200
        );
        assert_eq!(document.context, local.context);
        if let Some(context) = &local.context {
            assert!(
                context
                    .source_text
                    .get(context.span.start()..context.span.end())
                    .is_some(),
                "context must retain readable UTF-8 coordinates: {context:?}"
            );
        }
    }
}

/// Guards: Utterance rejection removes its own synthetic document wrapper.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The literal unmatched closing
///   brace must yield diagnostics bounded by the caller utterance and translated origin.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn utterance_fragment_diagnostics_remove_only_the_real_wrapper() {
    let p = parser();
    let input = "*CHI:\thello } .";
    check_fragment_diagnostics(input, |offset, errors| {
        assert!(p.parse_utterance(input, offset, errors).is_rejected());
    });
}

/// Guards: Header rejection translates participant findings to document origin.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The incomplete CHI participant
///   declaration must retain caller-relative context and absolute diagnostic locations.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn header_fragment_diagnostics_add_the_document_origin() {
    let p = parser();
    let input = "@Participants:\tCHI";
    check_fragment_diagnostics(input, |offset, errors| {
        assert!(p.parse_header(input, offset, errors).is_rejected());
    });
}

/// Guards: Participant rejection removes its own synthetic header prefix.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The raw incomplete CHI
///   participant must not expose wrapper bytes through diagnostic locations.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn participant_fragment_diagnostics_remove_only_the_real_wrapper() {
    let p = parser();
    let input = "CHI";
    check_fragment_diagnostics(input, |offset, errors| {
        assert!(
            p.parse_participant_entry(input, offset, errors)
                .is_rejected()
        );
    });
}

/// Guards: Dependent fragment rejection preserves the original morphology recovery span.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The missing morphology category
///   in literal bar-we must report E702 over exactly the caller first three bytes.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn dependent_fragment_diagnostics_remove_only_the_real_wrapper() {
    let p = parser();
    let input = "|we v|go .";
    check_fragment_diagnostics(input, |offset, errors| {
        assert!(p.parse_mor_tier(input, offset, errors).is_rejected());
    });
    let errors = ErrorCollector::new();
    p.parse_mor_tier(input, 200, &errors);
    let errors = errors.into_vec();
    let malformed = errors
        .iter()
        .find(|e| e.code == talkbank_model::ErrorCode::InvalidMorphologyFormat)
        .expect("the typed MOR item retains E702 recovery");
    assert_eq!(
        malformed.location.span().expect("located diagnostic"),
        talkbank_model::Span::new(200, 203)
    );
    // The typed MOR item establishes this domain and exact span: the whole
    // whitespace-delimited item, as the other backend reports it.
}

/// Guards: Main-tier fragment admission observes the default CHAT option policy.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Literal parenthesized word syntax
///   must be rejected or diagnosed when the fragment has no CA context.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn public_main_tier_wrapper_rejects_ca_fragment_without_context() {
    let p = parser();
    let errors = ErrorCollector::new();
    let result = p.parse_main_tier("*CHI:\t(word) .", 0, &errors);
    assert!(result.into_option().is_none() || !errors.is_empty());
}

/// Guards: Main-tier fragment admission observes an explicit CA option.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The same parenthesized word
///   source must parse through the public context-aware main-tier method.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn public_main_tier_wrapper_accepts_ca_fragment_with_context() {
    let p = parser();
    let context =
        FragmentSemanticContext::for_mode(talkbank_model::validation::ConversationMode::Ca);
    let errors = ErrorCollector::new();
    let result = p.parse_main_tier_with_context("*CHI:\t(word) .", 0, &context, &errors);
    assert!(result.into_option().is_some());
}

/// Guards: Utterance fragment admission observes default CA restrictions.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Parenthesized main and MOR source
///   must be rejected or diagnosed without an explicitly supplied CA option.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn public_utterance_wrapper_rejects_ca_fragment_without_context() {
    let p = parser();
    let errors = ErrorCollector::new();
    let result = p.parse_utterance("*CHI:\t(word) .\n%mor:\tv|(word) .\n", 0, &errors);
    assert!(result.into_option().is_none() || !errors.is_empty());
}

/// Guards: Utterance fragment admission carries an explicit CA option.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. The public context-aware
///   utterance method must accept the actual parenthesized main-tier bytes.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn public_utterance_wrapper_accepts_ca_fragment_with_context() {
    let p = parser();
    let context =
        FragmentSemanticContext::for_mode(talkbank_model::validation::ConversationMode::Ca);
    let errors = ErrorCollector::new();
    let result = p.parse_utterance_with_context("*CHI:\t(word) .\n", 0, &context, &errors);
    assert!(result.into_option().is_some());
}

/// Guards: Utterance speaker coordinates follow the supplied source form.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Bare fragments trailing-LF
///   fragments and complete documents have different real prefix extents at two origins.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn utterance_coordinates_follow_the_actual_source_form() {
    let p = parser();
    for input in [
        "*CHI:\thello .",
        "*CHI:\thello .\n",
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|test|CHI|||||Child|||\n*CHI:\thello .\n@End\n",
    ] {
        for offset in [0, 200] {
            let errors = ErrorCollector::new();
            let utterance = p
                .parse_utterance(input, offset, &errors)
                .into_option()
                .unwrap_or_else(|| panic!("{input:?}: {:?}", errors.into_vec()));
            let speaker_start = input.find("CHI:\t").unwrap();
            assert_eq!(
                utterance.main.speaker_location,
                talkbank_model::Location::Located(talkbank_model::Span::new(
                    offset + speaker_start,
                    offset + speaker_start + 3
                ))
            );
        }
    }
}

/// Guards: Main-tier fragment ranges end at the original caller boundary.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. No-newline LF and CRLF input must
///   retain exact main and content ends without synthetic suffix bytes.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn main_tier_fragment_spans_end_with_the_callers_source() {
    let p = parser();
    for input in ["*CHI:\thello .", "*CHI:\thello .\n", "*CHI:\thello .\r\n"] {
        for offset in [0, 200] {
            let errors = ErrorCollector::new();
            let main = p
                .parse_main_tier(input, offset, &errors)
                .into_option()
                .unwrap();
            assert_eq!(
                main.location,
                talkbank_model::Location::Located(talkbank_model::Span::new(
                    offset,
                    offset + input.len()
                )),
                "{input:?}"
            );
            assert_eq!(
                main.content.location.span().expect("located").end(),
                offset + input.len()
            );
            assert!(errors.is_empty());
        }
    }
}

/// Guards: Main-tier fragments refuse trailing source after a complete utterance.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Raw trailing garbage and a second
///   main tier must fail whole-fragment consumption with findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn main_tier_fragment_rejects_unconsumed_source() {
    let p = parser();
    for input in [
        "*CHI:\thello .\ntrailing garbage\n",
        "*CHI:\thello .\n*CHI:\tmore .\n",
    ] {
        let errors = ErrorCollector::new();
        assert!(
            p.parse_main_tier(input, 0, &errors).is_rejected(),
            "{input:?}"
        );
        assert!(!errors.is_empty());
    }
}

/// MOR word parsing needs a companion terminator internally, but that suffix
/// is not source evidence for a caller's malformed word.
/// Guards: Morphology word diagnostics stay inside the caller source extent.
/// Kind: boundary
/// Not a type: Fragment input admission owns wrapper coordinates and semantic context before
///   lowering. Source-bound typed nodes retain native provenance. Malformed Unicode words null
///   bytes vertical tabs and injected headers must never expose the internal companion terminator.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn mor_word_diagnostics_never_expose_the_companion_terminator() {
    let p = parser();
    for input in [
        "|café",
        "n|café\0ignored",
        "n|café\u{b}",
        "n|café\n@Comment:\textra\n",
    ] {
        for offset in [0, 25] {
            let errors = ErrorCollector::new();
            assert!(p.parse_mor_word(input, offset, &errors).is_rejected());
            assert!(!errors.is_empty());
            for error in errors.to_vec() {
                assert!(
                    error.location.span().expect("located diagnostic").start() >= offset,
                    "{error:?}"
                );
                assert!(
                    error.location.span().expect("located diagnostic").end()
                        <= offset + input.len(),
                    "{error:?}"
                );
                if let Some(context) = error.context {
                    assert!(input.contains(context.source_text.as_str()), "{context:?}");
                    assert!(context.span.end() <= context.source_text.len());
                }
            }
        }
    }
}
