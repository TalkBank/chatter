//! Morphology admission and recovery through the public file parser.

use crate::fixture_utils::NativeSource;
use std::borrow::Cow;
use talkbank_model::model::{ParseHealthState, ParseHealthTier};
use talkbank_model::{ErrorCode, ErrorFreeChatFile, NonEmptyVec, SemanticEq, Span};

/// Guards: Rejected morphology retains original source and admission taint, and names its
///   unreadable item as the other backend does (E702 over exactly that item, not the tier's E316)
/// Kind: contract
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Authored sos faults and the legal morphology control must preserve raw tier
///   bytes spans parse health and semantic agreement in the two real grammars; which bytes the
///   diagnosis names is a fact about running the lexer over them.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn rejected_morphology_retains_taint_and_reports_its_source_boundary() {
    let parser = talkbank_parser_re2c::Re2cParser::new();
    for (name, item) in [
        ("an-angle-bracketed-mor-lemma.cha", "noun|<sos>tos"),
        (
            "an-angle-bracketed-mor-lemma-with-a-clitic.cha",
            "sconj|<sos>tos~aux|ei-Fin-Neg-S3",
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E316/{name}"));
        let source = source.as_str();
        let start = source.find("%mor:").unwrap();
        let end = start + source[start..].find('\n').unwrap();
        for offset in [0, 200] {
            let observed = NativeSource::new(source, offset)
                .unwrap()
                .file(&parser)
                .unwrap();
            let chat = observed
                .recovered_model()
                .expect("recovery must retain the main utterance");
            let utterance = chat.utterances().next().unwrap();
            assert!(
                utterance
                    .parse_health()
                    .is_tier_tainted(ParseHealthTier::Mor)
            );
            let talkbank_model::DependentTier::UnparsedMor(raw) =
                &utterance.dependent_tiers[0].tier
            else {
                panic!("rejected morphology must retain explicit source");
            };
            assert_eq!(raw.source(), &source[start..=end]);
            assert_eq!(
                raw.location().span(),
                Some(Span::new(start + offset, end + 1 + offset))
            );
            // One diagnostic, the item's: the body has no other fault.
            let item_start = start + source[start..end].find(item).unwrap();
            let diagnostics = observed.findings();
            assert_eq!(diagnostics.len(), 1, "{name}: {diagnostics:?}");
            assert_eq!(diagnostics[0].code, ErrorCode::InvalidMorphologyFormat);
            assert_eq!(
                diagnostics[0].location.span(),
                Some(Span::new(
                    item_start + offset,
                    item_start + item.len() + offset
                ))
            );
        }
    }

    let legal = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E316/morphological-lemmas-and-nonempty-features.cha",
    );
    let actual = NativeSource::new(&legal, 0)
        .unwrap()
        .file(&parser)
        .unwrap()
        .clean()
        .unwrap();
    assert_eq!(
        actual.model().utterances().next().unwrap().parse_health(),
        ParseHealthState::Clean
    );
    let canonical = ErrorFreeChatFile::admit(
        talkbank_parser::TreeSitterParser::new()
            .unwrap()
            .parse_chat_file(&legal),
    )
    .unwrap();
    assert!(canonical.lines().semantic_eq(actual.model().lines()));
}

/// Guards: An item with no part of speech is named by its own E702, over exactly that item and
///   quoting it, even after an earlier equal substring and a Unicode-whitespace continuation
/// Kind: wire
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Actual empty-POS bytes including UTF-8 Unicode whitespace continuations and an
///   earlier equal substring must select one exact item span and message.
///   A `NonEmptyVec` requires an authored positive before derived controls are added. Exact external
///   claim metadata and native diagnostic item selection still require execution.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn empty_pos_diagnostics_name_the_original_item_at_any_offset() {
    let parser = talkbank_parser_re2c::Re2cParser::new();
    // The E702 examples whose item has no part of speech, each with that item.
    let authored = [
        ("first-item-without-pos.cha", "|we"),
        ("later-item-without-pos.cha", "|home"),
        ("item-without-pos-on-a-continuation.cha", "|go"),
        ("utf-8-lemma-without-pos.cha", "|café"),
    ]
    .map(|(name, item)| {
        (
            Cow::<str>::Owned(talkbank_parser_tests::repo_paths::spec_example(&format!(
                "rules/E702/{name}"
            ))),
            item,
        )
    });
    // A rich token contains the same substring first. Non-ASCII bytes,
    // Unicode whitespace and a continuation must not change the selected span.
    let mutation = (
        Cow::Owned(
            talkbank_parser_tests::repo_paths::spec_example(
                "rules/E702/first-item-without-pos.cha",
            )
            .replace("%mor:\t|we v|go .", "%mor:\tn|été n|we\u{2003}\n\t|we ."),
        ),
        "|we",
    );
    let [first, rest @ ..] = authored;
    let cases = NonEmptyVec::new(first, rest.into_iter().chain(std::iter::once(mutation)));
    for (source, item) in cases {
        let source = source.as_ref();
        let start = source.rfind(item).unwrap();
        let quoted = format!("'{item}'");
        for offset in [0, 200] {
            let observed = NativeSource::new(source, offset)
                .unwrap()
                .file(&parser)
                .unwrap();
            let mut diagnoses = observed.findings().iter().filter(|error| {
                error.code == ErrorCode::InvalidMorphologyFormat && error.message.contains(&quoted)
            });
            let diagnosis = diagnoses.next().expect("one empty-POS finding");
            assert!(diagnoses.next().is_none(), "one empty-POS finding");
            assert_eq!(
                diagnosis.location.span().expect("located diagnostic"),
                Span::new(start + offset, start + item.len() + offset)
            );
            assert!(diagnosis.message.contains(item));
        }
    }
}

/// Reuse the existing MOR feature/clitic control; transport faults must not
/// turn a valid prefix into a successful shortened model.
/// Guards: Malformed morphology never becomes empty or truncated success
/// Kind: boundary
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Trailing blank lines embedded NUL absent terminators and appended broken items
///   must issue ordinary native rejection while legal clitic features and complete source extents
///   survive.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn fragment_refusal_is_not_an_empty_or_truncated_mor_model() {
    let body = "pron|it~aux|be-Fin-Ind-Pres-S3 .";
    for ending in ["", "\n", "\r", "\r\n"] {
        let input = format!("{body}{ending}");
        let observed = NativeSource::local_native_mor_tier(&input)
            .unwrap()
            .clean()
            .unwrap();
        let tier = observed.model();
        assert_eq!(tier.items().len(), 1);
        assert_eq!(tier.items()[0].post_clitics.len(), 1);
        assert_eq!(tier.items()[0].post_clitics[0].features.len(), 4);
        assert_eq!(tier.location.span(), Some(Span::new(0, input.len())));
    }
    for input in [
        String::new(),
        body.trim_end_matches(" .").to_owned(),
        format!("{body}\n\n"),
        format!("{body}\0ignored"),
    ] {
        NativeSource::local_native_mor_tier(&input)
            .unwrap()
            .rejection()
            .unwrap();
    }
    let word = "verb|want-Fin-Ind-Pres";
    let observed = NativeSource::local_native_mor_word(word)
        .unwrap()
        .clean()
        .unwrap();
    assert_eq!(observed.model().features.len(), 3);
    for input in [
        String::new(),
        format!("{word}\0ignored"),
        format!("{word} |broken"),
    ] {
        NativeSource::local_native_mor_word(&input)
            .unwrap()
            .rejection()
            .unwrap();
    }
}
