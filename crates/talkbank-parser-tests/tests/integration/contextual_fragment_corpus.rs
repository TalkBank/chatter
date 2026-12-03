//! Canonical public-fragment regressions for context and original-source ownership.
//! Models are obtained by parsing; synthetic fault injection stays in its own deck.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use talkbank_model::{
    ChatOptionFlag, ChatParser, ErrorCollector, FragmentSemanticContext, KnownChatOptionFlag,
};
use talkbank_parser::TreeSitterParser;

/// Expose only the public contract, not similarly named concrete conveniences.
fn parser() -> impl ChatParser {
    TreeSitterParser::new().expect("grammar loads")
}

// Test concurrency talkbank-parser-tests-contextual-fragment-corpus-isolation: each case owns its
// parser, contexts, words and diagnostic collectors. Immutable source bytes are borrowed during
// each explicit origin transition.

// Test state talkbank-parser-tests-contextual-fragment-corpus-state: actual native fragment calls
// and immutable authored E720 sources exercise parser/coordinate behavior. Contexts, model words,
// completed findings and origin-translated expectations are local in-memory values; no mutable
// filesystem or external process is needed.

/// Policy and source ownership through the canonical public API, not merely
/// agreement between two backends. Non-lexical markers do not turn an omission
/// into an ordinary shortening; an explicitly omitted word keeps its category.
/// Guards: Contextual omission admission uses actual CA shape and preserves legal shortening
///   controls
/// Kind: contract
/// Not a type: FragmentSource admits caller-origin coordinates and normalization shape retains
///   source/category authority; typed option flags select current CA semantics without certifying
///   whole-source validity. The café omission, overlap and replacement fragments must reject
///   without CA while shortening, omission-prefix and prosody controls remain accepted under all
///   four flag sets.
/// State: [talkbank-parser-tests-contextual-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-contextual-fragment-corpus-isolation]
#[test]
fn contextual_admission_uses_the_normalization_shape_owner() {
    let p = parser();
    for offset in [0, "@Comment:\tPréface café\n".len()] {
        for option_flags in [
            vec![],
            vec![ChatOptionFlag::Known(KnownChatOptionFlag::NoAlign)],
            vec![ChatOptionFlag::Known(KnownChatOptionFlag::Ca)],
            vec![
                ChatOptionFlag::Known(KnownChatOptionFlag::Ca),
                ChatOptionFlag::Known(KnownChatOptionFlag::NoAlign),
            ],
        ] {
            let context = FragmentSemanticContext::from_flags(&option_flags);
            for input in [
                "*CHI:\t(café) .\n",
                "*CHI:\t⌊(café) .\n",
                "*CHI:\tword [: (café)] .\n",
            ] {
                let errors = ErrorCollector::new();
                let parsed = p.parse_main_tier_with_context(input, offset, &context, &errors);
                if context
                    .conversation_mode()
                    .has_effect(talkbank_model::model::CaOptionEffect::ParentheticalIsCaOmission)
                {
                    assert!(parsed.is_parsed(), "{input:?}");
                    assert!(errors.is_empty(), "{:?}", errors.to_vec());
                } else {
                    assert!(parsed.is_rejected(), "{input:?}");
                    let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
                        .expect("context refusal is a data finding");
                    assert!(completed.diagnostics().iter().any(|error| error.is_error()));
                }
            }
            for input in [
                "*CHI:\t(be)cause .\n",
                "*CHI:\t0(café) .\n",
                "*CHI:\tcafé ↗\n",
            ] {
                let errors = ErrorCollector::new();
                assert!(
                    p.parse_main_tier_with_context(input, offset, &context, &errors)
                        .is_parsed(),
                    "{input:?}"
                );
                assert!(errors.is_empty(), "{:?}", errors.to_vec());
            }
        }
    }
}

/// Container metadata must not claim that the adapter-supplied tier label came
/// from the caller's body. The source owner projects before exposing the tier.
/// Guards: Fragment container spans include only caller bytes including real endings and empty
///   boundaries
/// Kind: boundary
/// Not a type: FragmentSource admits caller-origin coordinates and normalization shape retains
///   source/category authority; typed option flags select current CA semantics without certifying
///   whole-source validity. Actual MOR/com body input under LF/CRLF and origins zero/25 must never
///   expose synthetic tier-label bytes in container locations.
/// State: [talkbank-parser-tests-contextual-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-contextual-fragment-corpus-isolation]
#[test]
fn body_fragment_container_spans_exclude_synthetic_labels() {
    let p = parser();
    let input = "n|café .";
    for offset in [0, 25] {
        let errors = ErrorCollector::new();
        let tier = p
            .parse_mor_tier(input, offset, &errors)
            .into_option()
            .unwrap();
        assert_eq!(
            tier.location,
            talkbank_model::Location::Located(talkbank_model::Span::new(
                offset,
                offset + input.len()
            ))
        );
        assert!(errors.is_empty());
        for ending in ["\n", "\r\n"] {
            let source = format!("{input}{ending}");
            let errors = ErrorCollector::new();
            let tier = p
                .parse_mor_tier(&source, offset, &errors)
                .into_option()
                .unwrap();
            assert_eq!(
                tier.location,
                talkbank_model::Location::Located(talkbank_model::Span::new(
                    offset,
                    offset + source.len()
                ))
            );
            assert!(errors.is_empty());
            let source = format!("%com:\t{ending}");
            let errors = ErrorCollector::new();
            let tier = p
                .parse_dependent_tier(&source, offset, &errors)
                .into_option()
                .unwrap();
            assert_eq!(
                tier.location(),
                talkbank_model::Location::Located(talkbank_model::Span::new(
                    offset,
                    offset + source.len()
                ))
            );
            assert!(errors.is_empty());
        }
        let errors = ErrorCollector::new();
        // An empty body still has the admitted boundary: the tier is located
        // at the caller's offset, with zero width, never left unlocated.
        let empty = p.parse_com_tier("", offset, &errors).into_option().unwrap();
        assert_eq!(
            empty.location,
            talkbank_model::Location::Located(talkbank_model::Span::new(offset, offset))
        );
        assert!(errors.is_empty());
    }
}

/// Empty input still has a unique caller boundary; an empty rejection is not
/// permission to leave a diagnostic at document byte zero.
/// Guards: Empty header refusal locates the caller insertion point
/// Kind: boundary
/// Not a type: FragmentSource admits caller-origin coordinates and normalization shape retains
///   source/category authority; typed option flags select current CA semantics without certifying
///   whole-source validity. The real public parse_header adapter must emit rejection findings at
///   zero-width origins zero and 25, independently of wrapper-generated context.
/// State: [talkbank-parser-tests-contextual-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-contextual-fragment-corpus-isolation]
#[test]
fn empty_fragment_diagnostics_use_the_admitted_document_boundary() {
    let p = parser();
    for offset in [0, 25] {
        let errors = ErrorCollector::new();
        assert!(p.parse_header("", offset, &errors).is_rejected());
        assert!(!errors.is_empty());
        for error in errors.to_vec() {
            assert_eq!(
                error.location.span().expect("located diagnostic"),
                talkbank_model::Span::new(offset, offset)
            );
        }
    }
}

/// Reapplying the shared owner to an already interpreted, parsed word must
/// preserve its meaning, original spelling and source coordinates.
/// Guards: Reapplied CA normalization preserves category spelling and original source coordinates
/// Kind: contract
/// Not a type: FragmentSource admits caller-origin coordinates and normalization shape retains
///   source/category authority; typed option flags select current CA semantics without certifying
///   whole-source validity. Actual café omission/shortening shapes parsed under CA and CA-NoAlign
///   must remain exactly equal after the shared normalizer runs again.
/// State: [talkbank-parser-tests-contextual-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-contextual-fragment-corpus-isolation]
#[test]
fn contextual_word_normalization_is_a_source_preserving_fixed_point() {
    let p = parser();
    for flags in [
        vec![ChatOptionFlag::Known(KnownChatOptionFlag::Ca)],
        vec![
            ChatOptionFlag::Known(KnownChatOptionFlag::Ca),
            ChatOptionFlag::Known(KnownChatOptionFlag::NoAlign),
        ],
    ] {
        let context = FragmentSemanticContext::from_flags(&flags);
        for offset in [0, 25] {
            for (index, input) in ["(café)", "⌊(café)", "(be)cause", "0(café)"]
                .into_iter()
                .enumerate()
            {
                let errors = ErrorCollector::new();
                let mut word = p
                    .parse_word_with_context(input, offset, &context, &errors)
                    .into_option()
                    .expect("declared contextual word");
                assert!(errors.is_empty(), "{:?}", errors.to_vec());
                if index < 2 {
                    assert_eq!(
                        word.category(),
                        Some(&talkbank_model::WordCategory::CAOmission)
                    );
                }
                let expected = word.clone();
                talkbank_model::model::content::word::ca::normalize_ca_omission_word(&mut word);
                assert_eq!(word, expected, "{input:?} at {offset}");
            }
        }
    }
}

/// Real alignment findings supply secondary labels; rebasing must exercise
/// those labels positively rather than passing a vacuous empty-label check.
/// Guards: Real MOR-GRA mismatch labels retain both source intervals through origin shifts
/// Kind: contract
/// Not a type: FragmentSource admits caller-origin coordinates and normalization shape retains
///   source/category authority; typed option flags select current CA semantics without certifying
///   whole-source validity. E720 legal and mismatched sources must supply real two-label findings
///   whose primary/secondary spans shift exactly under the FragmentSource error sink.
/// State: [talkbank-parser-tests-contextual-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-contextual-fragment-corpus-isolation]
#[test]
fn declared_alignment_labels_preserve_original_coordinates_under_rebasing() {
    use talkbank_model::{ErrorCode, ErrorSink, FragmentSource, Span, TranscriptName};
    use talkbank_parser_tests::repo_paths::spec_example;

    let p = parser();
    for (fixture, mismatch) in [
        ("rules/E720/clitic-control.cha", false),
        ("rules/E720/clitic-terminator-relation-missing.cha", true),
        ("rules/E720/clitic-terminator-relation-doubled.cha", true),
    ] {
        let input = spec_example(fixture);
        let parse_errors = ErrorCollector::new();
        let mut file = p
            .parse_chat_file(&input, 0, &parse_errors)
            .into_option()
            .expect("declared alignment syntax");
        assert!(
            parse_errors.is_empty(),
            "{fixture}: {:?}",
            parse_errors.to_vec()
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let produced = errors
            .to_vec()
            .into_iter()
            .filter(|error| error.code == ErrorCode::MorGraCountMismatch)
            .collect::<Vec<_>>();
        if !mismatch {
            assert!(produced.is_empty(), "legal chunk-count control {fixture}");
            continue;
        }
        assert!(!produced.is_empty(), "missing declared mismatch: {fixture}");
        let local = produced;
        for error in &local {
            assert_eq!(error.labels.len(), 2, "{fixture}: {error:?}");
            // Alignment produces raw source ranges; SourceDiagnostic owns
            // later presentation enhancement. Never manufacture raw context.
            assert!(error.context.is_none(), "raw alignment finding: {fixture}");
            for span in std::iter::once(error.location.span().expect("located diagnostic"))
                .chain(error.labels.iter().map(|label| label.span))
            {
                assert!(input.get(span.start()..span.end()).is_some());
            }
        }
        for origin in [0, 25] {
            let source = FragmentSource::new(&input, origin).expect("admitted source range");
            let rebased = ErrorCollector::new();
            source.error_sink(&rebased).report_vec(local.clone().into());
            let mut expected = local.clone();
            for error in &mut expected {
                error.location = error
                    .location
                    .rebased(|span| Span::new(span.start() + origin, span.end() + origin));
                for label in &mut error.labels {
                    label.span = Span::new(label.span.start() + origin, label.span.end() + origin);
                }
            }
            assert_eq!(rebased.to_vec(), expected, "{fixture} at {origin}");
        }
    }
}
